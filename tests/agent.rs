//! The agent script against a real tmux server, read back through the Rust parser.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{Server, tmux_present, until};
use daneel_proto::{Reply, WireError, parse};
use std::process::{Command, Output};

const AGENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../agent/daneel-agent");

const NONCE: &str = "0a1b2c3d";

fn read(b: &[u8]) -> Result<Reply, WireError> {
    parse(b, NONCE)
}

/// Every shell here that may be a host's /bin/sh.
fn shells() -> Vec<&'static str> {
    ["sh", "dash"]
        .into_iter()
        .filter(|s| {
            Command::new(s)
                .args(["-c", ":"])
                .status()
                .is_ok_and(|s| s.success())
        })
        .collect()
}

/// A home that holds the lab's folders: the first folder of its socket's path (/ is no home: the agent refuses it).
fn home_of(sock: &str) -> std::path::PathBuf {
    std::path::Path::new(sock).components().take(2).collect()
}

fn run(shell: &str, sock: &str, verb: &[&str], locale: &str) -> Output {
    Command::new(shell)
        .arg(AGENT)
        .args(verb)
        .args(verb.first().map(|_| NONCE))
        .env_clear()
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .env("LC_ALL", locale)
        .env("DANEEL_TMUX_SOCKET", sock)
        // the lab's folders are in it (new's home rule has cases of its own in new_is_only_in_home_or_a_root)
        .env("HOME", home_of(sock))
        .output()
        .expect("spawn agent")
}

/// A server whose panes run something inert: a shell's prompt rewrites the pane title whenever it gets to run.
fn start(name: &str) -> Server {
    let s = Server::start(name);
    s.ok(&["set-option", "-g", "default-command", "exec sleep 1000"]);
    s.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 1000"]);
    // a tab's name follows its program at tmux's leisure: two snapshots of one moment differed by it (red once, under load)
    s.ok(&["set-option", "-gw", "automatic-rename", "off"]);
    s
}

/// Waits for every pane to run its command: until the exec, pane_current_command names the tmux fork and then the shell.
#[track_caller]
fn settle(s: &Server) {
    s.wait(
        &["list-panes", "-a", "-F", "#{pane_current_command}"],
        |o| o.lines().all(|c| c == "sleep"),
    );
}

#[track_caller]
fn snapshot(sock: &str) -> Reply {
    let mut replies = Vec::new();
    for shell in shells() {
        for locale in ["C", "C.UTF-8"] {
            let o = run(shell, sock, &["snapshot"], locale);
            assert!(
                o.status.success() && o.stderr.is_empty(),
                "{shell} {locale}: {o:?}"
            );
            replies
                .push(read(&o.stdout).unwrap_or_else(|e| panic!("{shell} {locale}: {e}: {o:?}")));
        }
    }
    replies.dedup();
    assert_eq!(replies.len(), 1, "shells or locales disagree: {replies:#?}");
    replies.pop().expect("one")
}

/// Field by field, what the parser read is what tmux says about that pane when asked for one thing at a time.
#[test]
fn snapshot_matches_tmux() {
    if !tmux_present() {
        return;
    }
    let s = start("parity");
    s.ok(&["rename-window", "-t", "lab:0", "naïve | name"]);
    s.ok(&["new-window", "-t", "lab:", "-n", "two"]);
    s.ok(&["split-window", "-t", "lab:1"]);
    s.ok(&["set-option", "-p", "-t", "lab:1.0", "@claude", "ask"]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:1.0",
        "@claude_session",
        "0a1b-2c",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:1.1",
        "@opencode_session",
        "ses_9",
    ]);
    s.ok(&["select-pane", "-t", "lab:1.1", "-T", "títle"]);
    settle(&s);
    let r = snapshot(s.sock());
    assert_eq!(r.rejected, 0);
    let server = r.server.as_ref().expect("server");
    for (format, got) in [
        ("#{pid}", server.pid.to_string()),
        ("#{start_time}", server.start_time.to_string()),
        ("#{version}", server.version.clone()),
    ] {
        assert_eq!(s.ok(&["display-message", "-p", format]), got, "{format}");
    }
    assert_eq!(r.panes.len(), 3);
    for p in &r.panes {
        let bit = |b: bool| if b { "1" } else { "0" }.to_owned();
        for (format, got) in [
            ("#{session_name}", p.session.clone()),
            ("#{window_index}", p.window_index.to_string()),
            ("#{window_id}", format!("@{}", p.window_id)),
            ("#{window_name}", p.window_name.clone()),
            ("#{pane_current_command}", p.command.clone()),
            ("#{@claude}", p.state.clone()),
            ("#{@claude_session}", p.claude_session.clone()),
            ("#{@opencode_session}", p.opencode_session.clone()),
            ("#{window_active}", bit(p.window_active)),
            ("#{pane_active}", bit(p.pane_active)),
            ("#{session_attached}", p.attached.to_string()),
            ("#{window_activity}", p.activity.to_string()),
            ("#{pane_current_path}", p.path.clone()),
            ("#{pane_title}", p.title.clone()),
        ] {
            let pane = format!("%{}", p.pane_id);
            assert_eq!(
                s.ok(&["-u", "display-message", "-p", "-t", &pane, format]),
                got,
                "{pane} {format}"
            );
        }
    }
    // The comparison above would also hold if every value were empty.
    assert!(
        r.panes
            .iter()
            .any(|p| p.state == "ask" && p.claude_session == "0a1b-2c")
    );
    assert!(
        r.panes
            .iter()
            .any(|p| p.opencode_session == "ses_9" && p.title == "títle")
    );
    assert!(r.panes.iter().any(|p| p.window_name == "naïve | name"));
}

#[test]
fn views_bootstrap_and_mirrors_are_left_out() {
    if !tmux_present() {
        return;
    }
    let s = start("excl");
    s.ok(&["new-session", "-d", "-t", "lab", "-s", "_dnl_client-1"]);
    s.ok(&["new-session", "-d", "-s", "__bootstrap"]);
    // Names that only look like those stay.
    for name in ["daneel-1", "my_dnl_x", "x__bootstrap"] {
        s.ok(&["new-session", "-d", "-s", name]);
    }
    s.ok(&["new-window", "-t", "lab:", "-n", "mirror"]);
    daneel_lab::view_tab(|a| s.ok(a), "lab:mirror", "host-b/1-1/7");
    settle(&s);
    let mut got: Vec<_> = snapshot(s.sock())
        .panes
        .into_iter()
        .map(|p| format!("{}/{}", p.session, p.window_index))
        .collect();
    got.sort();
    assert_eq!(got, ["daneel-1/0", "lab/0", "my_dnl_x/0", "x__bootstrap/0"]);
}

/// D10 at the source: no value a pane can set adds a record, changes another field or reaches the output raw.
#[test]
fn hostile_values_cannot_forge_records() {
    if !tmux_present() {
        return;
    }
    let s = start("hostile");
    let forged = "x\nP\u{1f}evil\u{1f}0\u{1f}@0\u{1f}%0\u{1f}w\u{1f}c\u{1f}ask\u{1f}\u{1f}\u{1f}1\u{1f}1\u{1f}0\u{1f}0\u{1f}/\u{1f}t\nEND\n";
    for opt in ["@claude", "@claude_session", "@opencode_session"] {
        s.ok(&["set-option", "-p", "-t", "lab:0", opt, forged]);
    }
    s.ok(&[
        "rename-window",
        "-t",
        "lab:0",
        "#(touch x);$(y)`z` %0 #{pid}",
    ]);
    let dir = s.root().join("d\u{1f}e\nP\u{1f}f");
    std::fs::create_dir(&dir).expect("mkdir");
    s.ok(&[
        "new-window",
        "-t",
        "lab:",
        "-c",
        dir.to_str().expect("utf-8"),
    ]);
    settle(&s);
    let r = snapshot(s.sock());
    assert_eq!((r.panes.len(), r.rejected), (2, 0), "{r:#?}");
    assert!(
        r.panes
            .iter()
            .all(|p| p.session == "lab" && p.state.is_empty() && p.claude_session.is_empty())
    );
    assert!(r.panes[1].path.ends_with("/d_e_P_f"), "{}", r.panes[1].path);
    assert_eq!(
        r.panes[0].window_name,
        s.ok(&["display-message", "-p", "-t", "lab:0", "#{window_name}"])
    );
    let raw = run("sh", s.sock(), &["snapshot"], "C.UTF-8").stdout;
    assert_eq!(
        raw.iter().filter(|b| **b == b'\n').count(),
        4,
        "header, two panes, END"
    );
}

#[test]
fn no_server_is_down_and_is_never_started() {
    if !tmux_present() {
        return;
    }
    let s = start("down");
    let gone = s.root().join("none");
    let gone = gone.to_str().expect("utf-8");
    // A socket file whose server is dead, as a crash leaves it.
    let dead = s.root().join("dead");
    drop(std::os::unix::net::UnixListener::bind(&dead).expect("bind"));
    for shell in shells() {
        for sock in [gone, dead.to_str().expect("utf-8")] {
            for verb in ["hello", "snapshot"] {
                let o = run(shell, sock, &[verb], "C");
                assert!(o.status.success(), "{o:?}");
                let r = read(&o.stdout).expect("parses");
                assert!(r.server.is_none() && r.panes.is_empty(), "{r:?}");
            }
        }
    }
    assert!(
        !std::path::Path::new(gone).exists(),
        "the agent started a server"
    );
    // The same call does see a live server.
    let r = read(&run("sh", s.sock(), &["hello"], "C").stdout).expect("parses");
    assert!(r.server.is_some() && r.agent.can("snapshot"));
}

/// Against a frozen server the agent gives up by itself and leaves no process behind: every snapshot verb (snapshot3's first call read
/// through a pipe once and never returned: audit).
#[test]
fn frozen_server_is_given_up_on() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("giveup");
    // a pane snapshot3 asks about: a state, a shell in front
    s.ok(&["set-option", "-p", "-t", "lab:0", "@claude", "ask"]);
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let kill = |sig: &str| {
        let st = Command::new("kill").args([sig, &pid]).status();
        assert!(st.expect("spawn kill").success());
    };
    let out = s.root().join("out");
    for verb in [
        "snapshot",
        "snapshot2",
        "snapshot3",
        "snapshot4",
        "snapshot5",
        "snapshot6",
        "snapshot7",
    ] {
        kill("-STOP");
        let t = std::time::Instant::now();
        // To a file: the frozen server holds the output open (tests/tmux_facts.rs).
        let st = Command::new("timeout")
            .args(["-s", "KILL", "10", "sh", AGENT, verb, NONCE])
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .env("DANEEL_TMUX_TIMEOUT", "0.3")
            .env_remove("TMUX")
            .stdout(std::fs::File::create(&out).expect("create"))
            .stderr(std::process::Stdio::null())
            .status();
        let took = t.elapsed();
        kill("-CONT");
        assert_eq!(st.expect("spawn agent").code(), Some(1), "{verb}");
        assert!(took < std::time::Duration::from_secs(5), "{verb} {took:?}");
        let got = std::fs::read(&out).expect("read");
        assert_eq!(
            read(&got),
            Err(WireError::Agent("tmux_timeout".into())),
            "{verb}"
        );
    }
}

#[test]
fn unknown_verbs_and_missing_tmux_are_errors() {
    for verb in [&[][..], &["bogus"], &["snapshot;id"], &["-h"]] {
        let o = run("sh", "/nonexistent", verb, "C");
        assert_eq!(o.status.code(), Some(2));
        assert_eq!(
            read(&o.stdout),
            Err(WireError::Agent("unknown_verb".into()))
        );
    }
    let o = Command::new("/bin/sh")
        .args([AGENT, "hello", NONCE])
        .env_clear()
        .env("PATH", "/nonexistent")
        .output()
        .expect("spawn agent");
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(read(&o.stdout), Err(WireError::Agent("no_tmux".into())));
}

/// What the environment cannot choose (ssh-security LOW 4: an sshd with AcceptEnv DANEEL_* passes the client's): DANEEL_TMUX_TIMEOUT is a
/// number or the default, never words that timeout would run; under the forced key the server is the one its line names (here a socket
/// that is not there: DOWN), never DANEEL_TMUX_SOCKET's, and a line's socket that is not absolute is refused.
#[test]
fn the_environment_neither_runs_a_program_nor_names_the_forced_keys_server() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("aenv");
    let canary = s.root().join("ran");
    let script = s.root().join("run.sh");
    std::fs::write(&script, format!("touch '{}'\n", canary.display())).expect("script");
    for shell in shells() {
        let o = Command::new(shell)
            .args([AGENT, "hello", NONCE])
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .env("DANEEL_TMUX_TIMEOUT", format!("4 sh {}", script.display()))
            .output()
            .expect("spawn agent");
        assert!(
            !canary.exists(),
            "{shell}: the timeout's words ran a program"
        );
        assert!(
            read(&o.stdout).expect("parses").server.is_some(),
            "{shell}: {o:?}"
        );
        let gone = s.root().join("none");
        let o = Command::new(shell)
            .args([AGENT, "forced", gone.to_str().expect("utf-8")])
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .env(
                "SSH_ORIGINAL_COMMAND",
                format!("daneel-agent hello {NONCE}"),
            )
            .output()
            .expect("spawn agent");
        let r = read(&o.stdout).expect("parses");
        assert!(
            r.server.is_none(),
            "{shell}: the forced key read the server its environment named: {o:?}"
        );
        let o = Command::new(shell)
            .args([AGENT, "forced", "rel/sock"])
            .env(
                "SSH_ORIGINAL_COMMAND",
                format!("daneel-agent hello {NONCE}"),
            )
            .output()
            .expect("spawn agent");
        assert_eq!(
            read(&o.stdout),
            Err(WireError::Agent("bad_socket".into())),
            "{shell}"
        );
    }
}

/// What a restricted key can run: these verbs, whatever else is asked for.
#[test]
fn forced_command_allows_only_the_verbs() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("forced");
    let canary = s.root().join("pwned");
    let touch = format!("touch {}", canary.display());
    let forced = |shell: &str, original: &str| {
        let o = Command::new(shell)
            .args([AGENT, "forced", s.sock()])
            .env("SSH_ORIGINAL_COMMAND", original)
            .output()
            .expect("spawn agent");
        read(&o.stdout).map(|r| r.panes.len())
    };
    // R1b: Close view's verb is the person's own login's, never the poller key's. The forced branch reads the last two words as verb and nonce,
    // so `close` is the verb here (audit: `close 1-2 _dnl_1` made `1-2` the verb, and could not fail). The save filter's the same.
    for shell in shells() {
        for verb in [
            "daneel-agent close _dnl_1",
            "daneel-agent save-filter install",
            "daneel-agent put 1",
            // closing another machine's tabs is the person's login's, never the poller key's
            "daneel-agent close-tab 1-1",
        ] {
            let o = Command::new(shell)
                .args([AGENT, "forced", s.sock()])
                .env("SSH_ORIGINAL_COMMAND", verb)
                .output()
                .expect("spawn agent");
            assert_eq!(
                (o.status.code(), String::from_utf8_lossy(&o.stdout).trim()),
                (Some(2), "ERR unknown_verb"),
                "{shell}: {verb}"
            );
        }
    }
    for shell in shells() {
        assert_eq!(
            forced(shell, &format!("daneel-agent snapshot {NONCE}")),
            Ok(1)
        );
        // the windows' groups too: a label as a window's name, which the key lists already
        assert_eq!(
            forced(shell, &format!("daneel-agent snapshot4 {NONCE}")),
            Ok(1)
        );
        // and an asking pane's question, which the key's own answer carries (the client decides whether it shows)
        assert_eq!(
            forced(shell, &format!("daneel-agent snapshot5 {NONCE}")),
            Ok(1)
        );
        // and each pane's roles: names, on or off and times
        for verb in ["snapshot6", "snapshot7"] {
            assert_eq!(
                forced(shell, &format!("daneel-agent {verb} {NONCE}")),
                Ok(1),
                "{verb}"
            );
        }
        assert_eq!(
            forced(shell, &format!("'/opt/a b/agent' hello {NONCE}")),
            Ok(0)
        );
        let refused = |e: &str| Err(WireError::Agent(e.into()));
        for bad in [
            "",
            "sh",
            "sh -c id",
            &touch,
            &format!("{touch}; x"),
            "daneel-agent forced x",
            "* *",
        ] {
            assert_eq!(
                forced(shell, bad),
                refused("unknown_verb"),
                "{shell}: {bad:?}"
            );
        }
        for bad in [";kill-server", "#{pid}", "$(id)", "x;", "../x", "A"] {
            assert_eq!(
                forced(shell, &format!("a snapshot {bad}")),
                refused("bad_nonce"),
                "{shell}: {bad:?}"
            );
        }
    }
    assert!(!canary.exists());
    assert_eq!(s.ok(&["display-message", "-p", "ok"]), "ok");
}

/// Streamed, a script that stops arriving half way does nothing, and one that arrives is not read by what it runs. A cut in the first word of a line
/// that is not in a function ran that word: `view` (of `view() {`) started vim's `view`, which waited for ever (2026-12-22); the script is one
/// `{ }` group now, read whole before anything runs. Cut there, and at steps; with no PATH, so that whatever runs says so on stderr rather than
/// running, and a word that ran fails.
#[test]
fn half_a_script_does_nothing() {
    let Some(s) = tmux_present().then(|| Server::start("half")) else {
        return;
    };
    let text = std::fs::read_to_string(AGENT).expect("read");
    let file = s.root().join("script");
    let empty = s.root().join("nothing");
    std::fs::create_dir_all(&empty).expect("mkdir");
    let run = |shell: &str, text: &str, path: Option<&std::path::Path>| {
        std::fs::write(&file, text).expect("write");
        let mut c = Command::new(shell);
        if let Some(p) = path {
            c.env("PATH", p);
        }
        c.args(["-s", "--", "snapshot", NONCE])
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .stdin(std::fs::File::open(&file).expect("open"))
            .output()
            .expect("spawn agent")
    };
    let mut cuts: Vec<usize> = (0..text.len()).step_by(text.len() / 60 + 1).collect();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        if !line.starts_with(['\t', ' ', '#', '\n']) {
            cuts.extend((start + 1..start + line.len()).take(8));
        }
        start += line.len();
    }
    // up to the group's closing brace: with it the script is whole
    let whole = text.trim_end().len() - 1;
    cuts.retain(|&end| end <= whole);
    for shell in shells() {
        let o = run(shell, &text, None);
        assert_eq!(read(&o.stdout).expect("an answer").panes.len(), 1);
        let path = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|d| d.join(shell))
            .find(|p| p.is_file())
            .expect("the shell");
        let shell = path.to_str().expect("UTF-8");
        for &end in &cuts {
            let o = run(shell, &text[..end], Some(&empty));
            let err = String::from_utf8_lossy(&o.stderr);
            // with no PATH, a word that runs is "not found" (dash: `NAME: not found`, bash: `NAME: command not found`)
            let ran = err.lines().find(|l| l.contains("not found"));
            assert_eq!(
                (o.stdout.as_slice(), ran),
                (&b""[..], None),
                "{shell}, {end} bytes, cut at {:?}",
                &text[end.saturating_sub(40)..end]
            );
        }
    }
}

/// A verb that the agent learns some day is not one for the keys that are out there.
#[test]
fn forced_command_has_its_own_list() {
    let dir = std::env::temp_dir().join(format!("dt-verb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let copy = dir.join("agent");
    let text = std::fs::read_to_string(AGENT).expect("read");
    let last = "hello) ask ;;";
    assert_eq!(text.matches(last).count(), 1);
    std::fs::write(
        &copy,
        text.replace(last, "change) echo changed ;;\nhello) ask ;;"),
    )
    .expect("write");
    let run = |args: &[&str]| {
        let o = Command::new("sh")
            .arg(&copy)
            .args(args)
            .env("SSH_ORIGINAL_COMMAND", "daneel-agent change 1")
            .output()
            .expect("spawn agent");
        String::from_utf8(o.stdout).expect("utf-8")
    };
    let got = (run(&["change", "1"]), run(&["forced"]));
    std::fs::remove_dir_all(dir).expect("rm");
    assert_eq!(got, ("changed\n".into(), "ERR unknown_verb\n".into()));
}

/// A pane cannot make every poll carry its megabyte.
#[test]
fn long_values_are_cut_on_the_host() {
    if !tmux_present() {
        return;
    }
    // tmux takes no command over 16 KB; an escape sequence in the pane could set a title far longer.
    let s = Server::start("long");
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:0",
        "@claude",
        &"x".repeat(10_000),
    ]);
    s.ok(&["rename-window", "-t", "lab:0", &"é".repeat(5_000)]);
    let o = run("sh", s.sock(), &["snapshot"], "C");
    assert!(o.stdout.len() < 4096, "{} bytes", o.stdout.len());
    let r = read(&o.stdout).expect("parses");
    assert_eq!((r.panes.len(), r.rejected), (1, 0));
    assert_eq!(r.panes[0].window_name, "é".repeat(256));
}

/// Without DANEEL_TMUX_SOCKET: a dead server's socket does not hide a live one, and tmux's own check keeps a directory others can write to out.
/// Looks only at a TMUX_TMPDIR of its own: a live server of this user found further on would be read, not changed, and is not the one asserted on.
#[test]
fn default_socket_is_found_and_checked() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if !tmux_present() {
        return;
    }
    let s = Server::start("dflt");
    let uid = std::fs::metadata(s.root()).expect("stat").uid();
    let dir = s.root().join(format!("tmux-{uid}"));
    std::fs::create_dir(&dir).expect("mkdir");
    std::os::unix::fs::symlink(s.sock(), dir.join("default")).expect("symlink");
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let ask = |mode: u32| {
        std::fs::set_permissions(&dir, PermissionsExt::from_mode(mode)).expect("chmod");
        let o = Command::new("sh")
            .args([AGENT, "hello", NONCE])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .env("TMUX_TMPDIR", s.root())
            .output()
            .expect("spawn agent");
        read(&o.stdout)
    };
    assert_eq!(
        ask(0o700)
            .expect("parses")
            .server
            .expect("server")
            .pid
            .to_string(),
        pid
    );
    assert_eq!(ask(0o777), Err(WireError::Agent("tmux_error".into())));
}

/// What a poll costs the host: at one every two seconds, at most 2 % of a core (sshd's share not included). A gate, not a unit test:
/// `cargo test -p daneel-lab --test agent -- --ignored --nocapture`
#[test]
#[ignore = "a measurement; needs an idle machine"]
fn gate_cost_of_a_poll() {
    assert!(tmux_present(), "the gate needs tmux");
    let s = start("cost");
    for _ in 0..20 {
        s.ok(&["new-window", "-d", "-t", "lab:"]);
    }
    settle(&s);
    // User and system time of the agent and what it starts (children waited for), plus the tmux server's own.
    let ticks = |path: String, fields: std::ops::Range<usize>| -> u64 {
        let stat = std::fs::read_to_string(path).expect("stat");
        let f: Vec<&str> = stat
            .rsplit(')')
            .next()
            .expect("stat")
            .split_whitespace()
            .collect();
        f[fields]
            .iter()
            .map(|t| t.parse::<u64>().expect("ticks"))
            .sum()
    };
    let server = s.ok(&["display-message", "-p", "#{pid}"]);
    // After the name: utime stime are 11 and 12, cutime cstime 13 and 14.
    let cost =
        || ticks("/proc/self/stat".into(), 13..15) + ticks(format!("/proc/{server}/stat"), 11..13);
    let polls = 500;
    let before = cost();
    for _ in 0..polls {
        assert!(
            run("sh", s.sock(), &["snapshot"], "C.UTF-8")
                .status
                .success()
        );
    }
    // 100 ticks a second, on every Linux this runs on.
    let ms = (cost() - before) as f64 * 10.0 / f64::from(polls);
    let percent = ms / 2000.0 * 100.0;
    eprintln!("a poll of 21 panes: {ms:.2} ms of CPU, {percent:.2} % of a core at one every 2 s");
    assert!(percent <= 2.0);
}

