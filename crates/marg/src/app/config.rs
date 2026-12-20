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

    /// Reload the config if the watch saw it or its theme change.
    pub(super) fn check_config(&mut self, ctx: &egui::Context) {
        if self.config_watch.take_changed()
            && startup::stamp(&self.config_files()) != self.config_stamp
        {
            self.reload_config(ctx);
        }
    }

    /// Remember the config and theme files as they are now, and watch
    /// them (the theme file may have changed with the config).
    pub(super) fn watch_config_files(&mut self) {
        let files = self.config_files();
        self.config_stamp = startup::stamp(&files);
        self.config_watch.set(files, self.file_check_every());
    }

    /// How often the open file and the config are checked for changes;
    /// `None` when `file_check_secs` is 0 or less.
    pub(super) fn file_check_every(&self) -> Option<Duration> {
        let secs = self.config.ui.file_check_secs;
        (secs > 0.0).then(|| Duration::from_secs_f32(secs.max(0.1)))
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
                self.watch_config_files();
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
        self.watch_config_files();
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
        if self.config.ui.file_check_secs != old.ui.file_check_secs {
            self.doc
                .send(Request::CheckDiskEvery(self.file_check_every()));
        }
        warnings
    }
}
