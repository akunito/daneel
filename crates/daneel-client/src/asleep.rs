//! `tailscale.program`: after an ssh poll of a host fails, whether that host's machine is off the network. Every doubt is "no hint": the
//! program's words are never shown.

use daneel_core::config::Config;
use daneel_json::{Value, parse_bytes};
use daneel_transport::{RunError, run};
use std::process::Command;
use std::time::Duration;

/// Each of the two calls, `status --json` and `ssh -G`.
const DEADLINE: Duration = Duration::from_secs(2);
const MAX_OUT: usize = 1 << 20;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Hint {
    /// The peer that is this host says it is not online.
    Offline,
    No,
    /// The program could not be started: as if the setting were unset.
    Missing,
}

pub(crate) fn ask(program: &str, config: &Config, ssh: &str) -> Hint {
    let said = match run(
        Command::new(program).args(["status", "--json"]),
        DEADLINE,
        MAX_OUT,
    ) {
        Ok(f) if f.status.success() => f.stdout,
        Err(RunError::Spawn(_)) => return Hint::Missing,
        _ => return Hint::No,
    };
    let Ok(status) = parse_bytes(&said) else {
        return Hint::No;
    };
    if !here_online(&status) {
        return Hint::No;
    }
    let mut c = Command::new(&config.ssh_program);
    if let Some(f) = &config.ssh_config {
        c.arg("-F").arg(f);
    }
    c.args(["-G", "--", ssh]);
    let Ok(f) = run(&mut c, DEADLINE, MAX_OUT) else {
        return Hint::No;
    };
    let g = String::from_utf8_lossy(&f.stdout);
    match target(&g) {
        Some(name) if f.status.success() && offline(&status, name) => Hint::Offline,
        _ => Hint::No,
    }
}

/// The name ssh would connect to, from `ssh -G`; none through a ProxyJump, whose far end this machine's peers do not tell of.
/// Measured (OpenSSH 10.6p2): `proxyjump` is printed only when a jump is set, not for `-J none`.
fn target(ssh_g: &str) -> Option<&str> {
    let mut name = None;
    for line in ssh_g.lines() {
        match line.split_once(' ') {
            Some(("proxyjump", jump)) if jump != "none" => return None,
            Some(("hostname", n)) => name = Some(n),
            _ => {}
        }
    }
    name
}

/// This machine's own tailscale runs and is on the network. Off it (asleep a moment ago, its own link down, logged out), every peer reads
/// `Online: false`, and every host that fails would be said asleep: no hint then. Keys measured on 1.106.3: `BackendState` "Running",
/// `Self.Online` true.
fn here_online(status: &Value) -> bool {
    status.get("BackendState").and_then(Value::as_str) == Some("Running")
        && status
            .get("Self")
            .and_then(|s| s.get("Online"))
            .and_then(Value::as_bool)
            == Some(true)
}

