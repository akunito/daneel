//! The labels of the tmux menus built in Nix, as this side holds them: what is published (PUBLISHED), where Nix composes them and how wide
//! they may be (PLACES), and the text of the state file that publishes a language. English is never published: nix/tmux-texts.json, written
//! from the table by a test, gives Nix the fallbacks.

use daneel_i18n::{Lang, T, rowmenu, tmux};
use std::fmt::Write;
use std::sync::OnceLock;

/// Who fills a text's `{n}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slots {
    None,
    /// bar.rs's formats, `{n}` in order.
    Formats(&'static [&'static str]),
    /// Nix gives the format; the published value reads it from `@dnl_s_ID_n`.
    Nix,
    /// A shell script puts its values in: the value keeps the literal `{n}`.
    Script,
}

impl Slots {
    pub fn kind(self) -> &'static str {
        match self {
            Slots::None => "none",
            Slots::Formats(_) => "rust",
            Slots::Nix => "nix",
            Slots::Script => "script",
        }
    }
}

pub struct Pub {
    /// The option is `@dnl_t_<id>`.
    pub id: &'static str,
    pub t: &'static T,
    pub slots: Slots,
    /// Key names every language keeps as typed.
    pub keys: &'static [&'static str],
}

const fn plain(id: &'static str, t: &'static T) -> Pub {
    Pub {
        id,
        t,
        slots: Slots::None,
        keys: &[],
    }
}

const fn nix(id: &'static str, t: &'static T) -> Pub {
    Pub {
        id,
        t,
        slots: Slots::Nix,
        keys: &[],
    }
}

pub static PUBLISHED: &[Pub] = &[
    nix("pane_title", &tmux::PANE_TITLE),
    plain("clicks_go_to_app", &tmux::PANE_CLICKS_GO_TO_APP),
    plain("app_takes_no_clicks", &tmux::APP_TAKES_NO_CLICKS),
    plain("peek", &rowmenu::PEEK),
    plain("why_on_screen", &tmux::WHY_ON_SCREEN),
    plain("swap_with", &tmux::PANE_SWAP_WITH),
    plain("why_view", &tmux::WHY_VIEW),
    plain("why_one_pane", &tmux::WHY_ONE_PANE),
    plain("split", &tmux::PANE_SPLIT),
    plain("break_out_to_tab", &tmux::BREAK_OUT_TO_TAB),
    plain("break_out", &tmux::BREAK_OUT),
    plain("close_pane", &tmux::CLOSE_PANE),
    nix("split_title", &tmux::SPLIT_TITLE),
    plain("split_right", &tmux::SPLIT_RIGHT),
    plain("split_below", &tmux::SPLIT_BELOW),
    plain("split_left", &tmux::SPLIT_LEFT),
    plain("split_above", &tmux::SPLIT_ABOVE),
    nix("close_pane_q", &tmux::CLOSE_PANE_Q),
    plain("close", &tmux::PANE_CLOSE),
    plain("keep_it", &tmux::KEEP_IT),
];

/// One label as Nix composes it: the ids joined by " · ", then `symbols` columns of what Nix appends.
pub struct Row {
    pub ids: &'static [&'static str],
    pub symbols: usize,
}

pub struct Place {
    pub id: &'static str,
    /// Columns a row may take, in any language.
    pub budget: usize,
    /// The constraint the budget comes from.
    pub from: &'static str,
    pub rows: &'static [Row],
}

const fn row(ids: &'static [&'static str]) -> Row {
    Row { ids, symbols: 0 }
}

/// pane_title is in none: Nix cuts it to half the window.
pub static PLACES: &[Place] = &[
    Place {
        id: "pane",
        budget: 23,
        from: "nix/tmux/pane.nix, `why`: no label past the longest ticked one; the menu's place and its submenu's count on it",
        rows: &[
            // "  ✓" when on
            Row {
                ids: &["clicks_go_to_app"],
                symbols: 3,
            },
            row(&["app_takes_no_clicks"]),
            row(&["peek", "why_on_screen"]),
            row(&["swap_with"]),
            row(&["swap_with", "why_view"]),
            row(&["swap_with", "why_one_pane"]),
            row(&["split"]),
            row(&["split", "why_view"]),
            row(&["break_out_to_tab"]),
            row(&["break_out", "why_view"]),
            row(&["break_out", "why_one_pane"]),
            row(&["close_pane"]),
            row(&["close_pane", "why_view"]),
        ],
    },
    Place {
        id: "split_title",
        budget: 13,
        from: "nix/tmux/pane.nix, `splitX`: at 45 columns a wider submenu has no side with room",
        rows: &[row(&["split_title"])],
    },
    Place {
        id: "split",
        budget: 9,
        from: "nix/tmux/pane.nix, `splitX`: at 45 columns a wider submenu has no side with room",
        rows: &[
            row(&["split_right"]),
            row(&["split_below"]),
            row(&["split_left"]),
            row(&["split_above"]),
        ],
    },
    Place {
        id: "question",
        budget: 37,
        from: "a keyed menu at 45 columns cuts a label past 37",
        rows: &[row(&["close_pane_q"]), row(&["close"]), row(&["keep_it"])],
    },
];

