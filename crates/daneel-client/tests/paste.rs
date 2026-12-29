//! The paste on this machine: own::paste, the text into an agent's prompt by one tmux call, never sent, against a lab server.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_client::own::{paste, paste_to};
use daneel_core::config::Config;
use daneel_lab::{Server, tmux_present};
use daneel_proto::Pasted;
use std::path::{Path, PathBuf};

/// A pane that runs `name` (claude: bash under that name, which tmux shows as argv[0]'s base name, measured on 3.8a; bash: itself), its tty
/// raw, bracketed paste on or off, every byte it is given written to `got`. `exit` keeps bash from running cat in its own place.
fn pane(s: &Server, name: &str, bp: bool, got: &str) -> (u32, PathBuf) {
    let bin = s.root().join("bin");
    let bash = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join("bash"))
        .find(|p| p.exists())
        .expect("bash");
    if !bin.exists() {
        std::fs::create_dir_all(&bin).expect("mkdir");
        std::os::unix::fs::symlink(&bash, bin.join("claude")).expect("symlink");
        std::os::unix::fs::symlink(&bash, bin.join("bwrap")).expect("symlink");
        std::fs::write(
            s.root().join("agent.sh"),
            "stty raw -echo\n[ \"$1\" = on ] && printf '\\033[?2004h'\ncat -v >>\"$2\"\nexit\n",
        )
        .expect("script");
    }
    let program = if name == "bash" { bash } else { bin.join(name) };
    let got = s.root().join(got);
    let cmd = format!(
        "exec {} --norc {} {} {}",
        program.display(),
        s.root().join("agent.sh").display(),
        if bp { "on" } else { "off" },
        got.display()
    );
    // a window each: one window has no room for many splits at 80x24
    let p = s.ok(&["new-window", "-d", "-P", "-F", "#{pane_id}", &cmd]);
    let p = p.trim().to_owned();
    let want = format!("{name} {}", u8::from(bp));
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
    (p.trim_start_matches('%').parse().expect("pane number"), got)
}

fn config(s: &Server) -> Config {
    let f = s.root().join("c.toml");
    std::fs::write(
        &f,
        format!(
            "[self]\nname = \"host-a\"\n\n[tmux]\nsocket = \"{}\"\n",
            s.sock()
        ),
    )
    .expect("config");
    daneel_core::config::load_file(&f).expect("config")
}

fn read(f: &Path) -> String {
    std::fs::read_to_string(f).unwrap_or_default()
}

