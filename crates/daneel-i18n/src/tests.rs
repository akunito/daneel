use super::*;

fn every() -> impl Iterator<Item = (&'static Surface, &'static Entry)> {
    SURFACES
        .iter()
        .flat_map(|s| s.entries.iter().map(move |e| (*s, e)))
}

#[test]
fn no_text_is_empty_and_ids_are_unique() {
    let mut seen = std::collections::HashSet::new();
    for (s, e) in every() {
        for l in Lang::ALL {
            assert!(
                !e.t.of(l).trim().is_empty(),
                "{} {}: empty in {}",
                s.name,
                e.id,
                l.code()
            );
        }
        assert!(seen.insert(e.id), "{} twice", e.id);
    }
    for s in SURFACES {
        for p in s.plurals {
            assert!(seen.insert(p.id), "{} twice", p.id);
        }
    }
    assert!(seen.len() > 50, "{}", seen.len());
}

/// A translation equal to its English is a word left out, unless the id says it is the same word; and a `same` that no language uses any
/// more is a stale mark.
#[test]
fn a_translation_is_not_its_english_unless_marked() {
    for (_, e) in every() {
        let equal = [Lang::Es, Lang::Pl].map(|l| e.t.of(l) == e.t.en);
        if e.same {
            assert!(
                equal.iter().any(|&x| x),
                "{}: marked same, and neither is",
                e.id
            );
        } else {
            assert!(
                !equal.iter().any(|&x| x),
                "{}: {:?} equals its English, unmarked",
                e.id,
                e.t
            );
        }
    }
}

#[test]
fn every_language_has_the_same_slots() {
    for (_, e) in every() {
        for l in [Lang::Es, Lang::Pl] {
            assert_eq!(
                slots(e.t.of(l)),
                slots(e.t.en),
                "{} in {}: {:?}",
                e.id,
                l.code(),
                e.t
            );
        }
    }
}

/// What is wrong with a plural: an empty form, a form without the English's slots, Spanish or Polish left as the English, Polish with
/// one form for "few" and "many", no note of where it is seen.
fn plural_faults(p: &Plural) -> Vec<String> {
    let mut out = Vec::new();
    let want = slots(p.p.en[1]);
    for f in p.p.en.iter().chain(&p.p.es).chain(&p.p.pl) {
        if f.trim().is_empty() {
            out.push(format!("{}: an empty form", p.id));
        } else if slots(f) != want {
            out.push(format!("{}: {f:?} has not the English's slots", p.id));
        }
    }
    let es = p.p.es.iter().any(|f| p.p.en.contains(f));
    let pl = p.p.pl.iter().any(|f| p.p.en.contains(f));
    if p.same {
        if !es && !pl {
            out.push(format!("{}: marked same, and neither is", p.id));
        }
    } else {
        if es {
            out.push(format!("{}: Spanish is the English", p.id));
        }
        if pl {
            out.push(format!("{}: Polish is the English", p.id));
        }
    }
    if p.p.pl[1] == p.p.pl[2] {
        out.push(format!("{}: Polish few and many are one form", p.id));
    }
    if p.note.trim().is_empty() {
        out.push(format!("{}: where is it seen?", p.id));
    }
    out
}

#[test]
fn every_plural_has_its_forms() {
    let mut n = 0;
    for s in SURFACES {
        for p in s.plurals {
            n += 1;
            let faults = plural_faults(p);
            assert!(faults.is_empty(), "{faults:?}");
        }
    }
    assert!(n >= 5, "{n}");
}

