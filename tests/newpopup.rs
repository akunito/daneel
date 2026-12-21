//! `daneel new --popup` on this machine's own host, driven: the dialog in a pane of a lab tmux (this machine), a second lab tmux that holds a real
//! client attached to the first. Board 46: with "go to it" the client that ran the dialog is taken to the new window.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code: a panic is the test failing (Cargo.toml lints).

use daneel_lab::{Server, tmux_present, until};
use std::time::Duration;

struct Lab {
    /// This machine's tmux: the dialog runs in its window 0, the new window is made in it.
    me: Server,
    /// Holds the attached client.
    _outer: Server,
}

impl Lab {
    fn new(test: &str) -> Self {
        let me = Server::start(test);
        let outer = Server::start(&format!("{test}-o"));
        let cfg = me.root().join("home/.config/daneel");
        std::fs::create_dir_all(&cfg).expect("config dir");
        std::fs::write(
            cfg.join("config.toml"),
            format!("[tmux]\nsocket = \"{}\"\n", me.sock()),
        )
        .unwrap();
        std::fs::write(cfg.join("local.toml"), "[self]\nname = \"host-b\"\n").unwrap();
        std::fs::create_dir_all(me.root().join("home/proj")).unwrap();
        me.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "30"]);
        let attach = format!(
            "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach -t lab",
            me.sock()
        );
        outer.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
        Lab { me, _outer: outer }
    }

    fn client(&self) -> String {
        until(
            "a client attached to this machine's tmux",
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let l = self.me.ok(&["list-clients", "-F", "#{client_name}"]);
                l.lines().next().map(str::to_owned).ok_or(l)
            },
        )
    }

    fn screen(&self) -> String {
        self.me.ok(&["capture-pane", "-p", "-t", "lab:0"])
    }

    #[track_caller]
    fn sees(&self, what: &str) -> String {
        until(
            &format!("the dialog to say {what:?}"),
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let s = self.screen();
                if s.contains(what) { Ok(s) } else { Err(s) }
            },
        )
    }

    fn send(&self, keys: &[&str]) {
        for k in keys {
            self.me.ok(&["send-keys", "-t", "lab:0", k]);
        }
    }
}

#[test]
fn it_takes_the_client_to_the_window_it_made_on_this_machine() {
    if !tmux_present() {
        return;
    }
    let l = Lab::new("newpop");
    let client = l.client();
    let first = l.me.ok(&["list-clients", "-F", "#{window_id}"]);
    assert_eq!(
        first,
        l.me.ok(&["display-message", "-p", "-t", "lab:0", "#{window_id}"])
    );
    let folder = l.me.root().join("home/proj");
    let line = format!(
        "DANEEL_CLIENT='{client}' {} new --popup --on host-b '{}'; echo rc $?; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel"),
        folder.display()
    );
    l.me.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    let s = l.sees("go to it");
    assert!(s.contains("host-b"), "{s}");
    assert!(
        s.contains("tab completes, on host-b") && !s.contains("[host-b]"),
        "board 46: the folder's hint, the host chosen without brackets: {s}"
    );
    // shell is the last program: the agent programs are not on the lab's PATH
    l.send(&["Tab"]);
    let s = l.sees("(•) claude");
    // each Right waits for its redraw: checked before the screen moved, four quick Rights went round to claude again under a loaded run
    let chosen = |s: &str| {
        s.split("(•) ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .unwrap_or("")
            .to_owned()
    };
    for _ in 0..4 {
        let now = chosen(&l.screen());
        if now == "shell" {
            break;
        }
        l.send(&["Right"]);
        until(
            "Right to move the choice",
            Duration::from_secs(10),
            Duration::from_millis(10),
            || {
                let s = l.screen();
                if chosen(&s) != now { Ok(()) } else { Err(s) }
            },
        );
    }
    let s2 = l.sees("(•) shell");
    assert!(s2.contains("go to it"), "{s}\n{s2}");
    l.send(&["Enter"]);
    let made = l.me.wait(
        &["list-windows", "-F", "#{window_id} #{pane_current_path}"],
        |w| w.lines().any(|x| x.ends_with(folder.to_str().unwrap())),
    );
    let new = made
        .lines()
        .find(|x| x.ends_with(folder.to_str().unwrap()))
        .and_then(|x| x.split(' ').next())
        .unwrap()
        .to_owned();
    let want = format!("{client} {new}");
    until(
        "the client on the new window",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let c =
                l.me.ok(&["list-clients", "-F", "#{client_name} #{window_id}"]);
            if c.lines().any(|x| x == want) {
                Ok(())
            } else {
                Err(c)
            }
        },
    );
    let seen = l.me.ok(&["capture-pane", "-p", "-t", "lab:0"]);
    assert!(!seen.contains("not opened here"), "{seen}");
}
