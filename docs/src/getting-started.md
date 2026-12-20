# Getting started

A five-minute tour. Open a paper (a copy, if you like, since marg will
write your annotations into it):

```sh
marg paper.pdf
marg paper.pdf --page 12     # at page 12
marg                         # the list of recent files
```

The status bar at the bottom shows the mode (`NORMAL` to begin with),
the file, the page and the zoom.

## Read

- `j` and `k` scroll, `J` and `K` turn pages, `gg` and `G` go to the
  first and last page, `:12` to page 12.
- `s` fits the width, `a` the whole page, `+` and `-` zoom.
- `/` searches as you type; `Enter` keeps the search, `n` and `N` go to
  the next and previous hit.
- `o` shows the table of contents.

## Select text

marg selects text with **hint labels** instead of the mouse:

1. Press `v`. Every visible line gets a short label, like `as` or `k`.
2. Type a line's label. Now each word of that line gets a one-letter
   label.
3. Type a word's label. The word is selected, and you are in `VISUAL`
   mode.

`V` works the same way but selects a whole line after the first step.
From a selection, the caret keys move its end: `w` and `b` by words, `(`
and `)` by sentences, `j` and `k` by lines. `Esc` gets you back to
`NORMAL`.

## Annotate

With text selected:

- `g1` highlights it in category 1 (Key point, yellow); `g2` to `g5` are
  the other four categories.
- `c` highlights it and opens a comment editor: type, then `Ctrl-Enter`
  saves.
- `U` underlines it, `y` copies it.

Without a selection, `c` adds a note and `b` draws a box around a
figure. `u` undoes, `Ctrl-r` redoes, and `A` lists every annotation in
the file.

## Save and quit

There is nothing to remember: marg saves two seconds after each change
and when you quit with `q`. The first time it changes a file, it keeps a
copy of the original (see [Saving and backups](saving.md)).

`:export md` writes your highlights and comments into a Markdown file
next to the PDF.

## Next

- The [cheat sheet](introduction.md) and [All keys](keys.md).
- [Configuration](configuration.md): colors, categories, your own keys.
- In marg: `?` for the keys of the current mode, `:help` for all.
