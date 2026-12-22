//! `daneel export` of a pane of this machine, on a lab tmux server: what reaches the file, and what never does.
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
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use support::*;

/// What the pane prints: secrets of two kinds, a colour, a title, a hyperlink that carries a password, and a C1 CSI (U+009B: tmux keeps it as text,
/// measured on 3.7b by the step audit).
const SHOWN: &str = concat!(
    r"printf 'API_",
    r"KEY=CANARY",
    r"secret123\nAuthorization: Bearer CANARYtoken456789\n\033[31mred\033[0m\033]0;TITLE\007\033]8;;https://u:CANARYurl@x\033\\link\033]8;;\033\\\nC1\302\23331mX\n'; exec cat"
);

struct Here {
    lab: Lab,
    server: String,
    pane: String,
}

impl Here {
    fn new(test: &str) -> Option<Self> {
        let lab = Lab::with(test, r#"{"interval_ms":500}"#, &["here"], |h| {
            format!(
                r#","self":{{"name":"here"}},"tmux":{{"socket":"{}"}}"#,
                h.path("here/tmux").display()
            )
        })?;
        let pane = lab.h.tmux(
            "here",
            &["new-window", "-d", "-P", "-F", "#{pane_id}", SHOWN],
        );
        let server = lab
            .h
            .tmux("here", &["display-message", "-p", "#{pid}-#{start_time}"]);
        daneel_lab::until(
            "the pane to print",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let c = lab.h.tmux("here", &["capture-pane", "-p", "-t", &pane]);
                if c.contains("link") { Ok(()) } else { Err(c) }
            },
        );
        let pane = pane.trim_start_matches('%').to_owned();
        Some(Here { lab, server, pane })
    }

    /// `--json export here SERVER PANE extra…`: exit code and the envelope, which is all of stdout.
    #[track_caller]
    fn export(&self, extra: &[&str]) -> (i32, Value) {
        self.export_as("here", &self.server, &self.pane, extra)
    }

    #[track_caller]
    fn export_as(&self, host: &str, server: &str, pane: &str, extra: &[&str]) -> (i32, Value) {
        let o = self
            .lab
            .daneel(&[&["--json", "export", host, server, pane], extra].concat())
            .output()
            .expect("spawn");
        let text = String::from_utf8(o.stdout).expect("UTF-8");
        assert!(
            text.ends_with('\n') && text.lines().count() == 1,
            "{text:?}"
        );
        assert!(
            o.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        (
            o.status.code().expect("exit"),
            parse(text.trim_end()).expect("JSON"),
        )
    }
}

fn data<'v>(v: &'v Value, k: &str) -> &'v Value {
    v.get("data")
        .and_then(|d| d.get(k))
        .unwrap_or_else(|| panic!("no {k}: {v}"))
}

