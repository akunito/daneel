//! The settings in Spanish (a key's description, the popup's own words), the CLI's in English: a test binary of its own, as the language is process-wide.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_core::config::Explained;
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
    // the popup's own words: its section, its footer's keys kept as typed (S2)
    assert!(es.contains("Barra"), "{es}");
    assert!(es.contains("A aplicar · U revertir todo"), "{es}");
    assert!(!es.contains("A apply"), "{es}");
    // what an unset key without a default amounts to (tmux.socket), in Spanish too
    let unset = text(&advanced);
    assert!(unset.contains("se encuentra como lo haría tmux"), "{unset}");
    assert!(!unset.contains("found as tmux would"), "{unset}");
    daneel_i18n::set(Lang::En);
    let en = text(&s);
    assert!(en.contains("the hosts line ends"), "{en}");
}
