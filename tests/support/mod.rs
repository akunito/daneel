//! A lab with the polling service.
#![allow(dead_code, reason = "each test file uses its own part")]

use daneel_json::{Value, parse};
use daneel_lab::{Hosts, sshd, tmux_present};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Lab {
    pub h: Hosts,
}

/// Who runs a command of `Lab::daneel_as`.
#[derive(Clone, Copy)]
pub enum By<'a> {
    /// The menus' run-shell: a job of host-c's server, $TMUX_PANE empty (None) or that pane.
    Menu(Option<&'a str>),
    /// The same, left by its parents at once (`(cmd &)`): no terminal, and no job of the server any more (as setsid or systemd-run).
    Gone(Option<&'a str>),
    /// Typed in that pane, with these words for its $TMUX and $TMUX_PANE (`TMUX="$TMUX" TMUX_PANE="$TMUX_PANE"`: its own), orphaned or not.
    Pane(&'a str, &'a str, bool),
}

/// The wrappers' `$u`: ` usage` when the remote command is the agent's `usage` or `usage2` verb (`daneel-agent usage2 NONCE`, one
/// argument): the usage thread asks `usage2` of an agent that can.
pub const USAGE_MARK: &str =
    "u=; for a; do case $a in *' usage '* | *' usage2 '*) u=' usage' ;; esac; done\n";

impl Lab {
    pub fn new(test: &str, poll: &str) -> Option<Self> {
        Self::with(test, poll, &[], |_| String::new())
    }

    /// `more`: tmux servers beyond the two hosts; `extra`: goes into the configuration.
    pub fn with(
        test: &str,
        poll: &str,
        more: &[&str],
        extra: impl Fn(&Hosts) -> String,
    ) -> Option<Self> {
        let (true, Some(sshd)) = (tmux_present(), sshd()) else {
            return None;
        };
        let h = Hosts::start(test, &sshd, &[&["host-a", "host-b"], more].concat());
        // Every ssh the service starts leaves a line with its destination; an ask of `usage` (usage.rs, once a minute) `<destination> usage`,
        // which `calls` does not count: the polls are what those tests count.
        let ssh = h.path("ssh");
        let script = format!(
            "#!/bin/sh\n{USAGE_MARK}for a; do case $a in host-?) echo \"$a$u\" >>'{}' ;; esac; done\nexec ssh \"$@\"\n",
            h.path("calls").display()
        );
        daneel_lab::write_program(&ssh, &script);
        std::fs::create_dir_all(h.path("c/daneel")).expect("mkdir");
        // The service shares one connection a host only when its control dir (runtime/daneel/c) leaves room for ssh's socket name, 40 bytes on
        // Linux (transport ssh.rs `control_dir`): with a test name past about 7 characters it shares none. A test of the shared connection asserts
        // that its socket is there (tests/service.rs control_sockets); without that a long name once made such a test pass testing nothing.
        let config = format!(
            r#"{{"hosts":{{"host-a":{{}},"host-b":{{}}}},"ssh":{{"config":"{}","program":"{}"}},"poll":{poll}{}}}"#,
            h.ssh_config().display(),
            ssh.display(),
            extra(&h)
        );
        std::fs::write(h.path("c/daneel/config.json"), config).expect("write");
        Some(Lab { h })
    }

    pub fn daneel(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        c.args(args)
            .env_clear()
            .env("PATH", self.h.client_path())
            .env("HOME", self.h.path(""))
            .env("XDG_CONFIG_HOME", self.h.path("c"))
            // Also for what a lab tmux server starts, which has the test's own environment under this: the palette once wrote into the real one.
            .env("XDG_STATE_HOME", self.h.path("state"))
            .env("XDG_RUNTIME_DIR", self.h.runtime())
            // Without tmux.socket it looks for a server at the default places, /tmp among them, where the developer's may be (the hermetic
            // check's decoy, 2026-12-21): this one has none.
            .env("TMUX_TMPDIR", self.h.runtime())
            // the service reads Claude Code's transcripts there (usage.rs): the lab's, never the developer's
            .env("CLAUDE_CONFIG_DIR", self.h.path(".claude"));
        c
    }

    /// `daneel ARGS` as a person or an agent of host-c's terminal server asks it, run by that server (the service places who asks by the
    /// kernel's peer pid, its ancestors and its terminal, so a command from the test process is nobody's): exit code and what it wrote.
    pub fn daneel_as(&self, by: By<'_>, args: &[&str]) -> (i32, String) {
        static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let q = |a: &str| format!("'{}'", a.replace('\'', "'\\''"));
        let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (out, rc) = (
            self.h.path(&format!("as-{n}.out")),
            self.h.path(&format!("as-{n}.rc")),
        );
        let tmux_env = match by {
            By::Menu(None) | By::Gone(None) => "TMUX=\"$TMUX\" TMUX_PANE=".to_owned(),
            By::Menu(Some(p)) | By::Gone(Some(p)) => format!("TMUX=\"$TMUX\" TMUX_PANE={p}"),
            By::Pane(_, env, _) => env.to_owned(),
        };
        let cmd = format!(
            "cd /; env -i {tmux_env} PATH={path} HOME={home} XDG_CONFIG_HOME={home}/c XDG_STATE_HOME={home}/state XDG_RUNTIME_DIR={run} TMUX_TMPDIR={run} CLAUDE_CONFIG_DIR={home}/.claude {bin} {args} >{out} 2>&1; echo $? >{rc}.tmp; mv {rc}.tmp {rc}",
            path = q(&self.h.client_path().to_string_lossy()),
            home = q(&self.h.path("").to_string_lossy()),
            run = q(&self.h.runtime().to_string_lossy()),
            bin = q(env!("CARGO_BIN_EXE_daneel")),
            args = args.iter().map(|a| q(a)).collect::<Vec<_>>().join(" "),
            out = q(&out.to_string_lossy()),
            rc = q(&rc.to_string_lossy()),
        );
        match by {
            // the bar's menus: a job of the server (run-shell), $TMUX_PANE empty or the tab's pane
            By::Menu(_) => {
                self.h.tmux("host-c", &["run-shell", "-b", &cmd]);
            }
            // the command waits until the job that started it is gone, so that its parent is no longer a job of the server when it asks (a
            // race under load otherwise: the re-audit); the pane's orphan below has the pane's terminal either way
            By::Gone(_) => {
                let script = self.h.path(&format!("as-{n}.sh"));
                std::fs::write(
                    &script,
                    format!("while kill -0 \"$1\" 2>/dev/null; do sleep 0.05; done\n{cmd}\n"),
                )
                .expect("write");
                let job = format!(
                    "sh -c 'sh \"$0\" $$ & exit 0' {}",
                    q(&script.to_string_lossy())
                );
                self.h.tmux("host-c", &["run-shell", "-b", &job]);
            }
            // typed in the pane (its process respawned: the pane keeps its id and options); orphaned: left by its parents at once, as `(cmd &)`
            By::Pane(pane, _, orphan) => {
                let cmd = if orphan {
                    format!("( ( {cmd} ) & ); exec sleep 600")
                } else {
                    format!("{cmd}; exec sleep 600")
                };
                self.h
                    .tmux("host-c", &["respawn-pane", "-k", "-t", pane, &cmd]);
            }
        }
        let code = daneel_lab::until(
            "the asked command ends",
            Duration::from_secs(60),
            Duration::from_millis(20),
            || {
                std::fs::read_to_string(&rc)
                    .map_err(|e| e.to_string())?
                    .trim()
                    .parse::<i32>()
                    .map_err(|e| e.to_string())
            },
        );
        (code, std::fs::read_to_string(&out).expect("its output"))
    }

    /// `daneel client run`, on the PATH the module gives the installed service (DANEEL_SERVICE_PATH, set by the gate and slow-rounds; with
    /// DANEEL_REQUIRE_SERVICE_PATH=1 its absence is a failure) after the lab's guard folder (its tmux, and the fakes a test puts there);
    /// without it, the client's.
    pub fn service(&self) -> Service {
        let log = std::fs::File::create(self.h.path("service.log")).expect("create");
        let mut c = self.daneel(&["client", "run"]);
        match std::env::var_os("DANEEL_SERVICE_PATH") {
            Some(p) => {
                let dirs = std::iter::once(self.h.path("guard")).chain(std::env::split_paths(&p));
                c.env("PATH", std::env::join_paths(dirs).expect("PATH"));
            }
            None => assert!(
                std::env::var_os("DANEEL_REQUIRE_SERVICE_PATH").is_none(),
                "DANEEL_REQUIRE_SERVICE_PATH is set and DANEEL_SERVICE_PATH is not"
            ),
        }
        Service(
            c.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(log)
                .spawn()
                .expect("spawn"),
        )
    }

    /// `ls --json`: how long it took, and its `data`.
    pub fn ls(&self) -> (Duration, Value) {
        let t = Instant::now();
        let o = self.daneel(&["--json", "ls"]).output().expect("spawn");
        let took = t.elapsed();
        let v = parse(String::from_utf8(o.stdout).expect("utf-8").trim_end()).expect("JSON");
        (took, v.get("data").expect("data").clone())
    }

    /// Polls `ls` until it satisfies `pred`; returns how long that took.
    #[track_caller]
    pub fn wait(&self, what: &str, pred: impl Fn(&Value) -> bool) -> Duration {
        let t = Instant::now();
        daneel_lab::until(
            what,
            Duration::from_secs(15),
            Duration::from_millis(10),
            || {
                let (_, v) = self.ls();
                if pred(&v) {
                    Ok(t.elapsed())
                } else {
                    Err(v.to_string())
                }
            },
        )
    }

    pub fn calls(&self, host: &str) -> usize {
        let text = std::fs::read_to_string(self.h.path("calls")).unwrap_or_default();
        text.lines().filter(|l| *l == host).count()
    }

    /// The service's asks of `usage` to `host`.
    pub fn usage_calls(&self, host: &str) -> usize {
        let text = std::fs::read_to_string(self.h.path("calls")).unwrap_or_default();
        text.lines()
            .filter(|l| l.strip_suffix(" usage") == Some(host))
            .count()
    }

    /// From now on each ssh also writes "<destination> end" once it has ended, before the service has its answer, for `polls_ended_since`.
    /// Only for a test of the service's polls: the wrapper then runs ssh rather than exec-ing it, and a poll past its time is killed with its
    /// whole group (run_with), but a view's ssh is killed alone, which left the real ssh running and the view's pane alive (tests/open.rs red,
    /// 2026-12-25).
    pub fn mark_poll_ends(&self) {
        let script = format!(
            "#!/bin/sh\n{USAGE_MARK}for a; do case $a in host-?) echo \"$a$u\" >>'{0}' ;; esac; done\nssh \"$@\"\nr=$?\nfor a; do case $a in host-?) echo \"$a$u end\" >>'{0}' ;; esac; done\nexit $r\n",
            self.h.path("calls").display()
        );
        daneel_lab::write_program(&self.h.path("ssh"), &script);
    }

    /// Where the call log ends now, for `polls_ended_since`.
    pub fn mark(&self) -> usize {
        let text = std::fs::read_to_string(self.h.path("calls")).unwrap_or_default();
        text.lines().count()
    }

    /// The calls to `host` that both started and ended after `mark`. Calls to one host never overlap while it polls.
    pub fn polls_ended_since(&self, host: &str, mark: usize) -> usize {
        let text = std::fs::read_to_string(self.h.path("calls")).unwrap_or_default();
        let (mut open, mut ended) = (false, 0);
        for l in text.lines().skip(mark) {
            if l == host {
                open = true;
            } else if open && l.strip_suffix(" end") == Some(host) {
                open = false;
                ended += 1;
            }
        }
        ended
    }

    pub fn set_state(&self, host: &str, state: &str) {
        self.h.tmux(
            host,
            &["set-option", "-p", "-t", "main:0", "@claude", state],
        );
    }
}

pub struct Service(pub Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn source(v: &Value) -> Option<&str> {
    v.get("source").and_then(Value::as_str)
}

pub fn host<'v>(v: &'v Value, name: &str) -> Option<&'v Value> {
    v.get("hosts")?
        .as_array()?
        .iter()
        .find(|h| h.get("host").and_then(Value::as_str) == Some(name))
}

pub fn ok(v: &Value, name: &str) -> bool {
    host(v, name)
        .and_then(|h| h.get("ok"))
        .and_then(Value::as_bool)
        == Some(true)
}

pub fn state<'v>(v: &'v Value, name: &str) -> Option<&'v str> {
    host(v, name)?
        .get("panes")?
        .as_array()?
        .first()?
        .get("state")?
        .as_str()
}

pub fn served(v: &Value) -> bool {
    source(v) == Some("service") && ok(v, "host-a") && ok(v, "host-b")
}

impl Lab {
    #[track_caller]
    pub fn status(&self) -> (String, Option<i32>) {
        let o = self.daneel(&["status"]).output().expect("spawn");
        (String::from_utf8(o.stdout).expect("utf-8"), o.status.code())
    }

    #[track_caller]
    pub fn wait_status(&self, what: &str, pred: impl Fn(&str) -> bool) {
        daneel_lab::until(
            what,
            Duration::from_secs(15),
            Duration::from_millis(20),
            || {
                let (s, _) = self.status();
                if pred(&s) {
                    Ok(())
                } else {
                    Err(format!("{s:?}"))
                }
            },
        )
    }
}
