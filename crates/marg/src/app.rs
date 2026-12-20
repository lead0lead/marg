//! The marg window: page view, status bar and command line.

mod annotate;
mod boxes;
mod commands;
mod config;
mod draw;
mod events;
mod export;
mod files;
mod navigate;
mod responses;
mod search;
mod selection;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Event, MouseWheelUnit};
use marg_core::annot::{
    AnnotChange, AnnotFrom, AnnotInfo, AnnotKind, AnnotSpec, annot_at, category_of, erase,
    parse_color, step_annot,
};
use marg_core::caret::{self, Motion, SelKind, Selection, TextPos};
use marg_core::command::{Command, parse_ex};
use marg_core::config::{Config, Layout};
use marg_core::help;
use marg_core::jumps::JumpList;
use marg_core::keymap::{KeyMode, Keymap, Matcher, Outcome};
use marg_core::keys::{KeyCode, KeyPress, Named};
use marg_core::lineedit::LineEdit;
use marg_core::lookup;
use marg_core::outline::{Dest, Link, LinkTarget, OutlineEntry, link_at};
use marg_core::search::Hit;
use marg_core::state::{FileState, State, file_key};
use marg_core::stats::Rolling;
use marg_core::text::{BBox, PageText};
use marg_core::undo::UndoStack;
use marg_core::view::{DocPos, Fit, View};
use marg_pdf::{
    DocInfo, DocThread, Edit, OpenError, Recolor, RenderKey, Request, Response, SaveError, Scale,
};

use crate::annotlist::{self, AnnotList};
use crate::boxmode::BoxMode;
use crate::browser;
use crate::comment::{self, CommentEditor};
use crate::complete;
use crate::drop;
use crate::filedialog::{self, Picking};
use crate::help::HelpView;
use crate::input;
use crate::outline::{self, OutlineList};
use crate::pages::PageCache;
use crate::prompt;
use crate::recent::{self, RecentList};
use crate::select::{self, Caret, Hinting, Picked, Purpose};
use crate::startup;
use crate::statefile;
use crate::theme::Theme;
use marg_core::theme::{StatusPart, status_line};

/// A successfully opened document.
struct OpenDoc {
    info: DocInfo,
    jumps: JumpList,
    /// The table of contents, once read.
    outline: Option<Vec<OutlineEntry>>,
    /// Links of each page, once listed.
    links: Vec<Option<Vec<Link>>>,
    links_requested: HashSet<usize>,
    /// The last search and its hits; `None` after Esc.
    search: Option<SearchState>,
    /// Marks `a`–`z`, saved in the state file.
    marks: BTreeMap<char, DocPos>,
    /// Key in the state file.
    key: String,
    generation: u64,
    file_name: String,
    view: View,
    /// Text of each page, once extracted.
    texts: Vec<Option<PageText>>,
    /// Pages whose text has been requested.
    text_requested: HashSet<usize>,
    /// Annotation edits per page, as confirmed by the document thread.
    revs: Vec<u32>,
    /// Annotations drawn by the UI until the page's new render arrives.
    provisional: Vec<Provisional>,
    /// Successful annotation edits, and how many of them are saved. The
    /// document thread answers in order, so a save covers every edit
    /// confirmed before it.
    edits: u64,
    saved_edits: u64,
    /// A save request is on its way.
    saving: bool,
    /// When the next autosave is due.
    save_due: Option<Instant>,
    /// The file changed on disk while marg has unsaved changes; saving
    /// waits for `:w!` or `:e!`.
    conflict: bool,
    /// Annotation actions of this session.
    undo: UndoStack<UndoOp>,
    /// Object numbers of created annotations, by edit tag.
    xrefs: HashMap<u64, i32>,
    /// The annotations of each page, once listed by the document thread.
    annots: Vec<Option<Vec<AnnotInfo>>>,
    /// What to do with created annotations once their creation is
    /// confirmed, by edit tag.
    pending: HashMap<u64, AfterCreate>,
    /// Where images are on each page, once asked for (box snapping).
    images: Vec<Option<Vec<BBox>>>,
    /// The password the file was opened with, for reloading it.
    password: Option<String>,
    /// `:unlock`: annotate although the file's permissions forbid it.
    unlocked: bool,
    /// Pages whose annotations or text could not be read.
    annots_failed: HashSet<usize>,
    text_failed: HashSet<usize>,
    /// `:export md`, waiting for annotations and text.
    export: Option<PendingExport>,
    /// The author and year last given for `:export md cite`; they prefill
    /// the prompt next time.
    cited: Option<(String, String)>,
}

