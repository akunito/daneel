//! The menus' commands, run: every daneel command a menu item holds goes to the real binary, and its parser must take it.
//! Found 2026-12-14: an item ran `daneel fix --popup @N`, the parser refused `--popup`, and every test that compared the item's text stayed green.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_client::Stale;
use daneel_client::menu::{self, Entry, HostState, Menu, Reach};
use daneel_client::panel::{Health, HostPanes, PaneRow};
use daneel_core::state::{AgentState, Block};
use daneel_lab::{LabRoot, lab_env};
use std::collections::BTreeSet;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PROGRAM: &str = "/bin/DANEEL";
const CLIENT: &str = "client-1";
const PID: &str = "4242";
const HOSTS: [&str; 5] = ["host-a", "host-b", "host-c", "host-d", "host-e"];

/// The bar's panel popup as bar.nix writes it (two sizes, `@ARGS@` after the subcommand), and the palette's, which is that with `palette`.
const PANEL: &str = concat!(
    r##"if -F "#{e|<|:#{client_width},140}" { run-shell -C "display-popup -E -E -b rounded -w #{?#{e|<|:#{client_width},80},100%,96%} -h 90% -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL panel @ARGS@'" } "##,
    r##"{ run-shell -C "display-popup -E -E -b rounded -w 60% -h 70% -y '##{e|+|:##{popup_height},3}' -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL panel @ARGS@'" }"##
);
const PALETTE: &str = concat!(
    r##"if -F "#{e|<|:#{client_width},140}" { run-shell -C "display-popup -E -E -b rounded -w #{?#{e|<|:#{client_width},80},100%,96%} -h 90% -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL palette'" } "##,
    r##"{ run-shell -C "display-popup -E -E -b rounded -w 60% -h 70% -y '##{e|+|:##{popup_height},3}' -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL palette'" }"##
);

fn pane(n: i64, state: Option<AgentState>, snoozed: i64) -> PaneRow {
    PaneRow {
        claude_session: None,
        degree: daneel_core::state::Degree::None,
        why: daneel_core::state::Why::NoAgent,
        last: None,
        group: None,
        group_said: false,
        roles: Vec::new(),
        usage: daneel_client::panel::Usage::None,
        review: None,
        question: None,
        session: "s".into(),
        window: n,
        pane_id: n,
        window_name: "w".into(),
        command: "claude".into(),
        state,
        path: "/".into(),
        title: String::new(),
        activity: 0,
        since: 0,
        since_least: false,
        snoozed,
        active: true,
        tab: 1,
    }
}

fn host(name: &str, health: Health, age: Option<u64>, panes: Vec<PaneRow>) -> HostPanes {
    HostPanes {
        name: name.into(),
        health,
        age: age.map(Duration::from_secs),
        server: None,
        panes,
        rejected: 0,
        stale: Stale::DEFAULT,
        asleep_since: None,
        unanswered_since: None,
        down: None,
        missed: Vec::new(),
        ended: Vec::new(),
        ended_since: 0,
        usage: false,
        can_group: None,
        can_group_if: None,
        can_move: None,
        can_close: None,
    }
}

/// host-a is this machine, one host in each of the other states of board 27; `panes` go to host-a and host-b.
fn fleet(a: Vec<PaneRow>, b: Vec<PaneRow>) -> Vec<HostPanes> {
    vec![
        host("host-a", Health::Ok, Some(1), a),
        host("host-b", Health::Ok, Some(1), b),
        host("host-c", Health::Failed("x".into()), Some(5), vec![]),
        host("host-d", Health::Stuck("auth".into()), Some(5), vec![]),
        host("host-e", Health::Failed("x".into()), Some(86_400), vec![]),
    ]
}

fn blocked() -> Option<AgentState> {
    Some(AgentState::Blocked(Block::Question))
}

