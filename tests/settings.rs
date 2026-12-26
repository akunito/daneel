//! `daneel settings`, driven: the real binary in a pane of a lab tmux, keys sent, the screen read, the files looked at.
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
use std::path::{Path, PathBuf};
use std::time::Duration;

const SHARED: &str = "[hosts.host-a]\nssh = \"host-a\"\n";
const LOCAL: &str = "[self]\nname = \"host-b\"\n";

struct Pop {
    t: Server,
    dir: PathBuf,
}

impl Pop {
    /// A lab tmux, a configuration directory in its XDG_CONFIG_HOME, and `daneel settings ARGS` in the pane.
    fn new(test: &str, args: &str, files: impl FnOnce(&Path)) -> Self {
        let t = Server::start(test);
        let dir = t.root().join("home/.config/daneel");
        std::fs::create_dir_all(&dir).expect("config dir");
        files(&dir);
        t.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "30"]);
        let line = format!(
            "{} settings {args}; echo rc $?; exec sleep 1000",
            env!("CARGO_BIN_EXE_daneel")
        );
        t.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
        Pop { t, dir }
    }

    fn screen(&self) -> String {
        self.t.ok(&["capture-pane", "-p", "-t", "lab:0"])
    }

    /// A file once it says `want`: after a second Apply the screen still says the first one's "applied 1", so the screen cannot tell that
    /// the second was written (found flaky, 1 in 6).
    #[track_caller]
    fn file_says(&self, name: &str, want: &str) {
        until(
            &format!("{name} to say {want:?}"),
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let f = self.file(name);
                if f == want { Ok(()) } else { Err(f) }
            },
        )
    }

    #[track_caller]
    fn sees(&self, what: &str) -> String {
        until(
            &format!("the screen to say {what:?}"),
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let s = self.screen();
                if s.contains(what) { Ok(s) } else { Err(s) }
            },
        )
    }

    /// The pane's program again, with ENV (`K=V …`) before it.
    fn again(&self, env: &str) {
        let line = format!(
            "{env} {} settings bar; echo rc $?; exec sleep 1000",
            env!("CARGO_BIN_EXE_daneel")
        );
        self.t.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    }

    /// tmux key names, one send-keys each.
    fn send(&self, keys: &[&str]) {
        for k in keys {
            self.t.ok(&["send-keys", "-t", "lab:0", k]);
        }
    }

    fn text(&self, s: &str) {
        self.t.ok(&["send-keys", "-t", "lab:0", "-l", s]);
    }

    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }
}

fn plain(d: &Path) {
    std::fs::write(d.join("config.toml"), SHARED).unwrap();
    std::fs::write(d.join("local.toml"), LOCAL).unwrap();
}

/// The selected row is the one that has the selection background (measured: `capture-pane -e` puts `48;2;42;50;66m` before the row's two spaces and
/// its key; the section list's selected name has the same background and a different text). Down until the key is selected, the next one only
/// when the selection has moved: sent ahead of what is drawn, the keys that wait went past the row on a loaded machine.
fn goto(p: &Pop, key: &str) {
    const MARK: &str = "48;2;42;50;66m  ";
    let row = |s: &str| {
        let at = s.find(MARK)? + MARK.len();
        s[at..].split(' ').next().map(str::to_owned)
    };
    let mut was = None;
    for _ in 0..40 {
        let now = until(
            "the selection moves",
            Duration::from_secs(20),
            Duration::from_millis(10),
            || {
                let s = p.t.ok(&["capture-pane", "-p", "-e", "-t", "lab:0"]);
                let r = row(&s);
                if r.is_some() && r != was {
                    Ok(r)
                } else {
                    Err(s)
                }
            },
        );
        if now.as_deref() == Some(key) {
            return;
        }
        was = now;
        p.send(&["Down"]);
    }
    panic!("no row {key}; last {was:?}");
}

#[test]
fn it_applies_a_toggle_to_the_machine_table_and_nothing_else() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setclock", "bar", plain);
    let s = p.sees("daneel settings › bar");
    assert!(s.contains("host-b"), "{s}");
    goto(&p, "bar.clock");
    p.send(&["Space"]);
    let s = p.sees("●1 pending");
    assert!(s.contains("bar.clock"), "{s}");
    assert_eq!(p.file("config.toml"), SHARED, "written before A");
    p.send(&["A"]);
    p.sees("applied 1");
    assert_eq!(
        p.file("config.toml"),
        format!("{SHARED}\n[machine.host-b.bar]\nclock = false\n"),
        "config.toml"
    );
    assert_eq!(p.file("local.toml"), LOCAL, "local.toml");
}