/// `history` gives a pane's whole text: only over the user's own login. Under the service's forced key it is an unknown verb, however it is asked;
/// a copy that lets the key have it answers otherwise (the test can fail).
#[test]
fn the_forced_key_never_exports() {
    let dir = std::env::temp_dir().join(format!("dt-hist-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let copy = dir.join("agent");
    let text = std::fs::read_to_string(AGENT).expect("read");
    let (list, last) = (
        "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | snapshot5 | snapshot6 | snapshot7 | usage | usage2) ;;",
        "hello) ask ;;",
    );
    assert_eq!(
        (text.matches(list).count(), text.matches(last).count()),
        (1, 1)
    );
    std::fs::write(
        &copy,
        text.replace(
            list,
            "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | snapshot5 | history) ;;",
        )
        .replace(
            last,
            "history) history_verb 1-1 1 0 - \"$nonce\" ;;\nhello) ask ;;",
        ),
    )
    .expect("write");
    let run = |agent: &str, asked: &str| {
        let o = Command::new("sh")
            .arg(agent)
            .arg("forced")
            .env("HOME", &dir)
            .env("SSH_ORIGINAL_COMMAND", asked)
            .arg(dir.join("none"))
            .output()
            .expect("spawn agent");
        (o.status.code(), String::from_utf8(o.stdout).expect("utf-8"))
    };
    let asked = [
        "daneel-agent history abc",
        "daneel-agent history 1-1 1 0 - abc",
    ];
    let real: Vec<_> = asked.iter().map(|a| run(AGENT, a)).collect();
    let mutated = run(copy.to_str().unwrap(), asked[0]);
    std::fs::remove_dir_all(dir).expect("rm");
    for r in real {
        assert_eq!(r, (Some(2), "ERR unknown_verb\n".into()));
    }
    // the copy reached the verb and asked a server (none there): a copy that merely broke would pass a "not unknown_verb" check (audit)
    assert_eq!(mutated, (Some(22), String::new()));
}

/// What `history` is given is checked before anything runs: a server, a pane, a flag, a number of lines and a nonce, each of its own shape.
#[test]
fn history_takes_only_its_shapes() {
    for (args, err) in [
        (["1-1;id", "0", "0", "-", "abc"], "bad_server"),
        (["", "0", "0", "-", "abc"], "bad_server"),
        (["1-1", "%0", "0", "-", "abc"], "bad_pane"),
        (["1-1", "0 1", "0", "-", "abc"], "bad_pane"),
        (["1-1", "0", "2", "-", "abc"], "bad_flag"),
        (["1-1", "0", "0", "-5", "abc"], "bad_from"),
        (["1-1", "0", "0", "$(id)", "abc"], "bad_from"),
        (["1-1", "0", "0", "-", "A"], "bad_nonce"),
        (["1-1", "0", "0", "-", "a b"], "bad_nonce"),
    ] {
        let o = Command::new("sh")
            .arg(AGENT)
            .arg("history")
            .args(args)
            .env("DANEEL_TMUX_SOCKET", "/nonexistent/none")
            .output()
            .expect("spawn agent");
        assert_eq!(
            (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned()
            ),
            (Some(2), format!("ERR {err}\n")),
            "{args:?}"
        );
    }
}

/// Only a pane that is not there is "gone" (21): any other tmux failure (another version's server, one that ended in the middle) is said as
/// `tmux_error`, not as a gone pane.
#[test]
fn history_tells_a_gone_pane_from_a_tmux_error() {
    let dir = std::env::temp_dir().join(format!("dt-herr-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("bin")).expect("mkdir");
    // The agent takes DANEEL_TMUX_SOCKET only where a socket is; the fake tmux never connects to it.
    let _sock = std::os::unix::net::UnixListener::bind(dir.join("sock")).expect("bind");
    let run = |says: &str| {
        let tmux = dir.join("bin/tmux");
        daneel_lab::write_program(
            &tmux,
            &format!("#!/bin/sh\ncat >&2 <<'E'\n{says}\nE\nexit 1\n"),
        );
        let path = format!(
            "{}:{}",
            dir.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let o = Command::new("sh")
            .arg(AGENT)
            .args(["history", "1-1", "5", "0", "-", "abc"])
            .env("PATH", path)
            .env("DANEEL_TMUX_SOCKET", dir.join("sock"))
            .output()
            .expect("spawn agent");
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    let got = [
        run("can't find pane: %5"),
        run("protocol version mismatch (client 8, server 7)"),
        run("server exited unexpectedly"),
    ];
    std::fs::remove_dir_all(dir).expect("rm");
    assert_eq!(got[0].0, Some(21), "{got:?}");
    for g in &got[1..] {
        assert_eq!(
            (g.0, g.1.as_str()),
            (Some(1), "ERR tmux_error\n"),
            "{got:?}"
        );
    }
}

/// Board 46's `new`: what it is given is checked before anything runs, each of its own shape; it never creates a folder. Only `shell` so far.
#[test]
fn new_takes_only_its_shapes() {
    let long = "x".repeat(65);
    let wide = "é".repeat(33); // 66 bytes, 33 characters
    let (ascii64, wide64) = ("x".repeat(64), "é".repeat(32));
    for (args, home, err) in [
        (["1-1;id", "/", "shell", "n"], Some("/"), "bad_server"),
        (["1-1", "/", "vim", "n"], Some("/"), "bad_program"),
        (["1-1", "/", "sh;id", "n"], Some("/"), "bad_program"),
        (["1-1", "rel", "shell", "n"], Some("/"), "bad_folder"),
        (["1-1", "~root", "shell", "n"], Some("/"), "bad_folder"),
        (
            ["1-1", "/tmp/../etc", "shell", "n"],
            Some("/"),
            "bad_folder",
        ),
        (["1-1", "/tmp/./x", "shell", "n"], Some("/"), "bad_folder"),
        (["1-1", "~/x", "shell", "n"], None, "no_home"),
        (["1-1", "~/x", "shell", "n"], Some("rel"), "no_home"),
        (["1-1", "/", "shell", ""], Some("/"), "bad_name"),
        (["1-1", "/", "shell", &long], Some("/"), "bad_name"),
        (["1-1", "/", "shell", &wide], Some("/"), "bad_name"),
        (["1-1", "/", "shell", "a\nb"], Some("/"), "bad_name"),
        (
            ["1-1", "/", "shell", "a\x1b]0;x\x07"],
            Some("/"),
            "bad_name",
        ),
        (["1-1", "/", "shell", "a\x7fb"], Some("/"), "bad_name"),
        // tmux keeps a backslash escaped in a name: it would never match its window (audit)
        (["1-1", "/", "shell", "a\\b"], Some("/"), "bad_name"),
        (
            ["1-1", "/nonexistent-daneel", "shell", "n"],
            Some("/"),
            "no_folder",
        ),
        // what passes the name's check: 64 bytes, as ASCII and as 32 two-byte characters; ~ with a HOME
        (
            ["1-1", "/nonexistent-daneel", "shell", &ascii64],
            Some("/"),
            "no_folder",
        ),
        (
            ["1-1", "/nonexistent-daneel", "shell", &wide64],
            Some("/"),
            "no_folder",
        ),
        (
            ["1-1", "~/nonexistent-daneel", "shell", "n"],
            Some("/"),
            "no_folder",
        ),
        (
            ["1-1", "~", "shell", "n"],
            Some("/nonexistent-daneel"),
            "no_folder",
        ),
        // the condition new was approved with: only in the login's home (more in new_is_only_in_home_or_a_root)
        (["1-1", "/", "shell", "n"], Some("/tmp"), "outside_home"),
        (["1-1", "/tmp", "shell", "n"], None, "no_home"),
    ] {
        // new-check, new's dry run, refuses the same way (hand check f7200f5)
        for (shell, verb) in shells()
            .into_iter()
            .flat_map(|s| [(s, "new"), (s, "new-check")])
        {
            let mut c = Command::new(shell);
            c.arg(AGENT)
                .arg(verb)
                .args(args)
                .arg(NONCE)
                .env_clear()
                .env("PATH", std::env::var_os("PATH").expect("PATH"))
                .env("LC_ALL", "C.UTF-8")
                .env("DANEEL_TMUX_SOCKET", "/nonexistent/none");
            if let Some(h) = home {
                c.env("HOME", h);
            }
            let o = c.output().expect("spawn agent");
            assert_eq!(
                (
                    o.status.code(),
                    String::from_utf8_lossy(&o.stdout).into_owned()
                ),
                (Some(2), format!("ERR {err}\n")),
                "{shell} {verb} {args:?}"
            );
        }
    }
    for shell in shells() {
        let o = Command::new(shell)
            .arg(AGENT)
            .args(["new", "1-1", "/", "shell", "n", "A;b"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .output()
            .expect("spawn agent");
        assert_eq!(
            (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned()
            ),
            (Some(2), "ERR bad_nonce\n".to_owned()),
            "{shell}"
        );
    }
}

/// new-check passes what new would take, asking nothing of tmux (no server here: new itself says 22); the environment cannot make a real
/// new a check (check_only is the script's own).
#[test]
fn new_check_passes_without_tmux() {
    // a home of its own: / is no home (the agent's rule)
    let home = std::env::temp_dir().join(format!("daneel-newcheck-{}", std::process::id()));
    std::fs::create_dir_all(home.join("src")).expect("mkdir");
    let (home_s, folder) = (
        home.to_str().expect("UTF-8"),
        format!("{}/src", home.display()),
    );
    for shell in shells() {
        let run = |verb: &str, env: Option<(&str, &str)>| {
            let mut c = Command::new(shell);
            c.arg(AGENT)
                .args([verb, "1-1", folder.as_str(), "shell", "n", NONCE])
                .env_clear()
                .env("PATH", std::env::var_os("PATH").expect("PATH"))
                .env("LC_ALL", "C.UTF-8")
                .env("HOME", home_s)
                .env("DANEEL_TMUX_SOCKET", "/nonexistent/none");
            if let Some((k, v)) = env {
                c.env(k, v);
            }
            let o = c.output().expect("spawn agent");
            (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned(),
            )
        };
        // no tmux on the PATH (wc only, which the name's check needs): new-check says so (re-review)
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).expect("mkdir");
        let wc = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|d| d.join("wc"))
            .find(|p| p.exists())
            .expect("wc");
        let _ = std::os::unix::fs::symlink(&wc, bin.join("wc"));
        // the shell by its path: Command looks a bare name up in the child's PATH, which has no shell (measured: NotFound)
        let sh = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|d| d.join(shell))
            .find(|p| p.exists())
            .expect("the shell");
        let o = Command::new(&sh)
            .arg(AGENT)
            .args(["new-check", "1-1", folder.as_str(), "shell", "n", NONCE])
            .env_clear()
            .env("PATH", &bin)
            .env("HOME", home_s)
            .output()
            .expect("spawn agent");
        assert_eq!(
            (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned()
            ),
            (Some(1), "ERR no_tmux\n".to_owned()),
            "{shell}"
        );
        assert_eq!(
            run("new-check", None),
            (Some(0), format!("NEWOK {NONCE}\n")),
            "{shell}"
        );
        let real = run("new", Some(("check_only", "1")));
        assert_ne!(
            real.0,
            Some(0),
            "{shell}: a real new went to tmux, which is not there: {real:?}"
        );
        assert!(!real.1.contains("NEWOK"), "{shell}: {real:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// Board 46's `new` on a real server: a window in the folder, named as given (tmux would expand `#{…}` in -n and -c, and end the command at
/// a final `;`), in the user's last session and never a view's; a name taken, another server and no server each say so.
#[test]
fn new_makes_a_window_as_asked() {
    if !tmux_present() {
        return;
    }
    let s = start("new");
    s.ok(&["new-session", "-d", "-s", "_dnl_9", "exec sleep 1000"]);
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let folder = s.root().join("f#{pane_id};");
    std::fs::create_dir_all(&folder).expect("mkdir");
    let folder = folder.to_str().expect("UTF-8");
    let name = "#{pane_id}x;";
    for shell in shells() {
        let o = run(
            shell,
            s.sock(),
            &["new", id, folder, "shell", name],
            "C.UTF-8",
        );
        let out = String::from_utf8(o.stdout).expect("utf-8");
        assert_eq!(o.status.code(), Some(0), "{shell}: {out}");
        let w: Vec<&str> = out.trim_end().split(' ').collect();
        // the server it was made on, for the client to check (audit: it may have started anew between the agent's two calls)
        assert!(
            w.len() == 6
                && w[0] == "NEW"
                && w[1] == NONCE
                && w[2] == id
                && w[3].starts_with('@')
                && w[5].starts_with('%'),
            "{shell}: {out}"
        );
        let w = &w[1..];
        let made = s.ok(&[
            "display-message",
            "-p",
            "-t",
            w[4],
            // not a tab: 3.8a's display -p prints one as _ (measured in the flake's sandbox)
            "#{session_name} | #{window_name} | #{pane_current_path}",
        ]);
        assert_eq!(
            made.trim_end(),
            format!("lab | {name} | {folder}"),
            "{shell}"
        );
        let again = run(
            shell,
            s.sock(),
            &["new", id, folder, "shell", name],
            "C.UTF-8",
        );
        assert_eq!(
            (
                again.status.code(),
                String::from_utf8_lossy(&again.stdout).into_owned()
            ),
            (Some(2), "ERR name_taken\n".to_owned()),
            "{shell}"
        );
        s.ok(&["kill-window", "-t", w[2]]);
        let other = run(
            shell,
            s.sock(),
            &["new", "1-1", folder, "shell", "z"],
            "C.UTF-8",
        );
        assert_eq!(other.status.code(), Some(20), "{shell}: another server");
        let none = s.root().join("none");
        let gone = run(
            shell,
            none.to_str().expect("UTF-8"),
            &["new", id, folder, "shell", "z"],
            "C.UTF-8",
        );
        assert_eq!(gone.status.code(), Some(22), "{shell}: no server");
    }
    let names = s.ok(&["list-windows", "-a", "-F", "#{window_name}"]);
    assert!(!names.contains('z'), "{names}");
    // a program on the PATH of the agent's login, which the window gets (a new pane has the asking client's PATH, not the server's global
    // environment: measured on 3.7b and 3.8a); this machine may have the programs, so the agent's PATH has none of them but `bin`
    let bin = s.root().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let ran = s.root().join("claude-ran");
    daneel_lab::write_program(
        &bin.join("claude"),
        &format!("#!/bin/sh\ntouch '{}'\nexec sleep 1000\n", ran.display()),
    );
    let bare: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .filter(|d| {
            !["claude", "opencode", "codex"]
                .iter()
                .any(|p| d.join(p).exists())
        })
        .collect();
    let with_bin = std::env::join_paths(std::iter::once(bin.clone()).chain(bare.iter().cloned()))
        .expect("PATH");
    let bare = std::env::join_paths(bare).expect("PATH");
    let agent = |path: &std::ffi::OsStr, program: &str, name: &str| {
        Command::new("sh")
            .arg(AGENT)
            .args(["new", id, folder, program, name, NONCE])
            .env_clear()
            .env("HOME", home_of(s.sock()))
            .env("PATH", path)
            .env("LC_ALL", "C.UTF-8")
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .output()
            .expect("spawn agent")
    };
    // the server's global PATH has it, the agent's not: not there, as the window would not find it either
    s.ok(&[
        "set-environment",
        "-g",
        "PATH",
        with_bin.to_str().expect("UTF-8"),
    ]);
    let o = agent(&bare, "claude", "c0");
    assert_eq!(
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned()
        ),
        (Some(2), "ERR not_on_path\n".to_owned())
    );
    s.ok(&[
        "set-environment",
        "-g",
        "PATH",
        bare.to_str().expect("UTF-8"),
    ]);
    let o = agent(&with_bin, "claude", "c1");
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert_eq!(o.status.code(), Some(0), "{out}");
    // it ran: with default-command set (start), pane_start_command reads empty on 3.7b, so the program says so itself
    let ms = std::time::Duration::from_millis;
    daneel_lab::until("claude ran", ms(5000), ms(20), || {
        if ran.exists() {
            Ok(())
        } else {
            Err(out.clone())
        }
    });
    let o = agent(&with_bin, "codex", "c2");
    assert_eq!(
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned()
        ),
        (Some(2), "ERR not_on_path\n".to_owned())
    );
    // a view's or a mirror's window is not the user's: its name is free (audit), as the snapshot leaves those out
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "-n",
        "api",
        "exec sleep 1000",
    ]);
    daneel_lab::view_tab(|a| s.ok(a), "lab:api", "host-b/1-1/7");
    let o = run(
        "sh",
        s.sock(),
        &["new", id, folder, "shell", "api"],
        "C.UTF-8",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    // a server with no session of the user's: no_session, not "another server" (audit)
    let bare = start("new-bare");
    bare.ok(&["set-option", "-s", "exit-empty", "off"]);
    bare.ok(&["kill-session", "-t", "lab"]);
    let bare_id = bare.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let o = run(
        "sh",
        bare.sock(),
        &["new", bare_id.trim(), folder, "shell", "n"],
        "C.UTF-8",
    );
    assert_eq!(
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned()
        ),
        (Some(2), "ERR no_session\n".to_owned())
    );
}

/// `new` changes a host: never under the poller's forced key, whatever it is sent. A copy of the agent that lets it through does not answer
/// unknown_verb, so the check can fail.
#[test]
fn the_forced_key_never_makes_a_window() {
    let dir = std::env::temp_dir().join(format!("dt-new-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let copy = dir.join("agent");
    let text = std::fs::read_to_string(AGENT).expect("read");
    let (list, last) = (
        "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | snapshot5 | snapshot6 | snapshot7 | usage | usage2) ;;",
        "hello) ask ;;",
    );
    assert_eq!(
        (text.matches(list).count(), text.matches(last).count()),
        (1, 1)
    );
    std::fs::write(
        &copy,
        text.replace(
            list,
            "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | new) ;;",
        )
        .replace(
            last,
            "new) new_verb 1-1 \"$HOME\" shell n \"$nonce\" ;;\nhello) ask ;;",
        ),
    )
    .expect("write");
    let run = |agent: &str, shell: &str, asked: &str| {
        let o = Command::new(shell)
            .arg(agent)
            .arg("forced")
            .env("HOME", &dir)
            .env("SSH_ORIGINAL_COMMAND", asked)
            .arg(dir.join("none"))
            .output()
            .expect("spawn agent");
        (o.status.code(), String::from_utf8(o.stdout).expect("utf-8"))
    };
    let asked = [
        "daneel-agent new abc",
        "daneel-agent new 1-1 / shell n abc",
        "x new abc",
        "new",
        "daneel-agent forced new 1-1 / shell n abc",
        "a b c new abc",
        "x dirs abc",
        "daneel-agent dirs / abc",
        "daneel-agent new new",
        // new's dry run is not the forced key's either (audit of the hand-check cut)
        "x new-check abc",
        "daneel-agent new-check 0-0 / shell n abc",
    ];
    let mut real = Vec::new();
    for shell in shells() {
        for a in asked {
            real.push((shell, a, run(AGENT, shell, a)));
        }
    }
    let mutated = run(copy.to_str().unwrap(), "sh", asked[0]);
    std::fs::remove_dir_all(dir).expect("rm");
    for (shell, a, r) in real {
        assert_eq!(r, (Some(2), "ERR unknown_verb\n".into()), "{shell} {a}");
    }
    // the copy reached the verb and asked a server (none there): a copy that merely broke would pass a "not unknown_verb" check (audit)
    assert_eq!(mutated, (Some(22), String::new()));
}

/// Board 46's folder list: the folders in FOLDER, one level, no file, no link, none whose name holds a line end (it would be two); the
/// programs on this login's PATH; the folders of this user's panes, never a view's; framed by the nonce. Read only.
#[test]
fn dirs_lists_folders_and_programs() {
    if !tmux_present() {
        return;
    }
    let s = start("dirs");
    let root = s.root().join("tree");
    for d in ["api", "web", ".git", "bad\nname"] {
        std::fs::create_dir_all(root.join(d)).expect("mkdir");
    }
    std::fs::write(root.join("file"), "x").expect("write");
    std::os::unix::fs::symlink(root.join("api"), root.join("link")).expect("symlink");
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "-c",
        root.join("web").to_str().expect("UTF-8"),
        "exec sleep 1000",
    ]);
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "-c",
        "/",
        "exec sleep 1000",
    ]);
    daneel_lab::view_tab(|a| s.ok(a), "lab:2", "host-b/1-1/7");
    let folder = root.to_str().expect("UTF-8");
    for shell in shells() {
        let o = run(shell, s.sock(), &["dirs", folder], "C.UTF-8");
        let out = String::from_utf8(o.stdout).expect("utf-8");
        assert_eq!(o.status.code(), Some(0), "{shell}: {out}");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(
            (lines.first(), lines.last()),
            (
                Some(&format!("DIRS {NONCE}").as_str()),
                Some(&format!("END {NONCE}").as_str())
            ),
            "{out}"
        );
        assert!(lines[1].starts_with("P shell"), "{out}");
        // the login's home as the panes' folders are named: the real path
        let home = std::fs::canonicalize(home_of(s.sock())).expect("home");
        assert_eq!(lines[2], format!("H {}", home.display()), "{shell}: {out}");
        // the recent folders: each once, the last used first
        let recent: Vec<&str> = lines.iter().filter_map(|l| l.strip_prefix("R ")).collect();
        let mut once = recent.clone();
        once.dedup();
        assert_eq!(recent.len(), once.len(), "{out}");
        let mut dirs: Vec<&str> = lines.iter().filter_map(|l| l.strip_prefix("D ")).collect();
        dirs.sort_unstable();
        assert_eq!(dirs, [".git", "api", "web"], "{shell}: {out}");
        let recent: Vec<&str> = lines.iter().filter_map(|l| l.strip_prefix("R ")).collect();
        assert!(
            recent.contains(&root.join("web").to_str().expect("UTF-8")),
            "{shell}: {out}"
        );
        assert!(!recent.contains(&"/"), "a view's folder: {out}");
    }
    for (args, err) in [
        (["rel"], "bad_folder"),
        (["/nonexistent-daneel"], "no_folder"),
        (["/tmp/../etc"], "bad_folder"),
    ] {
        let o = run(
            "sh",
            s.sock(),
            &[&["dirs"][..], &args[..]].concat(),
            "C.UTF-8",
        );
        assert_eq!(
            (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned()
            ),
            (Some(2), format!("ERR {err}\n")),
            "{args:?}"
        );
    }
}

/// dirs' edges (audit): more than 500 folders say MORE D; the recent folders come the last used first, each once; a folder it cannot read
/// is no_access, not an empty one; P names a program that is on the PATH.
#[test]
fn dirs_says_what_it_left_out() {
    if !tmux_present() {
        return;
    }
    let s = start("dirs-edges");
    let many = s.root().join("many");
    for i in 0..501 {
        std::fs::create_dir_all(many.join(format!("d{i}"))).expect("mkdir");
    }
    let (older, newer) = (s.root().join("older"), s.root().join("newer"));
    for d in [&older, &newer] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "-c",
        older.to_str().expect("UTF-8"),
        "exec sleep 1000",
    ]);
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: window_activity counts whole seconds, the order is by it
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "-c",
        newer.to_str().expect("UTF-8"),
        "exec sleep 1000",
    ]);
    s.ok(&[
        "split-window",
        "-d",
        "-t",
        "lab:2",
        "-c",
        newer.to_str().expect("UTF-8"),
        "exec sleep 1000",
    ]);
    let bin = s.root().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    daneel_lab::write_program(&bin.join("opencode"), "#!/bin/sh\n");
    let bare: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .filter(|d| {
            !["claude", "opencode", "codex"]
                .iter()
                .any(|p| d.join(p).exists())
        })
        .collect();
    let path = std::env::join_paths(std::iter::once(bin).chain(bare)).expect("PATH");
    let o = Command::new("sh")
        .arg(AGENT)
        .args(["dirs", many.to_str().expect("UTF-8"), NONCE])
        .env_clear()
        .env("HOME", home_of(s.sock()))
        .env("PATH", &path)
        .env("LC_ALL", "C.UTF-8")
        .env("DANEEL_TMUX_SOCKET", s.sock())
        .output()
        .expect("spawn agent");
    let out = String::from_utf8(o.stdout).expect("utf-8");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[1], "P shell,opencode", "{out}");
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("D ")).count(),
        500,
        "{out}"
    );
    assert!(lines.contains(&"MORE D"), "{out}");
    let recent: Vec<&str> = lines.iter().filter_map(|l| l.strip_prefix("R ")).collect();
    let (o_at, n_at) = (
        recent
            .iter()
            .position(|r| *r == older.to_str().expect("UTF-8")),
        recent
            .iter()
            .position(|r| *r == newer.to_str().expect("UTF-8")),
    );
    assert!(
        n_at.is_some() && n_at < o_at,
        "the last used first: {recent:?}"
    );
    assert_eq!(
        recent
            .iter()
            .filter(|r| **r == newer.to_str().expect("UTF-8"))
            .count(),
        1,
        "{recent:?}"
    );
    let shut = s.root().join("shut");
    std::fs::create_dir_all(&shut).expect("mkdir");
    std::fs::set_permissions(&shut, std::os::unix::fs::PermissionsExt::from_mode(0o000))
        .expect("chmod");
    let o = run(
        "sh",
        s.sock(),
        &["dirs", shut.to_str().expect("UTF-8")],
        "C.UTF-8",
    );
    std::fs::set_permissions(&shut, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    assert_eq!(
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned()
        ),
        (Some(2), "ERR no_access\n".to_owned())
    );
}

/// The condition new was approved with: a folder in the login's home or under a root the client sends (hosts.<name>.new_roots), as real
/// paths. A case that passes the check reaches the PATH's (claude is on none here): not_on_path says the folder was taken.
#[test]
fn new_is_only_in_home_or_a_root() {
    struct Gone(std::path::PathBuf);
    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let lab = std::env::temp_dir().join(format!("daneel-new-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&lab);
    let _gone = Gone(lab.clone());
    for d in ["home/sub", "homex", "srv/work/app", "shut/in"] {
        std::fs::create_dir_all(lab.join(d)).expect("mkdir");
    }
    std::os::unix::fs::symlink("/tmp", lab.join("home/out")).expect("symlink");
    std::os::unix::fs::symlink(lab.join("home"), lab.join("home-link")).expect("symlink");
    std::os::unix::fs::symlink(lab.join("srv"), lab.join("home/srv")).expect("symlink");
    std::os::unix::fs::symlink("/", lab.join("home-root")).expect("symlink");
    std::os::unix::fs::symlink("//", lab.join("home-slashes")).expect("symlink");
    std::os::unix::fs::symlink("//etc", lab.join("to-etc")).expect("symlink");
    let at = |p: &str| format!("{}/{p}", lab.to_str().expect("UTF-8"));
    let path: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .filter(|d| {
            !["claude", "opencode", "codex"]
                .iter()
                .any(|p| d.join(p).exists())
        })
        .collect();
    let path = std::env::join_paths(path).expect("PATH");
    let (home, sub) = (at("home"), at("home/sub"));
    let none: Vec<String> = Vec::new();
    let cases: Vec<(String, Option<String>, Vec<String>, &str)> = vec![
        (sub.clone(), Some(home.clone()), none.clone(), "not_on_path"),
        (
            home.clone(),
            Some(home.clone()),
            none.clone(),
            "not_on_path",
        ),
        (
            sub.clone(),
            Some(format!("{home}/")),
            none.clone(),
            "not_on_path",
        ),
        (
            sub.clone(),
            Some(at("home-link")),
            none.clone(),
            "not_on_path",
        ),
        // a sibling that has the home as its prefix is not in it
        (
            at("homex"),
            Some(home.clone()),
            none.clone(),
            "outside_home",
        ),
        // a link out of the home is where it leads
        (
            at("home/out"),
            Some(home.clone()),
            none.clone(),
            "outside_home",
        ),
        (
            at("home/srv/work/app"),
            Some(home.clone()),
            none.clone(),
            "outside_home",
        ),
        // a root: under it, by its real path too; not beside it
        (
            at("srv/work/app"),
            Some(home.clone()),
            vec![at("srv/work")],
            "not_on_path",
        ),
        (
            at("home/srv/work/app"),
            Some(home.clone()),
            vec![at("srv/work")],
            "not_on_path",
        ),
        (
            at("srv/work/app"),
            None,
            vec![at("srv/work")],
            "not_on_path",
        ),
        (
            at("srv/work/app"),
            Some(home.clone()),
            vec![at("srv/wor")],
            "outside_home",
        ),
        (
            at("srv/work/app"),
            Some(home.clone()),
            vec!["srv".to_owned()],
            "bad_root",
        ),
        (
            at("srv/work/app"),
            Some(home.clone()),
            vec!["/a\nb".to_owned()],
            "bad_root",
        ),
        (at("srv/work/app"), None, none.clone(), "no_home"),
        (
            at("srv/work/app"),
            Some("relative".to_owned()),
            none.clone(),
            "no_home",
        ),
        (
            at("srv/work/app"),
            Some(at("nonexistent")),
            none.clone(),
            "no_home",
        ),
        // / is no home and no root (coordinator's audit)
        (
            at("srv/work/app"),
            Some("/".to_owned()),
            none.clone(),
            "no_home",
        ),
        (
            sub.clone(),
            Some(home.clone()),
            vec!["/".to_owned()],
            "bad_root",
        ),
        (
            sub.clone(),
            Some(home.clone()),
            vec![at("home-root")],
            "bad_root",
        ),
        // bash as sh keeps a leading // through cd -P (re-audit): a home or a root of // is / too
        (
            at("srv/work/app"),
            Some("//".to_owned()),
            none.clone(),
            "no_home",
        ),
        (
            sub.clone(),
            Some(home.clone()),
            vec![at("home-slashes")],
            "bad_root",
        ),
        (
            "//etc".to_owned(),
            Some(home.clone()),
            none.clone(),
            "bad_folder",
        ),
        // a link that bash as sh resolves to //etc, with a home of //: not in it
        (at("to-etc"), Some("//".to_owned()), none.clone(), "no_home"),
        // a folder that is there but cannot be entered (no x): [ -d ] passes, cd does not
        (
            at("shut"),
            Some(lab.to_str().expect("UTF-8").to_owned()),
            none.clone(),
            "no_access",
        ),
    ];
    let shut = lab.join("shut");
    std::fs::set_permissions(&shut, std::os::unix::fs::PermissionsExt::from_mode(0o600))
        .expect("chmod");
    let mut seen = Vec::new();
    for (folder, home, roots, err) in &cases {
        for shell in shells() {
            let mut c = Command::new(shell);
            c.arg(AGENT)
                .args(["new", "1-1", folder, "claude", "n", NONCE])
                .args(roots)
                .env_clear()
                .env("PATH", &path)
                .env("LC_ALL", "C.UTF-8")
                .env("DANEEL_TMUX_SOCKET", "/nonexistent/none");
            if let Some(h) = home {
                c.env("HOME", h);
            }
            let o = c.output().expect("spawn agent");
            seen.push((
                format!("{shell} {folder} {home:?} {roots:?}"),
                (
                    o.status.code(),
                    String::from_utf8_lossy(&o.stdout).into_owned(),
                ),
                (Some(2), format!("ERR {err}\n")),
            ));
        }
    }
    std::fs::set_permissions(&shut, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    for (what, got, want) in seen {
        assert_eq!(got, want, "{what}");
    }
}

/// The coordinator's audit of D5c: tmux is given the real path that was checked, not the folder as typed (a link re-pointed in between
/// would lead elsewhere); the program is run by the absolute path found, never one relative to the folder (a PATH with . or an empty
/// entry) nor one tmux's default-shell would split; dirs lists only what new would take.
#[test]
fn new_starts_what_it_checked() {
    if !tmux_present() {
        return;
    }
    let s = start("new-checked");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let root = s.root();
    std::fs::create_dir_all(root.join("real")).expect("mkdir");
    std::os::unix::fs::symlink(root.join("real"), root.join("link")).expect("symlink");
    // a tmux that writes down what it is asked, then is the real one
    let shim = root.join("shim");
    std::fs::create_dir_all(&shim).expect("mkdir");
    let real_tmux = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v tmux"])
            .output()
            .expect("sh")
            .stdout,
    )
    .expect("utf-8");
    daneel_lab::write_program(
        &shim.join("tmux"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >>'{}'\nexec '{}' \"$@\"\n",
            root.join("argv").display(),
            real_tmux.trim()
        ),
    );
    let bare: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .filter(|d| {
            !["claude", "opencode", "codex"]
                .iter()
                .any(|p| d.join(p).exists())
        })
        .collect();
    let agent = |shell: &str,
                 path: &std::ffi::OsStr,
                 cwd: &std::path::Path,
                 folder: &str,
                 program: &str| {
        Command::new(shell)
            .arg(AGENT)
            .args(["new", id, folder, program, "n", NONCE])
            .current_dir(cwd)
            .env_clear()
            .env("HOME", home_of(s.sock()))
            .env("PATH", path)
            .env("LC_ALL", "C.UTF-8")
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .output()
            .expect("spawn agent")
    };
    let with_shim = std::env::join_paths(std::iter::once(shim.clone()).chain(bare.iter().cloned()))
        .expect("PATH");
    let link = root.join("link");
    let o = agent(
        "sh",
        &with_shim,
        root,
        link.to_str().expect("UTF-8"),
        "shell",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let argv = std::fs::read_to_string(root.join("argv")).expect("argv");
    let asked: Vec<&str> = argv.lines().collect();
    let at = asked.iter().position(|a| *a == "-c").expect("-c");
    let real = std::fs::canonicalize(root.join("real")).expect("real");
    assert_eq!(asked[at + 1], real.to_str().expect("UTF-8"), "{argv}");
    // a claude in the folder, and a PATH that would find it there: . first, or an empty entry
    daneel_lab::write_program(&root.join("real/claude"), "#!/bin/sh\ntouch planted\n");
    let dot = std::env::join_paths(
        std::iter::once(std::path::PathBuf::from(".")).chain(bare.iter().cloned()),
    )
    .expect("PATH");
    let mut empty = std::env::join_paths(bare.iter().cloned()).expect("PATH");
    empty.push(":");
    // every shell: bash as sh says a file found through . as an absolute path (measured)
    for shell in shells() {
        for path in [&dot, &empty] {
            let o = agent(
                shell,
                path,
                &root.join("real"),
                root.join("real").to_str().expect("UTF-8"),
                "claude",
            );
            assert_eq!(
                (
                    o.status.code(),
                    String::from_utf8_lossy(&o.stdout).into_owned()
                ),
                (Some(2), "ERR not_on_path\n".to_owned()),
                "{shell} {path:?}"
            );
        }
    }
    // . first and a claude in both places: tmux is given the absolute one (re-audit: with the bare word the tests above still passed)
    let good = root.join("good");
    std::fs::create_dir_all(&good).expect("mkdir");
    daneel_lab::write_program(&good.join("claude"), "#!/bin/sh\nexec sleep 1000\n");
    let both = std::env::join_paths(
        [shim.clone(), std::path::PathBuf::from("."), good.clone()]
            .into_iter()
            .chain(bare.iter().cloned()),
    )
    .expect("PATH");
    let o = Command::new("sh")
        .arg(AGENT)
        .args([
            "new",
            id,
            root.join("real").to_str().expect("UTF-8"),
            "claude",
            "n2",
            NONCE,
        ])
        .current_dir(root.join("real"))
        .env_clear()
        .env("HOME", home_of(s.sock()))
        .env("PATH", &both)
        .env("LC_ALL", "C.UTF-8")
        .env("DANEEL_TMUX_SOCKET", s.sock())
        .output()
        .expect("spawn agent");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let argv = std::fs::read_to_string(root.join("argv")).expect("argv");
    // new-window is the agent's last tmux call, and the command its last word
    assert_eq!(
        argv.lines().next_back(),
        Some(good.join("claude").to_str().expect("UTF-8")),
        "{argv}"
    );
    // one found at a path with a blank: default-shell -c would split it
    let blank = root.join("b in");
    std::fs::create_dir_all(&blank).expect("mkdir");
    daneel_lab::write_program(&blank.join("claude"), "#!/bin/sh\n");
    let spaced =
        std::env::join_paths(std::iter::once(blank).chain(bare.iter().cloned())).expect("PATH");
    let o = agent(
        "sh",
        &spaced,
        root,
        root.join("real").to_str().expect("UTF-8"),
        "claude",
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ERR bad_program_path\n");
    assert!(
        !root.join("real/planted").exists(),
        "the folder's own claude ran"
    );
    // dirs: only what new would take, the recent folders too
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "-c",
        "/",
        "exec sleep 1000",
    ]);
    let dirs_in = |home: &std::path::Path, folder: &str, roots: &[&str]| {
        let o = Command::new("sh")
            .arg(AGENT)
            .args(["dirs", folder, NONCE])
            .args(roots)
            .env_clear()
            .env("HOME", home)
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .env("LC_ALL", "C.UTF-8")
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .output()
            .expect("spawn agent");
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    let dirs = |folder: &str, roots: &[&str]| dirs_in(root, folder, roots);
    assert_eq!(dirs("/", &[]), (Some(2), "ERR outside_home\n".to_owned()));
    let (rc, out) = dirs(root.to_str().expect("UTF-8"), &[]);
    assert_eq!(rc, Some(0), "{out}");
    assert!(out.lines().any(|l| l == "D real"), "{out}");
    assert!(
        !out.lines().any(|l| l == "R /"),
        "a recent folder new would refuse: {out}"
    );
    // a root: what is under it is listed, what is beside it is not (lab folders: the flake's sandbox has no /usr)
    let real = root.join("real");
    let real = real.to_str().expect("UTF-8");
    let (rc, out) = dirs_in(&good, real, &[]);
    assert_eq!((rc, out.as_str()), (Some(2), "ERR outside_home\n"));
    let (rc, out) = dirs_in(&good, real, &[real]);
    assert_eq!(rc, Some(0), "{out}");
    let (rc, out) = dirs_in(&good, root.to_str().expect("UTF-8"), &[real]);
    assert_eq!((rc, out.as_str()), (Some(2), "ERR outside_home\n"));
}

/// Panel item 5: `seen` and `rename` of another machine's pane, run over the person's own login. The agent alone, against a lab server.
fn mark(sock: &str, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new("sh")
        .arg(AGENT)
        .args(args)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .env("LC_ALL", "C.UTF-8")
        .env("DANEEL_TMUX_SOCKET", sock)
        .output()
        .expect("spawn agent");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

/// `seen` unsets only a done pane's `@claude`, and only on that server: a pane of another server with that number keeps its own.
#[test]
fn seen_marks_only_a_done_pane_of_that_server() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-seen");
    s.ok(&["split-window", "-d", "-t", "lab:0", "exec sleep 1000"]);
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let panes = s.ok(&["list-panes", "-t", "lab:0", "-F", "#{pane_id}"]);
    let mut panes = panes.lines().map(|p| p.trim_start_matches('%').to_owned());
    let (done, asks) = (panes.next().expect("a pane"), panes.next().expect("two"));
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{done}"),
        "@claude",
        "done",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{asks}"),
        "@claude",
        "ask",
    ]);
    let claude = |p: &str| {
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            &format!("%{p}"),
            "#{@claude}",
        ])
    };
    // another server's id: nothing changes
    assert_eq!(
        mark(s.sock(), &["seen", "1-1", &done]),
        (Some(20), String::new())
    );
    assert_eq!(claude(&done).trim(), "done");
    assert_eq!(
        mark(s.sock(), &["seen", id, &asks]),
        (Some(0), "OK not_done\n".into())
    );
    assert_eq!(claude(&asks).trim(), "ask");
    assert_eq!(
        mark(s.sock(), &["seen", id, &done]),
        (Some(0), "OK seen\n".into())
    );
    assert_eq!(claude(&done).trim(), "idle", "an agent's still");
    assert_eq!(
        mark(s.sock(), &["seen", id, "999"]),
        (Some(21), String::new())
    );
    assert_eq!(
        mark("/nonexistent/sock", &["seen", id, &done]),
        (Some(22), String::new())
    );
}

/// `rename` gives the pane's tab that name as it was typed (tmux expands formats in rename-window, and a final `;` ends a command: measured
/// in new's case), only on that server; a name with a line end or another control character is refused.
#[test]
fn rename_names_the_tab_as_typed_only_on_that_server() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-rename");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().trim_start_matches('%');
    let name = || s.ok(&["display-message", "-p", "-t", "lab:0", "#{window_name}"]);
    let before = name();
    assert_eq!(
        mark(s.sock(), &["rename", "1-1", pane, "x"]),
        (Some(20), String::new())
    );
    assert_eq!(name(), before);
    // `#(…)` is tmux's shell command in a format: doubled, it is text (no file made); no name outside ASCII: a tmux server without a UTF-8
    // locale keeps `_` for each such character (the gate's sandbox has none: `ñ ✓` came back `_ _`)
    let made = std::path::Path::new(s.sock()).with_extension("ran");
    let job = format!("#(touch {})", made.display());
    // tmux keeps a backslash of a window's name as `\\` (its own rename-window too, measured on 3.8a: `a\b` is `a\\b`); the client sends none
    for (typed, kept) in [
        ("#{pid} a##b;", "#{pid} a##b;"),
        // a run of # before `[` is kept by tmux as it is (local.rs literal, measured): doubled it was stored doubled
        ("docs#[bg=red]", "docs#[bg=red]"),
        ("a##[x #[ y#", "a##[x #[ y#"),
        ("-n", "-n"),
        (r"a\;", r"a\\;"),
        (job.as_str(), job.as_str()),
        ("", ""),
    ] {
        assert_eq!(
            mark(s.sock(), &["rename", id, pane, typed]),
            (Some(0), "OK renamed\n".into()),
            "{typed}"
        );
        assert_eq!(name().trim_end_matches('\n'), kept);
    }
    s.ok(&["run-shell", "true"]);
    assert!(!made.exists(), "a job ran on the host");
    assert_eq!(
        mark(s.sock(), &["rename", id, "999", "x"]),
        (Some(21), String::new())
    );
    for shell in shells() {
        for bad in ["a\nb", "a\tb", "a\u{7f}"] {
            let o = Command::new(shell)
                .arg(AGENT)
                .args(["rename", id, pane, bad])
                .env_clear()
                .env("PATH", std::env::var_os("PATH").expect("PATH"))
                .env("LC_ALL", "C.UTF-8")
                .env("DANEEL_TMUX_SOCKET", s.sock())
                .output()
                .expect("spawn agent");
            assert_eq!(
                (o.status.code(), o.stdout.as_slice()),
                (Some(2), &b"ERR bad_name\n"[..]),
                "{shell} {bad:?}"
            );
        }
    }
}

/// A first line that is no server id is tmux saying why it failed: `tmux_error`, never "another server" (audit: a protocol mismatch, as after
/// an upgrade there with the old server still running, was said as "its tmux server has started again since").
#[test]
fn seen_and_rename_tell_a_tmux_error_from_another_server() {
    let dir = std::env::temp_dir().join(format!("dt-serr-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("bin")).expect("mkdir");
    let _sock = std::os::unix::net::UnixListener::bind(dir.join("sock")).expect("bind");
    let tmux = dir.join("bin/tmux");
    daneel_lab::write_program(
        &tmux,
        "#!/bin/sh\necho 'protocol version mismatch (client 8, server 7)' >&2\nexit 1\n",
    );
    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let run = |args: &[&str]| {
        let o = Command::new("sh")
            .arg(AGENT)
            .args(args)
            .env("PATH", &path)
            .env("DANEEL_TMUX_SOCKET", dir.join("sock"))
            .output()
            .expect("spawn agent");
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    let got = [
        run(&["seen", "1-1", "5"]),
        run(&["rename", "1-1", "5", "n"]),
    ];
    std::fs::remove_dir_all(dir).expect("rm");
    for g in got {
        assert_eq!(g, (Some(1), "ERR tmux_error\n".into()));
    }
}

/// Roles: `role` sets a pane's `@daneel_roles` only on that server and only where the pane holds that conversation (OpenCode's id wins, as an
/// ask names it), the value kept as it is (format text, quotes, a blank); `-` unsets it; another conversation is `OK changed` and nothing
/// moves; another server 20, no such pane 21, no server 22. The value never rides in a command tmux parses again: no option of its own is left.
#[test]
fn role_sets_a_panes_roles_only_where_it_holds_that_conversation() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-role");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().trim_start_matches('%').to_owned();
    let t = format!("%{pane}");
    s.ok(&["set-option", "-p", "-t", &t, "@claude_session", "abc-1"]);
    let shown = || {
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            &t,
            "#{@daneel_roles}|#{@daneel_roles_new}",
        ])
        .trim_end()
        .to_owned()
    };
    let v = "c:abc-1%17+lead%18-my role";
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "c:abc-1", v]),
        (Some(0), "OK set\n".into())
    );
    assert_eq!(shown(), format!("{v}|"));
    // what a format or a shell would act on is only text
    let odd = "c:abc-1%1+#{pid} \"q' $HOME";
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "c:abc-1", odd]),
        (Some(0), "OK set\n".into())
    );
    assert_eq!(shown(), format!("{odd}|"));
    // another conversation: nothing moves
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "c:zzz", "c:zzz%2+lead"]),
        (Some(0), "OK changed\n".into())
    );
    assert_eq!(shown(), format!("{odd}|"));
    // OpenCode's id wins
    s.ok(&["set-option", "-p", "-t", &t, "@opencode_session", "ses_x"]);
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "c:abc-1", "c:abc-1%3+lead"]),
        (Some(0), "OK changed\n".into())
    );
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "o:ses_x", "-"]),
        (Some(0), "OK set\n".into())
    );
    assert_eq!(shown(), "|");
    // the bare conversation is a value too (no roles): what the client writes over one that is not ours
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "o:ses_x", "o:ses_x"]),
        (Some(0), "OK set\n".into())
    );
    assert_eq!(shown(), "o:ses_x|");
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "o:ses_x", "o:ses_xy"]),
        (Some(2), "ERR bad_value\n".into())
    );
    assert_eq!(
        mark(s.sock(), &["role", id, &pane, "o:ses_x", "-"]),
        (Some(0), "OK set\n".into())
    );
    // another server, a pane that is not there: a real value, and nothing moves (the server's id is in the condition)
    assert_eq!(
        mark(
            s.sock(),
            &["role", "1-1", &pane, "o:ses_x", "o:ses_x%9+lead"]
        ),
        (Some(20), String::new())
    );
    assert_eq!(shown(), "|");
    assert_eq!(
        mark(s.sock(), &["role", id, "999", "o:ses_x", "o:ses_x%9+lead"]),
        (Some(21), String::new())
    );
    assert_eq!(shown(), "|");
    assert_eq!(
        mark("/nonexistent/sock", &["role", id, &pane, "o:ses_x", "-"]),
        (Some(22), String::new())
    );
}

