//! `daneel group send` and `select send` with --dry-run against a lab tmux with stand-in panes that record every byte they are given: the
//! plan names who would get the text, and nothing reaches any pane.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_json::Value;
use daneel_lab::{Server, lab_env, tmux_present};
use std::cell::RefCell;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const CONVERSATION: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
const ANOTHER: &str = "1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

struct Desk {
    s: Server,
    /// Every stand-in pane's input.
    got: RefCell<Vec<PathBuf>>,
}

impl Desk {
    fn new(name: &str) -> Self {
        let s = Server::start(name);
        let dir = s.root().join("home/.config/daneel");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let config = format!(
            "[self]\nname = \"host-a\"\n\n[tmux]\nsocket = \"{}\"\n\n[hosts.host-b]\nssh = \"host-b.example.org\"\n",
            s.sock()
        );
        std::fs::write(dir.join("config.toml"), config).expect("write");
        let bin = s.root().join("bin");
        std::fs::create_dir_all(&bin).expect("mkdir");
        let bash = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|d| d.join("bash"))
            .find(|p| p.exists())
            .expect("bash");
        for n in ["claude", "opencode", "bash"] {
            std::os::unix::fs::symlink(&bash, bin.join(n)).expect("symlink");
        }
        std::fs::write(
            s.root().join("agent.sh"),
            "stty raw -echo\nprintf '\\033[?2004hready'\ncat -v >>\"$1\"\nexit\n",
        )
        .expect("script");
        s.ok(&["set-option", "-g", "automatic-rename", "off"]);
        s.ok(&["set-option", "-g", "allow-rename", "off"]);
        s.ok(&["set-option", "-g", "default-command", "exec sleep 1000"]);
        Desk {
            s,
            got: RefCell::new(Vec::new()),
        }
    }

    /// The command of a pane that runs `program` and records what it is given.
    fn stand_in(&self, program: &str) -> String {
        let mut all = self.got.borrow_mut();
        let got = self.s.root().join(format!("got-{}", all.len()));
        let cmd = format!(
            "exec {} --norc {} {}",
            self.s.root().join("bin").join(program).display(),
            self.s.root().join("agent.sh").display(),
            got.display()
        );
        all.push(got);
        cmd
    }

    fn ready(&self, pane: &str, program: &str) {
        let want = format!("{program} 1");
        let format = "#{pane_current_command} #{bracket_paste_flag}";
        self.s
            .wait(&["display-message", "-p", "-t", pane, format], |o| {
                o.trim() == want
            });
    }

    /// A tab of that name, in `group` if it has one, its one pane running `program`; its window and pane ids.
    fn tab(&self, name: &str, group: &str, program: &str) -> (String, String) {
        let cmd = self.stand_in(program);
        let f = "#{window_id} #{pane_id}";
        let ids = self
            .s
            .ok(&["new-window", "-d", "-P", "-F", f, "-n", name, &cmd]);
        let (w, p) = ids.split_once(' ').expect("two ids");
        self.ready(p, program);
        if !group.is_empty() {
            self.option("-w", w, "@daneel_group", group);
        }
        (w.to_owned(), p.to_owned())
    }

    fn split(&self, window: &str, program: &str) -> String {
        let cmd = self.stand_in(program);
        let p = self.s.ok(&[
            "split-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            window,
            &cmd,
        ]);
        self.ready(&p, program);
        p
    }

    fn option(&self, scope: &str, target: &str, name: &str, value: &str) {
        self.s.ok(&["set-option", scope, "-t", target, name, value]);
    }

    /// An agent's hooks: its state and its conversation.
    fn agent(&self, pane: &str, state: &str, conversation: &str) {
        self.option("-p", pane, "@claude", state);
        self.option("-p", pane, "@claude_session", conversation);
    }

    /// A tab that is a view of host-b's pane `pane`, as own::join makes one.
    fn view(&self, name: &str, group: &str, pane: u32) -> String {
        let cmd = format!("exec sleep 1000 # view host-b 1-1 {pane}");
        let w = self.s.ok(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-n",
            name,
            &cmd,
        ]);
        self.option("-w", &w, "@daneel_group", group);
        self.option("-w", &w, "@daneel_host", "host-b");
        self.option("-w", &w, "@daneel_target", &format!("host-b/1-1/{pane}"));
        self.option("-w", &w, "@daneel_gline", "1");
        w
    }

    fn server_pid(&self) -> String {
        self.s.ok(&["display-message", "-p", "#{pid}"])
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        lab_env(&mut c, self.s.root())
            .env("TMUX_TMPDIR", self.s.root())
            .env("TMUX", format!("{},{},0", self.s.sock(), self.server_pid()))
            .current_dir(self.s.root())
            .args(args);
        c
    }

    fn run(&self, mut c: Command, text: &[u8]) -> Output {
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = c.spawn().expect("spawn daneel");
        // a command that is refused before it reads closes the pipe: what it says is asserted, not this write
        let _ = child.stdin.take().expect("stdin").write_all(text);
        child.wait_with_output().expect("daneel")
    }

    fn send(&self, args: &[&str], text: &str) -> Output {
        self.run(self.command(args), text.as_bytes())
    }

    #[track_caller]
    fn plan(&self, args: &[&str], text: &str) -> Value {
        let out = self.send(args, text);
        daneel_lab::assert_ok(&out);
        let v = daneel_json::parse(&String::from_utf8(out.stdout).expect("UTF-8")).expect("JSON");
        v.get("data").expect("data").clone()
    }

    fn group(&self, text: &str) -> Value {
        self.plan(&["--json", "group", "send", "web", "--dry-run"], text)
    }

    /// Exit 2 and these words on stderr.
    #[track_caller]
    fn refused(&self, args: &[&str], text: &[u8], words: &str) {
        let out = self.run(self.command(args), text);
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {said}");
        assert!(said.contains(words), "{args:?}: {said}");
    }

    fn all_that_arrived(&self) -> Vec<String> {
        let all = self.got.borrow();
        all.iter()
            .map(|f| std::fs::read_to_string(f).unwrap_or_default())
            .collect()
    }
}