/// Shell words of a command's arguments: whitespace splits, '…' holds.
fn words(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for c in s.chars() {
        match c {
            '\'' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    assert!(!quoted, "unbalanced quote in {s:?}");
    if any {
        out.push(cur);
    }
    out
}

/// The arguments' text must hold no backslash and no double quote: `words` cannot read them, and a cut at the wrong quote would pass a shortened command.
fn plain(args: &str, whole: &str) {
    assert!(
        !args.contains(['\\', '"']),
        "an escaped or double quote in the arguments {args:?} of {whole:?}: the extraction cannot read it"
    );
}

/// What may follow the cut: the redirect, or the closing quote of the run-shell string or of a word in it (then that string's own, a space and `}`, `;` or the end of the line), or the
/// closing `'` of a quoted program. A cut at an escaped quote inside the arguments (`alias \"x y\"`) is none of these, and would pass a shortened command.
fn terminated(rest: &str, whole: &str) {
    let ok = rest.starts_with(" >/dev/null")
        || rest
            .strip_prefix("\\\"")
            .or_else(|| rest.strip_prefix('"'))
            .is_some_and(|a| {
                a.is_empty() || a.starts_with([';', '"', '\n', '\r']) || a.starts_with(" }")
            })
        || rest
            .strip_prefix('\'')
            .is_some_and(|a| a.is_empty() || a.starts_with([' ', ';', '\n', '\r', '"', '\\']));
    assert!(
        ok,
        "the arguments of {whole:?} end at {rest:?}: the extraction cannot read it"
    );
}

/// What tmux would have made of the arguments: `##` is `#`, and the formats the menus use.
fn expanded(args: &str) -> String {
    let s = args
        .replace("##", "#")
        .replace("#{client_name}", CLIENT)
        .replace("#{client_pid}", PID);
    assert!(
        !s.contains("#{") && !s.contains("@ARGS@"),
        "a format this test does not know in {args:?}"
    );
    s
}

/// Every argument list that follows this daneel in an item's command: up to the redirect or the closing quote of the string it is in
/// (line.rs), or, in the bar's own popup commands, inside `'PROGRAM args'` up to that quote.
fn invocations(run: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let mut rest = run;
    while let Some(at) = rest.find(PROGRAM) {
        let quoted = rest[..at].ends_with('\'');
        rest = &rest[at + PROGRAM.len()..];
        let (tail, close): (&str, &[&str]) = match rest.strip_prefix('\'') {
            None if quoted => (rest, &["'"]),
            t => (t.unwrap_or(rest), &[" >/dev/null", "\\\"", "\""]),
        };
        let end = close.iter().filter_map(|c| tail.find(c)).min();
        let end = end.unwrap_or_else(|| panic!("no end of the arguments in {run:?}"));
        plain(&tail[..end], run);
        terminated(&tail[end..], run);
        found.push(words(&expanded(&tail[..end])));
    }
    found
}

struct Lab {
    root: LabRoot,
}

impl Lab {
    fn new(test: &str) -> Self {
        let root = LabRoot::new(test);
        let hosts = HOSTS
            .iter()
            .map(|h| format!("\"{h}\":{{}}"))
            .collect::<Vec<_>>()
            .join(",");
        let dir = root.path().join("home/.config/daneel");
        std::fs::create_dir_all(&dir).expect("mkdir");
        // ssh.program: a host that does not answer, at once
        std::fs::write(
            dir.join("config.json"),
            format!(
                r#"{{"hosts":{{{hosts}}},"self":{{"name":"host-a"}},"ssh":{{"program":"/bin/false"}}}}"#
            ),
        )
        .expect("write");
        std::fs::create_dir_all(root.path().join("tmux-tmp")).expect("mkdir");
        Lab { root }
    }

    /// Why the parser refused it, if it did. A runtime failure (no service, a host that does not answer) is not a refusal.
    fn refusal(&self, args: &[String]) -> Option<String> {
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        lab_env(&mut c, self.root.path())
            .args(args)
            // No tmux server can be named by this: it looks only in a directory that has none (transport socket())
            .env("TMUX_TMPDIR", self.root.path().join("tmux-tmp"))
            .env("XDG_RUNTIME_DIR", self.root.path().join("run"))
            .env("DANEEL_CLIENT", CLIENT)
            .env("DANEEL_PROMPTED", PID)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = c.spawn().expect("spawn daneel");
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().expect("wait") {
                break s;
            }
            if start.elapsed() > Duration::from_secs(30) {
                let _ = child.kill();
                let _ = child.wait();
                return Some(format!("{args:?} did not end within 30 s"));
            }
            std::thread::sleep(Duration::from_millis(5)); // sleep: polling a child with try_wait for its 30 s limit
        };
        let mut err = String::new();
        std::io::Read::read_to_string(&mut child.stderr.take().expect("stderr"), &mut err)
            .expect("read");
        judge(args, status, &err)
    }
}

/// Exit 2 is usage; the runtime failures that also exit 2 in a lab with no tmux server and no service. Each is matched as a whole stderr line.
const RUNTIME: [&str; 3] = [
    "nothing was typed",
    "no client: run it from tmux",
    "that window is gone",
];

/// Why a run counts as the parser refusing the command, if it does. Accepted: exit 0, 1, 3 or 4 (a run that went and failed on its own), and exit 2 only
/// with a known runtime message. Anything else is refused: a panic (101), a signal (no code), an unknown exit code.
fn judge(args: &[String], status: std::process::ExitStatus, err: &str) -> Option<String> {
    let said = [
        "unknown option",
        "unknown command",
        "wrong arguments",
        " goes with ",
    ];
    let known = match status.code() {
        Some(0 | 1 | 3 | 4) => true,
        Some(2) => err.lines().any(|l| {
            l.strip_prefix("daneel: ")
                .is_some_and(|m| RUNTIME.contains(&m))
        }),
        _ => false,
    };
    if !known || said.iter().any(|s| err.contains(s)) {
        return Some(format!("{args:?}: {status}: {}", err.trim()));
    }
    None
}

/// What a builder's menus ran: its items, the items that run something, the invocations, and the refusals.
struct Covered {
    builder: &'static str,
    items: usize,
    greyed: usize,
    runs: usize,
    invocations: BTreeSet<Vec<String>>,
}

fn walk(builder: &'static str, menus: &[Menu]) -> Covered {
    let mut c = Covered {
        builder,
        items: 0,
        greyed: 0,
        runs: 0,
        invocations: BTreeSet::new(),
    };
    for m in menus {
        for e in &m.entries {
            let Entry::Item {
                label, run, grey, ..
            } = e
            else {
                continue;
            };
            c.items += 1;
            if *grey {
                assert!(
                    run.as_str().is_empty(),
                    "a greyed item runs nothing: {label}"
                );
                c.greyed += 1;
                continue;
            }
            let run = run.as_str();
            let got = invocations(run);
            assert!(
                !got.is_empty(),
                "{builder}: {label:?} holds no daneel: {run}"
            );
            c.runs += 1;
            c.invocations.extend(got);
        }
    }
    c
}

fn reach() -> Reach<'static> {
    Reach {
        panel: PANEL,
        palette: PALETTE,
        program: PROGRAM,
    }
}

