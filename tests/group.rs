//! `daneel group`, run against a lab tmux: tabs of one group together, names that are only ever data.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_json::Value;
use daneel_lab::{Server, lab_env, tmux_present, until, write_program};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

struct Desk {
    s: Server,
}

impl Desk {
    fn new(name: &str) -> Self {
        let s = Server::start(name);
        let dir = s.root().join("home/.config/daneel");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, s.sock());
        std::fs::write(dir.join("config.json"), config).expect("write");
        s.ok(&["set-option", "-g", "renumber-windows", "off"]);
        s.ok(&["set-option", "-g", "automatic-rename", "off"]);
        // not "0": a view's `_dnl_N` must sort before it, as it does before a session's name
        s.ok(&["rename-session", "main"]);
        s.ok(&["rename-window", "-t", ":0", "a"]);
        for n in ["b", "c", "d", "e"] {
            s.ok(&["new-window", "-d", "-n", n, "exec sleep 1000"]);
        }
        Desk { s }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        lab_env(&mut c, self.s.root())
            .env("TMUX_TMPDIR", self.s.root())
            .current_dir(self.s.root())
            .args(args);
        c
    }

    fn daneel(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("spawn daneel")
    }

    #[track_caller]
    fn done(&self, args: &[&str]) -> String {
        let out = self.daneel(args);
        daneel_lab::assert_ok(&out);
        String::from_utf8(out.stdout).expect("UTF-8")
    }

    fn id(&self, name: &str) -> String {
        let all = self.s.ok(&[
            "list-windows",
            "-t",
            "=main:",
            "-F",
            "#{window_name} #{window_id}",
        ]);
        let found = all
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name} ")));
        found.expect("a window of that name").to_owned()
    }

    /// The tabs in order, `name` or `name:group`, the current one with `*`.
    fn tabs(&self) -> String {
        let f = "#{window_name}#{?#{@daneel_group},:#{@daneel_group},}#{?window_active,*,}";
        let all = self.s.ok(&["-u", "list-windows", "-t", "=main:", "-F", f]);
        all.lines().collect::<Vec<_>>().join(" ")
    }

    fn indexes(&self) -> String {
        let all = self
            .s
            .ok(&["list-windows", "-t", "=main:", "-F", "#{window_index}"]);
        all.lines().collect::<Vec<_>>().join(" ")
    }

    fn set(&self, group: &str, window: &str) {
        self.done(&["group", "set", group, &self.id(window)]);
    }

    fn state(&self) -> PathBuf {
        self.s.root().join("home/.local/state/daneel/groups")
    }

    /// The window ids of the only group.
    fn listed_ids(&self) -> Vec<String> {
        let v = daneel_json::parse(&self.done(&["--json", "group", "ls"])).expect("JSON");
        let groups = v.get("data").and_then(|d| d.get("groups"));
        let groups = groups.and_then(Value::as_array).expect("groups");
        assert_eq!(groups.len(), 1);
        let windows = groups[0].get("windows").and_then(Value::as_array);
        let id = |w: &Value| w.get("id").and_then(Value::as_str).map(str::to_owned);
        windows.expect("windows").iter().filter_map(id).collect()
    }

    /// `name slot folded: window…` of each group, from `ls --json`.
    fn listed(&self) -> Vec<String> {
        let v = daneel_json::parse(&self.done(&["--json", "group", "ls"])).expect("JSON");
        let groups = v.get("data").and_then(|d| d.get("groups"));
        let groups = groups.and_then(Value::as_array).expect("groups");
        let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).expect("text").to_owned();
        groups
            .iter()
            .map(|g| {
                let windows = g.get("windows").and_then(Value::as_array).expect("windows");
                let windows: Vec<String> = windows
                    .iter()
                    .map(|w| {
                        assert_eq!(text(w, "id"), self.id(&text(w, "name")));
                        let index = w.get("index").and_then(Value::as_i64).expect("index");
                        format!("{index}={}", text(w, "name"))
                    })
                    .collect();
                format!(
                    "{} {} {}: {}",
                    text(g, "name"),
                    g.get("slot").and_then(Value::as_i64).expect("slot"),
                    g.get("folded") == Some(&Value::Bool(true)),
                    windows.join(" ")
                )
            })
            .collect()
    }
}

