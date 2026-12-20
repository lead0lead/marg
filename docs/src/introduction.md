# marg

marg is a fast PDF reader and annotator for Linux that you drive from the
keyboard. It reads like a minimal viewer, with vim-style keys, and
annotates like a full PDF editor: highlights, underlines, comments, notes
and boxes, saved into the PDF itself as standard annotations, so other PDF
programs and Zotero see them too.

![marg with four highlights in three categories, one with a comment, and the annotation list open](screenshot.png)
<sub>The page is from <a href="https://producingoss.com/"><i>Producing Open Source Software</i></a> by Karl Fogel, under <a href="https://creativecommons.org/licenses/by-sa/4.0/">CC BY-SA 4.0</a>; this screenshot is under the same licence.</sub>

- **Keyboard first.** Hint labels pick a line, then a word, so selecting
  text takes a few keystrokes. Every action has a key, every key can be
  remapped, and the mouse works too.
- **The PDF is the database.** Annotations are saved into the file, with
  no sidecar files. Before marg first changes a file, it keeps a backup of
  the original.
- **Built for reading papers.** Continuous, single-page and two-page
  layouts, an outline, search as you type, marks, jump history, links and
  dark pages.
- **Notes out.** `:export md` writes your highlights and comments as
  Markdown, grouped by category, with citations if you like.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="cheatsheet-dark.svg">
  <img alt="marg cheat sheet: the most used default keys" src="cheatsheet-light.svg">
</picture>

New here? [Install](install.md) marg, then take the five-minute tour in
[Getting started](getting-started.md). Inside marg, `?` shows the keys of
the current mode and `:help` all of them.

marg is free software under the GNU AGPL v3.0, built on
[MuPDF](https://mupdf.com). The source is on
[GitHub](https://github.com/lead0lead/marg).