fn code(v: &Value) -> &str {
    v.get("error")
        .and_then(|e| e.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn mode(p: &Path) -> u32 {
    std::fs::metadata(p).expect("stat").permissions().mode() & 0o777
}

#[test]
fn a_pane_into_a_file_without_its_secrets() {
    let Some(h) = Here::new("ex1") else {
        return;
    };
    let (rc, v) = h.export(&[]);
    assert_eq!(rc, 0, "{v}");
    let path = data(&v, "path").as_str().expect("path").to_owned();
    let dir = h.lab.h.path("Downloads/daneel");
    assert!(
        path.starts_with(dir.to_str().unwrap()) && path.ends_with(".txt"),
        "{path}"
    );
    let name = Path::new(&path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(name.starts_with("here_"), "{name}");
    assert_eq!((mode(&dir), mode(Path::new(&path))), (0o700, 0o600));
    let text = std::fs::read_to_string(&path).expect("read");
    // Without -e tmux gives no escape sequence at all; the C1 one is text to it.
    for gone in ["CANARY", "\u{9b}"] {
        assert!(!text.contains(gone), "{gone:?} in {text:?}");
    }
    assert!(text.contains("C1X"), "{text:?}");
    for kept in [
        "API_KEY=«redacted:api_key»",
        "Authorization: Bearer «redacted:bearer»",
        "red",
        "link",
    ] {
        assert!(text.contains(kept), "{kept:?} not in {text:?}");
    }
    assert!(text.ends_with("C1X\n"), "{text:?}");
    assert_eq!(
        data(&v, "redactions").to_string(),
        r#"{"api_key":1,"bearer":1}"#
    );
    assert_eq!(data(&v, "cut").as_bool(), Some(false));

    // Coloured: the colour stays, the title and the link (with its password) do not.
    let (rc, v) = h.export(&["--format", "ansi"]);
    assert_eq!(rc, 0, "{v}");
    let ansi = std::fs::read_to_string(data(&v, "path").as_str().unwrap()).expect("read");
    assert!(
        ansi.contains("\x1b[31mred") && ansi.ends_with("\x1b[0m\n"),
        "{ansi:?}"
    );
    assert!(
        !ansi.contains("CANARY") && !ansi.contains("]8;") && !ansi.contains('\u{9b}'),
        "{ansi:?}"
    );
    // Panel item 9: a Markdown transcript, the plain text redacted in a fence, under a heading of the pane
    let (rc, v) = h.export(&["--format", "md"]);
    assert_eq!(rc, 0, "{v}");
    let p = data(&v, "path").as_str().unwrap().to_owned();
    let md = std::fs::read_to_string(&p).expect("read");
    assert!(p.ends_with(".md"), "{p}");
    assert!(md.starts_with("# here "), "{md:?}");
    assert!(
        md.contains("\n```text\nAPI_KEY=«redacted:api_key»\n"),
        "{md:?}"
    );
    assert!(
        md.ends_with("C1X\n```\n") && !md.contains("CANARY"),
        "{md:?}"
    );
    assert!(md.contains("2 redacted: api_key, bearer"), "{md:?}");
    // the tab menu's Copy as Markdown: --copy, onto tmux's buffer (and a client's clipboard: none here, which it says), no file
    let files = || std::fs::read_dir(&dir).map_or(0, Iterator::count);
    let before = files();
    let (rc, v) = h.export(&["--format", "md", "--copy"]);
    assert_eq!(files(), before, "a file was written");
    assert_eq!(rc, 0, "{v}");
    assert_eq!(data(&v, "clipboard").as_bool(), Some(false), "{v}");
    assert!(v.get("data").and_then(|d| d.get("path")).is_none(), "{v}");
    let buffer = h.lab.h.tmux("here", &["show-buffer"]);
    assert!(
        buffer.starts_with("# here ")
            && buffer.contains("API_KEY=«redacted:api_key»")
            && !buffer.contains("CANARY"),
        "{buffer:?}"
    );
    // Even without redaction a hyperlink, and the password in its URL, never reach a file: tmux 3.7b gives them with -e.
    let (rc, v) = h.export(&["--format", "ansi", "--no-redact", "--out", "-"]);
    assert_eq!(rc, 0, "{v}");
    let t = data(&v, "text").as_str().unwrap();
    assert!(
        t.contains("CANARYsecret123") && !t.contains("CANARYurl") && !t.contains("]8;"),
        "{t:?}"
    );

    // To stdout as it is, and what was taken out on stderr.
    let o = h
        .lab
        .daneel(&["export", "here", &h.server, &h.pane, "--out", "-"])
        .output()
        .expect("spawn");
    let (out, err) = (
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr),
    );
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(
        out.starts_with("API_KEY=«redacted:api_key»\n") && !out.contains("CANARY"),
        "{out:?}"
    );
    assert!(err.contains("2 redacted: api_key, bearer"), "{err:?}");

    // To stdout, in the envelope.
    let (rc, v) = h.export(&["--out", "-"]);
    assert_eq!(rc, 0, "{v}");
    let t = data(&v, "text").as_str().unwrap();
    assert!(
        t.contains("«redacted:api_key»") && !t.contains("CANARY"),
        "{t:?}"
    );

    // Only redaction takes them out: without it they are there (the check above can fail).
    let raw = h.lab.h.path("raw.txt");
    let (rc, v) = h.export(&["--no-redact", "--out", raw.to_str().unwrap()]);
    assert_eq!(rc, 0, "{v}");
    let t = std::fs::read_to_string(&raw).expect("read");
    assert!(
        t.contains("CANARYsecret123") && t.contains("CANARYtoken456789"),
        "{t:?}"
    );
    assert_eq!(data(&v, "redactions").to_string(), "{}");

    // --out never overwrites, and says it is for a person to choose.
    std::fs::write(&raw, "mine").unwrap();
    let (rc, v) = h.export(&["--out", raw.to_str().unwrap()]);
    assert_eq!((rc, code(&v)), (3, "file_exists"), "{v}");
    assert_eq!(std::fs::read_to_string(&raw).unwrap(), "mine");
}

#[test]
fn what_it_refuses() {
    let Some(h) = Here::new("ex2") else {
        return;
    };
    let pid = h.server.split('-').next().unwrap();
    for (server, pane, want) in [
        (format!("{pid}-1"), h.pane.clone(), (1, "pane_gone")),
        (h.server.clone(), "999".to_owned(), (1, "pane_gone")),
        ("1;x".to_owned(), h.pane.clone(), (2, "usage")),
        // tmux's %N is a pane number (hand check); a bare % or %x is none
        (h.server.clone(), "%".to_owned(), (2, "usage")),
        (h.server.clone(), "%x".to_owned(), (2, "usage")),
        (h.server.clone(), "-e".to_owned(), (2, "usage")),
        ("$(id)".to_owned(), h.pane.clone(), (2, "usage")),
    ] {
        let (rc, v) = h.export_as("here", &server, &pane, &[]);
        assert_eq!((rc, code(&v)), want, "{server} {pane}: {v}");
    }
    // Only a host of the configuration (another machine's pane: a_pane_of_another_machine).
    let (rc, v) = h.export_as("host-z", &h.server, &h.pane, &[]);
    assert_eq!((rc, code(&v)), (2, "usage"), "{v}");
    for args in [
        &["--format", "fzf"][..],
        &["--format", "html"],
        &["--format"],
        &["--copy", "--out", "-"],
        &["--copy", "--copy"],
    ] {
        let (rc, v) = h.export(args);
        assert_eq!((rc, code(&v)), (2, "usage"), "{args:?}: {v}");
    }
    let o = h
        .lab
        .daneel(&["ls", "--no-redact"])
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(2));
    let o = h.lab.daneel(&["ls", "--copy"]).output().expect("spawn");
    assert_eq!(o.status.code(), Some(2));
    // A tab that shows another machine's pane.
    let pane = format!("%{}", h.pane);
    daneel_lab::view_tab(|a| h.lab.h.tmux("here", a), &pane, "host-b/1-1/7");
    let (rc, v) = h.export(&[]);
    assert_eq!((rc, code(&v)), (2, "usage"), "{v}");
    assert!(
        !h.lab
            .h
            .path("Downloads/daneel")
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some())
    );
}

