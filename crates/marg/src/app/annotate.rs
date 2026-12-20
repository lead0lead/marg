//! Creating, changing, deleting and listing annotations; undo.

use super::*;

impl MargApp {
    /// `A`: open the annotation list; asks for the text of annotated
    /// pages that do not have it yet.
    pub(super) fn open_annot_list(&mut self) {
        let Some(open) = &mut self.open else { return };
        let pages: Vec<usize> = open
            .annots
            .iter()
            .enumerate()
            .filter(|(_, a)| a.as_ref().is_some_and(|a| !a.is_empty()))
            .map(|(p, _)| p)
            .collect();
        for p in pages {
            open.request_text(&self.doc, p);
        }
        self.leave_text_modes();
        self.annot_list = Some(AnnotList::new());
        self.mode = Mode::Annots;
    }

    /// Rebuild the rows of the annotation list if they changed.
    pub(super) fn refresh_annot_list(&mut self) {
        let Some(list) = self.annot_list.as_mut().filter(|l| l.dirty) else {
            return;
        };
        let Some(open) = &self.open else { return };
        let all: Vec<AnnotInfo> = open.annots.iter().flatten().flatten().cloned().collect();
        let cats: Vec<_> = self
            .config
            .categories
            .iter()
            .map(|c| (c.name.as_str(), parse_color(&c.color)))
            .collect();
        list.set_entries(marg_core::annotlist::entries(&all, &open.texts, &cats));
    }

    /// A key in the annotation list.
    pub(super) fn annot_list_event(&mut self, e: &Event) {
        let Some(list) = &mut self.annot_list else {
            self.mode = Mode::Normal;
            return;
        };
        let find = |s: &Self, page: usize, xref: i32| {
            s.open.as_ref().and_then(|o| {
                o.annots[page]
                    .as_ref()
                    .and_then(|l| l.iter().find(|a| a.xref == xref))
                    .cloned()
            })
        };
        match list.event(e, self.config.categories.len().min(9)) {
            annotlist::Action::None => {}
            annotlist::Action::Close => {
                self.annot_list = None;
                self.mode = Mode::Normal;
            }
            annotlist::Action::Jump { page, xref } => {
                self.annot_list = None;
                self.mode = Mode::Normal;
                if let Some(a) = find(self, page, xref) {
                    self.reveal_annot(&a);
                }
            }
            annotlist::Action::Edit { .. } | annotlist::Action::Delete { .. }
                if self.refuse_edit() => {}
            annotlist::Action::Edit { page, xref } => {
                self.annot_list = None;
                self.mode = Mode::Normal;
                if let Some(a) = find(self, page, xref) {
                    self.reveal_annot(&a);
                    self.edit_comment();
                }
            }
            annotlist::Action::Delete { page, xref } => {
                self.selected_annot = Some((page, xref));
                self.delete_annotation();
            }
        }
    }

