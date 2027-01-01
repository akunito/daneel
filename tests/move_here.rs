//! Move here… on a real client, its end over the lab's sshd by the real agent: host-b's Claude (a stand-in named `claude`, which ends on
//! TERM and says so) in a tab of the group infra, moved from the panel's row (`m`, the question, `m`). The sync program is the lab's stub:
//! the lease held by HOST_B until the stand-in has ended, then released by HOST_B; its strict wrap waits 2 s (a close that did not wait for
//! the answer has come by then), records whether host-b's tab is still there, then answers as the person's hook would (`@claude_session`
//! on its pane). Nothing reaches a real host or hub.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

mod support;

use daneel_lab::Server;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

/// tmux as the lab runs it: the stubs call it by its path, always with `-S`.
fn tmux_bin() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join("tmux"))
        .find(|p| p.is_file())
        .expect("tmux on PATH")
}

struct Moving {
    lab: support::Lab,
    out: Server,
    _service: support::Service,
    /// The stand-in wrote it when its TERM came.
    ended: PathBuf,
    /// What host-b's tab was when the tab here answered: `there` or `gone`.
    seen: PathBuf,
}

/// The lab: host-b's Claude in window dbx of infra (its folder one here too: the lab's machines share a disk), in state `state`; the panel on
/// a key of a client of this machine. `works`: how many background commands the stand-in runs as Claude does, each a process group of its own
/// whose output goes to a file `tasks/ID.output` (measured on claude 2.1.354); beside them its `sleep` is in its own group, as an MCP server
/// is; the file `more` asks it for one more, and goes once that runs. `on_term`: what the stand-in does on its TERM besides ending.
fn moving(
    name: &str,
    state: &str,
    works: usize,
    on_term: &dyn Fn(&daneel_lab::Hosts) -> String,
    window: &dyn Fn(&daneel_lab::Hosts) -> String,
) -> Option<Moving> {
    let tmux = tmux_bin();
    let lab = support::Lab::with(name, r#"{"interval_ms":500}"#, &["here"], |h| {
        let (ended, seen) = (h.path("ended"), h.path("seen"));
        let stub = h.path("sync");
        daneel_lab::write_program(
            &stub,
            &format!(
                "#!/bin/sh\ncase $1 in\nlease) if [ -e '{e}' ]; then echo 'released HOST_B 0 1200 yes'; else echo 'held HOST_B 3 1200 no'; fi ;;\n\
                 wrap-strict) [ \"$2\" = --resume ] || exit 2\n  sleep 2\n  if '{t}' -S '{b}' list-panes -a -F '#{{@claude_session}}' | grep -qx {id}; then echo there; else echo gone; fi >'{s}'\n  \
                 '{t}' -S '{a}' set-option -p -t \"$TMUX_PANE\" @claude_session \"$3\"\n  exec sleep 600 ;;\n*) exit 9 ;;\nesac\n",
                e = ended.display(),
                s = seen.display(),
                t = tmux.display(),
                a = h.path("here/tmux").display(),
                b = h.path("host-b/tmux").display(),
                id = ID,
            ),
        );
        format!(
            r#","tmux":{{"socket":"{}"}},"sync":{{"command":"{}"}}"#,
            h.path("here/tmux").display(),
            stub.display()
        )
    })?;
    // host-b's word in the sync program's lease line
    let conf = lab.h.path("c/daneel/config.json");
    let text = std::fs::read_to_string(&conf).expect("config");
    let text = text.replacen(r#""host-b":{}"#, r#""host-b":{"sync_name":"HOST_B"}"#, 1);
    assert!(text.contains("HOST_B"), "{text}");
    std::fs::write(&conf, text).expect("config");
    let here = |args: &[&str]| lab.h.tmux("here", args);
    for (k, v) in lab.daneel(&[]).get_envs() {
        let (k, v) = (k.to_str().expect("UTF-8"), v.and_then(|v| v.to_str()));
        here(&["set-environment", "-g", k, v.expect("UTF-8")]);
    }
    here(&["set-option", "-g", "status", "off"]);
    // each step's toast is tmux's message on a client without the bar: the last one stays to be read
    here(&["set-option", "-g", "display-time", "60000"]);
    here(&["respawn-pane", "-k", "-t", "main:0", "exec /bin/sh"]);
    // tmux expands formats in new-window's -n: the name is given with its # doubled, and is then the name itself
    let window = window(&lab.h);
    let dir = lab.h.path("proj");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let dir = std::fs::canonicalize(&dir).expect("real");
    // the stand-in, the lab's fake agent (bash under the name claude, which tmux and ps name so): its TERM ends it and its sleep, as
    // claude's SessionEnd would have pushed and released
    let tasks = lab.h.path("tasks");
    std::fs::create_dir_all(&tasks).expect("mkdir");
    let background: String = (0..works)
        .map(|n| format!("sleep 600 >{}/b{n}.output & w=\"$w $!\"; ", tasks.display()))
        .collect();
    let claude = daneel_lab::as_agent_in(
        &lab.h.path("stand"),
        &format!(
            "trap 'kill $s $w; {} echo ended >{}; exit 0' TERM; w=; sleep 600 & s=$!; set -m; {background}set +m; \
             while [ ! -e {more} ]; do sleep 0.1; done; set -m; sleep 600 >{}/more.output & w=\"$w $!\"; set +m; rm {more}; wait $s",
            on_term(&lab.h),
            lab.h.path("ended").display(),
            tasks.display(),
            more = lab.h.path("more").display()
        ),
    );
    lab.h.tmux(
        "host-b",
        &[
            "new-window",
            "-d",
            "-t",
            "main:1",
            "-n",
            &window.replace('#', "##"),
            "-c",
            dir.to_str().expect("UTF-8"),
            &claude,
        ],
    );
    for (k, v) in [("@claude", state), ("@claude_session", ID)] {
        lab.h
            .tmux("host-b", &["set-option", "-p", "-t", "main:1", k, v]);
    }
    lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:1", "@daneel_group", "infra"],
    );
    let service = lab.service();
    let popup = format!(
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} '{} panel'",
        env!("CARGO_BIN_EXE_daneel")
    );
    here(&["bind-key", "g", "run-shell", "-C", &popup]);
    let out = Server::start(&format!("{name}o"));
    out.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "40"]);
    let attach = format!(
        "env -u TMUX tmux -u -S {} attach -t main",
        lab.h.path("here/tmux").display()
    );
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    lab.wait("host-b's Claude", |v| {
        let s = v.to_string();
        s.contains(&format!(r#""window_name":"{window}""#))
            && s.contains(ID)
            && s.contains(r#""group":"infra""#)
    });
    let (ended, seen) = (lab.h.path("ended"), lab.h.path("seen"));
    Some(Moving {
        lab,
        out,
        _service: service,
        ended,
        seen,
    })
}

impl Moving {
    fn here(&self, args: &[&str]) -> String {
        self.lab.h.tmux("here", args)
    }

    /// The panel on the row whose name has `word`, its `m`, and the question on the screen: what it says.
    fn ask(&self, word: &str) -> String {
        self.out.press_when_no_popup("lab:0", &["C-b", "g"]);
        self.out.popup("lab:0", "host-b");
        self.out
            .press_when("lab:0", "host-b", &["/", word, "Enter"]);
        self.out.press_when("lab:0", "host-b 1 ", &["Home", "Down"]);
        self.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            t.lines()
                .any(|l| l.contains('◆') && l.contains("host-b 1 "))
        });
        self.out.press_when("lab:0", "host-b 1 ", &["m"]);
        // the answers come once a key answers (move_ask's quiet time)
        self.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            t.contains("Keep it there")
        })
    }

    /// The screen, once it shows `text`.
    fn shows(&self, text: &str) -> String {
        daneel_lab::until(
            &format!("the screen with {text:?}"),
            Duration::from_secs(40),
            Duration::from_millis(20),
            || {
                let got = self.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
                if got.contains(text) {
                    return Ok(got);
                }
                // what there is, for the failure: both machines' tabs, and what the stubs wrote
                let tabs = self.here(&[
                    "list-panes",
                    "-a",
                    "-F",
                    "#{window_name}|#{pane_dead}|#{@claude_session}|#{@daneel_group}",
                ]);
                Err(format!(
                    "here {tabs:?} there {:?} ended {} seen {:?}\n{got}",
                    self.there(),
                    exists(&self.ended),
                    std::fs::read_to_string(&self.seen).ok()
                ))
            },
        )
    }

    /// The panel's missed list, opened from its key and `N`: its words in one line, the popup's borders and line ends taken out.
    fn missed(&self, words: &str) -> String {
        self.out.press_when_no_popup("lab:0", &["C-b", "g"]);
        self.out.popup("lab:0", "host-b");
        self.out.press_when("lab:0", "missed 1", &["N"]);
        let flat = |t: &str| {
            t.split(|c: char| c.is_whitespace() || c == '│')
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        };
        flat(&self.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            flat(t).contains(words)
        }))
    }

    fn there(&self) -> String {
        self.lab.h.tmux(
            "host-b",
            &["list-windows", "-a", "-F", "#{window_name}|#{pane_dead}"],
        )
    }
}