fn text<'v>(v: &'v Value, k: &str) -> &'v str {
    v.get(k).and_then(Value::as_str).unwrap_or("-")
}

fn list<'v>(v: &'v Value, k: &str) -> &'v [Value] {
    v.get(k).and_then(Value::as_array).expect("a list")
}

/// `tab pane would why` of each session, the pane as tmux writes it.
fn sessions(plan: &Value) -> Vec<String> {
    let one = |s: &Value| {
        format!(
            "{} %{} {} {}",
            text(s, "tab"),
            s.get("pane").and_then(Value::as_i64).expect("pane"),
            text(s, "would"),
            text(s, "why")
        )
    };
    list(plan, "sessions").iter().map(one).collect()
}

fn skipped(plan: &Value) -> Vec<String> {
    let one = |s: &Value| format!("{} {}", text(s, "tab"), text(s, "why"));
    list(plan, "skipped").iter().map(one).collect()
}

fn id(plan: &Value) -> String {
    let id = text(plan, "plan").to_owned();
    assert!(
        id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "{id}"
    );
    id
}

#[test]
fn a_dry_run_says_who_would_get_it_and_not_one_byte_arrives() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("send-dry");
    let (api, a) = d.tab("api", "web", "claude");
    d.agent(&a, "idle", CONVERSATION);
    d.split(&api, "bash");
    let (db, b) = d.tab("db", "web", "claude");
    d.agent(&b, "working", ANOTHER);
    d.tab("sh", "web", "bash");
    let (_, o) = d.tab("oc", "web", "opencode");
    d.option("-p", &o, "@claude", "idle");
    let (other, x) = d.tab("other", "ops", "claude");
    d.agent(&x, "idle", CONVERSATION);
    let (_, m) = d.tab("me", "web", "claude");
    d.agent(&m, "done", CONVERSATION);
    // two tabs that show one pane of host-b's
    let far = d.view("far", "web", 3);
    d.view("far2", "web", 3);

    let mut c = d.command(&["--json", "group", "send", "web", "--dry-run"]);
    c.env("TMUX_PANE", &m);
    let out = d.run(c, b"hello\nthere");
    daneel_lab::assert_ok(&out);
    let v = daneel_json::parse(&String::from_utf8(out.stdout).expect("UTF-8")).expect("JSON");
    let plan = v.get("data").expect("data");
    assert_eq!(
        sessions(plan),
        [
            format!("api {a} send -"),
            format!("db {b} refused working"),
            format!("oc {o} refused agent_not_supported"),
            format!("me {m} refused self"),
            "far %3 not_read not_read".to_owned(),
        ]
    );
    assert_eq!(skipped(plan), ["sh not_agent"]);
    assert_eq!(plan.get("dry_run"), Some(&Value::Bool(true)));
    let first = &list(plan, "sessions")[0];
    let server = d.s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    assert_eq!(
        (
            text(first, "host"),
            text(first, "machine"),
            text(first, "server"),
            text(first, "conversation"),
            text(first, "was"),
        ),
        ("host-a", "host-a", server.as_str(), CONVERSATION, "idle")
    );
    let last = &list(plan, "sessions")[4];
    assert_eq!(
        (
            text(last, "host"),
            text(last, "server"),
            last.get("conversation"),
            last.get("was"),
        ),
        ("host-b", "1-1", Some(&Value::Null), Some(&Value::Null))
    );

    // the chosen tabs, of two groups; the ones not chosen are never there
    let n = |w: &str| w.trim_start_matches('@').to_owned();
    let chosen = format!("c1@{} c1@{} c1@{} ", n(&other), n(&db), n(&far));
    d.s.ok(&["set-environment", "-g", "DANEEL_SEL", &chosen]);
    let plan = d.plan(
        &["--json", "select", "send", "c1", "lab", "--dry-run"],
        "hello",
    );
    let mut got = sessions(&plan);
    got.sort();
    assert_eq!(
        got,
        [
            format!("db {b} refused working"),
            "far %3 not_read not_read".to_owned(),
            format!("other {x} send -"),
        ]
    );
    assert_eq!(skipped(&plan), Vec::<String>::new());

    // for people
    let out = d.send(&["group", "send", "web", "--dry-run"], "hello");
    daneel_lab::assert_ok(&out);
    let said = String::from_utf8(out.stdout).expect("UTF-8");
    for want in [
        "dry run: nothing was sent",
        "would get it (2):",
        "it is working: refused for now",
        "not read (1):",
        "not read: that machine's state is not known here",
        "tabs skipped (1):",
    ] {
        assert!(said.contains(want), "{want}: {said}");
    }

    d.refused(
        &["group", "send", "web"],
        b"hello",
        "sending is not built yet",
    );
    // nothing came of any of it: no buffer, and no pane was given a byte
    assert_eq!(d.s.ok(&["list-buffers", "-F", "#{buffer_name}"]), "");
    std::thread::sleep(std::time::Duration::from_millis(300)); // sleep: what must not come would come within it; nothing to wait for
    let arrived = d.all_that_arrived();
    assert_eq!(arrived, vec![String::new(); arrived.len()]);
    // and the panes do record what reaches them
    d.s.press_when(&a, "ready", &["-l", "z"]);
    d.s.wait(&["display-message", "-p", "x"], |_| {
        d.all_that_arrived()[0] == "z"
    });
}

