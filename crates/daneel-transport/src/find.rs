//! `find`: a host's conversations that hold some words, over the person's own login (never the polling key, whose list refuses the verb), or
//! this machine's built-in agent. The words go on stdin: in an argv every user of either machine could read them. What looks secret in the
//! text round each found word is taken out here, before anything shows or keeps it: nothing above this crate has the text as it came.

use crate::run::{RunError, run_with};
use daneel_core::config::{Config, Host};
use daneel_core::redact::{Cuts, around};
use daneel_core::{Code, Error};
pub use daneel_proto::Unread;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::Duration;

/// The agent's own bound is 8 s; this leaves room for the login.
const DEADLINE: Duration = Duration::from_secs(14);
/// 20 windows of 8 KiB (four times that where awk counts characters), and the header.
const MAX: usize = 1 << 20;
/// How much of a window is shown.
const SHOWN: usize = 160;

/// One conversation found: the wire's (daneel_proto::Found), its text cut to what is shown, without what looks secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub session: String,
    pub time: String,
    pub folder: String,
    /// Empty where nothing round the word may be shown (inside a private key block).
    pub context: String,
}

/// What a host found, and what it did not read (then none found is not "nothing there").
pub struct Finds {
    pub found: Vec<Found>,
    pub unread: Option<Unread>,
}

/// Words as the agent takes them: at most 8, each 1 to 64 bytes, no control character (checked here too, so that a refusal says why).
pub fn words_ok(words: &[String]) -> bool {
    words.len() <= 8
        && words
            .iter()
            .all(|w| !w.is_empty() && w.len() <= 64 && !w.chars().any(char::is_control))
}

pub fn find(config: &Config, host: &Host, words: &[String]) -> Result<Finds, Error> {
    if !words_ok(words) {
        return Err(Error::new(
            Code::Usage,
            "at most 8 words, each 1 to 64 bytes, no control character",
        ));
    }
    if host.streamed {
        let m = "its agent is sent along with every call: to find in its conversations it has to be installed there";
        return Err(Error::new(Code::AgentMissing, m).at(format!("hosts.{}", host.name)));
    }
    let nonce = daneel_proto::nonce();
    let count = words.len().to_string();
    let mut c = if host.local {
        here(&nonce, &count)
    } else {
        let call = daneel_core::quote::join([host.agent.as_str(), "find", &nonce, &count]);
        crate::ssh::own_login(config, host, &call)
    };
    let program = if host.local {
        "/bin/sh"
    } else {
        &config.ssh_program
    };
    answer(&mut c, program, host.local, &nonce, words)
}

/// This machine's built-in agent.
fn here(nonce: &str, count: &str) -> Command {
    let mut c = Command::new("/bin/sh");
    c.args(["-c", crate::agent(), "daneel-agent", "find", nonce, count])
        .env_remove("TMUX");
    c
}

/// The words as a pipe to read. They fit in it whole before anybody reads (at most 8 times 65 bytes; the least a pipe holds is 512, POSIX's
/// PIPE_BUF, and Linux and macOS give 16 KiB or more), so this process never waits on it (run_with's condition).
fn on_stdin(words: &[String]) -> std::io::Result<Stdio> {
    let mut text = String::with_capacity(words.iter().map(|w| w.len() + 1).sum());
    for w in words {
        text.push_str(w);
        text.push('\n');
    }
    let (r, mut w) = std::io::pipe()?;
    w.write_all(text.as_bytes())?;
    Ok(Stdio::from(r))
}