fn exists(p: &Path) -> bool {
    p.exists()
}

/// The question names the session and says that Claude ends on host-b; Move ends it there by its TERM, waits for the lease released by
/// host-b's word, opens the tab here in its group with its name, and closes host-b's tab only once the tab here has answered: the strict
/// wrap saw host-b's tab still there when it answered, and it is gone after. Negatives, each a mutant run once: the close asked before the
/// answer (move_here.rs `go`) is red at `seen`; the close never asked is red at the wait for host-b's tab to go.
#[test]
fn a_move_ends_it_there_continues_it_here_and_closes_the_old_tab_last() {
    let Some(m) = moving("mvgo", "idle", 0, &|_| String::new(), &|_| "dbx".to_owned()) else {
        return;
    };
    let q = m.ask("dbx");
    assert!(
        q.contains("Move host-b · main:1 dbx (in proj) here?"),
        "{q}"
    );
    assert!(q.contains("Claude ends on host-b"), "{q}");
    assert!(!q.contains("Wait until it is done"), "an idle one: {q}");
    m.out.press_when("lab:0", "Keep it there", &["m"]);
    m.shows("moved here, in infra");
    assert!(exists(&m.ended), "the stand-in had no TERM");
    assert_eq!(
        std::fs::read_to_string(&m.seen)
            .expect("the wrap ran")
            .trim(),
        "there",
        "host-b's tab was closed before the tab here answered"
    );
    let t = m.there();
    assert!(!t.lines().any(|l| l.starts_with("dbx|")), "{t}");
    // the tab here: host-b's name, the conversation's id on its pane, the group infra
    let tabs = m.here(&[
        "list-panes",
        "-a",
        "-F",
        "#{window_id}|#{window_name}|#{@claude_session}",
    ]);
    let tab = tabs
        .lines()
        .find(|l| l.ends_with(&format!("|{ID}")))
        .unwrap_or_else(|| panic!("no tab here: {tabs}"));
    let f: Vec<&str> = tab.split('|').collect();
    assert_eq!(f[1], "dbx", "{tab}");
    assert_eq!(
        m.here(&["show-options", "-wqv", "-t", f[0], "@daneel_group"]),
        "infra"
    );
}

