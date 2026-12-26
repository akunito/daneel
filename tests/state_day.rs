//! scripts/state-day, the sum of a day of the service's state lines: its numbers on a synthetic log, and that nothing of a line but the
//! fixed words of docs/configuration.md's table reaches its output (a host key is a machine's name; any other value is text a pane can set).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{acts, hostile};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/state-day");
const T0: u64 = 1_766_000_000_000_000;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("dt-state-day-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        Dir(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The script (or another copy of it) with `input` on stdin, from a file: it reads all of it before it writes.
fn run_script(script: &Path, input: &str, args: &[&str]) -> (Option<i32>, String, String) {
    // tests run in parallel threads of one process: one folder a call
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = Dir::new(&format!("in{}", N.fetch_add(1, Ordering::Relaxed)));
    let file = dir.0.join("log");
    std::fs::write(&file, input).expect("write log");
    let out = Command::new("sh")
        .arg(script)
        .args(args)
        .stdin(std::fs::File::open(&file).expect("open log"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn sh");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn run(input: &str, args: &[&str]) -> String {
    let (code, out, err) = run_script(Path::new(SCRIPT), input, args);
    assert_eq!(code, Some(0), "stdout:\n{out}\nstderr:\n{err}");
    assert!(err.is_empty(), "stderr: {err}");
    out
}

/// A JSON string as daneel_core::log writes one: quotes, backslashes and control characters escaped.
fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn line(s: u64, ev: &str, k: &[(&str, &str)]) -> String {
    let fields: Vec<String> = k
        .iter()
        .map(|(key, v)| {
            let v = if v.bytes().all(|b| b.is_ascii_digit()) && !v.is_empty() {
                (*v).to_owned()
            } else {
                js(v)
            };
            format!("{}:{v}", js(key))
        })
        .collect();
    format!(
        "{{\"t\":{},\"mono\":1,\"lvl\":\"info\",\"proc\":\"client\",\"pid\":42,\"ev\":{},\"k\":{{{}}}}}\n",
        T0 + s * 1_000_000,
        js(ev),
        fields.join(",")
    )
}

fn change(s: u64, host: &str, pane: &str, from: &str, to: &str, source: &str) -> String {
    line(
        s,
        "state.change",
        &[
            ("host", host),
            ("pane", pane),
            ("from", from),
            ("to", to),
            ("source", source),
        ],
    )
}

// host keys that look like neither host-N nor a fixed word: none may reach the output
const A: &str = "alpha-box";
const B: &str = "beta-box";

fn day() -> String {
    let mut l = String::from("-- Boot 0123456789abcdef --\n");
    l += "{\"t\":1,\"ev\":\"host.up\",\"k\":{\"host\":\"alpha-box\"}}\n";
    l += &line(
        0,
        "state.first",
        &[
            ("host", A),
            ("after", "start"),
            ("panes", "5"),
            ("agents", "3"),
        ],
    );
    l += &line(
        0,
        "state.first",
        &[
            ("host", B),
            ("after", "start"),
            ("panes", "3"),
            ("agents", "2"),
        ],
    );
    l += &line(
        50,
        "state.raw",
        &[
            ("host", A),
            ("pane", "%1"),
            ("from", "busy"),
            ("to", "working"),
            ("shown", "working/confirmed"),
        ],
    );
    // an ask, then the shell: 5 min without an answer
    l += &change(
        60,
        A,
        "%1",
        "idle/confirmed",
        "blocked:permission/confirmed",
        "hook:blocked:permission",
    );
    l += &change(
        360,
        A,
        "%1",
        "blocked:permission/confirmed",
        "-/ended",
        "ended:shell",
    );
    // an ask that changes degree and stays an ask, then the pane goes: 20 min
    l += &change(
        100,
        A,
        "%2",
        "working/confirmed",
        "blocked:question/confirmed",
        "hook:blocked:question",
    );
    l += &change(
        200,
        A,
        "%2",
        "blocked:question/confirmed",
        "blocked:question/unconfirmed",
        "unconfirmed:not_in_front",
    );
    l += &change(
        1300,
        A,
        "%2",
        "blocked:question/unconfirmed",
        "gone",
        "gone",
    );
    // an ask answered, then 45 min of working
    l += &change(
        10,
        B,
        "%1",
        "new",
        "blocked/confirmed",
        "confirmed:in_front",
    );
    l += &change(
        70,
        B,
        "%1",
        "blocked/confirmed",
        "working/confirmed",
        "hook:working",
    );
    l += &change(
        2770,
        B,
        "%1",
        "working/confirmed",
        "idle/confirmed",
        "hook:idle",
    );
    // working that changes degree and stays working: 16 min 40 s
    l += &change(
        0,
        B,
        "%2",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    l += &change(
        600,
        B,
        "%2",
        "working/confirmed",
        "working/unconfirmed",
        "unconfirmed:wrapper",
    );
    l += &change(
        1000,
        B,
        "%2",
        "working/unconfirmed",
        "done/confirmed",
        "confirmed:in_front",
    );
    // working and an ask cut by another tmux server: neither counts
    l += &change(
        200,
        A,
        "%3",
        "idle/confirmed",
        "working/confirmed",
        "hook:working",
    );
    l += &change(
        2900,
        A,
        "%4",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &line(
        3000,
        "state.first",
        &[
            ("host", A),
            ("after", "server"),
            ("panes", "1"),
            ("agents", "1"),
        ],
    );
    l += &line(3100, "state.muted", &[("host", B), ("dropped", "7")]);
    l += &line(3200, "state.muted", &[("host", B), ("dropped", "5")]);
    // values nobody writes: counted as other, never shown
    l += &change(
        3300,
        B,
        "#[bg=red]",
        "/srv/someone/x",
        "working/confirmed",
        "alice",
    );
    // an ask whose degree ends: 1 min
    l += &change(
        3400,
        B,
        "%3",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:blocked",
    );
    l += &change(
        3460,
        B,
        "%3",
        "blocked/confirmed",
        "blocked/ended",
        "ended:dead",
    );
    // an ask still open at the end
    l += &change(
        3500,
        A,
        "%5",
        "new",
        "blocked/confirmed",
        "confirmed:in_front",
    );
    l
}

fn has(out: &str, want: &str) {
    assert!(
        out.lines().any(|l| l == want),
        "no line {want:?} in:\n{out}"
    );
}

/// The lines of one table: those after `head` that start with a count.
fn table<'o>(out: &'o str, head: &str) -> Vec<&'o str> {
    out.lines()
        .skip_while(|l| *l != head)
        .skip(1)
        .take_while(|l| l.starts_with("   "))
        .map(str::trim)
        .collect()
}

#[test]
fn a_day_is_summed() {
    let out = run(&day(), &[]);
    has(
        &out,
        "lines: 25 read, 23 state, 2 skipped (not JSON or not a state line)",
    );
    has(&out, "span: 58m20s (first to last state line)");
    has(
        &out,
        "hosts: 2 (numbered in order of first appearance; their keys are not printed)",
    );
    has(&out, "  host-1  changes 8, first 2, raw 1, dropped 0");
    has(&out, "  host-2  changes 9, first 1, raw 0, dropped 12");
    has(&out, "state.first: 3");
    assert_eq!(table(&out, "state.first: 3"), ["2  start", "1  server"]);
    has(&out, "state.raw: 1");
    has(&out, "state.muted: 2 lines, 12 dropped");
    has(&out, "state.change: 17");
    assert_eq!(
        table(&out, " by source:"),
        [
            "3  confirmed:in_front",
            "2  hook:working",
            "1  ended:dead",
            "1  ended:shell",
            "1  gone",
            "1  hook:ask",
            "1  hook:blocked",
            "1  hook:blocked:permission",
            "1  hook:blocked:question",
            "1  hook:busy",
            "1  hook:idle",
            "1  other",
            "1  unconfirmed:not_in_front",
            "1  unconfirmed:wrapper",
        ]
    );
    let kinds = table(&out, " by from -> to:");
    for k in [
        "2  idle/confirmed -> working/confirmed",
        "2  idle/confirmed -> blocked/confirmed",
        "2  new -> blocked/confirmed",
        "1  blocked/confirmed -> blocked/ended",
        "1  blocked:question/unconfirmed -> gone",
        "1  working/unconfirmed -> done/confirmed",
        "1  other",
    ] {
        assert!(kinds.contains(&k), "no {k:?} in:\n{out}");
    }
    assert_eq!(
        kinds
            .iter()
            .map(|k| k.split_once("  ").unwrap().0.parse::<u32>().unwrap())
            .sum::<u32>(),
        17
    );
    has(
        &out,
        "asks ended without an answer: 3 (answered 1, cut 1, still asking at the end 1)",
    );
    has(&out, "  duration: median 5m00s, max 20m00s");
    has(
        &out,
        "busy longer than 30 min: 1 (cut 1, still working at the end 0, of them longer so far 0)",
    );
    has(&out, "  duration: median 45m00s, max 45m00s");
    assert!(out.contains("no output counter"), "{out}");

    let ten = run(&day(), &["--busy-minutes", "10"]);
    has(
        &ten,
        "busy longer than 10 min: 2 (cut 1, still working at the end 0, of them longer so far 0)",
    );
    has(&ten, "  duration: median 30m50s, max 45m00s");
}

/// A pane still working when the log ends is said apart, with whether it is already past the threshold.
#[test]
fn working_at_the_end_is_said_apart() {
    let mut l = change(
        0,
        A,
        "%1",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    l += &change(
        0,
        A,
        "%2",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    l += &change(
        1900,
        A,
        "%2",
        "working/confirmed",
        "working/unconfirmed",
        "unconfirmed:wrapper",
    );
    l += &change(
        1900,
        A,
        "%3",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    let out = run(&l, &[]);
    has(
        &out,
        "busy longer than 30 min: 0 (cut 0, still working at the end 3, of them longer so far 2)",
    );
    has(&out, "  duration: -");
}

/// A line that says another `from` than the last line's `to` for that pane: lines were dropped between, so neither run is measured.
#[test]
fn a_gap_in_a_panes_lines_cuts_its_runs() {
    let mut l = change(
        0,
        A,
        "%1",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &change(600, A, "%1", "working/confirmed", "-/ended", "ended:shell");
    let out = run(&l, &[]);
    has(
        &out,
        "asks ended without an answer: 0 (answered 0, cut 1, still asking at the end 0)",
    );
}

#[test]
fn an_unknown_source_or_word_is_other() {
    let mut l = String::new();
    for (from, to, source) in [
        ("idle/confirmed", "working/confirmed", "ended:sleepy"),
        (
            "idle/confirmed",
            "working/confirmed",
            "hook:typed-by-a-pane",
        ),
        ("idle/confirmed", "working/confirmed", "maybe:in_front"),
        ("idle/sure", "working/confirmed", "hook:idle"),
        ("idle/confirmed", "napping/confirmed", "hook:idle"),
        ("idle/confirmed", "working", "hook:busy"),
    ] {
        l += &change(0, A, "%1", from, to, source);
    }
    let out = run(&l, &[]);
    assert_eq!(
        table(&out, " by source:"),
        ["3  other", "2  hook:idle", "1  hook:busy"],
        "{out}"
    );
    assert_eq!(
        table(&out, " by from -> to:"),
        ["3  idle/confirmed -> working/confirmed", "3  other"],
        "{out}"
    );
    // a state.first after something else, and a state.muted whose count is not a number (skipped)
    let mut l = line(0, "state.first", &[("host", A), ("after", "reboot")]);
    l += &line(0, "state.muted", &[("host", A), ("dropped", "many")]);
    let out = run(&l, &[]);
    assert_eq!(table(&out, "state.first: 1"), ["1  other"], "{out}");
    has(
        &out,
        "lines: 2 read, 1 state, 1 skipped (not JSON or not a state line)",
    );
}

#[test]
fn an_empty_input_prints_zeros() {
    let out = run("", &[]);
    for want in [
        "lines: 0 read, 0 state, 0 skipped (not JSON or not a state line)",
        "span: - (first to last state line)",
        "hosts: 0 (numbered in order of first appearance; their keys are not printed)",
        "state.first: 0",
        "state.raw: 0",
        "state.muted: 0 lines, 0 dropped",
        "state.change: 0",
        "asks ended without an answer: 0 (answered 0, cut 0, still asking at the end 0)",
        "busy longer than 30 min: 0 (cut 0, still working at the end 0, of them longer so far 0)",
    ] {
        has(&out, want);
    }
    assert!(
        table(&out, " by source:").is_empty() && table(&out, " by from -> to:").is_empty(),
        "{out}"
    );
}

#[test]
fn a_bad_argument_is_refused() {
    for args in [
        &["--busy-minutes", "x"][..],
        &["--busy-minutes", "0"],
        &["--busy-minutes"],
        &["--busy-minutes", "-5"],
        &["/srv/log"],
    ] {
        let (code, out, err) = run_script(Path::new(SCRIPT), "", args);
        assert_eq!(code, Some(2), "{args:?}: {out} {err}");
        assert!(
            out.is_empty() && err.starts_with("state-day: "),
            "{args:?}: {out} {err}"
        );
        assert!(!err.contains("/srv"), "the argument echoed: {err}");
    }
}

/// Every hostile value, in every field of every state line, escaped as the log writes it and raw: the lines that are said to name it.
fn hostile_log(values: &[String]) -> String {
    let mut l = String::new();
    for v in values {
        let v = v.as_str();
        l += &change(
            1,
            v,
            "%1",
            "idle/confirmed",
            "working/confirmed",
            "hook:busy",
        );
        l += &change(2, A, v, "idle/confirmed", "working/confirmed", "hook:busy");
        l += &change(3, A, "%2", v, "working/confirmed", "hook:busy");
        l += &change(4, A, "%3", "idle/confirmed", v, "hook:busy");
        l += &change(5, A, "%4", "idle/confirmed", "working/confirmed", v);
        l += &change(
            6,
            A,
            "%5",
            "idle/confirmed",
            "working/confirmed",
            &format!("hook:{v}"),
        );
        l += &change(
            7,
            A,
            "%6",
            "idle/confirmed",
            "working/confirmed",
            &format!("ended:{v}"),
        );
        l += &line(8, "state.first", &[("host", v), ("after", v), ("panes", v)]);
        l += &line(
            9,
            "state.raw",
            &[
                ("host", A),
                ("pane", v),
                ("from", v),
                ("to", v),
                ("shown", v),
            ],
        );
        l += &line(10, "state.muted", &[("host", v), ("dropped", "3"), (v, v)]);
        l += &line(11, v, &[("host", A)]);
        // raw, as a log written by something else could hold it
        l += &format!(
            "{{\"t\":{T0},\"ev\":\"state.change\",\"k\":{{\"host\":\"{v}\",\"pane\":\"{v}\",\"from\":\"{v}\",\"to\":\"{v}\",\"source\":\"{v}\"}}}}\n"
        );
    }
    l
}

fn hostile_values(dir: &Path) -> Vec<String> {
    let mut v = hostile(&dir.join("canary"));
    v.extend(
        [
            "#[bg=red]",
            "/srv/someone/project",
            "alice",
            "build-server-7",
            "working/confirmed\",\"x\":\"y",
            "\\u001b[2J",
        ]
        .map(str::to_owned),
    );
    v
}

/// Which of `values` the output shows, and any character in it that acts on a terminal.
fn leaks(out: &str, values: &[String]) -> Vec<String> {
    let mut found: Vec<String> = values
        .iter()
        // the fixed words and form of the output hold "-", "--" and "->", and of these values only those
        .filter(|v| !matches!(v.as_str(), "--" | "-n" | ".."))
        .filter(|v| out.contains(v.as_str()))
        .cloned()
        .collect();
    found.extend(
        out.chars()
            .filter(|&c| c != '\n' && acts(c))
            .map(|c| format!("{c:?}")),
    );
    for h in [A, B] {
        if out.contains(h) {
            found.push(h.to_owned());
        }
    }
    found
}

#[test]
fn no_value_of_a_line_reaches_the_output() {
    let dir = Dir::new("hostile");
    let values = hostile_values(&dir.0);
    let log = hostile_log(&values) + &day();
    let out = run(&log, &[]);
    assert!(
        leaks(&out, &values).is_empty(),
        "leaked {:?} in:\n{out}",
        leaks(&out, &values)
    );
    // each hostile source line is other: one escaped `source` line, a hook: and a DEGREE: one, for every value
    let other: u32 = table(&out, " by source:")
        .iter()
        .find_map(|l| l.strip_suffix("  other"))
        .expect("other")
        .parse()
        .unwrap();
    assert!(
        other as usize >= 3 * values.len(),
        "other {other} for {} values:\n{out}",
        values.len()
    );
    assert!(
        std::fs::read_dir(&dir.0).expect("dir").next().is_none(),
        "a hostile value made a file"
    );

    // Negative: a script that prints the source it read is caught by the same check.
    let leaky = dir.0.join("state-day-leaky");
    let text = std::fs::read_to_string(SCRIPT).expect("read script");
    let at = "BYSRC[src == \"\" ? \"other\" : src]++";
    assert!(
        text.contains(at),
        "the script's source count is not where this negative looks"
    );
    std::fs::write(&leaky, text.replace(at, "BYSRC[K[\"source\"]]++")).expect("write leaky");
    let (code, out, err) = run_script(&leaky, &log, &[]);
    assert_eq!(code, Some(0), "{err}");
    let found = leaks(&out, &values);
    assert!(
        found.iter().any(|v| v == "alice") && found.iter().any(|v| v == "#[bg=red]"),
        "not caught: {found:?}"
    );
    std::fs::remove_file(&leaky).expect("rm leaky");
}

const ASKS: &str = "asks ended without an answer:";
const BUSY: &str = "busy longer than 30 min:";

/// With the hooks the docs recommend, `@claude` is unset when a session ends, and what is shown goes to `-/no_state` or `-/none`, never
/// `-/ended` (daneel-core's judge): an ask the agent quits on is not answered. Only a state word (idle, working, done, error) answers.
#[test]
fn an_ask_the_agent_quits_on_is_unanswered() {
    let mut l = change(
        0,
        A,
        "%1",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &change(
        60,
        A,
        "%1",
        "blocked/confirmed",
        "-/no_state",
        "no_state:no_state",
    );
    l += &change(
        0,
        A,
        "%2",
        "idle/confirmed",
        "blocked:permission/confirmed",
        "hook:blocked:permission",
    );
    l += &change(
        120,
        A,
        "%2",
        "blocked:permission/confirmed",
        "-/none",
        "none:no_agent",
    );
    l += &change(
        0,
        A,
        "%3",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &change(30, A, "%3", "blocked/confirmed", "-/confirmed", "hook:-");
    l += &change(
        0,
        A,
        "%4",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &change(
        90,
        A,
        "%4",
        "blocked/confirmed",
        "done/confirmed",
        "hook:done",
    );
    let out = run(&l, &[]);
    has(
        &out,
        &format!("{ASKS} 3 (answered 1, cut 0, still asking at the end 0)"),
    );
    has(&out, "  duration: median 1m00s, max 2m00s");
}

/// After a restart of the service (a reboot too) the panes of before get no `gone`, and a pane number may come again: what was open on
/// that host is cut there, not left open nor measured across the restart.
#[test]
fn a_service_start_cuts_the_hosts_runs() {
    let mut l = change(
        0,
        A,
        "%1",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    l += &change(
        0,
        A,
        "%2",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &change(
        0,
        B,
        "%1",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    l += &line(600, "state.first", &[("host", A), ("after", "start")]);
    // the same numbers on host A, by chance as they were: nothing is measured from before the start
    l += &change(
        2400,
        A,
        "%1",
        "working/confirmed",
        "idle/confirmed",
        "hook:idle",
    );
    l += &change(2400, A, "%2", "blocked/confirmed", "-/ended", "ended:shell");
    l += &change(
        2400,
        B,
        "%1",
        "working/confirmed",
        "idle/confirmed",
        "hook:idle",
    );
    let out = run(&l, &[]);
    has(
        &out,
        &format!("{ASKS} 0 (answered 0, cut 1, still asking at the end 0)"),
    );
    has(
        &out,
        &format!("{BUSY} 1 (cut 1, still working at the end 0, of them longer so far 0)"),
    );
}

/// Lines were dropped on a host (`state.muted`): its open runs may be wrong, so they are cut, on that host only.
#[test]
fn dropped_lines_cut_the_hosts_runs() {
    let mut l = change(
        0,
        A,
        "%1",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &change(
        0,
        B,
        "%1",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &line(60, "state.muted", &[("host", A), ("dropped", "9")]);
    l += &change(120, A, "%1", "blocked/confirmed", "-/ended", "ended:shell");
    l += &change(120, B, "%1", "blocked/confirmed", "-/ended", "ended:shell");
    let out = run(&l, &[]);
    has(
        &out,
        &format!("{ASKS} 1 (answered 0, cut 1, still asking at the end 0)"),
    );
}

/// A busy run that ends on a word nobody writes is cut, as an ask is; a run whose time goes backwards is cut, not clamped nor dropped.
#[test]
fn an_unknown_end_or_a_backward_time_cuts_a_run() {
    let mut l = change(
        0,
        A,
        "%1",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    l += &change(
        3600,
        A,
        "%1",
        "working/confirmed",
        "napping/confirmed",
        "hook:busy",
    );
    l += &change(
        5000,
        A,
        "%2",
        "idle/confirmed",
        "working/confirmed",
        "hook:busy",
    );
    l += &change(
        100,
        A,
        "%2",
        "working/confirmed",
        "idle/confirmed",
        "hook:idle",
    );
    l += &change(
        1000,
        A,
        "%3",
        "idle/confirmed",
        "blocked/confirmed",
        "hook:ask",
    );
    l += &change(500, A, "%3", "blocked/confirmed", "-/ended", "ended:shell");
    let out = run(&l, &[]);
    has(
        &out,
        &format!("{BUSY} 0 (cut 2, still working at the end 0, of them longer so far 0)"),
    );
    has(
        &out,
        &format!("{ASKS} 0 (answered 0, cut 1, still asking at the end 0)"),
    );
}

const ALL_SKIPPED: &str = "note: every line was skipped: no state line of the service. Its lines are read as JSON, one a line: journalctl --user -u daneel -o cat";

#[test]
fn a_log_with_no_state_line_says_so() {
    let out = run(
        "Dec 26 10:00:00 host-x daneel[42]: {\"t\":1,\"ev\":\"state.first\",\"k\":{\"host\":\"a\"}}\n-- Boot 01 --\n",
        &[],
    );
    has(&out, ALL_SKIPPED);
    assert!(!out.contains("host-x"), "{out}");
    let out = run(&day(), &[]);
    assert!(!out.contains("every line was skipped"), "{out}");
    let out = run("", &[]);
    assert!(!out.contains("every line was skipped"), "{out}");
}

/// The one true awk (macOS, the BSDs) refuses a relational or `?:` expression bare in a print list (`printf "%s", a < 0 ? x : y` is a
/// syntax error there; gawk, mawk and busybox take it): each such expression of a print or printf of the script is in parentheses.
fn bare_in_print(script: &str) -> Vec<String> {
    let mut bad = Vec::new();
    for line in script.lines() {
        let Some(at) = ["printf ", "print "]
            .iter()
            .filter_map(|w| line.find(w))
            .min()
        else {
            continue;
        };
        if line.trim_start().starts_with('#') {
            continue;
        }
        let (mut depth, mut in_str, mut esc) = (0i32, false, false);
        for c in line[at..].chars() {
            if in_str {
                match c {
                    _ if esc => esc = false,
                    '\\' => esc = true,
                    '"' => in_str = false,
                    _ => {}
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '(' => depth += 1,
                ')' => depth -= 1,
                ';' | '}' if depth <= 0 => break,
                '?' | '<' | '>' if depth <= 0 => {
                    bad.push(line.trim().to_owned());
                    break;
                }
                _ => {}
            }
        }
    }
    bad
}

#[test]
fn no_print_list_has_a_bare_comparison() {
    let text = std::fs::read_to_string(SCRIPT).expect("read script");
    // only the awk program: the sh part's echo lines are not awk
    let awk = &text[text.find("exec awk").expect("exec awk")..];
    let bad = bare_in_print(awk);
    assert!(bad.is_empty(), "bare in a print list: {bad:#?}");
    // negative: each shape is seen; parenthesised, in a string or after the statement it is not
    for b in [
        "printf \"span: %s\\n\", tmin < 0 ? \"-\" : dur(tmax - tmin)",
        "\tprint a > b",
        "{ printf \"%d\\n\", n ? 1 : 0 }",
    ] {
        assert_eq!(bare_in_print(b).len(), 1, "not seen: {b}");
    }
    for g in [
        "printf \"span: %s\\n\", (tmin < 0 ? \"-\" : dur(tmax - tmin))",
        "printf \"a < b? %d\\n\", n",
        "printf \"%d\\n\", n; if (a < b) x = 1",
        "for (i = 1; i <= n; i++) printf \"%d\\n\", V[i]",
    ] {
        assert!(bare_in_print(g).is_empty(), "taken for one: {g}");
    }
}