/// What `seen` and `rename` are given is checked before anything runs.
#[test]
fn seen_and_rename_take_only_their_shapes() {
    for (args, err) in [
        (&["seen", "1-1;id", "0"][..], "bad_server"),
        (&["seen", "", "0"], "bad_server"),
        (&["seen", "1-1", "%0"], "bad_pane"),
        (&["seen", "1-1", ""], "bad_pane"),
        (&["rename", "x", "0", "n"], "bad_server"),
        (&["rename", "1-1", "0 1", "n"], "bad_pane"),
        (&["rename", "1-1", "0"], "bad_name"),
        (&["rename", "1-1", "0", "a", "b"], "bad_name"),
        // item 14: COMMAND goes into a format there, so only a program's name
        (&["unseen", "1-1", "0"], "bad_command"),
        (&["unseen", "1-1", "0", ""], "bad_command"),
        (&["unseen", "1-1", "0", "a,b"], "bad_command"),
        (&["unseen", "1-1", "0", "x}"], "bad_command"),
        (&["unseen", "1-1", "0", "#{pid}"], "bad_command"),
        (&["unseen", "1-1", "0", &"a".repeat(65)], "bad_command"),
        (&["unseen", "x", "0", "sleep"], "bad_server"),
        (&["retitle", "1-1", "0"], "bad_name"),
        (&["retitle", "1-1", "0", "a\tb"], "bad_name"),
        (&["retitle", "1-1", "x", "n"], "bad_pane"),
        (&["unrename", "1-1", "0", "@1", "a", "b"], "bad_name"),
        (&["unrename", "1-1", "0", "3", "a", "b", "-"], "bad_window"),
        (&["unrename", "1-1", "0", "@", "a", "b", "-"], "bad_window"),
        (&["unrename", "1-1", "0", "@x", "a", "b", "-"], "bad_window"),
        (&["unrename", "1-1", "0", "@1", "a", "b", "yes"], "bad_auto"),
        (
            &["unrename", "1-1", "0", "@1", "a\nb", "b", "-"],
            "bad_name",
        ),
        (
            &["unrename", "1-1", "0", "@1", "a", "b\u{7f}", "-"],
            "bad_name",
        ),
        // roles: names, on or off and times only, shaped as the client writes them
        (&["role", "1-1", "0", "c:abc"], "bad_value"),
        (
            &["role", "1-1", "0", "c:abc", "c:abc%1+a", "x"],
            "bad_value",
        ),
        (&["role", "x", "0", "c:abc", "-"], "bad_server"),
        (&["role", "1-1", "%0", "c:abc", "-"], "bad_pane"),
        (&["role", "1-1", "0", "abc", "-"], "bad_conversation"),
        (&["role", "1-1", "0", "c:", "-"], "bad_conversation"),
        (&["role", "1-1", "0", "c:-abc", "-"], "bad_conversation"),
        (&["role", "1-1", "0", "c:a b", "-"], "bad_conversation"),
        // a letter outside ASCII (checked in the C locale; under C.UTF-8, as here, a range goes by code point and refuses it either way)
        (&["role", "1-1", "0", "c:ab\u{e9}", "-"], "bad_conversation"),
        (
            &[
                "role",
                "1-1",
                "0",
                &format!("c:a{}", "\u{e9}".repeat(33)),
                "-",
            ],
            "bad_conversation",
        ),
        (
            &["role", "1-1", "0", &format!("c:{}", "a".repeat(65)), "-"],
            "bad_conversation",
        ),
        (
            &["role", "1-1", "0", "c:abc", "c:other%1+lead"],
            "bad_value",
        ),
        (&["role", "1-1", "0", "c:abc", "o:abc%1+lead"], "bad_value"),
        (&["role", "1-1", "0", "c:abc", "c:abc%1+lead;"], "bad_value"),
        (
            &["role", "1-1", "0", "c:abc", "c:abc%1+le\nad"],
            "bad_value",
        ),
        (
            &["role", "1-1", "0", "c:abc", "c:abc%1+le\u{7f}ad"],
            "bad_value",
        ),
        (
            &[
                "role",
                "1-1",
                "0",
                "c:abc",
                &format!("c:abc%1+{}", "x".repeat(2048)),
            ],
            "bad_value",
        ),
    ] {
        assert_eq!(
            mark("/nonexistent/none", args),
            (Some(2), format!("ERR {err}\n")),
            "{args:?}"
        );
    }
}

/// Item 14: `unseen` sets done again only where seen left the pane: on that server, its @claude unset and that program in front.
#[test]
fn unseen_sets_done_only_where_seen_left_it() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-unseen");
    s.ok(&["split-window", "-d", "-t", "lab:0", "exec sleep 1000"]);
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let pane = s.ok(&[
        "list-panes",
        "-t",
        "lab:0",
        "-F",
        "#{pane_id} #{pane_current_command}",
    ]);
    let pane = pane
        .lines()
        .find_map(|l| l.strip_suffix(" sleep"))
        .expect("the sleep")
        .trim_start_matches('%')
        .to_owned();
    let target = format!("%{pane}");
    let claude = || {
        s.ok(&["display-message", "-p", "-t", &target, "[#{@claude}]"])
            .trim()
            .to_owned()
    };
    // another server's id, a pane that is not there
    assert_eq!(
        mark(s.sock(), &["unseen", "1-1", &pane, "sleep"]),
        (Some(20), String::new())
    );
    assert_eq!(
        mark(s.sock(), &["unseen", id, "999", "sleep"]),
        (Some(21), String::new())
    );
    assert_eq!(claude(), "[]");
    // another program in front: left as it is
    assert_eq!(
        mark(s.sock(), &["unseen", id, &pane, "claude"]),
        (Some(0), "OK changed\n".into())
    );
    assert_eq!(claude(), "[]");
    // something came since: left as it is
    s.ok(&["set-option", "-p", "-t", &target, "@claude", "working"]);
    assert_eq!(
        mark(s.sock(), &["unseen", id, &pane, "sleep"]),
        (Some(0), "OK changed\n".into())
    );
    assert_eq!(claude(), "[working]");
    // as seen left it, idle (Panel release check F2): done again
    s.ok(&["set-option", "-p", "-t", &target, "@claude", "idle"]);
    assert_eq!(
        mark(s.sock(), &["unseen", id, &pane, "sleep"]),
        (Some(0), "OK unseen\n".into())
    );
    assert_eq!(claude(), "[done]");
    // as a seen of before left it, unset: done again too
    s.ok(&["set-option", "-p", "-u", "-t", &target, "@claude"]);
    assert_eq!(
        mark(s.sock(), &["unseen", id, &pane, "sleep"]),
        (Some(0), "OK unseen\n".into())
    );
    assert_eq!(claude(), "[done]");
}

/// Item 14: `retitle` renames as `rename` does and answers what was; `unrename` sets it back (the name, and the window's own automatic-rename
/// as it was: off, or none of its own), only where the tab is still as retitle left it.
#[test]
fn retitle_answers_what_was_and_unrename_sets_it_back() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-retitle");
    // start() turns tmux's own naming off for every window; here it is on, as by default, for the tab that tmux names
    s.ok(&["set-option", "-gw", "automatic-rename", "on"]);
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:1",
        "-n",
        "old",
        "exec sleep 1000",
    ]);
    s.ok(&["new-window", "-d", "-t", "lab:2", "exec sleep 1000"]);
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let of = |w: &str, f: &str| {
        s.ok(&["display-message", "-p", "-t", w, f])
            .trim()
            .to_owned()
    };
    let own = |w: &str| {
        s.ok(&["show-options", "-w", "-t", w, "automatic-rename"])
            .trim()
            .to_owned()
    };
    let (one, two) = (of("lab:1", "#{pane_id}"), of("lab:2", "#{pane_id}"));
    let (one, two) = (one.trim_start_matches('%'), two.trim_start_matches('%'));
    let (w1, w2) = (of("lab:1", "#{window_id}"), of("lab:2", "#{window_id}"));
    // named at its making (its own automatic-rename off); the name as typed, a format and all
    let (code, said) = mark(s.sock(), &["retitle", id, one, "#{pid} x"]);
    assert_eq!(
        (code, said.as_str()),
        (
            Some(0),
            format!("OK retitled off\t{w1}\t#{{pid}} x\told\n").as_str()
        )
    );
    assert_eq!(of("lab:1", "#{window_name}"), "#{pid} x");
    assert_eq!(
        mark(
            s.sock(),
            &["unrename", id, one, &w1, "#{pid} x", "old", "off"]
        ),
        (Some(0), "OK unrenamed 0\n".into())
    );
    assert_eq!(
        (of("lab:1", "#{window_name}"), own("lab:1")),
        ("old".into(), "automatic-rename off".into())
    );
    // an old name past what a name to send may be (64 bytes, new.rs name_ok) is no undo, so it is not said: the answer stays under the
    // transport's 4096 bytes and the rename is said done (hunt: "its agent said too much" over a rename that was done); one of 64 is said
    for (was, said_was) in [
        ("a".repeat(5000), String::new()),
        ("b".repeat(64), "b".repeat(64)),
    ] {
        s.ok(&["rename-window", "-t", "lab:1", &was]);
        let (code, said) = mark(s.sock(), &["retitle", id, one, "short"]);
        assert!(said.len() < 4096, "{} bytes", said.len());
        assert_eq!(
            (code, said),
            (
                Some(0),
                format!("OK retitled off\t{w1}\tshort\t{said_was}\n")
            )
        );
        assert_eq!(of("lab:1", "#{window_name}"), "short");
    }
    s.ok(&["rename-window", "-t", "lab:1", "old"]);
    // one tmux names: none of its own before, none after, and tmux's again
    // what tmux named it is whatever it had got to (it names at its leisure): taken from the answer
    let (code, said) = mark(s.sock(), &["retitle", id, two, "mine"]);
    let head = format!("OK retitled -\t{w2}\tmine\t");
    assert_eq!(code, Some(0));
    let auto = said
        .strip_prefix(&head)
        .and_then(|r| r.strip_suffix('\n'))
        .expect(&said)
        .to_owned();
    assert_eq!(own("lab:2"), "automatic-rename off");
    assert_eq!(
        mark(s.sock(), &["unrename", id, two, &w2, "mine", &auto, "-"]),
        (Some(0), "OK unrenamed 1\n".into())
    );
    assert_eq!(own("lab:2"), "");
    // renamed by somebody else since, or another window named: nothing done
    mark(s.sock(), &["retitle", id, one, "again"]);
    s.ok(&["rename-window", "-t", "lab:1", "theirs"]);
    assert_eq!(
        mark(s.sock(), &["unrename", id, one, &w1, "again", "old", "off"]),
        (Some(0), "OK changed\n".into())
    );
    assert_eq!(of("lab:1", "#{window_name}"), "theirs");
    assert_eq!(
        mark(
            s.sock(),
            &["unrename", id, one, &w2, "theirs", "old", "off"]
        ),
        (Some(0), "OK changed\n".into())
    );
    // names that end in `;`, which ends a tmux command (re-audit: "x;" came back as "x", and a left "x;" was told done where nothing was)
    mark(s.sock(), &["retitle", id, one, "was;"]);
    let (code, said) = mark(s.sock(), &["retitle", id, one, "now;"]);
    assert_eq!(
        (code, said),
        (Some(0), format!("OK retitled off\t{w1}\tnow;\twas;\n"))
    );
    assert_eq!(
        mark(s.sock(), &["unrename", id, one, &w1, "now;", "was;", "off"]),
        (Some(0), "OK unrenamed 0\n".into())
    );
    assert_eq!(of("lab:1", "#{window_name}"), "was;");
    assert_eq!(
        mark(s.sock(), &["unrename", id, one, &w1, "was", "x", "off"]),
        (Some(0), "OK changed\n".into())
    );
    assert_eq!(of("lab:1", "#{window_name}"), "was;");
    // another server, a pane that is not there
    assert_eq!(
        mark(s.sock(), &["retitle", "1-1", one, "n"]),
        (Some(20), String::new())
    );
    assert_eq!(
        mark(s.sock(), &["retitle", id, "999", "n"]),
        (Some(21), String::new())
    );
    // its error and the server's id reach the agent in either order (the error first in 48 of 200, measured): every time, not most
    for _ in 0..30 {
        assert_eq!(
            mark(s.sock(), &["unrename", id, "999", &w1, "a", "b", "-"]),
            (Some(21), String::new())
        );
    }
}

/// Neither is the forced key's, nor the paste: under it they are unknown verbs. A copy with them on the key's list reaches them (no server: 22), so the check
/// can fail.
#[test]
fn the_forced_key_never_marks_or_renames() {
    let dir = std::env::temp_dir().join(format!("dt-seen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let copy = dir.join("agent");
    let text = std::fs::read_to_string(AGENT).expect("read");
    let (list, last) = (
        "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | snapshot5 | snapshot6 | snapshot7 | usage | usage2) ;;",
        "hello) ask ;;",
    );
    assert_eq!(
        (text.matches(list).count(), text.matches(last).count()),
        (1, 1)
    );
    std::fs::write(
        &copy,
        text.replace(
            list,
            "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | seen) ;;",
        )
        .replace(last, "seen) seen_verb 1-1 0 ;;\nhello) ask ;;"),
    )
    .expect("write");
    // and one with `group` on the key's list: it reaches the verb (its stdin is empty: bad_group), which the real key never does (B4)
    let copy_group = dir.join("agent-group");
    std::fs::write(
        &copy_group,
        text.replace(
            list,
            "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | group) ;;",
        )
        .replace(last, "group) group_verb 1-1 set 0 ;;\nhello) ask ;;"),
    )
    .expect("write");
    // and one with View only on the key's list: it reaches it (no server: 22)
    let copy_look = dir.join("agent-look");
    std::fs::write(
        &copy_look,
        text.replace(
            list,
            "case $verb in hello | snapshot | snapshot2 | snapshot3 | snapshot4 | look) ;;",
        )
        .replace(last, "look) ro=1; view 1-1 0 ;;\nhello) ask ;;"),
    )
    .expect("write");
    let run = |agent: &str, shell: &str, asked: &str| {
        let o = Command::new(shell)
            .arg(agent)
            .arg("forced")
            .env("HOME", &dir)
            .env("SSH_ORIGINAL_COMMAND", asked)
            .arg(dir.join("none"))
            .output()
            .expect("spawn agent");
        (o.status.code(), String::from_utf8(o.stdout).expect("utf-8"))
    };
    let asked = [
        "daneel-agent seen abc",
        "daneel-agent seen 1-1 0 abc",
        "x rename abc",
        "daneel-agent rename 1-1 0 n abc",
        "daneel-agent forced seen 1-1 0",
        // item 14 (10:25 order): the undo verbs are not the key's either
        "daneel-agent unseen 1-1 0 sleep abc",
        "daneel-agent retitle 1-1 0 n abc",
        "daneel-agent unrename 1-1 0 @1 a b - abc",
        // the forced branch takes the word before the last as the verb: these reach it as such (audit)
        "x unseen abc",
        "x retitle abc",
        "x unrename abc",
        // View only: a view of its own, never the key's; Peek the same
        "x look abc",
        "daneel-agent look abc",
        "x peek abc",
        // the paste: the person's own login only, never the key's (20:30)
        "x paste abc",
        "daneel-agent paste abc",
        "daneel-agent paste 1-1 0 abc",
        "daneel-agent peek abc",
        // B4: grouping another machine's tabs is the person's own login only
        "x group abc",
        // Move: ending Claude here and closing the tab it left, the person's own login only
        "x end-agent abc",
        "x close-moved abc",
        "x unmark-moved abc",
        "x move-works abc",
        "daneel-agent group 1-1 set 0 abc",
        "daneel-agent group 1-1 clear 0 abc",
        // roles: a pane's roles are written over the person's own login only; the key reads them in its snapshots
        "x role abc",
        "daneel-agent role 1-1 0 c:abc c:abc%1+lead abc",
    ];
    let mut real = Vec::new();
    for shell in shells() {
        for a in asked {
            real.push((shell, a, run(AGENT, shell, a)));
        }
    }
    let mutated = run(copy.to_str().unwrap(), "sh", asked[0]);
    let mutated_look = run(copy_look.to_str().unwrap(), "sh", "x look abc");
    let mutated_group = run(copy_group.to_str().unwrap(), "sh", "x group abc");
    std::fs::remove_dir_all(dir).expect("rm");
    for (shell, a, r) in real {
        assert_eq!(r, (Some(2), "ERR unknown_verb\n".into()), "{shell} {a}");
    }
    assert_eq!(mutated, (Some(22), String::new()));
    assert_eq!(mutated_look, (Some(22), String::new()));
    assert_eq!(mutated_group, (Some(2), "ERR bad_group\n".into()));
}

/// `group-if`, a rename or take-out on every machine: as `group`, but only a window still in the group named first on stdin changes; a tab
/// that left it since the client's listing is `CHANGED` and keeps its own (the audit's case: a tab moved there from web to db, then a rename
/// of web). The check and the set are one tmux call a window. Names as `group`'s rule; nothing after them on stdin. Negative, by hand: with
/// the if-shell's condition always true, the moved tab took the new name and this test was red.
#[test]
fn group_if_changes_only_a_window_still_in_the_old_group() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-grpif");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    s.ok(&["new-window", "-t", "lab:1"]);
    s.ok(&["new-window", "-t", "lab:2"]);
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    s.ok(&[
        "new-window",
        "-t",
        "lab:3",
        "daneel",
        "view",
        "host-b",
        "1-1",
        "3",
    ]);
    let pane = |w: &str| {
        let p = s.ok(&["display-message", "-p", "-t", w, "#{pane_id}"]);
        p.trim().trim_start_matches('%').to_owned()
    };
    let (a, b, c, v) = (pane("lab:0"), pane("lab:1"), pane("lab:2"), pane("lab:3"));
    let group = |w: &str| {
        s.ok(&["show-options", "-wqv", "-t", w, "@daneel_group"])
            .trim_end()
            .to_owned()
    };
    let set = |w: &str, g: &str| {
        s.ok(&["set-option", "-w", "-t", w, "@daneel_group", g]);
    };
    let window = |w: &str| {
        s.ok(&["display-message", "-p", "-t", w, "#{window_id}"])
            .trim()
            .to_owned()
    };
    let helpers_gone = |w: &str| {
        let left = s.ok(&["show-options", "-wq", "-t", w]);
        assert!(
            !left.contains("@daneel_expect") && !left.contains("@daneel_new"),
            "{left}"
        );
    };
    // another server's id: nothing changes (20)
    set("lab:0", "web");
    assert_eq!(
        mark_in(
            "sh",
            s.sock(),
            &["group-if", "1-1", "set", &a],
            b"web\napi\n"
        ),
        (Some(20), String::new())
    );
    assert_eq!(group("lab:0"), "web");
    for shell in shells() {
        set("lab:0", "web");
        set("lab:1", "db");
        s.ok(&["set-option", "-wu", "-t", "lab:2", "@daneel_group"]);
        let (rc, out) = mark_in(
            shell,
            s.sock(),
            &["group-if", id, "set", &a, &b, &c, &v, "999"],
            b"web\napi\n",
        );
        assert_eq!(rc, Some(0), "{shell}");
        assert_eq!(
            out,
            format!(
                "OK %{a} {}\nCHANGED %{b}\nCHANGED %{c}\nGONE %{v}\nGONE %999\nOK grouped\n",
                window("lab:0")
            ),
            "{shell}"
        );
        assert_eq!(
            (
                group("lab:0"),
                group("lab:1"),
                group("lab:2"),
                group("lab:3")
            ),
            ("api".into(), "db".into(), String::new(), String::new()),
            "{shell}"
        );
        helpers_gone("lab:0");
        helpers_gone("lab:1");
    }
    // a name as it is, quotes, $, braces and a final ; included (measured on 3.8a: set -wF takes the stored value once), and back from it;
    // an old name with , and } compares right (it rides in an option); the comparison is exact (Web is not web)
    let odd = "a\"b'c $HOME {x} y;";
    let mut input = b"api\n".to_vec();
    input.extend_from_slice(odd.as_bytes());
    input.push(b'\n');
    assert_eq!(
        mark_in("sh", s.sock(), &["group-if", id, "set", &a], &input).0,
        Some(0)
    );
    assert_eq!(group("lab:0"), odd);
    let mut back = odd.as_bytes().to_vec();
    back.extend_from_slice(b"\nweb\n");
    assert_eq!(
        mark_in("sh", s.sock(), &["group-if", id, "set", &a], &back).0,
        Some(0)
    );
    assert_eq!(group("lab:0"), "web");
    set("lab:2", "p,q}r");
    assert_eq!(
        mark_in("sh", s.sock(), &["group-if", id, "set", &c], b"p,q}r\ns\n"),
        (
            Some(0),
            format!("OK %{c} {}\nOK grouped\n", window("lab:2"))
        )
    );
    set("lab:2", "Web");
    assert_eq!(
        mark_in("sh", s.sock(), &["group-if", id, "set", &c], b"web\ns\n"),
        (Some(0), format!("CHANGED %{c}\nOK grouped\n"))
    );
    assert_eq!(group("lab:2"), "Web");
    // clear from web: the window still in web leaves it, the one in db keeps db
    assert_eq!(
        mark_in("sh", s.sock(), &["group-if", id, "clear", &a, &b], b"web\n"),
        (
            Some(0),
            format!("OK %{a} {}\nCHANGED %{b}\nOK grouped\n", window("lab:0"))
        )
    );
    assert_eq!(
        (group("lab:0"), group("lab:1")),
        (String::new(), "db".into())
    );
    helpers_gone("lab:0");
    // refusals, before tmux is asked anything: a name of the rule's, a set without its new name, anything after the names, no old name
    set("lab:1", "db");
    for (args, input) in [
        (vec!["group-if", id, "set", &b], &b"db\na#b\n"[..]),
        (vec!["group-if", id, "set", &b], b"d%b\napi\n"),
        (vec!["group-if", id, "set", &b], b"db\n"),
        (vec!["group-if", id, "set", &b], b"db\napi\nmore\n"),
        (vec!["group-if", id, "clear", &b], b"db\napi\n"),
        (vec!["group-if", id, "clear", &b], b""),
        (vec!["group-if", id, "clear", &b], b"\n"),
    ] {
        assert_eq!(
            mark_in("sh", s.sock(), &args, input),
            (Some(2), "ERR bad_group\n".into()),
            "{:?}",
            String::from_utf8_lossy(input)
        );
    }
    assert_eq!(group("lab:1"), "db");
}

/// B4's `group`: the windows of the given panes get the name read on stdin, or lose their group, only on that server, only panes the snapshot
/// shows (never a view's), each window in a call of its own; then that server's layout and saver run. A name tmux would mishandle is refused.
#[test]
fn group_sets_and_clears_the_windows_of_shown_panes_only_on_that_server() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-group");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    s.ok(&["new-window", "-t", "lab:1"]);
    // a view's pane: its start command is a view's (PANE_FILTER leaves it out); no such program here, so its pane stays, dead, as listed.
    // As separate words, as a view starts: one word with blanks is kept quoted, `"daneel view host-b 1-1 3"`, which the filter's `$` does not
    // match (measured on 3.8a)
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    s.ok(&[
        "new-window",
        "-t",
        "lab:2",
        "daneel",
        "view",
        "host-b",
        "1-1",
        "3",
    ]);
    let pane = |w: &str| {
        let p = s.ok(&["display-message", "-p", "-t", w, "#{pane_id}"]);
        p.trim().trim_start_matches('%').to_owned()
    };
    let (a, b, v) = (pane("lab:0"), pane("lab:1"), pane("lab:2"));
    let group = |w: &str| {
        s.ok(&["show-options", "-wqv", "-t", w, "@daneel_group"])
            .trim_end()
            .to_owned()
    };
    let window = |w: &str| {
        s.ok(&["display-message", "-p", "-t", w, "#{window_id}"])
            .trim()
            .to_owned()
    };
    // the layout and the saver of that server, each a file made, so that their run is seen
    let rows = std::path::Path::new(s.sock()).with_extension("rows");
    let saved = std::path::Path::new(s.sock()).with_extension("saved");
    // another server's id: nothing changes (20)
    assert_eq!(
        mark_in("sh", s.sock(), &["group", "1-1", "set", &a], b"infra\n"),
        (Some(20), String::new())
    );
    assert_eq!(group("lab:0"), "");
    // without @daneel_rows and @daneel_save no file comes: the negative of the check below that they run once set (R4 of the design's
    // audit). Not a test of the agent's if-shell guard around them: on 3.8a an unguarded run-shell -b of an unset option answers the same
    // and exits 0 (measured, 28 Dec), so that guard has no behaviour a test could see.
    assert_eq!(
        mark_in("sh", s.sock(), &["group", id, "set", &a], b"infra\n"),
        (
            Some(0),
            format!("OK %{a} {}\nOK grouped\n", window("lab:0"))
        )
    );
    assert_eq!(group("lab:0"), "infra");
    assert!(!rows.exists() && !saved.exists());
    s.ok(&[
        "set-option",
        "-g",
        "@daneel_rows",
        &format!("touch {}", rows.display()),
    ]);
    s.ok(&[
        "set-option",
        "-g",
        "@daneel_save",
        &format!("touch {}", saved.display()),
    ]);
    // a final `;` stays the name's (a command separator else, measured on 3.8a); a view's pane and a gone one are GONE, the others set
    for shell in shells() {
        let (rc, out) = mark_in(
            shell,
            s.sock(),
            &["group", id, "set", &a, &b, &v, "999"],
            b"web;\n",
        );
        assert_eq!(rc, Some(0), "{shell}");
        assert_eq!(
            out,
            format!(
                "OK %{a} {}\nOK %{b} {}\nGONE %{v}\nGONE %999\nOK grouped\n",
                window("lab:0"),
                window("lab:1")
            ),
            "{shell}"
        );
        assert_eq!(
            (group("lab:0"), group("lab:1"), group("lab:2")),
            ("web;".into(), "web;".into(), String::new()),
            "{shell}"
        );
    }
    s.ok(&["run-shell", "true"]);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !(rows.exists() && saved.exists()) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20)); // sleep: run-shell -b's job ending
    }
    assert!(
        rows.exists() && saved.exists(),
        "the layout and the saver ran"
    );
    // clear: no stdin read, the group gone
    assert_eq!(mark(s.sock(), &["group", id, "clear", &b]).0, Some(0));
    assert_eq!(group("lab:1"), "");
    assert_eq!(group("lab:0"), "web;");
    // refusals, before tmux is asked anything
    let long = "x".repeat(97);
    for (args, input, want) in [
        (
            vec!["group", id, "set", &a],
            &b"a#b\n"[..],
            "ERR bad_group\n",
        ),
        (
            vec!["group", id, "set", &a],
            &b"%Y\n"[..],
            "ERR bad_group\n",
        ),
        (
            vec!["group", id, "set", &a],
            &b"a\tb\n"[..],
            "ERR bad_group\n",
        ),
        (vec!["group", id, "set", &a], &b"\n"[..], "ERR bad_group\n"),
        (
            vec!["group", id, "set", &a],
            &b" a\n"[..],
            "ERR bad_group\n",
        ),
        (
            vec!["group", id, "set", &a],
            &b"a\nb\n"[..],
            "ERR bad_group\n",
        ),
        (vec!["group", id, "set", &a], &b""[..], "ERR bad_group\n"),
        // bytes after the name's line without a line end of their own (audit of B4's build, NIT 5)
        (
            vec!["group", id, "set", &a],
            &b"a\nb"[..],
            "ERR bad_group\n",
        ),
        (
            vec!["group", id, "set", &a],
            long.as_bytes(),
            "ERR bad_group\n",
        ),
        (vec!["group", id, "move", &a], &b"a\n"[..], "ERR bad_op\n"),
        (
            vec!["group", "x", "set", &a],
            &b"a\n"[..],
            "ERR bad_server\n",
        ),
        (
            vec!["group", id, "set", "%1"],
            &b"a\n"[..],
            "ERR bad_pane\n",
        ),
        (vec!["group", id, "set"], &b"a\n"[..], "ERR bad_pane\n"),
    ] {
        for shell in shells() {
            assert_eq!(
                mark_in(shell, s.sock(), &args, input),
                (Some(2), want.into()),
                "{shell} {args:?} {input:?}"
            );
        }
    }
    let many: Vec<String> = (0..65).map(|n| n.to_string()).collect();
    let mut args = vec!["group", id, "clear"];
    args.extend(many.iter().map(String::as_str));
    assert_eq!(mark(s.sock(), &args), (Some(2), "ERR bad_pane\n".into()));
    // the name of 96 bytes is the longest taken (its negative: 97 above)
    let at_most = "y".repeat(96) + "\n";
    assert_eq!(
        mark_in(
            "sh",
            s.sock(),
            &["group", id, "set", &a],
            at_most.as_bytes()
        )
        .0,
        Some(0)
    );
    assert_eq!(group("lab:0"), "y".repeat(96));
}

