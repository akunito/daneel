use super::*;

/// On the bar: docs-site of no group, then api (1, 2), then web (3, 4, a view of host-b).
fn tabs() -> Vec<Tab> {
    [
        (5, None, "", "docs-site", ""),
        (1, Some(0), "api", "alpha", ""),
        (2, Some(0), "api", "bravo", ""),
        (3, Some(1), "web", "charlie", ""),
        (4, Some(1), "web", "delta", "host-b"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (id, gi, group, name, machine))| Tab {
        id,
        index: index as u32,
        gi,
        group: (!group.is_empty()).then(|| group.to_owned()),
        name: name.to_owned(),
        machine: machine.to_owned(),
        panes: 1,
        linked: false,
        // bravo and docs-site; charlie asks
        state: match id {
            2 | 5 => "done",
            3 => "ask",
            _ => "",
        }
        .to_owned(),
    })
    .collect()
}

fn on(chosen: &[u32], clicked: Clicked) -> (Vec<u32>, String) {
    let tabs = tabs();
    let targets = acts_on(&tabs, chosen, clicked);
    let title = title(&tabs, &targets, clicked);
    (targets.iter().map(|t| t.id).collect(), title)
}

#[test]
fn a_menu_acts_on_what_its_title_says() {
    let said = |ids: &[u32], t: &str| (ids.to_vec(), t.to_owned());
    // a tab that is not chosen is alone, whatever is chosen
    assert_eq!(on(&[1, 2], Clicked::Tab(5)), said(&[5], "docs-site"));
    // a chosen one is the selection, in the bar's order
    assert_eq!(on(&[2, 5], Clicked::Tab(2)), said(&[5, 2], "2 tabs"));
    assert_eq!(on(&[2], Clicked::Tab(2)), said(&[2], "bravo"));
    assert_eq!(
        on(&[1, 3, 4], Clicked::Tab(1)),
        said(&[1, 3, 4], "3 tabs · 1 whole group · 2 machines")
    );
    assert_eq!(
        on(&[1, 2, 3, 4], Clicked::Tab(1)),
        said(&[1, 2, 3, 4], "4 tabs · 2 whole groups · 2 machines")
    );
    // a group's name is that group
    assert_eq!(
        on(&[], Clicked::Group(0)),
        said(&[1, 2], "api group · 2 tabs")
    );
    assert_eq!(
        on(&[1, 5], Clicked::Group(0)),
        said(&[1, 2], "api group · 2 tabs")
    );
    // wholly chosen and no more: still the group; with others: the selection
    assert_eq!(
        on(&[1, 2], Clicked::Group(0)),
        said(&[1, 2], "api group · 2 tabs")
    );
    assert_eq!(
        on(&[5, 1, 2], Clicked::Group(0)),
        said(&[5, 1, 2], "3 tabs · 1 whole group")
    );
}

fn labels(m: &Menu) -> Vec<&str> {
    m.entries
        .iter()
        .map(|e| match e {
            Entry::Item { label, .. } => label.as_str(),
            Entry::Line => "-",
            Entry::Said { text, .. } => text.as_str(),
        })
        .collect()
}

const REACH: Reach = Reach {
    program: "daneel",
    session: "$0",
    x: "7",
    snooze: 15,
};

fn shown_with(chosen: &[u32], clicked: Clicked, looks: &Looks) -> Vec<String> {
    let tabs = tabs();
    let targets = acts_on(&tabs, chosen, clicked);
    let m = menu(&tabs, &targets, clicked, chosen, looks, &REACH, 80);
    labels(&m).into_iter().map(str::to_owned).collect()
}

fn shown(chosen: &[u32], clicked: Clicked) -> Vec<String> {
    shown_with(chosen, clicked, &Looks::default())
}

#[test]
fn an_item_shows_where_it_holds_and_says_for_how_many() {
    assert_eq!(
        shown(&[], Clicked::Tab(5)),
        [
            "Put in group ▸",
            "Mark seen",
            "Export as ▸",
            "-",
            "Restart…",
            "Close…"
        ]
    );
    assert_eq!(
        shown(&[5, 1, 3], Clicked::Tab(5)),
        [
            "Show side by side in one tab",
            "Put in group ▸",
            "Take out of the group  2 of 3",
            "Mark seen  1 of 3",
            "Snooze 15 m  1 of 3",
            "Export as ▸",
            "-",
            "Restart…",
            "Close…",
            "-",
            "End the selection"
        ]
    );
    // no group there is to join: the submenu still has the new one
    let mut none = tabs();
    none.iter_mut()
        .for_each(|t| (t.group, t.gi, t.state) = (None, None, String::new()));
    let targets = acts_on(&none, &[], Clicked::Tab(5));
    let put = add_menu(&none, &targets, 9, &REACH);
    assert_eq!(labels(&put), ["New group from this…"]);
}

#[test]
fn a_groups_menu_has_its_own_items() {
    assert_eq!(
        shown(&[], Clicked::Group(0)),
        [
            "Select its tabs",
            "Fold",
            "Rename…",
            "Colour ▸",
            "Swap the two",
            "Show side by side in one tab",
            "Put in group ▸",
            "Take out of the group",
            "Mark seen  1 of 2",
            "Export as ▸",
            "-",
            "Restart…",
            "Close…"
        ]
    );
    let mut looks = Looks::default();
    looks.put(
        "api",
        crate::group::Look {
            slot: 0,
            folded: true,
        },
    );
    let folded = shown_with(&[1], Clicked::Group(0), &looks);
    assert_eq!(folded[..2], ["Select its tabs  1 of 2", "Unfold"]);
    // all of it chosen: nothing left to select
    let all = shown(&[1, 2], Clicked::Group(0));
    assert_eq!(all[0], "Fold");
    // a selection of one whole group by a tab's click is a selection, not the group's menu
    assert_eq!(shown(&[1, 2], Clicked::Tab(1))[0], "Swap the two");
}