/// A Markdown export waiting for the annotations of every page and the
/// text of the annotated ones.
struct PendingExport {
    path: PathBuf,
    /// Pages not listed again yet (so that recent edits are included).
    relist: HashSet<usize>,
    /// `:export md cite`: author and year.
    cite: Option<(String, String)>,
}

/// `:export md cite`, asking for the author, then the year.
struct Citing {
    path: Option<String>,
    /// Given: asking for the year.
    author: Option<String>,
}

/// An undoable annotation action: annotations it deleted, created and
/// changed (a highlight creates one per page, `x` deletes one, erasing
/// does both, recoloring changes one).
#[derive(Default)]
struct UndoOp {
    /// (page, object number). Undo puts the same objects back.
    deleted: Vec<(usize, i32)>,
    created: Vec<Created>,
    changed: Vec<Changed>,
}

/// An annotation changed in place by an undoable action.
struct Changed {
    page: usize,
    xref: i32,
    before: AnnotChange,
    after: AnnotChange,
}

/// An annotation created by an undoable action. Undo deletes it and redo
/// puts the same object back, so its object number never changes.
struct Created {
    spec: AnnotSpec,
    /// Tag of the edit that created it.
    tag: u64,
}

impl OpenDoc {
    fn unsaved(&self) -> bool {
        self.edits > self.saved_edits
    }

    /// Why annotations cannot be changed, if they cannot.
    fn read_only(&self, ignore_permissions: bool) -> Option<ReadOnly> {
        if !self.info.writable {
            Some(ReadOnly::NotWritable)
        } else if !self.info.can_annotate && !ignore_permissions && !self.unlocked {
            Some(ReadOnly::Forbidden)
        } else {
            None
        }
    }
}

/// Why a file is read-only.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadOnly {
    /// The PDF's permissions forbid annotations (`:unlock` allows them).
    Forbidden,
    /// marg may not write the file.
    NotWritable,
}

impl ReadOnly {
    fn message(self) -> &'static str {
        match self {
            ReadOnly::Forbidden => "Read-only: the PDF forbids annotations; :unlock",
            ReadOnly::NotWritable => "Read-only: no permission to write this file",
        }
    }
}

/// What to do with an annotation once its creation is confirmed.
enum AfterCreate {
    Comment(String),
    Delete,
}

/// What to do once the pending save has succeeded.
#[derive(Debug, Clone, PartialEq)]
enum AfterSave {
    Nothing,
    /// `:w`: say "Saved".
    Report,
    Quit,
    /// Open the file here and the others in new windows.
    Open(PathBuf, Vec<PathBuf>),
    Close,
}

/// An annotation drawn by the UI while the document thread creates it and
/// re-renders its page.
struct Provisional {
    tag: u64,
    /// The page revision with the annotation, once confirmed.
    rev: Option<u32>,
    spec: AnnotSpec,
}

impl OpenDoc {
    fn request_text(&mut self, doc: &DocThread, page: usize) {
        if page < self.texts.len() && self.texts[page].is_none() && self.text_requested.insert(page)
        {
            doc.send(Request::Text(page));
        }
    }

    /// Ask for the text and links of the visible pages that do not have
    /// them yet.
    fn request_visible_text(&mut self, doc: &DocThread) {
        for p in self.view.visible_pages() {
            self.request_text(doc, p);
            if self.links[p].is_none() && self.links_requested.insert(p) {
                doc.send(Request::Links(p));
            }
        }
    }
}

/// A search (`/`) and the hits found so far.
struct SearchState {
    id: u64,
    query: String,
    /// In page order, then reading order.
    hits: Vec<Hit>,
    /// Every page has been searched.
    done: bool,
    current: Option<usize>,
    /// Go to the first hit at or after this position once it arrives.
    seek: Option<DocPos>,
}