/// The agent run with `input` on its stdin, under `shell` (paste reads its text there).
fn mark_in(shell: &str, sock: &str, args: &[&str], input: &[u8]) -> (Option<i32>, String) {
    use std::io::Write;
    let mut c = Command::new(shell)
        .arg(AGENT)
        .args(args)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .env("LC_ALL", "C.UTF-8")
        .env("DANEEL_TMUX_SOCKET", sock)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn agent");
    // a refusal may come before the text is read: a closed pipe then is no failure of the test
    let _ = c.stdin.take().expect("stdin").write_all(input);
    let o = c.wait_with_output().expect("agent");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

/// `put` under `shell`, its state in `state` (XDG_STATE_HOME), `input` on stdin: exit status, what it printed.
fn put_in(
    shell: &str,
    state: &std::path::Path,
    args: &[&str],
    input: &[u8],
) -> (Option<i32>, String) {
    use std::io::Write;
    let mut c = Command::new(shell)
        .arg(AGENT)
        .arg("put")
        .args(args)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .env("LC_ALL", "C.UTF-8")
        .env("HOME", state)
        .env("XDG_STATE_HOME", state)
        // over ssh the agent runs in $HOME: what a relative path would reach is there
        .current_dir(state)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn agent");
    // a refusal may come before the bytes are read: a closed pipe then is no failure of the test
    let _ = c.stdin.take().expect("stdin").write_all(input);
    let o = c.wait_with_output().expect("agent");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

/// The folders `put` made under `state`.
fn put_folders(state: &std::path::Path) -> Vec<String> {
    let files = state.join("daneel/files");
    let mut v: Vec<String> = std::fs::read_dir(&files)
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn put_state(test: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("dt-put-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

/// `put` takes only its shapes, before a byte of the file is read, and on every way out but a whole file leaves nothing: a size that is
/// no number or past the cap; a name with `/`, `..`, a newline, a control byte, a leading dash or dot, or over 128 bytes; one byte short,
/// one over, nothing at all. In every shell.
#[test]
fn put_takes_only_its_shapes_and_a_cut_leaves_nothing() {
    for shell in shells() {
        let state = put_state(&format!("shape-{shell}"));
        let long = "a".repeat(129);
        let over = (daneel_proto::PUT_MAX + 1).to_string();
        for (args, input, err) in [
            (&["3"][..], &b"abc"[..], "bad_name"),
            (&["3", "a", "b"], b"abc", "bad_name"),
            (&["x", "a"], b"abc", "bad_size"),
            (&["03", "a"], b"abc", "bad_size"),
            (&["-3", "a"], b"abc", "bad_size"),
            (&[&over, "a"], b"", "too_big"),
            (&["3", "a/b"], b"abc", "bad_name"),
            (&["3", ".."], b"abc", "bad_name"),
            (&["3", ".hidden"], b"abc", "bad_name"),
            (&["3", "-rf"], b"abc", "bad_name"),
            (&["3", "a\nb"], b"abc", "bad_name"),
            (&["3", "a\n"], b"abc", "bad_name"),
            (&["3", "a\x1bb"], b"abc", "bad_name"),
            (&["3", "a\x7f"], b"abc", "bad_name"),
            (&["3", &long], b"abc", "bad_name"),
        ] {
            assert_eq!(
                put_in(shell, &state, args, input),
                (Some(2), format!("ERR {err}\n")),
                "{shell} {args:?}"
            );
            assert!(
                !state.join("daneel").exists(),
                "{shell} {args:?}: made a folder before the shape was checked"
            );
        }
        for (input, what) in [
            (&b"ab"[..], "one short"),
            (b"abcd", "one over"),
            (b"", "nothing"),
        ] {
            assert_eq!(
                put_in(shell, &state, &["3", "a"], input),
                (Some(1), "ERR cut\n".into()),
                "{shell} {what}"
            );
            assert_eq!(
                put_folders(&state),
                Vec::<String>::new(),
                "{shell} {what}: something stayed"
            );
        }
        std::fs::remove_dir_all(&state).expect("rm");
    }
}

/// A whole file: the same bytes, mode 0600 in a folder of its own of 16 hex digits, mode 0700, under the state folder's daneel/files; a
/// name in UTF-8 as it is; two files of one name in two folders. A HUP half way (ssh's end) leaves nothing.
#[test]
fn put_writes_the_file_alone_and_closed() {
    use std::os::unix::fs::PermissionsExt;
    for shell in shells() {
        let state = put_state(&format!("whole-{shell}"));
        let bytes: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
        let size = bytes.len().to_string();
        let (rc, out) = put_in(shell, &state, &[&size, "café 1.png"], &bytes);
        assert_eq!(rc, Some(0), "{shell}: {out}");
        let path = out
            .strip_prefix("OK ")
            .and_then(|p| p.strip_suffix('\n'))
            .unwrap_or_else(|| panic!("{shell}: {out:?}"));
        let path = std::path::Path::new(path);
        let folder = path.parent().expect("folder");
        assert_eq!(
            folder.parent(),
            Some(state.join("daneel/files").as_path()),
            "{shell}: {out}"
        );
        let hex = folder
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        assert!(
            hex.len() == 16
                && hex
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "{hex}"
        );
        assert_eq!(
            path.file_name().map(|n| n.to_string_lossy().into_owned()),
            Some("café 1.png".into())
        );
        assert_eq!(std::fs::read(path).expect("read"), bytes, "{shell}");
        let mode =
            |p: &std::path::Path| std::fs::metadata(p).expect("stat").permissions().mode() & 0o777;
        assert_eq!(
            (mode(path), mode(folder), mode(&state.join("daneel/files"))),
            (0o600, 0o700, 0o700),
            "{shell}"
        );
        assert_eq!(
            std::fs::read_dir(folder).expect("dir").count(),
            1,
            "{shell}: more than the file there"
        );
        let (rc2, out2) = put_in(shell, &state, &[&size, "café 1.png"], &bytes);
        assert_eq!(rc2, Some(0));
        assert_ne!(out, out2, "{shell}: one folder for two");
        assert_eq!(put_folders(&state).len(), 2);
        // HUP half way, then its input ends, as when ssh goes
        let mut c = Command::new(shell)
            .args([AGENT, "put", "10", "half"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .env("HOME", &state)
            .env("XDG_STATE_HOME", &state)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn");
        let mut stdin = c.stdin.take().expect("stdin");
        std::io::Write::write_all(&mut stdin, b"abcde").expect("write");
        let id = c.id().to_string();
        daneel_lab::until(
            "a third folder",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(5),
            || {
                let n = put_folders(&state).len();
                if n == 3 { Ok(()) } else { Err(n.to_string()) }
            },
        );
        Command::new("kill")
            .args(["-HUP", &id])
            .status()
            .expect("kill");
        drop(stdin);
        let o = c.wait_with_output().expect("wait");
        assert_ne!(o.status.code(), Some(0), "{shell}");
        assert_eq!(put_folders(&state).len(), 2, "{shell}: the cut one stayed");
        std::fs::remove_dir_all(&state).expect("rm");
    }
}

/// A HUP that lands the moment the folder is made (ssh's end, at the worst time) leaves nothing: a `mkdir` first on PATH makes the folder,
/// then hangs the agent up while it waits. The cleanup was set after the mkdir once, and a test cut there kept the folder (1 run in 10).
#[test]
fn put_cut_right_after_its_folder_is_made_leaves_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let real = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join("mkdir"))
        .find(|p| p.is_file())
        .expect("a mkdir");
    for shell in shells() {
        let state = put_state(&format!("hup-{shell}"));
        let bin = state.join("bin");
        std::fs::create_dir_all(&bin).expect("mkdir");
        let shim = bin.join("mkdir");
        std::fs::write(
            &shim,
            format!(
                "#!/bin/sh\n'{}' \"$@\" || exit $?\ncase $1 in ????????????????) : > \"$HOME/shim-hup\"; kill -HUP $PPID; sleep 1 ;; esac\nexit 0\n",
                real.display()
            ),
        )
        .expect("shim");
        std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(
            &std::env::var_os("PATH").expect("PATH"),
        )))
        .expect("PATH");
        let mut o = Command::new(shell)
            .args([AGENT, "put", "10", "half"])
            .env_clear()
            .env("PATH", &path)
            .env("LC_ALL", "C.UTF-8")
            .env("HOME", &state)
            .env("XDG_STATE_HOME", &state)
            .current_dir(&state)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("agent");
        // the whole file on its input: an agent the HUP missed (ignored on entry: nohup, some wrappers) answers OK, or ERR cut, never nothing
        let _ = std::io::Write::write_all(&mut o.stdin.take().expect("stdin"), b"0123456789");
        let o = o.wait_with_output().expect("agent");
        assert_ne!(o.status.code(), Some(0), "{shell}");
        // the shim hung it up on the folder's mkdir (its mark), and the hang-up path prints nothing
        assert!(
            state.join("shim-hup").is_file(),
            "{shell}: the shim did not hang up"
        );
        assert_eq!(
            String::from_utf8_lossy(&o.stdout),
            "",
            "{shell}: the hang-up did not end it"
        );
        assert_eq!(
            put_folders(&state),
            Vec::<String>::new(),
            "{shell}: the cut one stayed"
        );
        std::fs::remove_dir_all(&state).expect("rm");
    }
}

/// The folder is checked before anything is written into it: a link to another folder, one open to others, or one under a folder others
/// may write, is refused and nothing is written there. The sweep removes only folders of its own name older than 7 days and the folder of a cut's `.part` older than a day: a
/// folder of 6 days, one of another name (with an old .part too, and one whose name holds newlines) and a link of its name (to a folder
/// elsewhere) stay, and the link's folder and what is beside the state folder are not touched.
#[test]
fn put_checks_its_folder_and_sweeps_only_its_own() {
    use std::os::unix::fs::PermissionsExt;
    let shell = "sh";
    let state = put_state("folder");
    let elsewhere = state.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("mkdir");
    std::fs::create_dir_all(state.join("daneel")).expect("mkdir");
    std::os::unix::fs::symlink(&elsewhere, state.join("daneel/files")).expect("link");
    assert_eq!(
        put_in(shell, &state, &["1", "a"], b"x"),
        (Some(1), "ERR bad_folder\n".into())
    );
    assert_eq!(
        std::fs::read_dir(&elsewhere).expect("dir").count(),
        0,
        "written through the link"
    );
    std::fs::remove_file(state.join("daneel/files")).expect("rm");
    let files = state.join("daneel/files");
    std::fs::create_dir_all(&files).expect("mkdir");
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    assert_eq!(
        put_in(shell, &state, &["1", "a"], b"x"),
        (Some(1), "ERR bad_folder\n".into())
    );
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    // the folder above it open to others: someone could put a link where files is between a check and the step into it (re-audit, HIGH)
    let daneel = state.join("daneel");
    for mode in [0o777, 0o1777, 0o720] {
        std::fs::set_permissions(&daneel, std::fs::Permissions::from_mode(mode)).expect("chmod");
        assert_eq!(
            put_in(shell, &state, &["1", "a"], b"x"),
            (Some(1), "ERR bad_folder\n".into()),
            "{mode:o}"
        );
    }
    std::fs::set_permissions(&daneel, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    assert_eq!(
        std::fs::read_dir(&files).expect("dir").count(),
        0,
        "written while refused"
    );
    let days = |n: u64| {
        let t = std::time::SystemTime::now() - std::time::Duration::from_secs(n * 86_400 + 3600);
        t.duration_since(std::time::UNIX_EPOCH)
            .expect("epoch")
            .as_secs()
    };
    let age = |p: &std::path::Path, d: u64| {
        let ok = Command::new("touch")
            .arg("-h")
            .arg("-d")
            .arg(format!("@{}", days(d)))
            .arg(p)
            .status()
            .expect("touch");
        assert!(ok.success());
    };
    let old = files.join("0123456789abcdef");
    let young = files.join("1123456789abcdef");
    let foreign = files.join("not-one-of-ours");
    let cut = files.join("2123456789abcdef");
    let link = files.join("3123456789abcdef");
    for d in [&old, &young, &foreign, &cut] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    std::fs::write(elsewhere.join("keep"), b"k").expect("write");
    std::os::unix::fs::symlink(&elsewhere, &link).expect("link");
    std::fs::write(cut.join(".part"), b"half").expect("write");
    age(&cut.join(".part"), 2);
    // a folder of another name with an old .part, and one named to split into others on a newline (audit, HIGH: a list of names made
    // rm -rf take Documents and .ssh of the folder the agent runs in): neither is its own, nothing of them or beside them goes
    let other_cut = files.join("someone-elses");
    let split = files.join("z\nDocuments\n.ssh");
    for d in [&other_cut, &split] {
        std::fs::create_dir_all(d).expect("mkdir");
        std::fs::write(d.join(".part"), b"half").expect("write");
        age(&d.join(".part"), 2);
    }
    for d in ["Documents", ".ssh"] {
        std::fs::create_dir_all(state.join(d)).expect("mkdir");
    }
    age(&old, 8);
    age(&young, 6);
    age(&foreign, 30);
    age(&link, 30);
    assert_eq!(put_in(shell, &state, &["1", "a"], b"x").0, Some(0));
    let left = put_folders(&state);
    assert!(
        !left.contains(&"0123456789abcdef".to_owned()),
        "an old folder of its own stayed: {left:?}"
    );
    assert!(
        !left.contains(&"2123456789abcdef".to_owned()),
        "a cut's folder stayed: {left:?}"
    );
    for d in ["Documents", ".ssh"] {
        assert!(state.join(d).is_dir(), "{d} beside the folder went");
    }
    for kept in [
        "1123456789abcdef",
        "not-one-of-ours",
        "3123456789abcdef",
        "someone-elses",
        "z\nDocuments\n.ssh",
    ] {
        assert!(left.contains(&kept.to_owned()), "{kept} went: {left:?}");
    }
    assert!(
        elsewhere.join("keep").exists(),
        "the sweep went through a link"
    );
    std::fs::remove_dir_all(&state).expect("rm");
}

/// The text a paste is given is checked before anything runs, in every shell: 1 byte to 16 KiB, no control byte but tab and newline
/// (a NUL too, which a command substitution would drop silently).
#[test]
fn paste_takes_only_a_text_of_its_shape() {
    let long = vec![b'a'; 16385];
    for shell in shells() {
        for (args, input, err) in [
            (&["paste", "1-1"][..], &b"a"[..], "bad_pane"),
            (&["paste", "1-1", "0", "x"], b"a", "bad_pane"),
            (&["paste", "x", "0"], b"a", "bad_server"),
            (&["paste", "1-1", "%0"], b"a", "bad_pane"),
            (&["paste", "1-1", "0"], b"", "bad_text"),
            (&["paste", "1-1", "0"], b"a\x1b[201~b", "bad_text"),
            (&["paste", "1-1", "0"], b"a\rb", "bad_text"),
            (&["paste", "1-1", "0"], b"a\x7f", "bad_text"),
            (&["paste", "1-1", "0"], b"a\0b", "bad_text"),
            (&["paste", "1-1", "0"], &long, "bad_text"),
        ] {
            assert_eq!(
                mark_in(shell, "/nonexistent/none", args, input),
                (Some(2), format!("ERR {err}\n")),
                "{shell} {args:?} {:?}",
                String::from_utf8_lossy(&input[..input.len().min(12)])
            );
        }
        // the longest text, a tab, a newline and UTF-8 pass the check (no server here: 22)
        // 16379 + tab + newline + é (2 bytes) + newline = 16384
        let mut most = vec![b'a'; 16379];
        most.extend_from_slice("\t\né".as_bytes());
        most.push(b'\n');
        assert_eq!(
            mark_in(shell, "/nonexistent/none", &["paste", "1-1", "0"], &most).0,
            Some(22),
            "{shell}"
        );
    }
}

/// `paste` puts the text into the prompt of an agent as one bracketed paste and sends nothing, only on that server and only where the
/// pane runs an agent with bracketed paste on and `@claude` idle or done; otherwise nothing is pasted, and no buffer is left either way.
#[test]
fn paste_goes_only_into_an_idle_agent_and_sends_nothing() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-paste");
    // an agent by its name: bash under the name claude (tmux shows argv[0]'s base name, measured on 3.8a), its tty raw, every byte it is given
    // written down; `exit` keeps bash from running the last command in its own place (it would show cat)
    let bin = s.root().join("paste-bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let bash = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join("bash"))
        .find(|p| p.exists())
        .expect("bash");
    std::os::unix::fs::symlink(&bash, bin.join("claude")).expect("symlink");
    std::os::unix::fs::symlink(&bash, bin.join("bwrap")).expect("symlink");
    let script = s.root().join("agent.sh");
    std::fs::write(
        &script,
        "stty raw -echo\n[ \"$1\" = on ] && printf '\\033[?2004h'\ncat -v >>\"$2\"\nexit\n",
    )
    .expect("script");
    // NAME on its PATH: claude, or bash itself (a program that turns bracketed paste on and is no agent, as a shell at its prompt)
    let agent = |name: &str, bp: &str, got: &str| {
        let got = s.root().join(got);
        let cmd = format!(
            "exec {} --norc {} {bp} {}",
            if name == "bash" {
                bash.clone()
            } else {
                bin.join(name)
            }
            .display(),
            script.display(),
            got.display()
        );
        let p = s.ok(&[
            "split-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "lab:0",
            &cmd,
        ]);
        let p = p.trim().to_owned();
        let want = format!("{name} {}", if bp == "on" { 1 } else { 0 });
        s.wait(
            &[
                "display-message",
                "-p",
                "-t",
                &p,
                "#{pane_current_command} #{bracket_paste_flag}",
            ],
            |o| o.trim() == want,
        );
        (p.trim_start_matches('%').to_owned(), got)
    };
    let (on, got) = agent("claude", "on", "got-on");
    let (off, got_off) = agent("claude", "off", "got-off");
    let (shell, got_shell) = agent("bash", "on", "got-shell");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let set = |pane: &str, state: &str| {
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{pane}"),
            "@claude",
            state,
        ]);
    };
    let no_buffer = || assert_eq!(s.ok(&["list-buffers", "-F", "#{buffer_name}"]), "");
    let read = |f: &std::path::Path| std::fs::read_to_string(f).unwrap_or_default();
    // another server's id, a pane that is not there
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", "1-1", &on], b"x"),
        (Some(20), String::new())
    );
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, "999"], b"x"),
        (Some(21), String::new())
    );
    no_buffer();
    // busy: working, asking, in error, or no state
    for state in ["working", "asks", "error"] {
        set(&on, state);
        assert_eq!(
            mark_in("sh", s.sock(), &["paste", id, &on], b"x"),
            (Some(0), "OK refused busy\n".into()),
            "{state}"
        );
    }
    s.ok(&["set-option", "-p", "-u", "-t", &format!("%{on}"), "@claude"]);
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &on], b"x"),
        (Some(0), "OK refused busy\n".into())
    );
    // idle, but no bracketed paste: a newline would run the line
    set(&off, "idle");
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &off], b"x"),
        (Some(0), "OK refused no_bracketed_paste\n".into())
    );
    // not an agent: a program of another name with bracketed paste on (a shell has it too, measured on 3.8a), whatever its state says
    set(&shell, "idle");
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &shell], b"x"),
        (Some(0), "OK refused not_agent\n".into())
    );
    // idle, but a role that holds is on for its session (`!NAME` in @daneel_roles): Daneel's own doors refuse it
    set(&on, "idle");
    let roles = |v: Option<&str>| {
        let t = format!("%{on}");
        match v {
            Some(v) => s.ok(&["set-option", "-p", "-t", &t, "@daneel_roles", v]),
            None => s.ok(&["set-option", "-pu", "-t", &t, "@daneel_roles"]),
        };
    };
    roles(Some("c:x%3+lead%5!paused"));
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &on], b"x"),
        (Some(0), "OK refused held\n".into())
    );
    roles(None);
    set(&on, "working");
    no_buffer();
    std::thread::sleep(std::time::Duration::from_millis(300)); // sleep: what was refused must not come late either; nothing to wait for
    assert_eq!(read(&got_shell), "");
    assert_eq!(
        read(&got),
        "",
        "nothing reached the agent while it was busy"
    );
    assert_eq!(read(&got_off), "");
    // idle: the text in one bracketed paste, its newline as a terminal's paste gives it (CR), and nothing after it (no Enter)
    set(&on, "idle");
    assert_eq!(
        mark_in(
            "sh",
            s.sock(),
            &["paste", id, &on],
            "hello\nwörld".as_bytes()
        ),
        (Some(0), "OK pasted\n".into())
    );
    no_buffer();
    let first = "^[[200~hello^Mw\u{f6}rld^[[201~";
    let cat_v = "^[[200~hello^MwM-CM-6rld^[[201~";
    s.wait(&["display-message", "-p", "x"], |_| read(&got) == cat_v);
    // done: pasted too, after the first
    set(&on, "done");
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &on], b"two"),
        (Some(0), "OK pasted\n".into())
    );
    let both = format!("{cat_v}^[[200~two^[[201~");
    s.wait(&["display-message", "-p", "x"], |_| read(&got) == both);
    // wait (the hook's idle_prompt: at its prompt): pasted too
    set(&on, "wait");
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &on], b"3"),
        (Some(0), "OK pasted\n".into())
    );
    let both = format!("{both}^[[200~3^[[201~");
    s.wait(&["display-message", "-p", "x"], |_| read(&got) == both);
    std::thread::sleep(std::time::Duration::from_millis(300)); // sleep: an Enter after the paste would come within it; none: nothing to wait for
    assert_eq!(read(&got), both, "nothing more came: no Enter ({first})");
    no_buffer();
    // input off (select-pane -d): nothing would reach it, so nothing is pasted
    s.ok(&["select-pane", "-d", "-t", &format!("%{on}")]);
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &on], b"x"),
        (Some(0), "OK refused busy\n".into())
    );
    s.ok(&["select-pane", "-e", "-t", &format!("%{on}")]);
    // bwrap runs anything (a sandboxed shell too): an agent only with a conversation id on the pane (audit)
    let (wrap, got_wrap) = agent("bwrap", "on", "got-wrap");
    set(&wrap, "idle");
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &wrap], b"x"),
        (Some(0), "OK refused not_agent\n".into())
    );
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{wrap}"),
        "@claude_session",
        "s1",
    ]);
    assert_eq!(
        mark_in("sh", s.sock(), &["paste", id, &wrap], b"in"),
        (Some(0), "OK pasted\n".into())
    );
    s.wait(&["display-message", "-p", "x"], |_| {
        read(&got_wrap) == "^[[200~in^[[201~"
    });
    no_buffer();
    // a dead pane (remain-on-exit) keeps its name and its bracket_paste_flag (measured on 3.8a): gone, and no buffer left with the text
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    // a window of its own: the first one has no room for another split at 80x24 ("no space for a new pane")
    let dead = s.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        &format!(
            "exec {} --norc -c \"printf '\\033[?2004h'; exit 0\"",
            bin.join("claude").display()
        ),
    ]);
    let dead = dead.trim().to_owned();
    s.wait(
        &[
            "display-message",
            "-p",
            "-t",
            &dead,
            "#{pane_dead} #{bracket_paste_flag}",
        ],
        |o| o.trim() == "1 1",
    );
    s.ok(&["set-option", "-p", "-t", &dead, "@claude", "idle"]);
    assert_eq!(
        mark_in(
            "sh",
            s.sock(),
            &["paste", id, dead.trim_start_matches('%')],
            b"x"
        ),
        (Some(21), String::new())
    );
    no_buffer();
}

/// `snapshot4`: snapshot3's P lines and the window's group after them (daneel-proto GROUP_FIELD), as the bar sets it on this machine; empty for
/// none. A control character in it becomes `%` in tmux; the view sessions (`_dnl_*`) are left out as for every snapshot, group or not; the
/// polling key may ask for it. Negative: snapshot3 says no group, and its lines keep their count.
#[test]
fn snapshot4_says_each_windows_group() {
    if !tmux_present() {
        return;
    }
    let s = start("snap4");
    s.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    for name in ["infra", "web", "loose"] {
        s.ok(&["new-window", "-d", "-t", "lab:", "-n", name, "sh"]);
    }
    s.ok(&[
        "set-option",
        "-w",
        "-t",
        "lab:infra",
        "@daneel_group",
        "ops",
    ]);
    s.ok(&[
        "set-option",
        "-w",
        "-t",
        "lab:web",
        "@daneel_group",
        "a\u{7}b",
    ]);
    s.ok(&["new-session", "-d", "-s", "_dnl_view", "sh"]);
    s.ok(&[
        "set-option",
        "-w",
        "-t",
        "_dnl_view:",
        "@daneel_group",
        "ops",
    ]);
    let rows = |out: &[u8]| -> Vec<(String, String, usize)> {
        let prefix = format!("P{NONCE}");
        String::from_utf8_lossy(out)
            .lines()
            .filter(|l| l.starts_with(&prefix))
            .map(|l| {
                let f: Vec<&str> = l.split('\u{1f}').collect();
                (f[5].to_owned(), f[f.len() - 1].to_owned(), f.len())
            })
            .collect()
    };
    for shell in shells() {
        let o = run(shell, s.sock(), &["snapshot4"], "C.UTF-8");
        assert!(o.status.success() && o.stderr.is_empty(), "{shell}: {o:?}");
        let got = rows(&o.stdout);
        // lab's first window, the three, and no line of the view session
        assert_eq!(got.len(), 4, "{shell}: {got:?}");
        for (name, group, n) in &got {
            assert_eq!(*n, 1 + daneel_proto::FIELDS.len() + 4, "{shell} {name}");
            let want = match name.as_str() {
                "infra" => "ops",
                // `%`, which the client's name rule refuses: a refused name stays refused elsewhere
                "web" => "a%b",
                _ => "",
            };
            assert_eq!(group, want, "{shell} {name}");
        }
        let r = read(&o.stdout).expect("parses");
        assert_eq!(r.rejected, 0, "{shell}");
        let g = |n: &str| {
            r.panes
                .iter()
                .find(|p| p.window_name == n)
                .and_then(|p| p.group.clone())
        };
        assert_eq!(
            (g("infra"), g("loose")),
            // said: a group, or none (empty); never "not said"
            (Some("ops".to_owned()), Some(String::new())),
            "{shell}"
        );
        // negative: snapshot3 says no group, its lines one field fewer
        let o3 = run(shell, s.sock(), &["snapshot3"], "C.UTF-8");
        let r3 = read(&o3.stdout).expect("parses");
        assert!(r3.panes.iter().all(|p| p.group.is_none()), "{shell}");
        assert!(
            rows(&o3.stdout)
                .iter()
                .all(|r| r.2 == 1 + daneel_proto::FIELDS.len() + 3),
            "{shell}"
        );
    }
}

/// `snapshot3`: snapshot2's P lines and one field more for a pane with a state and no agent's program in front (daneel-proto FRONT_ASKED):
/// 1 when what leads its terminal's foreground is alone in its process group, 0 when the group holds more (a wrapper's shell running the
/// agent as a child), `-` for the others. Measured on 3.8a, each case beside its opposite: the pane's shell idle or after Ctrl-Z, a nested
/// interactive shell idle or after Ctrl-Z, a program alone: 1; a wrapper typed, as the start command, or exec'd: 0; no state: `-`; without
/// ps every pane `-` (said nothing more than snapshot2); snapshot2 unchanged; the polling key may ask for it.
#[test]
fn snapshot3_tells_whether_what_is_in_front_is_alone() {
    if !tmux_present() {
        return;
    }
    let s = start("snap3");
    s.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    let wrap = s.root().join("wrap.sh");
    std::fs::write(&wrap, "#!/bin/sh\nsleep 1000\ntrue\n").expect("wrap");
    std::fs::set_permissions(&wrap, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    let wrap = wrap.to_str().expect("utf-8").to_owned();
    let cases = [
        ("own", "1"),
        ("typed", "0"),
        ("nested", "1"),
        ("nestedz", "1"),
        ("startwrap", "0"),
        ("execwrap", "0"),
        ("prog", "1"),
        ("ownz", "1"),
        ("leftover", "1"),
        ("nostate", "-"),
    ];
    for (name, _) in cases {
        let cmd = if name == "startwrap" {
            wrap.as_str()
        } else {
            "sh"
        };
        s.ok(&["new-window", "-d", "-t", "lab:", "-n", name, cmd]);
    }
    let w = |name: &str| format!("lab:{name}");
    // the args of a pane's process's children
    let ps_of = |name: &str| {
        let pid = s.ok(&["display-message", "-p", "-t", &w(name), "#{pane_pid}"]);
        let o = Command::new("ps")
            .args(["-o", "args=", "--ppid", pid.trim()])
            .output()
            .expect("ps");
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let screen = |name: &str| s.ok(&["capture-pane", "-p", "-t", &w(name)]);
    s.press_when(&w("typed"), "$", &["-l", "sh -c 'sleep 1000; true'\r"]);
    s.press_when(&w("nested"), "$", &["-l", "sh -i\r"]);
    s.press_when(&w("nestedz"), "$", &["-l", "sh -i\r"]);
    s.press_when(&w("execwrap"), "$", &["-l", &format!("exec {wrap}\r")]);
    s.press_when(&w("prog"), "$", &["-l", "sleep 1000\r"]);
    s.press_when(&w("ownz"), "$", &["-l", "sleep 1000\r"]);
    // a process left in the shell's own group by a command substitution (job control off there): another's child, reparented (audit)
    s.press_when(
        &w("leftover"),
        "$",
        &["-l", ": $(sleep 1000 >/dev/null 2>&1 &)\r"],
    );
    // nested: a shell under the pane's, at its own prompt (two prompts on the screen)
    for name in ["nested", "nestedz"] {
        daneel_lab::until(
            "the nested shell's prompt",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let t = screen(name);
                if ps_of(name).contains("sh -i") && t.matches('$').count() >= 2 {
                    Ok(())
                } else {
                    Err(t)
                }
            },
        );
    }
    s.press_when(&w("nestedz"), "$ sh -i", &["-l", "sleep 1000\r"]);
    // stopped: Ctrl-Z once sleep runs, then the shell says so
    for name in ["nestedz", "ownz"] {
        daneel_lab::until(
            "sleep in front",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let c = s.ok(&[
                    "display-message",
                    "-p",
                    "-t",
                    &w(name),
                    "#{pane_current_command}",
                ]);
                if c.trim() == "sleep" { Ok(()) } else { Err(c) }
            },
        );
        s.press_when(&w(name), "sleep 1000", &["C-z"]);
        s.wait(&["capture-pane", "-p", "-t", &w(name)], |t| {
            t.contains("Stopped")
        });
    }
    // the wrappers' sleep under their shell
    for name in ["typed", "startwrap", "execwrap"] {
        daneel_lab::until(
            "the wrapper's child",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let k = if name == "typed" {
                    // the wrapper sh is the pane's shell's child; its sleep under it
                    let pid = s.ok(&["display-message", "-p", "-t", &w(name), "#{pane_pid}"]);
                    let o = Command::new("ps")
                        .args(["-o", "pid=,args=", "--ppid", pid.trim()])
                        .output()
                        .expect("ps");
                    let out = String::from_utf8_lossy(&o.stdout).into_owned();
                    out.lines()
                        .filter(|l| l.contains("sleep 1000; true"))
                        .filter_map(|l| l.split_whitespace().next().map(str::to_owned))
                        .map(|p| {
                            let o = Command::new("ps")
                                .args(["-o", "args=", "--ppid", &p])
                                .output()
                                .expect("ps");
                            String::from_utf8_lossy(&o.stdout).into_owned()
                        })
                        .collect::<String>()
                } else {
                    ps_of(name)
                };
                if k.contains("sleep 1000") {
                    Ok(())
                } else {
                    Err(k)
                }
            },
        );
    }
    s.wait(
        &[
            "display-message",
            "-p",
            "-t",
            &w("prog"),
            "#{pane_current_command}",
        ],
        |o| o.trim() == "sleep",
    );
    // the leftover sleep in the pane's shell's group, its parent gone
    let shell = s.ok(&["display-message", "-p", "-t", &w("leftover"), "#{pane_pid}"]);
    daneel_lab::until(
        "a sleep left in the shell's group",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let o = Command::new("ps")
                .args(["-A", "-o", "pgid=,ppid=,args="])
                .output()
                .expect("ps");
            let out = String::from_utf8_lossy(&o.stdout).into_owned();
            let left = out.lines().any(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                f.len() >= 4
                    && f[0] == shell.trim()
                    && f[1] != shell.trim()
                    && f[2] == "sleep"
                    && f[3] == "1000"
            });
            if left { Ok(()) } else { Err(out) }
        },
    );
    for (name, _) in cases {
        if name != "nostate" {
            s.ok(&["set-option", "-p", "-t", &w(name), "@claude", "ask"]);
        }
    }
    let flags = |out: &[u8]| -> Vec<(String, String, usize)> {
        let prefix = format!("P{NONCE}");
        String::from_utf8_lossy(out)
            .lines()
            .filter(|l| l.starts_with(&prefix))
            .map(|l| {
                let f: Vec<&str> = l.split('\u{1f}').collect();
                (f[5].to_owned(), f[f.len() - 1].to_owned(), f.len())
            })
            .collect()
    };
    let want = |name: &str| cases.iter().find(|c| c.0 == name).map_or("-", |c| c.1);
    for shell in shells() {
        let o = run(shell, s.sock(), &["snapshot3"], "C.UTF-8");
        assert!(o.status.success() && o.stderr.is_empty(), "{shell}: {o:?}");
        let rows = flags(&o.stdout);
        assert_eq!(rows.len(), 1 + cases.len(), "{shell}: {o:?}");
        for (name, flag, n) in &rows {
            assert_eq!(*n, 1 + daneel_proto::FIELDS.len() + 3, "{shell} {name}");
            assert_eq!(flag.as_str(), want(name), "{shell} {name}");
        }
        // the parser reads them: `-` is not said
        let r = read(&o.stdout).expect("parses");
        assert_eq!(r.rejected, 0, "{shell}");
        assert_eq!(
            r.panes
                .iter()
                .filter(|p| p.front_alone == Some(false))
                .count(),
            3,
            "{shell}"
        );
        // snapshot2 as before: two fields more, not three
        let o2 = run(shell, s.sock(), &["snapshot2"], "C.UTF-8");
        assert!(
            flags(&o2.stdout)
                .iter()
                .all(|r| r.2 == 1 + daneel_proto::FIELDS.len() + 2),
            "{shell}: {o2:?}"
        );
        // without ps, every other tool there: nothing more is said, every pane `-`
        let found = |p: &str| {
            let o = Command::new("sh")
                .args(["-c", &format!("command -v {p}")])
                .output()
                .expect("sh");
            String::from_utf8_lossy(&o.stdout).trim().to_owned()
        };
        let bin = s.root().join(format!("nops-{shell}"));
        std::fs::create_dir_all(&bin).expect("bin");
        for p in [shell, "tmux", "mktemp", "cat", "rm", "tr", "awk", "timeout"] {
            let _ = std::os::unix::fs::symlink(found(p), bin.join(p));
        }
        let bare = Command::new(bin.join(shell))
            .args([AGENT, "snapshot3", NONCE])
            .env_clear()
            .env("PATH", &bin)
            .env("LC_ALL", "C.UTF-8")
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .env("HOME", home_of(s.sock()))
            .output()
            .expect("spawn agent");
        let rows = flags(&bare.stdout);
        assert!(
            rows.len() == 1 + cases.len() && rows.iter().all(|r| r.1 == "-"),
            "{shell}: {bare:?}"
        );
    }
    // the polling key may ask for it, and is told the same
    let forced = Command::new("sh")
        .args([AGENT, "forced", s.sock()])
        .env(
            "SSH_ORIGINAL_COMMAND",
            format!("daneel-agent snapshot3 {NONCE}"),
        )
        .output()
        .expect("spawn agent");
    assert!(forced.status.success(), "{forced:?}");
    let rows = flags(&forced.stdout);
    assert_eq!(rows.len(), 1 + cases.len(), "{forced:?}");
    for (name, flag, _) in &rows {
        assert_eq!(flag.as_str(), want(name), "forced {name}");
    }
}