/// What in a value would not survive the state file or a format: tmux reads it there, and nothing is escaped at run time.
pub fn guard(id: &str, value: &str, lang: Lang) -> Vec<String> {
    let mut out = Vec::new();
    let mut bad = |what: &str| out.push(format!("{id} {}: {what} in {value:?}", lang.code()));
    let b = value.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' if matches!(b.get(i + 1..i + 3), Some([b'0'..=b'9', b'}'])) => i += 2,
            b'{' | b'}' => bad("a brace that is no slot"),
            b'#' => bad("a #"),
            b'%' => bad("a %"),
            b'"' | b'\'' => bad("a quote"),
            b'\\' => bad("a backslash"),
            b'$' => bad("a $"),
            _ => {}
        }
        i += 1;
    }
    if value.chars().any(char::is_control) {
        bad("a control character");
    }
    // inside double quotes a home path, or a syntax error that rejects the whole file
    if value.starts_with('~') {
        bad("a leading ~");
    }
    // greys a menu item
    if value.starts_with('-') {
        bad("a leading -");
    }
    // lost from an argv value
    if value.ends_with(';') {
        bad("a trailing ;");
    }
    out
}

/// The faults of every published value of a language.
pub fn faults(lang: Lang) -> Vec<String> {
    PUBLISHED
        .iter()
        .flat_map(|p| guard(p.id, p.t.of(lang), lang))
        .collect()
}

fn fnv1a(hash: u32, bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(hash, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn stamp_of<'a>(lang: Lang, texts: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let hash = texts.fold(0x811c_9dc5, |h, (id, value)| {
        // a NUL after each, so that no two tables hash the same bytes
        fnv1a(
            fnv1a(fnv1a(fnv1a(h, id.as_bytes()), &[0]), value.as_bytes()),
            &[0],
        )
    });
    format!("{}-{hash:08x}", lang.code())
}

/// What `@dnl_t` holds once a language is published: "" for English, as an unset option reads.
pub fn stamp(lang: Lang) -> &'static str {
    static ES: OnceLock<String> = OnceLock::new();
    static PL: OnceLock<String> = OnceLock::new();
    let once = match lang {
        Lang::En => return "",
        Lang::Es => &ES,
        Lang::Pl => &PL,
    };
    once.get_or_init(|| stamp_of(lang, PUBLISHED.iter().map(|p| (p.id, p.t.of(lang)))))
}

/// The value as published: `{n}` reads the configuration's `@dnl_s_ID_n`, except where a script fills it.
fn value_into(out: &mut String, p: &Pub, lang: Lang) {
    let mut rest = p.t.of(lang);
    if p.slots != Slots::Script {
        while let Some(i) = rest.find('{') {
            // the guard holds every brace to be a slot's
            let Some(&n) = rest.as_bytes().get(i + 1) else {
                break;
            };
            out.push_str(&rest[..i]);
            let _ = write!(out, "#{{E:@dnl_s_{}_{}}}", p.id, char::from(n));
            rest = rest.get(i + 3..).unwrap_or("");
        }
    }
    out.push_str(rest);
}

