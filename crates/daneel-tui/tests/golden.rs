#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
#[path = "../../../tests/support/scenes.rs"]
mod scenes;

use daneel_client::panel::from_wire;
use daneel_core::config::Explained;
use daneel_core::config::keys::Scope;
use daneel_core::keymap::Keymap;
use daneel_lab::{check_golden, check_goldens, frame_text};
use daneel_term::Key;
use daneel_tui::settings::{Section, Settings};
use daneel_tui::{Own, Panel};
use scenes::{BARS, SCENES};

fn key(name: &str) -> Key {
    match name {
        "Down" => Key::Down,
        "End" => Key::End,
        "Tab" => Key::Tab,
        "Enter" => Key::Enter,
        "PageDown" => Key::PageDown,
        "Escape" => Key::Esc,
        "C-a" => Key::Ctrl('a'),
        n => {
            let mut c = n.chars();
            let one = c.next().expect("a character");
            // a name this list does not know would be its first letter
            assert!(c.next().is_none(), "no such key name: {n}");
            Key::Char(one)
        }
    }
}

/// Board Rename of the mockups: the old name selected; then typed over, and cut where it is narrow.
const RENAMES: [(&str, usize, &str); 4] = [
    ("rename-120", 120, ""),
    ("rename-typed-120", 120, "api-v2"),
    ("rename-64", 64, ""),
    ("rename-30", 30, ""),
];

/// Board Palette: as it opens, a needle, narrowed to the actions, and small.
const PALETTES: [(&str, usize, usize, &str); 4] = [
    ("palette-120x30", 120, 30, ""),
    ("palette-typed-120x30", 120, 30, "agent"),
    ("palette-actions-64x24", 64, 24, ">pa"),
    ("palette-small-40x8", 40, 8, "host"),
];

/// The palette over a desk whose sessions are in groups: `group:` finds each of them.
const GROUP_PALETTES: [(&str, usize, usize, &str); 1] =
    [("palette-groups-120x30", 120, 30, "group:")];

/// Drawn by tests/golden_light.rs, in a process of its own.
const LIGHT_FRAMES: [&str; 2] = ["palette-light-120x30", "rename-light-120"];
/// Drawn by tests/golden_modes.rs (no colour, ascii glyphs), in a process of its own.
const MODE_FRAMES: [&str; 2] = ["rename-nocolour-120", "panel-ascii-64x24"];
/// The tab bar as tmux draws it, by tests/bar_grid.rs on the real configuration.
const GRID_FRAMES: [&str; 4] = [
    "grid-side-120",
    "grid-header-120",
    "grid-off-120",
    "grid-side-45",
];

/// One used today, often; the bar's keys as the dotfiles bind them.
fn palette() -> daneel_tui::Palette {
    palette_of(scenes::HOSTS)
}

/// `palette` over that answer of the service.
fn palette_of(answer: &str) -> daneel_tui::Palette {
    let uses = daneel_tui::Uses::parse("panel.show 9 1799999000\n");
    let keys = vec![
        ("a".to_owned(), "client.next"),
        ("g".to_owned(), "panel.show"),
    ];
    let mut p =
        daneel_tui::Palette::new(uses, keys, Some("host-a".to_owned()), None, 1_800_000_000);
    let Some(daneel_client::panel::Answer::Hosts(h)) =
        from_wire(&daneel_json::parse(answer).expect("JSON"))
    else {
        panic!("hosts");
    };
    p.news(&h);
    p
}

/// The palette's way out: esc in its footer, and no word of it cut.
fn way_out(foot: &str) -> bool {
    foot.contains("esc") && !foot.contains('…')
}

/// The palette's footer at every width from 24 (the smallest it draws, view::MIN) to 80: esc, the way out, always there, and no word
/// cut (it was held in each language by the width passes; English keeps it). The negative: a footer without esc, and one cut, are told.
#[test]
fn the_palette_keeps_its_way_out() {
    assert!(
        way_out("enter run · esc back")
            && !way_out("enter run · q quit")
            && !way_out("enter run · esc ba…")
    );
    for w in 24..=80 {
        let f = palette().render(w, 20);
        let foot: String = f
            .row(f.height() - 1)
            .iter()
            .filter(|c| c.ch != '\0')
            .map(|c| c.ch)
            .collect();
        assert!(way_out(&foot), "at {w}: {foot:?}");
    }
}