struct Ends(std::process::Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Every file called `planted` under `dir`.
fn planted(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if e.file_name() == "planted" {
            found.push(e.path());
        }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            planted(&e.path(), found);
        }
    }
}

#[test]
fn tabs_of_a_group_stand_together() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grptogether");
    d.set("api", "b");
    // the first of a group stays where it is
    assert_eq!(d.tabs(), "a* b:api c d e");
    d.set("api", "e");
    assert_eq!(d.tabs(), "a* b:api e:api c d");
    assert_eq!(d.indexes(), "0 1 2 3 4");
    // one that stands before its group goes to its end, and the current tab stays the current one
    d.set("api", "a");
    assert_eq!(d.tabs(), "b:api e:api a:api* c d");
    d.set("web", "c");
    d.s.ok(&["select-window", "-t", &d.id("d")]);
    d.set("api", "d");
    assert_eq!(d.tabs(), "b:api e:api a:api d:api* c:web");
    // e leaves from the middle of api: it goes after api's last tab, so that api stays together (audit: it stayed, and split it)
    d.done(&["group", "clear", &d.id("e")]);
    assert_eq!(d.tabs(), "b:api a:api d:api* e c:web");
    d.done(&["group", "set", "web", &d.id("e")]);
    assert_eq!(d.tabs(), "b:api a:api d:api* c:web e:web");
    // a member that somebody moved apart goes back to its group's end
    d.s.ok(&[
        "move-window",
        "-d",
        "-a",
        "-s",
        &d.id("a"),
        "-t",
        &d.id("c"),
    ]);
    d.s.ok(&["move-window", "-r", "-t", "=main:"]);
    assert_eq!(d.tabs(), "b:api d:api* c:web a:api e:web");
    d.set("api", "a");
    assert_eq!(d.tabs(), "b:api d:api* a:api c:web e:web");

    assert_eq!(
        d.listed(),
        ["api 1 false: 0=b 1=d 2=a", "web 2 false: 3=c 4=e"]
    );
    d.done(&["group", "colour", "api", "7"]);
    d.done(&["group", "fold", "web"]);
    assert_eq!(
        d.listed(),
        ["api 7 false: 0=b 1=d 2=a", "web 2 true: 3=c 4=e"]
    );
    d.done(&["group", "colour", "api", "0"]);
    d.done(&["group", "unfold", "web"]);
    assert_eq!(
        d.listed(),
        ["api 1 false: 0=b 1=d 2=a", "web 2 false: 3=c 4=e"]
    );
    let text = d.done(&["group", "ls"]);
    assert!(text.starts_with("api  colour 1\n"), "{text}");
    for bad in [
        &["colour", "api", "9"][..],
        &["colour", "a#b", "1"],
        &["fold", "50%"],
    ] {
        let out = d.daneel(&[&["group"], bad].concat());
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
    }
}

#[test]
fn a_bad_state_file_is_defaults_said_once() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpstate");
    d.set("api", "b");
    let said = |d: &Desk| {
        let out = d.daneel(&["group", "ls"]);
        daneel_lab::assert_ok(&out);
        String::from_utf8(out.stderr).expect("UTF-8")
    };
    assert_eq!(said(&d).lines().count(), 1, "missing");
    d.done(&["group", "colour", "api", "3"]);
    assert_eq!(said(&d), "");
    std::fs::write(d.state(), "daneel-groups 1\ngarbage\n").expect("write");
    assert_eq!(said(&d).lines().count(), 1, "bad");
    assert_eq!(d.listed(), ["api 1 false: 1=b"]);
}

