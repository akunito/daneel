//! The panel as it is run: in a tmux pane.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/scenes.rs"]
mod scenes;
mod support;

use daneel_lab::{LabRoot, Server, frame_text, golden, parse_capture, tmux_present};
use scenes::{HOSTS, SCENES};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::*;

const PANE: &str = "lab:0";

/// Stands for the service: it says whatever it is told to; a snooze it keeps, and takes.
struct Fake(
    Arc<Mutex<String>>,
    Arc<Mutex<Vec<String>>>,
    Arc<Mutex<Vec<String>>>,
);

impl Fake {
    fn start(runtime: &Path, answer: &str) -> Self {
        let dir = runtime.join("daneel/s");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let l = UnixListener::bind(dir.join("client")).expect("bind");
        let answer = Arc::new(Mutex::new(answer.to_owned()));
        let says = answer.clone();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let keep = asked.clone();
        let cleared: Arc<Mutex<Vec<String>>> = Arc::default();
        let clears = cleared.clone();
        // Ends with the test.
        std::thread::spawn(move || {
            for peer in l.incoming() {
                let mut peer = peer.expect("a peer");
                let mut line = String::new();
                let _ = BufReader::new(&peer).read_line(&mut line);
                if line.starts_with("snooze ") {
                    keep.lock().expect("lock").push(line);
                    let _ = peer.write_all(b"ok\n");
                    continue;
                }
                // what the list of missed ones showed, once it is left: the panel must tell, the answer is nothing to look at here
                if line.starts_with("missed ") {
                    clears.lock().expect("lock").push(line);
                    let _ = peer.write_all(b"ok\n");
                    continue;
                }
                assert!(line.starts_with("panel "), "{line:?}");
                let text = says.lock().expect("lock").clone();
                let _ = peer.write_all(text.as_bytes());
            }
        });
        Fake(answer, asked, cleared)
    }

    /// The snoozes it was asked for, without the configuration's hash.
    fn snoozes(&self) -> Vec<String> {
        let all = self.1.lock().expect("lock");
        all.iter()
            .map(|l| l.trim_end().splitn(3, ' ').nth(2).unwrap_or("").to_owned())
            .collect()
    }

    /// The clears of the missed list it was sent, as `IDS` (the hash of the configuration left out).
    fn clears(&self) -> Vec<String> {
        let all = self.2.lock().expect("lock");
        all.iter()
            .map(|l| l.trim_end().splitn(3, ' ').nth(2).unwrap_or("").to_owned())
            .collect()
    }

    fn says(&self, answer: &str) {
        answer.clone_into(&mut self.0.lock().expect("lock"));
    }
}

/// A tmux server of that size, with a machine's files in its root.
fn server(name: &str, w: usize, h: usize, config: &str) -> Server {
    let s = Server::start(name);
    s.ok(&["set-option", "-g", "status", "off"]);
    s.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    resize(&s, w, h);
    let dir = s.root().join("c/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("config.json"), config).expect("write");
    std::fs::create_dir_all(s.root().join("r")).expect("mkdir");
    s
}

fn resize(s: &Server, w: usize, h: usize) {
    s.ok(&[
        "resize-window",
        "-t",
        PANE,
        "-x",
        &w.to_string(),
        "-y",
        &h.to_string(),
    ]);
}

fn run(s: &Server, root: &Path, runtime: &Path) {
    run_with(s, root, runtime, "");
}

/// `run` with the panel's own arguments after `panel`. These scenes have no tmux behind the panel (TMUX_TMPDIR is the empty runtime dir):
/// `env -u TMUX`, else daneel speaks to the lab server the pane is in, as it does in any tmux (its prefix table lengthens the help's title,
/// which then no longer fits in 64 columns). The same for the other scenes without a server here and in threads.rs and newpopup.rs; a panel
/// in a popup of the lab server (the panes of this machine, the host menu) keeps $TMUX: that server is the one it shows.
fn run_with(s: &Server, root: &Path, runtime: &Path, args: &str) {
    let cmd = format!(
        "cd /; env -u TMUX TZ=UTC HOME={0} XDG_CONFIG_HOME={0}/c XDG_STATE_HOME={0}/state XDG_RUNTIME_DIR={1} TMUX_TMPDIR={1} {2} panel{args}; echo rc $?; exec sleep 1000",
        root.display(),
        runtime.display(),
        env!("CARGO_BIN_EXE_daneel")
    );
    s.ok(&["respawn-pane", "-k", "-t", PANE, &cmd]);
}

/// As a golden file has it.
fn shown(s: &Server, w: usize, h: usize) -> String {
    let rows = parse_capture(&s.ok(&["capture-pane", "-peN", "-t", PANE]), w, h);
    frame_text(rows.iter().map(Vec::as_slice))
}

#[track_caller]
fn wait_for(s: &Server, what: impl Fn(&str) -> bool) -> String {
    s.wait(&["capture-pane", "-p", "-t", PANE], what)
}

// export.dir under HOME: the export menu says "saved to ~/exports" here and in the golden frames, whatever the lab's root is
const CONFIG: &str =
    r#"{"self":{"name":"host-a"},"hosts":{"host-a":{},"host-b":{}},"export":{"dir":"~/exports"}}"#;

#[test]
fn tmux_shows_the_golden_frames() {
    if !tmux_present() {
        return;
    }
    let s = server("golden", 80, 24, CONFIG);
    let runtime = s.root().join("r");
    let fake = Fake::start(&runtime, HOSTS);
    for scene in SCENES {
        fake.says(scene.answer);
        resize(&s, scene.w, scene.h);
        run(&s, s.root(), &runtime);
        // Before the first answer keys would go to an empty list.
        wait_for(&s, |t| {
            !t.contains("asking")
                && (t.contains("host-")
                    || t.contains("ho…")
                    || t.contains("old settings: daneel client reload")
                    // board 44: a popup under 24×6 says only that
                    || t.contains("too small"))
        });
        for k in scene.keys {
            s.ok(&["send-keys", "-t", PANE, k]);
        }
        let want = golden(scene.name);
        let what = format!("{} as its golden frame:\n{want}", scene.name);
        daneel_lab::until(
            &what,
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let got = shown(&s, scene.w, scene.h);
                if got == want {
                    Ok(())
                } else {
                    Err(format!("\n{got}"))
                }
            },
        );
    }
}

/// Board 47: `N` shows the list; leaving it by esc, by `N`, or by closing the panel sends the ids that were shown, once each time.
/// Item 7 (decided 2026-12-22): the counts menu's Notifications… opens the panel with `--missed`: on its missed list, no key pressed; Escape goes
/// on to the queue, as from N.
#[test]
fn the_panel_opens_on_its_missed_list_when_asked() {
    if !tmux_present() {
        return;
    }
    let s = server("missedopen", 120, 30, CONFIG);
    let runtime = s.root().join("r");
    let fake = Fake::start(&runtime, scenes::MISSED);
    run_with(&s, s.root(), &runtime, " --missed");
    wait_for(&s, |t| t.contains("missed · 5"));
    s.press_when(PANE, "missed · 5", &["Escape"]);
    // what it showed is told to the service, as after N (audit: the fake keeps the five, so the footer alone proves nothing)
    daneel_lab::until(
        "the clear after esc",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let got: Vec<Vec<u64>> = fake
                .clears()
                .iter()
                .map(|l| {
                    let mut v: Vec<u64> = l.split(',').filter_map(|i| i.parse().ok()).collect();
                    v.sort_unstable();
                    v
                })
                .collect();
            if got == [vec![5, 6, 7, 8, 9]] {
                Ok(())
            } else {
                Err(format!("{:?}", fake.clears()))
            }
        },
    );
    wait_for(&s, |t| t.contains(" hosts") && !t.contains("missed · "));
}

#[test]
fn leaving_the_missed_list_tells_the_service() {
    if !tmux_present() {
        return;
    }
    let s = server("missed", 120, 30, CONFIG);
    let runtime = s.root().join("r");
    let fake = Fake::start(&runtime, scenes::MISSED);
    run(&s, s.root(), &runtime);
    wait_for(&s, |t| t.contains("N missed 5"));
    let press = |k: &str| {
        s.ok(&["send-keys", "-t", PANE, k]);
    };
    let ids = |f: &Fake| -> Vec<Vec<u64>> {
        f.clears()
            .iter()
            .map(|l| {
                let mut v: Vec<u64> = l.split(',').filter_map(|i| i.parse().ok()).collect();
                v.sort_unstable();
                v
            })
            .collect()
    };
    press("N");
    wait_for(&s, |t| t.contains("missed · 5"));
    press("Escape");
    daneel_lab::until(
        "the clear after esc",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let got = ids(&fake);
            if got == [vec![5, 6, 7, 8, 9]] {
                Ok(())
            } else {
                Err(format!("{:?}", fake.clears()))
            }
        },
    );
    // the fake keeps saying five: N again, and the panel closed with q while the list is up
    press("N");
    wait_for(&s, |t| t.contains("missed · 5"));
    press("q");
    daneel_lab::until(
        "the clear after q",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let got = ids(&fake);
            if got == [vec![5, 6, 7, 8, 9], vec![5, 6, 7, 8, 9]] {
                Ok(())
            } else {
                Err(format!("{:?}", fake.clears()))
            }
        },
    );
}

/// The list changes under whoever is looking at it: what is selected stays so.
#[test]
fn the_selection_stays_on_its_pane() {
    if !tmux_present() {
        return;
    }
    let s = server("select", 80, 24, CONFIG);
    let runtime = s.root().join("r");
    let pane = |id: usize, state: &str| {
        format!(
            r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"w{id}","command":"c{id}","state":{state},"path":"/","title":""}}"#
        )
    };
    let answer = |start: u32, panes: &[String]| {
        format!(
            r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":1,"start_time":{start}}},"panes":[{}]}}]}}"#,
            panes.join(",")
        )
    };
    let fake = Fake::start(
        &runtime,
        &answer(
            1,
            &[
                pane(1, "\"idle\""),
                pane(2, "\"idle\""),
                pane(3, "\"idle\""),
            ],
        ),
    );
    run(&s, s.root(), &runtime);
    let selected = |id: usize| {
        wait_for(&s, |t| {
            t.lines()
                .any(|l| l.trim_end() == format!("       host-a · / · c{id}"))
        })
    };
    s.press_when(PANE, "w3", &["Down"]);
    selected(2);
    // It goes up and others come in between.
    fake.says(&answer(
        1,
        &[
            pane(1, "\"blocked\""),
            pane(2, "\"blocked\""),
            pane(3, "\"blocked\""),
            pane(0, "\"blocked\""),
        ],
    ));
    wait_for(&s, |t| t.contains("NEED YOU"));
    selected(2);
    // It is gone: the one in its place.
    fake.says(&answer(1, &[pane(1, "\"idle\""), pane(3, "\"idle\"")]));
    wait_for(&s, |t| !t.contains("w2"));
    selected(3);
    // It comes back, and takes nothing away from whoever looks at another by now; not even when that one moves.
    fake.says(&answer(
        1,
        &[
            pane(1, "\"idle\""),
            pane(2, "\"idle\""),
            pane(3, "\"idle\""),
            pane(4, "\"blocked\""),
        ],
    ));
    wait_for(&s, |t| t.contains("w2") && t.contains("NEED YOU"));
    selected(3);
    // A filter starts at its first match.
    s.ok(&["send-keys", "-t", PANE, "/", "w", "1"]);
    selected(1);
    s.ok(&["send-keys", "-t", PANE, "Escape"]);
    fake.says(&answer(
        1,
        &[
            pane(1, "\"idle\""),
            pane(2, "\"idle\""),
            pane(3, "\"idle\""),
        ],
    ));
    wait_for(&s, |t| t.contains("? keys") && !t.contains("NEED YOU"));
    // The same number on another server is another pane.
    s.ok(&["send-keys", "-t", PANE, "Home"]);
    selected(1);
    s.ok(&["send-keys", "-t", PANE, "End"]);
    selected(3);
    fake.says(&answer(
        2,
        &[
            pane(3, "\"idle\""),
            pane(5, "\"idle\""),
            pane(6, "\"idle\""),
        ],
    ));
    wait_for(&s, |t| t.contains("w6"));
    selected(6);
    // With a filter, Escape only takes that away.
    s.ok(&["send-keys", "-t", PANE, "/", "w", "5", "Enter"]);
    wait_for(&s, |t| t.contains("/  w5") && !t.contains("w6"));
    s.ok(&["send-keys", "-t", PANE, "Escape"]);
    wait_for(&s, |t| t.contains("? keys") && t.contains("w6"));
    s.ok(&["send-keys", "-t", PANE, "q"]);
    wait_for(&s, |t| t.contains("rc 0"));
}

