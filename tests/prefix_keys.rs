//! keys.prefix.*: `daneel keys apply` binds the five keys in tmux's prefix table and keeps what was on each, nix/tmux/keys-undo.sh gives it
//! back, and the clash check says what Daneel's keys shadow. Every case on a private server of the lab, with the bar's own run-shell line.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{Server, tmux_present};
use std::path::PathBuf;
use std::process::Command;

const ACTIONS: [&str; 5] = ["panel", "next", "back", "tab_menu", "palette"];
const TABLE: &str = "#{key_string}\t#{key_repeat}\t#{key_note}\t#{key_command}";

fn repo(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(p)
}

/// A lab server with the five commands as the bar's lines set them (each a message that says its action), or `None` without tmux.
fn server(name: &str) -> Option<Server> {
    if !tmux_present() {
        return None;
    }
    let s = Server::start(name);
    commands(&s);
    Some(s)
}

fn commands(s: &Server) {
    for a in ACTIONS {
        s.ok(&[
            "set-option",
            "-g",
            &format!("@daneel_key_{a}_cmd"),
            &format!("display-message 'daneel {a}'"),
        ]);
    }
}

/// The whole prefix table, notes and -r included.
fn table(s: &Server) -> String {
    s.ok(&["list-keys", "-T", "prefix", "-F", TABLE])
}

fn opt(s: &Server, a: &str, w: &str) -> String {
    s.ok(&["show-options", "-gqv", &format!("@daneel_key_{a}_{w}")])
}

/// A key's command, or nothing where it is unbound.
fn key(s: &Server, k: &str) -> String {
    let o = s.tmux(&["list-keys", "-T", "prefix", "-F", "#{key_command}", k]);
    String::from_utf8_lossy(&o.stdout).trim_end().to_owned()
}

/// The configuration of this server's lab (its own HOME), `toml` as config.toml; tmux.socket is this server's, so that a command without
/// --load reaches it.
fn configure(s: &Server, toml: &str) {
    let dir = s.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let text = format!("[tmux]\nsocket = \"{}\"\n{toml}", s.sock());
    std::fs::write(dir.join("config.toml"), text).expect("write");
}

/// The bar's line: `keys apply --load` from run-shell, whose $TMUX names this server.
#[track_caller]
fn load(s: &Server) {
    let bin = env!("CARGO_BIN_EXE_daneel");
    let said = s.ok(&[
        "run-shell",
        &format!("'{bin}' keys apply --load >/dev/null 2>&1; echo rc=$?"),
    ]);
    assert_eq!(said, "rc=0", "keys apply --load");
}

/// The same with a configuration that does not load: it ends in an error, and changes what it says it changes.
fn load_broken(s: &Server) -> String {
    let bin = env!("CARGO_BIN_EXE_daneel");
    s.ok(&[
        "run-shell",
        &format!("'{bin}' keys apply --load 2>&1; echo rc=$?"),
    ])
}

/// `daneel ARGS` in the lab's environment (its HOME, its configuration), outside tmux.
fn daneel(s: &Server, args: &[&str]) -> (Option<i32>, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
    daneel_lab::lab_env(&mut c, s.root());
    let o = c.args(args).output().expect("spawn daneel");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr),
    )
}

/// The undo as the bar runs it (bar.nix keysUndo).
fn undo(s: &Server) {
    let script = repo("nix/tmux/keys-undo.sh");
    let tmux = s.ok(&["run-shell", "command -v tmux"]);
    s.ok(&["run-shell", &format!("sh '{}' '{tmux}'", script.display())]);
}

fn no_options(s: &Server) -> bool {
    !s.ok(&["show-options", "-g"]).contains("@daneel_key_")
}