fn answer(
    c: &mut Command,
    program: &str,
    local: bool,
    nonce: &str,
    words: &[String],
) -> Result<Finds, Error> {
    let cannot =
        |e: std::io::Error| crate::cannot_run(program, (!local).then_some("ssh.program"), &e);
    let input = on_stdin(words).map_err(cannot)?;
    let f = match run_with(c, input, DEADLINE, MAX) {
        Ok(f) => f,
        Err(RunError::Timeout) => {
            return Err(Error::new(
                Code::HostTimeout,
                "the host did not answer in time",
            ));
        }
        Err(RunError::TooLarge) => {
            return Err(Error::new(Code::AgentProtocol, "the answer is too large"));
        }
        Err(RunError::Spawn(e) | RunError::Io(e)) => return Err(cannot(e)),
    };
    match f.status.code() {
        Some(0) => {}
        Some(2) => {
            return Err(Error::new(
                Code::AgentMissing,
                "its daneel-agent cannot find (too old), or this login is the restricted key of the service",
            ));
        }
        Some(126 | 127) => {
            return Err(Error::new(
                Code::AgentMissing,
                "daneel-agent is not installed on the host",
            ));
        }
        Some(255) if !local => {
            return Err(crate::ssh::failure(&String::from_utf8_lossy(&f.stderr)));
        }
        s => {
            // `ERR no_awk`: what the host lacks
            let why = daneel_proto::parse(&f.stdout, nonce)
                .err()
                .map_or_else(|| format!("its agent ended with {s:?}"), |e| e.to_string());
            return Err(Error::new(Code::AgentError, why));
        }
    }
    let r = daneel_proto::parse(&f.stdout, nonce)
        .map_err(|e| Error::new(Code::AgentProtocol, format!("its answer: {e}")))?;
    let mut unread = r.unread;
    if r.rejected > 0 {
        // a line that was not taken may have been a conversation
        unread.get_or_insert_default().more = true;
    }
    Ok(Finds {
        found: r.found.into_iter().map(shown).collect(),
        unread,
    })
}

