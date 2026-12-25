use super::*;

const SERVER_THEN: &str = "7-9";

const REACH: Reach = Reach {
    program: "daneel",
    session: "$0",
    x: "7",
};

fn tab(id: u32, name: &str, state: &str, machine: &str) -> Tab {
    Tab {
        id,
        name: name.to_owned(),
        state: state.to_owned(),
        machine: machine.to_owned(),
        ..Tab::default()
    }
}

fn at(window: u32, id: u32, claude: &str) -> Pane {
    pane(&format!("@{window}|%{id}|0|{claude}|sh")).expect("a pane")
}

fn asked(act: Act, group: Option<&str>, tabs: &[Tab], panes: &[Pane], rows: usize) -> Menu {
    let targets: Vec<&Tab> = tabs.iter().collect();
    let ask = Ask {
        act,
        group,
        targets: &targets,
        panes,
        elsewhere: &[],
        server: SERVER_THEN,
        rows,
        width: 80,
    };
    question(&ask, &REACH).expect("a question")
}

/// Every line, a greyed one with `-` before it.
fn lines(m: &Menu) -> Vec<String> {
    m.entries
        .iter()
        .map(|e| match e {
            Entry::Item {
                label, grey: true, ..
            } => format!("-{label}"),
            Entry::Item { label, key, .. } => format!("{label} [{key}]"),
            Entry::Line => "---".to_owned(),
            // `-`: dim; a sign stands before its name as it is drawn
            Entry::Said {
                ink: None, text, ..
            } => format!("-{text}"),
            Entry::Said {
                mark: Some((sign, _)),
                text,
                ..
            } => format!("{sign} {text}"),
            Entry::Said { text, .. } => text.clone(),
        })
        .collect()
}

#[test]
fn the_question_names_the_tabs_and_who_is_busy_and_answers_no_first() {
    let tabs = [
        tab(1, "alpha", "busy", ""),
        tab(2, "bravo", "idle", ""),
        tab(3, "charlie", "", ""),
    ];
    // bravo's second pane asks, though its pill says idle; a tab counts once, asking before working
    let panes = [
        at(1, 1, "working"),
        at(2, 2, "idle"),
        at(2, 5, "blocked:x"),
        at(3, 3, ""),
        at(9, 9, ""),
    ];
    let m = asked(Act::Close, None, &tabs, &panes, 40);
    assert_eq!(m.title, "close 3 tabs?");
    assert_eq!(
        lines(&m),
        [
            "⧗ alpha",
            "! bravo",
            "charlie",
            "---",
            "1 working: alpha",
            "1 asking: bravo",
            "---",
            "Keep them [n]",
            "Close 3 tabs [y]"
        ]
    );
    let Some(Entry::Item { run, .. }) = m.entries.last() else {
        panic!("no answer");
    };
    for tab in ["close", "@1/1", "@2/2,5", "@3/3"] {
        assert!(run.as_str().contains(tab), "{tab}: {}", run.as_str());
    }
    assert!(!run.as_str().contains("@9"), "{}", run.as_str());
}

#[test]
fn eight_names_and_then_how_many_more_and_fewer_on_a_short_screen() {
    let tabs: Vec<Tab> = (1..=11).map(|i| tab(i, &format!("t{i}"), "", "")).collect();
    let panes: Vec<Pane> = (1..=11).map(|i| at(i, i, "")).collect();
    let m = asked(Act::Close, Some("web"), &tabs, &panes, 40);
    assert_eq!(m.title, "close 11 tabs of web?");
    let all = lines(&m);
    assert_eq!(
        all[7..12],
        [
            "t8",
            "and 3 more",
            "---",
            "none working or asking",
            "the session ends with them"
        ]
    );
    // ten rows: the menu with its border fits them
    let m = asked(Act::Close, None, &tabs, &panes, 10);
    assert!(m.entries.len() + 2 <= 10, "{:?}", lines(&m));
    assert_eq!(
        lines(&m)[..3],
        [
            "t1, t2, t3, t4, t5, t6, t7, t8, t9, t10, t11",
            "none working or asking",
            "the session ends with them"
        ]
    );
}