fn menus_of_every_builder() -> Vec<(&'static str, Vec<Menu>)> {
    let r = reach();
    let own = Some("host-a");
    let all = |h: &[HostPanes], hidden: bool| -> Vec<Menu> {
        h.iter()
            .enumerate()
            .map(|(i, p)| {
                menu::host(
                    p,
                    menu::state_of(p, own),
                    i + 1,
                    &format!("{} alias", p.name),
                    hidden,
                    None,
                    &r,
                )
            })
            .collect()
    };
    let nothing = fleet(vec![pane(1, Some(AgentState::Idle), 0)], vec![]);
    let asks = fleet(vec![pane(1, blocked(), 0)], vec![pane(2, blocked(), 0)]);
    let snoozed = fleet(vec![pane(1, blocked(), 99)], vec![]);
    let done_here = fleet(vec![pane(1, Some(AgentState::Done), 0)], vec![]);
    let done_else = fleet(vec![], vec![pane(1, Some(AgentState::Done), 0)]);
    let errors = fleet(vec![pane(1, Some(AgentState::Error), 0)], vec![]);
    let busy = fleet(
        vec![pane(1, Some(AgentState::Working), 0)],
        vec![pane(2, None, 0)],
    );
    let fleets = [
        &nothing, &asks, &snoozed, &done_here, &done_else, &errors, &busy,
    ];
    vec![
        (
            "counts",
            fleets.iter().map(|f| menu::counts(f, &r)).collect(),
        ),
        // an empty bar
        (
            "counts (no hosts)",
            vec![menu::counts(&asks, &r), menu::counts(&[], &r)],
        ),
        (
            "export",
            vec![
                menu::export("host-b", "w", "@3", "/x", &r),
                menu::export("host-a", "a#b", "@1", "/x", &r),
            ],
        ),
        ("host", all(&asks, false)),
        ("host (hidden)", all(&asks, true)),
        (
            "bar",
            vec![
                menu::bar(&asks, own, &r),
                menu::bar(&asks, None, &r),
                menu::bar(&[], None, &r),
            ],
        ),
        ("remote", remote_menus(&r)),
        (
            "remote-bar",
            ["all", "chosen", "off"]
                .map(|show| menu::remote_bar("host-b", "bee", show, &r))
                .into(),
        ),
    ]
}

/// A remote pill's menus (menu.rs `remote`): host-b's session 2 asking, snoozed, and on a machine that does not answer; with a view of it
/// open here, to type into or not.
fn remote_menus(r: &Reach) -> Vec<Menu> {
    let rec = daneel_client::remote::Record {
        id: 3,
        host: "host-b",
        server: "100-200",
        pane: 2,
        group: None,
        reached: true,
    };
    let far = |view| menu::Far {
        record: &rec,
        label: "bee",
        streamed: false,
        view,
        snooze_minutes: 15,
        x: "17",
        columns: 120,
        out: None,
        close_out: None,
    };
    // a server that answers: Open, View only and Peek run (without one they are dim and run nothing)
    let mut asks = fleet(vec![], vec![pane(2, blocked(), 0)]);
    let mut snoozed = fleet(vec![], vec![pane(2, blocked(), 99)]);
    for f in [&mut asks, &mut snoozed] {
        f[1].server = Some(daneel_client::panel::ServerId {
            pid: 100,
            start_time: 200,
        });
    }
    let down = host(
        "host-b",
        Health::Failed("x".into()),
        Some(5),
        vec![pane(2, blocked(), 0)],
    );
    vec![
        menu::remote(&far(None), &asks[1], HostState::Online, r),
        menu::remote(&far(Some(false)), &snoozed[1], HostState::Online, r),
        menu::remote(&far(Some(true)), &asks[1], HostState::Online, r),
        menu::remote(&far(None), &down, HostState::Reconnecting, r),
    ]
}

#[test]
fn every_command_a_menu_holds_is_taken_by_the_parser() {
    let lab = Lab::new("menus");
    let mut refused = Vec::new();
    let mut seen: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut total = (0, 0);
    for (name, menus) in menus_of_every_builder() {
        let c = walk(name, &menus);
        eprintln!(
            "{}: {} menus, {} items ({} greyed), {} that run, {} distinct invocations",
            c.builder,
            menus.len(),
            c.items,
            c.greyed,
            c.runs,
            c.invocations.len()
        );
        assert!(
            c.runs > 0 && !c.invocations.is_empty(),
            "{name} runs nothing"
        );
        total = (total.0 + c.runs, total.1 + c.invocations.len());
        for argv in c.invocations {
            if seen.insert(argv.clone()) {
                refused.extend(lab.refusal(&argv));
            }
        }
    }
    eprintln!(
        "{} items ran, {} distinct commands tried",
        total.0,
        seen.len()
    );
    assert!(
        refused.is_empty(),
        "the parser refuses:\n{}",
        refused.join("\n")
    );
    // the subcommands the menus are known to use: the extraction must have found each
    for verb in [
        "panel", "palette", "next", "back", "seen", "snooze", "unsnooze", "export", "connect",
        "doctor", "alias", "hide", "show", "fix", "new", "bar", "menu", "peek",
    ] {
        assert!(
            seen.iter().any(|a| a[0] == verb),
            "no menu item ran `{verb}`"
        );
    }
}

/// The checker can fail: an item that nothing in the parser takes.
#[test]
fn the_checker_catches_a_refused_command() {
    let lab = Lab::new("menus-neg");
    let item = "run-shell -b \"DANEEL_CLIENT='#{client_name}' '/bin/DANEEL' fix --nonsense @1 >/dev/null 2>&1 || :\"";
    let got = invocations(item);
    assert_eq!(got, vec![vec!["fix", "--nonsense", "@1"]]);
    let why = lab.refusal(&got[0]).expect("refused");
    assert!(why.contains("unknown option"), "{why}");
    let popup = "display-popup -E 'DANEEL fix --popup @1'";
    assert!(
        invocations(popup).is_empty(),
        "text without the program is not an invocation"
    );
    let bad =
        "run-shell -C \"display-popup -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL nonsense'\"";
    let why = lab.refusal(&invocations(bad)[0]).expect("refused");
    assert!(why.contains("unknown command"), "{why}");
    // and the real ones pass
    assert_eq!(lab.refusal(&["next".to_owned()]), None);
    assert_eq!(
        HostState::Here,
        menu::state_of(&fleet(vec![], vec![])[0], Some("host-a"))
    );
}

