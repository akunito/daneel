//! Names chosen by others (methodology handoff P1-5): one table of hostile text (daneel_lab::hostile) as the window names, pane titles and
//! working directories of another machine's panes, and every way Daneel passes them on: `ls` as text, as JSON and for fzf, and the name of
//! an export. None may act on a terminal, break a line or a field, run anything, or name a file outside the export folder. The panel and
//! the palette draw through daneel_term's frame, whose cells cannot hold such characters (crates/daneel-tui/src/props.rs checks them too).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

mod support;

use daneel_json::{Value, parse};
use daneel_lab::{acts, hostile};
use support::*;

fn strings<'v>(v: &'v Value, out: &mut Vec<&'v str>) {
    match v {
        Value::Str(s) => out.push(s),
        Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
        Value::Object(o) => o.iter().for_each(|(k, v)| {
            out.push(k);
            strings(v, out);
        }),
        _ => {}
    }
}

#[test]
fn names_chosen_by_others_stay_text() {
    let Some(l) = Lab::new("hostile", r#"{"interval_ms":500}"#) else {
        return;
    };
    let canary = l.h.path("canary");
    let corpus = hostile(&canary);
    let server =
        l.h.tmux("host-b", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let mut panes = Vec::with_capacity(corpus.len());
    // Set as a program sets them, with escape sequences that tmux takes as they are: tmux expands formats in some of its own arguments
    // (new-window -n and -c; measured), so a test that passed the names there would test tmux, not Daneel.
    l.h.tmux("host-b", &["set-option", "-g", "allow-rename", "on"]);
    let script = l.h.path("set-names");
    std::fs::write(
        &script,
        "cd \"$(cat \"$0.d/$1.dir\")\" || exit 1\nn=$(cat \"$0.d/$1.name\")\nprintf '\\033k%s\\033\\\\\\033]2;%s\\033\\\\' \"$n\" \"$n\"\nexec cat\n",
    )
    .expect("write");
    let names = l.h.path("set-names.d");
    std::fs::create_dir_all(&names).expect("mkdir");
    let canaries = || {
        let dir = canary.parent().expect("a folder");
        let stem = canary.file_name().and_then(|n| n.to_str()).expect("a name");
        std::fs::read_dir(dir)
            .expect("read")
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with(stem))
            .collect::<Vec<_>>()
    };
    for (i, s) in corpus.iter().enumerate() {
        // A directory of that name: no `/`, and at most 255 bytes.
        let mut name: String = s.replace('/', "_");
        while name.len() > 200 {
            name.pop();
        }
        let dir =
            l.h.path(&format!("d{i}"))
                .join(if name == ".." || name.is_empty() {
                    "_"
                } else {
                    &name
                });
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            names.join(format!("{i}.dir")),
            dir.as_os_str().as_encoded_bytes(),
        )
        .expect("write");
        std::fs::write(names.join(format!("{i}.name")), s).expect("write");
        let command = format!("exec sh {} {i}", script.display());
        let pane = l.h.tmux(
            "host-b",
            &["new-window", "-d", "-P", "-F", "#{pane_id}", &command],
        );
        panes.push(pane.trim().to_owned());
    }
    for pane in &panes {
        let what = format!("{pane} named");
        daneel_lab::until(
            &what,
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let c = l.h.tmux(
                    "host-b",
                    &[
                        "display-message",
                        "-p",
                        "-t",
                        pane,
                        "#{pane_current_command}",
                    ],
                );
                if c == "cat" { Ok(()) } else { Err(c) }
            },
        );
    }
    // tmux turns the # of a name that a program sets into _ (measured on 3.7b and 3.8a), which left #(…) untested: those go in through
    // rename-window and select-pane -T, whose formats make ## a # and leave #[ as it is (measured), so every other # is doubled.
    for (i, s) in corpus.iter().enumerate().filter(|(_, s)| s.contains('#')) {
        let mut d = String::with_capacity(s.len() * 2);
        let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            d.push(c);
            if c == '#' && it.peek() != Some(&'[') {
                d.push('#');
            }
        }
        l.h.tmux("host-b", &["rename-window", "-t", &panes[i], "--", &d]);
        l.h.tmux("host-b", &["select-pane", "-t", &panes[i], "-T", &d]);
    }
    assert!(
        canaries().is_empty(),
        "the setup ran a name: {:?}",
        canaries()
    );
    // The ones that would run something are what tmux holds as the window's name and the pane's title (audit: without this, an
    // escape that stopped taking effect would leave the canaries nothing to catch).
    let mark = canary.display().to_string();
    for (i, s) in corpus
        .iter()
        .enumerate()
        .filter(|(_, s)| s.contains(&mark) || s.contains('#'))
    {
        let what = format!("{} named as entry {i}", panes[i]);
        // what a program names with an escape, tmux keeps with each \ doubled (measured on 3.7b and 3.8a); the # ones went in by command
        let want = if s.contains('#') {
            s.clone()
        } else {
            s.replace('\\', "\\\\")
        };
        daneel_lab::until(
            &what,
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(20),
            || {
                let name = l.h.tmux(
                    "host-b",
                    &["display-message", "-p", "-t", &panes[i], "#{window_name}"],
                );
                let title = l.h.tmux(
                    "host-b",
                    &["display-message", "-p", "-t", &panes[i], "#{pane_title}"],
                );
                if name == want && title == want {
                    Ok(())
                } else {
                    Err(format!("{name:?} / {title:?}"))
                }
            },
        );
    }
    let run = |args: &[&str]| {
        let o = l.daneel(args).output().expect("spawn");
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8(o.stdout).expect("UTF-8")
    };

    let text = run(&["ls"]);
    let mut seen = 0;
    for line in text.lines() {
        assert!(
            line.starts_with("host-a  ") || line.starts_with("host-b  "),
            "a line broken in two: {line:?}"
        );
        assert!(!line.chars().any(acts), "{line:?}");
        seen += usize::from(line.starts_with("host-b  "));
    }
    assert!(seen > corpus.len(), "{text}");

    let json = parse(run(&["--json", "ls"]).trim_end()).expect("JSON");
    let mut all = Vec::new();
    strings(&json, &mut all);
    assert!(all.iter().all(|s| !s.chars().any(acts)), "{json}");
    assert!(
        all.iter().any(|s| s.contains("日本語の名前")),
        "the names are there, as text: {json}"
    );

    for line in run(&["--format", "fzf", "ls"]).lines() {
        assert_eq!(line.split('\t').count(), 6, "{line:?}");
        assert!(!line.chars().any(|c| c != '\t' && acts(c)), "{line:?}");
    }

    let folder = l.h.path("exports");
    for pane in &panes {
        let id = pane.trim_start_matches('%');
        let o = l
            .daneel(&["--json", "export", "host-b", server.trim(), id])
            .env("XDG_DOWNLOAD_DIR", &folder)
            .output()
            .expect("spawn");
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(
            o.status.success(),
            "{out} {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let v = parse(out.trim_end()).expect("JSON");
        let path = v
            .get("data")
            .and_then(|d| d.get("path"))
            .and_then(Value::as_str)
            .expect("path");
        let path = std::path::Path::new(path);
        let name = path.file_name().and_then(|n| n.to_str()).expect("a name");
        assert!(
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                && !name.starts_with(['.', '-']),
            "{name:?}"
        );
        assert_eq!(
            path.parent(),
            Some(folder.join("daneel").as_path()),
            "{path:?}"
        );
    }

    std::thread::sleep(std::time::Duration::from_millis(500)); // sleep: a #() job started by the last step runs in the background; time for it to show
    let ran = canaries();
    assert!(ran.is_empty(), "something ran a name: {ran:?}");
}