/// The negative of every_plural_has_its_forms: each fault is found, and a right plural has none.
#[test]
#[expect(
    clippy::empty_docs,
    reason = "NOWHERE is the probe of a plural with no note"
)]
fn the_plural_check_can_fail() {
    texts! {
        PROBE = "probe";
        @plural RIGHT "seen here" = ["{0} pane", "{0} panes"], ["{0} panel", "{0} paneles"], ["{0} panel", "{0} panele", "{0} paneli"];
        @plural SLOT "seen here" = ["{0} pane", "{0} panes"], ["un panel", "{0} paneles"], ["{0} panel", "{0} panele", "{0} paneli"];
        @plural EMPTY "seen here" = ["{0} pane", "{0} panes"], ["{0} panel", "{0} paneles"], ["{0} panel", " ", "{0} paneli"];
        @plural COPIED "seen here" = ["{0} pane", "{0} panes"], ["{0} pane", "{0} panes"], ["{0} pane", "{0} panes", "{0} panes"];
        @plural FEW "seen here" = ["{0} pane", "{0} panes"], ["{0} panel", "{0} paneles"], ["{0} panel", "{0} paneli", "{0} paneli"];
        @plural NOWHERE " " = ["{0} pane", "{0} panes"], ["{0} panel", "{0} paneles"], ["{0} panel", "{0} panele", "{0} paneli"];
    }
    texts! {
        MARKS = "marks";
        @plural SAME [same] "seen here" = ["{0} error", "{0} error"], ["{0} error", "{0} errores"], ["{0} błąd", "{0} błędy", "{0} błędów"];
        @plural STALE [same] "seen here" = ["{0} pane", "{0} panes"], ["{0} panel", "{0} paneles"], ["{0} okno", "{0} okna", "{0} okien"];
    }
    assert_eq!(plural_faults(&MARKS.plurals[0]), Vec::<String>::new());
    assert!(
        plural_faults(&MARKS.plurals[1])
            .join("")
            .contains("neither is")
    );
    let p = PROBE.plurals;
    let faults = |i: usize| plural_faults(&p[i]).join("; ");
    assert_eq!(faults(0), "");
    assert!(faults(1).contains("\"un panel\" has not"), "{}", faults(1));
    assert!(faults(2).contains("an empty form"), "{}", faults(2));
    assert!(
        faults(3).contains("Spanish is the English") && faults(3).contains("Polish is the English"),
        "{}",
        faults(3)
    );
    assert!(faults(4).contains("few and many"), "{}", faults(4));
    assert!(faults(5).contains("where is it seen"), "{}", faults(5));
}

/// The negative of the three above: each finds what it is for.
#[test]
fn the_table_checks_can_fail() {
    assert_eq!(slots("{0} and {1}"), 0b11);
    assert_ne!(slots("{1} y {0}"), slots("{0} y"));
    // a slot is one digit, as Fill reads it: {10} is text to both
    assert_eq!(slots("{a} {} {10}"), 0);
    texts! {
        PROBE = "probe";
        EMPTY = "x", "", "y";
        COPIED = "Doctor", "Doctor", "Diagnostyka";
        MARKED [same] = "Panel", "Panel", "Panel";
        STALE [same, cut_ok] = "a", "b", "c";
        LINE [cut_with_line] = "a", "b", "c";
    }
    let e = PROBE.entries;
    assert!(e[0].t.of(Lang::Es).is_empty());
    assert!(!e[1].same && e[1].t.of(Lang::Es) == e[1].t.en);
    assert!(e[2].same && !e[2].cut_ok);
    assert!(e[3].same && e[3].cut_ok && e[3].t.es != e[3].t.en && e[3].t.pl != e[3].t.en);
    assert_eq!(e[1].id, "COPIED");
    assert!(e[4].cut_with_line && !e[4].cut_ok && !e[4].same && !e[3].cut_with_line);
}

#[test]
fn slots_are_filled_in_the_languages_order() {
    texts! {
        S = "s";
        TWO = "{0} of {1}", "{1}: {0}", "{0} z {1}";
    }
    assert_eq!(TWO.fill_in(Lang::En, &[&4, &"12"]).to_string(), "4 of 12");
    assert_eq!(TWO.fill_in(Lang::Es, &[&4, &"12"]).to_string(), "12: 4");
    // a brace that is no slot stays; a slot without its argument is left out
    texts! {
        S2 = "s";
        ODD = "{x} {0} {1}", "{x} {0} {1}", "{x} {0} {1}";
    }
    assert_eq!(ODD.fill_in(Lang::En, &[&"a"]).to_string(), "{x} a ");
    assert_eq!(S.entries.len() + S2.entries.len(), 2);
}

