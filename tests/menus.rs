//! The menus' commands, run: every daneel command a menu item holds goes to the real binary, and its parser must take it.
//! Found 2026-12-14: an item ran `daneel fix --popup @N`, the parser refused `--popup`, and every test that compared the item's text stayed green.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code: a panic is the test failing (Cargo.toml lints).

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
    r##"if -F "#{e|<|:#{client_width},140}" { run-shell -C "display-popup -E -E -b rounded -w 96% -h 90% -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL panel @ARGS@'" } "##,
    r##"{ run-shell -C "display-popup -E -E -b rounded -w 60% -h 70% -y '##{e|+|:##{popup_height},3}' -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL panel @ARGS@'" }"##
);
const PALETTE: &str = concat!(
    r##"if -F "#{e|<|:#{client_width},140}" { run-shell -C "display-popup -E -E -b rounded -w 96% -h 90% -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL palette'" } "##,
    r##"{ run-shell -C "display-popup -E -E -b rounded -w 60% -h 70% -y '##{e|+|:##{popup_height},3}' -e DANEEL_CLIENT=#{client_name} '/bin/DANEEL palette'" }"##
);

fn pane(n: i64, state: Option<AgentState>, snoozed: i64) -> PaneRow {
    PaneRow {
        session: "s".into(),
        window: n,
        pane_id: n,
        window_name: "w".into(),
        command: "claude".into(),
        state,
        path: "/".into(),
        title: String::new(),
        activity: 0,
        snoozed,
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
        down: None,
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

/// Every argument list that follows this daneel in an item's command: after `'PROGRAM'` up to the redirect or the closing quote of
/// the run-shell string, or inside `'PROGRAM args'` up to its closing quote.
fn invocations(run: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let mut rest = run;
    while let Some(at) = rest.find(PROGRAM) {
        rest = &rest[at + PROGRAM.len()..];
        let (tail, close): (&str, &[&str]) = match rest.strip_prefix('\'') {
            Some(t) => (t, &[" >/dev/null", "\\\"", "\""]),
            None => (rest, &["'"]),
        };
        let end = close.iter().filter_map(|c| tail.find(c)).min();
        let end = end.unwrap_or_else(|| panic!("no end of the arguments in {run:?}"));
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
        let said = [
            "unknown option",
            "unknown command",
            "wrong arguments",
            " goes with ",
        ];
        // exit 2 is usage. The one usage error a run has besides a refusal: the prompt's text lives in a tmux server's variable (the lab
        // has none), so `alias` run as the prompt runs it says nothing was typed
        // and the ones of a lab with no tmux server: a window that is not there, no client to act on
        let runtime = ["nothing was typed", "that window is gone", "no client"]
            .iter()
            .any(|r| err.contains(r));
        if (status.code() == Some(2) && !runtime) || said.iter().any(|s| err.contains(s)) {
            return Some(format!(
                "{args:?}: exit {:?}: {}",
                status.code(),
                err.trim()
            ));
        }
        None
    }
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
                assert!(run.is_empty(), "a greyed item runs nothing: {label}");
                c.greyed += 1;
                continue;
            }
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
            fleets.iter().map(|f| menu::counts(f, own, &r)).collect(),
        ),
        // an empty bar and a bar of another machine's (no own)
        (
            "counts (no own, no hosts)",
            vec![menu::counts(&asks, None, &r), menu::counts(&[], None, &r)],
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
        "doctor", "alias", "hide", "show", "fix", "new",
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

/// The daneel path as the configuration writes it: the first `/nix/store/…/bin/daneel` that a space follows (`/bin/daneel-save-probe` and `daneel-away` are other programs).
fn conf_program(text: &str) -> Option<&str> {
    let end = text.find("/bin/daneel ")? + "/bin/daneel".len();
    let start = text[..end].rfind("/nix/store/")?;
    Some(&text[start..end])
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
    let program = conf_program(&text).expect("no daneel program in the configuration");
    let found = conf_invocations(&text, program);
    eprintln!("{} distinct invocations of {program}", found.len());
    assert!(found.len() >= 20, "only {} invocations found", found.len());
    let lab = Lab::new("menus-nix");
    let refused: Vec<String> = found.iter().filter_map(|a| lab.refusal(a)).collect();
    assert!(
        refused.is_empty(),
        "the parser refuses:\n{}",
        refused.join("\n")
    );
    let verbs: BTreeSet<&str> = found.iter().map(|a| a[0].as_str()).collect();
    eprintln!("subcommands: {verbs:?}");
    eprintln!("{found:?}");
    for verb in [
        "menu", "panel", "palette", "next", "back", "rename", "seen", "snooze", "unsnooze",
        "toast", "setup",
    ] {
        assert!(verbs.contains(verb), "no invocation of `{verb}` found");
    }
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
    assert_eq!(conf_program(&text), Some(program));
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
