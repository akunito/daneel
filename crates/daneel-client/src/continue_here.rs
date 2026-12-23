//! Continue here's two calls of the sync program (sync.command), the contract measured in the plan of this phase: `lease ID` asked by
//! the panel before anything opens, its answer said there; then the tab, whose program is the strict wrap itself (folder.rs tab_argv), its
//! refusals said in words on the dead pane (tab_end). Nothing is fetched by Daneel: the strict wrap pulls, takes the lease and fetches.

use daneel_core::config::Config;
use daneel_proto::SessionId;
use std::fmt::Write as _;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub enum Lease {
    /// FREE yes: what this machine's acquire would get. `holder`: who holds it now (STATE held), this machine included (audit: FREE is yes
    /// for the holder itself).
    Free {
        holder: Option<String>,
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
                [state, holder, _, _, "yes"] => Lease::Free {
                    holder: (*state == "held").then(|| (*holder).to_owned()),
                },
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

/// A word of the hub's (a holder, an age), as a screen is to show it: no control character reaches it.
fn shown(word: &str) -> String {
    word.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// The panel waits on it: the lease is a question to the hub, and the sync program says rc 3 itself when the hub does not answer.
const LEASE_DEADLINE: Duration = Duration::from_secs(10);

/// Asks the lease before the tab opens; `Err`: what the panel says, and no tab.
pub fn ask(config: &Config, sync: &str, id: &SessionId) -> Result<(), String> {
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
        Lease::Free { holder: None } => Ok(()),
        Lease::Free { holder: Some(h) } if config.self_name.as_deref() == Some(h.as_str()) => {
            Err("it is open here already (this machine holds its lease)".into())
        }
        Lease::Free { holder: Some(h) } => Err(format!("its lease is {}'s", shown(&h))),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lease_line_is_read_as_the_contract_says() {
        assert_eq!(
            lease(Some(0), "released - - 1200 yes\n"),
            Lease::Free { holder: None }
        );
        // this machine holds it: FREE yes, as the contract has it, and the holder said
        assert_eq!(
            lease(Some(0), "held host-a 3 1200 yes\n"),
            Lease::Free {
                holder: Some("host-a".into())
            }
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
}
