# Reading and moving

## Moving

| Keys | |
|---|---|
| `j` `k` (or arrows) | scroll down / up; `h` `l` left / right |
| `Ctrl-d` `Ctrl-u` | half a page down / up |
| `Space` `Shift-Space` | a screen down / up |
| `J` `K` (or PageDown / PageUp) | next / previous page |
| `gg` `G` | first / last page |
| `:42`, `42gg` | page 42 |

Most keys take a count, as in vim: `5j` scrolls five steps, `3J` turns
three pages.

## Zoom and layouts

`+` and `-` zoom, `=` goes back to 100%, `s` fits the page width and `a`
the whole page. marg opens portrait files fitted to the width and
landscape ones (slides) fitted to the page.

`Ctrl-l` switches between three layouts:

- **continuous**: pages under each other, scrolled as one long strip,
- **single**: one page at a time,
- **spread**: two pages side by side, like a book.

`:layout continuous|single|spread` picks one directly. marg remembers
the zoom, layout and position of each file.

## Search

`/` opens the search prompt and searches as you type, from where you
are. `Enter` keeps the search; `n` and `N` jump to the next and previous
hit, `Esc` in the prompt goes back to where the search started, and `Esc`
in Normal mode hides the hits.

Searching ignores case unless the query has a capital letter. Line
breaks count as spaces, words broken across lines with a hyphen are
found whole, and ligatures like "ﬁ" match "fi".

## Table of contents, links and marks

- `o` shows the PDF's table of contents; `/` filters it, `Enter` jumps.
- `gl` puts a label on every visible link; type one to follow it. Links
  to web pages open in your browser. Clicking a link works too.
- `Ctrl-o` and `Ctrl-i` jump back and forward, after links, searches and
  big jumps.
- `m` then a letter sets a mark; `'` then the letter goes back to it.
  Marks are kept per file.

## Dark pages

`gr` switches dark pages on and off: the pages are recolored to light
text on dark, images included. `[view] recolor = true` starts with them,
and the colors are in `[colors]` (`recolor_fg`, `recolor_bg`).

## Files

- `marg` without a file shows the **recent files**; `j`/`k` move, `/`
  filters, `Enter` opens.
- `O` (or `:e` without a path) opens the desktop's file dialog; `:e
  path` opens a file directly, with `Tab` completing the path.
- `Ctrl-w` (or `:close`) closes the file and shows the recent files.
- Dropping PDFs on the window opens the first in this window and the
  others in new windows. (On Wayland, drag and drop does not reach marg
  yet; it works under XWayland.)
- `q` quits (after saving).
