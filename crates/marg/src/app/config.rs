//! Writing, watching and reloading the config; :set.

use super::*;

impl MargApp {
    /// `:config`: write the commented default config, unless a config
    /// file exists.
    pub(super) fn write_config(&mut self) {
        let Some(path) = self.config_path.clone() else {
            self.error("No config folder on this system".into());
            return;
        };
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let mut f = std::fs::File::create_new(&path)?;
            std::io::Write::write_all(&mut f, marg_core::default_config::text().as_bytes())
        };
        match write() {
            Ok(()) => self.show(Level::Info, format!("Wrote {}", complete::tilde(&path))),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => self.show(
                Level::Info,
                format!("{} exists; not changed", complete::tilde(&path)),
            ),
            Err(e) => self.error(format!("Cannot write {}: {e}", complete::tilde(&path))),
        }
    }

    /// The files the config comes from: the config and its theme.
    pub(super) fn config_files(&self) -> Vec<PathBuf> {
        let Some(path) = &self.config_path else {
            return Vec::new();
        };
        let mut files = vec![path.clone()];
        files.extend(startup::theme_file(path, &self.config));
        files
    }

    /// Every `ui.file_check_secs`: reload the config if it or its theme
    /// changed.
    pub(super) fn check_config(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if now >= self.next_config_check {
            self.next_config_check =
                now + Duration::from_secs_f32(self.config.ui.file_check_secs.max(0.1));
            let stamp = startup::stamp(&self.config_files());
            if stamp != self.config_stamp {
                self.reload_config(ctx);
            }
        }
        ctx.request_repaint_after(self.next_config_check - now);
    }

    /// Read the config again. A broken file keeps the current config.
    /// Settings used when a file opens (`[view]` layout and size values,
    /// `jump_history`, `undo_steps`) apply to the next file; `cache_mb` on
    /// the next start.
    pub(super) fn reload_config(&mut self, ctx: &egui::Context) {
        let Some(path) = self.config_path.clone() else {
            return;
        };
        let result = startup::read_config(&path);
        // The theme may have changed with the config.
        let (mut config, mut problems) = match result {
            Ok(c) => c,
            Err(e) => {
                self.config_stamp = startup::stamp(&self.config_files());
                self.error(format!("Config not reloaded: {e}"));
                return;
            }
        };
        for (name, value) in &self.session_sets {
            match config.set(name, value) {
                Ok((c, _)) => config = c,
                Err(e) => problems.push(format!(":set {e}")),
            }
        }
        let old = std::mem::replace(&mut self.config, config);
        self.config_stamp = startup::stamp(&self.config_files());
        let warnings = self.apply_config(ctx, &old, &mut problems);
        for p in &problems {
            log::error!("{p}");
        }
        for w in &warnings {
            log::warn!("{w}");
        }
        log::info!("config reloaded");
        if let Some(p) = problems.first() {
            self.show(Level::Error, p.clone());
        } else if let Some(w) = warnings.first() {
            self.show(Level::Warn, w.clone());
        } else {
            self.show(Level::Info, "Config reloaded".into());
        }
    }

    /// `:set name=value` (for this session) or `:set name` (show it).
    pub(super) fn set_setting(&mut self, ctx: &egui::Context, arg: &str) {
        let Some((name, value)) = arg.split_once('=') else {
            match self.config.get(arg) {
                Ok((name, value)) => self.show(Level::Info, format!("{name} = {value}")),
                Err(e) => self.error(e),
            }
            return;
        };
        let (config, name) = match self.config.set(name, value.trim()) {
            Ok(c) => c,
            Err(e) => {
                self.error(e);
                return;
            }
        };
        let value = value.trim().to_string();
        self.session_sets.retain(|(n, _)| *n != name);
        self.session_sets.push((name.clone(), value));
        let old = std::mem::replace(&mut self.config, config);
        let mut problems = Vec::new();
        let warnings = self.apply_config(ctx, &old, &mut problems);
        let shown = self
            .config
            .get(&name)
            .map_or_else(|_| name.clone(), |(n, v)| format!("{n} = {v}"));
        if let Some(p) = problems.first().or(warnings.first()) {
            self.error(p.clone());
        } else {
            self.show(Level::Info, format!("{shown} (this session)"));
        }
    }

    /// Bring everything made from the config up to date after it changed
    /// from `old`. Returns keymap warnings; adds other problems.
    pub(super) fn apply_config(
        &mut self,
        ctx: &egui::Context,
        old: &Config,
        problems: &mut Vec<String>,
    ) -> Vec<String> {
        let ([keymap, caret_map, visual_map, annot_map], warnings) = build_keymaps(&self.config);
        (self.keymap, self.caret_map, self.visual_map, self.annot_map) =
            (keymap, caret_map, visual_map, annot_map);
        if self.config.keys != old.keys {
            self.matcher.reset();
        }
        let (left, right, w) = self.config.statusbar.parts();
        problems.extend(w);
        self.status_parts = (left, right);
        if self.config.fonts != old.fonts {
            // From the built-in fonts, also if the new file fails.
            ctx.set_fonts(egui::FontDefinitions::default());
            problems.extend(crate::theme::install_fonts(ctx, &self.config.fonts));
        }
        self.theme = Theme::new(&self.config.colors, &self.config.fonts);
        self.author = annotation_author(&self.config.annotation.author);
        if self.config.view.recolor != old.view.recolor {
            self.set_recolor(self.config.view.recolor);
        } else if self.recolor
            && (self.config.colors.recolor_fg, self.config.colors.recolor_bg)
                != (old.colors.recolor_fg, old.colors.recolor_bg)
        {
            self.set_recolor(true);
        }
        let (new, was) = (&self.config.view, &old.view);
        if (new.page_gap_px, new.zoom_min, new.zoom_max)
            != (was.page_gap_px, was.zoom_min, was.zoom_max)
            && let Some(open) = &mut self.open
        {
            open.view.set_spacing(new);
        }
        warnings
    }
}