#[test]
fn polish_plurals() {
    let forms: Vec<usize> = [0, 1, 2, 4, 5, 11, 12, 14, 21, 22, 25, 112]
        .map(pl_form)
        .to_vec();
    assert_eq!(forms, [2, 0, 1, 1, 2, 2, 2, 2, 2, 1, 2, 2]);
    let p = P {
        en: ["{0} host", "{0} hosts"],
        es: ["{0} equipo", "{0} equipos"],
        pl: ["{0} komputer", "{0} komputery", "{0} komputerów"],
    };
    assert_eq!(p.of(Lang::En, 1), "{0} host");
    assert_eq!(p.of(Lang::En, 0), "{0} hosts");
    assert_eq!(p.of(Lang::Es, 2), "{0} equipos");
    assert_eq!(p.of(Lang::Pl, 22), "{0} komputery");
    assert_eq!(p.of(Lang::Pl, 112), "{0} komputerów");
}

/// The counts drawn with a number, at 0, 1, 2 and 5 in every language, through P::of.
#[test]
fn the_counts_take_their_form() {
    use menus::{COUNTS_ASKS, COUNTS_DONE, COUNTS_ERRORS, SNOOZED_PIECE};
    use notify::{BACK_ASKS, BACK_DONE, BACK_ERRORS};
    use settings::{
        DOCTOR_CHECKS, DOCTOR_NEED, HEADER_PENDING, HOSTS_ABOVE, MORE_HOSTS, N_FIELDS,
        PENDING_NOT_APPLIED, WRONG,
    };
    // per language, which of its forms 0, 1, 2 and 5 take
    let forms = |p: &P| {
        for (i, n) in [0, 1, 2, 5].into_iter().enumerate() {
            assert_eq!(p.of(Lang::En, n), p.en[[1, 0, 1, 1][i]], "{n}");
            assert_eq!(p.of(Lang::Es, n), p.es[[1, 0, 1, 1][i]], "{n}");
            assert_eq!(p.of(Lang::Pl, n), p.pl[[2, 0, 1, 2][i]], "{n}");
        }
    };
    for p in [
        &WRONG,
        &HEADER_PENDING,
        &HOSTS_ABOVE,
        &MORE_HOSTS,
        &N_FIELDS,
        &PENDING_NOT_APPLIED,
        &DOCTOR_CHECKS,
        &DOCTOR_NEED,
        &SNOOZED_PIECE,
        &COUNTS_ASKS,
        &COUNTS_ERRORS,
        &COUNTS_DONE,
        &BACK_ASKS,
        &BACK_ERRORS,
        &BACK_DONE,
    ] {
        forms(p);
    }
    let said = |p: &P, l, n| p.fill_in(l, n, &[&n]).to_string();
    assert_eq!(said(&N_FIELDS, Lang::En, 1), "1 field");
    assert_eq!(said(&N_FIELDS, Lang::En, 0), "0 fields");
    assert_eq!(said(&HOSTS_ABOVE, Lang::En, 1), "↑ 1 host above");
    assert_eq!(said(&MORE_HOSTS, Lang::En, 1), "↓ 1 more host");
    assert_eq!(said(&DOCTOR_CHECKS, Lang::En, 1), "1 check");
    assert_eq!(said(&DOCTOR_NEED, Lang::En, 1), "1 needs a person");
    assert_eq!(
        said(&PENDING_NOT_APPLIED, Lang::En, 1),
        "1 pending, not applied: esc again leaves it, A applies it"
    );
    assert_eq!(said(&N_FIELDS, Lang::Es, 1), "1 campo");
    assert_eq!(said(&N_FIELDS, Lang::Pl, 5), "5 pól");
}

