//! Each value that differs between Linux and macOS, used on the system the test runs on: a wrong one fails here, not in a user's terminal.
//! The macOS CI workflow runs these on a Mac.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::FileTypeExt;
use std::process::Command;
use std::time::{Duration, Instant};

/// A wrong value can make a call wait for ever (a read that blocks, a signal that stops the program): that fails within two seconds instead.
fn within<T: Send + 'static>(what: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(f()));
    rx.recv_timeout(Duration::from_secs(2))
        .unwrap_or_else(|_| panic!("{what}: still waiting"))
}

fn out(cmd: &str, args: &[&str]) -> String {
    let o = Command::new(cmd).args(args).output().expect(cmd);
    String::from_utf8(o.stdout)
        .expect("utf-8")
        .trim()
        .to_owned()
}

/// A FIFO with no writer: a plain open waits for one, an open with OPEN_NONBLOCK returns at once (send-file opens what it is given so).
#[test]
fn open_nonblock_opens_a_fifo_at_once() {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = std::env::temp_dir().join(format!("daneel-sys-fifo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let fifo = dir.join("f");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    let at = fifo.clone();
    let opened = within("an open of a FIFO", move || {
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(daneel_sys::OPEN_NONBLOCK)
            .open(&at)
            .map(|f| f.metadata().expect("stat").file_type().is_fifo())
    });
    std::fs::remove_dir_all(&dir).expect("rm");
    assert!(opened.expect("open"), "not a FIFO");
}

/// OPEN_NOFOLLOW refuses a symbolic link put where a file was, and opens the file itself; a plain open follows the link (the negative).
#[test]
fn open_nofollow_refuses_a_link() {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = std::env::temp_dir().join(format!("daneel-sys-nofollow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let (file, link) = (dir.join("file"), dir.join("link"));
    std::fs::write(&file, b"x").expect("write");
    std::os::unix::fs::symlink(&file, &link).expect("symlink");
    let open = |p: &std::path::Path, flags: i32| {
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(flags)
            .open(p)
    };
    let refused = open(&link, daneel_sys::OPEN_NOFOLLOW).map(|_| ());
    let followed = open(&link, 0).is_ok();
    let own = open(&file, daneel_sys::OPEN_NOFOLLOW).is_ok();
    std::fs::remove_dir_all(&dir).expect("rm");
    // ELOOP on both systems: "Filesystem loop" (Linux), "Too many levels of symbolic links" (macOS); its kind is not stable yet
    let e = refused.expect_err("a link opened with OPEN_NOFOLLOW");
    assert_eq!(e.raw_os_error(), Some(eloop()), "{e}");
    assert!(followed, "a plain open follows the link");
    assert!(own, "the file itself opens");
}

#[cfg(target_os = "linux")]
fn eloop() -> i32 {
    40
}

#[cfg(target_os = "macos")]
fn eloop() -> i32 {
    62
}

#[test]
fn nonblocking_does_not_block() {
    let (mut from, _to) = std::io::pipe().expect("pipe");
    daneel_sys::set_nonblocking(from.as_fd()).expect("O_NONBLOCK");
    let e = within("a read", move || {
        from.read(&mut [0; 1]).expect_err("nothing to read")
    });
    assert_eq!(e.kind(), ErrorKind::WouldBlock);
}

#[test]
fn the_user_and_the_machine_are_this_ones() {
    assert_eq!(daneel_sys::uid().to_string(), out("id", &["-u"]));
    let name = daneel_sys::hostname();
    assert!(!name.is_empty());
    assert_eq!(name, out("uname", &["-n"]));
}

#[test]
fn a_memory_file_reads_back_and_is_nowhere() {
    // Only its own: the temporary directory is shared with everything else that runs.
    let mine = || {
        let me = format!("daneel-{}-", std::process::id());
        std::fs::read_dir(std::env::temp_dir()).map_or(0, |d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with(&me))
                .count()
        })
    };
    let mut f = daneel_sys::memory_file(b"secret").expect("memory file");
    let mut s = String::new();
    f.read_to_string(&mut s).expect("read");
    assert_eq!(s, "secret");
    assert_eq!(mine(), 0);
}

#[test]
fn the_clock_since_boot_runs() {
    let (a, t) = (daneel_sys::since_boot(), Instant::now());
    std::thread::sleep(Duration::from_millis(20)); // sleep: the clock is measured over it
    let d = daneel_sys::since_boot() - a;
    assert!(
        d >= Duration::from_millis(20) && d < t.elapsed() + Duration::from_millis(20),
        "{d:?}"
    );
    assert!(a > Duration::from_secs(1), "{a:?}");
}

/// The only test that catches signals: once in the life of a program.
#[test]
fn signals_arrive_by_their_numbers() {
    let mut pipe =
        daneel_sys::catch_signals(&[daneel_sys::SIGCONT, daneel_sys::SIGWINCH]).expect("signals");
    let me = std::process::id().to_string();
    for (name, n) in [
        ("CONT", daneel_sys::SIGCONT),
        ("WINCH", daneel_sys::SIGWINCH),
    ] {
        assert!(
            // the shell's own kill: coreutils need not have one
            Command::new("sh")
                .args(["-c", &format!("kill -{name} {me}")])
                .status()
                .expect("sh")
                .success()
        );
        let (b, back) = within(name, move || {
            let mut b = [0; 1];
            pipe.read_exact(&mut b).expect("the signal's byte");
            (b[0], pipe)
        });
        pipe = back;
        assert_eq!(b, n, "SIG{name}");
    }
    let _ = std::io::stdout().flush();
}

/// A socket path of SUN_PATH - 1 bytes binds, one more does not.
#[test]
fn sun_path_is_this_systems() {
    let base = std::env::temp_dir().join(format!("dsun-{}", std::process::id()));
    std::fs::create_dir_all(&base).expect("dir");
    let at = |n: usize| {
        let mut p = base.join("s").into_os_string();
        while p.len() < n {
            p.push("x");
        }
        p
    };
    let fits = std::os::unix::net::UnixListener::bind(at(daneel_sys::SUN_PATH - 1));
    let over = std::os::unix::net::UnixListener::bind(at(daneel_sys::SUN_PATH));
    let _ = std::fs::remove_dir_all(&base);
    assert!(fits.is_ok(), "{fits:?}");
    assert!(over.is_err());
}

/// SHA256_COMMAND prints the SHA-256 of its stdin: the hex of "abc" (FIPS 180-2's example), first on its line.
#[test]
fn sha256_command_is_this_systems() {
    use std::io::Write as _;
    let (program, args) = daneel_sys::SHA256_COMMAND;
    let mut c = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("the SHA-256 program");
    c.stdin
        .take()
        .expect("stdin")
        .write_all(b"abc")
        .expect("write");
    let out = c.wait_with_output().expect("wait");
    assert!(out.status.success());
    let hex = String::from_utf8(out.stdout).expect("UTF-8");
    assert_eq!(
        hex.split_whitespace().next(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
}

/// The peer's pid of a Unix socket is the process at its other end: this one, for a pair and for a connection it makes to itself.
#[test]
fn a_sockets_peer_is_its_process() {
    let (a, _b) = std::os::unix::net::UnixStream::pair().unwrap();
    assert_eq!(daneel_sys::peer_pid(a.as_fd()).unwrap(), std::process::id());
    let dir = std::env::temp_dir().join(format!("dt-peer-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("s");
    let l = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    // a connection to a listener: the accepting side's peer (a wrong value read, the uid or another field, is not this pid). A child's
    // connection is the service test's (asks.rs's reviewer by its process).
    let c = std::os::unix::net::UnixStream::connect(&sock).unwrap();
    let (s, _) = l.accept().unwrap();
    assert_eq!(daneel_sys::peer_pid(s.as_fd()).unwrap(), std::process::id());
    drop(c);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A process's parent: a child's is this process, this one's is the test runner's parent of record, a pid gone has none.
#[test]
fn a_childs_parent_is_this_process() {
    let mut c = Command::new("sleep").arg("30").spawn().unwrap();
    let up = daneel_sys::parent_pid(c.id());
    let _ = c.kill();
    let _ = c.wait();
    assert_eq!(up, Some(std::process::id()));
    assert_eq!(
        daneel_sys::parent_pid(std::process::id()),
        Some(std::os::unix::process::parent_id())
    );
    assert_eq!(daneel_sys::parent_pid(c.id()), None, "a pid gone");
}
