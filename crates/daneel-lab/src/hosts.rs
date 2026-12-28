//! L2.5: several fake hosts on one machine, without root, ports or a listener.
//!
//! Each host is a directory with its own keys, an `sshd -i` that ssh starts as its ProxyCommand, and its own private tmux server.
//! The forced command runs the client's command under /bin/sh with a clean environment: the account's login shell may be one whose rc files point tmux at the live server.
//! sshd runs that forced command through the login shell, in the account's home: `SetEnv` gives it the host's home (HOME, ZDOTDIR, XDG_*, no
//! BASH_ENV or ENV), so it finds no rc file of the developer's, `PermitUserRC no` skips ~/.ssh/rc, and it starts with a `cd` to the host.

use crate::{LabRoot, assert_ok};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A skip never counts as green: DANEEL_REQUIRE_SSHD=1 turns a missing sshd into a failure.
/// DANEEL_LAB_SSHD overrides the command (the Nix sandbox needs a preload: its passwd entry has no usable login shell).
pub fn sshd() -> Option<String> {
    if let Ok(s) = std::env::var("DANEEL_LAB_SSHD") {
        return Some(s);
    }
    // sshd re-executes itself and refuses a relative path.
    let found = std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|d| d.join("sshd"))
            .find(|f| f.is_file())
            .and_then(|f| f.canonicalize().ok())
    });
    if found.is_none() {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_SSHD").is_none(),
            "DANEEL_REQUIRE_SSHD is set but sshd is not on PATH"
        );
        eprintln!("skipped: sshd not on PATH");
    }
    found.map(|f| f.to_str().expect("utf-8 path").to_owned())
}

const AGENT: &str = include_str!("../../../agent/daneel-agent");

/// A stopped tmux server.
pub struct Frozen(String);

impl Frozen {
    pub fn resume(self) {
        signal("-CONT", &self.0);
    }
}

fn signal(signal: &str, pid: &str) {
    assert_ok(
        &Command::new("kill")
            .args([signal, pid])
            .output()
            .expect("spawn kill"),
    );
}

impl Drop for Hosts {
    /// Shared ssh connections go to the background and outlive whoever opened them.
    fn drop(&mut self) {
        for dir in ["c", "v", "k"] {
            let Ok(entries) = std::fs::read_dir(self.runtime().join("daneel").join(dir)) else {
                continue;
            };
            for socket in entries.flatten() {
                let _ = Command::new("timeout")
                    .args([
                        "-s",
                        "KILL",
                        "5",
                        "ssh",
                        "-F",
                        "/dev/null",
                        "-O",
                        "exit",
                        "-S",
                    ])
                    .arg(socket.path())
                    .arg("x")
                    .output();
            }
        }
        if let Some(calls) = self.refused() {
            let m = format!("tmux outside the lab:\n{calls}");
            // A second panic would abort, and then nothing cleans up.
            if std::thread::panicking() {
                eprintln!("{m}");
            } else {
                panic!("{m}");
            }
        }
    }
}

pub struct Hosts {
    root: LabRoot,
    names: Vec<String>,
}

impl Hosts {
    /// Starts one host per name, each with a running tmux server.
    pub fn start(test: &str, sshd: &str, names: &[&str]) -> Self {
        let root = LabRoot::new(test);
        std::fs::create_dir_all(root.path()).expect("mkdir lab root");
        let mut hosts = Hosts {
            root,
            names: Vec::new(),
        };
        std::fs::create_dir(hosts.runtime()).expect("mkdir runtime");
        hosts.guard_tmux();
        keygen(&hosts.path("client_key"));
        let (mut config, mut known) = (String::new(), String::new());
        for &name in names {
            let dir = hosts.path(name);
            std::fs::create_dir_all(dir.join("bin")).expect("mkdir host");
            std::fs::create_dir_all(dir.join("homedir")).expect("mkdir host home");
            keygen(&dir.join("host_key"));
            let key = std::fs::read_to_string(dir.join("host_key.pub")).expect("host key");
            known.push_str(&format!("{name} {key}"));
            let d = dir.display();
            let path = tools(&std::env::var_os("PATH").expect("PATH"));
            let path = path.to_str().expect("UTF-8");
            write(
                &dir.join("sshd_config"),
                &format!(
                    "HostKey {d}/host_key\n\
                     AuthorizedKeysFile {}\n\
                     StrictModes no\nUsePAM no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nPidFile none\nMaxSessions 10\n\
                     PermitUserRC no\n\
                     SetEnv HOME={d}/homedir ZDOTDIR={d}/homedir XDG_CONFIG_HOME={d}/homedir/.config XDG_STATE_HOME={d}/homedir/.local/state XDG_DATA_HOME={d}/homedir/.local/share XDG_CACHE_HOME={d}/homedir/.cache BASH_ENV= ENV=\n\
                     ForceCommand cd {d} || exit 1; PATH={d}/bin:{path}; export PATH; exec env -i PATH=\"$PATH\" HOME=\"$HOME\" LC_ALL=C.UTF-8 DANEEL_TMUX_SOCKET={d}/tmux DANEEL_LAB_LOGIN_HOME=\"$HOME\" SSH_ORIGINAL_COMMAND=\"$SSH_ORIGINAL_COMMAND\" /bin/sh -c 'exec /bin/sh -c \"$SSH_ORIGINAL_COMMAND\"'\n",
                    hosts.path("client_key.pub").display()
                ),
            );
            config.push_str(&format!(
                "Host {name}\n  HostKeyAlias {name}\n  ProxyCommand {sshd} -i -f {d}/sshd_config -E {d}/sshd.log\n"
            ));
            hosts.names.push(name.to_owned());
            hosts.install_agent(name, AGENT);
            hosts.start_tmux(name);
        }
        write(&hosts.path("known_hosts"), &known);
        config.push_str(&format!(
            "Host *\n  UserKnownHostsFile {0}/known_hosts\n  GlobalKnownHostsFile /dev/null\n  IdentityFile {0}/client_key\n  IdentitiesOnly yes\n  IdentityAgent none\n",
            hosts.root.path().display()
        ));
        write(&hosts.ssh_config(), &config);
        hosts
    }

