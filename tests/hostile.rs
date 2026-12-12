//! Names chosen by others (methodology handoff P1-5): one table of hostile text (daneel_lab::hostile) as the window names, pane titles and
//! working directories of another machine's panes, and every way Daneel passes them on: `ls` as text, as JSON and for fzf, and the name of
//! an export. None may act on a terminal, break a line or a field, run anything, or name a file outside the export folder. The panel and
//! the palette draw through daneel_term's frame, whose cells cannot hold such characters (crates/daneel-tui/src/props.rs checks them too).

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
        let dir = dir.to_str().expect("utf-8");
        let window = |name: &str| {
            let a = [
                "new-window",
                "-d",
                "-P",
                "-F",
                "#{pane_id}",
                "-c",
                dir,
                "-n",
                name,
                "exec cat",
            ];
            l.h.try_tmux("host-b", &a)
        };
        // tmux refuses some names itself (measured on 3.7b: "invalid window name" for one with a line end): then the title and the path have it.
        let pane = window(s).or_else(|_| window("refused")).expect("a window");
        let pane = pane.trim().to_owned();
        l.h.tmux("host-b", &["select-pane", "-t", &pane, "-T", s]);
        panes.push(pane);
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

    let dir = canary.parent().expect("a folder");
    let stem = canary.file_name().and_then(|n| n.to_str()).expect("a name");
    let ran: Vec<_> = std::fs::read_dir(dir)
        .expect("read")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with(stem))
        .collect();
    assert!(ran.is_empty(), "something ran a name: {ran:?}");
}