#[test]
fn the_plan_id_is_the_text_and_the_sessions_not_their_states() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("send-id");
    let (api, a) = d.tab("api", "web", "claude");
    d.agent(&a, "idle", CONVERSATION);
    let first = id(&d.group("hello"));
    assert_eq!(id(&d.group("hello")), first);
    assert_ne!(id(&d.group("hello ")), first, "another text");
    // each state's word, and none of them another plan
    for (state, would) in [
        ("working", "refused working"),
        ("busy", "refused working"),
        ("ask", "refused asking"),
        ("blocked", "refused asking"),
        ("blocked:permission", "refused asking"),
        ("error", "refused error"),
        ("wait", "send -"),
        ("done", "send -"),
        // a value with a tab or a newline is no state, and shifts no field
        ("idle\tx", "refused no_state"),
        ("idle\n", "refused no_state"),
    ] {
        d.option("-p", &a, "@claude", state);
        let plan = d.group("hello");
        assert_eq!(sessions(&plan), [format!("api {a} {would}")], "{state:?}");
        assert_eq!(id(&plan), first, "{state:?}");
    }
    d.option("-p", &a, "@claude", "idle");
    d.option("-p", &a, "@claude_session", "not-an-id");
    assert_eq!(
        sessions(&d.group("hello")),
        [format!("api {a} refused no_conversation")]
    );
    d.option("-p", &a, "@claude_session", CONVERSATION);
    d.s.ok(&["rename-window", "-t", &api, "renamed"]);
    assert_eq!(id(&d.group("hello")), first, "a tab's name");
    d.option("-p", &a, "@claude_session", ANOTHER);
    let changed = id(&d.group("hello"));
    assert_ne!(changed, first, "another conversation");
    d.option("-p", &a, "@claude_session", CONVERSATION);
    assert_eq!(id(&d.group("hello")), first);
    let b = d.split(&api, "claude");
    d.agent(&b, "idle", ANOTHER);
    assert_ne!(id(&d.group("hello")), first, "a session more");
}