fn palette_frames() {
    let all = PALETTES
        .iter()
        .map(|f| (scenes::HOSTS, f))
        .chain(GROUP_PALETTES.iter().map(|f| (scenes::GROUPS, f)));
    for (answer, &(name, w, h, typed)) in all {
        let mut p = palette_of(answer);
        for c in typed.chars() {
            p.key(Key::Char(c));
        }
        let f = p.render(w, h);
        check_golden(name, &frame_text((0..f.height()).map(|y| f.row(y))));
    }
}

/// `daneel panel --host`, the palette's `@`: a stale host (its heading and why stay) and one that answers.
const ONLY_HOST: [(&str, &str); 2] = [("host-b-64x24", "host-b"), ("host-e-64x24", "host-e")];

fn rename_frames() {
    for (name, w, typed) in RENAMES {
        let mut r = daneel_tui::Rename::new("2 web", "web");
        for c in typed.chars() {
            r.key(Key::Char(c));
        }
        let f = r.render(w);
        check_golden(name, &frame_text((0..f.height()).map(|y| f.row(y))));
    }
}

/// Board 37 "daneel settings": the Bar section with one wrong change, a search, an edit, Nix-locked scopes, the empty Theme, narrow and very narrow.
const SETTINGS: [(&str, usize, usize); 15] = [
    ("settings-bar-120x30", 120, 30),
    ("settings-search-120x30", 120, 30),
    ("settings-edit-100x30", 100, 30),
    ("settings-locked-100x30", 100, 30),
    ("settings-theme-100x24", 100, 24),
    ("settings-theme-own-120x30", 120, 30),
    ("settings-64x24", 64, 24),
    ("settings-50x20", 50, 20),
    ("settings-capture-100x30", 100, 30),
    ("settings-keyscheck-100x30", 100, 30),
    ("settings-hosts-140x30", 140, 30),
    ("settings-hosts-ssh-140x30", 140, 30),
    ("settings-hosts-add-140x30", 140, 30),
    ("settings-hosts-remove-140x30", 140, 30),
    ("settings-broken-100x30", 100, 30),
];

fn explained(key: &str, value: Option<daneel_json::Value>, from: &[&str]) -> Explained {
    Explained {
        key: key.to_owned(),
        value,
        default: None,
        from: from.iter().map(|s| (*s).to_owned()).collect(),
        machine: vec![false; from.len()],
    }
}

fn settings(section: Section, locked: Vec<(Scope, String)>) -> Settings {
    use daneel_json::Value::{Bool, Int, Str};
    let mut s = Settings::new(
        vec![
            explained("bar.clock", None, &[]),
            explained("bar.rows_max", Some(Int(3)), &["config.toml"]),
            explained(
                "bar.counts_fixed",
                Some(Bool(true)),
                &["local.toml", "config.toml"],
            ),
            explained("bar.key_strip", None, &[]),
            explained("bar.ctx.show", None, &[]),
            explained("bar.ctx.warn_pct", Some(Int(80)), &["local.toml"]),
            explained("log.level", Some(Str("warn".into())), &["config.toml"]),
            explained("mouse.counts_click", None, &[]),
            explained("panel.preset", None, &[]),
        ],
        locked,
        section,
    );
    s.me = "host-a".to_owned();
    s
}

/// Board 38: the Keys section, `open` having captured `n`, which `down` has of its own.
fn keys_settings() -> Settings {
    use daneel_json::Value::{Array, Str};
    let mut s = Settings::new(
        vec![
            explained("panel.preset", Some(Str("vim".into())), &["config.toml"]),
            explained("panel.keys.open", None, &[]),
            explained(
                "panel.keys.down",
                // a letter no action has: `u` is undo's since item 14
                Some(Array(vec![Str("t".into())])),
                &["local.toml"],
            ),
            explained("panel.keys.up", None, &[]),
        ],
        Vec::new(),
        Section::Keys,
    );
    s.me = "host-a".to_owned();
    s
}

