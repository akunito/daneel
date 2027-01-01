use super::*;

const SERVER_THEN: &str = "7-9";

const REACH: Reach = Reach {
    program: "daneel",
    session: "$0",
    x: "7",
    snooze: 15,
};

fn tab(id: u32, name: &str, state: &str, machine: &str) -> Tab {
    Tab {
        id,
        index: id,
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
        here: "host-a",
        session: "main",
        far: &[],
        far_out: &[],
        views_far: &[],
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
            "⧗ host-a · main:1 alpha · working",
            "! host-a · main:2 bravo · asking",
            "host-a · main:3 charlie",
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

/// Every tab has its line, however many: where tmux's menu cannot hold them clear of the pointer's rows, the question is a popup that scrolls.
#[test]
fn every_name_is_listed_and_a_question_too_tall_for_the_menu_is_not_one() {
    let tabs: Vec<Tab> = (1..=11).map(|i| tab(i, &format!("t{i}"), "", "")).collect();
    let panes: Vec<Pane> = (1..=11).map(|i| at(i, i, "")).collect();
    let mut m = asked(Act::Close, Some("web"), &tabs, &panes, 40);
    assert_eq!(m.title, "close 11 tabs of web?");
    let all = lines(&m);
    let names: Vec<String> = (1..=11)
        .map(|i| format!("host-a · main:{i} t{i}"))
        .collect();
    assert_eq!(all[..11], names[..]);
    assert_eq!(
        all[11..14],
        [
            "---",
            "none working or asking",
            "the session ends with them"
        ]
    );
    assert!(!all.iter().any(|l| l.contains("more")), "{all:?}");
    // 11 names, 2 facts, 2 rules, 2 answers and the border: 19 rows, clear of the 4 under them in 23
    assert!(fit_menu(&mut m, 23));
    assert_eq!(m.entries.len(), 17);
    // without its rules in 21
    let mut m = asked(Act::Close, Some("web"), &tabs, &panes, 21);
    assert!(fit_menu(&mut m, 21));
    assert_eq!(lines(&m)[11], "none working or asking");
    // and not in 20: the popup, with every name
    let mut m = asked(Act::Close, Some("web"), &tabs, &panes, 20);
    assert!(!fit_menu(&mut m, 20));
    assert_eq!(lines(&m)[..11], names[..]);
    // thirty: no cut at any count
    let tabs: Vec<Tab> = (1..=30).map(|i| tab(i, &format!("t{i}"), "", "")).collect();
    let panes: Vec<Pane> = (1..=30).map(|i| at(i, i, "")).collect();
    let m = asked(Act::Restart, None, &tabs, &panes, 10);
    assert_eq!(
        lines(&m)
            .iter()
            .filter(|l| l.starts_with("host-a · main:"))
            .count(),
        30
    );
    let Some(Entry::Item { run, .. }) = m.entries.last() else {
        panic!("no yes");
    };
    assert!(run.as_str().contains("@30/30"), "{}", run.as_str());
}

/// Every line is its machine first: this one's tab with its session and number, a view's tab with the other machine and its name (the session
/// and number are the other machine's, not known here); then what it does where it does something.
#[test]
fn each_line_names_its_machine_first() {
    let tabs = [
        tab(1, "alpha", "", ""),
        tab(2, "there", "ask", "host-b"),
        tab(3, "gamma", "done", ""),
    ];
    let panes = [at(1, 1, ""), at(2, 2, ""), at(3, 3, "")];
    let m = asked(Act::Close, None, &tabs, &panes, 40);
    assert_eq!(
        lines(&m)[..3],
        [
            "host-a · main:1 alpha",
            "! host-b · there · asking",
            "✓ host-a · main:3 gamma · done"
        ]
    );
}

/// On a narrow client a long session name is cut first, so that each line still says its tab's own name (P1's audit, LOW 4); a short one
/// stays whole, and a view's line has none to cut.
#[test]
fn a_long_session_name_is_cut_before_the_tabs_name() {
    let tabs = [tab(1, "alpha", "busy", ""), tab(2, "there", "", "host-b")];
    let panes = [at(1, 1, "working"), at(2, 2, "")];
    let targets: Vec<&Tab> = tabs.iter().collect();
    let ask = |session: &'static str, width: usize| Ask {
        act: Act::Close,
        group: None,
        targets: &targets,
        panes: &panes,
        elsewhere: &[],
        server: SERVER_THEN,
        rows: 40,
        width,
        here: "host-a",
        session,
        far: &[],
        far_out: &[],
        views_far: &[],
    };
    let long = "a-very-long-session-name-of-the-desk";
    let m = question(&ask(long, 50), &REACH).expect("a question");
    let l = lines(&m);
    assert!(l[0].contains(":1 alpha · working"), "{l:?}");
    assert!(l[0].contains("a-very-") && !l[0].contains(long), "{l:?}");
    assert!(daneel_term::columns(&l[0]) <= 50 - 6, "{l:?}");
    assert_eq!(l[1], "host-b · there");
    // with room, whole
    let m = question(&ask(long, 120), &REACH).expect("a question");
    assert_eq!(lines(&m)[0], format!("⧗ host-a · {long}:1 alpha · working"));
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
            "host-a · main:1 alpha",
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
        here: "host-a",
        session: "main",
        far: &[],
        far_out: &[],
        views_far: &[],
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
        here: "host-a",
        session: "main",
        far: &[],
        far_out: &[],
        views_far: &[],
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
        here: "host-a",
        session: "main",
        far: &[],
        far_out: &[],
        views_far: &[],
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
        [
            "⧗ host-a · main:1 alpha · working",
            "  stays · agent works",
            "  closes · cat"
        ]
    );
    let m = asked(Act::Close, None, &tabs, &panes, 40);
    assert_eq!(
        lines(&m)[1..3],
        ["  closes · agent works", "  closes · cat"]
    );
    // a view's tab: its Close takes the view's pane only (close_view_pane), and what was split off beside it stays (audit: it said closes)
    let view = pane("@1|%1|1||daneel").expect("a pane");
    let panes = [view, pane("@1|%4|0||vim").expect("a pane")];
    let m = asked(Act::Close, None, &tabs, &panes, 40);
    assert_eq!(lines(&m)[1..3], ["  closes · daneel", "  stays · vim"]);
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

/// tmux ends a menu's item longer, in bytes with its styles, than the client's width less 4 with a `>`: a line leaves it two columns, so that
/// the menu is no wider than its title.
#[test]
fn a_line_leaves_room_for_tmuxs_mark_of_a_cut_item() {
    let tabs = [tab(
        1,
        "a rather long name of a tab that goes on",
        "busy",
        "",
    )];
    let panes = [at(1, 1, "working")];
    let targets: Vec<&Tab> = tabs.iter().collect();
    let ask = Ask {
        act: Act::Close,
        group: None,
        targets: &targets,
        panes: &panes,
        elsewhere: &[],
        server: SERVER_THEN,
        rows: 40,
        width: 50,
        here: "a-machine-name",
        session: "main",
        far: &[],
        far_out: &[],
        views_far: &[],
    };
    let m = question(&ask, &REACH).expect("a question");
    let first = &lines(&m)[0];
    // the sign and its blank, then 40 columns of the 44 the title has
    assert_eq!(daneel_term::columns(first), 42, "{first}");
    assert!(first.ends_with('…'), "{first}");
    assert_eq!(daneel_term::columns(&m.title), 44, "{}", m.title);
}

fn far_tab(label: &str, window: u32, name: &str, works: bool, asks: bool) -> FarLine {
    FarLine {
        host: "host-b".into(),
        label: label.into(),
        server: "12-34".into(),
        window,
        panes: vec![window + 100],
        sessions: vec!["main".into()],
        session: "main".into(),
        index: i64::from(window),
        name: name.into(),
        works,
        asks,
        done: false,
        alone: false,
        said_works: works,
        said_asks: asks,
    }
}

/// What a yes item of the question runs.
fn run_of(m: &Menu, key: &str) -> String {
    m.entries
        .iter()
        .find_map(|e| match e {
            Entry::Item { key: k, run, .. } if *k == key => Some(run.as_str().to_owned()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Another machine's tabs in the one question: each under this machine's, its machine first, its mark and state; the busy lines name them
/// with their machine; a machine left out is said with why; the last fact counts the tabs by machine. The yes carries a group's name and a
/// token a far tab with no session name in it, and runs with an empty `$TMUX_PANE` (the service places it as the menu's job). Negative:
/// without far lines none of it is there.
#[test]
fn the_question_lists_other_machines_tabs_machine_first_and_counts_by_machine() {
    let tabs = [tab(1, "alpha", "idle", "")];
    let panes = [at(1, 1, "idle")];
    let targets: Vec<&Tab> = tabs.iter().collect();
    let far = [
        far_tab("bee", 5, "db", true, false),
        far_tab("bee", 6, "web", false, true),
    ];
    let out = [Out {
        label: "cee".into(),
        why: crate::far_close::QUIET,
        tabs: 2,
    }];
    let ask = Ask {
        act: Act::Close,
        group: Some("proj"),
        targets: &targets,
        panes: &panes,
        elsewhere: &[],
        server: SERVER_THEN,
        rows: 40,
        width: 100,
        here: "host-a",
        session: "main",
        far: &far,
        far_out: &out,
        views_far: &[],
    };
    let m = question(&ask, &REACH).expect("a question");
    let l = lines(&m);
    let at = |s: &str| {
        l.iter()
            .position(|x| x == s)
            .unwrap_or_else(|| panic!("{s} not in {l:#?}"))
    };
    let here = at("host-a · main:1 alpha");
    let db = at("⧗ bee · main:5 db · working");
    let web = at("! bee · main:6 web · asking");
    assert!(here < db && db < web, "{l:#?}");
    assert!(l.iter().any(|x| x == "1 working: bee · db"), "{l:#?}");
    assert!(l.iter().any(|x| x == "1 asking: bee · web"), "{l:#?}");
    assert!(
        l.iter()
            .any(|x| x == "-cee: 2 tabs left out: no fresh answer from it now: not closed"),
        "{l:#?}"
    );
    assert!(
        l.iter().any(|x| x == "host-a: 1 tab · bee: 2 tabs"),
        "{l:#?}"
    );
    let yes = run_of(&m, "y");
    assert!(
        yes.contains("=proj")
            && yes.contains("host-b/12-34/@5/105/w/")
            && yes.contains("host-b/12-34/@6/106/a/"),
        "{yes}"
    );
    assert!(!yes.contains("main"), "{yes}");
    assert!(yes.contains("TMUX_PANE="), "{yes}");
    // no second yes without view tabs
    assert_eq!(run_of(&m, "t"), "");
    let none = asked(Act::Close, Some("proj"), &tabs, &panes, 40);
    let l = lines(&none);
    assert!(
        !l.iter()
            .any(|x| x.contains("bee") || x.contains("by machine") || x.contains("host-a:")),
        "{l:#?}"
    );
    assert!(!run_of(&none, "y").contains("=proj"));
}

/// A remote pill's Close: the one far tab is the title's, its yes closes that one; a view tab of a group: the first yes ends the view here
/// (its session there stays, said), the second names the machine and carries the session there in place of the view tab's own token.
#[test]
fn a_pills_question_and_a_view_tabs_two_yeses() {
    let far = [far_tab("bee", 5, "db", false, false)];
    let ask = Ask {
        act: Act::Close,
        group: None,
        targets: &[],
        panes: &[],
        elsewhere: &[],
        server: SERVER_THEN,
        rows: 40,
        width: 100,
        here: "host-a",
        session: "main",
        far: &far,
        far_out: &[],
        views_far: &[],
    };
    let m = question(&ask, &REACH).expect("a question");
    assert!(m.title.contains("bee · main:5 db"), "{}", m.title);
    assert!(run_of(&m, "y").contains("host-b/12-34/@5/105/-/"));
    // a group with a view tab (window 2) whose session is bee's @5
    let tabs = [tab(1, "alpha", "idle", ""), tab(2, "db", "idle", "bee")];
    let panes = [
        at(1, 1, "idle"),
        pane("@2|%2|1||daneel").expect("a view pane"),
    ];
    let targets: Vec<&Tab> = tabs.iter().collect();
    let views = [(2, far_tab("bee", 5, "db", false, false))];
    let ask = Ask {
        act: Act::Close,
        group: Some("proj"),
        targets: &targets,
        panes: &panes,
        elsewhere: &[],
        server: SERVER_THEN,
        rows: 40,
        width: 100,
        here: "host-a",
        session: "main",
        far: &[],
        far_out: &[],
        views_far: &views,
    };
    let m = question(&ask, &REACH).expect("a question");
    let l = lines(&m);
    assert!(
        l.iter()
            .any(|x| x == "1 view: Close ends it here, its session there stays"),
        "{l:#?}"
    );
    let (first, second) = (run_of(&m, "y"), run_of(&m, "t"));
    assert!(
        first.contains("@2/2") && !first.contains("host-b/"),
        "{first}"
    );
    assert!(
        !second.contains("@2/2")
            && second.contains("@1/1")
            && second.contains("host-b/12-34/@5/105/-/"),
        "{second}"
    );
    assert!(
        l.iter()
            .any(|x| x.starts_with("Close 2 tabs, and the sessions the views show on bee")),
        "{l:#?}"
    );
}
