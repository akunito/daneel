//! The inbox contract's test vectors (tests/inbox/v1, README there): every order line in good/ and refused/ read against the machine its
//! .expect describes, its materials checked when the line passes, and the result compared with the .expect's last line. The vectors are
//! the other side's tests too: a vector that does not hold is a bug here or in the contract, never a reason to change the file alone.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing"
)]

use daneel_proto::order::{Agent, Here, Reason, Session, check_material, read};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/inbox/v1")
}

/// The machine of an .expect, and its last line.
fn here(expect: &str, id: &str) -> (Here, String) {
    let mut h = Here {
        now: 0,
        host: String::new(),
        sessions: Vec::new(),
        projects: Some(Vec::new()),
        require_signature: false,
        stored: Vec::new(),
        folder: format!("/s/daneel/inbox/{id}"),
    };
    let lines: Vec<&str> = expect.lines().collect();
    let (last, rest) = lines.split_last().expect("an .expect has a result");
    for l in rest {
        let f: Vec<&str> = l.split(' ').collect();
        match f.as_slice() {
            ["now", n] => h.now = n.parse().expect("now"),
            ["host", n] => h.host = (*n).to_owned(),
            ["session", rid, agent, panes] => h.sessions.push(Session {
                rid: (*rid).to_owned(),
                agent: match *agent {
                    "claude" => Agent::Claude,
                    "opencode" => Agent::Opencode,
                    a => panic!("agent {a}"),
                },
                panes: panes.parse().expect("panes"),
            }),
            ["project", w] => h
                .projects
                .as_mut()
                .expect("projects on")
                .push((*w).to_owned()),
            ["projects", "off"] => h.projects = None,
            ["require_signature"] => h.require_signature = true,
            ["stored", id, nonce] => h.stored.push(((*id).to_owned(), (*nonce).to_owned())),
            _ => panic!("an .expect line this runner does not know: {l}"),
        }
    }
    (h, (*last).to_owned())
}

fn sha256(path: &Path) -> String {
    let out = std::process::Command::new("sha256sum")
        .arg(path)
        .output()
        .expect("sha256sum");
    assert!(out.status.success());
    String::from_utf8(out.stdout).expect("UTF-8")[..64].to_owned()
}

/// An order's id as the line has it, for its folder; none when the line has no readable one.
fn id_of(line: &[u8]) -> String {
    let t = String::from_utf8_lossy(line);
    t.split_once(r#""id":""#)
        .and_then(|(_, r)| r.split_once('"'))
        .map_or_else(|| "x".repeat(26), |(id, _)| id.to_owned())
}

fn result(dir: &Path, name: &str, here: &Here) -> String {
    let line = std::fs::read(dir.join(format!("{name}.json"))).expect("the line");
    let order = match read(&line, here, false) {
        Ok(o) => o,
        Err(r) => return format!("refused {}", r.word()),
    };
    for (n, m) in order.materials.iter().enumerate() {
        let f = dir.join(format!("{name}.{}.{}", n + 1, m.kind.word()));
        let Ok(bytes) = std::fs::read(&f) else {
            return format!("refused {}", Reason::MaterialFetch.word());
        };
        if let Err(r) = check_material(m, &bytes, &sha256(&f)) {
            return format!("refused {}", r.word());
        }
    }
    "ok".to_owned()
}

#[test]
fn every_vector_holds() {
    let mut ran = 0;
    let mut wrong = Vec::new();
    for (sub, good) in [("good", true), ("refused", false)] {
        let dir = root().join(sub);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .expect("the vectors")
            .map(|e| e.expect("entry").file_name().into_string().expect("UTF-8"))
            .collect();
        names.sort();
        for f in &names {
            // every file belongs to a vector: its line, its .expect, or one of its materials
            let stem = f.split('.').next().expect("a name");
            assert!(
                names.contains(&format!("{stem}.json"))
                    && names.contains(&format!("{stem}.expect")),
                "{sub}/{f}: no line or no .expect beside it"
            );
            let Some(name) = f.strip_suffix(".expect") else {
                continue;
            };
            let expect = std::fs::read_to_string(dir.join(f)).expect("the .expect");
            let line = std::fs::read(dir.join(format!("{name}.json"))).expect("the line");
            let (here, want) = here(&expect, &id_of(&line));
            assert_eq!(want == "ok", good, "{sub}/{name}: {want} in {sub}/");
            let got = result(&dir, name, &here);
            if got != want {
                wrong.push(format!("{sub}/{name}: want {want}, got {got}"));
            }
            ran += 1;
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {ran} vectors do not hold:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    // the count as the vectors are now: one gone unnoticed would be a test less
    assert!(ran >= 82, "only {ran} vectors");
}