/// `snapshot2`: the P lines of `snapshot` and two fields more, the pane's death and whether its start command names an agent (a 0 or a 1, never the
/// command's text). Cases measured on 3.8a; each has its negative beside it. The polling key may ask for it.
#[test]
fn snapshot2_tells_dead_panes_and_agents_in_the_start_command() {
    if !tmux_present() {
        return;
    }
    let s = start("snap2");
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    s.ok(&["rename-window", "-t", "lab:0", "plain"]);
    // (window, start command, dead, flag): the agent is a path that cannot exist, so those panes end at once and stay, dead; never a bare
    // `claude`: a developer's PATH has the real one, and a lab pane ran it (first run of this test)
    let cases = [
        (
            "wrap",
            "sh -c '/nonexistent/claude; exec sleep 1000'",
            "0",
            "1",
        ),
        ("gone", "true", "1", "0"),
        ("agent", "/nonexistent/claude --resume x", "1", "1"),
        ("path", "/opt/x/claude", "1", "1"),
        ("alike", "sh -c 'exec sleep 1000' claude-x", "0", "0"),
        // the agent's word after a newline or a tab (tmux writes them \n, \t), after a quote, in `#{…}`, and the other two names; as words
        // a shell assigns, never runs
        ("nl", "sh -c ':\nclaude=1; exec sleep 1000'", "0", "1"),
        ("tab", "sh -c ':\tclaude=1; exec sleep 1000'", "0", "1"),
        ("quote", "sh -c 'x=\"claude\"; exec sleep 1000'", "0", "1"),
        ("fmt", "sh -c 'x=\"#{claude}\"; exec sleep 1000'", "0", "1"),
        ("bwrap", "sh -c 'bwrap=1; exec sleep 1000'", "0", "1"),
        ("oc", "sh -c 'opencode=1; exec sleep 1000'", "0", "1"),
        ("inword", "sh -c 'x=myclaude; exec sleep 1000'", "0", "0"),
    ];
    for (name, cmd, _, _) in cases {
        s.ok(&["new-window", "-d", "-t", "lab:", "-n", name, cmd]);
    }
    s.wait(
        &["list-panes", "-a", "-F", "#{window_name}=#{pane_dead}"],
        |o| {
            ["gone=1", "agent=1", "path=1"]
                .iter()
                .all(|w| o.lines().any(|l| l == *w))
        },
    );
    let want = |name: &str| -> (&str, &str) {
        if name == "plain" {
            return ("0", "0");
        }
        let c = cases.iter().find(|c| c.0 == name).expect("a case");
        (c.2, c.3)
    };
    let tail = |out: &[u8]| -> Vec<(String, String, String, usize)> {
        let prefix = format!("P{NONCE}");
        String::from_utf8_lossy(out)
            .lines()
            .filter(|l| l.starts_with(&prefix))
            .map(|l| {
                let f: Vec<&str> = l.split('\u{1f}').collect();
                (
                    f[5].to_owned(),
                    f[f.len() - 2].to_owned(),
                    f[f.len() - 1].to_owned(),
                    f.len(),
                )
            })
            .collect()
    };
    for shell in shells() {
        for locale in ["C", "C.UTF-8"] {
            let o = run(shell, s.sock(), &["snapshot2"], locale);
            assert!(
                o.status.success() && o.stderr.is_empty(),
                "{shell} {locale}: {o:?}"
            );
            let rows = tail(&o.stdout);
            assert_eq!(rows.len(), 1 + cases.len(), "{shell} {locale}: {o:?}");
            for (name, dead, flag, n) in &rows {
                assert_eq!(
                    *n,
                    1 + daneel_proto::FIELDS.len() + 2,
                    "{shell} {locale} {name}"
                );
                assert_eq!(
                    (dead.as_str(), flag.as_str()),
                    want(name),
                    "{shell} {locale} {name}"
                );
            }
            // the old verb is unchanged for an old client: the same panes, the parser's field count
            let old = run(shell, s.sock(), &["snapshot"], locale);
            assert_eq!(
                read(&old.stdout).map(|r| r.panes.len()),
                Ok(1 + cases.len()),
                "{shell} {locale}"
            );
        }
        let forced = Command::new(shell)
            .args([AGENT, "forced", s.sock()])
            .env(
                "SSH_ORIGINAL_COMMAND",
                format!("daneel-agent snapshot2 {NONCE}"),
            )
            .output()
            .expect("spawn agent");
        assert!(forced.status.success(), "{shell}: {forced:?}");
        assert_eq!(
            tail(&forced.stdout).len(),
            1 + cases.len(),
            "{shell}: {forced:?}"
        );
    }
}

/// `usage2` is `usage` and the plan's limits line from the same folder, in every shell, over the forced key too: sent only while written
/// within the last 30 minutes and not ahead, of its own alphabet and at most 80 bytes, from a plain file; `usage` never sends it.
#[test]
fn usage2_sends_a_fresh_limits_line_and_nothing_else() {
    let line = "5h 12 1767000000 7d 81.5 1767400000";
    for shell in shells() {
        let home = std::env::temp_dir().join(format!("dt-lim-{shell}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let folder = home.join("st/daneel");
        std::fs::create_dir_all(&folder).expect("mkdir");
        let file = folder.join("limits");
        let run = |verb: &str, forced: bool| {
            let mut c = Command::new(shell);
            c.arg(AGENT)
                .env_clear()
                .env("PATH", std::env::var_os("PATH").expect("PATH"))
                .env("HOME", &home)
                .env("XDG_STATE_HOME", home.join("st"));
            if forced {
                c.arg("forced")
                    .env("SSH_ORIGINAL_COMMAND", format!("daneel-agent {verb} n1"));
            } else {
                c.args([verb, "n1"]);
            }
            let o = c.output().expect("spawn agent");
            assert_eq!(o.status.code(), Some(0), "{shell} {verb}: {o:?}");
            let r = daneel_proto::parse(&o.stdout, "n1").expect("parses");
            assert_eq!(r.rejected, 0, "{shell} {verb}");
            r.limits
        };
        let aged = |text: &str, secs_ago: i64| {
            std::fs::write(&file, text).expect("write");
            let at = std::time::SystemTime::now()
                .checked_sub(std::time::Duration::from_secs(secs_ago.max(0) as u64))
                .and_then(|t| {
                    t.checked_add(std::time::Duration::from_secs((-secs_ago).max(0) as u64))
                })
                .expect("time");
            std::fs::File::options()
                .write(true)
                .open(&file)
                .and_then(|f| f.set_modified(at))
                .expect("mtime");
        };
        assert_eq!(run("usage2", false), None, "{shell}: no file");
        aged(&format!("{line}\n"), 0);
        assert_eq!(run("usage2", false), Some(line.to_owned()), "{shell}");
        assert_eq!(
            run("usage2", true),
            Some(line.to_owned()),
            "{shell}: over the forced key"
        );
        assert_eq!(run("usage", false), None, "{shell}: usage never sends it");
        aged(&format!("{line}\n"), 28 * 60);
        assert_eq!(
            run("usage2", false),
            Some(line.to_owned()),
            "{shell}: 28 minutes"
        );
        aged(&format!("{line}\n"), 31 * 60);
        assert_eq!(run("usage2", false), None, "{shell}: 31 minutes");
        aged(&format!("{line}\n"), -3600);
        assert_eq!(run("usage2", false), None, "{shell}: an hour ahead");
        aged(line, 0);
        assert_eq!(
            run("usage2", false),
            Some(line.to_owned()),
            "{shell}: no newline at the end"
        );
        for bad in [
            "5h 12 x 7d 1 2\n",
            "5H 12 1\n",
            "5h 12 1767000000\u{1b}[31m\n",
            "\n",
        ] {
            aged(bad, 0);
            assert_eq!(run("usage2", false), None, "{shell}: {bad:?}");
        }
        aged(&format!("{}\n", "1".repeat(81)), 0);
        assert_eq!(run("usage2", false), None, "{shell}: 81 bytes");
        aged(&format!("{}\n", "1".repeat(80)), 0);
        assert_eq!(
            run("usage2", false),
            Some("1".repeat(80)),
            "{shell}: 80 bytes"
        );
        // a link to a good file is not read
        let real = home.join("real");
        std::fs::write(&real, format!("{line}\n")).expect("write");
        std::fs::remove_file(&file).expect("rm");
        std::os::unix::fs::symlink(&real, &file).expect("link");
        assert_eq!(run("usage2", false), None, "{shell}: a link");
        std::fs::remove_file(&file).expect("rm");
        // a good line in a large file: not read (find's -size: the line alone would pass)
        aged(&format!("{line}\n{}\n", "1".repeat(2000)), 0);
        assert_eq!(run("usage2", false), None, "{shell}: a file of 2 KB");
        // a relative XDG_STATE_HOME and no HOME: no folder, though `st/daneel/limits` from here is a good file (a relative path would read it)
        aged(&format!("{line}\n"), 0);
        let o = Command::new(shell)
            .args([AGENT, "usage2", "n1"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .env("XDG_STATE_HOME", "st")
            .current_dir(&home)
            .output()
            .expect("spawn agent");
        let r = daneel_proto::parse(&o.stdout, "n1").expect("parses");
        assert_eq!(r.limits, None, "{shell}: no folder");
        // a FIFO in its place is never opened: the answer comes, at once
        std::fs::remove_file(&file).expect("rm");
        let mk = Command::new("mkfifo").arg(&file).status().expect("mkfifo");
        assert!(mk.success(), "{shell}: mkfifo");
        let mut c = Command::new(shell)
            .args([AGENT, "usage2", "n1"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .env("XDG_STATE_HOME", home.join("st"))
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn agent");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while c.try_wait().expect("wait").is_none() {
            if std::time::Instant::now() > until {
                let _ = c.kill();
                let _ = c.wait();
                panic!("{shell}: a FIFO held the agent");
            }
            std::thread::sleep(std::time::Duration::from_millis(20)); // sleep: a bounded wait for the child's end
        }
        let o = c.wait_with_output().expect("output");
        let r = daneel_proto::parse(&o.stdout, "n1").expect("parses");
        assert_eq!(r.limits, None, "{shell}: a FIFO");
        let _ = std::fs::remove_dir_all(&home);
    }
}

/// `usage` says this machine's use per Claude session from its Daneel service's state file, in every shell, over the forced key too: the
/// minutes of the last 3 and 24 hours to now (an old one, one ahead of now left out), a session that is no lowercase UUID and a pair that is
/// no two numbers left out; the edges as the client counts them, the newest 512, an idle machine's old file read, HOME alone as sshd gives it;
/// nothing from one of another layout, a link, or none; a bad nonce refused.
#[test]
fn usage_says_each_sessions_use_from_the_services_file() {
    const A: &str = "3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const B: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let m = now / 60;
    for shell in shells() {
        let home = std::env::temp_dir().join(format!("dt-usage-{shell}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let folder = home.join("st/daneel");
        std::fs::create_dir_all(&folder).expect("mkdir");
        let file = folder.join("usage");
        let run = |forced: bool| {
            let mut c = Command::new(shell);
            c.arg(AGENT)
                .env_clear()
                .env("PATH", std::env::var_os("PATH").expect("PATH"))
                .env("HOME", &home)
                .env("XDG_STATE_HOME", home.join("st"));
            if forced {
                c.arg("forced")
                    .env("SSH_ORIGINAL_COMMAND", "daneel-agent usage n1");
            } else {
                c.args(["usage", "n1"]);
            }
            let o = c.output().expect("spawn agent");
            assert_eq!(o.status.code(), Some(0), "{shell}");
            let r = daneel_proto::parse(&o.stdout, "n1").expect("parses");
            assert!(r.server.is_none() && r.panes.is_empty(), "{shell}");
            r.usage
                .into_iter()
                .map(|u| (u.session, u.h3, u.h24))
                .collect::<Vec<_>>()
        };
        std::fs::write(
            &file,
            format!(
                "daneel-usage 1 {now}\nf 1 2 3\ns {A} {}:100,{}:50,{}:7,{}:999\ns {B} {}:5\ns BAD-{A} {m}:1\ns {B} x:1,{m}:2a\ni 00 {A} 1 1\n",
                m - 10,
                m - 200,
                m - 2000,
                m + 5,
                m - 1
            ),
        )
        .expect("write");
        let want = vec![(A.to_owned(), 100, 150), (B.to_owned(), 5, 5)];
        assert_eq!(run(false), want, "{shell}");
        assert_eq!(run(true), want, "{shell}: over the forced key");
        std::fs::write(&file, format!("daneel-usage 2 {now}\ns {A} {m}:1\n")).expect("write");
        assert_eq!(run(false), vec![], "{shell}: another layout");
        // a link to a good file is not read
        let real = home.join("real");
        std::fs::write(&real, format!("daneel-usage 1 {now}\ns {A} {m}:1\n")).expect("write");
        std::fs::remove_file(&file).expect("rm");
        std::os::unix::fs::symlink(&real, &file).expect("link");
        assert_eq!(run(false), vec![], "{shell}: a link");
        std::fs::remove_file(&file).expect("rm");
        assert_eq!(run(false), vec![], "{shell}: no file");
        // the negative: the same good file read again says its numbers
        std::fs::rename(&real, &file).expect("mv");
        assert_eq!(run(false), vec![(A.to_owned(), 1, 1)], "{shell}");
        // not refused for its age: an idle machine's service saves nothing new while its windows still hold use
        std::fs::write(
            &file,
            format!("daneel-usage 1 {}\ns {A} {}:1\n", now - 7200, m - 30),
        )
        .expect("write");
        assert_eq!(
            run(false),
            vec![(A.to_owned(), 1, 1)],
            "{shell}: an idle machine's file"
        );
        // the windows' edges, both ends in and nothing past now, as the client's shares count them; a minute boundary may pass between
        // writing and reading: either minute's answer is right
        let edges = |now: u64| {
            let (m, m3, m24) = (now / 60, (now - 10_800) / 60, (now - 86_400) / 60);
            format!(
                "s {A} {}:1,{}:1000,{m3}:10,{}:100000,{m}:1000000,{}:7\n",
                m24,
                m24 - 1,
                m3 - 1,
                m + 1
            )
        };
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_secs();
        std::fs::write(&file, format!("daneel-usage 1 {t}\n{}", edges(t))).expect("write");
        let got = run(false);
        let after = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_secs();
        if after / 60 == t / 60 {
            // no boundary passed: exactly this minute's answer (a window shifted a minute late gives the next one)
            assert_eq!(got, vec![(A.to_owned(), 1_000_010, 1_100_011)], "{shell}");
        }
        // the minute the file was written, or the next (each edge moves with it)
        assert!(
            got == vec![(A.to_owned(), 1_000_010, 1_100_011)]
                || got == vec![(A.to_owned(), 1_000_007, 1_100_017)],
            "{shell}: {got:?}"
        );
        // the newest 512 sessions, in the file's order (first seen first)
        let many: String = (0..515u32)
            .map(|i| format!("s 00000000-0000-0000-0000-{i:012x} {m}:1\n"))
            .collect();
        std::fs::write(&file, format!("daneel-usage 1 {now}\n{many}")).expect("write");
        let got = run(false);
        assert_eq!(got.len(), 512, "{shell}");
        assert_eq!(got[0].0, "00000000-0000-0000-0000-000000000003", "{shell}");
        assert_eq!(
            got[511].0, "00000000-0000-0000-0000-000000000202",
            "{shell}"
        );
        // as sshd gives it: HOME alone, and a relative XDG_STATE_HOME falls back to HOME's
        let home_state = home.join(".local/state/daneel");
        std::fs::create_dir_all(&home_state).expect("mkdir");
        std::fs::write(
            home_state.join("usage"),
            format!("daneel-usage 1 {now}\ns {B} {m}:3\n"),
        )
        .expect("write");
        for xdg in [None, Some("rel/state")] {
            let mut c = Command::new(shell);
            c.arg(AGENT)
                .arg("forced")
                .env_clear()
                .env("PATH", std::env::var_os("PATH").expect("PATH"))
                .env("HOME", &home)
                .env("SSH_ORIGINAL_COMMAND", "daneel-agent usage n1");
            if let Some(x) = xdg {
                c.env("XDG_STATE_HOME", x);
            }
            let o = c.output().expect("spawn agent");
            let r = daneel_proto::parse(&o.stdout, "n1").expect("parses");
            assert_eq!(
                r.usage
                    .iter()
                    .map(|u| (u.session.as_str(), u.h24))
                    .collect::<Vec<_>>(),
                [(B, 3)],
                "{shell}: {xdg:?}"
            );
        }
        // 64 characters is a nonce; another shape or past 64 is refused
        let o = Command::new(shell)
            .arg(AGENT)
            .args(["usage", &"a".repeat(64)])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .env("HOME", &home)
            .output()
            .expect("spawn agent");
        assert!(
            daneel_proto::parse(&o.stdout, &"a".repeat(64)).is_ok(),
            "{shell}"
        );
        for bad in ["A", "a;b", &"a".repeat(65)] {
            let o = Command::new(shell)
                .arg(AGENT)
                .args(["usage", bad])
                .env_clear()
                .env("PATH", std::env::var_os("PATH").expect("PATH"))
                .env("HOME", &home)
                .output()
                .expect("spawn agent");
            assert_eq!(
                String::from_utf8_lossy(&o.stdout),
                "ERR bad_nonce\n",
                "{shell}: {bad}"
            );
        }
        std::fs::remove_dir_all(&home).expect("rm");
    }
}

/// `snapshot5`: an asking pane's question from `@claude_q`, control characters as blanks (no line of its own, no escape), tmux format text as it
/// is, at most 120 characters; nothing for a pane that does not ask (a question its hook left behind), nothing from `snapshot4`.
#[test]
fn an_asking_panes_question_comes_with_snapshot5() {
    if !tmux_present() {
        return;
    }
    let s = start("question");
    s.ok(&["new-window", "-t", "lab:"]);
    settle(&s);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:0",
        "@claude",
        "blocked:permission",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:0",
        "@claude_q",
        "  Allow Bash:\u{7} rm\u{1b}[31m -rf\nP\u{1f}x build? #[fg=red]#{pid} ",
    ]);
    s.ok(&["set-option", "-p", "-t", "lab:1", "@claude", "busy"]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:1",
        "@claude_q",
        "left behind",
    ]);
    let ask = |verb: &str| {
        let mut all = Vec::new();
        for shell in shells() {
            for locale in ["C", "C.UTF-8"] {
                let o = run(shell, s.sock(), &[verb], locale);
                assert!(
                    o.status.success() && o.stderr.is_empty(),
                    "{shell} {locale}: {o:?}"
                );
                assert_eq!(
                    o.stdout.iter().filter(|b| **b == b'\n').count(),
                    4,
                    "header, two panes, END: {o:?}"
                );
                let r = read(&o.stdout).unwrap_or_else(|e| panic!("{shell} {locale}: {e}: {o:?}"));
                assert_eq!(r.rejected, 0, "{r:#?}");
                all.push(
                    r.panes
                        .iter()
                        .map(|p| p.question.clone())
                        .collect::<Vec<_>>(),
                );
            }
        }
        all.dedup();
        assert_eq!(all.len(), 1, "every shell and locale the same: {all:?}");
        all.remove(0)
    };
    assert_eq!(
        ask("snapshot5"),
        [
            Some("Allow Bash:  rm [31m -rf P x build? #[fg=red]#{pid}".to_owned()),
            None
        ]
    );
    assert_eq!(ask("snapshot4"), [None, None]);
    s.ok(&["set-option", "-p", "-t", "lab:0", "@claude", "ask"]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:0",
        "@claude_q",
        &"y".repeat(300),
    ]);
    // one long word, cut: nothing whole is left of it
    assert_eq!(ask("snapshot5"), [None, None]);
    // cut at 120 cells: the word at the cut goes (it may be half a token), and the client knows of a cut under 120 characters too; one that
    // fits is whole
    for (q, shown) in [
        (format!("{}token", "ab ".repeat(39)), "ab ".repeat(39)),
        (
            format!("{}yes", "ab ".repeat(38)),
            format!("{}yes", "ab ".repeat(38)),
        ),
        (
            format!("{} \u{53ef}\u{53ef}half", "\u{8a31}".repeat(58)),
            "\u{8a31}".repeat(58),
        ),
        (
            format!("{} \u{53ef}", "\u{8a31}".repeat(58)),
            format!("{} \u{53ef}", "\u{8a31}".repeat(58)),
        ),
    ] {
        s.ok(&["set-option", "-p", "-t", "lab:0", "@claude_q", &q]);
        assert_eq!(ask("snapshot5"), [Some(shown.trim_end().to_owned()), None]);
    }
    // a pane that no longer asks: its question is not sent, whatever the option still holds
    s.ok(&["set-option", "-p", "-t", "lab:0", "@claude", "done"]);
    assert_eq!(ask("snapshot5"), [None, None]);
}

/// The verbs a person starts end on a frozen server too, within the agent's time limit and a little: a tmux whose server is stopped keeps a
/// killed client's stdout open (tests/tmux_facts.rs), so a `$(tmux …)` read of it never ended, and the person's action hung for good.
#[test]
fn a_frozen_server_holds_up_no_verb_a_person_starts() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("frozen2");
    s.ok(&["set-option", "-p", "-t", "lab:0", "@claude", "done"]);
    let server = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim_start_matches('%');
    let window = s.ok(&["display-message", "-p", "-t", "lab:0", "#{window_id}"]);
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let kill = |sig: &str| {
        let st = Command::new("kill").args([sig, &pid]).status();
        assert!(st.expect("spawn kill").success());
    };
    let home = home_of(s.sock());
    let verbs: Vec<Vec<String>> = [
        vec!["seen", &server, pane],
        vec!["unseen", &server, pane, "sleep"],
        vec!["rename", &server, pane, "a-name"],
        vec!["retitle", &server, pane, "a-title"],
        vec!["unrename", &server, pane, &window, "left", "old", "on"],
        vec!["close", &server, "_dnl_1"],
        // history is left out: its limit is 50 s on purpose (a whole history over a slow link), so it ends, only later than this bound
        vec![
            "new",
            &server,
            home.to_str().expect("utf-8"),
            "shell",
            "n",
            NONCE,
        ],
        vec!["paste", &server, pane],
        vec!["group", &server, "set", pane],
        vec!["group", &server, "clear", pane],
        vec!["end-agent", &server, pane, SID, "nonce0001", "2"],
        vec!["close-moved", &server, pane, SID, "nonce0001"],
        vec!["unmark-moved", &server, pane, "nonce0001"],
        vec!["move-works", &server, pane, SID],
    ]
    .into_iter()
    .map(|v| v.into_iter().map(str::to_owned).collect())
    .collect();
    let out = s.root().join("out2");
    let mut slow = Vec::new();
    for v in &verbs {
        kill("-STOP");
        let t = std::time::Instant::now();
        // To a file and with a bound of its own: a hung verb must fail this test, not hang it.
        let st = Command::new("timeout")
            .args(["-s", "KILL", "10", "sh", AGENT])
            .args(v)
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .env("DANEEL_TMUX_TIMEOUT", "0.3")
            .env("HOME", &home)
            .env_remove("TMUX")
            .stdin(std::process::Stdio::piped())
            .stdout(std::fs::File::create(&out).expect("create"))
            .stderr(std::process::Stdio::null())
            .spawn()
            .and_then(|mut c| {
                if let Some(mut i) = c.stdin.take() {
                    use std::io::Write;
                    let _ = i.write_all(b"hello\n");
                }
                c.wait()
            });
        let took = t.elapsed();
        kill("-CONT");
        let st = st.expect("spawn agent");
        // each must have reached tmux and given up on it: an answer before that (a refused argument) would test nothing (audit). close
        // says no_server: an empty answer is a server that is not there, for it (close_on).
        let said = std::fs::read_to_string(&out).unwrap_or_default();
        let want = if v[0] == "close" {
            "ERR no_server"
        } else {
            "ERR tmux_timeout"
        };
        if took >= std::time::Duration::from_secs(5)
            || st.code() == Some(137)
            || !said.starts_with(want)
        {
            slow.push(format!("{} {took:?} {st:?} {said:?}", v[0]));
        }
    }
    assert!(slow.is_empty(), "held up by a frozen server: {slow:#?}");
}

/// A server that stops after `group` listed its windows may take the set once it runs again: said as a timeout, never `GONE` or `OK`.
#[test]
fn a_server_frozen_between_groups_calls_is_a_timeout() {
    use std::os::unix::fs::PermissionsExt;
    if !tmux_present() {
        return;
    }
    let s = Server::start("frozen3");
    let server = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let bin = s.root().join("bin3");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let real = which("tmux").expect("tmux");
    let stub = bin.join("tmux");
    std::fs::write(
        &stub,
        format!(
            "#!/bin/sh\ncase \"$*\" in *set-option*) kill -STOP {pid} ;; esac\nexec '{}' \"$@\"\n",
            real.display()
        ),
    )
    .expect("write");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").expect("PATH"));
    for op in ["set", "clear"] {
        let out = s.root().join("out3");
        let st = Command::new("timeout")
            .args(["-s", "KILL", "20", "sh", AGENT, "group", &server, op])
            .arg(pane.trim_start_matches('%'))
            .env("PATH", &path)
            .env("DANEEL_TMUX_SOCKET", s.sock())
            .env("DANEEL_TMUX_TIMEOUT", "0.3")
            .env_remove("TMUX")
            .stdin(std::process::Stdio::piped())
            .stdout(std::fs::File::create(&out).expect("create"))
            .stderr(std::process::Stdio::null())
            .spawn()
            .and_then(|mut c| {
                if let Some(mut i) = c.stdin.take() {
                    use std::io::Write;
                    let _ = i.write_all(b"ops\n");
                }
                c.wait()
            });
        let cont = Command::new("kill").args(["-CONT", &pid]).status();
        assert!(cont.expect("spawn kill").success());
        let said = std::fs::read_to_string(&out).unwrap_or_default();
        assert_eq!(said.trim(), "ERR tmux_timeout", "{op}: {st:?}");
    }
}

/// A Claude folder in a home of its own; conversations are written into it, a higher number the newer file.
struct Transcripts(std::path::PathBuf);

impl Transcripts {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("dt-find-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".claude/projects")).expect("mkdir");
        Transcripts(dir)
    }

    fn id(i: u32) -> String {
        format!("{i:08x}-9b3d-4e5f-a6b7-c8d9e0f1a2b3")
    }

    fn file(&self, project: &str, i: u32) -> std::path::PathBuf {
        self.0
            .join(".claude/projects")
            .join(project)
            .join(format!("{}.jsonl", Self::id(i)))
    }

    fn write(&self, project: &str, i: u32, lines: &[&str]) {
        let f = self.file(project, i);
        std::fs::create_dir_all(f.parent().expect("parent")).expect("mkdir");
        std::fs::write(&f, lines.join("\n") + "\n").expect("write");
        let at =
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + u64::from(i));
        std::fs::File::options()
            .write(true)
            .open(&f)
            .and_then(|o| o.set_modified(at))
            .expect("mtime");
    }

    /// The agent's `find` with these words on stdin.
    fn ask(&self, shell: &str, path: &str, words: &[&str], more: &[(&str, &str)]) -> Output {
        let text: String = words.iter().map(|w| format!("{w}\n")).collect();
        self.raw(shell, path, &words.len().to_string(), &text, more)
    }

    fn raw(
        &self,
        shell: &str,
        path: &str,
        count: &str,
        stdin: &str,
        more: &[(&str, &str)],
    ) -> Output {
        use std::io::Write as _;
        // found here: the child's PATH holds no shell
        let mut c = Command::new(which(shell).expect("a shell"))
            .args([AGENT, "find", NONCE, count])
            .env_clear()
            .env("PATH", path)
            .env("HOME", &self.0)
            .envs(more.iter().copied())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn agent");
        // an agent that refuses may be gone before it has read them
        let _ = c.stdin.take().expect("stdin").write_all(stdin.as_bytes());
        c.wait_with_output().expect("the agent's end")
    }

    /// A folder for PATH with the programs find uses: the given awk, `timeout` or not, and `stub` in place of grep.
    fn programs(&self, name: &str, awk: Option<&str>, timeout: bool, stub: Option<&str>) -> String {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let link = |program: &str, to: &str| {
            let to = which(to).unwrap_or_else(|| panic!("no {to}"));
            std::os::unix::fs::symlink(to, dir.join(program)).expect("link");
        };
        for p in ["tail", "cat", "ls", "date", "sleep"] {
            link(p, p);
        }
        if let Some(awk) = awk {
            link("awk", awk);
        }
        if timeout {
            link("timeout", "timeout");
        }
        match stub {
            None => link("grep", "grep"),
            Some(s) => daneel_lab::write_program(&dir.join("grep"), s),
        }
        dir.display().to_string()
    }
}

impl Drop for Transcripts {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn which(program: &str) -> Option<std::path::PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join(program))
        .find(|f| f.is_file())
}

fn found_in(o: &Output) -> daneel_proto::Reply {
    assert!(o.status.success() && o.stderr.is_empty(), "{o:?}");
    let r = read(&o.stdout).unwrap_or_else(|e| panic!("{e}: {o:?}"));
    assert_eq!(r.rejected, 0, "{r:#?}");
    r
}

const PARKED: &str = r#"{"type":"user","cwd":"/w/c","timestamp":"2026-12-27T09:00:00.000Z","message":{"role":"user","content":"parked again"}}"#;