#[test]
fn two_tabs_swap_in_one_group_and_two_groups_join_and_fold() {
    // of two groups: the bar orders by group, so there is no place to trade, and the item says it
    assert_eq!(
        shown(&[1, 3], Clicked::Tab(1))[0],
        "Swap the two · not in one group"
    );
    let greyed = |chosen: &[u32]| {
        let tabs = tabs();
        let targets = acts_on(&tabs, chosen, Clicked::Tab(chosen[0]));
        let looks = Looks::default();
        let m = menu(
            &tabs,
            &targets,
            Clicked::Tab(chosen[0]),
            chosen,
            &looks,
            &REACH,
            80,
        );
        m.entries.iter().any(
            |e| matches!(e, Entry::Item { label, grey: true, .. } if label.starts_with("Swap")),
        )
    };
    assert!(greyed(&[1, 3]) && !greyed(&[1, 2]));
    let both = shown(&[5, 1, 2, 3, 4], Clicked::Tab(5));
    // the four of this machine side by side first, the view counted out
    assert_eq!(
        both[..3],
        [
            "Show side by side in one tab  4 of 5",
            "Join the groups into one…  4 of 5",
            "Fold the groups"
        ]
    );
    let mut looks = Looks::default();
    let folded = crate::group::Look {
        slot: 0,
        folded: true,
    };
    looks.put("api", folded);
    let one = shown_with(&[1, 2, 3, 4], Clicked::Tab(1), &looks);
    assert_eq!(one[2], "Fold the groups  1 of 2");
    looks.put("web", folded);
    let none = shown_with(&[1, 2, 3, 4], Clicked::Tab(1), &looks);
    assert_eq!(none[2], "Put in group ▸");
}

#[test]
fn the_colours_say_who_has_them() {
    let m = colour_menu("api", 1, 20, &REACH);
    assert_eq!(m.title, "colour of api");
    assert_eq!(m.entries.len(), 9);
    let mut argv = m.argv_for("/dev/pts/1", "7", "%1", 40);
    styled(&mut argv, "api", &[("api", 1), ("web", 2)], 80);
    let of = |slot: &str| {
        argv.iter()
            .find(|a| a.contains("■■■■") && a.ends_with(slot))
            .is_some()
    };
    // its own colour by its name, where the others' are by theirs
    assert!(of(" api") && of(" web"), "{argv:?}");
    assert!(!argv.iter().any(|a| a.contains('✓')), "{argv:?}");
    assert!(!argv.iter().any(|a| a.starts_with("swatch ")), "{argv:?}");
    // no more lines than there is room for
    assert_eq!(colour_menu("api", 1, 3, &REACH).entries.len(), 3);
}

#[test]
fn a_swatchs_names_are_cut_to_the_clients_width() {
    let m = colour_menu("api", 1, 20, &REACH);
    let mut argv = m.argv_for("/dev/pts/1", "7", "%1", 40);
    let long = "a-group-with-a-long-name";
    let other = "x;";
    let shown = [(long, 1), ("web", 1), ("api", 1), (other, 2)];
    styled(&mut argv, "api", &shown, 44);
    let of = |end: &str| argv.iter().find(|a| a.contains("■■■■") && a.ends_with(end));
    // this group's mark first, then the others while they fit
    let first = of("…").expect("cut");
    assert!(
        first.ends_with(" api a-group-with-a-long-name …"),
        "{first}"
    );
    // an argument that ends in `;` ends a command for tmux
    assert!(of(" x\\;").is_some(), "{argv:?}");
}

#[test]
fn add_to_lists_the_groups_that_would_take_one_of_them() {
    let tabs = tabs();
    let of = |ids: &[u32]| {
        tabs.iter()
            .filter(|t| ids.contains(&t.id))
            .collect::<Vec<_>>()
    };
    let m = add_menu(&tabs, &of(&[5, 1]), 9, &REACH);
    assert_eq!(m.title, "put 2 tabs in");
    assert_eq!(
        labels(&m),
        ["api  1 of 2", "web", "-", "New group from these…"]
    );
    // all of them in it already: that group is no choice
    assert_eq!(
        labels(&add_menu(&tabs, &of(&[1, 2]), 9, &REACH)),
        ["web", "-", "New group from these…"]
    );
    // no more lines than there is room for
    // and the new group keeps its line
    assert_eq!(
        labels(&add_menu(&tabs, &of(&[5]), 2, &REACH)),
        ["api", "New group from this…"]
    );
}

#[test]
fn items_carry_ids_and_no_name() {
    let mut tabs = tabs();
    for t in &mut tabs {
        t.name = "';kill-server;'".to_owned();
        if t.group.is_some() {
            t.group = Some("$(id);x y".to_owned());
        }
    }
    let targets = acts_on(&tabs, &[5, 1], Clicked::Tab(5));
    let looks = Looks::default();
    let m = menu(
        &tabs,
        &targets,
        Clicked::Tab(5),
        &[5, 1],
        &looks,
        &REACH,
        80,
    );
    let add = add_menu(&tabs, &targets, 9, &REACH);
    let members = acts_on(&tabs, &[], Clicked::Group(0));
    let group = menu(&tabs, &members, Clicked::Group(0), &[], &looks, &REACH, 80);
    // under 24 columns a group's Rename… is tmux's prompt
    let narrow = menu(&tabs, &members, Clicked::Group(0), &[], &looks, &REACH, 23);
    let colours = colour_menu("api", 1, 9, &REACH);
    let all = m.entries.iter().chain(&add.entries).chain(&narrow.entries);
    for e in all.chain(&group.entries).chain(&colours.entries) {
        let Entry::Item { label, run, .. } = e else {
            continue;
        };
        assert!(
            !run.as_str().contains("kill-server") && !run.as_str().contains("$(id)"),
            "{label}: {}",
            run.as_str()
        );
    }
}