/// Where the Nix side's configuration is (the flake's `packages.tmux-conf`); the gate always sets DANEEL_REQUIRE_TMUX_CONF.
const CONF_VAR: &str = "DANEEL_TMUX_CONF";

/// Every daneel path as the configuration writes it: `/nix/store/…/bin/daneel` followed by a space or a quote (`/bin/daneel-save-probe` and `daneel-away` are other programs).
fn conf_programs(text: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("/bin/daneel") {
        let end = from + at + "/bin/daneel".len();
        from = end;
        if !text[end..].starts_with([' ', '\'']) {
            continue;
        }
        if let Some(start) = text[..end].rfind("/nix/store/")
            && !text[start..end].contains(char::is_whitespace)
            && !text[start..end].contains('\'')
        {
            out.insert(&text[start..end]);
        }
    }
    out
}

/// The one daneel path of a configuration; more than one would mean the invocations of the others go unchecked.
fn conf_program(text: &str) -> &str {
    let all = conf_programs(text);
    assert!(
        all.len() == 1,
        "{} daneel paths in the configuration, not one: {all:?}",
        all.len()
    );
    all.into_iter().next().expect("one")
}

/// Splits at the commas outside `#{…}`.
fn top_commas(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut from) = (Vec::new(), 0usize, 0);
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[from..]);
    out
}

/// A tmux format's value in this test: the name after the modifiers (`s/^h//:mouse_status_range` is the range with its `h` cut).
fn format_value(inner: &str) -> &'static str {
    let name = inner.rsplit(':').next().unwrap_or(inner);
    match (inner, name) {
        (_, "client_name") => CLIENT,
        (_, "client_pid") => PID,
        (_, "pane_id") => "%3",
        (_, "window_id" | "DANEEL_TAB") => "@7",
        (_, "window_index") => "2",
        (_, "mouse_x" | "mouse_y") => "17",
        (_, "session_id") => "$1",
        (i, "mouse_status_range") if i.starts_with("s/^h//") => "2",
        // a remote pill's I (bar.nix rightRelease, remote.rs)
        (i, "mouse_status_range") if i.starts_with("s/^o//") => "0",
        // bar.nix viewOfTab: the view's pane of the tab (R1b's Close view)
        (i, _) if i.starts_with("s| .*||:#{W:") => "%3",
        (_, "mouse_status_range") => "h2",
        _ => panic!("a format this test does not know: #{{{inner}}}"),
    }
}