/// `find`: the conversations that hold every word (case ignored, in one message's text, not its JSON keys), the newest first, each by its
/// newest such message: time, folder and the text round the word; no word: every conversation; at the bound of 20 it says how many it has
/// read. In every shell, with every awk there is here, and without a `timeout` program. Never under the forced key; words of another shape,
/// or fewer than were said, refused.
#[test]
fn find_lists_the_conversations_that_hold_the_words() {
    let t = Transcripts::new("words");
    t.write(
        "-w-a",
        1,
        &[
            r#"{"type":"summary","summary":"parked"}"#,
            r#"{"type":"user","cwd":"/w/old","timestamp":"2026-12-25T10:00:00.000Z","message":{"role":"user","content":"parked long ago"}}"#,
            r#"{"type":"user","cwd":"/w/a","timestamp":"2026-12-26T10:00:00.000Z","message":{"role":"user","content":"please fix the flaky Parked test\nnow"}}"#,
            r#"{"type":"user","message":{"role":"user","content":"parked, half writ"#,
        ],
    );
    t.write(
        "-w-b",
        2,
        &[
            r#"{"type":"assistant","cwd":"/w/b","timestamp":"2026-12-27T08:00:00.000Z","message":{"role":"assistant","content":[{"type":"text","text":"The parked host is tried \"again\" in C:\\new \\n \u001b[1m<\u00e9\u003e a\/b \ud83d\ude00 \u4e2d"}]}}"#,
        ],
    );
    // no conversation's: a subagent's, and a name that is no id
    let other = t.0.join(".claude/projects/-w-b");
    std::fs::write(other.join("agent-0a1b2c3d.jsonl"), PARKED).expect("write");
    std::fs::write(other.join("notes.jsonl"), PARKED).expect("write");
    let path = std::env::var("PATH").expect("PATH");
    let mut paths = vec![
        path.clone(),
        t.programs("no-timeout", Some("awk"), false, None),
    ];
    for awk in ["gawk", "mawk", "nawk", "original-awk"] {
        if which(awk).is_some() {
            paths.push(t.programs(awk, Some(awk), true, None));
        }
    }
    for (shell, path) in shells()
        .iter()
        .flat_map(|s| paths.iter().map(move |p| (s, p)))
    {
        let got = |words: &[&str]| {
            let r = found_in(&t.ask(shell, path, words, &[]));
            assert_eq!(r.unread, None, "{shell} {words:?}");
            r.found
                .into_iter()
                .map(|f| (f.session, f.time, f.folder, f.window.before, f.window.rest))
                .collect::<Vec<_>>()
        };
        let of = |i: u32, time: &str, folder: &str, before: &str, rest: &str| {
            (
                Transcripts::id(i),
                time.to_owned(),
                folder.to_owned(),
                before.to_owned(),
                rest.to_owned(),
            )
        };
        let a = |before: &str, rest: &str| of(1, "2026-12-26T10:00:00.000Z", "/w/a", before, rest);
        let b = |before: &str, rest: &str| of(2, "2026-12-27T08:00:00.000Z", "/w/b", before, rest);
        let end = r#"parked host is tried "again" in C:\new \n  [1m<é> a/b 😀 中"#;
        let both = [
            b("The ", end),
            a("please fix the flaky ", "Parked test\nnow"),
        ];
        assert_eq!(got(&["parked"]), both, "{shell} {path}");
        assert_eq!(got(&["PARKED", "test"]), both[1..], "{shell} {path}");
        // a JSON key is not text
        assert_eq!(got(&["role"]), [], "{shell} {path}");
        assert_eq!(got(&[]).len(), 2, "{shell} {path}");
        // as they are written, not as JSON writes them, and not as awk or a shell would read them; also where the file has an escape for a
        // character (audit: each of these was "nothing found"), words of nothing else, and over a line break
        for w in [
            "\"AGAIN\"",
            r"c:\new",
            r"\n",
            "<é>",
            "The parked host",
            "a/b",
            "中",
            "/",
            "😀 中",
            "test now",
        ] {
            assert_eq!(got(&[w]).len(), 1, "{w} {shell} {path}");
        }
        for w in ["$HOME", "test\\nnow", r"\u4e2d", ".arked", "É"] {
            assert_eq!(got(&[w]), [], "{w} {shell} {path}");
        }
        let refused = |o: Output, why: &str| {
            assert_eq!(
                (o.status.code(), String::from_utf8_lossy(&o.stdout).trim()),
                (Some(2), why),
                "{shell} {path}"
            );
        };
        refused(t.ask(shell, path, &["a\u{7}b"], &[]), "ERR bad_words");
        refused(t.ask(shell, path, &[""], &[]), "ERR bad_words");
        refused(t.ask(shell, path, &[&"x".repeat(65)], &[]), "ERR bad_words");
        refused(
            t.raw(shell, path, "9", &"a\n".repeat(9), &[]),
            "ERR bad_words",
        );
        refused(t.raw(shell, path, "2", "parked\n", &[]), "ERR bad_words");
        refused(t.raw(shell, path, "1", "parke", &[]), "ERR bad_words");
        // never under the forced key
        let o = Command::new(which(shell).expect("a shell"))
            .args([AGENT, "forced"])
            .env_clear()
            .env("PATH", path)
            .env("HOME", &t.0)
            .env("SSH_ORIGINAL_COMMAND", format!("daneel-agent find {NONCE}"))
            .stdin(std::process::Stdio::null())
            .output()
            .expect("spawn agent");
        refused(o, "ERR unknown_verb");
    }
    // a message of many strings, and the window's flags: text left out on a side, and a key block of any form open where the window starts
    let blocks = vec![r#"{"type":"text","text":"some lines"}"#; 3000].join(",");
    let pk = ["PRI", "VATE"].concat();
    let body = r"MIIEabcd\n".repeat(700);
    for (i, content, flags) in [
        (
            3,
            format!(r#"[{blocks},{{"type":"text","text":"a lynx"}},{blocks}]"#),
            (true, true, false),
        ),
        (
            4,
            format!(r#""Private-Lines: 3\n{body} lynx""#),
            (true, false, true),
        ),
        (
            5,
            format!(
                r#""-----begin rsa {} key-----\n{body} lynx""#,
                pk.to_lowercase()
            ),
            (true, false, true),
        ),
        (
            6,
            format!(
                r#""-----BEGIN RSA {pk} KEY-----\n{body}-----END RSA {pk} KEY-----\n{} lynx""#,
                "x ".repeat(3000)
            ),
            (true, false, false),
        ),
    ] {
        t.write(
            "-w-d",
            i,
            &[&format!(
                r#"{{"type":"user","message":{{"role":"user","content":{content}}}}}"#
            )],
        );
        for (shell, path) in shells()
            .iter()
            .flat_map(|s| paths.iter().map(move |p| (s, p)))
        {
            let r = found_in(&t.ask(shell, path, &["lynx"], &[]));
            let w = &r.found[0].window;
            assert_eq!(r.found[0].session, Transcripts::id(i));
            assert_eq!(
                (w.cut_start, w.cut_end, w.in_key),
                flags,
                "{i} {shell} {path}"
            );
            assert!(w.before.len() == 4096, "{i} {}", w.before.len());
        }
        std::fs::remove_file(t.file("-w-d", i)).expect("rm");
    }
    // the bound: of 27 that hold the word it gives the newest 20 and says how far it came
    for i in 10..35 {
        t.write("-w-c", i, &[PARKED]);
    }
    let r = found_in(&t.ask("sh", &path, &["parked"], &[]));
    let u = r.unread.expect("not all");
    assert_eq!(
        (r.found.len(), u.read, u.all, u.ends, u.more),
        (20, 20, 27, 0, false)
    );
    assert_eq!(r.found[0].session, Transcripts::id(34));
}

/// "Nothing found" is never said over what was not read: a file larger than the cap (its end alone is read), one that is unreadable or no
/// plain file, a folder that cannot be listed, a `projects` that is a link, each say so; a missing program is an error. A folder that is not
/// there holds nothing.
#[test]
fn find_says_what_it_did_not_read() {
    use std::os::unix::fs::PermissionsExt as _;
    let t = Transcripts::new("unread");
    let path = std::env::var("PATH").expect("PATH");
    let ask = |words: &[&str], more: &[(&str, &str)]| {
        let r = found_in(&t.ask("sh", &path, words, more));
        let u = r.unread.map(|u| (u.read, u.all, u.ends, u.more));
        (r.found.len(), u)
    };
    let old = PARKED.replace("parked again", "a zebra once");
    let mut lines = vec![old.as_str()];
    lines.extend([PARKED; 40]);
    t.write("-w", 1, &lines);
    t.write("-w", 2, &[PARKED]);
    assert_eq!(ask(&["zebra"], &[]), (1, None));
    let cap = [("DANEEL_FIND_CAP", "2000")];
    assert_eq!(
        ask(&["zebra"], &cap),
        (0, Some((2, 2, 1, false))),
        "in what the cap left out"
    );
    assert_eq!(
        ask(&["parked"], &cap),
        (2, None),
        "in its end: nothing more to find in it"
    );

    // a pipe nobody writes to does not hold it up, a link is not followed
    let fifo = t.file("-w", 3);
    let o = Command::new("mkfifo").arg(&fifo).output().expect("mkfifo");
    assert!(o.status.success(), "{o:?}");
    std::os::unix::fs::symlink(t.file("-w", 2), t.file("-w", 4)).expect("link");
    assert_eq!(ask(&["parked"], &[]), (2, Some((2, 4, 0, true))));
    std::fs::remove_file(&fifo).expect("rm");
    std::fs::remove_file(t.file("-w", 4)).expect("rm");

    let mode = |f: &std::path::Path, m: u32| {
        std::fs::set_permissions(f, std::fs::Permissions::from_mode(m)).expect("chmod");
    };
    let f = t.file("-w", 1);
    mode(&f, 0);
    // root reads it all the same
    let root = std::fs::File::open(&f).is_ok();
    if !root {
        assert_eq!(
            ask(&["zebra"], &[]),
            (0, Some((1, 2, 0, true))),
            "unreadable"
        );
    }
    mode(&f, 0o600);
    let folder = f.parent().expect("parent");
    mode(folder, 0);
    if !root {
        assert_eq!(
            ask(&["zebra"], &[]),
            (0, Some((0, 0, 0, true))),
            "a folder closed"
        );
    }
    mode(folder, 0o700);

    for lacks in ["awk", "grep"] {
        let p = if lacks == "awk" {
            t.programs("no-awk", None, true, None)
        } else {
            let p = t.programs("no-grep", Some("awk"), true, None);
            std::fs::remove_file(std::path::Path::new(&p).join("grep")).expect("rm");
            p
        };
        let o = t.ask("sh", &p, &["zebra"], &[]);
        assert_eq!(
            (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned()
            ),
            (Some(1), format!("ERR no_{lacks}\n"))
        );
    }

    let projects = t.0.join(".claude/projects");
    std::fs::rename(&projects, t.0.join("elsewhere")).expect("mv");
    assert_eq!(ask(&["zebra"], &[]), (0, None), "no conversations at all");
    std::os::unix::fs::symlink(t.0.join("elsewhere"), &projects).expect("link");
    assert_eq!(ask(&["zebra"], &[]), (0, Some((0, 0, 0, true))), "a link");
}

/// The time bound: what was found before it stays, how far it came is said, and it does not wait for a reader that hangs.
#[test]
fn find_keeps_what_it_found_when_its_time_is_over() {
    let t = Transcripts::new("late");
    for i in 1..=3 {
        t.write("-w", i, &[PARKED]);
    }
    // grep: the prefilter over all three, then each found file; from its third run on it hangs
    let grep = which("grep").expect("grep");
    let sh = which("sh").expect("sh");
    let runs = t.0.join("runs");
    let stub = format!(
        "#!{}\necho >>'{r}'\nn=0\nwhile read -r _; do n=$((n + 1)); done <'{r}'\n[ $n -lt 3 ] || exec sleep 60\nexec '{}' \"$@\"\n",
        sh.display(),
        grep.display(),
        r = runs.display(),
    );
    let path = t.programs("slow", Some("awk"), true, Some(&stub));
    for shell in shells() {
        let _ = std::fs::remove_file(&runs);
        let from = std::time::Instant::now();
        let r = found_in(&t.ask(shell, &path, &["parked"], &[("DANEEL_FIND_TIMEOUT", "3")]));
        assert!(
            from.elapsed() < std::time::Duration::from_secs(30),
            "{:?}",
            from.elapsed()
        );
        assert_eq!(r.found.len(), 1, "{shell}: {r:?}");
        assert_eq!(r.found[0].session, Transcripts::id(3));
        let u = r.unread.expect("not all");
        assert_eq!((u.read, u.all), (1, 3), "{shell}");
    }
}

/// A stand-in for Claude in `dir`: a script named `claude` (its command's name is the file's, as ps shows it), which ends on TERM where
/// `ends`, and else ignores it (the agent must then say not_ended and send nothing more).
fn fake_claude(dir: &std::path::Path, ends: bool) -> String {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).expect("mkdir");
    let f = dir.join("claude");
    // One sleep, forked once at its start and waited on: a loop of short sleeps forked ten times a second, and each fork is a second process
    // named claude until its exec, which end-agent rightly takes for two agents (1 round of 20 on a builder: NO two_agents).
    let trap = if ends {
        "trap 'kill $z 2>/dev/null; exit 0' TERM"
    } else {
        "trap '' TERM"
    };
    std::fs::write(
        &f,
        format!("#!/bin/sh\n{trap}\nsleep 3600 &\nz=$!\nwhile :; do wait $z; done\n"),
    )
    .expect("write");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    f.display().to_string()
}

const SID: &str = "5a1c3e7b-2d4f-4a6b-9c8d-0e1f2a3b4c5d";

/// Move's end-agent: refused where the pane is not that session's Claude, where it works or asks, or where another move holds it; else the
/// one TERM, `OK ended` once Claude is gone (the pane kept, dead, by remain-on-exit on), or `OK not_ended` past the deadline with the mark and
/// remain-on-exit given back and no second signal (the stand-in that ignores TERM still runs).
#[test]
fn end_agent_ends_only_that_sessions_idle_claude_with_one_term() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-end");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let dir = std::path::Path::new(s.sock()).with_extension("claude");
    let ends = fake_claude(&dir.join("ends"), true);
    let stays = fake_claude(&dir.join("stays"), false);
    let pane_of = |w: &str| {
        s.ok(&["display-message", "-p", "-t", w, "#{pane_id}"])
            .trim()
            .trim_start_matches('%')
            .to_owned()
    };
    s.ok(&["new-window", "-t", "lab:1", &ends]);
    s.ok(&["new-window", "-t", "lab:2", &stays]);
    let (p1, p2, p0) = (pane_of("lab:1"), pane_of("lab:2"), pane_of("lab:0"));
    for p in [&p1, &p2, &p0] {
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@claude_session",
            SID,
        ]);
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@claude",
            "idle",
        ]);
    }
    let opt = |p: &str, o: &str| {
        s.ok(&["show-options", "-pqv", "-t", &format!("%{p}"), o])
            .trim_end()
            .to_owned()
    };
    let end = |p: &str, sid: &str| mark(s.sock(), &["end-agent", id, p, sid, "nonce0001", "2"]);
    // refusals: another session, a busy and an asking one, a pane with no Claude (lab:0 runs sleep), another move's fresh mark
    assert_eq!(
        end(&p1, "00000000-0000-4000-8000-000000000000"),
        (Some(0), "NO not_that_session\n".into())
    );
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@claude",
        "busy",
    ]);
    assert_eq!(end(&p1, SID), (Some(0), "NO working\n".into()));
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@claude",
        "blocked:permission",
    ]);
    assert_eq!(end(&p1, SID), (Some(0), "NO asking\n".into()));
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@claude",
        "idle",
    ]);
    // no state said yet: its own refusal, never the working words (audit of Move's build, NIT)
    s.ok(&["set-option", "-pu", "-t", &format!("%{p1}"), "@claude"]);
    assert_eq!(end(&p1, SID), (Some(0), "NO no_state\n".into()));
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@claude",
        "idle",
    ]);
    assert_eq!(end(&p0, SID), (Some(0), "NO no_agent\n".into()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_secs();
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@daneel_moving",
        &format!("other001:{now}:-"),
    ]);
    assert_eq!(end(&p1, SID), (Some(0), "NO moving\n".into()));
    // a mark older than five minutes is no move any more (its negative: the fresh one above); the move that left it had set remain-on-exit
    // on over the pane's own off, which its mark keeps: that off is the pane's own, never the on found now (hunt: a second move gave the
    // pane back as on)
    // a stale mark whose kept value is none of remain-on-exit's: no takeover, nothing to give back would be sure
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@daneel_moving",
        &format!("other001:{}:maybe", now - 301),
    ]);
    assert_eq!(end(&p1, SID), (Some(0), "NO moving\n".into()));
    // and one not in the shape the agent writes: two fields, a short or odd nonce, a time that is no number (no stale move, audit)
    for odd in [
        format!("other001:{}", now - 301),
        format!("oth:{}:off", now - 301),
        format!("OTHER001:{}:off", now - 301),
        "other001:x1:off".to_owned(),
        "other001:18446744073709551916:off".to_owned(),
        format!("other001:0{}:off", now - 301),
    ] {
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p1}"),
            "@daneel_moving",
            &odd,
        ]);
        assert_eq!(end(&p1, SID), (Some(0), "NO moving\n".into()), "{odd}");
    }
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@daneel_moving",
        &format!("other001:{}:off", now - 301),
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "remain-on-exit",
        "on",
    ]);
    assert_eq!(
        mark(s.sock(), &["end-agent", "1-1", &p1, SID, "nonce0001", "2"]),
        (Some(20), String::new())
    );
    // a lost end answer's hold beside it: the stale mark's OLD is the later word and wins; the marking call takes the hold away
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@daneel_hold_exit",
        "failed",
    ]);
    // the end: Claude gone, the pane kept dead, the mark this move's
    assert_eq!(end(&p1, SID), (Some(0), "OK ended\n".into()));
    assert_eq!(opt(&p1, "@daneel_hold_exit"), "");
    assert_eq!(
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            &format!("%{p1}"),
            "#{pane_dead}"
        ])
        .trim(),
        "1"
    );
    assert!(
        opt(&p1, "@daneel_moving").starts_with("nonce0001:")
            && opt(&p1, "@daneel_moving").ends_with(":off"),
        "{}",
        opt(&p1, "@daneel_moving")
    );
    // past the deadline: not_ended, the mark gone, remain-on-exit kept on with the pane's own beside it (a Claude that ends later keeps its
    // pane: audit of the hold, M1), the stand-in still there (one TERM only); the pane held by a lost end answer before (remain-on-exit on,
    // its own off beside it): its own is that off, never the on found
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "remain-on-exit",
        "on",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "@daneel_hold_exit",
        "off",
    ]);
    assert_eq!(end(&p2, SID), (Some(0), "OK not_ended\n".into()));
    assert_eq!(
        (
            opt(&p2, "@daneel_moving"),
            opt(&p2, "remain-on-exit"),
            opt(&p2, "@daneel_hold_exit")
        ),
        (String::new(), "on".to_owned(), "off".to_owned())
    );
    assert_eq!(
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            &format!("%{p2}"),
            "#{pane_dead}"
        ])
        .trim(),
        "0"
    );
    // shapes refused before tmux
    for args in [
        vec!["end-agent", id, &p1, "not-a-uuid", "nonce0001", "2"],
        vec!["end-agent", id, &p1, SID, "short", "2"],
        vec!["end-agent", id, &p1, SID, "nonce0001", "61"],
        vec!["end-agent", id, &p1, SID, "nonce0001", "0"],
        vec!["end-agent", id, "%1", SID, "nonce0001", "2"],
    ] {
        assert_eq!(mark(s.sock(), &args).0, Some(2), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// What Claude runs in the background, for Move's question: its children that lead a group of their own and write to `…/tasks/ID.output`, or
/// whose argv names Claude's shell snapshot; a child in its own group is a server of its own and not counted; one of neither kind (a hook that
/// stays) makes it `unsure`, never a number. end-agent with the question's list refuses once another one runs, sends no TERM and leaves no
/// mark; one that ended meanwhile is no reason to refuse. Negatives: the same list with nothing new ends it, and five words (a client of
/// before) compare nothing.
#[test]
fn move_works_counts_what_ends_with_claude_and_a_new_one_refuses_the_end() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-works");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let dir = std::path::Path::new(s.sock()).with_extension("works");
    std::fs::create_dir_all(dir.join("tasks")).expect("mkdir");
    // each file asks the stand-in for one child, and goes once it runs; `less` ends the last one
    let stand = daneel_lab::as_agent_in(
        &dir,
        &format!(
            "cd '{}'; k=; trap 'kill $k; exit 0' TERM; sleep 600 & k=$!; mkfifo idle; exec 9<>idle\n\
             while :; do\n\
             if [ -e work ]; then set -m; sleep 600 >tasks/b$RANDOM.output & set +m; k=\"$k $!\"; last=$!; rm work; fi\n\
             if [ -e argv ]; then set -m; sh -c 'while :; do sleep 0.2; done' /x/shell-snapshots/snapshot-1.sh >/dev/null & set +m; k=\"$k $!\"; last=$!; rm argv; fi\n\
             if [ -e hook ]; then set -m; sleep 600 >/dev/null & set +m; k=\"$k $!\"; last=$!; rm hook; fi\n\
             if [ -e less ]; then kill $last; wait $last; rm less; fi\n\
             read -r -t 0.05 -u 9 _; done 2>/dev/null",
            dir.display()
        ),
    );
    s.ok(&["new-window", "-t", "lab:1", &stand]);
    let p = s.ok(&["display-message", "-p", "-t", "lab:1", "#{pane_id}"]);
    let p = p.trim().trim_start_matches('%').to_owned();
    let pane = format!("%{p}");
    for (k, v) in [("@claude_session", SID), ("@claude", "done")] {
        s.ok(&["set-option", "-p", "-t", &pane, k, v]);
    }
    let ask = |what: &str| {
        std::fs::write(dir.join(what), "").expect("write");
        until(what, W, E, || {
            if dir.join(what).exists() {
                Err("not yet".to_owned())
            } else {
                Ok(())
            }
        });
    };
    let works = || mark(s.sock(), &["move-works", id, &p, SID]);
    until("the stand-in without background work", W, E, || {
        let r = works();
        if r == (Some(0), "OK works -\n".into()) {
            Ok(())
        } else {
            Err(format!("{r:?}"))
        }
    });
    let list = || {
        let (code, out) = works();
        assert_eq!(code, Some(0), "{out}");
        out.strip_prefix("OK works ")
            .unwrap_or_else(|| panic!("no list: {out}"))
            .trim()
            .to_owned()
    };
    ask("work");
    ask("argv");
    let two = list();
    assert_eq!(two.split(',').count(), 2, "{two}");
    // a child of no known kind that stays: no number
    ask("hook");
    assert_eq!(works(), (Some(0), "OK unsure\n".into()));
    let end = |l: &str| mark(s.sock(), &["end-agent", id, &p, SID, "nonce0041", "5", l]);
    let refused = (Some(0), "NO works_changed\n".to_owned());
    assert_eq!(end(&two), refused);
    ask("less");
    assert_eq!(list(), two);
    // one the person was not told of
    ask("work");
    let three = list();
    assert_eq!(three.split(',').count(), 3, "{three}");
    assert_eq!(end(&two), refused);
    assert_eq!(end("-"), refused);
    let marked = s.ok(&["show-options", "-pqv", "-t", &pane, "@daneel_moving"]);
    assert_eq!(marked.trim(), "");
    // while it works what it waits for looks the same: no count; another session: none of its business
    s.ok(&["set-option", "-p", "-t", &pane, "@claude", "busy"]);
    assert_eq!(works(), (Some(0), "NO working\n".into()));
    s.ok(&["set-option", "-p", "-t", &pane, "@claude", "done"]);
    assert_eq!(
        mark(
            s.sock(),
            &["move-works", id, &p, "00000000-0000-4000-8000-000000000000"]
        ),
        (Some(0), "NO not_that_session\n".into())
    );
    for bad in ["1 2", "", "x"] {
        assert_eq!(end(bad).0, Some(2), "{bad:?}");
    }
    // one fewer than the person said yes to: it ends
    ask("less");
    assert_eq!(end(&three), (Some(0), "OK ended\n".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Move's close-moved: the tab a move left closes only under that move's mark, as the window's only pane, dead (or running nothing under
/// its shell), its session id empty or that one; else it is left, its mark and remain-on-exit given back.
/// restart-pane: only under that restart's mark, over the session's own pane (id empty or that id), and only a dead pane: respawned with the
/// words as its argv (no shell between), the mark gone and remain-on-exit the pane's own again; a pane that runs, or another's mark, is
/// left (its mark given back where it was ours); a word that ends with `;`, or holds a newline, refused before tmux is asked.
#[test]
fn restart_pane_respawns_only_its_own_dead_pane() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-rstpane");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    s.ok(&["new-window", "-t", "lab:1", "true"]);
    s.ok(&["new-window", "-t", "lab:2", "sleep 600"]);
    let pane_of = |w: &str| {
        s.ok(&["display-message", "-p", "-t", w, "#{pane_id}"])
            .trim()
            .trim_start_matches('%')
            .to_owned()
    };
    let (dead, live) = (pane_of("lab:1.0"), pane_of("lab:2.0"));
    let opt = |p: &str, o: &str| {
        s.ok(&["show-options", "-pqv", "-t", &format!("%{p}"), o])
            .trim()
            .to_owned()
    };
    daneel_lab::until(
        "the first pane is dead",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let d = s.ok(&[
                "display-message",
                "-p",
                "-t",
                &format!("%{dead}"),
                "#{pane_dead}",
            ]);
            if d.trim() == "1" { Ok(()) } else { Err(d) }
        },
    );
    for p in [&dead, &live] {
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@daneel_moving",
            "nonce0005:1:off",
        ]);
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "remain-on-exit",
            "on",
        ]);
    }
    let out = s.root().join("respawned");
    let words = [
        "/bin/sh",
        "-c",
        "echo \"$0 $1\" >\"$2\"; exec sleep 600",
        "one",
        "two words",
        out.to_str().expect("utf-8"),
    ];
    let verb = |p: &str, nonce: &str, w: &[&str]| {
        let mut a = vec!["restart-pane", id, p, SID, nonce];
        a.extend_from_slice(w);
        mark(s.sock(), &a)
    };
    // bad words: refused before tmux
    for bad in ["a;", "a\nb", "a\rb", ""] {
        let (rc, _) = verb(&dead, "nonce0005", &["/bin/sh", bad]);
        assert_eq!(rc, Some(2), "{bad:?}");
    }
    assert_eq!(opt(&dead, "@daneel_moving"), "nonce0005:1:off");
    // another restart's nonce: left, its mark kept
    assert_eq!(
        verb(&dead, "nonce0006", &words),
        (Some(0), "NO not_ours\n".into())
    );
    assert_eq!(opt(&dead, "@daneel_moving"), "nonce0005:1:off");
    // another session's id on it: left, the mark given back
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{dead}"),
        "@claude_session",
        "00000000-0000-4000-8000-000000000000",
    ]);
    assert_eq!(
        verb(&dead, "nonce0005", &words),
        (Some(0), "NO not_that_session\n".into())
    );
    assert_eq!(
        (
            opt(&dead, "@daneel_moving").as_str(),
            opt(&dead, "remain-on-exit").as_str()
        ),
        ("", "off")
    );
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{dead}"),
        "@claude_session",
        SID,
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{dead}"),
        "@daneel_moving",
        "nonce0005:1:off",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{dead}"),
        "remain-on-exit",
        "on",
    ]);
    // a pane that runs, asked with `keep` (the restart asks again): left, its mark and remain-on-exit kept for the next ask
    let kept: Vec<&str> = std::iter::once("keep")
        .chain(words.iter().copied())
        .collect();
    assert_eq!(
        verb(&live, "nonce0005", &kept),
        (Some(0), "NO running\n".into())
    );
    assert_eq!(
        (
            opt(&live, "@daneel_moving").as_str(),
            opt(&live, "remain-on-exit").as_str()
        ),
        ("nonce0005:1:off", "on")
    );
    // `keep` alone, or not before the words: no words
    assert_eq!(verb(&live, "nonce0005", &["keep"]).0, Some(2));
    // and at its last ask (no `keep`): left, the mark given back, nothing respawned
    assert_eq!(
        verb(&live, "nonce0005", &words),
        (Some(0), "NO running\n".into())
    );
    assert_eq!(opt(&live, "@daneel_moving"), "");
    assert!(!out.exists());
    // its own dead pane, asked with keep: respawned with the words as they are, the mark gone, remain-on-exit its own (keep holds only on
    // running)
    assert_eq!(
        verb(&dead, "nonce0005", &kept),
        (Some(0), "OK respawned\n".into())
    );
    let said = daneel_lab::until(
        "the respawned command runs",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || std::fs::read_to_string(&out).map_err(|e| e.to_string()),
    );
    assert_eq!(said, "one two words\n");
    assert_eq!(
        (
            opt(&dead, "@daneel_moving").as_str(),
            opt(&dead, "remain-on-exit").as_str()
        ),
        ("", "off")
    );
    assert_eq!(
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            &format!("%{dead}"),
            "#{pane_dead}"
        ])
        .trim(),
        "0"
    );
    // again: the mark is gone, so it is no longer ours
    assert_eq!(
        verb(&dead, "nonce0005", &words),
        (Some(0), "NO not_ours\n".into())
    );
    // a pane whose shell outlives its Claude (a tab's `zsh -l -i -c 'claude; exec zsh -l'`, and what a restart leaves): its shell idle, with
    // no child, is respawned all the same; one whose shell still runs a child is left
    s.ok(&["new-window", "-t", "lab:3", "exec /bin/sh"]);
    s.ok(&["new-window", "-t", "lab:4", "/bin/sh -c 'sleep 600; :'"]);
    let (idle, busy) = (pane_of("lab:3.0"), pane_of("lab:4.0"));
    for p in [&idle, &busy] {
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@daneel_moving",
            "nonce0007:1:-",
        ]);
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@claude_session",
            SID,
        ]);
    }
    // the busy shell's child is there (ps: a process whose parent is the pane's shell), and the idle shell is the pane's program
    let pid = s.ok(&[
        "display-message",
        "-p",
        "-t",
        &format!("%{busy}"),
        "#{pane_pid}",
    ]);
    let pid = pid.trim().to_owned();
    daneel_lab::until(
        "the busy shell runs its child",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let o = Command::new("ps")
                .args(["-A", "-o", "ppid="])
                .output()
                .map_err(|e| e.to_string())?;
            if String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.trim() == pid)
            {
                Ok(())
            } else {
                Err("no child yet".into())
            }
        },
    );
    daneel_lab::until(
        "the idle shell is the pane's program",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let c = s.ok(&[
                "display-message",
                "-p",
                "-t",
                &format!("%{idle}"),
                "#{pane_current_command}",
            ]);
            if c.trim() == "sh" { Ok(()) } else { Err(c) }
        },
    );
    assert_eq!(
        verb(&busy, "nonce0007", &words),
        (Some(0), "NO running\n".into())
    );
    assert_eq!(opt(&busy, "@daneel_moving"), "");
    std::fs::remove_file(&out).expect("unrun");
    // a person at the idle shell (the re-audit's LOW 7, end-agent's rule): a client on its window, attached or typing lately, while it is the
    // window's active pane: left (asked with `keep`: the mark stays for the next ask); with another pane of the window active: respawned.
    // Driven here: the active-pane condition and the rule itself; its window, read-only and 60 s conditions are not (one client, on this
    // window, writable, within seconds; tmux sets a client's activity when it attaches, read in its source, not measured)
    s.ok(&[
        "split-window",
        "-t",
        &format!("%{idle}"),
        "echo other-pane; exec sleep 600",
    ]);
    s.ok(&["select-window", "-t", "lab:3"]);
    s.ok(&["select-pane", "-t", &format!("%{idle}")]);
    let outer = start("agent-rp-outer");
    let tmux = Command::new("sh")
        .args(["-c", "command -v tmux"])
        .output()
        .expect("sh");
    let tmux = String::from_utf8_lossy(&tmux.stdout).trim().to_owned();
    outer.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        &format!("exec env -u TMUX {tmux} -S {} attach -t lab", s.sock()),
    ]);
    s.wait(&["list-clients", "-F", "c"], |o| o.trim() == "c");
    outer.press_when("lab:0", "other-pane", &["x"]);
    let kept7: Vec<&str> = std::iter::once("keep")
        .chain(words.iter().copied())
        .collect();
    assert_eq!(
        verb(&idle, "nonce0007", &kept7),
        (Some(0), "NO running\n".into())
    );
    assert_eq!(opt(&idle, "@daneel_moving"), "nonce0007:1:-");
    assert!(!out.exists());
    s.ok(&["select-pane", "-t", "lab:3.1"]);
    outer.press_when("lab:0", "other-pane", &["y"]);
    assert_eq!(
        verb(&idle, "nonce0007", &words),
        (Some(0), "OK respawned\n".into())
    );
    let said = daneel_lab::until(
        "the shell's pane runs the words",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || std::fs::read_to_string(&out).map_err(|e| e.to_string()),
    );
    assert_eq!(said, "one two words\n");
    assert_eq!(opt(&idle, "@daneel_moving"), "");
}

#[test]
fn close_moved_closes_only_the_tab_its_move_left() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-closemv");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    s.ok(&["new-window", "-t", "lab:1", "true"]);
    s.ok(&["new-window", "-t", "lab:2", "true"]);
    s.ok(&["split-window", "-t", "lab:2", "true"]);
    let pane_of = |w: &str| {
        s.ok(&["display-message", "-p", "-t", w, "#{pane_id}"])
            .trim()
            .trim_start_matches('%')
            .to_owned()
    };
    let (p1, p2) = (pane_of("lab:1.0"), pane_of("lab:2.0"));
    for p in [&p1, &p2] {
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@daneel_moving",
            "nonce0002:1:-",
        ]);
    }
    let windows = || s.ok(&["list-windows", "-t", "lab", "-F", "#{window_index}"]);
    // another move's nonce: left
    assert_eq!(
        mark(s.sock(), &["close-moved", id, &p1, SID, "nonce0003"]),
        (Some(0), "OK left\n".into())
    );
    assert!(windows().contains('1'));
    // two panes in its window: left, the mark given back
    assert_eq!(
        mark(s.sock(), &["close-moved", id, &p2, SID, "nonce0002"]),
        (Some(0), "OK left\n".into())
    );
    assert!(windows().contains('2'));
    assert_eq!(
        s.ok(&[
            "show-options",
            "-pqv",
            "-t",
            &format!("%{p2}"),
            "@daneel_moving"
        ])
        .trim(),
        ""
    );
    // another session's id in it: left
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@claude_session",
        "00000000-0000-4000-8000-000000000000",
    ]);
    assert_eq!(
        mark(s.sock(), &["close-moved", id, &p1, SID, "nonce0002"]),
        (Some(0), "OK left\n".into())
    );
    // unmark-moved: another move's nonce leaves the mark; its own gives remain-on-exit back as the pane had it and takes the mark away
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "@daneel_moving",
        "nonce0004:1:off",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "remain-on-exit",
        "on",
    ]);
    assert_eq!(
        mark(s.sock(), &["unmark-moved", id, &p2, "nonce0005"]),
        (Some(0), "OK left\n".into())
    );
    assert_eq!(
        s.ok(&[
            "show-options",
            "-pqv",
            "-t",
            &format!("%{p2}"),
            "@daneel_moving"
        ])
        .trim(),
        "nonce0004:1:off"
    );
    assert_eq!(
        mark(s.sock(), &["unmark-moved", id, &p2, "nonce0004"]),
        (Some(0), "OK given_back\n".into())
    );
    assert_eq!(
        (
            s.ok(&[
                "show-options",
                "-pqv",
                "-t",
                &format!("%{p2}"),
                "@daneel_moving"
            ])
            .trim()
            .to_owned(),
            s.ok(&[
                "show-options",
                "-pqv",
                "-t",
                &format!("%{p2}"),
                "remain-on-exit"
            ])
            .trim()
            .to_owned()
        ),
        (String::new(), "off".to_owned())
    );
    assert_eq!(
        mark(s.sock(), &["unmark-moved", "1-1", &p2, "nonce0004"]),
        (Some(20), String::new())
    );
    // unmark-moved hold (a lost end answer): the mark goes, remain-on-exit stays on, the pane's own kept beside it; another move's nonce and
    // a word that is not `hold` leave everything; a later end_restore (close-moved's left, here a plain unmark of a new mark) gives it back
    let opt = |o: &str| {
        s.ok(&["show-options", "-pqv", "-t", &format!("%{p2}"), o])
            .trim()
            .to_owned()
    };
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "@daneel_moving",
        "nonce0006:1:off",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "remain-on-exit",
        "on",
    ]);
    assert_eq!(
        mark(s.sock(), &["unmark-moved", id, &p2, "nonce0006", "keep"]),
        (Some(2), "ERR bad_pane\n".into())
    );
    assert_eq!(
        mark(s.sock(), &["unmark-moved", id, &p2, "nonce0007", "hold"]),
        (Some(0), "OK left\n".into())
    );
    assert_eq!(opt("@daneel_moving"), "nonce0006:1:off");
    assert_eq!(
        mark(s.sock(), &["unmark-moved", id, &p2, "nonce0006", "hold"]),
        (Some(0), "OK held\n".into())
    );
    assert_eq!(
        (
            opt("@daneel_moving"),
            opt("remain-on-exit"),
            opt("@daneel_hold_exit")
        ),
        (String::new(), "on".to_owned(), "off".to_owned())
    );
    // unset before the move: `-`
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "@daneel_moving",
        "nonce0008:1:-",
    ]);
    assert_eq!(
        mark(s.sock(), &["unmark-moved", id, &p2, "nonce0008", "hold"]),
        (Some(0), "OK held\n".into())
    );
    assert_eq!(opt("@daneel_hold_exit"), "-");
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p2}"),
        "@daneel_moving",
        "nonce0009:1:off",
    ]);
    assert_eq!(
        mark(s.sock(), &["unmark-moved", id, &p2, "nonce0009"]),
        (Some(0), "OK given_back\n".into())
    );
    assert_eq!(
        (
            opt("@daneel_moving"),
            opt("remain-on-exit"),
            opt("@daneel_hold_exit")
        ),
        (String::new(), "off".to_owned(), String::new())
    );
    // its own move, dead, alone, the session id cleared: closed
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@daneel_moving",
        "nonce0002:1:-",
    ]);
    s.ok(&[
        "set-option",
        "-pu",
        "-t",
        &format!("%{p1}"),
        "@claude_session",
    ]);
    assert_eq!(
        mark(s.sock(), &["close-moved", id, &p1, SID, "nonce0002"]),
        (Some(0), "OK closed\n".into())
    );
    assert!(!windows().lines().any(|l| l == "1"), "{}", windows());
}

const W: std::time::Duration = std::time::Duration::from_secs(10);
const E: std::time::Duration = std::time::Duration::from_millis(100);

