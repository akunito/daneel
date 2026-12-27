//! Continue here's tab on a real client (a server whose client is in a pane of another one): a refusal of the strict wrap stays on the dead
//! pane, its words on the person's screen, and a key of the person's closes it (measured on 3.8a: send-keys to the dead pane does not).
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;
mod support;

use daneel_lab::Server;
use desk::desk;
use std::time::Duration;

#[test]
fn a_refusal_stays_in_words_until_a_key() {
    let Some(d) = desk("continue-tab") else {
        return;
    };
    let sync = d.here.root().join("sync");
    daneel_lab::write_program(&sync, "#!/bin/sh\nexit 21\n");
    let id =
        daneel_client::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
    let folder = std::fs::canonicalize(d.here.root()).expect("a folder");
    let argv = daneel_client::folder::tab_argv(
        "lab",
        &folder,
        "continue",
        sync.to_str().expect("UTF-8"),
        &id,
        &daneel_client::continue_here::tab_end(),
    )
    .expect("UTF-8");
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let pane = d.here.ok(&args);
    d.here.wait(
        &[
            "display-message",
            "-p",
            "-t",
            &pane,
            "#{pane_dead} #{pane_dead_status}",
        ],
        |t| t.trim() == "1 21",
    );
    // the words, on the person's screen, then a key of theirs
    d.out.press_when(
        "lab:0",
        "the hub gave no lease answer: nothing opened · a key closes this tab",
        &["x"],
    );
    d.here.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
        !t.lines().any(|l| l == pane)
    });
}

