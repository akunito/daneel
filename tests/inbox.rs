//! The inbox's report (docs/inbox.md, section 1): this machine's service sends its agent sessions to `inbox.url` by curl, a stub here
//! that keeps its argv and its stdin and answers 204. With `inbox.url` unset, nothing of it exists at runtime.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

mod support;

use daneel_json::Value;
use daneel_lab::{until, write_program};
use std::time::Duration;
use support::*;

const POLL: &str = r#"{"interval_ms":500}"#;
const TOKEN: &str = "lab-token.0123456789";
/// What a pane can say that the report must not: its window's name, its title, its folder.
const SECRETS: [&str; 3] = [
    "window-of-a-private-project",
    "title-with-a-question-text",
    "folder-of-a-private-repo",
];

/// This machine is host-c; `inbox`: whether inbox.url is set. Its pane runs Claude (a conversation id and a state, as the hook writes them).
fn lab(test: &str, inbox: bool) -> Option<Lab> {
    let l = Lab::with(test, POLL, &["host-c"], |h| {
        let more = if inbox {
            format!(
                r#","inbox":{{"url":"https://inbox.example.org/","token_file":"{}"}}"#,
                h.path("token").display()
            )
        } else {
            String::new()
        };
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":{inbox}}}{more}"#,
            h.path("host-c/tmux").display()
        )
    })?;
    std::fs::write(l.h.path("token"), format!("{TOKEN}\n")).expect("write");
    let root = l.h.path("");
    let root = root.display();
    // a small server: the URL in curl's config decides; every path is logged; the report's argv and config are kept as files (whole, by
    // rename); the long poll answers the offers the test wrote, once, else none; a claim answers the order the test wrote for that id
    write_program(
        &l.h.path("guard").join("curl"),
        &format!(
            r#"#!/bin/sh
cat >'{root}/call.'$$
url=$(sed -n 's/^url = "\(.*\)"$/\1/p' '{root}/call.'$$)
path=${{url#https://inbox.example.org}}
echo "$path" >>'{root}/curl.calls'
case $path in
/v1/report)
  printf '%s\n' "$@" >'{root}/curl.argv.t'
  mv '{root}/call.'$$ '{root}/curl.in.t'
  mv '{root}/curl.argv.t' '{root}/curl.argv'
  mv '{root}/curl.in.t' '{root}/curl.in'
  printf '\n204' ;;
'/v1/orders?wait=25')
  if mv '{root}/offers' '{root}/offers.'$$ 2>/dev/null; then cat '{root}/offers.'$$; else printf '{{"v":1,"orders":[]}}'; fi
  printf '\n200' ;;
/v1/orders/*/claim)
  id=${{path#/v1/orders/}}
  cat "{root}/claim-${{id%/claim}}"
  printf '\n200' ;;
*)
  printf '\n204' ;;
esac
rm -f '{root}/call.'$$
"#
        ),
    );
    let folder = l.h.path(SECRETS[2]);
    std::fs::create_dir_all(&folder).expect("mkdir");
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    t(&["rename-window", "-t", "main:0", SECRETS[0]]);
    t(&["select-pane", "-t", "main:0", "-T", SECRETS[1]]);
    t(&[
        "respawn-pane",
        "-k",
        "-c",
        folder.to_str().expect("UTF-8"),
        "-t",
        "main:0",
        // an agent in front (the lab's fake): believe does not report a state over another program
        &format!(
            "exec {} -c 'sleep 600; exit 0'",
            l.h.fake_agent("host-c").display()
        ),
    ]);
    t(&[
        "set-option",
        "-p",
        "-t",
        "main:0",
        "@claude_session",
        "conv-1",
    ]);
    l.set_state("host-c", "busy");
    Some(l)
}

fn read(l: &Lab, name: &str) -> String {
    std::fs::read_to_string(l.h.path(name)).unwrap_or_default()
}

fn rid_of_pane(l: &Lab) -> String {
    l.h.tmux(
        "host-c",
        &["display-message", "-p", "-t", "main:0", "#{@daneel_rid}"],
    )
    .trim()
    .to_owned()
}

/// curl's config as it read it: the value of `key`, unquoted.
fn config_value(config: &str, key: &str) -> Vec<String> {
    config
        .lines()
        .filter_map(|l| l.strip_prefix(&format!("{key} = \"")))
        .map(|v| {
            let v = v.strip_suffix('"').expect("quoted");
            let mut out = String::new();
            let mut it = v.chars();
            while let Some(c) = it.next() {
                if c == '\\' {
                    match it.next() {
                        Some('n') => out.push('\n'),
                        Some('t') => out.push('\t'),
                        Some('r') => out.push('\r'),
                        Some(o) => out.push(o),
                        None => {}
                    }
                } else {
                    out.push(c);
                }
            }
            out
        })
        .collect()
}

#[test]
fn a_report_goes_out_on_the_minute_with_only_what_it_may_say() {
    let Some(l) = lab("ib-on", true) else {
        return;
    };
    let _s = l.service();
    // the first goes on the first minute boundary
    until(
        "a report",
        // the first boundary is up to a minute away, and the lab's first answer comes before it: room for a loaded machine
        Duration::from_secs(100),
        Duration::from_millis(100),
        || {
            if read(&l, "curl.in").contains("data-binary") {
                Ok(())
            } else {
                Err(read(&l, "service.log"))
            }
        },
    );
    let argv = read(&l, "curl.argv");
    assert_eq!(
        argv,
        "-q\n--proto\n=https\n--globoff\n--max-time\n20\n--max-filesize\n65536\n-sS\n-w\n\n%{http_code}\n-K\n-\n"
    );
    assert!(!argv.contains(TOKEN));
    let config = read(&l, "curl.in");
    assert_eq!(
        config_value(&config, "url"),
        ["https://inbox.example.org/v1/report"]
    );
    assert_eq!(
        config_value(&config, "header"),
        [
            format!("Authorization: Bearer {TOKEN}"),
            "Content-Type: application/json".to_owned()
        ]
    );
    let body = config_value(&config, "data-binary").pop().expect("a body");
    for s in SECRETS
        .iter()
        .chain(["conv-1", "sleep 600", TOKEN, "\"main\"", "%"].iter())
    {
        assert!(!body.contains(s), "{s} in {body}");
    }
    let v = daneel_json::parse(&body).expect("json");
    let keys = |v: &Value| {
        v.as_object()
            .expect("object")
            .iter()
            .map(|(k, _)| k.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&v), ["v", "speaks", "host", "at", "sessions"]);
    assert_eq!(v.get("host").and_then(Value::as_str), Some("host-c"));
    assert_eq!(v.get("v").and_then(Value::as_i64), Some(1));
    assert_eq!(
        v.get("speaks").map(|s| s.to_string()).as_deref(),
        Some("[1]")
    );
    let at = v.get("at").and_then(Value::as_i64).expect("at");
    assert_eq!(at % 60, 0, "on a minute boundary: {at}");
    let sessions = v
        .get("sessions")
        .and_then(Value::as_array)
        .expect("sessions");
    assert_eq!(sessions.len(), 1, "{body}");
    let one = &sessions[0];
    assert_eq!(keys(one), ["id", "agent", "state", "since"]);
    let rid = rid_of_pane(&l);
    assert_eq!(
        one.get("id").and_then(Value::as_str),
        Some(rid.as_str()),
        "{body}"
    );
    assert_eq!(one.get("agent").and_then(Value::as_str), Some("claude"));
    assert_eq!(one.get("state").and_then(Value::as_str), Some("working"));
    let since = one.get("since").and_then(Value::as_i64).expect("since");
    assert!(since % 60 == 0 && since <= at, "since {since}, at {at}");
    // the id is in the rid file, which only this user can read
    let file = l.h.path("state/daneel/rids");
    let lines = std::fs::read_to_string(&file).expect("the rid file");
    let fields: Vec<&str> = lines.trim_end().split('\t').collect();
    assert_eq!(
        (fields.len(), fields[0], fields[2]),
        (3, "conv-1", rid.as_str()),
        "{lines}"
    );
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&file).expect("meta").permissions().mode() & 0o777,
        0o600
    );
}

/// The coordinator's condition: with no inbox.url, no curl, no id minted, no option set, past a minute boundary.
#[test]
fn without_inbox_url_nothing_of_it_runs() {
    let Some(l) = lab("ib-off", false) else {
        return;
    };
    let _s = l.service();
    l.wait("host-c's pane", |v| {
        host(v, "host-c")
            .and_then(|h| h.get("panes"))
            .and_then(Value::as_array)
            .is_some_and(|p| !p.is_empty())
    });
    std::thread::sleep(Duration::from_secs(65)); // sleep: a minute boundary passes, where a report would go
    assert_eq!(read(&l, "curl.argv"), "", "curl ran");
    assert_eq!(read(&l, "curl.calls"), "", "no call of any kind");
    assert!(!l.h.path("state/daneel/rids").exists(), "a rid file");
    assert_eq!(rid_of_pane(&l), "", "an option set");
}

/// An order (section 2) for this machine's session is claimed once, read, stored whole and this user's alone, and said delivered; nothing
/// reaches the pane (the key is a later step).
#[test]
fn an_order_is_claimed_stored_and_said_delivered() {
    let Some(l) = lab("ib-order", true) else {
        return;
    };
    let _s = l.service();
    until(
        "a report",
        Duration::from_secs(100),
        Duration::from_millis(100),
        || {
            if read(&l, "curl.in").contains("data-binary") {
                Ok(())
            } else {
                Err(read(&l, "service.log"))
            }
        },
    );
    let rid = rid_of_pane(&l);
    let (id, nonce) = ("hjw2mpu6vk3zraro6vkz3fho3q", "2zprmzu2xhmttglplpv52knbfi");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let line = format!(
        r#"{{"v":1,"id":"{id}","host":"host-c","act":"leave","session":"{rid}","project":null,"agent":"claude","text":"look at the failing test","origin":"own","notify":"normal","materials":[],"nonce":"{nonce}","created_at":{},"expires_at":{}}}
"#,
        now - 60,
        now + 3600
    );
    std::fs::write(
        l.h.path(&format!("claim-{id}")),
        format!(
            r#"{{"v":1,"order":{},"sig":null}}"#,
            Value::from(line.as_str())
        ),
    )
    .expect("write");
    // whole, by rename: the long poll may read it any moment
    std::fs::write(
        l.h.path("offers.t"),
        format!(
            r#"{{"v":1,"orders":[{{"id":"{id}","length":{}}}]}}"#,
            line.len()
        ),
    )
    .expect("write");
    std::fs::rename(l.h.path("offers.t"), l.h.path("offers")).expect("rename");
    until(
        "delivered posted",
        Duration::from_secs(30),
        Duration::from_millis(100),
        || {
            let calls = read(&l, "curl.calls");
            if calls.contains(&format!("/v1/orders/{id}/delivered")) {
                Ok(())
            } else {
                Err(format!("{calls}\n{}", read(&l, "service.log")))
            }
        },
    );
    until(
        "the mark on the hosts line",
        Duration::from_secs(30),
        Duration::from_millis(100),
        || {
            // the whole list: the variable is not there until the bar's first push, and asking for it by name then fails
            let env = l.h.tmux("host-c", &["show-environment", "-gh"]);
            let line = env
                .lines()
                .find(|l| l.starts_with("DANEEL_HOSTS="))
                .unwrap_or("")
                .to_owned();
            if line.contains("✉1 ") {
                Ok(())
            } else {
                Err(line)
            }
        },
    );
    let calls = read(&l, "curl.calls");
    assert_eq!(
        calls.matches(&format!("/v1/orders/{id}/claim")).count(),
        1,
        "{calls}"
    );
    let folder = l.h.path(&format!("state/daneel/inbox/{id}"));
    assert_eq!(
        std::fs::read_to_string(folder.join("order")).expect("stored"),
        line
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("state")).expect("state"),
        "delivered"
    );
    use std::os::unix::fs::PermissionsExt;
    for (p, m) in [
        (folder.clone(), 0o700),
        (folder.join("order"), 0o600),
        (folder.join("state"), 0o600),
    ] {
        assert_eq!(
            std::fs::metadata(&p).expect("meta").permissions().mode() & 0o777,
            m,
            "{}",
            p.display()
        );
    }
    let pane = l.h.tmux("host-c", &["capture-pane", "-p", "-t", "main:0"]);
    assert!(!pane.contains("failing test"), "nothing pasted: {pane}");
}
