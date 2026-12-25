//! `daneel window`, with a fake kitty that writes down what it was given; and `daneel terminal check`, driven: a tmux client in a pane of
//! another lab tmux, a Shift+click typed into that pane.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_json::{Value, parse};
use daneel_lab::{LabRoot, Server, lab_env, tmux_present, until, write_program};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

const WRITES: &str = "#!/bin/sh\nd=${0%/*}\nprintf '%s\\n' \"$@\" >\"$d/argv\"\nenv >\"$d/env\"\necho $$ >\"$d/pid.new\"\nmv \"$d/pid.new\" \"$d/pid\"\nsleep 1\necho 'said later' >&2\nexec sleep 60\n";

const MAPS: [&str; 3] = [
    "mouse_map shift+left press grabbed no_op",
    "mouse_map shift+left click grabbed no_op",
    "mouse_map super+left press grabbed mouse_selection normal",
];

/// A lab root with a configuration and a `kitty` of its own first on PATH; the fake that still runs is ended on drop.
struct Fake {
    root: LabRoot,
}

impl Fake {
    fn new(name: &str, config: &str, kitty: &str) -> Self {
        let root = LabRoot::new(name);
        let conf = root.path().join("home/.config/daneel");
        std::fs::create_dir_all(&conf).expect("mkdir");
        std::fs::write(conf.join("config.json"), config).expect("write");
        std::fs::create_dir_all(root.path().join("bin")).expect("mkdir");
        write_program(&root.path().join("bin/kitty"), kitty);
        Fake { root }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.path().join("bin").join(name)
    }

    fn daneel(&self, args: &[&str]) -> Output {
        self.daneel_in(args, false).1
    }

    /// As from a pane of the server whose socket is `sock` ($TMUX, `SOCKET,PID,SESSION`).
    fn daneel_inside(&self, sock: &str, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        let path = std::env::var("PATH").expect("PATH");
        lab_env(&mut c, self.root.path())
            .env("PATH", format!("{}:{path}", self.file("").display()))
            .env("TMUX", format!("{sock},1,0"))
            .env("TMUX_PANE", "%0")
            .args(args);
        c.output().expect("spawn daneel")
    }

    /// With `group`, daneel leads a process group of its own (as a shell's job does), whose id comes back.
    fn daneel_in(&self, args: &[&str], group: bool) -> (u32, Output) {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        if group {
            c.process_group(0);
        }
        let path = std::env::var("PATH").expect("PATH");
        lab_env(&mut c, self.root.path())
            .env("PATH", format!("{}:{path}", self.file("").display()))
            // as from a menu (inside a tmux: `daneel_inside`)
            .env("TMUX_PANE", "%0")
            .env("DANEEL_CLIENT", "/dev/null")
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let child = c.spawn().expect("spawn daneel");
        let id = child.id();
        (id, child.wait_with_output().expect("wait daneel"))
    }

    /// The fake's process, once it has written everything.
    fn pid(&self) -> String {
        until(
            "the fake kitty's pid",
            Duration::from_secs(5),
            Duration::from_millis(5),
            || std::fs::read_to_string(self.file("pid")).map_err(|e| e.to_string()),
        );
        let pid = std::fs::read_to_string(self.file("pid")).expect("pid");
        pid.trim().to_owned()
    }

    fn argv(&self) -> Vec<String> {
        self.pid();
        let text = std::fs::read_to_string(self.file("argv")).expect("argv");
        text.lines().map(str::to_owned).collect()
    }
}