impl SearchState {
    /// Index of the first hit at or after `pos`.
    fn first_from(&self, pos: DocPos) -> Option<usize> {
        self.hits
            .iter()
            .position(|h| h.page > pos.page || (h.page == pos.page && h.top().1 >= pos.y - 0.5))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Info,
    Warn,
    Error,
}

struct Message {
    text: String,
    level: Level,
    until: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Command,
    Recent,
    Hint,
    Caret,
    Visual,
    /// Visual mode, asking which category to highlight with.
    Category,
    /// An annotation is selected, asking which category to recolor it
    /// with.
    Recolor,
    /// The comment editor is open.
    Insert,
    /// Drawing a box.
    Box,
    /// The annotation list is open.
    Annots,
    /// The outline is open, or asked for.
    Outline,
    /// Asking whether to open an external link.
    Confirm,
    /// The help overlay or page is open.
    Help,
    /// Typing a search.
    Search,
    /// Asking for the password of an encrypted file.
    Password,
    /// Asking for the author and year of `:export md cite`.
    Cite,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::Normal
            | Mode::Command
            | Mode::Search
            | Mode::Confirm
            | Mode::Password
            | Mode::Cite
            | Mode::Recolor => "NORMAL",
            Mode::Help => "HELP",
            Mode::Recent => "RECENT",
            Mode::Hint => "HINT",
            Mode::Caret => "CARET",
            Mode::Visual | Mode::Category => "VISUAL",
            Mode::Insert => "INSERT",
            Mode::Box => "BOX",
            Mode::Annots => "ANNOTATIONS",
            Mode::Outline => "OUTLINE",
        }
    }
}

pub struct MargApp {
    config: Config,
    /// `config.colors` as egui colors.
    theme: Theme,
    /// `[statusbar]` parts, left and right.
    status_parts: (Vec<StatusPart>, Vec<StatusPart>),
    version: String,
    keymap: Keymap,
    caret_map: Keymap,
    visual_map: Keymap,
    /// Normal mode while an annotation is selected.
    annot_map: Keymap,
    matcher: Matcher,
    clock: Instant,
    mode: Mode,
    /// Mode to return to from the command line or hints.
    return_mode: Mode,
    /// The page view on screen, as of the last input.
    area: egui::Rect,
    caret: Option<Caret>,
    selection: Option<Selection>,
    hinting: Option<Hinting>,
    /// The comment editor (Insert mode).
    editor: Option<CommentEditor>,
    /// The box being drawn (Box mode).
    boxing: Option<BoxMode>,
    /// The annotation list (Annots mode).
    annot_list: Option<AnnotList>,
    /// The outline overlay (Outline mode).
    outline_list: Option<OutlineList>,
    /// The help (Help mode), and whether it is the whole page.
    help: Option<(HelpView, bool)>,
    /// The selection before hints started, restored if they are cancelled.
    selection_before_hints: Option<Selection>,
    /// The external link waiting for `y` (Confirm mode).
    pending_url: Option<String>,
    /// `file.open_dialog` was run; the dialog needs the frame, so it is
    /// shown at the start of the next one.
    dialog_requested: bool,
    /// The open file dialog.
    picking: Option<Picking>,
    /// A press on a link: where, and the link; a release there follows it.
    link_press: Option<(egui::Pos2, Link)>,
    /// `m` or `'` was pressed: the next key names the mark (true: set).
    pending_mark: Option<bool>,
    /// Where a mouse drag started, while the primary button is down.
    drag_anchor: Option<TextPos>,
    /// Last primary press: time, position, click count (1–3).
    last_click: Option<(Instant, egui::Pos2, u8)>,
    /// Category used by the last highlight; underlines use it.
    last_category: u8,
    /// The selected annotation: (page, object number).
    selected_annot: Option<(usize, i32)>,
    /// Tag of the next annotation edit.
    next_tag: u64,
    /// Annotation author.
    author: String,
    after_save: AfterSave,
    /// `:q!`: close without saving.
    discard: bool,
    /// When to ask whether the file changed on disk next.
    next_disk_check: Instant,
    /// The config and theme files as last read, and when to look again.
    config_stamp: startup::Stamp,
    next_config_check: Instant,
    /// The open file's entry as last written to the state file (with
    /// `last_opened` 0), when to compare again, and whether the last write
    /// failed (reported once).
    saved_state: Option<FileState>,
    next_state_save: Instant,
    state_save_failed: bool,
    /// `:set` changes of this session, re-applied after a config reload:
    /// (full name, value).
    session_sets: Vec<(String, String)>,
    /// The pending open is a reload of the current file.
    reloading: bool,
    cmdline: LineEdit,
    searchline: LineEdit,
    /// The password prompt (no history).
    passline: LineEdit,
    /// The author and year prompt of `:export md cite`.
    citeline: LineEdit,
    citing: Option<Citing>,
    /// The file being opened and the password sent with it; the file the
    /// password prompt is for.
    opening: Option<(PathBuf, Option<String>)>,
    /// Where the view was when the search prompt opened.
    search_origin: Option<DocPos>,
    next_search_id: u64,
    doc: DocThread,
    open: Option<OpenDoc>,
    /// Page to show once the pending document has opened (0-based).
    start_page: Option<usize>,
    cache: PageCache,
    /// `Rendered` responses received, for the document thread's bookkeeping.
    received: u64,
    last_request: Vec<RenderKey>,
    /// Size of the page view last frame, and when it last changed: renders
    /// wait while the window is being resized.
    last_area: Option<egui::Vec2>,
    resized_at: Option<Instant>,
    message: Option<Message>,
    state_path: Option<PathBuf>,
    config_path: Option<PathBuf>,
    state: State,
    recent: Option<RecentList>,
    debug: bool,
    /// Time spent in `ui()` per frame, in ms.
    frame_ms: Rolling,
    /// Last render time and scale per page, for the debug overlay.
    last_render: HashMap<usize, (Duration, Scale)>,
    /// Dark pages are on.
    recolor: bool,
    timing: Option<Timing>,
}

