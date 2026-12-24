//! ONE table of folders and window names, driven against agent/daneel-agent's `new-check` (new's dry run) and against folder.rs's `check`,
//! the Rust copy Continue here opens its tab with: the two cannot drift. A case says what both answer; the one rule only Rust has (a folder
//! at the wire's cap of a text, which may have been cut there) says so.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use crate::folder::{Refused, check};
use std::path::{Path, PathBuf};
use std::process::Command;

const AGENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../agent/daneel-agent");
const NONCE: &str = "0a1b2c3d";

fn shells() -> Vec<&'static str> {
    ["sh", "dash"]
        .into_iter()
        .filter(|s| {
            Command::new(s)
                .args(["-c", ":"])
                .status()
                .is_ok_and(|s| s.success())
        })
        .collect()
}

/// The agent's answer: `None` for NEWOK, else its ERR word.
fn agent(shell: &str, home: &Path, folder: &str, name: &str, roots: &[String]) -> Option<String> {
    let o = Command::new(shell)
        .arg(AGENT)
        .args(["new-check", "1-1", folder, "shell", name, NONCE])
        .args(roots)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .env("LC_ALL", "C.UTF-8")
        .env("HOME", home)
        .env("DANEEL_TMUX_SOCKET", "/nonexistent/none")
        .output()
        .expect("spawn agent");
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    if out == format!("NEWOK {NONCE}\n") {
        assert_eq!(o.status.code(), Some(0), "{shell} {folder:?}: {out:?}");
        return None;
    }
    assert_eq!(
        o.status.code(),
        Some(2),
        "{shell} {folder:?}: {out:?} {:?}",
        String::from_utf8_lossy(&o.stderr)
    );
    Some(
        out.strip_prefix("ERR ")
            .and_then(|w| w.strip_suffix('\n'))
            .unwrap_or(&out)
            .to_owned(),
    )
}

struct Lab {
    root: PathBuf,
    home: PathBuf,
    out: PathBuf,
}

