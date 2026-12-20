# Annotating

Annotations are written into the PDF as standard PDF annotations, so
other readers (Okular, Acrobat, browsers) and Zotero show them.

## Categories

Every highlight has one of five categories, each with a name and a
color. The defaults match Zotero's colors:

| Keys | Category | Color |
|---|---|---|
| `g1` | Key point | yellow |
| `g2` | Question | purple |
| `g3` | Definition | blue |
| `g4` | Disagree | red |
| `g5` | Evidence | green |

The name goes into the annotation's subject, so it travels with the
file. Names and colors can be changed in the
[config](configuration.md) (`[[category]]`). Annotations made by other
programs get the category whose name or color is closest.

## From a selection

With text selected (`VISUAL` mode):

| Keys | |
|---|---|
| `g1` – `g5` | highlight in that category |
| `Enter` | highlight, choosing the category from a prompt (`Enter` again: the last one) |
| `U` | underline |
| `c` | highlight and write a comment |
| `d` | remove highlights from the selected text only |
| `D` | delete every highlight the selection touches |

Digits are counts in Visual mode, as in vim: `5l` extends the selection
by five characters.

## Notes and boxes

- `c` (or `i`) without a selection adds a **note**: a small note icon at
  the caret, or at the top left of the page, with a comment.
- `b` starts **box mode**, for figures, equations or scanned pages: a
  grid of labels covers the page; type the labels of two corners. Then
  `h` `j` `k` `l` move the bottom-right corner, `H` `J` `K` `L` the
  top-left one (with `Ctrl` in smaller steps), `s` snaps the box to the
  image under it, `1`–`5` set its category, `c` saves it and adds a
  comment, `Enter` saves and `Esc` cancels. With the mouse, drag the box
  instead.

## The comment editor

Comments are typed in a small editor: `Enter` starts a new line,
`Ctrl-Enter` saves, `Esc` cancels (twice, if you already typed
something). Hovering over an annotation shows its comment.

## Changing annotations

Select an annotation first: `ga` labels the visible ones, `]a` and `[a`
step to the next and previous one, or click it. Then:

| Keys | |
|---|---|
| `1`–`5` | recolor it to that category (`Enter`: choose from a prompt) |
| `c` or `e` | edit its comment |
| `U` | switch between highlight and underline |
| `x` | delete it |

`u` undoes and `Ctrl-r` redoes annotation changes, while the file is
open.

## The annotation list

`A` lists every annotation in the file, in reading order, with its
category, page, text and comment. `j`/`k` move, `Enter` goes to the
annotation, `1`–`5` show one category and `0` all of them, `/` filters,
`c` edits a comment and `x` deletes.