fn kill(args: &[&str]) -> bool {
    Command::new("kill")
        .args(args)
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

impl Drop for Fake {
    fn drop(&mut self) {
        if let Ok(pid) = std::fs::read_to_string(self.file("pid")) {
            kill(&[pid.trim()]);
        }
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn data(o: &Output) -> Value {
    let v = parse(out(o).trim_end()).unwrap_or_else(|e| panic!("{e}: {o:?}"));
    v.get("data").expect("data").clone()
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn expected(tmux: &[&str]) -> Vec<String> {
    let mut a = Vec::new();
    for m in MAPS {
        a.extend(["-o", m]);
    }
    a.extend(["--class", "daneel", "--title", "Daneel", "--", "tmux"]);
    a.extend(tmux);
    a.into_iter().map(str::to_owned).collect()
}

#[test]
fn window_starts_kitty_which_outlives_it() {
    let f = Fake::new("window", "{}", WRITES);
    let (group, o) = f.daneel_in(&["--json", "window"], true);
    daneel_lab::assert_ok(&o);
    let d = data(&o);
    assert_eq!(d.get("opened").and_then(Value::as_bool), Some(true), "{d}");
    assert_eq!(text(&d, "terminal"), Some("kitty"), "{d}");
    assert_eq!(text(&d, "session"), Some("main"), "{d}");
    assert_eq!(f.argv(), expected(&["new-session", "-A", "-s", "main"]));
    let env = std::fs::read_to_string(f.file("env")).expect("env");
    for gone in ["TMUX=", "TMUX_PANE=", "DANEEL_CLIENT="] {
        assert!(!env.lines().any(|l| l.starts_with(gone)), "{gone} in {env}");
    }
    assert!(env.lines().any(|l| l.starts_with("HOME=")), "{env}");
    assert!(kill(&["-0", &f.pid()]), "the terminal ended with daneel");
    // what the terminal that ran it sends its job (Ctrl+C, its close) goes to daneel's group, which the window has left
    let group = format!("-{group}");
    kill(&["-INT", "--", &group]);
    kill(&["-HUP", "--", &group]);
    std::thread::sleep(Duration::from_millis(200)); // sleep: a signal's end of the terminal needs a moment to be seen; no event to wait for
    assert!(
        kill(&["-0", &f.pid()]),
        "a signal to the caller's group ended the terminal"
    );
    // what it says on stderr after daneel has gone lands in the state folder's window.log, and it goes on running
    let log = f.root.path().join("home/.local/state/daneel/window.log");
    daneel_lab::until(
        "the later line in window.log",
        Duration::from_secs(5),
        Duration::from_millis(50),
        || {
            let t = std::fs::read_to_string(&log).unwrap_or_default();
            if t.contains("said later") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    std::thread::sleep(Duration::from_millis(200)); // sleep: a terminal that its write to stderr ends needs a moment to be gone; no event to wait for
    assert!(
        kill(&["-0", &f.pid()]),
        "the terminal ended when it wrote to stderr"
    );
}

#[test]
fn window_names_the_socket_and_session_of_the_configuration() {
    let f = Fake::new(
        "windows",
        r#"{"tmux":{"socket":"/tmp/dt-none/s"},"window":{"session":"work-1"}}"#,
        WRITES,
    );
    let o = f.daneel(&["window"]);
    daneel_lab::assert_ok(&o);
    assert_eq!(out(&o), "");
    let tmux = ["-S", "/tmp/dt-none/s", "new-session", "-A", "-s", "work-1"];
    assert_eq!(f.argv(), expected(&tmux));
}

#[test]
fn a_terminal_that_does_not_open_is_an_error() {
    let dies = "#!/bin/sh\necho 'no display to open' >&2\necho 'and more' >&2\nexit 1\n";
    let f = Fake::new("windowd", "{}", dies);
    daneel_lab::assert_fails_with(&f.daneel(&["window"]), "no display to open");

    let f = Fake::new(
        "windowm",
        r#"{"window":{"terminal":"/nonexistent/kitty"}}"#,
        WRITES,
    );
    daneel_lab::assert_fails_with(&f.daneel(&["window"]), "window.terminal");
    assert!(!f.file("argv").exists());
}

/// kitty's own selection is Super+drag: a map of the Ctrl+Shift+left press takes the press of kitty's Ctrl+Shift+click, which opens a link.
#[test]
fn the_window_selects_with_super_and_leaves_ctrl_shift_click_to_links() {
    let selection = "mouse_map super+left press grabbed mouse_selection normal";
    let ctrl_shift = |m: &str| m.starts_with("mouse_map ctrl+shift+left press");
    let f = Fake::new("winsel", "{}", WRITES);
    daneel_lab::assert_ok(&f.daneel(&["window"]));
    let argv = f.argv();
    let maps: Vec<&str> = argv
        .windows(2)
        .filter(|w| w[0] == "-o")
        .map(|w| w[1].as_str())
        .collect();
    assert!(maps.contains(&selection), "{maps:?}");
    assert!(!maps.iter().any(|m| ctrl_shift(m)), "{maps:?}");
    // the lines it gives for a kitty.conf by hand are the same
    let h = Fake::new("winselh", r#"{"window":{"terminal":"none"}}"#, WRITES);
    let o = h.daneel(&["window"]);
    daneel_lab::assert_ok(&o);
    assert!(out(&o).lines().any(|l| l.trim() == selection), "{o:?}");
    assert!(!out(&o).lines().any(|l| ctrl_shift(l.trim())), "{o:?}");
}

#[test]
fn window_with_no_terminal_says_how_and_bad_values_are_refused() {
    let f = Fake::new("windown", r#"{"window":{"terminal":"none"}}"#, WRITES);
    let o = f.daneel(&["window"]);
    daneel_lab::assert_ok(&o);
    assert!(out(&o).contains("tmux new-session -A -s main"), "{o:?}");
    assert!(MAPS.iter().all(|m| out(&o).contains(m)), "{o:?}");
    let d = data(&f.daneel(&["--json", "window"]));
    assert_eq!(d.get("opened").and_then(Value::as_bool), Some(false), "{d}");
    assert!(text(&d, "hint").is_some_and(|h| h.contains(MAPS[0])), "{d}");
    assert!(!f.file("argv").exists());

    for (name, config, key) in [
        (
            "windowr",
            r#"{"window":{"terminal":"./kitty"}}"#,
            "window.terminal",
        ),
        (
            "windowb",
            r#"{"window":{"session":"a b"}}"#,
            "window.session",
        ),
        // an option where tmux wants the session's name
        (
            "windowx",
            r#"{"window":{"session":"-x"}}"#,
            "window.session",
        ),
    ] {
        let f = Fake::new(name, config, WRITES);
        daneel_lab::assert_fails_with(&f.daneel(&["window"]), key);
        assert!(!f.file("argv").exists());
    }
}

#[test]
fn what_is_no_window_opens_none() {
    let f = Fake::new("windowu", "{}", WRITES);
    for args in [
        &["open"][..],
        &["--read-only", "window"],
        &["--read-only", "open"],
        &["window", "x"],
        &["terminal"],
        &["--timeout", "3", "window"],
        &["--timeout", "0", "terminal", "check"],
    ] {
        let o = f.daneel(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {o:?}");
    }
    daneel_lab::assert_fails_with(&f.daneel(&["open"]), "wrong arguments");
    assert!(!f.file("argv").exists());
}

/// A tmux that somebody is in: a client of `inner` in the pane of `outer`.
struct Desk {
    inner: Server,
    outer: Server,
}

/// SGR: Shift+left (button 4) and plain left (0), pressed and let go, at column 50, row 15 of the client: inside the popup.
const SHIFT: &str = "\x1b[<4;50;15M\x1b[<4;50;15m";
const PLAIN: &str = "\x1b[<0;50;15M\x1b[<0;50;15m";

fn hex(s: &str) -> Vec<String> {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

impl Desk {
    fn new(name: &str) -> Self {
        let inner = Server::start(name);
        let outer = Server::start(&format!("{name}o"));
        let dir = inner.root().join("home/.config/daneel");
        std::fs::create_dir_all(&dir).expect("mkdir");
        // the machine alone, so that doctor runs with no ssh
        let config = format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},"tmux":{{"socket":"{}"}}}}"#,
            inner.sock()
        );
        std::fs::write(dir.join("config.json"), config).expect("write");
        outer.ok(&["resize-window", "-t", "lab:0", "-x", "100", "-y", "30"]);
        let line = format!("env -u TMUX tmux -u -S {} attach", inner.sock());
        outer.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
        inner.wait(&["list-clients", "-F", "x"], |c| c == "x");
        Desk { inner, outer }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.inner.root().join(name)
    }

    fn state(&self) -> PathBuf {
        self.file("home/.local/state/daneel/terminal-check")
    }

    /// `daneel terminal check --json` in the inner pane, its output into `out` once it has ended.
    fn check(&self, timeout: u32) {
        let out = self.file("out");
        let _ = std::fs::remove_file(&out);
        let line = format!(
            "{} terminal check --json --timeout {timeout} >{o}.new 2>&1; mv {o}.new {o}; exec sleep 1000",
            env!("CARGO_BIN_EXE_daneel"),
            o = out.display()
        );
        self.inner.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    }

    /// Bytes typed at the terminal once it shows `when`.
    #[track_caller]
    fn typed(&self, when: &str, bytes: &str) {
        let hex = hex(bytes);
        let mut keys = vec!["-H"];
        keys.extend(hex.iter().map(String::as_str));
        self.outer.press_when("lab:0", when, &keys);
    }

    #[track_caller]
    fn answer(&self) -> Value {
        let out = self.file("out");
        until(
            "the check's answer",
            Duration::from_secs(20),
            Duration::from_millis(10),
            || std::fs::read_to_string(&out).map_err(|e| e.to_string()),
        );
        let said = std::fs::read_to_string(out).expect("out");
        let v = parse(said.trim_end()).unwrap_or_else(|e| panic!("{e}: {said}"));
        v.get("data")
            .unwrap_or_else(|| panic!("no data: {said}"))
            .clone()
    }

    fn daneel(&self, root: &Path, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        lab_env(&mut c, root).args(args);
        c.output().expect("spawn daneel")
    }

    /// Doctor's line about the check.
    fn doctor(&self) -> String {
        let o = self.daneel(self.inner.root(), &["doctor"]);
        daneel_lab::assert_ok(&o);
        let all = out(&o);
        let line = all.lines().find(|l| l.starts_with("Shift+click:"));
        line.unwrap_or_else(|| panic!("no line: {all}")).to_owned()
    }

    fn kept(&self) -> String {
        std::fs::read_to_string(self.state()).expect("the state file")
    }
}

#[test]
fn a_shift_click_is_reached() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("tcheck");
    assert_eq!(
        d.doctor(),
        "Shift+click: not checked: run daneel terminal check"
    );
    d.check(15);
    d.typed("Shift+click here (Esc: cancel)", SHIFT);
    let a = d.answer();
    assert_eq!(text(&a, "result"), Some("reached"), "{a}");
    assert!(text(&a, "terminal").is_some_and(|t| !t.is_empty()), "{a}");
    assert!(d.kept().starts_with("result reached\n"), "{}", d.kept());
    assert!(
        d.doctor().starts_with("Shift+click: reached in "),
        "{}",
        d.doctor()
    );
    let line = format!(
        "{} settings general; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel")
    );
    d.inner.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    d.outer.wait(&["capture-pane", "-p", "-t", "lab:0"], |s| {
        s.contains("Shift+click: reached in ")
    });
}

#[test]
fn a_click_without_shift_waits_for_one_with_it() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("tplain");
    d.check(15);
    d.typed("Shift+click here", PLAIN);
    d.typed("that was a click without Shift", SHIFT);
    let a = d.answer();
    assert_eq!(text(&a, "result"), Some("reached"), "{a}");
}

#[test]
fn escape_cancels_and_no_click_is_not_reached() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("tesc");
    d.check(15);
    d.typed("Shift+click here", "\x1b");
    let a = d.answer();
    assert_eq!(text(&a, "result"), Some("cancelled"), "{a}");
    assert!(d.kept().starts_with("result cancelled\n"), "{}", d.kept());

    // whoever sees nothing happen says so: n, at once; Enter does nothing (else it would answer before the n)
    // 30 s: the popup's own timeout would answer not_reached too, after more than answer() waits
    d.check(30);
    d.typed("Nothing happens? Press n", "\r");
    d.typed("Nothing happens? Press n", "n");
    let a = d.answer();
    assert_eq!(text(&a, "result"), Some("not_reached"), "{a}");
    assert!(d.kept().starts_with("result not_reached\n"), "{}", d.kept());

    d.check(1);
    let a = d.answer();
    assert_eq!(text(&a, "result"), Some("not_reached"), "{a}");
    let hint = a.get("hint").and_then(Value::as_array);
    assert_eq!(hint.map(<[Value]>::len), Some(3), "{a}");
    assert!(
        d.doctor().ends_with(": run daneel terminal check"),
        "{}",
        d.doctor()
    );
}

#[test]
fn outside_a_client_there_is_nothing_to_check() {
    if !tmux_present() {
        return;
    }
    let d = Desk::new("tnone");
    let o = d.daneel(d.inner.root(), &["--json", "terminal", "check"]);
    daneel_lab::assert_ok(&o);
    let a = data(&o);
    assert_eq!(text(&a, "result"), Some("no_client"), "{a}");
    assert!(!d.state().exists());
}

#[test]
fn the_popup_program_writes_only_into_the_folder_of_a_check() {
    let root = LabRoot::new("inner");
    std::fs::create_dir_all(root.path()).expect("mkdir");
    let victim = root.path().join("victim");
    std::fs::write(&victim, "mine").expect("write");
    let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
    let o = lab_env(&mut c, root.path())
        .args(["terminal", "check", "--timeout", "1", "--inner"])
        .arg(&victim)
        .output()
        .expect("spawn daneel");
    daneel_lab::assert_fails_with(&o, "not the answer file of a check");
    assert_eq!(std::fs::read_to_string(&victim).expect("read"), "mine");
}

/// A kitty that runs the tmux it is given as kitty would in its terminal, here without one: detached.
const RUNS: &str = "#!/bin/sh\nd=${0%/*}\nenv >\"$d/env\"\nwhile [ \"$1\" != -- ]; do shift; done\nshift\nt=$1\nshift\nif [ \"$1\" = -S ]; then s=$2; shift 2; sub=$1; shift; set -- -S \"$s\" \"$sub\" -d \"$@\"; else sub=$1; shift; set -- \"$sub\" -d \"$@\"; fi\n\"$t\" \"$@\" 2>\"$d/tmux.err\"\necho $$ >\"$d/pid.new\"\nmv \"$d/pid.new\" \"$d/pid\"\nexec sleep 60\n";

#[test]
fn inside_a_tmux_the_window_opens_on_that_server() {
    if !tmux_present() {
        return;
    }
    let other = Server::start("winside");
    let f = Fake::new("winin", "{}", RUNS);
    // whatever the fake starts at tmux's default place (the rule broken) ends with the test, red or green
    let _ends = DefaultServers(f.root.path().join("run"));
    let o = f.daneel_inside(other.sock(), &["--json", "window"]);
    daneel_lab::assert_ok(&o);
    // main is on the server it was typed in, and tmux's default place (the lab's) has none
    until(
        "main on the other server",
        Duration::from_secs(5),
        Duration::from_millis(50),
        || {
            let s = other.ok(&["list-sessions", "-F", "#{session_name}"]);
            if s.lines().any(|l| l == "main") {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
    let run = f.root.path().join("run");
    let at_default: Vec<PathBuf> = std::fs::read_dir(&run)
        .map(|d| {
            d.flatten()
                .map(|e| e.path().join("default"))
                .filter(|p| p.exists())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        at_default.is_empty(),
        "a server at tmux's default place: {at_default:?}"
    );
    let env = std::fs::read_to_string(f.file("env")).expect("env");
    assert!(!env.lines().any(|l| l.starts_with("TMUX=")), "{env}");
    // by hand, the same server
    let f = Fake::new("winih", r#"{"window":{"terminal":"none"}}"#, WRITES);
    let o = f.daneel_inside(other.sock(), &["window"]);
    daneel_lab::assert_ok(&o);
    assert!(
        out(&o).contains(&format!("tmux -S {} new-session -A -s main", other.sock())),
        "{o:?}"
    );
    // a $TMUX that names no server of ours is an error, not the default server
    let f = Fake::new("winno", "{}", WRITES);
    daneel_lab::assert_fails_with(
        &f.daneel_inside("/nowhere/s", &["window"]),
        "$TMUX names /nowhere/s",
    );
    assert!(!f.file("argv").exists());
}

/// Ends a server at tmux's default place under this folder (`tmux-UID/default`) when dropped.
struct DefaultServers(PathBuf);

impl Drop for DefaultServers {
    fn drop(&mut self) {
        for d in std::fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let s = d.path().join("default");
            if s.exists() {
                let _ = Command::new("tmux")
                    .arg("-S")
                    .arg(&s)
                    .arg("kill-server")
                    .env_remove("TMUX")
                    .output();
            }
        }
    }
}

#[test]
fn doctor_without_hosts_still_says_the_shift_click_line() {
    let f = Fake::new("docnone", "{}", WRITES);
    let state = f.root.path().join("home/.local/state/daneel");
    std::fs::create_dir_all(&state).expect("mkdir");
    std::fs::write(
        state.join("terminal-check"),
        "result reached\ntermname xterm-kitty\ntermtype kitty(0.51.1)\nat 1798155000\n",
    )
    .expect("write");
    let o = f.daneel(&["doctor"]);
    assert!(!o.status.success(), "no host is still a failure: {o:?}");
    assert!(out(&o).contains("no enabled hosts"), "{o:?}");
    assert!(
        out(&o).contains("Shift+click: reached in kitty 0.51.1"),
        "{o:?}"
    );
    let o = f.daneel(&["--json", "doctor"]);
    let said = String::from_utf8_lossy(&o.stdout);
    let v = parse(said.trim_end()).unwrap_or_else(|e| panic!("{e}: {said}"));
    let shift = v.get("data").and_then(|d| d.get("shift_click"));
    assert_eq!(
        shift.and_then(|s| s.get("result")).and_then(Value::as_str),
        Some("reached"),
        "{said}"
    );
}
