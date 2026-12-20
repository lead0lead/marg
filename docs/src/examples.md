# Example configs and themes

## A complete config

A config that uses a theme, starts with dark pages, sets the annotation
author and citation format, adds two search engines and vim's page keys:

```toml
{{#include ../examples/config.toml}}
```

## QWERTZ keyboards

On a German keyboard, `[`, `]`, `{` and `}` need AltGr. These lines add
keys for the bindings that use them; the defaults keep working:

```toml
{{#include ../examples/qwertz.toml}}
```

## Themes

marg comes with two themes. Copy one to `~/.config/marg/themes/` and add
`theme = "themes/<name>.toml"` at the top of your config.

### Gruvbox dark

```toml
{{#include ../themes/gruvbox-dark.toml}}
```

### Solarized light

```toml
{{#include ../themes/solarized-light.toml}}
```
