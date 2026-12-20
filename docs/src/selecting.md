# Selecting text

marg is built around selecting text from the keyboard. There are three
modes for it, shown in the status bar: `HINT` while labels are on
screen, `CARET` with a text cursor, and `VISUAL` with a selection.

## Hints

Text hints come in two steps, so the labels stay readable:

1. Every visible line gets a label at its left edge.
2. After you type a line's label, each word of that line gets a
   one-letter label.

The keys that start hints differ in what they do with the word you pick:

| Keys | |
|---|---|
| `v` | select the picked word |
| `V` | select the picked line (only the first step) |
| `F` | pick a first and a last word: select everything between |
| `Ctrl-q` | start a block selection on the picked word |
| `f` | place the caret on the picked word, without selecting |

`Backspace` takes back the last typed character, `Esc` cancels. Labels
use the home row (`asdfghjkl`); `[hints] chars` changes that.

## The caret

In `CARET` mode (after `f`), the caret moves like in vim:

| Keys | |
|---|---|
| `h` `l` | character left / right |
| `w` `b` `e` `ge` | next word, previous word, end of word, end of previous word |
| `0` `$` | start / end of line |
| `j` `k` | line down / up |
| `(` `)` | previous / next sentence |
| `{` `}` | previous / next paragraph |

`v` starts selecting characters from the caret, `V` whole lines,
`Ctrl-q` a block. Motions take counts (`3w`).

## Selections

In `VISUAL` mode, the same motions move the selection's end; `o` jumps
to its other end. Then:

- annotate it (see [Annotating](annotating.md)),
- `y` copies the text (words broken across lines are joined),
- `gs` looks it up on the web (DuckDuckGo unless you
  [configure](configuration.md#web-search) another engine).

A **block selection** (`Ctrl-q`) takes the text inside a rectangle, for
a table column or one column of a two-column page.

`Esc` ends the selection.

## With the mouse

Dragging selects text, a double click selects a word and a triple click
a line, and dragging past the top or bottom edge scrolls. The keys above
then work on the selection as usual.
