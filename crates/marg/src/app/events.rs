//! Keyboard and mouse input in Normal mode and the recent files list.

use super::*;

impl MargApp {
    /// Process this frame's input. `area` is the page view on screen; zoom
    /// anchors are relative to it.
    pub(super) fn handle_input(&mut self, ctx: &egui::Context, area: egui::Rect) {
        self.area = area;
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.drop_files(dropped);
        }
        let events = ctx.input(|i| i.events.clone());
        let pointer = ctx.input(|i| i.pointer.hover_pos()).map(|p| p - area.min);
        let mut skip_text = false;
        if self.mode == Mode::Insert {
            self.editor_keys(ctx);
        }
        for e in &events {
            match e {
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } => self.wheel(
                    *unit,
                    *delta,
                    input::wheel_zooms(modifiers),
                    modifiers.shift,
                    pointer,
                ),
                Event::Zoom(factor) => {
                    if let Some(open) = &mut self.open {
                        let anchor = pointer.map_or((0.0, 0.0), |p| (p.x, p.y));
                        open.view.set_zoom_at(open.view.zoom() * factor, anchor);
                    }
                }
                _ if self.mode == Mode::Command => self.cmdline_event(ctx, e),
                _ if self.mode == Mode::Search => self.search_event(e),
                _ if self.mode == Mode::Password => self.password_event(e),
                _ if self.mode == Mode::Cite => self.cite_event(e),
                _ if self.mode == Mode::Confirm => self.confirm_event(e),
                _ if self.mode == Mode::Help => {
                    if self.help.as_mut().is_none_or(|(h, _)| h.event(e)) {
                        self.help = None;
                        self.mode = self.return_mode;
                    }
                }
                _ if self.mode == Mode::Recent => self.recent_event(ctx, e),
                _ if self.mode == Mode::Hint => self.hint_event(e),
                _ if matches!(self.mode, Mode::Category | Mode::Recolor) => self.category_event(e),
                // The comment editor's text field takes the keys.
                _ if self.mode == Mode::Insert => {}
                _ if self.mode == Mode::Box => self.box_event(e),
                _ if self.mode == Mode::Annots => self.annot_list_event(e),
                _ if self.mode == Mode::Outline => self.outline_event(e),
                Event::PointerButton { .. } | Event::PointerMoved(_)
                    if matches!(self.mode, Mode::Normal | Mode::Caret | Mode::Visual) =>
                {
                    self.mouse_event(e)
                }
                Event::Text(_) if std::mem::take(&mut skip_text) => {}
                _ => {
                    if let Some(k) = input::key_press(e) {
                        // An Alt key event may be followed by its text event.
                        skip_text = k.alt && !k.ctrl;
                        self.normal_key(ctx, k);
                    }
                }
            }
        }
        self.drag_scroll(ctx, area);
        let hover = ctx.input(|i| i.pointer.hover_pos());
        if matches!(self.mode, Mode::Normal | Mode::Caret | Mode::Visual)
            && hover.is_some_and(|p| area.contains(p) && self.link_at_screen(p).is_some())
        {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if self
            .matcher
            .expire(self.now_ms(), self.config.ui.sequence_timeout_ms)
        {
            ctx.request_repaint();
        }
        if self.matcher.is_pending() {
            ctx.request_repaint_after(Duration::from_millis(self.config.ui.sequence_timeout_ms));
        }
    }

    pub(super) fn wheel(
        &mut self,
        unit: MouseWheelUnit,
        delta: egui::Vec2,
        zoom: bool,
        horizontal: bool,
        pointer: Option<egui::Vec2>,
    ) {
        log::debug!("wheel {unit:?} {delta:?} zoom={zoom}");
        let Some(open) = &mut self.open else { return };
        let v = &mut open.view;
        let step = self.config.view.scroll_step_px;
        let lines = match unit {
            MouseWheelUnit::Line => delta,
            MouseWheelUnit::Point => delta / step,
            MouseWheelUnit::Page => delta * v.viewport().1 / step,
        };
        if zoom {
            let anchor = pointer.map_or((0.0, 0.0), |p| (p.x, p.y));
            v.set_zoom_at(v.zoom() * self.config.view.zoom_step.powf(lines.y), anchor);
        } else if horizontal && lines.x == 0.0 {
            v.scroll_by(-lines.y * step, 0.0);
        } else {
            v.scroll_by(-lines.x * step, -lines.y * step);
        }
    }

    pub(super) fn recent_event(&mut self, ctx: &egui::Context, e: &Event) {
        let Some(list) = &mut self.recent else { return };
        // The command line key (`:`), so that `:e` works before any file
        // was opened, and the file dialog key.
        if !list.filtering()
            && let Some(k) = input::key_press(e)
            && let Some(c @ (Command::CommandLine | Command::OpenDialog)) =
                self.keymap.exact(&[k]).cloned()
        {
            self.run(ctx, c, None);
            return;
        }
        match list.event(e) {
            recent::Action::None => {}
            recent::Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            recent::Action::Open(path) => self.open_path(&path.to_string_lossy()),
        }
    }

    pub(super) fn normal_key(&mut self, ctx: &egui::Context, key: KeyPress) {
        let now = self.now_ms();
        let timeout = self.config.ui.sequence_timeout_ms;
        if let Some(set) = self.pending_mark.take() {
            self.mark_key(key, set);
            return;
        }
        let map = match self.mode {
            Mode::Caret => &self.caret_map,
            Mode::Visual => &self.visual_map,
            Mode::Normal if self.selected_annot.is_some() => &self.annot_map,
            _ => &self.keymap,
        };
        match self.matcher.feed(map, key, now, timeout) {
            Outcome::Run { command, count } => self.run(ctx, command, count),
            Outcome::Unbound if key == KeyPress::named(Named::Esc) => {
                if matches!(self.mode, Mode::Caret | Mode::Visual) {
                    self.leave_text_modes();
                } else if self.selected_annot.is_some() {
                    self.selected_annot = None;
                } else if let Some(open) = &mut self.open {
                    // Hide the search hits; `n` searches again.
                    open.search = None;
                }
            }
            Outcome::Pending | Outcome::Unbound | Outcome::Cancelled => {}
        }
    }

    /// The key after `m` (`set`) or `'`: a mark name `a`–`z`; anything
    /// else cancels.
    pub(super) fn mark_key(&mut self, key: KeyPress, set: bool) {
        let Some(open) = &mut self.open else { return };
        let name = match key.code {
            KeyCode::Char(c @ 'a'..='z') if !key.ctrl && !key.alt => c,
            _ => return,
        };
        let here = open.view.position();
        if set {
            open.marks.insert(name, here);
            self.save_state();
            self.show(Level::Info, format!("Mark {name} set"));
        } else if let Some(&to) = open.marks.get(&name) {
            open.jumps.push(here);
            open.view.set_position(to);
        } else {
            self.show(Level::Info, format!("No mark {name}"));
        }
    }

    /// Confirm mode: `y` opens the link, anything else does not.
    pub(super) fn confirm_event(&mut self, e: &Event) {
        let Some(k) = input::key_press(e) else { return };
        let Some(url) = self.pending_url.take() else {
            self.mode = self.return_mode;
            return;
        };
        self.mode = self.return_mode;
        if k.code == KeyCode::Char('y') && !k.ctrl && !k.alt {
            match browser::open(&url) {
                Ok(()) => self.show(Level::Info, format!("Opened {url}")),
                Err(e) => self.error(format!("Cannot open {url}: {e}")),
            }
        }
    }

    /// The link under a point of the window, if its page's links are known.
    pub(super) fn link_at_screen(&self, pos: egui::Pos2) -> Option<Link> {
        let open = self.open.as_ref()?;
        let rel = pos - self.area.min;
        let d = open.view.doc_pos_at(rel.x, rel.y);
        // `doc_pos_at` clamps to the page: check the point is on it.
        let r = open.view.page_rect_on_screen(d.page);
        if rel.x < r.x || rel.x > r.right() || rel.y < r.y || rel.y > r.bottom() {
            return None;
        }
        link_at(open.links[d.page].as_ref()?, d.x, d.y).cloned()
    }

    /// The character under a screen position, if its page's text is loaded
    /// (otherwise the text is requested).
    pub(super) fn char_at_screen(&mut self, pos: egui::Pos2) -> Option<TextPos> {
        let open = self.open.as_mut()?;
        let rel = pos - self.area.min;
        let d = open.view.doc_pos_at(rel.x, rel.y);
        open.request_text(&self.doc, d.page);
        let t = open.texts[d.page].as_ref()?;
        t.char_at(d.x, d.y).map(|i| TextPos::new(d.page, i))
    }

    /// Mouse selection: drag selects characters, a double click a word, a
    /// triple click a line. The result works like a keyboard selection.
    pub(super) fn mouse_event(&mut self, e: &Event) {
        match *e {
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                ..
            } if self.area.contains(pos) => {
                let now = Instant::now();
                let multi = Duration::from_millis(self.config.ui.multi_click_ms);
                let count = match self.last_click {
                    Some((t, p, n)) if now - t < multi && p.distance(pos) < 4.0 => n % 3 + 1,
                    _ => 1,
                };
                self.last_click = Some((now, pos, count));
                self.link_press = self.link_at_screen(pos).map(|l| (pos, l));
                if count == 1 {
                    // A click selects the annotation under it (or none).
                    let hit = self.annot_at_screen(pos);
                    self.leave_text_modes();
                    self.select_annot(hit.as_ref());
                }
                let Some(at) = self.char_at_screen(pos) else {
                    return;
                };
                match count {
                    1 => self.drag_anchor = Some(at),
                    2 => {
                        let Some(t) = self.open.as_ref().and_then(|o| o.texts[at.page].as_ref())
                        else {
                            return;
                        };
                        let word = t
                            .words(t.line_of(at.idx))
                            .into_iter()
                            .find(|w| w.contains(&at.idx));
                        if let Some(w) = word {
                            let (a, b) = (
                                TextPos::new(at.page, w.start),
                                TextPos::new(at.page, w.end - 1),
                            );
                            self.mouse_select(Selection::new(a, b));
                        }
                    }
                    _ => self.mouse_select(Selection {
                        kind: SelKind::Line,
                        ..Selection::new(at, at)
                    }),
                }
            }
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                ..
            } => {
                self.drag_anchor = None;
                // A click (not a drag) on a link follows it.
                if let Some((at, link)) = self.link_press.take()
                    && at.distance(pos) < 4.0
                    && self.selection.is_none()
                {
                    self.follow(link);
                }
            }
            Event::PointerMoved(pos) => {
                let Some(anchor) = self.drag_anchor else {
                    return;
                };
                if let Some(at) = self.char_at_screen(pos)
                    && (at != anchor || self.selection.is_some())
                {
                    self.mouse_select(Selection::new(anchor, at));
                }
            }
            _ => {}
        }
    }

    /// While a mouse selection is dragged into the top or bottom edge zone
    /// (or past it), scroll and extend the selection, every frame.
    pub(super) fn drag_scroll(&mut self, ctx: &egui::Context, area: egui::Rect) {
        let Some(anchor) = self.drag_anchor else {
            return;
        };
        let (pos, down, dt) = ctx.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_down(),
                i.stable_dt.min(0.1),
            )
        });
        let (Some(p), true) = (pos, down) else { return };
        let edge = self.config.ui.drag_scroll_edge_px;
        let over = if p.y < area.min.y + edge {
            p.y - (area.min.y + edge)
        } else if p.y > area.max.y - edge {
            p.y - (area.max.y - edge)
        } else {
            return;
        };
        let Some(open) = &mut self.open else { return };
        open.view
            .scroll_by(0.0, over * self.config.ui.drag_scroll_rate * dt);
        let inside = egui::pos2(p.x, p.y.clamp(area.min.y + 1.0, area.max.y - 1.0));
        if let Some(at) = self.char_at_screen(inside) {
            self.mouse_select(Selection::new(anchor, at));
        }
        ctx.request_repaint();
    }

    pub(super) fn mouse_select(&mut self, sel: Selection) {
        self.selected_annot = None;
        self.selection = Some(sel);
        self.caret = Some(Caret {
            pos: sel.head,
            want_x: None,
        });
        self.mode = Mode::Visual;
    }

    /// The annotation under a screen position, if any.
    pub(super) fn annot_at_screen(&self, pos: egui::Pos2) -> Option<AnnotInfo> {
        let open = self.open.as_ref()?;
        let rel = pos - self.area.min;
        let d = open.view.doc_pos_at(rel.x, rel.y);
        let list = open.annots[d.page].as_ref()?;
        annot_at(list, d.page, d.x, d.y).cloned()
    }
}