    /// A path under the lab root.
    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.path().join(rel)
    }

    /// The first tmux on `client_path`: it only talks to this lab's servers. Anything else it refuses and notes down, and the lab fails;
    /// but `-V` alone, which prints the version and asks no server (doctor).
    fn guard_tmux(&self) {
        let dir = self.path("guard");
        std::fs::create_dir(&dir).expect("mkdir guard");
        let real = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|d| d.join("tmux"))
            .find(|f| f.is_file())
            .expect("tmux on PATH");
        let file = dir.join("tmux");
        crate::write_program(
            &file,
            &format!(
                "#!/bin/sh\n[ \"$*\" != -V ] || exec {1} -V\np=; s=; for a; do [ \"$p\" = -S ] && s=$a && break; p=$a; done\ncase $s in *..*) ;; {0}/*) exec {1} \"$@\" ;; esac\necho \"tmux $*\" >>{0}/refused\nexit 97\n",
                self.root.path().display(),
                real.display()
            ),
        );
    }

    /// PATH for the program under test.
    /// Hosts that an earlier process started and left running (`daneel-lab up`): dropping them stops everything and removes the root.
    pub fn adopt(root: &Path) -> Result<Self, String> {
        let root = LabRoot::adopt(root)?;
        let mut names: Vec<String> = std::fs::read_dir(root.path())
            .map_err(|e| e.to_string())?
            .flatten()
            .filter(|e| e.path().join("tmux").exists())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        Ok(Hosts { root, names })
    }

    /// Leaves everything running for a later process, and says where.
    pub fn keep(self) -> PathBuf {
        let root = self.root.path().to_path_buf();
        std::mem::forget(self);
        root
    }

    pub fn client_path(&self) -> OsString {
        let path = tools(&std::env::var_os("PATH").expect("PATH"));
        let dirs = std::iter::once(self.path("guard")).chain(std::env::split_paths(&path));
        std::env::join_paths(dirs).expect("PATH")
    }

    /// Takes the calls that the guard refused.
    pub fn refused(&self) -> Option<String> {
        let f = self.path("refused");
        let text = std::fs::read_to_string(&f).ok()?;
        std::fs::remove_file(f).expect("remove");
        Some(text)
    }

    /// The client's XDG_RUNTIME_DIR.
    pub fn runtime(&self) -> PathBuf {
        self.path("r")
    }

    pub fn ssh_config(&self) -> PathBuf {
        self.path("ssh_config")
    }

    /// `ssh HOST COMMAND` with no shared connection; killed (no exit code) after 10 s (a hung test would be killed from outside, and then nothing cleans up its servers).
    pub fn ssh(&self, host: &str, command: &str) -> Output {
        // ssh runs its ProxyCommand through $SHELL: the lab's, with the lab's home.
        let mut c = Command::new("timeout");
        crate::lab_env(&mut c, self.root.path())
            .args(["-s", "KILL", "10", "ssh", "-F"])
            .arg(self.ssh_config())
            .args(["-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes"])
            .args([host, command])
            .stdin(Stdio::null())
            .output()
            .expect("spawn ssh")
    }

    pub fn start_tmux(&self, host: &str) {
        self.start_tmux_with(host, "tmux");
    }

    /// Starts the host's server from another tmux binary (a server of another version than the one on PATH); stop the old one first.
    pub fn start_tmux_with(&self, host: &str, bin: &str) {
        let agent = self.fake_agent(host);
        let agent = agent.to_str().expect("UTF-8");
        assert_ok(
            &self
                .tmux_command_of(host, bin)
                .args([
                    "-f",
                    "/dev/null",
                    "new-session",
                    "-d",
                    "-s",
                    "main",
                    "-x",
                    "80",
                    "-y",
                    "24",
                    agent,
                    ";",
                ])
                .args(["set-option", "-g", "default-shell", "/bin/sh", ";"])
                .args(["set-option", "-g", "default-command", agent])
                .output()
                .expect("spawn tmux"),
        );
    }

    /// A pane's command that runs `script` under the host's fake agent (`fake_agent`), which stays in front while it runs: for a pane whose
    /// `@claude` a test sets. `script` must not `exec` its last program, or that one is in front.
    pub fn as_agent(&self, host: &str, script: &str) -> String {
        crate::as_agent_in(&self.path(host).join("agent-bin"), script)
    }

    /// What a host's panes run: bash under the name claude (crate::fake_agent), so that an agent is in front of each and the `@claude` a test sets is
    /// believed (daneel-core's believe: a state over a plain shell is an agent that ended). On Linux tmux shows argv[0]'s base name (measured with `exec -a`, tests/open.rs a_seen_agent_stays_a_row…; a symlink alone cannot tell argv[0] from the process name).
    /// Outside the host's PATH: a bare `claude` is never this one, nor the developer's real one in a test.
    pub fn fake_agent(&self, host: &str) -> PathBuf {
        crate::fake_agent(&self.path(host).join("agent-bin"))
    }

    fn tmux_command(&self, host: &str) -> Command {
        self.tmux_command_of(host, "tmux")
    }

    fn tmux_command_of(&self, host: &str, bin: &str) -> Command {
        assert!(self.names.iter().any(|n| n == host), "no host {host}");
        let mut c = Command::new(bin);
        crate::lab_env(&mut c, &self.path(host))
            .arg("-u")
            .arg("-S")
            .arg(self.path(host).join("tmux"));
        c
    }

    /// Runs a tmux command on the host's server, which must succeed.
    #[track_caller]
    /// A tmux command that may fail: what it said, and whether it did.
    pub fn try_tmux(&self, host: &str, args: &[&str]) -> Result<String, String> {
        let out = self
            .tmux_command(host)
            .args(args)
            .output()
            .expect("spawn tmux");
        let text = |b: &[u8]| String::from_utf8_lossy(b).trim_end_matches('\n').to_owned();
        if out.status.success() {
            Ok(text(&out.stdout))
        } else {
            Err(text(&out.stderr))
        }
    }

    /// `Server::press_when` on a host's server: the keys once `when` is on the pane's screen.
    #[track_caller]
    pub fn press_when(&self, host: &str, pane: &str, when: &str, keys: &[&str]) -> String {
        crate::press_when(|a| self.tmux(host, a), pane, when, keys)
    }

    pub fn tmux(&self, host: &str, args: &[&str]) -> String {
        let out = self
            .tmux_command(host)
            .args(args)
            .output()
            .expect("spawn tmux");
        assert_ok(&out);
        String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_owned()
    }

    /// Puts a program on the host as its `daneel-agent`.
    /// Whole at once: written beside it, made executable and renamed over it, so a poll that starts it meanwhile runs the old one or the new
    /// one (audit: written in place, a poll got "Text file busy" or a file not executable yet, a code of its own in the service's log).
    pub fn install_agent(&self, host: &str, script: &str) {
        let f = self.path(host).join("bin/daneel-agent");
        let new = self.path(host).join("bin/.daneel-agent.new");
        crate::write_program(&new, script);
        std::fs::rename(&new, &f).expect("rename the agent into place");
    }

    /// SIGSTOP on the host's tmux server: the host still accepts connections, and every tmux command on it hangs. Returns the server for `resume`.
    pub fn freeze_tmux(&self, host: &str) -> Frozen {
        let pid = self.tmux(host, &["display-message", "-p", "#{pid}"]);
        signal("-STOP", &pid);
        Frozen(pid)
    }

    /// Stops the host's tmux server, frozen or not.
    pub fn stop_tmux(&self, host: &str) {
        assert_ok(&self.root.sh(&format!(
            "dtl_stop '{}'",
            self.path(host).join("tmux").display()
        )));
    }
}

