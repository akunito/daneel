//! The right-click menus of the bar over a selection, a group and one tab (nix/tmux/bar.nix, `daneel bar-menu`), on the real configuration:
//! the buttons as a terminal sends them, the menu on the screen, and the windows' groups read back.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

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
    // no saver: the stub configuration's path (`/bin/daneel-save-probe`) does not exist, tmux shows that failure over the pane in view mode after
    // any action that saves, and view mode takes the next Escape, which these tests send
    d.here.ok(&["set-option", "-g", "@daneel_save", ""]);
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
    // no Put in group ▸ in the tab menu until it opens at the release (the_tab_menu_has_no_put_in_group)
    assert!(!seen.contains("Put in group"), "{seen}");
    key(&d, "Take out of the group", "Escape");
    d.out.wait(&SEE, |t| !t.contains("Open here"));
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
    assert!(seen.contains("▸ api"), "{seen}");
    assert!(seen.contains("▸ web  1 of 2"), "{seen}");
    d.click("▸ web  1 of 2", 2);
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
    // api's swatch names it, web's own is ticked
    let seen = opened(&d, "colour of web");
    assert!(
        seen.contains("■■■■ api") && seen.contains("■■■■ ✓"),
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
    // the name is there to be changed
    d.out
        .press_when("lab:0", "rename the group to › web", &["C-u"]);
    d.out
        .press_when("lab:0", "rename the group to ›", &["-l", "ui side"]);
    d.out.press_when("lab:0", "ui side", &["Enter"]);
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
    d.out.press_when("lab:0", "rename the group to ›", &["C-u"]);
    d.out
        .press_when("lab:0", "rename the group to ›", &["-l", "ui"]);
    d.out.press_when("lab:0", "ui", &["Enter"]);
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

/// The tab menu takes its items on the press (-O), so a submenu of it would open under the button still held and take that click's release
/// as a choice where it lies under the pointer (measured: with 14 groups a held click put the tab in a group nobody picked). It has no Put in
/// group ▸ until it opens at the release.
#[test]
fn the_tab_menu_has_no_put_in_group() {
    let Some(d) = tabs("tabnoput") else {
        return;
    };
    right_click(&d, "echo");
    let seen = d.out.wait(&SEE, |t| t.contains("Open here"));
    assert!(!seen.contains("Put in group"), "{seen}");
}

/// The bar menus take their items on the release, so their Put in group ▸ opens with no button down: with 14 groups its submenu reaches
/// under the pointer, and a held click still chooses nothing in it.
#[test]
fn a_held_click_on_a_bar_menus_put_in_group_chooses_nothing_with_many_groups() {
    let Some(d) = tabs("barputmany") else {
        return;
    };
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
    let before = groups(&d);
    choose(&d, &["echo", "foxtrot"]);
    right_click(&d, "echo");
    opened(&d, "2 tabs");
    held_click(&d, "Put in group ▸", Duration::from_millis(600));
    opened(&d, "put 2 tabs in");
    std::thread::sleep(Duration::from_millis(800)); // sleep: a release that chose something would have done it by now
    opened(&d, "put 2 tabs in");
    assert_eq!(groups(&d), before);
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