/// Whether the peers that are `hostname` are all offline (`Online: false`), and there is one.
fn offline(status: &Value, hostname: &str) -> bool {
    if hostname.is_empty() {
        return false;
    }
    let is = |v: &str| v.eq_ignore_ascii_case(hostname);
    let mut found = false;
    let peers = status.get("Peer").and_then(Value::as_object);
    for (_, p) in peers.unwrap_or_default() {
        let text = |k| p.get(k).and_then(Value::as_str);
        let dns = text("DNSName").map(|d| d.strip_suffix('.').unwrap_or(d));
        let matches = dns.is_some_and(|d| is(d) || d.split('.').next().is_some_and(is))
            || text("HostName").is_some_and(is)
            || p.get("TailscaleIPs")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|ip| ip.as_str().is_some_and(is)));
        if matches {
            if p.get("Online").and_then(Value::as_bool) != Some(false) {
                return false;
            }
            found = true;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(json: &str) -> Value {
        parse_bytes(json.as_bytes()).expect("JSON")
    }

    /// The shape of `tailscale status --json` (keys and types measured on 1.106.3).
    fn peers(online: bool) -> Value {
        status(&format!(
            r#"{{"Version":"x","BackendState":"Running","Self":{{"Online":true}},"Peer":{{"k1":{{"HostName":"Host-A","DNSName":"alpha.tail.example.org.","TailscaleIPs":["addr-7","addr-six"],"Online":{online},"RxBytes":1.5}},"k2":{{"HostName":"host-b","DNSName":"beta.tail.example.org.","TailscaleIPs":["addr-8"],"Online":true}}}}}}"#
        ))
    }

    #[test]
    fn a_peer_matches_by_name_first_label_host_name_or_address() {
        for name in [
            "alpha.tail.example.org",
            "alpha",
            "host-a",
            "addr-7",
            "addr-six",
        ] {
            assert!(offline(&peers(false), name), "{name}");
            assert!(!offline(&peers(true), name), "online: {name}");
        }
    }

    #[test]
    fn no_match_is_no_hint() {
        for name in [
            "",
            "gamma",
            "alpha.tail",
            "tail.example.org",
            "alpha.tail.example.org.x",
            "addr-77",
            // an online peer's
            "beta",
        ] {
            assert!(!offline(&peers(false), name), "{name:?}");
        }
        for odd in [
            "{}",
            r#"{"Peer":null}"#,
            r#"{"Peer":[]}"#,
            r#"{"Peer":{"k":{"HostName":"host-a"}}}"#,
            r#"{"Peer":{"k":{"HostName":"host-a","Online":"false"}}}"#,
            // two machines of one name, one of them on
            r#"{"Peer":{"k":{"HostName":"host-a","Online":false},"l":{"HostName":"host-a","Online":true}}}"#,
        ] {
            assert!(!offline(&status(odd), "host-a"), "{odd}");
        }
    }

    #[test]
    fn only_while_this_machine_is_on_the_network() {
        assert!(here_online(&peers(false)));
        for here in [
            r#"{"Peer":{}}"#,
            r#"{"BackendState":"Running","Peer":{}}"#,
            r#"{"BackendState":"Running","Self":{"Online":false}}"#,
            r#"{"BackendState":"Running","Self":{"Online":"true"}}"#,
            r#"{"BackendState":"Stopped","Self":{"Online":true}}"#,
            r#"{"BackendState":"NeedsLogin","Self":{"Online":true}}"#,
            r#"{"Self":{"Online":true}}"#,
        ] {
            assert!(!here_online(&status(here)), "{here}");
        }
    }

    #[test]
    fn the_target_is_ssh_gs_hostname_and_none_through_a_jump() {
        let plain = "user u\nhostname alpha.tail.example.org\nport 22\n";
        assert_eq!(target(plain), Some("alpha.tail.example.org"));
        assert_eq!(target(&format!("{plain}proxyjump bastion\n")), None);
        assert_eq!(target(&format!("proxyjump bastion\n{plain}")), None);
        assert_eq!(target("user u\n"), None);
    }

    /// Through `run`, as the service asks: the stub's arguments, bad JSON, the size cap, a failure and no program at all.
    #[test]
    fn asking_the_program() {
        let dir = daneel_lab::LabRoot::new("asleep");
        std::fs::create_dir_all(dir.path()).expect("mkdir");
        let at = |name: &str| dir.path().join(name);
        let ssh = at("ssh");
        daneel_lab::write_program(&ssh, "#!/bin/sh\necho \"hostname host-a\"\n");
        let config = daneel_core::config::from_value(status(&format!(
            r#"{{"hosts":{{"host-a":{{}}}},"ssh":{{"program":"{}"}}}}"#,
            ssh.display()
        )))
        .expect("config");
        let program = at("tailscale");
        let p = program.to_str().expect("UTF-8");
        let asks = |body: &str| {
            daneel_lab::write_program(&program, &format!("#!/bin/sh\n{body}\n"));
            ask(p, &config, "host-a")
        };
        let off = r#"{"BackendState":"Running","Self":{"Online":true},"Peer":{"k":{"HostName":"host-a","Online":false}}}"#;
        assert_eq!(
            asks(&format!("[ \"$*\" = 'status --json' ] && echo '{off}'")),
            Hint::Offline
        );
        assert_eq!(asks("echo 'not json'"), Hint::No);
        // this machine off the network: every peer reads offline
        let alone = r#"{"BackendState":"Running","Self":{"Online":false},"Peer":{"k":{"HostName":"host-a","Online":false}}}"#;
        assert_eq!(asks(&format!("echo '{alone}'")), Hint::No);
        assert_eq!(asks(&format!("echo '{off}'; exit 1")), Hint::No);
        // valid JSON and the peer offline, but over the cap
        assert_eq!(
            asks(&format!(
                "echo '{off}'; head -c 1100000 /dev/zero | tr '\\0' ' '"
            )),
            Hint::No
        );
        // past the 2 s it has
        assert_eq!(asks(&format!("echo '{off}'; exec sleep 5")), Hint::No);
        assert_eq!(
            ask(&at("none").display().to_string(), &config, "host-a"),
            Hint::Missing
        );
    }
}
