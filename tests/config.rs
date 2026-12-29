//! `daneel config …` on real files.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_core::config::keys::ALL as KEYS;
use daneel_json::{Value, parse};
use daneel_lab::{Server, tmux_present};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::Command;

struct Home(PathBuf);

impl Home {
    fn new(test: &str) -> Self {
        let h = Home(std::env::temp_dir().join(format!("dt-conf-{test}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&h.0);
        std::fs::create_dir_all(h.dir().join("config.d")).expect("mkdir");
        h
    }

    fn dir(&self) -> PathBuf {
        self.0.join("c/daneel")
    }

    fn put(&self, name: &str, text: &str) -> &Self {
        std::fs::write(self.dir().join(name), text).expect("write");
        self
    }

    fn get(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir().join(name)).expect("read")
    }

    fn rm(&self, name: &str) {
        std::fs::remove_file(self.dir().join(name)).expect("rm");
    }

    /// Everything in the directory, with what links point to.
    fn files(&self) -> Vec<String> {
        let mut all: Vec<String> = std::fs::read_dir(self.dir())
            .expect("dir")
            .map(|e| {
                let e = e.expect("entry");
                let to = std::fs::read_link(e.path()).map(|l| l.display().to_string());
                format!("{} {}", e.file_name().display(), to.unwrap_or_default())
            })
            .collect();
        all.sort();
        all
    }

    /// `daneel config …`: how it ended, and its envelope.
    fn run(&self, args: &[&str]) -> (i32, Value) {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(["--json", "config"])
            .args(args)
            .env_clear()
            .env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", self.0.join("c"))
            .output()
            .expect("spawn");
        let text = String::from_utf8(o.stdout).expect("utf-8");
        let v = parse(text.trim_end()).unwrap_or_else(|e| panic!("{e}: {text}"));
        (o.status.code().expect("a code"), v)
    }

    #[track_caller]
    fn ok(&self, args: &[&str]) -> Value {
        let (rc, v) = self.run(args);
        assert_eq!(rc, 0, "{args:?}: {v}");
        v.get("data").expect("data").clone()
    }

    /// The exit status, the error's code, and where it says the error is, without the directory.
    #[track_caller]
    fn fails(&self, args: &[&str]) -> (i32, String, String) {
        let (rc, v) = self.run(args);
        let e = v.get("error").unwrap_or_else(|| panic!("{args:?}: {v}"));
        let text = |k| e.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let dir = format!("{}/", self.dir().display());
        (rc, text("code"), text("file").replace(&dir, ""))
    }

    /// What a key is, and the files that say so.
    #[track_caller]
    fn explain(&self, key: &str) -> (Value, Vec<String>) {
        let v = self.ok(&["explain", key]);
        let a = v.as_array().expect("a list");
        assert_eq!(a.len(), 1, "{v}");
        let dir = format!("{}/", self.dir().display());
        let from = a[0].get("from").and_then(Value::as_array).expect("from");
        let from = from
            .iter()
            .map(|f| f.as_str().expect("text").replace(&dir, ""));
        (a[0].get("value").expect("value").clone(), from.collect())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Every layer, in both languages, and who wins.
#[test]
fn the_last_layer_wins() {
    let h = Home::new("layers");
    h.put("config.json", r#"{"poll":{"interval_ms":1001}}"#)
        .put("config.d/10.toml", "# mine\n[poll]\ninterval_ms = 1002\n")
        .put("config.d/20.json", r#"{"poll":{"interval_ms":1003}}"#)
        .put(
            "config.d/30.toml",
            "[machine.host-a]\npoll.interval_ms = 1004\n[machine.host-b]\npoll.interval_ms = 9999\n",
        )
        .put("local.toml", "self.name = 'host-a'\n[poll]\ninterval_ms = 1005\n");
    let mut from = vec![
        "local.toml:3",
        "config.d/30.toml:2",
        "config.d/20.json",
        "config.d/10.toml:3",
        "config.json",
    ];
    for value in (1001..=1005).rev() {
        let (v, f) = h.explain("poll.interval_ms");
        assert_eq!(
            (v, f),
            (
                Value::Int(value),
                from.iter().map(|s| (*s).to_owned()).collect()
            )
        );
        // Without the winner, the next one.
        match from.remove(0) {
            "local.toml:3" => {
                h.put("local.toml", "self.name = 'host-a'\n");
            }
            f => h.rm(f.split(':').next().expect("a name")),
        }
    }
    let (v, f) = h.explain("poll.interval_ms");
    assert!(v == Value::Null && f.is_empty());
}

#[test]
fn json_and_toml_say_the_same() {
    let h = Home::new("same");
    let json = r#"{"self":{"name":"host-a"},"hosts":{"host-b":{"ssh":"b"},"host-c":{"enabled":false}},"tmux":{"push":true}}"#;
    let toml = "self.name = \"host-a\"\ntmux = { push = true }\n[hosts]\nhost-b.ssh = 'b'\n[hosts.host-c]\nenabled = false\n";
    let values = || {
        let v = h.ok(&["explain"]);
        let all = v.as_array().expect("a list").iter();
        all.map(|e| format!("{:?} {:?}", e.get("key"), e.get("value")))
            .collect::<Vec<_>>()
    };
    h.put("config.json", json);
    let first = values();
    assert!(first.len() >= KEYS.iter().filter(|k| !k.name.contains('<')).count());
    h.put("config.toml", toml);
    assert_eq!(h.fails(&["validate"]).1, "config_invalid", "both at once");
    h.rm("config.json");
    assert_eq!(values(), first);
    // A mark that some editors put in front.
    h.put("config.toml", &format!("\u{feff}{toml}"));
    assert_eq!(values(), first);
}

#[test]
fn errors_name_the_file_and_the_line() {
    let h = Home::new("where");
    h.put("config.json", r#"{"log":{"level":"debug"}}"#);
    for (text, code, at) in [
        (
            "[poll]\ninterval_ms = 1\n",
            "config_invalid",
            "config.d/b.toml:2",
        ),
        ("[poll]\nx = 1\n", "config_invalid", "config.d/b.toml:2"),
        (
            "\n[hosts.host-a]\nssh = 5\n",
            "config_invalid",
            "config.d/b.toml:3",
        ),
        (
            "[machine.host-z]\npoll.timeout_ms = 1\n",
            "config_invalid",
            "config.d/b.toml:2",
        ),
        (
            "[log]\nlevel = 'x'\n",
            "config_invalid",
            "config.d/b.toml:2",
        ),
        (
            "[log]\nlevel = 2024-01-01\n",
            "config_invalid",
            "config.d/b.toml:2",
        ),
        (
            "[hosts.host-a]\nssh = 2024-01-01\n",
            "config_invalid",
            "config.d/b.toml:2",
        ),
        ("[log\n", "config_syntax", "config.d/b.toml:1"),
    ] {
        h.put("config.d/b.toml", text);
        assert_eq!(
            h.fails(&["validate"]),
            (1, code.into(), at.into()),
            "{text:?}"
        );
    }
    h.rm("config.d/b.toml");
    // Not the line that says it right.
    h.put(
        "config.json",
        r#"{"log":{"level":"debug"},"log.level":"x"}"#,
    )
    .put("config.d/b.toml", "[log]\nlevel = 'info'\n");
    assert_eq!(h.fails(&["validate"]).2, "config.json");
    h.put("config.json", "{}");
    h.put("config.d/b.toml", "[hosts.\"a.b\"]\n");
    assert_eq!(h.fails(&["validate"]).2, "config.d/b.toml:1");
    h.rm("config.d/b.toml");
    h.put("config.json", r#"{"log":{"level":"x"}}"#);
    assert_eq!(h.fails(&["validate"]).2, "config.json");
    h.put("config.json", &format!("{{{}}}", " ".repeat(300_000)));
    assert_eq!(h.fails(&["validate"]).1, "config_read", "too large");
}

#[test]
fn set_and_unset_one_key() {
    let h = Home::new("set");
    // From nothing at all.
    std::fs::remove_dir_all(h.dir()).expect("rm");
    h.ok(&["set", "self.name", "host-a"]);
    assert_eq!(h.get("local.toml"), "[self]\nname = \"host-a\"\n");
    let file = h.dir().join("local.toml");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    h.put("local.toml", "# Mine.\n[self]\nname = 'host-a' # here\n");
    h.put("config.json", r#"{"poll":{"interval_ms":1000}}"#);
    // What it looks like, or the text it is.
    for (key, value) in [
        ("poll.interval_ms", "3000"),
        ("hosts.host-b.ssh", "me@host-b"),
        ("hosts.host-c.ssh", "123"),
        ("hosts.host-d.ssh", "\"quoted\""),
        ("hosts.host-b.enabled", "false"),
    ] {
        h.ok(&["set", key, value]);
    }
    let text = h.get("local.toml");
    assert!(
        text.starts_with("# Mine.\n[self]\nname = 'host-a' # here\n"),
        "{text}"
    );
    for (key, want) in [
        ("poll.interval_ms", Value::Int(3000)),
        ("hosts.host-b.ssh", "me@host-b".into()),
        ("hosts.host-c.ssh", "123".into()),
        ("hosts.host-d.ssh", "quoted".into()),
        ("hosts.host-b.enabled", Value::Bool(false)),
    ] {
        assert_eq!(h.explain(key).0, want, "{key}");
    }
    let mode = std::fs::metadata(&file).expect("stat").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    // Only said.
    let v = h.ok(&["set", "log.level", "debug", "--dry-run"]);
    assert!(
        v.get("text")
            .and_then(Value::as_str)
            .expect("text")
            .contains("level = \"debug\"")
    );
    assert_eq!(h.get("local.toml"), text);
    h.ok(&["unset", "poll.interval_ms"]);
    assert_eq!(h.explain("poll.interval_ms").0, Value::Int(1000));
    assert_eq!(
        h.fails(&["unset", "poll.interval_ms"]).1,
        "config_invalid",
        "not there"
    );
    assert_eq!(
        h.files(),
        ["config.json ", "local.toml "],
        "nothing left behind"
    );
}

#[test]
fn a_host_that_was_added_can_go() {
    let h = Home::new("gone");
    h.ok(&["set", "hosts.host-a.ssh", "x"]);
    h.ok(&["set", "hosts.host-b.ssh", "x"]);
    h.ok(&["unset", "hosts.host-b.ssh"]);
    let hosts = || {
        h.ok(&["validate"])
            .get("enabled_hosts")
            .and_then(Value::as_i64)
    };
    // the table the unset emptied goes with it, and the host it declared (hand check D4, round 3: an empty `[hosts.X]` left behind kept a
    // host on the bar, or a second copy of one another file declares)
    assert_eq!(hosts(), Some(1), "the emptied table took the host with it");
    let (_, v) = h.run(&["unset", "hosts.host-b"]);
    assert!(v.to_string().contains("not set"), "{v}");
    h.put("local.toml", "hosts = { host-b = {} }\n");
    let (_, v) = h.run(&["unset", "hosts.host-b"]);
    assert!(v.to_string().contains("edit it"), "{v}");
}

/// The coordinator's condition for the unset that takes emptied tables (hand check D4, round 3): a host the shared file declares stays when
/// the local table that only held its alias goes.
#[test]
fn a_shared_host_stays_when_its_local_alias_goes() {
    let h = Home::new("shared");
    h.put(
        "config.toml",
        "[hosts.host-a]\nssh = 'x'\n[hosts.host-b]\nssh = 'y'\n",
    );
    let hosts = || {
        h.ok(&["validate"])
            .get("enabled_hosts")
            .and_then(Value::as_i64)
    };
    assert_eq!(hosts(), Some(2));
    h.ok(&["set", "hosts.host-b.alias", "lap", "--scope", "local"]);
    h.ok(&["unset", "hosts.host-b.alias"]);
    assert!(
        !h.get("local.toml").contains("host-b"),
        "{}",
        h.get("local.toml")
    );
    assert_eq!(hosts(), Some(2), "the shared file's host-b stays");
}

/// What one machine's own file puts right is right there, whatever tables there are for others.
#[test]
fn local_can_mend_a_shared_file() {
    let h = Home::new("mend");
    h.put(
        "config.toml",
        "poll.interval_ms = 1\n[machine.host-z]\nlog.level = 'debug'\n",
    );
    assert_eq!(h.fails(&["validate"]).2, "config.toml:1");
    h.ok(&["set", "poll.interval_ms", "1000"]);
    h.ok(&["validate"]);
    h.put(
        "config.toml",
        "poll.interval_ms = 1\n[machine.host-z]\nlog.level = 'x'\n",
    );
    assert_eq!(h.fails(&["validate"]).2, "config.toml:3");
}

#[test]
fn changes_at_the_same_time_are_all_made() {
    let h = Home::new("both");
    for i in 0..15 {
        if i < 10 {
            // From nothing at all.
            let _ = std::fs::remove_dir_all(h.dir());
        }
        std::thread::scope(|s| {
            for k in ["interval_ms", "timeout_ms"] {
                let h = &h;
                s.spawn(move || h.ok(&["set", &format!("poll.{k}"), &format!("{}", 1000 + i)]));
            }
        });
        for k in ["poll.interval_ms", "poll.timeout_ms"] {
            assert_eq!(h.explain(k).0, Value::Int(1000 + i), "{k}");
        }
    }
    // Somebody who never gets done. To look is no change.
    let held = std::fs::File::open(h.dir()).expect("open");
    held.lock().expect("lock");
    assert_eq!(h.fails(&["set", "log.level", "warn"]).1, "config_write");
    h.ok(&["set", "log.level", "warn", "--dry-run"]);
    drop(held);
    let same = h.ok(&["set", "poll.interval_ms", "1014"]);
    assert_eq!(same.get("changed"), Some(&Value::Bool(false)));
}

#[test]
fn explain_knows_every_kind_of_key() {
    let h = Home::new("explain");
    h.put("config.json", "{}");
    let keys = |args: &[&str]| -> Vec<String> {
        let v = h.ok(&[&["explain"], args].concat());
        let keys = v.as_array().expect("a list").iter();
        keys.map(|e| {
            e.get("key")
                .and_then(Value::as_str)
                .expect("key")
                .to_owned()
        })
        .collect()
    };
    assert!(!keys(&[]).contains(&String::new()));
    assert_eq!(keys(&["hosts"])[0], "hosts.<name>.agent");
    assert_eq!(keys(&["poll"]), ["poll.interval_ms", "poll.timeout_ms"]);
    assert_eq!(keys(&["hosts.host-b.ssh"]), ["hosts.host-b.ssh"]);
    h.ok(&["set", "machine.host-b.poll.interval_ms", "1000"]);
    let want = (Value::Int(1000), vec!["local.toml:2".to_owned()]);
    assert_eq!(h.explain("machine.host-b.poll.interval_ms"), want);
    assert_eq!(keys(&["machine"]), ["machine.host-b.poll.interval_ms"]);
    for bad in ["x", "poll.x", "machine.host-b.x", "poll.interval_ms.x"] {
        assert_eq!(h.fails(&["explain", bad]).1, "config_invalid", "{bad}");
    }
}

/// What does not fit is not written.
#[test]
fn a_bad_change_changes_nothing() {
    let h = Home::new("bad");
    h.put(
        "config.json",
        r#"{"self":{"name":"host-a"},"tmux":{"push":true}}"#,
    );
    let text = "# Mine.\n[poll]\ninterval_ms = 1000\n";
    h.put("local.toml", text);
    for args in [
        &["set", "poll.interval_ms", "1"][..],
        &["set", "poll.interval_ms", "fast"],
        &["set", "poll", "1"],
        &["set", "pol.interval_ms", "1000"],
        &["set", "hosts.A.ssh", "x"],
        &["set", "hosts.host-b.ssh", "--", "-oProxyCommand=x"],
        &["set", "log.level", "2024-01-01"],
        &["unset", "self.name"],
        &["unset", "hosts"],
    ] {
        assert_eq!(h.fails(args).0, 1, "{args:?}");
        assert_eq!(h.get("local.toml"), text, "{args:?}");
    }
    for args in [
        &["set", "poll.interval_ms"][..],
        &["set", "", "1"],
        &["set", "a..b", "1"],
        &["set", "a b", "1"],
        &["explain", "--dry-run"],
        &["set", "--x", "1"],
        &["--config", "x", "set", "log.level", "info"],
    ] {
        assert_eq!(h.fails(args).0, 2, "{args:?}");
    }
    assert_eq!(h.fails(&["explain", "pol.x"]).1, "config_invalid");
    // The change is right and the rest is not.
    h.put("config.json", r#"{"pol":{}}"#);
    assert_eq!(h.fails(&["set", "log.level", "info"]).1, "config_invalid");
    assert_eq!(h.files(), ["config.d ", "config.json ", "local.toml "]);
    // Nothing can be written there.
    h.put("config.json", "{}");
    let mode = |m| std::fs::set_permissions(h.dir(), std::fs::Permissions::from_mode(m));
    let file = h.dir().join("local.toml");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).expect("chmod");
    assert_eq!(
        h.fails(&["set", "log.level", "info"]).1,
        "config_write",
        "read-only"
    );
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    let long = "x".repeat(100_000);
    let grow = |n| h.run(&["set", &format!("hosts.host-{n}.agent"), &long]).0;
    assert_eq!(
        [0, 1, 2, 3].map(grow),
        [0, 0, 1, 1],
        "larger than what is read"
    );
    h.ok(&["validate"]);
    h.put("local.toml", text);
    mode(0o500).expect("chmod");
    let got = h.fails(&["set", "log.level", "info"]);
    mode(0o700).expect("chmod");
    assert_eq!((got.0, got.1.as_str()), (1, "config_write"));
}

/// A file that something else writes, a link above all, is left to it.
#[test]
fn what_is_managed_elsewhere_stays_as_it_is() {
    let h = Home::new("managed");
    let other = h.0.join("other.toml");
    let hop = h.0.join("hop");
    let text = "[log]\nlevel = \"info\"\n";
    std::fs::write(&other, text).expect("write");
    symlink(&other, &hop).expect("symlink");
    for target in [other.as_path(), &hop, std::path::Path::new("/nonexistent")] {
        symlink(target, h.dir().join("local.toml")).expect("symlink");
        let before = h.files();
        for args in [&["set", "log.level", "debug"][..], &["unset", "log.level"]] {
            let (rc, code, _) = h.fails(args);
            assert_eq!((rc, code.as_str()), (3, "managed_file"), "{target:?}");
        }
        assert_eq!(h.files(), before);
        assert_eq!(std::fs::read_to_string(&other).expect("read"), text);
        h.rm("local.toml");
    }
    h.put("local.json", "{}");
    assert_eq!(h.fails(&["set", "log.level", "debug"]).1, "managed_file");
    assert!(!h.dir().join("local.toml").exists());
}

/// It proposes, switched off, and runs nothing to find out.
#[test]
fn a_first_configuration() {
    let h = Home::new("detect");
    let canary = h.0.join("canary");
    std::fs::create_dir(h.0.join(".ssh")).expect("mkdir");
    let ssh = format!(
        "# Host commented\nHost host-b host-B host-c.example.org *.example.org !x\n  HostName secret-name\n  User somebody\n  IdentityFile ~/.ssh/secret-key\n\
         Match exec \"touch {}\"\n  User x\nhost=\"host-d\" # more\nInclude conf.d/*\nHost -oProxyCommand=x a@-b ü x\u{202e}y host_b \u{1b}]x\nHost\n",
        canary.display()
    );
    std::fs::write(h.0.join(".ssh/config"), ssh).expect("write");
    let run = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_daneel"));
        c.args(args).env_clear().env("HOME", &h.0);
        c.env("XDG_CONFIG_HOME", h.0.join("c"))
            .env("PATH", std::env::var_os("PATH").expect("PATH"));
        let o = c.output().expect("spawn");
        (o.status.code(), String::from_utf8(o.stdout).expect("utf-8"))
    };
    let (rc, text) = run(&["init", "--detect"]);
    assert_eq!(rc, Some(0));
    assert!(!canary.exists(), "Match exec was run");
    for secret in [
        "secret",
        "somebody",
        "commented",
        "*.example",
        "!x",
        "conf.d",
    ] {
        assert!(!text.contains(secret), "{text}");
    }
    assert!(!text.contains(['\u{1b}', '\u{202e}']), "{text:?}");
    for comment in ["may name more: 1", "\"host_b\"", "ü"] {
        assert!(text.contains(comment), "{comment}: {text}");
    }
    // board 42's --write: the same text, written where nothing is (an empty config.d holds nothing), said with what comes next; never
    // over what is there
    let (rc, said) = run(&["init", "--detect", "--write"]);
    assert_eq!(rc, Some(0), "{said}");
    assert!(
        said.starts_with(
            "wrote ~/c/daneel/config.toml · 3 hosts, all off · shared\nwrote ~/c/daneel/local.toml · [self] name · never synced\nnext: daneel config set hosts.host-b.enabled true --scope shared"
        ),
        "{said}"
    );
    // the same text without the printed markers, this machine's name in local.toml and the hosts in config.toml (ANSWER d5d-self-name)
    assert!(
        text.starts_with("# → local.toml: this machine only, never synced\n[self]")
            && text.contains("\n# → config.toml: shared settings\n")
    );
    assert_eq!(
        h.get("local.toml") + &h.get("config.toml"),
        text.replace("# → local.toml: this machine only, never synced\n", "")
            .replace("# → config.toml: shared settings\n", "")
    );
    assert!(!h.get("config.toml").contains("[self]"));
    // a key of one machine is never written to the shared file
    let (rc, _) = run(&["config", "set", "self.name", "host-x", "--scope", "shared"]);
    assert_eq!(rc, Some(2));
    assert!(!h.get("config.toml").contains("host-x"));
    let (rc, _) = run(&["config", "set", "self.name", "host-x", "--scope", "local"]);
    assert_eq!(rc, Some(0));
    // unset is not refused: it takes out what an older init wrote in the shared file
    std::fs::write(h.dir().join("config.toml"), "[self]\nname = \"old\"\n").expect("write");
    let (rc, _) = run(&["config", "unset", "self.name", "--scope", "shared"]);
    assert_eq!(rc, Some(0));
    assert!(!h.get("config.toml").contains("old"));
    std::fs::remove_file(h.dir().join("local.toml")).expect("rm");
    let (rc, _) = run(&["init", "--detect", "--write"]);
    assert_eq!(rc, Some(3));
    for bad in [
        &["init", "--write"][..],
        &["ls", "--write"],
        &["init", "--detect", "--write", "--config", "/x.json"],
    ] {
        assert_eq!(run(bad).0, Some(2), "{bad:?}");
    }
    // As it is, it is a configuration, with every host off.
    h.put("config.toml", &text);
    h.ok(&["validate"]);
    let hosts: Vec<(String, Value)> = h
        .ok(&["explain", "hosts"])
        .as_array()
        .expect("a list")
        .iter()
        .map(|e| {
            let key = e.get("key").and_then(Value::as_str).expect("key");
            (key.to_owned(), e.get("value").expect("value").clone())
        })
        .collect();
    let off = Value::Bool(false);
    assert_eq!(
        hosts,
        [
            ("hosts.host-b.enabled".to_owned(), off.clone()),
            ("hosts.host-b.ssh".to_owned(), "host-b".into()),
            ("hosts.host-c-example-org.enabled".to_owned(), off.clone()),
            (
                "hosts.host-c-example-org.ssh".to_owned(),
                "host-c.example.org".into()
            ),
            ("hosts.host-d.enabled".to_owned(), off),
            ("hosts.host-d.ssh".to_owned(), "host-d".into()),
        ]
    );
    // And where there is nothing to find.
    std::fs::remove_dir_all(h.0.join(".ssh")).expect("rm");
    let (rc, text) = run(&["init", "--detect"]);
    assert!(rc == Some(0) && !text.contains("hosts."), "{text}");
    for bad in [
        &["init"][..],
        &["init", "x", "--detect"],
        &["ls", "--detect"],
    ] {
        assert_eq!(run(bad).0, Some(2), "{bad:?}");
    }
}

/// English only (2026-12-23): ui.lang still parses, and es or pl still apply, so that no configuration breaks, but nothing offers it: not
/// `config list --all` (the settings popup's list is the same explain), not an unknown key's "known here"; `config get` by its name still
/// tells it. The negative is the registry: the key is there, so the list leaves it out on purpose.
#[test]
fn a_dormant_key_parses_and_is_offered_nowhere() {
    assert!(KEYS.iter().any(|k| k.name == "ui.lang"));
    assert!(
        daneel_core::config::keys::dormant("ui.lang")
            && !daneel_core::config::keys::dormant("ui.motion")
    );
    let h = Home::new("dormant");
    h.put("config.toml", "[ui]\nlang = \"es\"\n");
    let (code, v) = h.run(&["validate"]);
    assert_eq!(code, 0, "{v}");
    let (_, all, _) = cli(&h, &["config", "list", "--all"]);
    assert!(
        all.contains("ui.motion") && all.contains("ui.lang"),
        "{all}"
    );
    // set in the file, it is the person's own line and is told; not set, it is not offered
    h.put("config.toml", "[ui]\nmotion = \"off\"\n");
    let (_, all, _) = cli(&h, &["config", "list", "--all"]);
    assert!(
        all.contains("ui.motion") && !all.contains("ui.lang"),
        "{all}"
    );
    let g = h.ok(&["get", "ui.lang"]);
    assert!(g.to_string().contains("auto"), "{g}");
    h.put("config.toml", "[ui]\nnope = 1\n");
    let (_, v) = h.run(&["validate"]);
    let m = v.to_string();
    assert!(
        m.contains("known here: motion") && !m.contains("lang"),
        "{m}"
    );
}

/// The table in the documentation has every key, and only those.
#[test]
fn the_documented_keys_are_these() {
    let doc = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/configuration.md");
    let doc = std::fs::read_to_string(doc).expect("read");
    let mut documented: Vec<&str> = doc
        .lines()
        .filter_map(|l| l.strip_prefix("| `")?.split_once("` | ").map(|(k, _)| k))
        .collect();
    // a dormant key (ui.lang) is in no doc: nothing offers it
    let mut keys: Vec<&str> = KEYS
        .iter()
        .map(|k| k.name)
        .filter(|k| !daneel_core::config::keys::dormant(k))
        .collect();
    documented.sort_unstable();
    keys.sort_unstable();
    assert_eq!(documented, keys);
    // And they are what the code knows: it says so when it meets another one.
    let h = Home::new("keys");
    let mut tables: Vec<Vec<&str>> = vec![Vec::new()];
    for k in KEYS.iter().map(|k| k.name) {
        let parts: Vec<&str> = k.split('.').collect();
        tables.extend((1..parts.len()).map(|n| parts[..n].to_vec()));
    }
    tables.sort();
    tables.dedup();
    // under hosts and roles a key is a name of its own (a host, a role)
    for t in tables
        .iter()
        .filter(|t| **t != ["hosts"] && **t != ["roles"])
    {
        let mut tree = r#"{"zz":1}"#.to_owned();
        for k in t.iter().rev() {
            tree = format!(r#"{{"{}":{tree}}}"#, k.replace("<name>", "host-a"));
        }
        h.put("config.json", &tree);
        let (_, v) = h.run(&["validate"]);
        let m = v
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str);
        let m = m
            .and_then(|m| m.split_once("known here: "))
            .unwrap_or_else(|| panic!("{v}"))
            .1;
        let mut known: Vec<&str> = m.split(", ").collect();
        known.sort_unstable();
        let mut want: Vec<&str> = KEYS
            .iter()
            .filter(|k| !daneel_core::config::keys::dormant(k.name))
            .map(|k| k.name.split('.').collect::<Vec<_>>())
            .filter(|p| p.starts_with(t))
            .map(|p| p[t.len()])
            .collect();
        want.sort_unstable();
        want.dedup();
        assert_eq!(known, want, "{t:?}");
    }
}

/// What would be read for ever, and what only looks like an option.
#[test]
fn odd_files_and_odd_words() {
    let h = Home::new("odd");
    let daneel = |args: &[&str]| {
        // Not for longer than it can take, and not with all the memory there is.
        let o = Command::new("timeout")
            .args(["10", env!("CARGO_BIN_EXE_daneel")])
            .args(args)
            .env("HOME", &h.0)
            .env("XDG_CONFIG_HOME", h.0.join("c"))
            .output()
            .expect("spawn");
        let text = |b| String::from_utf8(b).expect("utf-8");
        (
            o.status.code().expect("a code"),
            text(o.stdout),
            text(o.stderr),
        )
    };
    let (rc, _, err) = daneel(&["config", "validate", "/dev/zero"]);
    assert!(rc == 1 && err.contains("larger than 256 KB"), "{rc} {err}");
    std::fs::create_dir(h.0.join(".ssh")).expect("mkdir");
    let ssh = h.0.join(".ssh/config");
    let fifo = Command::new("mkfifo").arg(&ssh).status().expect("mkfifo");
    assert!(fifo.success());
    assert_eq!(daneel(&["init", "--detect"]).0, 0);
    std::fs::remove_file(&ssh).expect("rm");
    symlink("/dev/zero", &ssh).expect("link");
    assert_eq!(daneel(&["init", "--detect"]).0, 0);
    // After `--` nothing is an option.
    let (rc, out, err) = daneel(&["config", "set", "log.level", "--", "--json"]);
    assert!(
        rc == 1 && out.is_empty() && err.contains("log.level"),
        "{out} {err}"
    );
    // A line of what was never written is of no use.
    h.put("local.toml", "[poll]\ninterval_ms = 1000\n");
    let (rc, _, at) = h.fails(&["set", "hosts.\"host.dot\".ssh", "x"]);
    assert_eq!((rc, at.as_str()), (1, ""));
}

/// `config get` and `config list` (board 41): the value, its default, where it comes from, its scope and what applies it.
#[test]
fn get_and_list_say_where_a_key_comes_from() {
    let h = Home::new("get");
    let other = h.0.join("nix.json");
    std::fs::write(&other, r#"{"poll":{"interval_ms":3000}}"#).expect("write");
    symlink(&other, h.dir().join("config.json")).expect("symlink");
    h.put("local.toml", "[log]\nlevel = \"debug\"\n");
    let g = h.ok(&["get", "poll.interval_ms"]);
    let s = |k: &str| g.get(k).map(Value::to_string).unwrap_or_default();
    assert_eq!(
        [
            s("value"),
            s("default"),
            s("scope"),
            s("apply"),
            s("managed")
        ],
        ["3000", "2000", "\"shared\"", "\"reload\"", "true"],
        "{g}"
    );
    assert_eq!(s("from"), "[\"config.json\"]", "{g}");
    // not set: the default is the value, from nowhere
    let g = h.ok(&["get", "poll.timeout_ms"]);
    assert_eq!(
        g.get("value").map(Value::to_string).as_deref(),
        Some("5000"),
        "{g}"
    );
    assert_eq!(
        g.get("from").map(Value::to_string).as_deref(),
        Some("[]"),
        "{g}"
    );
    // a table is not one key
    assert_eq!(h.fails(&["get", "poll"]).0, 2);
    assert_eq!(h.fails(&["get", "poll.nope"]).1, "config_invalid");

    let keys = |args: &[&str]| -> Vec<String> {
        let v = h.ok(&[&["list"], args].concat());
        v.as_array()
            .expect("a list")
            .iter()
            .map(|e| {
                e.get("key")
                    .and_then(Value::as_str)
                    .expect("key")
                    .to_owned()
            })
            .collect()
    };
    let all = keys(&[]);
    for k in [
        "poll.interval_ms",
        "poll.timeout_ms",
        "log.level",
        "ssh.program",
    ] {
        assert!(all.iter().any(|a| a == k), "{k} not in {all:?}");
    }
    assert_eq!(
        keys(&["--section", "poll"]),
        ["poll.interval_ms", "poll.timeout_ms"]
    );
    // a key at its default: the default is its value, from "default", as get says (closing audit L5)
    let poll = h.ok(&["list", "--section", "poll"]).to_string();
    assert!(
        poll.contains(r#"{"key":"poll.timeout_ms","value":5000,"from":"default","#),
        "{poll}"
    );
    // in the registry's order, not the alphabet's; keys with nothing to show only with --all
    assert_eq!(keys(&["--changed"]), ["poll.interval_ms", "log.level"]);
    assert!(
        !all.iter().any(|k| k == "self.name" || k == "ssh.config"),
        "{all:?}"
    );
    assert!(keys(&["--all"]).iter().any(|k| k == "self.name"));
    let one = h.ok(&["list", "--section", "log"]);
    let row = &one.as_array().expect("a list")[0];
    assert_eq!(
        row.get("from").and_then(Value::as_str),
        Some("local.toml"),
        "{one}"
    );
    assert_eq!(
        row.get("scope").and_then(Value::as_str),
        Some("machine"),
        "{one}"
    );
}

/// `config set --scope` (board 41): shared is config.toml, machine its `[machine.<self.name>]` table, local local.toml; a file somebody else
/// writes is never written, and neither is a config.toml beside a config.json (the configuration would no longer load).
#[test]
fn set_in_the_file_of_a_scope() {
    let h = Home::new("scope");
    h.put("local.toml", "self.name = \"host-a\"\n");
    h.ok(&["set", "poll.interval_ms", "3000", "--scope", "shared"]);
    assert_eq!(h.get("config.toml"), "[poll]\ninterval_ms = 3000\n");
    h.ok(&["set", "poll.timeout_ms", "4000", "--scope", "machine"]);
    assert!(
        h.get("config.toml")
            .contains("[machine.host-a.poll]\ntimeout_ms = 4000\n"),
        "{}",
        h.get("config.toml")
    );
    assert_eq!(h.explain("poll.timeout_ms").0.to_string(), "4000");
    h.ok(&["set", "log.level", "debug", "--scope", "local"]);
    assert!(h.get("local.toml").contains("[log]\nlevel = \"debug\""));
    // what the default is also when no scope is given: local.toml, as before
    h.ok(&["set", "log.level", "warn"]);
    assert!(h.get("local.toml").contains("level = \"warn\""));
    h.ok(&["unset", "poll.interval_ms", "--scope", "shared"]);
    assert!(!h.get("config.toml").contains("interval_ms"));
    assert_eq!(
        h.run(&["set", "poll.interval_ms", "1", "--scope", "everywhere"])
            .0,
        2
    );
    assert_eq!(
        h.run(&["get", "poll.interval_ms", "--scope", "shared"]).0,
        2
    );

    // machine without self.name: said, nothing written
    let n = Home::new("scope-none");
    n.put("config.toml", "[poll]\n");
    let before = n.files();
    assert_eq!(
        n.fails(&["set", "poll.timeout_ms", "4000", "--scope", "machine"])
            .1,
        "config_invalid"
    );
    assert_eq!(n.get("config.toml"), "[poll]\n");
    assert_eq!(n.files(), before);

    // config.json there: a config.toml beside it would make two; a person decides
    let j = Home::new("scope-json");
    j.put("config.json", "{}");
    let before = j.files();
    let (rc, code, _) = j.fails(&["set", "poll.interval_ms", "3000", "--scope", "shared"]);
    assert_eq!((rc, code.as_str()), (3, "managed_file"));
    assert_eq!(j.files(), before);
    j.ok(&["set", "poll.interval_ms", "3000", "--scope", "local"]);

    // a linked config.toml is somebody else's
    let l = Home::new("scope-link");
    let other = l.0.join("theirs.toml");
    std::fs::write(&other, "[poll]\ninterval_ms = 2500\n").expect("write");
    symlink(&other, l.dir().join("config.toml")).expect("symlink");
    for scope in ["shared", "machine"] {
        let (rc, code, _) = l.fails(&["set", "poll.interval_ms", "3000", "--scope", scope]);
        assert_eq!((rc, code.as_str()), (3, "managed_file"), "{scope}");
    }
    assert_eq!(
        std::fs::read_to_string(&other).expect("read"),
        "[poll]\ninterval_ms = 2500\n"
    );
}

/// Board 38: `daneel keys check` is green on a preset; an own key on another's letter warns of it and of the action left with none, and
/// stays green (the panel works).
#[test]
fn keys_check_says_what_moved() {
    let a = Home::new("keys-check");
    let run = |a: &Home| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(["keys", "check"])
            .env_clear()
            .env("HOME", &a.0)
            .env("XDG_CONFIG_HOME", a.0.join("c"))
            .output()
            .expect("spawn");
        (o.status.code(), String::from_utf8(o.stdout).expect("utf-8"))
    };
    a.put("config.toml", "[panel]\npreset = \"vim\"\n");
    let (rc, text) = run(&a);
    assert_eq!(rc, Some(0));
    assert!(!text.contains('⚠'), "{text}");
    a.put("config.toml", "[panel.keys]\nopen = \"x\"\n");
    let (rc, text) = run(&a);
    assert_eq!(rc, Some(0));
    assert!(text.contains("⚠ no key: seen\n"), "{text}");
    assert!(
        text.contains("⚠ x is seen's in the letter table, open's here\n"),
        "{text}"
    );
}

/// keys.prefix.*: `config validate` and `config set` refuse a bad value and name the key; `keys check` names an action whose key was taken.
#[test]
fn a_bad_prefix_key_is_refused() {
    let a = Home::new("prefix-keys");
    let run = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(args)
            .env_clear()
            .env("HOME", &a.0)
            .env("XDG_CONFIG_HOME", a.0.join("c"))
            .output()
            .expect("spawn");
        let err = String::from_utf8(o.stderr).expect("utf-8");
        (
            o.status.code(),
            String::from_utf8(o.stdout).expect("utf-8") + &err,
        )
    };
    a.put("config.toml", "[keys.prefix]\npanel = \"#\"\n");
    let (rc, text) = run(&["config", "validate"]);
    assert_eq!(rc, Some(1), "{text}");
    assert!(
        text.contains("keys.prefix.panel") && text.contains("\"#\": tmux gives this sign"),
        "{text}"
    );
    a.put("config.toml", "[keys.prefix]\npanel = \"a\"\n");
    assert_eq!(run(&["config", "validate"]).0, Some(0));
    let (rc, text) = run(&["keys", "check"]);
    assert_eq!(rc, Some(0));
    assert!(text.contains("⚠ no key: next\n"), "{text}");
    for bad in [";", ",", "`", "Foo", "C-i", "C-[", "S-g", "F13", ""] {
        let (rc, text) = run(&["config", "set", "keys.prefix.back", bad]);
        assert_eq!(rc, Some(1), "{bad:?}: {text}");
        assert!(text.contains("keys.prefix.back"), "{bad:?}: {text}");
    }
    let (rc, text) = run(&["config", "set", "keys.prefix.back", "a"]);
    assert_eq!(rc, Some(1), "{text}");
    assert!(
        text.contains("a is also the key of keys.prefix.panel"),
        "{text}"
    );
    // a digit and a bracket stay text
    for good in ["7", "[", "none", "C-M-F12"] {
        let (rc, text) = run(&["config", "set", "keys.prefix.back", good]);
        assert_eq!(rc, Some(0), "{good}: {text}");
        let (_, got) = run(&["config", "get", "keys.prefix.back"]);
        assert!(got.contains(good), "{good}: {got}");
    }
}

/// peek.keys.stop: a key as keys.prefix.* takes it and one the agent takes as Peek's stop key; Esc and its other names (Esc reaches the agent),
/// a sign tmux gives a meaning, and a value made to end a command are refused, naming the key; `none` and a prefix are kept.
#[test]
fn a_bad_peek_stop_key_is_refused() {
    let a = Home::new("peek-stop");
    let run = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(args)
            .env_clear()
            .env("HOME", &a.0)
            .env("XDG_CONFIG_HOME", a.0.join("c"))
            .output()
            .expect("spawn");
        let err = String::from_utf8(o.stderr).expect("utf-8");
        (
            o.status.code(),
            String::from_utf8(o.stdout).expect("utf-8") + &err,
        )
    };
    a.put("config.toml", "[peek.keys]\nstop = \"C-b;kill-server\"\n");
    let (rc, text) = run(&["config", "validate"]);
    assert_eq!(rc, Some(1), "{text}");
    assert!(text.contains("peek.keys.stop"), "{text}");
    a.put("config.toml", "");
    for bad in ["Esc", "C-[", "`", ";", "Foo", ""] {
        let (rc, text) = run(&["config", "set", "peek.keys.stop", bad]);
        assert_eq!(rc, Some(1), "{bad:?}: {text}");
        assert!(text.contains("peek.keys.stop"), "{bad:?}: {text}");
    }
    for good in ["C-a", "C-]", "none", "M-F12"] {
        let (rc, text) = run(&["config", "set", "peek.keys.stop", good]);
        assert_eq!(rc, Some(0), "{good}: {text}");
        let (_, got) = run(&["config", "get", "peek.keys.stop"]);
        assert!(got.contains(good), "{good}: {got}");
    }
}

/// Board 39: `daneel theme check` is green on a preset and says how many tokens are own; a low token is a line each, and rc stays 0.
#[test]
fn theme_check_says_what_is_low() {
    let a = Home::new("theme-check");
    let run = |a: &Home, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(["theme", "check"])
            .args(args)
            .env_clear()
            .env("HOME", &a.0)
            .env("XDG_CONFIG_HOME", a.0.join("c"))
            .output()
            .expect("spawn");
        (o.status.code(), String::from_utf8(o.stdout).expect("utf-8"))
    };
    a.put("config.toml", "[theme.tokens]\nactive = \"#ffffff\"\n");
    let (rc, text) = run(&a, &[]);
    assert_eq!(rc, Some(0));
    assert_eq!(
        text,
        "✓ every ink is 4.5 or more on its grounds (dark, 1 own token)\n"
    );
    a.put("config.toml", "[theme]\nname = \"light\"\n");
    let (_, text) = run(&a, &[]);
    assert_eq!(
        text,
        "✓ every ink is 4.5 or more on its grounds (light, 0 own tokens)\n"
    );
    a.put("config.toml", "[theme.tokens]\ndim = \"#6b7487\"\n");
    let (rc, text) = run(&a, &[]);
    assert_eq!(rc, Some(0));
    assert!(
        text.contains("⚠ dim on status is 3.4, under 4.5 (theme.tokens.dim)\n"),
        "{text}"
    );
    assert!(
        text.contains("⚠ dim on selected is 2.7, under 4.5 (theme.tokens.dim)\n"),
        "{text}"
    );
    assert!(!text.contains('✓'), "{text}");
    let (rc, text) = run(&a, &["--json"]);
    assert_eq!(rc, Some(0));
    let v = parse(&text).expect("json");
    let data = v.get("data").expect("data");
    assert_eq!(data.get("name").and_then(Value::as_str), Some("dark"));
    assert_eq!(
        data.get("own").and_then(Value::as_array).map(<[_]>::len),
        Some(1)
    );
    assert!(
        data.get("low")
            .and_then(Value::as_array)
            .is_some_and(|l| l.len() >= 3)
    );
    // refuse: the configuration is an error, and so is the check
    a.put(
        "config.toml",
        "[theme]\ncontrast = \"refuse\"\n[theme.tokens]\ndim = \"#6b7487\"\n",
    );
    let (rc, _) = run(&a, &[]);
    assert_ne!(rc, Some(0));
}

/// Board 38: `--section keys` is the settings popup's Keys section, panel.preset and panel.keys, and nothing else.
#[test]
fn export_of_the_keys_section() {
    let a = Home::new("export-keys");
    a.put("config.toml", "[panel]\npreset = \"vim\"\npreview_lines = 3\n[panel.keys]\nopen = \"o\"\n[log]\nlevel = \"debug\"\n");
    let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
        .args(["config", "export", "--section", "keys"])
        .env_clear()
        .env("HOME", &a.0)
        .env("XDG_CONFIG_HOME", a.0.join("c"))
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(0));
    let text = String::from_utf8(o.stdout).expect("utf-8");
    assert!(text.starts_with("# daneel keys · exported from "), "{text}");
    assert!(
        !text.contains("level") && !text.contains("preview"),
        "{text}"
    );
    assert!(
        text.ends_with("[panel]\npreset = \"vim\"\n\n[panel.keys]\nopen = \"o\"\n"),
        "{text}"
    );
}

/// `config export` and `config import` (board 41): what one machine sets goes to another in one checked change, all of it or nothing.
#[test]
fn export_and_import_carry_the_settings() {
    let a = Home::new("export");
    a.put("config.toml", "[poll]\ninterval_ms = 3000\n[machine.host-a.poll]\ntimeout_ms = 4000\n[hosts.host-b]\nssh = \"b\"\n")
        .put("local.toml", "self.name = \"host-a\"\n[ssh]\nidentity = \"/k/id\"\nprogram = \"ssh2\"\n");
    let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
        .args(["config", "export", "--section", "poll"])
        .env_clear()
        .env("HOME", &a.0)
        .env("XDG_CONFIG_HOME", a.0.join("c"))
        .output()
        .expect("spawn");
    let text = String::from_utf8(o.stdout).expect("utf-8");
    assert_eq!(
        text,
        "# daneel poll · exported from host-a · import with daneel config import\n[poll]\ninterval_ms = 3000\ntimeout_ms = 4000\n"
    );
    // a machine's own keys stay there; shared and machine keys go
    let all = a.ok(&["export"]).to_string();
    assert!(
        !all.contains("identity") && !all.contains("\"self\""),
        "{all}"
    );
    assert!(
        all.contains("\"program\":\"ssh2\"") && all.contains("\"ssh\":\"b\""),
        "{all}"
    );

    let b = Home::new("import");
    b.put("config.toml", "[poll]\ninterval_ms = 3000\n")
        .put("p.toml", &text);
    let file = b.dir().join("p.toml");
    let file = file.to_str().expect("utf-8");
    let before = b.files();
    let d = b.ok(&["import", file, "--dry-run"]);
    assert_eq!(b.files(), before);
    let keys = d.get("keys").expect("keys").to_string();
    assert_eq!(
        keys,
        r#"[{"key":"poll.interval_ms","from":3000,"to":3000},{"key":"poll.timeout_ms","from":5000,"to":4000}]"#,
        "{d}"
    );
    b.ok(&["import", file]);
    assert_eq!(
        b.get("local.toml"),
        "[poll]\ninterval_ms = 3000\ntimeout_ms = 4000\n"
    );
    assert_eq!(b.explain("poll.timeout_ms").0.to_string(), "4000");
    // again: nothing changes
    let d = b.ok(&["import", file]);
    assert_eq!(
        d.get("keys").map(Value::to_string).as_deref(),
        Some("[]"),
        "{d}"
    );
    b.ok(&["import", file, "--scope", "shared"]);
    assert!(b.get("config.toml").contains("timeout_ms = 4000"));

    // A host with nothing set is carried too, and an empty table never empties one that has keys (closing audit M1).
    a.put("config.d/hosts.toml", "[hosts.host-d]\n");
    let all = a.ok(&["export"]).to_string();
    assert!(all.contains("\"host-d\":{}"), "{all}");
    b.put("hosts.toml", "[hosts.host-d]\n[hosts.host-b]\n");
    b.put(
        "config.toml",
        "[poll]\ninterval_ms = 3000\ntimeout_ms = 4000\n[hosts.host-b]\nssh = \"b\"\n",
    );
    let hosts = b.dir().join("hosts.toml");
    b.ok(&[
        "import",
        hosts.to_str().expect("utf-8"),
        "--scope",
        "shared",
    ]);
    let c = b.get("config.toml");
    assert!(c.contains("host-d") && c.contains("ssh = \"b\""), "{c}");
    assert_eq!(b.explain("hosts.host-b.ssh").0.to_string(), "\"b\"");

    // one wrong key: none of them; a null, a machine table: said, nothing written
    b.put(
        "bad.json",
        r#"{"log":{"level":"debug"},"poll":{"interval_ms":1}}"#,
    )
    .put("null.json", r#"{"log":{"level":null}}"#)
    .put("machine.toml", "[machine.host-a.log]\nlevel = \"debug\"\n");
    let before = (b.get("local.toml"), b.get("config.toml"));
    let at = |n: &str| b.dir().join(n).to_string_lossy().into_owned();
    assert_eq!(b.fails(&["import", &at("bad.json")]).1, "config_invalid");
    assert_eq!(b.fails(&["import", &at("null.json")]).1, "config_invalid");
    assert_eq!(b.fails(&["import", &at("machine.toml")]).0, 2);
    assert_eq!((b.get("local.toml"), b.get("config.toml")), before);
}

/// What a change says (board 41): the file, by its name, and when it shows: at the next open for what a popup reads, otherwise what the service
/// runs until it reads the files again (no service here).
#[test]
fn a_change_says_when_it_shows() {
    let h = Home::new("shows");
    h.put("config.toml", "[hosts.host-a]\n");
    let say = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .arg("config")
            .args(args)
            .env_clear()
            .env("HOME", &h.0)
            .env("XDG_CONFIG_HOME", h.0.join("c"))
            .output()
            .expect("spawn");
        String::from_utf8(o.stdout).expect("utf-8")
    };
    assert_eq!(
        say(&["set", "panel.preview_lines", "3"]),
        "local.toml changed · it shows at the next open\n"
    );
    let t = say(&["set", "poll.interval_ms", "3000"]);
    assert!(
        t.starts_with("local.toml changed · no service runs") && t.contains("daneel client reload"),
        "{t}"
    );
    assert_eq!(
        say(&["set", "poll.interval_ms", "3000"]),
        "local.toml says so already\n"
    );
    // A file that a later one overrides: it says which, and that nothing changes here (closing audit L3).
    let t = say(&["set", "poll.interval_ms", "4000", "--scope", "shared"]);
    assert_eq!(
        t,
        "config.toml changed · local.toml goes before it: nothing changes on this machine\n"
    );
    // Options that belong to another command are refused (closing audit L4).
    for bad in [
        &["get", "poll.interval_ms", "--all"][..],
        &["validate", "--section", "poll"],
        &["export", "--changed"],
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .arg("config")
            .args(bad)
            .env_clear()
            .env("HOME", &h.0)
            .env("XDG_CONFIG_HOME", h.0.join("c"))
            .output()
            .expect("spawn");
        assert_eq!(o.status.code(), Some(2), "{bad:?}");
    }
    // explain of one key says what it is and may be, its scope and what applies it; of a table, only the keys
    let one = say(&["explain", "poll.interval_ms"]);
    assert!(
        one.ends_with(
            "\n  how often the hosts are asked · 500 to 3600000 · scope shared · apply reload\n"
        ),
        "{one}"
    );
    assert!(!say(&["explain", "poll"]).contains("scope"));
    // a size says its form and range
    let size = say(&["explain", "panel.size"]);
    assert!(
        size.contains(" · W%xH%, each 30 to 100 · scope machine · apply reload\n"),
        "{size}"
    );
}

/// Hand check: `config set panel.keys.X KEY` took a key from another action without a word.
#[test]
fn set_of_a_key_another_action_holds_warns_and_still_writes() {
    let h = Home::new("keytakes");
    h.put("local.toml", "self.name = 'host-a'\n");
    let bin = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(args)
            .env_clear()
            .env("HOME", &h.0)
            .env("XDG_CONFIG_HOME", h.0.join("c"))
            .output()
            .expect("spawn")
    };
    // x is `seen`'s only key in the default preset
    let o = bin(&["config", "set", "panel.keys.open", "x"]);
    assert_eq!(o.status.code(), Some(0));
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(err.contains("takes it from seen"), "{err}");
    assert!(err.contains("seen is left with no key"), "{err}");
    assert!(h.get("local.toml").contains("open = \"x\""));
    // a free key: no warning (not p since by_project holds it)
    let o = bin(&["config", "set", "panel.keys.up", "d"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(String::from_utf8(o.stderr).unwrap(), "");
    let o = bin(&["--json", "config", "set", "panel.keys.down", "z"]);
    assert_eq!(o.status.code(), Some(0));
    let v = parse(String::from_utf8(o.stdout).unwrap().trim_end()).unwrap();
    let w = v
        .get("data")
        .and_then(|d| d.get("warnings"))
        .expect("warnings");
    let w: Vec<&str> = w
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        w.iter().any(|t| t.contains("takes it from snooze")),
        "{w:?}"
    );
    let o = bin(&["--json", "config", "set", "panel.keys.page_up", "q"]);
    let v = parse(String::from_utf8(o.stdout).unwrap().trim_end()).unwrap();
    assert!(
        v.get("data")
            .and_then(|d| d.get("warnings"))
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|t| t
                .as_str()
                .is_some_and(|t| t.contains("takes it from close")))),
        "{v}"
    );
}

/// Hand check: `daneel open HOST ID %0` refused "PANE is a number"; tmux writes a pane id with a leading %.
#[test]
fn a_pane_may_be_written_as_tmux_writes_it() {
    let h = Home::new("panepct");
    h.put("local.toml", "self.name = 'host-a'\n").put(
        "config.toml",
        "[hosts.host-b]\nssh = 'host-b'\nenabled = false\n",
    );
    let words = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(args)
            .env_clear()
            .env("HOME", &h.0)
            .env("XDG_CONFIG_HOME", h.0.join("c"))
            .output()
            .expect("spawn");
        String::from_utf8(o.stderr).unwrap()
    };
    for verb in ["open", "export", "snooze", "unsnooze"] {
        assert!(
            words(&[verb, "host-b", "1-2", "x0"]).contains("PANE is a number"),
            "{verb}"
        );
        assert!(
            words(&[verb, "host-b", "1-2", "%"]).contains("PANE is a number"),
            "{verb}"
        );
        let said = words(&[verb, "host-b", "1-2", "%0"]);
        assert!(!said.contains("PANE is a number"), "{verb}: {said}");
    }
}

/// Hand check: a Host whose HostName is a loopback address is left out as this machine and never names it; no name is looked up (documentation addresses only).
#[test]
fn init_detect_leaves_out_a_host_that_resolves_to_this_machine() {
    let h = Home::new("detectme");
    std::fs::create_dir(h.0.join(".ssh")).expect("mkdir");
    // the repository holds no address literals: the address is made here
    let me = std::net::Ipv4Addr::LOCALHOST;
    let doc = std::net::Ipv4Addr::new(192, 0, 2, 7);
    std::fs::write(
        h.0.join(".ssh/config"),
        format!(
            "Host web\n  HostName {doc}\nHost localhost-alias\n  HostName {me}\nHost localhost-alias-unlock\n  HostName {me}\n"
        ),
    )
    .expect("write");
    let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
        .args(["--json", "init", "--detect"])
        .env_clear()
        .env("HOME", &h.0)
        .env("XDG_CONFIG_HOME", h.0.join("c"))
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(0));
    let v = parse(String::from_utf8(o.stdout).unwrap().trim_end()).unwrap();
    let d = v.get("data").expect("data");
    let left: Vec<(&str, &str)> = d
        .get("left_out")
        .and_then(Value::as_array)
        .expect("left_out")
        .iter()
        .map(|e| {
            (
                e.get("name").and_then(Value::as_str).unwrap(),
                e.get("why").and_then(Value::as_str).unwrap(),
            )
        })
        .collect();
    assert_eq!(
        left,
        [
            ("localhost-alias", "this machine"),
            ("localhost-alias-unlock", "this machine")
        ]
    );
    let me = d.get("self").and_then(Value::as_str).expect("self");
    assert!(
        left.iter().all(|(n, _)| *n != me),
        "a loopback alias never names the machine: {d}"
    );
    let hosts = d.get("hosts").and_then(Value::as_array).expect("hosts");
    assert_eq!(hosts.len(), 1, "{d}");
}

/// Hand check (hc3): the unlock aliases of this machine have addresses that are not up, so only their name (or their HostKeyAlias) says whose they are.
#[test]
fn init_detect_leaves_out_this_machines_aliases_by_name() {
    let h = Home::new("detectname");
    std::fs::create_dir(h.0.join(".ssh")).expect("mkdir");
    // gethostname, as daneel reads it: the Nix sandbox has no hostname program
    let full = daneel_sys::hostname();
    let me = full.trim().split('.').next().unwrap().to_owned();
    let doc = std::net::Ipv4Addr::new(192, 0, 2, 7);
    std::fs::write(
        h.0.join(".ssh/config"),
        format!(
            "Host web\n  HostName {doc}\nHost {me}-unlock\n  HostName {doc}\n  Port 2222\nHost odd\n  HostName {doc}\n  HostKeyAlias {me}-initrd\n"
        ),
    )
    .expect("write");
    let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
        .args(["--json", "init", "--detect"])
        .env_clear()
        .env("HOME", &h.0)
        .env("XDG_CONFIG_HOME", h.0.join("c"))
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(0));
    let v = parse(String::from_utf8(o.stdout).unwrap().trim_end()).unwrap();
    let d = v.get("data").expect("data");
    let left: Vec<(String, String)> = d
        .get("left_out")
        .and_then(Value::as_array)
        .expect("left_out")
        .iter()
        .map(|e| {
            (
                e.get("name").and_then(Value::as_str).unwrap().to_owned(),
                e.get("why").and_then(Value::as_str).unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        left,
        [
            (format!("{me}-unlock"), "this machine, by name".to_owned()),
            ("odd".to_owned(), "this machine, by name".to_owned())
        ]
    );
    let hosts = d.get("hosts").and_then(Value::as_array).expect("hosts");
    assert_eq!(hosts.len(), 1, "{d}");
}

/// Audit: warnings come from what is in effect after the write; TOML reads the list; unset warns; --json keeps them out of stderr.
#[test]
fn key_warnings_follow_the_effect_not_the_scope() {
    let h = Home::new("keyfx");
    h.put("local.toml", "self.name = 'host-a'\n");
    let bin = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(args)
            .env_clear()
            .env("HOME", &h.0)
            .env("XDG_CONFIG_HOME", h.0.join("c"))
            .output()
            .expect("spawn");
        assert_eq!(o.status.code(), Some(0), "{args:?}");
        (
            String::from_utf8(o.stdout).unwrap(),
            String::from_utf8(o.stderr).unwrap(),
        )
    };
    // a single-quoted list, which only TOML reads
    let (_, err) = bin(&["config", "set", "panel.keys.open", "['x', 'y']"]);
    assert!(err.contains("takes it from seen"), "{err}");
    // under --json: in data.warnings, not on stderr
    let (out, err) = bin(&["--json", "config", "set", "panel.keys.down", "z"]);
    assert_eq!(err, "");
    assert!(out.contains("takes it from snooze"), "{out}");
    // a layer above the one written: nothing changes, so nothing is said
    let (_, err) = bin(&["config", "set", "panel.keys.up", "d"]);
    assert_eq!(err, "");
    let (_, err) = bin(&["config", "set", "panel.keys.up", "q", "--scope", "shared"]);
    assert_eq!(err, "", "local.toml's p wins over config.toml's q");
    // unset: open goes back to Enter, which down holds now, and is left with nothing
    bin(&["config", "set", "panel.keys.open", "o"]);
    bin(&["config", "set", "panel.keys.down", "Enter"]);
    let (_, err) = bin(&["config", "unset", "panel.keys.open"]);
    assert!(err.contains("open is left with no key"), "{err}");
}

/// `daneel …` in a home of its own: how it ended, stdout and stderr.
fn cli(h: &Home, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
        .args(args)
        .env_clear()
        .env("HOME", &h.0)
        .env("XDG_CONFIG_HOME", h.0.join("c"))
        .env("PATH", std::env::var_os("PATH").expect("PATH"))
        .output()
        .expect("spawn");
    (
        o.status.code().expect("a code"),
        String::from_utf8(o.stdout).expect("utf-8"),
        String::from_utf8(o.stderr).expect("utf-8"),
    )
}

/// Board 42: every host block says its ssh name; a name left out says why, in the board's words; the markers say what each part is for;
/// the included files are named in --json.
#[test]
fn init_detect_names_each_part_and_each_left_out_name() {
    let h = Home::new("initwords");
    std::fs::create_dir(h.0.join(".ssh")).expect("mkdir");
    let me = daneel_sys::hostname();
    let me = me.trim().split('.').next().unwrap().to_owned();
    let doc = std::net::Ipv4Addr::new(192, 0, 2, 7);
    std::fs::write(
        h.0.join(".ssh/config"),
        format!(
            "Include ~/.ssh/work.conf\nHost laptop\n  HostName {doc}\nHost git.example.org\n  HostName git.example.org\n  User git\nHost {me}-unlock\n  HostName {doc}\n  Port 2222\n"
        ),
    )
    .expect("write");
    let (rc, text, _) = cli(&h, &["init", "--detect"]);
    assert_eq!(rc, 0);
    for want in [
        "# → local.toml: this machine only, never synced\n",
        "# → config.toml: shared settings\n",
        "[hosts.laptop]\nssh = \"laptop\"\nenabled = false\n",
        "# Not a name for another host here: \"git.example.org\"\n",
        &format!("# This machine: {me}-unlock\n"),
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
    assert!(!text.contains("left out:"), "{text}");
    let (_, json, _) = cli(&h, &["--json", "init", "--detect"]);
    assert!(
        json.contains(r#""not_read_files":["~/.ssh/work.conf"]"#),
        "{json}"
    );
}

/// Board 42: `--write` says each file it wrote and what is in it; over a file that is there it says `file_exists` and exits 3.
#[test]
fn init_write_says_each_file_and_file_exists() {
    let h = Home::new("initwrite");
    std::fs::create_dir(h.0.join(".ssh")).expect("mkdir");
    std::fs::write(h.0.join(".ssh/config"), "Host laptop\nHost server\n").expect("write");
    let (rc, said, _) = cli(&h, &["init", "--detect", "--write"]);
    assert_eq!(rc, 0, "{said}");
    assert_eq!(
        said,
        "wrote ~/c/daneel/config.toml · 2 hosts, both off · shared\nwrote ~/c/daneel/local.toml · [self] name · never synced\nnext: daneel config set hosts.laptop.enabled true --scope shared · then daneel doctor\n"
    );
    // the preset is not pinned: a `config set panel.preset … --scope shared` has to reach this machine
    assert!(!h.get("local.toml").contains("[panel]") && !h.get("local.toml").contains("preset"));
    let (rc, _, err) = cli(
        &h,
        &["config", "set", "panel.preset", "vim", "--scope", "shared"],
    );
    assert_eq!(rc, 0, "{err}");
    assert_eq!(h.explain("panel.preset").0, Value::from("vim"));
    let (rc, out, err) = cli(&h, &["init", "--detect", "--write"]);
    assert_eq!((rc, out.as_str()), (3, ""));
    assert!(
        err.starts_with("daneel: file_exists ") && err.contains("is already there"),
        "{err}"
    );
}

/// The inbox runs only under an inbox folder of at most 1024 bytes (the materials line a paste ends with is bounded by it): validate says
/// so when inbox.url is set, and only then.
#[test]
fn validate_refuses_an_inbox_folder_too_long() {
    if !cfg!(feature = "client") {
        return;
    }
    let h = Home::new("inboxfolder");
    let validate = |state: &str| {
        let o = Command::new(env!("CARGO_BIN_EXE_daneel"))
            .args(["config", "validate"])
            .env_clear()
            .env("HOME", &h.0)
            .env("XDG_CONFIG_HOME", h.0.join("c"))
            .env("XDG_STATE_HOME", state)
            .env("PATH", std::env::var_os("PATH").expect("PATH"))
            .output()
            .expect("spawn");
        (
            o.status.code().expect("a code"),
            String::from_utf8(o.stderr).expect("utf-8"),
        )
    };
    // "/" + 1010 + "/daneel/inbox" (13) = 1024 bytes, the most, then one over
    let (fits, over) = (
        format!("/{}", "s".repeat(1010)),
        format!("/{}", "s".repeat(1011)),
    );
    h.put("config.toml", "[hosts.host-a]\n[self]\nname = \"host-a\"\n");
    assert_eq!(validate(&over).0, 0, "no inbox: no folder of its own");
    h.put(
        "config.toml",
        "[hosts.host-a]\n[self]\nname = \"host-a\"\n[inbox]\nurl = \"https://inbox.example.org\"\ntoken_file = \"/run/t\"\n",
    );
    assert_eq!(validate(&fits).0, 0);
    let (rc, err) = validate("/srv/a\nb");
    assert!(
        rc == 1 && err.contains("not one line of plain UTF-8"),
        "{err}"
    );
    let (rc, err) = validate(&over);
    assert_eq!(rc, 1, "{err}");
    assert!(
        err.starts_with("daneel: inbox.url: the inbox folder /")
            && err.contains("1025 bytes, over 1024"),
        "{err}"
    );
}

/// Board 41: a refused value says its code, the key and why, and that nothing was written; and the range reads as the board's.
#[test]
fn a_refused_change_says_config_invalid_and_nothing_written() {
    let h = Home::new("invalidword");
    let (rc, out, err) = cli(&h, &["config", "set", "bar.ctx.warn_pct", "120"]);
    assert_eq!((rc, out.as_str()), (1, ""));
    assert_eq!(
        err,
        "daneel: config_invalid bar.ctx.warn_pct: must be 50 to 99 · nothing written\n"
    );
    assert!(!h.dir().join("local.toml").exists());
    // validate is no change: no claim about what was written
    h.put("local.toml", "[bar.ctx]\nwarn_pct = 120\n");
    let (_, _, err) = cli(&h, &["config", "validate"]);
    assert!(!err.contains("nothing written"), "{err}");
}

/// Board 41: explain names the file without its directory, with the line, and what the default was; a list says how many keys it leaves out.
#[test]
fn explain_and_list_follow_the_board() {
    let h = Home::new("explainboard");
    h.put("config.toml", "# c\n[bar]\nrows_max = 3\n");
    let (rc, out, _) = cli(&h, &["config", "explain", "bar.rows_max"]);
    assert_eq!(rc, 0);
    assert!(
        out.starts_with("bar.rows_max = 3  config.toml:3 (not default 4)\n"),
        "{out}"
    );
    // set to what the default is: not "not default"; in explain and in get
    h.put("config.toml", "# c\n[bar]\nrows_max = 4\n");
    for args in [
        ["config", "explain", "bar.rows_max"],
        ["config", "get", "bar.rows_max"],
    ] {
        let (rc, out, _) = cli(&h, &args);
        assert_eq!(rc, 0);
        assert!(
            out.starts_with("bar.rows_max = 4") && !out.contains("not default"),
            "{args:?}: {out}"
        );
    }
    h.put("config.toml", "# c\n[bar]\nrows_max = 3\n");
    let (_, out, _) = cli(&h, &["config", "list"]);
    let last = out.lines().last().unwrap_or("");
    assert!(
        last.starts_with("… ")
            && last.ends_with(" more · --all lists every key there is, set or not"),
        "{out}"
    );
    let (_, all, _) = cli(&h, &["config", "list", "--all"]);
    assert!(!all.contains(" more · --all"), "{all}");
    // a section with nothing left out says nothing of it
    let (_, bar, _) = cli(&h, &["config", "list", "--section", "bar"]);
    assert!(!bar.contains(" more · --all"), "{bar}");
}

/// Board 41: a linked file is named without its directory, the fix is the person's, and the other way is lined up under it; exit 3.
#[test]
fn a_linked_file_says_fix_a_person() {
    let h = Home::new("linkedfix");
    symlink(
        "/nix/store/x-daneel-config.json",
        h.dir().join("config.json"),
    )
    .expect("symlink");
    h.put("local.toml", "[self]\nname = \"desk\"\n");
    let (rc, out, err) = cli(
        &h,
        &["config", "set", "away.show_s", "12", "--scope", "machine"],
    );
    assert_eq!((rc, out.as_str()), (3, ""));
    assert_eq!(
        err,
        "daneel: config.json is a link: Home Manager writes it\nfix (a person): programs.daneel.settings.machine.<self.name>.away.show_s = 12;\n         or here: daneel config set away.show_s 12 --scope local\n"
    );
}

/// Board 41: the export's first line names this machine, by its self name or else by its hostname.
#[test]
fn an_export_names_this_machine() {
    let h = Home::new("exportname");
    h.put("local.toml", "[log]\nlevel = \"debug\"\n");
    let full = daneel_sys::hostname();
    let me = full.trim().split('.').next().unwrap().to_owned();
    let (rc, out, err) = cli(&h, &["config", "export", "--section", "keys"]);
    assert_eq!(rc, 0, "{err}");
    assert_eq!(
        out.lines().next(),
        Some(
            format!("# daneel keys · exported from {me} · import with daneel config import")
                .as_str()
        ),
        "{out}"
    );
}

/// Board 41: an import of keys says how they were checked.
#[test]
fn an_import_of_keys_says_how_it_was_checked() {
    let h = Home::new("importkeys");
    h.put("local.toml", "[log]\nlevel = \"debug\"\n");
    let file = h.0.join("keys.toml");
    std::fs::write(
        &file,
        "[panel]\npreset = \"vim\"\n[panel.keys]\nopen = \"o\"\n",
    )
    .expect("write");
    let (rc, out, err) = cli(
        &h,
        &["config", "import", file.to_str().unwrap(), "--dry-run"],
    );
    assert_eq!(rc, 0, "{err}");
    assert!(
        out.starts_with("local.toml would change 2 keys:\n")
            && out.ends_with("checked like keys pressed in daneel settings › keys\n"),
        "{out}"
    );
}

/// What `list-keys -T prefix` names after one `bind-key -T prefix WORD`.
fn listed(s: &Server, word: &str) -> String {
    s.ok(&["unbind-key", "-a", "-T", "prefix"]);
    s.ok(&["bind-key", "-T", "prefix", word, "display-message", "x"]);
    // -u: with no LANG or LC_* (a build sandbox) list-keys prints a key outside ASCII as `_` (3.8a, measured)
    let line = s.ok(&["-u", "list-keys", "-T", "prefix"]);
    assert_eq!(line.lines().count(), 1, "{word}: {line}");
    line.split_whitespace().nth(3).expect("a key").to_owned()
}

/// keys.prefix.*: the word `tmux_key` gives for every allowed form is the one tmux lists for it, so what is bound can be found again.
#[test]
fn prefix_key_words_are_the_ones_tmux_lists() {
    use daneel_core::keymap::tmux_key;
    if !tmux_present() {
        return;
    }
    let s = Server::start("prefix-words");
    s.ok(&["new-session", "-d", "-s", "p", "cat"]);
    let mut n = 0;
    let mut check = |key: &str| {
        let word = tmux_key(key).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(listed(&s, &word), word, "{key}");
        n += 1;
    };
    let characters = "a Z é Ω ж 中 0 9 ! & ( ) * + - . / : < = > ? @ [ ] _ |";
    for c in characters.split(' ') {
        for m in ["", "C-", "M-", "C-M-"] {
            // C-[ is refused
            if !(c == "[" && m.contains('C')) {
                check(&format!("{m}{c}"));
            }
        }
    }
    let names = "Enter Tab BackTab Backspace Esc Up Down Left Right Home End PageUp PageDown Space Insert Delete F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12";
    for k in names.split(' ') {
        for m in ["", "C-", "M-", "C-M-", "S-", "C-S-", "M-S-", "C-M-S-"] {
            check(&format!("{m}{k}"));
        }
    }
    assert!(n > 300, "{n}");
    // The comparison can fail: tmux takes a key under another name and lists its own.
    assert_eq!(listed(&s, "0x41"), "A");
}