#[test]
fn the_current_window_is_the_default() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpcurrent");
    let pane =
        d.s.ok(&["display-message", "-p", "-t", &d.id("c"), "#{pane_id}"]);
    let pid = d.s.ok(&["display-message", "-p", "#{pid}"]);
    let inside = |args: &[&str], pid: &str| {
        let tmux = format!("{},{pid},0", d.s.sock());
        let mut c = d.command(args);
        c.env("TMUX", tmux).env("TMUX_PANE", &pane);
        c.output().expect("spawn daneel")
    };
    daneel_lab::assert_ok(&inside(&["group", "set", "api"], &pid));
    assert_eq!(d.tabs(), "a* b c:api d e");
    daneel_lab::assert_ok(&inside(&["group", "clear"], &pid));
    assert_eq!(d.tabs(), "a* b c d e");
    // a pane of another server says nothing about this one
    let out = inside(&["group", "set", "api"], "1");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(d.daneel(&["group", "set", "api"]).status.code(), Some(2));
    assert_eq!(
        d.daneel(&["group", "set", "api", "@99"]).status.code(),
        Some(1)
    );
    assert_eq!(
        d.daneel(&["group", "set", "api", ":1"]).status.code(),
        Some(2)
    );
    assert_eq!(d.tabs(), "a* b c d e");
}

/// The bar's formats ask for no drop that changes nothing; the verb holds by itself, for a layout that changed under a drag.
#[test]
fn a_drop_on_the_own_groups_name_moves_nothing() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpownname");
    for tab in ["b", "c"] {
        d.set("api", tab);
    }
    // apart from its group by somebody's hand: there, and only there, would a join at the end have a move to make
    d.s.ok(&[
        "move-window",
        "-d",
        "-a",
        "-s",
        &d.id("c"),
        "-t",
        &d.id("e"),
    ]);
    let session =
        d.s.ok(&["display-message", "-p", "-t", "=main:", "#{session_id}"]);
    let target = format!("={}", d.id("c"));
    d.done(&["group", "drop", &d.id("b"), session.trim(), &target]);
    assert_eq!(d.tabs(), "a* b:api d e c:api");
}

#[test]
fn a_name_is_only_ever_data() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grphostile");
    let b = d.id("b");
    for bad in [
        "",
        "#(touch planted)",
        "#{pid}",
        "%H",
        "a\nkill-server",
        "abcdefghijklmnopqrstuvwxy",
    ] {
        let out = d.daneel(&["group", "set", bad, &b]);
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
        assert_eq!(d.tabs(), "a* b c d e", "{bad:?}");
    }
    for name in [
        "$(touch planted)",
        "'; kill-server; '",
        "}",
        ";",
        "a;",
        "a\\;",
        "-g",
        "{ kill-server }",
        "漢字 wide",
    ] {
        d.done(&["group", "set", "--", name, &b]);
        let at =
            d.s.ok(&["-u", "show-options", "-wqv", "-t", &b, "@daneel_group"]);
        assert_eq!(at, name);
        d.done(&["group", "set", "--", name, &d.id("e")]);
        assert_eq!(d.listed(), [format!("{name} 1 false: 1=b 2=e")]);
        d.done(&["group", "clear", &d.id("e")]);
        d.done(&["group", "clear", &b]);
        d.s.ok(&["move-window", "-s", &d.id("e"), "-t", ":9"]);
        d.s.ok(&["move-window", "-r"]);
    }
    // set straight in tmux, past `group set`: a group and a window name are read back, listed and moved past, and run nothing
    let raw = "#(touch planted)";
    d.s.ok(&["set-option", "-w", "-t", &d.id("c"), "@daneel_group", raw]);
    d.s.ok(&[
        "set-option",
        "-w",
        "-t",
        &d.id("d"),
        "@daneel_group",
        "a\nkill-server",
    ]);
    // rename-window expands formats, so the # is doubled for it to be stored
    let odd = "q\"\\##(touch planted)";
    d.s.ok(&["rename-window", "-t", &b, odd]);
    d.done(&["group", "set", "api", &b]);
    let v = daneel_json::parse(&d.done(&["--json", "group", "ls"])).expect("JSON");
    let groups = v.get("data").and_then(|v| v.get("groups"));
    let groups = groups.and_then(Value::as_array).expect("groups");
    let names: Vec<_> = groups
        .iter()
        .filter_map(|g| g.get("name")?.as_str())
        .collect();
    assert_eq!(names, ["api"]);
    let window = groups[0]
        .get("windows")
        .and_then(Value::as_array)
        .expect("windows");
    // as tmux keeps it (it doubles a backslash itself)
    let kept =
        d.s.ok(&["display-message", "-p", "-t", &b, "#{window_name}"]);
    assert!(
        kept.contains('"') && kept.contains('\\') && kept.contains("#(touch"),
        "{kept}"
    );
    assert_eq!(
        window[0].get("name").and_then(Value::as_str),
        Some(kept.as_str())
    );
    d.done(&["group", "ls"]);
    let found = |d: &Desk| {
        let mut found = Vec::new();
        planted(d.s.root(), &mut found);
        planted(Path::new(env!("CARGO_MANIFEST_DIR")), &mut found);
        found
    };
    assert_eq!(found(&d), Vec::<PathBuf>::new());
    // and it would be seen: the same words run by a shell
    let root = d.s.root().display().to_string();
    d.s.ok(&[
        "run-shell",
        &format!("cd '{root}' && true $(touch planted)"),
    ]);
    assert_eq!(found(&d).len(), 1);
}

