//! Hints, the caret and Visual selections, copying and web search.

use super::*;

impl MargApp {
    /// Back to Normal mode: no caret, no selection.
    pub(super) fn leave_text_modes(&mut self) {
        self.mode = Mode::Normal;
        self.caret = None;
        self.selection = None;
    }

    pub(super) fn start_hints(&mut self, purpose: Purpose) {
        let Some(open) = &self.open else { return };
        match Hinting::start(
            purpose,
            &open.view,
            self.area,
            &open.texts,
            &self.config.hints,
        ) {
            Ok(h) => {
                if self.mode != Mode::Hint {
                    self.return_mode = self.mode;
                    self.selection_before_hints = self.selection;
                }
                self.hinting = Some(h);
                self.mode = Mode::Hint;
            }
            Err(msg) => {
                if self.mode == Mode::Hint {
                    self.cancel_hints();
                }
                self.show(Level::Info, msg.into());
            }
        }
    }

    /// `ga`: hints on the visible annotations, in reading order.
    pub(super) fn annot_hints(&mut self) {
        let Some(open) = &self.open else { return };
        let mut found: Vec<&AnnotInfo> = Vec::new();
        for page in open.view.visible_pages() {
            let Some(list) = &open.annots[page] else {
                self.show(Level::Info, "Still reading the annotations".into());
                return;
            };
            found.extend(list.iter().filter(|a| {
                a.boxes()
                    .iter()
                    .any(|&b| select::on_screen(&open.view, self.area, page, b))
            }));
        }
        if found.is_empty() {
            self.show(Level::Info, "No annotations in view".into());
            return;
        }
        found.sort_by(|a, b| {
            (a.page, a.rect.y0, a.rect.x0)
                .partial_cmp(&(b.page, b.rect.y0, b.rect.x0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let boxes = found.iter().map(|a| (a.page, a.boxes()[0])).collect();
        let ids = found.iter().map(|a| (a.page, a.xref)).collect();
        let h = Hinting::boxes(Purpose::Annot(ids), boxes, &self.config.hints);
        if self.mode != Mode::Hint {
            self.return_mode = self.mode;
            self.selection_before_hints = self.selection;
        }
        self.hinting = Some(h);
        self.mode = Mode::Hint;
    }

    pub(super) fn cancel_hints(&mut self) {
        self.hinting = None;
        self.mode = self.return_mode;
        self.selection = self.selection_before_hints.take();
    }

    pub(super) fn hint_event(&mut self, e: &Event) {
        let (Some(open), Some(h)) = (&self.open, &mut self.hinting) else {
            return;
        };
        match e {
            Event::Text(t) => {
                let picked = t
                    .chars()
                    .find_map(|c| h.push(c, &open.texts, &self.config.hints));
                if let Some(p) = picked {
                    self.hint_picked(p);
                }
            }
            Event::Key { pressed: true, .. } => match input::key_press(e).map(|k| k.code) {
                Some(KeyCode::Named(Named::Esc)) => self.cancel_hints(),
                Some(KeyCode::Named(Named::Backspace)) => {
                    h.pop();
                }
                _ => {}
            },
            _ => {}
        }
    }

    pub(super) fn hint_picked(&mut self, picked: Picked) {
        let Some(h) = self.hinting.take() else { return };
        let (page, word) = match (picked, &h.purpose) {
            (Picked::Box(i), Purpose::Annot(annots)) => {
                let (page, xref) = annots[i];
                self.leave_text_modes();
                let a = self.open.as_ref().and_then(|o| {
                    o.annots[page]
                        .as_ref()
                        .and_then(|l| l.iter().find(|a| a.xref == xref))
                        .cloned()
                });
                self.select_annot(a.as_ref());
                return;
            }
            (Picked::Box(i), Purpose::Link(links)) => {
                self.mode = self.return_mode;
                self.selection = self.selection_before_hints.take();
                self.follow(links[i].clone());
                return;
            }
            (Picked::Word(page, word), _) => (page, word),
            (Picked::Box(_), _) => return,
        };
        let start = TextPos::new(page, word.start);
        let end = TextPos::new(page, word.end - 1);
        match h.purpose {
            Purpose::Caret => {
                self.selection = None;
                self.set_caret(start);
                self.mode = Mode::Caret;
            }
            Purpose::SelectStart => {
                // Show the first word while the second is picked.
                self.selection = Some(Selection::new(start, end));
                self.start_hints(Purpose::SelectEnd(start, end));
            }
            Purpose::SelectEnd(s, e) => {
                self.selection = Some(Selection::new(s.min(start), e.max(end)));
                self.set_caret(e.max(end));
                self.mode = Mode::Visual;
            }
            Purpose::Visual | Purpose::VisualBlock => {
                let kind = if matches!(h.purpose, Purpose::Visual) {
                    SelKind::Char
                } else {
                    SelKind::Block
                };
                self.selection = Some(Selection {
                    kind,
                    ..Selection::new(start, end)
                });
                self.set_caret(end);
                self.mode = Mode::Visual;
            }
            Purpose::VisualLine => {
                self.selection = Some(Selection {
                    kind: SelKind::Line,
                    ..Selection::new(start, start)
                });
                self.set_caret(start);
                self.mode = Mode::Visual;
            }
            Purpose::Annot(_) | Purpose::Link(_) => {}
        }
    }

    /// Put the caret at `pos` and load the text of the pages around it.
    pub(super) fn set_caret(&mut self, pos: TextPos) {
        let caret = Caret { pos, want_x: None };
        self.caret = Some(caret);
        if let Some(open) = &mut self.open {
            select::keep_visible(&mut open.view, &caret, &open.texts);
            open.request_text(&self.doc, pos.page.saturating_sub(1));
            open.request_text(&self.doc, pos.page + 1);
        }
    }

    pub(super) fn move_caret(&mut self, motion: Motion, count: u32) {
        let (Some(open), Some(c)) = (&self.open, self.caret) else {
            return;
        };
        let (pos, want_x) = caret::apply_n(&open.texts, c.pos, motion, c.want_x, count);
        self.set_caret(pos);
        if let Some(c) = &mut self.caret {
            c.want_x = want_x;
        }
        if let Some(sel) = &mut self.selection {
            sel.head = pos;
        }
    }

    /// `v` / `V` / `Ctrl-q`: start a selection from Caret mode, switch its
    /// kind, or end it when it already has that kind.
    pub(super) fn visual(&mut self, kind: SelKind) {
        match (self.mode, &mut self.selection) {
            (Mode::Caret, _) => {
                let Some(c) = self.caret else { return };
                self.selection = Some(Selection {
                    kind,
                    ..Selection::new(c.pos, c.pos)
                });
                self.mode = Mode::Visual;
            }
            (Mode::Visual, Some(sel)) if sel.kind == kind => {
                self.selection = None;
                self.mode = Mode::Caret;
            }
            (Mode::Visual, Some(sel)) => sel.kind = kind,
            _ => {}
        }
    }

    pub(super) fn copy_selection(&mut self, ctx: &egui::Context) {
        let (Some(open), Some(sel)) = (&self.open, &self.selection) else {
            return;
        };
        let text = sel.text(&open.texts);
        let n = text.chars().count();
        ctx.copy_text(text);
        self.show(Level::Info, format!("Copied {n} characters"));
    }

    /// Look the selected text up in the browser with a search engine
    /// (`None`: the default one).
    pub(super) fn search_selection(&mut self, engine: Option<&str>) {
        let (Some(open), Some(sel)) = (&self.open, &self.selection) else {
            return;
        };
        let name = engine.unwrap_or(lookup::DEFAULT);
        let Some(template) = self.config.search.engines.get(name) else {
            self.error(format!("No search engine {name} in [search.engines]"));
            return;
        };
        let (query, cut) = lookup::query(&sel.text(&open.texts), self.config.search.max_chars);
        if query.is_empty() {
            self.error("No text selected".into());
            return;
        }
        let url = lookup::url(template, &query);
        if let Err(e) = browser::open(&url) {
            self.error(format!("Cannot open the browser: {e}"));
            return;
        }
        const PREVIEW: usize = 40;
        let mut shown: String = query.chars().take(PREVIEW).collect();
        if query.chars().count() > PREVIEW {
            shown.push('…');
        }
        let note = if cut { " (cut)" } else { "" };
        self.show(Level::Info, format!("Searching {name}: \"{shown}\"{note}"));
    }
}