/// Every text a tmux format can come to: `#{?cond,a,b}` is each of its branches, any other `#{name}` its value here.
fn format_variants(s: &str) -> Vec<String> {
    let Some(at) = s.find("#{") else {
        return vec![s.to_owned()];
    };
    let (mut depth, mut close) = (0usize, None);
    for (i, c) in s[at + 1..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at + 1 + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close.unwrap_or_else(|| panic!("unbalanced #{{ in {s:?}"));
    let inner = &s[at + 2..close];
    let alts: Vec<String> = match inner.strip_prefix('?') {
        Some(cond) => top_commas(cond)[1..]
            .iter()
            .flat_map(|a| format_variants(a))
            .collect(),
        None => vec![format_value(inner).to_owned()],
    };
    let rests = format_variants(&s[close + 1..]);
    let mut out = Vec::new();
    for a in &alts {
        for r in &rests {
            out.push(format!("{}{a}{r}", &s[..at]));
        }
    }
    out
}

/// The argument lists of every invocation of `program` in a tmux configuration. An unquoted program ends its arguments at the redirect or the closing quote of the run-shell string; one inside `'…'` at that quote.
fn conf_invocations(text: &str, program: &str) -> BTreeSet<Vec<String>> {
    let mut found = BTreeSet::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(program) {
        let start = from + at;
        let after = start + program.len();
        from = after;
        let tail = &text[after..];
        // `/bin/daneel-away`, `/bin/daneel-save-probe`: another program
        if !tail.starts_with([' ', '\'']) {
            continue;
        }
        let quoted_before = text[..start].ends_with('\'');
        let (args, close): (&str, &[&str]) = match tail.strip_prefix('\'') {
            Some(t) if quoted_before => (t, &[" >/dev/null", "\\\"", "\""]),
            _ if quoted_before => (tail, &["'"]),
            _ => (tail, &[" >/dev/null", "\\\"", "\""]),
        };
        let end = close
            .iter()
            .filter_map(|c| args.find(c))
            .min()
            .unwrap_or_else(|| panic!("no end of the arguments in {:?}", &text[start..]));
        plain(&args[..end], &text[start..]);
        terminated(&args[end..], &text[start..]);
        for v in format_variants(&args[..end].replace("##", "#").replace("@ARGS@", "asks")) {
            let argv = words(&v);
            assert!(!argv.is_empty(), "a bare program in {:?}", &text[start..]);
            found.insert(argv);
        }
    }
    found
}

#[test]
fn the_nix_menus_run_through_the_parser() {
    let Some(path) = std::env::var_os(CONF_VAR) else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "{CONF_VAR} is not set"
        );
        eprintln!("skipped: {CONF_VAR} is not set (the flake's packages.tmux-conf)");
        return;
    };
    let text = std::fs::read_to_string(&path).expect("read the configuration");
    let program = conf_program(&text);
    let found = conf_invocations(&text, program);
    eprintln!("{} distinct invocations of {program}", found.len());
    assert!(found.len() >= 20, "only {} invocations found", found.len());
    let lab = Lab::new("menus-nix");
    // `@daneel_group_cmd` is `group` alone: the binding that runs it says the verb, here as its click on a group's name does
    let fold: Vec<String> = ["group", "fold-at", "1", "$0"].map(str::to_owned).into();
    let drop: Vec<String> = ["group", "drop", "@1", "$0", "=@2"]
        .map(str::to_owned)
        .into();
    let leave: Vec<String> = ["group", "drop", "@1", "$0", "none"]
        .map(str::to_owned)
        .into();
    let alone = ["group".to_owned()];
    // `@daneel_select_cmd` likewise: its clicks say `one` or `range` (nix/tmux/select.nix)
    let choose = ["select".to_owned()];
    let clicks: [Vec<String>; 2] = ["one", "range"].map(|how| {
        ["select", how, "/dev/pts/0", "$0", "window", "@1"]
            .map(str::to_owned)
            .into()
    });
    // `@daneel_barmenu_cmd` too: the right clicks say `tabs` or `group`, the tab menu `add-menu` or `out`
    let menus = ["bar-menu".to_owned()];
    let opens: [Vec<String>; 6] = [
        &["tabs", "$0", "@1", "7"][..],
        &["group", "$0", "g1", "7"],
        // the tab menu's two
        &["add-menu", "$0", "W", "$0:@1"],
        &["out", "$0:@1"],
        // a remote pill's drop (drag.nix farDrop): on a group's name, and anywhere else
        &["far-drop", "$0", "0", "g1"],
        &["far-drop", "$0", "0", "none"],
    ]
    .map(|words| {
        [&["bar-menu"][..], words]
            .concat()
            .into_iter()
            .map(str::to_owned)
            .collect()
    });
    // `@daneel_open_cmd` is `bar open`, the remote pill's number after it (bar.nix openClick)
    let open_cmd = ["bar".to_owned(), "open".to_owned()];
    let open: Vec<String> = ["bar", "open", "0"].map(str::to_owned).into();
    // `@daneel_menu_cmd` is `menu`, for the remote pill's right click (bar.nix remoteMenu)
    let menu_cmd = ["menu".to_owned()];
    let remote: Vec<String> = ["menu", "remote", "0", "7"].map(str::to_owned).into();
    let refused: Vec<String> = found
        .iter()
        .filter(|a| {
            a[..] != alone[..]
                && a[..] != choose[..]
                && a[..] != menus[..]
                && a[..] != open_cmd[..]
                && a[..] != menu_cmd[..]
        })
        .chain([&fold, &drop, &leave, &open, &remote])
        .chain(&clicks)
        .chain(&opens)
        .filter_map(|a| lab.refusal(a))
        .collect();
    assert!(
        text.contains("#{@daneel_group_cmd} fold-at "),
        "the click on a group's name runs another verb"
    );
    assert!(
        text.contains("#{@daneel_group_cmd} drop "),
        "the drag's finish runs another verb"
    );
    assert!(
        text.contains("#{@daneel_select_cmd} #{?"),
        "the choosing click runs another verb"
    );
    assert!(
        text.contains("#{@daneel_open_cmd} "),
        "the remote pill's press runs another verb"
    );
    assert!(
        text.contains("#{@daneel_menu_cmd} remote "),
        "the remote pill's right click runs another verb"
    );
    for what in ["tabs", "group", "add-menu", "out", "far-drop"] {
        assert!(
            text.contains(&format!("#{{@daneel_barmenu_cmd}} {what} ")),
            "no right click opens the {what} menu"
        );
    }
    assert!(
        refused.is_empty(),
        "the parser refuses:\n{}",
        refused.join("\n")
    );
    let verbs: BTreeSet<&str> = found.iter().map(|a| a[0].as_str()).collect();
    eprintln!("subcommands: {verbs:?}");
    eprintln!("{found:?}");
    for verb in [
        "menu",
        "panel",
        "palette",
        "next",
        "back",
        "rename",
        "seen",
        "snooze",
        "unsnooze",
        "toast",
        "close-view",
        "view-mode",
    ] {
        assert!(verbs.contains(verb), "no invocation of `{verb}` found");
    }
    // `menu remote` runs by `@daneel_menu_cmd` (checked above, as `remote`), not by the program's path
    for sub in ["export", "tab-host", "counts", "host", "bar"] {
        assert!(
            found
                .iter()
                .any(|a| a[0] == "menu" && a.get(1).is_some_and(|s| s == sub)),
            "no `menu {sub}` found"
        );
    }
}

/// The Nix check can fail: a made-up subcommand in a configuration line is found, and the parser refuses it.
#[test]
fn the_nix_check_catches_a_refused_command() {
    let program = "/nix/store/aaaa-daneel-full-0.0.0/bin/daneel";
    let text = format!(
        "bind x {{ run-shell -b \"DANEEL_CLIENT='#{{client_name}}' {program} frobnicate #{{pane_id}} >/dev/null 2>&1 || :\" }}\nset -g y '{program}-away out'\n"
    );
    assert_eq!(conf_program(&text), program);
    let found = conf_invocations(&text, program);
    assert_eq!(
        found.into_iter().collect::<Vec<_>>(),
        vec![vec!["frobnicate".to_owned(), "%3".to_owned()]]
    );
    let lab = Lab::new("menus-nix-neg");
    let why = lab
        .refusal(&["frobnicate".to_owned(), "%3".to_owned()])
        .expect("refused");
    assert!(why.contains("unknown command"), "{why}");
    let two =
        format!("x \"{program} #{{?#{{==:a,b}},unsnooze,snooze}} #{{DANEEL_TAB}} >/dev/null\"");
    let got: Vec<_> = conf_invocations(&two, program).into_iter().collect();
    assert_eq!(got, vec![vec!["snooze", "@7"], vec!["unsnooze", "@7"]]);
}

