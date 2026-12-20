//! Search: the prompt, hits and stepping through them.

use super::*;

impl MargApp {
    /// A key in the search prompt. The search runs as the query is typed;
    /// Enter keeps it, Esc goes back to where the search started.
    pub(super) fn search_event(&mut self, e: &Event) {
        match e {
            Event::Text(t) => {
                self.searchline.insert(t);
                self.search_typed();
            }
            Event::Paste(t) => {
                self.searchline.paste(t);
                self.search_typed();
            }
            Event::Key { pressed: true, .. } => {
                let Some(k) = input::key_press(e) else { return };
                match k.code {
                    KeyCode::Named(Named::Esc) => self.cancel_search(),
                    KeyCode::Named(Named::Backspace) if self.searchline.is_empty() => {
                        self.cancel_search()
                    }
                    KeyCode::Named(Named::Enter) => {
                        self.mode = self.return_mode;
                        let typed = self.searchline.submit();
                        let (Some(open), Some(origin)) = (&mut self.open, self.search_origin)
                        else {
                            return;
                        };
                        if typed.trim().is_empty() {
                            // Like vim: an empty search repeats the last one.
                            let last = self.searchline.last().unwrap_or_default();
                            if last.trim().is_empty() {
                                open.search = None;
                                return;
                            }
                            self.start_search(&last, origin);
                        }
                        if let Some(open) = &mut self.open {
                            open.jumps.push(origin);
                        }
                    }
                    KeyCode::Named(n) => {
                        match n {
                            Named::Backspace => self.searchline.backspace(),
                            Named::Delete => self.searchline.delete(),
                            Named::Left => self.searchline.left(),
                            Named::Right => self.searchline.right(),
                            Named::Home => self.searchline.home(),
                            Named::End => self.searchline.end(),
                            Named::Up => self.searchline.history_prev(),
                            Named::Down => self.searchline.history_next(),
                            _ => return,
                        }
                        self.search_typed();
                    }
                    KeyCode::Char(_) => {}
                }
            }
            _ => {}
        }
    }

    /// The search prompt changed: search for the new text.
    pub(super) fn search_typed(&mut self) {
        let (Some(open), Some(origin)) = (&mut self.open, self.search_origin) else {
            return;
        };
        let query = self.searchline.text().to_string();
        if query.trim().is_empty() {
            open.search = None;
            self.doc.send(Request::Search {
                id: 0,
                query: String::new(),
                from: 0,
            });
            open.view.set_position(origin);
            return;
        }
        if open.search.as_ref().is_some_and(|s| s.query == query) {
            return;
        }
        self.start_search(&query, origin);
    }

    /// Search for `query`; go to the first hit at or after `from`.
    pub(super) fn start_search(&mut self, query: &str, from: DocPos) {
        let Some(open) = &mut self.open else { return };
        self.next_search_id += 1;
        let id = self.next_search_id;
        self.doc.send(Request::Search {
            id,
            query: query.to_string(),
            from: from.page,
        });
        open.search = Some(SearchState {
            id,
            query: query.to_string(),
            hits: Vec::new(),
            done: false,
            current: None,
            seek: Some(from),
        });
    }

    pub(super) fn cancel_search(&mut self) {
        self.mode = self.return_mode;
        if let (Some(open), Some(origin)) = (&mut self.open, self.search_origin) {
            open.search = None;
            open.view.set_position(origin);
        }
    }

    /// `n` / `N`: the next or previous hit, from the current one if it is
    /// in view, else from the view. After Esc, `n` searches again.
    pub(super) fn step_hit(&mut self, forward: bool, count: u32) {
        let Some(open) = &mut self.open else { return };
        let Some(s) = &mut open.search else {
            match self.searchline.last().filter(|q| !q.trim().is_empty()) {
                Some(q) => {
                    let from = open.view.position();
                    open.jumps.push(from);
                    self.start_search(&q, from);
                }
                None => self.show(Level::Info, "No search".into()),
            }
            return;
        };
        if s.hits.is_empty() {
            let msg = if s.done {
                format!("Not found: {}", s.query)
            } else {
                "Still searching".into()
            };
            self.show(Level::Info, msg);
            return;
        }
        let len = s.hits.len();
        let visible = open.view.visible_pages();
        let base = s.current.filter(|&c| visible.contains(&s.hits[c].page));
        let n = count.max(1) as usize % len;
        let i = match (base, forward) {
            (Some(c), true) => (c + n) % len,
            (Some(c), false) => (c + len - n) % len,
            (None, true) => {
                let pos = open.view.position();
                (s.first_from(pos).unwrap_or(0) + n - 1) % len
            }
            (None, false) => {
                let pos = open.view.position();
                let first = s.first_from(pos).unwrap_or(len);
                (first + len - n) % len
            }
        };
        open.jumps.push(open.view.position());
        s.current = Some(i);
        s.seek = None;
        let h = &s.hits[i];
        select::reveal(&mut open.view, h.page, h.rects[0]);
    }
}