#[test]
fn the_folder_is_the_users_and_only_theirs() {
    let Some(h) = Here::new("ex3") else {
        return;
    };
    // In the user's own language, as xdg-user-dirs writes it.
    std::fs::write(
        h.lab.h.path("c/user-dirs.dirs"),
        "# made by hand\nXDG_DOWNLOAD_DIR=\"$HOME/Descargas\"\n",
    )
    .unwrap();
    let (rc, v) = h.export(&[]);
    assert_eq!(rc, 0, "{v}");
    let dir = h.lab.h.path("Descargas/daneel");
    assert!(
        data(&v, "path")
            .as_str()
            .unwrap()
            .starts_with(dir.to_str().unwrap()),
        "{v}"
    );
    assert!(!h.lab.h.path("Downloads").exists());
    // Somebody else could put files in it: not used.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o770)).unwrap();
    let (rc, v) = h.export(&[]);
    assert_eq!((rc, code(&v)), (3, "folder_not_private"), "{v}");
    assert!(v.get("error").and_then(|e| e.get("human")).is_some(), "{v}");
    // A link in its place is not followed.
    std::fs::remove_dir_all(&dir).unwrap();
    let elsewhere = h.lab.h.path("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();
    let (rc, v) = h.export(&[]);
    assert_eq!((rc, code(&v)), (3, "folder_not_private"), "{v}");
    assert_eq!(elsewhere.read_dir().unwrap().count(), 0);
}

/// Seen from another machine, the user's own window is also in a view session; tmux judged the pane there (it was the session used last) and the
/// export was refused (step audit, measured on 3.7b).
#[test]
fn a_pane_that_another_machine_looks_at() {
    let Some(h) = Here::new("ex4") else {
        return;
    };
    let window = h.lab.h.tmux(
        "here",
        &[
            "display-message",
            "-p",
            "-t",
            &format!("%{}", h.pane),
            "#{window_id}",
        ],
    );
    h.lab.h.tmux(
        "here",
        &["new-session", "-d", "-s", "_dnl_1", "-n", "v", "exec cat"],
    );
    h.lab
        .h
        .tmux("here", &["link-window", "-s", &window, "-t", "_dnl_1:9"]);
    let (rc, v) = h.export(&[]);
    assert_eq!(rc, 0, "{v}");
    // And `--out` takes no option for a file, nor --no-redact twice.
    for args in [&["--out", "--json"][..], &["--no-redact", "--no-redact"]] {
        let (rc, v) = h.export(args);
        assert_eq!((rc, code(&v)), (2, "usage"), "{args:?}: {v}");
    }
}

/// A pane of host-b, over ssh to its agent: the same file as for one of this machine, named after host-b, with the secrets taken out here.
#[test]
fn a_pane_of_another_machine() {
    let Some(h) = Here::new("ex5") else {
        return;
    };
    let t = |args: &[&str]| h.lab.h.tmux("host-b", args);
    let pane = t(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-n",
        "Build2 x",
        SHOWN,
    ]);
    let server = t(&["display-message", "-p", "#{pid}-#{start_time}"]);
    daneel_lab::until(
        "the pane to print",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let c = t(&["capture-pane", "-p", "-t", &pane]);
            if c.contains("link") { Ok(()) } else { Err(c) }
        },
    );
    let pane = pane.trim_start_matches('%').to_owned();
    let (rc, v) = h.export_as("host-b", &server, &pane, &[]);
    assert_eq!(rc, 0, "{v}");
    let path = data(&v, "path").as_str().expect("path").to_owned();
    let name = Path::new(&path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    // The window's name as it is (an agent once turned capitals and digits into _).
    let index = t(&[
        "display-message",
        "-p",
        "-t",
        &format!("%{pane}"),
        "#{window_index}",
    ]);
    assert!(
        name.starts_with(&format!("host-b_Build2_x_{index}_")),
        "{name}"
    );
    let text = std::fs::read_to_string(&path).expect("read");
    assert!(
        text.starts_with("API_KEY=«redacted:api_key»\nAuthorization: Bearer «redacted:bearer»\n")
            && text.ends_with("C1X\n")
            && !text.contains("CANARY")
            && !text.contains("daneel-"),
        "{text:?}"
    );
    let (rc, v) = h.export_as(
        "host-b",
        &server,
        &pane,
        &["--format", "ansi", "--no-redact", "--out", "-"],
    );
    assert_eq!(rc, 0, "{v}");
    let t2 = data(&v, "text").as_str().unwrap();
    assert!(
        t2.contains("\x1b[31mred") && t2.contains("CANARYsecret123") && !t2.contains("CANARYurl"),
        "{t2:?}"
    );
    // Another server by now, and a pane that is not there.
    let other = format!("{}-1", server.split('-').next().unwrap());
    for (s, p, says) in [
        (&other, &pane[..], "started again"),
        (&server, "999", "no pane %999 on host-b"),
    ] {
        let (rc, v) = h.export_as("host-b", s, p, &[]);
        assert_eq!((rc, code(&v)), (1, "pane_gone"), "{v}");
        assert!(v.to_string().contains(says), "{v}");
    }
    // A tab of host-b's that shows a pane of yet another machine: that one is exported where it runs.
    daneel_lab::view_tab(t, &format!("%{pane}"), "host-c/1-1/7");
    let (rc, v) = h.export_as("host-b", &server, &pane, &[]);
    assert_eq!((rc, code(&v)), (2, "usage"), "{v}");
}

