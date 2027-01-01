//! Asks agents: over `ssh`, with one shared connection (ControlMaster) per host and role, or directly on this machine. A hard deadline on every call,
//! failures mapped to error codes.

pub mod find;
mod local;
pub mod new;
pub mod osc;
mod run;
pub mod send;
mod ssh;

pub use local::peek as peek_here;
pub use local::{
    inside as tmux_inside, last_arg, literal, person_prefix, socket as local_socket,
    tmux as local_tmux, tmux_at as local_tmux_at, tmux_bytes as local_tmux_bytes,
    tmux_finished as local_tmux_finished, tmux_input as local_tmux_input,
    tmux_opened as local_tmux_opened, tmux_opened_child as local_tmux_opened_child,
};
pub use run::{Finished, RunError, run, run_with};
pub use ssh::{
    CLOSE_TABS_BYTES, CLOSE_TABS_MAX, ClosedTab, Ended, FarTab, GROUP_MAX, Grouped, How, MoveEnded,
    Offered, Retitled, Role, Unmarked, WORKS_MOST, close_moved as remote_close_moved,
    close_tabs as remote_close_tabs, close_tabs_input, close_view, end_agent as remote_end_agent,
    group as remote_group, group_name_ok, history as remote_history, key_file,
    move_works as remote_move_works, offered_in, offered_key, paste as remote_paste, private_dir,
    rename as remote_rename, restart_pane, restart_words_ok, retitle as remote_retitle,
    role as remote_role, seen as remote_seen, sendable_command,
    unmark_moved as remote_unmark_moved, unrename as remote_unrename, unseen as remote_unseen,
    view, view_number,
};

use daneel_core::Error;

/// `cannot run PROGRAM: why`. A bare name that is not found says what to do: what a click, a key or a popup starts has the tmux server's
/// PATH, not a shell's, and a server started by a service manager may have no ssh (a click on a desk opened "cannot run ssh: No such file
/// or directory", 29 Dec; from a shell the same view worked). `setting`: the one that names the program (ssh.program), if there is one.
pub fn cannot_run(program: &str, setting: Option<&str>, e: &std::io::Error) -> Error {
    let error = Error::new(
        daneel_core::Code::Spawn,
        format!("cannot run {program}: {e}"),
    );
    if e.kind() != std::io::ErrorKind::NotFound || program.contains('/') {
        return error;
    }
    match setting {
        Some(s) => error.says(&daneel_i18n::errors::SET_PROGRAM_PATH, &[program, s]),
        None => error.says(&daneel_i18n::errors::ON_SERVER_PATH, &[program]),
    }
}
use daneel_core::config::{Config, Host};
use daneel_proto::Reply;
use std::path::Path;

/// The agent, for this machine and for the hosts that have none installed.
const AGENT_SOURCE: &str = include_str!("../../../agent/daneel-agent");
const AGENT_VERSION_LINE: &str =
    concat!("\nDANEEL_AGENT_VERSION=", env!("CARGO_PKG_VERSION"), "\n");

/// The agent with this build's version in it, as flake.nix puts it into the installed one, and without its comment lines; made once.
/// It is one argument (`sh -c`), and Linux takes at most 128 KiB in one (MAX_ARG_STRLEN, E2BIG past it): whole it is over that, and half of
/// it is comments. Every line that begins with `# ` is one, in awk's programs too; a text with such a line would lose it.
fn agent() -> &'static str {
    static A: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        let source = AGENT_SOURCE.replacen(
            AGENT_VERSION_LINE,
            &format!("\nDANEEL_AGENT_VERSION={}\n", daneel_proto::VERSION),
            1,
        );
        let mut out = String::with_capacity(source.len());
        for line in source.split_inclusive('\n') {
            let text = line.trim_start();
            if !text.starts_with("# ") && text.trim_end() != "#" {
                out.push_str(line);
            }
        }
        out
    })
}

/// The agents of the configured hosts, as one role asks them.
pub struct Agents<'a> {
    config: &'a Config,
    ssh: ssh::Ssh<'a>,
    /// Hosts whose agent answered `snapshot2` with unknown_verb: asked `snapshot` until one of its answers offers `snapshot2`.
    old: std::sync::Mutex<Verbs>,
}