#[test]
fn a_paste_here_goes_only_into_an_idle_agent_and_sends_nothing() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("own-paste");
    s.ok(&["set-option", "-g", "default-command", "exec sleep 1000"]);
    s.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 1000"]);
    let c = config(&s);
    let (on, got) = pane(&s, "claude", true, "got-on");
    let (off, got_off) = pane(&s, "claude", false, "got-off");
    let (shell, got_shell) = pane(&s, "bash", true, "got-shell");
    let id = s.ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let id = id.trim();
    let set = |p: u32, state: &str| {
        s.ok(&["set-option", "-p", "-t", &format!("%{p}"), "@claude", state]);
    };
    let no_buffer = || assert_eq!(s.ok(&["list-buffers", "-F", "#{buffer_name}"]), "");
    // the text is checked first, a server of another id and a gone pane are no paste
    assert!(paste(&c, id, on, "a\u{202e}b").is_err());
    assert!(paste(&c, id, on, "").is_err());
    assert!(paste(&c, "1-1", on, "x").is_err());
    assert!(paste(&c, "1;1", on, "x").is_err());
    let code = |r: Result<Pasted, daneel_core::Error>| r.map_err(|e| e.code);
    assert_eq!(
        code(paste(&c, id, 999, "x")),
        Err(daneel_core::Code::PaneGone)
    );
    no_buffer();
    for state in ["working", "asks", "error"] {
        set(on, state);
        assert_eq!(paste(&c, id, on, "x"), Ok(Pasted::Busy), "{state}");
    }
    s.ok(&["set-option", "-p", "-u", "-t", &format!("%{on}"), "@claude"]);
    assert_eq!(paste(&c, id, on, "x"), Ok(Pasted::Busy), "no state");
    // input off (select-pane -d): busy, and back on again
    set(on, "idle");
    s.ok(&["select-pane", "-d", "-t", &format!("%{on}")]);
    assert_eq!(paste(&c, id, on, "x"), Ok(Pasted::Busy), "input off");
    s.ok(&["select-pane", "-e", "-t", &format!("%{on}")]);
    // bwrap runs anything: an agent only with a conversation id on the pane
    let (wrap, got_wrap) = pane(&s, "bwrap", true, "got-wrap");
    set(wrap, "idle");
    assert_eq!(
        paste(&c, id, wrap, "x"),
        Ok(Pasted::NotAgent),
        "bwrap with no conversation"
    );
    s.ok(&[
        "set-option",
        "-p",
        "-t",
        &format!("%{wrap}"),
        "@opencode_session",
        "s1",
    ]);
    assert_eq!(paste(&c, id, wrap, "in"), Ok(Pasted::Pasted));
    s.wait(&["display-message", "-p", "x"], |_| {
        read(&got_wrap) == "^[[200~in^[[201~"
    });
    no_buffer();
    // a role that holds is on for that session (`!NAME` in its @daneel_roles): refused, nothing left behind; `+NAME`, an off one, or a name
    // that holds `!` itself is no hold
    let roles = |v: &str| {
        s.ok(&[
            "set-option",
            "-p",
            "-t",
            &format!("%{wrap}"),
            "@daneel_roles",
            v,
        ]);
    };
    for held in ["o:s1%5!paused", "o:s1%3+lead%5!paused"] {
        roles(held);
        assert_eq!(paste(&c, id, wrap, "x"), Ok(Pasted::Held), "{held}");
        no_buffer();
    }
    for free in ["o:s1%5+paused", "o:s1%5-paused", "o:s1%5+a!b"] {
        roles(free);
        assert_eq!(paste(&c, id, wrap, "f"), Ok(Pasted::Pasted), "{free}");
    }
    s.wait(&["display-message", "-p", "x"], |_| {
        read(&got_wrap) == "^[[200~in^[[201~^[[200~f^[[201~^[[200~f^[[201~^[[200~f^[[201~"
    });
    s.ok(&[
        "set-option",
        "-p",
        "-u",
        "-t",
        &format!("%{wrap}"),
        "@daneel_roles",
    ]);
    no_buffer();
    set(off, "idle");
    assert_eq!(paste(&c, id, off, "x"), Ok(Pasted::NoBracketedPaste));
    set(shell, "idle");
    assert_eq!(paste(&c, id, shell, "x"), Ok(Pasted::NotAgent));
    no_buffer();
    std::thread::sleep(std::time::Duration::from_millis(300)); // sleep: what was refused must not come late either; nothing to wait for
    assert_eq!(
        (read(&got), read(&got_off), read(&got_shell)),
        (String::new(), String::new(), String::new())
    );
    // idle: one bracketed paste, its newline as a terminal pastes it (CR), nothing after it
    set(on, "idle");
    assert_eq!(paste(&c, id, on, "hello\nwörld"), Ok(Pasted::Pasted));
    no_buffer();
    let want = "^[[200~hello^MwM-CM-6rld^[[201~";
    s.wait(&["display-message", "-p", "x"], |_| read(&got) == want);
    // the same through paste_to, for a host that is this machine
    set(on, "done");
    let here = c.hosts.iter().find(|h| h.local).expect("this machine");
    assert_eq!(paste_to(&c, here, id, on, "two"), Ok(Pasted::Pasted));
    let both = format!("{want}^[[200~two^[[201~");
    s.wait(&["display-message", "-p", "x"], |_| read(&got) == both);
    // wait (the hook's idle_prompt: at its prompt): pasted too
    set(on, "wait");
    assert_eq!(paste(&c, id, on, "3"), Ok(Pasted::Pasted));
    let both = format!("{both}^[[200~3^[[201~");
    s.wait(&["display-message", "-p", "x"], |_| read(&got) == both);
    std::thread::sleep(std::time::Duration::from_millis(300)); // sleep: an Enter after the paste would come within it; none: nothing to wait for
    assert_eq!(read(&got), both);
    no_buffer(); // a dead pane (remain-on-exit) keeps its name and its bracket_paste_flag (measured on 3.8a): gone, and no buffer left
    s.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    let bin = s.root().join("bin");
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
    let n: u32 = dead.trim_start_matches('%').parse().expect("pane");
    assert_eq!(
        code(paste(&c, id, n, "x")),
        Err(daneel_core::Code::PaneGone)
    );
    no_buffer();
}
