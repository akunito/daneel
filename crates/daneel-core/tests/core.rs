#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
use daneel_core::action::{ACTIONS, find};
use daneel_core::config::{Config, from_value, load_dir, load_file};
use daneel_core::error::{Code, Exit, envelope_err, envelope_ok};
use daneel_core::log::{Level, Logger, Secret};
use daneel_core::state::{AgentState, Block, Counts, Degree, WIRE, Why, believe, wire_word};
use daneel_core::{Error, quote};
use daneel_json::{Value, parse};
use daneel_proto::Pane;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

fn cfg(s: &str) -> Result<Config, Error> {
    from_value(parse(s).expect("test JSON"))
}

#[test]
fn config_defaults_and_values() {
    let c = cfg(r#"{"hosts":{"host-b":{},"host-a":{"ssh":"me@example","agent":"/opt/a b/agent","enabled":false}}}"#).expect("valid");
    assert_eq!(
        (c.poll_interval, c.poll_timeout),
        (Duration::from_secs(2), Duration::from_secs(5))
    );
    assert_eq!(
        (c.ssh_program.as_str(), c.ssh_config.as_deref(), c.log_level),
        ("ssh", None, Level::Info)
    );
    // continuing a session of another machine is off until a sync program is named
    assert_eq!(c.sync_command, None);
    let y = cfg(r#"{"hosts":{"host-a":{}},"sync":{"command":"/opt/sync-tool"}}"#).expect("valid");
    assert_eq!(y.sync_command.as_deref(), Some("/opt/sync-tool"));
    let n = cfg(r#"{"hosts":{"host-a":{}},"sync":{"command":"none"}}"#).expect("valid");
    assert_eq!(n.sync_command, None);
    // no hint of a sleeping machine until a program that knows is named
    assert_eq!(c.tailscale_program, None);
    let t = cfg(r#"{"hosts":{"host-a":{}},"tailscale":{"program":"tailscale"}}"#).expect("valid");
    assert_eq!(t.tailscale_program.as_deref(), Some("tailscale"));
    let o = cfg(r#"{"hosts":{"host-a":{}},"tailscale":{"program":"none"}}"#).expect("valid");
    assert_eq!(o.tailscale_program, None);
    // the inbox: off until a URL is set, which needs a token file and this machine's name; https only, no pattern curl would expand
    assert_eq!(c.inbox, None);
    let inbox = |url: &str, more: &str| {
        cfg(&format!(
            r#"{{"hosts":{{"host-a":{{}}}},"self":{{"name":"host-a"}},"inbox":{{"url":"{url}","token_file":"/run/t"{more}}}}}"#
        ))
    };
    let i = inbox("https://inbox.example.org/", "").expect("valid");
    let i = i.inbox.expect("on");
    assert_eq!(
        (i.url.as_str(), i.token_file.to_str(), i.report_window),
        ("https://inbox.example.org", Some("/run/t"), false)
    );
    assert!(
        inbox("https://inbox.example.org", r#","report_window":true"#)
            .expect("valid")
            .inbox
            .expect("on")
            .report_window
    );
    assert_eq!(inbox("none", "").expect("valid").inbox, None);
    for bad in [
        "http://inbox.example.org",
        "https://",
        "https:///x",
        "https://{inbox.example.org,other.example}",
        "https://inbox.example.org/[1-2]",
        "https://inbox.example.org/a b",
        "https://inbox.example.org/'x",
        "ftp://inbox.example.org",
    ] {
        assert!(inbox(bad, "").is_err(), "{bad}");
    }
    assert!(cfg(r#"{"hosts":{"host-a":{}},"self":{"name":"host-a"},"inbox":{"url":"https://inbox.example.org"}}"#).is_err(), "no token file");
    assert!(cfg(r#"{"hosts":{"host-a":{}},"inbox":{"url":"https://inbox.example.org","token_file":"/run/t"}}"#).is_err(), "no self.name");
    let h: Vec<_> = c
        .hosts
        .iter()
        .map(|h| (h.name.as_str(), h.ssh.as_str(), h.agent.as_str(), h.enabled))
        .collect();
    assert_eq!(
        h,
        [
            ("host-a", "me@example", "/opt/a b/agent", false),
            ("host-b", "host-b", "daneel-agent", true)
        ]
    );
    assert_eq!(c.enabled_hosts().count(), 1);
}

/// bar.remote: all by default, the chosen machines kept in their order.
#[test]
fn remote_pills_are_settings() {
    let c = cfg("{}").expect("valid");
    assert_eq!((c.bar_remote.show, c.bar_remote.hosts.len()), ("all", 0));
    let c = cfg(r#"{"hosts":{"host-a":{},"host-b":{}},"bar":{"remote":{"show":"chosen","hosts":["host-b","host-a"]}}}"#)
        .expect("valid");
    assert_eq!(c.bar_remote.show, "chosen");
    assert_eq!(c.bar_remote.hosts, ["host-b", "host-a"]);
    // out of the hash, as an alias: `daneel bar remote` gives them to the running service, whose requests must still be taken after it
    let hash = |c: &daneel_core::config::Config| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        c.hash(&mut h);
        h.finish()
    };
    let plain = cfg(r#"{"hosts":{"host-a":{},"host-b":{}}}"#).expect("valid");
    assert_eq!(hash(&c), hash(&plain));
}

/// asks.private_groups: none by default; group names by the groups' own rule (a space inside is fine), each once, kept in their order.
#[test]
fn private_groups_are_a_setting() {
    assert!(cfg("{}").expect("valid").asks_private_groups.is_empty());
    let c = cfg(r#"{"asks":{"private_groups":["secret work","api"]}}"#).expect("valid");
    assert_eq!(c.asks_private_groups, ["secret work", "api"]);
    for bad in [
        r#"{"asks":{"private_groups":["api","api"]}}"#,
        r#"{"asks":{"private_groups":[""]}}"#,
        r#"{"asks":{"private_groups":[" api"]}}"#,
        r#"{"asks":{"private_groups":["a#b"]}}"#,
        r#"{"asks":{"private_groups":["a\u200bb"]}}"#,
        r#"{"asks":{"private_groups":["aaaaaaaaaaaaaaaaaaaaaaaaa"]}}"#,
        r#"{"asks":{"private_groups":[3]}}"#,
        r#"{"asks":{"private_groups":"api"}}"#,
    ] {
        let e = cfg(bad).expect_err(bad);
        assert_eq!(
            e.path.as_deref(),
            Some("asks.private_groups"),
            "{bad}: {e:?}"
        );
    }
    // the groups' rule is daneel-core's one: 24 characters pass, as `daneel group set` takes them
    assert!(daneel_core::config::valid_group(&"a".repeat(24)));
    assert!(!daneel_core::config::valid_group(&"a".repeat(25)));
}

/// restart.by = "role:NAME": a role of one holder of the configuration only; not a conversation id, not a role of many, not one that is not
/// there; none and unset are no one.
#[test]
fn restart_by_is_a_role_of_one_holder_or_a_conversation() {
    let roles = r#""roles":{"lead":{"holders":"one"},"crowd":{"holders":"many"}}"#;
    let load = |by: &str| {
        daneel_core::config::from_value(
            daneel_json::parse(&format!(
                r#"{{"self":{{"name":"host-a"}},{roles},"restart":{{"by":{by}}}}}"#
            ))
            .expect("json"),
        )
    };
    assert_eq!(
        load(r#""role:lead""#)
            .expect("one holder")
            .restart_by
            .as_deref(),
        Some("role:lead")
    );
    assert_eq!(load(r#""none""#).expect("none").restart_by, None);
    // a conversation id, as asks.reviewer takes one
    assert_eq!(
        load(r#""0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3""#)
            .expect("an id")
            .restart_by
            .as_deref(),
        Some("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3")
    );
    for bad in [
        r#""role:crowd""#,
        r#""role:nobody""#,
        r#""role:""#,
        r#""a b""#,
        r#""x/y""#,
        "true",
    ] {
        let e = load(bad).expect_err(bad);
        assert!(format!("{e:?}").contains("restart.by"), "{bad}: {e:?}");
    }
}

/// asks.reviewer = "role:NAME": a role of one holder of the configuration, and nothing else of that form.
#[test]
fn the_reviewer_may_be_a_role_of_one_holder() {
    let with = |reviewer: &str| {
        cfg(&format!(
            r#"{{"asks":{{"reviewer":"{reviewer}"}},"roles":{{"lead":{{"holders":"one"}},"many":{{}}}}}}"#
        ))
    };
    assert_eq!(
        with("role:lead").expect("valid").asks_reviewer.as_deref(),
        Some("role:lead")
    );
    for bad in ["role:many", "role:nope", "role:", "role:lead "] {
        let e = with(bad).expect_err(bad);
        assert_eq!(e.path.as_deref(), Some("asks.reviewer"), "{bad}");
    }
    // without the roles table it names nothing
    assert!(cfg(r#"{"asks":{"reviewer":"role:lead"}}"#).is_err());
    assert!(with("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").is_ok());
}

/// roles.<name>: a table a role, its name a group name, sorted by name; mark, holders, texts and hold checked, refused never cleaned.
#[test]
fn roles_are_a_setting() {
    use daneel_core::config::{RoleDef, valid_mark, valid_role_text};
    assert!(cfg("{}").expect("valid").roles.is_empty());
    let c = cfg(r#"{"roles":{"held":{"mark":"P","hold":true},"lead":{"holders":"one","gained":"You lead now."},"my role":{"mark":"仕"}}}"#)
        .expect("valid");
    assert_eq!(
        c.roles,
        [
            RoleDef {
                name: "held".into(),
                mark: "P".into(),
                one: false,
                gained: None,
                lost: None,
                hold: true,
            },
            RoleDef {
                name: "lead".into(),
                mark: "l".into(),
                one: true,
                gained: Some("You lead now.".into()),
                lost: None,
                hold: false,
            },
            RoleDef {
                name: "my role".into(),
                mark: "仕".into(),
                one: false,
                gained: None,
                lost: None,
                hold: false,
            },
        ]
    );
    // no text: the fixed sentence, the name in it and nothing else
    assert_eq!(
        c.roles[1].lost_text(),
        "The person took the role lead from this session in Daneel."
    );
    assert_eq!(
        c.roles[0].gained_text(),
        "The person gave this session the role held in Daneel."
    );
    for (bad, path) in [
        (r##"{"roles":{"a#b":{}}}"##, "roles.\"a#b\""),
        (r#"{"roles":{" lead":{}}}"#, "roles.\" lead\""),
        (r#"{"roles":{"lead;":{}}}"#, "roles.\"lead;\""),
        (
            r#"{"roles":{"aaaaaaaaaaaaaaaaaaaaaaaaa":{}}}"#,
            "roles.aaaaaaaaaaaaaaaaaaaaaaaaa",
        ),
        (r#"{"roles":{"a":{"mark":"abc"}}}"#, "roles.a.mark"),
        (r#"{"roles":{"a":{"mark":"仕仕"}}}"#, "roles.a.mark"),
        (r##"{"roles":{"a":{"mark":"#"}}}"##, "roles.a.mark"),
        (r#"{"roles":{"a":{"mark":" "}}}"#, "roles.a.mark"),
        (r#"{"roles":{"a":{"mark":""}}}"#, "roles.a.mark"),
        (r#"{"roles":{"a":{},"b":{"mark":"a"}}}"#, "roles.b.mark"),
        (r#"{"roles":{"a":{"holders":"two"}}}"#, "roles.a.holders"),
        (r#"{"roles":{"a":{"gained":""}}}"#, "roles.a.gained"),
        (
            r#"{"roles":{"a":{"gained":"two\nlines"}}}"#,
            "roles.a.gained",
        ),
        (r#"{"roles":{"a":{"lost":" lead"}}}"#, "roles.a.lost"),
        (r#"{"roles":{"a":{"lost":"a  b"}}}"#, "roles.a.lost"),
        (
            r#"{"roles":{"a":{"lost":"zero\u200bwidth"}}}"#,
            "roles.a.lost",
        ),
        (r#"{"roles":{"a":{"hold":"yes"}}}"#, "roles.a.hold"),
        (r#"{"roles":{"a":{"colour":"red"}}}"#, "roles.a.colour"),
    ] {
        let e = cfg(bad).expect_err(bad);
        assert_eq!(e.path.as_deref(), Some(path), "{bad}: {e:?}");
    }
    let many: String = (0..17)
        .map(|i| format!(r#""r{i:02}":{{"mark":"{}"}}"#, char::from(b'A' + i)))
        .collect::<Vec<_>>()
        .join(",");
    assert!(
        cfg(&format!(r#"{{"roles":{{{many}}}}}"#)).is_err(),
        "17 roles"
    );
    assert!(valid_mark("C") && valid_mark("C1") && valid_mark("★") && !valid_mark("C12"));
    assert!(valid_role_text(&"a".repeat(1000)) && !valid_role_text(&"a".repeat(1001)));
}

/// notify.toast.*_s (board 23): board 23's times by default, seconds that need not be whole, 0.5 to 10.
#[test]
fn toast_times_are_settings() {
    assert_eq!(
        cfg("{}").expect("valid").bar.toast_ms,
        [4000, 1500, 1500, 3000]
    );
    let c = cfg(r#"{"notify":{"toast":{"result_s":0.7,"failure_s":10}}}"#).expect("valid");
    assert_eq!(c.bar.toast_ms, [10_000, 1500, 700, 3000]);
    for bad in [
        r#"{"notify":{"toast":{"hint_s":0.2}}}"#,
        r#"{"notify":{"toast":{"host_s":11}}}"#,
        r#"{"notify":{"toast":{"other_s":1}}}"#,
    ] {
        assert!(cfg(bad).is_err(), "{bad}");
    }
}

/// Each mistake is reported at its own place.
#[test]
fn config_errors_name_the_key() {
    for (text, path) in [
        (r#"{"hots":{}}"#, "hots"),
        (r#"{"hosts":{"host-a":{"shh":"x"}}}"#, "hosts.host-a.shh"),
        (r#"{"hosts":[]}"#, "hosts"),
        (r#"{"hosts":{"host-a":"x"}}"#, "hosts.host-a"),
        (r#"{"hosts":{"Host":{}}}"#, "hosts.Host"),
        (r#"{"hosts":{"-a":{}}}"#, "hosts.-a"),
        (r#"{"hosts":{"":{}}}"#, "hosts.\"\""),
        (r#"{"hosts.a":{}}"#, "\"hosts.a\""),
        (
            r#"{"hosts":{"a23456789012345678901234567890123":{}}}"#,
            "hosts.a23456789012345678901234567890123",
        ),
        (
            r#"{"hosts":{"host-a":{"ssh":"-oProxyCommand=x"}}}"#,
            "hosts.host-a.ssh",
        ),
        (r#"{"hosts":{"host-a":{"ssh":"a b"}}}"#, "hosts.host-a.ssh"),
        (r#"{"hosts":{"host-a":{"ssh":""}}}"#, "hosts.host-a.ssh"),
        (
            r#"{"hosts":{"host-a":{"deliver":"x"}}}"#,
            "hosts.host-a.deliver",
        ),
        (
            r#"{"hosts":{"host-a":{"agent":"a\nb"}}}"#,
            "hosts.host-a.agent",
        ),
        (
            r#"{"hosts":{"host-a":{"enabled":"yes"}}}"#,
            "hosts.host-a.enabled",
        ),
        // under 18 a view tab's host chip does not fit its cell
        (r#"{"bar":{"cell_min":17}}"#, "bar.cell_min"),
        // bar.remote.hosts: machines of hosts.<name>, each once
        (r#"{"bar":{"remote":{"show":"some"}}}"#, "bar.remote.show"),
        (
            r#"{"hosts":{"host-a":{}},"bar":{"remote":{"hosts":["host-b"]}}}"#,
            "bar.remote.hosts",
        ),
        (
            r#"{"hosts":{"host-a":{}},"bar":{"remote":{"hosts":["host-a","host-a"]}}}"#,
            "bar.remote.hosts",
        ),
        (
            r#"{"bar":{"remote":{"hosts":"host-a"}}}"#,
            "bar.remote.hosts",
        ),
        (r#"{"poll":{"interval_ms":499}}"#, "poll.interval_ms"),
        (r#"{"poll":{"interval_ms":-1}}"#, "poll.interval_ms"),
        (r#"{"poll":{"interval_ms":2000.0}}"#, "poll.interval_ms"),
        (r#"{"poll":{"interval_ms":"2s"}}"#, "poll.interval_ms"),
        (r#"{"poll":{"timeout_ms":60001}}"#, "poll.timeout_ms"),
        (r#"{"ssh":{"config":"rel"}}"#, "ssh.config"),
        (r#"{"ssh":{"program":""}}"#, "ssh.program"),
        (r#"{"ssh":{"identity":"key"}}"#, "ssh.identity"),
        (r#"{"ssh":{"identity":"/a%h"}}"#, "ssh.identity"),
        (r#"{"ssh":{"program":"-x"}}"#, "ssh.program"),
        (r#"{"tailscale":{"program":""}}"#, "tailscale.program"),
        (r#"{"tailscale":{"program":"-x"}}"#, "tailscale.program"),
        (
            r#"{"tailscale":{"program":"bin/tailscale"}}"#,
            "tailscale.program",
        ),
        (
            r#"{"tailscale":{"program":"/opt/tailscale;"}}"#,
            "tailscale.program",
        ),
        (r#"{"sync":{"command":""}}"#, "sync.command"),
        (r#"{"sync":{"command":"-x"}}"#, "sync.command"),
        (r#"{"sync":{"command":"bin/sync"}}"#, "sync.command"),
        (r#"{"sync":{"command":"/opt/sync;"}}"#, "sync.command"),
        (r#"{"sync":{"command":"sync-tool","x":1}}"#, "sync.x"),
        ("{\"ssh\":{\"config\":\"/a\\u0000\"}}", "ssh.config"),
        (
            r#"{"hosts":{"host-a":{"ssh":"me@-oProxyCommand=x"}}}"#,
            "hosts.host-a.ssh",
        ),
        (r#"{"hots":{},"machine":{"host-b":{}}}"#, "hots"),
        (r#"{"log":{"level":"trace"}}"#, "log.level"),
        (r#"{"self":{"name":"A"}}"#, "self.name"),
        (r#"{"tmux":{"socket":"t"}}"#, "tmux.socket"),
        (r#"{"tmux":{"push":true}}"#, "tmux.push"),
        (r#"{"machine":[]}"#, "machine"),
        (
            r#"{"machine":{"host-b":{"poll":{"x":1}}}}"#,
            "machine.host-b.poll.x",
        ),
        (
            r#"{"machine":{"host-b":{"self":{"name":"x"}}}}"#,
            "machine.host-b.self",
        ),
    ] {
        let e = cfg(text).expect_err(text);
        assert_eq!(
            (e.code, e.path.as_deref()),
            (Code::ConfigInvalid, Some(path)),
            "{text}"
        );
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("dt-core-{name}-{}", std::process::id()));
        std::fs::create_dir_all(d.join("config.d")).expect("mkdir");
        Dir(d)
    }

    fn put(&self, name: &str, text: &str) -> &Self {
        std::fs::write(self.0.join(name), text).expect("write");
        self
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn config_layers_merge_in_order() {
    let d = Dir::new("layers");
    d.put("config.json", r#"{"self":{"name":"host-a"},"poll":{"interval_ms":1000,"timeout_ms":1000},"hosts":{"host-b":{"ssh":"one"}},"machine":{"host-a":{"log":{"level":"debug"}},"host-z":{"log":{"level":"error"}}}}"#)
        .put("config.d/20.json", r#"{"poll":{"interval_ms":3000}}"#)
        .put("config.d/10.json", r#"{"poll":{"interval_ms":2500},"hosts":{"host-b":{"agent":"x"}}}"#)
        .put("config.d/ignored.txt", "not json")
        .put("local.json", r#"{"poll":{"timeout_ms":1500}}"#);
    let c = load_dir(&d.0).expect("valid");
    assert_eq!(
        (c.poll_interval, c.poll_timeout),
        (Duration::from_secs(3), Duration::from_millis(1500))
    );
    assert_eq!(
        (c.hosts[1].ssh.as_str(), c.hosts[1].agent.as_str()),
        ("one", "x")
    );
    assert_eq!(
        c.log_level,
        Level::Debug,
        "the machine table of self.name applies, and only that one"
    );
}

#[test]
fn config_files_that_cannot_be_used_are_errors() {
    let d = Dir::new("bad");
    assert_eq!(load_dir(&d.0).expect_err("empty").code, Code::ConfigMissing);
    d.put("config.json", "{\n \"hosts\": ?}");
    let e = load_dir(&d.0).expect_err("syntax");
    assert_eq!(e.code, Code::ConfigSyntax);
    assert_eq!(e.message, "unexpected character at line 2, column 11");
    let file = e.file.expect("a file");
    assert!(file.ends_with("config.json:2"), "{file}");
    d.put("config.json", "[]");
    assert_eq!(load_dir(&d.0).expect_err("array").code, Code::ConfigInvalid);
    std::fs::remove_file(d.0.join("config.json")).expect("rm");
    std::os::unix::fs::symlink("/nonexistent/x", d.0.join("config.json")).expect("symlink");
    assert_eq!(load_dir(&d.0).expect_err("dangling").code, Code::ConfigRead);
    assert_eq!(
        load_file(&d.0.join("none")).expect_err("missing").code,
        Code::ConfigRead
    );
}

/// Setting a key to what it is by default changes nothing.
#[test]
fn the_defaults_are_these() {
    let base = cfg(r#"{"hosts":{"host-a":{}}}"#).expect("valid");
    let mut n = 0;
    for k in daneel_core::config::keys::ALL {
        // As written in a file; a key without one has no value that changes nothing.
        let Some(value) = k.default else {
            continue;
        };
        let key = k.name.replace("<name>", "host-a");
        // a key of roles.<name> makes the role: the base then has it, with nothing set
        let (start, base) = if key.starts_with("roles.") {
            (
                "[hosts.host-a]\n[roles.host-a]\n",
                cfg(r#"{"hosts":{"host-a":{}},"roles":{"host-a":{}}}"#).expect("valid"),
            )
        } else {
            ("[hosts.host-a]\n", base.clone())
        };
        let text = daneel_toml::set(
            start,
            &key.split('.').collect::<Vec<_>>(),
            &daneel_toml::parse_value(value).expect("a value"),
        )
        .expect("set");
        let d = Dir::new(&format!("default-{n}"));
        d.put("config.toml", &text);
        assert_eq!(load_dir(&d.0).expect("valid"), base, "{key} = {value}");
        n += 1;
    }
    assert!(n >= 8, "{n}");
}

/// A change that was checked against a file that is no longer there is not made.
#[test]
fn a_change_does_not_undo_another() {
    let d = Dir::new("race");
    let change = daneel_core::config::edit::set(&d.0, "log.level", "debug", false).expect("valid");
    d.put("local.toml", "[log]\nlevel = \"warn\"\n");
    assert_eq!(change.write().expect_err("late").code, Code::ConfigWrite);
    // It keeps others from changing anything for as long as it is there.
    drop(change);
    let c = load_dir(&d.0).expect("valid");
    assert_eq!(c.log_level, Level::Warn);
    let mut files: Vec<_> = std::fs::read_dir(&d.0)
        .expect("dir")
        .map(|e| e.expect("entry").file_name())
        .collect();
    files.sort();
    assert_eq!(files, ["config.d", "local.toml"], "nothing left behind");
    let change = daneel_core::config::edit::set(&d.0, "log.level", "debug", false).expect("valid");
    change.write().expect("in time");
    assert_eq!(load_dir(&d.0).expect("valid").log_level, Level::Debug);
}

#[test]
fn codes_are_unique() {
    let mut names: Vec<_> = Code::ALL.iter().map(|c| c.name()).collect();
    let n = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), n);
    assert_eq!(
        [
            Exit::Ok,
            Exit::Error,
            Exit::Usage,
            Exit::Human,
            Exit::Partial,
            Exit::NotReviewer,
            Exit::NoAsk,
            Exit::Refused,
            Exit::NotKnown,
            Exit::Timeout
        ]
        .map(|e| e as u8),
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 124]
    );
    assert_eq!(Code::NotKnown.exit(), Exit::NotKnown);
    assert_eq!(Code::NotKnown.name(), "not_known");
    // what a wait cannot know any more is never its timeout, nor a usage
    assert_ne!(Exit::NotKnown, Code::Timeout.exit());
    assert_ne!(Exit::NotKnown, Code::Usage.exit());
}

#[test]
fn a_machine_is_a_local_host_to_itself() {
    let hosts = |text| {
        let c = cfg(text).expect("valid");
        c.enabled_hosts()
            .map(|h| format!("{} {}", h.name, h.local))
            .collect::<Vec<_>>()
    };
    let both = ["host-a true", "host-b false"];
    assert_eq!(
        hosts(r#"{"self":{"name":"host-a"},"hosts":{"host-a":{"ssh":"x"},"host-b":{}}}"#),
        both
    );
    assert_eq!(
        hosts(r#"{"self":{"name":"host-a"},"hosts":{"host-b":{}}}"#),
        both,
        "also when it is not listed"
    );
    // One file for all: only to itself it is not a host.
    assert_eq!(
        hosts(
            r#"{"self":{"name":"host-a"},"hosts":{"host-a":{},"host-b":{}},"machine":{"host-a":{"hosts":{"host-a":{"enabled":false}}}}}"#
        ),
        ["host-b false"]
    );
    // What a machine table says is judged as that machine will read it.
    let shared = r#"{"hosts":{"host-a":{}},"machine":{"host-a":{"tmux":{"push":true}}}}"#;
    assert!(!cfg(shared).expect("valid").tmux_push);
    assert_eq!(hosts(r#"{"hosts":{"host-a":{}}}"#), ["host-a false"]);
}

#[test]
fn envelopes() {
    assert_eq!(
        envelope_ok(Value::Int(7)).to_string(),
        r#"{"v":1,"ok":true,"data":7}"#
    );
    let e = Error::new(Code::TmuxDown, "down")
        .at("a.b")
        .human("start it");
    assert_eq!(
        envelope_err(&e).to_string(),
        r#"{"v":1,"ok":false,"error":{"code":"tmux_down","message":"down","path":"a.b","human":"start it"}}"#
    );
}

#[test]
fn actions_are_sorted_for_the_search() {
    assert!(ACTIONS.windows(2).all(|w| w[0].id < w[1].id));
    assert!(
        ACTIONS
            .iter()
            .all(|a| find(a.id).is_some_and(|f| f.id == a.id))
    );
    assert!(find("no.such").is_none());
}

fn pane(id: u32, state: &str) -> Pane {
    Pane {
        session: "s".into(),
        window_index: 0,
        window_id: 0,
        pane_id: id,
        window_name: String::new(),
        command: String::new(),
        state: state.into(),
        claude_session: String::new(),
        opencode_session: String::new(),
        window_active: true,
        pane_active: true,
        attached: 0,
        activity: 0,
        path: String::new(),
        title: String::new(),
        dead: false,
        agent_start: None,
        front_alone: None,
        question: None,
        roles: None,
        group: None,
    }
}

/// A pane as `snapshot2` tells it: what is in front, the hook's word, whether it is dead, whether its start command names an agent.
fn seen(command: &str, state: &str, dead: bool, start: bool) -> Pane {
    Pane {
        command: command.into(),
        dead,
        agent_start: Some(start),
        ..pane(1, state)
    }
}

/// (state counted, degree, why) of one pane, and whether `Counts::of` counts it.
fn shown(p: &Pane) -> (Option<&'static str>, &'static str, &'static str, usize) {
    let b = believe(p);
    let c = Counts::of(std::slice::from_ref(p));
    (
        b.state.map(AgentState::name),
        b.degree.word(),
        b.why.word(),
        c.idle + c.working + c.done + c.error + c.blocked,
    )
}

/// (a) The agent crashed or was killed and the shell it was typed into is in front again, its `@claude` as it last was: ended, not counted.
#[test]
fn a_shell_in_front_after_the_agent_is_ended() {
    let crashed = seen("zsh", "busy", false, false);
    assert_eq!(shown(&crashed), (None, "ended", "ended", 0));
    assert_eq!(believe(&crashed).last, Some(AgentState::Working));
    // a login shell's name too
    assert_eq!(shown(&seen("-bash", "ask", false, false)).2, "ended");
    // negative: the agent alive in front, counted
    let alive = seen("claude", "busy", false, false);
    assert_eq!(shown(&alive), (Some("working"), "confirmed", "in_front", 1));
}

/// (b) Another program than a shell in front, no agent in the start command (`vi` after the agent quit without its hook, or an agent whose
/// name macOS shows otherwise): kept and counted, unconfirmed, "not in front"; the name alone never ends a pane. Negative: a shell in front
/// with the same flag is ended; and the agent in front again is confirmed.
#[test]
fn another_program_in_front_is_not_in_front() {
    for other in ["vi", "node", ".claude-wrapped"] {
        assert_eq!(
            shown(&seen(other, "ask", false, false)),
            (Some("blocked"), "unconfirmed", "not_in_front", 1),
            "{other}"
        );
    }
    for shell in ["sh", "busybox", "-zsh", "fish"] {
        assert_eq!(
            shown(&seen(shell, "ask", false, false)),
            (None, "ended", "ended", 0),
            "{shell}"
        );
    }
    assert_eq!(
        shown(&seen("claude", "ask", false, false)),
        (Some("blocked"), "confirmed", "in_front", 1)
    );
    // bwrap is a sandbox an agent runs in, and shows in front of it
    assert_eq!(shown(&seen("bwrap", "ask", false, false)).1, "confirmed");
    // dead wins over any name
    assert_eq!(shown(&seen("vi", "ask", true, false)).2, "dead");
}

/// (c) remain-on-exit keeps a dead pane and its name, claude: ended. Negative: the same pane alive, its done counted.
#[test]
fn a_dead_pane_is_ended_whatever_its_name() {
    assert_eq!(
        shown(&seen("claude", "done", true, true)),
        (None, "ended", "dead", 0)
    );
    assert_eq!(
        shown(&seen("claude", "done", false, true)),
        (Some("done"), "confirmed", "in_front", 1)
    );
    // dead with no state, named claude: still an ended row
    assert_eq!(shown(&seen("claude", "", true, true)).1, "ended");
}

/// (d) A wrapper (`sh -c 'claude; exec sh'`) shows sh while its agent runs: counted, unconfirmed, never ended. Negative: a plain shell start
/// with the same sh in front is ended.
#[test]
fn a_wrapper_keeps_its_state_unconfirmed() {
    assert_eq!(
        shown(&seen("sh", "ask", false, true)),
        (Some("blocked"), "unconfirmed", "wrapper", 1)
    );
    assert_eq!(
        shown(&seen("sh", "ask", false, false)),
        (None, "ended", "ended", 0)
    );
}

/// (d2) A wrapper SCRIPT (`myclaude`, no `exec`) shows its own shell in front while its agent runs, and the start command names no agent:
/// `snapshot3` says that shell's group holds more than it, so the state is counted, unconfirmed. Negatives: a shell alone in front (Ctrl-Z,
/// a quit agent, a nested shell) is ended; not said (snapshot2, `-`) ends it as before; an agent's program in front is confirmed either way.
#[test]
fn a_wrapper_scripts_shell_is_not_an_ended_agent() {
    let with = |command: &str, own: Option<bool>| Pane {
        front_alone: own,
        question: None,
        group: None,
        ..seen(command, "ask", false, false)
    };
    for sh in ["bash", "sh", "-zsh"] {
        assert_eq!(
            shown(&with(sh, Some(false))),
            (Some("blocked"), "unconfirmed", "wrapper", 1),
            "{sh}"
        );
        assert_eq!(
            shown(&with(sh, Some(true))),
            (None, "ended", "ended", 0),
            "{sh}"
        );
        assert_eq!(shown(&with(sh, None)), (None, "ended", "ended", 0), "{sh}");
    }
    assert_eq!(shown(&with("claude", Some(false))).1, "confirmed");
    assert_eq!(shown(&with("claude", Some(true))).1, "confirmed");
    // a dead pane is ended whatever is said of its front
    let dead = Pane {
        dead: true,
        ..with("bash", Some(false))
    };
    assert_eq!(shown(&dead).1, "ended");
}

/// (e) claude in front with no state: a listed row, not counted. Negative: zsh with no state is no row (only panel.show_shells lists it).
#[test]
fn an_agent_with_no_state_is_listed() {
    let b = believe(&seen("claude", "", false, false));
    assert_eq!(
        (b.degree.word(), b.listed(), b.state),
        ("no_state", true, None)
    );
    assert_eq!(shown(&seen("claude", "", false, false)).3, 0);
    let b = believe(&seen("zsh", "", false, false));
    assert_eq!((b.degree.word(), b.listed()), ("none", false));
}

/// (f) An agent of before answers `snapshot` only: no death, no start flag. Nothing ends from what is not said, whatever is in front.
#[test]
fn an_agent_of_before_ends_nothing() {
    for command in ["sh", "zsh", "vi", "claude", ""] {
        let old = Pane {
            command: command.into(),
            ..pane(1, "ask")
        };
        let b = believe(&old);
        assert_ne!(b.degree.word(), "ended", "{command}");
        assert_eq!(
            b.state,
            Some(AgentState::Blocked(Block::Unspecified)),
            "{command}"
        );
        assert_eq!(Counts::of(&[old]).blocked, 1, "{command}");
    }
    // negative: the same shell, said by snapshot2 to be no agent's start, is ended
    assert_eq!(shown(&seen("sh", "ask", false, false)).1, "ended");
    // the words round trip, for the panel's wire
    for w in ["confirmed", "unconfirmed", "ended", "no_state", "none"] {
        assert_eq!(Degree::from_word(w).map(Degree::word), Some(w));
    }
    for w in [
        "in_front",
        "wrapper",
        "not_said",
        "dead",
        "ended",
        "not_in_front",
        "no_state",
        "no_agent",
    ] {
        assert_eq!(Why::from_word(w).map(Why::word), Some(w));
    }
}

#[test]
fn states_count_each_pane_once() {
    let panes = [
        pane(1, "ask"),
        pane(2, "busy"),
        pane(1, "ask"),
        pane(3, ""),
        pane(4, "blocked:auth"),
        pane(5, "nonsense"),
        pane(6, "done"),
        pane(7, "wait"),
        pane(8, "error"),
    ];
    let want = Counts {
        idle: 1,
        working: 1,
        done: 1,
        error: 1,
        blocked: 2,
    };
    assert_eq!(Counts::of(&panes), want);
    let worst = panes
        .iter()
        .filter_map(|p| AgentState::from_wire(&p.state))
        .max()
        .expect("some");
    assert_eq!((worst.name(), worst.block()), ("blocked", Some("auth")));
}

#[test]
fn secrets_never_reach_the_log() {
    let secret = Secret::new("hunter2".to_owned());
    let mut out = Vec::new();
    let mut l = Logger::new(&mut out, Level::Info, "test");
    l.event(Level::Debug, "below.level", &[]);
    l.event(
        Level::Info,
        "tmux.exec",
        &[
            ("text", (&secret).into()),
            ("shown", Value::from(format!("{secret} {secret:?}"))),
            ("n", Value::Int(3)),
        ],
    );
    let text = String::from_utf8(out).expect("utf-8");
    assert!(
        !text.contains("hunter2") && text.contains("«redacted»"),
        "{text}"
    );
    assert_eq!(
        text.lines().count(),
        1,
        "one line per event, none below the level: {text}"
    );
    let v = parse(text.trim_end()).expect("a log line is JSON");
    assert_eq!(v.get("ev").and_then(Value::as_str), Some("tmux.exec"));
    assert_eq!(
        v.get("k").and_then(|k| k.get("n")).and_then(Value::as_i64),
        Some(3)
    );
    assert_eq!(secret.expose(), "hunter2");
}

/// Every shell that may be a remote login shell reads a quoted word back unchanged.
#[test]
fn quoting_survives_every_shell() {
    let mut words: Vec<String> = [
        "",
        "a",
        "a b",
        "'",
        "''",
        "\\",
        "\\'",
        "a\\",
        "'\\''",
        "$HOME",
        "`id`",
        "$(id)",
        "~",
        "~root",
        "=ls",
        "!!",
        "#x",
        "*",
        "{a,b}",
        "-n",
        "%1",
        "^a",
        "é😀",
        "a\nb",
        "\n",
        "\t",
        "\u{1b}",
        "\u{1f}",
        "a;b&c|d<e>f",
        "\"",
        "[a]",
        "(x)",
        "%self",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut x = 0x9E37_79B9_7F4A_7C15_u64;
    let alphabet: Vec<char> = "'\\\"$`!~=#*?{}[]()<>|&;%^ \n\tab0é-".chars().collect();
    for _ in 0..200 {
        let mut w = String::new();
        for _ in 0..(x >> 60) {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            w.push(
                alphabet[(x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % alphabet.len()],
            );
        }
        x = x.rotate_left(5).wrapping_add(0x1234_5678_9ABC_DEF1);
        words.push(w);
    }
    let want: String = words.iter().map(|w| format!("<{w}>")).collect();
    let script = quote::join(
        ["printf", "<%s>"]
            .into_iter()
            .chain(words.iter().map(String::as_str)),
    );
    in_each_shell(&script, &want);
}

/// Audit of 2026-12-21 (R3): a command that is shown to be pasted is one word a value in fish too, where \' inside quotes is an escape and
/// `x\';echo RAN;#` ran the echo.
#[test]
fn a_command_to_paste_runs_nothing_of_its_value() {
    for v in [
        r"x\';echo RAN;#",
        "it's",
        r"\",
        r"a\",
        "$HOME `id` $(id)",
        "a;b|c&d",
        "#{pane_id} #[bold]",
        "one\ntwo",
        "",
        "~/x",
        "plain",
        "-dev",
        "--json",
    ] {
        let line = daneel_core::config::edit::set_command("bar.key", v);
        // one that begins with - is no option of daneel's (audit of R3)
        let want: &[&str] = if v.starts_with('-') {
            &[
                "daneel", "config", "set", "--scope", "local", "--", "bar.key", v,
            ]
        } else {
            &["daneel", "config", "set", "bar.key", v, "--scope", "local"]
        };
        let want: String = want.iter().map(|w| format!("<{w}>")).collect();
        in_each_shell(&format!("printf '<%s>' {line}"), &want);
    }
}

/// `script` says `want` in every shell there is.
fn in_each_shell(script: &str, want: &str) {
    let mut tested = 0;
    // A home of their own: fish makes its directories under XDG_* even with --no-config (scripts/check-lab-hermetic).
    let home = std::env::temp_dir().join(format!(
        "dt-shells-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&home).expect("mkdir");
    for shell in ["sh", "dash", "bash", "zsh", "fish"] {
        let mut c = Command::new(shell);
        c.env("HOME", &home);
        for (k, d) in [
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_STATE_HOME", "state"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_CACHE_HOME", "cache"),
        ] {
            c.env(k, home.join(d));
        }
        // No rc files: they are the machine's, not the shell's. The command takes the place ssh gives it.
        match shell {
            "zsh" => c.arg("-f"),
            "fish" => c.arg("--no-config"),
            _ => &mut c,
        };
        let Ok(o) = c.args(["-c", script]).output() else {
            assert!(
                std::env::var_os("DANEEL_REQUIRE_SHELLS").is_none(),
                "{shell} is missing"
            );
            continue;
        };
        assert_eq!(
            String::from_utf8_lossy(&o.stdout),
            want,
            "{shell}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        tested += 1;
    }
    let _ = std::fs::remove_dir_all(&home);
    assert!(tested >= 1);
}

#[test]
fn the_documented_example_is_valid() {
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/configuration.md"
    ))
    .expect("read");
    let example = |lang: &str| {
        doc.split(&format!("```{lang}\n"))
            .nth(1)
            .and_then(|s| s.split("```").next())
            .expect("an example")
            .to_owned()
    };
    let c = cfg(&example("json")).expect("valid");
    let d = Dir::new("example");
    d.put("config.toml", &example("toml"));
    assert_eq!(load_dir(&d.0).expect("valid"), c, "the same in TOML");
    assert_eq!(c.poll_interval, Duration::from_secs(5));
    assert_eq!(
        c.enabled_hosts()
            .map(|h| h.name.as_str())
            .collect::<Vec<_>>(),
        ["host-a", "host-b"]
    );
}

fn with_panel(panel: &str) -> Result<daneel_core::config::Config, daneel_core::Error> {
    let tree = format!(r#"{{"hosts":{{"host-a":{{}}}},"panel":{panel}}}"#);
    daneel_core::config::from_value(daneel_json::parse(&tree).expect("JSON"))
}

#[test]
fn the_keys_of_the_panel() {
    use daneel_core::keymap::{Do, Keymap, PRESETS, names};
    for p in PRESETS {
        let k = Keymap::preset(p).expect("there is one");
        assert!(k.all().all(|(_, keys)| !keys.is_empty()), "{p}");
        for (name, keys) in k.all() {
            let a = find(&format!("panel.{name}")).expect("registered");
            assert!(a.panel);
            assert!(
                keys.iter().all(|key| k.find(key) == k.find(&keys[0])),
                "{p} {name}"
            );
        }
    }
    let registered = ACTIONS.iter().filter(|a| a.panel).count();
    assert_eq!(registered, names().count());
    let c = with_panel("{}").expect("valid").keys;
    assert_eq!((c.find("Down"), c.find("j")), (Some(Do::Down), None));
    // One that is free again is for somebody else to have.
    let c = with_panel(r#"{"preset":"vim","keys":{"down":["n","Down"],"close":"j","help":[]}}"#)
        .expect("valid")
        .keys;
    assert_eq!(
        (c.find("n"), c.find("j"), c.find("?")),
        (Some(Do::Down), Some(Do::Close), None)
    );
    // What the preset has gives way.
    let c = with_panel(r#"{"keys":{"up":"Down"}}"#).expect("valid").keys;
    assert_eq!((c.find("Down"), c.find("Up")), (Some(Do::Up), None));
    for (panel, path, why) in [
        (r#"{"preset":"emacs"}"#, "panel.preset", "default, vim"),
        (
            r#"{"keys":{"nothing":"x"}}"#,
            "panel.keys.nothing",
            "unknown key",
        ),
        (
            r#"{"keys":{"up":"x","down":["y","x"]}}"#,
            "panel.keys.down",
            "also the key of panel.keys.up",
        ),
        (
            r#"{"keys":{"up":["x","x"]}}"#,
            "panel.keys.up",
            "there twice",
        ),
        (r#"{"keys":{"up":1}}"#, "panel.keys.up", "a key or a list"),
        (r#"{"keys":{"up":"C-c"}}"#, "panel.keys.up", "always closes"),
        (r#"{"keys":{"up":"C-i"}}"#, "panel.keys.up", "Tab"),
        (r#"{"keys":{"up":"xy"}}"#, "panel.keys.up", "not a key"),
        (r#"{"keys":{"up":""}}"#, "panel.keys.up", "not a key"),
        (r#"{"keys":{"up":"C-"}}"#, "panel.keys.up", "not a key"),
        (r#"{"keys":{"up":"C-A"}}"#, "panel.keys.up", "not a key"),
        (r#"{"keys":{"up":" "}}"#, "panel.keys.up", "not a key"),
        (r#"{"keys":{"up":"\n"}}"#, "panel.keys.up", "not a key"),
    ] {
        let e = with_panel(panel).expect_err(panel);
        assert_eq!(e.path.as_deref(), Some(path), "{panel}");
        assert!(e.message.contains(why), "{panel}: {e}");
    }
}

fn with_prefix(prefix: &str) -> Result<daneel_core::config::Config, daneel_core::Error> {
    let tree = format!(r#"{{"keys":{{"prefix":{prefix}}}}}"#);
    daneel_core::config::from_value(daneel_json::parse(&tree).expect("JSON"))
}

/// The five prefix keys: each form that is allowed, with the word tmux gets (tests/tmux_facts.rs holds those words against tmux).
#[test]
fn the_prefix_keys() {
    use daneel_core::keymap::tmux_key;
    let of = |c: &daneel_core::config::Config| -> Vec<(&str, Option<String>)> {
        c.prefix_keys
            .all()
            .map(|(n, k)| (n, k.map(str::to_owned)))
            .collect()
    };
    let want = |k: [Option<&str>; 5]| -> Vec<(&str, Option<String>)> {
        ["panel", "next", "back", "tab_menu", "palette"]
            .into_iter()
            .zip(k.map(|k| k.map(str::to_owned)))
            .collect()
    };
    let c = with_prefix("{}").expect("valid");
    assert_eq!(
        of(&c),
        want([Some("g"), Some("a"), Some("b"), Some("u"), Some("v")])
    );
    assert_eq!(c.prefix_keys.keyless().count(), 0);
    let allowed = [
        "a",
        "Z",
        "é",
        "Ω",
        "中",
        "7",
        "Enter",
        "Tab",
        "BackTab",
        "Backspace",
        "Esc",
        "Up",
        "Down",
        "Left",
        "Right",
        "Home",
        "End",
        "PageUp",
        "PageDown",
        "Space",
        "Insert",
        "Delete",
        "F1",
        "F12",
        "C-a",
        "M-a",
        "C-M-a",
        "M-C-a",
        "C-Up",
        "S-Up",
        "C-M-S-F12",
        "S-C-M-Home",
        "C--",
        "M--",
        "C-!",
        "M-[",
        "C-]",
        "C-BackTab",
    ];
    for k in allowed {
        let c =
            with_prefix(&format!(r#"{{"panel":{k:?}}}"#)).unwrap_or_else(|e| panic!("{k}: {e}"));
        assert_eq!(
            of(&c)[0].1.as_deref(),
            Some(tmux_key(k).expect(k).as_str()),
            "{k}"
        );
    }
    for sign in "!&()*+-./:<=>?@[]_|".chars() {
        assert_eq!(tmux_key(&sign.to_string()), Ok(sign.to_string()), "{sign}");
    }
    for (k, word) in [
        ("BackTab", "BTab"),
        ("Esc", "Escape"),
        ("Backspace", "BSpace"),
        ("PageUp", "PPage"),
        ("PageDown", "NPage"),
        ("Insert", "IC"),
        ("Delete", "DC"),
        ("M-C-a", "C-M-a"),
        ("S-M-C-F1", "C-M-S-F1"),
        ("S-C-Up", "C-S-Up"),
    ] {
        assert_eq!(tmux_key(k).as_deref(), Ok(word), "{k}");
    }
    let c = with_prefix(r#"{"panel":"none","next":"none","back":"F5"}"#).expect("valid");
    assert_eq!(of(&c), want([None, None, Some("F5"), Some("u"), Some("v")]));
    assert_eq!(
        c.prefix_keys.keyless().collect::<Vec<_>>(),
        ["panel", "next"]
    );
    // Another action's default is taken from it; one that is set anew frees its default.
    let c = with_prefix(r#"{"panel":"a"}"#).expect("valid");
    assert_eq!(
        of(&c),
        want([Some("a"), None, Some("b"), Some("u"), Some("v")])
    );
    assert_eq!(c.prefix_keys.keyless().collect::<Vec<_>>(), ["next"]);
    let k = daneel_core::keymap::Keymap::preset("default").expect("default");
    assert!(
        k.check("default", &c.prefix_keys)
            .contains(&(false, "no key: next".to_owned()))
    );
    let c = with_prefix(r#"{"panel":"a","next":"g"}"#).expect("a swap");
    assert_eq!(
        of(&c),
        want([Some("a"), Some("g"), Some("b"), Some("u"), Some("v")])
    );
}

#[test]
fn prefix_keys_that_are_refused() {
    const SIGN: &str = "tmux gives this sign a meaning of its own; take another key";
    let mut cases: Vec<(&str, &str)> = [
        "#", "%", "$", ";", ",", "{", "}", "\"", "\\", "~", "^", "'", "`", "C-#", "M-;",
    ]
    .into_iter()
    .map(|k| (k, SIGN))
    .collect();
    for k in [
        "Foo", "xy", "", " ", "\n", "S-g", "S-!", "F13", "F0", "C-", "C-C-a", "C-Foo", "None",
        "User0", "0x41", "BTab", "Escape", "€",
    ] {
        cases.push((k, "not a key"));
    }
    cases.push(("C-i", "Tab"));
    cases.push(("C-h", "Backspace"));
    cases.push(("C-m", "Enter"));
    cases.push(("C-[", "a terminal sends that as Esc"));
    // in either case and with Alt, which a terminal sends as Esc before the same byte
    for k in ["C-H", "C-I", "C-M", "C-M-h", "C-M-H", "M-C-h"] {
        cases.push((k, "a terminal sends that as Backspace, Tab or Enter"));
    }
    for k in ["C-M-i", "C-M-I", "C-M-m", "C-M-M"] {
        cases.push((k, "a terminal sends that as Backspace, Tab or Enter"));
    }
    cases.push(("C-M-[", "a terminal sends that as Esc"));
    for (key, why) in cases {
        let quoted = daneel_json::Value::from(key).to_string();
        let e = with_prefix(&format!(r#"{{"back":{quoted}}}"#)).expect_err(key);
        assert_eq!(e.path.as_deref(), Some("keys.prefix.back"), "{key:?}");
        assert!(e.message.contains(why), "{key:?}: {e}");
        assert!(e.message.starts_with(&format!("{key:?}: ")), "{key:?}: {e}");
    }
    for (prefix, path, why) in [
        (
            r#"{"next":"x","back":"x"}"#,
            "keys.prefix.back",
            "x is also the key of keys.prefix.next",
        ),
        (
            r#"{"next":"a","panel":"a"}"#,
            "keys.prefix.panel",
            "a is also the key of keys.prefix.next",
        ),
        // one key, written two ways
        (
            r#"{"next":"C-M-x","back":"M-C-x"}"#,
            "keys.prefix.back",
            "M-C-x is also the key of keys.prefix.next",
        ),
        (r#"{"next":1}"#, "keys.prefix.next", "a key or none"),
        (r#"{"next":["a"]}"#, "keys.prefix.next", "a key or none"),
        (r#"{"nothing":"x"}"#, "keys.prefix.nothing", "unknown key"),
    ] {
        let e = with_prefix(prefix).expect_err(prefix);
        assert_eq!(e.path.as_deref(), Some(path), "{prefix}");
        assert!(e.message.contains(why), "{prefix}: {e}");
    }
}

/// ANSWER panel-shells (b): the panel lists agents only unless panel.show_shells.
#[test]
fn shells_in_the_panel_are_a_setting() {
    assert!(!cfg("{}").expect("valid").open.show_shells);
    assert!(
        cfg(r#"{"panel":{"show_shells":true}}"#)
            .expect("valid")
            .open
            .show_shells
    );
    assert!(cfg(r#"{"panel":{"show_shells":1}}"#).is_err());
}

/// An asking pane's question is drawn only with panel.ask_text, off by default (conversation text on more screens is the owner's
/// choice); a boolean, as the other panel switches.
#[test]
fn the_question_on_screen_is_a_setting_off_by_default() {
    assert!(!cfg("{}").expect("valid").open.ask_text);
    assert!(
        cfg(r#"{"panel":{"ask_text":true}}"#)
            .expect("valid")
            .open
            .ask_text
    );
    assert!(cfg(r#"{"panel":{"ask_text":"yes"}}"#).is_err());
    assert!(cfg(r#"{"panel":{"ask_text":1}}"#).is_err());
}

/// reconnect.min_s is seconds with a fraction, kept as whole milliseconds; the shortest wait cannot be longer than the longest.
#[test]
fn reconnect_takes_seconds_with_a_fraction() {
    let r = |t: &str| {
        cfg(&format!(r#"{{"hosts":{{"host-a":{{}}}},"reconnect":{t}}}"#)).map(|c| c.reconnect)
    };
    let ms = |t: &str| r(t).expect("valid").min.as_millis();
    assert_eq!(ms(r#"{"min_s":0.1}"#), 100);
    assert_eq!(ms(r#"{"min_s":2}"#), 2000);
    assert_eq!(ms(r#"{}"#), 500);
    for bad in [
        r#"{"min_s":0.05}"#,
        r#"{"min_s":11}"#,
        r#"{"min_s":"1"}"#,
        r#"{"min_s":5,"max_s":10,"x":1}"#,
        r#"{"max_s":5}"#,
    ] {
        assert!(r(bad).is_err(), "{bad}");
    }
    assert!(r(r#"{"min_s":10,"max_s":10}"#).is_ok());
    let e = r(r#"{"min_s":10,"max_s":10,"stable_s":10}"#).map(|r| r.stable.as_secs());
    assert_eq!(e.expect("valid"), 10);
    // board 44 + ANSWER d5a-park (b): a host parked for a person is still tried this often
    let parked = |t: &str| r(t).map(|r| r.parked.as_secs());
    assert_eq!(parked("{}").expect("valid"), 600);
    assert_eq!(parked(r#"{"parked_recheck_s":60}"#).expect("valid"), 60);
    for bad in [
        r#"{"parked_recheck_s":59}"#,
        r#"{"parked_recheck_s":86401}"#,
    ] {
        assert!(r(bad).is_err(), "{bad}");
    }
}

/// What applies when a popup opens is not in the configuration's hash, so the service does not refuse the panel after such a change; whatever
/// the service reads is in it (D2 entry audit). For every key that has a default, another value of its type.
#[test]
fn the_hash_holds_what_the_service_reads_and_nothing_else() {
    use daneel_core::config::keys::{ALL, Apply, Kind};
    use std::hash::{DefaultHasher, Hash, Hasher};
    let hash = |c: &daneel_core::config::Config| {
        let mut h = DefaultHasher::new();
        c.hash(&mut h);
        h.finish()
    };
    // the inbox on, so that its keys count (inbox.report_window does nothing without inbox.url)
    const INBOX: &str = r#""url":"https://inbox.example.org","token_file":"/run/t""#;
    let base = cfg(&format!(
        r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},"inbox":{{{INBOX}}}}}"#
    ))
    .expect("valid");
    let mut n = 0;
    for k in ALL {
        let Some(d) = k.default else { continue };
        let other = match k.kind {
            Kind::Bool => {
                if d == "true" {
                    "false".to_owned()
                } else {
                    "true".to_owned()
                }
            }
            Kind::Int(lo, hi) => {
                if d == lo.to_string() {
                    hi.to_string()
                } else {
                    lo.to_string()
                }
            }
            Kind::Milli(lo, hi) => format!(
                "{}",
                if d == format!("{}", lo as f64 / 1000.0) {
                    hi
                } else {
                    lo
                } as f64
                    / 1000.0
            ),
            Kind::Enum(words) => match words.iter().find(|w| format!("{w:?}") != d) {
                Some(w) => format!("{w:?}"),
                None => continue,
            },
            // ssh.program and hosts.<name>.agent (DeepSeek audit)
            Kind::Program => "\"other-program\"".to_owned(),
            Kind::Size(..) => "\"50%x50%\"".to_owned(),
            Kind::PrefixKey => "\"F5\"".to_owned(),
            _ => continue,
        };
        let (table, leaf) = k.name.rsplit_once('.').expect("dotted");
        let path = table.replace("<name>", "host-a");
        let mut tree = format!(r#"{{"{leaf}":{other}}}"#);
        for part in path.rsplit('.') {
            tree = format!(r#"{{"{part}":{tree}}}"#);
        }
        // the base's own keys, then the one that differs
        let tree = format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},{}"#,
            &tree[1..]
        );
        let tree = tree.replacen(r#""hosts":{"host-a":{}},"hosts":"#, r#""hosts":"#, 1);
        let tree = if k.name.starts_with("inbox.") {
            tree.replacen(r#""inbox":{"#, &format!(r#""inbox":{{{INBOX},"#), 1)
        } else {
            format!(r#"{},"inbox":{{{INBOX}}}}}"#, &tree[..tree.len() - 1])
        };
        let c = cfg(&tree).unwrap_or_else(|e| panic!("{}: {tree}: {e:?}", k.name));
        assert_ne!(c, base, "{} = {other} changes nothing", k.name);
        let same = hash(&c) == hash(&base);
        // given to the running service at once by the command that writes them (`daneel bar remote`), as hosts.<n>.alias by `daneel alias`
        const GIVEN: [&str; 2] = ["bar.remote.show", "bar.remote.hosts"];
        assert_eq!(
            same,
            matches!(k.apply, Apply::Open | Apply::Tmux) || GIVEN.contains(&k.name),
            "{} (apply {}): in the hash: {}",
            k.name,
            k.apply.name(),
            !same
        );
        n += 1;
    }
    assert!(n >= 15, "{n}");
}

/// Board 47's settings as the service reads them: the defaults, words as bits, none alone, quiet hours.
#[test]
fn notify_settings() {
    let d = cfg(r#"{"hosts":{"host-a":{}}}"#).expect("valid").notify;
    assert_eq!(
        (
            d.tmux,
            d.desktop,
            d.on,
            d.quiet_allow,
            d.delay_s,
            d.away_s,
            d.group_s,
            d.done_group_s,
            d.quiet
        ),
        (true, true, 0b111, 0, 10, 300, 30, 300, None)
    );
    let c = cfg(r#"{"hosts":{"host-a":{}},"notify":{"providers":["tmux"],"on":["asks","done"],"quiet_allow":["error"],"quiet_hours":"23:00-08:00"}}"#)
        .expect("valid")
        .notify;
    assert_eq!(
        (c.tmux, c.desktop, c.on, c.quiet_allow, c.quiet),
        (true, false, 0b101, 0b010, Some((23 * 60, 8 * 60)))
    );
    let none = cfg(r#"{"hosts":{"host-a":{}},"notify":{"providers":["none"]}}"#)
        .expect("valid")
        .notify;
    assert!(!none.tmux && !none.desktop);
    let e = cfg(r#"{"hosts":{"host-a":{}},"notify":{"providers":["none","tmux"]}}"#)
        .expect_err("none and another");
    assert!(e.message.contains("none is alone"), "{}", e.message);
}

/// The registry's ranges and words are the ones validation keeps: lo and hi pass (the hash test), lo-1 and hi+1 do not, every word of an enum
/// passes and another does not (closing audit L8).
#[test]
fn the_registry_ranges_are_what_validation_keeps() {
    use daneel_core::config::keys::{ALL, Kind};
    let with = |name: &str, value: &str| {
        let (table, leaf) = name.rsplit_once('.').expect("dotted");
        let mut tree = format!(r#"{{"{leaf}":{value}}}"#);
        for part in table.replace("<name>", "host-a").rsplit('.') {
            tree = format!(r#"{{"{part}":{tree}}}"#);
        }
        let tree = format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},{}"#,
            &tree[1..]
        );
        cfg(&tree.replacen(r#""hosts":{"host-a":{}},"hosts":"#, r#""hosts":"#, 1))
    };
    let mut n = 0;
    for k in ALL {
        let (good, bad): (Vec<String>, Vec<String>) = match k.kind {
            Kind::Int(lo, hi) => (
                vec![lo.to_string(), hi.to_string()],
                vec![(lo - 1).to_string(), (hi + 1).to_string()],
            ),
            Kind::Milli(lo, hi) => (
                vec![
                    format!("{}", lo as f64 / 1000.0),
                    format!("{}", hi as f64 / 1000.0),
                ],
                vec![
                    format!("{}", (lo - 1) as f64 / 1000.0),
                    format!("{}", (hi + 1) as f64 / 1000.0),
                ],
            ),
            Kind::Enum(words) => (
                words.iter().map(|w| format!("{w:?}")).collect(),
                vec!["\"nope\"".to_owned()],
            ),
            Kind::Bool => (
                vec!["true".into(), "false".into()],
                vec!["\"yes\"".into(), "1".into()],
            ),
            Kind::Size(lo, hi) => (
                vec![format!("\"{lo}%x{hi}%\""), format!("\"{hi}%x{lo}%\"")],
                vec![
                    format!("\"{}%x50%\"", lo - 1),
                    format!("\"50%x{}%\"", hi + 1),
                    "\"50x50\"".into(),
                    "\"50%\"".into(),
                ],
            ),
            // every word once (none is alone: notify_settings), one, none; a word twice, another word, not a list
            Kind::Words(words) => (
                vec![
                    format!(
                        "[{}]",
                        words
                            .iter()
                            .filter(|w| **w != "none")
                            .map(|w| format!("{w:?}"))
                            .collect::<Vec<_>>()
                            .join(",")
                    ),
                    format!("[{:?}]", words[0]),
                    "[]".into(),
                ],
                vec![
                    format!("[{0:?},{0:?}]", words[0]),
                    "[\"nope\"]".into(),
                    format!("{:?}", words[0]),
                ],
            ),
            Kind::Hours => (
                vec![
                    "\"23:00-08:00\"".into(),
                    "\"\"".into(),
                    "\"00:00-23:59\"".into(),
                ],
                vec![
                    "\"24:00-08:00\"".into(),
                    "\"8:00-9:00\"".into(),
                    "\"10:00-10:00\"".into(),
                    "\"23:00\"".into(),
                    "1".into(),
                ],
            ),
            // a UUID, an OpenCode id, the longest; a blank, a quote, a control character, a letter past ASCII, one too long, empty, not a string
            Kind::Conversation => (
                vec![
                    "\"0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3\"".into(),
                    "\"ses_4Fa9.x\"".into(),
                    format!("\"{}\"", "a".repeat(128)),
                    "\"none\"".into(),
                ],
                vec![
                    "\"a b\"".into(),
                    "\"a'b\"".into(),
                    "\"a\\u001bb\"".into(),
                    "\"zażółć\"".into(),
                    format!("\"{}\"", "a".repeat(129)),
                    "\"\"".into(),
                    "1".into(),
                ],
            ),
            // with no roles configured none or a conversation id: a role of one holder is the next test's
            Kind::Role => (
                vec![
                    "\"none\"".into(),
                    "\"0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3\"".into(),
                    "\"ses_0a1b2c3d4e5f\"".into(),
                ],
                vec![
                    "\"role:nobody\"".into(),
                    "\"a b\"".into(),
                    "\"role:\"".into(),
                    "\"\"".into(),
                    "1".into(),
                ],
            ),
            Kind::Colour => (
                vec!["\"#14181f\"".into(), "\"#ABCDEF\"".into()],
                vec![
                    "\"14181f\"".into(),
                    "\"#fff\"".into(),
                    "\"#gggggg\"".into(),
                    "\"#14181f0\"".into(),
                    "\" #14181f\"".into(),
                    "\"#14181f \"".into(),
                    "\"#1418éf\"".into(),
                    "1".into(),
                ],
            ),
            _ => continue,
        };
        for v in &good {
            assert!(with(k.name, v).is_ok(), "{} = {v} is refused", k.name);
        }
        for v in &bad {
            assert!(with(k.name, v).is_err(), "{} = {v} is taken", k.name);
        }
        n += 1;
    }
    assert!(n >= 20, "{n}");
}

/// hosts.<n>.alias (board 27, D4e): what is shown for a host; 1 to 12 columns, printable, no `#`, not the records' marks.
#[test]
fn a_host_alias() {
    use daneel_core::config::valid_label;
    for ok in [
        "lap top",
        "a",
        "twelve-chars",
        "仕事机",
        "[x]",
        "true",
        "a\"b $(id)",
    ] {
        assert!(valid_label(ok), "{ok:?}");
    }
    for bad in [
        "",
        " lead",
        "trail ",
        "thirteen-char",
        "仕事机仕事机仕",
        "a#b",
        "%s",
        "100%",
        "a␞b",
        "a␟b",
        "tab\there",
        "e\u{301}",
        "zero\u{200b}w",
    ] {
        assert!(!valid_label(bad), "{bad:?}");
    }
    let c =
        cfg(r#"{"hosts":{"host-a":{"alias":"lap top"},"host-b":{"alias":"host-b"},"host-c":{}}}"#)
            .expect("valid");
    let label = |n: &str| {
        c.hosts
            .iter()
            .find(|h| h.name == n)
            .map(|h| (h.label().to_owned(), h.alias.clone()))
    };
    assert_eq!(
        label("host-a"),
        Some(("lap top".to_owned(), Some("lap top".to_owned())))
    );
    // its own name is no alias
    assert_eq!(label("host-b"), Some(("host-b".to_owned(), None)));
    assert_eq!(label("host-c"), Some(("host-c".to_owned(), None)));
    let e = cfg(r#"{"hosts":{"host-a":{"alias":"a#{b}"}}}"#).expect_err("a # in it");
    assert!(format!("{e:?}").contains("hosts.host-a.alias"), "{e:?}");
    // the alias is not in the hash that requests carry: a running service takes an alias without a restart
    let hash = |c: &Config| {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        c.hash(&mut h);
        h.finish()
    };
    let a = cfg(r#"{"hosts":{"host-a":{"alias":"one"}}}"#).expect("valid");
    let b = cfg(r#"{"hosts":{"host-a":{"alias":"two"}}}"#).expect("valid");
    let d = cfg(r#"{"hosts":{"host-a":{"ssh":"other"}}}"#).expect("valid");
    assert_eq!(hash(&a), hash(&b));
    assert_ne!(hash(&a), hash(&d));
    assert_ne!(a, b, "still another configuration");
}

/// Board 44: ⚠ "a person must fix this host" is exit 3, or a setup gap (no agent, the wrong protocol): those carry what to do. The same codes
/// for a fault that a retry may mend (an answer cut short, too large) carry none, and stay ◐.
#[test]
fn what_a_person_must_fix() {
    assert!(Error::new(Code::HostAuth, "x").needs_person());
    assert!(Error::new(Code::HostKeyUnknown, "x").needs_person());
    assert!(
        Error::new(Code::AgentMissing, "x")
            .human("install it")
            .needs_person()
    );
    assert!(
        Error::new(Code::AgentProtocol, "x")
            .human("update it")
            .needs_person()
    );
    assert!(!Error::new(Code::AgentProtocol, "the answer is too large").needs_person());
    assert!(!Error::new(Code::AgentMissing, "x").needs_person());
    assert!(!Error::new(Code::HostTimeout, "x").human("y").needs_person());
    assert!(!Error::new(Code::HostUnreachable, "x").needs_person());
    // the exit stays what the code says: a CLI that scripts on it sees no change
    assert_eq!(Code::AgentMissing.exit(), Exit::Error);
}

/// hosts.<name>.new_roots: absolute folders, as the agent checks them; anything else is refused where it is written.
#[test]
fn new_roots_are_absolute_folders() {
    let c = cfg(r#"{"hosts":{"host-a":{"new_roots":["/srv/work","/data"]},"host-b":{}}}"#)
        .expect("valid");
    let roots = |n: &str| {
        c.hosts
            .iter()
            .find(|h| h.name == n)
            .map(|h| h.new_roots.clone())
            .expect("host")
    };
    assert_eq!(roots("host-a"), ["/srv/work", "/data"]);
    assert!(roots("host-b").is_empty());
    for bad in [
        r#"["srv"]"#,
        r#"["/a/../b"]"#,
        r#"["/a/./b"]"#,
        r#"["/a\nb"]"#,
        r#""/srv""#,
        "[1]",
        r#"["~/x"]"#,
        r#"["/"]"#,
        r#"["//"]"#,
        r#"["//srv"]"#,
        r#"["/a'b"]"#,
        r#"["/a\\b"]"#,
    ] {
        let e = cfg(&format!(
            r#"{{"hosts":{{"host-a":{{"new_roots":{bad}}}}}}}"#
        ))
        .expect_err(bad);
        assert_eq!(
            e.path.as_deref(),
            Some("hosts.host-a.new_roots"),
            "{bad}: {}",
            e.message
        );
    }
}

/// hosts.<name>.sync: true unless a host says it has no sync program; set, read back and refused as any bool.
#[test]
fn a_host_may_move_no_session() {
    let c = cfg(r#"{"hosts":{"host-a":{"sync":false},"host-b":{}}}"#).expect("valid");
    let sync = |c: &Config, n: &str| c.hosts.iter().find(|h| h.name == n).expect("host").sync;
    assert!(!sync(&c, "host-a"));
    assert!(sync(&c, "host-b"), "true by default");
    let e = cfg(r#"{"hosts":{"host-a":{"sync":"no"}}}"#).expect_err("not a bool");
    assert_eq!(
        e.path.as_deref(),
        Some("hosts.host-a.sync"),
        "{}",
        e.message
    );
    let d = Dir::new("host-sync");
    d.put("config.toml", "[hosts.host-a]\n[hosts.host-b]\n");
    daneel_core::config::edit::set(&d.0, "hosts.host-b.sync", "false", false)
        .expect("valid")
        .write()
        .expect("written");
    let c = load_dir(&d.0).expect("valid");
    assert!(!sync(&c, "host-b"));
    assert!(sync(&c, "host-a"));
    let said = daneel_core::config::Layers::load(&d.0)
        .expect("layers")
        .explain(Some("hosts.host-b.sync"))
        .expect("a key");
    assert_eq!(
        said.first().and_then(|x| x.value.as_ref()),
        Some(&Value::Bool(false))
    );
    assert!(daneel_core::config::edit::set(&d.0, "hosts.host-b.sync", "maybe", false).is_err());
}

/// hosts.<name>.sync_name: unset unless a host says it, a word of the sync program's lease line; set, read back, explained and refused as
/// its rule says. Negative: a word with a blank, `-` alone (the line's "no holder"), 33 bytes and a control are each refused at that key.
#[test]
fn a_hosts_sync_name_is_a_word_of_the_lease_line() {
    let c = cfg(r#"{"hosts":{"host-a":{"sync_name":"HOST_A"},"host-b":{}}}"#).expect("valid");
    assert_eq!(c.open.sync_name("host-a"), Some("HOST_A"));
    assert_eq!(c.open.sync_name("host-b"), None, "unset by default");
    for bad in ["HOST A", "-", "-X", &"A".repeat(33), "A\\u0001", ""] {
        let e = cfg(&format!(
            r#"{{"hosts":{{"host-a":{{"sync_name":"{bad}"}}}}}}"#
        ))
        .expect_err(bad);
        assert_eq!(
            e.path.as_deref(),
            Some("hosts.host-a.sync_name"),
            "{bad}: {}",
            e.message
        );
    }
    assert!(cfg(r#"{"hosts":{"host-a":{"sync_name":"lab-a_2"}}}"#).is_ok());
    let d = Dir::new("host-sync-name");
    d.put("config.toml", "[hosts.host-a]\n[hosts.host-b]\n");
    daneel_core::config::edit::set(&d.0, "hosts.host-b.sync_name", "HOST_B", false)
        .expect("valid")
        .write()
        .expect("written");
    let c = load_dir(&d.0).expect("valid");
    assert_eq!(c.open.sync_name("host-b"), Some("HOST_B"));
    assert_eq!(c.open.sync_name("host-a"), None);
    let said = daneel_core::config::Layers::load(&d.0)
        .expect("layers")
        .explain(Some("hosts.host-b.sync_name"))
        .expect("a key");
    assert_eq!(
        said.first().and_then(|x| x.value.as_ref()),
        Some(&Value::Str("HOST_B".to_owned()))
    );
    assert!(daneel_core::config::edit::set(&d.0, "hosts.host-b.sync_name", "a b", false).is_err());
}

/// The settings popup's Apply (D6): several keys of one file in one change, each value typed by its key's kind, an unset among them.
#[test]
fn many_keys_in_one_change_typed_by_kind() {
    use daneel_core::config::edit::set_many;
    use daneel_core::config::keys::Scope;
    let d = Dir::new("many");
    d.put(
        "config.toml",
        "[hosts.host-a]\nalias = \"a\"\n[hosts.host-b]\n",
    );
    d.put("local.toml", "[log]\nlevel = \"warn\"\n");
    let edits = [
        // a label that looks like a boolean stays text
        ("hosts.host-a.alias".to_owned(), Some("true".to_owned())),
        ("poll.interval_ms".to_owned(), Some("3000".to_owned())),
        ("panel.show_shells".to_owned(), Some("true".to_owned())),
        ("log.level".to_owned(), None),
    ];
    // one file per scope: the local key goes alone. A change holds the lock until it is dropped, written or not: the next one waits for it.
    let shared = set_many(&d.0, Scope::Shared, &edits[..3], false).expect("valid");
    shared.write().expect("written");
    assert_eq!(
        set_many(&d.0, Scope::Local, &edits[3..], false)
            .expect_err("held")
            .code,
        Code::ConfigWrite
    );
    drop(shared);
    set_many(&d.0, Scope::Local, &edits[3..], false)
        .expect("valid")
        .write()
        .expect("written");
    let text = std::fs::read_to_string(d.0.join("config.toml")).expect("read");
    assert!(text.contains("alias = \"true\""), "{text}");
    assert!(text.contains("interval_ms = 3000"), "{text}");
    assert!(text.contains("show_shells = true"), "{text}");
    let local = std::fs::read_to_string(d.0.join("local.toml")).unwrap_or_default();
    assert!(!local.contains("level"), "{local}");
    assert_eq!(load_dir(&d.0).expect("valid").log_level, Level::Info);
}

/// All of them or none: one wrong value and the file stays as it was; a key of this machine never goes to the shared file.
#[test]
fn many_keys_all_or_none() {
    use daneel_core::config::edit::set_many;
    use daneel_core::config::keys::Scope;
    let d = Dir::new("many-none");
    let before = "[hosts.host-a]\n[poll]\ninterval_ms = 2000\n";
    d.put("config.toml", before);
    let edits = [
        ("poll.interval_ms".to_owned(), Some("3000".to_owned())),
        ("poll.timeout_ms".to_owned(), Some("-5".to_owned())),
    ];
    let e = set_many(&d.0, Scope::Shared, &edits, false).expect_err("a wrong one");
    assert_eq!(e.code, Code::ConfigInvalid, "{e:?}");
    assert_eq!(e.path.as_deref(), Some("poll.timeout_ms"), "{e:?}");
    assert_eq!(
        std::fs::read_to_string(d.0.join("config.toml")).expect("read"),
        before
    );
    let e = set_many(
        &d.0,
        Scope::Shared,
        &[("self.name".to_owned(), Some("host-a".to_owned()))],
        true,
    )
    .expect_err("this machine's");
    assert_eq!(e.code, Code::Usage, "{e:?}");
    // a dry change writes nothing and holds no lock
    let c = set_many(&d.0, Scope::Shared, &edits[..1], true).expect("valid");
    drop(c);
    assert_eq!(
        std::fs::read_to_string(d.0.join("config.toml")).expect("read"),
        before
    );
}

/// What the settings popup may write (D6): a config.json linked from the store is Home Manager's, so shared and machine keys are read-only
/// there while local.toml still takes them.
#[test]
fn what_settings_may_write() {
    use daneel_core::config::edit::writable;
    use daneel_core::config::keys::Scope;
    let d = Dir::new("writable");
    for s in [Scope::Shared, Scope::Machine, Scope::Local] {
        writable(&d.0, s).expect("nothing there yet");
    }
    let store = d.0.join("nix/store/x-config.json");
    std::fs::create_dir_all(store.parent().expect("parent")).expect("mkdir");
    std::fs::write(&store, "{}").expect("write");
    // a link into a store: only /nix/store counts, so this one is "something else", still not writable here
    std::os::unix::fs::symlink(&store, d.0.join("config.json")).expect("link");
    for s in [Scope::Shared, Scope::Machine] {
        assert_eq!(
            writable(&d.0, s).expect_err("linked").code,
            Code::ManagedFile,
            "{s:?}"
        );
    }
    writable(&d.0, Scope::Local).expect("local.toml is still this machine's");
    d.put("local.json", "{}");
    assert_eq!(
        writable(&d.0, Scope::Local).expect_err("a json").code,
        Code::ManagedFile
    );
}

/// Audit D6a 1: Apply's files are one change. A machine key goes to the table of the self.name the same plan sets; shared and machine keys
/// make one text of config.toml.
#[test]
fn a_plan_is_one_change_of_every_file() {
    use daneel_core::config::edit::set_plan;
    use daneel_core::config::keys::Scope;
    let d = Dir::new("plan-one");
    d.put("config.toml", "[hosts.host-a]\n");
    d.put("local.toml", "[self]\nname = \"host-b\"\n");
    let plan = vec![
        (
            Scope::Machine,
            vec![("bar.clock".to_owned(), Some("false".to_owned()))],
        ),
        (
            Scope::Shared,
            vec![("poll.interval_ms".to_owned(), Some("3000".to_owned()))],
        ),
        (
            Scope::Local,
            vec![("self.name".to_owned(), Some("host-c".to_owned()))],
        ),
    ];
    let p = set_plan(&d.0, &plan, false).expect("valid");
    assert_eq!(p.changes.len(), 2, "config.toml once, local.toml once");
    p.write().expect("written");
    drop(p);
    let text = std::fs::read_to_string(d.0.join("config.toml")).expect("read");
    assert!(
        text.contains("[machine.host-c.bar]"),
        "the new name's table: {text}"
    );
    assert!(!text.contains("host-b"), "{text}");
    assert!(text.contains("interval_ms = 3000"), "{text}");
    assert_eq!(
        load_dir(&d.0).expect("valid").self_name.as_deref(),
        Some("host-c")
    );
}

/// Audit D6a 1: two changes that are right alone and wrong together (one key for two actions of the panel) write neither file.
#[test]
fn a_plan_is_checked_as_a_whole() {
    use daneel_core::config::edit::{set_many, set_plan};
    use daneel_core::config::keys::Scope;
    let d = Dir::new("plan-whole");
    let config = "[hosts.host-a]\n";
    d.put("config.toml", config);
    d.put("local.toml", "[self]\nname = \"host-b\"\n");
    let local = ("panel.keys.seen".to_owned(), Some("w".to_owned()));
    let machine = ("panel.keys.snooze".to_owned(), Some("w".to_owned()));
    set_many(&d.0, Scope::Local, std::slice::from_ref(&local), true).expect("right alone");
    set_many(&d.0, Scope::Machine, std::slice::from_ref(&machine), true).expect("right alone");
    let plan = vec![(Scope::Local, vec![local]), (Scope::Machine, vec![machine])];
    let e = set_plan(&d.0, &plan, false).expect_err("wrong together");
    assert_eq!(e.code, Code::ConfigInvalid, "{e:?}");
    assert_eq!(
        std::fs::read_to_string(d.0.join("config.toml")).expect("read"),
        config
    );
    assert_eq!(
        std::fs::read_to_string(d.0.join("local.toml")).expect("read"),
        "[self]\nname = \"host-b\"\n"
    );
}

/// Re-review 2: a plan that takes self.name out has no machine table to put machine keys in.
#[test]
fn a_plan_without_a_name_has_no_machine_table() {
    use daneel_core::config::edit::set_plan;
    use daneel_core::config::keys::Scope;
    let d = Dir::new("plan-noname");
    d.put("config.toml", "[hosts.host-a]\n");
    d.put("local.toml", "[self]\nname = \"host-b\"\n");
    let plan = vec![
        (
            Scope::Machine,
            vec![("bar.clock".to_owned(), Some("false".to_owned()))],
        ),
        (Scope::Local, vec![("self.name".to_owned(), None)]),
    ];
    let e = set_plan(&d.0, &plan, true).expect_err("no name");
    assert_eq!(e.code, Code::Usage, "{e:?}");
    assert!(e.to_do().is_some());
}

/// Release check of f893cde: the settings popup said "use --scope local". What its checks and its Apply can say names no option of the command
/// line; `config set`, which has them, does.
#[test]
fn the_popups_errors_name_no_option() {
    use daneel_core::config::edit::{set_plan, writable};
    use daneel_core::config::keys::Scope;
    let one = |s, k: &str, v: &str| vec![(s, vec![(k.to_owned(), Some(v.to_owned()))])];
    let d = Dir::new("popup-words");
    d.put("config.json", "{}");
    let mut said = vec![
        writable(&d.0, Scope::Shared).expect_err("a json"),
        set_plan(&d.0, &one(Scope::Shared, "hosts.host-a.ssh", "a"), true).expect_err("a json"),
        set_plan(&d.0, &one(Scope::Shared, "self.name", "a"), true).expect_err("a json"),
    ];
    let d = Dir::new("popup-words-nix");
    std::os::unix::fs::symlink("/nix/store/none/config.json", d.0.join("config.json"))
        .expect("link");
    said.push(writable(&d.0, Scope::Machine).expect_err("linked"));
    said.push(
        set_plan(&d.0, &one(Scope::Shared, "hosts.host-a.ssh", "a"), true).expect_err("linked"),
    );
    let d = Dir::new("popup-words-noname");
    said.push(
        set_plan(&d.0, &one(Scope::Machine, "bar.clock", "false"), true).expect_err("no name"),
    );
    said.push(
        set_plan(&d.0, &one(Scope::Shared, "self.name", "a"), true).expect_err("this machine's"),
    );
    for e in &said {
        let words = format!("{} {}", e.message, e.to_do().unwrap_or_default());
        assert!(
            !words.contains("--") && !words.contains("daneel config"),
            "{words}"
        );
    }
    assert_eq!(
        said.iter()
            .filter(|e| e.to_do().is_some_and(|h| h.contains("local.toml (E)")))
            .count(),
        6
    );
}

/// Re-review 3: what the settings popup offers as an ssh value is what the configuration accepts as one.
#[test]
fn an_ssh_value_is_a_word_ssh_takes() {
    use daneel_core::config::ssh_name_ok;
    for ok in ["host-a", "user@host-a", "host-a.example.org"] {
        assert!(ssh_name_ok(ok), "{ok}");
    }
    for bad in [
        "",
        "-x",
        "a b",
        "a\tb",
        "user@-host",
        "a\u{7}b",
        "\u{fffd} x",
        "a\u{fffd}b",
    ] {
        assert!(!ssh_name_ok(bad), "{bad:?}");
    }
}

/// board 39: `[theme]` as the service reads it: the presets, own tokens over them, a bad colour at its path, and what contrast does with a token
/// under the floor.
#[test]
fn theme_settings() {
    use daneel_core::config::{Contrast, Glyphs, NoColor};
    use daneel_core::theme::{DARK, LIGHT};
    let c = |t: &str| cfg(&format!(r#"{{"hosts":{{"host-a":{{}}}},"theme":{t}}}"#));
    let d = cfg(r#"{"hosts":{"host-a":{}}}"#).expect("valid").theme;
    assert_eq!(
        (d.name, d.no_color, d.glyphs, d.contrast, d.colours),
        ("dark", NoColor::Auto, Glyphs::Unicode, Contrast::Warn, DARK)
    );
    let l = c(r#"{"name":"light","no_color":"on","glyphs":"ascii","contrast":"off"}"#)
        .expect("valid")
        .theme;
    assert_eq!(
        (l.name, l.no_color, l.glyphs, l.contrast, l.colours),
        ("light", NoColor::On, Glyphs::Ascii, Contrast::Off, LIGHT)
    );
    let own = c(r##"{"tokens":{"active":"#ABCDEF"}}"##)
        .expect("valid")
        .theme;
    assert_eq!(own.colours.active, 0xabcdef);
    assert_eq!(own.colours.text, DARK.text);
    assert_eq!(own.own, 1 << 4);
    // on a bar in the other preset (the service, the menus): that preset under their own token, and nothing else changes
    let on = own.preset("light");
    assert_eq!((on.name, on.colours.active), ("light", 0xabcdef));
    assert_eq!((on.colours.text, on.own), (LIGHT.text, own.own));
    assert_eq!(own.preset("dark"), own);
    let on = l.preset("dark");
    assert_eq!(
        (on.name, on.no_color, on.glyphs, on.contrast, on.colours),
        ("dark", NoColor::On, Glyphs::Ascii, Contrast::Off, DARK)
    );
    for bad in [
        r##"{"tokens":{"active":"fff"}}"##,
        r##"{"tokens":{"active":1}}"##,
        r##"{"tokens":{"nope":"#ffffff"}}"##,
        r#"{"name":"blue"}"#,
        r#"{"no_color":"maybe"}"#,
        r#"{"glyphs":"emoji"}"#,
        r#"{"contrast":"loud"}"#,
    ] {
        assert!(c(bad).is_err(), "{bad}");
    }
    let e = c(r##"{"tokens":{"active":"fff"}}"##).expect_err("bad");
    assert_eq!(e.path.as_deref(), Some("theme.tokens.active"));
    // dim = #6b7487: 3.5 on the bar (2.7 on the selected row, which board 39 shows)
    let low = r##""tokens":{"dim":"#6b7487"}"##;
    assert!(c(&format!("{{{low}}}")).is_ok());
    assert!(c(&format!(r#"{{"contrast":"warn",{low}}}"#)).is_ok());
    assert!(c(&format!(r#"{{"contrast":"off",{low}}}"#)).is_ok());
    let e = c(&format!(r#"{{"contrast":"refuse",{low}}}"#)).expect_err("refused");
    assert_eq!(e.path.as_deref(), Some("theme.tokens.dim"));
    assert_eq!(e.message, "dim on status is 3.4, under 4.5");
    // the theme is in the hash: the service draws the bar with it
    use std::hash::{DefaultHasher, Hash, Hasher};
    let h = |t: &str| {
        let mut h = DefaultHasher::new();
        c(t).expect("valid").hash(&mut h);
        h.finish()
    };
    assert_ne!(h("{}"), h(r##"{"tokens":{"active":"#ABCDEF"}}"##));
}

/// Re-review D6c: a low token that local.toml sets over this machine's table is local.toml's: the error is not at the table's key.
#[test]
fn a_refused_token_is_where_it_wins() {
    let d = Dir::new("refuse-local");
    d.put(
        "config.toml",
        "[self]\nname = \"host-a\"\n[theme]\ncontrast = \"refuse\"\n[machine.host-a.theme.tokens]\ndim = \"#6b7487\"\n",
    );
    let e = load_dir(&d.0).expect_err("refused");
    assert_eq!(e.path.as_deref(), Some("machine.host-a.theme.tokens.dim"));
    d.put("local.toml", "[theme.tokens]\ndim = \"#6b7488\"\n");
    let e = load_dir(&d.0).expect_err("refused");
    assert_eq!(
        e.path.as_deref(),
        Some("theme.tokens.dim"),
        "local.toml's value is the one in use"
    );
}

/// Audit D6c-1: a ratio just under 4.5 reads under 4.5; refuse is for this machine's configuration only (another machine's table gets the parse
/// checks); an own token equal to the preset's value is not a change of the hash.
#[test]
fn theme_refuse_hash_and_rounding() {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let c = |t: &str| {
        cfg(&format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},{t}}}"#
        ))
    };
    let e =
        c(r##""theme":{"contrast":"refuse","tokens":{"error":"#f07178"}}"##).expect_err("refused");
    assert_eq!(e.message, "error on selected is 4.4, under 4.5");
    // another machine's table
    let low = r##""tokens":{"dim":"#6b7487"}"##;
    assert!(
        c(&format!(
            r#""theme":{{"contrast":"refuse"}},"machine":{{"host-b":{{"theme":{{{low}}}}}}}"#
        ))
        .is_ok()
    );
    let e = c(&format!(
        r#""theme":{{"contrast":"refuse"}},"machine":{{"host-a":{{"theme":{{{low}}}}}}}"#
    ))
    .expect_err("this machine's own");
    assert_eq!(e.path.as_deref(), Some("machine.host-a.theme.tokens.dim"));
    assert_eq!(e.message, "dim on status is 3.4, under 4.5");
    // a machine table that mends what shared breaks
    assert!(
        c(&format!(
            r##""theme":{{"contrast":"refuse",{low}}},"machine":{{"host-a":{{"theme":{{"tokens":{{"dim":"#949dad"}}}}}}}}"##
        ))
        .is_ok()
    );
    // another machine's table still gets the parse checks
    assert!(c(r##""machine":{"host-b":{"theme":{"tokens":{"dim":"nope"}}}}"##).is_err());
    let h = |t: &str| {
        let mut h = DefaultHasher::new();
        c(t).expect("valid").hash(&mut h);
        h.finish()
    };
    assert_eq!(
        h(r#""theme":{}"#),
        h(r##""theme":{"tokens":{"dim":"#949dad"}}"##)
    );
    assert_ne!(
        h(r#""theme":{}"#),
        h(r##""theme":{"tokens":{"dim":"#949dae"}}"##)
    );
}

/// What the log may say of a hook's word: exactly the words `from_wire` knows, each as itself; anything else (a hostile pane's text) is
/// `unknown`, never itself.
#[test]
fn only_known_hook_words_are_logged_as_themselves() {
    for (w, a) in WIRE {
        assert_eq!(AgentState::from_wire(w), Some(a), "{w}");
        assert_eq!(wire_word(w), w);
    }
    for w in ["", "-"] {
        assert_eq!(wire_word(w), if w.is_empty() { "-" } else { "unknown" });
    }
    for w in [
        "Busy",
        "busy ",
        "blocked:",
        "blocked:other",
        "#{pane_title}",
        "CANARY-51d0",
        "x\u{1b}[31m",
    ] {
        assert!(AgentState::from_wire(w).is_none(), "{w}");
        assert_eq!(wire_word(w), "unknown", "{w}");
    }
    // the names a state.change says: every state from_wire gives has one, and the block shows
    assert_eq!(
        AgentState::Blocked(Block::Permission).full_name(),
        "blocked:permission"
    );
    assert_eq!(
        AgentState::Blocked(Block::Unspecified).full_name(),
        "blocked"
    );
    assert_eq!(AgentState::Working.full_name(), "working");
}

/// The agent sends a pane's question only while its `@claude` matches daneel-proto's ASKING: exactly the words whose state is Blocked.
#[test]
fn the_asking_words_are_the_blocked_ones() {
    use daneel_core::state::{AgentState, WIRE};
    assert_eq!(daneel_proto::ASKING, "^(ask|blocked(:[a-z]+)?)$");
    let asking = |w: &str| {
        w == "ask"
            || w == "blocked"
            || w.strip_prefix("blocked:")
                .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_lowercase()))
    };
    for (w, st) in WIRE {
        assert_eq!(asking(w), matches!(st, AgentState::Blocked(_)), "{w}");
    }
}