/// The group follows the conversation (groups.md §2): host-b's ended Claude in a tab of the group infra on host-b's own tmux (snapshot4), continued
/// here from the panel's row (`c`), opens its tab here in infra, moved next to infra's tab as `daneel group set` moves one; host-b's other one,
/// in a tab of no group there, opens in none, at the end. The sync program is the lab's stub: a free lease, then a wrap that waits. Nothing but the
/// service's polls reaches host-b. Negatives, each a mutant run once in the gate's set-up: the group step skipped (own.rs continue_in_group) is
/// red at the wait for the move; a group given where the row has none is red at the last order.
#[test]
fn a_continued_tab_takes_its_conversations_group() {
    const A: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const B: &str = "1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    let Some(lab) = support::Lab::with("cgroup", r#"{"interval_ms":500}"#, &["here"], |h| {
        let stub = h.path("sync");
        daneel_lab::write_program(
            &stub,
            "#!/bin/sh\ncase $1 in\nlease) echo 'released - - 1200 yes' ;;\nwrap-strict) exec sleep 600 ;;\n*) exit 9 ;;\nesac\n",
        );
        format!(
            r#","tmux":{{"socket":"{}"}},"sync":{{"command":"{}"}}"#,
            h.path("here/tmux").display(),
            stub.display()
        )
    }) else {
        return;
    };
    let here = |args: &[&str]| lab.h.tmux("here", args);
    for (k, v) in lab.daneel(&[]).get_envs() {
        let (k, v) = (k.to_str().expect("UTF-8"), v.and_then(|v| v.to_str()));
        here(&["set-environment", "-g", k, v.expect("UTF-8")]);
    }
    here(&["set-option", "-g", "status", "off"]);
    here(&["respawn-pane", "-k", "-t", "main:0", "exec /bin/sh"]);
    // this machine's tab of infra, and one of no group after it: the continued tab of infra goes between them
    here(&[
        "new-window",
        "-d",
        "-t",
        "main:1",
        "-n",
        "infra-here",
        "exec cat",
    ]);
    here(&["set-option", "-w", "-t", "main:1", "@daneel_group", "infra"]);
    here(&[
        "new-window",
        "-d",
        "-t",
        "main:2",
        "-n",
        "free-here",
        "exec cat",
    ]);
    // host-b: each session's folder there is one here too (the lab's machines share a disk), in this login's home
    for (at, name, id) in [("main:1", "proj-a", A), ("main:2", "proj-b", B)] {
        let dir = lab.h.path(name);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let dir = std::fs::canonicalize(&dir).expect("real");
        let dir = dir.to_str().expect("UTF-8");
        // a shell in front: the agent ended there, its pane keeps the id (daneel-core believe: ended), a row Continue here takes
        lab.h.tmux(
            "host-b",
            &[
                "new-window",
                "-d",
                "-t",
                at,
                "-n",
                name,
                "-c",
                dir,
                "exec /bin/sh",
            ],
        );
        lab.h
            .tmux("host-b", &["set-option", "-p", "-t", at, "@claude", "done"]);
        lab.h.tmux(
            "host-b",
            &["set-option", "-p", "-t", at, "@claude_session", id],
        );
    }
    lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:1", "@daneel_group", "infra"],
    );
    let _service = lab.service();
    // the panel in a popup of a client of this machine, as the bar's key opens it
    // a line in `ended` each time a panel has exited: what the tabs say is read after that
    let ended = lab.h.path("panel-ended");
    let popup = format!(
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} '{} panel; echo $? >>{}'",
        env!("CARGO_BIN_EXE_daneel"),
        ended.display()
    );
    here(&["bind-key", "g", "run-shell", "-C", &popup]);
    let out = Server::start("cgroupo");
    out.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "40"]);
    let attach = format!(
        "env -u TMUX tmux -u -S {} attach -t main",
        lab.h.path("here/tmux").display()
    );
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    let wait = |what: &str, pred: &dyn Fn(&str) -> bool, args: &[&str]| {
        daneel_lab::until(
            what,
            Duration::from_secs(10),
            Duration::from_millis(20),
            || {
                let got = here(args);
                if pred(&got) { Ok(got) } else { Err(got) }
            },
        )
    };
    wait(
        "a client",
        &|t| !t.trim().is_empty(),
        &["list-clients", "-F", "x"],
    );
    // what host-b said of its tabs' groups, through the service: infra and none
    lab.wait("host-b's groups", |v| {
        let s = v.to_string();
        s.contains(r#""window_name":"proj-a""#) && s.contains(r#""group":"infra""#)
    });
    let windows = [
        "list-windows",
        "-t",
        "main",
        "-F",
        "#{window_index}|#{window_name}|#{@daneel_group}|#{pane_start_command}",
    ];
    let continue_from_panel = |index: u32, name: &str, id: &str| {
        out.press_when_no_popup("lab:0", &["C-b", "g"]);
        out.popup("lab:0", "host-b");
        out.press_when("lab:0", name, &["/", name, "Enter"]);
        // the first line is the row's folder (its group's, or its host's), the row under it: chosen when the panel's ◆ is on its line
        out.press_when("lab:0", name, &["Home", "Down"]);
        // a group's folder names each row's machine, a machine's own folder does not
        let row = format!(" {index} {name} ");
        out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            t.lines().any(|l| l.contains('◆') && l.contains(&row))
        });
        out.press_when("lab:0", name, &["c"]);
        // the panel holds a key once when what was selected left the list (cursor.rs): pressed again only when it says so
        let mut again = true;
        daneel_lab::until(
            name,
            Duration::from_secs(15),
            Duration::from_millis(20),
            || {
                let got = here(&windows);
                if got.lines().any(|l| l.contains(id)) {
                    return Ok(got);
                }
                let screen = out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
                if again && screen.contains("press again for this one") {
                    again = false;
                    out.press_when("lab:0", "press again for this one", &["c"]);
                }
                Err(format!("{got}\n{screen}"))
            },
        );
        // the panel exits once continue_open has returned, the group step done: the tabs are read after its exit (audit: a screen with no
        // popup corner, read once, was no proof: a redraw in chunks shows none while the panel still runs; and read as soon as the tab
        // was there, a mutant that gave the second tab a group had passed)
        daneel_lab::until(
            "the panel's exit",
            Duration::from_secs(10),
            Duration::from_millis(20),
            || {
                let n = std::fs::read_to_string(&ended)
                    .unwrap_or_default()
                    .lines()
                    .count();
                if n == index as usize {
                    Ok(())
                } else {
                    Err(format!("{n} exits"))
                }
            },
        );
        here(&windows)
    };
    let shown = |t: &str| -> Vec<String> {
        t.lines()
            .map(|l| {
                let f: Vec<&str> = l.splitn(4, '|').collect();
                // the first window's name is whatever tmux's automatic rename made of its shell
                let tab = if f[3].contains(A) {
                    "continued-a"
                } else if f[3].contains(B) {
                    "continued-b"
                } else if f[0] == "0" {
                    "first"
                } else {
                    f[1]
                };
                format!("{}|{tab}|{}", f[0], f[2])
            })
            .collect()
    };
    continue_from_panel(1, "proj-a", A);
    // in infra, next to this machine's tab of infra, the tab of no group after them
    let t = wait(
        "moved",
        &|t| shown(t).get(2).is_some_and(|l| l.contains("continued-a")),
        &windows,
    );
    assert_eq!(
        shown(&t),
        [
            "0|first|",
            "1|infra-here|infra",
            "2|continued-a|infra",
            "3|free-here|"
        ],
        "{t}"
    );
    // the window's own value, not one inherited: the bar's rule (group.rs own_groups)
    let a = t
        .lines()
        .find(|l| l.contains(A))
        .and_then(|l| l.split('|').next())
        .expect("the tab");
    assert_eq!(
        here(&[
            "show-options",
            "-wqv",
            "-t",
            &format!("main:{a}"),
            "@daneel_group"
        ]),
        "infra"
    );
    // the continued tab is the one shown now, and its wrap draws nothing: back to the shell, whose screen says the popup is gone
    here(&["select-window", "-t", "main:0"]);
    let t = continue_from_panel(2, "proj-b", B);
    assert_eq!(
        shown(&t),
        [
            "0|first|",
            "1|infra-here|infra",
            "2|continued-a|infra",
            "3|free-here|",
            "4|continued-b|"
        ],
        "{t}"
    );
}

