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
    if p.p.es.iter().any(|f| p.p.en.contains(f)) {
        out.push(format!("{}: Spanish is the English", p.id));
    }
    if p.p.pl.iter().any(|f| p.p.en.contains(f)) {
        out.push(format!("{}: Polish is the English", p.id));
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
    assert!(review(Lang::Es).contains("| MARK_SEEN | Mark seen | Marcar visto | row menu"));
}

/// Every text whose English names a glossary thing uses that thing's word in each language; and a thing's own word (a pane's, the
/// panel's) is not in a text whose English does not name it.
fn glossary_faults(
    entries: &[(&'static str, &'static str, &'static str, &'static str)],
) -> Vec<String> {
    let mut out = Vec::new();
    for (id, en, es, pl) in entries {
        for t in glossary::TERMS {
            for (l, text) in [(Lang::Es, es), (Lang::Pl, pl)] {
                let named = glossary::names(en, t);
                if named && !glossary::uses(text, t, l) {
                    out.push(format!(
                        "{id}: {:?} names {} but {} {:?} has not {:?}",
                        en,
                        t.id,
                        l.code(),
                        text,
                        t.of(l)
                    ));
                }
                if t.own && !named && glossary::uses(text, t, l) {
                    out.push(format!(
                        "{id}: {} {:?} uses {}'s word but {:?} does not name it",
                        l.code(),
                        text,
                        t.id,
                        en
                    ));
                }
            }
        }
    }
    out
}

fn all_texts() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let mut v: Vec<_> = every()
        .map(|(_, e)| (e.id, e.t.en, e.t.es, e.t.pl))
        .collect();
    for s in SURFACES {
        for p in s.plurals {
            v.push((p.id, p.p.en[1], p.p.es[1], p.p.pl[2]));
        }
    }
    v
}

#[test]
fn one_word_per_thing() {
    let faults = glossary_faults(&all_texts());
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    // every thing is named somewhere, or it is no glossary of these texts
    for t in glossary::TERMS {
        assert!(
            all_texts()
                .iter()
                .any(|(_, en, _, _)| glossary::names(en, t)),
            "{} names nothing",
            t.id
        );
    }
}

/// The negative of one_word_per_thing: a thing named with another word is found, as is a pane's word where English says panel, and a
/// word inside another ("pane" in "panel") is no name.
#[test]
fn the_glossary_check_can_fail() {
    let f = glossary_faults(&[("A", "Kill tab", "cerrar pestaña", "zabij kartę")]);
    assert!(f.len() == 1 && f[0].contains("names KILL but es"), "{f:?}");
    let f = glossary_faults(&[("B", "daneel panel", "panel de daneel", "tablica daneela")]);
    assert!(
        f.iter().any(|x| x.contains("names PANEL but es"))
            && f.iter().any(|x| x.contains("uses PANE's word")),
        "{f:?}"
    );
    let f = glossary_faults(&[("C", "close pane", "cerrar tablero", "zamknij panel")]);
    assert!(f.iter().any(|x| x.contains("uses PANEL's word")), "{f:?}");
    assert!(
        !glossary::names("daneel panel", &glossary::TERMS[0])
            && glossary::names("Close Pane", &glossary::TERMS[0])
    );
    assert!(
        glossary::names("view only · i types", &glossary::TERMS[7])
            && !glossary::names("only view", &glossary::TERMS[7])
    );
    assert!(glossary_faults(&[("D", "Peek", "Vistazo", "Zerknij")]).is_empty());
}