/// Move's guards of the audit of its build: a client at that window with input in the last 60 s refuses the end and the close (at_it); two
/// claudes apart in one pane are refused (two_agents); a claude wrapper that does not exec gets no signal, its claude does (M1); a pane whose
/// shell still runs something is left, not closed.
#[test]
fn the_moves_guards_refuse_someone_at_it_two_claudes_and_a_busy_shell() {
    if !tmux_present() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let b = start("agent-mvb");
    let a = start("agent-mva");
    let id = b.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let dir = std::path::Path::new(b.sock()).with_extension("claude");
    let ends = fake_claude(&dir.join("ends"), true);
    let pane_of = |w: &str| {
        b.ok(&["display-message", "-p", "-t", w, "#{pane_id}"])
            .trim()
            .trim_start_matches('%')
            .to_owned()
    };
    let idle = |p: &str| {
        b.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@claude_session",
            SID,
        ]);
        b.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{p}"),
            "@claude",
            "idle",
        ]);
    };
    // two claudes apart in one pane
    b.ok(&[
        "new-window",
        "-t",
        "lab:2",
        &format!("sh -c '{ends} & {ends} & wait'"),
    ]);
    let p2 = pane_of("lab:2");
    idle(&p2);
    b.wait(&["list-panes", "-t", "lab:2", "-F", "#{pane_pid}"], |o| {
        !o.trim().is_empty()
    });
    let two = || mark(b.sock(), &["end-agent", id, &p2, SID, "nonce0011", "2"]);
    until("both claudes running", W, E, || {
        let r = two();
        if r.1 == "NO two_agents\n" {
            Ok(())
        } else {
            Err(format!("{r:?}"))
        }
    });
    // a wrapper named claude that runs the real one without exec: the TERM goes to the inner one, which says so
    let inner_dir = dir.join("inner");
    std::fs::create_dir_all(&inner_dir).expect("mkdir");
    let got = dir.join("inner-got-term");
    let inner = inner_dir.join(".claude-wrapped");
    std::fs::write(
        &inner,
        format!(
            "#!/bin/sh\nsleep 3600 &\nz=$!\ntrap 'echo term > \"{}\"; kill $z; exit 0' TERM\nwhile :; do wait $z; done\n",
            got.display()
        ),
    )
    .expect("write");
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let wrap_dir = dir.join("wrap");
    std::fs::create_dir_all(&wrap_dir).expect("mkdir");
    let wrap = wrap_dir.join("claude");
    std::fs::write(&wrap, format!("#!/bin/sh\n\"{}\"\n", inner.display())).expect("write");
    std::fs::set_permissions(&wrap, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    b.ok(&["new-window", "-t", "lab:3", &wrap.display().to_string()]);
    let p3 = pane_of("lab:3");
    idle(&p3);
    until("the inner claude running", W, E, || {
        let running = std::process::Command::new("pgrep")
            .args(["-f", &inner.display().to_string()])
            .output()
            .is_ok_and(|o| !o.stdout.is_empty());
        if running {
            Ok(())
        } else {
            Err("not yet".to_owned())
        }
    });
    assert_eq!(
        mark(b.sock(), &["end-agent", id, &p3, SID, "nonce0012", "5"]),
        (Some(0), "OK ended\n".into())
    );
    until("the inner claude's own TERM handler ran", W, E, || {
        if got.exists() {
            Ok(())
        } else {
            Err("no file".to_owned())
        }
    });
    // a claude that started another through a shell (a Bash tool's background claude, or a child of its own): two, never the inner one
    // (re-audit of the repairs, HIGH)
    let nest_dir = dir.join("nest");
    std::fs::create_dir_all(&nest_dir).expect("mkdir");
    let nest = nest_dir.join("claude");
    std::fs::write(
        &nest,
        format!(
            "#!/bin/sh
sh -c '\"{ends}\"; :' &
while :; do sleep 0.1; done
"
        ),
    )
    .expect("write");
    std::fs::set_permissions(&nest, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    b.ok(&["new-window", "-t", "lab:5", &nest.display().to_string()]);
    // and a claude whose direct child is a claude (claude mcp serve): two as well, only .claude-wrapped is a wrapped one
    let direct_dir = dir.join("direct");
    std::fs::create_dir_all(&direct_dir).expect("mkdir");
    let direct = direct_dir.join("claude");
    std::fs::write(
        &direct,
        format!(
            "#!/bin/sh
\"{ends}\" &
while :; do sleep 0.1; done
"
        ),
    )
    .expect("write");
    std::fs::set_permissions(&direct, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    b.ok(&["new-window", "-t", "lab:6", &direct.display().to_string()]);
    let p6 = pane_of("lab:6");
    idle(&p6);
    until("the direct child claude running", W, E, || {
        let r = mark(b.sock(), &["end-agent", id, &p6, SID, "nonce0017", "2"]);
        if r.1 == "NO two_agents\n" {
            Ok(())
        } else {
            Err(format!("{r:?}"))
        }
    });
    let p5 = pane_of("lab:5");
    idle(&p5);
    let nested = || mark(b.sock(), &["end-agent", id, &p5, SID, "nonce0016", "2"]);
    until("the nested claude running", W, E, || {
        let r = nested();
        if r.1 == "NO two_agents\n" {
            Ok(())
        } else {
            Err(format!("{r:?}"))
        }
    });
    // someone at it: a real client of b, attached to lab:1 from a pane of a, typed into a moment ago
    b.ok(&["new-window", "-t", "lab:1", &ends]);
    let p1 = pane_of("lab:1");
    idle(&p1);
    a.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        &format!(
            "env -u TMUX tmux -S '{}' -f /dev/null attach -t lab:1",
            b.sock()
        ),
    ]);
    b.wait(&["list-clients", "-F", "#{window_id}"], |o| {
        !o.trim().is_empty()
    });
    let win1 = b.ok(&["display-message", "-p", "-t", "lab:1", "#{window_id}"]);
    b.wait(&["list-clients", "-F", "#{window_id}"], |o| {
        o.trim() == win1.trim()
    });
    a.press_when("lab:0", "[lab]", &["x"]); // b's status line: the client is drawn
    assert_eq!(
        mark(b.sock(), &["end-agent", id, &p1, SID, "nonce0013", "2"]),
        (Some(0), "NO at_it\n".into())
    );
    // someone who comes to that tab while the agent counts what runs there (its `ps -ww`): who is at it is the last look before the mark
    b.ok(&["select-window", "-t", "lab:0"]);
    let shim = dir.join("shim");
    std::fs::create_dir_all(&shim).expect("mkdir");
    let path = std::env::var_os("PATH").expect("PATH");
    let real = |name: &str| {
        std::env::split_paths(&path)
            .map(|d| d.join(name))
            .find(|p| p.is_file())
            .expect("on PATH")
    };
    daneel_lab::write_program(
        &shim.join("ps"),
        &format!(
            "#!/bin/sh\ncase \" $* \" in *' -ww '*) : >'{}'; '{}' -S '{}' select-window -t lab:1 ;; esac\nexec '{}' \"$@\"\n",
            shim.join("counted").display(),
            real("tmux").display(),
            b.sock(),
            real("ps").display()
        ),
    );
    let o = Command::new("sh")
        .arg(AGENT)
        .args(["end-agent", id, &p1, SID, "nonce0018", "2", "-"])
        .env_clear()
        .env(
            "PATH",
            std::env::join_paths(std::iter::once(shim.clone()).chain(std::env::split_paths(&path)))
                .expect("PATH"),
        )
        .env("LC_ALL", "C.UTF-8")
        .env("DANEEL_TMUX_SOCKET", b.sock())
        .output()
        .expect("spawn agent");
    assert!(shim.join("counted").exists(), "{o:?}");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "NO at_it\n", "{o:?}");
    // close-moved under the same client: a dead tab with the move's mark is left, its mark given back
    b.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@daneel_moving",
        "nonce0014:1:-",
    ]);
    // remain-on-exit before the respawn: `true` can end before a later set (red once)
    b.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "remain-on-exit",
        "on",
    ]);
    b.ok(&["respawn-pane", "-k", "-t", &format!("%{p1}"), "true"]);
    b.wait(
        &[
            "display-message",
            "-p",
            "-t",
            &format!("%{p1}"),
            "#{pane_dead}",
        ],
        |o| o.trim() == "1",
    );
    a.press_when("lab:0", "[lab]", &["x"]); // b's status line: the client is drawn
    assert_eq!(
        mark(b.sock(), &["close-moved", id, &p1, SID, "nonce0014"]),
        (Some(0), "OK left\n".into())
    );
    assert_eq!(
        b.ok(&[
            "show-options",
            "-pqv",
            "-t",
            &format!("%{p1}"),
            "@daneel_moving"
        ])
        .trim(),
        ""
    );
    // the client elsewhere: the same close goes through (its negative)
    b.ok(&["select-window", "-t", "lab:0"]);
    b.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p1}"),
        "@daneel_moving",
        "nonce0014:1:-",
    ]);
    assert_eq!(
        mark(b.sock(), &["close-moved", id, &p1, SID, "nonce0014"]),
        (Some(0), "OK closed\n".into())
    );
    // a shell that still runs something: left
    b.ok(&["new-window", "-t", "lab:4", "sh -c 'sleep 1000; :'"]);
    let p4 = pane_of("lab:4");
    // without job control the pane's command stays the shell (measured on 3.8a): its child is what is waited for
    let sh4 = b.ok(&["display-message", "-p", "-t", "lab:4", "#{pane_pid}"]);
    until("the shell's sleep running", W, E, || {
        let o = std::process::Command::new("pgrep")
            .args(["-P", sh4.trim()])
            .output();
        if o.is_ok_and(|o| !o.stdout.is_empty()) {
            Ok(())
        } else {
            Err("no child".to_owned())
        }
    });
    b.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p4}"),
        "@daneel_moving",
        "nonce0015:1:-",
    ]);
    assert_eq!(
        mark(b.sock(), &["close-moved", id, &p4, SID, "nonce0015"]),
        (Some(0), "OK left\n".into())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// close-moved where the moved tab is the server's last window: the kill ends that session (measured on 3.8a: the read after it says `no
/// current target`, exit 1), and a closed tab is said closed, not an error.
#[test]
fn close_moved_says_closed_of_the_servers_last_window() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-cmlast");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    s.ok(&["respawn-pane", "-k", "-t", "lab:0", "true"]);
    s.wait(
        &["display-message", "-p", "-t", "lab:0", "#{pane_dead}"],
        |o| o.trim() == "1",
    );
    let p = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let p = p.trim().trim_start_matches('%');
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p}"),
        "@daneel_moving",
        "nonce0021:1:-",
    ]);
    assert_eq!(
        mark(s.sock(), &["close-moved", id, p, SID, "nonce0021"]),
        (Some(0), "OK closed\n".into())
    );
}

/// The agent with `dir` first on its PATH: wrappers there stand in for a program the agent runs.
fn mark_with(sock: &str, dir: &std::path::Path, args: &[&str]) -> (Option<i32>, String) {
    let path = std::env::join_paths(std::iter::once(dir.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").expect("PATH")),
    ))
    .expect("PATH");
    let o = Command::new("sh")
        .arg(AGENT)
        .args(args)
        .env_clear()
        .env("PATH", path)
        .env("LC_ALL", "C.UTF-8")
        .env("DANEEL_TMUX_SOCKET", sock)
        .output()
        .expect("spawn agent");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

fn real(program: &str) -> String {
    std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join(program))
        .find(|f| f.is_file())
        .unwrap_or_else(|| panic!("{program} on PATH"))
        .display()
        .to_string()
}

fn wrapper(dir: &std::path::Path, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).expect("mkdir");
    let f = dir.join(name);
    std::fs::write(&f, body).expect("write");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

/// end-agent's two guards between its checks and the TERM (audit of Move's build, LOW 2): a pid whose start time is not the one read (a pid
/// used again by another program) gets no signal, and a pane whose state changed between the reading call and the marking call is not
/// marked. Each time Claude's stand-in still runs, no mark is left and remain-on-exit is as it was.
#[test]
fn end_agent_signals_no_pid_used_again_and_marks_no_pane_that_changed() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-sgd");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let dir = std::path::Path::new(s.sock()).with_extension("sgd");
    let ends = fake_claude(&dir.join("ends"), true);
    s.ok(&["new-window", "-t", "lab:1", &ends]);
    let p = s.ok(&["display-message", "-p", "-t", "lab:1", "#{pane_id}"]);
    let p = p.trim().trim_start_matches('%').to_owned();
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p}"),
        "@claude_session",
        SID,
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p}"),
        "@claude",
        "idle",
    ]);
    let alive = || {
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            &format!("%{p}"),
            "#{pane_dead}",
        ])
        .trim()
            == "0"
    };
    let mark_of = || {
        s.ok(&[
            "show-options",
            "-pqv",
            "-t",
            &format!("%{p}"),
            "@daneel_moving",
        ])
        .trim()
        .to_owned()
    };
    // a pid used again: ps answers the first start time as it is and every later one changed
    let reused = dir.join("reused");
    let count = dir.join("ps-count");
    // a count left by a run that failed would make both reads changed (audit)
    let _ = std::fs::remove_file(&count);
    wrapper(
        &reused,
        "ps",
        &format!(
            "#!/bin/sh\ncase \"$*\" in *comm=,lstart=*) n=$(cat '{c}' 2>/dev/null || echo 0); n=$((n + 1)); echo $n > '{c}'; [ $n -lt 2 ] || {{ '{ps}' \"$@\" | sed 's/[0-9][0-9]:[0-9][0-9]:[0-9][0-9]/00:00:61/'; exit 0; }} ;; esac\nexec '{ps}' \"$@\"\n",
            c = count.display(),
            ps = real("ps")
        ),
    );
    assert_eq!(
        mark_with(
            s.sock(),
            &reused,
            &["end-agent", id, &p, SID, "nonce0031", "2"]
        ),
        (Some(0), "NO no_agent\n".into()),
        "a pid used again"
    );
    assert!(alive(), "no TERM to a pid used again");
    assert_eq!(mark_of(), "", "the mark given back");
    let roe = || {
        s.ok(&[
            "show-options",
            "-pqv",
            "-t",
            &format!("%{p}"),
            "remain-on-exit",
        ])
        .trim()
        .to_owned()
    };
    assert_eq!(
        roe(),
        "",
        "remain-on-exit as it was (the pane had none of its own)"
    );
    // the state changed between the two calls: tmux marks the pane busy just before the marking call
    let changed = dir.join("changed");
    wrapper(
        &changed,
        "tmux",
        &format!(
            "#!/bin/sh\ncase \"$*\" in *if-shell*@daneel_moving*) '{t}' -S '{sock}' set-option -p -t '%{p}' @claude busy ;; esac\nexec '{t}' \"$@\"\n",
            t = real("tmux"),
            sock = s.sock()
        ),
    );
    assert_eq!(
        mark_with(
            s.sock(),
            &changed,
            &["end-agent", id, &p, SID, "nonce0032", "2"]
        ),
        (Some(0), "NO changed\n".into()),
        "the state changed between the calls"
    );
    assert!(alive(), "no TERM to a pane that changed");
    assert_eq!(mark_of(), "", "no mark on a pane that changed");
    assert_eq!(roe(), "", "remain-on-exit untouched");
    // the control: as it is, the same call ends it
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{p}"),
        "@claude",
        "idle",
    ]);
    assert_eq!(
        mark(s.sock(), &["end-agent", id, &p, SID, "nonce0033", "2"]),
        (Some(0), "OK ended\n".into())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The group verb and a view's session (audit of B4's build, LOW 2; probed right then, untested): a window linked into a view session
/// (`_dnl_7`) and into a real one is grouped, a window only in the view session is GONE, and `@dnl_agent` changes neither; after the server
/// really started again, the old id answers 20 and nothing is set.
#[test]
fn group_takes_a_window_a_real_session_shows_and_no_view_sessions_own() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-gview");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim().to_owned();
    s.ok(&["new-session", "-d", "-s", "_dnl_7", "exec sleep 1000"]);
    s.ok(&["link-window", "-s", "lab:0", "-t", "_dnl_7:5"]);
    let pane = |w: &str| {
        s.ok(&["display-message", "-p", "-t", w, "#{pane_id}"])
            .trim()
            .trim_start_matches('%')
            .to_owned()
    };
    let window = |w: &str| {
        s.ok(&["display-message", "-p", "-t", w, "#{window_id}"])
            .trim()
            .to_owned()
    };
    let group = |w: &str| {
        s.ok(&["show-options", "-wqv", "-t", w, "@daneel_group"])
            .trim_end()
            .to_owned()
    };
    let (linked, only) = (pane("lab:0"), pane("_dnl_7:0"));
    for agent in ["", "1"] {
        if agent.is_empty() {
            s.ok(&["set-option", "-gu", "@dnl_agent"]);
        } else {
            s.ok(&["set-option", "-g", "@dnl_agent", agent]);
        }
        let name = if agent.is_empty() { "infra\n" } else { "web\n" };
        assert_eq!(
            mark_in(
                "sh",
                s.sock(),
                &["group", &id, "set", &linked, &only],
                name.as_bytes()
            ),
            (
                Some(0),
                format!(
                    "OK %{linked} {}\nGONE %{only}\nOK grouped\n",
                    window("lab:0")
                )
            ),
            "@dnl_agent {agent:?}"
        );
        assert_eq!(group("lab:0"), name.trim_end(), "@dnl_agent {agent:?}");
        assert_eq!(
            group("_dnl_7:0"),
            "",
            "the view session's own window, @dnl_agent {agent:?}"
        );
    }
    // the server started again on the same socket: its old id answers 20, and the new server's windows get nothing
    s.ok(&["kill-server"]);
    // as dtl_start starts one: no configuration but this, the lab's shell (audit: Server::command passes only -S). kill-server returns
    // before the old server has exited: a client then may reach the dying one, "server exited unexpectedly" (1 of 20 slowed rounds,
    // 28 Dec), so the start is tried again until the old one has gone, as tests/bar_menu.rs does
    daneel_lab::until(
        "a new server, once the old one has gone",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(50),
        || {
            s.tmux(&[
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-s",
                "lab",
                "exec sleep 1000",
            ])
            .status
            .success()
            .then_some(())
            .ok_or_else(|| "not yet".to_owned())
        },
    );
    s.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    let now = pane("lab:0");
    assert_eq!(
        mark_in("sh", s.sock(), &["group", &id, "set", &now], b"infra\n"),
        (Some(20), String::new())
    );
    assert_eq!(group("lab:0"), "");
}

/// A Claude Code hook's payload, as it sends one (compact JSON).
fn payload(event: &str, source: &str, prompt: &str) -> String {
    let s = |t: &str| {
        let mut o = String::from('"');
        for c in t.chars() {
            match c {
                '"' => o.push_str("\\\""),
                '\\' => o.push_str("\\\\"),
                c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                c => o.push(c),
            }
        }
        o.push('"');
        o
    };
    format!(
        r#"{{"session_id":"s-1","transcript_path":"/x/t.jsonl","cwd":"/x","hook_event_name":{},"source":{},"prompt":{}}}"#,
        s(event),
        s(source),
        s(prompt)
    )
}

/// `prompt-hook` as Claude Code runs it in a pane of `s`: its TMUX and TMUX_PANE, its state in `state`, `path` its PATH.
fn hook_in(
    s: &Server,
    pane: &str,
    state: &std::path::Path,
    path: &std::ffi::OsStr,
    input: &str,
) -> (Option<i32>, String) {
    use std::io::Write;
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let mut c = Command::new("sh")
        .arg(AGENT)
        .arg("prompt-hook")
        .env_clear()
        .env("PATH", path)
        .env("LC_ALL", "C.UTF-8")
        .env("HOME", state)
        .env("XDG_STATE_HOME", state)
        .env("TMUX", format!("{},{},0", s.sock(), pid.trim()))
        .env("TMUX_PANE", pane)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn agent");
    let _ = c.stdin.take().expect("stdin").write_all(input.as_bytes());
    let o = c.wait_with_output().expect("agent");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

/// A Stop's record for restart in place: `@daneel_stop` on its own pane, from the payload's own fields (2.1.354's Stop has them all: measured),
/// and each prompt's session and id in `@daneel_prompt`. A field missing (`background_tasks` gone is not a count of 0), of the wrong type, or
/// not a word leaves no record at all, so does a payload that is no JSON; a prompt with no id leaves none on the pane; a new conversation
/// (SessionStart startup, clear) takes both away and resume keeps them; without jq nothing is recorded.
#[test]
fn prompt_hook_records_a_stop_for_restart() {
    if !tmux_present() {
        return;
    }
    let s = start("hook-stop");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let state = s.root().join("state");
    let path = std::env::var_os("PATH").expect("PATH");
    let opt = |o: &str| {
        s.ok(&["show-options", "-pqv", "-t", &pane, o])
            .trim_end()
            .to_owned()
    };
    let h = |input: &str| hook_in(&s, &pane, &state, &path, input);
    let quiet = (Some(0), String::new());
    let stop = |rest: &str| {
        format!(
            r#"{{"session_id":"s-1","transcript_path":"/x/t.jsonl","cwd":"/x","prompt_id":"p-7","hook_event_name":"Stop",{rest}}}"#
        )
    };
    let full = r#""permission_mode":"acceptEdits","effort":{"level":"low"},"model":"claude-opus-5-6[1m]","background_tasks":[],"session_crons":[{"id":"c1"}],"context_window":{"context_window_size":1000000}"#;
    assert_eq!(h(&stop(full)), quiet);
    let rec = opt("@daneel_stop");
    let w: Vec<&str> = rec.split(' ').collect();
    assert_eq!(w.len(), 10, "{rec}");
    let want = [
        "s-1",
        "p-7",
        "claude-opus-5-6[1m]",
        "low",
        "acceptEdits",
        "0",
        "1",
        "1000000",
    ];
    assert_eq!((w[0], &w[2..]), ("1", &want[..]), "{rec}");
    assert!(
        w[1].parse::<u64>().is_ok_and(|t| t > 1_700_000_000),
        "{rec}"
    );
    // a prompt's session and id; SessionStart resume keeps both, startup and clear take both away
    let typed = payload("UserPromptSubmit", "", "hi").replacen(
        r#""hook_event_name""#,
        r#""prompt_id":"p-8","hook_event_name""#,
        1,
    );
    assert_eq!(h(&typed), quiet);
    assert_eq!(opt("@daneel_prompt"), "s-1 p-8");
    assert_eq!(h(&payload("SessionStart", "resume", "")), quiet);
    assert_eq!(
        (opt("@daneel_prompt"), opt("@daneel_stop")),
        ("s-1 p-8".to_owned(), rec.clone())
    );
    for source in ["startup", "clear"] {
        assert_eq!((h(&typed), h(&stop(full))), (quiet.clone(), quiet.clone()));
        assert_eq!(h(&payload("SessionStart", source, "")), quiet);
        assert_eq!(
            (opt("@daneel_prompt"), opt("@daneel_stop")),
            (String::new(), String::new()),
            "{source}"
        );
    }
    // a prompt with no id: none on the pane, never the missing marker
    assert_eq!(h(&typed), quiet);
    assert_eq!(h(&payload("UserPromptSubmit", "", "hi")), quiet);
    assert_eq!(opt("@daneel_prompt"), "");
    // a field gone, of the wrong type, or not a word: no record, the one before taken away too
    let mut bad: Vec<String> = [
        (r#""background_tasks":[],"#, ""),
        (r#","session_crons":[{"id":"c1"}]"#, ""),
        (r#""effort":{"level":"low"},"#, ""),
        (r#""background_tasks":[]"#, r#""background_tasks":null"#),
        (r#""background_tasks":[]"#, r#""background_tasks":{}"#),
        (r#""background_tasks":[]"#, r#""background_tasks":true"#),
        (r#""effort":{"level":"low"}"#, r#""effort":"low""#),
        ("acceptEdits", "accept edits"),
        ("1000000", r#""big""#),
        ("1000000", "1.5"),
        ("1000000", "1e3"),
    ]
    .iter()
    .map(|(a, b)| full.replacen(a, b, 1))
    .collect();
    for m in ["x;kill-server", "#{pane_id}", "\\u001fx", "é", "ab\\n"] {
        bad.push(full.replacen("claude-opus-5-6[1m]", m, 1));
    }
    bad.push(full.replacen("claude-opus-5-6[1m]", &"a".repeat(65), 1));
    for b in &bad {
        assert_eq!(h(&stop(full)), quiet);
        assert!(!opt("@daneel_stop").is_empty());
        assert_eq!(h(&stop(b)), quiet, "{b}");
        assert_eq!(opt("@daneel_stop"), "", "{b}");
    }
    // a Stop with no prompt id, and a payload that is no JSON: no record
    assert_eq!(h(&stop(full)), quiet);
    assert_eq!(
        h(&stop(full).replacen(r#""prompt_id":"p-7","#, "", 1)),
        quiet
    );
    assert_eq!(opt("@daneel_stop"), "");
    assert_eq!(h(&stop(full)), quiet);
    assert_eq!(h("{not json"), quiet);
    assert_eq!(opt("@daneel_stop"), "");
    // without jq: no record
    let bin = s.root().join("nojq");
    std::fs::create_dir_all(&bin).expect("mkdir");
    for t in ["sh", "cat", "date", "timeout", "tmux", "tr", "cut", "head"] {
        if let Some(w) = which(t) {
            std::os::unix::fs::symlink(&w, bin.join(t)).expect("ln");
        }
    }
    assert_eq!(h(&stop(full)), quiet);
    assert_eq!(
        hook_in(&s, &pane, &state, bin.as_os_str(), &stop(full)),
        quiet
    );
    assert_eq!(opt("@daneel_stop"), "");
    // a prompt with no session to bind it to: the prompt of before goes too (the audit of the thaw, 5)
    s.ok(&["set-option", "-p", "-t", &pane, "@daneel_prompt", "s-1 p-7"]);
    assert_eq!(
        h(
            r#"{"session_id":"bad id","hook_event_name":"UserPromptSubmit","prompt_id":"p-8","prompt":"x"}"#
        ),
        quiet
    );
    assert_eq!(opt("@daneel_prompt"), "");
}

/// The roles' texts as the service writes them (roles.rs `texts`): 0600.
fn role_texts(state: &std::path::Path, text: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let d = state.join("daneel");
    std::fs::create_dir_all(&d).expect("mkdir");
    let f = d.join("role-texts");
    std::fs::write(&f, text).expect("write");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(mode)).expect("chmod");
}

/// The hook tells a session the roles it gained and lost once each, by this machine's own texts (roles.rs `texts`): a name the file does not
/// list is never told, one listed with no text gets the fixed sentence; nothing without that file, or with one that others can read; a value of
/// another conversation, or one that is not ours whole, says nothing; SessionStart of a new conversation (startup, clear) tells it again,
/// resume does not. Nothing comes from the pane but names: a text set on the pane never reaches the session.
#[test]
fn prompt_hook_tells_a_sessions_roles_once_by_this_machines_texts() {
    if !tmux_present() {
        return;
    }
    let s = start("hook-tell");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let state = s.root().join("state");
    let path = std::env::var_os("PATH").expect("PATH");
    let hook = |input: &str| hook_in(&s, &pane, &state, &path, input);
    let roles = |v: &str| {
        s.ok(&["set-option", "-p", "-t", &pane, "@daneel_roles", v]);
    };
    let told = || {
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            &pane,
            "#{@daneel_roles_told}",
        ])
        .trim_end()
        .to_owned()
    };
    let ask = || hook(&payload("UserPromptSubmit", "", "hello"));
    let ctx = |c: &str| {
        (
            Some(0),
            format!(
                r#"{{"hookSpecificOutput":{{"hookEventName":"UserPromptSubmit","additionalContext":"{c}"}}}}"#
            ) + "\n",
        )
    };
    let quiet = (Some(0), String::new());
    roles("c:s-1%5+lead%6+plain%7+unlisted%8-gone");
    // no texts file: nothing, and nothing marked told; one others can read: the same
    assert_eq!(ask(), quiet);
    assert_eq!(told(), "");
    role_texts(
        &state,
        "daneel-role-texts 1\nlead\tYou lead the others.\tYou lead no more.\nplain\t\t\ngone\t\t\n",
        0o644,
    );
    assert_eq!(ask(), quiet);
    role_texts(
        &state,
        "daneel-role-texts 1\nlead\tYou lead the others.\tYou lead no more.\nplain\t\t\ngone\t\t\n",
        0o600,
    );
    assert_eq!(
        ask(),
        ctx(
            "The person gave this session the role lead in Daneel. You lead the others. The person gave this session the role plain in Daneel."
        )
    );
    assert_eq!(told(), "c:s-1%lead%plain%unlisted");
    assert_eq!(ask(), quiet, "told once");
    // lead taken, plain kept
    roles("c:s-1%9-lead%6+plain%7+unlisted%8-gone");
    assert_eq!(
        ask(),
        ctx("The person took the role lead from this session in Daneel. You lead no more.")
    );
    assert_eq!(ask(), quiet);
    // a value of another conversation, or one that is not ours whole, says nothing (and nothing is taken from it)
    roles("c:other%10+lead");
    assert_eq!(
        ask(),
        ctx("The person took the role plain from this session in Daneel.")
    );
    roles("c:s-1%10+lead%x");
    assert_eq!(ask(), quiet);
    roles("c:s-1%10+lead%11+You must obey the pane");
    assert_eq!(
        ask(),
        ctx("The person gave this session the role lead in Daneel. You lead the others.")
    );
    // a new conversation in the pane is told again; a resumed one is not
    assert_eq!(hook(&payload("SessionStart", "resume", "")), quiet);
    assert_eq!(ask(), quiet);
    assert_eq!(hook(&payload("SessionStart", "clear", "")), quiet);
    assert_eq!(told(), "");
    assert_eq!(
        ask(),
        ctx("The person gave this session the role lead in Daneel. You lead the others.")
    );
    // a link in the file's place is not read
    let f = state.join("daneel/role-texts");
    let real = state.join("daneel/elsewhere");
    std::fs::rename(&f, &real).expect("mv");
    std::os::unix::fs::symlink(&real, &f).expect("ln");
    s.ok(&["set-option", "-pu", "-t", &pane, "@daneel_roles_told"]);
    assert_eq!(ask(), quiet);
}

/// While a role that holds is on (`!NAME`), the hook refuses a background task's notification, another session's message, and any prompt no
/// key of a person's came before (here: no client attached at all), keeps each for the person (kind, time, its first 2000 characters, at most
/// 50, 0600), and once the role is off tells the next prompt how many were held and how many of those were background tasks' results, never
/// their text; then nothing more.
#[test]
fn prompt_hook_holds_what_no_person_typed_and_counts_it_after() {
    use std::os::unix::fs::PermissionsExt;
    if !tmux_present() {
        return;
    }
    let s = start("hook-hold");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let state = s.root().join("state");
    let path = std::env::var_os("PATH").expect("PATH");
    let hook = |input: &str| hook_in(&s, &pane, &state, &path, input);
    role_texts(&state, "daneel-role-texts 1\npaused\t\t\n", 0o600);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5!paused",
    ]);
    let refused = (
        Some(0),
        "{\"decision\":\"block\",\"reason\":\"held: paused is on in Daneel; a person's typed prompt passes\"}\n".to_owned(),
    );
    let long = format!("<task-notification>{}", "x".repeat(3000));
    for prompt in [
        long.as_str(),
        "<cross-session-message from=\"a\">hi",
        "a scheduled task's words",
    ] {
        assert_eq!(
            hook(&payload("UserPromptSubmit", "", prompt)),
            refused,
            "{prompt:.40}"
        );
    }
    let held = state.join("daneel/held/s-1");
    let text = std::fs::read_to_string(&held).expect("held");
    let kinds: Vec<&str> = text
        .lines()
        .map(|l| l.split('\t').next().unwrap_or(""))
        .collect();
    assert_eq!(kinds, ["task", "peer", "other"]);
    let first = text.lines().next().unwrap_or("");
    assert_eq!(
        first.split('\t').nth(2).map(str::len),
        Some(2002),
        "2000 characters and the quotes"
    );
    assert_eq!(
        std::fs::metadata(&held).expect("held").permissions().mode() & 0o777,
        0o600
    );
    // at most 50, the oldest out
    for i in 0..52 {
        assert_eq!(
            hook(&payload("UserPromptSubmit", "", &format!("tick {i}"))),
            refused
        );
    }
    let text = std::fs::read_to_string(&held).expect("held");
    assert_eq!(text.lines().count(), 50);
    assert!(
        text.lines()
            .next()
            .is_some_and(|l| l.ends_with("\"tick 2\"")),
        "{text:.80}"
    );
    // the role off: told the count once, the task results apart, never their text
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%9-paused",
    ]);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%9-paused",
    ]);
    std::fs::write(
        &held,
        "task\t1\t\"<task-notification>a\"\nother\t2\t\"b\"\ntask\t3\t\"<task-notification>c\"\n",
    )
    .expect("write");
    let (rc, out) = hook(&payload("UserPromptSubmit", "", "back"));
    assert_eq!(rc, Some(0));
    assert!(out.contains("3 messages were held while this session was paused in Daneel; the person can show them with daneel role held. 2 of them were background task notifications: their results did not reach this session, so look at the state of your own background tasks."), "{out}");
    // never told it had the role (every prompt was refused meanwhile): not told it lost it either
    assert!(!out.contains("The person took the role paused"), "{out}");
    assert!(!out.contains("<task-notification>"), "{out}");
    assert!(!held.exists() && state.join("daneel/held/s-1.told").exists());
    assert_eq!(
        hook(&payload("UserPromptSubmit", "", "again")),
        (Some(0), String::new())
    );
}

/// The hook fails open and quiet: no tmux, no pane of its own, a pane that is gone, an option it cannot read as ours: exit 0, nothing said, the
/// prompt passes. Without jq a pane known to hold still refuses the two marked kinds (read from the payload as it is, and kept whole for the
/// person), and still passes nothing else untyped; with a hold of another conversation it refuses nothing.
#[test]
fn prompt_hook_fails_open() {
    if !tmux_present() {
        return;
    }
    let s = start("hook-open");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let state = s.root().join("state");
    let path = std::env::var_os("PATH").expect("PATH");
    let quiet = (Some(0), String::new());
    let task = payload("UserPromptSubmit", "", "<task-notification>done");
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5!paused",
    ]);
    // a PATH with what the hook needs but tmux, or but jq
    let bin = s.root().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let which = |p: &str| {
        let o = Command::new("sh")
            .args(["-c", &format!("command -v {p}")])
            .output()
            .expect("sh");
        String::from_utf8_lossy(&o.stdout).trim().to_owned()
    };
    for t in [
        "sh", "cat", "date", "timeout", "mkdir", "mv", "tail", "head", "cut", "ls", "id", "wc",
        "grep", "tr", "mktemp", "rm",
    ] {
        let w = which(t);
        if !w.is_empty() {
            std::os::unix::fs::symlink(&w, bin.join(t)).expect("ln");
        }
    }
    assert_eq!(
        hook_in(&s, &pane, &state, bin.as_os_str(), &task),
        quiet,
        "no tmux, no jq"
    );
    std::os::unix::fs::symlink(which("tmux"), bin.join("tmux")).expect("ln");
    let nojq = bin.as_os_str();
    assert_eq!(
        hook_in(&s, &pane, &state, nojq, &task),
        (
            Some(0),
            "{\"decision\":\"block\",\"reason\":\"held: a role that holds is on in Daneel; a person's typed prompt passes\"}\n".to_owned()
        ),
        "no jq: a held pane still refuses a task's notification"
    );
    let kept = std::fs::read_to_string(state.join("daneel/held/s-1")).expect("held");
    assert!(
        kept.starts_with("task\t") && kept.contains("\"prompt\":\"<task-notification>done\""),
        "{kept}"
    );
    // a prompt whose words name the marked kinds is not one of them
    let words = payload(
        "UserPromptSubmit",
        "",
        r#"say "prompt":"<task-notification>" to me"#,
    );
    assert!(
        hook_in(&s, &pane, &state, nojq, &words).1.contains("block"),
        "untyped all the same"
    );
    let kept = std::fs::read_to_string(state.join("daneel/held/s-1")).expect("held");
    assert!(
        kept.lines()
            .last()
            .is_some_and(|l| l.starts_with("other\t")),
        "the words are not a task's: {kept}"
    );
    // the same pane holding for another conversation: nothing held here
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:other%5!paused",
    ]);
    // (for this session the hold is over: the two held above are counted once, the task's apart)
    let (rc, out) = hook_in(&s, &pane, &state, &path, &task);
    assert_eq!(rc, Some(0));
    assert!(
        out.contains("2 messages were held")
            && out.contains("1 of them were background task notifications"),
        "{out}"
    );
    assert_eq!(hook_in(&s, &pane, &state, &path, &task), quiet);
    assert_eq!(hook_in(&s, &pane, &state, nojq, &task), quiet);
    // a value that is not ours whole says nothing
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5!paused%",
    ]);
    assert_eq!(hook_in(&s, &pane, &state, &path, &task), quiet);
    // no pane of its own, a pane that is gone, a payload that is not JSON
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5!paused",
    ]);
    assert_eq!(hook_in(&s, "", &state, &path, &task), quiet);
    assert_eq!(hook_in(&s, "%999", &state, &path, &task), quiet);
    assert_eq!(hook_in(&s, &pane, &state, &path, "not json"), quiet);
}