#[test]
fn a_line_of_the_list_is_read_name_last() {
    let tab = row("@3|2|1|1|host-b|done|2|1|a|b").expect("a tab");
    assert_eq!(
        (tab.state.as_str(), tab.panes, tab.linked),
        ("done", 2, false)
    );
    // a session group counts once: 2 is another session
    assert!(row("@3|2|1|1|||1|2|a").expect("a tab").linked);
    assert_eq!((tab.id, tab.index, tab.gi), (3, 2, Some(1)));
    assert_eq!((tab.machine.as_str(), tab.name.as_str()), ("host-b", "a|b"));
    // a view that the bar leaves out
    assert_eq!(row("@3|2|||host-b||1|1|x"), None);
    // no pane count, no sessions' count: no tab, rather than one counted wrong
    assert_eq!(row("@3|2|1|1|||x|1|a"), None);
    assert_eq!(row("@3|2|1|1|||1|x|a"), None);
    assert_eq!(number("$0:@7"), Some(7));
}

/// The windows in the command of the item whose label begins so.
fn carried(m: &Menu, label: &str) -> Vec<u32> {
    let run = m.entries.iter().find_map(|e| match e {
        Entry::Item { label: l, run, .. } if l.starts_with(label) => Some(run.as_str()),
        _ => None,
    });
    let run = run.expect("an item of that label");
    run.split("$0:@")
        .skip(1)
        .filter_map(|w| {
            let end = w.find(|c: char| !c.is_ascii_digit()).unwrap_or(w.len());
            w[..end].parse().ok()
        })
        .collect()
}

/// An item that says `N of M` acts on those N.
#[test]
fn an_item_carries_only_the_tabs_it_holds_for() {
    let tabs = tabs();
    let of = |chosen: &[u32]| {
        let targets = acts_on(&tabs, chosen, Clicked::Tab(chosen[0]));
        let m = menu(
            &tabs,
            &targets,
            Clicked::Tab(chosen[0]),
            chosen,
            &Looks::default(),
            &REACH,
            80,
        );
        (targets, m)
    };
    // docs-site (no group, done), alpha, bravo (done), charlie, delta
    let (_, m) = of(&[5, 1, 2, 3, 4]);
    assert_eq!(carried(&m, "Join"), [1, 2, 3, 4]);
    assert_eq!(carried(&m, "Take out"), [1, 2, 3, 4]);
    assert_eq!(carried(&m, "Mark seen"), [5, 2]);
    // Snooze the one that asks; Export as ▸ every one
    assert_eq!(carried(&m, "Snooze"), [3]);
    assert_eq!(carried(&m, "Export as"), [5, 1, 2, 3, 4]);
    // one window of each open group
    assert_eq!(carried(&m, "Fold the groups"), [1, 3]);
    let (targets, _) = of(&[5, 1]);
    let add = add_menu(&tabs, &targets, 9, &REACH);
    assert_eq!(carried(&add, "api"), [5]);
    assert_eq!(carried(&add, "web"), [5, 1]);
}

/// Export as ▸ over several: a format each, a file each, the tabs by their ids; no copy, as a clipboard holds one text.
#[test]
fn export_over_several_offers_the_formats_and_carries_ids() {
    let mut tabs = tabs();
    tabs[1].name = "';kill-server;'".to_owned();
    let targets: Vec<&Tab> = tabs.iter().filter(|t| [5, 1].contains(&t.id)).collect();
    let m = export_menu(&targets, "~/x", &REACH);
    assert_eq!(m.title, "export 2 tabs as");
    assert_eq!(
        labels(&m),
        [
            "Plain text · the pane",
            "Markdown transcript",
            "Rebuilt screen · its colours",
            "-",
            "saved to ~/x"
        ]
    );
    for (label, format) in [("Plain", "txt"), ("Markdown", "md"), ("Rebuilt", "ansi")] {
        assert_eq!(carried(&m, label), [5, 1]);
        let run = m
            .entries
            .iter()
            .find_map(|e| match e {
                Entry::Item { label: l, run, .. } if l.starts_with(label) => Some(run.as_str()),
                _ => None,
            })
            .expect("an item");
        assert!(
            run.contains(&format!("bar-menu export {format} '\\$0:@5' '\\$0:@1'")),
            "{run}"
        );
        assert!(!run.contains("kill-server"), "{run}");
    }
    let one = export_menu(&targets[..1], "~/x", &REACH);
    assert_eq!(one.title, "export docs-site as");
}

/// An item is taken as the button comes up, so that a menu it opens does not get that release.
#[test]
fn the_bar_menus_take_their_items_on_the_release() {
    let m = colour_menu("api", 1, 9, &REACH);
    let mut argv = m.argv_for("/dev/pts/1", "7", "%1", 40);
    on_release(&mut argv);
    assert_eq!(argv[..2], ["display-menu", "-M"]);
}

fn fitted(chosen: &[u32], clicked: Clicked, rows: usize, elsewhere: &[&str]) -> Vec<String> {
    let tabs = tabs();
    let targets = acts_on(&tabs, chosen, clicked);
    let mut m = menu(
        &tabs,
        &targets,
        clicked,
        chosen,
        &Looks::default(),
        &REACH,
        80,
    );
    fit(&mut m.entries, rows, elsewhere);
    labels(&m).into_iter().map(str::to_owned).collect()
}

