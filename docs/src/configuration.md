# Configuration

marg reads `~/.config/marg/config.toml` (or `$XDG_CONFIG_HOME/marg/`). It
does not need one: without it, everything has its default.

`:config` writes a commented config file with every setting and every
default key, all commented out. Uncomment a line and change it to use your
own value; lines you leave commented out keep following marg's defaults,
also when a later version changes them.

marg reloads the file a moment after you save it and shows any mistakes
in the status bar (unknown settings, wrong values, keys it cannot read).
Settings about opening a file (layouts, sizes) apply to the next file you
open; `[render] cache_mb` applies at the next start.

## Trying a setting

`:set name=value` changes a setting for this session, for example
`:set zoom_step=1.2` or `:set view.recolor=true`; `:set name` shows its
value. The name can be the full dotted name or, when it is unique, the
last part.

## Keys

Each mode has its own table of `"keys" = "command"` lines, added to the
defaults:

```toml
[keys.normal]
"Ctrl-f" = "page.next"
"Ctrl-b" = "page.prev"
"x" = "nop"            # "nop" removes a default binding

[keys.visual]
"gw" = "selection.search(wiki)"
```

| Table | Mode |
|---|---|
| `[keys.normal]` | Normal mode |
| `[keys.caret]` | Caret mode, on top of Normal |
| `[keys.visual]` | Visual mode, on top of Caret |
| `[keys.annot]` | while an annotation is selected, on top of Normal |

Keys are one character (`j`, `G`, `ä`), a named key (`Space`,
`PageDown`, `Enter`, `Esc`), with modifiers (`Ctrl-o`, `Shift-Space`),
or a sequence (`gg`, `]a`). `:help` lists every command name; the
default bindings are in [All keys](keys.md) and at the end of the file
`:config` writes. For a German keyboard, see the
[QWERTZ example](examples.md#qwertz-keyboards).

## Categories

The five highlight categories are `[[category]]` entries, in the order
of `g1`–`g5`:

```toml
[[category]]
name = "Key point"
color = "#FFD400"
```

Setting any `[[category]]` replaces all five, so copy all of them from
`:config` and change the ones you want.

## Colors, fonts and themes

`[colors]` sets every color marg draws (`#RRGGBB` or `#RRGGBBAA`) and
`[fonts]` the font file and sizes. A **theme** is a file with only
`[colors]` and `[fonts]`, used with `theme = "themes/name.toml"` at the
top of the config (relative to its folder); values in the config win
over the theme's. Two themes come with marg; see
[Example configs and themes](examples.md).

## Web search

`gs` on a selection looks the text up in your browser, with DuckDuckGo
unless you change `default`. Other engines get their own keys (`%s` is
the selected text):

```toml
[search.engines]
default = "https://www.google.com/search?q=%s"   # replaces DuckDuckGo
wiki = "https://en.wikipedia.org/wiki/Special:Search?search=%s"

[keys.visual]
gw = "selection.search(wiki)"
```

## Every setting

This is the file `:config` writes, without the key tables:

```toml
{{#include ../../crates/marg-core/src/default_config.toml}}
```