/// What counts as a refusal, on synthetic results: a crash (panic exit 101, a signal) is one, an unknown exit code is one, a runtime exit 2 is not, and the message is a whole line.
#[test]
fn the_judge_refuses_what_is_not_a_known_outcome() {
    use std::os::unix::process::ExitStatusExt;
    let a = ["x".to_owned()];
    let exit = |c: i32| std::process::ExitStatus::from_raw(c << 8);
    for c in [0, 1, 3, 4] {
        assert_eq!(judge(&a, exit(c), ""), None, "exit {c}");
    }
    for c in [5, 101, 127] {
        assert!(judge(&a, exit(c), "").is_some(), "exit {c} accepted");
    }
    let killed = std::process::ExitStatus::from_raw(9);
    assert!(judge(&a, killed, "").is_some(), "a signal accepted");
    assert!(judge(&a, exit(2), "daneel: usage").is_some());
    for m in RUNTIME {
        assert_eq!(judge(&a, exit(2), &format!("daneel: {m}\n")), None, "{m}");
        assert!(
            judge(&a, exit(2), &format!("daneel: x {m}\n")).is_some(),
            "a substring of a line: {m}"
        );
        assert!(
            judge(&a, exit(2), &format!("daneel: {m} later\n")).is_some(),
            "a prefix of a line: {m}"
        );
        assert!(judge(&a, exit(1), &format!("daneel: unknown option {m}\n")).is_some());
    }
}

/// The real binary: a refused word is refused, and the runtime exception of a lab with no tmux server passes.
#[test]
fn the_runtime_exception_is_the_exact_message() {
    let lab = Lab::new("menus-runtime");
    let run = |a: &[&str]| lab.refusal(&a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
    assert!(run(&["panel", "bogus"]).is_some(), "panel bogus passed");
    assert_eq!(run(&["seen", "@7"]), None);
}

#[test]
#[should_panic(expected = "the extraction cannot read it")]
fn an_escaped_quote_in_an_invocation_is_refused_loudly() {
    let _ = invocations("run-shell \"'/bin/DANEEL' fix 'a\\'b' @1 >/dev/null\"");
}

#[test]
#[should_panic(expected = "the extraction cannot read it")]
fn a_double_quote_in_a_configuration_invocation_is_refused_loudly() {
    let p = "/nix/store/aaaa-daneel/bin/daneel";
    let _ = conf_invocations(&format!("x '{p} fix \"a b\"'"), p);
}

#[test]
#[should_panic(expected = "not one")]
fn two_daneel_paths_in_a_configuration_are_refused() {
    let _ = conf_program("a /nix/store/aaaa-d/bin/daneel x\nb /nix/store/bbbb-d/bin/daneel y");
}

#[test]
fn every_daneel_path_is_found() {
    let t = "a '/nix/store/aaaa-d/bin/daneel' x /nix/store/aaaa-d/bin/daneel y /nix/store/aaaa-d/bin/daneel-away /bin/daneel-save-probe";
    assert_eq!(
        conf_programs(t).into_iter().collect::<Vec<_>>(),
        vec!["/nix/store/aaaa-d/bin/daneel"]
    );
}

#[test]
#[should_panic(expected = "the extraction cannot read it")]
fn a_cut_at_an_escaped_quote_is_refused_loudly() {
    let _ = invocations("run-shell \"'/bin/DANEEL' alias \\\"x y\\\" >/dev/null\"");
}

#[test]
#[should_panic(expected = "the extraction cannot read it")]
fn a_cut_at_an_escaped_quote_in_a_configuration_is_refused_loudly() {
    let p = "/nix/store/aaaa-daneel/bin/daneel";
    let _ = conf_invocations(&format!("x \"{p} alias \\\"x y\\\" >/dev/null\""), p);
}

/// What tmux makes of the name of a pane-menu item in the Nix configuration, for the only pane of its window (`-` first: greyed).
fn pane_item_in_one_pane(conf: &str, label: &str, view_tab: bool) -> String {
    // the name runs on past the label to its closing quote: a greyed item says why after it (Panel release check F5)
    let at = conf
        .find(&format!("}}{label}"))
        .map(|i| i + 1)
        .or_else(|| conf.find(&format!("\"{label}")).map(|i| i + 1))
        .unwrap_or_else(|| panic!("no pane menu item {label}"));
    let start = conf[..at].rfind('"').expect("its opening quote");
    let end = at + conf[at..].find('"').expect("its closing quote");
    let name = &conf[start + 1..end];
    let s = daneel_lab::Server::start("menus-pane");
    s.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    if view_tab {
        daneel_lab::view_tab(|a| s.ok(a), "lab:0", "host-b/1-1/7");
    }
    s.ok(&["display-message", "-p", "-t", "lab:0.0", name])
        .trim_end()
        .to_owned()
}

/// Panel release check F2 (audit): one list of the programs that are an agent by name: the panel's (AGENT_COMMANDS), the bar's `agent`
/// glob, the title daneel-agent gives a view (VIEW_TITLE) and the agent's paste: a codex pane was a row in the panel and no agent on
/// the bar.
#[test]
fn one_list_of_agent_programs() {
    let list = daneel_client::panel::AGENT_COMMANDS;
    let agent = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../agent/daneel-agent"
    ))
    .expect("read the agent");
    let view = format!(
        "#{{?#{{m/r:^({})$,#{{pane_current_command}}}}",
        list.join("|")
    );
    assert!(agent.contains(&view), "VIEW_TITLE is not {view}");
    // paste's check names the same programs, in the agent and in own::paste: the agents by name, and bwrap (which runs anything) only with
    // a conversation id
    let by_name: Vec<&str> = list.iter().copied().filter(|p| *p != "bwrap").collect();
    assert_eq!(by_name.len() + 1, list.len(), "bwrap is on the list");
    let own = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/daneel-client/src/own.rs"
    ))
    .expect("read own.rs");
    let bwrap = "#{&&:#{==:#{pane_current_command},bwrap},#{||:#{!=:#{@claude_session},},#{!=:#{@opencode_session},}}}";
    for (name, text, dollar) in [("the agent", &agent, "\\$"), ("own::paste", &own, "$")] {
        let paste = format!(
            "#{{||:#{{m/r:^({}){dollar},#{{pane_current_command}}}},{bwrap}}}",
            by_name.join("|")
        );
        assert!(text.contains(&paste), "{name}'s paste check is not {paste}");
    }
    let names = list.join(" | ");
    assert!(
        agent.contains(&format!("\t\t{names})\n")),
        "paste's answer does not name {names}"
    );
    let Some(path) = std::env::var_os(CONF_VAR) else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "{CONF_VAR} is not set"
        );
        eprintln!("skipped: {CONF_VAR} is not set (the flake's packages.tmux-conf)");
        return;
    };
    let conf = std::fs::read_to_string(&path).expect("read the configuration");
    let bar = format!("#{{m:*:#{{pane_current_command}}:*,:{}:}}", list.join(":"));
    assert!(conf.contains(&bar), "the bar's agent is not {bar}");
}

