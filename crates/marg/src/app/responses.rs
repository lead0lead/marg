//! Responses from the document thread: opened files, renders, text, saves.

use super::*;

impl MargApp {
    pub(super) fn handle_responses(&mut self, ctx: &egui::Context) {
        while let Some(resp) = self.doc.try_recv() {
            if matches!(resp, Response::Annots { .. } | Response::Text { .. })
                && let Some(list) = &mut self.annot_list
            {
                list.dirty = true;
            }
            match resp {
                Response::Opened {
                    generation,
                    result,
                    took,
                } => match result {
                    Ok(info) => {
                        log::info!("opened {} in {took:?}", info.path.display());
                        if let Some(t) = &mut self.timing
                            && !t.opened
                        {
                            t.opened = true;
                            t.log(&format!("document opened (open took {took:?})"));
                        }
                        self.save_state();
                        let reloaded = std::mem::take(&mut self.reloading);
                        // A reload keeps `:unlock`.
                        let unlocked = reloaded && self.open.as_ref().is_some_and(|o| o.unlocked);
                        if reloaded {
                            self.show(Level::Info, "Reloaded from disk".into());
                        }
                        self.after_save = AfterSave::Nothing;
                        self.cache.clear();
                        self.last_request.clear();
                        self.mode = Mode::Normal;
                        self.recent = None;
                        self.caret = None;
                        self.selection = None;
                        self.hinting = None;
                        let mut doc = self.open_doc(info, generation);
                        doc.password = self.opening.take().and_then(|(_, pw)| pw);
                        doc.unlocked = unlocked;
                        if !reloaded
                            && let Some(r) =
                                doc.read_only(self.config.annotation.ignore_permissions)
                        {
                            self.show(Level::Warn, r.message().into());
                        }
                        self.selected_annot = None;
                        self.doc.send(Request::Annots {
                            pages: (0..doc.view.page_count()).collect(),
                            urgent: false,
                        });
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
                            "{} — marg",
                            doc.file_name
                        )));
                        self.open = Some(doc);
                        // Record the open now, so the recent list has it even
                        // if marg does not exit cleanly.
                        self.save_state();
                    }
                    Err(e @ (OpenError::NeedsPassword | OpenError::WrongPassword)) => {
                        self.reloading = false;
                        let Some((path, _)) = &self.opening else {
                            continue;
                        };
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        log::info!("{}: {e}", path.display());
                        if e == OpenError::WrongPassword {
                            self.show(Level::Warn, format!("Wrong password for {name}"));
                        }
                        self.passline.clear();
                        if self.mode != Mode::Password {
                            self.return_mode = self.mode;
                        }
                        self.mode = Mode::Password;
                    }
                    Err(e) => {
                        self.reloading = false;
                        self.opening = None;
                        self.error(format!("Cannot open: {e}"));
                    }
                },
                Response::Rendered {
                    generation,
                    key,
                    result,
                    took,
                } => {
                    self.received += 1;
                    let Some(open) = &self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    match result {
                        Ok(px) => {
                            log::debug!("rendered {key:?} in {took:?}");
                            self.last_render.insert(key.page, (took, key.scale));
                            self.cache.insert(ctx, key, px);
                        }
                        Err(e) => log::error!("render {key:?} failed: {e}"),
                    }
                }
                Response::Edited {
                    generation,
                    tag,
                    page,
                    rev,
                    result,
                } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    match result {
                        Ok(xref) => {
                            open.xrefs.insert(tag, xref);
                            if let Some(after) = open.pending.remove(&tag) {
                                let edit = match after {
                                    AfterCreate::Comment(text) => comment_edit(page, xref, text),
                                    AfterCreate::Delete => Edit::Delete { page, xref },
                                };
                                self.doc.send(Request::Edit {
                                    tag: self.next_tag,
                                    edit,
                                });
                                self.next_tag += 1;
                            }
                            self.doc.send(Request::Annots {
                                pages: vec![page],
                                urgent: true,
                            });
                            open.revs[page] = open.revs[page].max(rev);
                            open.edits += 1;
                            open.save_due = Some(
                                Instant::now()
                                    + Duration::from_secs_f32(self.config.annotation.autosave_secs),
                            );
                            for p in open.provisional.iter_mut().filter(|p| p.tag == tag) {
                                p.rev = Some(rev);
                            }
                        }
                        Err(e) => {
                            open.provisional.retain(|p| p.tag != tag);
                            self.error(format!("Annotation failed: {e}"));
                        }
                    }
                }
                Response::Searched {
                    generation,
                    id,
                    page,
                    hits,
                } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    let Some(s) = open.search.as_mut().filter(|s| s.id == id) else {
                        continue;
                    };
                    let at = s.hits.partition_point(|h| h.page < page);
                    if let Some(c) = s.current.as_mut().filter(|c| **c >= at) {
                        *c += hits.len();
                    }
                    let n = hits.len();
                    s.hits.splice(at..at, hits);
                    if let Some(from) = s.seek {
                        // Pages come from `from` on, then wrap around.
                        let found = if page < from.page {
                            Some(at)
                        } else {
                            s.first_from(from).filter(|&i| i >= at && i < at + n)
                        };
                        if let Some(i) = found {
                            s.seek = None;
                            s.current = Some(i);
                            let h = &s.hits[i];
                            select::reveal(&mut open.view, h.page, h.rects[0]);
                        }
                    }
                }
                Response::SearchDone { generation, id } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    let Some(s) = open.search.as_mut().filter(|s| s.id == id) else {
                        continue;
                    };
                    s.done = true;
                    if let Some(from) = s.seek.take() {
                        if s.hits.is_empty() {
                            open.view.set_position(from);
                            let msg = format!("Not found: {}", s.query);
                            self.show(Level::Info, msg);
                        } else {
                            // Only hits before the start: wrap to the first.
                            s.current = Some(0);
                            let h = &s.hits[0];
                            select::reveal(&mut open.view, h.page, h.rects[0]);
                        }
                    }
                }
                Response::Outline { generation, result } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    match result {
                        Ok(toc) => {
                            open.outline = Some(toc);
                            if self.mode == Mode::Outline {
                                self.show_outline();
                            }
                        }
                        Err(e) => {
                            if self.mode == Mode::Outline {
                                self.mode = Mode::Normal;
                            }
                            self.error(format!("Cannot read the outline: {e}"));
                        }
                    }
                }
                Response::Links {
                    generation,
                    page,
                    result,
                } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    match result {
                        Ok(links) => open.links[page] = Some(links),
                        Err(e) => {
                            log::error!("links of page {} failed: {e}", page + 1);
                            open.links[page] = Some(Vec::new());
                        }
                    }
                }
                Response::Images {
                    generation,
                    page,
                    result,
                } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    match result {
                        Ok(images) => {
                            open.images[page] = Some(images);
                            if self.boxing.as_ref().is_some_and(|b| {
                                b.snap_waiting && b.sel.is_some_and(|s| s.page == page)
                            }) {
                                self.snap_box();
                            }
                        }
                        Err(e) => self.error(format!("Cannot find the images: {e}")),
                    }
                }
                Response::DiskChanged { generation } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    if open.unsaved() {
                        open.conflict = true;
                        self.show(
                            Level::Warn,
                            "File changed on disk; :w! keeps marg's version, :e! reloads".into(),
                        );
                    } else {
                        self.reload();
                    }
                }
                Response::Saved { generation, result } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    open.saving = false;
                    let after = std::mem::replace(&mut self.after_save, AfterSave::Nothing);
                    match result {
                        Ok(_) => {
                            open.saved_edits = open.edits;
                            open.conflict = false;
                            if !open.unsaved() {
                                open.save_due = None;
                            }
                            match after {
                                AfterSave::Nothing => {}
                                AfterSave::Report => self.show(Level::Info, "Saved".into()),
                                AfterSave::Quit => {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                                }
                                AfterSave::Open(path, rest) => {
                                    self.send_open(path, None);
                                    self.open_in_new_windows(rest);
                                }
                                AfterSave::Close => self.close_doc(ctx),
                            }
                        }
                        Err(e) => {
                            let what = match after {
                                AfterSave::Quit => "Not quitting: ",
                                AfterSave::Open(..) => "Not opening the other file: ",
                                AfterSave::Close => "Not closing: ",
                                _ => "",
                            };
                            let msg = match e {
                                SaveError::ChangedOnDisk => {
                                    open.conflict = true;
                                    format!(
                                        "{what}file changed on disk; :w! keeps marg's version, :e! reloads"
                                    )
                                }
                                SaveError::Failed(e) => {
                                    open.save_due = Some(
                                        Instant::now()
                                            + Duration::from_secs_f32(
                                                self.config.annotation.autosave_secs,
                                            ),
                                    );
                                    format!("{what}save failed: {e}; will retry")
                                }
                            };
                            self.error(msg);
                        }
                    }
                }
                Response::Annots {
                    generation,
                    page,
                    result,
                } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    if let Some(x) = &mut open.export {
                        x.relist.remove(&page);
                    }
                    match result {
                        Ok(list) => {
                            if self.selected_annot.is_some_and(|(p, x)| {
                                p == page && !list.iter().any(|a| a.xref == x)
                            }) {
                                self.selected_annot = None;
                            }
                            open.annots[page] = Some(list);
                            open.annots_failed.remove(&page);
                        }
                        Err(e) => {
                            log::error!("annotations of page {} failed: {e}", page + 1);
                            open.annots_failed.insert(page);
                        }
                    }
                }
                Response::Text {
                    generation,
                    page,
                    result,
                } => {
                    let Some(open) = &mut self.open else { continue };
                    if generation != open.generation {
                        continue;
                    }
                    match result {
                        Ok(text) => open.texts[page] = Some(text),
                        Err(e) => {
                            log::error!("text of page {} failed: {e}", page + 1);
                            open.text_failed.insert(page);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn open_doc(&mut self, info: DocInfo, generation: u64) -> OpenDoc {
        let sizes: Vec<(f32, f32)> = info
            .page_sizes
            .iter()
            .map(|s| (s.width, s.height))
            .collect();
        // First page landscape: fit the page (slides); else fit the width.
        let cfg = &self.config.view;
        let (layout, fit) = if sizes[0].0 > sizes[0].1 {
            (cfg.default_layout_landscape, Fit::Page)
        } else {
            (cfg.default_layout_portrait, Fit::Width)
        };
        let viewport = self
            .open
            .as_ref()
            .map_or((800.0, 600.0), |o| o.view.viewport());
        let canonical = std::fs::canonicalize(&info.path).unwrap_or_else(|_| info.path.clone());
        let key = file_key(info.id.as_deref(), &canonical.to_string_lossy());
        let saved = self.state.files.get(&key);
        let fit = saved.map_or(fit, |f| f.fit);
        let layout = saved.map_or(layout, |f| f.layout);
        let marks = saved.map(|f| f.marks.clone()).unwrap_or_default();
        let mut view = View::new(sizes, &self.config.view, layout, fit, viewport);
        if let Some(saved) = saved {
            if saved.fit == Fit::None {
                view.set_zoom_at(saved.zoom, (0.0, 0.0));
            }
            view.set_position(saved.position);
        }
        if let Some(p) = self.start_page.take() {
            view.goto_page(p);
        }
        let file_name = info
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        OpenDoc {
            info: DocInfo {
                path: canonical,
                ..info
            },
            key,
            generation,
            file_name,
            jumps: JumpList::new(self.config.view.jump_history),
            outline: None,
            search: None,
            marks,
            texts: vec![None; view.page_count()],
            text_requested: HashSet::new(),
            revs: vec![0; view.page_count()],
            provisional: Vec::new(),
            edits: 0,
            saved_edits: 0,
            saving: false,
            save_due: None,
            conflict: false,
            undo: UndoStack::new(self.config.annotation.undo_steps),
            xrefs: HashMap::new(),
            annots: vec![None; view.page_count()],
            pending: HashMap::new(),
            images: vec![None; view.page_count()],
            password: None,
            unlocked: false,
            annots_failed: HashSet::new(),
            text_failed: HashSet::new(),
            export: None,
            cited: None,
            links: vec![None; view.page_count()],
            links_requested: HashSet::new(),
            view,
        }
    }
}