#[test]
fn a_long_name_is_cut_to_the_clients_width() {
    assert_eq!(cut("abcdef", 6), "abcdef");
    assert_eq!(cut("abcdefg", 6), "abcde…");
}

#[test]
fn restart_leaves_views_out_and_says_so() {
    let tabs = [tab(1, "alpha", "", ""), tab(2, "there", "ask", "host-b")];
    let mut view = at(2, 2, "");
    view.view = true;
    let panes = [at(1, 1, ""), view, at(3, 3, "")];
    let m = asked(Act::Restart, None, &tabs, &panes, 40);
    // one tab left to restart of a selection of two: still a selection's question
    assert_eq!(m.title, "restart 1 tab?");
    assert_eq!(
        lines(&m),
        [
            "alpha",
            "---",
            "none working or asking",
            "-1 view of another machine is not restarted",
            "---",
            "Keep it [n]",
            "Restart 1 tab [y]"
        ]
    );
    // Close takes it: as the tab menu's Close view
    let m = asked(Act::Close, None, &tabs, &panes, 40);
    assert_eq!(m.title, "close 2 tabs?");
    assert_eq!(lines(&m)[3], "1 asking: there");
    let only = [&tabs[1]];
    let ask = Ask {
        act: Act::Restart,
        group: None,
        targets: &only,
        panes: &panes,
        elsewhere: &[],
        server: SERVER_THEN,
        rows: 40,
        width: 80,
    };
    assert!(question(&ask, &REACH).is_none());
}

#[test]
fn the_clients_tab_goes_last_and_the_rest_keep_their_order() {
    let asked = ["@4/1", "@2/2", "@7/3"];
    assert_eq!(order(&asked, Some(2)), ["@4/1", "@7/3", "@2/2"]);
    assert_eq!(order(&asked, Some(9)), asked);
    assert_eq!(order(&asked, None), asked);
}

#[test]
fn a_tab_is_acted_on_only_as_the_question_had_it() {
    let now = [at(1, 1, ""), at(1, 4, ""), at(2, 2, "")];
    assert!(still(&now, 1, &[1, 4]).is_ok());
    // a pane that ended meanwhile was counted
    assert!(still(&now, 1, &[1, 4, 8]).is_ok());
    assert_eq!(
        still(&now, 1, &[1]).err().map(|t| t.get()),
        Some("a pane came into it")
    );
    assert_eq!(
        still(&now, 3, &[3]).err().map(|t| t.get()),
        Some("it had closed")
    );
    let had = |sessions: &[u32]| Asked {
        window: 3,
        panes: vec![4, 7],
        sessions: sessions.to_vec(),
    };
    assert_eq!(parse("@3/4,7"), Some(had(&[])));
    assert_eq!(parse("@3/4,7/1,2"), Some(had(&[1, 2])));
    assert_eq!(parse("@3/4,7/x"), None);
    assert_eq!(parse("@3"), None);
}