/// Release check of f893cde: with the user unit there, what starts the service is systemd, and the panel says that, whole on 45 columns.
#[test]
#[cfg(target_os = "linux")]
fn it_says_how_the_service_is_started_here() {
    if !tmux_present() {
        return;
    }
    let s = server("unit", 45, 12, r#"{"hosts":{"host-a":{}}}"#);
    let runtime = s.root().join("r");
    run(&s, s.root(), &runtime);
    wait_for(&s, |t| {
        t.contains("no service is running: daneel client run")
    });
    let units = s.root().join("c/systemd/user");
    std::fs::create_dir_all(&units).expect("mkdir");
    std::fs::write(units.join("daneel.service"), "").expect("write");
    // the same panel sees it, too
    wait_for(&s, |t| {
        t.contains("no service: systemctl --user start daneel")
    });
}

#[test]
fn every_way_to_close_it() {
    if !tmux_present() {
        return;
    }
    let s = server(
        "close",
        60,
        12,
        r#"{"hosts":{"host-a":{}},"panel":{"keys":{"close":"x"}}}"#,
    );
    let runtime = s.root().join("r");
    let open = || {
        run(&s, s.root(), &runtime);
        // No service at all.
        wait_for(&s, |t| t.contains("no service is running"));
    };
    for keys in [
        &["x"][..],
        &["C-c"],
        &["?", "x", "x"],
        &["/", "x", "C-c"],
        &["/", "x", "Enter", "x"],
    ] {
        open();
        for k in keys {
            s.ok(&["send-keys", "-t", PANE, k]);
        }
        wait_for(&s, |t| t.contains("rc 0"));
    }
    // In the help another key only goes back.
    open();
    s.ok(&["send-keys", "-t", PANE, "?"]);
    s.press_when(PANE, "find a key or what it does", &["x"]);
    s.press_when(PANE, "? keys", &["x"]);
    wait_for(&s, |t| t.contains("rc 0"));
    // Not its key any more, and a paste is not typed.
    open();
    s.ok(&["send-keys", "-t", PANE, "q"]);
    s.ok(&["set-buffer", "x\nx"]);
    s.ok(&["paste-buffer", "-p", "-t", PANE]);
    s.press_when(PANE, "/  xx", &["Escape"]);
    wait_for(&s, |t| t.contains("? keys") && !t.contains("/  xx"));
    s.ok(&["send-keys", "-t", PANE, "x"]);
    wait_for(&s, |t| t.contains("rc 0"));
}

#[test]
fn errors_are_errors() {
    let root = LabRoot::new("panelerr");
    std::fs::create_dir_all(root.path().join("c/daneel")).expect("mkdir");
    let daneel = |config: &str, args: &[&str]| {
        std::fs::write(root.path().join("c/daneel/config.json"), config).expect("write");
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_daneel"));
        let o = c
            .args(args)
            .env_clear()
            .env("XDG_CONFIG_HOME", root.path().join("c"))
            .env("XDG_RUNTIME_DIR", root.path())
            .stdin(std::process::Stdio::null())
            .output()
            .expect("spawn");
        (o.status.code(), String::from_utf8(o.stderr).expect("utf-8"))
    };
    for (config, args, rc, what) in [
        (CONFIG, &["panel"][..], 1, "not in a terminal"),
        (CONFIG, &["--json", "panel"], 2, ""),
        (
            CONFIG,
            &["panel", "x"],
            2,
            "STATE is asks, error, done or working",
        ),
        (CONFIG, &["panel", "done", "asks"], 2, "wrong arguments"),
        (CONFIG, &["panel", "done"], 1, "not in a terminal"),
        (
            CONFIG,
            &["panel", "--host", "host-a"],
            1,
            "not in a terminal",
        ),
        (CONFIG, &["panel", "--host", "nope"], 2, "no host \"nope\""),
        (
            CONFIG,
            &["ls", "--host", "host-a"],
            2,
            "--host goes with panel and doctor",
        ),
        (CONFIG, &["panel", "--host"], 2, "--host needs a name"),
        (CONFIG, &["ls", "--missed"], 2, "--missed goes with panel"),
        // Panel release check F9: what opened What to do…, said in its title, only there
        (
            CONFIG,
            &["fix", "--from", "panel", "host-a"],
            2,
            "--from goes with fix --popup",
        ),
        (
            CONFIG,
            &["panel", "--from", "tab"],
            2,
            "--from goes with fix --popup",
        ),
        (
            CONFIG,
            &["fix", "--popup", "--from", "chip", "host-a"],
            2,
            "--from takes panel or tab",
        ),
        (
            CONFIG,
            &["panel", "--read-only"],
            2,
            "--read-only goes with open",
        ),
        (
            CONFIG,
            &["panel", "--missed", "--keys"],
            2,
            "--keys or --missed",
        ),
        (CONFIG, &["panel", "--missed"], 1, "not in a terminal"),
        (
            CONFIG,
            &["panel", "--missed", "asks"],
            2,
            "--missed goes with panel alone",
        ),
        (
            CONFIG,
            &["panel", "--missed", "--host", "host-a"],
            2,
            "--missed goes with panel alone",
        ),
        (r#"{"hosts":{}}"#, &["panel"], 1, "no enabled hosts"),
        (
            r#"{"panel":{"keys":{"up":["x","x"]}}}"#,
            &["panel"],
            1,
            "panel.keys.up",
        ),
    ] {
        let (code, err) = daneel(config, args);
        assert_eq!(code, Some(rc), "{args:?} {config}: {err}");
        assert!(err.contains(what), "{err}");
    }
}

/// Once the service answers (`asks` is the service's alone, never a host's): how soon a service answers at its start is not what the tests
/// that start one are about, and under load its first answer came after the panel's wait of 5 s (a round red on "the service does not
/// answer"); the panel asks again on its own, so this is the state it waits for.
fn serving(l: &Lab) {
    daneel_lab::until(
        "the service answers",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let o = l.daneel(&["--json", "asks"]).output().expect("spawn");
            match o.status.success() {
                true => Ok(()),
                false => Err(String::from_utf8_lossy(&o.stdout).into_owned()),
            }
        },
    );
}

/// D3 for the panel: a host that does not answer, and a service that has answered once but knows no host yet, hide nothing else and delay
/// no key.
#[test]
fn a_frozen_host_delays_no_key() {
    // the lab's panes run its fake agent (a row each); panel.show_shells would list shells too (ANSWER panel-shells (b))
    let Some(l) = Lab::with(
        "panel",
        r#"{"interval_ms":500,"timeout_ms":3000}"#,
        &[],
        |_| r#","panel":{"show_shells":true}"#.to_owned(),
    ) else {
        return;
    };
    let s = Server::start("panelkeys");
    s.ok(&["set-option", "-g", "status", "off"]);
    s.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    let frozen = l.h.freeze_tmux("host-a");
    let svc = l.service();
    serving(&l);
    run(&s, &l.h.path(""), &l.h.runtime());
    // One is there, the other not yet known: `ls` would have to ask both.
    wait_for(&s, |t| t.contains("host-a … not") && t.contains("0 claude"));
    let frozen_b = l.h.freeze_tmux("host-b");
    let mut times = Vec::new();
    for i in 0..60 {
        let (key, want) = if i % 2 == 0 {
            ("?", "find a key or what it does")
        } else {
            ("x", "? keys")
        };
        let t = Instant::now();
        s.ok(&["send-keys", "-t", PANE, key]);
        wait_for(&s, |t| t.contains(want));
        times.push(t.elapsed());
    }
    times.sort();
    // A frozen host would take 3 s. Most of this is the two tmux commands or more that see it happen: alone 95 % took under 5 ms, and with every core busy
    // with something else up to 100.
    eprintln!("95 % of the keys: {:?}", times[56]);
    assert!(times[56] < Duration::from_millis(300), "{times:?}");
    frozen.resume();
    frozen_b.resume();
    // It says so when the service goes, and what is there stays.
    drop(svc);
    wait_for(&s, |t| {
        t.contains("no service is running") && t.contains("0 claude") && t.contains("host-b … not")
    });
    // One with another configuration, which the panel then reads too.
    let config = l.h.path("c/daneel/config.json");
    let text = std::fs::read_to_string(&config).expect("read");
    std::fs::write(&config, text.replace("3000", "3001")).expect("write");
    let svc = l.service();
    serving(&l);
    wait_for(&s, |t| !t.contains("service") && !t.contains("not known"));
    // Here it is the service that has not.
    std::fs::write(&config, &text).expect("write");
    run(&s, &l.h.path(""), &l.h.runtime());
    wait_for(&s, |t| t.contains("old settings: daneel client reload"));
    drop(svc);
    let _svc = l.service();
    serving(&l);
    wait_for(&s, |t| !t.contains("service") && !t.contains("not known"));
    // Other keys are not another configuration.
    let keys = text.replace("\"panel\":{", "\"panel\":{\"preset\":\"vim\",");
    assert!(keys != text);
    std::fs::write(&config, keys).expect("write");
    run(&s, &l.h.path(""), &l.h.runtime());
    wait_for(&s, |t| {
        t.contains("0 claude") && !t.contains("service") && !t.contains("not known")
    });
}

/// Those without panes cannot be selected, and the first and the last are such ones: they can be seen all the same.
#[test]
fn every_machine_can_be_seen() {
    if !tmux_present() {
        return;
    }
    let s = server("beyond", 40, 8, CONFIG);
    let runtime = s.root().join("r");
    let down = |n: &str| {
        format!(
            r#"{{"host":"{n}","ok":false,"current":true,"error":{{"code":"x","message":"it is down"}}}}"#
        )
    };
    let panes: Vec<String> = (0..10)
        .map(|i| format!(r#"{{"session":"s","window":{i},"pane_id":{i},"window_name":"w{i}","command":"c{i}{}","state":"idle","path":"/","title":""}}"#, if i < 5 { "low" } else { "" }))
        .collect();
    let up = format!(
        r#"{{"host":"mid","ok":true,"current":true,"age_ms":1,"server":{{"pid":1,"start_time":1}},"panes":[{}]}}"#,
        panes.join(",")
    );
    let names = |p: &str| {
        (0..8)
            .map(|i| down(&format!("{p}{i}")))
            .collect::<Vec<_>>()
            .join(",")
    };
    let all = format!(r#"{{"hosts":[{},{up},{}]}}"#, names("a"), names("z"));
    let fake = Fake::start(&runtime, &all);
    run(&s, s.root(), &runtime);
    let key = |k: &str| s.ok(&["send-keys", "-t", PANE, k]);
    // The first pane, though eight machines come before it.
    wait_for(&s, |t| t.contains("w0"));
    key("Home");
    wait_for(&s, |t| t.starts_with(" a0"));
    key("End");
    wait_for(&s, |t| t.contains("w9"));
    key("End");
    wait_for(&s, |t| t.contains("z7"));
    key("Up");
    wait_for(&s, |t| t.contains("w8"));
    key("Home");
    wait_for(&s, |t| t.contains("w0"));
    // One line at a time, and back by Enter to what it would open.
    for i in (0..8).rev() {
        key("Up");
        wait_for(&s, |t| t.contains(&format!("a{i}")));
    }
    key("Enter");
    wait_for(&s, |t| t.contains("w0") && !t.contains("only the panes"));
    // A filter starts at its first match, though the last one is nearer.
    for k in ["End", "/", "l", "o", "w", "Enter"] {
        key(k);
    }
    // (40 columns draw no detail line under the row, board 48: the selection is the first match, w0, and w9 is not listed)
    wait_for(&s, |t| t.contains("◆   0 w0") && !t.contains("w9"));
    key("Escape");
    wait_for(&s, |t| !t.contains("/low"));
    // Nothing at all to select.
    fake.says(&format!(r#"{{"hosts":[{},{}]}}"#, names("a"), names("z")));
    wait_for(&s, |t| t.contains("a0") || t.contains("z0"));
    key("End");
    wait_for(&s, |t| t.contains("z7"));
    key("Home");
    wait_for(&s, |t| t.starts_with(" a0"));
    // One from before there was a panel.
    fake.says("");
    wait_for(&s, |t| t.contains("another version: daneel client reload"));
}

/// Home on the first row, End on the last, when everything is in sight: nothing scrolls, so the Enter after them opens (it was spent on bringing back a
/// selection that had never left the screen).
#[test]
fn enter_after_home_on_the_first_row() {
    if !tmux_present() {
        return;
    }
    let s = server("edges", 60, 12, CONFIG);
    let runtime = s.root().join("r");
    let panes: Vec<String> = (0..2)
        .map(|i| format!(r#"{{"session":"s","window":{i},"pane_id":{i},"window_name":"w{i}","command":"c{i}","state":"idle","path":"/","title":""}}"#))
        .collect();
    let up = format!(
        r#"{{"hosts":[{{"host":"elsewhere","ok":true,"current":true,"age_ms":1,"server":{{"pid":1,"start_time":1}},"panes":[{}]}}]}}"#,
        panes.join(",")
    );
    let _fake = Fake::start(&runtime, &up);
    run(&s, s.root(), &runtime);
    let key = |k: &str| s.ok(&["send-keys", "-t", PANE, k]);
    wait_for(&s, |t| t.contains("w1"));
    for edge in ["Home", "End"] {
        // Any key takes the last message away.
        key(edge);
        wait_for(&s, |t| !t.contains("not in this configuration"));
        key("Enter");
        wait_for(&s, |t| t.contains("not in this configuration"));
    }
}

/// After the service has started again it does not know every host at once.
#[test]
fn a_host_that_is_not_known_yet_keeps_its_panes() {
    if !tmux_present() {
        return;
    }
    let s = server("again", 60, 14, CONFIG);
    let runtime = s.root().join("r");
    let up = |n: &str, age: u32| {
        format!(
            r#"{{"host":"{n}","ok":true,"current":true,"age_ms":{age},"server":{{"pid":1,"start_time":1}},"panes":[{{"session":"s","window":0,"pane_id":0,"window_name":"of-{n}","command":"c","state":"idle","path":"/","title":""}}]}}"#
        )
    };
    let hosts = |b: &str| format!(r#"{{"hosts":[{},{b}]}}"#, up("host-a", 1));
    let fake = Fake::start(&runtime, &hosts(&up("host-b", 1)));
    run(&s, s.root(), &runtime);
    s.press_when(PANE, "of-host-b", &["End"]);
    wait_for(&s, |t| t.contains("host-b · / · c"));
    // Other panes come in before it.
    let more = up("host-a", 1).replace(r#""panes":["#, r#""panes":[{"session":"a","window":1,"pane_id":8,"window_name":"x","command":"d","state":"idle","path":"/","title":""},{"session":"a","window":2,"pane_id":9,"window_name":"x","command":"d","state":"idle","path":"/","title":""},"#);
    fake.says(&format!(
        r#"{{"hosts":[{more},{{"host":"host-b","ok":true,"current":false}}]}}"#
    ));
    wait_for(&s, |t| t.contains("a:2") && t.contains("host-b · / · c"));
    for (b, what) in [
        (
            r#"{"host":"host-b","ok":true,"current":false}"#,
            "not known yet",
        ),
        (
            r#"{"host":"host-b","ok":false,"current":true,"error":{"code":"x","message":"it is down"}}"#,
            "it is down",
        ),
    ] {
        fake.says(&hosts(b));
        wait_for(&s, |t| {
            t.contains(what) && t.contains("of-host-b") && t.contains("host-b · / · c")
        });
    }
    // What the service does know of a host that fails is newer.
    fake.says(&hosts(
        &up("host-b", 5)
            .replace(
                r#""ok":true"#,
                r#""ok":false,"error":{"code":"x","message":"gone"}"#,
            )
            .replace("of-host-b", "newer"),
    ));
    wait_for(&s, |t| t.contains("newer") && !t.contains("of-host-b"));
    // An old answer says so.
    fake.says(&hosts(&up("host-b", 75_000)));
    wait_for(&s, |t| {
        t.contains("host-b ● 1m ago") && t.contains("host-b · / · c")
    });
    // Without it for sure.
    fake.says(&hosts(
        r#"{"host":"host-b","ok":true,"current":true,"age_ms":1,"server":null,"panes":[]}"#,
    ));
    wait_for(&s, |t| {
        t.contains("no tmux server") && t.contains("host-a · / · c")
    });
}

/// What can be done with the panes of the machine that the panel runs on, in the tmux that it runs in.
#[test]
fn the_panes_of_this_machine() {
    if !tmux_present() {
        return;
    }
    let s = server("own", 100, 40, "");
    let runtime = s.root().join("r");
    std::fs::write(
        s.root().join("c/daneel/config.json"),
        format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-b":{{}}}},"tmux":{{"socket":"{}"}}}}"#,
            s.sock()
        ),
    )
    .expect("write");
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:1",
        "-n",
        "other",
        "printf 'one\\ntwo\\nthree\\nfour\\nfive\\nsix\\nthe last\\n\\n\\n'; exec sleep 1000",
    ]);
    let ask = |what: &str| s.ok(&["display-message", "-p", "-t", "lab:1", what]);
    let pane = ask("#{pane_id}");
    let answer = |pid: &str| {
        format!(
            r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":{pid},"start_time":1}},"panes":[{{"session":"lab","window":1,"pane_id":{},"window_name":"other","command":"claude","state":"done","path":"/","title":"all of it"}}]}}]}}"#,
            pane.trim_start_matches('%')
        )
    };
    let pid = ask("#{pid}");
    let fake = Fake::start(&runtime, &answer(&pid));
    run(&s, s.root(), &runtime);

    // The last lines that say anything.
    let t = wait_for(&s, |t| t.contains("the last"));
    assert!(t.contains("preview · host-a 1 other · last 6 lines"), "{t}");
    assert!(t.contains(" two\n") && !t.contains(" one\n"), "{t}");

    // Seen, if it is still done.
    let state = || s.ok(&["show-options", "-pqv", "-t", "lab:1", "@claude"]);
    let set = |v: &str| s.ok(&["set-option", "-p", "-t", "lab:1", "@claude", v]);
    let key = |k: &str| s.ok(&["send-keys", "-t", PANE, k]);
    set("busy");
    key("x");
    // The panel has done it by the time that it shows what the next key did.
    key("?");
    wait_for(&s, |t| t.contains("find a key or what it does"));
    assert_eq!(state(), "busy");
    key("?");
    set("done");
    key("x");
    s.wait(&["show-options", "-pqv", "-t", "lab:1", "@claude"], |v| {
        v.trim() == "idle"
    });

    // A pane that has gone says so; and the same number on another server is another pane.
    set("done");
    let id = format!("\"pane_id\":{},", pane.trim_start_matches('%'));
    fake.says(&answer(&pid).replace(&id, "\"pane_id\":77,"));
    wait_for(&s, |t| {
        t.contains("last 6 lines") && !t.contains("the last")
    });
    // The last x was for the one that went: the next key goes on with what is there.
    key("x");
    wait_for(&s, |t| t.contains("that pane is gone"));
    key("Enter");
    wait_for(&s, |t| t.contains("that pane is gone"));
    // Back in between, to be sure of which of the two is on the screen.
    fake.says(&answer(&pid));
    wait_for(&s, |t| t.contains("the last"));
    fake.says(&answer("1"));
    wait_for(&s, |t| {
        t.contains("last 6 lines") && !t.contains("the last")
    });
    // No key of ours made it go: the first one says that another is under the cursor now (F0), the second is meant for that.
    key("x");
    wait_for(&s, |t| t.contains("what was selected left the list"));
    key("x");
    wait_for(&s, |t| t.contains("that pane is gone"));
    assert_eq!(state(), "done");
    key("Enter");
    wait_for(&s, |t| t.contains("that pane is of another tmux server"));
    fake.says(&answer(&pid));
    wait_for(&s, |t| t.contains("the last"));
    key("q");
    wait_for(&s, |t| t.contains("rc 0"));

    // Two people look at it, and each goes where they say.
    // Each popup's script says in panel.log that it started, how the panel ended and why (its daneel/panel-end), the h key that it was pressed;
    // a panel that ends with an error stays on the screen with its code. Its last `sleep` keeps the popup up after the panel has ended, as a
    // loaded machine does: keys sent then go to the popup that is closing and are lost. For weeks that was one gate in many red with only the
    // shell's "$ x" on the screen, read as a panel that ended by itself; `closed` waits for it, and without one of those this is red each time.
    let log = s.root().join("panel.log");
    let script = s.root().join("panel.sh");
    std::fs::write(
        &script,
        format!(
            "echo start >>{3}\nHOME={0} XDG_CONFIG_HOME={0}/c XDG_RUNTIME_DIR={1} TMUX_TMPDIR={1} {2} panel\nrc=$?\necho \"rc $rc: $(cat {1}/daneel/panel-end 2>/dev/null)\" >>{3}\n[ $rc = 0 ] || {{ echo \"panel rc $rc\"; sleep 30; }}\nsleep 0.3\n",
            s.root().display(),
            runtime.display(),
            env!("CARGO_BIN_EXE_daneel"),
            log.display()
        ),
    )
    .expect("write");
    let popup = format!(
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} 'sh {}'",
        script.display()
    );
    s.ok(&["bind-key", "g", "run-shell", "-C", &popup]);
    let bare = format!("sh {}", script.display());
    // one string: as separate arguments, tmux ends bind-key at the ";" and runs display-popup at once ("no current client")
    let key_h = format!(
        "run-shell -b 'echo key-h >>{}' ; display-popup -E '{bare}'",
        log.display()
    );
    s.ok(&["bind-key", "h", &key_h]);
    let out = Server::start("ownout");
    let mut ttys = Vec::new();
    for (i, session) in ["a", "b"].iter().enumerate() {
        s.ok(&["new-session", "-d", "-s", session, "/bin/sh"]);
        let window = format!("lab:{i}");
        let attach = format!(
            "env -u TMUX -u TMUX_PANE tmux -u -S {} attach -t {session}",
            s.sock()
        );
        if i == 0 {
            out.ok(&["respawn-pane", "-k", "-t", &window, &attach]);
        } else {
            out.ok(&["new-window", "-t", &window, &attach]);
        }
        ttys.push(out.ok(&["display-message", "-p", "-t", &window, "#{pane_tty}"]));
    }
    let at = |i: usize, want: &str| {
        let want = format!("{} {want}", ttys[i]);
        s.wait(
            &[
                "list-clients",
                "-F",
                "#{client_tty} #{session_name}:#{window_index}",
            ],
            |c| c.lines().any(|l| l == want),
        );
    };
    at(0, "a:0");
    at(1, "b:0");
    let press = |i: usize, keys: &[&str]| {
        let w = format!("lab:{i}");
        out.ok(&[&["send-keys", "-t", &w], keys].concat());
    };
    let sees = |i: usize, what: &str| {
        let w = format!("lab:{i}");
        daneel_lab::until(
            &format!("{w} to show {what:?}"),
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(5),
            || {
                let t = out.ok(&["capture-pane", "-p", "-t", &w]);
                if t.contains(what) {
                    Ok(())
                } else {
                    let log = std::fs::read_to_string(&log).unwrap_or_default();
                    Err(format!("{t:?}; panel.log: {log:?}"))
                }
            },
        );
    };
    // a popup's screen, in its frame: the frame is what Server::press_when_no_popup waits to see go
    let in_popup = |i: usize, what: &str| {
        sees(i, what);
        out.popup(&format!("lab:{i}"), what);
    };
    // keys once no popup is on that screen: one still closing takes them (Server::press_when_no_popup)
    let press_after_popup = |i: usize, keys: &[&str]| {
        out.press_when_no_popup(&format!("lab:{i}"), keys);
    };
    press(1, &["C-b", "g"]);
    in_popup(1, "NEED YOU");
    // The other one was the last to do anything, which is whom tmux would take.
    press(0, &["x"]);
    sees(0, "x");
    press(1, &["Enter"]);
    at(1, "lab:1");
    at(0, "a:0");
    // Whoever makes a popup that does not say whose it is, is told so.
    press(0, &["C-b", "h"]);
    in_popup(0, "NEED YOU");
    press(0, &["Enter"]);
    sees(0, "DANEEL_CLIENT is not set");
    press(0, &["q"]);
    // The panel says why it ended: a key here; a popup closed from outside is a hangup or the end of its input, never an action.
    let logged = |what: &str, ends: &[&str]| {
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(5),
            || {
                let log = std::fs::read_to_string(&log).unwrap_or_default();
                let last = log.lines().last().unwrap_or("");
                if last.starts_with("rc 0: ") && ends.iter().any(|e| last.ends_with(e)) {
                    Ok(())
                } else {
                    Err(format!("{log:?}"))
                }
            },
        );
    };
    logged("closed by a key", &[" closed by a key"]);
    press_after_popup(0, &["C-b", "h"]);
    in_popup(0, "NEED YOU");
    // Closed from outside, the popup's shell goes too (no "rc" line): the panel's own file says it.
    s.ok(&["display-popup", "-C", "-c", ttys[0].trim()]);
    let end = runtime.join("daneel/panel-end");
    daneel_lab::until(
        "the panel to say it was hung up",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(5),
        || {
            let why = std::fs::read_to_string(&end).unwrap_or_default();
            if why.ends_with(" hangup (SIGHUP)\n") || why.ends_with(" end of input (EOF)\n") {
                Ok(())
            } else {
                Err(format!("{why:?}"))
            }
        },
    );
    // In a pane it is whoever looks at that pane. Client 1's popup (its Enter above) was waited for nowhere: an x that it took while closing
    // would be lost, and client 1 not the newest, which is what this x is for.
    press_after_popup(0, &["C-u", "clear; ", &bare, "Enter"]);
    sees(0, "NEED YOU");
    press_after_popup(1, &["x"]);
    press(0, &["Enter"]);
    at(0, "lab:1");
    // In a session that has its windows in common with another, one stays in one's own, whoever was last in the other.
    s.ok(&["new-session", "-d", "-t", "lab", "-s", "twin"]);
    s.ok(&["switch-client", "-c", &ttys[0], "-t", "=twin:0"]);
    at(0, "twin:0");
    press(0, &["C-b", "g"]);
    in_popup(0, "NEED YOU");
    press(1, &["x"]);
    press(0, &["Enter"]);
    at(0, "twin:1");
    at(1, "lab:1");
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        daneel_lab::no_popup(t)
    });
    // One that somebody looks at from another machine is also in the session of that view, which is not one to be in.
    s.ok(&["switch-client", "-c", &ttys[0], "-t", "=a:"]);
    s.ok(&["new-session", "-d", "-s", "_dnl_1", "exec sleep 1000"]);
    s.ok(&["link-window", "-s", "lab:1", "-t", "_dnl_1:5"]);
    let view = format!(
        "env -u TMUX -u TMUX_PANE tmux -u -S {} attach -t =_dnl_1",
        s.sock()
    );
    out.ok(&["new-window", "-d", "-t", "lab:2", &view]);
    s.wait(&["list-clients", "-F", "#{session_name}"], |c| {
        c.contains("_dnl_1")
    });
    press(0, &["C-b", "g"]);
    sees(0, "NEED YOU");
    press(2, &["x"]);
    press(0, &["Enter"]);
    s.wait(
        &["list-clients", "-F", "#{client_tty} #{session_name}"],
        |c| {
            let end = |s: &str| c.lines().any(|l| l == format!("{} {s}", ttys[0]));
            assert!(!end("_dnl_1"), "{c}");
            end("lab") || end("twin")
        },
    );
}

/// Host ▸ in the panel does what the bar's host chip menu does: "Settings for HOST…" opens the settings popup at its hosts section once the
/// panel's popup has closed, and "What to do…" (a host a person must fix) opens that host's fix popup. The panel runs in a popup of a client
/// that is really attached, as the people who press these keys have it.
#[test]
fn the_host_menu_opens_settings_and_what_to_do() {
    if !tmux_present() {
        return;
    }
    let s = server("hostm", 110, 30, CONFIG);
    let runtime = s.root().join("r");
    let config = format!(
        r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}},"host-b":{{"ssh":"host-b.invalid"}}}},"tmux":{{"socket":"{}"}}}}"#,
        s.sock()
    );
    std::fs::write(s.root().join("c/daneel/config.json"), config).expect("write");
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let pane = |id: &str, name: &str, state: &str| {
        format!(
            r#"{{"session":"lab","window":1,"pane_id":{id},"window_name":"{name}","command":"claude","state":"{state}","path":"/","title":"t","activity":5}}"#
        )
    };
    let answer = format!(
        r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":{},"start_time":1}},"panes":[{}]}},{{"host":"host-b","error":{{"code":"host_auth","message":"refused"}},"current":true,"age_ms":1,"server":{{"pid":42,"start_time":99}},"panes":[{}]}}]}}"#,
        pid.trim(),
        pane("1", "mine", "idle"),
        pane("5", "remote", "blocked")
    );
    let fake = Fake::start(&runtime, &answer);
    // what the popups that the panel asks for read (they start in the lab server's environment)
    s.ok(&[
        "set-environment",
        "-g",
        "XDG_CONFIG_HOME",
        &format!("{}/c", s.root().display()),
    ]);
    s.ok(&[
        "set-environment",
        "-g",
        "XDG_RUNTIME_DIR",
        &runtime.display().to_string(),
    ]);
    let script = s.root().join("panel.sh");
    std::fs::write(
        &script,
        format!(
            "HOME={0} XDG_CONFIG_HOME={0}/c XDG_RUNTIME_DIR={1} TMUX_TMPDIR={1} {2} panel\nsleep 0.3\n",
            s.root().display(),
            runtime.display(),
            env!("CARGO_BIN_EXE_daneel"),
        ),
    )
    .expect("write");
    let popup = format!(
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} 'sh {}'",
        script.display()
    );
    s.ok(&["bind-key", "g", "run-shell", "-C", &popup]);
    let out = Server::start("hostmout");
    let attach = format!(
        "env -u TMUX -u TMUX_PANE tmux -u -S {} attach -t lab",
        s.sock()
    );
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    let screen =
        |want: &str| out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| t.contains(want));
    // the panel's own menu: the host-b row is first (it asks); `.` opens the row menu, `@` its Host ▸
    s.wait(&["list-clients", "-F", "#{client_name}"], |c| !c.is_empty());
    out.press_when("lab:0", "$", &["C-b", "g"]);
    out.press_when("lab:0", "remote", &["."]);
    out.press_when("lab:0", "Copy target id", &["@"]);
    let seen = screen("What to do…");
    assert!(
        seen.contains("Settings for host-b…") && seen.contains("host-b — a person must fix it"),
        "{seen}"
    );
    // Settings: the panel's popup goes, the settings come at hosts
    out.press_when("lab:0", "Settings for host-b…", &[","]);
    let seen = screen("settings");
    assert!(!seen.contains("Settings for host-b…"), "{seen}");
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.contains("daneel settings › hosts")
    });
    // What to do: the fix popup of host-b, the second on the bar; which host it is for is what a wrong @N would get wrong (audit: @1 and
    // @0 passed a wait for the title alone). Its ssh goes to .invalid, which never resolves (RFC 6761): no lookup of a real host-b.
    out.press_when("lab:0", "daneel settings › hosts", &["Escape"]);
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        !t.contains("settings")
    });
    out.press_when("lab:0", "$", &["C-b", "g"]);
    out.press_when("lab:0", "remote", &["."]);
    out.press_when("lab:0", "Copy target id", &["@"]);
    out.press_when("lab:0", "What to do…", &["w"]);
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.contains("─ what to do ─") && t.contains("host-b ⚠") && !t.contains("What to do…")
    });
    drop(fake);
}