/// PATH without the directories where this machine has Daneel installed: a lab host has the agent that its test gives it, or none.
fn tools(path: &std::ffi::OsStr) -> std::ffi::OsString {
    // and never a real agent program: `daneel new` starts claude, opencode or codex from this PATH (the flake's sandbox has none of
    // these folders, so nothing the lab needs is in them)
    let own = |d: &Path| {
        ["daneel", "daneel-agent", "claude", "opencode", "codex"]
            .into_iter()
            .find(|p| d.join(p).exists())
    };
    let (mut kept, mut dropped) = (Vec::new(), Vec::new());
    for d in std::env::split_paths(path) {
        match own(&d) {
            Some(why) => dropped.push((d, why)),
            None => kept.push(d),
        }
    }
    // a folder left out may also hold what the lab needs (audit): say so here, not as a test that fails for no reason it gives. What
    // was dropped and why, and the whole PATH: once on a builder ssh was "lost" and the same check alone passed (28 Dec), so the message
    // must tell a folder dropped from a tool that no folder had at that moment
    for tool in ["tmux", "ssh", "sh"] {
        if kept.iter().any(|d| d.join(tool).exists()) {
            continue;
        }
        let with: Vec<String> = dropped
            .iter()
            .filter(|(d, _)| d.join(tool).exists())
            .map(|(d, why)| format!("{} (it has {why})", d.display()))
            .collect();
        if with.is_empty() {
            panic!(
                "the lab's PATH has no {tool}: in no folder of it at this moment; dropped as an agent's: {dropped:?}; PATH: {}",
                path.to_string_lossy()
            );
        }
        panic!(
            "the lab's PATH lost {tool}: it is only in {}, left out for an agent's program there; PATH: {}",
            with.join(", "),
            path.to_string_lossy()
        );
    }
    std::env::join_paths(kept).expect("PATH")
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("write lab file");
}

