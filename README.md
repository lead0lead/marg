# marg

A fast, keyboard-driven PDF reader and annotator for Linux.

![marg with four highlights in three categories, one with a comment, and the annotation list open](docs/src/screenshot.png)
<sub>The page is from <a href="https://producingoss.com/"><i>Producing Open Source Software</i></a> by Karl Fogel, under <a href="https://creativecommons.org/licenses/by-sa/4.0/">CC BY-SA 4.0</a>; this screenshot is under the same licence.</sub>

marg reads like a minimal viewer, with vim-style keys, and annotates like
a full PDF editor: highlights, underlines, comments, notes and boxes,
saved into the PDF as standard annotations that Okular, Acrobat,
browsers and Zotero can read.

- **Keyboard first.** Hint labels pick a line, then a word, so selecting
  text takes a few keystrokes. Every key can be remapped; the mouse works
  too.
- **The PDF is the database.** Annotations go into the file, with no
  sidecar files, and marg keeps a backup of each original before it
  first changes it.
- **Built for reading papers.** Continuous, single and two-page layouts,
  outline, search as you type, marks, links and dark pages.
- **Notes out.** `:export md` writes your highlights and comments as
  Markdown, grouped by category, with citations if you like.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/src/cheatsheet-dark.svg">
  <img alt="marg cheat sheet: the most used default keys" src="docs/src/cheatsheet-light.svg">
</picture>

## Install

Download `marg-<version>-linux-x86_64.tar.gz` from the
[releases](https://github.com/lead0lead/marg/releases) (glibc 2.36 or
newer: Debian 12, Ubuntu 22.10, Fedora 37 and later), then:

```sh
tar xzf marg-*-linux-x86_64.tar.gz
cd marg-*-linux-x86_64
./install.sh                 # --default-app: also the default PDF app
```

It installs for your user into `~/.local`; `./install.sh --uninstall`
removes it again. To build from source, see
[Install](https://lead0lead.github.io/marg/install.html).

## Quick start

```sh
marg paper.pdf               # or just marg, for the recent files
```

1. Read: `j` `k` scroll, `J` `K` turn pages, `/` searches as you type.
2. Select: press `v`, type the label of a line, then the label of a word.
3. Annotate: `g1`–`g5` highlight the selection in one of five categories,
   `c` adds a comment.
4. That's it: marg saves on its own. `q` quits, `:export md` writes your
   notes as Markdown.

## Help inside marg

You don't need to leave marg to look something up:

- **`?`** shows the keys of the mode you're in, so in a selection it
  lists what you can do with it.
- **`:help`** opens the help page: every key and command, including the
  ones you remapped yourself. Type `/` and a word to filter it, for
  example `/highlight`.
- **`man marg`** has a summary in the terminal.

## Documentation

The full guide is at **[lead0lead.github.io/marg](https://lead0lead.github.io/marg/)**:
[getting started](https://lead0lead.github.io/marg/getting-started.html),
[selecting text](https://lead0lead.github.io/marg/selecting.html),
[annotating](https://lead0lead.github.io/marg/annotating.html),
[export and Zotero](https://lead0lead.github.io/marg/export.html),
[all keys](https://lead0lead.github.io/marg/keys.html) and
[configuration](https://lead0lead.github.io/marg/configuration.html).
`man marg` has a summary.

What changed in each version is in [CHANGELOG.md](CHANGELOG.md), and how
the code is put together in [ARCHITECTURE.md](ARCHITECTURE.md).

## Licence

marg is free software under the GNU Affero General Public License v3.0
only ([LICENSE](LICENSE)), like MuPDF, which it is built on. The
licenses of the libraries in the marg binary are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