#[test]
fn it_holds_apply_while_a_value_is_wrong() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setwrong", "hosts", plain);
    p.sees("daneel settings › hosts");
    goto(&p, "poll.interval_ms");
    p.send(&["Enter"]);
    p.send(&["BSpace", "BSpace", "BSpace", "BSpace", "BSpace", "BSpace"]);
    p.text("5");
    p.send(&["Enter"]);
    let s = p.sees("Apply waits");
    assert!(s.contains('✗'), "{s}");
    p.send(&["A"]);
    p.sees("apply waits: 1 field is wrong");
    assert_eq!(p.file("config.toml"), SHARED, "written while wrong");
    p.send(&["Enter", "BSpace", "BSpace"]);
    p.text("3000");
    p.send(&["Enter"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("applied 1");
    let c = p.file("config.toml");
    assert!(
        c.starts_with(SHARED) && c.contains("[poll]\ninterval_ms = 3000"),
        "{c}"
    );
    assert!(!c.contains("= 5\n"), "{c}");
    assert_eq!(p.file("local.toml"), LOCAL);
}

#[test]
fn it_reads_a_linked_file_only_and_overrides_in_local() {
    if !tmux_present() {
        return;
    }
    let target = std::cell::RefCell::new(PathBuf::new());
    let p = Pop::new("setlink", "hosts", |d| {
        // writable() calls it Home Manager's only for a target under /nix/store; a lab cannot make one, so this is "something else writes it".
        let store = d.parent().unwrap().join("nix/store");
        std::fs::create_dir_all(&store).unwrap();
        let t = store.join("config.json");
        std::fs::write(&t, "{\"hosts\":{\"host-a\":{\"ssh\":\"host-a\"}}}\n").unwrap();
        std::os::unix::fs::symlink(&t, d.join("config.json")).unwrap();
        std::fs::write(d.join("local.toml"), LOCAL).unwrap();
        *target.borrow_mut() = t;
    });
    let target = target.into_inner();
    let before = std::fs::read_to_string(&target).unwrap();
    // a link that is not into /nix/store is somebody else's, not Home Manager's: read-only all the same (audit D6a 13)
    let s = p.sees("read-only");
    assert!(s.contains("host-b · 1 host"), "{s}");
    goto(&p, "poll.interval_ms");
    p.send(&["Enter"]);
    p.sees("2000█");
    p.send(&["Escape"]);
    assert_eq!(p.file("local.toml"), LOCAL);
    p.send(&["E"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("applied 1");
    let l = p.file("local.toml");
    assert!(
        l.starts_with(LOCAL) && l.contains("[poll]\ninterval_ms = 2000"),
        "{l}"
    );
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        before,
        "the linked file"
    );
    assert!(
        std::fs::symlink_metadata(p.dir.join("config.json"))
            .unwrap()
            .is_symlink()
    );
    assert!(!p.dir.join("config.toml").exists());
}

#[test]
fn it_asks_once_before_leaving_with_changes_pending() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setesc", "bar", plain);
    p.sees("daneel settings › bar");
    goto(&p, "bar.clock");
    p.send(&["Space"]);
    p.sees("●1 pending");
    p.send(&["Escape"]);
    p.sees("1 pending, not applied: esc again leaves it, A applies it");
    assert!(!p.screen().contains("rc "), "left at the first esc");
    p.send(&["Escape"]);
    p.sees("rc 0");
    assert_eq!(p.file("config.toml"), SHARED);
    assert_eq!(p.file("local.toml"), LOCAL);
}

/// Re-review 1: an Apply that names this machine opens its machine table at once, not at the next popup.
#[test]
fn naming_the_machine_opens_its_table() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setname", "bar", |d| {
        std::fs::write(d.join("config.toml"), SHARED).unwrap();
    });
    p.sees("daneel settings › bar");
    goto(&p, "bar.clock");
    p.send(&["Space"]);
    p.sees("no name");
    p.send(&["Left", "Left"]);
    p.sees("daneel settings › general");
    goto(&p, "self.name");
    p.send(&["Enter"]);
    p.text("host-c");
    p.send(&["Enter"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("applied 1");
    p.send(&["Right", "Right"]);
    p.sees("daneel settings › bar");
    goto(&p, "bar.clock");
    p.send(&["Space"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.file_says(
        "config.toml",
        &format!("{SHARED}\n[machine.host-c.bar]\nclock = false\n"),
    );
}

/// Board 38: ⏎ on a panel key captures the next key; ⏎ takes it, A writes it into this machine's table.
#[test]
fn it_captures_a_key_and_applies_it() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setkey", "keys", plain);
    p.sees("daneel settings › keys");
    goto(&p, "panel.keys.open");
    p.send(&["Enter"]);
    p.sees("capturing · press the new key");
    p.text("b");
    p.sees("no other panel action has b");
    p.send(&["Enter"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("applied 1");
    let c = p.file("config.toml");
    assert!(
        c.starts_with(SHARED) && c.contains("[machine.host-b.panel.keys]\nopen = \"b\"\n"),
        "{c}"
    );
    assert_eq!(p.file("local.toml"), LOCAL);
}

/// keys.prefix.*: ⏎ on the row captures the next key and shows, before anything is written, what it hides in tmux; A writes it and binds it
/// in tmux at once, in the popup's own process (the same apply as `daneel keys apply`), with no reload of the service: a service runs, its
/// pid is the same after, and systemctl was never called (its snoozes and missed list stay). The keys were bound by the real
/// `daneel keys apply --load`, as the bar's line runs it, and back's key bound again by hand since. A reload does change the pid (the check
/// can fail).
#[test]
fn it_captures_a_prefix_key_and_binds_it_at_once() {
    use std::io::{BufRead, BufReader, Write};
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setpfx", "keys", plain);
    let t = &p.t;
    let root = t.root().to_path_buf();
    let (runtime, bin) = (root.join("rt"), root.join("bin"));
    for d in [
        runtime.join("systemd"),
        runtime.join("daneel/s"),
        bin.clone(),
    ] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    std::fs::write(runtime.join("systemd/private"), "").expect("write");
    // the service: a process whose pid a restart by systemctl changes, and its socket, which answers
    let (calls, pid) = (root.join("systemctl-said"), root.join("service-pid"));
    daneel_lab::write_program(
        &bin.join("systemctl"),
        &format!(
            "#!/bin/sh\necho \"$*\" >>'{0}'\ncase \"$*\" in *restart*) kill \"$(cat '{1}')\"; sleep 600 </dev/null >/dev/null 2>&1 & echo $! >'{1}' ;; esac\n",
            calls.display(),
            pid.display()
        ),
    );
    let mut first = std::process::Command::new("sleep")
        .arg("600")
        .spawn()
        .expect("the service");
    std::fs::write(&pid, first.id().to_string()).expect("write");
    let service = || {
        std::fs::read_to_string(&pid)
            .expect("pid")
            .trim()
            .to_owned()
    };
    let alive = |p: &str| {
        std::process::Command::new("kill")
            .args(["-0", p])
            .status()
            .is_ok_and(|s| s.success())
    };
    let l = std::os::unix::net::UnixListener::bind(runtime.join("daneel/s/client")).expect("bind");
    std::thread::spawn(move || {
        for peer in l.incoming() {
            let mut peer = peer.expect("a peer");
            let mut line = String::new();
            let _ = BufReader::new(&peer).read_line(&mut line);
            let _ = peer.write_all(if line.starts_with("panel ") {
                br#"{"hosts":[]}"#
            } else {
                b"{}"
            });
        }
    });
    let before = service();
    // the commands as the bar's lines set them, and its line: the real `daneel keys apply --load`
    for action in ["panel", "next", "back", "tab_menu", "palette"] {
        t.ok(&[
            "set-option",
            "-g",
            &format!("@daneel_key_{action}_cmd"),
            &format!("run-shell -b \"daneel {action}\""),
        ]);
    }
    let said = t.ok(&[
        "run-shell",
        &format!(
            "'{}' keys apply --load >/dev/null 2>&1; echo rc=$?",
            env!("CARGO_BIN_EXE_daneel")
        ),
    ]);
    assert_eq!(said, "rc=0", "keys apply --load");
    assert_eq!(t.ok(&["show-options", "-gqv", "@daneel_key_panel_at"]), "g");
    // the user's own: back's b bound again by hand, and G, the key the panel is given
    t.ok(&["bind-key", "-T", "prefix", "b", "resize-pane", "-R"]);
    t.ok(&["bind-key", "-T", "prefix", "G", "resize-pane", "-L"]);
    let line = format!(
        "DANEEL_CLIENT=x XDG_RUNTIME_DIR='{}' PATH='{}':$PATH {} settings keys; echo rc $?; exec sleep 1000",
        runtime.display(),
        bin.display(),
        env!("CARGO_BIN_EXE_daneel")
    );
    t.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    p.sees("daneel settings › keys");
    assert!(!p.screen().contains("set in the Nix module"));
    goto(&p, "keys.prefix.panel");
    t.press_when("lab:0", "keys.prefix.panel", &["Enter"]);
    t.press_when("lab:0", "capturing · press the new key", &["G"]);
    let s = p.sees("⚠ prefix G (panel) shadows yours: resize-pane -L");
    assert!(s.contains("no other prefix action has G"), "{s}");
    assert_eq!(
        p.file("config.toml"),
        SHARED,
        "nothing written before Apply"
    );
    // esc keeps everything as it was
    t.press_when("lab:0", "⏎ take it  ⌫ none  esc keep", &["Escape"]);
    // the row's own note again: the capture is gone
    let s = t.press_when(
        "lab:0",
        "the key after tmux's prefix that opens the panel",
        &["Enter"],
    );
    assert!(s.contains("nothing pending"), "{s}");
    t.press_when("lab:0", "capturing · press the new key", &["G"]);
    t.press_when("lab:0", "⏎ take it  ⌫ none  esc keep", &["Enter"]);
    t.press_when("lab:0", "●1 pending", &["A"]);
    let s = until(
        "the Apply and its keys apply",
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            let s = p.screen();
            if s.contains("applied 1: bound in tmux at once") || s.contains("not bound in tmux: ") {
                Ok(s)
            } else {
                Err(s)
            }
        },
    );
    assert!(s.contains("applied 1: bound in tmux at once"), "{s}");
    let c = p.file("config.toml");
    assert!(
        c.starts_with(SHARED) && c.contains("[machine.host-b.keys.prefix]\npanel = \"G\"\n"),
        "{c}"
    );
    // tmux has it at once: G is Daneel's panel now, and g is tmux's own again
    assert_eq!(t.ok(&["show-options", "-gqv", "@daneel_key_panel_at"]), "G");
    let g = t.ok(&["list-keys", "-T", "prefix", "G"]);
    assert!(g.contains("daneel panel"), "{g}");
    let g = t.ok(&["list-keys", "-T", "prefix", "g"]);
    assert!(g.contains("switch-client -T move"), "{g}");
    // the service was left alone
    assert!(
        !calls.exists(),
        "the service was reloaded: {:?}",
        std::fs::read_to_string(&calls)
    );
    assert_eq!(service(), before, "the service's pid");
    assert!(alive(&before), "the service still runs");
    // Apply on the panel's key took nothing back from back: b is still the user's
    let b = t.ok(&["list-keys", "-T", "prefix", "b"]);
    assert!(b.contains("resize-pane -R"), "{b}");
    // the negative: a reload of the service changes the pid that the check compares
    let mut reload = std::process::Command::new(env!("CARGO_BIN_EXE_daneel"));
    daneel_lab::lab_env(&mut reload, t.root());
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let o = reload
        .args(["client", "reload"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("PATH", path)
        .output()
        .expect("daneel client reload");
    let now = service();
    assert_ne!(
        now,
        before,
        "a reload: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    let _ = std::process::Command::new("kill").arg(&now).status();
    let _ = first.kill();
    let _ = first.wait();
}

/// Board 38 e: a file name typed in the popup, ⏎, and the Keys section is in that file; a second export to it is refused.
#[test]
fn it_exports_the_keys_to_a_file() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setexport", "keys", plain);
    p.sees("daneel settings › keys");
    let out = p.t.root().join("keys-out.toml");
    p.send(&["e"]);
    p.sees("export keys to");
    p.text(out.to_str().unwrap());
    p.send(&["Enter"]);
    p.sees("keys written to");
    let text = std::fs::read_to_string(&out).expect("the file");
    assert!(
        text.starts_with(
            "# daneel keys · exported from host-b · import with daneel config import\n"
        ),
        "{text}"
    );
    p.send(&["e"]);
    p.text(out.to_str().unwrap());
    p.send(&["Enter"]);
    p.sees("is there already: nothing written");
    assert_eq!(std::fs::read_to_string(&out).expect("the file"), text);
}

/// Board 40: ⏎ on a host's alias cell edits `hosts.<name>.alias`, a key the file did not have, and Apply writes it under the host's table.
#[test]
fn it_edits_a_hosts_alias_in_the_table() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("sethostalias", "hosts", plain);
    p.sees("host-a");
    p.send(&["Enter"]);
    p.text("ha");
    p.send(&["Enter"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("applied 1");
    p.file_says("config.toml", &format!("{SHARED}alias = \"ha\"\n"));
    assert_eq!(p.file("local.toml"), LOCAL);
}

/// Board 40's add host: `+`, a name, ⏎ (ssh is the name), ⏎ (the default deliver), and Apply writes the host's table, off. The doctor needs
/// ssh, so it is not driven here.
#[test]
fn it_adds_a_host_off_until_the_doctor_passes() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("addhost", "hosts", plain);
    p.sees("host-a");
    p.send(&["+"]);
    p.sees("add host  1 name");
    p.text("host-c");
    p.send(&["Enter"]);
    p.sees("2 ssh host-c");
    p.send(&["Enter"]);
    p.sees("3 deliver installed");
    p.send(&["Enter"]);
    p.sees("●2 pending");
    p.send(&["A"]);
    p.sees("applied 2");
    let shared = p.file("config.toml");
    assert!(shared.starts_with(SHARED), "{shared}");
    assert!(shared.contains("[hosts.host-c]"), "{shared}");
    assert!(shared.contains("ssh = \"host-c\""), "{shared}");
    assert!(shared.contains("enabled = false"), "{shared}");
    assert!(!shared.contains("deliver"), "{shared}");
    assert_eq!(p.file("local.toml"), LOCAL);
}

/// Hand check: K in the real popup (140x45, the Keys section, the cursor near the bottom) shows board 38's keys check.
#[test]
fn it_shows_the_keys_check_on_k() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setkcheck", "keys", |d| {
        let store = d.parent().unwrap().join("nix/store");
        std::fs::create_dir_all(&store).unwrap();
        let t = store.join("config.toml");
        std::fs::write(&t, SHARED).unwrap();
        std::os::unix::fs::symlink(&t, d.join("config.toml")).unwrap();
        std::fs::write(d.join("local.toml"), LOCAL).unwrap();
    });
    p.t.ok(&["resize-window", "-t", "lab:0", "-x", "140", "-y", "45"]);
    p.sees("daneel settings › keys");
    goto(&p, "panel.keys.snooze");
    p.text("K");
    let s = p.sees("keys check  live · daneel keys check");
    assert!(s.contains("no key on two actions"), "{s}");
}

/// Hand check: on a linked config.toml a default panel key is captured (⏎, and E likewise) and written to local.toml.
#[test]
fn it_captures_a_default_key_on_a_linked_config_into_local() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setlinkkey", "keys", |d| {
        let store = d.parent().unwrap().join("nix/store");
        std::fs::create_dir_all(&store).unwrap();
        let t = store.join("config.toml");
        std::fs::write(&t, SHARED).unwrap();
        std::os::unix::fs::symlink(&t, d.join("config.toml")).unwrap();
        std::fs::write(d.join("local.toml"), LOCAL).unwrap();
    });
    p.sees("daneel settings › keys");
    goto(&p, "panel.keys.snooze");
    p.sees("read-only here · ⏎ or E writes local.toml");
    p.send(&["Enter"]);
    p.sees("capturing · press the new key");
    p.text("W");
    p.sees("no other panel action has W");
    p.send(&["Enter"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("applied 1");
    let l = p.file("local.toml");
    assert!(l.starts_with(LOCAL) && l.contains("snooze = \"W\""), "{l}");
}

/// Hand check (frame 10): K right after an apply, with the first row selected, as the person pressed it.
#[test]
fn it_shows_the_keys_check_on_k_after_an_apply() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setkapply", "keys", |d| {
        let store = d.parent().unwrap().join("nix/store");
        std::fs::create_dir_all(&store).unwrap();
        let t = store.join("config.toml");
        std::fs::write(&t, SHARED).unwrap();
        std::os::unix::fs::symlink(&t, d.join("config.toml")).unwrap();
        std::fs::write(d.join("local.toml"), LOCAL).unwrap();
    });
    p.t.ok(&["resize-window", "-t", "lab:0", "-x", "140", "-y", "45"]);
    p.sees("daneel settings › keys");
    goto(&p, "panel.keys.snooze");
    p.send(&["Enter"]);
    p.sees("capturing · press the new key");
    p.text("W");
    p.send(&["Enter"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("applied 1");
    p.send(&["Home"]);
    p.text("K");
    let s = p.sees("keys check  live · daneel keys check");
    assert!(s.contains("no key on two actions"), "{s}");
}

/// Audit: the other action holds W in the linked config.toml; capturing W for snooze writes both into local.toml.
#[test]
fn it_takes_a_key_from_an_action_of_a_linked_file_in_local() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setlinktake", "keys", |d| {
        let store = d.parent().unwrap().join("nix/store");
        std::fs::create_dir_all(&store).unwrap();
        let t = store.join("config.toml");
        std::fs::write(&t, format!("{SHARED}[panel.keys]\nseen = \"W\"\n")).unwrap();
        std::os::unix::fs::symlink(&t, d.join("config.toml")).unwrap();
        std::fs::write(d.join("local.toml"), LOCAL).unwrap();
    });
    p.sees("daneel settings › keys");
    goto(&p, "panel.keys.snooze");
    p.send(&["Enter"]);
    p.sees("capturing · press the new key");
    p.text("W");
    p.sees("takes it from seen");
    p.send(&["Enter"]);
    p.sees("●2 pending");
    p.send(&["A"]);
    p.sees("applied 2");
    let l = p.file("local.toml");
    assert!(
        l.contains("snooze = \"W\"") && l.contains("seen = []"),
        "{l}"
    );
}