/// Board 39: the four settings and the token table; `own`: dim is set in local.toml (#6b7487, 2.7 on its grounds), and the cursor goes to its row.
fn theme_settings(own: bool) -> Settings {
    use daneel_json::Value::Str;
    let mut fields = vec![
        explained("theme.name", Some(Str("dark".into())), &["config.toml"]),
        explained("theme.no_color", None, &[]),
        explained("theme.glyphs", None, &[]),
        explained("theme.contrast", None, &[]),
    ];
    if own {
        fields.push(explained(
            "theme.tokens.dim",
            Some(Str("#6b7487".into())),
            &["local.toml"],
        ));
    }
    let mut s = Settings::new(fields, Vec::new(), Section::Theme);
    s.me = "host-a".to_owned();
    s
}

/// Board 40: three hosts, host-a this machine, host-b with an alias, host-c off with a change pending.
fn hosts_settings() -> Settings {
    use daneel_json::Value::{Bool, Int, Str};
    let mut s = Settings::new(
        vec![
            explained(
                "hosts.host-a.ssh",
                Some(Str("host-a".into())),
                &["config.toml"],
            ),
            explained(
                "hosts.host-b.ssh",
                Some(Str("host-b.example.org".into())),
                &["config.toml"],
            ),
            explained(
                "hosts.host-b.alias",
                Some(Str("hb".into())),
                &["config.toml"],
            ),
            explained(
                "hosts.host-b.deliver",
                Some(Str("streamed".into())),
                &["config.toml"],
            ),
            explained(
                "hosts.host-c.ssh",
                Some(Str("host-c".into())),
                &["config.toml"],
            ),
            explained("hosts.host-c.enabled", Some(Bool(false)), &["config.toml"]),
            explained("poll.interval_ms", Some(Int(2000)), &["config.toml"]),
            explained("ssh.connect_timeout_ms", None, &[]),
            explained("reconnect.max_ms", None, &[]),
        ],
        Vec::new(),
        Section::Hosts,
    );
    s.me = "host-a".to_owned();
    s
}

fn type_text(s: &mut Settings, text: &str) {
    for c in text.chars() {
        s.key(Key::Char(c));
    }
}

fn settings_frames() {
    let nix = || {
        // what edit::writable says of a linked shared file: here a config.toml linked by hand, as Settings has no shared file set (Home
        // Manager links config.json, drawn by fidelity_a's the_linked_shared_file_is_named_as_it_is)
        let why = "set it in Home Manager (programs.daneel.settings; y copies the line), or override it here in local.toml (E)";
        vec![
            (Scope::Shared, why.to_owned()),
            (Scope::Machine, why.to_owned()),
        ]
    };
    for (name, w, h) in SETTINGS {
        if name == "settings-broken-100x30" {
            // what `daneel config validate` says of a table left open
            let e = daneel_core::Error::new(
                daneel_core::Code::ConfigSyntax,
                "expected `]` to close the table name",
            )
            .from_file("/c/daneel/config.toml:12");
            let f = daneel_tui::settings::broken_frame(&e, w, h);
            check_golden(name, &frame_text((0..f.height()).map(|y| f.row(y))));
            continue;
        }
        let mut s = match name {
            "settings-locked-100x30" => settings(Section::Bar, nix()),
            "settings-theme-100x24" => theme_settings(false),
            "settings-theme-own-120x30" => theme_settings(true),
            "settings-capture-100x30" | "settings-keyscheck-100x30" => keys_settings(),
            "settings-hosts-140x30"
            | "settings-hosts-ssh-140x30"
            | "settings-hosts-add-140x30"
            | "settings-hosts-remove-140x30" => hosts_settings(),
            _ => settings(Section::Bar, Vec::new()),
        };
        match name {
            "settings-bar-120x30" | "settings-64x24" | "settings-50x20" => {
                // bar.rows_max typed over with "bogus" (checked wrong), bar.counts_fixed toggled
                s.key(Key::Enter);
                s.key(Key::Backspace);
                type_text(&mut s, "bogus");
                s.key(Key::Enter);
                s.key(Key::Down);
                s.key(Key::Char(' '));
                s.pending[0].wrong = Some("not a number".to_owned());
                s.key(Key::Up);
            }
            "settings-search-120x30" => {
                s.key(Key::Char('/'));
                type_text(&mut s, "ctx");
            }
            "settings-edit-100x30" => {
                s.key(Key::Down);
                s.key(Key::Enter);
                for _ in 0..4 {
                    s.key(Key::Backspace);
                }
                type_text(&mut s, "false");
            }
            "settings-locked-100x30" => {
                s.key(Key::Down);
            }
            "settings-theme-own-120x30" => {
                // the cursor on dim, the fourth token: past the four settings and three tokens
                for _ in 0..7 {
                    s.key(Key::Down);
                }
            }
            "settings-capture-100x30" => {
                s.key(Key::Down);
                s.key(Key::Enter);
                // down's own key (keys_settings)
                s.key(Key::Char('t'));
            }
            "settings-keyscheck-100x30" => {
                s.key(Key::Down);
                s.key(Key::Char('K'));
            }
            "settings-hosts-140x30" | "settings-hosts-ssh-140x30" => {
                // host-c's on toggled back on (pending); the cursor on host-b's alias, or on host-c's ssh
                s.key(Key::Down);
                s.key(Key::Down);
                s.key(Key::Tab);
                s.key(Key::Char(' '));
                if name == "settings-hosts-ssh-140x30" {
                    s.key(Key::Tab);
                } else {
                    s.key(Key::Up);
                    s.key(Key::BackTab);
                }
            }
            "settings-hosts-add-140x30" => {
                // + tablet, ⏎, then ↓ takes the first offer: step 2 with the name typed and its ssh chosen
                s.offers = vec!["box-1".to_owned(), "box-2".to_owned()];
                s.key(Key::Char('+'));
                type_text(&mut s, "tablet");
                s.key(Key::Enter);
                s.key(Key::Down);
            }
            "settings-hosts-remove-140x30" => {
                // X on host-b
                s.key(Key::Down);
                s.key(Key::Char('X'));
            }
            _ => {}
        }
        let f = s.render(w, h);
        check_golden(name, &frame_text((0..f.height()).map(|y| f.row(y))));
    }
}