#[test]
fn a_move_runs_the_saver_and_the_layout() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpsave");
    let ran = d.s.root().join("ran");
    for (option, word) in [("@daneel_save", "save"), ("@daneel_rows", "rows")] {
        let script = d.s.root().join(word);
        // its arguments (none) and the tabs as it finds them: which call it ran after
        let text = format!(
            "#!/bin/sh\necho {word} \"$@\" $(tmux -S '{}' list-windows -t =main: -F '#{{window_name}}') >>'{}'\n",
            d.s.sock(),
            ran.display()
        );
        write_program(&script, &text);
        d.s.ok(&["set-option", "-g", option, script.to_str().expect("UTF-8")]);
    }
    let lines = || {
        let text = std::fs::read_to_string(&ran).unwrap_or_default();
        let mut l: Vec<String> = text.lines().map(str::to_owned).collect();
        l.sort();
        l
    };
    d.set("api", "b");
    d.done(&["group", "clear", &d.id("b")]);
    d.set("api", "b");
    // none of those moved a tab: the grid and the save record change all the same
    let still = [["rows a b c d e"; 3], ["save a b c d e"; 3]].concat();
    until(
        "the saver and the layout after a change that moves nothing",
        Duration::from_secs(5),
        Duration::from_millis(5),
        || {
            let got = lines();
            (got == still).then_some(()).ok_or(format!("{got:?}"))
        },
    );
    std::fs::remove_file(&ran).expect("remove");
    d.set("api", "d");
    until(
        "the saver and the layout after the move",
        Duration::from_secs(5),
        Duration::from_millis(5),
        || {
            let got = lines();
            if got == ["rows a b d c e", "save a b d c e"] {
                Ok(())
            } else {
                Err(format!("{got:?}"))
            }
        },
    );
    // without the options, a move still moves
    d.s.ok(&["set-option", "-gu", "@daneel_save"]);
    d.s.ok(&["set-option", "-gu", "@daneel_rows"]);
    d.set("api", "e");
    assert_eq!(d.tabs(), "a* b:api d:api e:api c");
}

