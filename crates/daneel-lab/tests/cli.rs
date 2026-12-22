#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! daneel-lab up/down across calls, and how they fail (audit of the CLI): a runs folder in the repository, one that cannot be made, a
//! host that is not the lab's, an `up` killed while its servers start. A fake daneel stands in for the service: `down` must stop it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

/// The default lab: a DANEEL_LAB_NAME of the shell that runs the tests (a lab of a release check) is none of this test's (audit).
fn lab(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_daneel-lab"))
        .args(args)
        .env_remove("DANEEL_LAB_NAME")
        .current_dir(cwd)
        .output()
        .expect("spawn daneel-lab")
}

fn pointer() -> PathBuf {
    Path::new("/tmp")
        .join(format!("dt-{}", daneel_sys::uid()))
        .join("daneel-lab-current")
}

fn said(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// Whether a process runs the fake (its path is unique to this test).
fn running(fake: &Path) -> bool {
    let o = Command::new("ps")
        .args(["-eo", "args="])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&o.stdout).contains(&*fake.to_string_lossy())
}

#[test]
fn up_and_down_and_how_they_fail() {
    if daneel_lab::sshd().is_none() {
        return;
    }
    assert!(
        !pointer().exists(),
        "a lab is up ({}): daneel-lab down first",
        pointer().display()
    );
    let base = daneel_lab::LabRoot::new("clitest");
    std::fs::create_dir_all(base.path()).expect("mkdir");
    let fake = base.path().join("daneel");
    daneel_lab::write_program(&fake, "#!/bin/sh\nwhile :; do sleep 1; done\n");
    let fake_s = fake.to_str().expect("utf-8");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    // a relative runs folder that would be in the repository, and does not exist yet
    let o = lab(
        &repo,
        &["up", "--daneel", fake_s, "--runs", "lab-cli-runs-test"],
    );
    assert!(
        !o.status.success(),
        "up took a runs folder in the repository: {}",
        said(&o)
    );
    assert!(
        said(&o).contains("may not be in the repository"),
        "{}",
        said(&o)
    );
    assert!(!repo.join("lab-cli-runs-test").exists());
    assert!(!pointer().exists() && !running(&fake));

    // a runs folder that cannot be made: nothing is left running
    let file = base.path().join("a-file");
    std::fs::write(&file, "").expect("write");
    let o = lab(
        base.path(),
        &[
            "up",
            "--daneel",
            fake_s,
            "--runs",
            file.join("x").to_str().expect("utf-8"),
        ],
    );
    assert!(!o.status.success(), "{}", said(&o));
    assert!(
        !pointer().exists() && !running(&fake),
        "a failed up left something: {}",
        said(&o)
    );

    // up, a host that is not the lab's, down: the service is stopped, the root and the pointer are gone
    let o = lab(base.path(), &["up", "--daneel", fake_s]);
    assert!(o.status.success(), "up: {}", said(&o));
    let root = PathBuf::from(std::fs::read_to_string(pointer()).expect("pointer").trim());
    assert!(root.is_dir() && running(&fake));
    let o = lab(base.path(), &["ask", "/tmp", "busy"]);
    assert!(
        !o.status.success() && said(&o).contains("no host /tmp"),
        "{}",
        said(&o)
    );
    let o = lab(base.path(), &["down"]);
    assert!(o.status.success(), "down: {}", said(&o));
    assert!(!root.exists() && !pointer().exists());
    daneel_lab::until(
        "the fake service ends",
        Duration::from_secs(5),
        Duration::from_millis(50),
        || {
            if running(&fake) {
                Err("still runs".into())
            } else {
                Ok(())
            }
        },
    );

    // an up killed while its servers start: down finds it and removes it
    let mut up = Command::new(env!("CARGO_BIN_EXE_daneel-lab"))
        .args(["up", "--daneel", fake_s])
        .env_remove("DANEEL_LAB_NAME")
        .current_dir(base.path())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn");
    let root = Path::new("/tmp")
        .join(format!("dt-{}", daneel_sys::uid()))
        .join(format!("cli-{}", up.id()));
    daneel_lab::until(
        "the root of the up",
        Duration::from_secs(20),
        Duration::from_millis(5),
        || {
            if root.join("host-a").exists() {
                Ok(())
            } else {
                Err("not yet".into())
            }
        },
    );
    up.kill().expect("kill");
    let _ = up.wait();
    let o = lab(base.path(), &["down"]);
    assert!(o.status.success(), "down after a killed up: {}", said(&o));
    assert!(
        !root.exists() && !pointer().exists(),
        "left: {}",
        root.display()
    );
    assert!(!running(&fake));
}

/// DANEEL_LAB_NAME: two labs up at once, each found by its own name, one down while the other stays; a name that is no name is refused
/// before anything is made (a release check in parts side by side).
#[test]
fn two_named_labs_side_by_side() {
    if daneel_lab::sshd().is_none() {
        return;
    }
    let base = daneel_lab::LabRoot::new("clitwo");
    std::fs::create_dir_all(base.path()).expect("mkdir");
    let fake = base.path().join("daneel");
    daneel_lab::write_program(&fake, "#!/bin/sh\nwhile :; do sleep 1; done\n");
    let fake_s = fake.to_str().expect("utf-8");
    let named = |name: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_daneel-lab"))
            .args(args)
            .env("DANEEL_LAB_NAME", name)
            .current_dir(base.path())
            .output()
            .expect("spawn daneel-lab")
    };
    let pointer_of = |name: &str| {
        Path::new("/tmp")
            .join(format!("dt-{}", daneel_sys::uid()))
            .join(format!("daneel-lab-current-{name}"))
    };
    for bad in ["A", "a/b", "ninechars", "a b"] {
        let o = named(bad, &["up", "--daneel", fake_s]);
        assert_eq!(o.status.code(), Some(2), "{bad}: {}", said(&o));
    }
    // a panic on the way leaves neither lab up (audit: the next run found "a lab is up already"); only the labs this test brought up, never
    // a person's own of that name (audit)
    struct Down(PathBuf, Vec<&'static str>);
    impl Drop for Down {
        fn drop(&mut self) {
            for n in &self.1 {
                let _ = Command::new(env!("CARGO_BIN_EXE_daneel-lab"))
                    .arg("down")
                    .env("DANEEL_LAB_NAME", n)
                    .current_dir(&self.0)
                    .output();
            }
        }
    }
    let mut down = Down(base.path().to_owned(), Vec::new());
    let root_of = |name: &str| {
        PathBuf::from(
            std::fs::read_to_string(pointer_of(name))
                .expect("pointer")
                .trim(),
        )
    };
    for name in ["tw1", "tw2"] {
        let o = named(name, &["up", "--daneel", fake_s]);
        assert!(o.status.success(), "up {name}: {}", said(&o));
        down.1.push(name);
    }
    let (one, two) = (root_of("tw1"), root_of("tw2"));
    assert!(one != two && one.is_dir() && two.is_dir());
    let o = named("tw1", &["state"]);
    assert!(o.status.success(), "state tw1: {}", said(&o));
    let o = named("tw1", &["down"]);
    assert!(o.status.success(), "down tw1: {}", said(&o));
    assert!(!one.exists() && !pointer_of("tw1").exists());
    assert!(
        two.is_dir() && pointer_of("tw2").exists(),
        "tw2 went with tw1"
    );
    let o = named("tw2", &["down"]);
    assert!(o.status.success(), "down tw2: {}", said(&o));
    assert!(!two.exists() && !pointer_of("tw2").exists());
}