#[test]
fn every_scene_is_drawn_as_it_should() {
    rename_frames();
    palette_frames();
    settings_frames();
    for s in SCENES {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            from_wire(&daneel_json::parse(s.answer).expect("JSON")).expect("an answer"),
            0,
        );
        // as tests/panel.rs configures it (export.dir ~/exports)
        p.export_dir("~/exports".to_owned());
        // The program draws after each key.
        p.render(s.w, s.h);
        for k in s.keys {
            p.key(key(k));
            p.render(s.w, s.h);
        }
        let f = p.render(s.w, s.h);
        check_golden(s.name, &frame_text((0..f.height()).map(|y| f.row(y))));
    }
    for (name, host) in ONLY_HOST {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            from_wire(&daneel_json::parse(scenes::HOSTS).expect("JSON")).expect("an answer"),
            0,
        );
        p.only_host(host);
        let f = p.render(64, 24);
        check_golden(name, &frame_text((0..f.height()).map(|y| f.row(y))));
        // Esc: every machine again.
        p.key(Key::Esc);
        let all = p.render(64, 24);
        assert_ne!(
            frame_text((0..all.height()).map(|y| all.row(y))),
            frame_text((0..f.height()).map(|y| f.row(y)))
        );
    }
    let names: Vec<&str> = SCENES
        .iter()
        .map(|s| s.name)
        .chain(BARS.iter().copied())
        .chain(RENAMES.iter().map(|r| r.0))
        .chain(ONLY_HOST.iter().map(|r| r.0))
        .chain(PALETTES.iter().map(|r| r.0))
        .chain(GROUP_PALETTES.iter().map(|r| r.0))
        .chain(SETTINGS.iter().map(|r| r.0))
        .chain(LIGHT_FRAMES)
        .chain(MODE_FRAMES)
        .chain(GRID_FRAMES)
        .collect();
    check_goldens(&names);
}