/// Fork here's tab end on a real client: the ordinary wrap always execs claude, so a code that is not 0 is claude's, said with its own words
/// above; a key of the person's closes it. Negative: the same tab ending well (0) leaves nothing to read and closes at once.
#[test]
fn a_fork_that_ended_badly_says_so_until_a_key() {
    let Some(d) = desk("fork-tab") else {
        return;
    };
    let id =
        daneel_client::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
    let folder = std::fs::canonicalize(d.here.root()).expect("a folder");
    let open = |code: u8| {
        let sync = d.here.root().join(format!("sync{code}"));
        daneel_lab::write_program(&sync, &format!("#!/bin/sh\nexit {code}\n"));
        let argv = daneel_client::folder::fork_argv(
            "lab",
            &folder,
            sync.to_str().expect("UTF-8"),
            &id,
            daneel_client::continue_here::fork_end(),
        )
        .expect("UTF-8");
        let args: Vec<&str> = argv.iter().map(String::as_str).collect();
        d.here.ok(&args)
    };
    let gone = |pane: &str| {
        d.here.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
            !t.lines().any(|l| l == pane)
        });
    };
    gone(open(0).trim());
    let pane = open(1);
    let pane = pane.trim();
    d.here.wait(
        &[
            "display-message",
            "-p",
            "-t",
            pane,
            "#{pane_dead} #{pane_dead_status} #{window_name}",
        ],
        |t| t.trim() == "1 1 fork",
    );
    d.out.press_when(
        "lab:0",
        "the fork ended with code 1: its own words are above · a key closes this tab",
        &["x"],
    );
    gone(pane);
}