fn shown(f: daneel_proto::Found) -> Found {
    let w = f.window;
    let at = w.before.len();
    let cuts = Cuts {
        start: w.cut_start,
        end: w.cut_end,
        in_key: w.in_key,
    };
    Found {
        session: f.session,
        time: f.time,
        folder: f.folder,
        context: around(&(w.before + &w.rest), at, cuts, SHOWN),
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn words(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn words_are_bounded() {
        assert!(words_ok(&words(&[])) && words_ok(&words(&["parked", "test"])));
        assert!(
            !words_ok(&words(&[""]))
                && !words_ok(&words(&["a\u{7}b"]))
                && !words_ok(&words(&[&"x".repeat(65)]))
        );
        assert!(!words_ok(&words(&["a"; 9])));
    }

    fn json(s: &str) -> String {
        let s = s
            .replace('\\', r"\\")
            .replace('"', r#"\""#)
            .replace('\n', r"\n");
        format!("\"{s}\"")
    }

    /// A Claude folder whose conversations are these messages, the first the newest.
    fn claude(name: &str, messages: &[String]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dt-find-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("projects/-w");
        std::fs::create_dir_all(&p).expect("mkdir");
        for (i, m) in messages.iter().enumerate() {
            let line = format!(
                "{{\"type\":\"user\",\"cwd\":\"/w\",\"timestamp\":\"2026-12-26T10:00:00.000Z\",\"message\":{{\"role\":\"user\",\"content\":{}}}}}\n",
                json(m)
            );
            std::fs::write(
                p.join(format!("{i:08x}-9b3d-4e5f-a6b7-c8d9e0f1a2b3.jsonl")),
                line,
            )
            .expect("write");
        }
        dir
    }

    fn ask(dir: &Path, w: &[&str]) -> Finds {
        let w = words(w);
        let mut c = here("abc", &w.len().to_string());
        c.env("CLAUDE_CONFIG_DIR", dir);
        answer(&mut c, "sh", true, "abc", &w).expect("an answer")
    }

    /// Through the agent itself, its cuts and its flags: a token or a key's body whose start is far from the word, or past the window's edge,
    /// shows no 8 characters in a row; the word's own place in one neither. Red on the first version (the audit's three cases).
    #[test]
    fn no_piece_of_a_secret_comes_through_the_agent() {
        let ghp = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
        let key = "MIIEpAIBAAKCAQEA3VSmrw1cQ7hZl0n9\n".repeat(200);
        let fill = "and here are some more plain words ".repeat(300);
        let rsa = ["RSA", "PRIVATE KEY"].join(" ");
        let mut texts = vec![
            format!("token {ghp} and then look at the zebra file"),
            format!("the API_TOKEN={ghp} for the zebra"),
            format!("x\n-----BEGIN {rsa}-----\n{key}zebra\n{key}-----END RSA PRIVATE KEY-----\n"),
            format!("x\n-----BEGIN {rsa}-----\n{key}zebra"),
            format!("x\n-----BEGIN {rsa}-----\n{key}-----END RSA PRIVATE KEY-----\nzebra"),
            // the word in the token
            "ghp_abcdefghijklzebraqrstuvwxyz0123456789 is it".to_owned(),
            // no blank from the token to the word: an edge cuts through it
            format!("{ghp}{} zebra", "0123456789abcdef".repeat(300)),
            format!("zebra {}{ghp}", "0123456789abcdef".repeat(300)),
        ];
        // round both edges of the agent's window, 4096 to each side
        for d in (4030..4140).step_by(9) {
            texts.push(format!("{ghp} {}zebra", &fill[..d - 1]));
            texts.push(format!("zebra {}{ghp}", &fill[..d - 6]));
        }
        let secrets = [
            ghp,
            "abcdefghijklzebraqrstuvwxyz0123456789",
            "MIIEpAIBAAKCAQEA3VSmrw1cQ7hZl0n9",
            "0123456789abcdef0123",
        ];
        for (n, some) in texts.chunks(20).enumerate() {
            let dir = claude(&format!("secret{n}"), some);
            let got = ask(&dir, &["zebra"]);
            assert_eq!(got.found.len(), some.len());
            for f in &got.found {
                for s in secrets {
                    for i in 0..=s.len() - 8 {
                        assert!(!f.context.contains(&s[i..i + 8]), "{f:?}");
                    }
                }
            }
            if n == 0 {
                let of = |i: usize| {
                    let id = format!("{i:08x}");
                    let f = got.found.iter().find(|f| f.session.starts_with(&id));
                    f.expect("found").context.as_str()
                };
                assert_eq!(
                    of(0),
                    "token «redacted:github» and then look at the zebra file"
                );
                assert_eq!(of(2), "", "inside a key block");
                assert_eq!(of(4), "zebra", "after a key block");
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The agent without its comment lines (crate::agent) finds what the file finds, byte for byte.
    #[test]
    fn without_its_comments_the_agent_finds_the_same() {
        let texts = [
            "the zebra file".to_owned(),
            "say \"Zebra\"\n# zebra is no comment here\n".to_owned(),
            "nothing of it".to_owned(),
        ];
        let dir = claude("whole", &texts);
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../agent/daneel-agent");
        let mut whole = Command::new("/bin/sh");
        whole.args([file, "find", "abc", "1"]).env_remove("TMUX");
        let mut said = Vec::new();
        for mut c in [here("abc", "1"), whole] {
            c.env("CLAUDE_CONFIG_DIR", &dir);
            let input = on_stdin(&words(&["zebra"])).expect("pipe");
            let o = run_with(&mut c, input, DEADLINE, MAX).expect("sh");
            assert!(o.status.success() && o.stderr.is_empty());
            said.push(String::from_utf8(o.stdout).expect("utf-8"));
        }
        assert_eq!(said[0], said[1]);
        assert_eq!(said[0].matches("9b3d-4e5f-a6b7").count(), 2, "{}", said[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Words go as they are: quotes, backslashes, what a shell or awk would take for its own; a line that is not taken counts as not read.
    #[test]
    fn odd_words_are_found_as_they_are() {
        let said = r#"say "quoted" and C:\new\\share $(id) 'x' %s & \n é"#;
        let dir = claude("odd", &[said.to_owned()]);
        for w in [
            r#""QUOTED""#,
            r"C:\new\\share",
            "$(id)",
            "'x'",
            "%s",
            "&",
            r"\n",
            "é",
            "-e",
            " and ",
        ] {
            let got = ask(&dir, &[w]);
            assert_eq!(got.found.len(), usize::from(w != "-e"), "{w}");
            assert_eq!(got.unread, None, "{w}");
            if let Some(f) = got.found.first() {
                assert_eq!(f.context, said);
            }
        }
        // `\n` in the file is not a newline there, and a newline no `n`
        assert_eq!(ask(&dir, &["\\new\\\\s", "zebra"]).found.len(), 0);
        let mut c = Command::new("/bin/sh");
        c.args([
            "-c",
            "printf 'DANEEL 1 0.0.0 find DOWN\\nF-other\\nEND abc\\n'",
        ]);
        let got = answer(&mut c, "sh", true, "abc", &[]).expect("an answer");
        assert_eq!(got.unread.map(|u| u.more), Some(true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The words are in no argv: not of the built-in agent, not of ssh.
    #[test]
    fn the_words_are_in_no_argv() {
        let c = here("abc", "1");
        let args: Vec<_> = c.get_args().skip(2).collect();
        assert_eq!(args, ["daneel-agent", "find", "abc", "1"]);
    }
}