/// DECISION d6a-broken: a configuration that does not load opens the popup on the error, R reads the files again, and the screen is the normal one.
#[test]
fn it_shows_a_configuration_that_does_not_load_until_r_reads_it_fixed() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setbroken", "bar", |d| {
        plain(d);
        std::fs::write(d.join("config.toml"), "[hosts.host-a\nssh = \"host-a\"\n").unwrap();
    });
    // the footer is drawn after the error's first line: waiting for the first, the footer was once not there yet (audit)
    let s = p.sees("R reads it again · esc close");
    assert!(s.contains("the configuration does not load"), "{s}");
    assert!(s.contains("config.toml:1"), "the file and line: {s}");
    assert!(!s.contains("rc "), "the popup stays open: {s}");
    assert!(
        !s.contains("bar.clock"),
        "no fields while it does not load: {s}"
    );
    // still broken: R shows the error again, now of the new file
    std::fs::write(
        p.dir.join("config.toml"),
        "[hosts.host-a]\nssh = 1\nbogus = 2\n",
    )
    .unwrap();
    p.send(&["R"]);
    let s = p.sees("config.toml");
    assert!(s.contains("the configuration does not load"), "{s}");
    std::fs::write(p.dir.join("config.toml"), SHARED).unwrap();
    p.send(&["r"]);
    let s = p.sees("daneel settings › bar");
    assert!(s.contains("bar.clock"), "{s}");
    assert!(!s.contains("does not load"), "{s}");
}

