//! The one-page cheat sheet card (`docs/src/cheatsheet-{light,dark}.svg`):
//! the most used default keys in six boxes, drawn as SVG. The keys come
//! from the default keymaps, so the card follows changes to them;
//! `MARG_BLESS=1 cargo test -p marg-core cheat` rewrites the files.

use crate::config::Config;
use crate::keymap::{DEFAULT_ANNOT, DEFAULT_CARET, DEFAULT_NORMAL, DEFAULT_VISUAL};

/// What a row shows as keys.
enum Keys {
    /// The first default key of each command, in this table.
    Of(
        &'static [(&'static str, &'static str)],
        &'static [&'static str],
    ),
    /// The keys of `command(1)` to `command(5)` as one range, e.g. `g1–g5`.
    Range(&'static [(&'static str, &'static str)], &'static str),
    /// A command line, typed as is.
    Typed(&'static str),
}

struct Row {
    keys: Keys,
    label: &'static str,
}

struct Section {
    title: &'static str,
    /// Where the keys apply, shown small next to the title.
    note: &'static str,
    /// Index into the categories' colors.
    accent: usize,
    rows: &'static [Row],
}

const fn row(keys: Keys, label: &'static str) -> Row {
    Row { keys, label }
}

const N: &[(&str, &str)] = DEFAULT_NORMAL;
const C: &[(&str, &str)] = DEFAULT_CARET;
const V: &[(&str, &str)] = DEFAULT_VISUAL;
const A: &[(&str, &str)] = DEFAULT_ANNOT;