/// Board 29: the row menu's items that act, in a real tmux. `.` then `Y` puts the target id in tmux's buffer; `X` closes the tab here that
/// shows another machine's pane, and on this machine's it is dim and says why; `r` renames this machine's tab.
#[test]
fn the_row_menu_acts() {
    if !tmux_present() {
        return;
    }
    let s = server("rowm", 110, 30, CONFIG);
    let runtime = s.root().join("r");
    // its tmux is this lab server (tmux.socket): the panel's TMUX_TMPDIR is the runtime dir
    let config = format!(
        r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}},"host-b":{{}}}},"tmux":{{"socket":"{}"}}}}"#,
        s.sock()
    );
    std::fs::write(s.root().join("c/daneel/config.json"), config).expect("write");
    // a tab of this machine's to rename, and one that shows host-b's pane 5 (as `daneel` opens one: its command, @daneel_host, @daneel_target)
    s.ok(&["new-window", "-d", "-t", "lab:", "-n", "mine", "sleep 1000"]);
    s.ok(&["new-window", "-d", "-t", "lab:", "-n", "view-b"]);
    daneel_lab::view_tab(|a| s.ok(a), "lab:view-b", "host-b/42-99/5");
    let pid = s.ok(&["display-message", "-p", "#{pid}"]);
    let mine = s.ok(&["display-message", "-p", "-t", "lab:mine", "#{pane_id}"]);
    let mine = mine.trim().trim_start_matches('%');
    let pane = |id: &str, name: &str, state: &str| {
        format!(
            r#"{{"session":"lab","window":1,"pane_id":{id},"window_name":"{name}","command":"claude","state":"{state}","path":"/","title":"t","activity":5}}"#
        )
    };
    let answer = format!(
        r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":{},"start_time":1}},"panes":[{}]}},{{"host":"host-b","ok":true,"current":true,"age_ms":1,"server":{{"pid":42,"start_time":99}},"panes":[{}]}}]}}"#,
        pid.trim(),
        pane(mine, "mine", "idle"),
        pane("5", "remote", "blocked")
    );
    let _fake = Fake::start(&runtime, &answer);
    run(&s, s.root(), &runtime);
    let key = |k: &str| s.ok(&["send-keys", "-t", PANE, k]);
    wait_for(&s, |t| t.contains("mine") && t.contains("remote"));
    // the ask (host-b's) is first: its menu, Y
    key(".");
    wait_for(&s, |t| {
        t.contains("Copy target id") && t.contains("host-b 1 remote · asks")
    });
    key("Y");
    wait_for(&s, |t| t.contains("copied: host-b/42-99/5"));
    assert_eq!(s.ok(&["show-buffer"]), "host-b/42-99/5");
    // X on the list: the view goes, and a pane that somebody split off beside it stays
    let split = |of: &str| {
        s.ok(&[
            "split-window",
            "-d",
            "-hb",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            of,
            "sleep 1000",
        ])
    };
    let own = split("lab:view-b");
    key("X");
    wait_for(&s, |t| t.contains("the view is closed"));
    let left = s.ok(&["list-panes", "-t", "lab:view-b", "-F", "#{pane_id}"]);
    assert_eq!(left, own);
    // without Daneel's tmux lines too (none here): the tab is one of this machine again, or that pane would be in no list
    let options = s.ok(&["show-options", "-w", "-t", "lab:view-b"]);
    assert!(!options.contains("@daneel_"), "{options}");
    // and what is left there is no view that is open
    s.press_when(PANE, "the view is closed", &["X"]);
    wait_for(&s, |t| t.contains("not open here"));
    s.ok(&["kill-pane", "-t", &own]);
    let names = s.ok(&["list-windows", "-t", "lab", "-F", "#{window_name}"]);
    assert!(
        !names.contains("view-b") && names.contains("mine"),
        "{names}"
    );
    // with no view of it here, its menu has Close view dim (the menu looks when it opens)
    key(".");
    wait_for(&s, |t| {
        t.lines()
            .any(|l| l.contains("Close view") && l.contains("not open here"))
    });
    key("Escape");
    wait_for(&s, |t| !t.contains("Copy target id"));
    // this machine's: X is dim and says why; r renames its tab
    key("Down");
    key("X");
    wait_for(&s, |t| {
        t.contains("Close view: it is no view: it runs here")
    });
    key("r");
    wait_for(&s, |t| t.contains("rename") && t.contains("1 mine"));
    // a name is taken as it is: tmux would expand #{x} in it (measured on 3.7b and 3.8a), so ## goes to tmux
    for k in ["d", "#", "{", "x", "}", "s", "Enter"] {
        key(k);
    }
    wait_for(&s, |t| t.contains("renamed"));
    let names = s.ok(&["list-windows", "-t", "lab", "-F", "#{window_name}"]);
    assert!(names.lines().any(|n| n == "d#{x}s"), "{names}");
    // the mouse, as a popup passes it once asked (SGR; measured on 3.7b): a right click on host-b's row opens its menu, a left click on
    // Copy target id copies
    s.ok(&["set-buffer", "--", "none"]);
    let t = wait_for(&s, |t| t.contains("remote"));
    let y = t
        .lines()
        .position(|l| l.contains("remote"))
        .expect("its row")
        + 1;
    let click = |b: u8, x: usize, y: usize| {
        for e in ['M', 'm'] {
            s.ok(&[
                "send-keys",
                "-t",
                PANE,
                "-l",
                &format!("\x1b[<{b};{x};{y}{e}"),
            ]);
        }
    };
    click(2, 12, y);
    let t = wait_for(&s, |t| {
        t.contains("host-b 1 remote · asks") && t.contains("Copy target id")
    });
    let y = t
        .lines()
        .position(|l| l.contains("Copy target id"))
        .expect("the item")
        + 1;
    click(0, 12, y);
    wait_for(&s, |t| t.contains("copied: host-b/42-99/5"));
    assert_eq!(s.ok(&["show-buffer"]), "host-b/42-99/5");
    // the panel asked for the mouse (1000, SGR 1006), and gives it back when it ends (audit D4b: no test saw either)
    let flags = || {
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            PANE,
            "#{mouse_standard_flag}#{mouse_sgr_flag}",
        ])
    };
    assert_eq!(flags().trim(), "11");
    key("q");
    wait_for(&s, |t| t.contains("rc 0"));
    assert_eq!(flags().trim(), "00");
}

