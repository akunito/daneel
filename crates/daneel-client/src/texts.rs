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
    /// Key names every language keeps as typed; a key the configuration chooses (keys.prefix.*) is a slot, kept with its word:
    /// `prefix {0}`.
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

/// One label as Nix composes it: the ids joined by " · ", then the `tail` of symbols Nix appends.
pub struct Row {
    pub ids: &'static [&'static str],
    pub tail: &'static str,
}

pub struct Place {
    pub id: &'static str,
    /// Columns a row may take, in any language.
    pub budget: usize,
    /// Bytes a row may take: tmux cuts a menu item by strlen, not by columns (3.8a, menu.c:98-122; measured: at 45 columns a 24-column,
    /// 48-byte Polish label was cut). The limit is the client's width - 4 - the key's length + 3.
    pub bytes: usize,
    /// The constraint the budgets come from.
    pub from: &'static str,
    pub rows: &'static [Row],
}

const fn row(ids: &'static [&'static str]) -> Row {
    Row { ids, tail: "" }
}

/// pane_title is in none: Nix cuts it to half the window.
pub static PLACES: &[Place] = &[
    Place {
        id: "pane",
        budget: 23,
        // not 23: the English "Swap with… · one pane" is 21 columns and 24 bytes. tmux cuts by bytes at 45 columns past 37 for a lit row
        // with a one-letter key and 41 for a greyed one (no key; its "-" counts, menu.c): 33 is a margin under both (audit, measured)
        bytes: 33,
        from: "nix/tmux/pane.nix, `why`: no label past the longest ticked one; the menu's place and its submenu's count on it. In bytes, a margin under tmux's cut at 45 columns (37 for a lit row, 41 greyed)",
        rows: &[
            // ticked when on
            Row {
                ids: &["clicks_go_to_app"],
                tail: "  ✓",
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
        bytes: 13,
        from: "nix/tmux/pane.nix, `splitX`: at 45 columns a wider submenu has no side with room; in bytes a chosen margin (tmux only measures a title)",
        rows: &[row(&["split_title"])],
    },
    Place {
        id: "split",
        budget: 9,
        bytes: 9,
        // tmux's width is the larger of the title's and label + 4 (menu.c:156 counts the title). Measured: "split pane 0" with
        // "Izquierda (l)" draws 17 wide, the English with a one-digit index 16
        from: "nix/tmux/pane.nix, `splitX`: at 45 columns a wider submenu has no side with room; in bytes a chosen margin, under tmux's cut at 37. pane.nix's placement reads popup_width, so one column more in a translation is accepted there",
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
        bytes: 37,
        from: "a keyed menu at 45 columns cuts a label past 37 bytes",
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
    faults_of(PUBLISHED, lang)
}

fn faults_of(table: &[Pub], lang: Lang) -> Vec<String> {
    table
        .iter()
        .flat_map(|p| guard(p.id, p.t.of(lang), lang))
        .collect()
}

fn fnv1a(hash: u32, bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(hash, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// Of the file's body, not of the raw words: a change of the published form with the same words has to republish.
fn stamp_of(lang: Lang, body: &str) -> String {
    format!(
        "{}-{:08x}",
        lang.code(),
        fnv1a(0x811c_9dc5, body.as_bytes())
    )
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
    once.get_or_init(|| stamp_of(lang, &body_of(PUBLISHED, lang)))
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

/// Every line of the state file before the stamp's.
fn body_of(table: &[Pub], lang: Lang) -> String {
    let mut out = format!(
        "# written by daneel's service: the tmux labels in {}\n",
        lang.code()
    );
    let mut undo = String::new();
    for p in table {
        let _ = write!(out, "set -g @dnl_t_{} '", p.id);
        value_into(&mut out, p, lang);
        out.push_str("'\n");
        let _ = write!(undo, "set -gu @dnl_t_{} ; ", p.id);
    }
    let _ = writeln!(
        out,
        "set -g @dnl_undo '{undo}set -gu @dnl_t ; set -gu @dnl_undo'"
    );
    out
}

fn checked_body(table: &[Pub], lang: Lang) -> Result<Option<String>, Vec<String>> {
    if lang == Lang::En {
        return Ok(None);
    }
    let faults = faults_of(table, lang);
    if faults.is_empty() {
        Ok(Some(body_of(table, lang)))
    } else {
        Err(faults)
    }
}

/// The state file that publishes a language, which tmux sources. None for English (nothing is published); the faults when a value fails
/// the guard: such a file is never written.
pub fn state_file_text(lang: Lang) -> Result<Option<String>, Vec<String>> {
    Ok(checked_body(PUBLISHED, lang)?.map(|mut out| {
        // last: a file cut short never claims to be whole
        let _ = writeln!(out, "set -g @dnl_t '{}'", stamp(lang));
        out
    }))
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

    /// Nix takes `slots` for a count and fills {0}..{n-1}: a gap would fill the wrong ones.
    fn slot_gaps(table: &[Pub]) -> Vec<String> {
        let mut out = Vec::new();
        for p in table {
            for l in Lang::ALL {
                let mask = slots(p.t.of(l));
                if mask & mask.wrapping_add(1) != 0 {
                    out.push(format!("{} {}: its slots skip a number", p.id, l.code()));
                }
            }
        }
        out
    }

    #[test]
    fn the_slots_run_from_zero() {
        assert_eq!(slot_gaps(PUBLISHED), Vec::<String>::new());
        static GAP: T = T {
            en: "{0} {1}",
            es: "{1}",
            pl: "{0} {2}",
        };
        assert_eq!(
            slot_gaps(&[nix("x", &GAP)]),
            [
                "x es: its slots skip a number",
                "x pl: its slots skip a number"
            ]
        );
    }

    #[test]
    fn no_tmux_text_holds_what_tmux_would_read() {
        for l in Lang::ALL {
            assert_eq!(faults(l), Vec::<String>::new());
        }
    }

    #[test]
    fn the_character_guard_can_fail() {
        // one class a case: a second rule tripping would hide the loss of the first
        for (bad, what) in [
            ("a #b", "a #"),
            ("100%", "a %"),
            ("say \"x\"", "a quote"),
            ("it's", "a quote"),
            ("a\\b", "a backslash"),
            ("$HOME", "a $"),
            ("a }", "a brace that is no slot"),
            ("{ a", "a brace that is no slot"),
            ("{x}", "a brace that is no slot"),
            ("{10}", "a brace that is no slot"),
            ("a\nb", "a control character"),
            ("a\tb", "a control character"),
            ("~a", "a leading ~"),
            ("-a", "a leading -"),
            ("a;", "a trailing ;"),
        ] {
            for l in Lang::ALL {
                let found = guard("x", bad, l);
                let want = format!("x {}: {what} in {bad:?}", l.code());
                assert!(
                    !found.is_empty() && found.iter().all(|f| *f == want),
                    "{bad:?}: {found:?}"
                );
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
        // keys.prefix.*: the key is a slot, and a translation keeps the slot with its word, or it fails
        let slotted = &["prefix {0}", "prefix {1}"];
        assert!(lost_keys("prefix {0} daneel · prefix {1} siguiente", slotted).is_empty());
        assert_eq!(
            lost_keys("prefix {0} daneel · prefijo siguiente", slotted),
            ["prefix {1}"]
        );
        assert_eq!(
            lost_keys("prefix g daneel · prefix {1} siguiente", slotted),
            ["prefix {0}"]
        );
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

    fn composed(parts: &[Part], tail: &str, l: Lang) -> String {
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
        s.push_str(tail);
        s
    }

    /// English over its budget: the budget is wrong. Another language over it: too long, unless a part may be cut.
    fn row_faults(
        place: &str,
        (budget, bytes): (usize, usize),
        from: &str,
        parts: &[Part],
        tail: &str,
    ) -> Vec<String> {
        let cut_ok = parts.iter().any(|p| p.cut_ok);
        let ids: Vec<&str> = parts.iter().map(|p| p.id).collect();
        Lang::ALL
            .into_iter()
            .filter(|&l| l == Lang::En || !cut_ok)
            .filter_map(|l| {
                let s = composed(parts, tail, l);
                let (w, n) = (columns(&s), s.len());
                (w > budget || n > bytes).then(|| {
                    format!(
                        "{place} {} {}: {w} columns, {budget} at most; {n} bytes, {bytes} at most ({from})",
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
                    (place.budget, place.bytes),
                    place.from,
                    &parts,
                    r.tail,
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
        let check = |budget, t, cut_ok, tail| {
            row_faults("p", (budget, budget), "why", &part(t, cut_ok), tail)
        };
        let f = check(37, &WIDE, false, "");
        assert!(
            f.len() == 1 && f[0].contains("x es: 38 columns, 37"),
            "{f:?}"
        );
        assert!(check(37, &WIDE, true, "").is_empty());
        assert!(check(38, &WIDE, false, "").is_empty());
        // the tail counts
        assert_eq!(check(38, &WIDE, false, "!").len(), 1);
        // an English over its budget, cut_ok or not
        let f = check(9, &LONG, true, "");
        assert!(f.len() == 1 && f[0].contains(" en: 10 columns"), "{f:?}");
        // the columns fit, the bytes do not
        static HEAVY: T = T {
            en: "short",
            es: "short",
            pl: "abcdefghijklmnopqrstuvłłłłłłłł",
        };
        assert_eq!((columns(HEAVY.pl), HEAVY.pl.len()), (30, 38));
        let f = check(37, &HEAVY, false, "");
        assert!(
            f.len() == 1 && f[0].contains("x pl: 30 columns, 37 at most; 38 bytes, 37"),
            "{f:?}"
        );
        assert!(check(38, &HEAVY, false, "").is_empty());
    }

    fn file(l: Lang) -> String {
        state_file_text(l).expect("no fault").expect("not English")
    }

    #[test]
    fn a_value_that_fails_the_guard_makes_no_file() {
        static BAD: T = T {
            en: "a",
            es: "a #b",
            pl: "a",
        };
        let table = [plain("x", &BAD)];
        assert_eq!(checked_body(&table, Lang::En), Ok(None));
        assert_eq!(
            checked_body(&table, Lang::Es),
            Err(vec!["x es: a # in \"a #b\"".to_owned()])
        );
        assert!(matches!(checked_body(&table, Lang::Pl), Ok(Some(_))));
    }

    #[test]
    fn the_state_file_publishes_a_language() {
        assert_eq!(state_file_text(Lang::En), Ok(None));
        for l in [Lang::Es, Lang::Pl] {
            let text = file(l);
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
        let es = file(Lang::Es);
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
        let text = file(Lang::Es);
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
        // of every line before the stamp's
        let text = file(Lang::Es);
        let last = text.trim_end().rfind('\n').expect("lines") + 1;
        assert_eq!(stamp_of(Lang::Es, &text[..last]), stamp(Lang::Es));
        static A: T = T {
            en: "{0}",
            es: "a {0}",
            pl: "{0}",
        };
        static B: T = T {
            en: "{0}",
            es: "b {0}",
            pl: "{0}",
        };
        let of = |t, slots| {
            let table = [Pub {
                id: "x",
                t,
                slots,
                keys: &[],
            }];
            stamp_of(Lang::Es, &body_of(&table, Lang::Es))
        };
        assert_eq!(of(&A, Slots::Nix), of(&A, Slots::Nix));
        assert_ne!(of(&A, Slots::Nix), of(&B, Slots::Nix));
        // the same words, published in another form
        assert_ne!(of(&A, Slots::Script), of(&A, Slots::Nix));
        // FNV-1a's published value for "a"
        assert_eq!(fnv1a(0x811c_9dc5, b"a"), 0xe40c_292c);
    }
}