/// A short room takes the rules first, then a group's items that are elsewhere too (Fold, Select its tabs, Colour ▸, one by one), then Show
/// side by side, Export as ▸ and Snooze, then the bottom, never Close….
#[test]
fn a_short_room_takes_the_rules_then_what_is_elsewhere_then_the_bottom_never_close() {
    let whole = fitted(&[5], Clicked::Group(0), 99, &ELSEWHERE);
    assert_eq!(whole.len(), 15, "{whole:?}");
    assert_eq!(fitted(&[5], Clicked::Group(0), 15, &ELSEWHERE), whole);
    let ruled = [
        "Select its tabs",
        "Fold",
        "Rename…",
        "Colour ▸",
        "Swap the two",
        "Show side by side in one tab",
        "Put in group ▸",
        "Take out of the group",
        "Mark seen  1 of 2",
        "Export as ▸",
        "Restart…",
        "Close…",
        "End the selection",
    ];
    assert_eq!(fitted(&[5], Clicked::Group(0), 14, &ELSEWHERE), ruled);
    assert_eq!(fitted(&[5], Clicked::Group(0), 13, &ELSEWHERE), ruled);
    // Fold goes first, then Select its tabs, then Colour ▸
    let one = fitted(&[5], Clicked::Group(0), 12, &ELSEWHERE);
    assert_eq!(one[..2], ["Select its tabs", "Rename…"], "{one:?}");
    let two = fitted(&[5], Clicked::Group(0), 11, &ELSEWHERE);
    assert_eq!(two[..2], ["Rename…", "Colour ▸"], "{two:?}");
    let side = fitted(&[5], Clicked::Group(0), 10, &ELSEWHERE);
    assert_eq!(
        side[..3],
        ["Rename…", "Swap the two", "Show side by side in one tab"],
        "{side:?}"
    );
    // then Show side by side, after which the room is as it was before it came
    assert_eq!(
        fitted(&[5], Clicked::Group(0), 9, &ELSEWHERE)[..3],
        ["Rename…", "Swap the two", "Put in group ▸"]
    );
    let old = [
        "Select its tabs",
        "Fold",
        "Rename…",
        "Colour ▸",
        "Swap the two",
        "Put in group ▸",
        "Take out of the group",
        "Mark seen  1 of 2",
        "Export as ▸",
        "Restart…",
        "Close…",
        "End the selection",
    ];
    // without it the list of before, with the rules gone
    assert_eq!(
        ruled
            .iter()
            .filter(|l| !l.starts_with("Show side"))
            .copied()
            .collect::<Vec<_>>(),
        old
    );
    let three = fitted(&[5], Clicked::Group(0), 9, &ELSEWHERE);
    assert_eq!(
        three,
        [
            "Rename…",
            "Swap the two",
            "Put in group ▸",
            "Take out of the group",
            "Mark seen  1 of 2",
            "Export as ▸",
            "Restart…",
            "Close…",
            "End the selection"
        ]
    );
    // then Export as ▸, which stands above Restart…
    let four = fitted(&[5], Clicked::Group(0), 8, &ELSEWHERE);
    assert_eq!(
        four,
        [
            "Rename…",
            "Swap the two",
            "Put in group ▸",
            "Take out of the group",
            "Mark seen  1 of 2",
            "Restart…",
            "Close…",
            "End the selection"
        ]
    );
    // then the bottom up, Close… kept
    assert_eq!(
        fitted(&[5], Clicked::Group(0), 6, &ELSEWHERE),
        [
            "Rename…",
            "Swap the two",
            "Put in group ▸",
            "Take out of the group",
            "Mark seen  1 of 2",
            "Close…"
        ]
    );
    assert_eq!(fitted(&[5], Clicked::Group(0), 1, &ELSEWHERE), ["Close…"]);
    assert_eq!(fitted(&[5], Clicked::Group(0), 0, &ELSEWHERE), ["Close…"]);
    // a selection's menu has nothing of a group's: after its rules, the bottom
    assert_eq!(
        fitted(&[1, 5], Clicked::Tab(1), 4, &[]),
        [
            "Swap the two · not in one group",
            "Put in group ▸",
            "Take out of the group  1 of 2",
            "Close…"
        ]
    );
}

/// A group's Rename… is the tab's line editor where the client has its 24 columns, and tmux's prompt where it has not.
#[test]
fn a_groups_rename_is_the_line_editor_where_it_fits() {
    let tabs = tabs();
    let members = acts_on(&tabs, &[], Clicked::Group(0));
    let rename = |columns| {
        let m = menu(
            &tabs,
            &members,
            Clicked::Group(0),
            &[],
            &Looks::default(),
            &REACH,
            columns,
        );
        m.entries
            .into_iter()
            .find_map(|e| match e {
                Entry::Item { key: "r", run, .. } => Some(run.as_str().to_owned()),
                _ => None,
            })
            .expect("Rename…")
    };
    let wide = rename(24);
    assert!(
        wide.split(' ').take(2).eq(["run-shell", "-b"])
            && wide.contains("daneel bar-menu rename @1 "),
        "{wide}"
    );
    let narrow = rename(23);
    assert!(
        narrow.split(' ').next() == Some("command-prompt")
            && narrow.contains("rename the group to ›"),
        "{narrow}"
    );
}

