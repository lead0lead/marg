# Files and troubleshooting

## Where marg keeps things

| | |
|---|---|
| `~/.config/marg/config.toml` | the config ([Configuration](configuration.md)) |
| `~/.local/state/marg/state.toml` | reading positions, zoom, layout, marks and recent files |
| `~/.local/state/marg/marg.log` | the log |
| `~/.local/share/marg/backups/` | copies of PDFs from before marg first changed them |

The folders follow `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and
`XDG_DATA_HOME`.

## The log

marg logs to the file above and to the terminal it was started from.
`MARG_LOG=debug marg file.pdf` logs more (`error`, `warn`, `info`,
`debug`, `trace`); `MARG_TIMING=1` logs how long the start took.

## Common questions

**Dropping a PDF on the window does nothing.** On Wayland, the windowing
library marg uses does not support drag and drop yet. It works under
XWayland, and `O` opens the file dialog.

**The file dialog is a plain GTK one.** marg asks the desktop's file
picker through xdg-desktop-portal (GNOME, KDE, COSMIC); without a portal
it falls back to zenity.

**"File changed on disk".** Another program changed the PDF while marg
had unsaved changes. `:w!` saves marg's version, `:e!` reloads the file
from disk and drops marg's changes. See [Saving and backups](saving.md).

**A file opens read-only (`[RO]`).** Its permissions forbid
annotations. `:unlock` allows annotating it until it is closed.

**I want my original file back.** It is in
`~/.local/share/marg/backups/`, saved before marg first changed it.

**Hints say "Text is still loading" or "no text on this page".** The
first appears for a moment on large pages. The second means the page is
a scan without a text layer; use a box (`b`) to mark it.

**Something else.** Look at the log, and please
[open an issue](https://github.com/lead0lead/marg/issues) with what you
did, what happened and the relevant lines of the log.