/// Panel release check F8: a window's name as its tab shows it (own.rs SHOWN_NAME, for the Export submenu's title): of a view's, the other
/// machine's, from the title its agent gives the view's pane, as bar.nix's shows and viewName read it; of any other, its own; of a view whose
/// title is not its agent's yet, its own too.
#[test]
fn a_view_is_named_as_its_tab_shows_it() {
    if !daneel_lab::tmux_present() {
        return;
    }
    let s = daneel_lab::Server::start("menus-shown");
    s.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    s.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:1",
        "-n",
        "mine",
        "exec sleep 1000",
    ]);
    daneel_lab::view_tab(|a| s.ok(a), "lab:0", "host-b/1-1/7");
    let shown = |t: &str| {
        s.ok(&[
            "display-message",
            "-p",
            "-t",
            t,
            daneel_client::own::SHOWN_NAME,
        ])
        .trim_end()
        .to_owned()
    };
    s.ok(&["rename-window", "-t", "lab:0", "host-b"]);
    assert_eq!(shown("lab:0"), "host-b", "no title of its agent yet");
    s.ok(&["select-pane", "-t", "lab:0", "-T", "done|review|6 /srv"]);
    assert_eq!(shown("lab:0"), "review");
    s.ok(&["select-pane", "-t", "lab:0", "-T", "|a b"]);
    assert_eq!(shown("lab:0"), "a b");
    assert_eq!(shown("lab:1"), "mine");
    // a title of that kind on a pane that is no view: its window's own name
    s.ok(&["select-pane", "-t", "lab:1", "-T", "done|review"]);
    assert_eq!(shown("lab:1"), "mine");
}

/// Board 48: under 80 columns a popup takes the whole width; every one of the configuration's says so, or is the one for 140 columns and more.
#[test]
fn every_popup_of_the_configuration_is_full_width_when_narrow() {
    let Some(path) = std::env::var_os(CONF_VAR) else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "{CONF_VAR} is not set"
        );
        eprintln!("skipped: {CONF_VAR} is not set (the flake's packages.tmux-conf)");
        return;
    };
    let conf = std::fs::read_to_string(&path).expect("read the configuration");
    let (mut narrow, mut wide) = (0, 0);
    for popup in conf.split("display-popup ").skip(1) {
        let width = popup.split("-w ").nth(1).unwrap_or(popup);
        if width.starts_with("#{?#{e|<|:#{client_width},80},100%,") {
            narrow += 1;
        } else if !width.starts_with("100% ") {
            // the panel's size for a wide client, in the other branch of a test of 140 columns
            assert!(
                width.starts_with("#{?#{!=:#{DANEEL_PANEL_W},}"),
                "{popup:.200}"
            );
            wide += 1;
        }
    }
    assert!(narrow > 0 && narrow >= wide, "{narrow} narrow, {wide} wide");
}

/// Hand check b5b1d7c N2, as a class: whatever a run-shell of the configuration makes daneel print, and a failure's status, would go over the
/// active pane in view mode: each says nothing and ends well (what there is to say the client hears from daneel).
#[test]
fn every_run_shell_of_the_configuration_is_quiet() {
    let Some(path) = std::env::var_os(CONF_VAR) else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "{CONF_VAR} is not set"
        );
        eprintln!("skipped: {CONF_VAR} is not set (the flake's packages.tmux-conf)");
        return;
    };
    let conf = std::fs::read_to_string(&path).expect("read the configuration");
    let program = conf_program(&conf);
    let (quiet, loud) = run_shells(&conf, program);
    assert!(loud.is_empty(), "{}", loud.join("\n"));
    assert!(quiet >= 5, "only {quiet} found");
    // own::bound's test reads these two as tmux lists them (the palette's keys)
    for verb in ["next", "back"] {
        let line = format!(
            "run-shell -b \"DANEEL_CLIENT='#{{client_name}}' {program} {verb} >/dev/null 2>&1 || :\""
        );
        assert!(conf.contains(&line), "{line}");
    }
    // the check sees each way to be loud (audit of hc5: it looked at `-b ` only)
    for loud in [
        "run-shell \"PROGRAM next\"",
        "run-shell -d 1 -b \"PROGRAM back\"",
        "run-shell -b \"PROGRAM next\"",
        "if-shell \"PROGRAM seen\" { }",
        "if-shell -b 'PROGRAM seen' ''",
        // re-review of R1b: a quote inside the command, before the program; and the aliases
        "if-shell \"x=\\\"1\\\" PROGRAM seen\" ''",
        "if-shell 'x=\"1\" PROGRAM seen' ''",
        "if-shell \\\"x=\\\\\\\"1\\\\\\\" PROGRAM seen\\\" ''",
        "if \"PROGRAM seen\" { }",
        "run \"PROGRAM next\"",
        // the quiet end in a branch, not in the if-shell's own command
        "if-shell \"PROGRAM seen\" { run-shell \"true >/dev/null 2>&1 || :\" }",
    ] {
        let conf = format!("{conf}\nbind x {}\n", loud.replace("PROGRAM", program));
        assert_eq!(run_shells(&conf, program).1.len(), 1, "{loud}");
    }
    // and an if-shell whose own command ends quietly is quiet
    let (before, _) = run_shells(&conf, program);
    let more = format!("{conf}\nif-shell \"{program} seen >/dev/null 2>&1 || :\" \"\"\n");
    assert_eq!(run_shells(&more, program), (before + 1, Vec::new()));
}