/// The texts that were one and are parts now, and the counts whose English does not change: byte for byte what was drawn before.
#[test]
fn the_english_of_the_counts_is_as_it_was() {
    use menus::{COUNTS_ASKS, COUNTS_DONE, COUNTS_ERRORS, COUNTS_HEAD, SNOOZED_PIECE};
    use notify::{BACK_ASKS, BACK_DONE, BACK_ERRORS};
    use settings::{DOCTOR_CHECKS, DOCTOR_NEED, DOCTOR_OK, DOCTOR_OPTIONAL, HEADER_PENDING, WRONG};
    let en = Lang::En;
    let said = |p: &P, n: u64| p.fill_in(en, n, &[&n]).to_string();
    for n in [0u64, 2, 5] {
        assert_eq!(
            [
                said(&DOCTOR_CHECKS, n),
                DOCTOR_OK.fill_in(en, &[&n]).to_string(),
                said(&DOCTOR_NEED, n),
                said(&DOCTOR_OPTIONAL, n),
            ]
            .join(" · "),
            format!("{n} checks · {n} ok · {n} need a person · {n} optional")
        );
    }
    for n in [0u64, 1, 2, 5] {
        assert_eq!(
            [
                COUNTS_HEAD.of(en).to_owned(),
                said(&COUNTS_ASKS, n),
                said(&COUNTS_ERRORS, n),
                said(&COUNTS_DONE, n),
            ]
            .join(" · "),
            format!("needs you · {n} asks · {n} error · {n} done")
        );
        assert_eq!(said(&SNOOZED_PIECE, n), format!(" · {n} snoozed"));
        assert_eq!(said(&BACK_ASKS, n), format!("{n} asks"));
        assert_eq!(said(&BACK_ERRORS, n), format!("{n} error"));
        assert_eq!(said(&BACK_DONE, n), format!("{n} done"));
        assert_eq!(
            WRONG.fill_in(en, n, &[&"x", &n]).to_string(),
            format!("x{n} wrong")
        );
        assert_eq!(said(&HEADER_PENDING, n), format!("●{n} pending"));
    }
}

#[test]
fn decimals_follow_the_language() {
    let d = |l| {
        Decimal {
            value: 2.25,
            places: 1,
            lang: l,
        }
        .to_string()
    };
    assert_eq!(d(Lang::En), "2.2");
    assert_eq!(d(Lang::Es), "2,2");
    assert_eq!(d(Lang::Pl), "2,2");
    // no buffer to outgrow (audit: 1e62 overflowed one, and to_string panics on a fmt::Error)
    let big = Decimal {
        value: 1e300,
        places: 30,
        lang: Lang::Pl,
    }
    .to_string();
    assert_eq!(big.matches(',').count(), 1);
    assert!(big.len() > 330, "{}", big.len());
    assert_eq!(
        Decimal {
            value: 3.0,
            places: 0,
            lang: Lang::Es
        }
        .to_string(),
        "3"
    );
}

#[test]
fn auto_takes_a_reviewed_language_of_the_locale() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| pairs.iter().find(|p| p.0 == k).map(|p| p.1.to_owned())
    };
    let es = env(&[("LANG", "es_ES.UTF-8")]);
    // today: no language is reviewed, so auto is English on a Spanish desk, and Spanish is there only by its setting (one menu in
    // unreviewed Spanish and the rest in English is worse than English); the last landing adds Spanish here
    assert!(
        REVIEWED.is_empty(),
        "{REVIEWED:?}: a language joins only after its review"
    );
    assert_eq!(from_locale(es), Lang::En);
    assert_eq!(resolve(Choice::Auto, es), Lang::En);
    assert_eq!(resolve(Choice::Is(Lang::Es), es), Lang::Es);
    assert_eq!(resolve(Choice::Is(Lang::Pl), es), Lang::Pl);
    // once reviewed, auto takes it: by LC_ALL, then LC_MESSAGES, then LANG, the first set and not empty
    let es_too = |get| from_locale_in(&[Lang::Es], get);
    assert_eq!(from_locale_in(&[Lang::Es], es), Lang::Es);
    assert_eq!(es_too(env(&[])), Lang::En);
    assert_eq!(
        es_too(env(&[("LANG", "pl_PL.UTF-8")])),
        Lang::En,
        "Polish not reviewed"
    );
    assert_eq!(
        from_locale_in(&[Lang::Es, Lang::Pl], env(&[("LANG", "pl_PL.UTF-8")])),
        Lang::Pl
    );
    assert_eq!(
        es_too(env(&[("LC_ALL", "C"), ("LANG", "es_ES.UTF-8")])),
        Lang::En
    );
    assert_eq!(
        es_too(env(&[
            ("LC_ALL", ""),
            ("LC_MESSAGES", "es_ES"),
            ("LANG", "en_US")
        ])),
        Lang::Es
    );
    assert_eq!(
        es_too(env(&[("LC_MESSAGES", "C"), ("LANG", "es_ES.UTF-8")])),
        Lang::En,
        "the lab's pin"
    );
    for w in ["auto", "en", "es", "pl"] {
        assert_eq!(Choice::parse(w).map(Choice::word), Some(w));
    }
    assert_eq!(Choice::parse("fr"), None);
}

