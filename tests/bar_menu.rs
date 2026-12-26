//! The right-click menus of the bar over a selection, a group and one tab (nix/tmux/bar.nix, `daneel bar-menu`), on the real configuration:
//! the buttons as a terminal sends them, the menu on the screen, and the windows' groups read back.
#![allow(
    clippy::expect_used,
    clippy::panic,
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
    let all = d.here.ok(&["list-windows", "-F", "#{window_name}"]);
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
    let seen = opened(&d, "close 2 tabs?");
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
    assert!(seen.contains("echo, foxtrot"), "{board}");
    let under = seen.lines().nth(y - 1).expect("the pointer's row");
    // the pointer's cell is outside every answer's line of the question
    for line in ["Keep them", "Close 2 tabs"] {
        let Some(at) = under.find(line) else { continue };
        let start = under[..at].chars().count() - 2;
        let end = start
            + under
                .chars()
                .skip(start + 1)
                .position(|c| c == '│')
                .expect("an edge")
            + 1;
        assert!(!(start..=end).contains(&(x - 1)), "{line}:\n{board}");
    }
    d.out
        .press_when("lab:0", "Keep them", &["-l", &button('M')]);
    std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
    d.out.press_when("lab:0", READY, &["-l", &button('m')]);
    std::thread::sleep(Duration::from_millis(1500)); // sleep: whatever it chose has run by now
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
        "⧗ alpha",
        "! bravo",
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
        ),
    ];
    for (n, (room, group)) in both.into_iter().enumerate() {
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
        assert_eq!(
            items,
            [
                "Swap the two",
                "Put in group ▸",
                "Restart…",
                "Close…",
                "End the selection"
            ],
            "{room}"
        );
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