/// A secret a program broke over two rows itself (hand check, 2026-12-14: zsh's line editor writes a row's last column and then a newline of its
/// own, so tmux marks no wrap and `-J` joins nothing): here and on another machine, through its agent.
#[test]
fn a_secret_a_program_broke_over_two_rows() {
    let Some(h) = Here::new("ex10") else {
        return;
    };
    for host in ["here", "host-b"] {
        let t = |args: &[&str]| h.lab.h.tmux(host, args);
        let pane = t(&["new-window", "-d", "-P", "-F", "#{pane_id}", "exec cat"]);
        let width: usize = t(&["display-message", "-p", "-t", &pane, "#{pane_width}"])
            .parse()
            .expect("width");
        // the row ends at the pane's last column in the middle of the name: no wrap mark, a newline of its own
        let row = format!("{} API_KE", "x".repeat(width - 7));
        let printed = format!("printf '%s\\nY=CANARYwrap123notreal\\nafter\\n' '{row}'; exec cat");
        t(&["respawn-pane", "-k", "-t", &pane, &printed]);
        daneel_lab::until(
            "the pane to print",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let c = t(&["capture-pane", "-p", "-J", "-t", &pane]);
                if c.contains("after") { Ok(()) } else { Err(c) }
            },
        );
        assert!(
            t(&["capture-pane", "-p", "-J", "-t", &pane]).contains(&format!("{row}\nY=CANARY"))
        );
        let server = t(&["display-message", "-p", "#{pid}-#{start_time}"]);
        let (rc, v) = h.export_as(host, &server, pane.trim_start_matches('%'), &["--out", "-"]);
        assert_eq!(rc, 0, "{v}");
        let text = data(&v, "text").as_str().unwrap();
        assert!(
            !text.contains("CANARY") && text.contains(&format!("{row}Y=«redacted:api_key»\nafter")),
            "{host}: {text:?}"
        );
    }
}