fn keygen(path: &Path) {
    let out = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", "lab", "-f"])
        .arg(path)
        .output()
        .expect("spawn ssh-keygen");
    assert_ok(&out);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The PATH check says which: a tool only in a folder dropped as an agent's (that folder and what it has), or a tool in no folder at
    /// all (a transient to look for), each with the PATH.
    #[test]
    fn a_lost_tool_says_where_it_was_and_the_path() {
        let base = std::env::temp_dir().join(format!("dt-tools-{}", std::process::id()));
        let (agent, plain) = (base.join("agent"), base.join("plain"));
        for d in [&agent, &plain] {
            std::fs::create_dir_all(d).expect("mkdir");
        }
        for f in [
            agent.join("claude"),
            agent.join("ssh"),
            plain.join("tmux"),
            plain.join("sh"),
        ] {
            std::fs::write(f, "").expect("write");
        }
        let said = |dirs: &[&Path]| {
            let path = std::env::join_paths(dirs).expect("PATH");
            let p = std::panic::catch_unwind(|| tools(&path)).expect_err("a panic");
            p.downcast_ref::<String>().cloned().unwrap_or_default()
        };
        let lost = said(&[&agent, &plain]);
        assert!(
            lost.contains("lost ssh")
                && lost.contains("it has claude")
                && lost.contains(&*plain.to_string_lossy()),
            "{lost}"
        );
        let none = said(&[&plain]);
        assert!(
            none.contains("has no ssh") && none.contains("in no folder"),
            "{none}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_lab_host_does_not_see_what_this_machine_has_installed() {
        let root = std::env::temp_dir().join(format!("daneel-tools-{}", std::process::id()));
        let mut dirs = Vec::new();
        for (dir, program) in [
            ("a", "tmux"),
            ("b", "daneel-agent"),
            ("c", "daneel"),
            ("d", "sh"),
            ("e", "ssh"),
        ] {
            let d = root.join(dir);
            std::fs::create_dir_all(&d).expect("mkdir");
            write(&d.join(program), "");
            dirs.push(d);
        }
        let path = std::env::join_paths(&dirs).expect("path");
        let left: Vec<_> = std::env::split_paths(&tools(&path)).collect();
        // ssh beside claude: left out with it, and the lab says so rather than fail later for no reason it gives
        write(&dirs[4].join("claude"), "");
        let lost = std::panic::catch_unwind(|| tools(&path)).expect_err("ssh lost");
        std::fs::remove_dir_all(&root).expect("rm");
        assert_eq!(left, [dirs[0].clone(), dirs[3].clone(), dirs[4].clone()]);
        let said = lost.downcast_ref::<String>().map_or("", String::as_str);
        assert!(said.contains("lost ssh"), "{said}");
    }
}
