//! Watching the config and theme files without waking the window: a small
//! thread compares their modification times and sizes every interval and
//! asks for a repaint only when they changed.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

use crate::startup;

struct Watched {
    files: Vec<PathBuf>,
    /// `None`: not watching for now.
    every: Option<Duration>,
}

pub struct ConfigWatch {
    watched: Arc<Mutex<Watched>>,
    changed: Arc<AtomicBool>,
}

impl ConfigWatch {
    /// Start watching `files`; the thread ends when the watch is dropped.
    pub fn spawn(ctx: egui::Context, files: Vec<PathBuf>, every: Option<Duration>) -> Self {
        let mut last = startup::stamp(&files);
        let watched = Arc::new(Mutex::new(Watched { files, every }));
        let changed = Arc::new(AtomicBool::new(false));
        let (w, c) = (Arc::downgrade(&watched), changed.clone());
        let spawned = std::thread::Builder::new()
            .name("marg-config-watch".into())
            .spawn(move || {
                loop {
                    let Some(watched) = w.upgrade() else { return };
                    let every = watched.lock().ok().and_then(|w| w.every);
                    drop(watched);
                    let Some(every) = every else {
                        // Off: look again later whether it was turned on.
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    };
                    std::thread::sleep(every);
                    let Some(watched) = w.upgrade() else { return };
                    let files = watched.lock().map(|w| w.files.clone()).unwrap_or_default();
                    drop(watched);
                    let stamp = startup::stamp(&files);
                    if stamp != last {
                        last = stamp;
                        c.store(true, Ordering::Relaxed);
                        ctx.request_repaint();
                    }
                }
            });
        if let Err(e) = spawned {
            log::error!("cannot watch the config: {e}");
        }
        Self { watched, changed }
    }

    /// Watch other files (the theme changed) or at another interval.
    pub fn set(&self, files: Vec<PathBuf>, every: Option<Duration>) {
        if let Ok(mut w) = self.watched.lock() {
            *w = Watched { files, every };
        }
    }

    /// Whether the files changed since the last call.
    pub fn take_changed(&self) -> bool {
        self.changed.swap(false, Ordering::Relaxed)
    }
}
