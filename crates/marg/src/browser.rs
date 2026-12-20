//! Opening external links with the system's default program.

use std::process::{Command, Stdio};

/// Start the default program for `url` (a browser, a mail client)
/// without waiting for it.
pub fn open(url: &str) -> std::io::Result<()> {
    let mut child = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reap it when it exits.
    std::thread::spawn(move || child.wait());
    Ok(())
}