#[test]
fn what_is_refused_whole() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("send-refused");
    let (api, a) = d.tab("api", "web", "claude");
    d.agent(&a, "idle", CONVERSATION);
    let dry = ["group", "send", "web", "--dry-run"];
    for command in [
        "!ls", "/model", "  \n!ls", "\t/exit", "exit", "quit\n", " :q ", ":q!", ":wq", ":wq!",
        "Exit", "EXIT", "Quit", ":Q",
    ] {
        d.refused(&dry, command.as_bytes(), "a command is not a message");
    }
    // the words only as the whole text, and the signs only first
    for message in ["exit the loop", "a/b", "wait! and see", ":qa"] {
        d.group(message);
    }
    d.refused(&dry, b"", "there is no text on stdin");
    d.refused(&dry, &vec![b'x'; 16 * 1024 + 1], "longer than 16 KiB");
    d.group(&"x".repeat(16 * 1024));
    d.refused(&dry, b"a\x1b[201~b", "control character");
    d.refused(&dry, b"a\0b", "control character");
    d.refused(&dry, b"a\rb", "control character");
    d.refused(&dry, b"  \n\t \n", "there is no text on stdin");
    d.refused(&dry, "a\u{202e}b".as_bytes(), "control character");
    d.refused(&dry, b"a\xffb", "not UTF-8");
    for more in ["--asked", "--plan"] {
        d.refused(
            &["group", "send", "web", "--dry-run", more],
            b"x",
            "unknown option",
        );
    }
    d.refused(
        &["select", "send", "c1", "lab"],
        b"x",
        "sending is not built yet",
    );
    d.refused(
        &["group", "send", "nobody", "--dry-run"],
        b"x",
        "no tab is in the group nobody",
    );
    let chosen = ["select", "send", "c1", "lab", "--dry-run"];
    d.refused(&chosen, b"x", "has chosen no tab");
    // window numbers are each server's own: the chosen ones of another tmux would name other tabs here
    let other = Server::start("send-other");
    let n = api.trim_start_matches('@');
    other.ok(&["set-environment", "-g", "DANEEL_SEL", &format!("c1@{n} ")]);
    let mut c = d.command(&chosen);
    let pid = other.ok(&["display-message", "-p", "#{pid}"]);
    c.env("TMUX", format!("{},{pid},0", other.sock()));
    let out = d.run(c, b"x");
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{said}");
    assert!(
        said.contains("not the one the configuration names"),
        "{said}"
    );

    // 64 sessions are taken, one more is not
    let marked = || {
        let w =
            d.s.ok(&["new-window", "-d", "-P", "-F", "#{window_id}", "-n", "many"]);
        d.option("-w", &w, "@daneel_group", "web");
        d.option("-p", &w, "@claude", "idle");
        w
    };
    for _ in 1..64 {
        marked();
    }
    assert_eq!(list(&d.group("x"), "sessions").len(), 64);
    marked();
    d.refused(&dry, b"x", "65 sessions, more than 64");
}