/// A key of tmux's own with its note and a person's with -r and a note: bound, loaded twice (the lines, then the whole configuration
/// again), and given back by the undo as they were, the whole table compared, notes included.
#[test]
fn tmux_s_own_and_a_person_s_key_come_back_whole() {
    let Some(s) = server("pk-back") else { return };
    s.ok(&[
        "bind-key",
        "-r",
        "-N",
        "my \"next\" $HOME \\x",
        "a",
        "display-message",
        "mine",
    ]);
    let before = table(&s);
    load(&s);
    assert_eq!(key(&s, "g"), "display-message \"daneel panel\"");
    assert_eq!(
        opt(&s, "panel", "was"),
        "bind-key -N \"Move a floating pane\" -T prefix g switch-client -T move"
    );
    let was_a = opt(&s, "next", "was");
    assert_eq!(
        was_a,
        "bind-key -r -N \"my \\\"next\\\" \\$HOME \\\\x\" -T prefix a display-message mine"
    );
    assert_eq!(opt(&s, "back", "was"), "");
    // the lines loaded twice
    load(&s);
    assert_eq!(opt(&s, "next", "was"), was_a);
    // the whole configuration loaded twice: the person's own line comes first again
    s.ok(&[
        "bind-key",
        "-r",
        "-N",
        "my \"next\" $HOME \\x",
        "a",
        "display-message",
        "mine",
    ]);
    commands(&s);
    load(&s);
    assert_eq!(opt(&s, "next", "was"), was_a);
    assert_eq!(key(&s, "a"), "display-message \"daneel next\"");
    undo(&s);
    assert_eq!(table(&s), before);
    assert!(no_options(&s));
}

/// The comparison of the table can fail: a `_was` without its note gives the key back without it.
#[test]
fn a_was_without_its_note_is_not_the_table_of_before() {
    let Some(s) = server("pk-nonote") else { return };
    s.ok(&["bind-key", "-N", "mine", "a", "display-message", "mine"]);
    let before = table(&s);
    load(&s);
    s.ok(&[
        "set-option",
        "-g",
        "@daneel_key_next_was",
        "bind-key -T prefix a display-message mine",
    ]);
    undo(&s);
    assert_ne!(table(&s), before);
}

/// A key bound by hand after Daneel stays the person's through the undo; the others come back.
#[test]
fn a_key_bound_after_daneel_stays() {
    let Some(s) = server("pk-hand") else { return };
    load(&s);
    s.ok(&["bind-key", "g", "display-message", "hand"]);
    undo(&s);
    assert_eq!(key(&s, "g"), "display-message hand");
    assert_eq!(key(&s, "n"), "next-window");
    assert_eq!(key(&s, "a"), "");
}

/// An `_ours` changed by one letter: the key is not Daneel's any more, and the undo leaves it alone.
#[test]
fn an_ours_changed_by_a_letter_leaves_the_key() {
    let Some(s) = server("pk-ours") else { return };
    load(&s);
    let ours = opt(&s, "panel", "ours");
    s.ok(&[
        "set-option",
        "-g",
        "@daneel_key_panel_ours",
        &format!("{ours}x"),
    ]);
    undo(&s);
    assert_eq!(key(&s, "g"), "display-message \"daneel panel\"");
    assert_eq!(key(&s, "v"), "", "v is tmux's own again: none");
}

/// A run stopped between the bind and the read-back leaves `?`: the key is Daneel's, and its `_was` stays the one from before.
#[test]
fn a_run_stopped_before_the_read_back_keeps_the_key_daneel_s() {
    let Some(s) = server("pk-stopped") else {
        return;
    };
    s.ok(&["bind-key", "a", "display-message", "mine"]);
    let before = table(&s);
    load(&s);
    s.ok(&["set-option", "-g", "@daneel_key_next_ours", "?"]);
    load(&s);
    assert_eq!(
        opt(&s, "next", "was"),
        "bind-key -T prefix a display-message mine"
    );
    s.ok(&["set-option", "-g", "@daneel_key_next_ours", "?"]);
    undo(&s);
    assert_eq!(table(&s), before);
}

/// Two actions swap their keys, by `keys apply` alone (the settings' Apply): each key has the other's, and the undo gives both back.
#[test]
fn two_actions_swap_their_keys() {
    let Some(s) = server("pk-swap") else { return };
    s.ok(&["bind-key", "-N", "mine", "a", "display-message", "mine"]);
    let before = table(&s);
    configure(&s, "");
    load(&s);
    configure(&s, "[keys.prefix]\npanel = \"a\"\nnext = \"g\"\n");
    let (rc, said) = daneel(&s, &["keys", "apply"]);
    assert_eq!(rc, Some(0), "{said}");
    assert_eq!(key(&s, "a"), "display-message \"daneel panel\"");
    assert_eq!(key(&s, "g"), "display-message \"daneel next\"");
    assert_eq!(
        opt(&s, "panel", "was"),
        "bind-key -N \"mine\" -T prefix a display-message mine"
    );
    undo(&s);
    assert_eq!(table(&s), before);
}