/// The card, in reading order: three boxes on top, three below.
const SECTIONS: &[Section] = &[
    Section {
        title: "Move",
        note: "",
        accent: 0,
        rows: &[
            row(Keys::Of(N, &["scroll.down", "scroll.up"]), "scroll"),
            row(
                Keys::Of(N, &["scroll.half_down", "scroll.half_up"]),
                "half a page",
            ),
            row(
                Keys::Of(N, &["page.next", "page.prev"]),
                "next / previous page",
            ),
            row(Keys::Of(N, &["scroll.screen_down"]), "a screen down"),
            row(
                Keys::Of(N, &["page.first", "page.last"]),
                "first / last page",
            ),
            row(Keys::Typed(":42"), "page 42"),
            row(
                Keys::Of(N, &["zoom.in", "zoom.out", "zoom.reset"]),
                "zoom in / out / 100%",
            ),
            row(
                Keys::Of(N, &["zoom.fit_width", "zoom.fit_page"]),
                "fit width / page",
            ),
            row(Keys::Of(N, &["view.layout_cycle"]), "next layout"),
        ],
    },
    Section {
        title: "Find & jump",
        note: "",
        accent: 2,
        rows: &[
            row(Keys::Of(N, &["search"]), "search as you type"),
            row(
                Keys::Of(N, &["search.next", "search.prev"]),
                "next / previous hit",
            ),
            row(Keys::Of(N, &["outline"]), "table of contents"),
            row(Keys::Of(N, &["hint.links"]), "follow a link"),
            row(
                Keys::Of(N, &["jump.back", "jump.forward"]),
                "jump back / forward",
            ),
            row(Keys::Of(N, &["mark.set", "mark.jump"]), "set / go to mark"),
            row(Keys::Of(N, &["view.recolor"]), "dark pages"),
        ],
    },
    Section {
        title: "Select",
        note: "hints, then the caret",
        accent: 1,
        rows: &[
            row(
                Keys::Of(N, &["hint.visual", "hint.visual_line"]),
                "pick a word / line",
            ),
            row(Keys::Of(N, &["hint.select"]), "pick a range"),
            row(Keys::Of(N, &["hint.visual_block"]), "pick a block"),
            row(Keys::Of(N, &["hint.caret"]), "place the caret"),
            row(
                Keys::Of(C, &["caret.word_next", "caret.word_prev"]),
                "caret: next / previous word",
            ),
            row(
                Keys::Of(C, &["caret.sentence_prev", "caret.sentence_next"]),
                "caret: sentence",
            ),
            row(
                Keys::Of(C, &["visual.char", "visual.line"]),
                "caret: start selecting",
            ),
            row(Keys::Of(V, &["visual.swap"]), "move the other end"),
        ],
    },
    Section {
        title: "Annotate",
        note: "on a selection",
        accent: 4,
        rows: &[
            row(
                Keys::Range(V, "annotate.highlight"),
                "highlight, category 1–5",
            ),
            row(Keys::Of(V, &["annotate.pick"]), "highlight: pick category"),
            row(Keys::Of(V, &["annotate.underline"]), "underline"),
            row(Keys::Of(V, &["annotate.comment"]), "highlight + comment"),
            row(Keys::Of(V, &["annotate.erase"]), "remove highlights"),
            row(Keys::Of(V, &["selection.copy"]), "copy the text"),
            row(Keys::Of(V, &["selection.search"]), "search the web"),
        ],
    },
    Section {
        title: "Notes & changes",
        note: "no selection",
        accent: 3,
        rows: &[
            row(Keys::Of(N, &["annotate.note"]), "new note"),
            row(Keys::Of(N, &["annotate.box"]), "new box (a figure)"),
            row(Keys::Of(N, &["hint.annot"]), "select an annotation"),
            row(
                Keys::Of(N, &["annot.next", "annot.prev"]),
                "next / previous one",
            ),
            row(Keys::Range(A, "annot.recolor"), "selected: recolor"),
            row(Keys::Of(A, &["annot.edit"]), "selected: comment"),
            row(Keys::Of(N, &["annot.delete"]), "selected: delete"),
            row(Keys::Of(N, &["undo", "redo"]), "undo / redo"),
            row(Keys::Of(N, &["annot.list"]), "list of all"),
        ],
    },
    Section {
        title: "Files",
        note: "",
        accent: 2,
        rows: &[
            row(Keys::Typed(":w"), "save (also automatic)"),
            row(Keys::Of(N, &["quit"]), "quit"),
            row(Keys::Of(N, &["file.open_dialog"]), "open a file"),
            row(Keys::Of(N, &["file.close"]), "recent files"),
            row(Keys::Typed(":export md"), "notes as Markdown"),
            row(Keys::Typed(":config"), "write a config file"),
            row(Keys::Of(N, &["help"]), "keys of this mode"),
            row(Keys::Typed(":help"), "all keys and commands"),
        ],
    },
];

/// The first default key bound to `command` in `table`.
fn key_of(table: &[(&'static str, &'static str)], command: &str) -> &'static str {
    table
        .iter()
        .find(|(_, c)| *c == command)
        .map(|(k, _)| *k)
        .unwrap_or_else(|| panic!("cheat card: no default key for {command}"))
}

fn keys(k: &Keys) -> Vec<String> {
    match k {
        Keys::Of(table, commands) => commands
            .iter()
            .map(|c| key_of(table, c).to_string())
            .collect(),
        Keys::Range(table, command) => {
            let first = key_of(table, &format!("{command}(1)"));
            let last = key_of(table, &format!("{command}(5)"));
            vec![format!("{first}–{last}")]
        }
        Keys::Typed(t) => vec![(*t).to_string()],
    }
}

struct Palette {
    bg: &'static str,
    text: &'static str,
    muted: &'static str,
    box_bg: &'static str,
    border: &'static str,
    chip_bg: &'static str,
    chip_border: &'static str,
}

const LIGHT: Palette = Palette {
    bg: "#ffffff",
    text: "#1f2328",
    muted: "#59636e",
    box_bg: "#f6f8fa",
    border: "#d1d9e0",
    chip_bg: "#ffffff",
    chip_border: "#c3ccd5",
};