impl<'a> Agents<'a> {
    /// `runtime` is the directory for sockets, normally `$XDG_RUNTIME_DIR`; without one, every call makes its own connection.
    pub fn new(config: &'a Config, role: Role, runtime: Option<&Path>) -> Self {
        Agents {
            config,
            ssh: ssh::Ssh::new(config, role, runtime),
            old: std::sync::Mutex::new(Verbs::default()),
        }
    }

    /// A host's panes: `snapshot5` where its agent offered it (snapshot4's and an asking pane's question), `snapshot4` where it offered that
    /// (snapshot3's and each window's group), `snapshot3` where it offered that (and
    /// whether a shell in front is the pane's own), `snapshot2` (a pane's death
    /// and an agent in its start command, for daneel-core's believe), or `snapshot` from an agent of before, whose panes then say neither.
    /// `questions`: panel.ask_text; without it `snapshot5` is never asked, so that no question's text leaves the host for nobody.
    pub fn snapshot(&self, host: &Host, questions: bool) -> Result<Reply, Error> {
        let mut r = snapshot_with(&self.old, &host.name, questions, |verb| {
            self.ask(host, verb)
        });
        if let Ok(r) = &mut r {
            redact_questions(r);
        }
        r
    }

    pub fn ask(&self, host: &Host, verb: &str) -> Result<Reply, Error> {
        if host.local {
            local::ask(self.config, verb)
        } else {
            self.ssh.ask(host, verb)
        }
    }

    /// `Ssh::other_keys`; none on this machine, nor for a host that is sent the agent: that key may run anything as it is.
    pub fn other_keys(&self, host: &Host) -> Option<Vec<String>> {
        if host.local || host.streamed {
            return Some(Vec::new());
        }
        self.ssh.other_keys(host)
    }

    /// Takes no more calls on the shared connection, if there is one; those under way finish on it.
    pub fn retire(&self, host: &Host) {
        if !host.local {
            self.ssh.retire(host);
        }
    }
}

/// A question is conversation text, and a permission's can carry a command's secret (`export API_TOKEN=…`): what looks secret is taken out here,
/// where every snapshot arrives, before anything shows or keeps it. A cut question lost its last word before (daneel_proto). From a private key's
/// header on nothing is kept: its lines are one here, which the redactor, made for lines, reads as code that names a header.
fn redact_questions(r: &mut Reply) {
    let mut out = Vec::new();
    for p in &mut r.panes {
        let Some(q) = &p.question else { continue };
        out.clear();
        let key = daneel_core::redact::key_start(q);
        daneel_core::redact::Redactor::new(daneel_core::redact::Keep::Text, true)
            .line(&q.as_bytes()[..key.unwrap_or(q.len())], &mut out);
        if key.is_some() {
            out.truncate(out.trim_ascii_end().len());
            out.extend_from_slice(" «redacted:private_key»".as_bytes());
        }
        p.question =
            Some(String::from_utf8_lossy(&out).trim().to_owned()).filter(|q| !q.is_empty());
    }
}

/// An agent of before refuses a verb it does not know so, on a login of the user's and on the polling key's forced command alike.
fn unknown_verb(e: &Error) -> bool {
    e.code == daneel_core::Code::AgentError && e.message == "the agent reported: unknown_verb"
}

/// Which snapshot verb a host's agent takes, as learned from its answers: hosts that refused `snapshot2` (an agent of before), and hosts whose
/// last answer offered `snapshot3`, `snapshot4` (the windows' groups), `snapshot5` (an asking pane's question), `snapshot6` and `snapshot7`
/// (the panes' roles: snapshot4's and snapshot5's with them).
#[derive(Default)]
struct Verbs {
    refused2: Vec<String>,
    offers3: Vec<String>,
    offers4: Vec<String>,
    offers5: Vec<String>,
    offers6: Vec<String>,
    offers7: Vec<String>,
}

