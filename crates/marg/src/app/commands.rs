//! Running commands from keys and the command line.

use super::*;

impl MargApp {
    pub(super) fn cmdline_event(&mut self, ctx: &egui::Context, e: &Event) {
        match e {
            Event::Text(t) => self.cmdline.insert(t),
            Event::Paste(t) => self.cmdline.paste(t),
            Event::Key { pressed: true, .. } => {
                let Some(k) = input::key_press(e) else { return };
                match k.code {
                    KeyCode::Named(Named::Esc) => self.mode = self.return_mode,
                    KeyCode::Named(Named::Enter) => {
                        self.mode = self.return_mode;
                        let line = self.cmdline.submit();
                        match parse_ex(&line) {
                            Ok(c) => self.run(ctx, c, None),
                            Err(e) => self.error(e),
                        }
                    }
                    KeyCode::Named(Named::Backspace) if self.cmdline.is_empty() => {
                        self.mode = self.return_mode;
                    }
                    KeyCode::Named(Named::Backspace) => self.cmdline.backspace(),
                    KeyCode::Named(Named::Delete) => self.cmdline.delete(),
                    KeyCode::Named(Named::Left) => self.cmdline.left(),
                    KeyCode::Named(Named::Right) => self.cmdline.right(),
                    KeyCode::Named(Named::Home) => self.cmdline.home(),
                    KeyCode::Named(Named::End) => self.cmdline.end(),
                    KeyCode::Named(Named::Up) => self.cmdline.history_prev(),
                    KeyCode::Named(Named::Down) => self.cmdline.history_next(),
                    KeyCode::Named(Named::Tab) => self.complete(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Tab completion of the path in `:e <path>`.
    pub(super) fn complete(&mut self) {
        let Some(arg) = self.cmdline.text().strip_prefix("e ") else {
            return;
        };
        let c = complete::path(arg);
        self.cmdline.set(&format!("e {}", c.text));
        if c.candidates.len() > 1 {
            let mut list = c.candidates.join("  ");
            if list.len() > 200 {
                list.truncate(list.floor_char_boundary(200));
                list.push('…');
            }
            self.show(Level::Info, list);
        }
    }

    pub(super) fn run(&mut self, ctx: &egui::Context, command: Command, count: Option<u32>) {
        let n = count.unwrap_or(1).max(1);
        if self.open.is_none() && command.needs_document() {
            // Keys pressed while the first file loads are dropped quietly.
            if self.opening.is_none() {
                self.error("No file open".into());
            }
            return;
        }
        if command.edits() && self.refuse_edit() {
            return;
        }
        match command {
            Command::CommandLine => {
                self.return_mode = self.mode;
                self.mode = Mode::Command;
                self.cmdline.clear();
                return;
            }
            Command::Quit => {
                if self.open.as_ref().is_some_and(|o| o.unsaved()) {
                    self.save(false, AfterSave::Quit);
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                return;
            }
            Command::QuitForce => {
                self.discard = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            Command::Save | Command::SaveForce => {
                self.save(command == Command::SaveForce, AfterSave::Report);
                return;
            }
            Command::Reload => {
                self.reload();
                return;
            }
            Command::AnnotNext | Command::AnnotPrev => {
                self.step_annotation(command == Command::AnnotNext, n);
                return;
            }
            Command::AnnotDelete => {
                self.delete_annotation();
                return;
            }
            Command::AnnotRecolor(c) => {
                self.recolor_annotation(c);
                return;
            }
            Command::AnnotPick => {
                if self.selected_info().is_some() {
                    self.mode = Mode::Recolor;
                    // The annotation's message would crowd the prompt.
                    self.message = None;
                } else {
                    self.show(Level::Info, "No annotation selected".into());
                }
                return;
            }
            Command::AnnotToggleType => {
                self.toggle_annotation_type();
                return;
            }
            Command::AnnotEdit => {
                self.edit_comment();
                return;
            }
            Command::Erase | Command::EraseWhole => {
                self.erase_selection(command == Command::EraseWhole);
                return;
            }
            Command::Close => {
                if self.open.as_ref().is_some_and(|o| o.unsaved()) {
                    self.save(false, AfterSave::Close);
                } else {
                    self.close_doc(ctx);
                }
                return;
            }
            Command::Undo | Command::Redo => {
                self.undo(command == Command::Redo);
                return;
            }
            Command::Open(path) => {
                self.open_path(&path);
                return;
            }
            Command::OpenDialog => {
                if self.picking.is_some() {
                    self.show(Level::Info, "The file dialog is already open".into());
                } else {
                    self.dialog_requested = true;
                    ctx.request_repaint();
                }
                return;
            }
            Command::WriteConfig => {
                self.write_config();
                return;
            }
            Command::Unlock => {
                self.unlock();
                return;
            }
            Command::Set(arg) => {
                self.set_setting(ctx, &arg);
                return;
            }
            Command::Export { path, cite: false } => {
                self.start_export(path.as_deref(), None);
                return;
            }
            Command::Export { path, cite: true } => {
                self.ask_citation(path);
                return;
            }
            Command::Version => {
                let v = self.version.clone();
                self.show(Level::Info, v);
                return;
            }
            Command::DebugToggle => {
                self.debug = !self.debug;
                return;
            }
            Command::HintCaret => {
                self.start_hints(Purpose::Caret);
                return;
            }
            Command::HintSelect => {
                self.start_hints(Purpose::SelectStart);
                return;
            }
            Command::HintVisual => {
                self.start_hints(Purpose::Visual);
                return;
            }
            Command::HintVisualLine => {
                self.start_hints(Purpose::VisualLine);
                return;
            }
            Command::HintVisualBlock => {
                self.start_hints(Purpose::VisualBlock);
                return;
            }
            Command::HintAnnot => {
                self.annot_hints();
                return;
            }
            Command::HintLinks => {
                self.link_hints();
                return;
            }
            Command::Help | Command::HelpPage => {
                self.show_help(command == Command::HelpPage);
                return;
            }
            Command::Motion(m) => {
                self.move_caret(m, n);
                return;
            }
            Command::VisualChar => {
                self.visual(SelKind::Char);
                return;
            }
            Command::VisualLine => {
                self.visual(SelKind::Line);
                return;
            }
            Command::VisualBlock => {
                self.visual(SelKind::Block);
                return;
            }
            Command::VisualSwap => {
                if let Some(sel) = &mut self.selection {
                    sel.swap();
                    let head = sel.head;
                    self.set_caret(head);
                }
                return;
            }
            Command::Copy => {
                self.copy_selection(ctx);
                return;
            }
            Command::SelectionSearch(engine) => {
                self.search_selection(engine.as_deref());
                return;
            }
            Command::Highlight(n) => {
                self.annotate(AnnotKind::Highlight, n);
                return;
            }
            Command::Comment => {
                self.comment_selection();
                return;
            }
            Command::Note => {
                self.new_note();
                return;
            }
            Command::AnnotList => {
                self.open_annot_list();
                return;
            }
            Command::Search => {
                let Some(open) = &self.open else { return };
                self.search_origin = Some(open.view.position());
                self.return_mode = self.mode;
                self.mode = Mode::Search;
                self.searchline.clear();
                return;
            }
            Command::SearchNext | Command::SearchPrev => {
                self.step_hit(command == Command::SearchNext, n);
                return;
            }
            Command::Outline => {
                let Some(read) = self.open.as_ref().map(|o| o.outline.is_some()) else {
                    return;
                };
                self.leave_text_modes();
                self.selected_annot = None;
                self.mode = Mode::Outline;
                if read {
                    self.show_outline();
                } else {
                    self.doc.send(Request::Outline);
                }
                return;
            }
            Command::MarkSet | Command::MarkJump => {
                if self.open.is_some() {
                    self.pending_mark = Some(command == Command::MarkSet);
                }
                return;
            }
            Command::JumpBack | Command::JumpForward => {
                let Some(open) = &mut self.open else { return };
                let here = open.view.position();
                let to = if command == Command::JumpBack {
                    open.jumps.back(here)
                } else {
                    open.jumps.forward(here)
                };
                match to {
                    Some(to) => open.view.set_position(to),
                    None => self.show(Level::Info, "No more jumps".into()),
                }
                return;
            }
            Command::Recolor => {
                self.set_recolor(!self.recolor);
                let msg = if self.recolor {
                    "Dark pages on"
                } else {
                    "Dark pages off"
                };
                self.show(Level::Info, msg.into());
                return;
            }
            Command::BoxMode => {
                self.leave_text_modes();
                self.selected_annot = None;
                let cfg = &self.config.annotation;
                let chars: Vec<char> = self.config.hints.chars.chars().collect();
                self.boxing = Some(BoxMode::new(
                    cfg.box_grid_cols,
                    cfg.box_grid_rows,
                    &dedup(chars),
                    self.last_category,
                ));
                self.mode = Mode::Box;
                return;
            }
            Command::PickCategory => {
                if self.selection.is_some() {
                    self.mode = Mode::Category;
                }
                return;
            }
            Command::Underline => {
                self.annotate(AnnotKind::Underline, self.last_category);
                return;
            }
            _ => {}
        }
        let Some(open) = &mut self.open else { return };
        let v = &mut open.view;
        let cfg = &self.config.view;
        let step = cfg.scroll_step_px * n as f32;
        let page_of = |c: u32| c as usize - 1;
        let from = v.position();
        if matches!(
            command,
            Command::PageFirst | Command::PageLast | Command::PageGoto(_)
        ) {
            open.jumps.push(from);
        }
        match command {
            Command::ScrollDown => v.scroll_by(0.0, step),
            Command::ScrollUp => v.scroll_by(0.0, -step),
            Command::ScrollLeft => v.scroll_by(-step, 0.0),
            Command::ScrollRight => v.scroll_by(step, 0.0),
            Command::HalfPageDown => v.scroll_viewports(0.5 * n as f32),
            Command::HalfPageUp => v.scroll_viewports(-0.5 * n as f32),
            Command::PageNext => v.page_step(n as isize),
            Command::PagePrev => v.page_step(-(n as isize)),
            Command::ScreenDown => (0..n).for_each(|_| v.screen_step(true)),
            Command::ScreenUp => (0..n).for_each(|_| v.screen_step(false)),
            Command::SetLayout(l) => v.set_layout(l),
            Command::LayoutCycle => v.set_layout(match v.layout() {
                Layout::Continuous => Layout::Single,
                Layout::Single => Layout::Spread,
                Layout::Spread => Layout::Continuous,
            }),
            Command::SpreadFirstAlone => v.set_first_page_alone(!v.first_page_alone()),
            Command::PageFirst => v.goto_page(count.map_or(0, page_of)),
            Command::PageLast => v.goto_page(count.map_or(usize::MAX, page_of)),
            Command::PageGoto(p) => v.goto_page(p.saturating_sub(1)),
            Command::ZoomIn => v.zoom_by(cfg.zoom_step.powi(n as i32)),
            Command::ZoomOut => v.zoom_by(cfg.zoom_step.powi(-(n as i32))),
            Command::ZoomReset => {
                let c = v.viewport();
                v.set_zoom_at(1.0, (c.0 / 2.0, 0.0));
            }
            Command::FitWidth => v.set_fit(Fit::Width),
            Command::FitPage => v.set_fit(Fit::Page),
            Command::CommandLine
            | Command::Quit
            | Command::QuitForce
            | Command::Open(_)
            | Command::OpenDialog
            | Command::Export { .. }
            | Command::WriteConfig
            | Command::Unlock
            | Command::Set(_)
            | Command::Version
            | Command::DebugToggle => {}
            Command::HintCaret
            | Command::HintSelect
            | Command::HintVisual
            | Command::HintVisualLine
            | Command::HintVisualBlock
            | Command::HintAnnot
            | Command::HintLinks
            | Command::Help
            | Command::HelpPage
            | Command::Motion(_)
            | Command::VisualChar
            | Command::VisualLine
            | Command::VisualBlock
            | Command::VisualSwap
            | Command::Copy
            | Command::SelectionSearch(_)
            | Command::Highlight(_)
            | Command::Underline
            | Command::PickCategory
            | Command::Save
            | Command::SaveForce
            | Command::Reload
            | Command::Close
            | Command::AnnotNext
            | Command::AnnotPrev
            | Command::AnnotDelete
            | Command::AnnotRecolor(_)
            | Command::AnnotPick
            | Command::AnnotToggleType
            | Command::AnnotEdit
            | Command::Comment
            | Command::Note
            | Command::BoxMode
            | Command::AnnotList
            | Command::Recolor
            | Command::JumpBack
            | Command::JumpForward
            | Command::MarkSet
            | Command::MarkJump
            | Command::Outline
            | Command::Search
            | Command::SearchNext
            | Command::SearchPrev
            | Command::Erase
            | Command::EraseWhole
            | Command::Undo
            | Command::Redo => {}
        }
    }
}
