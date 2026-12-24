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

use daneel_lab::{LIB, LabRoot, Server, assert_fails_with, assert_ok, tmux_present};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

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
#[test]
fn the_lab_has_no_way_to_the_live_server() {
    let live = |k: &str| match k {
        "TMUX_TMPDIR" => Some(std::ffi::OsString::from("/live-tmpdir")),
        "XDG_RUNTIME_DIR" => Some(std::ffi::OsString::from("/live-run")),
        "TMUX" => Some(std::ffi::OsString::from("/live-tmpdir/tmux-1/default,1,0")),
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
