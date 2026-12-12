//! `daneel export` of a pane of this machine, on a lab tmux server: what reaches the file, and what never does.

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
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !lab
            .h
            .tmux("here", &["capture-pane", "-p", "-t", &pane])
            .contains("link")
        {
            assert!(std::time::Instant::now() < end, "the pane never printed");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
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
        (h.server.clone(), "%1".to_owned(), (2, "usage")),
        (h.server.clone(), "-e".to_owned(), (2, "usage")),
        ("$(id)".to_owned(), h.pane.clone(), (2, "usage")),
    ] {
        let (rc, v) = h.export_as("here", &server, &pane, &[]);
        assert_eq!((rc, code(&v)), want, "{server} {pane}: {v}");
    }
    let (rc, v) = h.export_as("host-a", &h.server, &h.pane, &[]);
    assert_eq!(rc, 2, "{v}");
    for args in [
        &["--format", "fzf"][..],
        &["--format", "html"],
        &["--format"],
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
    // A tab that shows another machine's pane.
    h.lab.h.tmux(
        "here",
        &[
            "set-option",
            "-w",
            "-t",
            &format!("%{}", h.pane),
            "@daneel_host",
            "host-b",
        ],
    );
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
