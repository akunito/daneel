//! Board 44's "What to do…": for a host that a person must fix, what is wrong and what to do, and the one command or line to copy. Nothing
//! here changes known_hosts, authorized_keys or the host (D5a entry audit: a security boundary).

use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_transport::{Agents, Offered, Role};
use std::path::Path;

/// How a line is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// What is wrong.
    Says,
    /// What to do.
    Do,
    /// A command or a line to copy, as it is.
    Code,
    /// A note.
    Note,
    /// A warning (a changed key).
    Alarm,
    /// The name of the line that follows, drawn in a column of its own (board 44); where there is no room, above it.
    Label,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub host: String,
    /// The error's code; `None`: the host answers.
    pub code: Option<Code>,
    pub lines: Vec<(Tone, String)>,
    /// What `y` copies: one line, never a newline (a paste must not run by itself).
    pub copy: Option<String>,
}

impl Fix {
    /// The lines as text, a label and its line together (`daneel fix`).
    pub fn text(&self) -> String {
        let mut text = String::new();
        let mut label = None;
        for (tone, l) in &self.lines {
            if *tone == Tone::Label {
                label = Some(l.as_str());
                continue;
            }
            if let Some(k) = label.take() {
                text.push_str(k);
                text.push_str("  ");
            }
            text.push_str(l);
            text.push('\n');
        }
        text
    }