#[test]
fn what_else_the_plan_says_of_a_tab() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("send-else");
    let (_, a) = d.tab("api", "web", "claude");
    d.agent(&a, "idle", CONVERSATION);
    // the number of this pane on another tmux is another pane: it is not the own one
    let own = |pid: &str| {
        let mut c = d.command(&["--json", "group", "send", "web", "--dry-run"]);
        c.env("TMUX_PANE", &a)
            .env("TMUX", format!("{},{pid},0", d.s.sock()));
        let out = d.run(c, b"hello");
        daneel_lab::assert_ok(&out);
        let v = daneel_json::parse(&String::from_utf8(out.stdout).expect("UTF-8")).expect("JSON");
        sessions(v.get("data").expect("data"))
    };
    assert_eq!(own(&d.server_pid()), [format!("api {a} refused self")]);
    assert_eq!(own("1"), [format!("api {a} send -")]);

    let folded = |text: &str| d.group(text).get("folded") == Some(&Value::Bool(true));
    assert!(!folded("one\ntwo\nthree"));
    assert!(folded("one\ntwo\nthree\nfour"));
    assert!(folded(&"x".repeat(791)));
    assert!(!folded(&"x".repeat(790)));

    // a dead pane keeps its name, its state and its conversation: no agent is there
    d.s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    let cmd = format!(
        "exec {} --norc -c 'exit 0'",
        d.s.root().join("bin/claude").display()
    );
    let ids = d.s.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{window_id} #{pane_id}",
        "-n",
        "gone",
        &cmd,
    ]);
    let (w, dead) = ids.split_once(' ').expect("two ids");
    d.s.wait(
        &["display-message", "-p", "-t", dead, "#{pane_dead}"],
        |o| o.trim() == "1",
    );
    d.option("-w", w, "@daneel_group", "web");
    d.agent(dead, "idle", ANOTHER);

    // a view that names no pane of another machine: said as that, also beside an agent of here
    let lone = d.view("lone", "web", 3);
    d.option("-w", &lone, "@daneel_target", "host-a/1-1/3");
    let mixed = d.view("mixed", "web", 4);
    d.option("-w", &mixed, "@daneel_target", "nowhere");
    let b = d.split(&mixed, "claude");
    d.agent(&b, "idle", ANOTHER);

    let plan = d.group("hello");
    assert_eq!(
        sessions(&plan),
        [
            format!("api {a} send -"),
            format!("gone {dead} refused not_agent"),
            format!("mixed {b} send -"),
        ]
    );
    assert_eq!(skipped(&plan), ["lone bad_view", "mixed bad_view"]);
}

/// The text goes to the program that makes the id through a pipe: never a file, not even one with no name. Linux only: what an input is, is
/// read in /proc, and macOS's /dev/fd/0 does not say it (there the code is the same, and has no memory_file to fall back on).
#[cfg(target_os = "linux")]
#[test]
fn the_text_reaches_the_hash_by_a_pipe() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("send-pipe");
    let (_, a) = d.tab("api", "web", "claude");
    d.agent(&a, "idle", CONVERSATION);
    let path = std::env::var_os("PATH").expect("PATH");
    let real = std::env::split_paths(&path)
        .map(|p| p.join("sha256sum"))
        .find(|p| p.exists())
        .expect("sha256sum");
    let dir = d.s.root().join("hashbin");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let seen = d.s.root().join("stdin-of-the-hash");
    let script = format!(
        "#!/bin/sh\nreadlink /proc/self/fd/0 >'{}'\nexec '{}'\n",
        seen.display(),
        real.display()
    );
    daneel_lab::write_program(&dir.join("sha256sum"), &script);
    let mut c = d.command(&["group", "send", "web", "--dry-run"]);
    let all = std::iter::once(dir).chain(std::env::split_paths(&path));
    c.env("PATH", std::env::join_paths(all).expect("PATH"));
    daneel_lab::assert_ok(&d.run(c, b"hello"));
    let seen = std::fs::read_to_string(seen).expect("the hash ran");
    assert!(seen.starts_with("pipe:"), "{seen}");
}

#[test]
fn a_hostile_name_comes_out_cleaned() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("send-hostile");
    let (api, a) = d.tab("api", "web", "claude");
    d.agent(&a, "idle", CONVERSATION);
    d.s.ok(&["rename-window", "-t", &api, "a\u{202e}b\u{200b}c"]);
    // a view's tab shows the other machine's name, from the title its pane gives
    let far = d.view("far", "web", 3);
    d.s.ok(&["select-pane", "-t", &far, "-T", "idle|x\u{202e}y"]);
    let plan = d.group("hello");
    let names: Vec<&str> = list(&plan, "sessions")
        .iter()
        .map(|s| text(s, "tab"))
        .collect();
    assert_eq!(names, ["a\u{fffd}b\u{fffd}c", "x\u{fffd}y"]);
    let out = d.send(&["group", "send", "web", "--dry-run"], "hello");
    let said = String::from_utf8(out.stdout).expect("UTF-8");
    assert!(
        !said.contains('\u{202e}') && !said.contains('\u{200b}'),
        "{said:?}"
    );
}
