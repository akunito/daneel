//! The right-click menus of the bar over a selection, a group and one tab (nix/tmux/bar.nix, `daneel bar-menu`), on the real configuration:
//! the buttons as a terminal sends them, the menu on the screen, and the windows' groups read back.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;
#[path = "support/menu_rows.rs"]
mod menu_rows;

use desk::{Desk, READY, SEE, desk};
use std::time::Duration;

const CTRL: u8 = 16;

/// A desk with these tabs after its first one, laid out: the bar's order is zulu, echo, foxtrot, then api (alpha, bravo), then web.
fn tabs(name: &str) -> Option<Desk> {
    let d = desk(name)?;
    let dir = d.here.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, d.here.sock());
    std::fs::write(dir.join("config.json"), config).expect("write");
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    // a saver that succeeds: the stub configuration's does not exist, and its failure is said on line 0 for 5 s, over the tabs these tests read
    d.saver();
    d.here.ok(&["rename-window", "-t", ":0", "zulu"]);
    for (tab, group) in [
        ("alpha", "api"),
        ("bravo", "api"),
        ("charlie", "web"),
        ("delta", "web"),
        ("echo", ""),
        ("foxtrot", ""),
    ] {
        let made = d.here.ok(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-n",
            tab,
            "exec sleep 1000",
        ]);
        if !group.is_empty() {
            d.here
                .ok(&["set-option", "-w", "-t", &made, "@daneel_group", group]);
        }
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out
        .wait(&SEE, |t| t.contains("foxtrot") && t.contains("▾ web"));
    Some(d)
}

fn client(d: &Desk) -> String {
    d.here.ok(&["list-clients", "-F", "#{client_name}"])
}

/// Chooses those tabs by Ctrl+clicks and waits for the bar to say how many.
fn choose(d: &Desk, names: &[&str]) {
    for (n, name) in names.iter().enumerate() {
        let (x, y) = d.at(name);
        let keys = format!("\x1b[<{CTRL};{x};{y}M\x1b[<{CTRL};{x};{y}m");
        d.out.press_when("lab:0", READY, &["-l", &keys]);
        d.out
            .wait(&SEE, |t| t.contains(&format!("{} selected", n + 1)));
    }
}

/// Put in group ▸, then New group from these…, from the menu of a selection that is on the screen.
fn new_group(d: &Desk) {
    key(d, "Put in group ▸", "p");
    key(d, "New group from these…", "n");
}

fn chosen(d: &Desk) -> String {
    let format = "#{W:#{?#{E:@daneel_chosen},#{window_name} ,}}";
    let c = client(d);
    let got = d.here.ok(&["display-message", "-p", "-c", &c, format]);
    got.trim().to_owned()
}

/// The right button down and, as a hand does, up a moment later, on that text.
fn right_click(d: &Desk, on: &str) {
    let (x, y) = d.at(on);
    std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
    let button = |end| format!("\x1b[<2;{};{y}{end}", x + 1);
    d.out.press_when("lab:0", READY, &["-l", &button('M')]);
    std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
    d.out.press_when("lab:0", READY, &["-l", &button('m')]);
}

/// The menu on the screen, by its title.
fn opened(d: &Desk, title: &str) -> String {
    d.out.wait(&SEE, |t| {
        t.lines().any(|l| l.contains('╭') && l.contains(title))
    })
}

/// `tab=group` of every window, in the tabs' order.
fn groups(d: &Desk) -> String {
    let all = d
        .here
        .ok(&["list-windows", "-F", "#{window_name}=#{@daneel_group}"]);
    all.lines().collect::<Vec<_>>().join(" ")
}

fn wait_groups(d: &Desk, want: &str) {
    daneel_lab::until(
        want,
        Duration::from_secs(10),
        Duration::from_millis(30),
        || match groups(d) {
            got if got == want => Ok(()),
            got => Err(format!("{got:?}")),
        },
    );
}

const AS_MADE: &str = "zulu= alpha=api bravo=api charlie=web delta=web echo= foxtrot=";

fn key(d: &Desk, on: &str, key: &str) {
    d.out.press_when("lab:0", on, &[key]);
}

#[test]
fn a_right_click_opens_the_menu_of_what_its_title_says() {
    let Some(d) = tabs("menuwhat") else {
        return;
    };
    choose(&d, &["echo", "foxtrot"]);
    // a chosen tab: the selection
    right_click(&d, "echo");
    let seen = opened(&d, "2 tabs");
    for item in ["Put in group ▸", "End the selection"] {
        assert!(seen.contains(item), "{item}:\n{seen}");
    }
    assert!(
        !seen.contains("Take out"),
        "none of them is in one:\n{seen}"
    );
    key(&d, "End the selection", "Escape");
    d.out.wait(&SEE, |t| !t.contains("End the selection"));
    // a tab that is not chosen: its own tab menu, and the selection stays
    right_click(&d, "alpha");
    opened(&d, "alpha");
    let seen = d.out.wait(&SEE, |t| t.contains("Open here"));
    assert!(seen.contains("Take out of the group"), "{seen}");
    key(&d, "Put in group ▸", "p");
    let seen = opened(&d, "put alpha in");
    assert!(seen.contains("New group from this…"), "{seen}");
    assert!(seen.contains("│ web"), "{seen}");
    assert!(!seen.contains("Open here"), "{seen}");
    key(&d, "New group from this…", "Escape");
    d.out.wait(&SEE, |t| !t.contains("New group from this…"));
    assert_eq!(chosen(&d), "echo foxtrot");
    // a group's name: that group, though others are chosen
    right_click(&d, "▾ web");
    let seen = opened(&d, "web group · 2 tabs");
    assert!(seen.contains("Take out of the group"), "{seen}");
    key(&d, "Take out of the group", "Escape");
    d.out.wait(&SEE, |t| !t.contains("Take out of the group"));
    // wholly chosen with others: the selection
    let (x, y) = d.at("▾ api");
    let keys = format!("\x1b[<{CTRL};{x};{y}M\x1b[<{CTRL};{x};{y}m");
    d.out.press_when("lab:0", READY, &["-l", &keys]);
    d.out.wait(&SEE, |t| t.contains("4 selected"));
    right_click(&d, "▾ api");
    let seen = opened(&d, "4 tabs · 1 whole group");
    assert!(seen.contains("Take out of the group  2 of 4"), "{seen}");
    assert_eq!(groups(&d), AS_MADE);
}

/// prefix u is the right click's twin: on the current tab while it is chosen, the selection's menu, which keys drive; on a tab that is not chosen,
/// that tab's own menu, and the selection stays.
#[test]
fn prefix_u_opens_the_selections_menu_where_the_current_tab_is_chosen() {
    let Some(d) = tabs("menukeys") else {
        return;
    };
    choose(&d, &["echo", "foxtrot"]);
    // the current tab one of them, without a click: a plain click ends the selection
    let echo = d
        .here
        .ok(&["display-message", "-p", "-t", ":5", "#{window_id}"]);
    d.here.ok(&["select-window", "-t", &echo]);
    d.out.wait(&SEE, |t| t.contains("2 selected"));
    d.out.press_when("lab:0", "2 selected", &["C-b", "u"]);
    let seen = opened(&d, "2 tabs");
    assert!(seen.contains("End the selection"), "{seen}");
    assert!(!seen.contains("Open here"), "{seen}");
    // its first line marked, as prefix u's tab menu has it: Enter takes it, Swap the two
    key(&d, "Swap the two", "Enter");
    wait_groups(
        &d,
        "zulu= alpha=api bravo=api charlie=web delta=web foxtrot= echo=",
    );
    d.out.press_when("lab:0", "2 selected", &["C-b", "u"]);
    opened(&d, "2 tabs");
    // by keys: Put in group ▸, then New group from these…, and its name typed
    key(&d, "Put in group ▸", "p");
    opened(&d, "put 2 tabs in");
    key(&d, "New group from these…", "n");
    d.out
        .press_when("lab:0", "new group with 2 tabs ›", &["-l", "keyed"]);
    d.out.press_when("lab:0", "keyed", &["Enter"]);
    wait_groups(
        &d,
        "zulu= alpha=api bravo=api charlie=web delta=web foxtrot=keyed echo=keyed",
    );
    assert_eq!(chosen(&d), "foxtrot echo");
    // a current tab that is not chosen: its own menu
    let zulu = d
        .here
        .ok(&["display-message", "-p", "-t", ":0", "#{window_id}"]);
    d.here.ok(&["select-window", "-t", &zulu]);
    d.out.press_when("lab:0", "2 selected", &["C-b", "u"]);
    let seen = d.out.wait(&SEE, |t| t.contains("Open here"));
    assert!(!seen.contains("End the selection"), "{seen}");
    key(&d, "Open here", "Escape");
    d.out.wait(&SEE, |t| !t.contains("Open here"));
    assert_eq!(chosen(&d), "foxtrot echo");
}

/// Escape takes the menu first and the selection second: the selection's own Escape does not run under the menu.
#[test]
fn escape_closes_the_menu_and_keeps_the_selection() {
    let Some(d) = tabs("menuesc") else {
        return;
    };
    choose(&d, &["echo", "foxtrot"]);
    right_click(&d, "foxtrot");
    opened(&d, "2 tabs");
    key(&d, "End the selection", "Escape");
    d.out.wait(&SEE, |t| !t.contains("End the selection"));
    d.out.wait(&SEE, |t| t.contains("2 selected · esc"));
    assert_eq!(chosen(&d), "echo foxtrot");
    key(&d, "2 selected · esc", "Escape");
    d.out.wait(&SEE, |t| !t.contains("selected"));
    // and the item does the same
    choose(&d, &["echo"]);
    right_click(&d, "echo");
    opened(&d, "echo");
    key(&d, "End the selection", "d");
    d.out.wait(&SEE, |t| !t.contains("selected"));
}

/// The typed name, with what a shell or tmux would read as more than itself, makes the group of exactly the chosen tabs.
#[test]
fn a_new_group_takes_exactly_the_chosen_tabs() {
    let name = "it's \"a; $(>p) b\"";
    let Some(d) = tabs("menunew") else {
        return;
    };
    choose(&d, &["foxtrot", "bravo"]);
    right_click(&d, "bravo");
    // of two groups: Swap the two is greyed, says why, and the rest of the menu is there
    let seen = opened(&d, "2 tabs");
    for item in [
        "Swap the two · not in one group",
        "Put in group ▸",
        "Take out of the group  1 of 2",
    ] {
        assert!(seen.contains(item), "{item}:\n{seen}");
    }
    new_group(&d);
    d.out
        .press_when("lab:0", "new group with 2 tabs ›", &["-l", name]);
    d.out.press_when("lab:0", "$(>p)", &["Enter"]);
    // bravo leaves api and comes to foxtrot, the first of them on the bar
    let want = format!("zulu= alpha=api charlie=web delta=web echo= foxtrot={name} bravo={name}");
    wait_groups(&d, &want);
    assert!(!d.here.root().join("home/p").exists(), "the name ran");
    // nothing is left of the prompt
    d.here.wait(&["show-environment", "-gh"], |t| {
        !t.contains("DANEEL_MNAME_")
    });
    // the selection stays
    assert_eq!(chosen(&d), "foxtrot bravo");
}