/// About 230 chosen tabs made a menu tmux refused as "command too long" (research, read): the person is told how many tabs, before tmux is
/// asked; a few go as they did.
#[test]
fn too_many_chosen_tabs_are_said_as_tabs() {
    let make = |n: u32| -> Vec<Tab> {
        (1..=n)
            .map(|id| Tab {
                id,
                index: id - 1,
                gi: None,
                group: None,
                name: format!("tab-{id}"),
                machine: String::new(),
                state: String::new(),
                panes: 1,
                linked: false,
            })
            .collect()
    };
    let argv_of = |n: u32| {
        let tabs = make(n);
        let chosen: Vec<u32> = (1..=n).collect();
        let targets = acts_on(&tabs, &chosen, Clicked::Tab(1));
        let mut m = menu(
            &tabs,
            &targets,
            Clicked::Tab(1),
            &chosen,
            &group::looks(),
            &REACH,
            120,
        );
        fit(&mut m.entries, 40, &[]);
        (m.argv_for("/dev/pts/1", "7", "%1", 42), targets.len())
    };
    // measured here: 35 words whatever the count, 671 bytes at 5 tabs, 11522 at 1000, 35522 at 3000 (short ids and program path; real ones
    // are longer, so the research's ~230)
    let (few, n) = argv_of(5);
    assert_eq!(too_long(&few, n, false), None);
    let (many, n) = argv_of(3000);
    let words: Vec<&str> = many.iter().map(String::as_str).collect();
    assert!(
        crate::bar::cost(&words) > crate::bar::ARGV_MAX || words.len() > crate::bar::ARGV_WORDS,
        "the case is past tmux's limit"
    );
    assert_eq!(
        too_long(&many, n, false).as_deref(),
        Some("too many tabs chosen for one menu (3000): choose fewer")
    );
    assert_eq!(
        too_long(&many, n, true).as_deref(),
        Some("too many tabs in this group for one menu (3000)"),
        "a group's click: nobody chose them"
    );
}

/// A group's Rename… takes out its client's records of DANEEL_RENAMES and no other client's: a name that another begins with, or that a `.`
/// would match, keeps its own; the blank left alone is no variable (bar.nix `renames` writes the same records for a tab).
#[test]
fn a_clients_unmark_takes_its_own_records_alone() {
    assert_eq!(
        unmarked("/dev/pts/1.b"),
        "#{s| /dev/pts/1[.]b[@^][0-9]*||:DANEEL_RENAMES}"
    );
    if !daneel_lab::tmux_present() {
        return;
    }
    let t = daneel_lab::Server::start("unmark");
    let after = |value: &str, client: &str| {
        t.ok(&["set-environment", "-gh", RENAMES, value]);
        let unmark = unmarked(client);
        let words = [
            "set-environment",
            "-ghF",
            RENAMES,
            &unmark,
            ";",
            "if-shell",
            "-F",
            UNMARKED,
            "set-environment -gu DANEEL_RENAMES",
        ];
        t.ok(&words);
        t.ok(&["show-environment", "-gh"])
            .lines()
            .find_map(|l| l.strip_prefix("DANEEL_RENAMES="))
            .map(str::to_owned)
    };
    let all = " /dev/pts/1^7 a.b@2 axb@3 /dev/pts/10@4 /dev/pts/1@5 ";
    assert_eq!(
        after(all, "/dev/pts/1").as_deref(),
        Some(" a.b@2 axb@3 /dev/pts/10@4 ")
    );
    assert_eq!(
        after(all, "a.b").as_deref(),
        Some(" /dev/pts/1^7 axb@3 /dev/pts/10@4 /dev/pts/1@5 ")
    );
    assert_eq!(after(" /dev/pts/1^7 ", "/dev/pts/1"), None);
    // a client with no record changes nothing
    assert_eq!(after(all, "/dev/pts/2").as_deref(), Some(all));
    // gone already (the hook took the last record while the list was open): no variable, not an empty one
    t.ok(&["set-environment", "-gu", RENAMES]);
    let unmark = unmarked("/dev/pts/1");
    let words = [
        "set-environment",
        "-ghF",
        RENAMES,
        &unmark,
        ";",
        "if-shell",
        "-F",
        UNMARKED,
        "set-environment -gu DANEEL_RENAMES",
    ];
    t.ok(&words);
    let left = t.ok(&["show-environment", "-gh"]);
    assert!(!left.contains("DANEEL_RENAMES"), "{left}");
}

fn far(host: &str, pane: u32, named: &str, state: &str) -> Far {
    Far {
        key: format!("{host}/100-200/{pane}"),
        label: host.replace("host-", "h"),
        named: named.to_owned(),
        state: state.to_owned(),
        snoozed: false,
        group: None,
        others: 0,
        out: None,
    }
}

fn shown_far(chosen: &[u32], far: &[Far], clicked: Clicked) -> (String, Vec<String>, Menu) {
    let tabs = tabs();
    let targets = acts_on_with(&tabs, chosen, far.len(), clicked);
    let m = menu_with(
        &tabs,
        &targets,
        far,
        clicked,
        chosen,
        &Looks::default(),
        &REACH,
        80,
    );
    let shown = labels(&m).into_iter().map(str::to_owned).collect();
    (m.title.clone(), shown, m)
}