/// The review lists beside this crate are what the table makes: DANEEL_I18N_WRITE=1 writes them.
#[test]
fn the_review_lists_are_the_tables() {
    for l in [Lang::Es, Lang::Pl] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("review-{}.md", l.code()));
        let made = review(l);
        if std::env::var_os("DANEEL_I18N_WRITE").is_some() {
            std::fs::write(&path, &made).expect("write the review list");
        }
        let had = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            had == made,
            "{} is not the table's: DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n",
            path.display()
        );
    }
    // B with its place, C with its surface
    assert!(
        review(Lang::Es).contains(
            "| MARK_SEEN | Mark seen | Marcar visto | item: a done pane leaves the queue |"
        )
    );
    assert!(review(Lang::Es).contains("| CONFIG_MISSING | "));
}

/// A text of the table in its forms: an entry's one, a plural's two (en, es) and three (pl).
struct Forms {
    id: &'static str,
    en: Vec<&'static str>,
    es: Vec<&'static str>,
    pl: Vec<&'static str>,
}

fn all_forms() -> Vec<Forms> {
    let mut v: Vec<Forms> = every()
        .map(|(_, e)| Forms {
            id: e.id,
            en: vec![e.t.en],
            es: vec![e.t.es],
            pl: vec![e.t.pl],
        })
        .collect();
    for s in SURFACES {
        for p in s.plurals {
            v.push(Forms {
                id: p.id,
                en: p.p.en.to_vec(),
                es: p.p.es.to_vec(),
                pl: p.p.pl.to_vec(),
            });
        }
    }
    v
}

fn term(id: &str) -> &'static glossary::Term {
    glossary::TERMS.iter().find(|t| t.id == id).expect("a term")
}

/// Every text whose English names a glossary thing (in any of its forms) uses that thing's word in each form of each language; and a
/// thing's own word (a pane's, the panel's) is in no form of a text whose English does not name it.
fn glossary_faults(texts: &[Forms]) -> Vec<String> {
    let mut out = Vec::new();
    for x in texts {
        for t in glossary::TERMS {
            if t.except.contains(&x.id) {
                continue;
            }
            let named = x.en.iter().any(|e| glossary::names(e, t, Lang::En));
            for (l, forms) in [(Lang::Es, &x.es), (Lang::Pl, &x.pl)] {
                for text in forms {
                    let uses = glossary::names(text, t, l);
                    if named && !uses {
                        out.push(format!(
                            "{}: {:?} names {} but {} {:?} has not {:?}",
                            x.id,
                            x.en,
                            t.id,
                            l.code(),
                            text,
                            t.of(l)
                        ));
                    }
                    if t.own && !named && uses {
                        out.push(format!(
                            "{}: {} {:?} uses {}'s word but {:?} does not name it",
                            x.id,
                            l.code(),
                            text,
                            t.id,
                            x.en
                        ));
                    }
                }
            }
        }
    }
    out
}

/// The terms no text's English names.
fn unnamed(texts: &[Forms]) -> Vec<&'static str> {
    glossary::TERMS
        .iter()
        .filter(|t| {
            !texts
                .iter()
                .any(|x| x.en.iter().any(|e| glossary::names(e, t, Lang::En)))
        })
        .map(|t| t.id)
        .collect()
}

#[test]
fn one_word_per_thing() {
    let texts = all_forms();
    let faults = glossary_faults(&texts);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert_eq!(unnamed(&texts), Vec::<&str>::new(), "a term no text names");
}

