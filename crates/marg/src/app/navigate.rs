//! Outline, help page, links and dark pages.

use super::*;

impl MargApp {
    /// Open the outline overlay once the outline is read.
    pub(super) fn show_outline(&mut self) {
        let Some(open) = &self.open else { return };
        let toc = open.outline.clone().unwrap_or_default();
        if toc.is_empty() {
            self.mode = Mode::Normal;
            self.show(Level::Info, "This PDF has no outline".into());
            return;
        }
        self.outline_list = Some(OutlineList::new(toc, open.view.current_page()));
    }

    /// A key in the outline.
    pub(super) fn outline_event(&mut self, e: &Event) {
        let Some(list) = &mut self.outline_list else {
            // Still reading the outline: Esc gives up.
            if input::key_press(e) == Some(KeyPress::named(Named::Esc)) {
                self.mode = Mode::Normal;
            }
            return;
        };
        match list.event(e) {
            outline::Action::None => {}
            outline::Action::Close => {
                self.outline_list = None;
                self.mode = Mode::Normal;
            }
            outline::Action::Jump(dest) => {
                self.outline_list = None;
                self.mode = Mode::Normal;
                self.jump_to(dest);
            }
        }
    }

    /// Go to a link or outline destination, as a jump.
    pub(super) fn jump_to(&mut self, dest: Dest) {
        let Some(open) = &mut self.open else { return };
        if dest.page >= open.view.page_count() {
            return;
        }
        open.jumps.push(open.view.position());
        open.view.set_position(DocPos {
            page: dest.page,
            x: dest.x.unwrap_or(0.0),
            y: dest.y.unwrap_or(0.0),
        });
    }

    /// Dark pages on or off; the visible pages are rendered again.
    pub(super) fn set_recolor(&mut self, on: bool) {
        self.recolor = on;
        let rgb = |c: marg_core::theme::Rgba| [c.0[0], c.0[1], c.0[2]];
        let colors = &self.config.colors;
        self.cache.set_recolor(on.then(|| Recolor {
            fg: rgb(colors.recolor_fg),
            bg: rgb(colors.recolor_bg),
        }));
    }

    /// `?`: the keys of the current mode; `:help` (`page`): everything.
    pub(super) fn show_help(&mut self, page: bool) {
        let view = if page {
            let names: Vec<String> = self
                .config
                .categories
                .iter()
                .map(|c| c.name.clone())
                .collect();
            let maps = help::Maps {
                normal: &self.keymap,
                caret: &self.caret_map,
                visual: &self.visual_map,
                annot: &self.annot_map,
            };
            HelpView::new("marg help".into(), help::page(&maps, &names))
        } else {
            let (title, map) = match self.mode {
                Mode::Caret => ("Caret mode keys", &self.caret_map),
                Mode::Visual => ("Visual mode keys", &self.visual_map),
                Mode::Normal if self.selected_annot.is_some() => {
                    ("Keys with an annotation selected", &self.annot_map)
                }
                _ => ("Normal mode keys", &self.keymap),
            };
            let mut lines = help::section("", map, None);
            lines.push(help::HelpLine::Text(
                ":help shows every mode, the : commands and more.".into(),
            ));
            HelpView::new(title.into(), lines)
        };
        if self.mode != Mode::Help {
            self.return_mode = self.mode;
        }
        self.help = Some((view, page));
        self.mode = Mode::Help;
    }

    /// `gl`: hints on the visible links.
    pub(super) fn link_hints(&mut self) {
        let Some(open) = &self.open else { return };
        let mut found: Vec<(usize, Link)> = Vec::new();
        for page in open.view.visible_pages() {
            let Some(list) = &open.links[page] else {
                self.show(Level::Info, "Still reading the links".into());
                return;
            };
            found.extend(
                list.iter()
                    .filter(|l| select::on_screen(&open.view, self.area, page, l.rect))
                    .map(|l| (page, l.clone())),
            );
        }
        if found.is_empty() {
            self.show(Level::Info, "No links in view".into());
            return;
        }
        found.sort_by(|(pa, a), (pb, b)| {
            (pa, a.rect.y0, a.rect.x0)
                .partial_cmp(&(pb, b.rect.y0, b.rect.x0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let boxes = found.iter().map(|(p, l)| (*p, l.rect)).collect();
        let links = found.into_iter().map(|(_, l)| l).collect();
        let h = Hinting::boxes(Purpose::Link(links), boxes, &self.config.hints);
        if self.mode != Mode::Hint {
            self.return_mode = self.mode;
            self.selection_before_hints = self.selection;
        }
        self.hinting = Some(h);
        self.mode = Mode::Hint;
    }

    /// Follow a link: jump to its destination, or ask before opening an
    /// external one.
    pub(super) fn follow(&mut self, link: Link) {
        match link.target {
            LinkTarget::Page(dest) => self.jump_to(dest),
            LinkTarget::Uri(url) => {
                self.return_mode = self.mode;
                self.pending_url = Some(url);
                self.mode = Mode::Confirm;
            }
        }
    }
}
