//! `daneel-lab`: the lab by hand, for a session that checks something the way a person would (P1-7 of the methodology handoff). Fake hosts
//! over ssh, this machine's tmux with Daneel's bar on two lines, an outer tmux as the terminal, the service; then clicks, keys, captures, and
//! a verdict with its evidence in a runs folder that is never the repository's. Everything stays running between calls, until `down`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_client::{BAR_COUNTS, BAR_HOSTS};
use daneel_json::Value;
use daneel_lab::{Hosts, sshd};
use std::io::Write as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

const HELP: &str = "usage: daneel-lab [--json] COMMAND

  doctor                  what the lab needs: the tmux of nix/versions.txt, sshd, KVM, the hooks, no stray socket
  up [--size WxH] [--runs DIR] [--daneel FILE]
                          host-a and host-b, this machine (here) with the bar on two lines, an outer tmux as its terminal,
                          the service. --runs: where the evidence goes (or DANEEL_LAB_RUNS); never the repository
  ask HOST STATE          the agent of HOST's first pane says STATE (ask, busy, done, error, or - for none)
  click X Y [--right]     a mouse click on the terminal, at column X and row Y (from 1)
  keys KEY...             keys typed at the terminal, as tmux send-keys names them
  wait TEXT [SECONDS]     until the terminal shows TEXT (default 10 s)
  shot [NAME]             what the terminal shows: NAME.txt and NAME.ansi in the run (and the text on stdout)
  state                   this machine's hidden variables, windows, and what the last click on the bar hit
  verdict pass|fail TEXT  the run's verdict.json and summary.md
  down                    stop everything, remove the lab, check that nothing is left

DANEEL_LAB_NAME=NAME ([a-z0-9], 1 to 8): a lab of that name, beside the others; every command then works on that one.
Unset or empty: the default lab.

Exit status: 0 done, 1 failed, 2 wrong usage.";

const HOSTS: [&str; 4] = ["host-a", "host-b", "here", "outer"];

/// Removes the pointer when `up` fails after writing it; `up` writes it as soon as the root exists, so that a `down` finds a lab
/// whose `up` was killed half way (audit).
struct Pointer(bool);

impl Drop for Pointer {
    fn drop(&mut self) {
        if self.0 {
            let _ = std::fs::remove_file(pointer());
        }
    }
}

/// The service of this lab, by its pid file: only if that pid still runs `daneel client run` (a pid can be reused), its whole group
/// (it has its own), and waited for.
fn stop_service(root: &Path) -> Result<(), String> {
    let Ok(pid) = std::fs::read_to_string(root.join("service.pid")) else {
        return Ok(());
    };
    let pid = pid.trim();
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("service.pid holds {pid:?}"));
    }
    let alive = || {
        Command::new("ps")
            .args(["-o", "args=", "-p", pid])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_owned())
            .filter(|a| a.ends_with(" client run"))
    };
    if alive().is_none() {
        return Ok(());
    }
    let _ = Command::new("kill")
        .args(["-TERM", "--", &format!("-{pid}")])
        .status();
    daneel_lab::try_until(
        "the lab's service ends",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || alive().map_or(Ok(()), Err),
    )
}

/// Where the lab of the last `up` is: in the lab's own folder, never the developer's home. DANEEL_LAB_NAME: a lab of its own beside
/// another (a release check in parts at once); each `up` has a root of its own already, only this pointer was one.
fn pointer() -> PathBuf {
    let dir = Path::new("/tmp").join(format!("dt-{}", daneel_sys::uid()));
    match lab_name() {
        Some(n) => dir.join(format!("daneel-lab-current-{n}")),
        None => dir.join("daneel-lab-current"),
    }
}

/// DANEEL_LAB_NAME as it may be: [a-z0-9], 1 to 8 (main refuses any other, so that two labs never share a pointer by a name dropped).
fn lab_name() -> Option<String> {
    std::env::var("DANEEL_LAB_NAME")
        .ok()
        .filter(|n| !n.is_empty())
}