/// Hand check: `w` is `wake`'s in the default preset; the capture says so while it is captured, not only the keys check afterwards.
#[test]
fn the_capture_names_the_action_whose_default_key_it_takes() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setkeytake", "keys", plain);
    p.sees("daneel settings › keys");
    // the last panel key: peek.keys.stop and the five keys.prefix.* rows come after it
    p.send(&["End", "Up", "Up", "Up", "Up", "Up", "Up"]);
    p.send(&["Enter"]);
    p.sees("capturing · press the new key");
    p.text("w");
    let s = p.sees("takes it from wake");
    assert!(s.contains("wake is left with no key"), "{s}");
}

/// DECISION d6a-broken: no configuration at all is not a broken file: the CLI says so and exits, as before (setup is the way in).
#[test]
fn it_does_not_open_on_a_missing_configuration() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setmissing", "bar", |_| {});
    let s = p.sees("rc 1");
    assert!(!s.contains("does not load"), "{s}");
}

/// q closes the error screen, as esc does.
#[test]
fn q_closes_the_screen_of_a_configuration_that_does_not_load() {
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setbrokenq", "bar", |d| {
        std::fs::write(d.join("config.toml"), "[hosts.host-a\n").unwrap();
    });
    p.sees("the configuration does not load");
    p.send(&["q"]);
    p.sees("rc 0");
}