#[test]
fn a_fold_and_a_colour_run_the_layout() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpfold");
    let ran = d.s.root().join("ran");
    let script = d.s.root().join("rows");
    write_program(
        &script,
        &format!("#!/bin/sh\necho rows >>'{}'\n", ran.display()),
    );
    d.s.ok(&[
        "set-option",
        "-g",
        "@daneel_rows",
        script.to_str().expect("UTF-8"),
    ]);
    d.set("api", "b");
    let runs = |n: usize| {
        until(
            "the layout",
            Duration::from_secs(5),
            Duration::from_millis(5),
            || {
                let got = std::fs::read_to_string(&ran).unwrap_or_default();
                (got.lines().count() == n).then_some(()).ok_or(got)
            },
        );
    };
    runs(1);
    d.done(&["group", "fold", "api"]);
    runs(2);
    d.done(&["group", "unfold", "api"]);
    runs(3);
    d.done(&["group", "colour", "api", "3"]);
    runs(4);
}

#[test]
fn a_viewed_tab_is_moved_in_its_own_session() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpviewed");
    let e = d.id("e");
    // as the agent makes a view: its own session, marked, with the window linked into it
    d.s.ok(&["new-session", "-d", "-s", "_dnl_7", "exec sleep 1000"]);
    d.s.ok(&["set-option", "-t", "=_dnl_7:", "@dnl_agent", "1"]);
    d.s.ok(&["link-window", "-k", "-s", &e, "-t", "=_dnl_7:^"]);
    d.set("api", "b");
    d.done(&["group", "set", "api", &e]);
    assert_eq!(d.tabs(), "a* b:api e:api c d");
    assert_eq!(d.listed(), ["api 1 false: 1=b 2=e"]);
    // and from the viewed pane itself, which tmux may place in the view's session
    d.done(&["group", "clear", &e]);
    // named with its session: `@N` alone may take the view's link of it
    let from = format!("=main:{e}");
    d.s.ok(&["move-window", "-d", "-s", &from, "-t", "=main:9"]);
    let pane = d.s.ok(&["display-message", "-p", "-t", &e, "#{pane_id}"]);
    let pid = d.s.ok(&["display-message", "-p", "#{pid}"]);
    let mut c = d.command(&["group", "set", "api"]);
    c.env("TMUX", format!("{},{pid},0", d.s.sock()))
        .env("TMUX_PANE", pane);
    daneel_lab::assert_ok(&c.output().expect("spawn daneel"));
    assert_eq!(d.tabs(), "a* b:api e:api c d");
}

#[test]
fn a_window_linked_into_two_sessions_is_listed_once() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grplinked");
    d.s.ok(&[
        "new-session",
        "-d",
        "-s",
        "work",
        "-n",
        "x",
        "exec sleep 1000",
    ]);
    d.s.ok(&[
        "new-window",
        "-d",
        "-t",
        "=work:",
        "-n",
        "y",
        "exec sleep 1000",
    ]);
    let c = d.id("c");
    d.s.ok(&["link-window", "-d", "-s", &c, "-t", "=work:5"]);
    let x =
        d.s.ok(&["display-message", "-p", "-t", "=work:x", "#{window_id}"]);
    d.done(&["group", "set", "web", &x]);
    // @N alone: the first session that has it
    d.set("web", "c");
    assert_eq!(d.listed_ids().len(), 2);
    let f = "#{window_name}#{?#{@daneel_group},:#{@daneel_group},}";
    let work = d.s.ok(&["list-windows", "-t", "=work:", "-F", f]);
    assert_eq!(work.lines().collect::<Vec<_>>(), ["x:web", "y", "c:web"]);
}

#[test]
fn the_client_a_key_names_says_the_tab() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpclient");
    let out = Server::start("grpclientout");
    d.s.ok(&["select-window", "-t", &d.id("c")]);
    let attach = format!("TMUX= exec tmux -S '{}' attach -t =main:", d.s.sock());
    out.ok(&["respawn-pane", "-k", "-t", ":0.0", &attach]);
    let client =
        d.s.wait(&["list-clients", "-F", "#{client_name}"], |c| !c.is_empty());
    let pid = d.s.ok(&["display-message", "-p", "#{pid}"]);
    let mut c = d.command(&["group", "set", "api"]);
    c.env("TMUX", format!("{},{pid},0", d.s.sock()))
        .env("DANEEL_CLIENT", client);
    daneel_lab::assert_ok(&c.output().expect("spawn daneel"));
    assert_eq!(d.tabs(), "a b c:api* d e");
}