fn lab_name_ok(n: &str) -> bool {
    (1..=8).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

struct Lab {
    root: PathBuf,
    runs: Option<PathBuf>,
}

impl Lab {
    fn find() -> Result<Lab, String> {
        let root = std::fs::read_to_string(pointer())
            .map_err(|_| "no lab is up: daneel-lab up".to_owned())?;
        let root = PathBuf::from(root.trim());
        let runs = std::fs::read_to_string(root.join("run"))
            .ok()
            .map(|r| PathBuf::from(r.trim()));
        Ok(Lab { root, runs })
    }

    fn tmux(&self, host: &str, args: &[&str]) -> Result<String, String> {
        // the lab's own hosts only: HOST is joined to the root (audit: an absolute path would have named any server's folder)
        if !HOSTS.contains(&host) {
            return Err(format!("no host {host} in the lab: {}", HOSTS.join(", ")));
        }
        let mut c = Command::new("tmux");
        daneel_lab::lab_env(&mut c, &self.root.join(host))
            .arg("-u")
            .arg("-S")
            .arg(self.root.join(host).join("tmux"))
            .args(args);
        let o = c.output().map_err(|e| format!("tmux: {e}"))?;
        if o.status.success() {
            Ok(String::from_utf8_lossy(&o.stdout)
                .trim_end_matches('\n')
                .to_owned())
        } else {
            Err(format!(
                "tmux {args:?}: {}",
                String::from_utf8_lossy(&o.stderr).trim()
            ))
        }
    }

    /// What was done, for the summary.
    fn log(&self, line: &str) {
        if let Some(run) = &self.runs
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(run.join("log"))
        {
            let _ = writeln!(f, "{} {line}", stamp());
        }
    }
}

fn stamp() -> String {
    Command::new("date")
        .args(["-u", "+%Y%m%dT%H%M%SZ"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn repo() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The commit, with `+` when the tree has changes it does not (then the run is not of that commit alone).
fn sha() -> String {
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(repo())
            .args(args)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    let dirty = !git(&["status", "--porcelain"]).is_empty();
    format!(
        "{}{}",
        git(&["rev-parse", "--short=7", "HEAD"]),
        if dirty { "+" } else { "" }
    )
}

fn up(args: &[String]) -> Result<Value, String> {
    if pointer().exists() {
        return Err("a lab is up already: daneel-lab down first".into());
    }
    let (mut w, mut h) = (120, 30);
    let mut runs = std::env::var_os("DANEEL_LAB_RUNS").map(PathBuf::from);
    let mut daneel = repo().join("target/debug/daneel");
    let mut a = args.iter();
    while let Some(x) = a.next() {
        match (x.as_str(), a.next()) {
            ("--size", Some(s)) => {
                let (x, y) = s.split_once('x').ok_or("--size WxH")?;
                (w, h) = (
                    x.parse().map_err(|_| "--size WxH")?,
                    y.parse().map_err(|_| "--size WxH")?,
                );
            }
            ("--runs", Some(d)) => runs = Some(PathBuf::from(d)),
            ("--daneel", Some(f)) => daneel = PathBuf::from(f),
            _ => return Err(format!("up: what is {x}?")),
        }
    }
    let daneel = daneel.canonicalize().map_err(|_| {
        format!(
            "no daneel at {}: cargo build -p daneel-cli",
            daneel.display()
        )
    })?;
    // Absolute, as later calls run from anywhere; and not in the repository even when it does not exist yet (audit: canonicalize fails
    // on a folder that is not there, which let `--runs runs` through).
    let runs = match runs {
        Some(r) if r.is_relative() => {
            Some(std::env::current_dir().map_err(|e| e.to_string())?.join(r))
        }
        r => r,
    };
    if let Some(r) = &runs
        && let Ok(top) = repo().canonicalize()
        && r.ancestors()
            .find_map(|a| a.canonicalize().ok())
            .is_some_and(|a| a.starts_with(&top))
    {
        return Err("the runs folder may not be in the repository".into());
    }
    // Before anything runs: a folder that cannot be made costs nothing then.
    let run = match runs {
        Some(r) => {
            let run = r.join(format!("{}-{}-{}", stamp(), sha(), std::process::id()));
            std::fs::create_dir_all(&run).map_err(|e| format!("{}: {e}", run.display()))?;
            Some(run)
        }
        None => None,
    };
    let sshd = sshd().ok_or("no sshd on PATH (nix develop)")?;
    // the pointer before the root: an `up` killed while its servers start leaves a lab that `down` can find
    let place = daneel_lab::LabRoot::place("cli");
    if let Some(dir) = pointer().parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(pointer(), place.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    let mut armed = Pointer(true);
    let hosts = Hosts::start("cli", &sshd, &HOSTS);
    let root = hosts.path("");
    let here = hosts.path("here/tmux");
    std::fs::create_dir_all(hosts.path("c/daneel")).map_err(|e| e.to_string())?;
    let config = format!(
        r#"{{"hosts":{{"host-a":{{}},"host-b":{{}}}},"ssh":{{"config":"{}"}},"poll":{{"interval_ms":1000}},"self":{{"name":"here"}},"tmux":{{"socket":"{}","push":true}}}}"#,
        hosts.ssh_config().display(),
        here.display()
    );
    std::fs::write(hosts.path("c/daneel/config.json"), config).map_err(|e| e.to_string())?;
    // The environment of every daneel the lab runs, also the ones this tmux starts from its keys.
    let env: Vec<(&str, std::ffi::OsString)> = vec![
        ("PATH", hosts.client_path()),
        ("HOME", root.clone().into_os_string()),
        ("XDG_CONFIG_HOME", hosts.path("c").into_os_string()),
        ("XDG_STATE_HOME", hosts.path("state").into_os_string()),
        ("XDG_RUNTIME_DIR", hosts.runtime().into_os_string()),
    ];
    for (k, v) in &env {
        hosts.tmux(
            "here",
            &["set-environment", "-g", k, v.to_str().ok_or("not UTF-8")?],
        );
    }
    let bin = daneel.to_str().ok_or("not UTF-8")?;
    let counts = format!(" #[range=user|daneel]{BAR_COUNTS}#[norange] │ here");
    for (k, v) in [
        ("status", "2"),
        ("status-format[0]", counts.as_str()),
        ("status-format[1]", BAR_HOSTS),
        ("mouse", "on"),
    ] {
        hosts.tmux("here", &["set-option", "-g", k, v]);
    }
    // What a click on the bar hit, for `state`: a range of Daneel's, or "-" for none.
    for key in [
        "MouseDown1Status",
        "DoubleClick1Status",
        "TripleClick1Status",
    ] {
        hosts.tmux(
            "here",
            &[
                "bind-key",
                "-n",
                key,
                "set-option",
                "-gF",
                "@hit",
                "#{mouse_status_range}",
            ],
        );
    }
    for key in [
        "MouseDown1StatusDefault",
        "DoubleClick1StatusDefault",
        "TripleClick1StatusDefault",
    ] {
        hosts.tmux(
            "here",
            &["bind-key", "-n", key, "set-option", "-g", "@hit", "-"],
        );
    }
    for (key, verb) in [("a", "next"), ("b", "back")] {
        hosts.tmux(
            "here",
            &[
                "bind-key",
                key,
                "run-shell",
                "-b",
                &format!("DANEEL_CLIENT='#{{client_name}}' {bin} {verb} >/dev/null 2>&1 || :"),
            ],
        );
    }
    let attach = format!(
        "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach -t main",
        here.display()
    );
    hosts.tmux("outer", &["set-option", "-g", "window-size", "manual"]);
    hosts.tmux("outer", &["set-option", "-g", "status", "off"]);
    hosts.tmux(
        "outer",
        &[
            "resize-window",
            "-t",
            "main:0",
            "-x",
            &w.to_string(),
            "-y",
            &h.to_string(),
        ],
    );
    hosts.tmux("outer", &["respawn-pane", "-k", "-t", "main:0", &attach]);
    let log = std::fs::File::create(hosts.path("service.log")).map_err(|e| e.to_string())?;
    let mut service = Command::new(&daneel);
    service
        .args(["client", "run"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log);
    for (k, v) in &env {
        service.env(k, v);
    }
    // Its own process group: it outlives this call, and whatever ends the caller's group.
    let pid = service
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?
        .id();
    let kept =
        std::fs::write(hosts.path("service.pid"), pid.to_string()).and_then(|()| match &run {
            Some(run) => std::fs::write(hosts.path("run"), run.as_os_str().as_encoded_bytes()),
            None => Ok(()),
        });
    if let Err(e) = kept {
        let _ = Command::new("kill")
            .args(["-TERM", "--", &format!("-{pid}")])
            .status();
        return Err(e.to_string());
    }
    let root = hosts.keep();
    armed.0 = false;
    let lab = Lab::find()?;
    lab.log(&format!("up {w}x{h} at {}", sha()));
    Ok(Value::Object(vec![
        ("root".into(), Value::from(root.display().to_string())),
        (
            "run".into(),
            run.map_or(Value::Null, |r| Value::from(r.display().to_string())),
        ),
        ("service_pid".into(), Value::Int(i64::from(pid))),
    ]))
}

fn wait_text(lab: &Lab, text: &str, secs: u64) -> Result<Value, String> {
    let shown = daneel_lab::try_until(
        text,
        Duration::from_secs(secs),
        Duration::from_millis(50),
        || {
            let t = lab.tmux("outer", &["capture-pane", "-p", "-t", "main:0"])?;
            if t.contains(text) { Ok(t) } else { Err(t) }
        },
    )?;
    lab.log(&format!("wait {text:?}: seen"));
    Ok(Value::from(shown))
}

fn run(json: bool, words: &[String]) -> Result<Value, String> {
    let w: Vec<&str> = words.iter().map(String::as_str).collect();
    match w.as_slice() {
        ["doctor"] => doctor(),
        ["up", rest @ ..] => up(&rest.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()),
        ["ask", host, state] => {
            let lab = Lab::find()?;
            let args: Vec<&str> = if *state == "-" {
                vec!["set-option", "-p", "-u", "-t", "main:0", "@claude"]
            } else {
                vec!["set-option", "-p", "-t", "main:0", "@claude", state]
            };
            lab.tmux(host, &args)?;
            lab.log(&format!("ask {host} {state}"));
            Ok(Value::Null)
        }
        ["click", x, y, rest @ ..] => {
            let lab = Lab::find()?;
            let b = if rest == ["--right"] { 2 } else { 0 };
            let (x, y): (u32, u32) = (x.parse().map_err(|_| "X")?, y.parse().map_err(|_| "Y")?);
            lab.tmux("here", &["set-option", "-g", "@hit", "none"])?;
            for e in ['M', 'm'] {
                lab.tmux(
                    "outer",
                    &[
                        "send-keys",
                        "-t",
                        "main:0",
                        "-l",
                        &format!("\x1b[<{b};{x};{y}{e}"),
                    ],
                )?;
            }
            lab.log(&format!(
                "click {x} {y}{}",
                if b == 2 { " right" } else { "" }
            ));
            Ok(Value::Null)
        }
        ["keys", keys @ ..] if !keys.is_empty() => {
            let lab = Lab::find()?;
            let mut args = vec!["send-keys", "-t", "main:0"];
            args.extend_from_slice(keys);
            lab.tmux("outer", &args)?;
            lab.log(&format!("keys {}", keys.join(" ")));
            Ok(Value::Null)
        }
        ["wait", text] => wait_text(&Lab::find()?, text, 10),
        ["wait", text, secs] => {
            wait_text(&Lab::find()?, text, secs.parse().map_err(|_| "SECONDS")?)
        }
        ["shot", rest @ ..] if rest.len() <= 1 => {
            let lab = Lab::find()?;
            let txt = lab.tmux("outer", &["capture-pane", "-p", "-t", "main:0"])?;
            let ansi = lab.tmux("outer", &["capture-pane", "-p", "-e", "-t", "main:0"])?;
            let name = rest.first().copied().unwrap_or("shot");
            if !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err("NAME: letters, digits, - and _".into());
            }
            if let Some(run) = &lab.runs {
                std::fs::write(run.join(format!("{name}.txt")), &txt).map_err(|e| e.to_string())?;
                std::fs::write(run.join(format!("{name}.ansi")), &ansi)
                    .map_err(|e| e.to_string())?;
            }
            lab.log(&format!("shot {name}"));
            if !json {
                println!("{txt}");
            }
            Ok(Value::from(txt))
        }
        ["state"] => {
            let lab = Lab::find()?;
            let env = lab.tmux("here", &["show-environment", "-gh"])?;
            let env: Vec<Value> = env
                .lines()
                .filter(|l| l.starts_with("DANEEL_"))
                .map(Value::from)
                .collect();
            let windows = lab.tmux(
                "here",
                &[
                    "list-windows",
                    "-a",
                    "-F",
                    "#{session_name}:#{window_index} #{window_name} #{@daneel_host}",
                ],
            )?;
            let hit = lab.tmux("here", &["show-options", "-gqv", "@hit"])?;
            Ok(Value::Object(vec![
                ("hidden".into(), Value::Array(env)),
                (
                    "windows".into(),
                    Value::Array(windows.lines().map(Value::from).collect()),
                ),
                ("hit".into(), Value::from(hit)),
            ]))
        }
        ["verdict", v @ ("pass" | "fail"), text] => {
            let lab = Lab::find()?;
            let run = lab
                .runs
                .as_ref()
                .ok_or("no runs folder: daneel-lab up --runs DIR")?;
            let log = std::fs::read_to_string(run.join("log")).unwrap_or_default();
            let verdict = Value::Object(vec![
                ("verdict".into(), Value::from(*v)),
                ("sha".into(), Value::from(sha())),
                ("at".into(), Value::from(stamp())),
                ("summary".into(), Value::from(*text)),
                ("steps".into(), Value::Int(log.lines().count() as i64)),
            ]);
            std::fs::write(run.join("verdict.json"), format!("{verdict}\n"))
                .map_err(|e| e.to_string())?;
            let steps: Vec<&str> = log.lines().take(30).collect();
            let summary = format!(
                "# {v}: {text}\n\nAt {} ({}). Steps:\n\n{}\n",
                sha(),
                stamp(),
                steps
                    .iter()
                    .map(|s| format!("- {s}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            std::fs::write(run.join("summary.md"), summary).map_err(|e| e.to_string())?;
            Ok(Value::from(run.display().to_string()))
        }
        ["down"] => {
            let lab = Lab::find()?;
            if !lab.root.exists() {
                let _ = std::fs::remove_file(pointer());
                return Err(format!(
                    "{} is gone already; the pointer to it is removed",
                    lab.root.display()
                ));
            }
            stop_service(&lab.root)?;
            lab.log("down");
            drop(Hosts::adopt(&lab.root)?);
            // the root stays when a server in it could not be stopped: so does the pointer, for another down
            if lab.root.exists() {
                return Err(format!(
                    "{} is kept: something in it still runs; {} stays for another down",
                    lab.root.display(),
                    pointer().display()
                ));
            }
            let _ = std::fs::remove_file(pointer());
            let left = Command::new(repo().join("lab/check-live-tmux-dir"))
                .output()
                .map_err(|e| e.to_string())?;
            if !left.status.success() {
                return Err(format!(
                    "left behind: {}",
                    String::from_utf8_lossy(&left.stderr)
                ));
            }
            Ok(Value::from(lab.root.display().to_string()))
        }
        _ => Err(HELP.into()),
    }
}

fn doctor() -> Result<Value, String> {
    let mut bad = Vec::new();
    let version = |t: &str| {
        Command::new(t)
            .arg("-V")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let main = version("tmux");
    let alt = std::env::var("DANEEL_TMUX_ALT")
        .ok()
        .and_then(|t| version(&t));
    // nix/versions.txt names them: tmux, the supported one; tmux-next, what DANEEL_TMUX_ALT is in `nix develop`
    let pinned = |name: &str| {
        include_str!("../../../../nix/versions.txt")
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))
            .map(|v| format!("tmux {v}"))
    };
    let (want, want_alt) = (pinned("tmux"), pinned("tmux-next"));
    if main.is_none() || main != want {
        bad.push(format!("tmux is {main:?}, not {want:?}: nix develop"));
    }
    if alt.is_none() || alt != want_alt {
        bad.push(format!(
            "DANEEL_TMUX_ALT is {alt:?}, not {want_alt:?}: nix develop"
        ));
    }
    if sshd().is_none() {
        bad.push("no sshd on PATH: nix develop".into());
    }
    if !Path::new("/dev/kvm").exists() {
        bad.push("no /dev/kvm: the VM test (L4) cannot run here".into());
    }
    let hooks = Command::new("git")
        .arg("-C")
        .arg(repo())
        .args(["config", "--get", "core.hooksPath"])
        .output();
    let hooks = hooks.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
    if hooks.ok().as_deref() != Some(".githooks") {
        bad.push("core.hooksPath is not .githooks: git config core.hooksPath .githooks".into());
    }
    match Command::new(repo().join("lab/check-live-tmux-dir")).output() {
        Ok(o) if o.status.success() => {}
        Ok(o) => bad.push(format!(
            "a stray socket or lock: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => bad.push(format!("lab/check-live-tmux-dir: {e}")),
    }
    if pointer().exists() {
        bad.push("a lab is up: daneel-lab down".into());
    }
    if bad.is_empty() {
        Ok(Value::from("ready"))
    } else {
        Err(bad.join("\n"))
    }
}

fn main() -> ExitCode {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let json = words.first().is_some_and(|w| w == "--json");
    if json {
        words.remove(0);
    }
    if words.is_empty() || words[0] == "help" || words[0] == "--help" {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if let Some(n) = lab_name()
        && !lab_name_ok(&n)
    {
        eprintln!("daneel-lab: DANEEL_LAB_NAME is [a-z0-9], 1 to 8: {n:?}");
        return ExitCode::from(2);
    }
    match run(json, &words) {
        Ok(v) => {
            if json {
                println!(
                    "{}",
                    Value::Object(vec![("ok".into(), Value::Bool(true)), ("data".into(), v)])
                );
            } else if let Value::Str(s) = &v {
                if words[0] != "shot" {
                    println!("{s}");
                }
            } else if v != Value::Null {
                println!("{v}");
            }
            ExitCode::SUCCESS
        }
        Err(e) if e == HELP => {
            eprintln!("{HELP}");
            ExitCode::from(2)
        }
        Err(e) => {
            if json {
                println!(
                    "{}",
                    Value::Object(vec![
                        ("ok".into(), Value::Bool(false)),
                        ("error".into(), Value::from(e))
                    ])
                );
            } else {
                eprintln!("daneel-lab: {e}");
            }
            ExitCode::from(1)
        }
    }
}