/// Startup phase logging (`MARG_TIMING=1`).
struct Timing {
    start: Instant,
    opened: bool,
    shown: bool,
}

impl Timing {
    fn log(&self, phase: &str) {
        log::info!(
            "timing: {phase} at {:.1} ms",
            self.start.elapsed().as_secs_f64() * 1000.0
        );
    }
}

pub struct Startup {
    pub config: Config,
    /// Started before the window, so the file opens while the window is
    /// being created.
    pub doc: DocThread,
    /// Set once the window exists; the document thread's wake-up uses it.
    pub repaint: Arc<OnceLock<egui::Context>>,
    pub version: String,
    /// The file being opened; `None`: show the recent files list.
    pub path: Option<PathBuf>,
    pub start_page: Option<usize>,
    pub state_path: Option<PathBuf>,
    pub config_path: Option<PathBuf>,
    /// Problems found before the window existed (e.g. config errors).
    pub errors: Vec<String>,
    /// Process start, when `MARG_TIMING` is set.
    pub timing_start: Option<Instant>,
}

impl MargApp {
    pub fn new(cc: &eframe::CreationContext<'_>, s: Startup) -> Self {
        // Ctrl +/- are not egui's UI zoom in marg.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // egui closes the window on Command-Q, which is Ctrl-q (a marg
        // key); `q` and `:q` quit.
        cc.egui_ctx.options_mut(|o| o.quit_shortcuts.clear());
        let _ = s.repaint.set(cc.egui_ctx.clone());
        let doc = s.doc;
        let ([keymap, caret_map, visual_map, annot_map], warnings) = build_keymaps(&s.config);
        for w in &warnings {
            log::warn!("{w}");
        }
        let mut errors = s.errors;
        let (left, right, w) = s.config.statusbar.parts();
        errors.extend(w);
        errors.extend(crate::theme::install_fonts(&cc.egui_ctx, &s.config.fonts));
        let state = match s.state_path.as_deref().map(statefile::load) {
            Some(Ok(state)) => state,
            Some(Err(e)) => {
                errors.push(format!("state file: {e}"));
                State::default()
            }
            None => State::default(),
        };
        let (mode, recent) = match s.path {
            Some(_) => (Mode::Normal, None),
            None => (
                Mode::Recent,
                Some(RecentList::new(&state, s.config.ui.recent_files_max)),
            ),
        };
        let author = annotation_author(&s.config.annotation.author);
        let mut app = Self {
            cache: PageCache::new(&s.config.render),
            theme: Theme::new(&s.config.colors, &s.config.fonts),
            status_parts: (left, right),
            config: s.config,
            version: s.version,
            keymap,
            caret_map,
            visual_map,
            annot_map,
            matcher: Matcher::default(),
            clock: Instant::now(),
            mode,
            return_mode: Mode::Normal,
            area: egui::Rect::NOTHING,
            caret: None,
            selection: None,
            hinting: None,
            editor: None,
            boxing: None,
            annot_list: None,
            outline_list: None,
            help: None,
            selection_before_hints: None,
            pending_mark: None,
            pending_url: None,
            dialog_requested: false,
            picking: None,
            link_press: None,
            drag_anchor: None,
            last_click: None,
            last_category: 1,
            selected_annot: None,
            next_tag: 1,
            after_save: AfterSave::Nothing,
            discard: false,
            next_disk_check: Instant::now(),
            config_stamp: Vec::new(),
            next_config_check: Instant::now(),
            session_sets: Vec::new(),
            saved_state: None,
            next_state_save: Instant::now(),
            state_save_failed: false,
            reloading: false,
            author,
            cmdline: LineEdit::default(),
            searchline: LineEdit::default(),
            passline: LineEdit::default(),
            citeline: LineEdit::default(),
            citing: None,
            opening: s.path.clone().map(|p| (p, None)),
            search_origin: None,
            next_search_id: 0,
            doc,
            open: None,
            start_page: s.start_page,
            received: 0,
            last_request: Vec::new(),
            last_area: None,
            resized_at: None,
            message: None,
            state_path: s.state_path,
            config_path: s.config_path,
            state,
            recent,
            debug: false,
            frame_ms: Rolling::new(120),
            last_render: HashMap::new(),
            recolor: false,
            timing: s.timing_start.map(|start| Timing {
                start,
                opened: false,
                shown: false,
            }),
        };
        app.set_recolor(app.config.view.recolor);
        app.config_stamp = startup::stamp(&app.config_files());
        if let Some(t) = &app.timing {
            t.log("window created");
        }
        for e in &errors {
            log::error!("{e}");
        }
        if let Some(e) = errors.first() {
            app.show(Level::Error, e.clone());
        } else if let Some(w) = warnings.first() {
            app.show(Level::Warn, w.clone());
        }
        app
    }

