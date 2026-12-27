//! Continue here's two calls of the sync program (sync.command), the contract measured in the plan of this phase: `lease ID` asked by
//! the panel before anything opens, its answer said there; then the tab, whose program is the strict wrap itself (folder.rs tab_argv), its
//! refusals said in words on the dead pane (tab_end). Nothing is fetched by Daneel: the strict wrap pulls, takes the lease and fetches.
//! Fork here is a third: no lease asked, a tab whose program is the ordinary wrap with `--fork-session` (folder.rs fork_argv), its end
//! said by fork_end.

use daneel_proto::SessionId;
use std::fmt::Write as _;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub enum Lease {
    /// FREE yes: what this machine's acquire would get.
    Free,
    /// STATE held and FREE yes: the holder is always this machine (or its other system on the same hardware), under the sync program's
    /// own name for it, which is not Daneel's (it writes it in upper case); never compared with a name. `ttl`: the line's TTL in s.
    HeldHere {
        ttl: String,
    },
    Held {
        holder: String,
        age: String,
    },
    NotAnId,
    NoAnswer,
    /// An older sync program answers an unknown verb with its help and rc 0 (the contract): five words and FREE yes|no, or this.
    NoCommand,
    Failed(Option<i32>),
}

/// `SYNC lease ID`'s answer: rc 0 and one line `STATE HOLDER AGE TTL FREE`.
pub fn lease(rc: Option<i32>, out: &str) -> Lease {
    match rc {
        Some(0) => {
            let mut lines = out.lines();
            let (Some(line), None) = (lines.next(), lines.next()) else {
                return Lease::NoCommand;
            };
            let w: Vec<&str> = line.split_whitespace().collect();
            match w.as_slice() {
                ["held", _, _, ttl, "yes"] => Lease::HeldHere {
                    ttl: (*ttl).to_owned(),
                },
                [_, _, _, _, "yes"] => Lease::Free,
                [_, holder, age, _, "no"] => Lease::Held {
                    holder: (*holder).to_owned(),
                    age: (*age).to_owned(),
                },
                _ => Lease::NoCommand,
            }
        }
        Some(2) => Lease::NotAnId,
        Some(3) => Lease::NoAnswer,
        rc => Lease::Failed(rc),
    }
}