/// The agent's answer ends with a line of the nonce; an answer without it was cut, and nothing is written. The same answer with the line is taken
/// (the check can pass).
#[test]
fn an_answer_cut_short_is_no_file() {
    let Some(h) = Here::new("ex6") else {
        return;
    };
    let fake = |end: bool| {
        format!(
            "#!/bin/sh\n[ \"$1\" = history ] || exit 2\nprintf '1-1\\n1\\t0\\tw\\ndaneel-history-%s\\nsome text\\n' \"$6\"\n{}",
            if end {
                "printf 'daneel-end-%s\\n' \"$6\"\n"
            } else {
                ""
            }
        )
    };
    h.lab.h.install_agent("host-b", &fake(false));
    let (rc, v) = h.export_as("host-b", "1-1", "0", &["--out", "-"]);
    assert_eq!(code(&v), "agent_error", "{v}");
    assert!(v.to_string().contains("cut short") && rc != 0, "{v}");
    h.lab.h.install_agent("host-b", &fake(true));
    let (rc, v) = h.export_as("host-b", "1-1", "0", &["--out", "-"]);
    assert_eq!(rc, 0, "{v}");
    assert_eq!(data(&v, "text").as_str(), Some("some text\n"), "{v}");
}

/// What the agent says when it fails never shows the pane's text, which is not redacted yet and may hold escape sequences for the terminal: only
/// an `ERR` code, or how it ended. A timeout is taken again with fewer lines.
#[test]
fn an_agent_that_fails_shows_nothing_of_the_pane() {
    let Some(h) = Here::new("ex7") else {
        return;
    };
    let head = "printf '1-1\\n1\\t0\\tw\\ndaneel-history-%s\\nAPI_KEY=CANARYsecret123 \\033]52;c;eA==\\007\\n' \"$6\"";
    for (tail, says) in [
        ("echo ERR tmux_timeout; exit 1", "took too long"),
        ("echo ERR tmux_error; exit 1", "its agent says tmux_error"),
        ("exit 1", "ended with status 1"),
        // ssh's own status then: 255 (measured with this OpenSSH).
        ("kill -9 $$", "ssh failed"),
    ] {
        h.lab.h.install_agent(
            "host-b",
            &format!("#!/bin/sh\n[ \"$1\" = history ] || exit 2\n{head}\n{tail}\n"),
        );
        let (rc, v) = h.export_as("host-b", "1-1", "0", &["--out", "-"]);
        let text = v.to_string();
        assert!(rc != 0 && text.contains(says), "{tail}: {text}");
        assert!(
            !text.contains("CANARY") && !text.contains("]52") && !text.contains("API_KEY"),
            "{tail}: {text}"
        );
    }
    // Something a login shell prints before the answer is not shown either.
    h.lab.h.install_agent(
        "host-b",
        "#!/bin/sh\necho 'welcome CANARYbanner'\nprintf 'daneel-history-%s\\nx\\ndaneel-end-%s\\n' \"$6\" \"$6\"\n",
    );
    let (_, v) = h.export_as("host-b", "1-1", "0", &["--out", "-"]);
    assert!(
        code(&v) == "agent_error" && !v.to_string().contains("CANARY"),
        "{v}"
    );
    // A whole history that takes too long is asked again for its newest lines: what comes is said to be cut.
    h.lab.h.install_agent(
        "host-b",
        "#!/bin/sh\nif [ \"$5\" = - ]; then echo ERR tmux_timeout; exit 1; fi\nprintf '1-1\\n1\\t0\\tw\\ndaneel-history-%s\\nnewest %s\\ndaneel-end-%s\\n' \"$6\" \"$5\" \"$6\"\n",
    );
    let (rc, v) = h.export_as("host-b", "1-1", "0", &["--out", "-"]);
    assert_eq!(rc, 0, "{v}");
    assert_eq!(data(&v, "text").as_str(), Some("newest 200000\n"), "{v}");
    assert_eq!(data(&v, "cut").as_bool(), Some(true), "{v}");
}