const DARK: Palette = Palette {
    bg: "#0d1117",
    text: "#e6edf3",
    muted: "#9198a1",
    box_bg: "#151b23",
    border: "#3d444d",
    chip_bg: "#0d1117",
    chip_border: "#4d5560",
};

const MONO: &str = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'DejaVu Sans Mono', monospace";
const SANS: &str =
    "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'Noto Sans', Helvetica, Arial, sans-serif";

// Layout, in SVG units (the card is 960 wide).
const WIDTH: f32 = 960.0;
const MARGIN: f32 = 20.0;
const GAP: f32 = 16.0;
const TITLE_H: f32 = 44.0;
const HEAD_H: f32 = 34.0;
const ROW_H: f32 = 24.0;
const PAD: f32 = 12.0;
const MONO_SIZE: f32 = 12.0;
/// Advance of one monospace character at `MONO_SIZE` (0.6 em).
const MONO_W: f32 = 7.2;
const CHIP_PAD: f32 = 5.0;
const CHIP_GAP: f32 = 4.0;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn chip_w(key: &str) -> f32 {
    key.chars().count() as f32 * MONO_W + 2.0 * CHIP_PAD
}

fn chips_w(keys: &[String]) -> f32 {
    keys.iter().map(|k| chip_w(k)).sum::<f32>() + CHIP_GAP * keys.len().saturating_sub(1) as f32
}