/// The selection's menu with other machines' sessions in it (remote pills chosen): each listed machine first under the title; Put in group ▸,
/// Mark seen and Snooze take theirs too, by key (plans' B4: far_group, their agents' `seen`, this machine's service); Export, Restart and
/// Close act on this machine's tabs alone, counted against them all, and the line under the items says why. Negative: with the remote
/// sessions left out of `all`, the counts said `1 of 1` and the first assertion of the items was red; with `groupable` left out of Put in
/// group ▸'s count, it said `1 of 3`.
#[test]
fn a_selection_lists_other_machines_sessions_machine_first() {
    let fars = [
        far("host-c", 7, "main:3 db", "ask"),
        far("host-c", 8, "main:4 web", "done"),
    ];
    let (title, shown, m) = shown_far(&[5], &fars, Clicked::Tab(5));
    assert_eq!(title, "3 tabs · 2 machines");
    assert_eq!(
        shown,
        [
            "hc · main:3 db",
            "hc · main:4 web",
            "-",
            "Show side by side in one tab · this machine's tabs only",
            "Put in group ▸",
            "Mark seen  2 of 3",
            "Snooze 15 m  1 of 3",
            "Export as ▸  1 of 3",
            "-",
            "Restart…  1 of 3",
            "Close…",
            "Export, Restart and side by side: only on each tab's own machine",
            "-",
            "End the selection"
        ]
    );
    let run = |k: &str| {
        m.entries
            .iter()
            .find_map(|e| match e {
                Entry::Item { key, run, .. } if *key == k => Some(run.as_str().to_owned()),
                _ => None,
            })
            .expect("the item")
    };
    assert!(
        run("p").contains("bar-menu add-menu '\\$0' 7 '\\$0:@5' host-c/100-200/7 host-c/100-200/8"),
        "{}",
        run("p")
    );
    assert!(
        run("x").contains("bar-menu seen '\\$0:@5' host-c/100-200/8 "),
        "{}",
        run("x")
    );
    let snooze = m
        .entries
        .iter()
        .find_map(|e| match e {
            Entry::Item { key: "z", run, .. } => Some(run.as_str().to_owned()),
            _ => None,
        })
        .expect("Snooze");
    assert!(
        snooze.contains("bar-menu snooze host-c/100-200/7 "),
        "{snooze}"
    );
    // a right click on a chosen remote pill is the whole selection: the chosen tabs with it
    let (title, ..) = shown_far(&[5, 1], &fars[..1], Clicked::Remote);
    assert_eq!(
        title,
        "3 tabs · 1 whole group · 2 machines".replace(" · 1 whole group", "")
    );
    // a tab that is not chosen is alone, its menu without them
    let tabs = tabs();
    assert!(!of_selection(&tabs, &[5], 1, Clicked::Tab(1)));
    assert!(of_selection(&tabs, &[5], 1, Clicked::Tab(5)));
    // a group wholly chosen with a remote session beside it: the selection's
    assert!(of_selection(&tabs, &[1, 2], 1, Clicked::Group(0)));
    assert!(!of_selection(&tabs, &[1, 2], 0, Clicked::Group(0)));
}

/// Only other machines' sessions chosen: Put in group ▸, Take out where it is in a group, Mark seen and Snooze act there; Export, Restart and
/// Close are dim and say they are its own machine's; a machine that cannot be grouped from here (streamed, an older agent) has Put in group
/// ▸ dim with its reason. Negative: with Export's `dim` an item, it ran `export-menu` with no tab and this test was red.
#[test]
fn a_selection_of_other_machines_alone_is_grouped_seen_and_snoozed_there() {
    let mut grouped = far("host-c", 7, "main:3 db", "ask");
    grouped.group = Some("ops".into());
    let one = [grouped];
    let (title, shown, m) = shown_far(&[], &one, Clicked::Remote);
    assert_eq!(title, "hc · main:3 db");
    assert_eq!(
        shown,
        [
            "Put in group ▸",
            "Take out of the group",
            "Snooze 15 m",
            "Export as ▸ · on hc: only on its own machine",
            "-",
            "Restart… · on hc: only on its own machine",
            "Close…",
            "-",
            "End the selection"
        ]
    );
    let greyed: Vec<&str> = m
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Item {
                key,
                grey: true,
                run,
                ..
            } => {
                assert!(run.as_str().is_empty());
                Some(*key)
            }
            _ => None,
        })
        .collect();
    assert_eq!(greyed, ["e", "R"]); // Close reaches other machines' tabs: its question says what it leaves out
    let mut old = far("host-d", 1, "", "");
    old.out = Some(crate::far_group::TOO_OLD);
    let two = [far("host-c", 7, "main:3 db", "done"), old];
    let (title, shown, _) = shown_far(&[], &two, Clicked::Remote);
    assert_eq!(title, "2 tabs · 2 machines");
    assert_eq!(&shown[..3], ["hc · main:3 db", "hd", "-"]);
    for line in [
        "Put in group ▸  1 of 2",
        "Mark seen  1 of 2",
        "Export as ▸ · only on each tab's own machine",
    ] {
        assert!(shown.contains(&line.to_owned()), "{line}: {shown:?}");
    }
    assert!(!shown.iter().any(|s| s.starts_with("Snooze")), "{shown:?}");
    // none of them can be grouped from here: dim, with the first one's reason
    let mut streamed = far("host-s", 2, "", "done");
    streamed.out = Some(crate::far_group::STREAMED);
    let (_, shown, _) = shown_far(&[], &[streamed], Clicked::Remote);
    assert!(
        shown.contains(&"Put in group ▸ · hs is streamed: only on its own machine".to_owned()),
        "{shown:?}"
    );
    assert!(
        shown.contains(&"Mark seen · hs is streamed: only on its own machine".to_owned()),
        "{shown:?}"
    );
}

