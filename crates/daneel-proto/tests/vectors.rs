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
fn here(expect: &str) -> (Here, String) {
    let mut h = Here {
        now: 0,
        host: String::new(),
        sessions: Vec::new(),
        projects: Some(Vec::new()),
        require_signature: false,
        stored: Vec::new(),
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

/// The result, and the material files it read.
fn result(dir: &Path, name: &str, here: &Here, used: &mut Vec<String>) -> String {
    let line = std::fs::read(dir.join(format!("{name}.json"))).expect("the line");
    let order = match read(&line, here, false) {
        Ok(o) => o,
        Err(r) => return format!("refused {}", r.word()),
    };
    for (n, m) in order.materials.iter().enumerate() {
        let file = format!("{name}.{}.{}", n + 1, m.kind.word());
        let f = dir.join(&file);
        let Ok(bytes) = std::fs::read(&f) else {
            return format!("refused {}", Reason::MaterialFetch.word());
        };
        used.push(file);
        if let Err(r) = check_material(m, &bytes, &sha256(&f)) {
            return format!("refused {}", r.word());
        }
    }
    "ok".to_owned()
}

/// Every vector under `root`: how many ran, and what is wrong (a vector that does not hold, a file of no vector, a material its order does
/// not declare).
fn run_all(root: &Path) -> (usize, Vec<String>) {
    let mut ran = 0;
    let mut wrong = Vec::new();
    for (sub, good) in [("good", true), ("refused", false)] {
        let dir = root.join(sub);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .expect("the vectors")
            .map(|e| e.expect("entry").file_name().into_string().expect("UTF-8"))
            .collect();
        names.sort();
        let mut used: Vec<String> = Vec::new();
        for f in &names {
            // every file belongs to a vector: its line, its .expect, or one of its materials
            let stem = f.split('.').next().unwrap_or_default();
            if !names.contains(&format!("{stem}.json"))
                || !names.contains(&format!("{stem}.expect"))
            {
                wrong.push(format!("{sub}/{f}: no line or no .expect beside it"));
                continue;
            }
            let Some(name) = f.strip_suffix(".expect") else {
                continue;
            };
            let expect = std::fs::read_to_string(dir.join(f)).expect("the .expect");
            let (here, want) = here(&expect);
            if (want == "ok") != good {
                wrong.push(format!("{sub}/{name}: {want} in {sub}/"));
            }
            let got = result(&dir, name, &here, &mut used);
            if got != want {
                wrong.push(format!("{sub}/{name}: want {want}, got {got}"));
            }
            ran += 1;
        }
        // a material file its order does not declare (as its n-th, of that type) is a vector that tests less than it seems to; one an
        // order refused before the fetch has declared but not read
        for f in names
            .iter()
            .filter(|f| !f.ends_with(".json") && !f.ends_with(".expect") && !used.contains(f))
        {
            let mut parts = f.splitn(3, '.');
            let (stem, n, kind) = (
                parts.next(),
                parts.next().and_then(|n| n.parse::<usize>().ok()),
                parts.next(),
            );
            let declared = stem
                .and_then(|stem| std::fs::read_to_string(dir.join(format!("{stem}.json"))).ok())
                .and_then(|line| daneel_json::parse(line.trim_end()).ok())
                .and_then(|v| {
                    v.get("materials")
                        .and_then(daneel_json::Value::as_array)
                        .map(<[_]>::to_vec)
                })
                .zip(n)
                .and_then(|(m, n)| m.get(n.checked_sub(1)?).cloned())
                .and_then(|m| {
                    m.get("type")
                        .and_then(daneel_json::Value::as_str)
                        .map(str::to_owned)
                });
            if declared.is_none() || declared.as_deref() != kind {
                wrong.push(format!("{sub}/{f}: a material its order does not declare"));
            }
        }
    }
    (ran, wrong)
}

/// The count as the vectors are now: one gone unnoticed would be a test less (a new one is counted here too).
const VECTORS: usize = 84;

#[test]
fn every_vector_holds() {
    let (ran, wrong) = run_all(&root());
    assert!(
        wrong.is_empty(),
        "{} problems in {ran} vectors:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert_eq!(ran, VECTORS, "vectors run");
}

/// The runner's own guards fail: on a copy of the vectors with a material no order declares, a verdict turned round, and a vector gone.
#[test]
fn the_runner_can_fail() {
    let copy =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("vectors-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copy);
    for sub in ["good", "refused"] {
        std::fs::create_dir_all(copy.join(sub)).expect("mkdir");
        for e in std::fs::read_dir(root().join(sub)).expect("the vectors") {
            let e = e.expect("entry");
            std::fs::copy(e.path(), copy.join(sub).join(e.file_name())).expect("copy");
        }
    }
    assert_eq!(
        run_all(&copy),
        (VECTORS, Vec::new()),
        "the copy holds as the vectors do"
    );
    std::fs::write(copy.join("good/start.1.png"), b"\x89PNG\r\n\x1a\n").expect("write");
    std::fs::write(
        copy.join("refused/expired.expect"),
        std::fs::read_to_string(root().join("refused/expired.expect"))
            .expect("read")
            .replace("refused expired", "refused bad_time"),
    )
    .expect("write");
    std::fs::remove_file(copy.join("good/leave.json")).expect("rm");
    std::fs::remove_file(copy.join("good/leave.expect")).expect("rm");
    let (ran, wrong) = run_all(&copy);
    assert_eq!(ran, VECTORS - 1);
    assert_eq!(
        wrong,
        [
            "good/start.1.png: a material its order does not declare",
            "refused/expired: want refused bad_time, got refused expired"
        ],
    );
    std::fs::remove_dir_all(&copy).expect("rm");
}