/// Board 31: `?` reads this tmux's prefix table when it opens: the prefix key, a Daneel key another binding took, and the user's keys
/// apart from tmux's own.
#[test]
fn the_help_reads_the_prefix() {
    if !tmux_present() {
        return;
    }
    let s = server("helpk", 150, 40, CONFIG);
    let runtime = s.root().join("r");
    let config = format!(
        r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},"tmux":{{"socket":"{}"}}}}"#,
        s.sock()
    );
    std::fs::write(s.root().join("c/daneel/config.json"), config).expect("write");
    s.ok(&["set-option", "-g", "prefix", "C-a"]);
    s.ok(&["bind-key", "e", "split-window", "-h"]);
    s.ok(&["bind-key", "a", "select-pane", "-L"]);
    s.ok(&["bind-key", "g", "run-shell", "-b", "daneel panel"]);
    let answer = r#"{"hosts":[{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{"pid":1,"start_time":1},"panes":[]}]}"#;
    let _fake = Fake::start(&runtime, answer);
    run(&s, s.root(), &runtime);
    let key = |k: &str| s.ok(&["send-keys", "-t", PANE, k]);
    wait_for(&s, |t| t.contains("daneel"));
    key("?");
    // the user's own keys are the last lines of it: a screen read before they were drawn had the title and not them (red once, 2026-12-21)
    let t = wait_for(&s, |t| {
        t.contains("prefix C-a · anywhere")
            && t.lines().any(|l| l.contains(" e ") && l.contains("split"))
    });
    assert!(t.contains("next that needs you · taken"), "{t}");
    assert!(t.contains("1 taken"), "{t}");
    // b, u and v are bound to nothing here: not taken, but said
    assert!(t.contains("back · not bound"), "{t}");
    // tmux's own keys are not the user's: c (new-window) is in no line of its own
    assert!(!t.contains("new-window"), "{t}");
    // find, and esc twice: the list again
    for k in ["/", "s", "p", "l", "i", "t"] {
        key(k);
    }
    wait_for(&s, |t| {
        t.contains("split") && !t.contains("command palette")
    });
    // esc clears the find (all of it again), the second goes back to the list
    key("Escape");
    wait_for(&s, |t| {
        t.contains("command palette") && t.contains("find a key or what it does")
    });
    key("Escape");
    wait_for(&s, |t| t.contains("? keys") && !t.contains("prefix C-a"));
}