/// A key moved to none, then to G: the old key has its own back at once; after the undo G is unbound again.
#[test]
fn a_key_moved_away_gives_the_old_one_back_at_once() {
    let Some(s) = server("pk-moved") else { return };
    let before = table(&s);
    configure(&s, "");
    load(&s);
    configure(&s, "[keys.prefix]\npanel = \"none\"\n");
    assert_eq!(daneel(&s, &["keys", "apply"]).0, Some(0));
    assert_eq!(key(&s, "g"), "switch-client -T move");
    assert_eq!(opt(&s, "panel", "at"), "");
    configure(&s, "[keys.prefix]\npanel = \"G\"\n");
    let (rc, said) = daneel(&s, &["config", "set", "keys.prefix.panel", "G"]);
    assert_eq!(rc, Some(0), "{said}");
    assert!(
        said.contains("tmux has it now") || said.contains("says so already"),
        "{said}"
    );
    assert_eq!(daneel(&s, &["keys", "apply"]).0, Some(0));
    assert_eq!(key(&s, "G"), "display-message \"daneel panel\"");
    assert_eq!(key(&s, "g"), "switch-client -T move");
    undo(&s);
    assert_eq!(table(&s), before);
}

/// `config set` says what tmux has when it cannot bind: a server without the bar, no server; and `keys apply` with no tmux to run says that,
/// not that no server answered.
#[test]
fn config_set_says_when_tmux_does_not_have_it() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("pk-said");
    configure(&s, "");
    let set = |s: &Server, key: &str| {
        daneel(
            s,
            &[
                "config",
                "set",
                "--scope",
                "shared",
                "keys.prefix.back",
                key,
            ],
        )
    };
    let (rc, said) = set(&s, "B");
    assert_eq!(rc, Some(0), "{said}");
    assert!(
        said.contains("the bar is not loaded in this tmux server: it binds it when it loads"),
        "{said}"
    );
    assert!(!said.contains("tmux has it now"), "{said}");
    let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
    daneel_lab::lab_env(&mut c, s.root());
    let empty = s.root().join("no-tmux-here");
    std::fs::create_dir_all(&empty).expect("mkdir");
    let o = c
        .env("PATH", &empty)
        .args(["keys", "apply"])
        .output()
        .expect("spawn daneel");
    let text =
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    assert_ne!(o.status.code(), Some(0), "{text}");
    assert!(text.contains("cannot run tmux"), "{text}");
    assert!(!text.contains("no tmux server answered"), "{text}");
    s.ok(&["kill-server"]);
    let (rc, said) = set(&s, "C");
    assert_eq!(rc, Some(0), "{said}");
    assert!(
        said.contains("no tmux server answered: the bar binds it when it loads"),
        "{said}"
    );
}

/// A key kept as it was (the same key, Daneel's binding on it) when a line of another action is refused in the same run: its records stay,
/// and the undo gives back what the person had there (audit: they were dropped, and Daneel's binding stayed after an off).
#[test]
fn a_kept_key_keeps_its_records_when_another_line_is_refused() {
    let Some(s) = server("pk-kept") else { return };
    s.ok(&["bind-key", "g", "display-message", "mine"]);
    let before = table(&s);
    load(&s);
    assert_eq!(opt(&s, "panel", "at"), "g");
    // next's command one that tmux refuses (a bar's lines of another version, say)
    s.ok(&[
        "set-option",
        "-g",
        "@daneel_key_next_cmd",
        "display-message x }",
    ]);
    let said = load_broken(&s);
    assert!(said.contains("refused"), "{said}");
    assert_eq!(opt(&s, "panel", "at"), "g", "{said}");
    assert!(
        opt(&s, "panel", "was").contains("display-message mine"),
        "{said}"
    );
    undo(&s);
    assert_eq!(table(&s), before);
}

