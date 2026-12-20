# marg

A fast, keyboard-driven PDF reader and annotator for Linux.
Zathura's speed and vim-style keys, plus real annotations: highlights,
underlines, comments, notes and boxes, written into the PDF as standard
annotations that Okular, Acrobat, browsers and Zotero can read.

- **Keyboard first.** Every action has a key, and every key can be remapped.
  Hint labels pick a line, then a word, so selecting text takes a few
  keystrokes. The mouse works too.
- **The PDF is the database.** Annotations are saved incrementally into the
  file, with no sidecar files. Before marg first changes a file, it keeps a
  backup of the original.
- **Reading.** Continuous, single-page and two-page layouts, an outline,
  search, marks, jump history, links, dark pages and themes.
- **Export.** `:export md` writes your highlights and comments as Markdown,
  grouped by category. `:export md cite` adds a citation to each quote,
  such as `(Smith, 2024, p. 12)`; the format is `citation` in `[export]`.

## Install

Download `marg-<version>-linux-x86_64.tar.gz` from the
[GitHub releases](https://github.com/lead0lead/marg/releases) (it runs on
distributions with glibc 2.36 or newer: Debian 12, Ubuntu 22.10, Fedora 37
and later), unpack it and run the install script:

```sh
tar xzf marg-*-linux-x86_64.tar.gz
cd marg-*-linux-x86_64
./install.sh                 # or ./install.sh --default-app
```

It installs for your user: the binary in `~/.local/bin`, the man page, a
desktop entry and the icon in `~/.local/share`. `--default-app` also
makes marg the default PDF app, and `--uninstall` removes it again (your
config, reading positions and backups stay). Run a newer version's
script to update; open marg windows keep the old version until
restarted.

To build from source, you need stable Rust, a C compiler and libclang
(MuPDF is compiled from source by the `mupdf` crate). On Debian or Ubuntu:

```sh
sudo apt-get install libclang-dev libxkbcommon-dev libwayland-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
git clone https://github.com/lead0lead/marg.git && cd marg
scripts/install.sh           # builds with the dist profile, then installs
```

## Use

```sh
marg paper.pdf              # open a file
marg paper.pdf --page 12    # at page 12
marg                        # recent files
marg --help                 # options
```

`O` (or `:e` without a path) opens the desktop's file dialog: the
xdg-desktop-portal picker (COSMIC, GNOME, KDE), with zenity
as the fallback.

Dropping PDFs on the window opens them: the first in that window, the
others in new windows (not on Wayland yet: the windowing library does not
support drag and drop there; XWayland works).

`?` shows the keys of the current mode, and `:help` shows everything,
including your own bindings.

**With Zotero:** open your PDFs in marg, for example by setting marg as the
program for PDFs in Zotero's settings (File Handling). Zotero picks up
marg's annotations through its "Import annotations" option.

**Annotations** are saved two seconds after a change and when you quit.
`:w` saves immediately. Backups of the originals are kept in
`~/.local/share/marg/backups`.
Encrypted PDFs ask for their password. PDFs whose permissions forbid
annotations open read-only; `:unlock` allows annotations in the open file.

## Configure

`:config` writes a commented config file with every setting and the
default keys:

| | |
|---|---|
| Config | `~/.config/marg/config.toml` |
| State (positions, recent files) | `~/.local/state/marg/state.toml` |
| Log | `~/.local/state/marg/marg.log` |

marg reloads the config when you save it, and reports mistakes in the
status bar. Example themes are in [`docs/themes`](docs/themes).

**Web search:** `gs` in Visual mode looks the selected word, sentence or
paragraph up in your default browser, with DuckDuckGo unless you change
it. Add more engines (`%s` is the text) and bind them to keys:

```toml
[search.engines]
default = "https://www.google.com/search?q=%s"   # replaces DuckDuckGo
wiki = "https://en.wikipedia.org/wiki/Special:Search?search=%s"

[keys.visual]
gw = "selection.search(wiki)"
```

## Keys

The default keys (also in [`docs/cheatsheet.md`](docs/cheatsheet.md)):

<!-- cheat sheet: generated, MARG_BLESS=1 cargo test updates it -->

### Normal — moving

| Keys | |
|---|---|
| `j, Down` | scroll down |
| `k, Up` | scroll up |
| `h, Left` | scroll left |
| `l, Right` | scroll right |
| `Ctrl-d` | half page down |
| `Ctrl-u` | half page up |
| `J, PageDown` | next page |
| `K, PageUp` | previous page |
| `Space` | screen down (single/spread: then next page) |
| `Shift-Space` | screen up (single/spread: then previous page) |
| `gg, Home` | first page (or page n) |
| `G, End` | last page (or page n) |
| `+` | zoom in |
| `-` | zoom out |
| `=` | zoom 100% |
| `s` | fit width |
| `a` | fit page |
| `gl` | hint: follow link |
| `gr` | dark pages on/off |
| `Ctrl-l` | next layout |
| `Ctrl-o` | jump back |
| `Ctrl-i` | jump forward |
| `m` | set mark a-z |
| `'` | go to mark a-z |
| `o` | table of contents |
| `/` | search |
| `n` | next search hit |
| `N` | previous search hit |

### Normal — selecting