/// A Claude that works there: the question offers Wait until it is done, and Move is refused there by the agent before any signal (its
/// state, read at that moment): nothing opens here, host-b's tab and Claude go on unmarked. The agent's refusals have their negatives in
/// tests/agent.rs; this one holds that the client says it and does nothing after it.
#[test]
fn a_working_claude_is_not_ended_and_nothing_opens_here() {
    let Some(m) = moving("mvbusy", "busy", 0, &|_| String::new(), &|_| {
        "dbx".to_owned()
    }) else {
        return;
    };
    let q = m.ask("dbx");
    assert!(q.contains("Wait until it is done"), "{q}");
    let before = m.here(&["list-windows", "-a", "-F", "#{window_id}"]);
    m.out.press_when("lab:0", "Keep it there", &["m"]);
    // the outcome, short, with where the rest is; and there the whole of it
    m.shows("not moved · panel N: why");
    m.missed("not moved: it is working on host-b: wait until it is done; it goes on on host-b");
    assert!(!exists(&m.ended), "the stand-in was ended");
    assert!(!exists(&m.seen), "a tab opened here");
    assert_eq!(
        m.here(&["list-windows", "-a", "-F", "#{window_id}"]),
        before
    );
    let t = m.there();
    assert!(t.lines().any(|l| l == "dbx|0"), "{t}");
    assert_eq!(
        m.lab.h.tmux(
            "host-b",
            &["show-options", "-pqv", "-t", "main:1", "@daneel_moving"]
        ),
        ""
    );
}

/// host-b's window name carried over is data: `#(touch …)` passes the name rule, so the tab here takes it, and it reaches tmux's
/// `new-window -n` only through `literal` (folder.rs): the tab is named so, literally, and nothing ran it, there, in the panel, in the
/// question or here. Negative: with `literal` taken out of the tab's argv (folder.rs `tab`) this test is red.
#[test]
fn a_hostile_window_name_is_carried_as_text_and_runs_nothing() {
    let planted = std::cell::RefCell::new(PathBuf::new());
    let Some(m) = moving("mvname", "idle", 0, &|_| String::new(), &|h| {
        *planted.borrow_mut() = h.path("PLANTED");
        format!("#(touch {})", h.path("PLANTED").display())
    }) else {
        return;
    };
    let planted = planted.into_inner();
    let name = format!("#(touch {})", planted.display());
    let q = m.ask("PLANTED");
    assert!(q.contains(&name), "{q}");
    m.out.press_when("lab:0", "Keep it there", &["m"]);
    m.shows("moved here, in infra");
    let tabs = m.here(&[
        "list-panes",
        "-a",
        "-F",
        "#{window_name}|#{@claude_session}",
    ]);
    assert!(tabs.lines().any(|l| l == format!("{name}|{ID}")), "{tabs}");
    assert!(!planted.exists(), "the name ran");
}

