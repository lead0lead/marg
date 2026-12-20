//! Box mode: drawing a box annotation on a grid.

use super::*;

impl MargApp {
    /// A key or mouse event in Box mode.
    pub(super) fn box_event(&mut self, e: &Event) {
        let (Some(open), Some(b)) = (&self.open, &mut self.boxing) else {
            self.mode = Mode::Normal;
            return;
        };
        let view = &open.view;
        let cfg = &self.config.annotation;
        match e {
            Event::Text(t) => {
                for c in t.chars() {
                    if !b.adjusting() {
                        b.push(c, view);
                        continue;
                    }
                    let step = cfg.box_step_pt;
                    match c {
                        'h' => b.nudge(true, -step, 0.0, view),
                        'l' => b.nudge(true, step, 0.0, view),
                        'k' => b.nudge(true, 0.0, -step, view),
                        'j' => b.nudge(true, 0.0, step, view),
                        'H' => b.nudge(false, -step, 0.0, view),
                        'L' => b.nudge(false, step, 0.0, view),
                        'K' => b.nudge(false, 0.0, -step, view),
                        'J' => b.nudge(false, 0.0, step, view),
                        's' => {
                            b.snap_waiting = true;
                            self.snap_box();
                            return;
                        }
                        'c' => {
                            self.comment_box();
                            return;
                        }
                        _ => {
                            let n = self.config.categories.len().min(9);
                            if let Some(d) = c.to_digit(10).filter(|&d| d >= 1 && d as usize <= n) {
                                b.category = d as u8;
                            }
                        }
                    }
                }
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let fine = cfg.box_fine_step_pt;
                match key {
                    egui::Key::Escape => {
                        self.boxing = None;
                        self.mode = Mode::Normal;
                    }
                    egui::Key::Backspace if !b.adjusting() => b.pop(),
                    egui::Key::Enter if b.adjusting() => {
                        self.confirm_box();
                    }
                    // Ctrl drops the text event, so fine steps come from
                    // the key; Shift moves the top-left corner.
                    egui::Key::H | egui::Key::J | egui::Key::K | egui::Key::L
                        if modifiers.ctrl && b.adjusting() =>
                    {
                        let (dx, dy) = match key {
                            egui::Key::H => (-fine, 0.0),
                            egui::Key::L => (fine, 0.0),
                            egui::Key::K => (0.0, -fine),
                            _ => (0.0, fine),
                        };
                        b.nudge(!modifiers.shift, dx, dy, view);
                    }
                    _ => {}
                }
            }
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } => {
                if !*pressed {
                    b.drag_end();
                } else if self.area.contains(*pos) {
                    let p = *pos - self.area.min;
                    b.drag_start(view, p.x, p.y);
                }
            }
            Event::PointerMoved(pos) => {
                let p = *pos - self.area.min;
                b.drag_to(view, p.x, p.y);
            }
            _ => {}
        }
    }

    /// `s` in Box mode: snap the box to the image it overlaps most, once
    /// the page's images are known (asks for them otherwise).
    pub(super) fn snap_box(&mut self) {
        let (Some(open), Some(b)) = (&self.open, &mut self.boxing) else {
            return;
        };
        let Some(page) = b.sel.map(|s| s.page) else {
            return;
        };
        let Some(images) = &open.images[page] else {
            self.doc.send(Request::Images(page));
            return;
        };
        if !b.snap(images, &open.view) {
            self.show(Level::Info, "No image under the box".into());
        }
    }

    /// Enter in Box mode: create the box (one undo step).
    pub(super) fn confirm_box(&mut self) -> Option<(u64, AnnotSpec)> {
        let b = self.boxing.take()?;
        self.mode = Mode::Normal;
        let (Some(sel), Some(open)) = (b.sel, &mut self.open) else {
            return None;
        };
        let cat = self.config.categories.get(usize::from(b.category) - 1)?;
        let Some(color) = parse_color(&cat.color) else {
            let msg = format!("Bad color for category {}: {}", cat.name, cat.color);
            self.error(msg);
            return None;
        };
        let spec = AnnotSpec {
            page: sel.page,
            kind: AnnotKind::Box,
            rects: vec![sel.rect],
            color,
            opacity: 1.0,
            stroke_pt: self.config.annotation.box_stroke_pt,
            subject: cat.name.clone(),
            author: self.author.clone(),
            contents: None,
        };
        let tag = self.next_tag;
        self.next_tag += 1;
        open.provisional.push(Provisional {
            tag,
            rev: None,
            spec: spec.clone(),
        });
        self.doc.send(Request::Edit {
            tag,
            edit: Edit::Create(spec.clone()),
        });
        open.undo.push(UndoOp {
            created: vec![Created {
                spec: spec.clone(),
                tag,
            }],
            ..UndoOp::default()
        });
        self.last_category = b.category;
        self.show(Level::Info, format!("Box: {}", cat.name));
        Some((tag, spec))
    }

    /// `c` in Box mode: create the box, then the comment editor on it
    /// (Esc keeps the box, like Visual `c` keeps the highlight).
    pub(super) fn comment_box(&mut self) {
        let Some((tag, spec)) = self.confirm_box() else {
            return;
        };
        let target = comment::Target::Created {
            page: spec.page,
            tag,
            note: false,
        };
        self.editor = Some(CommentEditor::new(target, spec.rects[0], String::new()));
        self.mode = Mode::Insert;
    }

    /// The status line in Box mode.
    pub(super) fn box_prompt(&self) -> String {
        let Some(b) = &self.boxing else {
            return String::new();
        };
        if !b.adjusting() {
            return "BOX  type a cell for the first corner, then the second (or drag)".into();
        }
        let name = self
            .config
            .categories
            .get(usize::from(b.category) - 1)
            .map_or("", |c| c.name.as_str());
        format!(
            "BOX  {name}  hjkl/HJKL corners (Ctrl: fine)  s snap  1-5 category  ⏎ save  Esc cancel"
        )
    }
}