| Keys | |
|---|---|
| `f` | hint: place caret |
| `F` | hint: select range |
| `v` | hint: select word |
| `V` | hint: select line |
| `Ctrl-q` | hint: select block |

### Normal — annotating

| Keys | |
|---|---|
| `ga` | hint: select annotation |
| `u` | undo |
| `Ctrl-r` | redo |
| `]a` | next annotation |
| `[a` | previous annotation |
| `x` | delete the selected annotation |
| `c, i` | new note |
| `b` | box mode |
| `A` | annotation list |

### Normal — files

| Keys | |
|---|---|
| `:` | command line |
| `q` | quit |
| `Ctrl-w` | close the file, show recent files |
| `O` | open a file (file dialog) |
| `?` | keys of this mode |

### Caret — selecting

| Keys | |
|---|---|
| `l, Right` | next character |
| `h, Left` | previous character |
| `w` | next word |
| `b` | previous word |
| `e` | end of word |
| `ge` | end of previous word |
| `0` | start of line |
| `$` | end of line |
| `j, Down` | line down |
| `k, Up` | line up |
| `(` | previous sentence |
| `)` | next sentence |
| `{` | previous paragraph |
| `}` | next paragraph |
| `v` | select characters |
| `V` | select lines |
| `Ctrl-q` | select a block |

### Visual — selecting

| Keys | |
|---|---|
| `o` | swap selection end |
| `y` | copy text |
| `gs` | search the web for the text |

### Visual — annotating

| Keys | |
|---|---|
| `g1-g5` | highlight, category 1-5 |
| `U` | underline |
| `Enter` | highlight: choose category |
| `d` | remove highlights from the selection |
| `D` | delete highlights the selection touches |
| `c` | highlight + comment |

### Selected annotation — annotating

| Keys | |
|---|---|
| `1-5` | recolor: category 1-5 |
| `Enter` | recolor: choose category |
| `c, e` | edit comment |
| `U` | switch highlight / underline |

### Hints

| Keys | |
|---|---|
| `label` | pick that target |
| `Backspace` | remove the last typed character |
| `Esc` | cancel |

Text hints come in two stages: every visible line gets a label at its left, then each word of the picked line gets one. f puts the caret on the word, F selects from one word to another, v selects the word, V a whole line (line labels only), and Ctrl-q starts a block selection (the text in a rectangle) on the word.

### Box mode

| Keys | |
|---|---|
| `label label` | the cells of two corners |
| `h j k l` | move the bottom-right corner (Ctrl: finely) |
| `H J K L` | move the top-left corner (Ctrl-Shift: finely) |
| `s` | snap to the image under the box |
| `1-5` | category |
| `Enter / Esc` | save / cancel |
| `c` | save, then comment on the box |

### Comment editor

| Keys | |
|---|---|
| `Enter` | new line |
| `Ctrl-Enter` | save |
| `Esc` | cancel (twice when the text changed) |

### Lists (recent files, outline, annotations, help)

| Keys | |
|---|---|
| `j / k, Ctrl-n / Ctrl-p` | move |
| `gg / G` | first / last |
| `Ctrl-d / Ctrl-u` | half a page |
| `/` | filter; Enter opens the best match |
| `Enter` | open |
| `Esc` | clear the filter, then close |
| `recent files: :` | command line, e.g. :e path |
| `recent files: O` | open a file (file dialog) |
| `annotations: 1-5, 0` | one category, all |
| `annotations: c / e, x` | edit the comment, delete |

### Search prompt

| Keys | |
|---|---|
| `text` | search as you type (case matters only with capitals) |
| `Enter` | keep the search; n / N go to the next / previous hit |
| `Enter on an empty prompt` | search for the last query again |
| `Esc` | back to where the search started |
| `Esc in Normal mode` | hide the hits (n searches again) |

### Commands (:)

| Keys | |
|---|---|
| `:w, :w!` | save; save over changes made by another program |
| `:q, :q!` | save and quit; quit without saving |
| `:e path, :e!` | open a file (Tab completes); reload from disk |
| `:e` | open a file (file dialog) |
| `:close, :bd` | close the file, show the recent files |
| `:layout continuous\|single\|spread` | set the layout |
| `:export md [path]` | write the annotations as Markdown (default: &lt;file&gt;.notes.md) |
| `:export md cite [path]` | the same, quotes cited (asks for author and year) |
| `:42` | go to page 42 |
| `:help` | the help page |
| `:config` | write a commented default config, if there is none |
| `:set name=value, :set name` | change a setting for this session (e.g. :set zoom_step=1.2); show it |
| `:unlock` | annotate this file although its permissions forbid it |
| `:version, :debug` | version; debug overlay |
| `:&lt;command name&gt;` | run any command by name, e.g. :zoom.in |
| `Ctrl-V` | paste (also in search, password and filters) |

### Categories

| Keys | |
|---|---|
| `1` | Key point |
| `2` | Question |
| `3` | Definition |
| `4` | Disagree |
| `5` | Evidence |

The category name is written into the annotation's subject; other programs' annotations get a category by subject, else by the nearest color.
<!-- end of cheat sheet -->

## Licence

marg is free software under the GNU Affero General Public License v3.0
only ([LICENSE](LICENSE)), like MuPDF, which it is built on. The
licenses of the libraries in the marg binary are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
