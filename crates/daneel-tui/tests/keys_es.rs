//! The settings in Spanish (a key's description, the popup's own words), the CLI's in English: a test binary of its own, as the language is process-wide.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_core::config::Explained;
use daneel_core::config::keys::Scope;
use daneel_i18n::Lang;
use daneel_tui::settings::{Section, Settings};

fn text(s: &Settings) -> String {
    let f = s.render(120, 30);
    (0..f.height())
        .map(|y| {
            f.row(y)
                .iter()
                .filter(|c| c.ch != '\0')
                .map(|c| c.ch)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_keys_description_is_drawn_in_spanish() {
    let row = |key: &str| Explained {
        key: key.to_owned(),
        value: None,
        default: None,
        from: Vec::new(),
        machine: Vec::new(),
    };
    let s = Settings::new(vec![row("bar.clock")], Vec::new(), Section::Bar);
    let advanced = Settings::new(vec![row("tmux.socket")], Vec::new(), Section::Advanced);
    let doc = daneel_core::config::keys::find("bar.clock")
        .expect("bar.clock")
        .doc;
    // the English is the CLI's, whatever the language
    assert_eq!(
        doc.en,
        "the hosts line ends with this machine's name and the time"
    );
    daneel_i18n::set(Lang::Es);
    let es = text(&s);
    // the description line may be cut at the popup's width: its first words are there, the English's are not
    assert!(es.contains("la línea de equipos termina"), "{es}");
    assert!(!es.contains("the hosts line ends"), "{es}");
    // the popup's own words: its section, its footer's keys kept as typed
    assert!(es.contains("Barra"), "{es}");
    assert!(es.contains("A aplicar · U revertir todo"), "{es}");
    assert!(!es.contains("A apply"), "{es}");
    // the rail is wider by what the longest Spanish title is longer than the English one: each title whole where its English is
    // (it was "Ratón y arrast…")
    daneel_i18n::set(Lang::En);
    let en_rail = text(&s);
    daneel_i18n::set(Lang::Es);
    for sec in Section::ALL {
        let t = sec.title_text();
        if en_rail.contains(t.en) {
            assert!(es.contains(t.es), "{}: {es}", t.es);
        }
    }
    // what an unset key without a default amounts to (tmux.socket), in Spanish too
    let unset = text(&advanced);
    // the value column cuts the rest at 120 columns
    assert!(unset.contains("se encuentra como lo haría"), "{unset}");
    assert!(!unset.contains("found as tmux would"), "{unset}");
    daneel_i18n::set(Lang::En);
    let en = text(&s);
    assert!(en.contains("the hosts line ends"), "{en}");
    the_widths_hold_the_words_of_each_language();
}

/// The column where the section's own heading starts in the row that holds it: the rail's width and its gap.
fn heading_at(frame: &str, heading: &str) -> usize {
    let row = frame.lines().find(|l| l.contains(heading)).expect(heading);
    let at = row.find(heading).expect(heading);
    row[..at].chars().count()
}

/// Called by the one test: a second test would race it for the process-wide language.
fn the_widths_hold_the_words_of_each_language() {
    let row = |key: &str| Explained {
        key: key.to_owned(),
        value: None,
        default: None,
        from: Vec::new(),
        machine: Vec::new(),
    };
    let bar = || Settings::new(vec![row("bar.clock")], Vec::new(), Section::Bar);
    let heading = |l: Lang| {
        daneel_i18n::set(l);
        let h = Section::Bar.title().to_lowercase();
        format!("{h}  1 ")
    };
    // the rail: as wide as the English one plus what a title is longer than 15 columns where its English fits (Polish 24, Spanish 21),
    // read where the main area starts, so a rail too wide fails as one too narrow
    let en = heading_at(
        &{
            daneel_i18n::set(Lang::En);
            text(&bar())
        },
        &heading(Lang::En),
    );
    for (l, wider) in [(Lang::Es, 1), (Lang::Pl, 4)] {
        let h = heading(l);
        let frame = text(&bar());
        assert_eq!(heading_at(&frame, &h), en + wider, "{l:?}: {frame}");
        for sec in Section::ALL {
            let t = sec.title_text();
            if t.en.chars().count() <= 15 {
                assert!(
                    frame.contains(sec.title()),
                    "{l:?} {}: {frame}",
                    sec.title()
                );
            }
        }
    }
    // the scope column as wide as its words: read-only where a scope is locked, whole
    let locked = |why: &str| {
        Settings::new(
            vec![row("bar.clock")],
            [Scope::Local, Scope::Shared, Scope::Machine]
                .map(|s| (s, why.to_owned()))
                .to_vec(),
            Section::Bar,
        )
    };
    for (l, word) in [(Lang::Es, "solo lectura"), (Lang::Pl, "tylko do odczytu")] {
        daneel_i18n::set(l);
        let frame = text(&locked("a test lock"));
        // in the field's own row (the popup also says it elsewhere)
        let field = frame
            .lines()
            .find(|r| r.contains("bar.clock"))
            .expect("the field's row");
        assert!(field.contains(word), "{l:?}: {frame}");
    }
    // the hosts table's heads, each whole (the on column was 4: włączony cut)
    let hosts = || {
        Settings::new(
            vec![Explained {
                value: Some(daneel_json::Value::Bool(true)),
                from: vec!["config.toml".to_owned()],
                machine: vec![false],
                ..row("hosts.host-a.enabled")
            }],
            Vec::new(),
            Section::Hosts,
        )
    };
    for (l, heads) in [
        (Lang::Es, ["nombre", "activado"]),
        (Lang::Pl, ["nazwa", "włączony"]),
    ] {
        daneel_i18n::set(l);
        let frame = text(&hosts());
        for h in heads {
            assert!(frame.contains(h), "{l:?} {h}: {frame}");
        }
    }
    daneel_i18n::set(Lang::En);
}