/// The negative of one_word_per_thing: a thing named with another word is found in Spanish and in Polish alone, in a plural's other
/// form, a pane's word where English says panel, a term no text names; and a word inside another is no name.
#[test]
fn the_glossary_check_can_fail() {
    let one = |id, en, es, pl| Forms {
        id,
        en: vec![en],
        es: vec![es],
        pl: vec![pl],
    };
    let f = glossary_faults(&[one("A", "Kill tab", "cerrar pestaña", "zabij kartę")]);
    assert!(f.len() == 1 && f[0].contains("names KILL but es"), "{f:?}");
    let f = glossary_faults(&[one("A", "Kill tab", "matar pestaña", "zamknij kartę")]);
    assert!(f.len() == 1 && f[0].contains("names KILL but pl"), "{f:?}");
    let f = glossary_faults(&[one(
        "B",
        "daneel panel",
        "panel de daneel",
        "tablica daneela",
    )]);
    assert!(
        f.iter().any(|x| x.contains("names PANEL but es"))
            && f.iter().any(|x| x.contains("uses PANE's word")),
        "{f:?}"
    );
    let f = glossary_faults(&[one(
        "C",
        "split the pane",
        "dividir el tablero",
        "podziel panel",
    )]);
    assert!(f.iter().any(|x| x.contains("uses PANEL's word")), "{f:?}");
    let plural = Forms {
        id: "D",
        en: vec!["{0} pane", "{0} panes"],
        es: vec!["{0} hoja", "{0} paneles"],
        pl: vec!["{0} panel", "{0} panele", "{0} okien"],
    };
    let f = glossary_faults(&[plural]);
    assert!(
        f.iter().any(|x| x.contains("\"{0} hoja\""))
            && f.iter().any(|x| x.contains("\"{0} okien\"")),
        "{f:?}"
    );
    assert_eq!(
        unnamed(&[one("E", "Peek", "Vistazo", "Zerknij")]).len(),
        glossary::TERMS.len() - 1
    );
    assert!(
        !glossary::names("daneel panel", term("PANE"), Lang::En)
            && glossary::names("Close Pane", term("CLOSE_PANE"), Lang::En)
    );
    assert!(
        glossary::names("killed", term("KILL"), Lang::En)
            && !glossary::names("unsnooze", term("SNOOZE"), Lang::En)
    );
    // a word in a row of another term is that term's: "view only" is no VIEW
    assert!(
        !glossary::names("view only · i types", term("VIEW"), Lang::En)
            && glossary::names("close view", term("VIEW"), Lang::En)
    );
    assert!(glossary_faults(&[one("F", "Peek", "Vistazo", "Zerknij")]).is_empty());
}

/// What of another language a review list's head holds: that language's questions, its glossary words (whole, the stems' letters)
/// that are not this one's, and README.es.md in the Polish one.
fn foreign_in_head(head: &str, l: Lang) -> Vec<String> {
    let other = if l == Lang::Es { Lang::Pl } else { Lang::Es };
    let mut out: Vec<String> = glossary::questions(other)
        .iter()
        .filter(|q| head.contains(q.ask))
        .map(|q| q.ask.chars().take(20).collect::<String>())
        .collect();
    for t in glossary::TERMS {
        for w in t.of(other) {
            let w = w.trim_end_matches('*');
            let mine = t.of(l).iter().any(|m| m.trim_end_matches('*') == w);
            if !mine && w.chars().count() > 3 && head.contains(w) {
                out.push(w.to_owned());
            }
        }
    }
    if l == Lang::Pl && head.contains("README.es.md") {
        out.push("README.es.md".to_owned());
    }
    out
}

fn head_of(list: &str) -> &str {
    &list[..list.find("## B. ").expect("part B")]
}

/// Each review list holds its own language's questions and words: none of another's (audit: the Polish list opened with the Spanish
/// questions).
#[test]
fn a_review_list_is_of_its_language() {
    for l in [Lang::Es, Lang::Pl] {
        let list = review(l);
        let f = foreign_in_head(head_of(&list), l);
        assert!(f.is_empty(), "{}: {f:?}", l.code());
    }
}

/// Its negative: a Polish head with a Spanish question, or a Spanish word, is found; and the Spanish head with a Polish one.
#[test]
fn a_foreign_head_is_found() {
    let pl = review(Lang::Pl);
    let with = format!("{}{}\n", head_of(&pl), glossary::questions(Lang::Es)[0].ask);
    assert!(!foreign_in_head(&with, Lang::Pl).is_empty());
    assert!(foreign_in_head(&format!("{} tablero", head_of(&pl)), Lang::Pl) == ["tablero"]);
    let es = review(Lang::Es);
    assert!(foreign_in_head(&format!("{} zabij", head_of(&es)), Lang::Es) == ["zabij"]);
}