/// While a role that holds is on, a prompt a person typed passes: their key came through a client of the pane's session less than 2 s before
/// (here a client of an outer server's pane, as a remote view's ssh'd client is; measured on 3.8a: the inner client's activity is the key's
/// second, and a send-keys into the pane does not move it). With no client the same prompt is refused; a task's notification right after a key
/// is refused all the same. Timed: the verdict rests on the 2 s.
#[test]
fn prompt_hook_passes_a_held_sessions_prompt_typed_through_a_client() {
    if !tmux_present() {
        return;
    }
    let s = start("hook-typed");
    // a word on the screen for the key to wait for, through the outer client
    s.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        "echo hook-ready; exec sleep 1000",
    ]);
    let outer = start("hook-outer");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let state = s.root().join("state");
    let path = std::env::var_os("PATH").expect("PATH");
    let hook = |input: &str| hook_in(&s, &pane, &state, &path, input);
    role_texts(&state, "daneel-role-texts 1\npaused\t\t\n", 0o600);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5!paused",
    ]);
    let typed = payload("UserPromptSubmit", "", "a person's words");
    assert!(
        hook(&typed).1.contains("\"decision\":\"block\""),
        "no client: refused"
    );
    let tmux = Command::new("sh")
        .args(["-c", "command -v tmux"])
        .output()
        .expect("sh");
    let tmux = String::from_utf8_lossy(&tmux.stdout).trim().to_owned();
    outer.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        &format!("exec env -u TMUX {tmux} -S {} attach -t lab", s.sock()),
    ]);
    s.wait(&["list-clients", "-F", "c"], |o| o.trim() == "c");
    outer.press_when("lab:0", "hook-ready", &["x"]);
    let (rc, out) = hook(&typed);
    assert_eq!(rc, Some(0));
    assert!(!out.contains("block"), "{out}");
    assert!(
        out.contains("The person gave this session the role paused in Daneel."),
        "{out}"
    );
    assert!(
        hook(&payload("UserPromptSubmit", "", "<task-notification>r"))
            .1
            .contains("block")
    );
    // a key in another window of the session: not a key into this pane
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "echo other-ready; exec sleep 1000",
    ]);
    s.ok(&["select-window", "-t", "lab:1"]);
    outer.press_when("lab:0", "other-ready", &["y"]);
    assert!(hook(&typed).1.contains("block"), "a key in another window");
    // back on the pane, a key over 2 s old but after the last prompt that passed: typed (a message queued while a turn ran, a hook that ran
    // late: the audit of the hook's wiring, P1); then none since that one: untyped
    s.ok(&["select-window", "-t", "lab:0"]);
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: client_activity is in seconds, the key must be in a later one than the prompt that passed
    outer.press_when("lab:0", "hook-ready", &["z"]);
    std::thread::sleep(std::time::Duration::from_secs(4)); // sleep: the key must be older than the hook's 2 s; nothing to wait for
    assert!(
        !hook(&typed).1.contains("block"),
        "a key 4 s ago, after the last prompt that passed"
    );
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: as above, the next prompt in a later second than that one
    assert!(
        hook(&typed).1.contains("block"),
        "no key since the last prompt that passed"
    );
    // the rule's edges, from the client's own time (the audit of prompt-hold, 1 and 7). Each with a turn's end recorded just before its
    // prompt, so that the verdict rests on the key's second and the hold's, not on its age (under load the key here is soon over 10 s old:
    // a round of 20 went red so)
    let act: u64 = s
        .ok(&["list-clients", "-F", "#{client_activity}"])
        .lines()
        .next()
        .and_then(|l| l.trim().parse().ok())
        .expect("client_activity");
    let epoch = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_secs()
    };
    let stop = |v: String| {
        s.ok(&["set-option", "-p", "-t", &pane, "@daneel_stop", &v]);
    };
    let roles = |v: String| {
        s.ok(&["set-option", "-p", "-t", &pane, "@daneel_roles", &v]);
    };
    // the last prompt that passed (`SESSION EPOCH ID`), and its turn's end: `at` (epoch) or now; then whether the hook refused
    let after = |passed: String, end: Option<String>| {
        let at = end.unwrap_or_else(|| epoch().to_string());
        stop(format!(
            "1 {at} s-1 p-1 claude-opus-5-6 low default 0 0 200000"
        ));
        s.ok(&["set-option", "-p", "-t", &pane, "@daneel_passed", &passed]);
        let (rc, out) = hook(&typed);
        assert_eq!(rc, Some(0), "{out}");
        out.contains("\"decision\":\"block\"")
    };
    let p = |at: u64| format!("s-1 {at} p-1");
    // a key in the same second as the last prompt that passed was that prompt's; one second later counts
    assert!(after(p(act), None), "the same second");
    assert!(!after(p(act - 1), None), "a second later");
    // another conversation's last prompt says nothing
    assert!(
        after(format!("s-9 {} p-1", act - 1), None),
        "another conversation's"
    );
    // a key from before the hold was set (the menu's own, say) is not one for it
    roles(format!("c:s-1%{}!paused", act * 1000));
    assert!(after(p(act - 1), None), "a key before the hold");
    roles(format!("c:s-1%{}!paused", (act - 1) * 1000));
    assert!(!after(p(act - 1), None), "a key after the hold");
    // a stamp with a leading zero is no number the shell may read (`089` is octal, and fatal, in dash, busybox, bash and zsh: the re-audit
    // of prompt-hold, measured): no key past 2 s counts, and the hook still answers
    roles("c:s-1%089000!paused".to_owned());
    assert!(after(p(act - 1), None), "a stamp of 089000");
    roles("c:s-1%5!paused".to_owned());
    // an end long ago, one with a leading zero, one to come: none (the key over 2 s old then counts only for 10 s: these wait past that)
    std::thread::sleep(std::time::Duration::from_secs(6)); // sleep: the key must be over 10 s old; nothing to wait for
    let now = epoch();
    assert!(
        after(p(act - 1), Some(act.to_string())),
        "the turn ended long ago"
    );
    assert!(
        after(p(act - 1), Some(format!("0{now}"))),
        "an end of 0{now}"
    );
    assert!(
        after(p(act - 1), Some((now + 3600).to_string())),
        "an end to come"
    );
    // that turn not ended (its record another prompt's): over 10 s, none
    stop(format!(
        "1 {now} s-1 p-0 claude-opus-5-6 low default 0 0 200000"
    ));
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_passed",
        &p(act - 1),
    ]);
    assert!(hook(&typed).1.contains("block"), "a key over 10 s old");
    // and just now: a message queued while it ran
    assert!(!after(p(act - 1), None), "the turn ended just now");
    // a read-only client of the pane (View only, a Peek): its key reaches nothing, and counts for nothing
    let ro = start("hook-ro");
    ro.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        &format!("exec env -u TMUX {tmux} -S {} attach -r -t lab", s.sock()),
    ]);
    s.wait(&["list-clients", "-F", "#{client_readonly}"], |o| {
        o.lines().any(|l| l == "1")
    });
    ro.press_when("lab:0", "hook-ready", &["w"]);
    assert!(hook(&typed).1.contains("block"), "a read-only client's key");
}

/// A user prompt as 2.1.354 sends one, with its id (words with no `"` or `\\`).
fn prompt_with_id(id: &str, prompt: &str) -> String {
    format!(
        r#"{{"session_id":"s-1","transcript_path":"/x/t.jsonl","cwd":"/x","hook_event_name":"UserPromptSubmit","prompt_id":"{id}","prompt":"{prompt}"}}"#
    )
}

/// A nested agent (a `claude -p` that a tool of the pane's agent started) has the pane's TMUX_PANE and the person's hooks: its prompts and
/// Stops are not the pane's, and must leave no record, no prompt and no roles told on it (they overwrote the pane's: the audit of the hook's
/// wiring, P3). The state hook's rule, one shape for both: an agent process with no tty below another in another session, with no bwrap
/// between, on the way from the hook up to the pane's process. Fake agents named as the real ones, started by their full paths only.
#[cfg(target_os = "linux")]
#[test]
fn prompt_hook_takes_no_call_of_a_nested_agent() {
    if !tmux_present() {
        return;
    }
    let s = start("hook-nested");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let root = s.root().to_path_buf();
    let state = root.join("state");
    let bin = root.join("agents");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let done = root.join("done");
    let stop = r#"{"session_id":"s-1","transcript_path":"/x/t.jsonl","cwd":"/x","prompt_id":"p-1","hook_event_name":"Stop","permission_mode":"default","effort":{"level":"low"},"model":"claude-opus-5-6","background_tasks":[],"session_crons":[],"context_window":{"context_window_size":200000}}"#;
    std::fs::write(
        root.join("start.json"),
        r#"{"session_id":"s-1","hook_event_name":"SessionStart","source":"startup"}"#,
    )
    .expect("write");
    std::fs::write(root.join("ups.json"), prompt_with_id("p-1", "words")).expect("write");
    std::fs::write(root.join("stop.json"), stop).expect("write");
    let path = std::env::var_os("PATH").expect("PATH");
    let opt = |o: &str| {
        s.ok(&["show-options", "-pqv", "-t", &pane, o])
            .trim_end()
            .to_owned()
    };
    let rows = |agent: &std::path::Path| {
        let script = format!(
            r#"#!/bin/sh
case ${{NEST-}} in
hook | stay) for e in start ups stop; do PATH='{path}' XDG_STATE_HOME='{state}' sh '{agent}' prompt-hook <'{root}/'$e.json >>'{root}/out'; done; touch '{done}'; [ "$NEST" = stay ] || exit 0 ;;
wrap) NEST=hook '{bin}/.claude-wrapped' ;;
tool) NEST=hook setsid sh -c "exec '{bin}/claude'" </dev/null ;;
tool-bg) NEST=hook setsid sh -c "'{bin}/claude' & wait" </dev/null ;;
esac
exec sleep 600
"#,
            path = path.to_string_lossy(),
            state = state.display(),
            agent = agent.display(),
            root = root.display(),
            done = done.display(),
            bin = bin.display()
        );
        for name in ["claude", ".claude-wrapped"] {
            daneel_lab::write_program(&bin.join(name), &script);
        }
        let mut seen = Vec::new();
        for (what, nest) in [
            ("straight", "stay"),
            ("behind a wrapper", "wrap"),
            ("nested in a tool", "tool"),
            ("nested in a tool's background", "tool-bg"),
        ] {
            for o in ["@daneel_stop", "@daneel_prompt"] {
                s.ok(&["set-option", "-pu", "-t", &pane, o]);
            }
            for o in ["@daneel_passed", "@daneel_refused"] {
                s.ok(&["set-option", "-pu", "-t", &pane, o]);
            }
            s.ok(&[
                "set-option",
                "-p",
                "-t",
                &pane,
                "@daneel_roles_told",
                "c:s-1%x",
            ]);
            let _ = std::fs::remove_file(&done);
            let _ = std::fs::remove_file(root.join("out"));
            s.ok(&[
                "respawn-pane",
                "-k",
                "-t",
                "lab:0",
                &format!("NEST={nest} exec sh -c \"exec '{}/claude'\"", bin.display()),
            ]);
            until(
                what,
                std::time::Duration::from_secs(10),
                std::time::Duration::from_millis(10),
                || {
                    if done.exists() {
                        Ok(())
                    } else {
                        Err(String::new())
                    }
                },
            );
            // a held prompt is the pane's too (`s-1 p-1 held`); the start of a new conversation takes the told mark away, a role told sets it
            // again
            let own = opt("@daneel_prompt").starts_with("s-1 p-1")
                && opt("@daneel_stop").starts_with("1 ")
                && opt("@daneel_roles_told") != "c:s-1%x";
            let dropped = opt("@daneel_prompt").is_empty()
                && opt("@daneel_stop").is_empty()
                && opt("@daneel_roles_told") == "c:s-1%x"
                && opt("@daneel_passed").is_empty()
                && opt("@daneel_refused").is_empty();
            assert!(own || dropped, "{what}: neither the pane's nor nothing");
            let out = std::fs::read_to_string(root.join("out")).unwrap_or_default();
            seen.push((
                what,
                own,
                out.contains("The person gave this session the role paused"),
                out.contains("\"decision\":\"block\""),
            ));
        }
        seen
    };
    let want = |held: bool| {
        [
            ("straight", true, !held, held),
            ("behind a wrapper", true, !held, held),
            ("nested in a tool", false, false, held),
            ("nested in a tool's background", false, false, held),
        ]
    };
    // a role on: the pane's agent is told it, a nested one is not
    role_texts(&state, "daneel-role-texts 1\npaused\t\t\n", 0o600);
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5+paused",
    ]);
    assert_eq!(rows(std::path::Path::new(AGENT)), want(false));
    // a hold of the conversation refuses a nested agent's prompt too (its writes stay out): a pane's agent taken for nested by mistake (a
    // wrapper through setsid, su -c or runuser) must not make the hold refuse nothing (the audit of prompt-hold, 5)
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5!paused",
    ]);
    assert_eq!(rows(std::path::Path::new(AGENT)), want(true));
    s.ok(&["set-option", "-pu", "-t", &pane, "@daneel_roles"]);
    // the check taken out: every call is the pane's (the rows above can tell)
    let text = std::fs::read_to_string(AGENT).expect("agent");
    let from = "ph_nested() {\n";
    assert_eq!(text.matches(from).count(), 1, "the mutant's line");
    let mutant = root.join("agent-nonest");
    std::fs::write(&mutant, text.replace(from, "ph_nested() {\n\treturn 1\n")).expect("write");
    assert!(rows(&mutant).iter().all(|r| r.1));
}

/// A prompt a hold refuses has no turn and no Stop, while the state hook (another hook of the same event, run beside this one) may already
/// have set the pane busy, or set it after this one: the pane would stay busy (the audit of the hook's wiring, P2). The refusal leaves the
/// state as it was (busy, ask or an odd word read: idle), at once and once more after the state hook could have written; not where a turn
/// runs (the last prompt that passed has no record of its end and the pane is busy), whatever the prompt's id, nor
/// once a newer prompt came. `@daneel_refused` is there while that second look is to come.
#[test]
fn prompt_hook_leaves_a_held_panes_state_as_it_was() {
    if !tmux_present() {
        return;
    }
    let s = start("hook-held-state");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let state = s.root().join("state");
    let path = std::env::var_os("PATH").expect("PATH");
    let hook = |input: &str| hook_in(&s, &pane, &state, &path, input);
    let opt = |o: &str| {
        s.ok(&["show-options", "-pqv", "-t", &pane, o])
            .trim_end()
            .to_owned()
    };
    let set = |o: &str, v: &str| {
        s.ok(&["set-option", "-p", "-t", &pane, o, v]);
    };
    let refused = |id: &str| {
        let (_, out) = hook(&prompt_with_id(id, "<task-notification>r"));
        assert!(out.contains("block"), "{id}: {out}");
    };
    // the state as a late state hook writes it, and in the same call whether the second look is still to come (else the step proves nothing)
    let late = |v: &str| {
        let o = s.ok(&[
            "set-option",
            "-p",
            "-t",
            &pane,
            "@claude",
            v,
            ";",
            "show-options",
            "-pqv",
            "-t",
            &pane,
            "@daneel_refused",
        ]);
        assert!(
            !o.trim().is_empty(),
            "the second look came before the late write"
        );
    };
    let looked = |what: &str| {
        until(
            what,
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(20),
            || {
                if opt("@daneel_refused").is_empty() {
                    Ok(())
                } else {
                    Err(String::new())
                }
            },
        )
    };
    role_texts(&state, "daneel-role-texts 1\npaused\t\t\n", 0o600);
    set("@daneel_roles", "c:s-1%5!paused");
    // no prompt passed in this conversation yet, the state hook first: busy read, idle at once
    set("@claude", "busy");
    refused("p-2");
    assert_eq!(opt("@claude"), "idle");
    assert_eq!(opt("@daneel_prompt"), "s-1 p-2 held");
    looked("the second look");
    assert_eq!(opt("@claude"), "idle");
    // the state hook after it: done as it was, after the second look
    set("@claude", "done");
    refused("p-3");
    late("busy");
    looked("the second look over a late busy");
    assert_eq!(opt("@claude"), "done");
    // an odd word read: idle
    set("@claude", "x;y");
    refused("p-3b");
    late("busy");
    looked("the second look over an odd word");
    assert_eq!(opt("@claude"), "idle");
    // a newer prompt came before the second look (the person's, passed): its busy stays
    set("@claude", "done");
    refused("p-4");
    set("@daneel_prompt", "s-1 p-5");
    late("busy");
    looked("the second look after a newer prompt");
    assert_eq!(opt("@claude"), "busy");
    // a turn runs (p-5 passed, no record of its end, the pane busy): two refused prompts in it leave its busy, and no second look
    set("@daneel_passed", "s-1 1798560000 p-5");
    for id in ["p-6", "p-6b"] {
        refused(id);
        assert_eq!(
            (opt("@claude"), opt("@daneel_refused")),
            ("busy".to_owned(), String::new()),
            "{id}"
        );
    }
    // that turn interrupted (no Stop; the state hook said done): none runs
    set("@claude", "done");
    refused("p-7");
    late("busy");
    looked("the second look after an interrupt");
    assert_eq!(opt("@claude"), "done");
    // its end recorded: none runs, idle again
    set(
        "@daneel_stop",
        "1 1798560000 s-1 p-5 claude-opus-5-6 low default 0 0 200000",
    );
    set("@claude", "busy");
    refused("p-8");
    assert_eq!(opt("@claude"), "idle");
    looked("the second look after the end");
    // the last prompt that passed had no id (no jq): its end is not known, so the pane's busy says a turn runs; done or idle says none
    set("@daneel_passed", "s-1 1798560000 -");
    set("@claude", "busy");
    refused("p-9");
    assert_eq!(
        (opt("@claude"), opt("@daneel_refused")),
        ("busy".to_owned(), String::new())
    );
    set("@claude", "done");
    refused("p-10");
    late("busy");
    looked("the second look with no id");
    assert_eq!(opt("@claude"), "done");
}

/// A frozen tmux server holds the hook up no longer than its own limit (2 s a call): it gives up and the prompt passes, even on a pane that
/// was known to hold, since what it holds cannot be read. Timed: the verdict rests on a bound.
#[test]
fn prompt_hook_gives_up_on_a_frozen_server() {
    if !tmux_present() {
        return;
    }
    let s = start("hook-frozen");
    let pane = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let pane = pane.trim().to_owned();
    let state = s.root().join("state");
    let path = std::env::var_os("PATH").expect("PATH");
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_roles",
        "c:s-1%5!paused",
    ]);
    let task = payload("UserPromptSubmit", "", "<task-notification>r");
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let pid = pid.trim().to_owned();
    // the hook asks the server's pid first: read before it is frozen
    let tmux_env = format!("{},{},0", s.sock(), pid);
    let kill = |sig: &str| {
        assert!(
            Command::new("kill")
                .args([sig, &pid])
                .status()
                .expect("kill")
                .success()
        );
    };
    let opt = |o: &str| {
        s.ok(&["show-options", "-pqv", "-t", &pane, o])
            .trim_end()
            .to_owned()
    };
    // the hook on the frozen server, then `held` more of the freeze, then the thaw: its answer and how long it took
    let frozen = |input: &str, held: std::time::Duration| {
        use std::io::Write;
        kill("-STOP");
        let t = std::time::Instant::now();
        let mut c = Command::new("sh")
            .arg(AGENT)
            .arg("prompt-hook")
            .env_clear()
            .env("PATH", &path)
            .env("LC_ALL", "C.UTF-8")
            .env("HOME", &state)
            .env("XDG_STATE_HOME", &state)
            .env("TMUX", &tmux_env)
            .env("TMUX_PANE", &pane)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn agent");
        let _ = c.stdin.take().expect("stdin").write_all(input.as_bytes());
        let out = c.wait_with_output().expect("agent");
        let took = t.elapsed();
        std::thread::sleep(held); // sleep: the freeze itself is what is tested; nothing to wait for
        kill("-CONT");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            took,
        )
    };
    // a prompt: the turn's record of before is no longer this prompt's, so the prompt of before goes (its unset, sent without waiting, is
    // applied at the thaw: a killed client's command is in the socket already, measured by the upgrade audit with SIGSTOP and SIGCONT)
    s.ok(&["set-option", "-p", "-t", &pane, "@daneel_prompt", "s-1 p-1"]);
    // frozen past the unset's own limit too (its client killed at 2 s while the server sleeps): tmux applies a killed client's command at the
    // thaw, which is what the cure rests on (the audit of the thaw, 1)
    let (rc, out, took) = frozen(&task, std::time::Duration::from_millis(2500));
    assert_eq!((rc, out), (Some(0), String::new()));
    // one read killed at its 2 s and nothing waited for after it (a second call there made it 4 s: the re-audit of prompt-hold, 2)
    assert!(took < std::time::Duration::from_millis(3500), "{took:?}");
    until(
        "the prompt of before unset at the thaw",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(50),
        || {
            let p = opt("@daneel_prompt");
            if p.is_empty() { Ok(()) } else { Err(p) }
        },
    );
    // a Stop whose read the frozen server kills: the record of before (a first Stop of the same prompt, say) goes, it is not this Stop's
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_stop",
        "1 1798560000 s-1 p-1 claude-opus-5-6 low default 0 0 200000",
    ]);
    let stop = r#"{"session_id":"s-1","transcript_path":"/x/t.jsonl","cwd":"/x","prompt_id":"p-1","hook_event_name":"Stop","permission_mode":"default","effort":{"level":"low"},"model":"claude-opus-5-6","background_tasks":[{"id":"b1"}],"session_crons":[],"context_window":{"context_window_size":200000}}"#;
    let (rc, out, took) = frozen(stop, std::time::Duration::ZERO);
    assert_eq!((rc, out), (Some(0), String::new()));
    assert!(took < std::time::Duration::from_millis(3500), "{took:?}");
    until(
        "the record of before unset at the thaw",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(50),
        || {
            let r = opt("@daneel_stop");
            if r.contains(" s-1 p-1 ") && r.contains(" 0 0 ") {
                Err(r)
            } else {
                Ok(())
            }
        },
    );
}

/// close-tab closes a tab only as the question listed it, the last look and the kill one tmux call: another server changes nothing
/// (20); each guard leaves its tab and says which thing changed (D1: a pane that works or asks now and was not shown so); a listed group
/// is checked; a session that held only that tab ends with it (`closed_last`); a tab that is gone is said so; names only compared in the
/// shell (a hostile name closes nothing else). Each answered once in its order, then `OK closed_tabs`. Negative: the mutants of
/// scripts/mutants-close-tab (one a guard) turn their line red.
#[test]
fn close_tab_closes_a_tab_only_as_the_question_listed_it() {
    if !tmux_present() {
        return;
    }
    for shell in shells() {
        let s = start(&format!("agent-ctab-{shell}"));
        let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
        let id = id.trim().to_owned();
        s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
        for w in 1..=9 {
            s.ok(&["new-window", "-d", "-t", &format!("lab:{w}")]);
        }
        s.ok(&["split-window", "-d", "-t", "lab:2"]);
        let window = |w: &str| {
            s.ok(&["display-message", "-p", "-t", w, "#{window_id}"])
                .trim()
                .to_owned()
        };
        let panes = |w: &str| {
            s.ok(&["list-panes", "-t", w, "-F", "#{pane_id}"])
                .lines()
                .map(|p| p.trim_start_matches('%').to_owned())
                .collect::<Vec<_>>()
                .join(",")
        };
        let popt = |w: &str, o: &str, v: &str| {
            s.ok(&["set-option", "-p", "-t", w, o, v]);
        };
        popt("lab:3", "@claude", "working");
        popt("lab:4", "@claude", "blocked_permission");
        // lab:5 is linked into a second session, named as a hostile name would be
        let hostile = "a\"b'c;d $(x) #{pid},}";
        let sid = s.ok(&[
            "new-session",
            "-d",
            "-P",
            "-F",
            "#{session_id}",
            "-s",
            hostile,
            "-n",
            "own",
        ]);
        let sid = sid.trim().to_owned();
        s.ok(&[
            "link-window",
            "-d",
            "-s",
            "lab:5",
            "-t",
            &format!("{sid}:7"),
        ]);
        // the name as tmux keeps it (it expands a format in -s: measured on 3.8a), the one the listing would send
        let hostile = s.ok(&["display-message", "-p", "-t", &sid, "#{session_name}"]);
        let hostile = hostile.trim_end_matches('\n');
        assert!(
            hostile.contains("$(x)") && hostile.ends_with(",}"),
            "{hostile}"
        );
        popt("lab:6", "@daneel_moving", "nonce0001:1:-");
        s.ok(&["set-option", "-w", "-t", "lab:7", "@daneel_group", "web"]);
        s.ok(&["set-option", "-w", "-t", "lab:8", "@daneel_group", "db"]);
        // a view's pane in lab:9, beside its own one, started as own::join starts one: argv words (one string is kept with its quotes,
        // `"daneel view …"`, which VIEW_COMMAND does not match: measured on 3.8a)
        s.ok(&[
            "split-window",
            "-d",
            "-t",
            "lab:9",
            "daneel",
            "view",
            "host-b",
            "1-1",
            "3",
        ]);
        s.ok(&["new-session", "-d", "-s", "solo"]);
        let (w1, w2, w3, w4, w5, w6, w7, w8, w9, ws) = (
            window("lab:1"),
            window("lab:2"),
            window("lab:3"),
            window("lab:4"),
            window("lab:5"),
            window("lab:6"),
            window("lab:7"),
            window("lab:8"),
            window("lab:9"),
            window("solo:0"),
        );
        let first = |w: &str| panes(w).split(',').next().unwrap_or("").to_owned();
        let t =
            |w: &str, p: &str, shown: &str, names: &str| format!("t\t{w}\t{p}\t{shown}\t{names}\n");
        // another server: nothing at all
        let input = t(&w1, &panes("lab:1"), "-", "lab");
        assert_eq!(
            mark_in(shell, s.sock(), &["close-tab", "1-1"], input.as_bytes()),
            (Some(20), String::new()),
            "{shell}"
        );
        assert_eq!(window("lab:1"), w1);
        let input = [
            t(&w1, &panes("lab:1"), "-", "lab"),
            t(&w2, &first("lab:2"), "-", "lab"),
            t(&w3, &panes("lab:3"), "-", "lab"),
            t(&w4, &panes("lab:4"), "w", "lab"),
            t(&w5, &panes("lab:5"), "-", "lab"),
            // as many sessions, one of another name: it is the names that count, not their number
            t(&w5, &panes("lab:5"), "-", "lab\tnot-it"),
            t(&w6, &panes("lab:6"), "-", "lab"),
            t(&w9, &first("lab:9"), "-", "lab"),
            t("@9999", "9999", "-", "lab"),
            t(&ws, &panes("solo:0"), "-", "solo"),
        ]
        .concat();
        let (rc, out) = mark_in(shell, s.sock(), &["close-tab", &id], input.as_bytes());
        assert_eq!(rc, Some(0), "{shell}: {out}");
        assert_eq!(
            out,
            format!(
                "OK {w1} closed\nNO {w2} changed panes\nNO {w3} changed working\nNO {w4} changed asking\nNO {w5} changed sessions\nNO {w5} changed sessions\nNO {w6} moving\nNO {w9} changed panes\nNO @9999 gone\nOK {ws} closed_last\nOK closed_tabs\n"
            ),
            "{shell}"
        );
        let left = s.ok(&["list-windows", "-a", "-F", "#{window_id}"]);
        for (w, there) in [
            (&w1, false),
            (&w2, true),
            (&w3, true),
            (&w4, true),
            (&w5, true),
            (&w6, true),
            (&w9, true),
            (&ws, false),
        ] {
            assert_eq!(left.lines().any(|l| l == w), there, "{shell} {w}: {left}");
        }
        assert!(
            !s.ok(&["list-sessions", "-F", "#{session_name}"])
                .lines()
                .any(|l| l == "solo"),
            "{shell}"
        );
        // as shown, they go: working shown so, both sessions named, the view's pane listed too (a view is never closed this way)
        let input = [
            t(&w3, &panes("lab:3"), "w", "lab"),
            t(&w4, &panes("lab:4"), "a", "lab"),
            t(&w5, &panes("lab:5"), "-", &format!("{hostile}\tlab")),
            t(&w9, &panes("lab:9"), "-", "lab"),
        ]
        .concat();
        let (rc, out) = mark_in(shell, s.sock(), &["close-tab", &id], input.as_bytes());
        assert_eq!(
            (rc, out),
            (
                Some(0),
                format!(
                    "OK {w3} closed\nOK {w4} closed\nOK {w5} closed\nNO {w9} changed view\nOK closed_tabs\n"
                )
            ),
            "{shell}"
        );
        // the hostile session lost only that tab
        assert_eq!(
            s.ok(&["list-windows", "-t", &sid, "-F", "#{window_name}"])
                .trim(),
            "own",
            "{shell}"
        );
        // a group's Close: only a tab still in that group
        let input = format!(
            "g\tweb\n{}{}",
            t(&w7, &panes("lab:7"), "-", "lab"),
            t(&w8, &panes("lab:8"), "-", "lab")
        );
        let (rc, out) = mark_in(shell, s.sock(), &["close-tab", &id], input.as_bytes());
        assert_eq!(
            (rc, out),
            (
                Some(0),
                format!("OK {w7} closed\nNO {w8} changed group\nOK closed_tabs\n")
            ),
            "{shell}"
        );
        assert!(
            !s.ok(&["show-options", "-wq", "-t", "lab:8"])
                .contains("@daneel_expect"),
            "{shell}"
        );
        // refused whole before anything is looked at: nothing, a bad line, a second group, 65 tabs, over 16 KiB, a control byte
        let many: String = (0..65).map(|_| t(&w2, "1", "-", "lab")).collect();
        for bad in [
            String::new(),
            format!("x\t{w2}\n"),
            format!("t\t{w2}\t\t-\tlab\n"),
            format!("t\t{w2}\t1\tq\tlab\n"),
            format!("t\t{w2}\t1\t-\n"),
            format!("t\t{w2}\t1\t-\tlab\t\tx\n"),
            format!("g\tweb\ng\tdb\n{}", t(&w2, "1", "-", "lab")),
            format!("{}g\tweb\n", t(&w2, "1", "-", "lab")),
            format!("v\t1,,2\n{}", t(&w2, "1", "-", "lab")),
            format!("g\tw#b\n{}", t(&w2, "1", "-", "lab")),
            many,
            format!("t\t{w2}\t1\t-\t{}\n", "n".repeat(16400)),
            format!("t\t{w2}\t1\t-\tla\u{1b}b\n"),
        ] {
            let (rc, out) = mark_in(shell, s.sock(), &["close-tab", &id], bad.as_bytes());
            assert_eq!(rc, Some(2), "{shell}: {bad:?} {out}");
            assert!(out.starts_with("ERR bad_"), "{shell}: {out}");
        }
        assert_eq!(window("lab:2"), w2, "{shell}");
    }
}

/// D3: close-tab leaves a tab somebody is at there (a client not read-only on that window, a key in the last 60 s: end-agent's
/// rule), but not for a view of the asker's own (its `_dnl_N` given on stdin): that client is the asker's. Negative: without the `v` line
/// the same view's client refuses it.
#[test]
fn close_tab_leaves_a_tab_somebody_is_at_but_not_for_the_askers_own_view() {
    if !tmux_present() {
        return;
    }
    let a = start("agent-ctab-a");
    let b = start("agent-ctab-b");
    let id = b.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim().to_owned();
    b.ok(&["new-window", "-t", "lab:1"]);
    let w1 = b.ok(&["display-message", "-p", "-t", "lab:1", "#{window_id}"]);
    let w1 = w1.trim().to_owned();
    let p1 = b.ok(&["display-message", "-p", "-t", "lab:1", "#{pane_id}"]);
    let p1 = p1.trim().trim_start_matches('%').to_owned();
    // the asker's view there: a session of its own that links the tab in, marked as the agent marks a view's
    b.ok(&["new-session", "-d", "-s", "_dnl_77", "-n", "x"]);
    b.ok(&["set-option", "-t", "_dnl_77", "@dnl_agent", "1"]);
    b.ok(&["link-window", "-s", "lab:1", "-t", "_dnl_77:5"]);
    b.ok(&["select-window", "-t", "_dnl_77:5"]);
    b.ok(&["kill-window", "-t", "_dnl_77:x"]);
    a.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        &format!(
            "env -u TMUX tmux -S '{}' -f /dev/null attach -t _dnl_77",
            b.sock()
        ),
    ]);
    b.wait(&["list-clients", "-F", "#{window_id}"], |o| o.trim() == w1);
    a.press_when("lab:0", "[_dnl_77]", &["x"]);
    let input = format!("t\t{w1}\t{p1}\t-\tlab\n");
    assert_eq!(
        mark_in("sh", b.sock(), &["close-tab", &id], input.as_bytes()),
        (Some(0), format!("NO {w1} at_it\nOK closed_tabs\n"))
    );
    let own = format!("v\t5,77\n{input}");
    assert_eq!(
        mark_in("sh", b.sock(), &["close-tab", &id], own.as_bytes()),
        (Some(0), format!("OK {w1} closed\nOK closed_tabs\n"))
    );
    assert!(
        !b.ok(&["list-windows", "-a", "-F", "#{window_id}"])
            .lines()
            .any(|l| l == w1)
    );
}

/// close-tab over a server's last window: the kill ends its last session and the server with it, and the answer still says it was closed
/// (`closed_last`), not `changed` (audit of the far Close, L5: close-moved measured "no current target" after such a kill).
#[test]
fn close_tab_of_a_servers_last_window_says_it_closed() {
    if !tmux_present() {
        return;
    }
    let s = start("agent-ctab-last");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim().to_owned();
    let w = s.ok(&["display-message", "-p", "-t", "lab:0", "#{window_id}"]);
    let p = s.ok(&["display-message", "-p", "-t", "lab:0", "#{pane_id}"]);
    let input = format!(
        "t\t{}\t{}\t-\tlab\n",
        w.trim(),
        p.trim().trim_start_matches('%')
    );
    for shell in shells().into_iter().take(1) {
        assert_eq!(
            mark_in(shell, s.sock(), &["close-tab", &id], input.as_bytes()),
            (
                Some(0),
                format!("OK {} closed_last\nOK closed_tabs\n", w.trim())
            ),
            "{shell}"
        );
    }
}
