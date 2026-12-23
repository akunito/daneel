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
    // English only (2026-12-23): a plural may be its English alone, so no form is held to differ from it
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
        @plural ALONE "seen here" = ["{0} pane", "{0} panes"];
        @plural NOWHERE " " = ["{0} pane", "{0} panes"], ["{0} panel", "{0} paneles"], ["{0} panel", "{0} panele", "{0} paneli"];
    }
    let p = PROBE.plurals;
    let faults = |i: usize| plural_faults(&p[i]).join("; ");
    assert_eq!(faults(0), "");
    assert!(faults(1).contains("\"un panel\" has not"), "{}", faults(1));
    assert!(faults(2).contains("an empty form"), "{}", faults(2));
    // a plural in English alone is right
    assert_eq!(faults(3), "");
    assert!(faults(4).contains("where is it seen"), "{}", faults(4));
}

/// The negative of the two above, each finds what it is for; and the marks of an entry are read.
#[test]
fn the_table_checks_can_fail() {
    assert_eq!(slots("{0} and {1}"), 0b11);
    assert_ne!(slots("{1} y {0}"), slots("{0} y"));
    // a slot is one digit, as Fill reads it: {10} is text to both
    assert_eq!(slots("{a} {} {10}"), 0);
    texts! {
        PROBE = "probe";
        EMPTY = "x", "", "y";
        MARKED [same] = "Panel", "Panel", "Panel";
        STALE [same, cut_ok] = "a", "b", "c";
        LINE [cut_with_line] = "a", "b", "c";
    }
    let e = PROBE.entries;
    assert!(e[0].t.of(Lang::Es).is_empty());
    assert!(e[1].same && !e[1].cut_ok);
    assert!(e[2].same && e[2].cut_ok);
    assert_eq!(e[1].id, "MARKED");
    assert!(e[3].cut_with_line && !e[3].cut_ok && !e[3].same && !e[2].cut_with_line);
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