#[test]
fn leaving_a_group_keeps_it_together_from_base_index_1() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpleave");
    d.s.ok(&["set-option", "-g", "base-index", "1"]);
    d.s.ok(&["move-window", "-r", "-t", "=main:"]);
    d.set("web", "a");
    d.set("web", "b");
    d.set("web", "c");
    assert_eq!(d.tabs(), "a:web* b:web c:web d e");
    // a new group for a tab in the middle of another
    d.set("solo", "b");
    assert_eq!(d.tabs(), "a:web* c:web b:solo d e");
    assert_eq!(d.indexes(), "1 2 3 4 5");
    // into a group from outside it, then out of the middle of that one into another
    d.set("web", "b");
    d.set("db", "e");
    assert_eq!(d.tabs(), "a:web* c:web b:web d e:db");
    d.set("db", "c");
    assert_eq!(d.tabs(), "a:web* b:web d e:db c:db");
}

#[test]
fn an_inherited_option_is_nobodys_group() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpinherit");
    d.s.ok(&["set-option", "-t", "=main:", "@daneel_group", "web"]);
    d.s.ok(&["set-option", "-g", "@daneel_group", "all"]);
    d.s.ok(&["set-option", "-gw", "@daneel_group", "win"]);
    assert_eq!(d.listed(), Vec::<String>::new());
    d.set("api", "b");
    assert_eq!(d.listed(), ["api 1 false: 1=b"]);
    d.done(&["group", "clear", &d.id("b")]);
    assert_eq!(d.listed(), Vec::<String>::new());
}

#[test]
fn more_windows_than_one_command_list_holds() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpmany");
    for i in 0..260 {
        let n = format!("w{i}");
        d.s.ok(&[
            "new-window",
            "-d",
            "-t",
            "=main:",
            "-n",
            &n,
            "exec sleep 1000",
        ]);
    }
    d.set("api", "b");
    d.set("api", "w259");
    assert_eq!(d.listed(), ["api 1 false: 1=b 2=w259"]);
}

#[test]
fn a_refused_command_is_not_a_server_that_is_down() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grprefused");
    let (b, c) = (d.id("b"), d.id("d"));
    d.set("api", "b");
    // the group's last tab goes while the list runs: the move is refused, after set-option
    let kill = format!("kill-window -t {b}");
    d.s.ok(&["set-hook", "-g", "after-set-option", &kill]);
    let out = d.daneel(&["--json", "group", "set", "api", &c]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains(r#""code":"pane_gone""#), "{said}");
    d.s.ok(&["kill-server"]);
    for args in [
        &["group", "set", "api", "@0"][..],
        &["group", "clear", "@0"],
        &["group", "ls"],
    ] {
        let out = d.daneel(args);
        assert_eq!(out.status.code(), Some(3), "{args:?}");
    }
}

#[test]
fn twenty_writers_at_once_keep_twenty() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpwriters");
    let mut all: Vec<_> = (0..20)
        .map(|i| {
            let name = format!("g{i}");
            d.command(&["group", "fold", &name])
                .spawn()
                .expect("spawn daneel")
        })
        .collect();
    for c in &mut all {
        assert!(c.wait().expect("wait").success());
    }
    let text = std::fs::read_to_string(d.state()).expect("read");
    assert_eq!(text.lines().count(), 21, "{text}");
}

