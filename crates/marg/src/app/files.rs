//! Opening, reloading, closing and saving files; the state file.

use super::*;

impl MargApp {
    /// Write the open document's reading position to the state file.
    pub(super) fn save_state(&mut self) {
        let Some(mut file) = self.file_state() else {
            return;
        };
        let Some(open) = &self.open else { return };
        let key = open.key.clone();
        self.saved_state = Some(file.clone());
        file.last_opened = statefile::now_secs();
        let max = self.config.ui.state_files_max;
        self.state.update(key.clone(), file.clone(), max);
        let Some(path) = &self.state_path else { return };
        match statefile::save_entry(path, &key, file, max) {
            Ok(()) => self.state_save_failed = false,
            Err(e) if self.state_save_failed => log::error!("cannot save state: {e}"),
            Err(e) => {
                self.state_save_failed = true;
                self.error(format!("Cannot save state: {e}"));
            }
        }
    }

    /// The open file's state-file entry, with `last_opened` 0.
    pub(super) fn file_state(&self) -> Option<FileState> {
        let open = self.open.as_ref()?;
        Some(FileState {
            path: open.info.path.to_string_lossy().into_owned(),
            last_opened: 0,
            position: open.view.position(),
            zoom: open.view.zoom(),
            fit: open.view.fit(),
            layout: open.view.layout(),
            marks: open.marks.clone(),
        })
    }

    /// Every `ui.state_save_secs`: save the reading position if it moved,
    /// so it survives marg being killed. (The UI wakes up at least every
    /// `file_check_secs` for the file checks, so an idle window gets here.)
    pub(super) fn autosave_state(&mut self) {
        let now = Instant::now();
        if now < self.next_state_save {
            return;
        }
        self.next_state_save =
            now + Duration::from_secs_f32(self.config.ui.state_save_secs.max(0.5));
        if self.open.is_some() && self.file_state() != self.saved_state {
            self.save_state();
        }
    }

    /// Show the file dialog when asked for, and open what it picked.
    pub(super) fn poll_dialog(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        if std::mem::take(&mut self.dialog_requested) {
            let dir = self
                .open
                .as_ref()
                .and_then(|o| o.info.path.parent())
                .filter(|d| !d.as_os_str().is_empty());
            self.picking = Some(filedialog::start(frame, dir, ctx.clone()));
        }
        let Some(picked) = self.picking.as_ref().and_then(Picking::poll) else {
            return;
        };
        self.picking = None;
        if let Some(path) = picked {
            self.open_files(path, Vec::new());
        }
    }

    pub(super) fn open_path(&mut self, path: &str) {
        let path = complete::expand_tilde(path);
        if !Path::new(&path).is_file() {
            self.error(format!("No such file: {}", path.display()));
            return;
        }
        self.open_files(path, Vec::new());
    }

    /// Open `path` here and `rest` in new windows, once pending changes
    /// are saved.
    pub(super) fn open_files(&mut self, path: PathBuf, rest: Vec<PathBuf>) {
        self.start_page = None;
        if self.open.as_ref().is_some_and(|o| o.unsaved()) {
            self.save(false, AfterSave::Open(path, rest));
        } else {
            self.send_open(path, None);
            self.open_in_new_windows(rest);
        }
    }

