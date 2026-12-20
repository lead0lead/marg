# Architecture

How marg is put together, for anyone reading or changing the code. The
user-facing guide is at <https://lead0lead.github.io/marg/>.

## The three crates

```
crates/
├── marg-core   pure logic: no MuPDF, no egui; unit-tested
├── marg-pdf    the MuPDF adapter and the document thread
└── marg        the eframe/egui app: window, input, drawing
```

- **marg-core** holds everything that can be decided without a PDF
  engine or a window: commands, keymaps and key matching, hint labels,
  caret motions over a page's text, search, the page layout and zoom
  maths, annotation geometry, the config and its defaults, the state
  file, the help page and the Markdown export. It works in **PDF points**
  and knows nothing about pixels. Most of marg's tests are here.
- **marg-pdf** wraps the `mupdf` crate. `document.rs` is an open PDF and
  everything done to it (render, extract text, create and change
  annotations, save, back up); `thread.rs` is the document thread that
  owns it.
- **marg** is the window. `app.rs` holds the state and the frame loop;
  the methods live in `app/` by area (`events`, `selection`, `annotate`,
  `files`, `draw`, ...). It converts points to pixels and back, and it
  never calls MuPDF.

## Threads

```
            requests (Open, Render, Text, Edit, Save, Search, ...)
  UI thread ───────────────────────────────────────────────▶ document thread
 (egui frames)  ◀─────────────────────────────────────────── (owns MuPDF)
            responses (Opened, Rendered, Text, Edited, Saved, ...)
                    + a wake-up: request a repaint

  config watch thread ── wakes the UI when the config or theme changed
```

MuPDF objects cannot leave the thread that opened the document, and
rendering a page takes tens of milliseconds, so all MuPDF work happens on
**one document thread**. The UI thread sends `Request`s over a channel
and receives `Response`s, and the document thread wakes the UI (an egui
repaint) after each response. The UI never waits for it: until a render
arrives, it draws what it has.

The document thread applies annotation edits as they arrive, then
serves its queues in order: text for the caret and hints, the
annotation lists of visible pages, renders, and only when no render is
waiting, search and the annotation lists of the other pages. A new `Render` request replaces the old
queue, so scrolling past pages does not leave a backlog. While it has
nothing to do, it blocks on the channel, waking only to check whether
the file changed on disk.

Every opened file starts a new **generation**; responses carry it, so
answers about a file that has since been closed or reloaded are
dropped.

An idle window draws nothing: everything that needs a later frame (a
status message expiring, a key sequence timing out, a pending save)
asks egui for a repaint at that time, and background work (renders,
file and config changes) wakes the window when it is done.

## Rendering

`marg/src/pages.rs` decides each frame which renders the view needs
(`Plan`): the visible pages at the current scale first, then a few
pages before and after (`[render] prerender_pages`). Above a zoom of
`[render] tile_above_zoom`, pages render in tiles of `tile_px` pixels
instead of whole. A `RenderKey` names a render: page, scale, tile, dark
or not, and the page's revision (its count of annotation edits), so
renders from before an edit are never shown after it.

Finished renders become egui textures in an LRU cache with a byte budget
(`[render] cache_mb`). When the best render is not there yet, the page is
drawn with whatever render of it exists, scaled; that is also what
happens while the window is being resized, until the size settles.

## Text, selection and search

`marg-core/src/text.rs` models a page's text as blocks, lines and
characters with boxes, in reading order (columns are respected). On top
of it, `caret.rs` implements vim-like motions and selections,
`hints.rs` the label alphabet, and `search.rs` the matching (case,
hyphenation and ligatures). The document thread extracts text on demand
and keeps each page's searchable form, so later searches skip pages
without a match.

## Annotations and saving

Annotations are standard PDF annotations, made through MuPDF:
highlights and underlines (one quad per selected line part), text
notes and squares for boxes. A highlight's category is written as its
subject (`/Subj`). Every change is an `Edit` request; the UI keeps an
undo stack of edits and their inverses.

Saves are incremental (appended to the file) when MuPDF allows it,
otherwise a full write to a temporary file renamed over the original.
Before the first change to a file, the original is copied to the
backup folder. A file changed on disk by another program is never saved
over without `:w!`.

## Config and keys

`marg-core/src/config.rs` defines every setting with its default, so
all tuning values live in one place. `default_config.toml` is the
commented file `:config` writes, with the key tables appended from the
keymap defaults. Keys map to **commands** (`command.rs`): keys and `:` lines
both resolve to a command and go through `run` in `app/commands.rs`,
so every action has a name that can be bound. The help page, the cheat sheet card and
the guide's key reference are generated from the same tables.

## Generated files and tests

`cargo test` checks, besides the logic:

- that `docs/src/keys.md` and the cheat sheet card
  `docs/src/cheatsheet-{light,dark}.svg` match the default keys
  (`MARG_BLESS=1 cargo test -p marg-core cheat` rewrites them),
- that the example configs and themes in `docs/` load cleanly,
- round trips in `marg-pdf/tests/` against the fixture PDFs in
  `tests/fixtures/` (made by `gen_fixtures.py`): create, save, reopen
  and compare annotations; encrypted and changed-on-disk files; the
  document thread's protocol.

Other generated files: `THIRD_PARTY_NOTICES.md`
(`scripts/third-party-notices.py`, after dependency changes) and the
window icon (`scripts/make-icon.sh`).

## Building and releasing

`cargo build --release` for development, `cargo build --profile dist`
for releases (thin LTO, stripped). CI runs fmt, build, tests and clippy
on every push. A `vX.Y.Z` tag runs the release workflow, which builds in
Debian 12 (so the binary needs glibc 2.36 at most), packs the archive
with `scripts/package.sh` and attaches it to a GitHub release. The guide
(`docs/`, mdBook) is published to GitHub Pages from `main`.

Tools for measuring: `MARG_TIMING=1` logs the startup phases, `:debug`
shows frame and render times, and `marg-pdf/examples/` time opening,
text extraction and search on any PDF.
