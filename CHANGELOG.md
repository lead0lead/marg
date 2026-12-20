# Changelog

All notable changes to marg. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and marg uses
[semantic versioning](https://semver.org/): the major version changes when
something you rely on (a platform, a default key, a config setting) goes
away or changes meaning.
Versions 1.0 to 1.4 were released from an earlier, now private
repository.

## [Unreleased]

## [2.0.0] — 2026-12-20

The first public release. marg is now a Linux program, with a release
archive, a man page and a full guide.

### Changed

- **Linux only.** The Windows and macOS builds are gone; marg runs on
  Linux (X11 and Wayland).
- **Highlights moved to `g1`–`g5`** in Visual mode, so digits are counts
  there as in Caret mode (`5l` moves five characters). On a selected
  annotation, `1`–`5` still recolor. Configs that already bound
  `g1`–`g5` keep working.
- **Releases are an archive**, `marg-<version>-linux-x86_64.tar.gz`, with
  the binary, `install.sh`, a man page, the desktop entry and icons.
  It runs on distributions with glibc 2.36 or newer.
- `install.sh` installs from the archive or builds from the source tree,
  installs the man page, and has `--uninstall`.
- `[ui] file_check_secs = 0` turns the checks for file and config changes
  off (before: checked on every frame).
- The README is short; the manual moved to the guide at
  <https://lead0lead.github.io/marg/>.

### Added

- A man page, `marg(1)`.
- A one-page cheat sheet card, generated from the default keys.
- The guide: getting started, reading, selecting, annotating, saving,
  export and Zotero, all keys, configuration, example configs (including
  a German keyboard) and troubleshooting.
- `THIRD_PARTY_NOTICES.md` with the licences of everything in the binary.

### Fixed

- An idle window no longer redraws every second to check for file
  changes; it draws nothing until something happens.
- Search as you type no longer reads every page's text again on each
  keystroke. Typing a word in a 1,300-page book takes about a third of
  the work it did.
- Resizing the window does far less work: while the size changes, pages
  are drawn scaled from the last render, and rendered sharp once it
  settles (`[render] resize_settle_ms`).

## 1.4.0 — 2026-11-03

### Added

- Citations in the Markdown export: `:export md cite [path]` asks for the
  author and year (filled in from the PDF's metadata) and ends each quote
  with a citation such as `(Smith, 2024, p. 12)`, formatted by
  `[export] citation`.
- `scripts/install.sh` builds marg and installs it for the current user.
- A macOS build for Apple Silicon (dropped again in 2.0.0).

### Changed

- `c` adds or edits a comment in every mode.
- The export message shows the full path of the written file.

## 1.3.0 — 2026-11-01

### Added

- The desktop's file dialog: `O`, or `:e` without a path.
- Hints straight into a selection: `v` selects the picked word, `V` the
  picked line, and `Ctrl-q` starts a block selection (the text in a
  rectangle).
- `Enter` on a selected annotation recolors it through the category
  prompt.

## 1.2.0 — 2026-10-30

### Added

- `gs` looks the selected text up on the web; more search engines can be
  set in `[search.engines]` and bound to keys.
- Dropping PDFs on the window opens them (X11 and XWayland).
- `marg --help`.

## 1.1.0 — 2026-10-29

### Added

- The app icon.
- `Ctrl-V` pastes in the command line, search, password prompt and list
  filters.
- `:` works in the recent files list.

### Changed

- The prompt cursor is a thin line.
- Commands that need an open file say so when there is none.

## 1.0.0 — 2026-10-29

The first release: continuous, single and two-page layouts, outline,
search, marks, jump history and links; hint labels, caret and Visual
selections; highlights, underlines, comments, notes and boxes saved into
the PDF with backups of the originals; the annotation list and undo;
themes and dark pages; `:export md`; `:config` and live config reload;
encrypted and read-only files.

[Unreleased]: https://github.com/lead0lead/marg/compare/v2.0.0...main
[2.0.0]: https://github.com/lead0lead/marg/releases/tag/v2.0.0