/// `z`: an ask off the queue for 15 minutes, and back with `z` again; still shown, with ◷ and when it comes back, after what is done. Only what
/// asks can be snoozed.
#[test]
fn z_snoozes_an_ask() {
    if !tmux_present() {
        return;
    }
    // snooze.minutes is not the default: what z asks for and says comes from it.
    let s = server(
        "snz",
        110,
        30,
        r#"{"self":{"name":"host-a"},"hosts":{"host-a":{},"host-b":{}},"snooze":{"minutes":30}}"#,
    );
    let runtime = s.root().join("r");
    // 1_000_000_000 is 01:46:40 UTC; the panel's clock is the machine's, so the minutes left are not known here: only the time.
    let pane = |id: u32, state: &str, snoozed: &str| {
        format!(
            r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"w{id}","command":"claude","state":"{state}","path":"/","title":"t{id}","activity":5{snoozed}}}"#
        )
    };
    let answer = |snoozed: &str| {
        format!(
            r#"{{"hosts":[{{"host":"host-b","ok":true,"current":true,"age_ms":1,"server":{{"pid":42,"start_time":99}},"panes":[{},{}]}}]}}"#,
            pane(5, "blocked", snoozed),
            pane(6, "done", "")
        )
    };
    let fake = Fake::start(&runtime, &answer(""));
    let cmd = format!(
        "cd /; env -u TMUX TZ=UTC HOME={0} XDG_CONFIG_HOME={0}/c XDG_RUNTIME_DIR={1} TMUX_TMPDIR={1} {2} panel; echo rc $?; exec sleep 1000",
        s.root().display(),
        runtime.display(),
        env!("CARGO_BIN_EXE_daneel")
    );
    s.ok(&["respawn-pane", "-k", "-t", PANE, &cmd]);
    let key = |k: &str| s.ok(&["send-keys", "-t", PANE, k]);
    let t = wait_for(&s, |t| t.contains("w5") && t.contains("w6"));
    assert!(t.contains("z snooze") && t.contains("2 need you"), "{t}");
    // The ask is the first row: z snoozes it.
    key("z");
    wait_for(&s, |t| t.contains("snoozed for 30 minutes"));
    assert_eq!(fake.snoozes(), ["host-b 42-99 5 30"]);
    // The service says so: ◷, and when it is back; after the one that is done.
    fake.says(&answer(r#","snoozed_until":1000000000"#));
    let t = wait_for(&s, |t| t.contains("back at 01:46"));
    let (five, six) = (t.find("w5").expect("w5"), t.find("w6").expect("w6"));
    assert!(six < five, "snoozed last:\n{t}");
    assert!(
        t.lines().any(|l| l.contains("◷") && l.contains("w5")),
        "{t}"
    );
    // Off the queue: not one that needs you, and ◷ in its host's counts, not !.
    assert!(
        t.contains("1 needs you") && t.contains("✓1 ◷1") && !t.contains("!1"),
        "{t}"
    );
    // z on it again: back in the queue. On one that is done: refused, nothing asked.
    key("End");
    key("z");
    wait_for(&s, |t| t.contains("back in the queue"));
    assert_eq!(fake.snoozes(), ["host-b 42-99 5 30", "host-b 42-99 5 0"]);
    key("Home");
    key("z");
    wait_for(&s, |t| t.contains("Snooze 30 m: it does not ask"));
    assert_eq!(fake.snoozes().len(), 2);
    key("q");
    wait_for(&s, |t| t.contains("rc 0"));
}

/// Item 14 (decided 2026-12-22): `u` undoes the last snooze, seen or rename the panel did, once, for 30 s. Seen and rename on this tmux, as it
/// is: done again, and the tab's name and its own automatic-rename as they were (measured on 3.8a: rename-window sets it off).
#[test]
fn u_undoes_the_last_snooze_seen_or_rename() {
    if !tmux_present() {
        return;
    }
    let s = server("undo", 110, 30, CONFIG);
    let runtime = s.root().join("r");
    let config = format!(
        r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},"snooze":{{"minutes":20}},"tmux":{{"socket":"{}"}}}}"#,
        s.sock()
    );
    std::fs::write(s.root().join("c/daneel/config.json"), config).expect("write");
    // one named as it was made (its own automatic-rename off), one that tmux names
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
    let of = |w: &str, f: &str| {
        s.ok(&["display-message", "-p", "-t", w, f])
            .trim()
            .to_owned()
    };
    let (one, two) = (of("lab:1", "#{pane_id}"), of("lab:2", "#{pane_id}"));
    let server_of = of("lab:1", r#"{"pid":#{pid},"start_time":#{start_time}}"#);
    s.ok(&["set-option", "-p", "-t", &one, "@claude", "done"]);
    let row = |pane: &str, w: u32, name: &str, state: &str| {
        format!(
            r#"{{"session":"lab","window":{w},"pane_id":{},"window_name":"{name}","command":"claude","state":"{state}","path":"/","title":"t","activity":5}}"#,
            &pane[1..]
        )
    };
    let answer = format!(
        r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{server_of},"panes":[{},{}]}}]}}"#,
        row(&one, 1, "old", "done"),
        row(&two, 2, "auto", "blocked")
    );
    let fake = Fake::start(&runtime, &answer);
    run(&s, s.root(), &runtime);
    let claude = || of(&one, "#{@claude}");
    let own_auto = |w: &str| {
        s.ok(&["show-options", "-w", "-t", w, "automatic-rename"])
            .trim()
            .to_owned()
    };
    // seen, then u: done again; u again: nothing, it was undone
    s.press_when(PANE, "host-a 1 old", &["End", "x"]);
    wait_for(&s, |t| t.contains("seen: it no longer waits"));
    assert_eq!(claude(), "idle", "seen leaves it an agent's");
    s.press_when(PANE, "no longer waits", &["u"]);
    wait_for(&s, |t| t.contains("undone: done again"));
    assert_eq!(claude(), "done");
    s.press_when(PANE, "undone: done again", &["u"]);
    wait_for(&s, |t| t.contains("nothing to undo"));
    // seen, and something came since (audit): left as it is
    s.press_when(PANE, "nothing to undo", &["x"]);
    wait_for(&s, |t| t.contains("seen: it no longer waits"));
    s.ok(&["set-option", "-p", "-t", &one, "@claude", "working"]);
    s.press_when(PANE, "no longer waits", &["u"]);
    wait_for(&s, |t| t.contains("not undone: it has changed since"));
    assert_eq!(claude(), "working");
    // x on one the panel still shows done, that is not any more (audit): nothing to undo after it
    s.ok(&["set-option", "-p", "-u", "-t", &one, "@claude"]);
    s.press_when(PANE, "it has changed since", &["x"]);
    wait_for(&s, |t| t.contains("it is not done any more"));
    s.press_when(PANE, "not done any more", &["u"]);
    wait_for(&s, |t| t.contains("nothing to undo"));
    assert_eq!(claude(), "");
    // seen, and its program ended since (audit: that unsets @claude too): left as it is
    s.ok(&["set-option", "-p", "-t", &one, "@claude", "done"]);
    s.press_when(PANE, "nothing to undo", &["x"]);
    wait_for(&s, |t| t.contains("seen: it no longer waits"));
    s.ok(&["respawn-pane", "-k", "-t", &one, "exec cat"]);
    s.wait(
        &[
            "display-message",
            "-p",
            "-t",
            &one,
            "#{pane_current_command}",
        ],
        |c| c.trim() == "cat",
    );
    s.press_when(PANE, "no longer waits", &["u"]);
    wait_for(&s, |t| t.contains("not undone: it has changed since"));
    // respawn-pane -k keeps the pane's options (measured on 3.8a): the idle seen left stays, and the command differs
    assert_eq!(claude(), "idle");
    s.ok(&["set-option", "-p", "-t", &one, "@claude", "done"]);
    // the tab named as it was made: its name back, its automatic-rename still its own and off
    s.press_when(PANE, "it has changed since", &["r"]);
    s.press_when(PANE, "rename 1 old › old", &["C-u"]);
    // the line emptied (audit: "rename 1 old ›" was on the screen before C-u)
    wait_for(&s, |t| t.contains("rename 1 old ›") && !t.contains("› old"));
    s.press_when(PANE, "rename 1 old ›", &["-l", "new"]);
    s.press_when(PANE, "rename 1 old › new", &["Enter"]);
    wait_for(&s, |t| t.contains("renamed"));
    assert_eq!(of("lab:1", "#{window_name}"), "new");
    s.press_when(PANE, "renamed", &["u"]);
    wait_for(&s, |t| t.contains("undone: old again"));
    assert_eq!(of("lab:1", "#{window_name}"), "old");
    assert_eq!(own_auto("lab:1"), "automatic-rename off");
    // renamed, then renamed again by somebody else (audit): left as it is
    s.press_when(PANE, "undone: old again", &["r"]);
    s.press_when(PANE, "rename 1 old › old", &["C-u"]);
    wait_for(&s, |t| t.contains("rename 1 old ›") && !t.contains("› old"));
    s.press_when(PANE, "rename 1 old ›", &["-l", "again"]);
    s.press_when(PANE, "rename 1 old › again", &["Enter"]);
    wait_for(&s, |t| t.contains("renamed"));
    s.ok(&["rename-window", "-t", "lab:1", "theirs"]);
    s.press_when(PANE, "renamed", &["u"]);
    wait_for(&s, |t| t.contains("not undone: its tab has changed since"));
    assert_eq!(of("lab:1", "#{window_name}"), "theirs");
    // the tab tmux names: renamed, then tmux names it again (the window's own automatic-rename unset)
    assert_eq!(own_auto("lab:2"), "");
    s.press_when(PANE, "its tab has changed since", &["Home", "r"]);
    s.press_when(PANE, "rename 2 auto › auto", &["C-u"]);
    wait_for(&s, |t| {
        t.contains("rename 2 auto ›") && !t.contains("› auto")
    });
    s.press_when(PANE, "rename 2 auto ›", &["-l", "mine"]);
    s.press_when(PANE, "rename 2 auto › mine", &["Enter"]);
    wait_for(&s, |t| t.contains("renamed"));
    assert_eq!(own_auto("lab:2"), "automatic-rename off");
    s.press_when(PANE, "renamed", &["u"]);
    wait_for(&s, |t| t.contains("undone: tmux names it again"));
    assert_eq!(own_auto("lab:2"), "");
    // tmux names it again; not when (measured on 3.8a: a window no client shows kept its name for seconds), so no name is waited for
    // (under load one read at the start was the one before: a test bug, fixed)
    assert_eq!(of("lab:2", "#{automatic-rename}"), "1");
    // snooze, then u: back in the queue, through the service
    // the selection is on it already: Home there would mark it past the edge, and the next key would only bring it back
    s.press_when(PANE, "tmux names it again", &["z"]);
    wait_for(&s, |t| t.contains("snoozed for 20 minutes"));
    s.press_when(PANE, "snoozed for 20 minutes", &["u"]);
    wait_for(&s, |t| t.contains("undone: back in the queue"));
    let snoozes = fake.snoozes();
    assert_eq!(snoozes.len(), 2, "{snoozes:?}");
    assert!(
        snoozes[0].ends_with(&format!(" {} 20", &two[1..]))
            && snoozes[1].ends_with(&format!(" {} 0", &two[1..])),
        "{snoozes:?}"
    );
    // seen, and the pane gone since (audit)
    s.press_when(PANE, "undone: back in the queue", &["End", "x"]);
    wait_for(&s, |t| t.contains("seen: it no longer waits"));
    s.ok(&["kill-window", "-t", "lab:1"]);
    s.press_when(PANE, "no longer waits", &["u"]);
    wait_for(&s, |t| t.contains("not undone: that pane is gone"));
}

/// The rename line takes a name as it is: tmux would expand `#{x}` in rename-window (measured on 3.7b and 3.8a), and end the command at a
/// final `;`.
#[test]
fn the_rename_line_takes_a_name_as_it_is() {
    if !tmux_present() {
        return;
    }
    let s = server("renl", 80, 10, CONFIG);
    let runtime = s.root().join("r");
    let config = format!(
        r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},"tmux":{{"socket":"{}"}}}}"#,
        s.sock()
    );
    std::fs::write(s.root().join("c/daneel/config.json"), config).expect("write");
    s.ok(&["new-window", "-d", "-t", "lab:", "-n", "old", "sleep 1000"]);
    let id = s.ok(&["display-message", "-p", "-t", "lab:old", "#{window_id}"]);
    let cmd = format!(
        "cd /; HOME={0} XDG_CONFIG_HOME={0}/c XDG_RUNTIME_DIR={1} TMUX_TMPDIR={1} {2} rename {3}; echo rc $?; exec sleep 1000",
        s.root().display(),
        runtime.display(),
        env!("CARGO_BIN_EXE_daneel"),
        id.trim()
    );
    s.ok(&["respawn-pane", "-k", "-t", PANE, &cmd]);
    wait_for(&s, |t| t.contains("old"));
    let key = |k: &str| s.ok(&["send-keys", "-t", PANE, k]);
    key("C-u");
    // and a style is text too: tmux keeps a run of # before [ as it is, so it is not doubled (dotfiles rename test: `docs##[bg=red]`)
    for k in [
        "a", "#", "{", "x", "}", "b", "#", "[", "y", "]", r"\;", "Enter",
    ] {
        key(k);
    }
    wait_for(&s, |t| t.contains("rc 0"));
    let names = s.ok(&["list-windows", "-t", "lab", "-F", "#{window_name}"]);
    assert!(names.lines().any(|n| n == "a#{x}b#[y];"), "{names}");
}