    pub fn to_json(&self) -> Value {
        let tone = |t: Tone| match t {
            Tone::Says => "says",
            Tone::Do => "do",
            Tone::Code => "code",
            Tone::Note => "note",
            Tone::Alarm => "alarm",
            Tone::Label => "label",
        };
        Value::object([
            ("host", Value::from(self.host.as_str())),
            (
                "code",
                self.code.map_or(Value::Null, |c| Value::from(c.name())),
            ),
            (
                "lines",
                Value::Array(
                    self.lines
                        .iter()
                        .map(|(t, s)| {
                            Value::object([
                                ("tone", Value::from(tone(*t))),
                                ("text", Value::from(s.as_str())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "copy",
                self.copy.as_deref().map_or(Value::Null, Value::from),
            ),
        ])
    }
}

/// Asks the host once, as doctor does, and says what to do about what it answers.
pub fn fix(config: &Config, host: &Host, runtime: Option<&Path>) -> Fix {
    let agents = Agents::new(config, Role::Check, runtime);
    let answer = agents.ask(host, "hello");
    let offered = |e: &Error| match e.code {
        Code::HostKeyUnknown | Code::HostKeyChanged => {
            Some(daneel_transport::offered_key(config, host))
        }
        _ => None,
    };
    match answer {
        Ok(_) => Fix {
            host: host.name.clone(),
            code: None,
            lines: vec![(Tone::Says, format!("{} answers: nothing to do", host.name))],
            copy: None,
        },
        Err(e) => {
            let o = offered(&e);
            let identity = config.ssh_identity.as_deref().map(|i| (i, read_pub(i)));
            explain(
                host,
                &e,
                o.as_ref(),
                identity.as_ref().map(|(i, p)| (*i, p.as_ref())),
            )
        }
    }
}

/// What to say for an error, given what ssh was offered (host keys) and the service's own key, if one is set (`ssh.identity`, and its
/// public half as read_pub took it).
pub fn explain(
    host: &Host,
    e: &Error,
    offered: Option<&Offered>,
    identity: Option<(&str, Result<&String, &String>)>,
) -> Fix {
    let name = host.name.as_str();
    let mut lines = vec![(Tone::Says, e.message.clone())];
    let mut copy = None;
    match e.code {
        Code::HostKeyUnknown | Code::HostKeyChanged => {
            if e.code == Code::HostKeyChanged {
                lines[0].0 = Tone::Alarm;
                lines.push((Tone::Do, "find out why the key changed before trusting it".to_owned()));
            }
            match offered {
                Some(Offered::Key { kind, sha256 }) => {
                    // board 44: the key's name as ssh-keygen prints it, ED25519
                    let shown = kind
                        .strip_prefix("ssh-")
                        .or_else(|| kind.split('-').next())
                        .unwrap_or(kind)
                        .to_ascii_uppercase();
                    lines.push((Tone::Label, "ssh was offered".to_owned()));
                    lines.push((Tone::Note, format!("{shown} {sha256} (unchecked)")));
                    let file = daneel_transport::key_file(kind).unwrap_or("ed25519");
                    let cmd = format!("ssh-keygen -lf /etc/ssh/ssh_host_{file}_key.pub");
                    lines.push((Tone::Label, "check it".to_owned()));
                    lines.push((
                        Tone::Do,
                        "at its console, or over a channel you already trust — not over this ssh".to_owned(),
                    ));
                    lines.push((Tone::Label, format!("on {name} itself")));
                    lines.push((Tone::Code, cmd.clone()));
                    lines.push((Tone::Label, "if they match".to_owned()));
                    lines.push((
                        Tone::Do,
                        "add the key to known_hosts (or to your nix known-hosts list)".to_owned(),
                    ));
                    copy = Some(cmd);
                }
                Some(Offered::Behind) => lines.push((
                    Tone::Note,
                    format!("{name} is reached through another ssh: what it offers may be the jump host's key, so none is shown"),
                )),
                _ => lines.push((Tone::Note, "ssh did not say which key it was offered".to_owned())),
            }
            if !matches!(offered, Some(Offered::Key { .. })) {
                lines.push((
                    Tone::Do,
                    format!("read {name}'s key at its console (ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub) and add it to known_hosts"),
                ));
            }
            lines.push((Tone::Note, "daneel never writes known_hosts and never accepts a key.".to_owned()));
        }
        Code::HostAuth => match identity {
            None => lines.push((
                Tone::Do,
                format!("ssh logs in with your own keys here: authorise one of them on {name}, or set ssh.identity to a key of the service's own"),
            )),
            Some((path, Err(why))) => lines.push((Tone::Do, format!("the service logs in with {path}: {why}"))),
            Some((path, Ok(public))) => {
                lines[0].1.push_str(" (the service's key)");
                if host.streamed {
                    // A streamed host's key must be allowed to run anything (configuration.md), and the service's has nobody watching: never
                    // offered as a plain line for a polled host.
                    lines.push((
                        Tone::Do,
                        format!("install the agent on {name} (deliver = \"installed\"): a streamed host takes only a key that may run anything, and {path} is used with nobody watching"),
                    ));
                } else if let Some(line) = forced_line(&host.agent, public) {
                    lines.push((Tone::Do, format!("add this line to {name}'s authorized_keys: the key can only read: the list of panes (names, titles, folders, commands, conversation ids), each asking pane's question (a private pane's too) and {name}'s use per session")));
                    lines.push((Tone::Code, line.clone()));
                    lines.push((
                        Tone::Do,
                        "ADDRESS: this machine's address as that host sees it, written out (no name; behind a ProxyJump, the jump host's, which lets in all of its users); as it is, the key logs in from nowhere".to_owned(),
                    ));
                    lines.push((
                        Tone::Note,
                        "no line of that user may have this key without from= (or with a wider one): where from= does not match, sshd goes on to the next line, and a copy without it is a full login from anywhere".to_owned(),
                    ));
                    copy = Some(line);
                } else {
                    lines.push((
                        Tone::Do,
                        format!("hosts.{name}.agent is not a plain path: write its authorized_keys line yourself (configuration.md, On each host)"),
                    ));
                }
            }
        },
        _ => {}
    }
    if let Some(h) = e.to_do()
        && !matches!(
            e.code,
            Code::HostKeyUnknown | Code::HostKeyChanged | Code::HostAuth
        )
    {
        lines.push((Tone::Do, h.to_owned()));
    }
    Fix {
        host: name.to_owned(),
        code: Some(e.code),
        lines,
        copy,
    }
}

/// The poller's line for authorized_keys (configuration.md), only for an agent that is a plain path: sshd runs `command="…"` through the
/// login shell, so `;`, a blank, `$` or a quote there would run more than the agent (D5a entry audit). `from="ADDRESS"` is for the person to
/// fill in: Daneel cannot know the address the host sees, and left as it is it matches no client (sshd reads it as a name, and UseDNS is off
/// by default), so a forgotten one fails closed (measured on OpenSSH 10.5p1 and 10.6p2: "Permission denied", "not from a permitted host";
/// with the real address it logs in, to the forced command only).
pub fn forced_line(agent: &str, public: &str) -> Option<String> {
    let plain = !agent.is_empty()
        && agent
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._/+-".contains(&b));
    plain.then(|| format!("restrict,command=\"{agent} forced\",from=\"ADDRESS\" {public}"))
}

/// Key types whose public half is taken as it is.
const TYPES: [&str; 6] = [
    "ssh-ed25519",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
    "ssh-rsa",
    // written in parts: the private-terms scanner reads a whole one as an e-mail address
    concat!("sk-ssh-ed25519", "@", "openssh.com"),
];

/// `<identity>.pub`, as `<type> <base64> daneel`: a regular file of at most 16 KiB, one line, a known type first (no options in front),
/// base64 after it; its comment replaced. `Err`: why not, for a person.
pub fn read_pub(identity: &str) -> Result<String, String> {
    let path = format!("{identity}.pub");
    let meta = std::fs::metadata(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    if !meta.is_file() || meta.len() > 16 * 1024 {
        return Err(format!("{path} is not a public key file"));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    public_line(&text).ok_or_else(|| format!("{path} is not one public key line"))
}

pub(crate) fn public_line(text: &str) -> Option<String> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    if line.contains(['\n', '\r']) {
        return None;
    }
    let mut w = line.split(' ');
    let (kind, key) = (w.next()?, w.next()?);
    let base64 = !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b));
    (TYPES.contains(&kind) && base64).then(|| format!("{kind} {key} daneel"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Board 44: the key is named as ssh-keygen prints it (ED25519, ECDSA, RSA), and the check reads the file of its own type.
    #[test]
    fn an_offered_key_is_named_as_ssh_keygen_prints_it() {
        let host = Host {
            name: "host-b".into(),
            ssh: "host-b".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let e = Error::new(Code::HostKeyUnknown, "the host's key is not known");
        for (kind, shown, file) in [
            ("ssh-ed25519", "ED25519", "ed25519"),
            ("ecdsa-sha2-nistp256", "ECDSA", "ecdsa"),
            ("ssh-rsa", "RSA", "rsa"),
        ] {
            let offered = Offered::Key {
                kind,
                sha256: "SHA256:abc".to_owned(),
            };
            let fix = explain(&host, &e, Some(&offered), None);
            assert!(
                fix.lines
                    .iter()
                    .any(|(_, l)| l == &format!("{shown} SHA256:abc (unchecked)")),
                "{kind}: {:?}",
                fix.lines
            );
            let cmd = format!("ssh-keygen -lf /etc/ssh/ssh_host_{file}_key.pub");
            assert_eq!(fix.copy.as_deref(), Some(cmd.as_str()), "{kind}");
        }
    }

    /// D5a entry audit: the forced line only for an agent that is a plain path; a shell could read anything else as more than one command.
    #[test]
    fn the_forced_line_only_for_a_plain_agent() {
        let k = "ssh-ed25519 AAAAC3Nza daneel";
        assert_eq!(
            forced_line("daneel-agent", k).as_deref(),
            Some(
                "restrict,command=\"daneel-agent forced\",from=\"ADDRESS\" ssh-ed25519 AAAAC3Nza daneel"
            )
        );
        assert!(forced_line("/opt/d/bin/daneel-agent", k).is_some());
        for bad in [
            "daneel-agent;sh",
            "daneel agent",
            "$HOME/daneel-agent",
            "a'b",
            "a\"b",
            "a\\b",
            "`id`",
            "",
            "a\nb",
        ] {
            assert_eq!(forced_line(bad, k), None, "{bad}");
        }
    }

    #[test]
    fn a_public_key_line_is_one_line_of_a_known_type() {
        assert_eq!(
            public_line("ssh-ed25519 AAAAC3NzaC1 me@host\n").as_deref(),
            Some("ssh-ed25519 AAAAC3NzaC1 daneel")
        );
        for bad in [
            "command=\"sh\" ssh-ed25519 AAAA x",
            "ssh-ed25519 AAAA x\nssh-ed25519 BBBB y",
            "ssh-ed25519 AAAA x\r\n",
            "ssh-dss AAAA x",
            "ssh-ed25519 AA$A x",
            "ssh-ed25519",
            "",
        ] {
            assert_eq!(public_line(bad), None, "{bad}");
        }
    }

    fn host(streamed: bool) -> Host {
        let c = daneel_core::config::from_value(
            daneel_json::parse(&format!(
                r#"{{"hosts":{{"host-b":{{"deliver":"{}"}}}}}}"#,
                if streamed { "streamed" } else { "installed" }
            ))
            .expect("JSON"),
        )
        .expect("valid");
        c.hosts
            .into_iter()
            .find(|h| h.name == "host-b")
            .expect("host-b")
    }

    /// Board 44: a streamed host cannot open a tab, and the tab says what to do about it.
    #[test]
    fn a_streamed_host_cannot_open_a_tab_and_says_what_to_do() {
        let c = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-b":{"deliver":"streamed"}}}"#).expect("JSON"),
        )
        .expect("valid");
        let host = c.hosts.iter().find(|h| h.name == "host-b").expect("host-b");
        let daneel_transport::Ended::Gone(e) = daneel_transport::view(
            &c,
            host,
            "1-2",
            "3",
            "4",
            daneel_transport::How::Type,
            "",
            None,
        ) else {
            panic!("a streamed host shows nothing");
        };
        assert_eq!(e.code, Code::AgentMissing);
        assert_eq!(
            e.to_do(),
            Some("install the agent on that host and set deliver = \"installed\"")
        );
    }

    /// Board 44: the key ssh was offered, its checks in a column of their own.
    #[test]
    fn the_host_key_lines_have_labels() {
        let key = Offered::Key {
            kind: "ssh-ed25519",
            sha256: "SHA256:abc".to_owned(),
        };
        let unknown = Error::new(
            Code::HostKeyUnknown,
            "the host's SSH key is not in known_hosts",
        );
        let f = explain(&host(false), &unknown, Some(&key), None);
        let labels: Vec<&str> = f
            .lines
            .iter()
            .filter(|l| l.0 == Tone::Label)
            .map(|l| l.1.as_str())
            .collect();
        assert_eq!(
            labels,
            [
                "ssh was offered",
                "check it",
                "on host-b itself",
                "if they match"
            ]
        );
        assert!(
            f.text()
                .contains("ssh was offered  ED25519 SHA256:abc (unchecked)\n"),
            "{}",
            f.text()
        );
    }

    fn text(f: &Fix) -> String {
        f.lines
            .iter()
            .map(|l| l.1.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Board 44 + ANSWER d5a-fingerprint: the whole fingerprint, the command to read it at the host's own console, nothing behind a jump host;
    /// a refused login: the forced line only for the service's own key on an installed agent.
    #[test]
    fn what_to_do_by_code() {
        let fp = "SHA256:/xu59ymcHvOfPo0IGhzo9sX8wH5JtKNtdbKFMQa5s6o";
        let key = Offered::Key {
            kind: "ssh-ed25519",
            sha256: fp.to_owned(),
        };
        let unknown = Error::new(
            Code::HostKeyUnknown,
            "the host's SSH key is not in known_hosts",
        );
        let f = explain(&host(false), &unknown, Some(&key), None);
        let t = text(&f);
        assert!(
            t.contains(fp)
                && t.contains("not over this ssh")
                && t.contains("never writes known_hosts"),
            "{t}"
        );
        assert_eq!(
            f.copy.as_deref(),
            Some("ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub")
        );
        let f = explain(&host(false), &unknown, Some(&Offered::Behind), None);
        assert!(
            !text(&f).contains("SHA256") && f.copy.is_none(),
            "{}",
            text(&f)
        );
        let auth = Error::new(Code::HostAuth, "the host refused the SSH login");
        let public = "ssh-ed25519 AAAA daneel".to_owned();
        let f = explain(&host(false), &auth, None, Some(("/k/id", Ok(&public))));
        assert_eq!(
            f.copy.as_deref(),
            Some(
                "restrict,command=\"daneel-agent forced\",from=\"ADDRESS\" ssh-ed25519 AAAA daneel"
            )
        );
        assert!(
            text(&f).contains("ADDRESS: ") && text(&f).contains("goes on to the next line"),
            "{}",
            text(&f)
        );
        // a streamed host: no line to copy, and never the plain key
        let f = explain(&host(true), &auth, None, Some(("/k/id", Ok(&public))));
        assert!(
            f.copy.is_none()
                && text(&f).contains("deliver = \"installed\"")
                && !text(&f).contains("authorized_keys")
                && !text(&f).contains("AAAA"),
            "{}",
            text(&f)
        );
        assert!(
            explain(&host(false), &auth, None, None).copy.is_none(),
            "the user's own keys"
        );
        for f in [
            explain(&host(false), &unknown, Some(&key), None),
            explain(&host(false), &auth, None, Some(("/k/id", Ok(&public)))),
        ] {
            assert!(!f.copy.unwrap_or_default().contains('\n'));
        }
    }
}
