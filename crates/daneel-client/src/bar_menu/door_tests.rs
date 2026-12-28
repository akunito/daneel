use super::*;
use crate::bar_menu::far::tests::{config, host};
use daneel_core::state::AgentState;

/// host-b's tab 5 holds pane 10 (no state) and pane 11 (done), both in web, and tab 6 is api's; host-a is this machine, host-z has no
/// server.
fn listing() -> Vec<crate::panel::HostPanes> {
    let mut b = host(
        "host-b",
        Some((1, 2)),
        &[
            (10, 5, Some("web")),
            (11, 5, Some("web")),
            (12, 6, Some("api")),
        ],
    );
    b.panes[1].state = Some(AgentState::Done);
    vec![
        host("host-a", Some((1, 2)), &[(1, 1, Some("web"))]),
        b,
        host("host-c", Some((3, 4)), &[(3, 1, Some("web"))]),
        host("host-z", None, &[(1, 1, Some("web"))]),
    ]
}

/// By a group's name one key a tab of an enabled other machine with a server, by the pane the act holds for: Mark seen takes host-b's done
/// pane 11, Snooze (none of them asks) its first, 10. Negative: with the first pane always taken, Seen's key was host-b's pane 10.
#[test]
fn a_groups_tab_there_is_taken_by_the_pane_its_act_holds_for() {
    let c = config();
    let h = listing();
    let keys = |act| far_keys(&c, Some(&h), act, Some("web"), &[], &[]);
    assert_eq!(keys(Act::Seen), ["host-b/1-2/11", "host-c/3-4/3"]);
    assert_eq!(keys(Act::Snooze), ["host-b/1-2/10", "host-c/3-4/3"]);
    let mut asks = listing();
    asks[1].panes[0].state = Some(AgentState::Blocked(daneel_core::state::Block::Question));
    asks[1].panes[0].snoozed = 1;
    asks[1].panes[1].state = Some(AgentState::Blocked(daneel_core::state::Block::Question));
    let snooze = far_keys(&c, Some(&asks), Act::Snooze, Some("web"), &[], &[]);
    assert_eq!(
        snooze,
        ["host-b/1-2/11", "host-c/3-4/3"],
        "a snoozed pane is not taken"
    );
}

/// A tab that a view here shows is left out whichever of its panes the view targets, by a group's name and in a selection; without the
/// service's listing a selection's keys are compared as they are, and a group has none. Negative: with the views compared by key alone,
/// host-b's tab was in by its pane 10 while the view showed pane 11.
#[test]
fn a_tab_a_view_here_shows_is_left_out_by_any_of_its_panes() {
    let c = config();
    let h = listing();
    let views = ["host-b/1-2/11".to_owned()];
    assert_eq!(
        far_keys(&c, Some(&h), Act::Snooze, Some("web"), &[], &views),
        ["host-c/3-4/3"]
    );
    let chosen = ["host-b/1-2/10".to_owned(), "host-c/3-4/3".to_owned()];
    assert_eq!(
        far_keys(&c, Some(&h), Act::Seen, None, &chosen, &views),
        ["host-c/3-4/3"]
    );
    assert_eq!(
        far_keys(
            &c,
            None,
            Act::Seen,
            None,
            &chosen,
            &["host-c/3-4/3".to_owned()]
        ),
        ["host-b/1-2/10"]
    );
    assert!(far_keys(&c, None, Act::Seen, Some("web"), &[], &[]).is_empty());
}
