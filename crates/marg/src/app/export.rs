//! Markdown export, with citations.

use super::*;

impl MargApp {
    /// `:export md [path]`: list the annotations again, then write the file once everything is read
    /// (`poll_export`). `path` may be a folder.
    pub(super) fn start_export(&mut self, path: Option<&str>, cite: Option<(String, String)>) {
        let Some(open) = &mut self.open else {
            self.error("No file open".into());
            return;
        };
        let pdf = &open.info.path;
        let default_name = || {
            let stem = pdf.file_stem().unwrap_or_default().to_string_lossy();
            format!("{stem}.notes.md")
        };
        let path = match path {
            None => pdf.with_file_name(default_name()),
            Some(p) => {
                let p = complete::expand_tilde(p);
                if p.is_dir() {
                    p.join(default_name())
                } else {
                    p
                }
            }
        };
        // Edits are applied as they arrive and listings answered later, so
        // listing every page again includes every edit sent so far. Idle:
        // renders go first.
        let pages: Vec<usize> = (0..open.annots.len()).collect();
        let relist = pages.iter().copied().collect();
        self.doc.send(Request::Annots {
            pages,
            urgent: false,
        });
        open.export = Some(PendingExport { path, relist, cite });
        self.show(Level::Info, "Exporting…".into());
        self.poll_export();
    }

    /// `:export md cite [path]`: ask for the author, prefilled with the
    /// last answer for this file or the metadata.
    pub(super) fn ask_citation(&mut self, path: Option<String>) {
        let Some(open) = &self.open else {
            self.error("No file open".into());
            return;
        };
        let author = match &open.cited {
            Some((a, _)) => a.clone(),
            None => open.info.author.clone().unwrap_or_default(),
        };
        self.citeline.set(author.trim());
        self.citing = Some(Citing { path, author: None });
        self.return_mode = self.mode;
        self.mode = Mode::Cite;
    }

    /// A key in the author and year prompt: Enter takes the author, then
    /// the year and exports; Esc does not export.
    pub(super) fn cite_event(&mut self, e: &Event) {
        match e {
            Event::Text(t) => self.citeline.insert(t),
            Event::Paste(t) => self.citeline.paste(t),
            Event::Key { pressed: true, .. } => {
                let Some(k) = input::key_press(e) else { return };
                match k.code {
                    KeyCode::Named(Named::Esc) => {
                        self.citing = None;
                        self.citeline.clear();
                        self.mode = self.return_mode;
                        self.show(Level::Info, "Not exported".into());
                    }
                    KeyCode::Named(Named::Enter) => self.cite_enter(),
                    KeyCode::Named(Named::Backspace) => self.citeline.backspace(),
                    KeyCode::Named(Named::Delete) => self.citeline.delete(),
                    KeyCode::Named(Named::Left) => self.citeline.left(),
                    KeyCode::Named(Named::Right) => self.citeline.right(),
                    KeyCode::Named(Named::Home) => self.citeline.home(),
                    KeyCode::Named(Named::End) => self.citeline.end(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    pub(super) fn cite_enter(&mut self) {
        let typed = self.citeline.text().trim().to_string();
        self.citeline.clear();
        let (Some(c), Some(open)) = (&mut self.citing, &mut self.open) else {
            self.citing = None;
            self.mode = self.return_mode;
            return;
        };
        if c.author.is_none() {
            let year = match &open.cited {
                Some((_, y)) => y.clone(),
                None => open
                    .info
                    .created
                    .as_deref()
                    .and_then(marg_core::export::year)
                    .unwrap_or_default(),
            };
            c.author = Some(typed);
            self.citeline.set(&year);
            return;
        }
        let Some(Citing { path, author }) = self.citing.take() else {
            return;
        };
        let author = author.unwrap_or_default();
        open.cited = Some((author.clone(), typed.clone()));
        self.mode = self.return_mode;
        // No author: page numbers, as without `cite`.
        let cite = (!author.is_empty()).then_some((author, typed));
        self.start_export(path.as_deref(), cite);
    }

    /// Write the pending export once the annotations of every page and the
    /// text of every annotated page are read (or failed).
    pub(super) fn poll_export(&mut self) {
        let Some(open) = &mut self.open else { return };
        let Some(x) = &open.export else { return };
        if !x.relist.is_empty() {
            return;
        }
        let annotated: Vec<usize> = (0..open.annots.len())
            .filter(|&p| open.annots[p].as_ref().is_some_and(|a| !a.is_empty()))
            .collect();
        let mut waiting = false;
        for &p in &annotated {
            if open.texts[p].is_none() && !open.text_failed.contains(&p) {
                open.request_text(&self.doc, p);
                waiting = true;
            }
        }
        if waiting {
            return;
        }
        let Some(x) = open.export.take() else { return };
        let all: Vec<AnnotInfo> = open.annots.iter().flatten().flatten().cloned().collect();
        let cats: Vec<_> = self
            .config
            .categories
            .iter()
            .map(|c| (c.name.as_str(), parse_color(&c.color)))
            .collect();
        let entries = marg_core::annotlist::entries(&all, &open.texts, &cats);
        let names: Vec<&str> = cats.iter().map(|c| c.0).collect();
        let md = marg_core::export::markdown(
            &marg_core::export::Export {
                file_name: &open.file_name,
                title: open.info.title.as_deref(),
                date: &marg_core::export::date(statefile::now_secs()),
                labels: open.info.labels.as_deref(),
                categories: &names,
                cite: x
                    .cite
                    .as_ref()
                    .map(|(author, year)| marg_core::export::Cite {
                        template: &self.config.export.citation,
                        author,
                        year,
                    }),
            },
            &entries,
        );
        let unread = annotated
            .iter()
            .filter(|p| open.text_failed.contains(p))
            .count()
            + open.annots_failed.len();
        // Full path (a relative one made absolute), with the home directory as `~`.
        let shown = complete::tilde(&std::path::absolute(&x.path).unwrap_or(x.path.clone()));
        match std::fs::write(&x.path, md) {
            Ok(()) if unread > 0 => self.show(
                Level::Warn,
                format!(
                    "Exported {} annotations to {shown}; {unread} pages could not be read",
                    entries.len()
                ),
            ),
            Ok(()) => self.show(
                Level::Info,
                format!("Exported {} annotations to {shown}", entries.len()),
            ),
            Err(e) => self.error(format!("Export failed: {}: {e}", x.path.display())),
        }
    }
}