    fn show(&mut self, level: Level, text: String) {
        let secs = Duration::from_secs_f32(self.config.ui.message_secs);
        self.message = Some(Message {
            text,
            level,
            until: Instant::now() + secs,
        });
    }

    fn error(&mut self, text: String) {
        log::error!("{text}");
        self.show(Level::Error, text);
    }

    fn now_ms(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }
}

impl eframe::App for MargApp {
    fn on_exit(&mut self) {
        self.save_state();
        // Last resort: the window closed without going through `q` (which
        // saves first). Save and wait for the result.
        if self.discard || !self.open.as_ref().is_some_and(|o| o.unsaved()) {
            return;
        }
        self.doc.send(Request::Save { force: false });
        let deadline = Instant::now() + Duration::from_secs(10);
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match self.doc.recv_timeout(left) {
                Some(Response::Saved { result, .. }) => {
                    match result {
                        Ok(_) => log::info!("saved on exit"),
                        Err(e) => log::error!("save on exit failed: {e:?}; changes lost"),
                    }
                    return;
                }
                Some(_) => {}
                None => break,
            }
        }
        log::error!("save on exit timed out; changes lost");
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let frame_start = Instant::now();
        let th = self.theme.clone();
        let ctx = ui.ctx().clone();
        self.handle_responses(&ctx);
        self.poll_export();
        self.poll_dialog(frame, &ctx);
        // Closing the window saves first, like `q`.
        if ctx.input(|i| i.viewport().close_requested())
            && !self.discard
            && self.open.as_ref().is_some_and(|o| o.unsaved())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.after_save != AfterSave::Quit {
                self.save(false, AfterSave::Quit);
            }
        }
        self.autosave(&ctx);
        self.check_disk(&ctx);
        self.check_config(&ctx);
        self.autosave_state();
        if self
            .message
            .as_ref()
            .is_some_and(|m| Instant::now() >= m.until)
        {
            self.message = None;
        }
        if let Some(m) = &self.message {
            ctx.request_repaint_after(m.until.saturating_duration_since(Instant::now()));
        }

        // Input first, so the status bar and pages show its effect this frame.
        // Tall enough for the font.
        let status_h = self
            .config
            .ui
            .status_bar_px
            .max(self.config.fonts.size.clamp(4.0, 64.0) + 8.0);
        let screen = ctx.content_rect();
        let area = egui::Rect::from_min_max(
            screen.min,
            egui::pos2(screen.max.x, screen.max.y - status_h),
        );
        self.handle_input(&ctx, area);

        egui::Panel::bottom("status")
            .exact_size(status_h)
            .frame(
                egui::Frame::new()
                    .fill(th.statusbar_bg)
                    .inner_margin(egui::Margin::symmetric(6, 0)),
            )
            .show(ui, |ui| self.status_bar(ui));
        if let Some((h, page)) = self.help.as_mut().filter(|_| self.mode == Mode::Help) {
            // The page fills the view; the overlay sits in the middle.
            let rect = if *page {
                area
            } else {
                egui::Rect::from_center_size(
                    area.center(),
                    egui::vec2((area.width() * 0.7).min(760.0), area.height() * 0.85),
                )
            };
            egui::Area::new(egui::Id::unique("marg-help"))
                .fixed_pos(rect.min)
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    ui.set_min_size(rect.size());
                    ui.set_max_size(rect.size());
                    h.draw(ui, &th);
                });
        }
        if let Some(list) = self
            .outline_list
            .as_mut()
            .filter(|_| self.mode == Mode::Outline)
        {
            let labels = self.open.as_ref().and_then(|o| o.info.labels.clone());
            let width = screen.width() * self.config.ui.outline_width;
            egui::Area::new(egui::Id::unique("marg-outline"))
                .fixed_pos(area.min)
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    ui.set_min_size(egui::vec2(width, area.height()));
                    ui.set_max_size(egui::vec2(width, area.height()));
                    list.draw(ui, &th, labels.as_deref());
                });
        }
        if self.mode == Mode::Annots {
            self.refresh_annot_list();
            let names: Vec<String> = self
                .config
                .categories
                .iter()
                .map(|c| c.name.clone())
                .collect();
            let labels = self.open.as_ref().and_then(|o| o.info.labels.clone());
            let width = screen.width() * self.config.ui.annot_list_width;
            // Over the pages, not beside them: the view keeps its size, so
            // pages are not re-fitted and re-rendered.
            if let Some(list) = &mut self.annot_list {
                egui::Area::new(egui::Id::unique("marg-annotations"))
                    .fixed_pos([area.right() - width, area.top()])
                    .order(egui::Order::Foreground)
                    .show(&ctx, |ui| {
                        ui.set_min_size(egui::vec2(width, area.height()));
                        ui.set_max_size(egui::vec2(width, area.height()));
                        list.draw(ui, &th, &names, labels.as_deref());
                    });
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(th.background))
            .show(ui, |ui| {
                let area = ui.max_rect();
                let ppp = ui.ctx().pixels_per_point();
                if self.mode == Mode::Recent
                    && let Some(list) = &mut self.recent
                {
                    list.draw(ui, &th);
                    return;
                }
                let Some(open) = &mut self.open else { return };
                open.view.set_viewport(area.width(), area.height());
                let now = Instant::now();
                if self.last_area.is_some_and(|a| a != area.size()) {
                    self.resized_at = Some(now);
                }
                self.last_area = Some(area.size());
                let settle = Duration::from_millis(self.config.render.resize_settle_ms);
                let resizing = self.resized_at.is_some_and(|t| now - t < settle);
                let plan = self
                    .cache
                    .plan(&open.view, &self.config.render, ppp, &open.revs);
                if resizing {
                    // Every frame of a resize has a new fit zoom: rendering
                    // and uploading each one makes resizing stutter. Draw
                    // the cached renders scaled and render once it settles.
                    if !self.last_request.is_empty() {
                        self.doc.send(Request::Render {
                            keys: Vec::new(),
                            received: self.received,
                        });
                        self.last_request.clear();
                    }
                    if let Some(t) = self.resized_at {
                        ui.ctx().request_repaint_after(settle - (now - t));
                    }
                } else if plan.keys != self.last_request {
                    self.doc.send(Request::Render {
                        keys: plan.keys.clone(),
                        received: self.received,
                    });
                    self.last_request = plan.keys;
                }
                open.request_visible_text(&self.doc);
                let painter = ui.painter_at(area);
                let (exact, stale) = self.cache.draw(
                    &painter,
                    area,
                    &open.view,
                    &self.config.render,
                    &open.revs,
                    th.page_edge,
                );
                let cache = &self.cache;
                open.provisional
                    .retain(|p| p.rev.is_none_or(|r| !cache.has_rev(p.spec.page, r)));
                for p in &open.provisional {
                    if p.rev.is_none() || stale.contains(&p.spec.page) {
                        select::draw_provisional(&painter, &open.view, area, &p.spec);
                    }
                }
                if let Some(s) = &open.search {
                    select::draw_hits(&painter, &th, &open.view, area, &s.hits, s.current);
                }
                if let Some(sel) = &self.selection {
                    select::draw_selection(&painter, &th, &open.view, area, sel, &open.texts);
                }
                if matches!(self.mode, Mode::Caret | Mode::Visual)
                    && let Some(c) = &self.caret
                {
                    select::draw_caret(&painter, &th, &open.view, area, c, &open.texts);
                }
                if let Some((page, xref)) = self.selected_annot
                    && let Some(a) = open.annots[page]
                        .as_ref()
                        .and_then(|l| l.iter().find(|a| a.xref == xref))
                {
                    select::draw_selected_annot(&painter, &open.view, area, a);
                }
                if let Some(h) = &self.hinting {
                    h.draw(&painter, &th, &open.view, area, &open.texts);
                }
                if let Some(b) = &self.boxing {
                    let color = self
                        .config
                        .categories
                        .get(usize::from(b.category) - 1)
                        .and_then(|c| parse_color(&c.color))
                        .map_or(Color32::RED, |[r, g, b]| Color32::from_rgb(r, g, b));
                    b.draw(&painter, &th, &open.view, area, color);
                }
                if let Some(t) = &mut self.timing
                    && !t.shown
                    && (exact || self.last_request.is_empty())
                {
                    t.shown = true;
                    t.log("first page shown");
                }
            });
        self.comment_tooltip(&ctx, area, screen.height());
        if let (Some(ed), Some(open)) = (&mut self.editor, &self.open) {
            let anchor = select::screen_rect(&open.view, area, ed.target.page(), ed.anchor);
            let ui_cfg = &self.config.ui;
            ed.show(
                &ctx,
                &th,
                anchor,
                area,
                ui_cfg.comment_width_px,
                ui_cfg.comment_max_height * screen.height(),
            );
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            self.drop_overlay(&ctx, area);
        }
        if self.debug {
            self.debug_overlay(&ctx);
        }
        self.frame_ms
            .push(frame_start.elapsed().as_secs_f32() * 1000.0);
    }
}