/// The state file that publishes a language, which tmux sources. None for English (nothing is published), and when a value fails the
/// guard ([`faults`] says which): such a file is never written.
pub fn state_file_text(lang: Lang) -> Option<String> {
    if lang == Lang::En || !faults(lang).is_empty() {
        return None;
    }
    let mut out = format!(
        "# written by daneel's service: the tmux labels in {}\n",
        lang.code()
    );
    let mut undo = String::new();
    for p in PUBLISHED {
        let _ = write!(out, "set -g @dnl_t_{} '", p.id);
        value_into(&mut out, p, lang);
        out.push_str("'\n");
        let _ = write!(undo, "set -gu @dnl_t_{} ; ", p.id);
    }
    let _ = writeln!(
        out,
        "set -g @dnl_undo '{undo}set -gu @dnl_t ; set -gu @dnl_undo'"
    );
    // last: a file cut short never claims to be whole
    let _ = writeln!(out, "set -g @dnl_t '{}'", stamp(lang));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_i18n::{SURFACES, slots};
    use daneel_json::write_str;
    use daneel_term::columns;

    fn published(id: &str) -> &'static Pub {
        PUBLISHED
            .iter()
            .find(|p| p.id == id)
            .unwrap_or_else(|| panic!("{id} is not published"))
    }

    fn list<'a>(out: &mut String, items: impl IntoIterator<Item = &'a str>) {
        out.push('[');
        for (i, s) in items.into_iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            write_str(out, s);
        }
        out.push(']');
    }

    /// nix/tmux-texts.json: a line a text and a line a place, so that a diff shows what changed.
    fn json() -> String {
        let mut out = String::from("{\n  \"texts\": {\n");
        for (i, p) in PUBLISHED.iter().enumerate() {
            out.push_str("    ");
            write_str(&mut out, p.id);
            out.push_str(": {\"en\": ");
            write_str(&mut out, p.t.en);
            let _ = write!(
                out,
                ", \"slots\": {}, \"kind\": \"{}\"",
                slots(p.t.en).count_ones(),
                p.slots.kind()
            );
            if let Slots::Formats(f) = p.slots {
                out.push_str(", \"formats\": ");
                list(&mut out, f.iter().copied());
            }
            out.push_str(if i + 1 < PUBLISHED.len() {
                "},\n"
            } else {
                "}\n"
            });
        }
        out.push_str("  },\n  \"places\": {\n");
        for (i, place) in PLACES.iter().enumerate() {
            out.push_str("    ");
            write_str(&mut out, place.id);
            out.push_str(": [");
            for (j, r) in place.rows.iter().enumerate() {
                if j > 0 {
                    out.push_str(", ");
                }
                list(&mut out, r.ids.iter().copied());
            }
            out.push_str(if i + 1 < PLACES.len() { "],\n" } else { "]\n" });
        }
        out.push_str("  }\n}\n");
        out
    }

    fn mismatch(have: &str, made: &str) -> Option<&'static str> {
        (have != made).then_some(
            "nix/tmux-texts.json is not the table's: DANEEL_I18N_WRITE=1 cargo test -p daneel-client texts",
        )
    }

    #[test]
    fn the_tmux_texts_are_the_table() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../nix/tmux-texts.json");
        let made = json();
        if std::env::var_os("DANEEL_I18N_WRITE").is_some() {
            std::fs::write(file, &made).expect("write nix/tmux-texts.json");
        }
        let have = std::fs::read_to_string(file).unwrap_or_default();
        assert_eq!(mismatch(&have, &made), None);
        // and it is JSON, with every id
        let v = daneel_json::parse(&made).expect("JSON");
        let texts = v.get("texts").and_then(|t| t.as_object()).expect("texts");
        assert_eq!(texts.len(), PUBLISHED.len());
        let changed = made.replacen("Close pane", "Close pone", 1);
        assert_ne!(changed, made);
        assert!(mismatch(&changed, &made).is_some());
    }

    #[test]
    fn the_published_ids_are_unique_and_their_slots_said() {
        let mut seen = std::collections::HashSet::new();
        for p in PUBLISHED {
            assert!(seen.insert(p.id), "{} twice", p.id);
            assert!(
                p.id.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
                "{}",
                p.id
            );
            assert_eq!(slots(p.t.en) != 0, p.slots != Slots::None, "{}", p.id);
        }
    }

    #[test]
    fn no_tmux_text_holds_what_tmux_would_read() {
        for l in Lang::ALL {
            assert_eq!(faults(l), Vec::<String>::new());
        }
    }

    #[test]
    fn the_character_guard_can_fail() {
        for bad in [
            "a #{b}",
            "100%",
            "say \"x\"",
            "it's",
            "a\\b",
            "$HOME",
            "a }",
            "{ a",
            "{x}",
            "{10}",
            "a\nb",
            "a\tb",
            "~a",
            "-a",
            "a;",
        ] {
            for l in Lang::ALL {
                assert!(!guard("x", bad, l).is_empty(), "{bad:?} passed");
            }
        }
        for good in [
            "pane {0}",
            "{0} and {1}",
            "a, b: c · d… ▸",
            "a-b ~ ; c",
            "ñ ł ¿?",
        ] {
            assert_eq!(guard("x", good, Lang::Es), Vec::<String>::new());
        }
    }

    fn lost_keys(value: &str, keys: &[&'static str]) -> Vec<&'static str> {
        keys.iter()
            .copied()
            .filter(|k| !value.contains(k))
            .collect()
    }

    #[test]
    fn every_language_keeps_the_keys() {
        for p in PUBLISHED {
            for l in Lang::ALL {
                assert_eq!(
                    lost_keys(p.t.of(l), p.keys),
                    Vec::<&str>::new(),
                    "{} {}",
                    p.id,
                    l.code()
                );
            }
        }
    }

    #[test]
    fn a_translated_key_is_found() {
        let keys = &["prefix g", "prefix a"];
        assert_eq!(
            lost_keys("prefix g daneel · prefix x siguiente", keys),
            ["prefix a"]
        );
        assert!(lost_keys("prefix g daneel · prefix a siguiente", keys).is_empty());
    }

    /// The widest a slot is taken to be, the same for every language.
    fn samples(id: &str) -> &'static [&'static str] {
        match id {
            "pane_title" | "split_title" | "close_pane_q" => &["12"],
            _ => &[],
        }
    }

    struct Part {
        id: &'static str,
        t: &'static T,
        cut_ok: bool,
        args: &'static [&'static str],
    }

    fn width(parts: &[Part], symbols: usize, l: Lang) -> usize {
        let mut s = String::new();
        for (i, p) in parts.iter().enumerate() {
            if i > 0 {
                s.push_str(" · ");
            }
            let mut v = p.t.of(l).to_owned();
            for (n, a) in p.args.iter().enumerate() {
                v = v.replace(&format!("{{{n}}}"), a);
            }
            assert_eq!(slots(&v), 0, "{}: a slot without a sample", p.id);
            s.push_str(&v);
        }
        columns(&s) + symbols
    }

    /// English over its budget: the budget is wrong. Another language over it: too long, unless a part may be cut.
    fn row_faults(
        place: &str,
        budget: usize,
        from: &str,
        parts: &[Part],
        symbols: usize,
    ) -> Vec<String> {
        let cut_ok = parts.iter().any(|p| p.cut_ok);
        let ids: Vec<&str> = parts.iter().map(|p| p.id).collect();
        Lang::ALL
            .into_iter()
            .filter(|&l| l == Lang::En || !cut_ok)
            .filter_map(|l| {
                let w = width(parts, symbols, l);
                (w > budget).then(|| {
                    format!(
                        "{place} {} {}: {w} columns, {budget} at most ({from})",
                        ids.join(" + "),
                        l.code()
                    )
                })
            })
            .collect()
    }

    fn cut_ok(t: &T) -> bool {
        SURFACES
            .iter()
            .flat_map(|s| s.entries)
            .find(|e| std::ptr::eq(e.t, t))
            .expect("a text of the table")
            .cut_ok
    }

    #[test]
    fn the_tmux_labels_fit() {
        let mut faults = Vec::new();
        let mut placed = std::collections::HashSet::new();
        for place in PLACES {
            for r in place.rows {
                let parts: Vec<Part> = r
                    .ids
                    .iter()
                    .map(|&id| {
                        placed.insert(id);
                        let t = published(id).t;
                        Part {
                            id,
                            t,
                            cut_ok: cut_ok(t),
                            args: samples(id),
                        }
                    })
                    .collect();
                faults.extend(row_faults(
                    place.id,
                    place.budget,
                    place.from,
                    &parts,
                    r.symbols,
                ));
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
        let unplaced: Vec<&str> = PUBLISHED
            .iter()
            .map(|p| p.id)
            .filter(|id| !placed.contains(id))
            .collect();
        assert_eq!(unplaced, ["pane_title"], "a text with no width held");
    }

    #[test]
    fn the_width_check_can_fail() {
        static WIDE: T = T {
            en: "short",
            es: "abcdefghijklmnopqrstuvwxyzabcdefghijkl",
            pl: "short",
        };
        static LONG: T = T {
            en: "abcdefghij",
            es: "a",
            pl: "a",
        };
        let part = |t, cut_ok| {
            [Part {
                id: "x",
                t,
                cut_ok,
                args: &[],
            }]
        };
        assert_eq!(columns(WIDE.es), 38);
        let f = row_faults("p", 37, "why", &part(&WIDE, false), 0);
        assert!(
            f.len() == 1 && f[0].contains("x es: 38 columns, 37"),
            "{f:?}"
        );
        assert!(row_faults("p", 37, "why", &part(&WIDE, true), 0).is_empty());
        assert!(row_faults("p", 38, "why", &part(&WIDE, false), 0).is_empty());
        // the symbols count
        assert_eq!(row_faults("p", 38, "why", &part(&WIDE, false), 1).len(), 1);
        // an English over its budget, cut_ok or not
        let f = row_faults("p", 9, "why", &part(&LONG, true), 0);
        assert!(f.len() == 1 && f[0].contains(" en: 10 columns"), "{f:?}");
    }

    #[test]
    fn the_state_file_publishes_a_language() {
        assert_eq!(state_file_text(Lang::En), None);
        for l in [Lang::Es, Lang::Pl] {
            let text = state_file_text(l).expect("a file");
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), PUBLISHED.len() + 3);
            assert!(lines[0].starts_with("# ") && lines[0].ends_with(l.code()));
            for (p, line) in PUBLISHED.iter().zip(&lines[1..]) {
                assert!(
                    line.starts_with(&format!("set -g @dnl_t_{} '", p.id)) && line.ends_with('\''),
                    "{line}"
                );
            }
            assert_eq!(
                lines.last().copied(),
                Some(format!("set -g @dnl_t '{}'", stamp(l)).as_str())
            );
            assert_eq!(undo_faults(&text), Vec::<String>::new());
        }
        let es = state_file_text(Lang::Es).expect("a file");
        assert!(es.contains("set -g @dnl_t_close_pane 'Cerrar panel'\n"));
        assert!(es.contains("set -g @dnl_t_split_title 'panel #{E:@dnl_s_split_title_0} en 2'\n"));
    }

    #[test]
    fn a_script_keeps_its_markers() {
        static T2: T = T {
            en: "{0} of {1}",
            es: "{1}: {0}",
            pl: "{0} z {1}",
        };
        let as_published = |slots| {
            let p = Pub {
                id: "x",
                t: &T2,
                slots,
                keys: &[],
            };
            let mut out = String::new();
            value_into(&mut out, &p, Lang::Es);
            out
        };
        assert_eq!(as_published(Slots::Script), "{1}: {0}");
        assert_eq!(as_published(Slots::Nix), "#{E:@dnl_s_x_1}: #{E:@dnl_s_x_0}");
    }

    /// The options a state file sets and the ones its @dnl_undo unsets must be the same.
    fn undo_faults(text: &str) -> Vec<String> {
        let mut set = Vec::new();
        let mut unset = Vec::new();
        for line in text.lines() {
            let Some((name, value)) = line.strip_prefix("set -g ").and_then(|r| r.split_once(' '))
            else {
                continue;
            };
            set.push(name);
            if name == "@dnl_undo" {
                unset.extend(
                    value
                        .trim_matches('\'')
                        .split(" ; ")
                        .filter_map(|c| c.strip_prefix("set -gu ")),
                );
            }
        }
        let mut out: Vec<String> = set
            .iter()
            .filter(|n| !unset.contains(n))
            .map(|n| format!("{n} is set and not undone"))
            .collect();
        out.extend(
            unset
                .iter()
                .filter(|n| !set.contains(n))
                .map(|n| format!("{n} is undone and not set")),
        );
        out
    }

    #[test]
    fn an_undo_missing_an_id_is_found() {
        let text = state_file_text(Lang::Es).expect("a file");
        let cut = text.replacen("set -gu @dnl_t_close_pane ; ", "", 1);
        assert_ne!(cut, text);
        assert_eq!(
            undo_faults(&cut),
            ["@dnl_t_close_pane is set and not undone"]
        );
    }

    #[test]
    fn the_stamp_follows_language_and_text() {
        assert_eq!(stamp(Lang::En), "");
        assert!(stamp(Lang::Es).starts_with("es-") && stamp(Lang::Es).len() == 11);
        assert!(stamp(Lang::Pl).starts_with("pl-"));
        assert_ne!(stamp(Lang::Es)[3..], stamp(Lang::Pl)[3..]);
        let of = |v: &[(&str, &str)]| stamp_of(Lang::Es, v.iter().copied());
        let base = of(&[("a", "b"), ("c", "d")]);
        assert_eq!(base, of(&[("a", "b"), ("c", "d")]));
        assert_ne!(base, of(&[("a", "b"), ("c", "e")]));
        assert_ne!(base, of(&[("a", "bc"), ("", "d")]));
        // FNV-1a's published value for "a"
        assert_eq!(fnv1a(0x811c_9dc5, b"a"), 0xe40c_292c);
    }
}