/// Put in group ▸ over a selection with other machines' sessions: each group, this machine's and then those only other machines have (named
/// by a member's key), takes the tabs and sessions not in it already, by their keys; a line says first how many can be grouped of how many
/// and why not the others (L2's "2 of 3: …"), and one says that a remote session's window takes its other panes along. Negative: with the
/// count-out line left out, `1 of 3: …` was not there; with `elsewhere` not listed, ops had no line.
#[test]
fn put_in_group_takes_other_machines_sessions_and_counts_out_the_rest() {
    let tabs = tabs();
    let targets: Vec<&Tab> = tabs.iter().filter(|t| t.id == 5).collect();
    let mut along = far("host-c", 7, "main:3 db", "");
    along.others = 2;
    along.group = Some("web".into());
    let mut old = far("host-d", 1, "main:0 x", "");
    old.out = Some(crate::far_group::TOO_OLD);
    let fars = [along, old];
    let m = add_menu_with(
        &tabs,
        &targets,
        &fars,
        &[("ops", "host-c/100-200/9"), ("api", "host-c/100-200/3")],
        9,
        &REACH,
    );
    assert_eq!(m.title, "put 3 tabs in");
    assert_eq!(
        labels(&m),
        [
            "2 of 3: hd's agent is older: update it there",
            "hc · main:3 db: 2 more panes of its window go along",
            "api",
            "web  1 of 2",
            "ops",
            "-",
            "New group from these…"
        ]
    );
    let run = |label: &str| {
        m.entries
            .iter()
            .find_map(|e| match e {
                Entry::Item { label: l, run, .. } if l == label => Some(run.as_str().to_owned()),
                _ => None,
            })
            .expect("the item")
    };
    assert!(
        run("api").contains("bar-menu add @1 '\\$0:@5' host-c/100-200/7"),
        "{}",
        run("api")
    );
    // host-c's session is in web already: the docs tab alone
    let web = run("web  1 of 2");
    assert!(
        web.contains("bar-menu add @3 '\\$0:@5'") && !web.contains("host-c"),
        "{web}"
    );
    assert!(
        run("ops").contains("bar-menu add host-c/100-200/9 '\\$0:@5' host-c/100-200/7"),
        "{}",
        run("ops")
    );
    assert!(!run("ops").contains("host-d"), "{}", run("ops"));
}

/// A selection's other machines' sessions by their keys, each checked, a machine of the configuration's and not this one, named as the
/// service has it; one the service has no more is left out.
#[test]
fn far_sessions_are_read_by_checked_keys() {
    let config = daneel_core::config::from_value(
        daneel_json::parse(
            r#"{"hosts":{"host-a":{},"host-b":{"alias":"bee"}},"self":{"name":"host-a"}}"#,
        )
        .expect("JSON"),
    )
    .expect("valid");
    let keys: Vec<String> = [
        "host-b/100-200/7",
        "host-b/100-200/8",
        "host-a/1-2/3",
        "host-z/1-2/3",
        "host-b/1#{pid}-2/7",
    ]
    .map(str::to_owned)
    .into();
    let unanswered = far_of(&config, &keys, None);
    let got: Vec<(&str, &str)> = unanswered
        .iter()
        .map(|f| (f.key.as_str(), f.label.as_str()))
        .collect();
    assert_eq!(
        got,
        [("host-b/100-200/7", "bee"), ("host-b/100-200/8", "bee")]
    );
    let mut p = crate::panel::PaneRow {
        claude_session: None,
        degree: daneel_core::state::Degree::None,
        why: daneel_core::state::Why::NoAgent,
        last: None,
        group: None,
        group_said: false,
        roles: Vec::new(),
        usage: crate::panel::Usage::None,
        review: None,
        question: None,
        session: "main".into(),
        window: 3,
        pane_id: 7,
        window_name: "db".into(),
        command: "claude".into(),
        state: Some(daneel_core::state::AgentState::Blocked(
            daneel_core::state::Block::Question,
        )),
        path: "/".into(),
        title: String::new(),
        activity: 0,
        since: 0,
        since_least: false,
        snoozed: 0,
        active: true,
        tab: 1,
    };
    p.snoozed = 5;
    let h = crate::panel::HostPanes {
        name: "host-b".into(),
        health: crate::panel::Health::Ok,
        age: None,
        server: Some(crate::panel::ServerId {
            pid: 100,
            start_time: 200,
        }),
        panes: vec![p],
        rejected: 0,
        stale: crate::Stale::DEFAULT,
        asleep_since: None,
        unanswered_since: None,
        down: None,
        missed: Vec::new(),
        ended: Vec::new(),
        ended_since: 0,
        usage: false,
        can_group: None,
        can_group_if: None,
        can_move: None,
        can_close: None,
    };
    let answered = far_of(&config, &keys, Some(std::slice::from_ref(&h)));
    assert_eq!(answered.len(), 1, "{answered:?}");
    assert_eq!(
        (
            answered[0].named.as_str(),
            answered[0].state.as_str(),
            answered[0].snoozed
        ),
        ("main:3 db", "ask", true)
    );
}