/// The newest snapshot a host's agent takes: `snapshot7` where `questions` are wanted, else `snapshot6` (the panes' roles too), then `snapshot5` where
/// `questions` are wanted, else `snapshot4`, else `snapshot3`, once an answer offered it (the first poll of a new agent asks `snapshot2`, which
/// every agent of believable states answers), back to `snapshot2` when it is refused (an agent put back), and `snapshot` for an agent of before.
fn snapshot_with(
    old: &std::sync::Mutex<Verbs>,
    host: &str,
    questions: bool,
    ask: impl Fn(&str) -> Result<Reply, Error>,
) -> Result<Reply, Error> {
    let lock = || {
        old.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    // what an answer offers, for the next poll
    let learn = |r: &Result<Reply, Error>| {
        if let Ok(r) = r {
            let mut v = lock();
            let Verbs {
                offers3,
                offers4,
                offers5,
                offers6,
                offers7,
                ..
            } = &mut *v;
            for (verb, list) in [
                ("snapshot3", offers3),
                ("snapshot4", offers4),
                ("snapshot5", offers5),
                ("snapshot6", offers6),
                ("snapshot7", offers7),
            ] {
                let had = list.iter().position(|h| h == host);
                match (r.agent.can(verb), had) {
                    (true, None) => list.push(host.to_owned()),
                    (false, Some(i)) => {
                        list.swap_remove(i);
                    }
                    _ => {}
                }
            }
        }
    };
    if questions && lock().offers7.iter().any(|h| h == host) {
        match ask("snapshot7") {
            Err(e) if unknown_verb(&e) => lock().offers7.retain(|h| h != host),
            r => {
                learn(&r);
                return r;
            }
        }
    }
    if !questions && lock().offers6.iter().any(|h| h == host) {
        match ask("snapshot6") {
            Err(e) if unknown_verb(&e) => lock().offers6.retain(|h| h != host),
            r => {
                learn(&r);
                return r;
            }
        }
    }
    if questions && lock().offers5.iter().any(|h| h == host) {
        match ask("snapshot5") {
            Err(e) if unknown_verb(&e) => lock().offers5.retain(|h| h != host),
            r => {
                learn(&r);
                return r;
            }
        }
    }
    if lock().offers4.iter().any(|h| h == host) {
        match ask("snapshot4") {
            Err(e) if unknown_verb(&e) => lock().offers4.retain(|h| h != host),
            r => {
                learn(&r);
                return r;
            }
        }
    }
    if lock().offers3.iter().any(|h| h == host) {
        match ask("snapshot3") {
            Err(e) if unknown_verb(&e) => lock().offers3.retain(|h| h != host),
            r => {
                learn(&r);
                return r;
            }
        }
    }
    if !lock().refused2.iter().any(|h| h == host) {
        match ask("snapshot2") {
            Err(e) if unknown_verb(&e) => lock().refused2.push(host.to_owned()),
            r => {
                learn(&r);
                return r;
            }
        }
    }
    let r = ask("snapshot");
    // updated since: the next poll asks the new verb
    if r.as_ref().is_ok_and(|r| r.agent.can("snapshot2")) {
        lock().refused2.retain(|h| h != host);
    }
    learn(&r);
    r
}

#[cfg(test)]
mod cannot_run_tests {
    use std::io::{Error, ErrorKind};

    /// Only a bare name that is not found gets the advice: a path is the person's own choice, and another failure is not the PATH's.
    #[test]
    fn a_bare_name_not_found_says_what_to_set() {
        let not_found = || Error::from(ErrorKind::NotFound);
        let to_do = |program, setting, e: &Error| {
            crate::cannot_run(program, setting, e)
                .to_do()
                .map(str::to_owned)
        };
        let ssh = to_do("ssh", Some("ssh.program"), &not_found()).unwrap_or_default();
        assert!(
            ssh.starts_with("ssh is not on this PATH")
                && ssh.ends_with("set ssh.program to its full path"),
            "{ssh}"
        );
        let tmux = to_do("tmux", None, &not_found()).unwrap_or_default();
        assert!(
            tmux.ends_with("add its folder to the PATH the tmux server starts with"),
            "{tmux}"
        );
        assert_eq!(to_do("/x/ssh", Some("ssh.program"), &not_found()), None);
        assert_eq!(
            to_do(
                "ssh",
                Some("ssh.program"),
                &Error::from(ErrorKind::PermissionDenied)
            ),
            None
        );
        let e = crate::cannot_run("ssh", Some("ssh.program"), &not_found());
        assert_eq!(e.code, daneel_core::Code::Spawn);
        assert!(e.message.starts_with("cannot run ssh: "), "{}", e.message);
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;
    use crate::run::Finished;
    use std::cell::RefCell;
    use std::os::unix::process::ExitStatusExt;

    fn reply(caps: &str) -> Result<Reply, Error> {
        let text = format!("DANEEL 1 0 {caps} DOWN\nEND n\n");
        Ok(daneel_proto::parse(text.as_bytes(), "n").expect("parses"))
    }

    /// What an agent of before prints for snapshot2, read as every answer is.
    fn refused() -> Result<Reply, Error> {
        let f = Finished {
            status: std::process::ExitStatus::from_raw(2 << 8),
            stdout: b"ERR unknown_verb\n".to_vec(),
            stderr: Vec::new(),
        };
        ssh::answer(&f, "n", "host-a")
    }

    /// An agent of before: snapshot2 is refused, snapshot asked, and from then on only snapshot, until an answer offers snapshot2 again.
    /// Negative: any other failure of snapshot2 is the answer, never a second ask.
    #[test]
    fn an_agent_of_before_is_asked_snapshot() {
        let old = std::sync::Mutex::new(Verbs::default());
        let asked = RefCell::new(Vec::new());
        let ask = |updated: bool| {
            let asked = &asked;
            move |verb: &str| {
                asked.borrow_mut().push(verb.to_owned());
                match (verb, updated) {
                    ("snapshot2", false) => refused(),
                    (_, false) => reply("hello,snapshot"),
                    _ => reply("hello,snapshot,snapshot2"),
                }
            }
        };
        assert!(snapshot_with(&old, "host-a", true, ask(false)).is_ok());
        assert!(snapshot_with(&old, "host-a", true, ask(false)).is_ok());
        assert_eq!(*asked.borrow(), ["snapshot2", "snapshot", "snapshot"]);
        // another host is not taken for this one
        asked.borrow_mut().clear();
        assert!(snapshot_with(&old, "host-b", true, ask(true)).is_ok());
        assert_eq!(*asked.borrow(), ["snapshot2"]);
        // updated: its snapshot offers snapshot2, which the next poll asks
        asked.borrow_mut().clear();
        assert!(snapshot_with(&old, "host-a", true, ask(true)).is_ok());
        assert!(snapshot_with(&old, "host-a", true, ask(true)).is_ok());
        assert_eq!(*asked.borrow(), ["snapshot", "snapshot2"]);
        // negative: a host that does not answer is that answer
        asked.borrow_mut().clear();
        let down = |verb: &str| -> Result<Reply, Error> {
            asked.borrow_mut().push(verb.to_owned());
            Err(Error::new(
                daneel_core::Code::HostTimeout,
                "the host did not answer in time",
            ))
        };
        let e = snapshot_with(&old, "host-c", true, down).expect_err("down");
        assert_eq!(
            (e.code, asked.borrow().len()),
            (daneel_core::Code::HostTimeout, 1)
        );
        assert!(unknown_verb(&refused().expect_err("refused")));
        assert!(!unknown_verb(&e));
    }

    /// An agent that offers snapshot3: its first poll asks snapshot2 (its answer says what it offers), then snapshot3. Put back to one without
    /// it: snapshot3 refused, snapshot2 asked in the same poll, and from then on snapshot2; an answer that stops offering it does the same.
    /// Negative: another failure of snapshot3 is the answer, never a second ask.
    #[test]
    fn an_agent_that_offers_snapshot3_is_asked_it() {
        let old = std::sync::Mutex::new(Verbs::default());
        let asked = RefCell::new(Vec::new());
        let ask = |offers: &'static str, refuses3: bool| {
            let asked = &asked;
            move |verb: &str| {
                asked.borrow_mut().push(verb.to_owned());
                if verb == "snapshot3" && refuses3 {
                    return refused();
                }
                reply(offers)
            }
        };
        let new = "hello,snapshot,snapshot2,snapshot3";
        for _ in 0..3 {
            assert!(snapshot_with(&old, "host-a", true, ask(new, false)).is_ok());
        }
        assert_eq!(*asked.borrow(), ["snapshot2", "snapshot3", "snapshot3"]);
        // put back: refused, then snapshot2 at once, and snapshot2 after
        asked.borrow_mut().clear();
        let back = "hello,snapshot,snapshot2";
        assert!(snapshot_with(&old, "host-a", true, ask(back, true)).is_ok());
        assert!(snapshot_with(&old, "host-a", true, ask(back, true)).is_ok());
        assert_eq!(*asked.borrow(), ["snapshot3", "snapshot2", "snapshot2"]);
        // offered again, then an answer of snapshot3 that no longer offers it
        asked.borrow_mut().clear();
        assert!(snapshot_with(&old, "host-a", true, ask(new, false)).is_ok());
        assert!(snapshot_with(&old, "host-a", true, ask(back, false)).is_ok());
        assert!(snapshot_with(&old, "host-a", true, ask(back, false)).is_ok());
        assert_eq!(*asked.borrow(), ["snapshot2", "snapshot3", "snapshot2"]);
        // negative: a host that does not answer snapshot3 is that answer
        assert!(snapshot_with(&old, "host-a", true, ask(new, false)).is_ok());
        asked.borrow_mut().clear();
        let down = |verb: &str| -> Result<Reply, Error> {
            asked.borrow_mut().push(verb.to_owned());
            Err(Error::new(
                daneel_core::Code::HostTimeout,
                "the host did not answer in time",
            ))
        };
        let e = snapshot_with(&old, "host-a", true, down).expect_err("down");
        assert_eq!(
            (e.code, asked.borrow().clone()),
            (daneel_core::Code::HostTimeout, vec!["snapshot3".to_owned()])
        );
    }

    /// A question that names a secret has it taken out where the snapshot arrives; one that holds none is kept as it is; a pane with none stays so.
    #[test]
    fn a_question_has_its_secrets_taken_out() {
        let mut r = reply("hello,snapshot5");
        let pane = |q: Option<&str>| daneel_proto::Pane {
            session: "s".into(),
            window_index: 0,
            window_id: 1,
            pane_id: 2,
            window_name: "w".into(),
            command: "claude".into(),
            state: "ask".into(),
            claude_session: String::new(),
            opencode_session: String::new(),
            window_active: true,
            pane_active: true,
            attached: 1,
            activity: 0,
            path: "/".into(),
            title: String::new(),
            dead: false,
            agent_start: Some(true),
            front_alone: None,
            group: None,
            question: q.map(str::to_owned),
            roles: None,
        };
        r.as_mut().expect("reply").panes = vec![
            pane(Some("Allow Bash: export API_TOKEN=hunter2 && curl x")),
            pane(Some(
                "Allow Bash: git push ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            )),
            pane(Some("Allow Read: src/main.rs?")),
            pane(None),
        ];
        let mut r = r.expect("reply");
        redact_questions(&mut r);
        let q: Vec<_> = r.panes.iter().map(|p| p.question.clone()).collect();
        let joined = format!("{q:?}");
        assert!(
            !joined.contains("hunter2") && !joined.contains("ghp_abcdef"),
            "{joined}"
        );
        assert!(
            q[0].as_deref().is_some_and(
                |s| s.starts_with("Allow Bash: export API_TOKEN=") && s.contains("redacted")
            ),
            "{q:?}"
        );
        assert_eq!(q[2].as_deref(), Some("Allow Read: src/main.rs?"));
        assert_eq!(q[3], None);
    }

    /// A question as the wire brings it (cut at 120 characters with the agent's mark when it was longer), parsed and redacted.
    fn arrived(q: &str) -> Option<String> {
        let mut sent: String = q
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(120)
            .collect();
        if q.chars().count() > 120 {
            sent.push('\u{1}');
        }
        let pane = [
            "s", "0", "@1", "%2", "w", "claude", "ask", "", "", "1", "1", "1", "0", "/", "", "0",
            "1", "-", "", &sent,
        ]
        .join("\u{1f}");
        let text = format!("DANEEL 1 0 hello,snapshot5 UP 1 2 3.8a\nPn\u{1f}{pane}\nEND n\n");
        let mut r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        assert_eq!((r.panes.len(), r.rejected), (1, 0));
        redact_questions(&mut r);
        r.panes.pop().and_then(|p| p.question)
    }

    /// A secret that straddles the cut: wherever the cut falls in it, no part of it is left, though the part alone is under the length or
    /// without the `@host` that the redactor's patterns ask for. A question that fits keeps its words.
    #[test]
    fn a_secret_at_the_cut_leaves_no_part() {
        for secret in [
            "ghp_Zq9Zq9Zq9Zq9Zq9Zq9Zq9Zq9Zq9Zq9Zq9Zq9",
            "https://deploy:Zq9Zq9Zq9Zq9Zq9@host-a/x",
            "eyJZq9Zq9Zq9Zq9.Zq9Zq9Zq9Zq9.Zq9Zq9Zq9",
            "AKIAZQ9ZQ9ZQ9ZQ9ZQ9Z",
            concat!("AGE-SECRET", "-KEY-1ZQ9ZQ9ZQ9ZQ9ZQ9ZQ9ZQ9ZQ9ZQ9"),
            "ghp_Zq9Zq9Zq9Zq9\u{200b}Zq9Zq9Zq9Zq9Zq9Zq9Zq9Zq9",
        ] {
            for lead in 60..120 {
                let q = format!("{} {secret} tail", "\u{e9}".repeat(lead));
                let left = arrived(&q).expect("the words before it");
                assert!(
                    !left.contains("Zq9") && !left.contains("ZQ9"),
                    "{lead}: {left}"
                );
                assert!(left.starts_with(&"\u{e9}".repeat(lead)), "{lead}: {left}");
            }
        }
        assert_eq!(
            arrived("Allow Read: src/main.rs?").as_deref(),
            Some("Allow Read: src/main.rs?")
        );
        assert_eq!(arrived(&"x".repeat(300)), None);
    }

    /// A private key in a question: from its header on nothing is shown, however the hook joined its lines, with its header broken by a line
    /// break, wherever the cut falls. A public key and a certificate are kept.
    #[test]
    fn a_question_ends_where_a_private_key_starts() {
        const BODY: &str = "MIIEowIBAAKCAQEAq9 xGd0b1Q8wZ";
        let pk = concat!("PRIVATE", " KEY");
        for header in [
            format!("-----BEGIN {pk}-----"),
            format!("-----BEGIN OPENSSH {pk}-----"),
            format!("-----BEGIN PGP {pk} BLOCK-----"),
            format!("---- BEGIN SSH2 ENCRYPTED {pk} ----"),
            format!("-----begin rsa {}-----", pk.to_lowercase()),
            "PuTTY-User-Key-File-3: ssh-ed25519".to_owned(),
            "Private-Lines: 4".to_owned(),
        ] {
            let mut all = vec![header.clone()];
            for i in 1..header.len() {
                all.push(format!("{}\n{}", &header[..i], &header[i..]));
                all.push(format!("{}\r\n{}", &header[..i], &header[i..]));
                all.push(format!("{}\u{200b}{}", &header[..i], &header[i..]));
                all.push(format!("{}\u{2502}{}", &header[..i], &header[i..]));
            }
            for h in all {
                for join in ["\n", " ", "\\n", ""] {
                    let q = arrived(&format!("Write: {h}{join}{BODY}{join}{BODY}"));
                    assert_eq!(
                        q.as_deref(),
                        Some("Write: \u{ab}redacted:private_key\u{bb}"),
                        "{h:?} {join:?}"
                    );
                }
            }
            for lead in 40..125 {
                let q = arrived(&format!("{} {header}\n{BODY}", "x".repeat(lead)));
                assert!(
                    q.as_deref()
                        .is_none_or(|q| !q.contains("MII") && !q.contains("xGd")),
                    "{lead}: {q:?}"
                );
            }
        }
        for kept in [
            "Write: -----BEGIN PUBLIC KEY----- MIIB",
            "Write: -----BEGIN CERTIFICATE----- MIIB",
            concat!("Explain BEGIN and PRIVATE", " KEY?"),
        ] {
            assert_eq!(arrived(kept).as_deref(), Some(kept));
        }
    }

    /// An agent that offers snapshot5 (the question): asked it from the poll after its offer; put back to one without it, snapshot5 is refused and
    /// snapshot4 asked in the same poll, then snapshot4. Negative: an agent offering only snapshot4 is never asked snapshot5.
    #[test]
    fn an_agent_that_offers_snapshot5_is_asked_it() {
        let old = std::sync::Mutex::new(Verbs::default());
        let asked = RefCell::new(Vec::new());
        let ask = |offers: &'static str, refuses5: bool| {
            let asked = &asked;
            move |verb: &str| {
                asked.borrow_mut().push(verb.to_owned());
                if verb == "snapshot5" && refuses5 {
                    return refused();
                }
                reply(offers)
            }
        };
        let five = "hello,snapshot,snapshot2,snapshot3,snapshot4,snapshot5";
        for _ in 0..3 {
            assert!(snapshot_with(&old, "host-a", true, ask(five, false)).is_ok());
        }
        assert_eq!(*asked.borrow(), ["snapshot2", "snapshot5", "snapshot5"]);
        asked.borrow_mut().clear();
        let four = "hello,snapshot,snapshot2,snapshot3,snapshot4";
        assert!(snapshot_with(&old, "host-a", true, ask(four, true)).is_ok());
        assert!(snapshot_with(&old, "host-a", true, ask(four, true)).is_ok());
        assert_eq!(*asked.borrow(), ["snapshot5", "snapshot4", "snapshot4"]);
        let only4 = std::sync::Mutex::new(Verbs::default());
        asked.borrow_mut().clear();
        for _ in 0..3 {
            assert!(snapshot_with(&only4, "host-b", true, ask(four, false)).is_ok());
        }
        assert!(
            !asked.borrow().iter().any(|v| v == "snapshot5"),
            "{:?}",
            asked.borrow()
        );
    }

    /// An agent that offers snapshot6 and snapshot7 (the panes' roles): snapshot6 without the questions wanted, snapshot7 with them; put back to
    /// one without them, the refused one falls to snapshot4 in the same poll, whose answer's offer drops snapshot7 too. Negative: an agent offering only
    /// snapshot5 is never asked either.
    #[test]
    fn an_agent_that_offers_the_roles_snapshots_is_asked_them() {
        let old = std::sync::Mutex::new(Verbs::default());
        let asked = RefCell::new(Vec::new());
        let seven = "hello,snapshot,snapshot2,snapshot3,snapshot4,snapshot5,snapshot6,snapshot7";
        let five = "hello,snapshot,snapshot2,snapshot3,snapshot4,snapshot5";
        let poll = |verbs: &std::sync::Mutex<Verbs>,
                    questions: bool,
                    offers: &'static str,
                    refuses: bool| {
            let r = snapshot_with(verbs, "host-a", questions, |verb| {
                asked.borrow_mut().push(verb.to_owned());
                if refuses && matches!(verb, "snapshot6" | "snapshot7") {
                    return refused();
                }
                reply(offers)
            });
            assert!(r.is_ok());
        };
        for questions in [false, false, true, false] {
            poll(&old, questions, seven, false);
        }
        assert_eq!(
            *asked.borrow(),
            ["snapshot2", "snapshot6", "snapshot7", "snapshot6"]
        );
        asked.borrow_mut().clear();
        poll(&old, false, five, true);
        poll(&old, true, five, true);
        poll(&old, false, five, true);
        assert_eq!(
            *asked.borrow(),
            ["snapshot6", "snapshot4", "snapshot5", "snapshot4"]
        );
        let only5 = std::sync::Mutex::new(Verbs::default());
        asked.borrow_mut().clear();
        for questions in [false, true, false, true] {
            poll(&only5, questions, five, false);
        }
        assert!(
            !asked
                .borrow()
                .iter()
                .any(|v| v == "snapshot6" || v == "snapshot7"),
            "{:?}",
            asked.borrow()
        );
    }

    /// Without the questions wanted, an agent that offers snapshot5 is asked snapshot4; wanted from one poll on, snapshot5 at that poll, and back.
    #[test]
    fn snapshot5_is_asked_only_for_wanted_questions() {
        let old = std::sync::Mutex::new(Verbs::default());
        let asked = RefCell::new(Vec::new());
        for questions in [false, false, true, true, false] {
            let r = snapshot_with(&old, "host-a", questions, |verb| {
                asked.borrow_mut().push(verb.to_owned());
                reply("hello,snapshot,snapshot2,snapshot3,snapshot4,snapshot5")
            });
            assert!(r.is_ok());
        }
        assert_eq!(
            *asked.borrow(),
            [
                "snapshot2",
                "snapshot4",
                "snapshot5",
                "snapshot5",
                "snapshot4"
            ]
        );
    }

    /// An agent that offers snapshot4 (the windows' groups): asked it from the poll after its offer; put back to one without it, snapshot4 is
    /// refused and snapshot3 asked in the same poll, then snapshot3. Negative: an agent offering only snapshot3 is never asked snapshot4.
    #[test]
    fn an_agent_that_offers_snapshot4_is_asked_it() {
        let old = std::sync::Mutex::new(Verbs::default());
        let asked = RefCell::new(Vec::new());
        let ask = |offers: &'static str, refuses4: bool| {
            let asked = &asked;
            move |verb: &str| {
                asked.borrow_mut().push(verb.to_owned());
                if verb == "snapshot4" && refuses4 {
                    return refused();
                }
                reply(offers)
            }
        };
        let four = "hello,snapshot,snapshot2,snapshot3,snapshot4";
        for _ in 0..3 {
            assert!(snapshot_with(&old, "host-a", true, ask(four, false)).is_ok());
        }
        assert_eq!(*asked.borrow(), ["snapshot2", "snapshot4", "snapshot4"]);
        asked.borrow_mut().clear();
        let three = "hello,snapshot,snapshot2,snapshot3";
        assert!(snapshot_with(&old, "host-a", true, ask(three, true)).is_ok());
        assert!(snapshot_with(&old, "host-a", true, ask(three, true)).is_ok());
        assert_eq!(*asked.borrow(), ["snapshot4", "snapshot3", "snapshot3"]);
        // negative: offering only snapshot3, it is never asked snapshot4
        let only3 = std::sync::Mutex::new(Verbs::default());
        asked.borrow_mut().clear();
        for _ in 0..3 {
            assert!(snapshot_with(&only3, "host-b", true, ask(three, false)).is_ok());
        }
        assert!(
            !asked.borrow().iter().any(|v| v == "snapshot4"),
            "{:?}",
            asked.borrow()
        );
    }
}

#[cfg(test)]
mod version_tests {
    /// Linux refuses one argument of 128 KiB and more: this machine's own panes would be gone. Some room is left, so that this is red first.
    #[test]
    fn the_agent_fits_in_one_argument() {
        let a = super::agent();
        assert!(a.len() < 120 * 1024, "{} bytes", a.len());
        // a comment after a line that goes on ends that line: without it the next one would be joined to it
        let mut before = "";
        for l in super::AGENT_SOURCE.lines() {
            assert!(
                !(l.trim_start().starts_with('#') && before.ends_with('\\')),
                "{l}"
            );
            before = l;
        }
    }

    /// The line the version goes into is there, once: else the agent would say 0.0.0 whatever the build.
    #[test]
    fn the_agent_has_its_version_line_once() {
        assert_eq!(
            super::AGENT_SOURCE
                .matches(super::AGENT_VERSION_LINE)
                .count(),
            1
        );
        assert!(super::agent().contains(&format!(
            "\nDANEEL_AGENT_VERSION={}\n",
            daneel_proto::VERSION
        )));
    }
}