/// A name that the rule refuses (`#` makes a format of it) is said and changes nothing.
#[test]
fn a_name_with_a_hash_is_refused_and_runs_nothing() {
    let Some(d) = tabs("menuhash") else {
        return;
    };
    choose(&d, &["echo", "foxtrot"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    new_group(&d);
    d.out
        .press_when("lab:0", "new group with 2 tabs ›", &["-l", "#(touch p)"]);
    d.out.press_when("lab:0", "#(touch p)", &["Enter"]);
    d.out.wait(&SEE, |t| t.contains("a group's name is"));
    assert_eq!(groups(&d), AS_MADE);
    assert!(!d.here.root().join("home/p").exists(), "the name ran");
}

/// Add to ▸ by the pointer, as a hand does it: the groups, how many each takes, and the tabs in it.
#[test]
fn add_to_joins_the_chosen_tabs_to_a_group() {
    let Some(d) = tabs("menuadd") else {
        return;
    };
    choose(&d, &["echo", "charlie"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    d.click("Put in group ▸", 2);
    let seen = opened(&d, "put 2 tabs in");
    assert!(seen.contains("│ api"), "{seen}");
    assert!(seen.contains("│ web  1 of 2"), "{seen}");
    d.click("web  1 of 2", 2);
    wait_groups(
        &d,
        "zulu= alpha=api bravo=api charlie=web delta=web echo=web foxtrot=",
    );
}

#[test]
fn take_out_takes_those_in_a_group_out_of_it() {
    let Some(d) = tabs("menuout") else {
        return;
    };
    choose(&d, &["echo", "alpha", "charlie"]);
    right_click(&d, "alpha");
    opened(&d, "3 tabs");
    d.out
        .wait(&SEE, |t| t.contains("Take out of the group  2 of 3"));
    key(&d, "Take out of the group", "o");
    wait_groups(
        &d,
        "zulu= alpha= bravo=api charlie= delta=web echo= foxtrot=",
    );
}

/// What `daneel group ls` says: each group with its colour, fold and tabs.
fn listed(d: &Desk) -> String {
    let daneel = env!("CARGO_BIN_EXE_daneel");
    d.here.ok(&["run-shell", &format!("'{daneel}' group ls")])
}

fn wait_listed(d: &Desk, line: &str) {
    daneel_lab::until(
        line,
        Duration::from_secs(10),
        Duration::from_millis(50),
        || match listed(d) {
            got if got.lines().any(|l| l == line) => Ok(()),
            got => Err(got),
        },
    );
}

/// A tab's own menu on a tab in a group has its group's own menu as Group NAME ▸ (a), the keyboard's way to what a right click on the
/// group's name opens, by prefix u and by a right click on another tab; a tab in no group has none. The second group on the bar (web) as
/// well as the first: the place is the tab's. Negative: without the item, a did nothing and no group's menu opened.
#[test]
fn a_tabs_menu_opens_its_groups_own_menu_by_a() {
    let Some(d) = tabs("menugkey") else {
        return;
    };
    let id = |name: &str| {
        let ids = d
            .here
            .ok(&["list-windows", "-F", "#{window_name} #{window_id}"]);
        ids.lines()
            .find_map(|l| l.strip_prefix(&format!("{name} ")).map(str::to_owned))
            .expect("the tab")
    };
    let zulu = id("zulu");
    d.here.ok(&["select-window", "-t", &zulu]);
    d.out.press_when("lab:0", "zulu", &["C-b", "u"]);
    let seen = d.out.wait(&SEE, |t| t.contains("Open here"));
    assert!(!seen.contains("Group "), "a tab in no group:\n{seen}");
    key(&d, "Open here", "Escape");
    d.out.wait(&SEE, |t| !t.contains("Open here"));
    let charlie = id("charlie");
    d.here.ok(&["select-window", "-t", &charlie]);
    d.out.press_when("lab:0", "charlie", &["C-b", "u"]);
    let seen = d.out.wait(&SEE, |t| t.contains("Open here"));
    assert!(seen.contains("Group web ▸"), "{seen}");
    key(&d, "Group web ▸", "a");
    let seen = opened(&d, "web group · 2 tabs");
    assert!(!seen.contains("Open here"), "{seen}");
    key(&d, "Select its tabs", "s");
    d.out.wait(&SEE, |t| t.contains("2 selected · esc"));
    assert_eq!(chosen(&d), "charlie delta");
    key(&d, "2 selected · esc", "Escape");
    d.out.wait(&SEE, |t| !t.contains("selected"));
    // by a right click on a tab that is not the current one: its own group's
    right_click(&d, "alpha");
    opened(&d, "alpha");
    let seen = d.out.wait(&SEE, |t| t.contains("Open here"));
    assert!(seen.contains("Group api ▸"), "{seen}");
    key(&d, "Group api ▸", "a");
    opened(&d, "api group · 2 tabs");
    key(&d, "Select its tabs", "s");
    d.out.wait(&SEE, |t| t.contains("2 selected · esc"));
    assert_eq!(chosen(&d), "alpha bravo");
}

/// The menu on a group's name, chosen item by item: its tabs, the fold, the colour, the name.
#[test]
fn a_groups_menu_selects_folds_colours_and_renames_it() {
    let Some(d) = tabs("menugroup") else {
        return;
    };
    right_click(&d, "▾ api");
    let seen = opened(&d, "api group · 2 tabs");
    for item in [
        "Select its tabs",
        "Fold",
        "Rename…",
        "Colour ▸",
        "Swap the two",
    ] {
        assert!(seen.contains(item), "{item}:\n{seen}");
    }
    key(&d, "Select its tabs", "s");
    d.out.wait(&SEE, |t| t.contains("2 selected · esc"));
    assert_eq!(chosen(&d), "alpha bravo");
    key(&d, "2 selected · esc", "Escape");
    d.out.wait(&SEE, |t| !t.contains("selected"));

    right_click(&d, "▾ web");
    opened(&d, "web group · 2 tabs");
    key(&d, "Colour ▸", "c");
    // each swatch names the groups that show it, web's own too
    let seen = opened(&d, "colour of web");
    assert!(
        seen.contains("■■■■ api") && seen.contains("■■■■ web") && !seen.contains('✓'),
        "{seen}"
    );
    key(&d, "Automatic", "7");
    wait_listed(&d, "web  colour 7");

    right_click(&d, "▾ web");
    opened(&d, "web group · 2 tabs");
    key(&d, "Fold", "f");
    d.out.wait(&SEE, |t| t.contains("▸ web 2"));
    right_click(&d, "▸ web");
    opened(&d, "web group · 2 tabs");
    key(&d, "Unfold", "f");
    d.out.wait(&SEE, |t| t.contains("▾ web"));

    right_click(&d, "▾ web");
    opened(&d, "web group · 2 tabs");
    key(&d, "Rename…", "r");
    // the name is there, chosen: what is typed takes its place
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "ui side"]);
    d.out.press_when("lab:0", "› ui side", &["Enter"]);
    wait_groups(
        &d,
        "zulu= alpha=api bravo=api charlie=ui side delta=ui side echo= foxtrot=",
    );
    // the colour set by hand goes with the name
    wait_listed(&d, "ui side  colour 7");
}

#[test]
fn two_tabs_swap_two_groups_join_or_fold_and_a_done_tab_is_seen() {
    let Some(d) = tabs("menumany") else {
        return;
    };
    let current = || d.here.ok(&["display-message", "-p", "#{window_name}"]);
    let order = || {
        let all = d.here.ok(&["list-windows", "-F", "#{window_name}"]);
        all.lines().collect::<Vec<_>>().join(" ")
    };
    choose(&d, &["echo", "foxtrot"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    key(&d, "Swap the two", "w");
    daneel_lab::until(
        "swapped",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || match order() {
            got if got == "zulu alpha bravo charlie delta foxtrot echo" => Ok(()),
            got => Err(got),
        },
    );
    assert_eq!(current(), "zulu");
    key(&d, "2 selected · esc", "Escape");
    d.out.wait(&SEE, |t| !t.contains("selected"));

    d.here
        .ok(&["set-option", "-p", "-t", ":1", "@claude", "done"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    for group in ["▾ api", "▾ web"] {
        let (x, y) = d.at(group);
        let keys = format!("\x1b[<{CTRL};{x};{y}M\x1b[<{CTRL};{x};{y}m");
        d.out.press_when("lab:0", READY, &["-l", &keys]);
        d.out.wait(&SEE, |t| t.contains("selected"));
    }
    d.out.wait(&SEE, |t| t.contains("4 selected"));
    right_click(&d, "alpha");
    let seen = opened(&d, "4 tabs · 2 whole groups");
    assert!(seen.contains("Mark seen  1 of 4"), "{seen}");
    key(&d, "Mark seen", "x");
    d.here
        .wait(&["show-options", "-pv", "-t", ":1", "@claude"], |t| {
            t.trim() == "idle"
        });

    right_click(&d, "alpha");
    opened(&d, "4 tabs · 2 whole groups");
    key(&d, "Fold the groups", "f");
    d.out
        .wait(&SEE, |t| t.contains("▸ api 2") && t.contains("▸ web 2"));
    right_click(&d, "▸ api");
    opened(&d, "4 tabs · 2 whole groups");
    key(&d, "Join the groups into one…", "i");
    d.out
        .press_when("lab:0", "join 2 groups into › api", &["C-u"]);
    d.out
        .press_when("lab:0", "join 2 groups into ›", &["-l", "all"]);
    d.out.press_when("lab:0", "all", &["Enter"]);
    wait_listed_members(&d, "alpha bravo charlie delta");
}

/// The names of the tabs that are in the group `all`, in any order of theirs.
fn wait_listed_members(d: &Desk, want: &str) {
    daneel_lab::until(
        want,
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let all = groups(d);
            let mut got: Vec<&str> = all
                .split(' ')
                .filter_map(|t| t.strip_suffix("=all"))
                .collect();
            got.sort_unstable();
            if got.join(" ") == want {
                Ok(())
            } else {
                Err(all)
            }
        },
    );
}

/// A group's name may end in `;`, which tmux takes for the end of a command in an argument: the colours, which list it, still open.
#[test]
fn colours_open_beside_a_name_that_ends_in_a_semicolon() {
    let Some(d) = tabs("menusemi") else {
        return;
    };
    let w = d.here.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{window_id}",
        "-n",
        "golf",
        "exec sleep 1000",
    ]);
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_group", "x\\;"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out.wait(&SEE, |t| t.contains("▾ x;"));
    right_click(&d, "▾ web");
    opened(&d, "web group · 2 tabs");
    key(&d, "Colour ▸", "c");
    let seen = opened(&d, "colour of web");
    assert!(seen.contains("x;"), "{seen}");
}

/// Those groups chosen by Ctrl+clicks on their names, after the tabs already chosen.
fn choose_groups(d: &Desk, names: &[&str], chosen: usize) {
    for (n, name) in names.iter().enumerate() {
        let (x, y) = d.at(name);
        let keys = format!("\x1b[<{CTRL};{x};{y}M\x1b[<{CTRL};{x};{y}m");
        d.out.press_when("lab:0", READY, &["-l", &keys]);
        let all = chosen + 2 * (n + 1);
        d.out.wait(&SEE, |t| t.contains(&format!("{all} selected")));
    }
}

fn done(d: &Desk, windows: &[&str]) {
    for w in windows {
        d.here.ok(&["set-option", "-p", "-t", w, "@claude", "done"]);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
}

/// A tab that stopped being done between the menu and the choice is counted out, with the reason, and the others are still marked.
#[test]
fn mark_seen_goes_on_past_one_that_cannot_be_marked() {
    let Some(d) = tabs("menuseen") else {
        return;
    };
    done(&d, &[":1", ":2"]);
    right_click(&d, "▾ api");
    let seen = opened(&d, "api group · 2 tabs");
    assert!(seen.contains("Mark seen"), "{seen}");
    d.here
        .ok(&["set-option", "-p", "-t", ":1", "@claude", "idle"]);
    key(&d, "Mark seen", "x");
    d.here
        .wait(&["show-options", "-pv", "-t", ":2", "@claude"], |t| {
            t.trim() == "idle"
        });
    d.out.wait(&SEE, |t| t.contains("Marked seen 1 · 1 not:"));
}

#[test]
fn fold_the_groups_goes_on_past_one_that_is_gone() {
    let Some(d) = tabs("menufold") else {
        return;
    };
    choose_groups(&d, &["▾ api", "▾ web"], 0);
    right_click(&d, "alpha");
    opened(&d, "4 tabs · 2 whole groups");
    // the window that the item names api by
    d.here.ok(&["kill-window", "-t", ":1"]);
    d.click("Fold the groups", 2);
    // the toast first: it stands for a moment only
    d.out.wait(&SEE, |t| t.contains("Folded 1 · 1 not:"));
    d.out.wait(&SEE, |t| t.contains("▸ web 2"));
}

/// Join takes the tabs of the whole groups only: a chosen tab of no group stays in none.
#[test]
fn join_takes_the_whole_groups_and_no_other_chosen_tab() {
    let Some(d) = tabs("menujoin") else {
        return;
    };
    choose(&d, &["echo"]);
    choose_groups(&d, &["▾ api", "▾ web"], 1);
    right_click(&d, "alpha");
    opened(&d, "5 tabs · 2 whole groups");
    d.click("Join the groups into one…  4 of 5", 2);
    d.out.press_when("lab:0", "join 2 groups into ›", &["C-u"]);
    d.out
        .press_when("lab:0", "join 2 groups into ›", &["-l", "all"]);
    d.out.press_when("lab:0", "all", &["Enter"]);
    wait_listed_members(&d, "alpha bravo charlie delta");
    assert!(groups(&d).contains("echo= "), "{}", groups(&d));
}

/// A group that has a colour of its own by place keeps it under its new name, also where its place alone would give it another.
#[test]
fn rename_keeps_an_automatic_colour() {
    let Some(d) = tabs("menuauto") else {
        return;
    };
    wait_listed(&d, "web  colour 2");
    // api goes: web stands first now, and keeps its colour
    right_click(&d, "▾ api");
    opened(&d, "api group · 2 tabs");
    d.click("Take out of the group", 2);
    wait_groups(
        &d,
        "zulu= alpha= bravo= charlie=web delta=web echo= foxtrot=",
    );
    wait_listed(&d, "web  colour 2");
    right_click(&d, "▾ web");
    opened(&d, "web group · 2 tabs");
    key(&d, "Rename…", "r");
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "ui"]);
    d.out.press_when("lab:0", "› ui ", &["Enter"]);
    wait_groups(&d, "zulu= alpha= bravo= charlie=ui delta=ui echo= foxtrot=");
    wait_listed(&d, "ui  colour 2");
}

/// The groups may change places while the menu is open: Select its tabs takes the group that the menu is of.
#[test]
fn select_its_tabs_takes_the_group_wherever_it_stands_now() {
    let Some(d) = tabs("menuplace") else {
        return;
    };
    right_click(&d, "▾ api");
    opened(&d, "api group · 2 tabs");
    for tab in ["charlie", "delta"] {
        d.here
            .ok(&["move-window", "-d", "-b", "-s", tab, "-t", "alpha"]);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    key(&d, "Select its tabs", "s");
    d.out.wait(&SEE, |t| t.contains("2 selected"));
    assert_eq!(chosen(&d), "alpha bravo");
}

/// The left button goes down on that item and stays for `held`, moves a cell as a hand does, and comes up.
fn held_click(d: &Desk, item: &str, held: Duration) {
    let (x, y) = d.at(item);
    let send = |k: String| d.out.press_when("lab:0", READY, &["-l", &k]);
    send(format!("\x1b[<35;{};{y}M", x + 2));
    send(format!("\x1b[<0;{};{y}M", x + 2));
    std::thread::sleep(held); // sleep: the button is held for that long
    send(format!("\x1b[<32;{0};{y}M\x1b[<0;{0};{y}m", x + 3));
}

/// A menu that an item opens must not get that click's release: it closed the menu, or chose whatever was under the pointer by then (tabs went
/// into a group that nobody picked).
#[test]
fn a_click_that_opens_a_submenu_leaves_it_open_and_chooses_nothing_in_it() {
    let Some(d) = tabs("menuheld") else {
        return;
    };
    choose(&d, &["echo", "charlie"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    // long enough for a submenu that opened on the press to be there
    held_click(&d, "Put in group ▸", Duration::from_millis(600));
    opened(&d, "put 2 tabs in");
    std::thread::sleep(Duration::from_millis(500)); // sleep: a release that chose something would have done it by now
    opened(&d, "put 2 tabs in");
    assert_eq!(groups(&d), AS_MADE);
}

/// Twelve more tabs in groups of their own: a Put in group ▸ then lists 14 groups and reaches under the pointer. The groups as they are then.
fn many_groups(d: &Desk) -> String {
    for n in 0..12 {
        let w = d.here.ok(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-n",
            &format!("g{n}"),
            "exec sleep 1000",
        ]);
        d.here.ok(&[
            "set-option",
            "-w",
            "-t",
            w.trim(),
            "@daneel_group",
            &format!("grp{n:02}"),
        ]);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out.wait(&SEE, |t| t.contains("grp00"));
    groups(d)
}

/// The menus take their items on the release, so their Put in group ▸ opens with no button down: with 14 groups its submenu reaches under
/// the pointer, and a held click still chooses nothing in it. The bar's menu over chosen tabs, and the tab menu.
#[test]
fn a_held_click_on_a_bar_menus_put_in_group_chooses_nothing_with_many_groups() {
    let Some(d) = tabs("barputmany") else {
        return;
    };
    let before = many_groups(&d);
    choose(&d, &["echo", "foxtrot"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    held_click(&d, "Put in group ▸", Duration::from_millis(600));
    opened(&d, "put 2 tabs in");
    std::thread::sleep(Duration::from_millis(800)); // sleep: a release that chose something would have done it by now
    opened(&d, "put 2 tabs in");
    assert_eq!(groups(&d), before);
}

#[test]
fn a_held_click_on_the_tab_menus_put_in_group_chooses_nothing_with_many_groups() {
    let Some(d) = tabs("tabputmany") else {
        return;
    };
    let before = many_groups(&d);
    right_click(&d, "echo");
    d.out.wait(&SEE, |t| t.contains("Open here"));
    held_click(&d, "Put in group ▸", Duration::from_millis(600));
    opened(&d, "put echo in");
    std::thread::sleep(Duration::from_millis(800)); // sleep: a release that chose something would have done it by now
    opened(&d, "put echo in");
    assert_eq!(groups(&d), before);
}

#[test]
fn the_tab_menus_put_in_group_stays_open_after_a_quick_click() {
    let Some(d) = tabs("tabputquick") else {
        return;
    };
    right_click(&d, "echo");
    d.out.wait(&SEE, |t| t.contains("Open here"));
    held_click(&d, "Put in group ▸", Duration::from_millis(80));
    opened(&d, "put echo in");
    std::thread::sleep(Duration::from_millis(500)); // sleep: a release that chose something would have done it by now
    assert_eq!(groups(&d), AS_MADE);
    opened(&d, "put echo in");
}

/// A right press that slips a cell ends in MouseDragEnd3 and no MouseUp3: on a chosen tab the menu is the selection's all the same.
#[test]
fn a_right_click_that_slips_on_a_chosen_tab_opens_the_selections_menu() {
    let Some(d) = tabs("slipchosen") else {
        return;
    };
    choose(&d, &["echo", "foxtrot"]);
    let (x, y) = d.at("echo");
    std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
    let send = |k: String| d.out.press_when("lab:0", READY, &["-l", &k]);
    send(format!("\x1b[<2;{};{y}M", x + 1));
    std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
    send(format!("\x1b[<34;{0};{y}M\x1b[<2;{0};{y}m", x + 2));
    opened(&d, "2 tabs");
}

/// `@daneel_rows` swapped for a script that writes down how it was called: the picture's redraw runs it with `wheel`.
fn redraws_into(d: &Desk) -> std::path::PathBuf {
    let m = d.here.root().join("redrawn");
    let cmd = format!("/bin/sh -c 'echo \"$@\" >> {}' x", m.display());
    d.here.ok(&["set-option", "-g", "@daneel_rows", &cmd]);
    m
}

fn redrawn(m: &std::path::Path) {
    daneel_lab::until(
        "a redraw",
        Duration::from_secs(5),
        Duration::from_millis(50),
        || {
            let got = std::fs::read_to_string(m).unwrap_or_default();
            if got.contains("wheel") {
                Ok(())
            } else {
                Err(got)
            }
        },
    );
}

/// Select its tabs changes the selection without a click: the picture's layout runs once more, as after End the selection (the control).
#[test]
fn select_its_tabs_redraws_the_picture() {
    let Some(d) = tabs("selredraw") else {
        return;
    };
    right_click(&d, "▾ api");
    opened(&d, "api group · 2 tabs");
    let m = redraws_into(&d);
    key(&d, "Select its tabs", "s");
    d.out.wait(&SEE, |t| t.contains("2 selected"));
    redrawn(&m);
    std::fs::remove_file(&m).ok();
    right_click(&d, "▾ api");
    opened(&d, "2 tabs");
    key(&d, "End the selection", "d");
    d.out.wait(&SEE, |t| !t.contains("selected"));
    redrawn(&m);
}

/// The names of the session's windows, in the tabs' order.
fn names(d: &Desk) -> String {
    // the client's session: with another one made later, list-windows alone lists that one
    let session = client_session(d);
    let all = d
        .here
        .ok(&["list-windows", "-t", &session, "-F", "#{window_name}"]);
    all.lines().collect::<Vec<_>>().join(" ")
}

fn wait_names(d: &Desk, want: &str) {
    daneel_lab::until(
        want,
        Duration::from_secs(10),
        Duration::from_millis(30),
        || match names(d) {
            got if got == want => Ok(()),
            got => Err(format!("{got:?}")),
        },
    );
}

const NAMES: &str = "zulu alpha bravo charlie delta echo foxtrot";

/// Chooses them, opens the selection's menu on the first and takes Close… or Restart…, whose question is on the screen then.
fn question(d: &Desk, chosen: &[&str], key_of: &str, title: &str) -> String {
    choose(d, chosen);
    right_click(d, chosen[0]);
    opened(d, &format!("{} tabs", chosen.len()));
    let item = if key_of == "X" {
        "Close…"
    } else {
        "Restart…"
    };
    key(d, item, key_of);
    opened(d, title)
}

#[test]
fn close_asks_once_and_enter_alone_closes_nothing() {
    let Some(d) = tabs("menuask") else {
        return;
    };
    d.here
        .ok(&["set-option", "-p", "-t", ":1", "@claude", "working"]);
    let seen = question(&d, &["alpha", "bravo"], "X", "close 2 tabs?");
    for line in [
        "alpha",
        "bravo",
        "1 working: alpha",
        "Keep them",
        "Close 2 tabs",
    ] {
        assert!(seen.contains(line), "{line}:\n{seen}");
    }
    // Enter alone takes the first answer, and the question is gone
    key(&d, "Close 2 tabs", "Enter");
    nothing_closed(&d);
}

#[test]
fn close_takes_the_counted_tabs_with_the_clients_own_last() {
    let Some(d) = tabs("menuclose") else {
        return;
    };
    let log = d.here.root().join("closed");
    // what goes, in the order it goes
    d.here.ok(&[
        "set-hook",
        "-g",
        "window-unlinked",
        &format!(
            "run-shell -b \"echo #{{hook_window_name}} >> '{}'\"",
            log.display()
        ),
    ]);
    d.here.ok(&["select-window", "-t", ":1"]);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    question(&d, &["alpha", "charlie", "echo"], "X", "close 3 tabs?");
    key(&d, "Close 3 tabs", "y");
    wait_names(&d, "zulu bravo delta foxtrot");
    daneel_lab::until(
        "three closings",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || match std::fs::read_to_string(&log).unwrap_or_default() {
            got if got.lines().count() == 3 => Ok(()),
            got => Err(got),
        },
    );
    let order = std::fs::read_to_string(&log).expect("log");
    assert_eq!(order.lines().last(), Some("alpha"), "{order}");
}

/// A chosen tab closes while the question is open and another window takes its place: it is skipped, said, and nothing else is touched.
#[test]
fn a_stale_question_touches_no_tab_it_did_not_count() {
    let Some(d) = tabs("menustale") else {
        return;
    };
    question(&d, &["alpha", "bravo", "echo"], "X", "close 3 tabs?");
    d.here.ok(&["kill-window", "-t", ":1"]);
    d.here.ok(&[
        "new-window",
        "-d",
        "-t",
        ":1",
        "-n",
        "golf",
        "exec sleep 1000",
    ]);
    // and one that a pane came into
    d.here
        .ok(&["split-window", "-d", "-t", ":2", "exec sleep 1000"]);
    key(&d, "Close 3 tabs", "y");
    d.out.wait(&SEE, |t| t.contains("Closed 1 · 2 not:"));
    wait_names(&d, "zulu golf bravo charlie delta foxtrot");
}

#[test]
fn restart_starts_each_counted_tab_again() {
    let Some(d) = tabs("menuagain") else {
        return;
    };
    let pids = |d: &Desk| {
        d.here
            .ok(&["list-windows", "-F", "#{window_name}:#{pane_pid}"])
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let before = pids(&d);
    question(&d, &["alpha", "echo"], "R", "restart 2 tabs?");
    key(&d, "Restart 2 tabs", "y");
    daneel_lab::until(
        "both started again, the others not",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let now = pids(&d);
            let changed: Vec<&str> = before
                .iter()
                .zip(&now)
                .filter(|(a, b)| a != b)
                .filter_map(|(a, _)| a.split(':').next())
                .collect();
            match changed == ["alpha", "echo"] && now.len() == before.len() {
                true => Ok(()),
                false => Err(format!("{changed:?}")),
            }
        },
    );
    assert_eq!(names(&d), NAMES);
}

/// A view of another machine: Close takes the view's pane and leaves what was split off beside it, as the tab menu's Close view; Restart does
/// not count the tab.
#[test]
fn close_over_a_view_takes_the_view_pane_only() {
    let Some(d) = tabs("menuview") else {
        return;
    };
    let w = d.here.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{window_id}",
        "-n",
        "golf",
        "exec sleep 1000 # view host-b x",
    ]);
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_target", "host-b/1/2"]);
    d.here
        .ok(&["split-window", "-d", "-t", &w, "exec sleep 999"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out.wait(&SEE, |t| t.contains("golf"));
    let seen = question(&d, &["echo", "golf"], "R", "restart 1 tab?");
    assert!(seen.contains("1 view of another machine"), "{seen}");
    key(&d, "Keep it", "n");
    d.out.wait(&SEE, |t| !t.contains("Keep it"));
    right_click(&d, "golf");
    opened(&d, "2 tabs");
    key(&d, "Close…", "X");
    opened(&d, "close 2 tabs?");
    key(&d, "Close 2 tabs", "y");
    wait_names(&d, "zulu alpha bravo charlie delta foxtrot golf");
    d.here.wait(
        &["list-panes", "-t", &w, "-F", "#{pane_start_command}"],
        |t| t.lines().count() == 1 && t.contains("sleep 999"),
    );
}

/// The question is gone and nothing closed: had something chosen its yes, that would be done by the time another menu is up, which takes more
/// processes than the closing does.
fn nothing_closed(d: &Desk) {
    d.out.wait(&SEE, |t| !t.contains("Keep them"));
    right_click(d, "▾ web");
    opened(d, "web group · 2 tabs");
    assert_eq!(names(d), NAMES);
}

/// The left button down and up there, the pointer gone there first.
fn click_keys(x: usize, y: usize) -> String {
    format!("\x1b[<35;{x};{y}M\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m")
}

/// Close… is the last line of a group's menu, and a hand that clicks it twice must not answer the question. `gap`: between the two clicks;
/// none: the second when the question is there.
fn close_clicked_twice(name: &str, gap: Option<u64>) {
    let Some(d) = tabs(name) else {
        return;
    };
    right_click(&d, "▾ web");
    opened(&d, "web group · 2 tabs");
    let (x, y) = d.at("Close…");
    let click = click_keys(x + 2, y);
    d.out.press_when("lab:0", READY, &["-l", &click]);
    match gap {
        Some(gap) => std::thread::sleep(Duration::from_millis(gap)), // sleep: the hand's second click
        None => {
            opened(&d, "close 2 tabs of web?");
        }
    }
    d.out.press_when("lab:0", READY, &["-l", &click]);
    if gap.is_some() {
        std::thread::sleep(Duration::from_millis(1500)); // sleep: whatever it chose has run by now
        assert_eq!(names(&d), NAMES);
    } else {
        nothing_closed(&d);
    }
}

#[test]
fn a_double_click_on_close_closes_nothing_a_quarter_second_apart() {
    close_clicked_twice("menutwice1", Some(250));
}

#[test]
fn a_double_click_on_close_closes_nothing_half_a_second_apart() {
    close_clicked_twice("menutwice2", Some(500));
}

#[test]
fn a_second_click_on_the_open_question_closes_nothing() {
    close_clicked_twice("menutwice3", None);
}

/// The right button on Close… where the question's yes line would be at the client's centre (a short screen): the question opens with the
/// pointer on none of its lines, so a second press and release there chooses nothing.
#[test]
fn the_question_does_not_open_under_the_pointer_that_asked_for_it() {
    let Some(d) = tabs("menuunder") else {
        return;
    };
    named(&d);
    d.size(120, 13);
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    choose(&d, &["echo", "foxtrot"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    // 13 rows: centred, the question would have its yes line on the row of the parent's Close…, which is where the pointer is; this column is in both
    let (_, y) = d.at("Close…");
    let x = 52;
    let parent = d.out.ok(&SEE);
    let row: Vec<char> = parent.lines().nth(y - 1).expect("a row").chars().collect();
    let edge = |mut at: usize, left: bool| {
        while row[at] != '│' {
            at = if left { at - 1 } else { at + 1 };
        }
        at
    };
    assert!(
        edge(x - 1, true) < x - 1 && x - 1 < edge(x - 1, false),
        "{parent}"
    );
    let button = |end| format!("\x1b[<2;{};{y}{end}", x);
    d.out.press_when("lab:0", "Close…", &["-l", &button('M')]);
    std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
    d.out.press_when("lab:0", "Close…", &["-l", &button('m')]);
    // too short a room for the menu clear of the pointer's rows: the popup, over them, which only keys answer
    let seen = d.out.popup("lab:0", "Keep them");
    assert!(seen.contains("close 2 tabs?"), "{seen}");
    // the board: the screen right after the release, the pointer's cell marked
    let board: Vec<String> = seen
        .lines()
        .enumerate()
        .map(|(row, l)| {
            let mark = if row + 1 == y {
                format!("  <- pointer, column {x}")
            } else {
                String::new()
            };
            format!("{:>2} {l}{mark}", row + 1)
        })
        .collect();
    let board = board.join("\n");
    println!("{board}");
    let lines = popup_lines(&seen);
    // machine first, then session:index and name (no state: neither works nor asks)
    for name in [" echo", " foxtrot"] {
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("host-a · lab:") && l.ends_with(name)),
            "{name}:\n{board}"
        );
    }
    // the hand's second click, with the left button, past the 300 ms in which no press counts: at the pointer, then on the yes's own line.
    // Neither answers: over these rows only keys do
    std::thread::sleep(Duration::from_millis(350)); // sleep: past question.rs SECOND_CLICK, so that the time rule is not what keeps it
    let (yx, yy) = d.at("Close 2 tabs");
    for (cx, cy) in [(x, y), (yx + 2, yy)] {
        let left = |end| format!("\x1b[<0;{cx};{cy}{end}");
        d.out.press_when("lab:0", "Keep them", &["-l", &left('M')]);
        std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
        d.out.press_when("lab:0", "Keep them", &["-l", &left('m')]);
    }
    std::thread::sleep(Duration::from_millis(1500)); // sleep: whatever it chose has run by now
    let after = d.out.ok(&SEE);
    assert!(
        after.contains("Keep them"),
        "a click answered it:\n{board}\n{after}"
    );
    assert_eq!(names(&d), NAMES, "{board}");
}

/// The left button down on the yes line and held: nothing is chosen until it is let go (the question opens without -O).
#[test]
fn a_held_click_on_the_yes_line_chooses_nothing_and_its_release_acts() {
    let Some(d) = tabs("menuheldyes") else {
        return;
    };
    question(&d, &["alpha", "bravo"], "X", "close 2 tabs?");
    let (x, y) = d.at("Close 2 tabs");
    let press = format!("\x1b[<35;{0};{y}M\x1b[<0;{0};{y}M", x + 2);
    d.out.press_when("lab:0", "Close 2 tabs", &["-l", &press]);
    std::thread::sleep(Duration::from_millis(1500)); // sleep: whatever a press chose has run by now
    assert_eq!(names(&d), NAMES);
    let release = format!("\x1b[<0;{};{y}m", x + 2);
    d.out.press_when("lab:0", "Close 2 tabs", &["-l", &release]);
    wait_names(&d, "zulu charlie delta echo foxtrot");
}

#[test]
fn a_click_on_the_yes_line_acts() {
    let Some(d) = tabs("menuclickyes") else {
        return;
    };
    question(&d, &["alpha", "bravo"], "X", "close 2 tabs?");
    let (x, y) = d.at("Close 2 tabs");
    d.out
        .press_when("lab:0", "Close 2 tabs", &["-l", &click_keys(x + 2, y)]);
    wait_names(&d, "zulu charlie delta echo foxtrot");
}

/// Names are in the text's colour with their state's sign, a warning is yellow and names its tab, and who asks is named.
#[test]
fn the_question_colours_its_lines_and_names_the_tabs_it_warns_of() {
    let Some(d) = tabs("menuinks") else {
        return;
    };
    named(&d);
    d.here
        .ok(&["set-option", "-p", "-t", ":1", "@claude", "working"]);
    d.here
        .ok(&["set-option", "-p", "-t", ":2", "@claude", "ask"]);
    d.here
        .ok(&["new-session", "-d", "-s", "other", "exec sleep 1000"]);
    d.here
        .ok(&["link-window", "-d", "-s", "lab:2", "-t", "other:"]);
    let seen = question(&d, &["alpha", "bravo"], "X", "close 2 tabs?");
    for line in [
        "⧗ host-a · lab:1 alpha · working",
        "! host-a · lab:2 bravo · asking",
        "1 working: alpha",
        "1 asking: bravo",
        "bravo is in another session too",
    ] {
        assert!(seen.contains(line), "{line}:\n{seen}");
    }
    let inked = d.out.ok(&["capture-pane", "-p", "-e", "-t", "lab:0"]);
    let line = |what: &str| {
        let found = inked.lines().find(|l| l.contains(what));
        found.expect("the line").to_owned()
    };
    let rgb = |c: u32| format!("38;2;{};{};{}", c >> 16, (c >> 8) & 255, c & 255);
    // dim is SGR 2, on its own or in a list; a colour's own `;2;` follows a 38 or 48
    let dim = |l: &str| l.contains("\x1b[2m") || l.contains("\x1b[0;2;");
    let name = line("alpha");
    assert!(name.contains(&rgb(0xc9_d1dc)) && !dim(&name), "{name:?}");
    let warns = line("is in another session");
    assert!(warns.contains(&rgb(0xe6_c07b)) && !dim(&warns), "{warns:?}");
}

/// A tab menu's Restart… and Close… ask the same question as a selection's, and it names the panes that stay and go.
#[test]
fn a_tab_menus_restart_asks_the_same_question_and_names_its_panes() {
    let Some(d) = tabs("menutab") else {
        return;
    };
    d.here.ok(&["split-window", "-d", "-t", ":1", "exec cat"]);
    let (x, y) = d.at("alpha");
    d.right_click_tab(x + 1, y, "Restart…");
    key(&d, "Restart…", "R");
    let seen = opened(&d, "restart 1 alpha?");
    for line in ["stays · sleep", "closes · cat", "Keep it", "Restart"] {
        assert!(seen.contains(line), "{line}:\n{seen}");
    }
    key(&d, "Keep it", "Enter");
    d.out.wait(&SEE, |t| !t.contains("Keep it"));
    let panes = ["list-panes", "-t", ":1", "-F", "#{pane_current_command}"];
    assert_eq!(d.here.ok(&panes).trim(), "sleep\ncat");
    d.right_click_tab(x + 1, y, "Close…");
    key(&d, "Close…", "X");
    opened(&d, "close 1 alpha?");
    key(&d, "Keep it", "y");
    wait_names(&d, "zulu bravo charlie delta echo foxtrot");
}

/// Respawn leaves a tab its first pane only, and the question says how many panes go with that.
#[test]
fn restart_says_how_many_split_panes_close() {
    let Some(d) = tabs("menubeside") else {
        return;
    };
    d.here
        .ok(&["split-window", "-d", "-t", ":1", "exec sleep 999"]);
    let seen = question(&d, &["alpha", "echo"], "R", "restart 2 tabs?");
    assert!(seen.contains("1 pane beside them closes: alpha"), "{seen}");
    key(&d, "Restart 2 tabs", "y");
    d.here
        .wait(&["list-panes", "-t", ":1", "-F", "#{pane_id}"], |t| {
            t.lines().count() == 1
        });
}

#[test]
fn close_says_when_a_tab_is_in_another_session_too() {
    let Some(d) = tabs("menulinked") else {
        return;
    };
    let ids = d
        .here
        .ok(&["list-windows", "-F", "#{window_name} #{window_id}"]);
    let id = |name: &str| {
        let line = ids.lines().find_map(|l| l.strip_prefix(name));
        line.expect("a window").trim().to_owned()
    };
    // and a view's own session, by the agent's mark and not by its name, does not count
    for (session, tab) in [("_dnl_mine", "charlie "), ("_dnl_1", "delta ")] {
        d.here
            .ok(&["new-session", "-d", "-s", session, "exec sleep 1000"]);
        let to = format!("{session}:");
        d.here.ok(&["link-window", "-d", "-s", &id(tab), "-t", &to]);
    }
    d.here
        .ok(&["set-option", "-t", "_dnl_1", "@dnl_agent", "1"]);
    let seen = question(&d, &["charlie", "delta"], "X", "close 2 tabs?");
    assert!(seen.contains("charlie is in another session too"), "{seen}");
}

/// Respawn keeps a tab's first pane: an agent in another one ends, and the question says it.
#[test]
fn restart_says_when_an_agent_is_not_in_its_first_pane() {
    let Some(d) = tabs("menusecond") else {
        return;
    };
    let second = d.here.ok(&[
        "split-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        ":1",
        "exec sleep 999",
    ]);
    d.here
        .ok(&["set-option", "-p", "-t", second.trim(), "@claude", "idle"]);
    // one in its first pane is restarted with its tab: not counted
    d.here
        .ok(&["set-option", "-p", "-t", ":5", "@claude", "idle"]);
    let seen = question(&d, &["alpha", "echo"], "R", "restart 2 tabs?");
    assert!(
        seen.contains("alpha: 1 agent is not in its first pane, it ends"),
        "{seen}"
    );
}

/// The tab the client is looking at, two panes in it: tmux 3.8a's respawn-window ends the whole server there (its issue 5757), and a
/// kill-window is asked the same. Each leaves the server alive; a restart leaves the first pane.
fn the_tab_looked_at(name: &str, key_of: &str, title: &str, yes: &str, want: &str) {
    let Some(d) = tabs(name) else {
        return;
    };
    d.here.ok(&["select-window", "-t", ":1"]);
    // the split one is the active pane, as after a split by hand
    d.here.ok(&["split-window", "-t", ":1", "exec sleep 999"]);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let panes = |d: &Desk| {
        d.here.ok(&[
            "list-panes",
            "-s",
            "-F",
            "#{window_name}:#{pane_id}:#{pane_pid}",
        ])
    };
    let of_alpha = |all: &str| {
        all.lines()
            .filter(|l| l.starts_with("alpha:"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let before = of_alpha(&panes(&d));
    assert_eq!(before.len(), 2, "{before:?}");
    question(&d, &["alpha", "echo"], key_of, title);
    key(&d, yes, "y");
    wait_names(&d, want);
    if key_of == "X" {
        return;
    }
    let first = before[0].rsplit_once(':').expect("a pid").0;
    daneel_lab::until(
        "the first pane alone, started again",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || match of_alpha(&panes(&d)) {
            now if now.len() == 1 && now[0].starts_with(first) && now[0] != before[0] => Ok(()),
            now => Err(format!("{before:?} {now:?}")),
        },
    );
}

#[test]
fn restart_of_the_tab_looked_at_keeps_the_server_and_its_first_pane() {
    the_tab_looked_at(
        "menulooked",
        "R",
        "restart 2 tabs?",
        "Restart 2 tabs",
        NAMES,
    );
}

#[test]
fn close_of_the_tab_looked_at_keeps_the_server() {
    the_tab_looked_at(
        "menulookedx",
        "X",
        "close 2 tabs?",
        "Close 2 tabs",
        "zulu bravo charlie delta foxtrot",
    );
}

/// The same on a server without Daneel's configuration, where tmux 3.8a's `respawn-window -k` on a looked-at tab of two panes ends the
/// server (the configuration's redraw can hide it): the verb that the question's yes runs. On a tmux with patch 0006 the server would live
/// either way, so there this holds what is left, not what restarts it: only on a stock 3.8a can it fail for that.
#[test]
fn restart_on_a_bare_server_keeps_it() {
    let here = daneel_lab::Server::start("menubare-in");
    here.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    let out = daneel_lab::Server::start("menubare-out");
    out.ok(&["resize-window", "-t", "lab:0", "-x", "100", "-y", "30"]);
    let attach = format!("exec env -u TMUX tmux -u -S '{}' attach", here.sock());
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    here.wait(&["list-clients", "-F", "#{client_width}"], |t| {
        t.trim() == "100"
    });
    let dir = here.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, here.sock());
    std::fs::write(dir.join("config.json"), config).expect("write");
    here.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 1000"]);
    here.ok(&["split-window", "-t", "lab:0", "exec sleep 999"]);
    let list = |f: &str| here.ok(&["list-panes", "-t", "lab:0", "-F", f]);
    let (window, session) = (list("#{window_id}"), list("#{session_id}"));
    let (window, session) = (window.lines().next(), session.lines().next());
    let (window, session) = (window.expect("a window"), session.expect("a session"));
    let panes = list("#{s/%//:pane_id}")
        .lines()
        .collect::<Vec<_>>()
        .join(",");
    let before = list("#{pane_id}:#{pane_pid}");
    let client = here.ok(&["list-clients", "-F", "#{client_name}"]);
    let daneel = env!("CARGO_BIN_EXE_daneel");
    here.ok(&[
        "run-shell",
        "-b",
        &format!(
            "DANEEL_CLIENT='{}' '{daneel}' bar-menu restart '{session}' '{}' {window}/{panes}",
            client.trim(),
            here.ok(&["display-message", "-p", "##{pid}-##{start_time}"])
                .trim()
        ),
    ]);
    let first = before.lines().next().expect("a pane");
    let id = first.split(':').next().expect("an id");
    daneel_lab::until(
        "the first pane alone, started again",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || match list("#{pane_id}:#{pane_pid}") {
            now if now.lines().count() == 1 && now.starts_with(id) && now.trim() != first => Ok(()),
            now => Err(format!("{before:?} {now:?}")),
        },
    );
}

/// Restart keeps the pane that respawn-window keeps, the first in the tab's list, which is not the oldest after a split before it.
#[test]
fn restart_keeps_the_first_pane_of_the_list_not_the_oldest() {
    let Some(d) = tabs("menufirst") else {
        return;
    };
    let new = d.here.ok(&[
        "split-window",
        "-b",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        ":1",
        "exec sleep 999",
    ]);
    question(&d, &["alpha", "echo"], "R", "restart 2 tabs?");
    key(&d, "Restart 2 tabs", "y");
    d.here
        .wait(&["list-panes", "-t", ":1", "-F", "#{pane_id}"], |t| {
            t.trim() == new.trim()
        });
}

/// A tab that closes between the check and the restart: tmux answers a format asked of a window that is gone with the current window, so
/// nothing is asked of it by its window. The hook closes alpha as soon as its panes are listed for the check.
#[test]
fn a_tab_that_closes_as_it_is_restarted_leaves_the_current_window_alone() {
    let Some(d) = tabs("menugone") else {
        return;
    };
    // the current window, two panes: what a mistaken restart would take
    d.here
        .ok(&["split-window", "-d", "-t", ":0", "exec sleep 999"]);
    let current = || {
        d.here
            .ok(&["list-panes", "-t", "zulu", "-F", "#{pane_id}:#{pane_pid}"])
    };
    let before = current();
    let alpha = d
        .here
        .ok(&["display-message", "-p", "-t", ":1", "#{window_id}"]);
    // alpha is the first that is acted on: the bar's order
    question(&d, &["alpha", "bravo"], "R", "restart 2 tabs?");
    let hook = format!(
        "set-hook -gu after-list-panes ; kill-window -t '{}'",
        alpha.trim()
    );
    d.here.ok(&["set-hook", "-g", "after-list-panes", &hook]);
    key(&d, "Restart 2 tabs", "y");
    d.out.wait(&SEE, |t| t.contains("Restarted 1 · 1 not:"));
    assert_eq!(current(), before);
}

/// Ids begin again on a new server, so a yes kept from before a restart names other tabs there. The yes is taken from what the question
/// handed to tmux (a `tmux` of the test's own on the PATH writes it down), the server is started anew with windows of the same ids, and the
/// yes is run on it.
#[test]
fn a_yes_from_before_the_server_restarted_closes_nothing() {
    let Some(d) = tabs("menuserver") else {
        return;
    };
    let path = std::env::var_os("PATH").expect("a PATH");
    let real = std::env::split_paths(&path)
        .map(|p| p.join("tmux"))
        .find(|p| p.is_file())
        .expect("tmux");
    let (bin, log) = (d.here.root().join("bin"), d.here.root().join("argv"));
    std::fs::create_dir_all(&bin).expect("mkdir");
    daneel_lab::write_program(
        &bin.join("tmux"),
        &format!(
            "#!/bin/sh\nprintf '%s\\0' \"$@\" >>'{}'\nexec '{}' \"$@\"\n",
            log.display(),
            real.display()
        ),
    );
    let member = d
        .here
        .ok(&["display-message", "-p", "-t", ":3", "#{window_id}"]);
    let daneel = env!("CARGO_BIN_EXE_daneel");
    d.here.ok(&[
        "run-shell",
        "-b",
        &format!(
            "PATH='{}':\"$PATH\" DANEEL_CLIENT='{}' '{daneel}' bar-menu ask close '$0' W {}",
            bin.display(),
            client(&d).trim(),
            member.trim()
        ),
    ]);
    opened(&d, "close 2 tabs of web?");
    let written = std::fs::read(&log).expect("the menu's arguments");
    let yes = written
        .split(|&b| b == 0)
        .map(String::from_utf8_lossy)
        .find(|a| a.contains("bar-menu") && a.contains(" close "))
        .expect("the yes")
        .into_owned();

    // the outer pane stays when its client goes with the server
    d.out.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    d.here.ok(&["kill-server"]);
    let new = ["-f", "/dev/null", "new-session", "-d", "-s", "lab"];
    let sized = ["-x", "120", "-y", "39", "-n", "new0", "exec sleep 1000"];
    let start = [&new[..], &sized[..]].concat();
    daneel_lab::until(
        "a new server, once the old one has gone",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            let made = d.here.tmux(&start);
            made.status
                .success()
                .then_some(())
                .ok_or_else(|| "not yet".to_owned())
        },
    );
    d.here.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    for n in 1..7 {
        let name = format!("new{n}");
        d.here
            .ok(&["new-window", "-d", "-n", &name, "exec sleep 1000"]);
    }
    let attach = format!("exec env -u TMUX tmux -u -S '{}' attach", d.here.sock());
    d.out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    d.here.wait(&["list-clients", "-F", "#{client_name}"], |t| {
        !t.trim().is_empty()
    });
    let all = "new0 new1 new2 new3 new4 new5 new6";
    let file = d.here.root().join("yes");
    let yes = yes.replace("#{client_name}", client(&d).trim());
    std::fs::write(&file, yes).expect("write");
    d.here.ok(&["source-file", file.to_str().expect("UTF-8")]);
    daneel_lab::until(
        "the yes refused, or a tab gone",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let seen = d.out.ok(&SEE);
            if seen.contains("the tmux server restarted") || names(&d) != all {
                return Ok(());
            }
            Err(seen)
        },
    );
    assert_eq!(names(&d), all);
}

/// A tab that another session takes while the question is open is not closed out of both unsaid. A view's own session is none of that.
#[test]
fn a_tab_linked_elsewhere_after_the_question_is_left_alone() {
    let Some(d) = tabs("menulinklate") else {
        return;
    };
    question(&d, &["charlie", "delta"], "X", "close 2 tabs?");
    for (session, tab, mark) in [("other", ":3", ""), ("_dnl_1", ":4", "1")] {
        d.here
            .ok(&["new-session", "-d", "-s", session, "exec sleep 1000"]);
        d.here
            .ok(&["set-option", "-t", session, "@dnl_agent", mark]);
        let to = format!("{session}:");
        d.here
            .ok(&["link-window", "-d", "-s", &format!("lab{tab}"), "-t", &to]);
    }
    key(&d, "Close 2 tabs", "y");
    d.out.wait(&SEE, |t| t.contains("Closed 1 · 1 not:"));
    // by the session's name: the two made since are the newer ones
    let of = |s: &str| {
        let all = d
            .here
            .ok(&["list-windows", "-t", s, "-F", "#{window_name}"]);
        all.lines().collect::<Vec<_>>().join(" ")
    };
    assert_eq!(of("lab"), "zulu alpha bravo charlie echo foxtrot");
    assert!(of("other").contains("charlie"), "{}", of("other"));
}

/// A tab that became a view while the Restart question was open: a restart would connect to that machine again.
#[test]
fn restart_starts_no_view_again() {
    let Some(d) = tabs("menuviewlate") else {
        return;
    };
    question(&d, &["alpha", "echo"], "R", "restart 2 tabs?");
    d.here
        .ok(&["set-option", "-w", "-t", ":1", "@daneel_host", "host-b"]);
    let view = "exec sleep 1000 # view host-b x";
    d.here.ok(&["respawn-pane", "-k", "-t", ":1", view]);
    let pid = |d: &Desk| {
        d.here
            .ok(&["display-message", "-p", "-t", ":1", "#{pane_pid}"])
    };
    let before = pid(&d);
    key(&d, "Restart 2 tabs", "y");
    d.out.wait(&SEE, |t| t.contains("Restarted 1 · 1 not:"));
    assert_eq!(pid(&d), before);
}

/// A pane split into a tab after its panes were listed for the check does not die with it: the check and the act are one call. The hook
/// splits alpha as soon as the panes are listed.
fn split_at_the_last_moment(name: &str, key_of: &str, title: &str, yes: &str, said: &str) {
    let Some(d) = tabs(name) else {
        return;
    };
    let alpha = d
        .here
        .ok(&["display-message", "-p", "-t", ":1", "#{window_id}"]);
    question(&d, &["alpha", "bravo"], key_of, title);
    let hook = format!(
        "set-hook -gu after-list-panes ; split-window -d -t '{}' 'exec sleep 999'",
        alpha.trim()
    );
    d.here.ok(&["set-hook", "-g", "after-list-panes", &hook]);
    key(&d, yes, "y");
    d.out.wait(&SEE, |t| t.contains(said));
    let panes = d.here.ok(&[
        "list-panes",
        "-s",
        "-f",
        &format!("#{{==:#{{window_id}},{}}}", alpha.trim()),
        "-F",
        "#{pane_id}",
    ]);
    assert_eq!(panes.lines().count(), 2, "{panes:?}");
}

#[test]
fn a_pane_split_in_as_the_tab_closes_stays_with_it() {
    split_at_the_last_moment(
        "menusplitx",
        "X",
        "close 2 tabs?",
        "Close 2 tabs",
        "Closed 1 · 1 not:",
    );
}

#[test]
fn a_pane_split_in_as_the_tab_restarts_stays() {
    split_at_the_last_moment(
        "menusplitr",
        "R",
        "restart 2 tabs?",
        "Restart 2 tabs",
        "Restarted 1 · 1 not:",
    );
}

/// Tabs of no group after foxtrot, `t00` on, until the client of 80x20 has `lines` status lines (bar.rows_max 12 shows them all).
fn grow(d: &Desk, from: usize, to: usize, lines: &str) {
    for n in from..to {
        let name = format!("t{n:02}");
        d.here
            .ok(&["new-window", "-d", "-n", &name, "exec sleep 1000"]);
    }
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "12"]);
    d.size(80, 20);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    daneel_lab::until(
        "the status lines",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || match d.here.ok(&["display-message", "-p", "#{status}"]) {
            n if n.trim() == lines => Ok(()),
            n => Err(n),
        },
    );
    let last = format!("t{:02}", to - 1);
    d.out.wait(&SEE, |t| t.contains(&last) && t.contains(READY));
}

/// What a menu on a group's name and a selection's keep at 80x20 under eleven and twelve lines of tabs (8 and 7 rows for a menu, its border
/// two of them): the rules go first, then Fold, Select its tabs and Colour ▸, then the bottom up, never Close… or the bottom border.
#[test]
fn a_short_room_takes_the_rules_then_what_is_elsewhere_and_keeps_close_and_the_border() {
    let Some(d) = tabs("menushort") else {
        return;
    };
    grow(&d, 0, 15, "12");
    choose(&d, &["echo", "foxtrot"]);
    let both = [
        (
            "8 rows",
            &[
                "Rename…",
                "Swap the two",
                "Put in group ▸",
                "Take out of the group",
                "Restart…",
                "Close…",
            ][..],
            // whole: six items in six rows
            &[
                "Swap the two",
                "Put in group ▸",
                "Export as ▸",
                "Restart…",
                "Close…",
                "End the selection",
            ][..],
        ),
        (
            "7 rows",
            &[
                "Rename…",
                "Swap the two",
                "Put in group ▸",
                "Take out of the group",
                "Close…",
            ][..],
            // Export as ▸ goes before Restart… and End the selection
            &[
                "Swap the two",
                "Put in group ▸",
                "Restart…",
                "Close…",
                "End the selection",
            ][..],
        ),
    ];
    for (n, (room, group, selection)) in both.into_iter().enumerate() {
        if n == 1 {
            grow(&d, 15, 17, "13");
        }
        right_click(&d, "▾ api");
        let (items, whole) = menu_rows::rows(&opened(&d, "api group · 2 tabs"), "api group");
        assert!(whole, "{room}: no bottom border: {items:?}");
        assert_eq!(items, group, "{room}");
        key(&d, "Close…", "Escape");
        d.out.wait(&SEE, |t| !t.contains("Close…"));
        right_click(&d, "echo");
        let (items, whole) = menu_rows::rows(&opened(&d, "2 tabs"), "2 tabs");
        assert!(whole, "{room}: no bottom border: {items:?}");
        assert_eq!(items, selection, "{room}");
        key(&d, "Close…", "Escape");
        d.out.wait(&SEE, |t| !t.contains("Close…"));
    }
    // nothing chosen: no End the selection to take, so Restart… goes
    key(&d, "2 selected", "Escape");
    d.out.wait(&SEE, |t| !t.contains("selected"));
    right_click(&d, "▾ api");
    let (items, whole) = menu_rows::rows(&opened(&d, "api group · 2 tabs"), "api group");
    assert!(whole, "no bottom border: {items:?}");
    assert_eq!(
        items,
        [
            "Rename…",
            "Swap the two",
            "Put in group ▸",
            "Take out of the group",
            "Close…"
        ]
    );
    assert_eq!(
        groups(&d).split(' ').take(7).collect::<Vec<_>>().join(" "),
        AS_MADE
    );
}

/// A group's Rename… writes where a tab's does: the line editor on the last line, with its keys, and the first line of tabs stays in sight.
/// Escape keeps the name.
#[test]
fn a_groups_rename_is_the_tabs_line_on_the_last_line() {
    let Some(d) = tabs("menurename") else {
        return;
    };
    right_click(&d, "▾ api");
    opened(&d, "api group · 2 tabs");
    key(&d, "Rename…", "r");
    let seen = d.out.wait(&SEE, |t| t.contains("rename api group › api"));
    let rows: Vec<&str> = seen.lines().collect();
    let at = rows.iter().position(|l| l.contains("rename api group ›"));
    assert_eq!(at, Some(rows.len() - 1), "not on the last line:\n{seen}");
    let last = rows[rows.len() - 1];
    assert!(
        last.contains("↵ save") && last.contains("esc cancel"),
        "{last}"
    );
    assert!(
        rows.iter().any(|l| l.contains("zulu")) && !seen.contains(READY),
        "the first line of tabs is covered, or the hosts line is not:\n{seen}"
    );
    // while it is open the client is held, as a tab's rename holds it (its record ` NAME^ID` in DANEEL_RENAMES: bar.rs, toasts wait for it)
    let renamer = format!("DANEEL_RENAMES= {}^", client(&d));
    d.here.wait(&["show-environment", "-gh"], |t| {
        t.lines().any(|l| {
            l.strip_prefix(&renamer)
                .is_some_and(|id| id.trim_end().parse::<u32>().is_ok() && id.ends_with(' '))
        })
    });
    let held = d
        .here
        .ok(&["list-clients", "-F", daneel_client::BAR_CLIENTS]);
    assert_eq!(held.split(' ').nth(1), Some("1"), "{held}");
    d.out.press_when("lab:0", "rename api group", &["Escape"]);
    d.out.wait(&SEE, |t| {
        !t.contains("rename api group") && t.contains(READY)
    });
    d.here.wait(&["show-environment", "-gh"], |t| {
        !t.contains("DANEEL_RENAMES")
    });
    let held = d
        .here
        .ok(&["list-clients", "-F", daneel_client::BAR_CLIENTS]);
    assert_eq!(held.split(' ').nth(1), Some("0"), "{held}");
    assert_eq!(groups(&d), AS_MADE);
    // and ↵ saves
    right_click(&d, "▾ api");
    opened(&d, "api group · 2 tabs");
    key(&d, "Rename…", "r");
    d.out
        .press_when("lab:0", "rename api group › api", &["-l", "core"]);
    d.out.press_when("lab:0", "› core", &["Enter"]);
    wait_groups(
        &d,
        "zulu= alpha=core bravo=core charlie=web delta=web echo= foxtrot=",
    );
}

/// Put in group ▸ lists the groups by their names alone: no ▸, which is the mark of a folded group or of a submenu, and none of them opens
/// one. A group whose name begins with `-` is a choice as the others are (tmux greys an item whose name begins so), and takes the tabs.
#[test]
fn put_in_group_lists_the_groups_by_their_names() {
    let Some(d) = tabs("menuputin") else {
        return;
    };
    let foxtrot = d
        .here
        .ok(&["display-message", "-p", "-t", ":=foxtrot", "#{window_id}"]);
    d.here.ok(&[
        "set-option",
        "-w",
        "-t",
        &foxtrot,
        // no `--`: set-option takes it for a value (too many arguments), and a value after the option's name is no flag
        "@daneel_group",
        "-x",
    ]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out.wait(&SEE, |t| t.contains("▾ -x"));
    choose(&d, &["echo", "alpha"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    key(&d, "Put in group ▸", "p");
    let seen = opened(&d, "put 2 tabs in");
    let (items, whole) = menu_rows::rows(&seen, "put 2 tabs in");
    assert!(whole, "{seen}");
    assert_eq!(
        items,
        ["api  1 of 2", "web", "-x", "-", "New group from these…"],
        "{seen}"
    );
    // its key is shown: it is not greyed
    assert!(
        seen.lines()
            .any(|l| l.contains("│ -x") && l.contains("(3)")),
        "{seen}"
    );
    key(&d, "put 2 tabs in", "3");
    // the tabs of a group stand together: by name, wherever they stand
    let want = "alpha=-x bravo=api charlie=web delta=web echo=-x foxtrot=-x zulu=";
    daneel_lab::until(
        want,
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let mut all: Vec<String> = groups(&d).split(' ').map(str::to_owned).collect();
            all.sort();
            match all.join(" ") {
                got if got == want => Ok(()),
                got => Err(got),
            }
        },
    );
}

/// The configuration of `tabs`, with this machine named (a tab's export and snooze name its host) and its exports in a folder of the lab.
fn named(d: &Desk) -> std::path::PathBuf {
    let exports = d.here.root().join("exports");
    let config = format!(
        r#"{{"self":{{"name":"host-a"}},"tmux":{{"socket":"{}"}},"export":{{"dir":"{}"}},"poll":{{"interval_ms":500,"timeout_ms":2000}}}}"#,
        d.here.sock(),
        exports.display()
    );
    let dir = d.here.root().join("home/.config/daneel");
    std::fs::write(dir.join("config.json"), config).expect("write");
    exports
}

/// Export as ▸ over two chosen tabs: a file of the format for each of them, with what each pane shows, and no file for a tab not chosen.
#[test]
fn export_over_a_selection_writes_a_file_for_each_tab() {
    let Some(d) = tabs("menuexport") else {
        return;
    };
    let exports = named(&d);
    for (window, mark) in [
        (":1", "MARK-alpha"),
        (":5", "MARK-echo"),
        (":3", "MARK-charlie"),
    ] {
        let run = format!("printf '%s\\n' {mark}; exec sleep 1000");
        d.here
            .ok(&["respawn-pane", "-k", "-t", window, "sh", "-c", &run]);
        d.here
            .wait(&["capture-pane", "-p", "-t", window], |t| t.contains(mark));
    }
    choose(&d, &["alpha", "echo"]);
    right_click(&d, "alpha");
    opened(&d, "2 tabs");
    key(&d, "Export as ▸", "e");
    let seen = opened(&d, "export 2 tabs as");
    assert!(seen.contains("Markdown transcript"), "{seen}");
    assert!(!seen.contains("Copy"), "{seen}");
    key(&d, "export 2 tabs as", "1");
    let files = daneel_lab::until(
        "two files",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let mut all: Vec<String> = std::fs::read_dir(&exports)
                .map(|r| {
                    r.filter_map(Result::ok)
                        .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
                        .collect()
                })
                .unwrap_or_default();
            all.sort();
            match all.len() {
                2 => Ok(all),
                _ => Err(format!("{all:?}")),
            }
        },
    );
    let text = files.join("\n");
    assert!(
        files.iter().any(|f| f.contains("MARK-alpha"))
            && files.iter().any(|f| f.contains("MARK-echo"))
            && !text.contains("MARK-charlie"),
        "{files:?}"
    );
    d.out.wait(&SEE, |t| t.contains("2 exported"));
}

/// The service of the lab's desk, ended with the test.
struct Service(std::process::Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn daneel_in(d: &Desk, args: &[&str]) -> std::process::Command {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_daneel"));
    daneel_lab::lab_env(&mut c, d.here.root()).args(args);
    c
}

/// The panes the service holds snoozed: their window names.
fn snoozed(d: &Desk) -> Result<Vec<String>, String> {
    let o = daneel_in(d, &["--json", "ls"]).output().expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    let v = daneel_json::parse(text.trim_end()).map_err(|_| text.clone())?;
    let hosts = v
        .get("data")
        .and_then(|d| d.get("hosts"))
        .and_then(|h| h.as_array());
    let mut out = Vec::new();
    for h in hosts.into_iter().flatten() {
        let panes = h.get("panes").and_then(|p| p.as_array());
        for p in panes.into_iter().flatten() {
            if p.get("snoozed").and_then(|z| z.as_i64()).unwrap_or(0) > 0 {
                let name = p.get("window_name").and_then(|n| n.as_str()).unwrap_or("");
                out.push(name.to_owned());
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Snooze over a selection of three, two of which ask: the item says so, and the service holds those two off the queue and no other.
#[test]
fn snooze_over_a_selection_snoozes_the_ones_that_ask() {
    let Some(d) = tabs("menusnooze") else {
        return;
    };
    named(&d);
    for w in [":1", ":5", ":3"] {
        d.here.ok(&["set-option", "-p", "-t", w, "@claude", "ask"]);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let log = std::fs::File::create(d.here.root().join("service.log")).expect("create");
    let _service = Service(
        daneel_in(&d, &["client", "run"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .expect("spawn"),
    );
    // the service sees the three ask before anything is snoozed
    daneel_lab::until(
        "the service answers",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let o = daneel_in(&d, &["--json", "ls"]).output().expect("spawn");
            let t = String::from_utf8_lossy(&o.stdout).into_owned();
            let served = t.contains("\"source\":\"service\"");
            match served
                && t.matches("\"blocked\"").count() >= 3
                && snoozed(&d).is_ok_and(|s| s.is_empty())
            {
                true => Ok(()),
                false => Err(t),
            }
        },
    );
    choose(&d, &["alpha", "bravo", "echo"]);
    right_click(&d, "alpha");
    let seen = opened(&d, "3 tabs");
    assert!(seen.contains("Snooze 15 m  2 of 3"), "{seen}");
    key(&d, "Snooze 15 m", "z");
    daneel_lab::until(
        "alpha and echo snoozed, no other",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || match snoozed(&d) {
            Ok(s) if s == ["alpha", "echo"] => Ok(()),
            got => Err(format!("{got:?}")),
        },
    );
    d.out.wait(&SEE, |t| t.contains("2 snoozed 15 m"));
}

/// The lines of the popup on the screen: what stands between its side borders.
fn popup_lines(screen: &str) -> Vec<String> {
    screen
        .lines()
        .filter_map(|l| {
            let a = l.find('│')?;
            let b = l.rfind('│')?;
            (b > a).then(|| l[a + '│'.len_utf8()..b].trim().to_owned())
        })
        .collect()
}

/// A selection of more tabs than the client holds: Close…'s question is a popup that lists every tab, its machine first, and scrolls by keys
/// and the wheel; Enter keeps them all; `y` closes exactly them.
#[test]
fn a_question_longer_than_the_client_lists_every_tab_and_scrolls() {
    let Some(d) = tabs("menulong") else {
        return;
    };
    named(&d);
    let many: Vec<String> = (1..=14).map(|n| format!("m{n:02}")).collect();
    for name in &many {
        let made = d.here.ok(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-n",
            name,
            "exec sleep 1000",
        ]);
        d.here
            .ok(&["set-option", "-w", "-t", &made, "@daneel_group", "many"]);
    }
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "12"]);
    d.size(120, 24);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out.wait(&SEE, |t| {
        t.contains("m14") && t.contains("▾ many") && t.contains(READY)
    });
    let before = names(&d);
    // a Ctrl+click on the group's name chooses its tabs
    let (x, y) = d.at("▾ many");
    let keys = format!("\x1b[<{CTRL};{x};{y}M\x1b[<{CTRL};{x};{y}m");
    d.out.press_when("lab:0", READY, &["-l", &keys]);
    d.out.wait(&SEE, |t| t.contains("14 selected"));
    let ask = |d: &Desk| {
        right_click(d, "m01");
        opened(d, "14 tabs");
        key(d, "Close…", "X");
        let seen = d.out.popup("lab:0", "Keep them");
        assert!(seen.contains("close 14 tabs?"), "{seen}");
        seen
    };
    let first = ask(&d);
    let shown = |screen: &str| -> Vec<String> {
        popup_lines(screen)
            .into_iter()
            .filter_map(|l| {
                l.strip_prefix("host-a · ")
                    .and_then(|r| r.split_once(' '))
                    .map(|(_, name)| name.to_owned())
            })
            .collect()
    };
    let at_first = shown(&first);
    assert!(
        at_first.first().map(String::as_str) == Some("m01")
            && !at_first.contains(&"m14".to_owned()),
        "the list should open at its top, longer than the popup:\n{first}"
    );
    assert!(
        first.contains("Keep them") && first.contains("Close 14 tabs"),
        "{first}"
    );
    let mut seen: Vec<String> = at_first;
    // the wheel, a line a notch, then the keys to the end
    let (x, y) = d.at("· lab:7 m01");
    d.out
        .press_when("lab:0", "Keep them", &["-l", &format!("\x1b[<65;{x};{y}M")]);
    let wheeled = d.out.wait(&SEE, |t| t.contains("↑↓ 2-"));
    seen.extend(shown(&wheeled));
    for top in 3..=16 {
        d.out.press_when("lab:0", "Keep them", &["Down"]);
        let after = format!("↑↓ {top}-");
        let screen = d.out.wait(&SEE, |t| {
            t.contains(&after) || t.contains("/ 16 ") && shown(t).contains(&"m14".to_owned())
        });
        seen.extend(shown(&screen));
        if shown(&screen).contains(&"m14".to_owned()) {
            break;
        }
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen, many, "every tab is reached by scrolling");
    // Enter keeps: the question goes and no tab with it
    d.out.press_when("lab:0", "Keep them", &["Enter"]);
    d.out.wait(&SEE, |t| !t.contains("Keep them"));
    nothing_closed_here(&d, &before);
    ask(&d);
    d.out.press_when("lab:0", "Keep them", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("Keep them"));
    nothing_closed_here(&d, &before);
    // the mouse form: a left click on the yes, past its first 300 ms, closes exactly the fourteen
    ask(&d);
    std::thread::sleep(Duration::from_millis(350)); // sleep: past question.rs SECOND_CLICK, in which no press counts
    let (x, y) = d.at("Close 14 tabs");
    d.out
        .press_when("lab:0", "Close 14 tabs", &["-l", &click_keys(x + 2, y)]);
    wait_names(&d, NAMES);
}

/// Another menu is up and every tab is still there: a yes would have closed some by then.
fn nothing_closed_here(d: &Desk, before: &str) {
    right_click(d, "▾ web");
    opened(d, "web group · 2 tabs");
    key(d, "web group", "Escape");
    d.out.wait(&SEE, |t| !t.contains("web group ·"));
    assert_eq!(names(d), before);
}

/// `daneel --json …` as a program outside tmux runs it (an assistant): no client of its own. Its output's `data`, or the whole error.
fn door(d: &Desk, args: &[&str]) -> Result<daneel_json::Value, daneel_json::Value> {
    door_from(d, args, None)
}

/// The same from a tmux client: `client`, as the bar's menus are run with DANEEL_CLIENT, inside that server.
fn door_from(
    d: &Desk,
    args: &[&str],
    client: Option<&str>,
) -> Result<daneel_json::Value, daneel_json::Value> {
    let mut c = daneel_in(d, &["--json"]);
    c.args(args);
    if let Some(client) = client {
        let pid = d.here.ok(&["display-message", "-p", "#{pid}"]);
        c.env("TMUX", format!("{},{pid},0", d.here.sock()))
            .env("DANEEL_CLIENT", client);
    }
    let o = c.output().expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    let v = daneel_json::parse(text.trim_end()).expect("JSON");
    match (o.status.success(), v.get("data")) {
        (true, Some(data)) => Ok(data.clone()),
        _ => Err(v),
    }
}

fn text_of<'a>(v: &'a daneel_json::Value, k: &str) -> &'a str {
    v.get(k).and_then(daneel_json::Value::as_str).unwrap_or("")
}

fn int_of(v: &daneel_json::Value, k: &str) -> i64 {
    v.get(k).and_then(daneel_json::Value::as_i64).unwrap_or(-1)
}

/// `name:done` of each tab of a door's answer, `name:left` for one it holds not for.
fn tabs_said(v: &daneel_json::Value) -> Vec<String> {
    let tabs = v
        .get("tabs")
        .and_then(daneel_json::Value::as_array)
        .expect("tabs");
    tabs.iter()
        .map(|t| {
            let how = match (
                t.get("done").and_then(daneel_json::Value::as_bool),
                t.get("left"),
            ) {
                (Some(true), _) => "done",
                (_, Some(_)) => "left",
                _ => "not",
            };
            assert_eq!(text_of(t, "machine"), "host-a", "{t}");
            assert!(text_of(t, "session").starts_with('$'), "{t}");
            assert!(int_of(t, "window_id") >= 0, "{t}");
            format!("{}:{how}", text_of(t, "name"))
        })
        .collect()
}

/// `group seen NAME`: the group's done tab seen, the other said as left, by the menus' rule; the JSON says each.
#[test]
fn the_door_marks_a_groups_done_tabs_seen() {
    let Some(d) = tabs("doorseen") else {
        return;
    };
    named(&d);
    done(&d, &[":1"]);
    let v = door(&d, &["group", "seen", "api"]).expect("seen");
    assert_eq!(
        (text_of(&v, "verb"), text_of(&v, "group")),
        ("seen", "api"),
        "{v}"
    );
    assert_eq!(
        (int_of(&v, "done"), int_of(&v, "not"), int_of(&v, "left")),
        (1, 0, 1),
        "{v}"
    );
    assert_eq!(tabs_said(&v), ["alpha:done", "bravo:left"], "{v}");
    d.here
        .wait(&["show-options", "-pv", "-t", ":1", "@claude"], |t| {
            t.trim() == "idle"
        });
    // the text names each tab by its machine first, then its session, number and name
    let o = daneel_in(&d, &["group", "seen", "api"])
        .output()
        .expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    let session = d.here.ok(&["display-message", "-p", "#{session_id}"]);
    for line in [
        format!("host-a {session}:1 alpha  left: nothing done to mark seen"),
        format!("host-a {session}:2 bravo  left: nothing done to mark seen"),
    ] {
        assert!(text.lines().any(|l| l == line), "{line}:\n{text}");
    }
    // a group there is not
    let e = door(&d, &["group", "seen", "nowhere"]).expect_err("refused");
    assert!(e.to_string().contains("no tab is in a group"), "{e}");
}

/// A session group shows its windows in each of its sessions: the door takes each tab once, by a group's name or by numbers (audit: Close… was
/// refused as over two sessions, Export wrote two files, Seen counted two); numbers read from another tmux server are refused.
#[test]
fn a_session_group_holds_each_tab_once() {
    let Some(d) = tabs("doortwin") else {
        return;
    };
    let exports = named(&d);
    let session = d.here.ok(&["display-message", "-p", "#{session_id}"]);
    d.here
        .ok(&["new-session", "-d", "-s", "twin", "-t", session.trim()]);
    done(&d, &[":1"]);
    let v = door(&d, &["group", "seen", "api"]).expect("seen");
    assert_eq!(tabs_said(&v), ["alpha:done", "bravo:left"], "{v}");
    let pid = d.here.ok(&["display-message", "-p", "#{pid}"]);
    let id = |w: &str| {
        d.here
            .ok(&["display-message", "-p", "-t", w, "#{window_id}"])
    };
    let (a, b) = (id(":1"), id(":2"));
    let windows = |verb: &'static str, pid: &str| {
        ["group", "windows", verb, pid.trim(), a.trim(), b.trim()].map(str::to_owned)
    };
    done(&d, &[":1"]);
    let v = door(&d, &args(&windows("seen", &pid))).expect("seen");
    assert_eq!(tabs_said(&v), ["alpha:done", "bravo:left"], "{v}");
    let v = door(&d, &args(&windows("export", &pid))).expect("export");
    assert_eq!(tabs_said(&v), ["alpha:done", "bravo:done"], "{v}");
    let files = std::fs::read_dir(&exports).expect("exports").count();
    assert_eq!(files, 2, "{v}");
    // Close… from the client: one session's tabs, asked there
    let client = client(&d);
    door_from(&d, &args(&windows("close", &pid)), Some(client.trim())).expect("asked");
    door_question(&d, "close 2 tabs?");
    after_its_quiet_second();
    d.out.press_when("lab:0", "esc: Keep them", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("esc: Keep them"));
    // another server's numbers
    let e = door(&d, &args(&windows("seen", "1"))).expect_err("refused");
    assert!(e.to_string().contains("started again"), "{e}");
    assert_eq!(names(&d), NAMES);
}

fn args(w: &[String; 6]) -> Vec<&str> {
    w.iter().map(String::as_str).collect()
}

/// The panel's Close… runs the door 0.3 s after the panel has gone (own::ask_later): its question opens on the panel's client, and a refusal
/// is said on that client, with nothing over the pane (audit: the failed command line in view mode took the person's keys).
#[test]
fn a_question_later_is_asked_or_its_refusal_said() {
    let Some(d) = tabs("asklater") else {
        return;
    };
    named(&d);
    let client = client(&d);
    let client = client.trim();
    let pid = d.here.ok(&["display-message", "-p", "#{pid}"]);
    let pid: i64 = pid.trim().parse().expect("pid");
    let id = |w: &str| {
        let id = d
            .here
            .ok(&["display-message", "-p", "-t", w, "#{window_id}"]);
        id.trim()[1..].parse::<u32>().expect("@N")
    };
    let program = env!("CARGO_BIN_EXE_daneel");
    let later = |pid: i64| {
        let line = daneel_client::own::ask_later_line(client, program, "close", pid, &[id(":1")]);
        d.here.ok(&["run-shell", "-b", "-C", "-d", "0.3", &line]);
    };
    later(pid);
    let seen = d.out.popup("lab:0", "esc: Keep it");
    assert!(
        seen.contains("asked by a command: close 1 alpha?"),
        "{seen}"
    );
    after_its_quiet_second();
    d.out.press_when("lab:0", "esc: Keep it", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("esc: Keep it"));
    later(pid + 1);
    d.out.wait(&SEE, |t| t.contains("started again"));
    let in_mode = ["list-panes", "-a", "-F", "#{pane_in_mode}"];
    std::thread::sleep(Duration::from_millis(500)); // sleep: what must not come, the command line in view mode after the refusal
    let mode = d.here.ok(&in_mode);
    assert!(!mode.contains('1'), "a pane in a mode: {mode:?}");
    assert_eq!(names(&d), NAMES);
}

/// Export and snooze over a selection of two, from the client that chose them: a file each, and the one that asks snoozed.
#[test]
fn the_door_exports_and_snoozes_a_selection_of_two() {
    let Some(d) = tabs("doorselect") else {
        return;
    };
    let exports = named(&d);
    for w in [":1", ":5"] {
        d.here.ok(&["set-option", "-p", "-t", w, "@claude", "ask"]);
    }
    d.here
        .ok(&["set-option", "-p", "-t", ":3", "@claude", "ask"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let log = std::fs::File::create(d.here.root().join("service.log")).expect("create");
    let _service = Service(
        daneel_in(&d, &["client", "run"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .expect("spawn"),
    );
    choose(&d, &["alpha", "echo"]);
    let client = client(&d);
    // --select is a client's: without one it is refused
    let e = door(&d, &["group", "export", "--select"]).expect_err("refused");
    assert!(e.to_string().contains("run it from tmux"), "{e}");
    let v = door_from(
        &d,
        &["group", "export", "--select", "--format", "md"],
        Some(&client),
    )
    .expect("export");
    assert_eq!(
        (text_of(&v, "verb"), int_of(&v, "done")),
        ("export", 2),
        "{v}"
    );
    assert!(
        v.get("group")
            .is_some_and(|g| *g == daneel_json::Value::Null),
        "{v}"
    );
    // in the bar's order: echo, of no group, before api's alpha
    assert_eq!(tabs_said(&v), ["echo:done", "alpha:done"], "{v}");
    let paths: Vec<&str> = v
        .get("tabs")
        .and_then(daneel_json::Value::as_array)
        .expect("tabs")
        .iter()
        .map(|t| text_of(t, "path"))
        .collect();
    let files = std::fs::read_dir(&exports).expect("exports").count();
    assert!(
        paths
            .iter()
            .all(|p| p.ends_with(".md") && std::path::Path::new(p).is_file())
            && files == 2,
        "{paths:?}"
    );
    daneel_lab::until(
        "the service answers",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let o = daneel_in(&d, &["--json", "ls"]).output().expect("spawn");
            let t = String::from_utf8_lossy(&o.stdout).into_owned();
            match t.contains("\"source\":\"service\"") && t.matches("\"blocked\"").count() >= 3 {
                true => Ok(()),
                false => Err(t),
            }
        },
    );
    // ls --json: each pane of this machine with its tab's group
    let o = daneel_in(&d, &["--json", "ls"]).output().expect("spawn");
    let v = daneel_json::parse(String::from_utf8_lossy(&o.stdout).trim_end()).expect("JSON");
    let hosts = v
        .get("data")
        .and_then(|d| d.get("hosts"))
        .and_then(daneel_json::Value::as_array)
        .expect("hosts");
    let mut grouped: Vec<String> = hosts
        .iter()
        .flat_map(|h| {
            h.get("panes")
                .and_then(daneel_json::Value::as_array)
                .unwrap_or(&[])
                .iter()
        })
        .map(|p| {
            let g = match p.get("group") {
                Some(daneel_json::Value::Null) => "-",
                Some(g) => g.as_str().unwrap_or("?"),
                None => "absent",
            };
            format!("{}={g}", text_of(p, "window_name"))
        })
        .collect();
    grouped.sort();
    assert_eq!(
        grouped,
        [
            "alpha=api",
            "bravo=api",
            "charlie=web",
            "delta=web",
            "echo=-",
            "foxtrot=-",
            "zulu=-"
        ],
        "{v}"
    );
    // group ls --json: each group's machines and counts, each tab's machine and state
    let v = door(&d, &["group", "ls"]).expect("ls");
    let groups = v
        .get("groups")
        .and_then(daneel_json::Value::as_array)
        .expect("groups");
    let web = groups
        .iter()
        .find(|g| text_of(g, "name") == "web")
        .expect("web");
    let machines = web
        .get("machines")
        .and_then(daneel_json::Value::as_array)
        .expect("machines");
    assert_eq!(
        machines
            .iter()
            .filter_map(daneel_json::Value::as_str)
            .collect::<Vec<_>>(),
        ["host-a"],
        "{v}"
    );
    let counts = web.get("counts").expect("counts");
    assert_eq!(
        (
            int_of(counts, "ask"),
            int_of(counts, "done"),
            int_of(counts, "busy")
        ),
        (1, 0, 0),
        "{v}"
    );
    let tabs = web
        .get("windows")
        .and_then(daneel_json::Value::as_array)
        .expect("windows");
    assert_eq!(text_of(&tabs[0], "state"), "ask", "{v}");
    assert_eq!(text_of(&tabs[0], "machine"), "host-a", "{v}");
    let v = door_from(&d, &["group", "snooze", "--select"], Some(&client)).expect("snooze");
    assert_eq!((int_of(&v, "done"), int_of(&v, "left")), (2, 0), "{v}");
    daneel_lab::until(
        "alpha and echo snoozed, charlie not",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || match snoozed(&d) {
            Ok(s) if s == ["alpha", "echo"] => Ok(()),
            got => Err(format!("{got:?}")),
        },
    );
}

/// The question a command opened, drawn whole: its frame, its keep line and its title, which says a command asked.
fn door_question(d: &Desk, title: &str) -> String {
    let seen = d.out.popup("lab:0", "esc: Keep them");
    assert!(
        seen.contains(&format!("asked by a command: {title}")),
        "{seen}"
    );
    seen
}

/// Past the question's first second, in which it takes no key.
fn after_its_quiet_second() {
    std::thread::sleep(Duration::from_millis(1200)); // sleep: the command's question takes nothing for 1 s after it opens (question.rs QUIET)
}

/// `group close NAME` from no client (an assistant): the question opens on the session's latest client as the popup in its command's form.
/// What a person was typing as it came, `y`, Up Enter, Left Enter, Tab Enter, closes nothing, nor does `y` Enter later; the word `yes` and
/// Enter closes exactly the group's tabs. `group restart` asks the same way.
#[test]
fn the_door_asks_before_it_closes_or_restarts() {
    let Some(d) = tabs("doorclose") else {
        return;
    };
    named(&d);
    let client = client(&d);
    for typed in [
        &["y"][..],
        &["Up", "Enter"],
        &["Left", "Enter"],
        &["Tab", "Enter"],
    ] {
        let v = door(&d, &["group", "close", "web"]).expect("asked");
        let asked = v
            .get("asked")
            .and_then(daneel_json::Value::as_array)
            .expect("asked");
        assert_eq!(asked.len(), 1, "{v}");
        assert_eq!(
            (text_of(&asked[0], "client"), int_of(&asked[0], "tabs")),
            (client.as_str(), 2),
            "{v}"
        );
        let seen = door_question(&d, "close 2 tabs of web?");
        assert!(
            seen.contains("host-a · lab:3 charlie") && seen.contains("host-a · lab:4 delta"),
            "{seen}"
        );
        // at once, as the keys of somebody typing in a pane would come
        d.out.press_when("lab:0", "esc: Keep them", typed);
        after_its_quiet_second();
        // taken in its first second, they went nowhere and it is still there; on a slow machine taken later, Enter kept. A key alone is no
        // yes either: `y` Enter after the second keeps
        if d.out.ok(&SEE).contains("esc: Keep them") {
            d.out.press_when("lab:0", "esc: Keep them", &["y"]);
            d.out.press_when("lab:0", "esc: Keep them", &["Enter"]);
            d.out.wait(&SEE, |t| !t.contains("esc: Keep them"));
        }
        assert_eq!(names(&d), NAMES, "{typed:?}");
    }
    let pids = |d: &Desk| {
        d.here
            .ok(&["list-windows", "-F", "#{window_name}:#{pane_pid}"])
    };
    let before = pids(&d);
    door(&d, &["group", "restart", "api"]).expect("asked");
    door_question(&d, "restart 2 tabs of api?");
    after_its_quiet_second();
    d.out.press_when("lab:0", "esc: Keep them", &["-l", "yes"]);
    d.out.press_when("lab:0", " yes ", &["Enter"]);
    daneel_lab::until(
        "alpha and bravo started again, no other",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let now = pids(&d);
            let changed: Vec<&str> = before
                .lines()
                .zip(now.lines())
                .filter(|(a, b)| a != b)
                .filter_map(|(a, _)| a.split(':').next())
                .collect();
            match changed == ["alpha", "bravo"] {
                true => Ok(()),
                false => Err(format!("{changed:?}")),
            }
        },
    );
    door(&d, &["group", "close", "web"]).expect("asked");
    door_question(&d, "close 2 tabs of web?");
    after_its_quiet_second();
    d.out.press_when("lab:0", "esc: Keep them", &["-l", "yes"]);
    d.out.press_when("lab:0", " yes ", &["Enter"]);
    wait_names(&d, "zulu alpha bravo echo foxtrot");
}

/// A popup already on the client (the panel, Peek, any other): the door asks nothing, says why, and leaves that popup as it was.
#[test]
fn the_door_refuses_to_ask_over_an_open_popup() {
    let Some(d) = tabs("doorpopup") else {
        return;
    };
    named(&d);
    let client = client(&d);
    // display-popup from outside the server waits until its popup closes: it is left running, and ended by its pid
    let mut other = d
        .here
        .command()
        .args([
            "display-popup",
            "-c",
            &client,
            "-T",
            " mine ",
            "-E",
            "printf OTHER-POPUP; exec sleep 30",
        ])
        .spawn()
        .expect("spawn");
    d.out.popup("lab:0", "OTHER-POPUP");
    for verb in ["close", "restart"] {
        let e = door(&d, &["group", verb, "web"]).expect_err("refused");
        let err = e.get("error").expect("an error");
        assert_eq!(text_of(err, "code"), "no_terminal", "{e}");
        assert!(
            text_of(err, "message").contains("a popup is open on"),
            "{e}"
        );
    }
    // that popup stays, with what it shows; tmux took its title (measured on 3.8a, close.rs open_long), and no question is there
    let seen = d.out.ok(&SEE);
    assert!(
        seen.contains("OTHER-POPUP") && !seen.contains("asked by a command"),
        "{seen}"
    );
    assert_eq!(names(&d), NAMES);
    let _ = other.kill();
    let _ = other.wait();
}

/// A group in two sessions, the second's client with a popup open: the refusal there closes the question already opened on the first's,
/// so no question is left open by a refusal (door.rs's header; hunt: it stayed, and a yes there closed the tabs).
#[test]
fn a_refusal_on_a_second_session_leaves_no_question_open() {
    let Some(d) = tabs("doortwo") else {
        return;
    };
    named(&d);
    d.here.ok(&[
        "new-session",
        "-d",
        "-s",
        "solo",
        "-n",
        "s1",
        "exec sleep 1000",
    ]);
    d.here
        .ok(&["set-option", "-w", "-t", "solo:s1", "@daneel_group", "web"]);
    let (pane, second) = d.second_client();
    d.here.ok(&["switch-client", "-c", &second, "-t", "solo"]);
    let mut other = d
        .here
        .command()
        .args([
            "display-popup",
            "-c",
            &second,
            "-T",
            " mine ",
            "-E",
            "printf OTHER-POPUP; exec sleep 30",
        ])
        .spawn()
        .expect("spawn");
    d.out.popup(&pane, "OTHER-POPUP");
    let all = |d: &Desk| d.here.ok(&["list-windows", "-a", "-F", "#{window_id}"]);
    let before = all(&d);
    let e = door(&d, &["group", "close", "web"]).expect_err("refused");
    let message = text_of(e.get("error").expect("an error"), "message");
    // the first session's question was opened before the second refused: the case of the hunt
    assert!(
        message.contains("a popup is open on") && message.contains("asked already"),
        "{e}"
    );
    d.out.wait(&SEE, |t| !t.contains("esc: Keep them"));
    assert_eq!(all(&d), before);
    let _ = other.kill();
    let _ = other.wait();
    // its client gone, the popup stays on the server until its command ends: closed as a person would
    d.here.ok(&["display-popup", "-C", "-c", &second]);
    d.out.wait(&["capture-pane", "-p", "-t", &pane], |t| {
        !t.contains("OTHER-POPUP")
    });
    // asked again, it opens on both clients: the first one's question was really closed (open_door refuses over an open popup)
    let v = door(&d, &["group", "close", "web"]).expect("asked on both");
    let asked = v
        .get("asked")
        .and_then(daneel_json::Value::as_array)
        .expect("asked");
    assert_eq!(asked.len(), 2, "{v}");
}

/// A group on a session with no client: close and restart refuse, say why, and leave every tab.
#[test]
fn the_door_refuses_to_close_with_nobody_to_ask() {
    let Some(d) = tabs("doornobody") else {
        return;
    };
    named(&d);
    d.here.ok(&[
        "new-session",
        "-d",
        "-s",
        "solo",
        "-n",
        "s1",
        "exec sleep 1000",
    ]);
    d.here
        .ok(&["set-option", "-w", "-t", "solo:s1", "@daneel_group", "lone"]);
    let all = |d: &Desk| d.here.ok(&["list-windows", "-a", "-F", "#{window_id}"]);
    let before = all(&d);
    for verb in ["close", "restart"] {
        let e = door(&d, &["group", verb, "lone"]).expect_err("refused");
        let err = e.get("error").expect("an error");
        assert_eq!(text_of(err, "code"), "no_terminal", "{e}");
        assert!(
            text_of(err, "message").contains("no tmux client is on session"),
            "{e}"
        );
    }
    std::thread::sleep(Duration::from_millis(500)); // sleep: what a question's yes would have closed is gone by now
    assert_eq!(all(&d), before);
}

/// The panel's selection by keys acts through the door (bar_menu/door.rs): two asks chosen with `a`, Snooze from the selection's menu snoozes
/// both through the service; two done ones, Mark seen marks both; a group's folder chosen with `a`, Close… opens the door's question on this
/// client once the panel has gone, asked as the door asks (its command's form), and Escape after its quiet second closes nothing.
#[test]
fn the_panels_selection_acts_through_the_door() {
    let Some(d) = tabs("panelsel") else {
        return;
    };
    named(&d);
    done(&d, &[":1", ":2"]);
    for w in [":3", ":4"] {
        d.here.ok(&["set-option", "-p", "-t", w, "@claude", "ask"]);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    // the panel in a popup of this client, as prefix g opens it
    let popup = format!(
        "display-popup -E -w 110 -h 36 -e DANEEL_CLIENT=#{{client_name}} '{} panel'",
        env!("CARGO_BIN_EXE_daneel")
    );
    d.here
        .ok(&["bind-key", "-n", "F12", "run-shell", "-C", &popup]);
    d.out.press_when("lab:0", READY, &["F12"]);
    let log = std::fs::File::create(d.here.root().join("service.log")).expect("create");
    let _service = Service(
        daneel_in(&d, &["client", "run"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .expect("spawn"),
    );
    // NEED YOU: the asks first (charlie, delta), then the done ones; the cursor on charlie
    d.out
        .press_when("lab:0", "host-a 4 delta", &["a", "Down", "a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    d.out.press_when("lab:0", "Put in group…", &["z"]);
    daneel_lab::until(
        "charlie and delta snoozed",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || match snoozed(&d) {
            Ok(mut s) => {
                s.sort();
                if s == ["charlie", "delta"] {
                    Ok(())
                } else {
                    Err(format!("{s:?}"))
                }
            }
            Err(e) => Err(e),
        },
    );
    d.out
        .wait(&SEE, |t| t.contains("Snooze 15 m · 2 of 2 tabs"));
    // api's two done rows, in NEED YOU: group:api, and C-a takes that section
    d.out.press_when(
        "lab:0",
        "Snooze 15 m · 2 of 2 tabs",
        &["/", "g", "r", "o", "u", "p", ":", "a", "p", "i", "Enter"],
    );
    d.out.press_when("lab:0", "group:api", &["C-a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    d.out.press_when("lab:0", "Put in group…", &["x"]);
    // the panel's screen in the failure: what the door said
    daneel_lab::until(
        "alpha and bravo seen",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let seen: Vec<String> = [":1", ":2"]
                .iter()
                .map(|w| d.here.ok(&["show-options", "-pv", "-t", w, "@claude"]))
                .collect();
            if seen.iter().all(|s| s.trim() == "idle") {
                Ok(())
            } else {
                Err(format!("{seen:?}\n{}", d.out.ok(&SEE)))
            }
        },
    );
    d.out.wait(&SEE, |t| t.contains("Mark seen · 2 of 2 tabs"));
    // seen, they stand under api's folder at the next poll, and C-a takes its section; Close… asks as the door asks
    d.out
        .wait(&SEE, |t| t.contains("▾ api") && !t.contains("NEED YOU"));
    d.out.press_when("lab:0", "▾ api", &["C-a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    d.out.press_when("lab:0", "Put in group…", &["X"]);
    let seen = door_question(&d, "close 2 tabs?");
    assert!(
        seen.contains("host-a · lab:1 alpha") && seen.contains("host-a · lab:2 bravo"),
        "{seen}"
    );
    after_its_quiet_second();
    d.out.press_when("lab:0", "esc: Keep them", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("esc: Keep them"));
    assert_eq!(names(&d), NAMES);
}

/// The panel's menus as the bar's (groups.md: "The same menus with the keyboard and in the panel"), by the bar's same verbs: Swap the two
/// over a group's two chosen rows trades their tabs' places; the group's folder has its own menu, whose Colour ▸, Fold and Rename… change
/// the group as the bar's do; Show side by side in one tab joins two chosen tabs into the first through the door, every process kept.
#[test]
fn the_panels_menus_act_as_the_bars() {
    let Some(d) = tabs("panelmenus") else {
        return;
    };
    named(&d);
    for w in [":1", ":2", ":3", ":4", ":5", ":6"] {
        d.here.ok(&["set-option", "-p", "-t", w, "@claude", "idle"]);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let popup = format!(
        "display-popup -E -w 110 -h 36 -e DANEEL_CLIENT=#{{client_name}} '{} panel'",
        env!("CARGO_BIN_EXE_daneel")
    );
    d.here
        .ok(&["bind-key", "-n", "F12", "run-shell", "-C", &popup]);
    d.out.press_when("lab:0", READY, &["F12"]);
    let log = std::fs::File::create(d.here.root().join("service.log")).expect("create");
    let _service = Service(
        daneel_in(&d, &["client", "run"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .expect("spawn"),
    );
    let order = || {
        let all = d.here.ok(&["list-windows", "-F", "#{window_name}"]);
        all.lines().collect::<Vec<_>>().join(" ")
    };
    // web's section by the filter, its two rows chosen: the selection's menu has Swap the two
    d.out.press_when(
        "lab:0",
        "host-a 4 delta",
        &["/", "g", "r", "o", "u", "p", ":", "w", "e", "b", "Enter"],
    );
    // the folder's `a` takes its rows; `.` on a chosen row is the selection's menu, whose items end the selection
    d.out.press_when("lab:0", "group:web", &["Home", "a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["Down", "."]);
    d.out.press_when("lab:0", "Swap the two", &["w"]);
    daneel_lab::until(
        "charlie and delta swapped",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || match order() {
            got if got == "zulu alpha bravo delta charlie echo foxtrot" => Ok(()),
            got => Err(got),
        },
    );
    // web's folder line, its own menu: Colour ▸ 5, then Fold, by its name
    d.out.wait(&SEE, |t| !t.contains("selected ·"));
    d.out.press_when("lab:0", "▾ web", &["Home"]);
    d.out.press_when("lab:0", "▾ web", &["."]);
    d.out.press_when("lab:0", "web group · 2 tabs", &["c"]);
    d.out.press_when("lab:0", "colour of web", &["5"]);
    wait_listed(&d, "web  colour 5");
    d.out.press_when("lab:0", "group:web", &["Home", "."]);
    d.out.press_when("lab:0", "web group · 2 tabs", &["f"]);
    wait_listed(&d, "web  colour 5  folded");
    // Rename…: the line holds its name, all of it chosen: what is typed takes its place
    d.out.press_when("lab:0", "▸ web", &["Home", "."]);
    d.out.press_when("lab:0", "web group · 2 tabs", &["r"]);
    d.out
        .press_when("lab:0", "rename web group ›", &["-l", "ui"]);
    d.out.press_when("lab:0", "› ui", &["Enter"]);
    wait_groups(
        &d,
        "zulu= alpha=api bravo=api delta=ui charlie=ui echo= foxtrot=",
    );
    // echo and foxtrot, in no group: Show side by side joins foxtrot's pane into echo's tab
    let mut clear = vec!["/"];
    clear.extend(["BSpace"; 9]);
    clear.push("Enter");
    d.out.press_when("lab:0", "No session matches", &clear);
    d.out.press_when("lab:0", "foxtrot", &["End", "a"]);
    d.out
        .press_when("lab:0", "1 selected · esc ends it", &["Up", "a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    d.out
        .press_when("lab:0", "Show side by side in one tab", &["v"]);
    wait_names(&d, "zulu alpha bravo delta charlie echo");
    let panes = d
        .here
        .ok(&["display-message", "-p", "-t", ":echo", "#{window_panes}"]);
    assert_eq!(panes.trim(), "2");
}

/// A door's refusal: its exit code, and the JSON's code and message.
fn refused(d: &Desk, args: &[&str]) -> (Option<i32>, String, String) {
    let o = daneel_in(d, &["--json"])
        .args(args)
        .output()
        .expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    let v = daneel_json::parse(text.trim_end()).expect("JSON");
    let err = v.get("error").unwrap_or_else(|| panic!("no error: {text}"));
    (
        o.status.code(),
        text_of(err, "code").to_owned(),
        text_of(err, "message").to_owned(),
    )
}

/// The session the client looks at, `$N`.
fn client_session(d: &Desk) -> String {
    d.here.ok(&["list-clients", "-F", "#{session_id}"])
}

/// `@N` of the window of that name, in the client's session.
fn window_named(d: &Desk, name: &str) -> String {
    let session = client_session(d);
    let all = d.here.ok(&[
        "list-windows",
        "-t",
        &session,
        "-F",
        "#{window_name} #{window_id}",
    ]);
    all.lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix(' ').map(str::to_owned))
        .unwrap_or_else(|| panic!("no window {name}: {all}"))
}

/// Whether that process is there: `kill -0`, which signals nothing.
fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A view's tab of host-b, as `join` leaves one: its pane's command says so, and the window has its host and target.
fn view_tab(d: &Desk, name: &str) -> String {
    let w = d.here.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{window_id}",
        "-n",
        name,
        "exec sleep 1000 # view host-b x",
    ]);
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_target", "host-b/1/2"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out.wait(&SEE, |t| t.contains(name));
    w
}

/// Show side by side in one tab over three chosen tabs: the first in the bar's order (alpha) holds their panes, tiled, each with its id and
/// its process; it keeps its name and group and is shown; the others' windows are gone; a toast says it; the selection ends.
#[test]
fn side_by_side_joins_the_chosen_tabs_into_the_first_and_keeps_their_processes() {
    let Some(d) = tabs("menuside") else {
        return;
    };
    let pane_of = |name: &str| {
        let w = window_named(&d, name);
        d.here
            .ok(&["display-message", "-p", "-t", &w, "#{pane_id} #{pane_pid}"])
    };
    let before: Vec<String> = ["alpha", "bravo", "charlie"].map(pane_of).into();
    let alpha = window_named(&d, "alpha");
    choose(&d, &["alpha", "bravo", "charlie"]);
    right_click(&d, "bravo");
    let seen = opened(&d, "3 tabs");
    assert!(seen.contains("Show side by side in one tab"), "{seen}");
    key(&d, "Show side by side in one tab", "v");
    // the toast first: it stands for a moment only
    d.out
        .wait(&SEE, |t| t.contains("3 tabs side by side in alpha"));
    wait_names(&d, "zulu alpha delta echo foxtrot");
    d.out.wait(&SEE, |t| !t.contains("selected"));
    let panes = d
        .here
        .ok(&["list-panes", "-t", &alpha, "-F", "#{pane_id} #{pane_pid}"]);
    assert_eq!(panes.lines().collect::<Vec<_>>(), before, "{panes}");
    for p in &before {
        let pid = p.split(' ').nth(1).expect("a pid");
        assert!(alive(pid), "{pid} is gone");
    }
    // tiled: two side by side, one under them the whole width (below the bar's lines where they are on top)
    let places = d.here.ok(&[
        "list-panes",
        "-t",
        &alpha,
        "-F",
        "#{pane_left},#{pane_top},#{pane_width} #{window_width}",
    ]);
    let rows: Vec<Vec<usize>> = places
        .lines()
        .map(|l| {
            l.split([',', ' '])
                .map(|n| n.parse().expect("a number"))
                .collect()
        })
        .collect();
    assert!(
        rows.len() == 3
            && rows[0][0] == 0
            && rows[1][0] > 0
            && rows[1][1] == rows[0][1]
            && rows[2][0] == 0
            && rows[2][1] > rows[0][1]
            && rows[2][2] == rows[2][3],
        "{places}"
    );
    assert_eq!(
        d.here
            .ok(&["show-options", "-wqv", "-t", &alpha, "@daneel_group"]),
        "api"
    );
    assert_eq!(d.here.ok(&["display-message", "-p", "#{window_id}"]), alpha);
}

/// Where fewer than two of the chosen are this machine's own (a view's tab), and over five tabs, the item is dim and says why; the verb, given
/// a view all the same (a menu that is old by then), refuses it and changes nothing.
#[test]
fn side_by_side_refuses_a_view_and_more_than_four_tabs() {
    let Some(d) = tabs("menusideno") else {
        return;
    };
    let golf = view_tab(&d, "golf");
    choose(&d, &["echo", "golf"]);
    right_click(&d, "echo");
    let seen = opened(&d, "2 tabs");
    assert!(
        seen.contains("Show side by side in one tab · this machine's tabs only"),
        "{seen}"
    );
    key(&d, "this machine's tabs only", "Escape");
    d.out.wait(&SEE, |t| !t.contains("Show side by side"));
    key(&d, "2 selected · esc", "Escape");
    d.out.wait(&SEE, |t| !t.contains("selected"));

    choose(&d, &["echo", "foxtrot", "alpha", "bravo", "charlie"]);
    right_click(&d, "echo");
    let seen = opened(&d, "5 tabs");
    assert!(
        seen.contains("Show side by side in one tab · 5 tabs, at most 4"),
        "{seen}"
    );
    key(&d, "5 tabs, at most 4", "Escape");
    d.out.wait(&SEE, |t| !t.contains("Show side by side"));

    let session = client_session(&d);
    let echo = window_named(&d, "echo");
    let words = [
        "bar-menu".to_owned(),
        "side".to_owned(),
        format!("{session}:{echo}"),
        format!("{session}:{golf}"),
    ];
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let o = daneel_in(&d, &words)
        .env("DANEEL_CLIENT", client(&d))
        .output()
        .expect("spawn");
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(err.contains("a view is not joined"), "{err}");
    d.out.wait(&SEE, |t| t.contains("a view is not joined"));
    assert_eq!(names(&d), format!("{NAMES} golf"));
    // one window: the act's own refusal, pane_gone
    let one = format!("{session}:{echo}");
    let o = daneel_in(&d, &["--json", "bar-menu", "side", &one])
        .env("DANEEL_CLIENT", client(&d))
        .output()
        .expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "{text}");
    assert!(
        text.contains(r#""code":"pane_gone""#) && text.contains("side by side takes 2 to 4"),
        "{text}"
    );
    assert_eq!(names(&d), format!("{NAMES} golf"));
}

/// `daneel group side NAME` and `--select`: the group's tabs of this machine joined, a view of the group left and said; by its name the
/// current tab stays; more than four panes refused with the count, nothing joined.
#[test]
fn the_door_shows_a_groups_tabs_side_by_side() {
    let Some(d) = tabs("doorside") else {
        return;
    };
    let golf = view_tab(&d, "golf");
    d.here
        .ok(&["set-option", "-w", "-t", &golf, "@daneel_group", "web"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let charlie = window_named(&d, "charlie");
    let current = d.here.ok(&["display-message", "-p", "#{window_id}"]);
    // by a group's name from a client whose selection holds one of its tabs: that selection ends, as the menu's does
    choose(&d, &["charlie"]);
    let client = client(&d);
    let v = door_from(&d, &["group", "side", "web"], Some(&client)).expect("side");
    assert_eq!(
        (
            text_of(&v, "verb"),
            text_of(&v, "group"),
            int_of(&v, "panes")
        ),
        ("side", "web", 2),
        "{v}"
    );
    let into = v.get("into").expect("into");
    assert_eq!(text_of(into, "name"), "charlie", "{v}");
    let left = v
        .get("left")
        .and_then(daneel_json::Value::as_array)
        .expect("left");
    assert!(
        left.len() == 1 && text_of(&left[0], "name") == "golf",
        "{v}"
    );
    wait_names(&d, "zulu alpha bravo charlie echo foxtrot golf");
    let panes = d
        .here
        .ok(&["list-panes", "-t", &charlie, "-F", "#{pane_id}"]);
    assert_eq!(panes.lines().count(), 2, "{panes}");
    assert_eq!(
        d.here.ok(&["display-message", "-p", "#{window_id}"]),
        current
    );
    d.out.wait(&SEE, |t| !t.contains("selected"));

    // over four panes: refused with the count, nothing joined
    let bravo = window_named(&d, "bravo");
    d.here
        .ok(&["split-window", "-d", "-t", &bravo, "exec sleep 999"]);
    d.here
        .ok(&["split-window", "-d", "-t", &bravo, "exec sleep 998"]);
    d.here
        .ok(&["split-window", "-d", "-t", &bravo, "exec sleep 997"]);
    let (exit, code, message) = refused(&d, &["group", "side", "api"]);
    assert_eq!((exit, code.as_str()), (Some(1), "too_large"), "{message}");
    assert!(message.contains("hold 5 panes"), "{message}");
    assert_eq!(names(&d), "zulu alpha bravo charlie echo foxtrot golf");

    // one tab of this machine and a view: fewer than two, refused by the door itself, nothing joined
    d.here
        .ok(&["set-option", "-w", "-t", &golf, "@daneel_group", "solo"]);
    let echo = window_named(&d, "echo");
    d.here
        .ok(&["set-option", "-w", "-t", &echo, "@daneel_group", "solo"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let (exit, code, message) = refused(&d, &["group", "side", "solo"]);
    assert_eq!((exit, code.as_str()), (Some(1), "pane_gone"), "{message}");
    assert!(
        message.contains("that no other session holds, and 1 of these are"),
        "{message}"
    );
    d.here
        .ok(&["set-option", "-wu", "-t", &golf, "@daneel_group"]);
    d.here
        .ok(&["set-option", "-wu", "-t", &echo, "@daneel_group"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);

    // five tabs: the act's own count, ahead of the panes'
    let mut five = Vec::new();
    for n in 1..=5 {
        let w = d.here.ok(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-n",
            &format!("h{n}"),
            "exec sleep 1000",
        ]);
        d.here
            .ok(&["set-option", "-w", "-t", &w, "@daneel_group", "five"]);
        five.push(w);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let (exit, code, message) = refused(&d, &["group", "side", "five"]);
    assert_eq!((exit, code.as_str()), (Some(1), "too_large"), "{message}");
    assert!(
        message.starts_with("5 tabs, and side by side takes at most 4"),
        "{message}"
    );
    for w in &five {
        d.here.ok(&["kill-window", "-t", w]);
    }
    assert_eq!(names(&d), "zulu alpha bravo charlie echo foxtrot golf");

    // a group over two sessions: one session's tabs only
    let there = d.here.ok(&[
        "new-session",
        "-d",
        "-P",
        "-F",
        "#{window_id}",
        "-s",
        "other",
        "exec sleep 1000",
    ]);
    d.here
        .ok(&["set-option", "-w", "-t", &there, "@daneel_group", "split"]);
    d.here
        .ok(&["set-option", "-w", "-t", &echo, "@daneel_group", "split"]);
    let (exit, code, message) = refused(&d, &["group", "side", "split"]);
    assert_eq!((exit, code.as_str()), (Some(1), "pane_gone"), "{message}");
    assert!(message.contains("these are in 2 sessions"), "{message}");
    d.here.ok(&["kill-session", "-t", "other"]);
    d.here
        .ok(&["set-option", "-wu", "-t", &echo, "@daneel_group"]);
    // the bar laid out again, without the groups made for these: a click goes by where the pills stand
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out
        .wait(&SEE, |t| !t.contains("split") && !t.contains("solo"));

    // --select: the client's chosen tabs, shown there, the selection ended
    choose(&d, &["echo", "foxtrot"]);
    let v = door_from(&d, &["group", "side", "--select"], Some(&client)).expect("side");
    assert!(
        v.get("group")
            .is_some_and(|g| *g == daneel_json::Value::Null),
        "{v}"
    );
    assert_eq!(text_of(v.get("into").expect("into"), "name"), "echo", "{v}");
    wait_names(&d, "zulu alpha bravo charlie echo golf");
    d.out.wait(&SEE, |t| !t.contains("selected"));
    assert_eq!(
        d.here.ok(&["display-message", "-p", "#{window_name}"]),
        "echo"
    );
}

/// A tab that another session holds too (linked there) is left out: its window would close in that session as well, and end it where it is
/// its only window. The menu counts it out (2 of 3) and joins the others; the act refuses it when given it anyway; the door leaves it, named.
#[test]
fn side_by_side_leaves_out_a_tab_another_session_holds() {
    let Some(d) = tabs("menusidelink") else {
        return;
    };
    let bravo = window_named(&d, "bravo");
    // bravo is the other session's only window: joined, it would end that session
    d.here.ok(&["new-session", "-d", "-s", "other"]);
    let first = d
        .here
        .ok(&["list-windows", "-t", "other", "-F", "#{window_id}"]);
    d.here.ok(&["link-window", "-s", &bravo, "-t", "other:"]);
    d.here.ok(&["kill-window", "-t", &first]);
    let alpha = window_named(&d, "alpha");
    choose(&d, &["alpha", "bravo", "charlie"]);
    right_click(&d, "alpha");
    let seen = opened(&d, "3 tabs");
    assert!(
        seen.contains("Show side by side in one tab  2 of 3"),
        "{seen}"
    );
    key(&d, "Show side by side in one tab  2 of 3", "v");
    d.out
        .wait(&SEE, |t| t.contains("2 tabs side by side in alpha"));
    wait_names(&d, "zulu alpha bravo delta echo foxtrot");
    let panes = d.here.ok(&["list-panes", "-t", &alpha, "-F", "#{pane_id}"]);
    assert_eq!(panes.lines().count(), 2, "{panes}");
    assert_eq!(
        d.here
            .ok(&["list-windows", "-t", "other", "-F", "#{window_id}"]),
        bravo
    );

    // the act, given it anyway
    let session = client_session(&d);
    let words = [format!("{session}:{alpha}"), format!("{session}:{bravo}")];
    let o = daneel_in(&d, &["bar-menu", "side", &words[0], &words[1]])
        .env("DANEEL_CLIENT", client(&d))
        .output()
        .expect("spawn");
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("bravo is in session other too: it would close there"),
        "{err}"
    );
    assert_eq!(
        d.here
            .ok(&["list-sessions", "-F", "#{session_name}"])
            .lines()
            .filter(|l| *l == "other")
            .count(),
        1
    );

    // the door: api is alpha (2 panes now) and bravo, which it leaves, so fewer than two
    let (exit, code, message) = refused(&d, &["group", "side", "api"]);
    assert_eq!((exit, code.as_str()), (Some(1), "pane_gone"), "{message}");
    assert!(message.contains("and 1 of these are"), "{message}");
    // with delta in api too: alpha and delta joined, bravo left and named
    let delta = window_named(&d, "delta");
    d.here
        .ok(&["set-option", "-w", "-t", &delta, "@daneel_group", "api"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let v = door(&d, &["group", "side", "api"]).expect("side");
    let left = v
        .get("left")
        .and_then(daneel_json::Value::as_array)
        .expect("left");
    assert!(
        left.len() == 1
            && text_of(&left[0], "name") == "bravo"
            && text_of(&left[0], "why") == "in session other too: it would close there",
        "{v}"
    );
    wait_names(&d, "zulu alpha bravo echo foxtrot");
    assert_eq!(
        d.here
            .ok(&["list-windows", "-t", "other", "-F", "#{window_id}"]),
        bravo
    );
}

/// A first tab with a floating pane (the pane menu's Float, `break-pane -W`): the others go after its tiled pane, and the floating one stays
/// floating; tmux's "can't split a floating pane" is never what a person reads.
#[test]
fn side_by_side_begins_after_a_floating_pane() {
    let Some(d) = tabs("menusidefloat") else {
        return;
    };
    let alpha = window_named(&d, "alpha");
    let echo = window_named(&d, "echo");
    d.here
        .ok(&["split-window", "-d", "-t", &alpha, "exec sleep 999"]);
    let split = d.here.ok(&["list-panes", "-t", &alpha, "-F", "#{pane_id}"]);
    let floated = split.lines().last().expect("a pane").to_owned();
    d.here.ok(&["break-pane", "-W", "-d", "-s", &floated]);
    let echo_pane = d
        .here
        .ok(&["display-message", "-p", "-t", &echo, "#{pane_id}"]);
    let session = client_session(&d);
    let words = [format!("{session}:{alpha}"), format!("{session}:{echo}")];
    let o = daneel_in(&d, &["bar-menu", "side", &words[0], &words[1]])
        .env("DANEEL_CLIENT", client(&d))
        .output()
        .expect("spawn");
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    wait_names(&d, "zulu alpha bravo charlie delta foxtrot");
    let panes = d.here.ok(&[
        "list-panes",
        "-t",
        &alpha,
        "-F",
        "#{pane_id} #{pane_floating_flag}",
    ]);
    assert!(
        panes.lines().count() == 3
            && panes.contains(&format!("{echo_pane} 0"))
            && panes.contains(&format!("{floated} 1")),
        "{panes}"
    );
}

/// A tab viewed from another machine: the agent links its window into a view's own session (`_dnl_N`, marked `@dnl_agent`), which is no
/// other session of the person's (as Close… has it). It is offered and joined like any; the view ends with its window, and the toast says
/// so without the session's name.
#[test]
fn side_by_side_joins_a_tab_viewed_from_another_machine() {
    let Some(d) = tabs("menusideview") else {
        return;
    };
    let bravo = window_named(&d, "bravo");
    // as agent/daneel-agent view_on makes it
    d.here.ok(&[
        "new-session",
        "-d",
        "-s",
        "_dnl_7",
        "sleep 1000",
        ";",
        "link-window",
        "-k",
        "-s",
        &bravo,
        "-t",
        "=_dnl_7:^",
        ";",
        "set-option",
        "-t",
        "=_dnl_7:",
        "@dnl_agent",
        "4242",
    ]);
    assert_eq!(
        d.here.ok(&[
            "display-message",
            "-p",
            "-t",
            &bravo,
            "#{window_linked_sessions}"
        ]),
        "2"
    );
    let alpha = window_named(&d, "alpha");
    choose(&d, &["alpha", "bravo"]);
    right_click(&d, "alpha");
    let seen = opened(&d, "2 tabs");
    assert!(
        seen.lines()
            .any(|l| l.contains("Show side by side in one tab")
                && !l.contains("·")
                && !l.contains(" of ")),
        "{seen}"
    );
    key(&d, "Show side by side in one tab", "v");
    d.out.wait(&SEE, |t| {
        t.contains("2 tabs side by side in alpha; the view of bravo from another machine ends")
    });
    wait_names(&d, "zulu alpha charlie delta echo foxtrot");
    let panes = d.here.ok(&["list-panes", "-t", &alpha, "-F", "#{pane_id}"]);
    assert_eq!(panes.lines().count(), 2, "{panes}");
    let sessions = d.here.ok(&["list-sessions", "-F", "#{session_name}"]);
    assert!(!sessions.lines().any(|l| l == "_dnl_7"), "{sessions}");
}
