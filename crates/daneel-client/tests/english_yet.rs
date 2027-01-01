#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! Surfaces not translated yet stay whole English when a language is set: their share of daneel_i18n::common (unread()'s words) too.
//! Its own test binary with one test: the language is process-wide.

use daneel_client::Stale;
use daneel_client::menu::{Reach, counts};
use daneel_client::panel::{Health, HostPanes, unread, unread_in};
use daneel_i18n::Lang;

fn host(name: &str, health: Health) -> HostPanes {
    HostPanes {
        name: name.into(),
        health,
        age: None,
        server: None,
        panes: Vec::new(),
        rejected: 0,
        stale: Stale::DEFAULT,
        asleep_since: None,
        unanswered_since: None,
        down: None,
        missed: Vec::new(),
        ended: Vec::new(),
        ended_since: 0,
        usage: false,
        can_group: None,
        can_group_if: None,
        can_move: None,
        can_close: None,
    }
}

#[test]
fn what_is_not_translated_stays_english() {
    let hosts = [host("host-a", Health::Ok), host("host-b", Health::Unknown)];
    let r = Reach {
        panel: "panel @ARGS@",
        palette: "palette",
        program: "daneel",
    };
    daneel_i18n::set(Lang::Es);
    // the palette's: the process's language
    assert_eq!(
        unread(&hosts).as_deref(),
        Some("nada aún · 1 equipo sin leer")
    );
    // the bar's counts menu: translated now (daneel menu installs ui.lang), its title and its greyed lines in the process's language
    let m = counts(&hosts, &r);
    daneel_i18n::set(Lang::En);
    assert_eq!(m.title, "nada aún · 1 equipo sin leer");
    let all = format!("{m:?}");
    assert!(!all.contains("nothing yet"), "{all}");
    // the forms by language and count
    let two = [
        host("host-a", Health::Unknown),
        host("host-b", Health::Unknown),
        host("host-c", Health::Ok),
    ];
    assert_eq!(
        unread_in(&two, Lang::En).as_deref(),
        Some("nothing yet · 2 hosts not read")
    );
    assert_eq!(
        unread_in(&two, Lang::Pl).as_deref(),
        Some("jeszcze nic · 2 komputery nieodczytane")
    );
    assert_eq!(
        unread_in(&two[..2], Lang::Es).as_deref(),
        Some("aún no ha respondido ningún equipo")
    );
}