    /// Highlight or underline the selection in `category` (1-based), one
    /// annotation per page, and leave Visual mode.
    /// Returns the edit tag and spec of the first annotation.
    pub(super) fn annotate(&mut self, kind: AnnotKind, category: u8) -> Option<(u64, AnnotSpec)> {
        let (Some(open), Some(sel)) = (&mut self.open, self.selection) else {
            return None;
        };
        let Some(cat) = self.config.categories.get(usize::from(category) - 1) else {
            self.error(format!("No category {category}"));
            return None;
        };
        let Some(color) = parse_color(&cat.color) else {
            let msg = format!("Bad color for category {}: {}", cat.name, cat.color);
            self.error(msg);
            return None;
        };
        let mut by_page: BTreeMap<usize, Vec<BBox>> = BTreeMap::new();
        for (page, b) in sel.rects(&open.texts) {
            by_page.entry(page).or_default().push(b);
        }
        let mut group = Vec::new();
        for (page, rects) in by_page {
            let spec = AnnotSpec {
                page,
                kind,
                rects,
                color,
                opacity: self.config.annotation.highlight_opacity,
                stroke_pt: 0.0,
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
            group.push(Created { spec, tag });
        }
        let first = group.first().map(|c| (c.tag, c.spec.clone()));
        open.undo.push(UndoOp {
            created: group,
            ..UndoOp::default()
        });
        self.last_category = category;
        self.leave_text_modes();
        first
    }

    /// Visual `c`: highlight in the last-used category, then edit the
    /// comment of its first part. The comment belongs to the same undo
    /// step; cancelling keeps the highlight.
    pub(super) fn comment_selection(&mut self) {
        let Some((tag, spec)) = self.annotate(AnnotKind::Highlight, self.last_category) else {
            return;
        };
        let anchor = spec
            .rects
            .iter()
            .copied()
            .reduce(BBox::union)
            .unwrap_or_default();
        let target = comment::Target::Created {
            page: spec.page,
            tag,
            note: false,
        };
        self.editor = Some(CommentEditor::new(target, anchor, String::new()));
        self.mode = Mode::Insert;
    }

    /// `i`: a note in the last-used category with its icon above the
    /// caret, or at the top left of the current page's visible part; the
    /// comment editor opens on it.
    pub(super) fn new_note(&mut self) {
        let Some(open) = &mut self.open else { return };
        let Some(cat) = self
            .config
            .categories
            .get(usize::from(self.last_category) - 1)
        else {
            return;
        };
        let Some(color) = parse_color(&cat.color) else {
            let msg = format!("Bad color for category {}: {}", cat.name, cat.color);
            self.error(msg);
            return;
        };
        let size = self.config.annotation.note_size_pt;
        let at_caret = self.caret.and_then(|c| {
            let t = open.texts.get(c.pos.page)?.as_ref()?;
            let b = t.chars.get(c.pos.idx)?.bbox;
            Some((c.pos.page, b.x0, (b.y0 - size).max(0.0)))
        });
        let (page, x, y) = at_caret.unwrap_or_else(|| {
            let page = open.view.current_page();
            let top = -open.view.page_rect_on_screen(page).y / open.view.zoom();
            (page, size / 2.0, top.max(0.0) + size / 2.0)
        });
        let spec = AnnotSpec {
            page,
            kind: AnnotKind::Note,
            rects: vec![BBox::new(x, y, x + size, y + size)],
            color,
            opacity: 1.0,
            stroke_pt: 0.0,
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
        self.leave_text_modes();
        let target = comment::Target::Created {
            page,
            tag,
            note: true,
        };
        self.editor = Some(CommentEditor::new(target, spec.rects[0], String::new()));
        self.mode = Mode::Insert;
    }

    /// Undo the last annotation action, or redo the last undone one.
    pub(super) fn undo(&mut self, redo: bool) {
        let Some(open) = &mut self.open else { return };
        let step = if redo {
            open.undo.redo()
        } else {
            open.undo.undo()
        };
        let Some(op) = step else {
            let msg = if redo {
                "Nothing to redo"
            } else {
                "Nothing to undo"
            };
            self.show(Level::Info, msg.into());
            return;
        };
        let mut edits = Vec::new();
        if redo {
            for &(page, xref) in &op.deleted {
                edits.push(Edit::Delete { page, xref });
            }
            for c in &op.changed {
                edits.push(Edit::Update {
                    page: c.page,
                    xref: c.xref,
                    change: c.after.clone(),
                });
            }
            // Undo needed the object numbers, so they are known here.
            for c in &op.created {
                if let Some(&xref) = open.xrefs.get(&c.tag) {
                    edits.push(Edit::Restore {
                        page: c.spec.page,
                        xref,
                    });
                }
            }
        } else {
            let created: Option<Vec<Edit>> = op
                .created
                .iter()
                .map(|c| {
                    open.xrefs.get(&c.tag).map(|&xref| Edit::Delete {
                        page: c.spec.page,
                        xref,
                    })
                })
                .collect();
            let Some(created) = created else {
                // The creation has not been confirmed yet; try again later.
                open.undo.redo();
                return;
            };
            edits.extend(created);
            for c in op.changed.iter().rev() {
                edits.push(Edit::Update {
                    page: c.page,
                    xref: c.xref,
                    change: c.before.clone(),
                });
            }
            for &(page, xref) in &op.deleted {
                edits.push(Edit::Restore { page, xref });
            }
        }
        for edit in edits {
            let tag = self.next_tag;
            self.next_tag += 1;
            self.doc.send(Request::Edit { tag, edit });
        }
        self.selected_annot = None;
        self.show(Level::Info, if redo { "Redone" } else { "Undone" }.into());
    }

    /// All annotations listed so far.
    pub(super) fn known_annots(&self) -> Vec<AnnotInfo> {
        self.open
            .as_ref()
            .map(|o| o.annots.iter().flatten().flatten().cloned().collect())
            .unwrap_or_default()
    }

    /// The category of an annotation, 1-based; `None`: Uncategorised.
    pub(super) fn category(&self, a: &AnnotInfo) -> Option<u8> {
        let cats: Vec<_> = self
            .config
            .categories
            .iter()
            .map(|c| (c.name.as_str(), parse_color(&c.color)))
            .collect();
        category_of(a, &cats).and_then(|i| u8::try_from(i + 1).ok())
    }

    pub(super) fn category_name(&self, a: &AnnotInfo) -> &str {
        self.category(a)
            .and_then(|c| self.config.categories.get(usize::from(c) - 1))
            .map_or("Uncategorised", |c| c.name.as_str())
    }

    /// Select an annotation (or none), and say what it is.
    pub(super) fn select_annot(&mut self, a: Option<&AnnotInfo>) {
        self.selected_annot = a.map(|a| (a.page, a.xref));
        let Some(a) = a else { return };
        let kind = match a.kind.as_str() {
            "Text" => "Note",
            "Square" => "Box",
            k => k,
        };
        let mut text = format!("{kind} p. {}  {}", a.page + 1, self.category_name(a));
        if let Some(c) = &a.contents {
            let c: String = c.chars().take(80).collect();
            text.push_str(&format!("  “{}”", c.replace('\n', " ")));
        }
        self.show(Level::Info, text);
    }

    /// `]a` / `[a`: the next or previous annotation in reading order, from
    /// the selected one or from the top of the view; scrolls to it.
    pub(super) fn step_annotation(&mut self, forward: bool, count: u32) {
        let Some(open) = &self.open else { return };
        let all = self.known_annots();
        let mut from = match self.selected_annot {
            Some((page, xref)) => AnnotFrom::Selected { page, xref },
            None => {
                let top = open.view.position();
                AnnotFrom::Pos {
                    page: top.page,
                    y: top.y,
                }
            }
        };
        let mut found = None;
        for _ in 0..count.max(1) {
            match step_annot(&all, from, forward) {
                Some(a) => {
                    from = AnnotFrom::Selected {
                        page: a.page,
                        xref: a.xref,
                    };
                    found = Some(a.clone());
                }
                None => break,
            }
        }
        let Some(a) = found else {
            let loading = open.annots.iter().any(|p| p.is_none());
            let msg = match (loading, forward) {
                (true, _) => "Still reading the annotations",
                (false, true) => "No more annotations below",
                (false, false) => "No more annotations above",
            };
            self.show(Level::Info, msg.into());
            return;
        };
        self.reveal_annot(&a);
    }

    /// Scroll an annotation into view (a third from the top, if it was
    /// not visible) and select it.
    pub(super) fn reveal_annot(&mut self, a: &AnnotInfo) {
        if let Some(open) = &mut self.open {
            let v = &mut open.view;
            let r = select::screen_rect(
                v,
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::from(v.viewport())),
                a.page,
                a.rect,
            );
            let (vw, vh) = v.viewport();
            if r.min.y < 0.0 || r.max.y > vh || r.max.x < 0.0 || r.min.x > vw {
                let x = r.min.x.clamp(0.0, vw);
                v.put_doc_pos_at(
                    marg_core::view::DocPos {
                        page: a.page,
                        x: a.rect.x0,
                        y: a.rect.y0,
                    },
                    x,
                    vh / 3.0,
                );
            }
        }
        self.leave_text_modes();
        self.select_annot(Some(a));
    }

    /// Visual `d`: remove highlights and underlines from the selected text.
    /// The parts of them outside the selection become new annotations with
    /// the same color, category and author (the comment stays with the first
    /// part). One undo step.
    /// With `whole` (Visual `D`), the touched annotations are deleted
    /// completely instead.
    pub(super) fn erase_selection(&mut self, whole: bool) {
        let (Some(open), Some(sel)) = (&mut self.open, self.selection) else {
            return;
        };
        let mut by_page: BTreeMap<usize, HashSet<usize>> = BTreeMap::new();
        for (page, _, r) in sel.line_parts(&open.texts) {
            by_page.entry(page).or_default().extend(r);
        }
        if by_page.keys().any(|&p| open.annots[p].is_none()) {
            self.show(Level::Info, "Still reading the annotations".into());
            return;
        }
        let mut op = UndoOp::default();
        let mut edits = Vec::new();
        for (page, selected) in &by_page {
            let (Some(list), Some(t)) = (&open.annots[*page], &open.texts[*page]) else {
                continue;
            };
            for a in list {
                let Some(kind) = annot_kind(&a.kind) else {
                    continue;
                };
                let Some(groups) = erase(a, t, selected) else {
                    continue;
                };
                op.deleted.push((*page, a.xref));
                edits.push((
                    self.next_tag,
                    Edit::Delete {
                        page: *page,
                        xref: a.xref,
                    },
                ));
                self.next_tag += 1;
                let groups = if whole { Vec::new() } else { groups };
                for (i, rects) in groups.into_iter().enumerate() {
                    let spec = AnnotSpec {
                        page: *page,
                        kind,
                        rects,
                        color: a.color.unwrap_or([0xFF, 0xD4, 0x00]),
                        opacity: a.opacity,
                        stroke_pt: 0.0,
                        subject: a.subject.clone().unwrap_or_default(),
                        author: a.author.clone().unwrap_or_else(|| self.author.clone()),
                        contents: if i == 0 { a.contents.clone() } else { None },
                    };
                    let tag = self.next_tag;
                    self.next_tag += 1;
                    open.provisional.push(Provisional {
                        tag,
                        rev: None,
                        spec: spec.clone(),
                    });
                    edits.push((tag, Edit::Create(spec.clone())));
                    op.created.push(Created { spec, tag });
                }
            }
        }
        if op.deleted.is_empty() {
            self.show(Level::Info, "Nothing highlighted in the selection".into());
            return;
        }
        let n = op.deleted.len();
        open.undo.push(op);
        for (tag, edit) in edits {
            self.doc.send(Request::Edit { tag, edit });
        }
        self.leave_text_modes();
        let what = if n == 1 { "annotation" } else { "annotations" };
        let verb = if whole { "Deleted" } else { "Erased from" };
        self.show(Level::Info, format!("{verb} {n} {what} (u to undo)"));
    }

    /// `x`: delete the selected annotation (undo puts it back).
    pub(super) fn delete_annotation(&mut self) {
        let Some((page, xref)) = self.selected_annot.take() else {
            self.show(
                Level::Info,
                "No annotation selected (]a, [a or click)".into(),
            );
            return;
        };
        let Some(open) = &mut self.open else { return };
        open.undo.push(UndoOp {
            deleted: vec![(page, xref)],
            ..UndoOp::default()
        });
        let tag = self.next_tag;
        self.next_tag += 1;
        self.doc.send(Request::Edit {
            tag,
            edit: Edit::Delete { page, xref },
        });
        self.show(Level::Info, "Deleted (u to undo)".into());
    }

    /// The selected annotation, if it is listed.
    pub(super) fn selected_info(&self) -> Option<&AnnotInfo> {
        let (page, xref) = self.selected_annot?;
        self.open.as_ref()?.annots[page]
            .as_ref()?
            .iter()
            .find(|a| a.xref == xref)
    }

    /// Change the selected annotation in place (one undo step); `change`
    /// gives the new values, and the old ones are taken from the listing.
    pub(super) fn change_annotation(&mut self, change: AnnotChange, msg: String) {
        let Some(a) = self.selected_info().cloned() else {
            self.show(
                Level::Info,
                "No annotation selected (]a, [a or click)".into(),
            );
            return;
        };
        self.change_listed(&a, change, msg);
    }

    /// Change a listed annotation in place (one undo step).
    pub(super) fn change_listed(&mut self, a: &AnnotInfo, change: AnnotChange, msg: String) {
        let before = AnnotChange {
            color: change.color.and(a.color),
            opacity: change.opacity.map(|_| a.opacity),
            subject: change
                .subject
                .as_ref()
                .map(|_| a.subject.clone().unwrap_or_default()),
            contents: change
                .contents
                .as_ref()
                .map(|_| a.contents.clone().unwrap_or_default()),
            kind: change.kind.and(annot_kind(&a.kind)),
        };
        let Some(open) = &mut self.open else { return };
        let edit = Edit::Update {
            page: a.page,
            xref: a.xref,
            change: change.clone(),
        };
        open.undo.push(UndoOp {
            changed: vec![Changed {
                page: a.page,
                xref: a.xref,
                before,
                after: change,
            }],
            ..UndoOp::default()
        });
        let tag = self.next_tag;
        self.next_tag += 1;
        self.doc.send(Request::Edit { tag, edit });
        self.show(Level::Info, msg);
    }

    /// `1`–`5` on a selected annotation: give it that category.
    pub(super) fn recolor_annotation(&mut self, category: u8) {
        let Some(cat) = self.config.categories.get(usize::from(category) - 1) else {
            self.error(format!("No category {category}"));
            return;
        };
        let Some(color) = parse_color(&cat.color) else {
            let msg = format!("Bad color for category {}: {}", cat.name, cat.color);
            self.error(msg);
            return;
        };
        let change = AnnotChange {
            color: Some(color),
            subject: Some(cat.name.clone()),
            ..AnnotChange::default()
        };
        let msg = format!("Category: {}", cat.name);
        self.change_annotation(change, msg);
    }

    /// `U` on a selected annotation: switch between highlight and underline.
    pub(super) fn toggle_annotation_type(&mut self) {
        let Some(a) = self.selected_info() else {
            self.show(Level::Info, "No annotation selected".into());
            return;
        };
        let (kind, opacity, msg) = match annot_kind(&a.kind) {
            Some(AnnotKind::Highlight) => (AnnotKind::Underline, 1.0, "Underline"),
            Some(AnnotKind::Underline) => (
                AnnotKind::Highlight,
                self.config.annotation.highlight_opacity,
                "Highlight",
            ),
            _ => {
                let msg = format!("Only highlights and underlines can switch ({})", a.kind);
                self.show(Level::Info, msg);
                return;
            }
        };
        let change = AnnotChange {
            kind: Some(kind),
            opacity: Some(opacity),
            ..AnnotChange::default()
        };
        self.change_annotation(change, msg.into());
    }

    /// `e`: edit the comment of the selected annotation.
    pub(super) fn edit_comment(&mut self) {
        let Some(a) = self.selected_info() else {
            self.show(
                Level::Info,
                "No annotation selected (]a, [a or click)".into(),
            );
            return;
        };
        let target = comment::Target::Annot {
            page: a.page,
            xref: a.xref,
        };
        let text = a.contents.clone().unwrap_or_default();
        self.editor = Some(CommentEditor::new(target, a.rect, text));
        self.mode = Mode::Insert;
    }

    /// `Ctrl-Enter` and Esc in the comment editor.
    pub(super) fn editor_keys(&mut self, ctx: &egui::Context) {
        let Some(ed) = &mut self.editor else {
            self.mode = Mode::Normal;
            return;
        };
        // Cancelling saves nothing (a new note without text is removed).
        let (text, save) = match ed.keys(ctx) {
            comment::Outcome::Editing => return,
            comment::Outcome::Cancel => (String::new(), false),
            comment::Outcome::Save(text) => (text, true),
        };
        let Some(ed) = self.editor.take() else { return };
        self.mode = Mode::Normal;
        if let comment::Target::Created {
            page,
            tag,
            note: true,
        } = ed.target
            && text.is_empty()
        {
            self.drop_new_note(page, tag);
            return;
        }
        if !save || text == ed.original() {
            return;
        }
        match ed.target {
            comment::Target::Annot { page, xref } => {
                let Some(a) = self.open.as_ref().and_then(|o| {
                    o.annots[page]
                        .as_ref()
                        .and_then(|l| l.iter().find(|a| a.xref == xref))
                        .cloned()
                }) else {
                    self.error("The annotation is gone; comment not saved".into());
                    return;
                };
                let change = AnnotChange {
                    contents: Some(text),
                    ..AnnotChange::default()
                };
                self.change_listed(&a, change, "Comment saved".into());
            }
            comment::Target::Created { page, tag, .. } => {
                // Part of the creation's undo step: redo puts the same
                // object back, comment included.
                let Some(open) = &mut self.open else { return };
                match open.xrefs.get(&tag) {
                    Some(&xref) => {
                        self.doc.send(Request::Edit {
                            tag: self.next_tag,
                            edit: comment_edit(page, xref, text),
                        });
                        self.next_tag += 1;
                    }
                    None => {
                        open.pending.insert(tag, AfterCreate::Comment(text));
                    }
                }
                self.show(Level::Info, "Comment saved".into());
            }
        }
    }

    /// A new note left without text: delete it, and forget its undo step.
    pub(super) fn drop_new_note(&mut self, page: usize, tag: u64) {
        let Some(open) = &mut self.open else { return };
        if open
            .undo
            .discard_last()
            .is_some_and(|op| !op.created.iter().any(|c| c.tag == tag))
        {
            log::warn!("dropping a new note: the last undo step was not its creation");
        }
        open.provisional.retain(|p| p.tag != tag);
        match open.xrefs.get(&tag) {
            Some(&xref) => {
                self.doc.send(Request::Edit {
                    tag: self.next_tag,
                    edit: Edit::Delete { page, xref },
                });
                self.next_tag += 1;
            }
            None => {
                open.pending.insert(tag, AfterCreate::Delete);
            }
        }
        self.show(Level::Info, "Empty note removed".into());
    }

    /// The category prompt: a digit highlights with that category, Enter
    /// with the last one, Esc goes back to the selection.
    pub(super) fn category_event(&mut self, e: &Event) {
        let Some(k) = input::key_press(e) else { return };
        match k.code {
            KeyCode::Char(c) if !k.ctrl && !k.alt => {
                let n = self.config.categories.len().min(9);
                if let Some(d) = c.to_digit(10).filter(|&d| d >= 1 && d as usize <= n) {
                    self.category_picked(d as u8);
                }
            }
            KeyCode::Named(Named::Enter) => self.category_picked(self.last_category),
            KeyCode::Named(Named::Esc) if self.mode == Mode::Recolor => self.mode = Mode::Normal,
            KeyCode::Named(Named::Esc) => self.mode = Mode::Visual,
            _ => {}
        }
    }

    /// Highlight the selection with `category`, or recolor the selected
    /// annotation.
    pub(super) fn category_picked(&mut self, category: u8) {
        if self.mode == Mode::Recolor {
            self.mode = Mode::Normal;
            self.recolor_annotation(category);
        } else {
            self.annotate(AnnotKind::Highlight, category);
        }
    }

    /// The status line of the category prompt.
    pub(super) fn category_prompt(&self) -> String {
        let mut out = String::from(if self.mode == Mode::Recolor {
            "recolor:"
        } else {
            "highlight:"
        });
        for (i, c) in self.config.categories.iter().take(9).enumerate() {
            out.push_str(&format!("  {} {}", i + 1, c.name));
        }
        if let Some(last) = self
            .config
            .categories
            .get(usize::from(self.last_category) - 1)
        {
            out.push_str(&format!("   ⏎ {}", last.name));
        }
        out
    }
}