/// Where a word of the design's own comes in: a board, a phase, a ticket (`(board 23)` was in four descriptions, in every language).
fn names_the_design(s: &str) -> bool {
    let l = s.to_lowercase();
    let numbered = |word: &str| {
        l.match_indices(word)
            .any(|(i, w)| l[i + w.len()..].starts_with(|c: char| c.is_ascii_digit()))
    };
    // a ticket: two to five capitals, a hyphen, two digits or more (ABC-12, WXYZ-345; not UTF-8, x86-64)
    let b = s.as_bytes();
    let ticket = (0..b.len()).any(|i| {
        let caps = b[i..].iter().take_while(|c| c.is_ascii_uppercase()).count();
        let starts = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        let digits = b
            .get(i + caps + 1..)
            .map_or(0, |r| r.iter().take_while(|c| c.is_ascii_digit()).count());
        starts && (2..=5).contains(&caps) && b.get(i + caps) == Some(&b'-') && digits >= 2
    });
    // a design note's id in brackets: (D6d), (D4a), (F5)
    let note = s.match_indices('(').any(|(i, _)| {
        let r = &b[i + 1..];
        r.first()
            .is_some_and(|c| matches!(c, b'D' | b'F' | b'N' | b'M'))
            && r.get(1).is_some_and(u8::is_ascii_digit)
            && r[1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric())
                .count()
                <= 3
            && r[1..].iter().find(|c| !c.is_ascii_alphanumeric()) == Some(&b')')
    });
    numbered("board ")
        || numbered("boards ")
        || numbered("phase ")
        || numbered("tablero ")
        || numbered("fase ")
        || numbered("tablica ")
        || numbered("etap ")
        || note
        || l.contains("ticket")
        || ticket
}

/// A text for a person never names a board, a phase or a ticket of the design.
#[test]
fn no_text_names_the_design() {
    for (s, e) in every() {
        for l in Lang::ALL {
            assert!(
                !names_the_design(e.t.of(l)),
                "{} {}: {:?}",
                s.name,
                e.id,
                e.t.of(l)
            );
        }
    }
    for s in SURFACES {
        for p in s.plurals {
            for f in p.p.en.iter().chain(&p.p.es).chain(&p.p.pl) {
                assert!(!names_the_design(f), "{} {}: {f:?}", s.name, p.id);
            }
        }
    }
}

/// It can fail: each spelling, and not on the words that look like it.
#[test]
fn the_design_guard_sees_each_spelling() {
    for bad in [
        "shown on the line (board 23)",
        "Board 7: the panel",
        "as in phase 2",
        "see the ticket",
        "fixed by ABC-12",
        "WXYZ-345 says",
    ] {
        assert!(names_the_design(bad), "{bad}");
    }
    for good in [
        "the board's keys",
        "a phase of the moon",
        "UTF-8 text",
        "the Ctrl-A key",
        "x86-64",
        "a tab board",
    ] {
        assert!(!names_the_design(good), "{good}");
    }
}

/// The pairs of English and translation that stand in more than one row of a review list (each is to be read once).
fn repeated_pairs(list: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut twice = Vec::new();
    // the texts' table only: the glossary above it names words, not lines
    let texts = list.split_once("## B. ").map_or(list, |(_, t)| t);
    for row in texts
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| id ") && !l.starts_with("| thing "))
    {
        let cells: Vec<&str> = row.split(" | ").collect();
        if cells.len() < 4 {
            continue;
        }
        let pair = format!("{} | {}", cells[1], cells[2]);
        if !seen.insert(pair.clone()) {
            twice.push(pair);
        }
    }
    twice
}

#[test]
fn a_review_list_has_no_line_twice() {
    for l in [Lang::Es, Lang::Pl] {
        let list = crate::review(l);
        assert_eq!(repeated_pairs(&list), Vec::<String>::new(), "{l:?}");
        // and the check sees a row twice
        let row = list
            .lines()
            .find(|r| r.starts_with("| ") && r.contains(" | Snooze {0} m | "))
            .expect("the snooze row");
        let doubled = format!("{list}{row}\n");
        assert_eq!(repeated_pairs(&doubled).len(), 1, "{l:?}");
    }
}

/// What is wrong with a language's questions: more than twelve, or one whose proposal is not among its choices, or with fewer than two.
fn question_faults(qs: &[glossary::Question]) -> Vec<String> {
    let mut out = Vec::new();
    if qs.len() > 12 {
        out.push(format!("{} questions: twelve at most", qs.len()));
    }
    for q in qs {
        if q.choices.len() < 2 || !q.choices.contains(&q.proposal) || q.why.trim().is_empty() {
            out.push(q.ask.chars().take(40).collect());
        }
    }
    out
}