/// A chosen session of a machine that has left the configuration since is gone (pane_gone), not a usage error: the words were right.
#[test]
fn a_far_key_of_a_machine_gone_from_the_configuration_is_gone() {
    let dir = std::env::temp_dir().join(format!("daneel-snooze-gone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let conf = dir.join("config.toml");
    std::fs::write(&conf, "").expect("write");
    let config = daneel_core::config::load_file(&conf).expect("config");
    let got = snooze_each(&config, &dir, &["host-z/123-456/7"]);
    std::fs::remove_dir_all(&dir).expect("rm");
    let e = got[0].as_ref().expect_err("gone");
    assert_eq!(e.code, Code::PaneGone, "{e:?}");
}

/// Show side by side in one tab: offered over two to four of this machine's tabs, with "n of m" where views or other machines' sessions are
/// among them and carrying this machine's alone; dim with why over more, over more than four panes, or with fewer than two of this machine.
#[test]
fn side_by_side_holds_for_two_to_four_of_this_machine() {
    let side = |m: &Menu| {
        m.entries.iter().find_map(|e| match e {
            Entry::Item {
                label, run, grey, ..
            } if label.starts_with("Show side by side") => {
                Some((label.clone(), *grey, run.as_str().to_owned()))
            }
            _ => None,
        })
    };
    let over = |tabs: &[Tab], chosen: &[u32], clicked: Clicked, far: &[Far]| {
        let targets = acts_on_with(tabs, chosen, far.len(), clicked);
        let m = menu_with(
            tabs,
            &targets,
            far,
            clicked,
            chosen,
            &Looks::default(),
            &REACH,
            80,
        );
        (side(&m), m)
    };
    let tabs = tabs();
    // two of a group, by its name or chosen
    let (two, m) = over(&tabs, &[], Clicked::Group(0), &[]);
    let (label, grey, _) = two.expect("offered");
    assert_eq!(
        (label.as_str(), grey),
        ("Show side by side in one tab", false)
    );
    assert_eq!(carried(&m, "Show side by side"), [1, 2]);
    assert!(
        m.entries.iter().any(
            |e| matches!(e, Entry::Item { label, key: "v", .. } if label.starts_with("Show side"))
        ),
        "its key"
    );
    // four of this machine and a view: the four, said as 4 of 5
    let (four, m) = over(&tabs, &[5, 1, 2, 3, 4], Clicked::Tab(5), &[]);
    assert_eq!(
        four.expect("offered").0,
        "Show side by side in one tab  4 of 5"
    );
    assert_eq!(carried(&m, "Show side by side"), [5, 1, 2, 3]);
    // one of this machine and a view (web's group): dim, why, nothing run
    let (web, _) = over(&tabs, &[], Clicked::Group(1), &[]);
    let (label, grey, run) = web.expect("dim");
    assert_eq!(
        (label.as_str(), grey, run.as_str()),
        (
            "Show side by side in one tab · this machine's tabs only",
            true,
            ""
        )
    );
    // one tab alone: not offered
    assert_eq!(over(&tabs, &[], Clicked::Tab(5), &[]).0, None);
    // one of this machine and another machine's session
    let f = [far("host-b", 7, "main:1 db", "ask")];
    let (with_far, _) = over(&tabs, &[5], Clicked::Tab(5), &f);
    assert_eq!(
        with_far.expect("dim").0,
        "Show side by side in one tab · this machine's tabs only"
    );
    let (two_far, m) = over(&tabs, &[5, 1], Clicked::Tab(5), &f);
    assert_eq!(
        two_far.expect("offered").0,
        "Show side by side in one tab  2 of 3"
    );
    assert_eq!(carried(&m, "Show side by side"), [5, 1]);
    // five of this machine
    let mut five = tabs.clone();
    five[4].machine = String::new();
    let (many, _) = over(&five, &[5, 1, 2, 3, 4], Clicked::Tab(5), &[]);
    let (label, grey, _) = many.expect("dim");
    assert_eq!(
        (label.as_str(), grey),
        ("Show side by side in one tab · 5 tabs, at most 4", true)
    );
    // the tabs' own splits count: 3 + 2 panes
    let mut split = tabs.clone();
    split[1].panes = 3;
    split[2].panes = 2;
    let (panes, _) = over(&split, &[], Clicked::Group(0), &[]);
    assert_eq!(
        panes.expect("dim").0,
        "Show side by side in one tab · 5 panes, at most 4"
    );
}

/// A group's name whose group has tabs on other machines too (far.rs `there`): its title counts them, each machine's line is under the
/// group's own items, and Take out of the group runs `out-group` by its name (every machine, read when chosen), not `out` over this
/// machine's tabs; Rename… stays the same line, whose verb renames everywhere. A selection's menu and a tab's never take them. Negative: with
/// `there_tabs > 0` left out of Take out, its run was `out` with api's two tabs here.
#[test]
fn a_groups_menu_counts_and_takes_out_its_tabs_on_other_machines() {
    let tabs = tabs();
    let there = [far::There {
        label: "bee".into(),
        keys: vec!["host-b/1-2/3".into(), "host-b/1-2/5".into()],
    }];
    let looks = Looks::default();
    let menu_of = |chosen: &[u32], clicked| {
        let targets = acts_on(&tabs, chosen, clicked);
        menu_there(
            &tabs,
            &targets,
            &[],
            &there,
            clicked,
            chosen,
            &looks,
            &REACH,
            80,
        )
    };
    let m = menu_of(&[], Clicked::Group(0));
    assert_eq!(m.title, "api group · 4 tabs");
    let shown = labels(&m);
    assert_eq!(
        &shown[..6],
        [
            "Select its tabs",
            "Fold",
            "Rename…",
            "Colour ▸",
            "bee · 2 tabs",
            "-"
        ],
        "{shown:?}"
    );
    let run = |m: &Menu, label: &str| {
        m.entries
            .iter()
            .find_map(|e| match e {
                Entry::Item { label: l, run, .. } if l == label => Some(run.as_str().to_owned()),
                _ => None,
            })
            .expect("that item")
    };
    let out = run(&m, "Take out of the group");
    assert!(out.contains("out-group") && out.contains("api"), "{out}");
    assert!(carried(&m, "Take out").is_empty(), "{out}");
    assert!(run(&m, "Rename…").contains("rename"));
    // a tab's menu: this machine's alone, as before
    let m = menu_of(&[], Clicked::Tab(1));
    assert!(!labels(&m).contains(&"bee · 2 tabs"));
    assert_eq!(carried(&m, "Take out"), [1]);
}
