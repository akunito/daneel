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
        // bravo and docs-site
        done: id == 2 || id == 5,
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
    // the tab menu's Group ▸ is of its tab, chosen or not
    assert_eq!(on(&[1, 2], Clicked::One(1)), said(&[1], "alpha"));
}

fn labels(m: &Menu) -> Vec<&str> {
    m.entries
        .iter()
        .map(|e| match e {
            Entry::Item { label, .. } => label.as_str(),
            Entry::Line => "-",
        })
        .collect()
}

const REACH: Reach = Reach {
    program: "daneel",
    session: "$0",
    x: "7",
};

fn shown_with(chosen: &[u32], clicked: Clicked, looks: &Looks) -> Vec<String> {
    let tabs = tabs();
    let targets = acts_on(&tabs, chosen, clicked);
    let m = menu(&tabs, &targets, clicked, chosen, looks, &REACH);
    labels(&m).into_iter().map(str::to_owned).collect()
}

fn shown(chosen: &[u32], clicked: Clicked) -> Vec<String> {
    shown_with(chosen, clicked, &Looks::default())
}

#[test]
fn an_item_shows_where_it_holds_and_says_for_how_many() {
    assert_eq!(
        shown(&[], Clicked::Tab(5)),
        ["New group with this…", "Add to ▸", "Mark seen"]
    );
    assert_eq!(
        shown(&[5, 1, 3], Clicked::Tab(5)),
        [
            "New group with these…",
            "Add to ▸",
            "Take out of the group  2 of 3",
            "Mark seen  1 of 3",
            "-",
            "End the selection"
        ]
    );
    // no group there is to join: no Add to
    let mut none = tabs();
    none.iter_mut()
        .for_each(|t| (t.group, t.gi, t.done) = (None, None, false));
    let targets = acts_on(&none, &[], Clicked::Tab(5));
    let m = menu(
        &none,
        &targets,
        Clicked::Tab(5),
        &[],
        &Looks::default(),
        &REACH,
    );
    assert_eq!(labels(&m), ["New group with this…"]);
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
            "New group with these…",
            "Add to ▸",
            "Take out of the group",
            "Mark seen  1 of 2"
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
    // of two groups: the bar orders by group, so there is no place to trade
    assert!(!shown(&[1, 3], Clicked::Tab(1)).contains(&"Swap the two".to_owned()));
    let both = shown(&[5, 1, 2, 3, 4], Clicked::Tab(5));
    assert_eq!(
        both[..2],
        ["Join the groups into one…  4 of 5", "Fold the groups"]
    );
    let mut looks = Looks::default();
    let folded = crate::group::Look {
        slot: 0,
        folded: true,
    };
    looks.put("api", folded);
    let one = shown_with(&[1, 2, 3, 4], Clicked::Tab(1), &looks);
    assert_eq!(one[1], "Fold the groups  1 of 2");
    looks.put("web", folded);
    let none = shown_with(&[1, 2, 3, 4], Clicked::Tab(1), &looks);
    assert_eq!(none[1], "New group with these…");
}

#[test]
fn the_colours_say_who_has_them() {
    let m = colour_menu("api", 1, 20, &REACH);
    assert_eq!(m.title, "colour of api");
    assert_eq!(m.entries.len(), 9);
    let mut argv = m.argv_for("/dev/pts/1", "7", "%1", 40);
    styled(&mut argv, "api", &[("api", 1), ("web", 2)]);
    let of = |slot: &str| {
        argv.iter()
            .find(|a| a.contains("■■■■") && a.ends_with(slot))
            .is_some()
    };
    assert!(of(" ✓") && of(" web"), "{argv:?}");
    assert!(!argv.iter().any(|a| a.starts_with("swatch ")), "{argv:?}");
    // no more lines than there is room for
    assert_eq!(colour_menu("api", 1, 3, &REACH).entries.len(), 3);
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
    assert_eq!(m.title, "add 2 tabs to");
    assert_eq!(labels(&m), ["▸ api  1 of 2", "▸ web"]);
    // all of them in it already: that group is no choice
    assert_eq!(labels(&add_menu(&tabs, &of(&[1, 2]), 9, &REACH)), ["▸ web"]);
    // no more lines than there is room for
    assert_eq!(labels(&add_menu(&tabs, &of(&[5]), 1, &REACH)), ["▸ api"]);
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
    let m = menu(&tabs, &targets, Clicked::Tab(5), &[5, 1], &looks, &REACH);
    let add = add_menu(&tabs, &targets, 9, &REACH);
    let members = acts_on(&tabs, &[], Clicked::Group(0));
    let group = menu(&tabs, &members, Clicked::Group(0), &[], &looks, &REACH);
    let colours = colour_menu("api", 1, 9, &REACH);
    let all = m.entries.iter().chain(&add.entries);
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
    let tab = row("@3|2|1|1|host-b|done|a|b").expect("a tab");
    assert!(tab.done);
    assert_eq!((tab.id, tab.index, tab.gi), (3, 2, Some(1)));
    assert_eq!((tab.machine.as_str(), tab.name.as_str()), ("host-b", "a|b"));
    // a view that the bar leaves out
    assert_eq!(row("@3|2|||host-b||x"), None);
    assert_eq!(number("$0:@7"), Some(7));
}