/// `config set` of a prefix key binds it at once (Apply kind `at once`), without a service.
#[test]
fn config_set_binds_a_prefix_key_at_once() {
    let Some(s) = server("pk-set") else { return };
    configure(&s, "");
    load(&s);
    let (rc, said) = daneel(
        &s,
        &[
            "config",
            "set",
            "--scope",
            "shared",
            "keys.prefix.back",
            "B",
        ],
    );
    assert_eq!(rc, Some(0), "{said}");
    assert!(said.contains("tmux has it now"), "{said}");
    assert_eq!(key(&s, "B"), "display-message \"daneel back\"");
    assert_eq!(opt(&s, "back", "at"), "B");
}

/// The bar's hand-made lines of the last versions of nix/tmux/bar.nix (tests/fixtures/old-prefix-keys, by the commit; 04cb0068,
/// 9174b515 and fda27e86 bind what 295ce6b0 binds; 99d1e15b is the last before keys.prefix.*, its tab menu's items cut to fit the room and
/// its tmux the supported one), as a running server has them after the upgrade: none of them is kept as the person's, and after the undo
/// the table is tmux's own.
#[test]
fn the_old_bar_s_keys_are_not_kept_as_the_person_s() {
    for pin in [
        "99d1e15b", "295ce6b0", "04cb0068", "9174b515", "fda27e86", "037e12c7",
    ] {
        let file = match pin {
            "037e12c7" => "037e12c7",
            "99d1e15b" => "99d1e15b",
            _ => "295ce6b0",
        };
        let Some(s) = server(&format!("pk-old-{pin}")) else {
            return;
        };
        let stock = table(&s);
        let lines = repo(&format!("tests/fixtures/old-prefix-keys/{file}.conf"));
        s.ok(&["source-file", lines.to_str().expect("UTF-8")]);
        assert!(key(&s, "u").len() > 13_000, "{pin}: the tab menu");
        load(&s);
        assert_eq!(
            opt(&s, "panel", "was"),
            "bind-key -N \"Move a floating pane\" -T prefix g switch-client -T move",
            "{pin}"
        );
        for a in ["next", "back", "tab_menu", "palette"] {
            assert_eq!(opt(&s, a, "was"), "", "{pin}: {a}");
        }
        undo(&s);
        assert_eq!(table(&s), stock, "{pin}");
    }
}

/// Its negative: a person's own `bind g` that opens the panel by hand begins otherwise, and is theirs.
#[test]
fn a_hand_written_panel_key_is_the_person_s() {
    let Some(s) = server("pk-own-g") else { return };
    s.ok(&[
        "bind-key",
        "g",
        "run-shell",
        "-C",
        "display-popup -E 'daneel panel'",
    ]);
    let before = table(&s);
    load(&s);
    assert!(
        opt(&s, "panel", "was").contains("display-popup -E 'daneel panel'"),
        "{}",
        opt(&s, "panel", "was")
    );
    undo(&s);
    assert_eq!(table(&s), before);
}

/// A configuration that does not load changes nothing bound on a server that has Daneel's keys, and gives a new one the defaults (prefix g
/// opens the panel, which says what is wrong).
#[test]
fn a_broken_configuration_binds_only_a_new_server() {
    let Some(s) = server("pk-broken") else { return };
    configure(&s, "[keys.prefix]\npanel = \"G\"\n");
    load(&s);
    let (bound, options) = (table(&s), s.ok(&["show-options", "-g"]));
    configure(&s, "[keys.prefix]\npanel = \"#\"\n");
    assert!(load_broken(&s).ends_with("rc=1"));
    assert_eq!((table(&s), s.ok(&["show-options", "-g"])), (bound, options));
    let Some(fresh) = server("pk-broken-new") else {
        return;
    };
    configure(&fresh, "[keys.prefix]\npanel = \"#\"\n");
    assert!(load_broken(&fresh).ends_with("rc=1"));
    assert_eq!(key(&fresh, "g"), "display-message \"daneel panel\"");
    assert_eq!(opt(&fresh, "tab_menu", "at"), "u");
}