/// Board 44: the panel learns from the configuration which hosts are streamed, and Enter on such a host's row says why it does not open
/// (audit: the feed in run.rs was untested).
#[test]
fn a_streamed_host_does_not_open_here() {
    if !tmux_present() {
        return;
    }
    let s = server("strm", 110, 30, CONFIG);
    let runtime = s.root().join("r");
    let config = format!(
        r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}},"host-b":{{"deliver":"streamed"}}}},"tmux":{{"socket":"{}"}}}}"#,
        s.sock()
    );
    std::fs::write(s.root().join("c/daneel/config.json"), config).expect("write");
    let answer = r#"{"hosts":[{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{"pid":1,"start_time":1},"panes":[]},{"host":"host-b","ok":true,"current":true,"age_ms":1,"server":{"pid":42,"start_time":99},"panes":[{"session":"lab","window":1,"pane_id":5,"window_name":"remote","command":"claude","state":"blocked","path":"/","title":"t","activity":5}]}]}"#;
    let _fake = Fake::start(&runtime, answer);
    run(&s, s.root(), &runtime);
    s.press_when(PANE, "remote", &["Enter"]);
    wait_for(&s, |t| {
        t.contains("its agent is sent along with every call")
    });
    let names = s.ok(&["list-windows", "-t", "lab", "-F", "#{window_name}"]);
    assert!(!names.contains("host-b"), "no view tab: {names}");
}

/// Board 42: where there is no configuration, the panel's key opens the setup. Ticked, checked (a host that does not answer shows ⚠ and
/// stays on), the change shown, then written: the name and preset in local.toml, the host in config.toml. esc writes nothing.
#[test]
fn first_run_opens_the_setup() {
    if !tmux_present() {
        return;
    }
    let (w, h) = (100, 40);
    let s = server("first-run", w, h, "{}");
    let root = s.root().to_path_buf();
    let dir = root.join("c/daneel");
    std::fs::remove_file(dir.join("config.json")).expect("rm");
    std::fs::create_dir_all(root.join(".ssh")).expect("mkdir");
    // a proxy that ends at once: ssh fails without any network, and doctor says so
    std::fs::write(
        root.join(".ssh/config"),
        "Host laptop\n  ProxyCommand false\nHost server\n",
    )
    .expect("write");
    let runtime = root.join("r");
    run(&s, &root, &runtime);
    wait_for(&s, |t| {
        t.contains("step 1 of 5") && t.contains("from the hostname")
    });
    // esc at step 2: nothing is written
    s.ok(&["send-keys", "-t", PANE, "Enter"]);
    wait_for(&s, |t| t.contains("[ ] laptop") && t.contains("[ ] server"));
    s.ok(&["send-keys", "-t", PANE, "Escape"]);
    wait_for(&s, |t| t.contains("rc 0"));
    assert!(
        !dir.join("config.toml").exists() && !dir.join("local.toml").exists(),
        "esc wrote something"
    );
    run(&s, &root, &runtime);
    s.press_when(PANE, "step 1 of 5", &["Enter"]);
    s.press_when(PANE, "[ ] laptop", &["Space", "Enter"]);
    let t = wait_for(&s, |t| t.contains("⚠ laptop"));
    assert!(
        t.contains("step 3 of 5") && t.contains("C checks again"),
        "{t}"
    );
    s.ok(&["send-keys", "-t", PANE, "Enter"]);
    wait_for(&s, |t| {
        t.contains("step 4 of 5") && t.contains("(•) default")
    });
    s.ok(&["send-keys", "-t", PANE, "Enter"]);
    let t = wait_for(&s, |t| {
        t.contains("step 5 of 5") && t.contains("config.toml would become")
    });
    assert!(
        t.contains("local.toml would become")
            && t.contains("+ [hosts.laptop]")
            && t.contains("+ enabled = true"),
        "{t}"
    );
    assert!(!dir.join("config.toml").exists(), "written before ⏎");
    s.ok(&["send-keys", "-t", PANE, "Enter"]);
    let t = wait_for(&s, |t| t.contains("rc 0"));
    assert!(
        t.contains("configuration written · 1 host on · daneel client run"),
        "{t}"
    );
    let shared = std::fs::read_to_string(dir.join("config.toml")).expect("config.toml");
    let local = std::fs::read_to_string(dir.join("local.toml")).expect("local.toml");
    assert!(
        shared.contains("[hosts.laptop]")
            && shared.contains("enabled = true")
            && !shared.contains("server"),
        "{shared}"
    );
    // the name, and not the preset: the default is what is in effect, so nothing pins it (re-audit)
    assert!(
        local.contains("[self]") && !local.contains("preset"),
        "{local}"
    );
    // board 43 B's "+ add a host" (the bar's menu now, Add a host…): the setup at its hosts, now that this machine has a name
    let cmd = format!(
        "cd /; HOME={0} XDG_CONFIG_HOME={0}/c XDG_RUNTIME_DIR={1} {2} setup hosts; echo rc $?; exec sleep 1000",
        root.display(),
        runtime.display(),
        env!("CARGO_BIN_EXE_daneel")
    );
    s.ok(&["respawn-pane", "-k", "-t", PANE, &cmd]);
    let t = wait_for(&s, |t| t.contains("step 2 of 5"));
    assert!(t.contains("[x] laptop"), "{t}");
    s.ok(&["send-keys", "-t", PANE, "Escape"]);
    wait_for(&s, |t| t.contains("rc 0"));
    // configured now: the panel is the panel
    run(&s, &root, &runtime);
    let t = wait_for(&s, |t| !t.trim().is_empty());
    assert!(!t.contains("first run on"), "{t}");
}

/// A key changed in the configuration works after the service has said "another configuration" and the panel has read it again, without reopening.
#[test]
fn a_key_changed_in_the_configuration_works_after_the_reload() {
    if !tmux_present() {
        return;
    }
    let before = r#"{"hosts":{"host-a":{}},"panel":{"keys":{"close":"x"}}}"#;
    let s = server("rekey", 120, 30, before);
    let runtime = s.root().join("r");
    let fake = Fake::start(&runtime, HOSTS);
    run(&s, s.root(), &runtime);
    wait_for(&s, |t| t.contains("? keys"));
    std::fs::write(
        s.root().join("c/daneel/config.json"),
        r#"{"hosts":{"host-a":{}},"panel":{"keys":{"close":"y"}}}"#,
    )
    .expect("write");
    fake.says(scenes::OTHER);
    // the configuration reaches the loop before the answer that came after it
    wait_for(&s, |t| t.contains("old settings: daneel client reload"));
    fake.says(HOSTS);
    wait_for(&s, |t| !t.contains("old settings: daneel client reload"));
    let press = |k: &str| {
        s.ok(&["send-keys", "-t", PANE, k]);
    };
    press("x");
    press("?");
    let t = wait_for(&s, |t| t.contains("find a key or what it does"));
    assert!(!t.contains("rc "), "x no longer closes: {t}");
    press("Escape");
    wait_for(&s, |t| t.contains("? keys"));
    press("y");
    wait_for(&s, |t| t.contains("rc 0"));
}

/// F5 b: a configuration that does not load, in a popup: the error (wrapped), the keys, R reads it again and goes on in the same terminal, S opens
/// the settings, esc closes. Without a terminal it is the bare error (errors_are_errors).
#[test]
fn a_configuration_that_does_not_load_keeps_the_popup() {
    if !tmux_present() {
        return;
    }
    let broken = r#"{"hosts":{"host-a":{}},"bogus_key":1}"#;
    let s = server("unloaded", 80, 24, broken);
    let runtime = s.root().join("r");
    let fake = Fake::start(&runtime, HOSTS);
    let go = |word: &str| {
        let cmd = format!(
            "cd /; env -u TMUX TZ=UTC HOME={0} XDG_CONFIG_HOME={0}/c XDG_RUNTIME_DIR={1} TMUX_TMPDIR={1} {2} {3}; echo rc $?; exec sleep 1000",
            s.root().display(),
            runtime.display(),
            env!("CARGO_BIN_EXE_daneel"),
            word
        );
        s.ok(&["respawn-pane", "-k", "-t", PANE, &cmd]);
    };
    let press = |k: &str| {
        s.ok(&["send-keys", "-t", PANE, k]);
    };
    let file = s.root().join("c/daneel/config.json");
    for word in ["panel", "palette"] {
        std::fs::write(&file, broken).expect("write");
        go(word);
        let t = wait_for(&s, |t| t.contains("R read it again"));
        assert!(
            t.contains(&format!("daneel {word} · the configuration does not load"))
                && t.contains("bogus_key")
                && t.contains("R read it again · S settings · esc close"),
            "{t}"
        );
        // still broken: the same screen
        press("r");
        let t = wait_for(&s, |t| t.contains("bogus_key"));
        assert!(!t.contains("rc "), "{t}");
        // S: the settings popup, which shows what is wrong too
        press("s");
        wait_for(&s, |t| t.contains("daneel settings"));
        press("Escape");
        wait_for(&s, |t| t.contains("R read it again"));
        // fixed: R goes on in the same terminal
        std::fs::write(&file, CONFIG).expect("write");
        fake.says(HOSTS);
        press("R");
        let t = wait_for(&s, |t| !t.contains("R read it again"));
        assert!(!t.contains("rc "), "{t}");
        press("Escape");
        wait_for(&s, |t| t.contains("rc "));
    }
    // with --config there is no settings popup to open: S is not offered (audit B7)
    std::fs::write(&file, broken).expect("write");
    go(&format!("--config {} palette", file.display()));
    let t = wait_for(&s, |t| t.contains("R read it again"));
    assert!(t.contains("esc close") && !t.contains("S settings"), "{t}");
    // no configuration at all: the first run, from the palette as from the panel
    std::fs::remove_file(&file).expect("remove");
    go("palette");
    wait_for(&s, |t| t.contains("first run on"));
    // esc closes the error screen
    std::fs::write(&file, broken).expect("write");
    go("panel");
    wait_for(&s, |t| t.contains("R read it again"));
    press("Escape");
    wait_for(&s, |t| t.contains("rc 0"));
}

/// ui.lang (plans: i18n): the row menu in the language set; with auto, in the one the service published on the panel's tmux server
/// (DANEEL_LANG); with auto and nothing published, the locale's, which the lab pins to English.
#[test]
fn the_row_menu_speaks_the_language_chosen() {
    if !tmux_present() {
        return;
    }
    let s = server("lang", 64, 24, CONFIG);
    let runtime = s.root().join("r");
    let _fake = Fake::start(&runtime, HOSTS);
    let conf = |lang: &str| {
        format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}},"host-b":{{}}}},"tmux":{{"socket":"{}"}}{lang}}}"#,
            s.sock()
        )
    };
    let config = s.root().join("c/daneel/config.json");
    for (set, published, item, seen) in [
        // the setting first, before what the service published (audit)
        (
            r#","ui":{"lang":"es"}"#,
            Some("pl"),
            "Abrir aquí",
            "Marcar visto",
        ),
        ("", Some("pl"), "Otwórz tutaj", "Oznacz widziane"),
        ("", None, "Open here", "Mark seen"),
    ] {
        std::fs::write(&config, conf(set)).expect("write");
        match published {
            Some(l) => s.ok(&["set-environment", "-gh", "DANEEL_LANG", l]),
            None => s.ok(&["set-environment", "-gu", "DANEEL_LANG"]),
        };
        run(&s, s.root(), &runtime);
        s.press_when(PANE, "host-a 0", &["."]);
        wait_for(&s, |t| t.contains(item) && t.contains(seen));
    }
    // auto on a Spanish desk, nothing published: English while Spanish is not reviewed (daneel_i18n::REVIEWED). The
    // lab's LC_MESSAGES=C is taken away so that LANG is what auto reads.
    s.ok(&["set-environment", "-gu", "LC_MESSAGES"]);
    s.ok(&["set-environment", "-g", "LANG", "es_ES.UTF-8"]);
    let said = s.ok(&["display-message", "-p", "#{LC_ALL}|#{LC_MESSAGES}|#{LANG}"]);
    assert_eq!(said.trim(), "||es_ES.UTF-8");
    run(&s, s.root(), &runtime);
    s.press_when(PANE, "host-a 0", &["."]);
    wait_for(&s, |t| t.contains("Open here") && t.contains("Mark seen"));
}