#[test]
fn a_review_lists_questions_are_few_and_each_has_its_proposal() {
    for l in [Lang::Es, Lang::Pl] {
        assert_eq!(
            question_faults(glossary::questions(l)),
            Vec::<String>::new(),
            "{l:?}"
        );
    }
    let bad = glossary::Question {
        ask: "a",
        choices: &["x", "y"],
        proposal: "z",
        why: "w",
    };
    assert_eq!(question_faults(std::slice::from_ref(&bad)).len(), 1);
    let one = glossary::Question {
        ask: "a",
        choices: &["x", "y"],
        proposal: "x",
        why: "w",
    };
    let many: Vec<glossary::Question> = (0..13).map(|_| glossary::Question { ..one }).collect();
    assert_eq!(question_faults(&many), ["13 questions: twelve at most"]);
}

/// The texts of part B that are not there, or say no place: each names exactly where it is drawn.
fn daily_faults(screens: &[crate::daily::Screen]) -> Vec<String> {
    let mut out = Vec::new();
    for s in screens {
        for (surface, id) in s.rows {
            let note = surface
                .entries
                .iter()
                .find(|e| e.id == *id)
                .map(|e| e.note)
                .or_else(|| surface.plurals.iter().find(|p| p.id == *id).map(|p| p.note));
            match note {
                None => out.push(format!("{id}: not in {}", surface.name)),
                Some(n) if n.trim().is_empty() => out.push(format!("{id}: no place")),
                Some(_) => {}
            }
        }
    }
    out
}

#[test]
fn each_daily_text_is_there_and_says_where() {
    use crate::daily::Screen;
    assert_eq!(daily_faults(crate::daily::DAILY), Vec::<String>::new());
    static GONE: [Screen; 1] = [Screen {
        name: "x",
        rows: &[(&crate::rowmenu::ROWMENU, "NO_SUCH_ID")],
    }];
    assert_eq!(
        daily_faults(&GONE),
        ["NO_SUCH_ID: not in row menu (panel: . or right click on a row)"]
    );
    static T_BARE: crate::T = crate::T {
        en: "x",
        es: "y",
        pl: "z",
    };
    static BARE_SURFACE: crate::Surface = crate::Surface {
        name: "s",
        entries: &[crate::Entry {
            id: "BARE",
            t: &T_BARE,
            same: false,
            cut_ok: false,
            cut_with_line: false,
            note: "",
        }],
        plurals: &[],
    };
    static BARE: [Screen; 1] = [Screen {
        name: "x",
        rows: &[(&BARE_SURFACE, "BARE")],
    }];
    assert_eq!(daily_faults(&BARE), ["BARE: no place"]);
}

/// The ids of the tables that a review list does not show exactly once (in its rows' id cells, below the glossary).
fn ids_not_once(list: &str) -> Vec<String> {
    let texts = list.split_once("## B. ").map_or(list, |(_, t)| t);
    let mut count: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for row in texts
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| id "))
    {
        if let Some(ids) = row.split(" | ").next() {
            for id in ids.trim_start_matches("| ").split(", ") {
                *count.entry(id).or_default() += 1;
            }
        }
    }
    let mut out = Vec::new();
    for s in crate::SURFACES {
        for id in s
            .entries
            .iter()
            .map(|e| e.id)
            .chain(s.plurals.iter().map(|p| p.id))
        {
            // an id in two surfaces stands twice, once each: none is today, and this would say so
            let n = count.get(id).copied().unwrap_or(0);
            if n != 1 {
                out.push(format!("{id} ×{n}"));
            }
        }
    }
    out
}

#[test]
fn a_review_list_shows_every_text_once() {
    for l in [Lang::Es, Lang::Pl] {
        let list = crate::review(l);
        assert_eq!(ids_not_once(&list), Vec::<String>::new(), "{l:?}");
        // a row taken out is found
        let without: String = list
            .lines()
            .filter(|r| !r.starts_with("| CONFIG_MISSING"))
            .map(|r| format!("{r}\n"))
            .collect();
        assert_eq!(ids_not_once(&without), ["CONFIG_MISSING ×0"], "{l:?}");
    }
}