/// A second server that loads the configuration (tmux.socket naming the first) changes only itself.
#[test]
fn a_second_server_changes_only_itself() {
    let Some(first) = server("pk-first") else {
        return;
    };
    let Some(second) = server("pk-second") else {
        return;
    };
    let mine = table(&first);
    let dir = second.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("config.toml"),
        format!("[tmux]\nsocket = \"{}\"\n", first.sock()),
    )
    .expect("write");
    load(&second);
    assert_eq!(key(&second, "g"), "display-message \"daneel panel\"");
    assert_eq!(table(&first), mine);
    for a in ACTIONS {
        assert_eq!(opt(&first, a, "at"), "", "{a}");
    }
}

/// The real tab menu (15 KB, more than tmux takes as one argument) goes through, from the bar's configuration.
#[test]
fn the_real_tab_menu_goes_through() {
    let Some(conf) = std::env::var_os("DANEEL_TMUX_CONF") else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "DANEEL_TMUX_CONF is not set"
        );
        return;
    };
    if !tmux_present() {
        return;
    }
    let s = Server::start("pk-real");
    s.ok(&["source-file", conf.to_str().expect("UTF-8")]);
    load(&s);
    let menu = key(&s, "u");
    assert!(
        menu.len() > 13_000 && menu.contains("display-menu"),
        "{}",
        menu.len()
    );
    assert_eq!(opt(&s, "tab_menu", "at"), "u");
    assert!(key(&s, "g").contains(" panel'"));
}

fn check(s: &Server) -> String {
    let (rc, said) = daneel(s, &["keys", "check"]);
    assert_eq!(rc, Some(0), "{said}");
    said.lines()
        .filter(|l| l.contains("keys:") || l.contains("undo gives"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The clash check's lines, each from a server made for it; nothing for a key that was free.
#[test]
fn the_clash_check_says_each_case() {
    let Some(s) = server("pk-clash") else { return };
    s.ok(&["bind-key", "-r", "a", "display-message", "mine"]);
    configure(&s, "");
    load(&s);
    assert_eq!(
        check(&s),
        "note  keys: prefix g (panel) shadows tmux's own: Move a floating pane\n\
         warn  keys: prefix a (next) shadows yours: display-message mine\n      \
         undo gives it back; another key: daneel settings keys"
    );
    // --json: each action
    let (_, json) = daneel(&s, &["keys", "check", "--json"]);
    assert!(
        json.contains(r#""action":"back","key":"b","shadows":null,"was":null,"state":"ours""#),
        "{json}"
    );
    assert!(
        json.contains(r#""action":"panel","key":"g","shadows":"tmux""#),
        "{json}"
    );
    // bound by hand after Daneel
    s.ok(&["bind-key", "b", "display-message", "hand"]);
    assert!(check(&s).contains("warn  keys: prefix b (back) is bound to something else after Daneel: display-message hand"), "{}", check(&s));
    // configured elsewhere than the server has it
    configure(&s, "[keys.prefix]\npanel = \"G\"\n");
    assert!(
        check(&s)
            .contains("warn  keys: keys.prefix.panel is G, tmux still has g: daneel keys apply"),
        "{}",
        check(&s)
    );
    // the prefix key itself
    let Some(p) = server("pk-clash-prefix") else {
        return;
    };
    configure(&p, "[keys.prefix]\npanel = \"C-b\"\n");
    load(&p);
    assert!(
        check(&p).contains("warn  keys: prefix C-b (panel) is your prefix key too: pressing it twice no longer sends it"),
        "{}",
        check(&p)
    );
    // negative: a command that begins as tmux's own is the person's (tmux's n is next-window alone)
    let Some(n) = server("pk-clash-n") else {
        return;
    };
    n.ok(&["bind-key", "n", "next-window", "-a"]);
    configure(&n, "[keys.prefix]\nnext = \"n\"\n");
    load(&n);
    assert!(
        check(&n).contains("warn  keys: prefix n (next) shadows yours: next-window -a"),
        "{}",
        check(&n)
    );
}

/// With no tmux server: no line of it, and no error.
#[test]
fn the_clash_check_without_a_server_says_nothing() {
    let Some(s) = server("pk-clash-none") else {
        return;
    };
    let dir = s.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let gone = s.root().join("no-server");
    std::fs::write(
        dir.join("config.toml"),
        format!("[tmux]\nsocket = \"{}\"\n", gone.display()),
    )
    .expect("write");
    assert_eq!(check(&s), "");
}
