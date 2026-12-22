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

/// A plural: no empty form, every form of every language with the English's slots, and Polish not the English.
#[test]
fn every_plural_has_its_forms() {
    let mut n = 0;
    for s in SURFACES {
        for p in s.plurals {
            n += 1;
            let want = slots(p.p.en[1]);
            let all: Vec<&str> =
                p.p.en
                    .iter()
                    .chain(&p.p.es)
                    .chain(&p.p.pl)
                    .copied()
                    .collect();
            for f in &all {
                assert!(!f.trim().is_empty(), "{}: an empty form", p.id);
                assert_eq!(slots(f), want, "{}: {f:?}", p.id);
            }
            assert!(
                p.p.pl.iter().all(|f| !p.p.en.contains(f)),
                "{}: Polish is the English",
                p.id
            );
            assert!(!p.note.is_empty(), "{}: where is it seen?", p.id);
        }
    }
    assert!(n >= 1, "{n}");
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
    }
    let e = PROBE.entries;
    assert!(e[0].t.of(Lang::Es).is_empty());
    assert!(!e[1].same && e[1].t.of(Lang::Es) == e[1].t.en);
    assert!(e[2].same && !e[2].cut_ok);
    assert!(e[3].same && e[3].cut_ok && e[3].t.es != e[3].t.en && e[3].t.pl != e[3].t.en);
    assert_eq!(e[1].id, "COPIED");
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
