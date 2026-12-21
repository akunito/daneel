#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
use daneel_engine::TmuxCommand;
use daneel_lab::{Server, tmux_present};

const SECRET: &str = "hunter2 «x»";

#[test]
fn printing_a_command_hides_its_payload() {
    for c in [
        TmuxCommand::send_text(3, SECRET),
        TmuxCommand::send_key(3, SECRET),
        TmuxCommand::set_buffer("b", SECRET),
    ] {
        let printed = format!("{c} {c:?}");
        assert!(
            !printed.contains("hunter2") && printed.contains("«redacted»"),
            "{printed}"
        );
        assert_eq!(c.argv().last(), Some(SECRET));
    }
    assert_eq!(
        TmuxCommand::send_text(3, "x").to_string(),
        "send-keys -t %3 -l -- «redacted»"
    );
}

/// tmux receives the payload as it is, whatever it looks like.
#[test]
fn payloads_reach_the_pane_unchanged() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("payload");
    s.ok(&[
        "new-session",
        "-d",
        "-s",
        "cat",
        "-x",
        "80",
        "-y",
        "24",
        "cat",
    ]);
    let id: u32 = s.ok(&["display-message", "-p", "-t", "cat:", "#{pane_id}"])[1..]
        .parse()
        .expect("pane id");
    let run = |c: &TmuxCommand| s.ok(&c.argv().collect::<Vec<_>>());
    for text in [
        "-x --flag",
        "Enter",
        "C-c",
        "#{pid} $(id) `x`",
        "a 'b' \"c\" \\d",
    ] {
        run(&TmuxCommand::send_text(id, text));
        run(&TmuxCommand::send_key(id, "Enter"));
        // Typed, and then repeated by cat.
        s.wait(&["capture-pane", "-p", "-t", "cat:"], |f| {
            f.lines().filter(|l| *l == text).count() == 2
        });
        run(&TmuxCommand::set_buffer("b", text));
        assert_eq!(s.ok(&["show-buffer", "-b", "b"]), text);
    }
}

/// A `;` at the end of an argument separates commands in tmux; a payload that ends in one must not be cut or run anything.
#[test]
fn a_trailing_semicolon_is_text() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("semi");
    s.ok(&[
        "new-session",
        "-d",
        "-s",
        "cat",
        "-x",
        "80",
        "-y",
        "24",
        "cat",
    ]);
    let id: u32 = s.ok(&["display-message", "-p", "-t", "cat:", "#{pane_id}"])[1..]
        .parse()
        .expect("pane id");
    for text in ["x;", ";", r"a\;", "a;;"] {
        let c = TmuxCommand::send_text(id, text);
        s.ok(&c.argv().collect::<Vec<_>>());
        s.ok(&TmuxCommand::send_key(id, "Enter")
            .argv()
            .collect::<Vec<_>>());
        s.wait(&["capture-pane", "-p", "-t", "cat:"], |f| {
            f.lines().filter(|l| *l == text).count() == 2
        });
    }
}
