//! L2 harness self-test: private tmux servers start and stop through lab/tmux-lab.sh without leaking, and every guard of the harness can fail.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{
    LIB, LabRoot, Server, assert_fails_with, assert_ok, tmux_present, try_until, until,
};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn private_server_starts_clean_and_stops_without_leak() {
    if !tmux_present() {
        return;
    }
    let lab = LabRoot::new("clean");
    assert_ok(&lab.sh(r#"set -e
s=$(dtl_start)
[ "$(tmux -S "$s" show-options -gv default-shell)" = /bin/sh ]
[ "$(tmux -S "$s" display-message -p '#{pane_start_command}')" = /bin/sh ]
dtl_stop "$s"
[ ! -e "$s" ]
dtl_leak_check"#));
}

/// A shell lab's server whose starter was killed outright is ended by the next dtl_start's sweep, once old enough; one whose starter lives, one
/// still young, and one without an .owner file (a lab of before) stay.
#[test]
fn a_shell_labs_server_outlives_its_starter_only_until_the_next_sweep() {
    if !tmux_present() {
        return;
    }
    let lab = LabRoot::new("shsweep");
    assert_ok(&lab.sh(r#"set -e
sleep 60 & a=$!
sleep 60 & b=$!
sa=$(DTL_OWNER=$a dtl_start)
sb=$(DTL_OWNER=$b dtl_start)
sn=$(DTL_OWNER=$b dtl_start)
rm "$sn.owner"
# on a failure midway too: nothing of the test stays (set -e holds inside the trap: each step || :)
# a and b are emptied once reaped: a number taken again is not signalled
trap '[ -z "$a$b" ] || kill -9 $a $b 2>/dev/null || :; for s in $sa $sb $sn; do [ ! -e "$s" ] || dtl_stop "$s" 2>/dev/null || :; done' EXIT
grep -q "^$a " "$sa.owner"
alive() { tmux -S "$1" display-message -p x >/dev/null 2>&1; }
kill -9 "$b"; wait "$b" || :; b=
# one check a line, each with its exit: under set -e only the last of an && list fails the script (audit)
# young: nothing goes at the hour's sweep
dtl_sweep
alive "$sa" || exit 11
alive "$sb" || exit 12
alive "$sn" || exit 13
# past the hour (here 0), from a shell of a TZ no machine has (XYZ+7: a CET of this desk would equal its local time): only the killed starter's server goes, and its .owner file
TZ=XYZ+7 DTL_SWEEP_MIN=0 dtl_sweep
alive "$sa" || exit 21
alive "$sn" || exit 22
if alive "$sb" || [ -e "$sb" ] || [ -e "$sb.owner" ]; then echo "the dead starter's server stayed" >&2; exit 23; fi
kill -9 "$a"; wait "$a" || :; a=
dtl_stop "$sa"; dtl_stop "$sn"
[ ! -e "$sa.owner" ]
dtl_leak_check"#));
}

#[test]
fn hundred_servers_start_and_stop() {
    if !tmux_present() {
        return;
    }
    let lab = LabRoot::new("hundred");
    assert_ok(&lab.sh(r#"set -e
i=0
while [ "$i" -lt 100 ]; do s=$(dtl_start); dtl_stop "$s"; i=$((i + 1)); done
dtl_leak_check"#));
}

#[test]
fn config_files_guard_can_fail() {
    if !tmux_present() {
        return;
    }
    let lab = LabRoot::new("conf");
    // A server started with a real config must fail the default (/dev/null) verification; this also proves #{config_files} exists in this tmux.
    let out = lab.sh(r#"conf="$(dtl_root)/c.conf"
printf 'set -g @dtl_probe 1\n' >"$conf"
s=$(dtl_start "$conf") || exit 10
dtl_verify "$s"; rc=$?
dtl_stop "$s"; rm -f "$conf"
[ "$rc" -ne 0 ] || exit 11
dtl_leak_check || exit 12
exit 1"#);
    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("expected '/dev/null'"));
}

#[test]
fn provoked_leak_is_detected() {
    if !tmux_present() {
        return;
    }
    let lab = LabRoot::new("leak");
    let start = lab.sh("dtl_start");
    assert_ok(&start);
    let sock = String::from_utf8_lossy(&start.stdout).trim().to_owned();
    // Stopping must also work on a frozen server (the multi-host tests freeze them).
    assert_ok(&lab.sh(&format!(
        "kill -STOP \"$(tmux -S {sock} display-message -p '#{{pid}}')\""
    )));
    assert!(sock.starts_with(lab.path().to_str().expect("utf-8 lab root")));

    let leaked = lab.sh("dtl_leak_check");
    assert_fails_with(&leaked, "leaked socket");
    assert_fails_with(&leaked, "leaked process");

    let stop = Command::new("sh")
        .arg("-c")
        .arg(". \"$DTL_LIB\"\ndtl_stop \"$DTL_SOCK\" && dtl_leak_check")
        .env("DTL_LIB", LIB)
        .env("DTL_SOCK", &sock)
        .env("DANEEL_LAB_ROOT", lab.path())
        .output()
        .expect("spawn sh");
    assert_ok(&stop);
}

#[test]
fn refused_lab_roots_are_never_created() {
    let uid = std::fs::metadata("/proc/self").map_or(0, |m| m.uid());
    for root in [
        format!("/run/user/{uid}/dtl-refused"),
        format!("/tmp/tmux-{uid}/dtl-refused"),
        "relative/dtl-refused".to_owned(),
    ] {
        let out = Command::new("sh")
            .arg("-c")
            .arg(". \"$DTL_LIB\"\ndtl_root")
            .env("DTL_LIB", LIB)
            .env("DANEEL_LAB_ROOT", &root)
            .output()
            .expect("spawn sh");
        assert_fails_with(&out, "lab root");
        assert!(
            !Path::new(&root).exists(),
            "refused root was created: {root}"
        );
    }
}

/// The guard's check of the layout's lock pairs (bar_layout.rs `lock_dir`, in the runtime dir's `daneel/s`): one there fails unless it is the
/// pair of a socket in the live tmux dir. DTL_LIVE_ROOT puts the check's /run and /tmp in a folder of the test's; nothing real is read.
#[test]
fn a_stray_layout_lock_is_found() {
    let uid = std::fs::metadata("/proc/self").map_or(0, |m| m.uid());
    let lab = LabRoot::new("laylock");
    let live = lab.path().join("live");
    let run = live.join(format!("run/user/{uid}"));
    let socks = run.join(format!("tmux-{uid}"));
    let locks = run.join("daneel/s");
    std::fs::create_dir_all(&socks).expect("mkdir");
    std::fs::create_dir_all(&locks).expect("mkdir");
    std::fs::write(socks.join("default"), "").expect("write");
    // bar_layout.rs `lock_name`
    let name = |socket: &Path, ext: &str| {
        let hash = socket
            .as_os_str()
            .as_encoded_bytes()
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        format!("layout-{hash:016x}.{ext}")
    };
    let check_with = |tmpdir: Option<&Path>| {
        let mut c = Command::new("sh");
        c.arg("-c")
            .arg(". \"$DTL_LIB\"\ndtl_check_live_dir")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("DTL_LIB", LIB)
            .env("DTL_LIVE_ROOT", &live);
        if let Some(t) = tmpdir {
            c.env("TMUX_TMPDIR", t);
        }
        c.output().expect("spawn sh")
    };
    let check = || check_with(None);
    // tmux names its socket by its folder's real path
    let default = std::fs::canonicalize(&socks)
        .expect("real path")
        .join("default");
    for ext in ["lock", "wait"] {
        std::fs::write(locks.join(name(&default, ext)), "").expect("write");
    }
    let out = check();
    assert_ok(&out);
    for (socket, ext) in [
        ("/elsewhere/s.abcdef", "wait"),
        ("/elsewhere/s.abcdef", "lock"),
    ] {
        let stray = locks.join(name(Path::new(socket), ext));
        std::fs::write(&stray, "").expect("write");
        let out = check();
        assert_eq!(out.status.code(), Some(1));
        assert_fails_with(
            &out,
            &format!(
                "check-live-tmux-dir: stray layout lock: {}",
                stray.display()
            ),
        );
        std::fs::remove_file(stray).expect("remove");
    }
    // the live server's pair alone again, and still once that server has ended (a kill-server, a crash: the runtime dir stays with linger)
    assert_ok(&check());
    std::fs::remove_file(&default).expect("remove");
    assert_ok(&check());
    // another server's, gone: a fault
    let gone = locks.join(name(&default.with_file_name("other"), "lock"));
    std::fs::write(&gone, "").expect("write");
    assert_fails_with(&check(), "stray layout lock");
    std::fs::remove_file(gone).expect("remove");
    // a TMUX_TMPDIR that is a link: the pair of the live server there, named by the real path as tmux names it, is no fault
    let real = live.join("realtmp");
    let tdir = real.join(format!("tmux-{uid}"));
    std::fs::create_dir_all(&tdir).expect("mkdir");
    std::fs::write(tdir.join("default"), "").expect("write");
    let link = live.join("linktmp");
    std::os::unix::fs::symlink(&real, &link).expect("symlink");
    let there = std::fs::canonicalize(&tdir)
        .expect("real path")
        .join("default");
    for ext in ["lock", "wait"] {
        std::fs::write(locks.join(name(&there, ext)), "").expect("write");
    }
    let out = check_with(Some(&link));
    assert_ok(&out);
}

/// The person's own tmux configuration keeps gc roots of the live default server's config beside its socket, `.gcroot-default-start` and
/// `.gcroot-default-live`, links into the nix store: those two, so made, are no stray; the same names as a file or a link elsewhere, and any
/// other name, are. DTL_LIVE_ROOT puts the check's /run and /tmp in a folder of the test's; nothing real is read.
#[test]
fn the_live_servers_gc_roots_are_no_stray() {
    let uid = std::fs::metadata("/proc/self").map_or(0, |m| m.uid());
    let lab = LabRoot::new("gcroot");
    let live = lab.path().join("live");
    let socks = live.join(format!("run/user/{uid}/tmux-{uid}"));
    std::fs::create_dir_all(&socks).expect("mkdir");
    std::fs::write(socks.join("default"), "").expect("write");
    let check = || {
        Command::new("sh")
            .arg("-c")
            .arg(". \"$DTL_LIB\"\ndtl_check_live_dir")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("DTL_LIB", LIB)
            .env("DTL_LIVE_ROOT", &live)
            .output()
            .expect("spawn sh")
    };
    let store = "/nix/store/idiaryka7ny83a4mmhlyw9m3k51q1jgd-hm_tmuxtmux.conf";
    for name in [".gcroot-default-start", ".gcroot-default-live"] {
        std::os::unix::fs::symlink(store, socks.join(name)).expect("symlink");
    }
    assert_ok(&check());
    // a file of that name, a link out of the store, another name: each a stray
    let live_root = socks.join(".gcroot-default-live");
    std::fs::remove_file(&live_root).expect("remove");
    std::fs::write(&live_root, "").expect("write");
    assert_fails_with(&check(), "stray entry in live tmux dir");
    std::fs::remove_file(&live_root).expect("remove");
    for elsewhere in [
        "/tmp/x",
        "/nix/store/../etc/x",
        "/nix/store/abc-x/../../etc",
        "/nix/store/",
    ] {
        std::os::unix::fs::symlink(elsewhere, &live_root).expect("symlink");
        assert_fails_with(&check(), "stray entry in live tmux dir");
        std::fs::remove_file(&live_root).expect("remove");
    }
    std::os::unix::fs::symlink(store, socks.join(".gcroot-other-live")).expect("symlink");
    assert_fails_with(&check(), "stray entry in live tmux dir");
}

/// Whatever name it goes by, a server outside the lab is not stopped.
#[test]
fn only_the_labs_own_servers_are_stopped() {
    if !tmux_present() {
        return;
    }
    // Another lab, as far as this one knows.
    let decoy = Server::start("decoy");
    let lab = Server::start("owns");
    // Also when the test fails: with a second name the decoy's own lab would not stop it.
    struct Remove([String; 3]);
    impl Drop for Remove {
        fn drop(&mut self) {
            for f in &self.0 {
                let _ = std::fs::remove_file(f);
            }
        }
    }
    let name = |n: &str| lab.root().join(n).display().to_string();
    let (link, hard, linked_dir) = (name("s.link"), name("s.hard"), name("dir"));
    let _links = Remove([link.clone(), hard.clone(), linked_dir.clone()]);
    std::os::unix::fs::symlink(decoy.sock(), &link).expect("symlink");
    std::fs::hard_link(decoy.sock(), &hard).expect("hard link");
    std::os::unix::fs::symlink(decoy.root(), &linked_dir).expect("symlink");
    let file = decoy.sock().rsplit('/').next().expect("a name");
    for (sock, why) in [
        (decoy.sock().to_owned(), "not in the lab root"),
        (
            format!(
                "{}/../{}",
                lab.root().display(),
                decoy.sock().trim_start_matches(&format!(
                    "{}/",
                    lab.root().parent().expect("a parent").display()
                ))
            ),
            "not in the lab root",
        ),
        (format!("{linked_dir}/{file}"), "not in the lab root"),
        (link.clone(), "a link"),
        (hard.clone(), "a second name"),
        (name("none/s.x"), "no such place"),
    ] {
        let out = lab.sh(&format!("dtl_stop '{sock}'"));
        assert_fails_with(&out, why);
        assert_eq!(
            decoy.ok(&["display-message", "-p", "alive"]),
            "alive",
            "{sock}"
        );
    }
    // Moved here, it has only this name.
    drop(_links);
    let moved = name("s.moved");
    std::fs::rename(decoy.sock(), &moved).expect("mv");
    let out = lab.sh(&format!("dtl_stop '{moved}'"));
    std::fs::rename(&moved, decoy.sock()).expect("mv back");
    assert_fails_with(&out, "was not started on");
    assert_eq!(decoy.ok(&["display-message", "-p", "alive"]), "alive");
}

/// R7: the key is not sent before what it waits for is there: the program counts what came before it was ready.
#[test]
fn a_press_waits_for_its_screen() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("presswhen");
    let program = "stty -echo -icanon min 0 time 0; sleep 0.4; n=$(dd bs=1 count=9 2>/dev/null | wc -c); stty icanon; echo \"early $n, ready\"; read x; echo \"got $x\"; exec sleep 1000";
    s.ok(&["respawn-pane", "-k", "-t", "lab:0", program]);
    let seen = s.press_when("lab:0", "ready", &["x", "Enter"]);
    assert!(seen.contains("early 0,"), "{seen}");
    let see = ["capture-pane", "-p", "-t", "lab:0"];
    s.wait(&see, |t| t.contains("got x"));
}

/// What the lab starts draws in English whatever the developer's locale (ui.lang `auto` takes LC_ALL, LC_MESSAGES, LANG): every driven
/// test reads English words. The negative: that environment, not pinned, is Spanish.
#[test]
fn the_lab_is_english_on_a_spanish_desk() {
    let spanish =
        |k: &str| matches!(k, "LANG" | "LC_ALL").then(|| std::ffi::OsString::from("es_ES.UTF-8"));
    let given = |k: &str| spanish(k).and_then(|v| v.into_string().ok());
    // as it will be once Spanish is reviewed: the pin must hold then too
    let es_reviewed = [daneel_i18n::Lang::Es];
    assert_eq!(
        daneel_i18n::from_locale_in(&es_reviewed, given),
        daneel_i18n::Lang::Es
    );
    let lab = LabRoot::new("english");
    let mut c = std::process::Command::new("true");
    daneel_lab::lab_env_from(&mut c, lab.path(), spanish);
    let env: Vec<(String, String)> = c
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_owned(), v?.to_str()?.to_owned())))
        .collect();
    let got = |k: &str| env.iter().find(|e| e.0 == k).map(|e| e.1.clone());
    assert_eq!(
        daneel_i18n::from_locale_in(&es_reviewed, got),
        daneel_i18n::Lang::En,
        "{env:?}"
    );
    // tmux still draws UTF-8, and numbers and dates stay: the LC_ALL is the LANG and LC_CTYPE it stood for
    assert_eq!(got("LC_CTYPE").as_deref(), Some("es_ES.UTF-8"));
    assert_eq!(got("LANG").as_deref(), Some("es_ES.UTF-8"));
    assert_eq!(got("LC_ALL"), None);
    // an English LC_ALL over a Spanish LANG: it still wins every category but messages (audit)
    let mixed = |k: &str| match k {
        "LC_ALL" => Some(std::ffi::OsString::from("en_US.UTF-8")),
        "LANG" => Some(std::ffi::OsString::from("es_ES.UTF-8")),
        _ => None,
    };
    let mut m = std::process::Command::new("true");
    daneel_lab::lab_env_from(&mut m, lab.path(), mixed);
    let lang = m
        .get_envs()
        .find(|(k, _)| *k == "LANG")
        .and_then(|(_, v)| v);
    assert_eq!(lang, Some(std::ffi::OsStr::new("en_US.UTF-8")));
    if !tmux_present() {
        return;
    }
    // the shell lab too: its server's environment is what a popup in it has
    assert_ok(&lab.sh(r#"set -e
export LANG=es_ES.UTF-8 LC_ALL=es_ES.UTF-8
s=$(dtl_start)
said=$(tmux -S "$s" display-message -p '#{LC_ALL}|#{LC_MESSAGES}|#{LC_CTYPE}|#{LANG}')
dtl_stop "$s"
[ "$said" = '|C|es_ES.UTF-8|es_ES.UTF-8' ] || { echo "said: $said" >&2; exit 1; }
dtl_leak_check"#));
}

/// Whatever the lab starts looks for a tmux server only in the lab's own empty place: a daneel there with no tmux.socket finds none, never the
/// developer's (24 Dec: a probe outside this helper wrote on the live server). The developer's TMUX_TMPDIR, XDG_RUNTIME_DIR and TMUX are not
/// passed on; tmux's fallback /tmp/tmux-UID is the live one where tmux keeps its stock place, so the lab's TMUX_TMPDIR must be set, not unset.
/// The developer's CLAUDE_CONFIG_DIR is not passed on either: the lab's is set, so that a service in it reads no real transcript.
#[test]
fn the_lab_has_no_way_to_the_live_server() {
    let live = |k: &str| match k {
        "TMUX_TMPDIR" => Some(std::ffi::OsString::from("/live-tmpdir")),
        "XDG_RUNTIME_DIR" => Some(std::ffi::OsString::from("/live-run")),
        "TMUX" => Some(std::ffi::OsString::from("/live-tmpdir/tmux-1/default,1,0")),
        "CLAUDE_CONFIG_DIR" => Some(std::ffi::OsString::from("/live-claude")),
        _ => None,
    };
    let lab = LabRoot::new("nolive");
    let mut c = std::process::Command::new("true");
    daneel_lab::lab_env_from(&mut c, lab.path(), live);
    let env: Vec<(String, Option<String>)> = c
        .get_envs()
        .filter_map(|(k, v)| {
            Some((
                k.to_str()?.to_owned(),
                v.and_then(|v| v.to_str().map(str::to_owned)),
            ))
        })
        .collect();
    let got = |k: &str| env.iter().find(|e| e.0 == k).and_then(|e| e.1.clone());
    let run = lab.path().join("run");
    for k in ["TMUX_TMPDIR", "XDG_RUNTIME_DIR"] {
        assert_eq!(got(k).as_deref(), run.to_str(), "{k}: {env:?}");
    }
    assert_eq!(got("TMUX"), None, "{env:?}");
    // the service reads the transcripts there (usage.rs): the lab's
    let claude = lab.path().join("home/.claude");
    assert_eq!(
        got("CLAUDE_CONFIG_DIR").as_deref(),
        claude.to_str(),
        "{env:?}"
    );
    let m = std::fs::metadata(&run).expect("the lab's run dir");
    assert!(m.is_dir());
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o777,
        0o700
    );
    if !tmux_present() {
        return;
    }
    // the shell lab too: its server's environment is what every pane and popup in it has
    assert_ok(&lab.sh(r#"set -e
export TMUX_TMPDIR=/live-tmpdir XDG_RUNTIME_DIR=/live-run
# dtl_start makes it itself, 0700: not the one lab_env made already
r=$(dtl_root)
rm -r "$r/run"
s=$(dtl_start)
said=$(tmux -S "$s" display-message -p '#{TMUX_TMPDIR}|#{XDG_RUNTIME_DIR}')
root=${s%/*}
dtl_stop "$s"
[ "$said" = "$root/run|$root/run" ] || { echo "said: $said" >&2; exit 1; }
mode=$(ls -ld "$root/run" | cut -c1-10)
[ "$mode" = drwx------ ] || { echo "run is $mode" >&2; exit 1; }
dtl_leak_check"#));
}

/// The quiet rule's fakes (daneel-lab `redraws_then_quiet`, `spins_then_stops`): the agent's name in front while they print and after, the
/// pane's output count (`OUTPUT_COUNT`) moving while they print and still once their time is over, the pane alive. The negative: one told to
/// print for 0 s never moves, and a count that keeps moving never reads as quiet (the dialog's, waited for while it prints).
#[test]
fn the_printing_fakes_print_then_go_quiet() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("fakes");
    let start = |script: &str| {
        s.ok(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            &s.as_agent(script),
        ])
    };
    let dialog = start(&daneel_lab::redraws_then_quiet(5));
    let spinner = start(&daneel_lab::spins_then_stops(2));
    let silent = start(&daneel_lab::redraws_then_quiet(0));
    let ask = |p: &str, f: &str| s.ok(&["display-message", "-p", "-t", p, f]);
    let count = |p: &str| -> u64 {
        let c = ask(p, daneel_lab::OUTPUT_COUNT);
        c.parse()
            .unwrap_or_else(|_| panic!("no output count: {c:?}"))
    };
    let front = |p: &str| ask(p, "#{pane_current_command} #{pane_dead}");
    for p in [&dialog, &spinner, &silent] {
        s.wait(
            &["display-message", "-p", "-t", p, "#{pane_current_command}"],
            |c| c == "claude",
        );
    }
    let ms = Duration::from_millis;
    // quiet: the count the same for `still`, within `within`; what it read then
    let quiet = |p: &str, still: Duration, within: Duration| {
        let mut last = (count(p), Instant::now());
        try_until(&format!("{p} quiet"), within, ms(100), || {
            let c = count(p);
            if c != last.0 {
                last = (c, Instant::now());
            }
            if last.1.elapsed() >= still {
                Ok(c)
            } else {
                Err(format!("{c}, the same for {:?}", last.1.elapsed()))
            }
        })
    };
    // while it prints (a byte a second for 5 s) it moves, and is never still for 1.8 s: a byte comes in each second of the 2.5 s watched
    until(
        "the dialog printed",
        Duration::from_secs(10),
        ms(50),
        || {
            let c = count(&dialog);
            if c >= 1 { Ok(()) } else { Err(c.to_string()) }
        },
    );
    let early = quiet(&dialog, ms(1800), ms(2500));
    assert!(
        early.is_err(),
        "the dialog read as quiet while it printed: {early:?}"
    );
    until("the spinner spun", Duration::from_secs(10), ms(50), || {
        let c = count(&spinner);
        if c >= 5 { Ok(()) } else { Err(c.to_string()) }
    });
    // then quiet, alive, the agent in front
    let d = quiet(&dialog, ms(2500), Duration::from_secs(15)).expect("the dialog quiet");
    assert!(
        (3..=5).contains(&d),
        "the dialog read {d} times for 5 bytes a second apart"
    );
    let n = quiet(&spinner, ms(2500), Duration::from_secs(15)).expect("the spinner quiet");
    assert!(n >= 5, "the spinner read {n} times");
    assert!(!ask(&spinner, "#{pane_last_output_time}").is_empty());
    for p in [&dialog, &spinner, &silent] {
        assert_eq!(front(p), "claude 0", "{p} after its time");
    }
    // 0 s: nothing ever, no time of a last output
    assert_eq!(count(&silent), 0);
    assert_eq!(ask(&silent, "#{pane_last_output_time}"), "");
}
