//! Continue here's lease question against a stub sync program that records its argv and answers as the contract says: only `lease ID` is
//! asked (no fetch: the strict wrap fetches), each answer but a free lease is refused, a lease this machine holds included.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_client::continue_here::ask;
use daneel_proto::SessionId;
use std::path::PathBuf;

const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

struct Lab {
    root: PathBuf,
    sync: String,
}

impl Lab {
    /// The stub's answer to lease: `RC [LINE…]`.
    fn new(tag: &str, answer: &str) -> Self {
        let tmp = std::fs::canonicalize(std::env::temp_dir()).expect("a temp dir");
        let root = tmp.join(format!("daneel-continue-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("mkdir");
        std::fs::write(root.join("answer"), answer).expect("answer");
        let sync = root.join("sync");
        std::fs::write(
            &sync,
            format!(
                "#!/bin/sh\nprintf '|%s' \"$@\" >> '{log}'\necho >> '{log}'\nset -- $(cat '{a}')\nrc=$1\nshift\n[ $# -gt 0 ] && printf '%s\\n' \"$*\"\nexit \"$rc\"\n",
                log = root.join("calls").display(),
                a = root.join("answer").display()
            ),
        )
        .expect("stub");
        std::fs::set_permissions(&sync, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .expect("chmod");
        Self {
            sync: sync.to_str().expect("UTF-8").to_owned(),
            root,
        }
    }

    fn ask(&self) -> (Result<(), String>, Vec<String>) {
        let c = daneel_core::config::from_value(
            daneel_json::parse(&format!(
                r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}},"host-b":{{}}}},"sync":{{"command":"{}"}}}}"#,
                self.sync
            ))
            .expect("JSON"),
        )
        .expect("a configuration");
        let id = SessionId::parse(ID).expect("an id");
        let got = ask(&c, &self.sync, &id);
        let calls = std::fs::read_to_string(self.root.join("calls")).unwrap_or_default();
        (got, calls.lines().map(str::to_owned).collect())
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_free_lease_is_the_only_go_and_lease_the_only_question() {
    let l = Lab::new("free", "0 released - - 1200 yes");
    assert_eq!(l.ask(), (Ok(()), vec![format!("|lease|{ID}")]));
}

#[test]
fn each_other_answer_is_refused_in_words() {
    for (tag, answer, words) in [
        ("held", "0 held host-c 40 1200 no", "it is open on host-c"),
        // this machine holds it: FREE yes for the holder itself (the contract), and still refused (audit: two writers)
        (
            "mine",
            "0 held host-a 3 1200 yes",
            "it is open here already",
        ),
        // an older sync program answers lease with its help, rc 0
        (
            "old",
            "0 usage: sync init sync pull push",
            "the sync program has no lease command",
        ),
        ("noanswer", "3", "the hub did not answer"),
        ("notid", "2", "the sync program refused the id"),
        ("other", "1", "the sync program's lease failed"),
        // the hub's word reaches the panel without its control characters
        (
            "ctl",
            "0 held host-\u{1b}[2J 40 1200 no",
            "it is open on host-?[2J",
        ),
    ] {
        let l = Lab::new(tag, answer);
        let (got, calls) = l.ask();
        let said = got.expect_err(tag);
        assert!(said.starts_with(words), "{tag}: {said:?}");
        assert_eq!(calls, [format!("|lease|{ID}")], "{tag}");
    }
}