/// export.format, export.dir and privacy.redact_export say how and where; --format and --no-redact still do, once.
#[test]
fn the_settings_say_how_and_where() {
    let Some(h) = Here::new("ex9") else {
        return;
    };
    std::fs::write(
        h.lab.h.path("c/daneel/local.toml"),
        "[export]\nformat = \"ansi\"\ndir = \"~/out/x\"\n[privacy]\nredact_export = false\n",
    )
    .unwrap();
    let (rc, v) = h.export(&[]);
    assert_eq!(rc, 0, "{v}");
    let path = data(&v, "path").as_str().expect("path").to_owned();
    let dir = h.lab.h.path("out/x");
    assert!(
        path.starts_with(dir.to_str().unwrap()) && path.ends_with(".ansi"),
        "{path}"
    );
    assert_eq!(mode(&dir), 0o700);
    assert!(
        std::fs::read_to_string(&path)
            .expect("read")
            .contains("CANARY"),
        "not redacted"
    );
    assert!(!h.lab.h.path("Downloads").exists());
    // --format still decides, for one export
    let (rc, v) = h.export(&["--format", "txt"]);
    assert_eq!(rc, 0, "{v}");
    assert!(
        data(&v, "path").as_str().expect("path").ends_with(".txt"),
        "{v}"
    );
}