/// A word of the hub's (a holder, an age), as a screen is to show it: what the order's title may not hold (controls, bidi and zero-width
/// format characters, order.rs text_rule) reaches it as `?`.
fn shown(word: &str) -> String {
    word.chars()
        .map(|c| {
            if daneel_proto::order::text_rule(c.encode_utf8(&mut [0; 4]), true) {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// The lease line's TTL (seconds) in whole minutes, rounded up; a word that is no number is shown as it came, in seconds.
fn minutes(ttl: &str) -> String {
    match ttl.parse::<u32>() {
        Ok(0) => "a moment".to_owned(),
        Ok(s) => format!("{} min", s.div_ceil(60)),
        Err(_) => format!("{} s", shown(ttl)),
    }
}

/// The panel waits on it: the lease is a question to the hub, and the sync program says rc 3 itself when the hub does not answer.
const LEASE_DEADLINE: Duration = Duration::from_secs(10);

/// Asks the lease before the tab opens; `Err`: what the panel says, and no tab.
pub fn ask(sync: &str, id: &SessionId) -> Result<(), String> {
    let asked = daneel_transport::run(
        Command::new(sync).args(["lease", id.as_str()]),
        LEASE_DEADLINE,
        64 * 1024,
    )
    .map_err(|e| match e {
        daneel_transport::RunError::Timeout => "the sync program did not answer in time".to_owned(),
        _ => "the sync program could not be run".to_owned(),
    })?;
    match lease(asked.status.code(), &String::from_utf8_lossy(&asked.stdout)) {
        Lease::Free => Ok(()),
        Lease::HeldHere { ttl } => Err(format!(
            "this machine's sync still holds it: it is open here, or it was closed less than {} ago",
            minutes(&ttl)
        )),
        Lease::Held { holder, age } => Err(format!(
            "it is open on {} (its lease renewed {} s ago)",
            shown(&holder),
            shown(&age)
        )),
        Lease::NotAnId => Err("the sync program refused the id".into()),
        Lease::NoAnswer => Err("the hub did not answer".into()),
        Lease::NoCommand => Err("the sync program has no lease command".into()),
        Lease::Failed(_) => Err("the sync program's lease failed".into()),
    }
}

/// The strict wrap's refusals, 20-26 and 2 (the contract), in words; no comma in them: they sit in a tmux conditional.
const REFUSALS: [(u8, &str); 8] = [
    (20, "it is open on another machine"),
    (21, "the hub gave no lease answer"),
    (22, "the hub's newest turns could not be brought here"),
    (23, "the session is neither here nor on the hub"),
    (24, "the sync program found no plan in time"),
    (25, "it is open in a claude of this machine"),
    (26, "there is no hub"),
    (2, "the sync program refused the id"),
];

/// The tab's remain-on-exit-format: tmux keeps a pane that ended with a failure (remain-on-exit failed-key, measured on 3.8a: a good end
/// closes the tab, any other stays) and draws this at its bottom, the refusal in words, chosen by #{pane_dead_status}. Daneel's own text
/// only: nothing of another machine is in it.
pub fn tab_end() -> String {
    let mut f = String::new();
    for (code, words) in REFUSALS {
        let _ = write!(
            f,
            "#{{?#{{==:#{{pane_dead_status}},{code}}},{words}: nothing opened,"
        );
    }
    f.push_str("the session ended with code #{pane_dead_status}");
    for _ in REFUSALS {
        f.push('}');
    }
    f.push_str(" · a key closes this tab");
    f
}

/// Fork here's tab end: the ordinary wrap has no refusal of its own (it always execs claude, read in the installed sync program), so a code
/// that is not 0 is claude's (1 for "No conversation found with session ID", measured on 2.1.354), whose words stay on the dead
/// pane above this line. It says fork, never continued.
pub fn fork_end() -> &'static str {
    "the fork ended with code #{pane_dead_status}: its own words are above · a key closes this tab"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lease_line_is_read_as_the_contract_says() {
        assert_eq!(lease(Some(0), "released - - 1200 yes\n"), Lease::Free);
        // this machine holds it, under the sync program's own name for it: FREE yes, as the contract has it
        assert_eq!(
            lease(Some(0), "held HOST-A 3 1200 yes\n"),
            Lease::HeldHere { ttl: "1200".into() }
        );
        assert_eq!(
            lease(Some(0), "held host-b 40 1200 no\n"),
            Lease::Held {
                holder: "host-b".into(),
                age: "40".into()
            }
        );
        // an older sync program's help, rc 0: not five words, or more than a line
        assert_eq!(
            lease(Some(0), "usage: sync-tool init|sync|pull|push\n"),
            Lease::NoCommand
        );
        assert_eq!(
            lease(Some(0), "held host-b 40 1200 no\nmore\n"),
            Lease::NoCommand
        );
        assert_eq!(
            lease(Some(0), "held host-b 40 1200 maybe\n"),
            Lease::NoCommand
        );
        assert_eq!(lease(Some(2), ""), Lease::NotAnId);
        assert_eq!(lease(Some(3), ""), Lease::NoAnswer);
        assert_eq!(lease(None, ""), Lease::Failed(None));
    }

    #[test]
    fn the_tab_end_names_each_refusal_and_holds_no_comma_of_its_own() {
        let f = tab_end();
        for (code, words) in REFUSALS {
            assert!(
                !words.contains(',') && !words.contains('#') && !words.contains('}'),
                "{words}"
            );
            assert!(f.contains(&format!("{code}}},{words}")), "{code}");
        }
    }

    #[test]
    fn a_word_of_the_hubs_keeps_no_control_or_format_character() {
        // bidi override and isolate, zero width space and joiner, byte order mark, soft hyphen, line separator, a tag, a control
        let odd =
            "a\u{202e}b\u{2066}c\u{200b}d\u{200d}e\u{feff}f\u{ad}g\u{2028}h\u{e0041}i\u{1b}j\n";
        assert_eq!(shown(odd), "a?b?c?d?e?f?g?h?i?j?");
        assert_eq!(shown("host-ñ 北"), "host-ñ 北");
    }

    #[test]
    fn the_ttl_is_said_in_minutes_rounded_up() {
        assert_eq!(minutes("1200"), "20 min");
        assert_eq!(minutes("61"), "2 min");
        assert_eq!(minutes("0"), "a moment");
        assert_eq!(minutes("x\u{1b}"), "x? s");
    }

    #[test]
    fn a_state_other_than_held_reads_free_as_it_says() {
        // the contract: read FREE; the strict wrap decides again in the tab
        for line in [
            "expired host-b 900 1200 yes\n",
            "none - - 1200 yes\n",
            "HELD host-b 1 1200 yes\n",
        ] {
            assert_eq!(lease(Some(0), line), Lease::Free, "{line:?}");
        }
        assert!(matches!(
            lease(Some(0), "expired host-b 900 1200 no\n"),
            Lease::Held { .. }
        ));
    }
}
