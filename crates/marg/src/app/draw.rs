//! Drawing the status bar, tooltips and overlays.

use super::*;

impl MargApp {
    /// The comment of the annotation under the mouse, else of the selected
    /// one, next to it. Not while editing or picking hints.
    pub(super) fn comment_tooltip(&self, ctx: &egui::Context, area: egui::Rect, screen_h: f32) {
        if !matches!(self.mode, Mode::Normal | Mode::Caret | Mode::Visual) {
            return;
        }
        let Some(open) = &self.open else { return };
        let hovered = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| area.contains(*p))
            .and_then(|p| self.annot_at_screen(p))
            .filter(|a| a.contents.is_some());
        let Some(a) = hovered.or_else(|| self.selected_info().cloned()) else {
            return;
        };
        let Some(text) = &a.contents else { return };
        let anchor = select::screen_rect(&open.view, area, a.page, a.rect);
        let ui_cfg = &self.config.ui;
        comment::tooltip(
            ctx,
            &self.theme,
            text,
            anchor,
            area,
            ui_cfg.comment_width_px,
            ui_cfg.comment_max_height * screen_h,
        );
    }

    /// The text of one status bar part (empty: left out).
    pub(super) fn status_part(&self, part: StatusPart) -> String {
        let open = self.open.as_ref().filter(|_| self.mode != Mode::Recent);
        match (part, open) {
            (StatusPart::Mode, _) => self.mode.label().into(),
            (StatusPart::Search, Some(open)) => match &open.search {
                None => String::new(),
                Some(s) if s.hits.is_empty() => if s.done { "no hits" } else { "searching" }.into(),
                Some(s) => format!(
                    "hit {}/{}{}",
                    s.current.map_or("-".into(), |c| (c + 1).to_string()),
                    s.hits.len(),
                    if s.done { "" } else { "+" }
                ),
            },
            (StatusPart::Keys, _) => {
                if let Some(set) = self.pending_mark {
                    if set { "m" } else { "'" }.into()
                } else if let Some(h) = self.hinting.as_ref().filter(|h| !h.typed().is_empty()) {
                    h.typed().into()
                } else if let Some(b) = self.boxing.as_ref().filter(|b| !b.typed().is_empty()) {
                    b.typed().into()
                } else if self.matcher.is_pending() {
                    self.matcher.pending_text()
                } else {
                    String::new()
                }
            }
            (_, None) => String::new(),
            (StatusPart::File, Some(open)) => {
                match open.read_only(self.config.annotation.ignore_permissions) {
                    Some(_) => format!("{} [RO]", open.file_name),
                    None => open.file_name.clone(),
                }
            }
            (StatusPart::Page, Some(open)) => {
                let v = &open.view;
                let pages = v.current_pages();
                let count = v.page_count();
                let span = |f: &dyn Fn(usize) -> String| {
                    let last = pages.end - 1;
                    if last > pages.start {
                        format!("{}–{}", f(pages.start), f(last))
                    } else {
                        f(pages.start)
                    }
                };
                let number = span(&|p| (p + 1).to_string());
                match &open.info.labels {
                    Some(labels) if pages.clone().any(|p| labels[p] != (p + 1).to_string()) => {
                        format!("{} ({number}/{count})", span(&|p| labels[p].clone()))
                    }
                    _ => format!("{number}/{count}"),
                }
            }
            (StatusPart::Zoom, Some(open)) => format!("{:.0}%", open.view.zoom() * 100.0),
            (StatusPart::Layout, Some(open)) => match open.view.layout() {
                Layout::Continuous => "continuous".into(),
                Layout::Single => "single".into(),
                Layout::Spread => "spread".into(),
            },
            (StatusPart::Unsaved, Some(open)) => {
                if open.unsaved() {
                    "●".into()
                } else {
                    String::new()
                }
            }
        }
    }

    pub(super) fn status_left(&self) -> String {
        let sep = &self.config.statusbar.separator;
        status_line(&self.status_parts.0, sep, |p| self.status_part(p))
    }

    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        let th = &self.theme;
        let text = |s: &str, c: Color32| egui::RichText::new(s).monospace().color(c);
        ui.horizontal_centered(|ui| {
            if let Some((sign, edit)) = match self.mode {
                Mode::Command => Some((":", &self.cmdline)),
                Mode::Search => Some(("/", &self.searchline)),
                _ => None,
            } {
                prompt::show(ui, sign, edit.text(), edit.cursor(), th.statusbar_fg);
            } else if self.mode == Mode::Password {
                let name = self
                    .opening
                    .as_ref()
                    .and_then(|(p, _)| p.file_name())
                    .unwrap_or_default()
                    .to_string_lossy();
                let dots = "•".repeat(self.passline.text().chars().count());
                let prefix = format!("Password for {name}: ");
                prompt::show(ui, &prefix, &dots, self.passline.cursor(), th.statusbar_fg);
            } else if self.mode == Mode::Cite {
                let asking_year = self.citing.as_ref().is_some_and(|c| c.author.is_some());
                let prefix = if asking_year { "Year: " } else { "Author: " };
                let (text, cursor) = (self.citeline.text(), self.citeline.cursor());
                prompt::show(ui, prefix, text, cursor, th.statusbar_fg);
            } else {
                let left = if matches!(self.mode, Mode::Category | Mode::Recolor) {
                    self.category_prompt()
                } else if self.mode == Mode::Box {
                    self.box_prompt()
                } else if let Some(url) = self
                    .pending_url
                    .as_ref()
                    .filter(|_| self.mode == Mode::Confirm)
                {
                    format!("Open {url} ?  y: yes  any other key: no")
                } else {
                    self.status_left()
                };
                ui.label(text(&left, th.statusbar_fg));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let editing = self.editor.as_ref().filter(|_| self.mode == Mode::Insert);
                if let Some(ed) =
                    editing.filter(|_| self.message.as_ref().is_none_or(|m| m.level == Level::Info))
                {
                    ui.label(text(ed.status(), th.statusbar_fg));
                } else if let Some(m) = &self.message {
                    let color = match m.level {
                        Level::Info => th.statusbar_fg,
                        Level::Warn => th.statusbar_warn,
                        Level::Error => th.statusbar_error,
                    };
                    ui.add(egui::Label::new(text(&m.text, color)).truncate());
                } else {
                    let sep = &self.config.statusbar.separator;
                    let right = status_line(&self.status_parts.1, sep, |p| self.status_part(p));
                    ui.label(text(&right, th.statusbar_fg));
                }
            });
        });
    }

    /// Files are dragged over the window (not on Wayland).
    pub(super) fn drop_overlay(&self, ctx: &egui::Context, area: egui::Rect) {
        let th = &self.theme;
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("marg-drop"),
        ));
        painter.rect_filled(area, 0.0, th.panel_bg.gamma_multiply(0.85));
        painter.text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            "Drop to open",
            egui::FontId::proportional(self.config.fonts.size * 1.5),
            th.panel_fg,
        );
    }

    pub(super) fn debug_overlay(&self, ctx: &egui::Context) {
        let th = &self.theme;
        let mut lines = Vec::new();
        let ms = |v: Option<f32>| v.map_or("-".into(), |v| format!("{v:.1}"));
        lines.push(format!(
            "ui frame  {} ms  (p95 {} ms)",
            ms(self.frame_ms.last()),
            ms(self.frame_ms.quantile(0.95))
        ));
        lines.push(format!("render queue  {}", self.last_request.len()));
        lines.push(format!(
            "cache  {:.1} / {} MB  ({} textures)",
            self.cache.bytes() as f64 / (1024.0 * 1024.0),
            self.config.render.cache_mb,
            self.cache.len()
        ));
        if let Some(open) = &self.open {
            let v = &open.view;
            let ppp = ctx.pixels_per_point();
            lines.push(format!(
                "zoom {:.0}%  scale {:.3}  ppp {ppp}  {}",
                v.zoom() * 100.0,
                v.zoom() * ppp,
                if v.zoom() > self.config.render.tile_above_zoom {
                    "tiled"
                } else {
                    "whole pages"
                }
            ));
            for p in v.visible_pages() {
                if let Some((took, scale)) = self.last_render.get(&p) {
                    lines.push(format!(
                        "page {}  last render {:.1} ms @ {:.3}",
                        p + 1,
                        took.as_secs_f64() * 1000.0,
                        scale.get()
                    ));
                }
            }
        }
        lines.push("MuPDF warnings: on stderr (not captured yet)".into());
        egui::Area::new(egui::Id::unique("marg-debug-overlay"))
            .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(th.panel_bg)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        for l in lines {
                            ui.label(egui::RichText::new(l).monospace().color(th.panel_fg));
                        }
                    });
            });
    }
}