/// Before the yes the question says how many commands of its Claude still run there and that they end with it, and Enter still keeps:
/// nothing ended, nothing opened. Its own `sleep`, in Claude's process group as an MCP server is, is not counted. Negative: the same without
/// such commands says that none runs (a count of every child is red at both).
#[test]
fn the_question_says_how_many_background_commands_end() {
    let Some(m) = moving("mvworks", "idle", 2, &|_| String::new(), &|_| {
        "dbx".to_owned()
    }) else {
        return;
    };
    let q = m.ask("dbx");
    assert!(
        q.contains("2 commands of its Claude still run on host-b and end with it"),
        "{q}"
    );
    m.out.press_when("lab:0", "Keep it there", &["Enter"]);
    m.out
        .wait(&["capture-pane", "-p", "-t", "lab:0"], daneel_lab::no_popup);
    assert!(!exists(&m.ended), "Enter ended it");
    assert!(m.there().lines().any(|l| l == "dbx|0"), "{}", m.there());
    let Some(m) = moving("mvnone", "idle", 0, &|_| String::new(), &|_| {
        "dbx".to_owned()
    }) else {
        return;
    };
    let q = m.ask("dbx");
    assert!(
        q.contains("No command of its Claude still runs on host-b"),
        "{q}"
    );
}

/// A command that starts there between the question and the yes: the person said yes to two, so nothing ends and nothing opens, and the outcome
/// says what may be starting them and what to do. Negative, a mutant: the client not passing the question's list on (`Real::end`) ends it.
#[test]
fn a_command_that_starts_after_the_question_ends_nothing() {
    let Some(m) = moving("mvmore", "idle", 2, &|_| String::new(), &|_| {
        "dbx".to_owned()
    }) else {
        return;
    };
    let q = m.ask("dbx");
    assert!(q.contains("2 commands of its Claude still run"), "{q}");
    let more = m.lab.h.path("more");
    std::fs::write(&more, "").expect("write");
    daneel_lab::until(
        "one more command there",
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            if more.exists() {
                Err("not yet".to_owned())
            } else {
                Ok(())
            }
        },
    );
    m.out.press_when("lab:0", "Keep it there", &["m"]);
    m.shows("not moved · panel N: why");
    let t = m.missed("something new seems to run on host-b since the question");
    assert!(
        t.contains("wait until it has finished, then Move again"),
        "{t}"
    );
    assert!(!exists(&m.ended), "the stand-in was ended");
    assert!(!exists(&m.seen), "a tab opened here");
    assert!(m.there().lines().any(|l| l == "dbx|0"), "{}", m.there());
}

/// The connection lost once the end was asked there (the stand-in's TERM ends the call to the agent, both ends of it): the outcome is short on
/// the screen, and the whole of it, with how to go on, is in the panel's missed list, in words that do not claim that Claude ended.
#[test]
fn a_lost_connection_is_said_short_and_read_whole_in_the_panel() {
    let Some(m) = moving(
        "mvlost",
        "idle",
        0,
        // only this move's call: its nonce is on the pane, and no other command line has it after end-agent
        &|h| {
            format!(
                "n=$(\"{}\" -S \"{}\" show-options -pqv -t \"$TMUX_PANE\" @daneel_moving); n=${{n%%:*}}; [ -z \"$n\" ] || pkill -9 -f \"end-agent.*$n\";",
                tmux_bin().display(),
                h.path("host-b/tmux").display()
            )
        },
        &|_| "dbx".to_owned(),
    ) else {
        return;
    };
    m.ask("dbx");
    m.out.press_when("lab:0", "Keep it there", &["m"]);
    m.shows("nothing opened here · panel N: why");
    assert!(!exists(&m.seen), "a tab opened here");
    let t = m.missed("may or may not have ended there");
    assert!(
        t.contains("nothing was opened here; it can go on on host-b with `claude --resume"),
        "{t}"
    );
    assert!(t.contains(ID), "{t}");
    // the lost answer holds host-b's pane (audit of the hold, M2): its window is there, the mark gone, remain-on-exit kept on and the pane's
    // own beside it (the lab's default: unset, `-`), so that its Claude, should it end later, leaves the pane and its text
    let held = m.lab.h.tmux(
        "host-b",
        &[
            "list-panes",
            "-a",
            "-F",
            "#{window_name}|#{@daneel_moving}|#{remain-on-exit}|#{@daneel_hold_exit}",
        ],
    );
    assert!(held.lines().any(|l| l == "dbx||on|-"), "{held}");
}