/// Characters without repeats, in order.
fn dedup(chars: Vec<char>) -> Vec<char> {
    let mut out = Vec::new();
    for c in chars {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// The edit that sets an annotation's comment.
fn comment_edit(page: usize, xref: i32, text: String) -> Edit {
    Edit::Update {
        page,
        xref,
        change: AnnotChange {
            contents: Some(text),
            ..AnnotChange::default()
        },
    }
}

/// The kind of a listed annotation, if marg can create it.
fn annot_kind(subtype: &str) -> Option<AnnotKind> {
    match subtype {
        "Highlight" => Some(AnnotKind::Highlight),
        "Underline" => Some(AnnotKind::Underline),
        _ => None,
    }
}

/// The annotation author: the configured one, else the OS user name.
/// The Normal, Caret, Visual and Annot keymaps, and warnings about the
/// `[keys.*]` tables and `[search]`.
fn build_keymaps(config: &Config) -> ([Keymap; 4], Vec<String>) {
    let mut warnings = Vec::new();
    let maps = [
        KeyMode::Normal,
        KeyMode::Caret,
        KeyMode::Visual,
        KeyMode::Annot,
    ]
    .map(|m| {
        let (map, w) = Keymap::build(m, &config.keys);
        warnings.extend(w);
        map
    });
    warnings.extend(lookup::check(config));
    warnings.extend(marg_core::export::check(config));
    (maps, warnings)
}

fn annotation_author(configured: &str) -> String {
    if !configured.trim().is_empty() {
        return configured.trim().to_string();
    }
    ["USER", "USERNAME", "LOGNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "marg".into())
}
