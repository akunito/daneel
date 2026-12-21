#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
use daneel_transport::{Finished, RunError, run};
use std::process::Command;
use std::time::{Duration, Instant};

fn sh(script: &str, ms: u64, max: usize) -> (Result<Finished, RunError>, Duration) {
    let t = Instant::now();
    let r = run(
        Command::new("sh").args(["-c", script]),
        Duration::from_millis(ms),
        max,
    );
    (r, t.elapsed())
}

#[test]
fn collects_both_streams_and_the_status() {
    let f = sh("echo out; echo err >&2; exit 3", 5000, 100)
        .0
        .expect("runs");
    assert_eq!(
        (f.stdout.as_slice(), f.stderr.as_slice(), f.status.code()),
        (&b"out\n"[..], &b"err\n"[..], Some(3))
    );
}

/// More than a pipe holds, on both at once: reading one to its end first would deadlock.
#[test]
fn large_output_on_both_streams_does_not_deadlock() {
    let f = sh(
        "head -c 1000000 /dev/zero; head -c 1000000 /dev/zero >&2",
        10_000,
        2_000_000,
    )
    .0
    .expect("runs");
    assert_eq!((f.stdout.len(), f.stderr.len()), (1_000_000, 64 * 1024));
}

#[test]
fn deadline_kills() {
    for script in [
        "sleep 30",
        "trap '' TERM; while :; do :; done",
        "while :; do echo x >&2; done",
    ] {
        let (r, took) = sh(script, 200, 100);
        assert!(matches!(r, Err(RunError::Timeout)), "{script}: {r:?}");
        assert!(
            took >= Duration::from_millis(200) && took < Duration::from_secs(3),
            "{script}: {took:?}"
        );
    }
}

#[test]
fn too_much_output_is_refused_at_once() {
    let (r, took) = sh("yes", 10_000, 1000);
    assert!(matches!(r, Err(RunError::TooLarge)), "{r:?}");
    assert!(took < Duration::from_secs(5));
    assert!(sh("printf 1234567890", 5000, 10).0.is_ok());
    assert!(matches!(
        sh("printf 12345678901", 5000, 10).0,
        Err(RunError::TooLarge)
    ));
}

/// A process left behind keeps the pipes open; the program itself has ended, and that is what counts.
#[test]
fn a_background_process_holding_the_pipes_does_not_delay() {
    for script in [
        "echo out; sleep 4 &",
        "echo out; sleep 4 >/dev/null &",
        "echo out; sleep 4 2>/dev/null &",
    ] {
        let (r, took) = sh(script, 10_000, 100);
        assert_eq!(r.expect("runs").stdout, b"out\n", "{script}");
        assert!(took < Duration::from_secs(2), "{script}: {took:?}");
    }
}

#[test]
fn missing_program_is_a_spawn_error() {
    assert!(matches!(
        run(
            &mut Command::new("/nonexistent/x"),
            Duration::from_secs(1),
            10
        ),
        Err(RunError::Spawn(_))
    ));
}

/// The usual case must not wait for a tick.
#[test]
fn a_quick_command_is_quick() {
    let mut times: Vec<_> = (0..20).map(|_| sh("echo x", 5000, 10).1).collect();
    times.sort();
    assert!(times[10] < Duration::from_millis(30), "{times:?}");
}

/// The whole group goes at the deadline, not only the program itself.
#[test]
fn deadline_kills_what_the_program_started() {
    let f = std::env::temp_dir().join(format!("dt-run-{}", std::process::id()));
    let (r, _) = sh(
        &format!("sleep 60 & echo $! >'{}'; wait", f.display()),
        300,
        100,
    );
    assert!(matches!(r, Err(RunError::Timeout)), "{r:?}");
    let pid = std::fs::read_to_string(&f).expect("pid");
    let _ = std::fs::remove_file(&f);
    let end = Instant::now() + Duration::from_secs(2);
    // Orphaned, it is someone else's to reap: a zombie (state Z) is dead too.
    #[cfg(target_os = "linux")]
    let alive = || {
        std::fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
            .is_ok_and(|s| !s.contains(") Z "))
    };
    #[cfg(target_os = "macos")]
    let alive = || {
        let o = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", pid.trim()])
            .output()
            .expect("ps");
        !o.stdout.is_empty() && !o.stdout.starts_with(b"Z")
    };
    let within = end.saturating_duration_since(Instant::now());
    daneel_lab::until("it to end", within, Duration::from_millis(5), || {
        if alive() {
            Err("still running".to_owned())
        } else {
            Ok(())
        }
    });
}
