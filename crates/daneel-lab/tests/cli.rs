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

fn lab(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_daneel-lab"))
        .args(args)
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
    std::fs::write(&fake, "#!/bin/sh\nwhile :; do sleep 1; done\n").expect("write");
    std::process::Command::new("chmod")
        .args(["+x"])
        .arg(&fake)
        .status()
        .expect("chmod");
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