#[test]
fn a_file_that_is_not_to_be_written_over_is_left() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpfiles");
    std::fs::create_dir_all(d.state().parent().expect("dir")).expect("mkdir");
    let big = format!("daneel-groups 1\n{}", "3 0 apiserver\n".repeat(5000));
    for (text, code, exit) in [
        ("daneel-groups 2\nnew things\n".to_owned(), "file_exists", 3),
        ("my own notes\n".to_owned(), "file_exists", 3),
        (big, "too_large", 1),
    ] {
        std::fs::write(d.state(), &text).expect("write");
        let out = d.daneel(&["--json", "group", "fold", "api"]);
        let said = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(exit), "{said}");
        assert!(said.contains(&format!(r#""code":"{code}""#)), "{said}");
        assert_eq!(std::fs::read_to_string(d.state()).expect("read"), text);
        let out = d.daneel(&["group", "ls"]);
        daneel_lab::assert_ok(&out);
        assert_eq!(String::from_utf8_lossy(&out.stderr).lines().count(), 1);
    }
    // a pipe at the path: nobody waits for its writer
    std::fs::remove_file(d.state()).expect("remove");
    let made = Command::new("mkfifo")
        .arg(d.state())
        .status()
        .expect("mkfifo");
    assert!(made.success());
    for args in [&["group", "ls"][..], &["group", "fold", "api"]] {
        // killed by its handle when the wait gives up, so that a red run leaves nothing
        let mut c = Ends(d.command(args).spawn().expect("spawn daneel"));
        let ended = until(
            "daneel ends beside a pipe",
            Duration::from_secs(5),
            Duration::from_millis(5),
            || match c.0.try_wait() {
                Ok(Some(s)) => Ok(s),
                _ => Err("still running".to_owned()),
            },
        );
        assert_eq!(ended.success(), args[1] == "ls", "{args:?}");
    }
}

#[test]
fn a_window_is_said_one_way() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpsaid");
    for bad in ["@007", "@", "7", "%1"] {
        let out = d.daneel(&["group", "set", "api", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
    }
    // outside this tmux with no server: say which window, not that tmux is down
    d.s.ok(&["kill-server"]);
    assert_eq!(d.daneel(&["group", "set", "api"]).status.code(), Some(2));
}

/// Inside a tmux and with no tmux.socket, `daneel group` speaks to THAT server ($TMUX), as tmux itself does; a server at the default place is
/// left as it was (24 Dec: it was the person's live one). Both have a window @1, so a group set on the wrong one shows.
#[test]
fn inside_a_tmux_the_group_goes_to_that_server() {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    if !tmux_present() {
        return;
    }
    let inside = Server::start("ginside");
    inside.ok(&["new-window", "-d", "-n", "x", "exec sleep 1000"]);
    let uid = std::fs::metadata(inside.root()).expect("root").uid();
    let base = inside.root().join("tmp");
    let dir = base.join(format!("tmux-{uid}"));
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .expect("mkdir");
    let def = dir.join("default");
    let tmux = |args: &[&str]| {
        let mut c = Command::new("tmux");
        lab_env(&mut c, inside.root())
            .arg("-S")
            .arg(&def)
            .args(args);
        c.output().expect("tmux")
    };
    struct Ends<'a>(&'a dyn Fn(&[&str]) -> Output);
    impl Drop for Ends<'_> {
        fn drop(&mut self) {
            let _ = (self.0)(&["kill-server"]);
        }
    }
    daneel_lab::assert_ok(&tmux(&[
        "-f",
        "/dev/null",
        "new-session",
        "-d",
        "-s",
        "def",
        "exec sleep 1000",
    ]));
    let _ends = Ends(&tmux);
    daneel_lab::assert_ok(&tmux(&["new-window", "-d", "-n", "y", "exec sleep 1000"]));
    // a configuration with no tmux.socket
    let conf = inside.root().join("home/.config/daneel");
    std::fs::create_dir_all(&conf).expect("mkdir");
    std::fs::write(conf.join("config.json"), r#"{"ui":{"lang":"en"}}"#).expect("write");
    let pid = inside.ok(&["display-message", "-p", "#{pid}"]);
    let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
    lab_env(&mut c, inside.root())
        .env("TMUX_TMPDIR", &base)
        .env("TMUX", format!("{},{},0", inside.sock(), pid.trim()))
        .args(["group", "set", "web", "@1"]);
    daneel_lab::assert_ok(&c.output().expect("spawn daneel"));
    let group = |out: Output| {
        String::from_utf8(out.stdout)
            .expect("UTF-8")
            .trim()
            .to_owned()
    };
    assert_eq!(
        inside
            .ok(&["show-options", "-wqv", "-t", "@1", "@daneel_group"])
            .trim(),
        "web"
    );
    for w in ["@0", "@1"] {
        assert_eq!(
            group(tmux(&["show-options", "-wqv", "-t", w, "@daneel_group"])),
            "",
            "the default server's {w}"
        );
    }
}

/// tmux takes 16 KiB of arguments in one command list. More tabs than that holds are refused before anything is changed, saying how many would
/// do, and that many do.
#[test]
fn more_tabs_than_one_command_list_holds_are_refused_with_the_number() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grplimit");
    for _ in 0..135 {
        d.s.ok(&["new-window", "-d", "exec sleep 1000"]);
    }
    let ids =
        d.s.ok(&["list-windows", "-t", "=main:", "-F", "#{window_id}"]);
    let ids: Vec<&str> = ids.lines().collect();
    assert_eq!(ids.len(), 140);
    // 96 bytes of name
    let name = "𝒜".repeat(24);
    let out = d.daneel(&[&["group", "set", &name], &ids[..]].concat());
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_ne!(out.status.code(), Some(0), "{said}");
    let most: usize = said
        .split_once("too many tabs at once: 140; at most ")
        .and_then(|(_, rest)| rest.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no number in: {said}"));
    assert!((40..140).contains(&most), "{said}");
    assert!(!d.tabs().contains(':'), "something changed: {}", d.tabs());
    d.done(&[&["group", "set", &name], &ids[..most]].concat());
    assert_eq!(d.tabs().matches(':').count(), most);
}

/// What the bar's menus do has its verbs: several windows in one `set` or `clear`, a group renamed by its name, two tabs swapped.
#[test]
fn the_menus_verbs_work_from_the_command_line() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grpverbs");
    let (b, c, d_, e) = (d.id("b"), d.id("c"), d.id("d"), d.id("e"));
    d.done(&["group", "set", "api", &b, &e]);
    assert_eq!(d.tabs(), "a* b:api e:api c d");
    d.done(&["group", "rename", "api", "web"]);
    assert_eq!(d.tabs(), "a* b:web e:web c d");
    d.done(&["group", "swap", &b, &e]);
    assert_eq!(d.tabs(), "a* e:web b:web c d");
    d.done(&["group", "swap", &c, &d_]);
    assert_eq!(d.tabs(), "a* e:web b:web d c");
    // two groups' tabs cannot trade places
    let out = d.daneel(&["group", "swap", &b, &c]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(d.tabs(), "a* e:web b:web d c");
    let out = d.daneel(&["group", "rename", "api", "ui"]);
    assert_ne!(out.status.code(), Some(0));
    d.done(&["group", "clear", &b, &e]);
    assert_eq!(d.tabs(), "a* e b d c");
}

/// The tab menu's Rename on 24 columns and more is `daneel rename @N` in a popup: a name that begins with a minus and reads as a command line
/// is that name there, not rename-window's flags.
#[test]
fn the_rename_editor_takes_a_name_that_is_a_command_line() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("grprename");
    let b = d.id("b");
    let server = d.s.ok(&["display-message", "-p", "#{pid}"]);
    let line = format!(
        "{} rename {b}; echo rc $?; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel")
    );
    let editor = d.s.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-n",
        "editor",
        &line,
    ]);
    let name = "-t x; kill-server #{pid}";
    d.s.press_when(&editor, "rename", &["C-u"]);
    d.s.press_when(&editor, "rename", &["-l", "--", name]);
    d.s.press_when(&editor, name, &["Enter"]);
    d.s.wait(&["capture-pane", "-p", "-t", &editor], |t| {
        t.contains("rc ")
    });
    assert_eq!(d.tabs(), format!("a* {name} c d e editor"));
    assert_eq!(d.s.ok(&["display-message", "-p", "#{pid}"]), server);
}