impl Lab {
    fn new(tag: &str) -> Self {
        // the real path: what canonicalize answers is compared
        let tmp = std::fs::canonicalize(std::env::temp_dir()).expect("a temp dir");
        let root = tmp.join(format!(
            "daneel-folder-rules-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = std::fs::remove_dir_all(&root);
        let (home, out) = (root.join("home"), root.join("elsewhere"));
        for d in [
            "proj",
            "#(touch planted)",
            "#{pane_id}x",
            "a;",
            "with space",
        ] {
            std::fs::create_dir_all(home.join(d)).expect("mkdir");
        }
        std::fs::create_dir_all(out.join("work")).expect("mkdir");
        std::os::unix::fs::symlink(&out, home.join("link-out")).expect("symlink");
        Self { root, home, out }
    }

    fn h(&self, rest: &str) -> String {
        format!("{}/{rest}", self.home.display())
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// What both answer: `Ok(real path)` or the refusal.
type Want = Result<String, Refused>;

#[test]
fn the_agent_and_the_rust_copy_answer_alike() {
    let l = Lab::new("alike");
    let home = l.home.to_str().expect("UTF-8").to_owned();
    let out = l.out.to_str().expect("UTF-8").to_owned();
    let none: &[String] = &[];
    let root = [out.clone()];
    let long = l.h(&"x".repeat(600));
    let too_long_name = "x".repeat(65);
    let cases: Vec<(String, &str, &[String], Want)> = vec![
        (l.h("proj"), "api", none, Ok(l.h("proj"))),
        ("~/proj".into(), "api", none, Ok(l.h("proj"))),
        (
            l.h("#(touch planted)"),
            "api",
            none,
            Ok(l.h("#(touch planted)")),
        ),
        (l.h("#{pane_id}x"), "api", none, Ok(l.h("#{pane_id}x"))),
        (l.h("a;"), "api", none, Ok(l.h("a;"))),
        (l.h("with space"), "api", none, Ok(l.h("with space"))),
        (l.h("proj/../proj"), "api", none, Err(Refused::BadFolder)),
        (l.h("./proj"), "api", none, Err(Refused::BadFolder)),
        ("proj".into(), "api", none, Err(Refused::BadFolder)),
        (
            format!("/{}", l.h("proj")),
            "api",
            none,
            Err(Refused::BadFolder),
        ),
        (l.h("pr\u{1}oj"), "api", none, Err(Refused::BadFolder)),
        (l.h("missing"), "api", none, Err(Refused::NoFolder)),
        // a link that leaves the home: its real path is what counts
        (l.h("link-out"), "api", none, Err(Refused::OutsideHome)),
        (l.h("link-out/work"), "api", none, Err(Refused::OutsideHome)),
        (out.clone(), "api", none, Err(Refused::OutsideHome)),
        // the same under a root
        (
            l.h("link-out/work"),
            "api",
            &root,
            Ok(format!("{out}/work")),
        ),
        ("/".into(), "api", none, Err(Refused::OutsideHome)),
        // the name, after the folder's form and before the folder's being there
        (l.h("proj"), "", none, Err(Refused::BadName)),
        (l.h("proj"), "a\\b", none, Err(Refused::BadName)),
        (l.h("proj"), "a\nb", none, Err(Refused::BadName)),
        (l.h("missing"), &too_long_name, none, Err(Refused::BadName)),
        (l.h("pr\u{1}oj"), "", none, Err(Refused::BadFolder)),
    ];
    // a table no shell ran would agree with anything
    assert!(!shells().is_empty(), "no sh or dash to run the agent with");
    for (folder, name, roots, want) in &cases {
        let rust =
            check(folder, name, Some(&home), roots).map(|p| p.to_str().expect("UTF-8").to_owned());
        assert_eq!(&rust, want, "rust: {folder:?} {name:?} {roots:?}");
        for shell in shells() {
            let a = agent(shell, &l.home, folder, name, roots);
            let want_word = want.as_ref().err().map(|r| r.word().to_owned());
            assert_eq!(
                a, want_word,
                "agent ({shell}): {folder:?} {name:?} {roots:?}"
            );
        }
    }
    // Rust's only rule: a folder at the wire's cap may have been cut there, and is refused before anything else; the agent, which is sent
    // a folder whole, does not know of it
    assert_eq!(
        check(&long, "api", Some(&home), none),
        Err(Refused::BadFolder)
    );
    for shell in shells() {
        assert_eq!(
            agent(shell, &l.home, &long, "api", none).as_deref(),
            Some("no_folder"),
            "{shell}"
        );
    }
    // and a C1 control: refused here, as bash refuses it in a UTF-8 locale; dash passes it (the agent's comment), and the client never sends one
    assert_eq!(
        check(&l.h("pr\u{85}oj"), "api", Some(&home), none),
        Err(Refused::BadFolder)
    );
    // no format of a folder's name ran: nothing was planted
    assert!(!l.home.join("planted").exists() && !Path::new("planted").exists());
}

/// Condition 2: what goes to -c is the real path that was checked, through literal: a link swapped after the check does not lead elsewhere,
/// and a real path may hold a `#` that the given one had not.
#[test]
fn the_tab_gets_the_real_path_checked_and_literal_of_it() {
    let l = Lab::new("real");
    let home = l.home.to_str().expect("UTF-8").to_owned();
    std::os::unix::fs::symlink(l.home.join("#{pane_id}x"), l.home.join("plain")).expect("symlink");
    let real = check(&l.h("plain"), "api", Some(&home), &[]).expect("in the home");
    assert_eq!(real, l.home.join("#{pane_id}x"));
    // the link swapped to leave the home after the check: the argv holds the path checked, not the link
    std::fs::remove_file(l.home.join("plain")).expect("rm");
    std::os::unix::fs::symlink(&l.out, l.home.join("plain")).expect("symlink");
    let id = daneel_proto::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
    let argv = crate::folder::tab_argv("main", &real, "continued", "/opt/sync-tool", &id, "END")
        .expect("UTF-8");
    let c = argv.iter().position(|a| a == "-c").expect("-c");
    assert_eq!(argv[c + 1], format!("{home}/##{{pane_id}}x"));
    assert!(
        !argv
            .iter()
            .any(|a| a.contains("plain") || a.contains("elsewhere")),
        "{argv:?}"
    );
}

/// The tab in a lab tmux 3.8a: tab_argv's -c, literal of the real path, opens the pane in that very folder, whatever `#` or `;` its name
/// holds, and no format of it runs (the plan's audit H2: `#(touch planted)`, `#{pane_id}x`); its program is the sync program's strict wrap
/// with the id alone; a refusal stays on the dead pane in words, a good end closes the tab. A stub stands in for the sync program.
#[test]
fn the_tab_opens_in_the_folder_itself_in_tmux() {
    if !daneel_lab::tmux_present() {
        return;
    }
    let l = Lab::new("tmux");
    let home = l.home.to_str().expect("UTF-8").to_owned();
    let stub = l.root.join("stub");
    // a file for each run of the stub, moved into place whole: several run at once, and in one shared log two of them joined on a line
    let calls = l.root.join("calls");
    std::fs::create_dir(&calls).expect("mkdir");
    let code = l.root.join("code");
    // written by another process: one this process wrote was "Text file busy" to the exec (daneel_lab::write_program)
    daneel_lab::write_program(
        &stub,
        &format!(
            "#!/bin/sh\nrc=$(cat '{k}')\nprintf '|%s' \"$@\" > '{c}'/.$$\nmv '{c}'/.$$ '{c}'/$$\n[ \"$rc\" = sleep ] && exec sleep 30\nexit \"$rc\"\n",
            c = calls.display(),
            k = code.display()
        ),
    );
    // a short socket path of the lab's own, never the live server's directory; the guard ends the server and its directory even when an
    // assertion below fails
    let dir = PathBuf::from(format!("/tmp/dt-{}/fr-{}", uid(), std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let sock = dir.join("s");
    let _guard = Ended(dir.clone());
    let tmux = |args: &[&str]| {
        let mut c = Command::new("tmux");
        c.arg("-S").arg(&sock).args(args);
        daneel_lab::lab_env(&mut c, &l.root);
        c.output().expect("tmux")
    };
    let up = tmux(&["-f", "/dev/null", "new-session", "-d", "-s", "m", "/bin/sh"]);
    assert!(up.status.success(), "{up:?}");
    tmux(&["set", "-g", "default-shell", "/bin/sh"]);
    let id = daneel_proto::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
    let end = crate::continue_here::tab_end();
    let open = |name: &str| {
        let real = check(&l.h(name), "continue", Some(&home), &[]).expect("in the home");
        let argv = crate::folder::tab_argv(
            "m",
            &real,
            "continue",
            stub.to_str().expect("UTF-8"),
            &id,
            &end,
        )
        .expect("UTF-8");
        let args: Vec<&str> = argv.iter().map(String::as_str).collect();
        let o = tmux(&args);
        assert!(o.status.success(), "{name:?}: {o:?}");
        (real, String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let show = |pane: &str, f: &str| {
        let o = tmux(&["display-message", "-p", "-t", pane, f]);
        String::from_utf8_lossy(&o.stdout)
            .trim_end_matches('\n')
            .to_owned()
    };
    // the whole entries there are (a name with a dot is one still being written)
    let ran = || -> Vec<String> {
        std::fs::read_dir(&calls)
            .expect("calls")
            .map(|e| e.expect("entry").path())
            .filter(|p| {
                let name = p.file_name().and_then(|n| n.to_str());
                name.is_some_and(|n| !n.starts_with('.'))
            })
            .map(|p| std::fs::read_to_string(p).expect("an entry"))
            .collect()
    };
    let every = std::time::Duration::from_millis(50);
    let within = std::time::Duration::from_secs(10);
    std::fs::write(&code, "sleep").expect("code");
    for name in ["#(touch planted)", "#{pane_id}x", "a;", "with space"] {
        let (real, pane) = open(name);
        assert_eq!(
            show(&pane, "#{pane_current_path}"),
            real.to_str().expect("UTF-8"),
            "{name:?}"
        );
        assert_eq!(show(&pane, "#{window_name}"), "continue", "{name:?}");
    }
    assert!(
        !l.home.join("planted").exists() && !l.root.join("planted").exists(),
        "a format of a folder's name ran"
    );
    // each has read its code before the next one is written
    let all_ran = |n: usize| {
        daneel_lab::until("the stubs to run", within, every, || match ran() {
            r if r.len() >= n => Ok(()),
            r => Err(format!("{r:?}")),
        });
    };
    all_ran(4);
    // a refusal, and claude's own failure: the dead pane stays, its end in words
    for (rc, words) in [
        ("21", "the hub gave no lease answer: nothing opened"),
        ("130", "the session ended with code 130"),
    ] {
        std::fs::write(&code, rc).expect("code");
        let (_, pane) = open("proj");
        daneel_lab::until("the pane's end", within, every, || {
            match show(&pane, "#{pane_dead} #{pane_dead_status}") {
                s if s == format!("1 {rc}") => Ok(()),
                s => Err(s),
            }
        });
        let said = show(&pane, "#{E:remain-on-exit-format}");
        assert!(
            said.starts_with(words) && said.ends_with("a key closes this tab"),
            "{rc}: {said:?}"
        );
    }
    // a good end: the tab goes
    std::fs::write(&code, "0").expect("code");
    let (_, pane) = open("proj");
    daneel_lab::until("the tab to close", within, every, || {
        let o = tmux(&["list-panes", "-a", "-F", "#{pane_id}"]);
        let ids = String::from_utf8_lossy(&o.stdout).into_owned();
        if ids.lines().any(|p| p == pane) {
            Err(ids)
        } else {
            Ok(())
        }
    });
    // condition 3: the program's words are the strict wrap's and the id, nothing else, in every tab
    all_ran(7);
    let log = ran();
    let want = format!("|wrap-strict|--resume|{}", id.as_str());
    assert_eq!(log.len(), 7, "{log:?}");
    assert!(log.iter().all(|c| *c == want), "{log:?}");
}

/// The lab's short socket directory is per user, as lab/tmux-lab.sh's: the uid as the id command says it.
fn uid() -> String {
    let o = Command::new("id").arg("-u").output().expect("id");
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

/// A lab tmux server's directory: dropped, its server ended and the directory removed.
struct Ended(PathBuf);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = Command::new("tmux")
            .arg("-S")
            .arg(self.0.join("s"))
            .arg("kill-server")
            .output();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