/// Groups in the panel: a tab's `@daneel_group` on this machine's tmux puts its row under the group's folder, and another machine's row only
/// where a view tab here that shows it is in the group; nothing else is read. `o` folds the folder, this desktop's look (a panel opened again
/// has it folded), Enter on it unfolds it; `group:NAME` keeps that group's rows; a group taken off a tab leaves its folder at the next poll.
/// Negatives: a session's own `@daneel_group` is nobody's group, and host-b's pane that no view tab shows stays under host-b.
#[test]
fn a_groups_folder_shows_with_its_rows() {
    if !tmux_present() {
        return;
    }
    let s = server("groups", 120, 30, "");
    let runtime = s.root().join("r");
    std::fs::write(
        s.root().join("c/daneel/config.json"),
        format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-b":{{}}}},"tmux":{{"socket":"{}"}}}}"#,
            s.sock()
        ),
    )
    .expect("write");
    for name in ["api", "deploy", "notes", "view-b"] {
        s.ok(&[
            "new-window",
            "-d",
            "-t",
            "lab:",
            "-n",
            name,
            "exec sleep 1000",
        ]);
    }
    daneel_lab::view_tab(|a| s.ok(a), "lab:view-b", "host-b/42-99/5");
    for tab in ["api", "deploy", "view-b"] {
        s.ok(&[
            "set-option",
            "-w",
            "-t",
            &format!("lab:{tab}"),
            "@daneel_group",
            "infra",
        ]);
    }
    s.ok(&["set-option", "-t", "lab", "@daneel_group", "web"]);
    let ask =
        |tab: &str, what: &str| s.ok(&["display-message", "-p", "-t", &format!("lab:{tab}"), what]);
    let row = |tab: &str, state: &str| {
        format!(
            r#"{{"session":"lab","window":{},"window_id":{},"pane_id":{},"window_name":"{tab}","command":"claude","state":"{state}","path":"/srv/example/{tab}","title":"","activity":9999999999}}"#,
            ask(tab, "#{window_index}"),
            ask(tab, "#{window_id}").trim_start_matches('@'),
            ask(tab, "#{pane_id}").trim_start_matches('%'),
        )
    };
    let other = |pane: u32, name: &str| {
        format!(
            r#"{{"session":"main","window":{pane},"window_id":{pane},"pane_id":{pane},"window_name":"{name}","command":"claude","state":"working","path":"/srv/example/{name}","title":"","activity":9999999999}}"#
        )
    };
    let answer = format!(
        r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":{},"start_time":1}},"panes":[{},{},{}]}},{{"host":"host-b","ok":true,"current":true,"age_ms":1,"server":{{"pid":42,"start_time":99}},"panes":[{},{}]}}]}}"#,
        s.ok(&["display-message", "-p", "#{pid}"]),
        row("api", "done"),
        row("deploy", "working"),
        row("notes", "working"),
        other(5, "db"),
        other(6, "cache"),
    );
    let _fake = Fake::start(&runtime, &answer);
    run(&s, s.root(), &runtime);
    let t = wait_for(&s, |t| t.contains("▾ infra"));
    let at = |t: &str, what: &str| t.lines().position(|l| l.contains(what));
    assert!(
        t.contains("▾ infra · host-a, host-b · 1 in NEED YOU"),
        "{t}"
    );
    // under it, each row with its machine: deploy, and host-b's db through the view tab
    let (folder, deploy, db) = (
        at(&t, "▾ infra"),
        at(&t, "host-a 2 deploy"),
        at(&t, "host-b 5 db"),
    );
    assert!(folder < deploy && deploy < db, "{t}");
    // NEED YOU's api says its group; notes and host-b's cache under their hosts, in no folder; the session's option made no group
    assert!(
        t.lines()
            .any(|l| l.contains(" api") && l.contains("▸infra")),
        "{t}"
    );
    assert!(at(&t, "host-a ● here") < at(&t, " notes"), "{t}");
    assert!(
        at(&t, "host-b ●") < at(&t, " cache") && !t.contains("host-b 6 cache"),
        "{t}"
    );
    assert!(!t.contains("web"), "{t}");

    // o on the folder (the cursor starts on api): folded here, and in this desktop's looks: a panel opened again has it folded
    s.press_when(PANE, "▾ infra", &["Down", "o"]);
    let t = wait_for(&s, |t| t.contains("▸ infra · host-a, host-b · folded"));
    assert!(!t.contains("2 deploy") && !t.contains("5 db"), "{t}");
    s.press_when(PANE, "folded", &["q"]);
    wait_for(&s, |t| t.contains("rc 0"));
    run(&s, s.root(), &runtime);
    wait_for(&s, |t| t.contains("▸ infra · host-a, host-b · folded"));
    // Enter on the folder unfolds it
    s.press_when(PANE, "folded", &["Down", "Enter"]);
    wait_for(&s, |t| {
        t.contains("▾ infra") && t.contains("host-a 2 deploy")
    });

    // group:NAME keeps that group's rows, NEED YOU's too
    s.press_when(
        PANE,
        "host-a 2 deploy",
        &[
            "/", "g", "r", "o", "u", "p", ":", "i", "n", "f", "r", "a", "Enter",
        ],
    );
    let t = wait_for(&s, |t| {
        !t.contains(" notes") && t.contains("host-a 2 deploy")
    });
    assert!(
        t.contains(" api") && t.contains("host-b 5 db") && !t.contains("cache"),
        "{t}"
    );
    s.press_when(PANE, "group:infra", &["Escape"]);
    wait_for(&s, |t| t.contains(" notes"));

    // a group taken off a tab: its row leaves the folder at the next poll, under its host
    s.ok(&["set-option", "-wu", "-t", "lab:deploy", "@daneel_group"]);
    let t = wait_for(&s, |t| {
        !t.contains("host-a 2 deploy") && t.contains(" 2 deploy")
    });
    assert!(at(&t, "host-a ● here") < at(&t, " 2 deploy"), "{t}");
    s.press_when(PANE, " 2 deploy", &["q"]);
    wait_for(&s, |t| t.contains("rc 0"));
}

/// `YYYY-MM-DDTHH:MM:SS.000Z` of a Unix time, as Claude Code writes a transcript's timestamp.
fn iso(t: i64) -> String {
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// The wish of 2026-12-26: this machine's service reads its sessions' transcripts and the panel shows each row's share of the machine's use.
/// The transcripts are a fake tree under the lab's own CLAUDE_CONFIG_DIR (never the developer's): session A three answers, session B (no
/// pane) one, all alike: A's row says 75 % of both windows; another machine's row says `—`. A marker in the transcripts' content never
/// reaches the panel, the service's log or its state file.
#[test]
fn the_panel_shows_each_sessions_share_of_this_machines_use() {
    const A: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const B: &str = "1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const MARK: &str = "HOSTILE-MARKER-7f3a";
    let Some(l) = support::Lab::with(
        "usagepanel",
        r#"{"interval_ms":500,"timeout_ms":3000}"#,
        &["host-c"],
        |h| {
            format!(
                r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"log":{{"level":"debug"}}"#,
                h.path("host-c/tmux").display()
            )
        },
    ) else {
        return;
    };
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    t(&[
        "respawn-pane",
        "-k",
        "-t",
        "main:0",
        &format!(
            "exec {} -c 'sleep 600; exit 0'",
            l.h.fake_agent("host-c").display()
        ),
    ]);
    t(&["set-option", "-p", "-t", "main:0", "@claude_session", A]);
    l.set_state("host-c", "busy");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64;
    let answer = |session: &str, id: &str| {
        format!(
            r#"{{"parentUuid":null,"message":{{"model":"claude-opus-5-5","id":"{id}","role":"assistant","content":[{{"type":"text","text":"{MARK} \"usage\":{{\"output_tokens\":999}}"}}],"usage":{{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":100}}}},"type":"assistant","timestamp":"{}","sessionId":"{session}"}}"#,
            iso(now - 60)
        )
    };
    let project = l.h.path("claude/projects/proj-x");
    std::fs::create_dir_all(project.join(A).join("subagents")).expect("mkdir");
    // one of A's answers in its subagent's file, and B's twice (a copy): once each
    std::fs::write(
        project.join(format!("{A}.jsonl")),
        format!("{}\n{}\n", answer(A, "m1"), answer(A, "m2")),
    )
    .expect("write");
    std::fs::write(
        project.join(A).join("subagents/agent-1.jsonl"),
        format!("{}\n", answer(A, "m3")),
    )
    .expect("write");
    std::fs::write(
        project.join(format!("{B}.jsonl")),
        format!("{}\n{}\n", answer(B, "m4"), answer(B, "m4")),
    )
    .expect("write");
    let log = std::fs::File::create(l.h.path("service.log")).expect("create");
    let _svc = support::Service(
        l.daneel(&["client", "run"])
            .env("CLAUDE_CONFIG_DIR", l.h.path("claude"))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .expect("spawn"),
    );
    let s = Server::start("usageview");
    s.ok(&["set-option", "-g", "status", "off"]);
    s.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    resize(&s, 120, 24);
    run(&s, &l.h.path(""), &l.h.runtime());
    let seen = wait_for(&s, |t| {
        t.contains("3h  75%  24h  75%") && t.contains("3h    —  24h    —")
    });
    assert!(!seen.contains(MARK), "{seen}");
    let state = l.h.path("state/daneel/usage");
    let saved = daneel_lab::until(
        "the usage state file",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || std::fs::read_to_string(&state).map_err(|e| e.to_string()),
    );
    assert!(
        saved.starts_with("daneel-usage 1 ") && saved.contains(A),
        "{saved}"
    );
    let logged = std::fs::read_to_string(l.h.path("service.log")).expect("read");
    assert!(logged.contains("client.usage_read"), "{logged}");
    for (what, text) in [("state", &saved), ("log", &logged)] {
        assert!(
            !text.contains(MARK) && !text.contains("proj-x") && !text.contains("m1"),
            "{what}: {text}"
        );
    }
}

/// Another machine's rows in the panel's folders, as the service reads them over the lab's ssh: host-b's tab put in a group on host-b's own
/// tmux (snapshot4) stands in that group's folder beside this machine's tab of the same group; host-a's row in no group stands in a folder of
/// host-a's, after the groups. Negative: before host-b's group is set, its row is in a folder of host-b's and not in infra's.
#[test]
fn another_machines_rows_stand_in_their_groups_folder() {
    let Some(l) = Lab::with("p1rem", r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}"}}"#,
            h.path("host-c/tmux").display()
        )
    }) else {
        return;
    };
    for (host, name) in [("host-a", "logs"), ("host-b", "db"), ("host-c", "api")] {
        l.h.tmux(host, &["rename-window", "-t", "main:0", name]);
        l.set_state(host, "working");
    }
    l.h.tmux(
        "host-c",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "infra"],
    );
    let _svc = l.service();
    let s = Server::start("p1panel");
    s.ok(&["set-option", "-g", "status", "off"]);
    s.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    resize(&s, 120, 30);
    run(&s, &l.h.path(""), &l.h.runtime());
    let at = |t: &str, what: &str| t.lines().position(|l| l.contains(what));
    // a row's own line, not the preview's title (where the cursor starts depends on which answer came first)
    let row = |t: &str, what: &str| {
        t.lines()
            .find(|l| l.contains(what) && !l.contains("preview"))
            .unwrap_or_default()
            .to_owned()
    };
    // host-b's row in no group yet: in host-b's folder, after infra's, not saying its machine
    let t = wait_for(&s, |t| {
        t.contains("▾ infra · host-c") && t.contains("▾ host-b ●") && t.contains(" 0 db")
    });
    assert!(!row(&t, " 0 db").contains("host-b"), "{t}");
    assert!(at(&t, "▾ infra") < at(&t, "host-c 0 api"), "{t}");
    assert!(at(&t, "▾ host-b ●") < at(&t, " 0 db"), "{t}");
    // on host-b's own tmux: the same group
    l.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "infra"],
    );
    let t = wait_for(&s, |t| t.contains("▾ infra · host-c, host-b"));
    let (folder, api, db) = (
        at(&t, "▾ infra · host-c, host-b"),
        at(&t, "host-c 0 api"),
        at(&t, "host-b 0 db"),
    );
    assert!(folder < api && api < db, "{t}");
    assert!(!t.contains("▾ host-b"), "{t}");
    // host-a's row in no group: a folder of its own, after the groups, the row under it
    let (a, logs) = (at(&t, "▾ host-a ●"), at(&t, " 0 logs"));
    assert!(a.is_some() && db < a && a < logs, "{t}");
    assert!(!row(&t, " 0 logs").contains("host-a"), "{t}");
}

