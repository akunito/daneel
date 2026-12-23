//! Continue here's tab on a real client (a server whose client is in a pane of another one): a refusal of the strict wrap stays on the dead
//! pane, its words on the person's screen, and a key of the person's closes it (measured on 3.8a: send-keys to the dead pane does not).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::desk;

#[test]
fn a_refusal_stays_in_words_until_a_key() {
    let Some(d) = desk("continue-tab") else {
        return;
    };
    let sync = d.here.root().join("sync");
    daneel_lab::write_program(&sync, "#!/bin/sh\nexit 21\n");
    let id =
        daneel_client::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
    let folder = std::fs::canonicalize(d.here.root()).expect("a folder");
    let argv = daneel_client::folder::tab_argv(
        "lab",
        &folder,
        "continue",
        sync.to_str().expect("UTF-8"),
        &id,
        &daneel_client::continue_here::tab_end(),
    )
    .expect("UTF-8");
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let pane = d.here.ok(&args);
    d.here.wait(
        &[
            "display-message",
            "-p",
            "-t",
            &pane,
            "#{pane_dead} #{pane_dead_status}",
        ],
        |t| t.trim() == "1 21",
    );
    // the words, on the person's screen, then a key of theirs
    d.out.press_when(
        "lab:0",
        "the hub gave no lease answer: nothing opened · a key closes this tab",
        &["x"],
    );
    d.here.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
        !t.lines().any(|l| l == pane)
    });
}