#[test]
fn the_question_says_what_else_goes() {
    let tabs = [tab(1, "alpha", "", ""), tab(2, "bravo", "", "")];
    let panes = [at(1, 1, ""), at(1, 4, ""), at(1, 5, ""), at(2, 2, "")];
    let targets: Vec<&Tab> = tabs.iter().collect();
    let mut ask = Ask {
        act: Act::Restart,
        group: None,
        targets: &targets,
        panes: &panes,
        elsewhere: &[(2, 3), (9, 3)],
        server: SERVER_THEN,
        rows: 40,
        width: 80,
    };
    let said = |a: &Ask| lines(&question(a, &REACH).expect("a question"));
    assert_eq!(
        said(&ask)[3..6],
        [
            "none working or asking",
            "2 panes beside them close: alpha",
            "bravo is in another session too"
        ]
    );
    ask.act = Act::Close;
    assert_eq!(
        said(&ask)[4..6],
        [
            "the session ends with them",
            "bravo is in another session too"
        ]
    );
    // a view with a pane split off beside it stays, and the session with it
    let mut view = at(1, 1, "");
    view.view = true;
    let panes = [view, at(1, 4, ""), at(2, 2, "")];
    ask.panes = &panes;
    assert!(!said(&ask).contains(&"the session ends with them".to_owned()));
    assert_eq!(other("@3 $1 ", "$0"), Some((3, 1)));
    assert_eq!(other("@3 $0 ", "$0"), None);
    assert_eq!(other("@4 $2 v", "$0"), None);
    // bravo's agent is in its second pane, known by its program: a Close says nothing of it, a Restart does
    let second = pane("@2|%7|0||claude").expect("a pane");
    let panes = [at(1, 1, "idle"), at(1, 4, "idle"), at(2, 2, ""), second];
    ask.panes = &panes;
    assert!(!said(&ask).iter().any(|l| l.contains("first pane")));
    ask.act = Act::Restart;
    assert!(said(&ask).contains(&"bravo: 1 agent is not in its first pane, it ends".to_owned()));
}

/// The yes says whose ids it names, and each tab the sessions it was in: what the yes compares with.
#[test]
fn the_yes_carries_the_server_and_each_tabs_other_sessions() {
    let tabs = [tab(1, "alpha", "", ""), tab(2, "bravo", "", "")];
    let panes = [at(1, 1, ""), at(1, 4, ""), at(2, 2, "")];
    let targets: Vec<&Tab> = tabs.iter().collect();
    let ask = Ask {
        act: Act::Close,
        group: None,
        targets: &targets,
        panes: &panes,
        elsewhere: &[(2, 3), (9, 4), (2, 5)],
        server: SERVER_THEN,
        rows: 40,
        width: 80,
    };
    let m = question(&ask, &REACH).expect("a question");
    let Some(Entry::Item { run, .. }) = m.entries.last() else {
        panic!("no yes");
    };
    let run = run.as_str();
    for word in ["7-9", "@1/1,4", "@2/2/3,5"] {
        assert!(run.contains(word), "{word}: {run}");
    }
}

#[test]
fn the_check_names_the_ids_asked_and_no_other() {
    assert_eq!(one_of([4, 17].into_iter()), "^.(4|17)$");
}

/// Over one tab, what stays of it and what goes, by what runs in each: an agent behind a shell is "agent".
#[test]
fn a_question_over_one_tab_names_its_panes() {
    let tabs = [tab(1, "alpha", "", "")];
    let second = pane("@1|%4|0||cat").expect("a pane");
    let panes = [at(1, 1, "working"), second, at(2, 2, "")];
    let m = asked(Act::Restart, None, &tabs, &panes, 40);
    assert_eq!(
        lines(&m)[..3],
        ["⧗ alpha", "  stays · agent works", "  closes · cat"]
    );
    let m = asked(Act::Close, None, &tabs, &panes, 40);
    assert_eq!(
        lines(&m)[1..3],
        ["  closes · agent works", "  closes · cat"]
    );
}

/// The centre while it ends above the rows of the menu that asked; else the end of the window away from the status line.
#[test]
fn the_question_stays_off_the_rows_where_the_pointer_is() {
    assert_eq!(place(9, 38, false), "C");
    assert_eq!(place(9, 11, false), "0");
    assert_eq!(place(26, 38, false), "C");
    assert_eq!(place(34, 38, false), "0");
    assert_eq!(place(9, 38, true), "38");
    assert_eq!(place(9, 60, true), "C");
    // under a top status line a tab's menu reaches row 22: centred from row 19 would lie on it
    assert_eq!(place(9, 50, true), "50");
}