/// What a golden file cannot say, as it depends on when it is.
#[test]
fn ages_and_the_oldest_first() {
    // w3, w5 and w7 in ~/src, the others each in a folder of its own: two agents in one would add a note to the words (same.rs)
    let pane = |id: u32, state: &str, activity: i64| {
        let sub = if matches!(id, 3 | 5 | 7) {
            String::new()
        } else {
            format!("/{id}")
        };
        format!(
            r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"w{id}","command":"claude","state":{state},"path":"/h/alice/src{sub}","title":"t{id}","activity":{activity}}}"#
        )
    };
    let now = 1_000_000;
    let panes = [
        pane(1, "\"done\"", now - 30),
        pane(2, "\"blocked\",\"block\":\"auth\"", now - 61),
        pane(3, "\"blocked\",\"block\":\"question\"", now - 7300),
        pane(4, "\"error\"", now - 3 * 86_400),
        pane(5, "\"idle\"", now + 5),
        pane(6, "\"blocked\"", 0),
    ];
    let host = |name: &str, panes: &str| {
        format!(
            r#"{{"host":"{name}","ok":true,"current":true,"age_ms":1,"server":{{"pid":1,"start_time":1}},"panes":[{panes}]}}"#
        )
    };
    let text = format!(
        r#"{{"hosts":[{},{}]}}"#,
        host("host-a", &panes.join(",")),
        host("host-b", &pane(7, "\"idle\"", now - 60))
    );
    let own = Own {
        name: Some("host-a".to_owned()),
        home: Some("/h/alice".to_owned()),
    };
    let mut p = Panel::new(Keymap::preset("default").expect("there is one"), own);
    let answer = from_wire(&daneel_json::parse(&text).expect("JSON")).expect("an answer");
    p.news(answer, now);
    let f = p.render(110, 21);
    let rows: Vec<String> = (0..f.height())
        .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
        .collect();
    let waiting: Vec<(&str, &str)> = rows
        .iter()
        .filter(|r| r.contains(" · t"))
        .map(|r| {
            let words: Vec<&str> = r.split_whitespace().collect();
            let w = words
                .iter()
                .position(|w| w.starts_with('w'))
                .expect("a name");
            (words[w], words[words.len() - 1])
        })
        .collect();
    assert_eq!(
        waiting,
        [
            ("w3", "2h"),
            ("w2", "1m"),
            ("w6", "t6"),
            ("w4", "3d"),
            ("w1", "now")
        ],
        "{rows:#?}"
    );
    let has = |t: &str| assert!(rows.iter().any(|r| r.contains(t)), "{t}: {rows:#?}");
    has("host-a · ~/src · claude · last output 2h ago");
    has("asks a question · t3");
    has("5 w5      ~/src ");
    has("7 w7      /h/alice/src ");
}

/// Board Legend's hosts: ◐ while it is tried again and what it said is recent, `·` off after that, ⚠ when a person must fix it.
#[test]
fn a_host_that_does_not_answer_says_how() {
    let host = |name: &str, code: &str, age_ms: u64| {
        format!(
            r#"{{"host":"{name}","ok":false,"error":{{"code":"{code}","message":"{code} here"}},"age_ms":{age_ms},"server":null,"rejected":0,"current":true,"panes":[]}}"#
        )
    };
    let text = format!(
        r#"{{"hosts":[{},{},{}]}}"#,
        host("host-b", "host_timeout", 300_000),
        host("host-c", "host_timeout", 720_000),
        host("host-d", "host_auth", 5_000)
    );
    let mut p = Panel::new(
        Keymap::preset("default").expect("there is one"),
        Own {
            name: Some("host-a".to_owned()),
            home: None,
        },
    );
    p.news(
        from_wire(&daneel_json::parse(&text).expect("JSON")).expect("an answer"),
        0,
    );
    let f = p.render(100, 20);
    let rows: Vec<String> = (0..f.height())
        .map(|y| frame_text(std::iter::once(f.row(y))))
        .collect();
    let row = |name: &str| {
        rows.iter()
            .find(|r| r.starts_with(&format!(" {name} ")))
            .unwrap_or_else(|| panic!("no heading for {name}: {rows:#?}"))
            .clone()
    };
    assert!(
        row("host-b").starts_with(" host-b ◐ stale, seen 5m ago"),
        "{}",
        row("host-b")
    );
    assert!(
        row("host-c").starts_with(" host-c · off, seen 12m ago"),
        "{}",
        row("host-c")
    );
    assert!(
        row("host-d").starts_with(" host-d ⚠ host_auth here"),
        "{}",
        row("host-d")
    );
}
