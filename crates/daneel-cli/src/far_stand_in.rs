//! The lab's stand-in for the agent's `group` call (daneel-client far_group.rs), in testkit builds only: `DANEEL_TESTKIT_FAR` names a
//! file of answers, read at each call, one line a machine, `HOST WORD`:
//!   ok, gone, refused:view, refused:name, refused:other, changed, unreached, unknown, unconfirmed: that outcome for each of its panes;
//!   moved: for a check-and-set (`group-if`) each pane's tab left the group since (`Changed`), for the unchecked call `ok`;
//!   old: its agent has no `group` (`capable` says false, so nothing is called); old-if: it has `group` but not `group-if`.
//! A machine not listed answers `ok`, its window the pane's number, and has both verbs. Each call is added to `FILE.calls` as a line
//! `HOST SERVER set|clear PANE,PANE NAME` (`-` for no name), and ` from OLD` after it for a check-and-set, which the driven tests read.

use daneel_client::far_group::{Op, Outcome, StandIn};
use daneel_core::config::Config;
use std::io::Write as _;

const VAR: &str = "DANEEL_TESTKIT_FAR";

fn word(host: &str) -> Option<String> {
    let file = std::env::var_os(VAR)?;
    let all = std::fs::read_to_string(file).ok()?;
    all.lines()
        .filter_map(|l| l.split_once(' '))
        .find(|(h, _)| *h == host)
        .map(|(_, w)| w.trim().to_owned())
}

fn call(
    _: &Config,
    host: &str,
    server: &str,
    op: Op,
    panes: &[u32],
    name: Option<&str>,
    only_from: Option<&str>,
) -> Vec<(u32, Outcome)> {
    if let Some(file) = std::env::var_os(VAR) {
        let mut calls = std::path::PathBuf::from(file).into_os_string();
        calls.push(".calls");
        let listed: Vec<String> = panes.iter().map(u32::to_string).collect();
        let from = only_from.map(|o| format!(" from {o}")).unwrap_or_default();
        let line = format!(
            "{host} {server} {} {} {}{from}\n",
            op.word(),
            listed.join(","),
            name.unwrap_or("-")
        );
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(calls)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
    let said = word(host).unwrap_or_default();
    let o = |p: u32| match said.as_str() {
        "gone" => Outcome::Gone,
        "refused:view" => Outcome::Refused("view"),
        "refused:name" => Outcome::Refused("name"),
        "refused:other" => Outcome::Refused("other"),
        "changed" => Outcome::ServerChanged,
        "unreached" => Outcome::NotReached,
        "unknown" => Outcome::Unknown,
        "unconfirmed" => Outcome::Unconfirmed,
        // a tab that left the group there since the listing: only the check-and-set can tell (group-if), the unchecked call sets it
        "moved" if only_from.is_some() => Outcome::Changed,
        _ => Outcome::Ok { window: p },
    };
    panes.iter().map(|&p| (p, o(p))).collect()
}

fn can(host: &str) -> Option<bool> {
    Some(word(host).as_deref() != Some("old"))
}

/// `old-if`: an agent with `group` but not its check-and-set.
fn can_if(host: &str) -> Option<bool> {
    Some(!matches!(word(host).as_deref(), Some("old" | "old-if")))
}

/// In place of the call for this process, where the variable is set.
pub(crate) fn install() {
    if std::env::var_os(VAR).is_some() {
        daneel_client::far_group::stand_in(StandIn { call, can, can_if });
    }
}