/// The card as SVG, `dark` or light.
pub fn card(dark: bool) -> String {
    let p = if dark { &DARK } else { &LIGHT };
    let accents: Vec<String> = Config::default()
        .categories
        .into_iter()
        .map(|c| c.color)
        .collect();
    let col_w = (WIDTH - 2.0 * MARGIN - 2.0 * GAP) / 3.0;
    let box_h = |s: &Section| HEAD_H + s.rows.len() as f32 * ROW_H + PAD;
    let row_h = |r: &[Section]| r.iter().map(box_h).fold(0.0, f32::max);
    let (top, bottom) = SECTIONS.split_at(3);
    let height = MARGIN + TITLE_H + row_h(top) + GAP + row_h(bottom) + MARGIN + 18.0;

    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {height}\" width=\"{WIDTH}\" height=\"{height}\" role=\"img\" aria-label=\"marg cheat sheet: the most used default keys\">\n\
         <rect width=\"100%\" height=\"100%\" rx=\"12\" fill=\"{}\"/>\n",
        p.bg
    );
    s += &format!(
        "<text x=\"{MARGIN}\" y=\"{}\" font-family=\"{SANS}\" font-size=\"22\" font-weight=\"700\" fill=\"{}\">marg <tspan font-weight=\"400\" fill=\"{}\">cheat sheet</tspan></text>\n",
        MARGIN + 22.0,
        p.text,
        p.muted
    );
    s += &format!(
        "<text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-family=\"{SANS}\" font-size=\"12.5\" fill=\"{}\">Default keys. In marg, <tspan font-family=\"{MONO}\">?</tspan> shows the keys of the current mode and <tspan font-family=\"{MONO}\">:help</tspan> all of them.</text>\n",
        WIDTH - MARGIN,
        MARGIN + 20.0,
        p.muted
    );
    for (i, sec) in SECTIONS.iter().enumerate() {
        let x = MARGIN + (i % 3) as f32 * (col_w + GAP);
        let y = MARGIN + TITLE_H + if i < 3 { 0.0 } else { row_h(top) + GAP };
        let h = if i < 3 { row_h(top) } else { row_h(bottom) };
        let accent = accents.get(sec.accent).map_or("#888888", String::as_str);
        s += &format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{col_w}\" height=\"{h}\" rx=\"8\" fill=\"{}\" stroke=\"{}\"/>\n\
             <rect x=\"{}\" y=\"{}\" width=\"4\" height=\"18\" rx=\"2\" fill=\"{accent}\"/>\n\
             <text x=\"{}\" y=\"{}\" font-family=\"{SANS}\" font-size=\"14\" font-weight=\"600\" fill=\"{}\">{}</text>\n",
            p.box_bg,
            p.border,
            x + PAD,
            y + 9.0,
            x + PAD + 12.0,
            y + 23.0,
            p.text,
            esc(sec.title)
        );
        if !sec.note.is_empty() {
            s += &format!(
                "<text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-family=\"{SANS}\" font-size=\"11.5\" fill=\"{}\">{}</text>\n",
                x + col_w - PAD,
                y + 23.0,
                p.muted,
                esc(sec.note)
            );
        }
        let rows: Vec<(Vec<String>, &str)> =
            sec.rows.iter().map(|r| (keys(&r.keys), r.label)).collect();
        let key_col = rows.iter().map(|(k, _)| chips_w(k)).fold(0.0, f32::max);
        for (n, (ks, label)) in rows.iter().enumerate() {
            let ry = y + HEAD_H + n as f32 * ROW_H;
            let mut cx = x + PAD;
            for k in ks {
                let w = chip_w(k);
                s += &format!(
                    "<rect x=\"{cx}\" y=\"{}\" width=\"{w}\" height=\"18\" rx=\"4\" fill=\"{}\" stroke=\"{}\"/>\
                     <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{MONO}\" font-size=\"{MONO_SIZE}\" fill=\"{}\">{}</text>\n",
                    ry,
                    p.chip_bg,
                    p.chip_border,
                    cx + w / 2.0,
                    ry + 13.0,
                    p.text,
                    esc(k)
                );
                cx += w + CHIP_GAP;
            }
            s += &format!(
                "<text x=\"{}\" y=\"{}\" font-family=\"{SANS}\" font-size=\"12.5\" fill=\"{}\">{}</text>\n",
                x + PAD + key_col + 10.0,
                ry + 13.0,
                p.text,
                esc(label)
            );
        }
    }
    s += &format!(
        "<text x=\"{MARGIN}\" y=\"{}\" font-family=\"{SANS}\" font-size=\"11.5\" fill=\"{}\">Esc leaves hints, Caret and Visual mode. Every key can be remapped in ~/.config/marg/config.toml.</text>\n",
        height - MARGIN + 2.0,
        p.muted
    );
    s += "</svg>\n";
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The committed cards are the defaults'. `MARG_BLESS=1 cargo test
    /// -p marg-core cheat` rewrites them.
    #[test]
    fn committed_cheat_cards_match_the_defaults() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/src");
        for (name, dark) in [
            ("cheatsheet-light.svg", false),
            ("cheatsheet-dark.svg", true),
        ] {
            let path = dir.join(name);
            let want = card(dark);
            if std::env::var_os("MARG_BLESS").is_some() {
                std::fs::write(&path, &want).unwrap();
                continue;
            }
            let have = std::fs::read_to_string(&path)
                .map(|t| t.replace("\r\n", "\n"))
                .unwrap_or_default();
            assert!(
                have == want,
                "{name} is out of date: run MARG_BLESS=1 cargo test -p marg-core cheat"
            );
        }
    }

    #[test]
    fn every_label_fits_its_box() {
        let col_w = (WIDTH - 2.0 * MARGIN - 2.0 * GAP) / 3.0;
        for sec in SECTIONS {
            let rows: Vec<(Vec<String>, &str)> =
                sec.rows.iter().map(|r| (keys(&r.keys), r.label)).collect();
            let key_col = rows.iter().map(|(k, _)| chips_w(k)).fold(0.0, f32::max);
            for (_, label) in &rows {
                // Sans text at 12.5 is at most about 7 units per character.
                let w = PAD + key_col + 10.0 + label.chars().count() as f32 * 7.0 + PAD;
                assert!(
                    w <= col_w,
                    "{}: \"{label}\" is too wide ({w} > {col_w})",
                    sec.title
                );
            }
        }
    }
}
