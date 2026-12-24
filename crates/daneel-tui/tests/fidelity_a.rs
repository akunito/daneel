#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! Boards 37 to 40 against the popup: each test is one row of the fidelity table (docs/design-fidelity.md).

use daneel_core::config::Explained;
use daneel_core::config::keys::Scope;
use daneel_json::Value::{Array, Bool, Int, Str};
use daneel_term::Key;
use daneel_tui::settings::{Ask, Section, Settings, doctor_summary};

fn explained(key: &str, value: Option<daneel_json::Value>, from: &[&str]) -> Explained {
    Explained {
        key: key.to_owned(),
        value,
        default: None,
        from: from.iter().map(|s| (*s).to_owned()).collect(),
        machine: vec![false; from.len()],
    }
}

fn screen(s: &Settings, w: usize, h: usize) -> String {
    let f = s.render(w, h);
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

fn type_in(s: &mut Settings, text: &str) {
    for c in text.chars() {
        s.key(Key::Char(c));
    }
}

/// Linked shared and machine layers. The shared file is config.toml here, linked by hand (Settings' default); Home Manager links
/// config.json, which the_linked_shared_file_is_named_as_it_is draws.
fn nix() -> Vec<(Scope, String)> {
    let why = "set it in Home Manager (programs.daneel.settings; y copies the line), or override it here in local.toml (E)";
    vec![
        (Scope::Shared, why.to_owned()),
        (Scope::Machine, why.to_owned()),
    ]
}

fn theme(locked: Vec<(Scope, String)>) -> Settings {
    let mut s = Settings::new(
        vec![
            explained("theme.name", Some(Str("dark".into())), &["config.toml"]),
            explained("theme.no_color", None, &[]),
            explained("theme.glyphs", Some(Str("ascii".into())), &["local.toml"]),
            explained("theme.contrast", None, &[]),
            explained(
                "theme.tokens.dim",
                Some(Str("#6b7487".into())),
                &["local.toml"],
            ),
        ],
        locked,
        Section::Theme,
    );
    s.me = "host-a".to_owned();
    s
}

fn hosts() -> Settings {
    let mut s = Settings::new(
        vec![
            explained(
                "hosts.host-b.ssh",
                Some(Str("host-b.example.org".into())),
                &["config.toml"],
            ),
            explained(
                "hosts.host-a.ssh",
                Some(Str("host-a".into())),
                &["config.toml"],
            ),
            explained("hosts.host-b.enabled", Some(Bool(false)), &["config.toml"]),
            explained(
                "hosts.host-c.deliver",
                Some(Str("streamed".into())),
                &["config.toml"],
            ),
            explained("poll.timeout_ms", None, &[]),
            explained("poll.interval_ms", Some(Int(2000)), &["config.toml"]),
            explained("ssh.config", None, &[]),
            explained("ssh.identity", None, &[]),
        ],
        Vec::new(),
        Section::Hosts,
    );
    s.me = "host-a".to_owned();
    s
}

fn keys() -> Settings {
    let mut s = Settings::new(
        vec![
            explained("panel.preset", Some(Str("vim".into())), &["config.toml"]),
            explained("panel.keys.open", None, &[]),
            explained(
                "panel.keys.down",
                Some(Array(vec![Str("n".into())])),
                &["local.toml"],
            ),
            explained("panel.keys.seen", None, &[]),
            explained("panel.keys.snooze", None, &[]),
        ],
        Vec::new(),
        Section::Keys,
    );
    s.me = "host-a".to_owned();
    s
}

fn bar() -> Settings {
    let mut s = Settings::new(
        vec![
            explained("bar.rows_max", Some(Int(3)), &["config.toml"]),
            explained("bar.counts_fixed", None, &[]),
            explained("bar.key_strip", None, &[]),
            explained("bar.clock", None, &[]),
            explained("bar.ctx.show", None, &[]),
            explained("bar.ctx.warn_pct", None, &[]),
            explained("away.show_s", None, &[]),
            explained("counts.stale_hosts", None, &[]),
        ],
        Vec::new(),
        Section::Bar,
    );
    s.me = "host-a".to_owned();
    s
}

/// Settings#3, Settings-theme#2-#4: an enum shows its choices, the current one marked (bold and underlined, which a text frame cannot show:
/// the test reads the cells' attributes).
#[test]
fn an_enum_shows_its_choices_inline_and_marks_the_current() {
    let s = theme(Vec::new());
    let t = screen(&s, 110, 30);
    assert!(t.contains("auto  on  off"), "{t}");
    assert!(t.contains("unicode  ascii"), "{t}");
    assert!(t.contains("warn  refuse  off"), "{t}");
    let f = s.render(110, 30);
    let (y, x) = (0..f.height())
        .find_map(|y| {
            let row: String = f
                .row(y)
                .iter()
                .filter(|c| c.ch != '\0')
                .map(|c| c.ch)
                .collect();
            row.find("warn  refuse")
                .map(|x| (y, row[..x].chars().count()))
        })
        .expect("the contrast row");
    let cells = f.row(y);
    assert_ne!(
        cells[x].style.attrs & daneel_term::BOLD,
        0,
        "warn is the one in effect"
    );
    assert_eq!(
        cells[x + 6].style.attrs & daneel_term::BOLD,
        0,
        "refuse is not"
    );
}

/// Settings#4: a linked file's source says so; a pending change's source is the file it goes to, with a dot.
#[test]
fn the_source_names_the_nix_link_and_marks_a_pending_change() {
    let mut s = Settings::new(
        vec![
            explained("bar.rows_max", Some(Int(3)), &["/c/daneel/config.toml:2"]),
            explained(
                "bar.clock",
                Some(Bool(false)),
                &["/c/daneel/config.d/team.toml:1"],
            ),
            explained("bar.key_strip", None, &[]),
        ],
        nix(),
        Section::Bar,
    );
    s.me = "host-a".to_owned();
    let t = screen(&s, 120, 30);
    assert!(t.contains("config.toml · nix"), "{t}");
    assert!(t.contains("config.d/team.toml"), "{t}");
    s.key(Key::Char('E'));
    s.key(Key::Backspace);
    type_in(&mut s, "2");
    s.key(Key::Enter);
    let t = screen(&s, 120, 30);
    assert!(
        t.contains("local.toml ●"),
        "the pending change goes to local.toml\n{t}"
    );
}

/// Settings#5: a list of states shows the glyphs.
#[test]
fn a_list_of_states_shows_glyphs() {
    let mut s = Settings::new(
        vec![explained(
            "notify.on",
            Some(Array(vec![
                Str("asks".into()),
                Str("error".into()),
                Str("done".into()),
            ])),
            &["config.toml"],
        )],
        Vec::new(),
        Section::Notifications,
    );
    s.me = "host-a".to_owned();
    let t = screen(&s, 120, 30);
    assert!(t.contains("! ✗ ✓"), "{t}");
    assert!(!t.contains("\"asks\""), "{t}");
}

/// Settings#6: rows that are cut say how many are left and which come next.
#[test]
fn rows_that_are_cut_say_so() {
    let s = bar();
    let t = screen(&s, 120, 14);
    assert!(t.contains("↓ "), "{t}");
    assert!(t.contains(" more · "), "{t}");
    let all = screen(&s, 120, 40);
    assert!(!all.contains(" more · "), "{all}");
}

/// Settings#7 and #10: the pending column says whose file it is and what a write is.
#[test]
fn the_pending_column_says_the_linked_file_is_home_managers() {
    let mut s = bar();
    s.locked = nix();
    s.key(Key::Char('E'));
    s.key(Key::Backspace);
    type_in(&mut s, "2");
    s.key(Key::Enter);
    let t = screen(&s, 120, 34);
    assert!(t.contains("→ local.toml"), "{t}");
    assert!(t.contains("config.toml is Home Manager's"), "{t}");
    assert!(t.contains("a linked file is never"), "{t}");
}

/// Settings-keys#1, #2, #4, #5, #8, #10: header, section line, panel group, actions not built, keys check, files block.
#[test]
fn the_keys_section_has_the_boards_lines() {
    let mut s = keys();
    let t = screen(&s, 150, 36);
    let first = t.lines().next().unwrap();
    assert!(first.contains("preset vim + 1 own key"), "{first}");
    assert!(t.contains("fields · panel keys"), "{t}");
    assert!(
        t.contains("panel · panel.keys.*  apply: open · dim = not built yet · vim keys in grey"),
        "{t}"
    );
    assert!(t.contains("not built yet"), "{t}");
    assert!(t.contains("files"), "{t}");
    assert!(t.contains("e export… P import…"), "{t}");
    s.key(Key::Char('K'));
    let t = screen(&s, 120, 36);
    assert!(t.contains("keys check  live · daneel keys check"), "{t}");
}

/// Settings-keys#6: a refused capture says what was tried, why, and what is kept.
#[test]
fn a_refused_capture_says_what_was_tried() {
    let mut s = keys();
    s.locked = vec![(Scope::Local, "read-only".to_owned())];
    // down has `n` of its own in local.toml, which is locked: open cannot take it
    s.go(1);
    s.key(Key::Enter);
    s.key(Key::Char('n'));
    s.key(Key::Enter);
    let said = s.said.clone().unwrap_or_default();
    assert!(
        said.starts_with("open: tried n · ✗ n is also the key of panel.keys.down · refused, "),
        "{said}"
    );
    assert!(said.ends_with(" kept"), "{said}");
}

/// Settings-theme#1, #5, #6: the rail counts tokens, a token measured on its own ground says `on it`, the header counts what is under 4.5.
#[test]
fn the_theme_section_counts_tokens_and_contrast() {
    let s = theme(Vec::new());
    let t = screen(&s, 130, 40);
    assert!(t.contains("Theme"), "{t}");
    let rail = t.lines().find(|l| l.contains("Theme")).unwrap();
    assert!(rail.contains("32"), "{rail}");
    assert!(
        t.contains("✗1 under 4.5") || t.contains("x1 under 4.5"),
        "own dim is 2.7\n{t}"
    );
    let host_tag = t
        .lines()
        .find(|l| l.contains("host_tag"))
        .expect("host_tag row");
    assert!(host_tag.contains("on it "), "{host_tag}");
    let plain = Settings::new(
        vec![explained(
            "theme.name",
            Some(Str("dark".into())),
            &["config.toml"],
        )],
        Vec::new(),
        Section::Theme,
    );
    assert!(!screen(&plain, 130, 40).contains("under 4.5"));
}

/// Settings-hosts#1, #3, #5, #6, #10: header, section line, this machine first with its own words, the hint line.
#[test]
fn the_hosts_table_has_the_boards_lines() {
    let mut s = hosts();
    s.order = vec![
        "host-b".to_owned(),
        "host-a".to_owned(),
        "host-c".to_owned(),
    ];
    s.rehost();
    assert_eq!(
        s.hosts(),
        ["host-a", "host-b", "host-c"],
        "this machine first"
    );
    let t = screen(&s, 140, 36);
    let first = t.lines().next().unwrap();
    assert!(first.contains("host-a · 3 hosts"), "{first}");
    assert!(
        t.contains("3 hosts · order, alias, on, ssh, deliver, wake, colour"),
        "{t}"
    );
    assert!(t.contains("every one shared"), "{t}");
    assert!(t.contains("hosts from config.toml"), "{t}");
    assert!(t.contains("built in"), "{t}");
    assert!(
        t.contains("⏎ edit a cell · tab cell · + add host · D doctor · X remove"),
        "{t}"
    );
    assert!(!t.contains("w wake"), "{t}");
    // not editable but the alias
    s.key(Key::Tab);
    s.key(Key::Tab);
    s.key(Key::Enter);
    assert!(s.edit.is_none(), "{:?}", s.said);
    assert!(
        s.said
            .as_deref()
            .is_some_and(|w| w.contains("this machine")),
        "{:?}",
        s.said
    );
}

/// Settings-hosts#2: a linked layer says so in the rail.
#[test]
fn the_rail_tags_a_linked_layer() {
    let mut s = hosts();
    s.locked = nix();
    let t = screen(&s, 140, 36);
    assert!(
        t.lines()
            .any(|l| l.trim_start().starts_with("config.toml · nix")),
        "{t}"
    );
}

/// Settings-hosts#11: the pending box wraps a key instead of cutting it.
#[test]
fn the_pending_box_wraps_a_key() {
    let mut s = hosts();
    s.go(2);
    s.key(Key::Tab);
    s.key(Key::Char(' '));
    let t = screen(&s, 140, 36);
    assert!(t.contains("● hosts.host-c.enabled"), "{t}");
    assert!(t.contains("true → false"), "{t}");
}

/// Settings-hosts#12, #13, #18: the add flow's steps and footers, and the table's.
#[test]
fn the_add_flow_names_step_four_and_the_footers_keep_esc() {
    let mut s = hosts();
    s.key(Key::Char('+'));
    type_in(&mut s, "tablet");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.key(Key::Enter);
    let t = screen(&s, 140, 36);
    assert!(t.contains("3 deliver ✓ installed › 4 doctor"), "{t}");
    assert!(t.contains("D doctor again"), "{t}");
    assert!(t.contains("esc cancel"), "{t}");
    let narrow = screen(&s, 60, 30);
    assert!(narrow.contains("esc cancel"), "{narrow}");
    let mut s = hosts();
    let t = screen(&s, 140, 36);
    assert!(t.contains("A apply · u revert field · + add host · D doctor · E override locally · esc back · close"), "{t}");
    s.pending.clear();
    let narrow = screen(&s, 70, 30);
    let last = narrow.lines().last().unwrap();
    assert!(last.contains("close"), "{last}");
}

/// Settings-hosts#14, #15: the doctor's summary and lines.
#[test]
fn the_doctor_says_who_has_to_act() {
    let text = "ok    host-a: agent 0.1, tmux 3.7b\nFAIL  host-b: no route\n      for you to do: start it\nwarn  keys: x\nok    host-c: agent 0.1, tmux 3.7b\n";
    assert_eq!(
        doctor_summary(text),
        "4 checks · 2 ok · 1 needs a person · 1 optional"
    );
    assert_eq!(
        doctor_summary(""),
        "0 checks · 0 ok · 0 need a person · 0 optional"
    );
    let mut s = hosts();
    s.go(1);
    assert_eq!(
        s.key(Key::Char('D')),
        Some(Ask::Doctor("host-b".to_owned()))
    );
    let run = s.doctor.as_ref().unwrap().run;
    s.doctored(run, text.to_owned());
    let t = screen(&s, 140, 40);
    assert!(
        t.contains("4 checks · 2 ok · 1 needs a person · 1 optional"),
        "{t}"
    );
    assert!(t.contains("✓ host-a: agent 0.1, tmux 3.7b"), "{t}");
    assert!(t.contains("⚠ host-b: no route"), "{t}");
    assert!(t.contains("fix: start it"), "{t}");
    assert!(t.contains("· keys: x"), "{t}");
    assert!(!t.contains("for you to do"), "{t}");
}

/// Settings-hosts#16: the every-host block in the board's order.
#[test]
fn the_every_host_block_follows_the_board() {
    let s = hosts();
    let t = screen(&s, 140, 40);
    let at = |k: &str| t.find(k).unwrap_or_else(|| panic!("{k}\n{t}"));
    assert!(at("poll.interval_ms") < at("ssh.identity"));
    assert!(at("ssh.identity") < at("poll.timeout_ms"));
    assert!(at("poll.timeout_ms") < at("ssh.config"));
}

/// Settings-hosts#20: the notes sit in the right column where there is room, and not where there is none.
#[test]
fn the_hosts_notes_need_room() {
    let s = hosts();
    let wide = screen(&s, 150, 50);
    assert!(wide.contains("The alias is what a chip"), "{wide}");
    assert!(wide.contains("Off: never asked, kept in"), "{wide}");
    let short = screen(&s, 150, 12);
    assert!(!short.contains("The alias is what a chip"), "{short}");
}

/// Release check of 185f14b, D1: Home Manager writes config.json, and the popup said config.toml where it is linked.
#[test]
fn the_linked_shared_file_is_named_as_it_is() {
    let dir = std::env::temp_dir().join(format!("daneel-shared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    assert_eq!(daneel_tui::settings::shared_file(&dir), "config.toml");
    std::os::unix::fs::symlink("/nix/store/x-daneel-config.json", dir.join("config.json"))
        .expect("link");
    assert_eq!(daneel_tui::settings::shared_file(&dir), "config.json");
    let _ = std::fs::remove_dir_all(&dir);

    let mut s = bar();
    s.locked = nix();
    s.shared = "config.json";
    let t = screen(&s, 120, 30);
    // the rail of layers (a field's source column names its own file: this fixture's are config.toml)
    let rail = |t: &str, f: &str| t.lines().any(|l| l.trim_start().starts_with(f));
    assert!(
        rail(&t, "config.json · nix") && !rail(&t, "config.toml"),
        "{t}"
    );
    s.key(Key::Char('E'));
    s.key(Key::Backspace);
    type_in(&mut s, "2");
    s.key(Key::Enter);
    let t = screen(&s, 120, 34);
    assert!(
        t.contains("config.json is Home Manager's") && !t.contains("config.toml is Home Manager's"),
        "{t}"
    );
}