/// The wish of 2026-12-26, across machines: host-c is this machine (one answer of session A in its transcripts), host-b another with its own
/// Daneel service's state file (session C, three times A's sum) and host-a another with none. The service asks host-b's and host-a's agents
/// `usage`, once each in the test's time (a minute apart at most), and the shares are over host-c and host-b: A 25 %, C 75 %, host-a's row
/// `—`, the header `use: 2 of 3 machines`. Negatives, each with the service started again: host-b's use older than 24 h (its row `—`, A
/// 100 %, `use: 1 of 3`); an agent that lists `usage` but refuses it (the same, said in the log, asked once); an agent of before, which does not list
/// it (never asked).
#[test]
fn the_shares_are_over_every_machine_with_numbers() {
    const A: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const C: &str = "2f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const AGENT: &str = include_str!("../agent/daneel-agent");
    let Some(l) = support::Lab::with(
        "usagefleet",
        r#"{"interval_ms":500,"timeout_ms":3000}"#,
        &["host-c"],
        |h| {
            format!(
                r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"log":{{"level":"debug"}}"#,
                h.path("host-c/tmux").display()
            )
        },
    ) else {
        return;
    };
    for (host, name) in [("host-a", "gamma"), ("host-b", "beta"), ("host-c", "alpha")] {
        l.h.tmux(host, &["rename-window", "-t", "main:0", name]);
    }
    for (host, session) in [("host-c", A), ("host-b", C)] {
        l.h.tmux(
            host,
            &[
                "respawn-pane",
                "-k",
                "-t",
                "main:0",
                &format!(
                    "exec {} -c 'sleep 600; exit 0'",
                    l.h.fake_agent(host).display()
                ),
            ],
        );
        l.h.tmux(
            host,
            &[
                "set-option",
                "-p",
                "-t",
                "main:0",
                "@claude_session",
                session,
            ],
        );
        l.set_state(host, "busy");
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64;
    // one answer of 100 output tokens of Opus 5.5: 100 × 20 USD/MTok in the reader's units (µUSD ×10 per MTok)
    let one: u64 = 100 * 200_000_000;
    let project = l.h.path(".claude/projects/proj-x");
    std::fs::create_dir_all(&project).expect("mkdir");
    std::fs::write(
        project.join(format!("{A}.jsonl")),
        format!(
            r#"{{"parentUuid":null,"message":{{"model":"claude-opus-5-5","id":"m1","role":"assistant","content":[],"usage":{{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":100}}}},"type":"assistant","timestamp":"{}","sessionId":"{A}"}}"#,
            iso(now - 60)
        ) + "\n",
    )
    .expect("write");
    // host-b's service's state file, where its agent reads it (the lab's forced command gives it the host's HOME alone)
    let theirs = l.h.path("host-b/homedir/.local/state/daneel/usage");
    std::fs::create_dir_all(theirs.parent().expect("folder")).expect("mkdir");
    let state_saved = |minute: i64| {
        std::fs::write(
            &theirs,
            format!("daneel-usage 1 {now}\ns {C} {minute}:{}\n", 3 * one),
        )
        .expect("write");
    };
    state_saved(now / 60 - 1);
    let s = Server::start("usagefleetv");
    s.ok(&["set-option", "-g", "status", "off"]);
    s.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    resize(&s, 120, 24);
    let svc = l.service();
    run(&s, &l.h.path(""), &l.h.runtime());
    let screen = |what: &str, pred: &dyn Fn(&str) -> bool| -> String {
        daneel_lab::until(
            what,
            Duration::from_secs(15),
            Duration::from_millis(20),
            || {
                let t = s.ok(&["capture-pane", "-p", "-t", PANE]);
                if pred(&t) { Ok(t) } else { Err(t) }
            },
        )
    };
    // each host's one row by its tab's name, not the preview's title
    let row = |t: &str, host: &str| -> String {
        let tab = match host {
            "host-a" => " 0 gamma",
            "host-b" => " 0 beta",
            _ => " 0 alpha",
        };
        t.lines()
            .find(|l| l.contains(tab) && !l.contains("preview"))
            .unwrap_or_default()
            .to_owned()
    };
    let seen = screen("the shares over host-c and host-b", &|t| {
        row(t, "host-c").contains("3h  25%  24h  25%")
            && row(t, "host-b").contains("3h  75%  24h  75%")
    });
    assert!(row(&seen, "host-a").contains("3h    —  24h    —"), "{seen}");
    assert!(
        seen.lines()
            .next()
            .unwrap_or_default()
            .contains("· use: 2 of 3 machines"),
        "{seen}"
    );
    // asked once each in the test's seconds, though polled every 500 ms (that this machine is never asked: usage.rs
    // the_asker_never_asks_this_machine_and_keeps_the_minute; host-c is local here and never reached over ssh anyway)
    std::thread::sleep(Duration::from_secs(3)); // sleep: what is counted is that no second ask comes within these polls
    assert_eq!((l.usage_calls("host-b"), l.usage_calls("host-a")), (1, 1));
    assert!(l.calls("host-b") >= 6, "{}", l.calls("host-b"));

    // the negative: host-b's use is older than the 24 h window: no numbers from it, A is all of the use
    drop(svc);
    state_saved(now / 60 - 25 * 60);
    let svc = l.service();
    let seen = screen("the shares over host-c alone", &|t| {
        row(t, "host-c").contains("3h 100%  24h 100%")
            && row(t, "host-b").contains("3h    —  24h    —")
    });
    assert!(
        seen.lines()
            .next()
            .unwrap_or_default()
            .contains("· use: 1 of 3 machines"),
        "{seen}"
    );

    // the negative: an agent that lists usage (and usage2) but refuses both: no numbers, the refusal logged, asked once each (usage2,
    // refused, then usage at once)
    drop(svc);
    state_saved(now / 60 - 1);
    l.h.install_agent(
        "host-b",
        &AGENT.replacen("\tusage | usage2) usage_verb ;;\n", "", 1),
    );
    let before = l.usage_calls("host-b");
    let svc = l.service();
    daneel_lab::until(
        "the refusal in the log",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let log = std::fs::read_to_string(l.h.path("service.log")).unwrap_or_default();
            if log.contains("client.usage_asked")
                && log.lines().any(|e| {
                    e.contains(r#""host":"host-b""#) && e.contains(r#""error":"agent_error""#)
                })
            {
                Ok(())
            } else {
                Err(log)
            }
        },
    );
    let seen = screen("host-b refused", &|t| {
        row(t, "host-c").contains("3h 100%  24h 100%")
            && row(t, "host-b").contains("3h    —  24h    —")
    });
    std::thread::sleep(Duration::from_secs(2)); // sleep: a refused verb is not asked again within these polls
    assert_eq!(l.usage_calls("host-b") - before, 2, "{seen}");

    // an agent that refuses usage2 alone (a wrapper of the person's that lets only the verbs it knows through): asked usage at once, its
    // numbers shown as before
    drop(svc);
    l.h.install_agent(
        "host-b",
        &AGENT.replacen(
            "\tusage | usage2) usage_verb ;;\n",
            "\tusage) usage_verb ;;\n",
            1,
        ),
    );
    let before = l.usage_calls("host-b");
    let svc = l.service();
    let seen = screen("host-b's numbers after usage2 refused", &|t| {
        t.lines()
            .next()
            .unwrap_or_default()
            .contains("· use: 2 of 3 machines")
    });
    std::thread::sleep(Duration::from_secs(2)); // sleep: what is counted is that no third ask comes within these polls
    assert_eq!(l.usage_calls("host-b") - before, 2, "{seen}");

    // the same where usage2 only exits 1 (a wrapper's refusal, no ERR line): usage at once, the numbers shown
    drop(svc);
    l.h.install_agent(
        "host-b",
        &AGENT.replacen(
            "\tusage | usage2) usage_verb ;;\n",
            "\tusage) usage_verb ;;\n\tusage2) exit 1 ;;\n",
            1,
        ),
    );
    let before = l.usage_calls("host-b");
    let svc = l.service();
    let seen = screen("host-b's numbers after usage2 exited 1", &|t| {
        t.lines()
            .next()
            .unwrap_or_default()
            .contains("· use: 2 of 3 machines")
    });
    // three: an answer of nothing reads as an agent gone, and the transport renews the connection and asks a reading verb once more
    // (ssh.rs `reads`); then usage, and the refusal is kept: no fourth within these polls
    std::thread::sleep(Duration::from_secs(2)); // sleep: what is counted is that no fourth ask comes within these polls
    assert_eq!(l.usage_calls("host-b") - before, 3, "{seen}");

    // the negative: an agent of before, which does not list usage: never asked
    drop(svc);
    l.h.install_agent("host-b", &AGENT.replacen(",usage,usage2,", ",", 1));
    let before = (l.usage_calls("host-b"), l.calls("host-b"));
    let _svc = l.service();
    screen("host-b without the verb", &|t| {
        row(t, "host-c").contains("3h 100%  24h 100%")
            && row(t, "host-b").contains("3h    —  24h    —")
    });
    daneel_lab::until(
        "host-b polled",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            if l.calls("host-b") >= before.1 + 6 {
                Ok(())
            } else {
                Err(l.calls("host-b").to_string())
            }
        },
    );
    assert_eq!(l.usage_calls("host-b"), before.0);
}

/// Home on a cursor already on the first pane, and '.' in the same write, so in one batch of the panel's loop: the row menu opens (the '.'
/// was used up without a word by `beyond`, the flag of a move past the edge, until the loop drew between the two: 1 in 240 presses under
/// load). Its negative is every_machine_can_be_seen: Home past the edge still shows what is beyond.
#[test]
fn home_on_the_first_pane_and_a_key_in_one_batch_do_both() {
    if !tmux_present() {
        return;
    }
    let s = server("homedot", 80, 24, CONFIG);
    let runtime = s.root().join("r");
    let panes: Vec<String> = (0..3)
        .map(|i| format!(r#"{{"session":"s","window":{i},"pane_id":{i},"window_name":"w{i}","command":"c{i}","state":"idle","path":"/","title":""}}"#))
        .collect();
    let all = format!(
        r#"{{"hosts":[{{"host":"mid","ok":true,"current":true,"age_ms":1,"server":{{"pid":1,"start_time":1}},"panes":[{}]}}]}}"#,
        panes.join(",")
    );
    let _fake = Fake::start(&runtime, &all);
    run(&s, s.root(), &runtime);
    s.press_when(PANE, "w2", &["Home"]);
    s.press_when(PANE, "w2", &["Home", "."]);
    wait_for(&s, |t| t.contains("Rename…"));
}

/// by project: host-a's api and host-b's front in one folder `web`, host-c's cli in `tool`. `p` puts each under its folder's name with
/// its machine said, the machines' headings above; a panel opened again opens so (what `p` chose is kept); `p` again: by machine, and kept so.
#[test]
fn p_lists_the_rows_by_project_and_the_next_panel_too() {
    let Some(l) = Lab::with("byproj", r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}"}}"#,
            h.path("host-c/tmux").display()
        )
    }) else {
        return;
    };
    let web = l.h.path("p/web");
    let tool = l.h.path("q/tool");
    std::fs::create_dir_all(&web).expect("mkdir");
    std::fs::create_dir_all(&tool).expect("mkdir");
    for (host, name, dir) in [
        ("host-a", "api", &web),
        ("host-b", "front", &web),
        ("host-c", "cli", &tool),
    ] {
        let dir = dir.to_str().expect("UTF-8");
        l.h.tmux(
            host,
            &["new-window", "-d", "-t", "main:1", "-c", dir, "-n", name],
        );
        l.h.tmux(
            host,
            &["set-option", "-p", "-t", "main:1", "@claude", "working"],
        );
    }
    let _svc = l.service();
    let s = Server::start("byprojp");
    s.ok(&["set-option", "-g", "status", "off"]);
    s.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    resize(&s, 120, 30);
    let at = |t: &str, what: &str| t.lines().position(|l| l.contains(what));
    let heading = |t: &str, name: &str| t.lines().position(|l| l.trim_end() == format!(" {name}"));
    let by_project = |t: &str| {
        let (w, c) = (heading(t, "web"), heading(t, "tool"));
        let (api, front, cli) = (
            at(t, "host-a 1 api"),
            at(t, "host-b 1 front"),
            at(t, "host-c 1 cli"),
        );
        w.is_some()
            && c.is_some()
            && api.is_some()
            && front.is_some()
            && cli.is_some()
            && c < w
            && w < api
            && w < front
            && c < cli
            && cli < w
    };
    run(&s, &l.h.path(""), &l.h.runtime());
    // by machine first: no project heading
    let t = wait_for(&s, |t| {
        t.contains("1 api") && t.contains("1 front") && t.contains("1 cli")
    });
    assert!(heading(&t, "web").is_none(), "{t}");
    s.press_when(PANE, "1 front", &["p"]);
    let t = wait_for(&s, by_project);
    // the machines' headings above the projects
    assert!(at(&t, "host-b") < heading(&t, "tool"), "{t}");
    let kept = l.h.path("state/daneel/panel-by");
    assert_eq!(std::fs::read_to_string(&kept).expect("kept"), "project\n");
    // a panel opened again: by project from the start
    run(&s, &l.h.path(""), &l.h.runtime());
    let t = wait_for(&s, |t| t.contains("1 front") && t.contains("1 cli"));
    assert!(by_project(&t), "{t}");
    s.press_when(PANE, "1 front", &["p"]);
    let t = wait_for(&s, |t| t.contains("1 front") && heading(t, "web").is_none());
    assert!(!by_project(&t), "{t}");
    assert_eq!(std::fs::read_to_string(&kept).expect("kept"), "machine\n");
}