/// Fork here from the panel's row (`f`) of host-b's Claude, open there in a tab of the group infra (its lease held by host-b): the tab here is
/// named fork, opens in infra next to this machine's infra tab, and runs the sync program's wrap with `--resume ID --fork-session`. The stub
/// is the sync program's wrap as read in the installed one: without `--fork-session` it takes the lease of the id it resumes (written in `sync-leases`);
/// with it, none. The panel asks no lease either. Negatives, each a mutant run once by hand: fork_argv without `--fork-session` is red at the
/// lease file; the window named continue is red at the name; the group step skipped is red at the order.
#[test]
fn a_forked_tab_takes_its_parents_group_and_never_its_lease() {
    const A: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    let Some(lab) = support::Lab::with("cfork", r#"{"interval_ms":500}"#, &["here"], |h| {
        let stub = h.path("sync");
        let d = h.path("").display().to_string();
        daneel_lab::write_program(
            &stub,
            &format!(
                "#!/bin/sh\nd='{d}'\nprintf '%s\\n' \"$*\" >>\"$d/sync-calls\"\ncase $1 in\nlease) echo 'held host-b 5 1200 no' ;;\nwrap)\n  shift; fork=0; id=\n  while [ $# -gt 0 ]; do case $1 in --fork-session) fork=1 ;; --resume) id=$2; shift ;; esac; shift; done\n  [ $fork = 1 ] || echo \"acquired $id\" >>\"$d/sync-leases\"\n  exec sleep 600 ;;\n*) exit 9 ;;\nesac\n"
            ),
        );
        std::fs::write(h.path("sync-leases"), format!("held host-b {A}\n")).expect("leases");
        format!(
            r#","tmux":{{"socket":"{}"}},"sync":{{"command":"{}"}}"#,
            h.path("here/tmux").display(),
            stub.display()
        )
    }) else {
        return;
    };
    let here = |args: &[&str]| lab.h.tmux("here", args);
    for (k, v) in lab.daneel(&[]).get_envs() {
        let (k, v) = (k.to_str().expect("UTF-8"), v.and_then(|v| v.to_str()));
        here(&["set-environment", "-g", k, v.expect("UTF-8")]);
    }
    here(&["set-option", "-g", "status", "off"]);
    here(&["respawn-pane", "-k", "-t", "main:0", "exec /bin/sh"]);
    here(&[
        "new-window",
        "-d",
        "-t",
        "main:1",
        "-n",
        "infra-here",
        "exec cat",
    ]);
    here(&["set-option", "-w", "-t", "main:1", "@daneel_group", "infra"]);
    here(&[
        "new-window",
        "-d",
        "-t",
        "main:2",
        "-n",
        "free-here",
        "exec cat",
    ]);
    let dir = lab.h.path("proj-a");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let dir = std::fs::canonicalize(&dir).expect("real");
    let dir = dir.to_str().expect("UTF-8");
    // host-b's Claude, open there: a fork does not care (the lab's `cat` stands for it, its id and a working state on the pane)
    lab.h.tmux(
        "host-b",
        &[
            "new-window",
            "-d",
            "-t",
            "main:1",
            "-n",
            "proj-a",
            "-c",
            dir,
            "exec cat",
        ],
    );
    lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "working"],
    );
    lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude_session", A],
    );
    lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:1", "@daneel_group", "infra"],
    );
    let _service = lab.service();
    let ended = lab.h.path("panel-ended");
    let popup = format!(
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} '{} panel; echo $? >>{}'",
        env!("CARGO_BIN_EXE_daneel"),
        ended.display()
    );
    here(&["bind-key", "g", "run-shell", "-C", &popup]);
    let out = Server::start("cforko");
    out.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "40"]);
    let attach = format!(
        "env -u TMUX tmux -u -S {} attach -t main",
        lab.h.path("here/tmux").display()
    );
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    daneel_lab::until(
        "a client",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let got = here(&["list-clients", "-F", "x"]);
            if got.trim().is_empty() {
                Err(got)
            } else {
                Ok(())
            }
        },
    );
    lab.wait("host-b's group", |v| {
        let s = v.to_string();
        s.contains(r#""window_name":"proj-a""#) && s.contains(r#""group":"infra""#)
    });
    out.press_when_no_popup("lab:0", &["C-b", "g"]);
    out.popup("lab:0", "host-b");
    out.press_when("lab:0", "proj-a", &["/", "proj-a", "Enter"]);
    out.press_when("lab:0", "proj-a", &["Home", "Down"]);
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.lines()
            .any(|l| l.contains('◆') && l.contains(" 1 proj-a "))
    });
    out.press_when("lab:0", "proj-a", &["f"]);
    let windows = [
        "list-windows",
        "-t",
        "main",
        "-F",
        "#{window_index}|#{window_name}|#{@daneel_group}|#{pane_start_command}",
    ];
    let mut again = true;
    daneel_lab::until(
        "the fork's tab",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let got = here(&windows);
            if got.lines().any(|l| l.contains(A)) {
                return Ok(got);
            }
            let screen = out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if again && screen.contains("press again for this one") {
                again = false;
                out.press_when("lab:0", "press again for this one", &["f"]);
            }
            Err(format!("{got}\n{screen}"))
        },
    );
    daneel_lab::until(
        "the panel's exit",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let n = std::fs::read_to_string(&ended)
                .unwrap_or_default()
                .lines()
                .count();
            if n == 1 {
                Ok(())
            } else {
                Err(format!("{n} exits"))
            }
        },
    );
    let calls = || std::fs::read_to_string(lab.h.path("sync-calls")).unwrap_or_default();
    daneel_lab::until(
        "the wrap's call",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let c = calls();
            if c.contains("wrap ") { Ok(()) } else { Err(c) }
        },
    );
    // the parent's lease as it was: host-b's
    assert_eq!(
        std::fs::read_to_string(lab.h.path("sync-leases")).expect("leases"),
        format!("held host-b {A}\n")
    );
    // the one call of the sync program: the fork's wrap, no lease asked
    assert_eq!(calls(), format!("wrap --resume {A} --fork-session\n"));
    let t = here(&windows);
    let shown: Vec<String> = t
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.splitn(4, '|').collect();
            let name = if f[0] == "0" { "first" } else { f[1] };
            format!("{}|{name}|{}", f[0], f[2])
        })
        .collect();
    assert_eq!(
        shown,
        [
            "0|first|",
            "1|infra-here|infra",
            "2|fork|infra",
            "3|free-here|"
        ],
        "{t}"
    );
    assert!(
        t.lines().any(|l| l.starts_with("2|fork|infra|")
            && l.contains("wrap --resume")
            && l.ends_with("--fork-session")),
        "{t}"
    );
}