/// How many shell lines with the program in them end quietly, and the ones that do not. `-C` is a tmux command, `if-shell -F` a format.
/// The flags and the first argument of a tmux command line, by its own quote: `'` to the next `'`, `"` (or a configuration's `\"`) to the
/// next one not escaped, a bare word to a blank (re-review: a `"` inside the command ended the cut before the program).
fn first_argument(call: &str) -> &str {
    let mut at = 0;
    for w in call.split(' ') {
        if !(w.starts_with('-') || w.parse::<f32>().is_ok() || w.is_empty()) {
            break;
        }
        at += w.len() + 1;
    }
    let rest = &call[at.min(call.len())..];
    let end = if let Some(r) = rest.strip_prefix('\'') {
        r.find('\'').map(|e| e + 2)
    } else if let Some(r) = rest.strip_prefix("\\\"") {
        // `\"` whose backslash is no escaped one: an inner quote is `\\\"` there
        let b = r.as_bytes();
        (1..b.len())
            .find(|&k| b[k] == b'"' && b[k - 1] == b'\\' && (k < 2 || b[k - 2] != b'\\'))
            .map(|e| e + 3)
    } else if let Some(r) = rest.strip_prefix('"') {
        let b = r.as_bytes();
        (0..b.len())
            .find(|&k| b[k] == b'"' && (k == 0 || b[k - 1] != b'\\'))
            .map(|e| e + 2)
    } else {
        rest.find(' ').or(Some(rest.len()))
    };
    &call[..at + end.unwrap_or(rest.len()).min(rest.len())]
}

/// How many shell lines with the program in them end quietly, and the ones that do not. `-C` is a tmux command, `if-shell -F` a format.
/// The aliases too (`run`, `if`), where they stand as a command: at the start, or after a blank, `{` or `;`.
fn run_shells(conf: &str, program: &str) -> (usize, Vec<String>) {
    let (mut quiet, mut loud) = (0, Vec::new());
    for (word, not, run) in [
        ("run-shell ", 'C', true),
        ("if-shell ", 'F', false),
        ("run ", 'C', true),
        ("if ", 'F', false),
    ] {
        for (k, _) in conf.match_indices(word) {
            if k > 0 && !matches!(conf.as_bytes()[k - 1], b' ' | b'{' | b';' | b'\n') {
                continue;
            }
            let call = &conf[k + word.len()..];
            let call = call.lines().next().unwrap_or(call);
            // an if-shell's command is its first argument: what follows on the line is its branches' (R1b: Close view's run-shell came after Kill's
            // if-shell on one line and was read as that if-shell's)
            let call = if run { call } else { first_argument(call) };
            let mut flags = call
                .split(' ')
                .take_while(|w| w.starts_with('-') || w.parse::<f32>().is_ok());
            if flags.any(|w| w.starts_with('-') && w.contains(not)) {
                continue;
            }
            let Some(at) = call.find(program) else {
                continue;
            };
            // An if-shell's too when its command ends so (the prefix keys' apply, bar.nix: an if-shell keeps a load's exit code): what it
            // prints goes nowhere and its status is always 0, so the branch it takes is fixed. Only its first argument counts.
            if call[at..].contains(">/dev/null 2>&1 || :") {
                quiet += 1;
            } else {
                loud.push(call[at..].chars().take(120).collect::<String>());
            }
        }
    }
    (quiet, loud)
}

/// A window of one pane: Split ▸ works (it makes the second), Swap with… has no other pane to swap with; a view tab splits nothing.
#[test]
fn the_pane_menu_splits_a_lone_pane() {
    let Some(path) = std::env::var_os(CONF_VAR) else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "{CONF_VAR} is not set"
        );
        eprintln!("skipped: {CONF_VAR} is not set (the flake's packages.tmux-conf)");
        return;
    };
    let conf = std::fs::read_to_string(&path).expect("read the configuration");
    let bind = conf
        .lines()
        .find(|l| l.contains("MouseDown3Pane") && l.contains("Split ▸"))
        .expect("the pane menu's binding");
    assert!(
        bind.contains(daneel_client::own::VIEW_PANE),
        "pane.nix `view`"
    );
    let shown = daneel_client::own::SHOWN_TARGET;
    assert!(shown.contains(daneel_client::own::VIEW_PANE), "{shown}");
    // The words alone: without a UTF-8 locale (the Nix sandbox) tmux prints _ for ▸ and ….
    let starts = |label: &str, view_tab: bool, want: &str| {
        let is = pane_item_in_one_pane(bind, label, view_tab);
        assert!(is.starts_with(want), "{is:?}, not {want:?}");
    };
    starts("Split ▸", false, "Split");
    starts("Swap with…", false, "-Swap with");
    starts("Split ▸", true, "-Split");
    // and why, after " · " (Panel release check F5); a lit item says nothing more. The words alone, as above: in the sandbox · is _ (20 of 20
    // slowed rounds red on " · one pane")
    let ends = |label: &str, view_tab: bool, want: &str| {
        let is = pane_item_in_one_pane(bind, label, view_tab);
        assert!(is.ends_with(want), "{is:?}, not ending {want:?}");
    };
    ends("Swap with…", false, " one pane");
    ends("Split ▸", true, " a view");
    ends("Swap with…", true, " a view");
    let lit = pane_item_in_one_pane(bind, "Split ▸", false);
    assert!(
        !lit.contains("one pane") && !lit.contains("a view"),
        "{lit:?}"
    );
}