    pub(super) fn open_in_new_windows(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            if let Err(e) = drop::open_in_new_window(&path) {
                self.error(format!(
                    "Cannot open {} in a new window: {e}",
                    path.display()
                ));
            }
        }
    }

    /// Files dropped on the window.
    pub(super) fn drop_files(&mut self, paths: Vec<PathBuf>) {
        // These would lose what is being typed or drawn.
        if matches!(self.mode, Mode::Insert | Mode::Box | Mode::Password) {
            self.show(
                Level::Warn,
                "Not opening dropped files: finish or cancel first".into(),
            );
            return;
        }
        let dropped = drop::sort(paths, self.config.ui.drop_max_files);
        if let Some(m) = dropped.message {
            self.show(Level::Warn, m);
        }
        let mut pdfs = dropped.pdfs.into_iter();
        if let Some(first) = pdfs.next() {
            self.open_files(first, pdfs.collect());
        }
    }

    /// In a read-only file: say why, and true (the edit is not made).
    pub(super) fn refuse_edit(&mut self) -> bool {
        let ignore = self.config.annotation.ignore_permissions;
        match self.open.as_ref().and_then(|o| o.read_only(ignore)) {
            Some(r) => {
                self.show(Level::Warn, r.message().into());
                true
            }
            None => false,
        }
    }

    /// `:unlock`: allow annotations in the open file until it is closed.
    pub(super) fn unlock(&mut self) {
        let ignore = self.config.annotation.ignore_permissions;
        let Some(open) = &mut self.open else {
            self.error("No file open".into());
            return;
        };
        match open.read_only(ignore) {
            Some(ReadOnly::Forbidden) => {
                open.unlocked = true;
                self.show(
                    Level::Info,
                    "Annotations allowed in this file until it is closed".into(),
                );
            }
            Some(ReadOnly::NotWritable) => {
                self.show(Level::Warn, ReadOnly::NotWritable.message().into());
            }
            None => self.show(Level::Info, "Not read-only".into()),
        }
    }

    /// Close the file (saved or not: callers save first) and show the
    /// recent files list.
    pub(super) fn close_doc(&mut self, ctx: &egui::Context) {
        if self.open.is_none() {
            return;
        }
        self.selected_annot = None;
        self.save_state();
        self.doc.send(Request::Close);
        self.open = None;
        self.cache.clear();
        self.last_request.clear();
        self.caret = None;
        self.selection = None;
        self.hinting = None;
        self.matcher.reset();
        self.recent = Some(RecentList::new(
            &self.state,
            self.config.ui.recent_files_max,
        ));
        self.mode = Mode::Recent;
        ctx.send_viewport_cmd(egui::ViewportCommand::Title("marg".into()));
    }

    /// Open the current file again from disk, keeping the position and
    /// dropping unsaved changes.
    pub(super) fn reload(&mut self) {
        let Some(open) = &self.open else { return };
        let (path, password) = (open.info.path.clone(), open.password.clone());
        self.save_state();
        self.reloading = true;
        self.send_open(path, password);
    }

    /// Ask the document thread to open `path`; remembered for the password
    /// prompt and for reloading.
    pub(super) fn send_open(&mut self, path: PathBuf, password: Option<String>) {
        self.opening = Some((path.clone(), password.clone()));
        self.doc.send(Request::Open { path, password });
    }

    /// A key in the password prompt: Enter tries the password, Esc gives
    /// up on the file.
    pub(super) fn password_event(&mut self, e: &Event) {
        match e {
            Event::Text(t) => self.passline.insert(t),
            Event::Paste(t) => self.passline.paste(t),
            Event::Key { pressed: true, .. } => {
                let Some(k) = input::key_press(e) else { return };
                match k.code {
                    KeyCode::Named(Named::Esc) => {
                        self.passline.clear();
                        self.opening = None;
                        self.mode = self.return_mode;
                        if self.open.is_none() {
                            self.recent = Some(RecentList::new(
                                &self.state,
                                self.config.ui.recent_files_max,
                            ));
                            self.mode = Mode::Recent;
                        }
                        self.show(Level::Info, "Not opened".into());
                    }
                    KeyCode::Named(Named::Enter) => {
                        let password = self.passline.text().to_string();
                        self.passline.clear();
                        if let Some((path, _)) = self.opening.clone() {
                            self.send_open(path, Some(password));
                        }
                    }
                    KeyCode::Named(Named::Backspace) => self.passline.backspace(),
                    KeyCode::Named(Named::Delete) => self.passline.delete(),
                    KeyCode::Named(Named::Left) => self.passline.left(),
                    KeyCode::Named(Named::Right) => self.passline.right(),
                    KeyCode::Named(Named::Home) => self.passline.home(),
                    KeyCode::Named(Named::End) => self.passline.end(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Ask the document thread whether the file changed, every
    /// `file_check_secs`.
    pub(super) fn check_disk(&mut self, ctx: &egui::Context) {
        if self.open.is_none() {
            return;
        }
        let now = Instant::now();
        let every = Duration::from_secs_f32(self.config.ui.file_check_secs);
        if now >= self.next_disk_check {
            self.doc.send(Request::CheckDisk);
            self.next_disk_check = now + every;
        }
        ctx.request_repaint_after(self.next_disk_check - now);
    }

    /// Ask the document thread to save, then do `after` if it worked.
    pub(super) fn save(&mut self, force: bool, after: AfterSave) {
        let Some(open) = &mut self.open else { return };
        if after == AfterSave::Report && !open.unsaved() && !force {
            self.show(Level::Info, "Nothing to save".into());
            return;
        }
        self.after_save = after;
        open.saving = true;
        self.doc.send(Request::Save { force });
    }

    /// Autosave once it is due, unless a save is running or the file
    /// changed on disk.
    pub(super) fn autosave(&mut self, ctx: &egui::Context) {
        let Some(open) = &self.open else { return };
        let Some(due) = open.save_due else { return };
        if open.saving || open.conflict || !open.unsaved() {
            return;
        }
        let now = Instant::now();
        if now >= due {
            self.save(false, AfterSave::Nothing);
        } else {
            ctx.request_repaint_after(due - now);
        }
    }
}