/// Hand check b5b1d7c N6: Apply makes the running service read what it needs, without R; until then it answered nobody. Where no service runs
/// none is started, and where it cannot be reloaded that is said and R stays.
#[test]
fn apply_reloads_a_running_service_by_itself() {
    use std::io::{BufRead, BufReader, Write};
    if !tmux_present() {
        return;
    }
    let p = Pop::new("setreload", "bar", |d| {
        std::fs::write(d.join("config.toml"), SHARED).expect("write");
        std::fs::write(d.join("local.toml"), LOCAL).expect("write");
    });
    let root = p.t.root().to_path_buf();
    let (runtime, bin) = (root.join("rt"), root.join("bin"));
    for d in [
        runtime.join("systemd"),
        runtime.join("daneel/s"),
        bin.clone(),
    ] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    std::fs::write(runtime.join("systemd/private"), "").expect("write");
    let calls = root.join("systemctl-said");
    let fake = bin.join("systemctl");
    daneel_lab::write_program(
        &fake,
        &format!(
            "#!/bin/sh\necho \"$*\" >>'{0}'\ncase \"$*\" in *restart*) mkdir '{1}.busy' || echo OVERLAP >>'{0}'; if [ -f '{1}' ]; then sleep 1; fi; while [ -f '{1}.hang' ]; do sleep 0.1; done; rmdir '{1}.busy'; echo done >>'{0}' ;; esac\n",
            calls.display(),
            root.join("slow").display()
        ),
    );
    let env = format!(
        "DANEEL_CLIENT=x TMUX=/x,1,0 XDG_RUNTIME_DIR='{}' PATH='{}':$PATH",
        runtime.display(),
        bin.display()
    );
    let toggle = |want: &str| {
        p.again(&env);
        p.sees("daneel settings › bar");
        goto(&p, "bar.clock");
        p.send(&["Space"]);
        p.sees("●1 pending");
        p.send(&["A"]);
        p.sees(want)
    };
    // no service: nothing to reload, and none is started
    let s = toggle("no service is running");
    assert!(s.contains("applied 1"), "{s}");
    assert!(!calls.exists(), "a service was started");
    // one that answers `config`, as the service does; the panel's question is answered with other settings until the restart
    let l = std::os::unix::net::UnixListener::bind(runtime.join("daneel/s/client")).expect("bind");
    let (restarted, keeps) = (calls.clone(), root.join("keeps"));
    let old = keeps.clone();
    std::thread::spawn(move || {
        for peer in l.incoming() {
            let mut peer = peer.expect("a peer");
            let mut line = String::new();
            let _ = BufReader::new(&peer).read_line(&mut line);
            let _ = peer.write_all(
                match (
                    line.starts_with("panel "),
                    restarted.exists() && !old.exists(),
                ) {
                    (true, true) => br#"{"hosts":[]}"#,
                    (true, false) => br#"{"other_config":true}"#,
                    _ => b"{}",
                },
            );
        }
    });
    let s = toggle("the service read the configuration again");
    assert!(s.contains("applied 1"), "{s}");
    let t = std::fs::read_to_string(&calls).unwrap_or_default();
    // its start counter first: systemd starts a unit no more than StartLimitBurst times (audit of hc5: six Applies a minute stopped it for good);
    // try-restart: the unit is not started beside a service that somebody runs by hand
    const ONE: &str =
        "--user reset-failed daneel.service\n--user try-restart daneel.service\ndone\n";
    assert_eq!(t, ONE);
    let restarts = || {
        let t = std::fs::read_to_string(&calls).unwrap_or_default();
        t.matches("done").count()
    };
    // a key that the next popup reads needs no reload
    p.again(&env);
    p.sees("daneel settings › bar");
    p.send(&["Escape"]);
    p.sees("rc 0");
    let line = format!(
        "{env} {} settings general; echo rc $?; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel")
    );
    p.t.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    p.sees("daneel settings › general");
    goto(&p, "panel.show_shells");
    p.send(&["Space"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("shown the next time a popup opens");
    assert_eq!(restarts(), 1);
    // two Applies, the second while the first one's reload runs: one more reload after it, and nothing said to have failed
    std::fs::write(root.join("slow"), "").expect("write");
    toggle("reloading the service");
    p.send(&["Space"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    until(
        "both reloads",
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            let s = p.screen();
            assert!(!s.contains("not reloaded"), "{s}");
            if restarts() == 3 && s.contains("the service read the configuration again") {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
    let t = std::fs::read_to_string(&calls).unwrap_or_default();
    assert!(!t.contains("OVERLAP"), "two reloads at once: {t}");
    // left at once: the popup waits for the reload it began
    toggle("reloading the service");
    p.send(&["C-c"]);
    p.sees("rc 0");
    assert_eq!(restarts(), 4, "left before the reload was done");
    // and for the one that was asked for meanwhile
    toggle("reloading the service");
    p.send(&["Space"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    p.sees("after the reload that runs");
    p.send(&["C-c"]);
    let s = p.sees("rc 0");
    assert!(!s.contains("R reload"), "{s}");
    assert_eq!(restarts(), 6, "left before the second one was done");
    std::fs::remove_file(root.join("slow")).expect("remove");
    // the one that answers is not the user service's and keeps its settings: said, and R stays
    std::fs::write(&keeps, "").expect("write");
    p.again(&env);
    p.sees("daneel settings › bar");
    goto(&p, "bar.clock");
    p.send(&["Space"]);
    p.sees("●1 pending");
    p.send(&["A"]);
    let s = until(
        "the reload to give up",
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            let s = p.screen();
            if s.contains("still has its old settings") {
                Ok(s)
            } else {
                Err(s)
            }
        },
    );
    assert!(
        s.contains("applied 1 · not reloaded") && s.contains("R reload"),
        "{s}"
    );
    // R with a configuration that somebody broke meanwhile: its command says so to the popup, not as tmux's message over it
    let asked = root.join("tmux-said");
    let fake = bin.join("tmux");
    daneel_lab::write_program(
        &fake,
        &format!(
            "#!/bin/sh\necho \"$*\" >>'{}'\ncase \"$*\" in *list-clients*) echo '$0 80 24 x' ;; *) echo 1 ;; esac\n",
            asked.display()
        ),
    );
    let good = p.file("config.toml");
    std::fs::write(p.dir.join("config.toml"), format!("bogus_key = 1\n{good}")).expect("write");
    p.send(&["R"]);
    p.sees("bogus_key");
    let t = std::fs::read_to_string(&asked).unwrap_or_default();
    assert!(!t.contains("display-message"), "{t}");
    // left while a reload runs that then fails: the client is told, long enough to read it
    let good = format!("{good}\n[tmux]\nsocket = \"/x\"\n");
    std::fs::write(p.dir.join("config.toml"), good).expect("write");
    toggle("reloading the service");
    p.send(&["C-c"]);
    until(
        "the client to be told",
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            let t = std::fs::read_to_string(&asked).unwrap_or_default();
            let told = t.lines().any(|l| {
                l.contains("display-message -d 4000 -c x")
                    && l.contains("not reloaded: ")
                    && l.contains("still has its old settings")
            });
            if told { Ok(()) } else { Err(t) }
        },
    );
    // a manager that hangs does not hold the popup: once more, and it is left, which the client is told (re-audit of hc5: up to 100 s)
    std::fs::write(root.join("slow.hang"), "").expect("write");
    toggle("reloading the service");
    p.send(&["C-c"]);
    let s = p.sees("esc leaves without it");
    assert!(!s.contains("R reload"), "a key that does nothing: {s}");
    std::thread::sleep(Duration::from_millis(600)); // sleep: a key of the first half second does not count
    p.send(&["C-c"]);
    p.sees("rc 0");
    let t = std::fs::read_to_string(&asked).unwrap_or_default();
    assert!(
        t.contains("left before the service was reloaded: daneel client reload"),
        "{t}"
    );
}

/// Audit of hc5: `client reload` while the files change again: the service that comes back has read the later ones, and so does the check
/// that it is back (it said "still has its old settings" of a service with newer ones).
#[test]
fn a_reload_goes_by_the_files_as_they_are_when_the_service_is_back() {
    use std::io::{BufRead, BufReader, Write};
    let root = daneel_lab::LabRoot::new("reloadlate");
    let (runtime, bin, dir) = (
        root.path().join("rt"),
        root.path().join("bin"),
        root.path().join("c/daneel"),
    );
    for d in [
        runtime.join("systemd"),
        runtime.join("daneel/s"),
        bin.clone(),
        dir.clone(),
    ] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    std::fs::write(runtime.join("systemd/private"), "").expect("write");
    std::fs::write(dir.join("config.toml"), SHARED).expect("write");
    let fake = bin.join("systemctl");
    daneel_lab::write_program(
        &fake,
        &format!(
            "#!/bin/sh\ncase \"$*\" in *restart*) printf '[poll]\\ninterval_ms = 3000\\n' >>'{}' ;; esac\n",
            dir.join("config.toml").display()
        ),
    );
    let l = std::os::unix::net::UnixListener::bind(runtime.join("daneel/s/client")).expect("bind");
    std::thread::spawn(move || {
        // the settings are in the question: the first ones are not the service's any more
        let mut first = None;
        for peer in l.incoming() {
            let mut peer = peer.expect("a peer");
            let mut line = String::new();
            let _ = BufReader::new(&peer).read_line(&mut line);
            let answer: &[u8] = if !line.starts_with("panel ") {
                b"{}"
            } else if *first.get_or_insert_with(|| line.clone()) == line {
                br#"{"other_config":true}"#
            } else {
                br#"{"hosts":[]}"#
            };
            let _ = peer.write_all(answer);
        }
    });
    // the first question is asked with the settings of before: by a `ls`-like caller that has just read them
    let ask = |args: &[&str]| {
        let path = std::env::var("PATH").expect("PATH");
        std::process::Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(args)
            .env_clear()
            .env("PATH", format!("{}:{path}", bin.display()))
            .env("HOME", root.path())
            .env("XDG_CONFIG_HOME", root.path().join("c"))
            .env("XDG_RUNTIME_DIR", &runtime)
            .output()
            .expect("run")
    };
    let o = ask(&["client", "reload"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}
