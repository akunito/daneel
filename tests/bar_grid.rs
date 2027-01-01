//! The bar's grid with groups, on the real configuration: what the mouse does to it and what it draws. Keys, mouse and the screen only.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;
#[path = "support/mod.rs"]
#[allow(
    clippy::disallowed_methods,
    reason = "the included lab helpers run programs with .output()"
)]
mod lab;
#[path = "support/png.rs"]
mod png;

use desk::{Desk, READY, SEE, desk};

/// A desk with these tabs after its shell, each `(name, group)`, laid out; `daneel group` reaches its server.
fn grid(name: &str, tabs: &[(&str, &str)]) -> Option<Desk> {
    let d = desk(name)?;
    let dir = d.here.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, d.here.sock());
    std::fs::write(dir.join("config.json"), config).expect("write");
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    // a saver that succeeds: the stub configuration's does not exist, and its failure is said on line 0 for 5 s, over the tabs these tests read
    d.saver();
    d.here.ok(&["rename-window", "-t", ":0", "shell"]);
    for (tab, group) in tabs {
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
    lay_out(&d);
    Some(d)
}

fn lay_out(d: &Desk) {
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
}

fn id(d: &Desk, tab: &str) -> String {
    // a blank between them: a client that has no UTF-8 locale, as in the checks' sandbox, gets a tab printed as _
    let all = d
        .here
        .ok(&["list-windows", "-F", "#{window_name} #{window_id}"]);
    let found = all.lines().find_map(|l| l.strip_prefix(&format!("{tab} ")));
    found.expect("a tab of that name").to_owned()
}

fn current(d: &Desk, tab: &str) {
    d.here
        .wait(&["display-message", "-p", "#{window_name}"], |t| {
            t.trim() == tab
        });
}

const TABS: [(&str, &str); 6] = [
    ("alpha", "api"),
    ("bravo", "api"),
    ("charlie", "web"),
    ("delta", "web"),
    ("echo", ""),
    ("foxtrot", ""),
];

/// The owner's report (31 Dec), his case: tabs of this machine in no group, then view tabs of two other machines in no group. Each machine's
/// view tabs stand in that machine's block, named by it (not one run of pills with nothing between them); this machine's tabs stay in
/// none; no group is made. Where the block's name says the machine whole, its pills have no machine chip. A machine's block is no group: a
/// right click on its name gives what the bar's own menu gives (here, with no service, the same toast as a right click on the bare bar), a
/// drop on it is refused with words and puts nothing in a group, a fold of it does nothing. Negative: before the change no `▾ host-a` was
/// drawn (shown red); with the chip left in, `host-a` was drawn twice.
#[test]
fn view_tabs_in_no_group_stand_in_their_machines_block() {
    let Some(d) = grid("mblocks", &[("one", ""), ("two", ""), ("three", "")]) else {
        return;
    };
    for (tab, host) in [("va1", "host-a"), ("va2", "host-a"), ("vb", "host-b")] {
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
        d.here
            .ok(&["set-option", "-w", "-t", made.trim(), "@daneel_host", host]);
    }
    lay_out(&d);
    let seen = d.out.wait(&SEE, |t| {
        t.contains("▾ host-a") && t.contains("▾ host-b") && t.contains("vb")
    });
    assert_eq!(
        seen.matches("host-a").count(),
        1,
        "the chip goes where the block says it:\n{seen}"
    );
    let keys = d.here.ok(&[
        "list-windows",
        "-F",
        "#{window_name}=#{@daneel_gkey}=#{@daneel_group}",
    ]);
    assert_eq!(
        keys.trim(),
        "shell==\none==\ntwo==\nthree==\nva1=#m:host-a=\nva2=#m:host-a=\nvb=#m:host-b=",
        "no group made"
    );
    // its name's right click: what the bar's own menu gives (`daneel menu bar`: its menu, or with no service the message that says so, which
    // own::tell shows with display-message where no service takes a toast): the lines it changes on the screen, the same
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    // the screen without the clock at the end of its last line: a minute that turns between two captures is no change (seen in 1 of 20 rounds)
    let clockless = |t: &str| -> String {
        t.lines()
            .map(|l| {
                let l = l.trim_end();
                let b = l.as_bytes();
                let clock = b.len() >= 5
                    && b[b.len() - 3] == b':'
                    && [1, 2, 4, 5]
                        .iter()
                        .all(|&k| b[b.len() - k].is_ascii_digit());
                if clock { &l[..l.len() - 5] } else { l }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let before = clockless(&d.out.ok(&SEE));
    let given = || {
        daneel_lab::until(
            "the bar's menu or its message",
            std::time::Duration::from_secs(20),
            std::time::Duration::from_millis(20),
            || {
                let now = clockless(&d.out.ok(&SEE));
                let new: Vec<&str> = now
                    .lines()
                    .filter(|l| !before.lines().any(|b| b == *l))
                    .collect();
                if new.is_empty() {
                    Err(now.clone())
                } else {
                    Ok(new.join("\n"))
                }
            },
        )
    };
    // with no service it is a message (display-message, tmux's display-time): it ends by itself, and the screen is as before
    let away = || {
        d.out.wait(&SEE, |t| clockless(t) == before);
    };
    d.here.ok(&[
        "run-shell",
        &format!(
            "DANEEL_CLIENT='{}' #{{@daneel_menu_cmd}} bar 3 >/dev/null 2>&1 || :",
            client.trim()
        ),
    ]);
    let bar = given();
    away();
    let (x, y) = d.at("▾ host-a");
    d.right_click_tab(x + 2, y, "");
    let again = given();
    assert_eq!(again, bar, "{}", d.out.ok(&SEE));
    assert!(!d.out.ok(&SEE).contains("Rename…"));
    away();
    // a drop of a tab of here on it: refused with words, nothing in a group
    let session = d.here.ok(&["display-message", "-p", "#{session_id}"]);
    let (one, va1) = (id(&d, "one"), id(&d, "va1"));
    d.here.ok(&[
        "run-shell",
        &format!(
            "DANEEL_CLIENT='{}' #{{@daneel_group_cmd}} drop {one} '{}' {va1}",
            client.trim(),
            session.trim()
        ),
    ]);
    let told = d.out.wait(&SEE, |t| t.contains("is no group"));
    assert!(told.contains("host-a's block"), "{told}");
    let groups = d.here.ok(&["list-windows", "-F", "#{@daneel_group}"]);
    assert!(groups.lines().all(str::is_empty), "{groups}");
    // a tab of here dragged over its name: the hint says it is no group, the release is refused with words, nothing joins it
    let (fx, fy) = d.at("1 one");
    let (tx, ty) = d.at("▾ host-a");
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
    d.out
        .press_when("lab:0", READY, &["-l", &format!("\x1b[<0;{fx};{fy}M")]);
    d.out.press_when(
        "lab:0",
        READY,
        &["-l", &format!("\x1b[<32;{};{fy}M", fx + 3)],
    );
    d.out.press_when(
        "lab:0",
        "cancels",
        &["-l", &format!("\x1b[<32;{};{ty}M", tx + 2)],
    );
    let hint = d.out.wait(&SEE, |t| t.contains("is no group"));
    assert!(hint.contains("release: host-a is no group"), "{hint}");
    d.out.press_when(
        "lab:0",
        "is no group",
        &["-l", &format!("\x1b[<0;{};{ty}m", tx + 2)],
    );
    d.out.wait(&SEE, |t| t.contains("host-a's block holds"));
    let groups = d.here.ok(&["list-windows", "-F", "#{@daneel_group}"]);
    assert!(groups.lines().all(str::is_empty), "{groups}");
    // a fold of it does nothing
    let gi = d
        .here
        .ok(&["display-message", "-p", "-t", &va1, "#{@daneel_gi}"]);
    d.here.ok(&[
        "run-shell",
        &format!(
            "#{{@daneel_group_cmd}} fold-at {} '{}'",
            gi.trim(),
            session.trim()
        ),
    ]);
    lay_out(&d);
    let seen = d.out.ok(&SEE);
    assert!(seen.contains("va1") && seen.contains("▾ host-a"), "{seen}");
    // a configuration that does not draw machine blocks (one loaded before them, under a newer binary): none is made, no blank name
    d.here.ok(&["set-option", "-gu", "@daneel_mblocks"]);
    lay_out(&d);
    d.out
        .wait(&SEE, |t| !t.contains("▾ host-a") && t.contains("va1"));
    let keys = d.here.ok(&["list-windows", "-F", "#{@daneel_gkey}"]);
    assert!(keys.lines().all(str::is_empty), "{keys}");
}

/// A desk with a tab of here and, of host-a, three view tabs in no group (its machine's block) and one in a person's group "web".
fn machine_block_desk(name: &str) -> Option<Desk> {
    let d = grid(name, &[("one", "")])?;
    for (tab, group) in [("va1", ""), ("va2", ""), ("va3", ""), ("vg", "web")] {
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
        let made = made.trim();
        d.here
            .ok(&["set-option", "-w", "-t", made, "@daneel_host", "host-a"]);
        if !group.is_empty() {
            d.here
                .ok(&["set-option", "-w", "-t", made, "@daneel_group", group]);
        }
    }
    lay_out(&d);
    d.out.wait(&SEE, |t| {
        t.contains("▾ host-a") && t.contains("▾ web") && t.contains("va3")
    });
    Some(d)
}

fn index_of(d: &Desk, tab: &str) -> String {
    let i = d.here.ok(&[
        "display-message",
        "-p",
        "-t",
        &id(d, tab),
        "#{window_index}",
    ]);
    i.trim().to_owned()
}

/// What a release where the pointer is would do, once the drag has aimed at `place` (DND_GN): its target and its hint's verb, `GT|GW`.
fn aim(d: &Desk, place: &str) -> String {
    let got = d.here.wait(
        &["display-message", "-p", "#{DND_GN}|#{DND_GT}|#{DND_GW}"],
        |t| t.split('|').next() == Some(place),
    );
    got.trim().split_once('|').map_or("", |x| x.1).to_owned()
}

/// A pill in a machine's block is a pill of no group: a view tab dragged inside its block moves and is told nothing; on the block's name,
/// as a tab of it, it stays without words. Negative: with a pill there taken as the block's group
/// (`@N`), the drag said "host-a is no group" inside the block and the drop was refused (shown red).
#[test]
fn a_tab_moves_inside_its_machines_block_without_words() {
    let Some(d) = machine_block_desk("mbmove") else {
        return;
    };
    lift(&d, "va3");
    let at = d.at("va1");
    over(&d, at, "va1");
    assert_eq!(aim(&d, &index_of(&d, "va1")), "|", "{}", d.out.ok(&SEE));
    release(&d, at, "va1");
    // a drop on a pill's name goes after it
    order(&d, "shell one va1 va3 va2 vg");
    // lifted and over the block's name: it stays (over its own pill the drag aims at nothing before the release, which then takes the
    // pill as above: no group, no words)
    lift(&d, "va1");
    let (nx, ny) = d.at("▾ host-a");
    over(&d, (nx + 2, ny), "host-a");
    let gi = option(&d, "va1", "@daneel_gi");
    assert_eq!(aim(&d, gi.trim()), "|", "{}", d.out.ok(&SEE));
    release(&d, (nx + 2, ny), "host-a");
    lay_out(&d);
    order(&d, "shell one va1 va3 va2 vg");
    let groups = d.here.ok(&["list-windows", "-F", "#{@daneel_group}"]);
    assert_eq!(groups.trim_end(), "\n\n\n\n\nweb", "no group made");
}

/// Chosen view tabs dropped on a pill of their own machine's block are reordered there. Negative: with the pill taken as the block's group,
/// the drop of the chosen tabs was refused before any move, and the reorder lost (shown red).
#[test]
fn chosen_tabs_are_reordered_inside_their_machines_block() {
    let Some(d) = machine_block_desk("mbchosen") else {
        return;
    };
    choose(&d, &["va1", "va2"]);
    lift(&d, "va2");
    let at = d.at("va3");
    over(&d, at, "va3");
    release(&d, at, "va3");
    order(&d, "shell one va3 va1 va2 vg");
    let groups = d.here.ok(&["list-windows", "-F", "#{@daneel_group}"]);
    assert_eq!(groups.trim_end(), "\n\n\n\n\nweb", "no group made");
}

/// Chosen view tabs dropped on their own machine's block's name stay, without words: no "is no group" in the drag's hint, and the drop
/// (run as the release runs it) says nothing. Negative: before, both said "host-a is no group" (shown red).
#[test]
fn chosen_tabs_dropped_on_their_machines_name_stay_without_words() {
    let Some(d) = machine_block_desk("mbname") else {
        return;
    };
    // a message stays on the screen while the test reads it
    d.here.ok(&["set-option", "-g", "display-time", "5000"]);
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    let client = client.trim();
    choose(&d, &["va1", "va2"]);
    lift(&d, "va2");
    let (nx, ny) = d.at("▾ host-a");
    over(&d, (nx + 2, ny), "host-a");
    let gi = option(&d, "va1", "@daneel_gi");
    aim(&d, gi.trim());
    let says = d.here.ok(&[
        "display-message",
        "-p",
        "-c",
        client,
        "#{E:@daneel_drag_says}",
    ]);
    assert!(!says.contains("is no group"), "{says}");
    release(&d, (nx + 2, ny), "host-a");
    order(&d, "shell one va1 va2 va3 vg");
    // the release's program, run to its end here: it tells nothing
    let session = d.here.ok(&["display-message", "-p", "#{session_id}"]);
    d.here.ok(&[
        "run-shell",
        &format!(
            "#{{@daneel_group_cmd}} drop-chosen '{client}' '{}' {} {} ={} >/dev/null 2>&1 || :",
            session.trim(),
            id(&d, "va2"),
            index_of(&d, "va2"),
            id(&d, "va1")
        ),
    ]);
    lay_out(&d);
    let seen = d.out.wait(&SEE, |t| t.contains("va3"));
    assert!(!seen.contains("is no group"), "{seen}");
    order(&d, "shell one va1 va2 va3 vg");
}

/// A view tab in a person's group dropped on a pill of its machine's block leaves its group, as on any pill of no group. Negative: with the
/// pill taken as the block's group, the drag said "host-a is no group" and the tab stayed in its group (shown red).
#[test]
fn a_grouped_view_tab_dropped_in_its_machines_block_leaves_its_group() {
    let Some(d) = machine_block_desk("mbleave") else {
        return;
    };
    lift(&d, "vg");
    let at = d.at("va3");
    over(&d, at, "va3");
    assert_eq!(
        aim(&d, &index_of(&d, "va3")),
        "none|leaves",
        "{}",
        d.out.ok(&SEE)
    );
    release(&d, at, "release leaves web");
    grouped(&d, "vg", "", "");
    let groups = d.here.ok(&["list-windows", "-F", "#{@daneel_group}"]);
    assert!(groups.lines().all(str::is_empty), "{groups}");
}

/// What a release where the pointer is would do (DND_GT|DND_GW), once it is `want`.
fn aimed(d: &Desk, want: &str) -> String {
    let got = d
        .here
        .wait(&["display-message", "-p", "#{DND_GT}|#{DND_GW}"], |t| {
            t.trim() == want
        });
    got.trim().to_owned()
}

/// A pill of a machine's block is a place of no group only for a view tab of that machine: a tab of here and a view tab of another
/// machine, dropped on one, are told that the block is no group, and the drop says so and puts them in no group, with ui.motion full too
/// (the default: the drop's last settle frame runs from a timer, which has no client of its own). A blank of the block's pills' line (the
/// layout's `m@`) is the same. Negative: before, the pill and the blank aimed at `none` and nothing was said (shown red; the blank against
/// the drop zones of before too). The timer's client (FC) is not shown red here: with the one client of this desk a timer's #{client_name}
/// is that client (measured on 3.8a).
#[test]
fn a_tab_dropped_on_another_machines_block_is_told_it_is_no_group() {
    let Some(d) = machine_block_desk("mbother") else {
        return;
    };
    let vb = d.here.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{window_id}",
        "-n",
        "vb",
        "exec sleep 1000",
    ]);
    d.here.ok(&[
        "set-option",
        "-w",
        "-t",
        vb.trim(),
        "@daneel_host",
        "host-b",
    ]);
    lay_out(&d);
    d.out
        .wait(&SEE, |t| t.contains("▾ host-b") && t.contains("vb"));
    d.here.ok(&["set-option", "-g", "display-time", "3000"]);
    // the settle frames: the drop runs from their timer
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_MOTION", "full"]);
    let (va1, va2) = (id(&d, "va1"), id(&d, "va2"));
    // a tab by its name as drawn now: a drop moves it
    let drawn = |d: &Desk, tab: &str| format!("{} {tab}", index_of(d, tab));
    let told = |d: &Desk| {
        d.out.wait(&SEE, |t| t.contains("host-a's block holds"));
        lay_out(d);
        // the toast ends by itself: the next hint is not read from it
        d.out.wait(&SEE, |t| !t.contains("block holds"));
    };
    for tab in ["one", "vb"] {
        lift(&d, &drawn(&d, tab));
        let at = d.at("va2");
        over(&d, at, "va2");
        assert_eq!(
            aimed(&d, &format!("{va2}|no")),
            format!("{va2}|no"),
            "{}",
            d.out.ok(&SEE)
        );
        let hint = d.out.wait(&SEE, |t| t.contains("is no group"));
        assert!(hint.contains("release: host-a is no group"), "{hint}");
        release(&d, at, "is no group");
        told(&d);
    }
    // the blank right of the block's last pill, on its line
    lift(&d, &drawn(&d, "one"));
    let (x, y) = d.at("va3");
    let seen = d.out.ok(&SEE);
    let line: Vec<char> = seen
        .lines()
        .nth(y - 1)
        .expect("va3's line")
        .chars()
        .collect();
    // two cells past the pill's right end (a pill is about 24 cells)
    let end = (x..line.len())
        .find(|&i| line[i] == '\u{e0b4}')
        .expect("va3's pill's end");
    let blank = (end + 3, y);
    over(&d, blank, "is no group");
    aimed(&d, &format!("={va1}|no"));
    release(&d, blank, "is no group");
    told(&d);
    let groups = d
        .here
        .ok(&["list-windows", "-F", "#{window_name}=#{@daneel_group}"]);
    assert!(
        groups.lines().all(|l| l == "vg=web" || l.ends_with('=')),
        "{groups}"
    );
}

/// A right click on a machine's block's name while the whole block is part of a larger selection gives the selection's menu, as a group's
/// name does. Negative: before, it gave the bar's own menu (shown red).
#[test]
fn a_machines_name_in_a_larger_selection_gives_the_selections_menu() {
    let Some(d) = machine_block_desk("mbselect") else {
        return;
    };
    choose(&d, &["va1", "va2", "va3", "1 one"]);
    let (x, y) = d.at("▾ host-a");
    d.right_click_tab(x + 2, y, "End the selection");
    let seen = d.out.ok(&SEE);
    assert!(seen.contains("4 tabs"), "{seen}");
}

/// A machine whose shown name is "0" (its alias) draws its block's name: the name is taken where it is not empty, and "0" is false to a
/// format's condition. Negative: before, the block's name was blank (shown red).
#[test]
fn a_machine_shown_as_0_draws_its_blocks_name() {
    let Some(d) = grid("mzero", &[("one", "")]) else {
        return;
    };
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_UNTIL", "9999999999"]);
    d.here.ok(&[
        "set-environment",
        "-gh",
        "DANEEL_ALIASES",
        "\u{241e}host-a\u{241f}0",
    ]);
    let made = d.here.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{window_id}",
        "-n",
        "va",
        "exec sleep 1000",
    ]);
    d.here.ok(&[
        "set-option",
        "-w",
        "-t",
        made.trim(),
        "@daneel_host",
        "host-a",
    ]);
    lay_out(&d);
    let key = option(&d, "va", "@daneel_gkey");
    assert_eq!(key.trim(), "#m:host-a");
    d.out.wait(&SEE, |t| t.contains("▾ 0"));
}

/// Every pill's left end is where the layout says its cell begins.
#[test]
fn pills_stand_in_columns_and_a_click_selects() {
    let Some(d) = grid("gridclick", &TABS) else {
        return;
    };
    let seen = d
        .out
        .wait(&SEE, |t| t.contains("foxtrot") && t.contains("▾ web"));
    let geometry = d.here.ok(&["show-options", "-v", "@daneel_ggeom"]);
    let mut pills = 0;
    for pill in geometry.split(' ').skip(1) {
        let f: Vec<&str> = pill.split(':').collect();
        let (line, col): (usize, usize) =
            (f[1].parse().expect("line"), f[2].parse().expect("column"));
        let first = seen
            .lines()
            // not the pane's: the sandbox's shell says "built-in shell"
            .position(|l| l.contains("0 shell"))
            .expect("the first line");
        let drawn = seen.lines().nth(first + line).expect("a line");
        assert_eq!(
            drawn.chars().nth(col),
            Some('\u{e0b6}'),
            "{pill} of {geometry}\n{seen}"
        );
        pills += 1;
    }
    assert_eq!(pills, 7, "{geometry}");
    // nothing is hidden: a notch on a blank does nothing, as stock tmux, and on a tab it takes the next one
    let (x, y) = d.at("0 shell");
    d.wheel(1, y, false);
    d.wheel(x, y, false);
    current(&d, "alpha");
    for tab in ["charlie", "foxtrot", "alpha"] {
        // a press within 300 ms of the last is tmux's second click, whatever tab it is on, and with no third one in time it opens the rename popup over that tab, which takes the next click (seen: "last: foxtrot")
        std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: longer than tmux's double-click time, which has no option
        d.click(tab, 1);
        current(&d, tab);
    }
}

/// Names longer than a cell, wide ones and one with `#`: cut inside their cells, so that every pill begins and ends in its column.
#[test]
fn long_wide_and_hash_names_stay_in_their_cells() {
    let tabs = [
        ("a-name-that-is-far-longer-than-any-cell-of-this-bar", "api"),
        ("日本語のとても長いタブの名前です日本語の名前", "api"),
        ("hash#and##a-long-tail-of-a-name-that-is-cut", ""),
        ("last", ""),
    ];
    let Some(d) = grid("gridnames", &tabs) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("last"));
    let geometry = d.here.ok(&["show-options", "-v", "@daneel_ggeom"]);
    let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
    let rows = daneel_lab::parse_capture(&seen, 120, 40);
    // a wide character takes two cells of the capture, the second empty
    let rows: Vec<Vec<char>> = rows
        .iter()
        .map(|row| row.iter().map(|c| c.ch).collect())
        .collect();
    let first = rows
        .iter()
        .position(|r| r.iter().collect::<String>().contains("0 shell"))
        .expect("the first line");
    let mut pills = 0;
    for pill in geometry.split(' ').skip(1) {
        let f: Vec<usize> = pill
            .split(':')
            .skip(1)
            .map(|v| v.parse().expect("a number"))
            .collect();
        let drawn = &rows[first + f[0]];
        assert_eq!(
            (drawn.get(f[1]), drawn.get(f[1] + f[2] - 1)),
            (Some(&'\u{e0b6}'), Some(&'\u{e0b4}')),
            "{pill} of {geometry}\n{seen}"
        );
        pills += 1;
    }
    assert_eq!(pills, 5, "{geometry}");
}

/// The wheel moves the lines with no program, and the mark says at once what is on the lines that it hid.
#[test]
fn a_mark_shows_a_hidden_state_without_a_layout() {
    let Some(d) = grid("gridmark", &TABS) else {
        return;
    };
    d.size(50, 30);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", "off"]);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "40"]);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "2"]);
    d.here
        .ok(&["set-option", "-p", "-t", &id(&d, "alpha"), "@claude", "ask"]);
    lay_out(&d);
    d.out
        .wait(&SEE, |t| t.contains("alpha") && t.contains("▼5"));
    // no layout from here on: what the wheel draws is all there is
    d.here.ok(&["set-option", "-g", "@daneel_rows", "true"]);
    let (x, y) = d.at("alpha");
    d.wheel(x, y, false);
    d.wheel(x, y, false);
    // the asks colour on the mark itself
    d.out
        .wait(&["capture-pane", "-p", "-e", "-t", "lab:0"], |t| {
            t.contains("255;158;100m▲2")
        });
}

/// The wheel says which shown line has a head: a header it brings in is drawn with no layout.
#[test]
fn a_header_the_wheel_brings_in_is_drawn_without_a_layout() {
    let Some(d) = grid("gridhead", &TABS) else {
        return;
    };
    d.size(50, 30);
    for (name, value) in [("GROUPS", "header"), ("CELL_MIN", "40"), ("ROWS_MAX", "2")] {
        let name = if name == "GROUPS" {
            "DANEEL_BAR_GROUPS".to_owned()
        } else {
            format!("DANEEL_{name}")
        };
        d.here.ok(&["set-environment", "-gh", &name, value]);
    }
    lay_out(&d);
    d.out.wait(&SEE, |t| {
        t.contains("echo") && t.contains("▼") && !t.contains("▾ api")
    });
    d.here.ok(&["set-option", "-g", "@daneel_rows", "true"]);
    let (x, y) = d.at("echo");
    d.wheel(x, y, false);
    d.wheel(x, y, false);
    d.out.wait(&SEE, |t| t.contains("▾ api 2"));
}

/// Twelve lines of tabs on our tmux (thirteen status lines): the wheel moves them all, and the header that a notch brings into the twelfth is
/// drawn with no layout.
#[test]
fn the_wheel_moves_twelve_lines() {
    let names: Vec<String> = (1..=15).map(|n| format!("t{n:02}")).collect();
    let tabs: Vec<(&str, &str)> = names
        .iter()
        .enumerate()
        .map(|(n, name)| (name.as_str(), if n < 11 { "" } else { "api" }))
        .collect();
    let Some(d) = grid("gridtall", &tabs) else {
        return;
    };
    d.size(50, 30);
    for (name, value) in [
        ("DANEEL_BAR_GROUPS", "header"),
        ("DANEEL_CELL_MIN", "40"),
        ("DANEEL_ROWS_MAX", "12"),
    ] {
        d.here.ok(&["set-environment", "-gh", name, value]);
    }
    lay_out(&d);
    // one column: shell and eleven tabs on twelve lines, the group's header and its four below
    d.out.wait(&SEE, |t| {
        t.contains("0 shell") && t.contains("t11") && t.contains("▼5") && !t.contains("▾ api")
    });
    let status = d
        .here
        .ok(&["display-message", "-p", "#{status} #{@daneel_status_room}"]);
    assert_eq!(status.trim(), "13 13");
    d.here.ok(&["set-option", "-g", "@daneel_rows", "true"]);
    let (x, y) = d.at("t05");
    d.wheel(x, y, false);
    d.out.wait(&SEE, |t| {
        !t.contains("0 shell") && t.contains("▾ api 4") && t.contains("▲1") && t.contains("▼4")
    });
    d.wheel(x, y, false);
    d.out.wait(&SEE, |t| {
        !t.contains("t01") && t.contains("t12") && t.contains("▲2") && t.contains("▼3")
    });
}

/// The ground of a captured cell that has `colour` under it.
fn ground_of(colour: u32) -> u32 {
    let (r, g, b) = (colour >> 16, (colour >> 8) & 0xff, colour & 0xff);
    daneel_lab::parse_capture(&format!("\x1b[48;2;{r};{g};{b}mx"), 1, 1)[0][0]
        .style
        .bg
}

/// A tab filled with its group's colour shows the pulse's tint too, and no other tab loses its fill to it.
#[test]
fn a_filled_tab_shows_its_pulse() {
    let Some(d) = grid("gridpulse", &TABS) else {
        return;
    };
    let bravo = id(&d, "bravo");
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_PILL_STYLE", "fill"]);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_UNTIL", "9999999999"]);
    d.here.ok(&[
        "set-environment",
        "-gh",
        "DANEEL_PULSE",
        &format!(" {bravo}:d "),
    ]);
    // a variable alone redraws nothing
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    d.here.ok(&["refresh-client", "-S", "-t", &client]);
    let paper = |seen: &str, name: &str| {
        let rows = daneel_lab::parse_capture(seen, 120, 40);
        rows.iter().rev().find_map(|row| {
            let text: String = row.iter().map(|c| c.ch).collect();
            let at = text.find(name)?;
            Some(row[text[..at].chars().count()].style.bg)
        })
    };
    let mut seen = String::new();
    daneel_lab::until(
        "the pulse's tint under bravo, the group's colour under alpha",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
            let (bravo, alpha) = (paper(&seen, "bravo"), paper(&seen, "alpha"));
            let tint = ground_of(daneel_core::theme::TINT_DONE);
            let fill = ground_of(daneel_core::theme::GROUP_1);
            if bravo == Some(tint) && alpha == Some(fill) {
                Ok(())
            } else {
                Err(format!("bravo {bravo:?}, alpha {alpha:?}"))
            }
        },
    );
}

/// The ink of a captured cell drawn in `colour`.
fn ink_of(colour: u32) -> u32 {
    let (r, g, b) = (colour >> 16, (colour >> 8) & 0xff, colour & 0xff);
    daneel_lab::parse_capture(&format!("\x1b[38;2;{r};{g};{b}mx"), 1, 1)[0][0]
        .style
        .fg
}

/// A pane in doubt (DANEEL_DOUBT names it, as the service does an ended agent's) has its tab's mark in the dim ink. The
/// negatives: the same tab before it is named and after the list is empty again, and a tab in the same state that the list does not name,
/// keep the state's colour.
#[test]
fn a_pane_in_doubt_has_its_mark_dim() {
    let Some(d) = grid("griddoubt", &TABS) else {
        return;
    };
    let (echo, foxtrot) = (id(&d, "echo"), id(&d, "foxtrot"));
    for w in [&echo, &foxtrot] {
        d.here
            .ok(&["set-option", "-p", "-t", w, "@claude", "error"]);
    }
    let pane = d
        .here
        .ok(&["display-message", "-p", "-t", &echo, "#{pane_id}"]);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_UNTIL", "9999999999"]);
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    // the ink of the first ✗ after a tab's name
    let mark = |seen: &str, name: &str| {
        let rows = daneel_lab::parse_capture(seen, 120, 40);
        rows.iter().rev().find_map(|row| {
            let text: Vec<char> = row.iter().map(|c| c.ch).collect();
            let at = text
                .windows(name.len())
                .position(|w| w.iter().copied().eq(name.chars()))?;
            let x = (at..text.len()).find(|&i| text[i] == '✗')?;
            Some(row[x].style.fg)
        })
    };
    let (error, dim) = (
        ink_of(daneel_core::theme::ERROR),
        ink_of(daneel_core::theme::DIM),
    );
    let shows = |what: &str, want: (u32, u32)| {
        // a variable alone redraws nothing
        d.here.ok(&["refresh-client", "-S", "-t", &client]);
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(100),
            || {
                let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
                let got = (mark(&seen, "echo"), mark(&seen, "foxtrot"));
                if got == (Some(want.0), Some(want.1)) {
                    Ok(())
                } else {
                    Err(format!("echo, foxtrot {got:?}, want {want:?}"))
                }
            },
        );
    };
    shows("both marks in the error colour", (error, error));
    d.here.ok(&[
        "set-environment",
        "-gh",
        "DANEEL_DOUBT",
        &format!(" {pane} "),
    ]);
    shows("echo's mark dim, foxtrot's not", (dim, error));
    d.here.ok(&["set-environment", "-gh", "DANEEL_DOUBT", ""]);
    shows("echo's back", (error, error));
}

/// The state mark drawn after a tab's name on the bar (the last line that has the name), or ' ' for none.
fn mark_of(seen: &str, name: &str) -> char {
    let line = seen.lines().rev().find(|l| l.contains(name));
    let rest = line.and_then(|l| l.split_once(name)).map_or("", |(_, r)| r);
    rest.chars()
        .take_while(|c| !c.is_ascii_alphabetic() && !matches!(c, '\u{e0b6}' | '│'))
        .find(|c| matches!(c, '!' | '✗' | '✓' | '⧗' | '▸' | '◐'))
        .unwrap_or(' ')
}

/// A tab of several panes says the state that needs the person most (ask > error > done > busy), not only its active pane's: side by side,
/// an ask in a pane that is not the active one is seen on the bar. The window's word is written by tmux hooks before the command that set
/// the pane's state returns, so the frame that set-option asks for already has it, as a tab of one pane does. A tab of one pane never has the
/// word and draws as before.
#[test]
fn a_tab_of_several_panes_says_its_most_urgent_state() {
    let Some(d) = grid("gridurgent", &TABS) else {
        return;
    };
    let (alpha, bravo) = (id(&d, "alpha"), id(&d, "bravo"));
    let active = d
        .here
        .ok(&["display-message", "-p", "-t", &alpha, "#{pane_id}"]);
    let active = active.trim().to_owned();
    let other = d.here.ok(&[
        "split-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        &alpha,
        "exec sleep 1000",
    ]);
    let other = other.trim().to_owned();
    let set = |pane: &str, state: &str| {
        if state.is_empty() {
            d.here.ok(&["set-option", "-pu", "-t", pane, "@claude"]);
        } else {
            d.here
                .ok(&["set-option", "-p", "-t", pane, "@claude", state]);
        }
    };
    // what the tab says at once, with no wait: the word is there before the frame the set asked for
    let now = |tab: &str| {
        d.here
            .ok(&["display-message", "-p", "-t", tab, "#{E:@daneel_tab_state}"])
            .trim()
            .to_owned()
    };
    let drawn = |what: &str, tab: &str, want: char| {
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(5),
            || {
                let seen = d.out.ok(&SEE);
                let got = mark_of(&seen, tab);
                if got == want {
                    Ok(())
                } else {
                    Err(format!("{tab}'s mark {got:?}, want {want:?}\n{seen}"))
                }
            },
        );
    };
    d.out
        .wait(&SEE, |t| t.contains("alpha") && t.contains("bravo"));
    // the usual time: an ask on a tab of one pane, from the set to the mark drawn
    let start = std::time::Instant::now();
    set(&bravo, "blocked:permission");
    assert_eq!(now(&bravo), "ask");
    drawn("bravo's ask", "bravo", '!');
    let single = start.elapsed();
    set(&bravo, "");
    // its program, sleep, runs
    drawn("bravo without a state", "bravo", '▸');
    // the inactive pane asks: the tab says ask in the same command, and draws it
    let start = std::time::Instant::now();
    set(&other, "blocked:question");
    assert_eq!(now(&alpha), "ask", "an ask in the inactive pane");
    drawn("alpha's ask from its inactive pane", "alpha", '!');
    let several = start.elapsed();
    eprintln!("ask drawn: one pane {single:?}, the inactive one of two {several:?}");
    // ask > error > done > busy, whichever pane says which
    set(&active, "done");
    assert_eq!(now(&alpha), "ask", "ask over done");
    set(&other, "working");
    assert_eq!(now(&alpha), "done", "the ask ended: done over busy");
    drawn("alpha done", "alpha", '✓');
    set(&other, "error");
    assert_eq!(now(&alpha), "error", "error over done");
    drawn("alpha in error", "alpha", '✗');
    set(&active, "ask");
    assert_eq!(now(&alpha), "ask", "the active pane's ask over error");
    set(&active, "busy");
    assert_eq!(now(&alpha), "error", "error over busy");
    set(&other, "idle");
    assert_eq!(now(&alpha), "busy", "busy alone");
    drawn("alpha busy", "alpha", '⧗');
    set(&other, "ask");
    assert_eq!(now(&alpha), "ask", "ask over busy");
    set(&other, "idle");
    assert_eq!(now(&alpha), "busy");
    // no word of the four: the active pane's, as before (idle draws nothing)
    set(&active, "idle");
    set(&other, "wait");
    assert_eq!(now(&alpha), "idle");
    let word = |tab: &str| {
        d.here
            .ok(&["show-options", "-wqv", "-t", tab, "@daneel_wclaude"])
            .trim()
            .to_owned()
    };
    assert_eq!(word(&alpha), "");
    // no word is the option unset, never empty
    let unset = |tab: &str| {
        !d.here
            .ok(&["show-options", "-w", "-t", tab])
            .contains("@daneel_wclaude")
    };
    assert!(unset(&alpha), "no word: the option is unset");
    // shown is seen: the seen hook's own set fires no hook, so it writes the word itself
    set(&active, "done");
    set(&other, "working");
    assert_eq!(now(&alpha), "done");
    d.here.ok(&["select-window", "-t", &alpha]);
    d.here
        .wait(&["show-options", "-pqv", "-t", &active, "@claude"], |t| {
            t.trim() == "idle"
        });
    assert_eq!(now(&alpha), "busy", "seen: the active pane's done is idle");
    d.here.ok(&["select-window", "-t", ":0"]);
    // every pane on screen is seen: the inactive pane's done too, tiled beside the active one
    set(&other, "done");
    set(&active, "idle");
    assert_eq!(now(&alpha), "done");
    d.here.ok(&["select-window", "-t", &alpha]);
    d.here
        .wait(&["show-options", "-pqv", "-t", &other, "@claude"], |t| {
            t.trim() == "idle"
        });
    assert_eq!(
        now(&alpha),
        "idle",
        "seen: the inactive pane's done is idle"
    );
    assert!(unset(&alpha));
    d.here.ok(&["select-window", "-t", ":0"]);
    // zoomed, only the active pane is on screen: its done is seen, the other's stays (each the other's negative)
    d.here.ok(&["resize-pane", "-Z", "-t", &active]);
    set(&other, "done");
    set(&active, "done");
    d.here.ok(&["select-window", "-t", &alpha]);
    d.here
        .wait(&["show-options", "-pqv", "-t", &active, "@claude"], |t| {
            t.trim() == "idle"
        });
    let still = d
        .here
        .ok(&["show-options", "-pqv", "-t", &other, "@claude"]);
    assert_eq!(
        still.trim(),
        "done",
        "zoomed: the pane not on screen keeps its done"
    );
    assert_eq!(now(&alpha), "done");
    d.here.ok(&["select-window", "-t", ":0"]);
    d.here.ok(&["resize-pane", "-Z", "-t", &active]);
    // negative: without the seen hooks nothing is seen, so the steps above see them (a hook runs before the command that fired it returns)
    let seen_hooks = [
        "session-window-changed[13]",
        "client-session-changed[13]",
        "client-focus-in[13]",
    ];
    let kept: Vec<String> = seen_hooks
        .iter()
        .map(|h| d.here.ok(&["show-hooks", "-g", h]))
        .collect();
    for h in seen_hooks {
        d.here.ok(&["set-hook", "-gu", h]);
    }
    d.here.ok(&["select-window", "-t", &alpha]);
    d.here.ok(&["select-window", "-t", ":0"]);
    let still = d
        .here
        .ok(&["show-options", "-pqv", "-t", &other, "@claude"]);
    assert_eq!(
        still.trim(),
        "done",
        "without the seen hooks: the check above sees nothing"
    );
    for line in &kept {
        let (name, command) = line.trim().split_once(' ').expect("a hook and its command");
        d.here.ok(&["set-hook", "-g", name, command]);
    }
    set(&other, "idle");
    set(&active, "idle");
    // the asking pane's program ends while nobody looks at its tab: one pane is left, which says its own state
    set(&other, "blocked");
    set(&active, "done");
    assert_eq!(now(&alpha), "ask");
    let pid = d
        .here
        .ok(&["display-message", "-p", "-t", &other, "#{pane_pid}"]);
    #[allow(
        clippy::disallowed_methods,
        reason = "kill returns at once: the signal is sent, nothing waited for"
    )]
    let killed = std::process::Command::new("kill")
        .arg(pid.trim())
        .status()
        .expect("kill");
    assert!(killed.success());
    d.here.wait(
        &["display-message", "-p", "-t", &alpha, "#{window_panes}"],
        |t| t.trim() == "1",
    );
    d.here.wait(
        &["show-options", "-wqv", "-t", &alpha, "@daneel_wclaude"],
        |t| t.trim().is_empty(),
    );
    assert_eq!(now(&alpha), "done", "one pane again: its own state");
    drawn("alpha done, alone", "alpha", '✓');
    // a pane joined from another tab brings its ask with it
    let joined = d
        .here
        .ok(&["display-message", "-p", "-t", &bravo, "#{pane_id}"]);
    set(joined.trim(), "ask");
    d.here
        .ok(&["join-pane", "-d", "-s", joined.trim(), "-t", &alpha]);
    d.here.wait(
        &["show-options", "-wqv", "-t", &alpha, "@daneel_wclaude"],
        |t| t.trim() == "ask",
    );
    drawn("alpha with bravo's ask joined", "alpha", '!');
    // a tab of one pane never gets the word: charlie asks as before
    let charlie = id(&d, "charlie");
    set(&charlie, "error");
    assert_eq!(word(&charlie), "");
    drawn("charlie in error", "charlie", '✗');
    // a stale word on a tab of one pane (respawn-window -k fires no hook) gives way to the pane's own state
    d.here
        .ok(&["set-option", "-w", "-t", &charlie, "@daneel_wclaude", "ask"]);
    assert_eq!(
        now(&charlie),
        "error",
        "one pane: its own state over a stale word"
    );
    // negative: without the guard the stale word would show, so the check above sees the guard
    let other_text = d.here.ok(&["show-options", "-gv", "@daneel_tab_other"]);
    d.here.ok(&[
        "set-option",
        "-g",
        "@daneel_tab_other",
        "#{@daneel_wclaude}",
    ]);
    assert_eq!(
        now(&charlie),
        "ask",
        "without the guard: the check above sees nothing"
    );
    d.here.ok(&[
        "set-option",
        "-g",
        "@daneel_tab_other",
        other_text.trim_end_matches('\n'),
    ]);
    d.here
        .ok(&["set-option", "-wu", "-t", &charlie, "@daneel_wclaude"]);
    // negative: without the hook the inactive pane's change is not seen, so this test sees the writer
    d.here.ok(&["set-hook", "-gu", "after-set-option[18]"]);
    set(joined.trim(), "idle");
    assert_eq!(
        now(&alpha),
        "ask",
        "without the hook the word stays as it was: the check above sees nothing"
    );
}

/// A message of tmux's clears its whole line: the pills of that line did not go on beside it.
#[test]
fn a_message_covers_its_whole_line() {
    let Some(d) = grid("gridmsg", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    d.here
        .ok(&["display-message", "-d", "60000", "-c", &client, "a message"]);
    let seen = d.out.wait(&SEE, |t| t.contains("a message"));
    let line = seen
        .lines()
        .find(|l| l.contains("a message"))
        .expect("its line");
    assert_eq!(line.trim_end(), "a message", "{seen}");
}

#[test]
fn a_click_on_a_groups_name_folds_it_and_again_unfolds() {
    for form in ["side", "header"] {
        let Some(d) = grid(&format!("gridfold{form}"), &TABS) else {
            return;
        };
        d.here
            .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", form]);
        d.here
            .ok(&["set-option", "-p", "-t", &id(&d, "alpha"), "@claude", "ask"]);
        lay_out(&d);
        d.out
            .wait(&SEE, |t| t.contains("▾ api") && t.contains("bravo"));
        d.click("▾ api", 2);
        // folded: its name, how many tabs it has and the one that asks
        d.out.wait(&SEE, |t| {
            t.contains("▸ api 2 !1") && !t.contains("alpha") && !t.contains("bravo")
        });
        d.click("▸ api", 2);
        d.out
            .wait(&SEE, |t| t.contains("▾ api") && t.contains("bravo"));
    }
}

#[test]
fn the_wheel_scrolls_by_a_line_and_the_marks_show() {
    let Some(d) = grid("gridwheel", &TABS) else {
        return;
    };
    d.size(50, 30);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", "off"]);
    // one column, at a width where the hosts line still reads whole with its marks
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "40"]);
    d.here.ok(&[
        "set-option",
        "-p",
        "-t",
        &id(&d, "foxtrot"),
        "@claude",
        "ask",
    ]);
    lay_out(&d);
    // one column: seven lines, four shown, the current tab's first; the asking tab below shows on the mark
    d.out.wait(&SEE, |t| {
        t.contains("0 shell") && t.contains("charlie") && !t.contains("delta") && t.contains("▼3")
    });
    let asks = d.out.ok(&["capture-pane", "-p", "-e", "-t", "lab:0"]);
    assert!(
        asks.contains("255;158;100"),
        "the mark is not the asks colour: {asks:?}"
    );
    let (x, y) = d.at("alpha");
    d.wheel(x, y, false);
    d.out.wait(&SEE, |t| {
        !t.contains("0 shell") && t.contains("delta") && t.contains("▲1") && t.contains("▼2")
    });
    d.wheel(x, y, true);
    d.out
        .wait(&SEE, |t| t.contains("0 shell") && !t.contains("▲"));
    // the blank before a pill has no range: the wheel scrolls there too while lines are hidden
    d.wheel(1, y, false);
    d.out
        .wait(&SEE, |t| !t.contains("0 shell") && t.contains("▲1"));
    d.wheel(1, y, true);
    d.out
        .wait(&SEE, |t| t.contains("0 shell") && !t.contains("▲"));
    // a tab switch brings its line into view
    d.here.ok(&["select-window", "-t", &id(&d, "foxtrot")]);
    d.out
        .wait(&SEE, |t| t.contains("foxtrot") && t.contains("▲3"));
}

#[test]
fn a_resize_lays_out_again_both_ways() {
    let Some(d) = grid("gridsize", &TABS) else {
        return;
    };
    let wide = d.out.wait(&SEE, |t| t.contains("delta"));
    let lines = |d: &Desk| d.here.ok(&["show-options", "-v", "@daneel_glines"]);
    let before = lines(&d);
    d.size(50, 30);
    d.out
        .wait(&SEE, |t| !t.contains("delta") && t.contains("▼"));
    d.size(120, 40);
    d.out
        .wait(&SEE, |t| t.contains("delta") && !t.contains("▼"));
    assert_eq!(lines(&d), before, "{wide}");
}

#[test]
fn a_new_tab_of_a_group_lands_at_its_end() {
    let Some(d) = grid("gridnew", &TABS) else {
        return;
    };
    let made = d.here.ok(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{window_id}",
        "-n",
        "golf",
        "exec sleep 1000",
    ]);
    d.here.ok(&[
        "run-shell",
        &format!("#{{@daneel_group_cmd}} set api {made}"),
    ]);
    let seen = d.out.wait(&SEE, |t| {
        t.lines().any(|l| l.contains("bravo") && l.contains("golf"))
    });
    let line = seen.lines().find(|l| l.contains("golf")).expect("golf");
    assert!(line.find("bravo") < line.find("golf"), "{seen}");
}

#[test]
fn a_hostile_group_name_is_drawn_as_text_and_runs_nothing() {
    // what a shell would run leaves a file in the server's HOME; 24 characters, the most a name may have
    let name = "';kill-server;$(>~/p)},{";
    let Some(d) = grid("gridhostile", &[("alpha", name)]) else {
        return;
    };
    for form in ["header", "side"] {
        d.here
            .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", form]);
        lay_out(&d);
        let shown = if form == "header" { name } else { "';kill-…" };
        d.out.wait(&SEE, |t| t.contains(&format!("▾ {shown}")));
        d.click(&format!("▾ {shown}"), 2);
        d.out.wait(&SEE, |t| t.contains("▸ ") && t.contains(READY));
        d.click("▸ ", 2);
        d.out.wait(&SEE, |t| t.contains(&format!("▾ {shown}")));
    }
    assert_eq!(d.here.ok(&["list-sessions", "-F", "x"]), "x");
    assert!(!d.here.root().join("home/p").exists(), "the name ran");
}

/// The status lines cell by cell, in the three forms: cells, side column, headers, marks, colours.
#[test]
fn the_bar_is_its_golden_frame_in_every_form() {
    let Some(d) = grid("gridgold", &TABS) else {
        return;
    };
    // the clock is the one thing that would differ from run to run
    d.here.ok(&["set-environment", "-gh", "DANEEL_CLOCK", "0"]);
    for (tab, state) in [("bravo", "ask"), ("echo", "done")] {
        d.here
            .ok(&["set-option", "-p", "-t", &id(&d, tab), "@claude", state]);
    }
    for form in ["side", "header", "off"] {
        d.here
            .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", form]);
        lay_out(&d);
        d.out.wait(&SEE, |t| {
            !t.contains("00:") && {
                let line = |a: &str, b: &str| t.lines().any(|l| l.contains(a) && l.contains(b));
                match form {
                    "side" => line("▾ api", "alpha"),
                    "header" => line("▾ api 2", "") && !line("▾ api", "alpha"),
                    _ => !t.contains('▾') && line("alpha", "bravo"),
                }
            }
        });
        let status = d.here.ok(&["display-message", "-p", "#{status}"]);
        let status: usize = status.trim().parse().expect("lines");
        let mut last = String::new();
        daneel_lab::until(
            "a screen that stays",
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(150),
            || {
                let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
                if seen == last {
                    return Ok(());
                }
                last = seen;
                Err("still changing".to_owned())
            },
        );
        let rows = daneel_lab::parse_capture(&last, 120, 40);
        let got = daneel_lab::frame_text(rows[40 - status..].iter().map(Vec::as_slice));
        daneel_lab::check_golden(&format!("grid-{form}-120"), &got);
    }
    // 45 columns, the side form: cells at least bar.cell_min (24) wide, so one a line, each group's name in its side column; room for all
    // seven lines
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", "side"]);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "8"]);
    d.size(45, 40);
    lay_out(&d);
    let mut last = String::new();
    daneel_lab::until(
        "a screen of 45 columns that stays",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(150),
        || {
            let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
            let text = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            // laid out for 45 columns: the hosts line has no room for the keys' hints that 120 does (a layout of 120 drawn into the narrow
            // client keeps them)
            let narrow =
                !text.contains("prefix g") && text.contains("▾ api") && text.contains("▾ web");
            if seen == last && narrow && !text.contains("00:") {
                return Ok(());
            }
            last = seen;
            Err("still changing".to_owned())
        },
    );
    let status: usize = d
        .here
        .ok(&["display-message", "-p", "#{status}"])
        .trim()
        .parse()
        .expect("lines");
    let rows = daneel_lab::parse_capture(&last, 45, 40);
    let got = daneel_lab::frame_text(rows[40 - status..].iter().map(Vec::as_slice));
    daneel_lab::check_golden("grid-side-45", &got);
}

/// The terminal's answer to tmux's kitty graphics query typed in (the feature), and laid out until the client has the bar's picture.
fn picture(d: &Desk) -> String {
    let ok: Vec<String> = "\x1b_Gi=1140850687;OK\x1b\\"
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect();
    let keys: Vec<&str> = std::iter::once("-H")
        .chain(ok.iter().map(String::as_str))
        .collect();
    d.out.press_when("lab:0", READY, &keys);
    let client = d
        .here
        .ok(&["list-clients", "-F", "#{client_name}"])
        .trim()
        .to_owned();
    daneel_lab::until(
        "the client has a picture",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            lay_out(d);
            let has = d
                .here
                .ok(&["display-message", "-p", "-c", &client, "#{client_picture}"]);
            if has.trim() == "1" {
                Ok(())
            } else {
                Err(format!("client_picture {has}"))
            }
        },
    );
    client
}

/// Whether this tmux draws the bar's picture (our patches 0004 and 0005).
fn draws_pictures() -> bool {
    let patched = std::env::var("DANEEL_TMUX_PATCHES").unwrap_or_default();
    for p in ["0004-client-picture-format", "0005-popup-picture"] {
        if !patched.split(' ').any(|x| x == p) {
            eprintln!("skipped: this tmux has no {p}");
            return false;
        }
    }
    true
}

/// A desk whose client has the bar's picture (our patches 0004 and 0005): 30 tabs in groups of three on one column, the terminal's answer to
/// tmux's kitty graphics query typed in (the feature), laid out until client_picture is 1. `None`: this tmux has not both patches.
fn pictured(name: &str) -> Option<(Desk, String)> {
    if !draws_pictures() {
        return None;
    }
    // groups of three: each position of the lines is another picture (one column of plain pills draws the same at every position)
    let many: Vec<(String, String)> = (1..=30)
        .map(|i| (format!("t{i:02}"), format!("g{}", i / 3)))
        .collect();
    let tabs: Vec<(&str, &str)> = many.iter().map(|(t, g)| (t.as_str(), g.as_str())).collect();
    let d = grid(name, &tabs)?;
    d.size(50, 30);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "40"]);
    let client = picture(&d);
    Some((d, client))
}

/// A burst of the wheel where there is a picture (our patches 0004 and 0005): 20 notches at once lay out once or twice, not 20 times, and the picture
/// last sent is of the last position. Counted by tmux itself: each layout reads with one list-clients, and each picture it sends is a
/// refresh-client (after-* hooks fire for a command list's commands and run-shell's alike, measured on 3.8a).
#[test]
fn a_burst_of_the_wheel_lays_out_once_or_twice_and_draws_the_last_position() {
    let Some((d, _client)) = pictured("gridburst") else {
        return;
    };
    // only the wheel's runs lay out from here: no #() on line 0 (the service's frames leave it out the same way), which reruns the layout on a
    // redraw and could draw the last position for a wheel that lost it
    d.here.ok(&["set-environment", "-g", "DANEEL_FRAME", "1"]);
    let (x, y) = d.at("t01");
    for (hook, option) in [("list-clients", "@reads"), ("refresh-client", "@sent")] {
        d.here.ok(&[
            "set-hook",
            "-g",
            &format!("after-{hook}"),
            &format!("set -gF {option} \"#{{e|+:#{{?{option},#{{{option}}},0}},1}}\""),
        ]);
        d.here.ok(&["set-option", "-g", option, "0"]);
    }
    let held = || d.here.ok(&["show-options", "-gqv", "@daneel_pics"]);
    let before = held();
    let notch = format!("\x1b[<65;{x};{y}M");
    d.out.press_when("lab:0", READY, &["-l", &notch.repeat(20)]);
    let count = |option: &str| {
        d.here
            .ok(&["show-options", "-gv", option])
            .trim()
            .parse::<u32>()
            .unwrap_or(0)
    };
    // settled: the lines at their 20th, and no read for half a second
    let mut last = (u32::MAX, std::time::Instant::now());
    daneel_lab::until(
        "the burst laid out and done",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(50),
        || {
            let reads = count("@reads");
            if reads != last.0 {
                last = (reads, std::time::Instant::now());
            }
            let top = d
                .here
                .ok(&["show-options", "-v", "-t", "lab", "@daneel_bar_top"]);
            if top.trim() == "20"
                && reads > 0
                && last.1.elapsed() > std::time::Duration::from_millis(500)
            {
                Ok(())
            } else {
                Err(format!("top {top}, {reads} reads"))
            }
        },
    );
    let (reads, sent) = (count("@reads"), count("@sent"));
    assert!(
        // with each notch's own run: 20; coalesced: 2 (measured)
        (1..=8).contains(&reads),
        "20 notches laid out {reads} times ({sent} pictures sent)"
    );
    // the lines' last position is another picture than their first (so the check below can fail)
    let after = held();
    assert!(
        !before.trim().is_empty() && before != after,
        "the same picture: {before:?}, {after:?}"
    );
    // the last picture sent is of the last position: a layout of the same state sends none
    d.here.ok(&["set-option", "-g", "@sent", "0"]);
    lay_out(&d);
    assert_eq!(count("@sent"), 0, "a layout after the burst sent a picture");
    eprintln!("20 notches: {reads} layouts, {sent} pictures");
}

/// A popup over the bar (our patch 0005): the panel paints its cells, so the picture stays under it; a popup that does not hides it, and then
/// every status cell still seen has a background of its own (before 0005 the picture was taken off and client_picture stayed 1: the cells left
/// plain for it had none). Measured with the real panel binding and a popup in popup-style default.
#[test]
fn a_popup_over_the_bar_keeps_the_picture_or_the_cells_have_their_backgrounds() {
    let Some((d, client)) = pictured("gridpopup") else {
        return;
    };
    let fmt = |f: &str| {
        d.here
            .ok(&["display-message", "-p", "-c", &client, f])
            .trim()
            .to_owned()
    };
    let lines: usize = fmt("#{status}").parse().expect("status lines");
    // the panel's popup as its binding opens it (prefix g: -b, -S and -s as the bar's configuration has them), over the whole bar, around a
    // program that stays: the panel's own needs a service, and with none it ends and its -E -E popup closes (12 of 20 slow rounds)
    let binding = d.here.ok(&["list-keys", "-T", "prefix", "g"]);
    let flag = |f: &str| {
        let at = binding
            .find(&format!(" {f} "))
            .unwrap_or_else(|| panic!("no {f} in the panel's binding: {binding}"));
        binding[at + f.len() + 2..]
            .split(' ')
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    let (border, lines_, style) = (flag("-S"), flag("-b"), flag("-s"));
    d.here.ok(&[
        "run-shell",
        "-b",
        &format!(
            "tmux -S '{}' display-popup -c '{client}' -b {lines_} -S '{border}' -s '{style}' -x 0 -y 30 -w 50 -h 6 -E 'sleep 30'",
            d.here.sock()
        ),
    ]);
    daneel_lab::until(
        "the panel's popup is over the bar and the picture stays",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            // the popup's top left corner on the screen (tmux has no format for an open popup)
            let (open, pic, cov) = (
                if d.out.ok(&SEE).lines().any(|l| l.starts_with('╭')) {
                    "1".to_owned()
                } else {
                    String::new()
                },
                fmt("#{client_picture}"),
                fmt("#{client_picture_covered}"),
            );
            if (open.as_str(), pic.as_str(), cov.as_str()) == ("1", "1", "0") {
                Ok(())
            } else {
                Err(format!("popup {open}, picture {pic}, covered {cov}"))
            }
        },
    );
    d.here.ok(&["display-popup", "-C", "-c", &client]);
    // a popup that does not paint its cells (popup-style default, no border), over the first status line's left half
    d.here.ok(&["set-option", "-g", "popup-style", "default"]);
    let top = 30 - lines;
    d.here.ok(&[
        "run-shell",
        "-b",
        &format!(
            "tmux -S '{}' display-popup -c '{client}' -B -x 0 -y {} -w 20 -h 3 -E 'sleep 30'",
            d.here.sock(),
            top + 1
        ),
    ]);
    daneel_lab::until(
        "the picture is hidden and client_picture says so",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            let (pic, cov) = (fmt("#{client_picture}"), fmt("#{client_picture_covered}"));
            if (pic.as_str(), cov.as_str()) == ("0", "1") {
                Ok(())
            } else {
                Err(format!("picture {pic}, covered {cov}"))
            }
        },
    );
    // a cell that nothing styled: what "no background" reads as
    let plain = daneel_lab::parse_capture("x", 1, 1)[0][0].style.bg;
    daneel_lab::until(
        "every status cell still seen has a background of its own",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            let seen = d.out.ok(&["capture-pane", "-p", "-e", "-N", "-t", "lab:0"]);
            let rows = daneel_lab::parse_capture(&seen, 50, 30);
            let bare: Vec<String> = rows
                .iter()
                .enumerate()
                .skip(30 - lines)
                .flat_map(|(y, cells)| {
                    cells
                        .iter()
                        .enumerate()
                        .filter(move |(x, c)| !(y < top + 3 && *x < 20) && c.style.bg == plain)
                        .map(move |(x, _)| format!("{x},{y}"))
                })
                .collect();
            if bare.is_empty() {
                Ok(())
            } else {
                Err(format!("cells with no background: {bare:?}"))
            }
        },
    );
    d.here.ok(&["display-popup", "-C", "-c", &client]);
    d.here.ok(&["set-option", "-gu", "popup-style"]);
    daneel_lab::until(
        "closed: the picture is back",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            let pic = fmt("#{client_picture}");
            if pic == "1" {
                Ok(())
            } else {
                Err(format!("picture {pic}"))
            }
        },
    );
}

/// The undo racing a layout (audit of the picture: a layout that read before the undo sent -P after it, 9 of 40 forced): a tab switch, whose
/// hook lays out, 0 to 60 ms before the undo's picture lines (bar.nix undrag: @daneel_rows and @daneel_pics go, every client with a picture
/// is given none). Each round ends with no picture.
#[test]
fn a_layout_that_read_before_the_undo_sends_no_picture_after_it() {
    let Some((d, client)) = pictured("gridundo") else {
        return;
    };
    // the frames on disk: deleted at each round, so that the layout draws (tens of ms) between its read and its -P, the window of the race
    // (with a frame on disk it only sends it, in a millisecond or two, and 40 rounds without the guard passed)
    let frames = d.here.root().join("run/daneel/pictures");
    let forget = || {
        for dir in std::fs::read_dir(&frames).into_iter().flatten().flatten() {
            for f in std::fs::read_dir(dir.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                if f.path().extension().is_some_and(|e| e == "png") {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
    };
    let rows = d
        .here
        .ok(&["show-options", "-gv", "@daneel_rows"])
        .trim()
        .to_owned();
    let mut late = Vec::new();
    for round in 0..40u64 {
        d.here.ok(&["set-option", "-g", "@daneel_rows", &rows]);
        lay_out(&d);
        forget();
        d.here.ok(&[
            "select-window",
            "-t",
            if round % 2 == 0 { ":t02" } else { ":t01" },
        ]);
        std::thread::sleep(std::time::Duration::from_micros(round * 1500)); // sleep: the race itself, 0 to 60 ms after the switch's hook
        d.here.ok(&["set-option", "-gu", "@daneel_rows"]);
        d.here.ok(&["set-option", "-gu", "@daneel_pics"]);
        d.here.ok(&[
            "run-shell",
            "-C",
            "#{L:#{?#{!=:#{client_picture},},refresh-client -t '#{client_name}' -P '' ; ,}}",
        ]);
        std::thread::sleep(std::time::Duration::from_millis(300)); // sleep: a layout that read before the undo has done what it does by then
        let pic = d
            .here
            .ok(&["display-message", "-p", "-c", &client, "#{client_picture}"]);
        if pic.trim() != "0" {
            late.push(round);
        }
    }
    assert!(
        late.is_empty(),
        "a picture after the undo in rounds {late:?}"
    );
}

// ---- joining and leaving a group by a drop (nix/tmux/drag.nix, `daneel group drop`) ----

/// The pointer to that cell with the left button down, and the drag's hint awaited: what a release there does. A held tab's ghost may cover
/// what the hosts line says, so the motion waits for a pill.
fn over(d: &Desk, (x, y): (usize, usize), says: &str) {
    d.out
        .press_when("lab:0", "0 shell", &["-l", &format!("\x1b[<32;{x};{y}M")]);
    d.out.wait(&SEE, |t| t.contains(says));
}

/// The button down on `tab` and moved two cells along its line: held.
fn lift(d: &Desk, tab: &str) {
    let (x, y) = d.at(tab);
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
    d.out
        .press_when("lab:0", READY, &["-l", &format!("\x1b[<0;{x};{y}M")]);
    d.out
        .press_when("lab:0", READY, &["-l", &format!("\x1b[<32;{};{y}M", x + 2)]);
    d.here
        .wait(&["display-message", "-p", "#{DND_L}"], |t| t.trim() == "1");
}

fn release(d: &Desk, (x, y): (usize, usize), says: &str) {
    d.out
        .press_when("lab:0", says, &["-l", &format!("\x1b[<0;{x};{y}m")]);
}

fn option(d: &Desk, tab: &str, name: &str) -> String {
    d.here
        .ok(&["show-options", "-wqv", "-t", &id(d, tab), name])
}

/// The tabs' names in index order once they are `want`.
fn order(d: &Desk, want: &str) {
    d.here.wait(&["list-windows", "-F", "#{window_name}"], |t| {
        t.split_whitespace().collect::<Vec<_>>().join(" ") == want
    });
}

/// `tab` is in `group` (empty: none) and drawn in the colour of `like`, a tab that is in it.
fn grouped(d: &Desk, tab: &str, group: &str, like: &str) {
    let t = id(d, tab);
    d.here
        .wait(&["show-options", "-wqv", "-t", &t, "@daneel_group"], |v| {
            v.trim() == group
        });
    let slot = if like.is_empty() {
        String::new()
    } else {
        option(d, like, "@daneel_gslot")
    };
    d.here
        .wait(&["show-options", "-wqv", "-t", &t, "@daneel_gslot"], |v| {
            v.trim() == slot.trim()
        });
}

#[test]
fn a_drop_on_a_groups_name_joins_it_at_its_end() {
    for (form, name) in [("side", "▾ web"), ("header", "▾ web 2")] {
        let Some(d) = grid(&format!("dropname{form}"), &TABS) else {
            return;
        };
        d.here
            .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", form]);
        lay_out(&d);
        d.out.wait(&SEE, |t| t.contains(name));
        lift(&d, "echo");
        let at = d.at(name);
        over(&d, at, "release joins web");
        release(&d, at, "release joins web");
        grouped(&d, "echo", "web", "charlie");
        order(&d, "shell alpha bravo charlie delta echo foxtrot");
        current(&d, "echo");
    }
}

#[test]
fn a_drop_between_two_pills_of_a_group_joins_it_there() {
    let Some(d) = grid("droppills", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    // on the first half of the second tab of api
    lift(&d, "echo");
    let at = d.at("bravo");
    over(&d, at, "release joins api");
    release(&d, at, "release joins api");
    grouped(&d, "echo", "api", "alpha");
    order(&d, "shell alpha echo bravo charlie delta foxtrot");
    // and on the blank between two of web's, which has no range of its own: the line says whose it is
    d.out.wait(&SEE, |t| t.contains("delta"));
    lift(&d, "foxtrot");
    let delta = d.at("delta");
    let column: usize = option(&d, "delta", "@daneel_gcol")
        .trim()
        .parse()
        .expect("a column");
    over(&d, (column, delta.1), "release joins web");
    release(&d, (column, delta.1), "release joins web");
    grouped(&d, "foxtrot", "web", "charlie");
    // the place too: before the tab to the right of the gap, not at the group's end
    order(&d, "shell alpha echo bravo charlie foxtrot delta");
}

/// A fold does not wait for the disk (1 Jan, measured on a builder: the looks file's fsync held the fold click for 3 to more than 5 s before
/// its layout, and the folded-drop tests were red at their wait): with every sync of that file taking 10 s (the lab's slow disk,
/// DANEEL_LAB_SYNC_MS), the fold is drawn within the wait of 5 s, from the file (one truth), and unfolded again the same way. Red on the save
/// of before, which synced before the rename.
#[test]
fn a_fold_is_drawn_before_its_file_is_on_the_disk() {
    let Some(d) = grid("foldsync", &TABS) else {
        return;
    };
    d.here
        .ok(&["set-environment", "-g", "DANEEL_LAB_SYNC_MS", "10000"]);
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    d.click("▾ web", 2);
    d.out.wait(&SEE, |t| t.contains("▸ web 2"));
    d.click("▸ web", 2);
    d.out
        .wait(&SEE, |t| t.contains("▾ web") && t.contains("charlie"));
}

#[test]
fn a_drop_on_a_folded_entry_joins_it() {
    let Some(d) = grid("dropfolded", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    d.click("▾ web", 2);
    d.out.wait(&SEE, |t| t.contains("▸ web 2"));
    lift(&d, "echo");
    let at = d.at("▸ web");
    over(&d, at, "release joins web");
    release(&d, at, "release joins web");
    d.here.wait(
        &[
            "show-options",
            "-wqv",
            "-t",
            &id(&d, "echo"),
            "@daneel_group",
        ],
        |v| v.trim() == "web",
    );
    order(&d, "shell alpha bravo charlie delta echo foxtrot");
    d.out.wait(&SEE, |t| t.contains("▸ web 3"));
}

#[test]
fn a_drop_on_an_ungrouped_place_leaves_the_group() {
    let Some(d) = grid("dropleave", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    // on a tab of no group
    lift(&d, "bravo");
    let at = d.at("foxtrot");
    over(&d, at, "release leaves api");
    release(&d, at, "release leaves api");
    grouped(&d, "bravo", "", "");
    // on the blank at the end of the line of the tabs in no group; without the motion, so that the other way of the drop runs
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_MOTION", "off"]);
    d.out.wait(&SEE, |t| t.contains("delta"));
    lift(&d, "delta");
    let at = (118, d.at("foxtrot").1);
    over(&d, at, "release leaves web");
    release(&d, at, "release leaves web");
    grouped(&d, "delta", "", "");
}

// ---- a drop of a chosen tab (select.nix, `daneel group drop-chosen`) ----

/// Chooses those tabs by Ctrl+clicks and waits for the bar to say how many.
fn choose(d: &Desk, names: &[&str]) {
    for (n, name) in names.iter().enumerate() {
        let (x, y) = d.at(name);
        let keys = format!("\x1b[<16;{x};{y}M\x1b[<16;{x};{y}m");
        d.out.press_when("lab:0", READY, &["-l", &keys]);
        d.out
            .wait(&SEE, |t| t.contains(&format!("{} selected", n + 1)));
    }
}

/// What the client has chosen, by the format the menus read it by, in the tabs' order.
fn chosen(d: &Desk) -> String {
    let c = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    let format = "#{W:#{?#{E:@daneel_chosen},#{window_name} ,}}";
    let got = d.here.ok(&["display-message", "-p", "-c", &c, format]);
    got.trim().to_owned()
}

#[test]
fn a_drop_of_a_chosen_tab_moves_every_chosen_tab_in_the_bars_order() {
    let Some(d) = grid("dropchosen", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    // a tab of each group, chosen against the bar's order (shell echo foxtrot | alpha bravo | charlie delta): on a place of no group both
    // leave theirs and stand there in the bar's order, the dragged one current
    choose(&d, &["charlie", "alpha"]);
    lift(&d, "charlie");
    let at = d.at("foxtrot");
    over(&d, at, "release: 2 tabs leave their groups");
    release(&d, at, "release: 2 tabs leave their groups");
    order(&d, "shell bravo delta echo alpha charlie foxtrot");
    grouped(&d, "alpha", "", "");
    grouped(&d, "charlie", "", "");
    current(&d, "charlie");
    assert_eq!(chosen(&d), "alpha charlie", "the selection stays");
    // a plain click on a chosen tab still ends the selection and goes there
    let (x, y) = d.at_settled("alpha");
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
    d.out.press_when(
        "lab:0",
        "2 selected",
        &["-l", &format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m")],
    );
    current(&d, "alpha");
    d.out.wait(&SEE, |t| !t.contains("selected"));
    assert_eq!(chosen(&d), "");
}

/// Dropped between two tabs of a group, the chosen tabs join it there, in their order: each is placed with the others already in it.
#[test]
fn a_drop_of_chosen_tabs_into_a_group_joins_it_where_they_were_dropped() {
    let Some(d) = grid("dropjoin", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    choose(&d, &["foxtrot", "echo"]);
    lift(&d, "echo");
    let at = d.at("bravo");
    over(&d, at, "release: 2 tabs join api");
    release(&d, at, "release: 2 tabs join api");
    order(&d, "shell alpha echo foxtrot bravo charlie delta");
    grouped(&d, "echo", "api", "alpha");
    grouped(&d, "foxtrot", "api", "alpha");
    current(&d, "echo");
    assert_eq!(chosen(&d), "echo foxtrot");
}

/// Dropped on another chosen tab: they gather before the next tab that is not chosen, and take the group of where they were dropped.
#[test]
fn a_drop_inside_the_selection_gathers_it_there() {
    let Some(d) = grid("dropinside", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    choose(&d, &["bravo", "delta"]);
    lift(&d, "delta");
    let at = d.at("bravo");
    over(&d, at, "release: 2 tabs join api");
    release(&d, at, "release: 2 tabs join api");
    order(&d, "shell alpha bravo delta charlie echo foxtrot");
    grouped(&d, "delta", "api", "alpha");
    grouped(&d, "charlie", "web", "charlie");
    current(&d, "delta");
    assert_eq!(chosen(&d), "bravo delta");
}

/// Released on the near half of the tab after it (the drag draws no caret there: its own place), a chosen tab does what it alone would do, and
/// no other chosen tab moves.
#[test]
fn a_release_beside_the_dragged_chosen_tab_moves_nothing() {
    let Some(d) = grid("dropbeside", &TABS) else {
        return;
    };
    // the dwell out of the way: a slow round must not arm bravo before the release
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_DRAG_DWELL", "600000"]);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    choose(&d, &["alpha", "delta"]);
    lift(&d, "alpha");
    let at = d.at("bravo");
    over(&d, at, "release outside the bar cancels");
    release(&d, at, "release outside the bar cancels");
    current(&d, "alpha");
    order(&d, "shell alpha bravo charlie delta echo foxtrot");
    grouped(&d, "delta", "web", "charlie");
    assert_eq!(chosen(&d), "alpha delta");
}

/// On a group's name the chosen tabs join it at its end, in the bar's order; when they are all in it already, nothing moves.
#[test]
fn a_drop_of_chosen_tabs_on_a_groups_name_joins_it_at_its_end() {
    let Some(d) = grid("dropchosenname", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    choose(&d, &["alpha", "echo"]);
    lift(&d, "echo");
    let at = d.at("▾ web");
    over(&d, at, "release: 2 tabs join web");
    release(&d, at, "release: 2 tabs join web");
    order(&d, "shell bravo charlie delta echo alpha foxtrot");
    grouped(&d, "echo", "web", "charlie");
    grouped(&d, "alpha", "web", "charlie");
    current(&d, "echo");
    assert_eq!(chosen(&d), "echo alpha");
}

/// On their own group's name, chosen tabs that are all in it already stay where they are.
#[test]
fn a_drop_of_chosen_tabs_on_their_own_groups_name_moves_nothing() {
    let Some(d) = grid("dropchosenown", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    choose(&d, &["charlie", "delta"]);
    lift(&d, "charlie");
    // elsewhere first, so that what the name says is seen to come
    let away = right_half(&d, "foxtrot");
    over(&d, away, "release: 2 tabs leave their groups");
    let at = d.at("▾ web");
    over(&d, at, "release outside the bar cancels");
    d.out.wait(&SEE, |t| !t.contains("2 tabs"));
    release(&d, at, "release outside the bar cancels");
    current(&d, "charlie");
    order(&d, "shell alpha bravo charlie delta echo foxtrot");
    grouped(&d, "charlie", "web", "delta");
    assert_eq!(chosen(&d), "charlie delta");
}

/// A double click on a chosen tab renames that tab: its first release ends the selection, as a plain click does.
#[test]
fn a_double_click_on_a_chosen_tab_ends_the_selection_and_renames_it() {
    let Some(d) = grid("dropdouble", &TABS) else {
        return;
    };
    let log = d.here.root().join("stub.log");
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    choose(&d, &["echo", "foxtrot"]);
    let (x, y) = d.at_settled("echo");
    d.double_click(x + 1, y);
    let echo = id(&d, "echo");
    let renamed = || {
        let renaming = format!("DANEEL_RENAMING={echo}");
        let ran = format!("rename {echo}");
        let env = d.here.ok(&["show-environment", "-gh"]);
        env.lines().any(|l| l == renaming)
            || std::fs::read_to_string(&log).is_ok_and(|l| l.lines().any(|l| l == ran))
    };
    d.here.wait(&["show-environment", "-gh"], |_| renamed());
    current(&d, "echo");
    assert_eq!(chosen(&d), "");
}

/// A tab that is not chosen drags alone, as before there was a selection: its press ends the selection.
#[test]
fn a_drop_of_a_tab_that_is_not_chosen_moves_it_alone() {
    let Some(d) = grid("dropalone", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    choose(&d, &["echo", "foxtrot"]);
    lift(&d, "delta");
    let at = d.at("alpha");
    over(&d, at, "release joins api");
    release(&d, at, "release joins api");
    order(&d, "shell delta alpha bravo charlie echo foxtrot");
    grouped(&d, "delta", "api", "alpha");
    grouped(&d, "echo", "", "");
    current(&d, "delta");
    assert_eq!(chosen(&d), "");
}

#[test]
fn a_cancelled_drop_and_one_that_is_on_no_place_of_the_grid_change_no_group() {
    let Some(d) = grid("dropcancel", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let before = "shell alpha bravo charlie delta echo foxtrot";
    lift(&d, "bravo");
    let web = d.at("▾ web");
    over(&d, web, "release joins web");
    d.out.press_when("lab:0", "release joins web", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("release "));
    d.let_go(web.0, web.1);
    order(&d, before);
    grouped(&d, "bravo", "api", "alpha");
    // on its own group's name it is where it is: no promise, and nothing changes
    lift(&d, "bravo");
    let api = d.at("▾ api");
    over(&d, api, "release outside the bar cancels");
    release(&d, api, "release outside the bar cancels");
    d.out.wait(&SEE, |t| !t.contains("release "));
    order(&d, before);
    grouped(&d, "bravo", "api", "alpha");
    // the form off shows no group: a drop there changes none
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_BAR_GROUPS", "off"]);
    lay_out(&d);
    d.out.wait(&SEE, |t| !t.contains('▾'));
    lift(&d, "bravo");
    let at = d.at("foxtrot");
    over(&d, at, "release outside the bar cancels");
    release(&d, at, "release outside the bar cancels");
    d.here.wait(&["list-windows", "-F", "#{window_name}"], |t| {
        t.trim_end().ends_with("bravo") || t.trim_end().ends_with("foxtrot")
    });
    assert_eq!(option(&d, "bravo", "@daneel_group").trim(), "api");
}

/// Twelve lines of tabs: the line under the pointer is the layout's, after the wheel too.
#[test]
fn a_drop_on_the_twelfth_line_joins() {
    let names: Vec<String> = (1..=15).map(|n| format!("t{n:02}")).collect();
    let tabs: Vec<(&str, &str)> = names
        .iter()
        .enumerate()
        .map(|(n, name)| (name.as_str(), if n < 11 { "" } else { "api" }))
        .collect();
    let Some(d) = grid("droptall", &tabs) else {
        return;
    };
    d.size(50, 30);
    for (name, value) in [("DANEEL_CELL_MIN", "40"), ("DANEEL_ROWS_MAX", "12")] {
        d.here.ok(&["set-environment", "-gh", name, value]);
    }
    lay_out(&d);
    // one column: shell and eleven tabs on twelve lines, api's four below
    d.out.wait(&SEE, |t| t.contains("t11") && t.contains("▼4"));
    let (x, y) = d.at("t05");
    d.wheel(x, y, false);
    d.out.wait(&SEE, |t| t.contains("t12") && t.contains("▲1"));
    // At 50 columns a held tab's ghost leaves no room for the hint: what the drag took note of is read from the server.
    let (x, y) = d.at("t10");
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
    d.out
        .press_when("lab:0", "t10", &["-l", &format!("\x1b[<0;{x};{y}M")]);
    // the blank left of the pills on the last line, which is api's
    let last = d.at("t12").1;
    d.out
        .press_when("lab:0", "t12", &["-l", &format!("\x1b[<32;1;{last}M")]);
    d.here.wait(&["display-message", "-p", "#{DND_GW}"], |t| {
        t.trim() == "joins"
    });
    d.out
        .press_when("lab:0", "t12", &["-l", &format!("\x1b[<0;1;{last}m")]);
    d.here.wait(
        &[
            "show-options",
            "-wqv",
            "-t",
            &id(&d, "t10"),
            "@daneel_group",
        ],
        |v| v.trim() == "api",
    );
}

/// The column of `tab`'s pill on screen (from 0), so also, counted from 1, the blank before it.
fn column(d: &Desk, tab: &str) -> usize {
    option(d, tab, "@daneel_gcol")
        .trim()
        .parse()
        .expect("a column")
}

/// A cell of `tab`'s right half: nearer the end of its line.
fn right_half(d: &Desk, tab: &str) -> (usize, usize) {
    let cell: usize = d
        .here
        .ok(&["show-options", "-v", "@daneel_gcell"])
        .trim()
        .parse()
        .expect("a cell");
    (column(d, tab) + cell - 2, d.at(tab).1)
}

/// The caret was last between two of web's tabs: a blank goes by the pointer, past the last pill of its line, so web stays together.
#[test]
fn a_leave_by_a_blank_keeps_another_group_together() {
    let Some(d) = grid("dropsplit", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    lift(&d, "bravo");
    let half = right_half(&d, "charlie");
    over(&d, half, "release joins web");
    let blank = (118, d.at("foxtrot").1);
    over(&d, blank, "release leaves api");
    release(&d, blank, "release leaves api");
    grouped(&d, "bravo", "", "");
    order(&d, "shell alpha charlie delta echo foxtrot bravo");
}

#[test]
fn a_drop_on_a_header_lines_blank_joins_at_the_groups_end() {
    let Some(d) = grid("dropheader", &TABS) else {
        return;
    };
    for (name, value) in [("DANEEL_BAR_GROUPS", "header"), ("DANEEL_ROWS_MAX", "6")] {
        d.here.ok(&["set-environment", "-gh", name, value]);
    }
    lay_out(&d);
    d.out
        .wait(&SEE, |t| t.contains("▾ web 2") && t.contains("delta"));
    lift(&d, "bravo");
    // over a pill of web first, which puts the caret there
    let half = right_half(&d, "charlie");
    over(&d, half, "release joins web");
    let blank = (100, d.at("▾ web 2").1);
    over(&d, blank, "release joins web");
    release(&d, blank, "release joins web");
    grouped(&d, "bravo", "web", "charlie");
    order(&d, "shell alpha charlie delta bravo echo foxtrot");
}

/// Resting on a tab arms it for the drop menu: the hint promises no group, the release opens the menu, and no group changes.
#[test]
fn an_armed_tab_promises_no_group_and_its_menu_changes_none() {
    let Some(d) = grid("droparm", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    lift(&d, "echo");
    let half = right_half(&d, "charlie");
    over(&d, half, "release joins web");
    d.out.wait(&SEE, |t| {
        t.contains("release outside the bar cancels") && !t.contains("release joins")
    });
    release(&d, half, "release outside the bar cancels");
    d.out.wait(&SEE, |t| t.contains("Swap places"));
    d.out.press_when("lab:0", "Swap places", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("Swap places"));
    assert_eq!(option(&d, "echo", "@daneel_group"), "");
}

/// From just before web's first tab the end of web is elsewhere. And on the name of its own group, after the caret was elsewhere, the tab
/// stays where it was.
#[test]
fn a_drop_on_a_name_goes_to_the_groups_end_and_on_the_own_name_nowhere() {
    let Some(d) = grid("dropfrombefore", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    lift(&d, "bravo");
    let at = d.at("▾ web");
    over(&d, at, "release joins web");
    release(&d, at, "release joins web");
    grouped(&d, "bravo", "web", "charlie");
    order(&d, "shell alpha charlie delta bravo echo foxtrot");
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    lift(&d, "charlie");
    let half = right_half(&d, "foxtrot");
    over(&d, half, "release leaves web");
    let own = d.at("▾ web");
    over(&d, own, "release outside the bar cancels");
    release(&d, own, "release outside the bar cancels");
    d.out.wait(&SEE, |t| !t.contains("release "));
    order(&d, "shell alpha charlie delta bravo echo foxtrot");
    grouped(&d, "charlie", "web", "delta");
}

/// The hosts line is no line of tabs, though the layout has one of that number hidden below.
#[test]
fn a_release_on_the_hosts_line_changes_no_group() {
    let Some(d) = grid("drophosts", &TABS) else {
        return;
    };
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "2"]);
    lay_out(&d);
    d.out.wait(&SEE, |t| t.contains("▼1"));
    let at = (60, d.at("0 shell").1 + 2);
    lift(&d, "bravo");
    // over the pill of no group first: then a target that is gone is the hosts line's doing
    let shell = d.at("0 shell");
    over(&d, shell, "release leaves api");
    over(&d, at, "release outside the bar cancels");
    // the line below the last one drawn is a hidden line of web's, which the layout names: only the guard keeps it from being taken
    d.here
        .wait(&["display-message", "-p", "#{DND_GK}:#{DND_GT}"], |t| {
            t.trim() == "2:"
        });
    release(&d, at, "release outside the bar cancels");
    d.out.wait(&SEE, |t| !t.contains("release "));
    assert_eq!(option(&d, "bravo", "@daneel_group").trim(), "api");
}

/// The gap before a folded group's current tab, on a line that names no group: it joins there, as a drop on the pill does.
#[test]
fn a_drop_on_the_gap_before_a_folded_groups_current_tab_joins_it_there() {
    let Some(d) = grid("dropfoldcur", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    d.click("▾ web", 2);
    d.out.wait(&SEE, |t| t.contains("▸ web 2"));
    d.here.ok(&["select-window", "-t", &id(&d, "delta")]);
    lay_out(&d);
    d.out.wait(&SEE, |t| t.contains("4 delta"));
    lift(&d, "echo");
    let gap = (column(&d, "delta"), d.at("4 delta").1);
    over(&d, gap, "release joins web");
    release(&d, gap, "release joins web");
    grouped(&d, "echo", "web", "delta");
    order(&d, "shell alpha bravo charlie echo delta foxtrot");
}

/// The blank before a folded entry: the folded tabs stand in the entry's column, and are no pill to the right of it.
#[test]
fn a_drop_on_the_blank_before_a_folded_entry_moves_nothing() {
    let Some(d) = grid("dropfoldgap", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    d.click("▾ web", 2);
    d.out.wait(&SEE, |t| t.contains("▸ web 2"));
    lift(&d, "echo");
    let place = ["display-message", "-p", "#{DND_P}:#{DND_I}"];
    let held = |t: &str| t.trim().split_once(':').is_some_and(|(p, i)| p == i);
    let half = right_half(&d, "bravo");
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<32;{};{}M", half.0, half.1)],
    );
    d.here.wait(&place, |t| !held(t));
    let (x, y) = d.at("▸ web");
    let blank = (x - 2, y);
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<32;{};{}M", blank.0, blank.1)],
    );
    d.here.wait(&place, held);
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<0;{};{}m", blank.0, blank.1)],
    );
    d.out.wait(&SEE, |t| !t.contains("release "));
    order(&d, "shell alpha bravo charlie delta echo foxtrot");
}

/// Past the end of a line, the usual way to say "to the end": the caret stands after the last pill, and the release puts the tab there.
#[test]
fn a_drop_past_the_last_pill_of_a_line_goes_after_it() {
    let tabs = [
        ("alpha", ""),
        ("bravo", ""),
        ("charlie", ""),
        ("delta", ""),
        ("echo", ""),
        ("foxtrot", ""),
    ];
    let Some(d) = grid("droppast", &tabs) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    lift(&d, "alpha");
    let (x, y) = right_half(&d, "foxtrot");
    let past = (x + 5, y);
    // near the bar's right end a held tab's ghost may leave the hint no room: the caret is what is waited for
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<32;{};{}M", past.0, past.1)],
    );
    d.out.wait(&SEE, |t| t.contains('┃'));
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<0;{};{}m", past.0, past.1)],
    );
    order(&d, "shell bravo charlie delta echo foxtrot alpha");
}

/// A reorder inside a group, and one among the tabs of none, run no program.
#[test]
fn a_drop_that_changes_no_group_runs_nothing() {
    let Some(d) = grid("dropquiet", &TABS) else {
        return;
    };
    let log = d.here.root().join("group.log");
    let ran = format!("echo ran >> '{}'; :", log.display());
    d.here.ok(&["set-option", "-g", "@daneel_group_cmd", &ran]);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    lift(&d, "alpha");
    let half = right_half(&d, "bravo");
    over(&d, half, "release outside the bar cancels");
    release(&d, half, "release outside the bar cancels");
    order(&d, "shell bravo alpha charlie delta echo foxtrot");
    d.out.wait(&SEE, |t| !t.contains("release "));
    lift(&d, "echo");
    // at the bar's right end a held tab's ghost leaves the hint no room: the caret is what is waited for
    let (x, y) = right_half(&d, "foxtrot");
    d.out
        .press_when("lab:0", "0 shell", &["-l", &format!("\x1b[<32;{x};{y}M")]);
    d.out.wait(&SEE, |t| t.contains('┃'));
    d.out
        .press_when("lab:0", "0 shell", &["-l", &format!("\x1b[<0;{x};{y}m")]);
    order(&d, "shell bravo alpha charlie delta foxtrot echo");
    // one that does: its line is the only one, so the two before wrote none
    d.out.wait(&SEE, |t| !t.contains("release "));
    lift(&d, "echo");
    let at = d.at("▾ web");
    over(&d, at, "release joins web");
    release(&d, at, "release joins web");
    d.here.wait(
        &["run-shell", &format!("cat '{}' 2>&- || :", log.display())],
        |t| t.trim() == "ran",
    );
}

/// The current tab of a folded group is drawn beside its entry: a drop on it joins, and so does one on the blank after it, which is the place after it.
#[test]
fn a_drop_on_the_current_tab_of_a_folded_group_joins_it() {
    let Some(d) = grid("dropcurrent", &TABS) else {
        return;
    };
    d.here.ok(&["select-window", "-t", &id(&d, "charlie")]);
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    d.click("▾ web", 2);
    d.out
        .wait(&SEE, |t| t.contains("▸ web 2") && t.contains("charlie"));
    lift(&d, "bravo");
    let blank = (118, d.at("▸ web").1);
    over(&d, blank, "release joins web");
    release(&d, blank, "release joins web");
    grouped(&d, "bravo", "web", "charlie");
    order(&d, "shell alpha charlie bravo delta echo foxtrot");
    d.here.ok(&["select-window", "-t", &id(&d, "charlie")]);
    d.out.wait(&SEE, |t| t.contains("charlie"));
    lift(&d, "echo");
    let at = d.at("charlie");
    over(&d, at, "release joins web");
    release(&d, at, "release joins web");
    d.here.wait(
        &[
            "show-options",
            "-wqv",
            "-t",
            &id(&d, "echo"),
            "@daneel_group",
        ],
        |v| v.trim() == "web",
    );
}

/// Two clients of different widths share one layout, the last used one's: a drop from the narrow one goes by what it shows.
#[test]
fn a_drop_from_a_second_client_goes_by_its_bar() {
    let Some(d) = grid("droptwo", &TABS) else {
        return;
    };
    let attach = format!("exec env -u TMUX tmux -u -S '{}' attach", d.here.sock());
    d.out.ok(&["new-window", "-d", "-t", "lab:1", &attach]);
    d.out
        .ok(&["resize-window", "-t", "lab:1", "-x", "90", "-y", "40"]);
    d.here
        .wait(&["list-clients", "-F", "#{client_width}"], |t| {
            t.lines().any(|w| w == "90")
        });
    let see = ["capture-pane", "-p", "-t", "lab:1"];
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: client_activity counts seconds, and this key must be in a later one than the other client's attach
    let type_it = |keys: &str, when: &str| d.out.press_when("lab:1", when, &["-l", keys]);
    type_it(" ", READY);
    lay_out(&d);
    let seen = d
        .out
        .wait(&see, |t| t.contains("▾ web") && t.contains("echo"));
    let at = |text: &str| {
        let found = seen
            .lines()
            .enumerate()
            .find_map(|(y, l)| l.find(text).map(|b| (l[..b].chars().count(), y)));
        let (x, y) = found.expect("just seen");
        (x + 1, y + 1)
    };
    let (x, y) = at("echo");
    type_it(&format!("\x1b[<0;{x};{y}M"), READY);
    // a button held is a key table, which draws the prefix's strip, and on 90 columns that pushes READY off the hosts line
    type_it(&format!("\x1b[<32;{};{y}M", x + 2), "0 shell");
    let (x, y) = at("▾ web");
    type_it(&format!("\x1b[<32;{x};{y}M"), "0 shell");
    d.out.wait(&see, |t| t.contains("release joins web"));
    type_it(&format!("\x1b[<0;{x};{y}m"), "release joins web");
    grouped(&d, "echo", "web", "charlie");
    order(&d, "shell alpha bravo charlie delta echo foxtrot");
}

/// The picture adds its own marks around what a status line draws: a pill and a gap are dropped on there as elsewhere.
#[test]
fn a_drop_on_a_pill_and_on_a_gap_joins_where_the_client_has_a_picture() {
    if !draws_pictures() {
        return;
    }
    let Some(d) = grid("droppicture", &TABS) else {
        return;
    };
    picture(&d);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    lift(&d, "echo");
    let at = d.at("bravo");
    over(&d, at, "release joins api");
    release(&d, at, "release joins api");
    grouped(&d, "echo", "api", "alpha");
    order(&d, "shell alpha echo bravo charlie delta foxtrot");
    d.out.wait(&SEE, |t| t.contains("delta"));
    lift(&d, "foxtrot");
    let gap = (column(&d, "delta"), d.at("delta").1);
    over(&d, gap, "release joins web");
    release(&d, gap, "release joins web");
    grouped(&d, "foxtrot", "web", "charlie");
    order(&d, "shell alpha echo bravo charlie foxtrot delta");
}

/// Which of these screen cells (counted from 1, as `Desk::at` has them) have a background of their own, not the terminal's: there the picture
/// shows.
fn painted(d: &Desk, cells: &[(usize, usize)]) -> Vec<bool> {
    let plain = daneel_lab::parse_capture("x", 1, 1)[0][0].style.bg;
    let seen = d.out.ok(&["capture-pane", "-p", "-e", "-N", "-t", "lab:0"]);
    let rows = daneel_lab::parse_capture(&seen, 120, 40);
    cells
        .iter()
        .map(|&(x, y)| rows[y - 1][x - 1].style.bg != plain)
        .collect()
}

/// A tab held over another: the hosts line has the carried pill, `echo`'s place is an empty capsule, `delta` is the target and `alpha` rests.
/// Which of the four are painted by their cells.
fn held_and_painted(d: &Desk) -> Vec<bool> {
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let (hole, rest) = (d.at("5 echo"), d.at("1 alpha"));
    let delta = d.at("4 delta");
    lift(d, "echo");
    let near = right_half(d, "delta");
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<32;{};{}M", near.0, near.1)],
    );
    d.out
        .wait(&SEE, |t| t.contains('⇄') && t.contains("5 echo"));
    let carried = d.at("5 echo");
    assert_ne!(carried.1, hole.1, "the carried pill is on the hosts line");
    painted(d, &[rest, hole, delta, carried])
}

/// Where the bar has its picture, a drag leaves a resting tab's paper to it as at rest, and the held tab's empty slot too; only the target
/// and the carried pill are cells.
#[test]
fn a_held_drag_leaves_the_resting_tabs_to_the_picture() {
    if !draws_pictures() {
        return;
    }
    let Some(d) = grid("droppaper", &TABS) else {
        return;
    };
    picture(&d);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let rest = d.at("1 alpha");
    assert_eq!(painted(&d, &[rest]), [false], "at rest");
    assert_eq!(held_and_painted(&d), [false, false, true, true]);
}

/// The frame the client was last sent.
fn frame(d: &Desk) -> png::Frame {
    try_frame(d).expect("the frame's file")
}

/// `frame`, or `None` where its file is not there (yet, or swept: picture.rs sweeps one no client names after 10 s), for a wait to retry.
fn try_frame(d: &Desk) -> Option<png::Frame> {
    fn find(dir: &std::path::Path, end: &str) -> Option<std::path::PathBuf> {
        std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
            let path = e.path();
            if path.is_dir() {
                find(&path, end)
            } else {
                path.to_string_lossy().ends_with(end).then_some(path)
            }
        })
    }
    let sent = d.here.ok(&["show-options", "-gv", "@daneel_pics"]);
    let key = sent.trim().rsplit('=').next().expect("a key");
    let file = find(d.here.root(), &format!("-{key}.png"))?;
    Some(png::Frame::read(&std::fs::read(file).ok()?))
}

/// The cell `at` (counted from 1) of the grid is in the picture what `middle` says, with the contour of `tab`'s group whole above and below
/// it, and no ground of its own in the cells, which would cover them.
fn inside_the_contour(d: &Desk, at: (usize, usize), tab: &str, middle: usize) {
    let colours = d.here.ok(&["show-options", "-gv", "@daneel_pic"]);
    let colours: Vec<&str> = colours.split_whitespace().collect();
    let slot: usize = option(d, tab, "@daneel_gslot")
        .trim()
        .parse()
        .expect("a slot");
    let status: usize = d
        .here
        .ok(&["show-options", "-v", "status"])
        .trim()
        .parse()
        .expect("lines");
    daneel_lab::until(
        "the picture has it",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            let f = frame(d);
            let (cw, ch) = (f.width / 120, f.height / status);
            let (x, top) = ((at.0 - 1) * cw + cw / 2, (at.1 - 1 - (40 - status)) * ch);
            let got = [
                f.at(x, top + 2),
                f.at(x, top + ch / 2),
                f.at(x, top + ch - 3),
            ];
            let contour = colours[3 + slot];
            let want = [contour, colours[middle], contour];
            let painted = painted(d, &[at]);
            if got == want && painted == [false] {
                Ok(())
            } else {
                Err(format!("{got:?} for {want:?}, painted {painted:?}"))
            }
        },
    );
}

/// The empty capsule a held tab leaves and the plate of an asking tab are the picture's, inside their group's contour: cells with a ground
/// there covered it.
#[test]
fn a_held_tabs_capsule_leaves_its_ends_to_the_picture() {
    if !draws_pictures() {
        return;
    }
    let Some(d) = grid("capsends", &TABS) else {
        return;
    };
    picture(&d);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    d.here
        .ok(&["set-option", "-p", "-t", &id(&d, "delta"), "@claude", "ask"]);
    lay_out(&d);
    d.out.wait(&SEE, |t| t.contains('!'));
    // @daneel_pic: the asking plate is the last of its colours, the held tab's slot the one before
    inside_the_contour(&d, d.at("!"), "delta", 22);
    // chosen (a ctrl-click, select.nix) it has cells of another look, which leave the plate to the picture too
    let ctrl = |(x, y): (usize, usize)| {
        d.out.press_when(
            "lab:0",
            "0 shell",
            &["-l", &format!("\x1b[<16;{x};{y}M\x1b[<16;{x};{y}m")],
        );
    };
    ctrl(d.at("delta"));
    d.out.wait(&SEE, |t| t.contains("1 selected"));
    inside_the_contour(&d, d.at("!"), "delta", 22);
    ctrl(d.at("delta"));
    d.out.wait(&SEE, |t| !t.contains("selected"));
    let hole = d.at("1 alpha");
    lift(&d, "alpha");
    let near = right_half(&d, "delta");
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<32;{};{}M", near.0, near.1)],
    );
    // over web's delta, a held api tab says it joins web
    d.out.wait(&SEE, |t| t.contains("release joins web"));
    // the capsule's end and its middle
    for dx in [0, 8] {
        inside_the_contour(&d, (hole.0 + dx, hole.1), "bravo", 21);
    }
}

#[test]
fn a_held_drag_without_a_picture_paints_the_resting_tabs() {
    let Some(d) = grid("cellpaper", &TABS) else {
        return;
    };
    assert_eq!(held_and_painted(&d), [true, true, true, true]);
}

/// On a line of folded entries, past an entry that follows the current tab, that entry decides, as a drop on it does; between the two, the tab.
#[test]
fn a_drop_past_an_entry_on_a_folded_line_goes_by_the_entry() {
    let Some(d) = grid("dropentry", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("▾ web"));
    d.click("▾ web", 2);
    d.out.wait(&SEE, |t| t.contains("▸ web 2"));
    d.click("▾ api", 2);
    d.out
        .wait(&SEE, |t| t.contains("▸ api 2") && t.contains("▸ web 2"));
    d.here.ok(&["select-window", "-t", &id(&d, "alpha")]);
    lay_out(&d);
    d.out.wait(&SEE, |t| {
        t.lines()
            .any(|l| l.contains("1 alpha") && l.contains("▸ web 2"))
    });
    lift(&d, "foxtrot");
    let (x, y) = d.at("▸ web");
    over(&d, (x - 2, y), "release joins api");
    over(&d, (100, y), "release joins web");
    release(&d, (100, y), "release joins web");
    d.here.wait(
        &[
            "show-options",
            "-wqv",
            "-t",
            &id(&d, "foxtrot"),
            "@daneel_group",
        ],
        |v| v.trim() == "web",
    );
    order(&d, "shell alpha bravo charlie delta foxtrot echo");
}

/// Past the last pill of a group's line: on its last line the caret stands there; on another the release goes to the group's end, and no caret
/// says otherwise.
#[test]
fn a_drop_past_a_groups_line_that_is_not_its_last_shows_no_caret() {
    let names = ["ant", "bee", "cat", "dog", "elk", "fox", "gnu", "hen"];
    let mut tabs = vec![("zed", "")];
    tabs.extend(names.iter().map(|n| (*n, "api")));
    let Some(d) = grid("dropcaret", &tabs) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("9 hen"));
    let (first, last) = (d.at("2 ant").1, d.at("9 hen").1);
    assert_ne!(first, last, "the group is on two lines at least");
    let cell: usize = d
        .here
        .ok(&["show-options", "-v", "@daneel_gcell"])
        .trim()
        .parse()
        .expect("a cell");
    let past = |y: usize| {
        let end = names
            .iter()
            .filter(|n| d.at(&format!(" {n}")).1 == y)
            .map(|n| column(&d, n))
            .max()
            .expect("a pill on the line");
        (end + cell + 2, y)
    };
    let (of_first, of_last) = (past(first), past(last));
    lift(&d, "zed");
    let motion = |(x, y): (usize, usize)| {
        d.out
            .press_when("lab:0", "0 shell", &["-l", &format!("\x1b[<32;{x};{y}M")]);
    };
    motion(of_last);
    d.out
        .wait(&SEE, |t| t.contains("release joins api") && t.contains('┃'));
    motion(of_first);
    d.out.wait(&SEE, |t| {
        t.contains("release joins api") && !t.contains('┃')
    });
    d.out.press_when(
        "lab:0",
        "0 shell",
        &["-l", &format!("\x1b[<0;{};{}m", of_first.0, of_first.1)],
    );
    order(&d, "shell ant bee cat dog elk fox gnu hen zed");
}

/// The marks of the hidden lines are never what the hosts line has no room for, without a service and with one that has much to say.
#[test]
fn the_marks_are_whole_on_a_narrow_hosts_line() {
    let Some(d) = grid("gridmarkroom", &TABS) else {
        return;
    };
    for (option, value) in [
        ("DANEEL_BAR_GROUPS", "off"),
        ("DANEEL_CELL_MIN", "60"),
        ("DANEEL_ROWS_MAX", "2"),
    ] {
        d.here.ok(&["set-environment", "-gh", option, value]);
    }
    // a line in the middle: lines are hidden above and below
    d.here.ok(&["select-window", "-t", &id(&d, "charlie")]);
    lay_out(&d);
    let pill = |t: &str| {
        t.lines()
            .find(|l| l.contains("3 charlie"))
            .map_or(0, |l| l.chars().count())
    };
    let whole = |w: usize| {
        // through a narrower client, so that the screen of the width before is not taken for this one's
        d.size(60, 30);
        d.out.wait(&SEE, |t| (1..=60).contains(&pill(t)));
        d.size(w, 30);
        d.out.wait(&SEE, |t| {
            let hosts = t.trim_end().lines().last().unwrap_or_default();
            pill(t) > 70 && hosts.contains("▲2") && hosts.contains("▼3")
        });
    };
    for w in [78, 79, 80, 81, 82] {
        whole(w);
    }
    // where there is room they stay on the right, past what the line says
    whole(110);
    d.out.wait(&SEE, |t| {
        let hosts = t.trim_end().lines().last().unwrap_or_default();
        hosts
            .find("daneel is not")
            .zip(hosts.find('▲'))
            .is_some_and(|(a, b)| a < b)
    });
    for (option, value) in [
        ("DANEEL_UNTIL", "99999999999"),
        ("DANEEL_COUNTS", "!1"),
        ("DANEEL_SELF", "host-a"),
        ("DANEEL_HOSTS", "host-a ● host-b ● host-c ● host-d ● host-e"),
    ] {
        d.here.ok(&["set-environment", "-gh", option, value]);
    }
    for w in [80, 90, 100] {
        whole(w);
    }
}

/// The caret on the grid line that has `tab`, at column `col` from 0.
fn caret(d: &Desk, tab: &str, col: usize) {
    d.out.wait(&SEE, |t| {
        t.lines()
            .any(|l| l.contains(tab) && l.chars().nth(col) == Some('┃'))
    });
}

/// A drop after a line's last pill, where the tab has to begin the next line: the caret stands there, next to the pill, not left of the
/// column of the groups' names.
#[test]
fn the_caret_past_a_full_line_is_where_the_tab_lands() {
    let Some(d) = grid("caretwrap", &TABS) else {
        return;
    };
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "40"]);
    lay_out(&d);
    // two columns: shell echo / foxtrot, alpha bravo, charlie delta
    d.out.wait(&SEE, |t| {
        t.contains("foxtrot")
            && !t
                .lines()
                .any(|l| l.contains("echo") && l.contains("foxtrot"))
    });
    let landing = column(&d, "foxtrot");
    lift(&d, "charlie");
    let at = right_half(&d, "echo");
    over(&d, at, "release leaves web");
    caret(&d, "foxtrot", landing - 1);
    release(&d, at, "release leaves web");
    order(&d, "shell alpha bravo delta echo charlie foxtrot");
    d.out.wait(&SEE, |t| {
        t.lines()
            .any(|l| l.contains("charlie") && l.contains("foxtrot"))
    });
    assert_eq!(column(&d, "charlie"), landing);
    // before the first pill of a group's line
    d.out.wait(&SEE, |t| !t.contains("release "));
    let before = column(&d, "alpha");
    lift(&d, "foxtrot");
    let at = (column(&d, "alpha") + 2, d.at("alpha").1);
    over(&d, at, "release joins api");
    caret(&d, "alpha", before - 1);
}

/// A drop after a group's last pill, with room on its line: the caret stands after that pill, not on the next group's line, by the pill's
/// half and by the blank alike.
#[test]
fn the_caret_past_a_groups_last_pill_is_on_its_line() {
    let Some(d) = grid("caretroom", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let cell: usize = d
        .here
        .ok(&["show-options", "-v", "@daneel_gcell"])
        .trim()
        .parse()
        .expect("a cell");
    let after = column(&d, "delta") + cell;
    lift(&d, "alpha");
    let half = right_half(&d, "delta");
    over(&d, half, "release joins web");
    caret(&d, "delta", after);
    let blank = (after + 2, d.at("delta").1);
    over(&d, d.at("echo"), "release leaves api");
    over(&d, blank, "release joins web");
    caret(&d, "delta", after);
    release(&d, blank, "release joins web");
    order(&d, "shell bravo charlie delta alpha echo foxtrot");
    d.out.wait(&SEE, |t| {
        t.lines()
            .any(|l| l.contains("delta") && l.contains("alpha"))
    });
    assert_eq!(column(&d, "alpha"), after + 1);
}

// ---- a layout and the undo, and a layout that gives up (crates/daneel-client/src/bar_layout.rs `run`) ----

/// A `tmux` of the layout's own, before the real one on its PATH: each write of a layout waits while `hold` is there, hangs while `hang` or
/// `hang-once` is (the deadline kills it), fails while `refuse` is, and `log` has a line for each read and for each write done.
fn between(d: &Desk) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = d.here.root().join("between");
    std::fs::create_dir(&dir).expect("mkdir");
    let path = std::env::var_os("PATH").expect("a PATH");
    let tmux = std::env::split_paths(&path)
        .map(|p| p.join("tmux"))
        .find(|p| p.is_file())
        .expect("tmux on the PATH");
    let (at, tmux, path) = (dir.display(), tmux.display(), path.to_string_lossy());
    let script = format!(
        "#!/bin/sh\nPATH='{path}'\ncase \"$*\" in\n*set-option*) ;;\n*) echo read >>'{at}/log'; exec '{tmux}' \"$@\" ;;\nesac\n\
         if rm '{at}/hang-once' 2>/dev/null || [ -e '{at}/hang' ]; then exec sleep 30; fi\n[ -e '{at}/refuse' ] && exit 1\n\
         while [ -e '{at}/hold' ]; do : >'{at}/held'; sleep 0.02; done\n'{tmux}' \"$@\"\nrc=$?\necho write >>'{at}/log'\nexit $rc\n"
    );
    let stub = dir.join("tmux");
    std::fs::write(&stub, script).expect("write");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let rows = d.here.ok(&["show-options", "-gv", "@daneel_rows"]);
    // the stub first on the PATH that the configuration's guard gives the layout (bar.nix `guarded`): inside its '…', so unquoted
    assert!(!at.to_string().contains([' ', '\'']), "{at}");
    let rows = rows
        .trim()
        .replacen("{ PATH=", &format!("{{ PATH={at}:"), 1);
    assert!(rows.contains(&format!("{{ PATH={at}:")), "{rows}");
    // no layout but the ones that a test starts: the status line's own stays out, first, or it starts one through the stub
    d.here.ok(&["set-environment", "-g", "DANEEL_FRAME", "1"]);
    d.here.ok(&["set-option", "-g", "@daneel_rows", &rows]);
    dir
}

fn logged(dir: &std::path::Path, what: &str) -> usize {
    std::fs::read_to_string(dir.join("log"))
        .unwrap_or_default()
        .lines()
        .filter(|&l| l == what)
        .count()
}

fn status(d: &Desk) -> String {
    d.here
        .ok(&["show-options", "-v", "status"])
        .trim()
        .to_owned()
}

#[test]
fn a_layout_held_over_the_undo_writes_nothing_after_it() {
    let Some(d) = grid("gridheld", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let dir = between(&d);
    let before = (status(&d), option(&d, "delta", "@daneel_gcol"));
    // one column: every tab moves and the status grows
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "60"]);
    std::fs::write(dir.join("hold"), "").expect("write");
    d.here.ok(&["run-shell", "-b", "#{@daneel_rows}"]);
    daneel_lab::until(
        "the layout holds its write",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            dir.join("held")
                .exists()
                .then_some(())
                .ok_or_else(|| "not yet".to_owned())
        },
    );
    // what tells the writes of a layout that the bar is gone (bar.nix undrag)
    d.here.ok(&["set-option", "-gu", "@daneel_rows"]);
    std::fs::remove_file(dir.join("hold")).expect("release");
    daneel_lab::until(
        "the write was made",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            (logged(&dir, "write") > 0)
                .then_some(())
                .ok_or_else(|| "not yet".to_owned())
        },
    );
    assert_eq!(
        (status(&d), option(&d, "delta", "@daneel_gcol")),
        before,
        "written after the undo"
    );
}

/// A layout that is not done in time has one more run after it, a second later, and no third.
#[test]
fn a_layout_that_gave_up_comes_once_more() {
    let Some(d) = grid("gridagain", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let wide = status(&d);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "60"]);
    lay_out(&d);
    let narrow = status(&d);
    assert_ne!(wide, narrow);
    d.here.ok(&["set-environment", "-ghu", "DANEEL_CELL_MIN"]);
    lay_out(&d);
    assert_eq!(status(&d), wide);
    let dir = between(&d);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "60"]);
    std::fs::write(dir.join("hang-once"), "").expect("write");
    let from = std::time::Instant::now();
    d.here.ok(&["run-shell", "-b", "#{@daneel_rows}"]);
    // the deadline (3 s), the wait (1 s) and the run
    daneel_lab::until(
        "the layout after the give-up",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(50),
        || {
            let now = status(&d);
            (now == narrow).then_some(()).ok_or(now)
        },
    );
    let took = from.elapsed();
    assert!(took >= std::time::Duration::from_secs(4), "{took:?}");
    eprintln!("the layout after a give-up: {took:?} from the start of the one that hung");
    assert_eq!(logged(&dir, "read"), 2);
    // a server that goes on hanging gets those two and no more
    std::fs::write(dir.join("hang"), "").expect("write");
    d.here.ok(&["set-environment", "-ghu", "DANEEL_CELL_MIN"]);
    d.here.ok(&["run-shell", "-b", "#{@daneel_rows}"]);
    // a third would have read by now: two deadlines, two waits and a margin
    std::thread::sleep(std::time::Duration::from_secs(10)); // sleep: what must not come
    assert_eq!(logged(&dir, "read"), 4);
}

/// No second run for a write that tmux refused at once, and the second run of a give-up takes the wheel's waiting place: it goes when one
/// waits already.
#[test]
fn a_refusal_or_a_taken_place_brings_no_second_layout() {
    let Some(d) = grid("gridonce", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let dir = between(&d);
    // another width before each run: a layout with nothing to write calls tmux once, for its read
    let width = |cells: &str| {
        d.here
            .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", cells]);
    };
    width("60");
    std::fs::write(dir.join("refuse"), "").expect("write");
    d.here.ok(&["run-shell", "-b", "#{@daneel_rows}"]);
    std::thread::sleep(std::time::Duration::from_secs(3)); // sleep: what must not come, the retry's 1 s and a margin
    assert_eq!(logged(&dir, "read"), 1, "a second layout after a refusal");
    std::fs::remove_file(dir.join("refuse")).expect("remove");
    // a wheel's run makes the file of the waiting place, which is then held here
    d.here.ok(&["run-shell", "#{@daneel_rows} wheel"]);
    assert_eq!(logged(&dir, "read"), 2);
    width("40");
    let place = find(d.here.root(), ".wait").expect("the waiting place's file");
    let held = std::fs::File::open(place).expect("open");
    held.lock().expect("lock");
    std::fs::write(dir.join("hang-once"), "").expect("write");
    d.here.ok(&["run-shell", "-b", "#{@daneel_rows}"]);
    std::thread::sleep(std::time::Duration::from_secs(6)); // sleep: what must not come, past the deadline, the pause and a margin
    assert!(!dir.join("hang-once").exists(), "no write hung");
    assert_eq!(logged(&dir, "read"), 3, "the retry did not take the place");
}

fn find(under: &std::path::Path, ending: &str) -> Option<std::path::PathBuf> {
    for entry in std::fs::read_dir(under).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if let Some(found) = find(&path, ending) {
                return Some(found);
            }
        } else if path.to_string_lossy().ends_with(ending) {
            return Some(path);
        }
    }
    None
}

/// A notch of the wheel while the bar goes off, @daneel_rows unset and the wheel's keys still the bar's: nothing is run, and no pane shows a
/// failed command's status (`' wheel' returned 127` in view mode).
#[test]
fn a_notch_while_the_bar_goes_off_leaves_no_pane_in_view_mode() {
    let Some((d, _client)) = pictured("gridnotch") else {
        return;
    };
    let (x, y) = d.at("t01");
    d.here.ok(&["set-option", "-gu", "@daneel_rows"]);
    d.wheel(x, y, false);
    d.here
        .wait(&["show-options", "-v", "@daneel_bar_top"], |t| {
            t.trim() == "1"
        });
    std::thread::sleep(std::time::Duration::from_secs(1)); // sleep: what must not come, the end of a shell that fails at once
    let mode = d.here.ok(&["list-panes", "-a", "-F", "#{pane_in_mode}"]);
    assert!(!mode.contains('1'), "a pane in a mode: {mode:?}");
}

/// 80x24 with four lines of tabs and some hidden: the hosts line's marks, hint, counts and text leave the clock whole, a blank before it,
/// with the service down (its words stand for the hosts) and running (the hosts' own, long enough that the hint fits only without the marks).
#[test]
fn the_clock_is_whole_beside_the_marks() {
    let many: Vec<String> = (1..=24).map(|i| format!("t{i:02}")).collect();
    let tabs: Vec<(&str, &str)> = many.iter().map(|t| (t.as_str(), "")).collect();
    let Some(d) = grid("gridclock", &tabs) else {
        return;
    };
    d.size(80, 24);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "4"]);
    lay_out(&d);
    let clock = |says: &str| {
        let seen = d.out.wait(&SEE, |t| {
            t.lines().any(|l| l.contains(says) && l.contains('▼'))
        });
        // the marks may stand after the words, on the right: the time is what the line ends with
        let line = seen.lines().find(|l| l.contains(says)).expect("just seen");
        let whole = line.trim_end().rsplit_once(' ').is_some_and(|(_, time)| {
            time.len() == 5
                && time.char_indices().all(
                    |(i, c)| {
                        if i == 2 { c == ':' } else { c.is_ascii_digit() }
                    },
                )
        });
        assert!(whole, "{line:?}\n{seen}");
    };
    clock("daneel is not running");
    d.here.ok(&[
        "set-environment",
        "-gh",
        "DANEEL_HOSTS",
        "hosts: aaaa bbbb c.",
    ]);
    // as wide as the service's own (bar.countsWidth)
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_COUNTS", "counts: 1 2 3 4"]);
    // last: what is drawn changes from the service's words to these in one step
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_UNTIL", "9999999999"]);
    d.here.ok(&["refresh-client", "-S"]);
    // and with lines hidden both ways, which takes the widest marks
    let (x, y) = d.at("t03");
    let notch = format!("\x1b[<65;{x};{y}M");
    d.out.press_when("lab:0", "bbbb", &["-l", &notch]);
    d.out.wait(&SEE, |t| t.contains('▲') && t.contains("bbbb"));
    clock("c.");
}

// ---- the hover (nix/tmux/hover.nix): a cut name shown whole where the pointer rests, on our tmux (patch 0002) ----

/// A grid for the hover where the tmux on PATH binds a mouse move (our patch 0002, as the flake says in DANEEL_TMUX_PATCHES). Where it does
/// not (test-tmux-next), the bar binds none: that is asserted, and there is nothing more to test.
fn hover_grid(name: &str, tabs: &[(&str, &str)]) -> Option<Desk> {
    let patched = match std::env::var("DANEEL_TMUX_PATCHES") {
        Ok(v) => v.split(' ').any(|p| p == "0002-mouse-move-status"),
        Err(_) => {
            assert!(
                std::env::var_os("DANEEL_REQUIRE_TMUX").is_none(),
                "DANEEL_TMUX_PATCHES unset"
            );
            eprintln!("skipped: DANEEL_TMUX_PATCHES is not set");
            return None;
        }
    };
    let d = grid(name, tabs)?;
    if !patched {
        let keys = d.here.ok(&["list-keys", "-T", "root"]);
        assert!(!keys.contains("MouseMoveStatus"), "{keys}");
        assert!(!keys.contains("MouseLeaveStatus"), "{keys}");
        eprintln!("no hover: this tmux has no patch 0002, and the bar binds no move");
        return None;
    }
    Some(d)
}

/// The pointer there with no button down, once the screen shows `seen`.
fn rest(d: &Desk, (x, y): (usize, usize), seen: &str) {
    d.out
        .press_when("lab:0", seen, &["-l", &format!("\x1b[<35;{x};{y}M")]);
}

/// One of the hover's variables (hidden, global): empty where unset.
fn hover_var(d: &Desk, name: &str) -> String {
    d.here
        .ok(&["display-message", "-p", &format!("#{{DANEEL_HV_{name}}}")])
}

/// The move onto that tab has reached the server (where the pointer is: DANEEL_HV_AT).
fn reached(d: &Desk, tab: &str) {
    let at = format!(":window:{}", id(d, tab));
    d.here
        .wait(&["display-message", "-p", "#{DANEEL_HV_AT}"], |v| {
            v.trim().ends_with(&at)
        });
}

/// The screen without the hosts line, whose clock may turn meanwhile.
fn tab_lines(seen: &str) -> String {
    seen.lines()
        .filter(|l| !l.contains(READY))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The column where `text` begins on the line that has it.
fn column_of(seen: &str, text: &str) -> usize {
    seen.lines()
        .find_map(|l| l.find(text).map(|b| l[..b].chars().count()))
        .unwrap_or_else(|| panic!("{text:?} is not on the screen:\n{seen}"))
}

const LONG: &str = "a-name-that-is-far-longer-than-any-cell-of-this-bar";

/// At 120 columns, cells of 26: the long name covers bravo's and charlie's, dave stays.
const HOVER_TABS: [(&str, &str); 6] = [
    (LONG, "api"),
    ("bravo", "api"),
    ("charlie", "api"),
    ("dave", "api"),
    ("delta", ""),
    ("infrastructure-tab", "infrastructure-deploys"),
];

/// Resting on a cut pill shows its whole name over the next pills, and the pill after those stays where it was; on a cut side name the same;
/// on an uncut pill nothing; off the bar, as before. In copy mode too, a click on the part of the name past its cut takes that tab, and a
/// folded entry's cut name is shown whole as well.
#[test]
fn a_cut_name_is_shown_whole_where_the_pointer_rests() {
    let Some(d) = hover_grid("gridhover", &HOVER_TABS) else {
        return;
    };
    d.at_settled("▾ infrast…");
    let before = d.out.ok(&SEE);
    let dave = column_of(&before, "4 dave");
    let bravo = column_of(&before, "2 bravo");
    let (x, y) = d.at("a-name-that");
    rest(&d, (x + 3, y), "a-name-that");
    let shown = d.out.wait(&SEE, |t| t.contains(LONG));
    assert!(
        !shown.contains("bravo") && !shown.contains("charlie"),
        "the next pills are under it:\n{shown}"
    );
    assert_eq!(column_of(&shown, "4 dave"), dave, "{shown}");
    // a pane: as it was
    rest(&d, (5, 5), LONG);
    d.out.wait(&SEE, |t| tab_lines(t) == tab_lines(&before));
    // an uncut pill: nothing, once the move has reached the server
    let (x, y) = d.at("5 delta");
    rest(&d, (x + 3, y), "5 delta");
    reached(&d, "delta");
    assert_eq!(hover_var(&d, "T"), "");
    assert_eq!(tab_lines(&d.out.ok(&SEE)), tab_lines(&before));
    // the side name, cut at 8
    let (x, y) = d.at("▾ infrast…");
    rest(&d, (x + 2, y), "▾ infrast…");
    let side = d.out.wait(&SEE, |t| t.contains("▾ infrastructure-deploys"));
    assert!(
        !side.contains("infrastructure-tab"),
        "its first pill is under it:\n{side}"
    );
    rest(&d, (5, 5), "▾ infrastructure-deploys");
    d.out.wait(&SEE, |t| tab_lines(t) == tab_lines(&before));
    // copy mode: the move reaches the bar's binding all the same
    d.here.ok(&["copy-mode", "-t", "lab:0"]);
    let (x, y) = d.at("a-name-that");
    rest(&d, (x + 3, y), "a-name-that");
    d.out.wait(&SEE, |t| t.contains(LONG));
    d.here.ok(&["copy-mode", "-q", "-t", "lab:0"]);
    // a click where bravo's cell is, under the whole name, takes the long name's tab
    d.click_at(bravo + 3, y, 0, LONG);
    current(&d, LONG);
    // a folded entry, its name cut in its cell
    d.here.ok(&[
        "run-shell",
        "#{@daneel_group_cmd} fold infrastructure-deploys",
    ]);
    let cut = |t: &str| t.contains("▸ infrastructure-") && !t.contains("infrastructure-deploys");
    d.out.wait(&SEE, cut);
    let (x, y) = d.at("▸ infrastructure-");
    rest(&d, (x + 3, y), "▸ infrastructure-");
    d.out
        .wait(&SEE, |t| t.contains("▸ infrastructure-deploys 1"));
    rest(&d, (5, 5), "▸ infrastructure-deploys 1");
    d.out.wait(&SEE, cut);
}

/// A double click on the part of a shown name past its cut renames that tab, not the one under it: tmux takes the tab under the pointer 300 ms
/// after the second press, on the bar as it is then (bar.nix doubleClick), and the first press makes the long tab current, which keeps the
/// hover (hover.nix hooks). The checks' daneel is a stub that says what it was run for where DANEEL_STUB_LOG names a file (bar_words.rs).
#[test]
fn a_double_click_past_the_cut_renames_the_tab_shown_whole() {
    let Some(d) = hover_grid("gridhoverdouble", &HOVER_TABS) else {
        return;
    };
    let log = d.here.root().join("stub.log");
    let _ = std::fs::remove_file(&log);
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    d.at_settled("▾ infrast…");
    let before = d.out.ok(&SEE);
    let bravo = column_of(&before, "2 bravo");
    let (x, y) = d.at("a-name-that");
    rest(&d, (x + 3, y), "a-name-that");
    d.out.wait(&SEE, |t| t.contains(LONG));
    d.double_click(bravo + 3, y);
    let (long, other) = (id(&d, LONG), id(&d, "bravo"));
    let renamed = |w: &str| {
        let renaming = format!("DANEEL_RENAMING={w}");
        let ran = format!("rename {w}");
        let env = d.here.ok(&["show-environment", "-gh"]);
        env.lines().any(|l| l == renaming)
            || std::fs::read_to_string(&log).is_ok_and(|l| l.lines().any(|l| l == ran))
    };
    d.here.wait(&["show-environment", "-gh"], |_| {
        renamed(&long) || renamed(&other)
    });
    assert!(renamed(&long) && !renamed(&other), "it renamed bravo");
}

/// The bytes the hovering client's terminal gets once they stop coming: the outer pane's output through pipe-pane, stable for 200 ms.
fn settled_bytes(path: &std::path::Path) -> u64 {
    let from = std::time::Instant::now();
    let size = || std::fs::metadata(path).map_or(0, |m| m.len());
    let mut last = size();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200)); // sleep: what tmux writes for one event comes within this; a size that holds this long is all of it
        let now = size();
        if now == last {
            return now;
        }
        assert!(
            from.elapsed() < std::time::Duration::from_secs(10),
            "the bytes never stopped"
        );
        last = now;
    }
}

/// The rows of the test's pane drawn in these bytes of its client's terminal: a whole repaint draws each of them again, a redraw of the status
/// lines none.
fn pane_rows(bytes: &[u8]) -> usize {
    const ROW: &[u8] = b"a whole repaint draws again ";
    bytes.windows(ROW.len()).filter(|w| *w == ROW).count()
}

/// Bytes a person can read in an assertion's message: escapes as \e, the first `most` of them.
fn shown(bytes: &[u8], most: usize) -> String {
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(most)]);
    text.replace('\x1b', "\\e")
}

/// Whether a move that drew these bytes cost what one from uncut pill to uncut pill may: none of the pane's rows (no whole repaint), and under
/// 200 bytes (hover.nix: 0 measured; a redraw of the status lines alone is 1.2 to 1.6 KB) unless the clock's minute turned meanwhile, which
/// draws the status lines again by itself.
fn quiet_move(moved: &[u8], minute_turned: bool) -> Result<(), String> {
    let rows = pane_rows(moved);
    let turned = if minute_turned {
        " (the clock's minute turned meanwhile)"
    } else {
        ""
    };
    if rows > 0 {
        return Err(format!(
            "it drew {rows} rows of the pane in {} bytes{turned}: {}",
            moved.len(),
            shown(moved, 2000)
        ));
    }
    if moved.len() >= 200 && !minute_turned {
        return Err(format!(
            "it drew {} bytes, the status lines again with the minute unchanged: {}",
            moved.len(),
            shown(moved, 2000)
        ));
    }
    if moved.len() >= 200 {
        eprintln!("the move drew {} bytes{turned}: accepted", moved.len());
    }
    Ok(())
}

/// The clock's minute as the bar's server has it.
fn minute(d: &Desk) -> String {
    d.here.ok(&["display-message", "-p", "%H:%M"])
}

/// A move from one uncut pill to the next repaints no screen and draws nothing: in tmux 3.8a any set-option redraws every client whole
/// (hover.nix, why the state is in the environment), and with the hover's state in options each such move was a whole screen to every client.
/// A byte bound alone (under 200) was red at a load of ~30, "a move drew 1635 bytes" (2026-12-26): the hosts line's clock turned a minute
/// inside the window, and tmux drew all the status lines again, 1635 bytes and none of the pane's rows (reproduced by a move made just after a
/// minute turned: the same 1635 bytes, ending in the new time); a whole repaint here is 3394 bytes with the 30 rows. A loaded machine only makes
/// the window longer. So the pane's rows are counted, and the bytes too unless the minute turned between a look at the clock before the
/// window and one after it (quiet_move). Its negatives: a move with the status lines drawn again (the clock taken off, refresh-client -S) is
/// not quiet, and one set -g of an option draws the pane's rows here.
#[test]
fn a_move_from_pill_to_pill_repaints_no_screen() {
    let Some(d) = hover_grid("gridhoverbytes", &HOVER_TABS) else {
        return;
    };
    // a pane with something in it, which a whole repaint draws again; its tab keeps its name (automatic-rename off)
    d.here.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        "seq 1 30 | sed 's/^/a row of the pane that a whole repaint draws again /'; exec sleep 1000",
    ]);
    d.out
        .wait(&SEE, |t| t.contains("a whole repaint draws again 30"));
    d.at_settled("▾ infrast…");
    let path = d.out.root().join("bytes");
    d.out.ok(&[
        "pipe-pane",
        "-o",
        "-t",
        "lab:0",
        &format!("cat >> '{}'", path.display()),
    ]);
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    let client = client.trim().to_owned();
    let (x, y) = d.at("2 bravo");
    rest(&d, (x + 3, y), "2 bravo");
    reached(&d, "bravo");
    // the clock is read before the window's first byte count: a minute that turns after this look is seen by the one after the window
    let before = minute(&d);
    let at_bravo = settled_bytes(&path) as usize;
    let (x, y) = d.at("3 charlie");
    rest(&d, (x + 3, y), "3 charlie");
    reached(&d, "charlie");
    let at_charlie = settled_bytes(&path) as usize;
    let after = minute(&d);
    // the negative: the next move with the status lines drawn again inside its window
    let at_dave_from = settled_bytes(&path) as usize;
    let (x, y) = d.at("4 dave");
    rest(&d, (x + 3, y), "4 dave");
    reached(&d, "dave");
    // refresh-client -S alone drew 0 bytes (measured on 3.8a: it runs the #() jobs again, and only a line that changed is drawn): the clock is
    // taken off the hosts line first, which changes it as a turning minute does (formats.nix right)
    d.here.ok(&["set-environment", "-g", "DANEEL_CLOCK", "0"]);
    d.here.ok(&["refresh-client", "-S", "-t", &client]);
    let at_dave = settled_bytes(&path) as usize;
    d.here.ok(&["set-environment", "-gu", "DANEEL_CLOCK"]);
    let after_dave = minute(&d);
    d.here.ok(&["set-option", "-g", "@daneel_repaint", "1"]);
    // the repaint's rows, all 30 of them, are waited for: a settling that ended before they came saw none (fails red, not silent)
    let all = daneel_lab::until(
        "a whole repaint after the set-option",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let all = std::fs::read(&path).expect("the bytes");
            let rows = pane_rows(all.get(at_dave..).unwrap_or_default());
            if rows >= 30 {
                Ok(all)
            } else {
                Err(format!("{rows} rows"))
            }
        },
    );
    d.here.ok(&["set-option", "-gu", "@daneel_repaint"]);
    let forced = &all[at_dave_from..at_dave];
    assert!(
        forced.len() >= 200,
        "a refresh-client -S drew {} bytes: this test sees no redraw of the status lines",
        forced.len()
    );
    let turned = after != after_dave;
    assert!(
        turned || quiet_move(forced, turned).is_err(),
        "a move with the status lines drawn again passed as quiet"
    );
    if let Err(e) = quiet_move(&all[at_bravo..at_charlie], before != after) {
        panic!("a move from pill to pill is not quiet: {e}");
    }
}

// ---- keys after a drop (nix/tmux/drag.nix, quietSave) ----

/// What a pane reading its input byte by byte has been given, once it is `want`.
fn typed(log: &std::path::Path, want: &[u8]) {
    daneel_lab::until(
        "the keys in the pane's input",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let got = std::fs::read(log).unwrap_or_default();
            (got == want).then_some(()).ok_or(format!("{got:?}"))
        },
    );
}

/// Keys typed right after a drop reach the pane. The stub configuration's saver does not exist: run unguarded, tmux put its failure over the
/// pane in view mode, which took Escape, x and y (in every run before the fix, ui.motion full and reduced alike); guarded, it is said on line 0.
#[test]
fn keys_typed_right_after_a_drop_reach_the_pane() {
    let Some(d) = grid("dropkeys", &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let log = d.here.root().join("keys.log");
    let pane = d
        .here
        .ok(&["display-message", "-p", "-t", ":0", "#{pane_id}"]);
    let pane = pane.trim();
    let record = format!(
        "stty raw -echo; exec dd bs=1 of='{}' 2>/dev/null",
        log.display()
    );
    // the shell tab's pane runs it in place of its shell: no key typed before the drop
    d.here.ok(&["respawn-pane", "-k", "-t", pane, &record]);
    d.runs(pane, "dd");
    // the configuration's own saver again, which fails (grid gives one that succeeds), guarded as the configuration writes it
    d.guarded_saver(None);
    lift(&d, "shell");
    // at the bar's right end a held tab's ghost leaves the hint no room, and the held tab's own name is gone: the caret is what is waited for
    let (x, y) = right_half(&d, "foxtrot");
    d.out
        .press_when("lab:0", "foxtrot", &["-l", &format!("\x1b[<32;{x};{y}M")]);
    d.out.wait(&SEE, |t| t.contains('┃'));
    d.out
        .press_when("lab:0", "┃", &["-l", &format!("\x1b[<0;{x};{y}m")]);
    order(&d, "alpha bravo charlie delta echo foxtrot shell");
    // the saver has failed and said so on line 0, where it took the pane before; Escape alone first: within escape-time an x after it
    // would be M-x. A key takes the message away, and line 0 shows the tabs again.
    d.out.press_when(
        "lab:0",
        "daneel: the save after a move failed (127)",
        &["Escape"],
    );
    typed(&log, b"\x1b");
    d.out.press_when("lab:0", "5 foxtrot", &["-l", "xy"]);
    typed(&log, b"\x1bxy");
    let mode = d
        .here
        .ok(&["display-message", "-p", "-t", pane, "#{pane_in_mode}"]);
    assert_eq!(mode.trim(), "0", "the pane is in a mode after the drop");
}

// ---- the drop menu's items (nix/tmux/drag.nix menuItems): the guarded layout and saver by ##{…} ----

/// echo held over charlie until it arms, then released: the drop menu, where `key` chooses an item. The tabs move, the saver runs once, the
/// pane takes no mode, and a key typed afterwards reaches it. Measured on 3.8a: with one # in the item, tmux expanded the guard's quotes into
/// it before parsing it; the item did nothing and its syntax error went over the pane in view mode.
fn drop_menu_choice(name: &str, key: &str, want: &str) {
    let Some(d) = grid(name, &TABS) else {
        return;
    };
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    // the shell's pane and the held tab's each record what they are given: the item may leave the client on either
    let mut logs = Vec::new();
    for tab in ["shell", "echo"] {
        let log = d.here.root().join(format!("keys-{tab}.log"));
        let pane = d
            .here
            .ok(&["display-message", "-p", "-t", &id(&d, tab), "#{pane_id}"]);
        let pane = pane.trim().to_owned();
        let record = format!(
            "stty raw -echo; exec dd bs=1 of='{}' 2>/dev/null",
            log.display()
        );
        d.here.ok(&["respawn-pane", "-k", "-t", &pane, &record]);
        d.runs(&pane, "dd");
        logs.push((tab, pane, log));
    }
    let before = d.saves();
    lift(&d, "echo");
    let half = right_half(&d, "charlie");
    over(&d, half, "release joins web");
    d.out.wait(&SEE, |t| {
        t.contains("release outside the bar cancels") && !t.contains("release joins")
    });
    release(&d, half, "release outside the bar cancels");
    d.out.press_when("lab:0", "Swap places", &[key]);
    order(&d, want);
    daneel_lab::until(
        "the saver after the item",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let n = d.saves();
            (n > before)
                .then_some(())
                .ok_or(format!("{n} saves, {before} before"))
        },
    );
    d.out.wait(&SEE, |t| !t.contains("Swap places"));
    let now = d.here.ok(&["display-message", "-p", "#{window_name}"]);
    let (_, pane, log) = logs
        .iter()
        .find(|(tab, _, _)| *tab == now.trim())
        .unwrap_or_else(|| panic!("the client is on {now}"));
    let mode = d
        .here
        .ok(&["display-message", "-p", "-t", pane, "#{pane_in_mode}"]);
    assert_eq!(mode.trim(), "0", "the pane is in a mode after the item");
    d.out.press_when("lab:0", "6 foxtrot", &["-l", "x"]);
    typed(log, b"x");
    assert_eq!(d.saves(), before + 1, "the saver ran more than once");
}

#[test]
fn the_drop_menus_swap_moves_saves_once_and_leaves_the_keys_to_the_pane() {
    drop_menu_choice(
        "menuswap",
        "s",
        "shell alpha bravo echo delta charlie foxtrot",
    );
}

#[test]
fn the_drop_menus_insert_moves_saves_once_and_leaves_the_keys_to_the_pane() {
    drop_menu_choice(
        "menuins",
        "i",
        "shell alpha bravo charlie echo delta foxtrot",
    );
}

// ---- other machines' sessions on the bar (crates/daneel-client/src/remote.rs) ----

/// Seconds since the epoch.
fn unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `n` sessions of host-b pushed as the service pushes them (records, names `rm-01`…, marks), its lease ten minutes ahead.
fn push_remote(d: &Desk, n: usize) {
    let mut records = String::new();
    for i in 0..n {
        records.push_str(&format!("␞{i}␟host-b␟100-200␟{i}␟␟1"));
        let name = format!("rm-{:02}", i + 1);
        d.here
            .ok(&["set-environment", "-gh", &format!("DANEEL_RMT_N{i}"), &name]);
        d.here
            .ok(&["set-environment", "-gh", &format!("DANEEL_RMT_M{i}"), "  "]);
    }
    d.here.ok(&[
        "set-environment",
        "-gh",
        "DANEEL_UNTIL",
        &(unix() + 600).to_string(),
    ]);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_RMT", &records]);
}

/// A notch of the wheel there, once `seen` is on the screen (the bar of a lease says no READY).
fn notch(d: &Desk, (x, y): (usize, usize), down: bool, seen: &str) {
    let button = if down { 65 } else { 64 };
    d.out
        .press_when("lab:0", seen, &["-l", &format!("\x1b[<{button};{x};{y}M")]);
}

/// Other machines' sessions are layout lines: four shown of nine, the wheel brings the next one in with no program, and the flag of a line
/// of them alone (it walks no window) moves with it. Negative: without the wheel's S values the lines it brings in are blank (red with them
/// taken out of bar.nix's `scrolled`).
#[test]
fn the_wheel_brings_remote_lines() {
    let Some(d) = grid("rmtwheel", &[]) else {
        return;
    };
    push_remote(&d, 30);
    lay_out(&d);
    // 120 columns and the side column of "host-b": four pills a line, the shell's tab on line 0, eight lines of host-b's after it
    let t = d.out.wait(&SEE, |t| {
        t.contains("rm-12") && !t.contains("rm-13") && t.contains("▼5")
    });
    assert!(t.contains("▾ host-b"), "{t}");
    let gr = |k: u8| {
        d.here.ok(&[
            "show-options",
            "-qv",
            "-t",
            "lab",
            &format!("@daneel_gr{k}"),
        ])
    };
    assert_eq!((gr(0).as_str(), gr(1).as_str()), ("", "1"));
    let at = d.at("rm-05");
    notch(&d, at, true, "rm-05");
    d.out.wait(&SEE, |t| {
        t.contains("rm-16") && !t.contains("0 shell") && t.contains("▲1") && t.contains("▼4")
    });
    assert_eq!(gr(0), "1");
    notch(&d, at, false, "rm-16");
    d.out.wait(&SEE, |t| {
        t.contains("0 shell") && !t.contains("rm-13") && !t.contains("▲")
    });
    // empty, as the layout writes it: line 0's job may lay out again after the notch (it was 0 from the wheel, red 1 round of 10)
    assert_eq!(gr(0), "");
}

/// A pill of another machine's session is no place for a dragged tab (the plan's audit, HIGH 1: its range is never the drag's `l`/`r`): the
/// caret goes back to the tab's own place over it, wherever it stood before, and a release there moves nothing, opens nothing, changes no
/// group. Negative: without drag.nix's `o<I>` branch the caret stayed where charlie put it, and the release moved alpha there.
#[test]
fn a_remote_pill_is_inert_in_a_drag() {
    let Some(d) = grid("rmtdrag", &[("alpha", ""), ("bravo", ""), ("charlie", "")]) else {
        return;
    };
    push_remote(&d, 2);
    lay_out(&d);
    let pill = d.at("rm-02");
    let (x, y) = d.at("alpha");
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: a press within 300 ms of the one before is another key, a double click's
    d.out
        .press_when("lab:0", "rm-02", &["-l", &format!("\x1b[<0;{x};{y}M")]);
    d.out.press_when(
        "lab:0",
        "rm-02",
        &["-l", &format!("\x1b[<32;{};{y}M", x + 2)],
    );
    d.here
        .wait(&["display-message", "-p", "#{DND_L}"], |t| t.trim() == "1");
    let p = |k: &str| {
        d.here
            .ok(&["display-message", "-p", &format!("#{{DND_{k}}}")])
    };
    let lifted = p("I");
    // over charlie's right half first: the caret after it
    let (cx, cy) = d.at("charlie");
    d.out.press_when(
        "lab:0",
        "rm-02",
        &["-l", &format!("\x1b[<32;{};{cy}M", cx + 4)],
    );
    d.here.wait(&["display-message", "-p", "#{DND_P}"], |t| {
        t.trim() != lifted
    });
    d.out.press_when(
        "lab:0",
        "rm-02",
        &["-l", &format!("\x1b[<32;{};{}M", pill.0, pill.1)],
    );
    // over the pill the caret is the tab's own place and nothing is aimed at
    d.here.wait(&["display-message", "-p", "#{DND_X}"], |t| {
        t.trim() == (pill.0 - 1).to_string()
    });
    assert_eq!(
        (p("P"), p("T"), p("GT")),
        (lifted, String::new(), String::new())
    );
    d.out.press_when(
        "lab:0",
        "rm-02",
        &["-l", &format!("\x1b[<0;{};{}m", pill.0, pill.1)],
    );
    d.here.wait(&["display-message", "-p", "#{DND_S}"], |t| {
        t.trim().is_empty()
    });
    order(&d, "shell alpha bravo charlie");
    let all = d.here.ok(&[
        "list-windows",
        "-a",
        "-F",
        "#{@daneel_host}|#{@daneel_group}",
    ]);
    assert!(all.lines().all(|l| l == "|"), "{all}");
}

/// Sessions of host-b pushed as the service pushes them, each `(name, group, state)` in that order (a state the marks' word, remote.rs
/// `urgent`, or empty), its lease ten minutes ahead.
fn push_sessions(d: &Desk, sessions: &[(&str, &str, &str)]) {
    let mut records = String::new();
    for (i, (name, group, state)) in sessions.iter().enumerate() {
        records.push_str(&format!("␞{i}␟host-b␟100-200␟{i}␟{group}␟1"));
        d.here
            .ok(&["set-environment", "-gh", &format!("DANEEL_RMT_N{i}"), name]);
        d.here
            .ok(&["set-environment", "-gh", &format!("DANEEL_RMT_M{i}"), "  "]);
        if !state.is_empty() {
            d.here
                .ok(&["set-environment", "-gh", &format!("DANEEL_RMT_U{i}"), state]);
        }
    }
    d.here.ok(&[
        "set-environment",
        "-gh",
        "DANEEL_UNTIL",
        &(unix() + 600).to_string(),
    ]);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_RMT", &records]);
}

/// The geometry's entries of other machines' pills, `(line, column)`: those past every window's id (bar_layout.rs: the highest, plus one,
/// plus the record's I), in I's order; and the entry of a window by its id.
fn far_cells(d: &Desk) -> (Vec<(usize, usize)>, String) {
    let geometry = d.here.ok(&["show-options", "-v", "@daneel_ggeom"]);
    let windows = d.here.ok(&["list-windows", "-F", "#{s/@//:window_id}"]);
    let highest: u32 = windows
        .lines()
        .filter_map(|w| w.trim().parse().ok())
        .max()
        .expect("a window");
    let far = geometry
        .split(' ')
        .skip(1)
        .filter_map(|p| {
            let f: Vec<&str> = p.trim_start_matches('@').split(':').collect();
            let id: u32 = f[0].parse().ok()?;
            (id > highest).then(|| (f[1].parse().expect("line"), f[2].parse().expect("column")))
        })
        .collect();
    (far, geometry)
}

/// The cell (counted from 0) where the geometry's entry `(line, column)` begins, on the screen as captured at 120 x 40, and that row.
fn cell_of(d: &Desk, (line, col): (usize, usize)) -> (usize, usize) {
    let seen = d.out.ok(&["capture-pane", "-p", "-N", "-t", "lab:0"]);
    let first = seen
        .lines()
        .position(|l| l.contains("0 shell"))
        .expect("the first line");
    (col, first + line)
}

/// Where the bar has its picture, another machine's pill of a group is in it as that group's tab beside it is: in the geometry with an id
/// past every window's, its cells leaving it their paper and ends, and in the frame its middle, its contour and its round end's corner the
/// same as the tab's, unlike the bare line after it. Negative: with picture.rs `shapes` given no remote pill (NO_FAR in bar_layout.rs) the
/// frame has the line's block there and this test fails on the middle (red, measured once).
#[test]
fn a_remote_pill_is_in_the_picture_with_its_groups_contour() {
    if !draws_pictures() {
        return;
    }
    let Some(d) = grid("rmtpicture", &[("alpha", "api")]) else {
        return;
    };
    picture(&d);
    push_sessions(&d, &[("rm-api", "api", "")]);
    lay_out(&d);
    d.out
        .wait(&SEE, |t| t.contains("rm-api") && t.contains("1 alpha"));
    let (far, geometry) = far_cells(&d);
    assert_eq!(far.len(), 1, "{geometry}");
    let alpha = id(&d, "alpha");
    let mine = geometry
        .split(' ')
        .find_map(|p| p.strip_prefix(&format!("{alpha}:")))
        .expect("alpha's entry");
    let f: Vec<usize> = mine
        .split(':')
        .map(|v| v.parse().expect("a number"))
        .collect();
    let (tab, pill) = (cell_of(&d, (f[0], f[1])), cell_of(&d, far[0]));
    assert_eq!(tab.1, pill.1, "on api's line: {geometry}");
    // the cells leave the paper and the ends to the picture, as a tab's do (its name's: the machine chip has a paper of its own, as a view tab's)
    assert_eq!(
        painted(&d, &[(pill.0 + 1, pill.1 + 1), (pill.0 + 13, pill.1 + 1)]),
        [false, false]
    );
    let status: usize = d
        .here
        .ok(&["show-options", "-v", "status"])
        .trim()
        .parse()
        .expect("lines");
    daneel_lab::until(
        "the remote pill is the tab's look in the picture",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            let f = frame(&d);
            let (cw, ch) = (f.width / 120, f.height / status);
            let top = (pill.1 - (40 - status)) * ch;
            let at = |x: usize, dx: usize, y: usize| f.at(x * cw + dx, top + y);
            // the middle of each, a corner of each round end, and the contour above the middle
            let tab_ = [
                at(tab.0 + 4, cw / 2, ch / 2),
                at(tab.0, 1, 2),
                at(tab.0 + 4, cw / 2, 2),
            ];
            let far_ = [
                at(pill.0 + 12, cw / 2, ch / 2),
                at(pill.0, 1, 2),
                at(pill.0 + 12, cw / 2, 2),
            ];
            let bare = at(118, cw / 2, ch / 2);
            if tab_ == far_ && far_[0] != bare && far_[0] != far_[1] {
                Ok(())
            } else {
                Err(format!(
                    "tab {tab_:?}, remote {far_:?}, the bare line {bare}"
                ))
            }
        },
    );
}

/// In the lab's frame (measured 29 Dec: cells of 16 x 32 px, tmux's own pixel size for a pane no client of a terminal sizes; the rows
/// asked for follow from bar.rs for any cell size), as daneel-picture's unit tests have it on their own sizes: two groups on lines
/// one under the other stand 4 px apart, each contour 2 px in from its cells (api's last row of contour, 4 rows of the bar's paper, web's
/// first); a group the scroll cut at the top is open there, its tint up to the picture's edge, and its side contour runs to the edge; with
/// `bar.group.border` off neither group has a contour, the tints and the 4 px stay. Negatives: with GAP 2 the rows between were 2; with
/// open_top taken as false the cut group's top rows were the bar's paper and its side had no contour at the edge; with the border drawn whatever the setting the contour stayed.
#[test]
fn groups_stand_four_pixels_apart_and_a_cut_one_is_open_at_its_edge_in_the_frame() {
    if !draws_pictures() {
        return;
    }
    // one column: shell, foxtrot, api's two, web's three; four lines shown, so the scroll's end leaves api's first line out
    let tabs = [
        ("alpha", "api"),
        ("bravo", "api"),
        ("charlie", "web"),
        ("delta", "web"),
        ("echo", "web"),
        ("foxtrot", ""),
    ];
    let Some(d) = grid("gridgap", &tabs) else {
        return;
    };
    d.size(50, 30);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_CELL_MIN", "40"]);
    picture(&d);
    d.out.wait(&SEE, |t| t.contains("0 shell"));
    let (x, y) = d.at("0 shell");
    for _ in 0..3 {
        d.wheel(x, y, false);
    }
    d.out.wait(&SEE, |t| {
        t.contains("2 bravo") && !t.contains("alpha") && t.contains("5 echo")
    });
    let colours = d.here.ok(&["show-options", "-gv", "@daneel_pic"]);
    let colours: Vec<&str> = colours.split_whitespace().collect();
    let slot = |tab: &str| -> usize {
        option(&d, tab, "@daneel_gslot")
            .trim()
            .parse()
            .expect("a slot")
    };
    let (api, web) = (slot("alpha"), slot("charlie"));
    // @daneel_pic: status, pill, ground, current, the eight groups' colours, their eight tints, …
    let (paper, api_line, web_line) = (colours[0], colours[3 + api], colours[3 + web]);
    let (api_tint, web_tint) = (colours[11 + api], colours[11 + web]);
    let status: usize = d
        .here
        .ok(&["show-options", "-v", "status"])
        .trim()
        .parse()
        .expect("lines");
    let charlie = d.at("3 charlie").1;
    // looked at until the frame sent is the one of this layout
    let looks = |border: bool| {
        daneel_lab::until(
            if border {
                "the frame has the groups' contours"
            } else {
                "the frame has the groups' tints and no contour"
            },
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(50),
            || {
                let f = try_frame(&d).ok_or_else(|| "no frame's file yet".to_owned())?;
                let (cw, ch) = (f.width / 50, f.height / status);
                // where bravo's line ends and charlie's begins, in the picture
                let edge = (charlie - 1 - (30 - status)) * ch;
                // under the group's name, where no pill is: a pill's own inset changes with the border
                let x = 3 * cw + cw / 2;
                let (api_c, web_c) = if border {
                    (api_line, web_line)
                } else {
                    (api_tint, web_tint)
                };
                let want = [
                    api_tint, api_tint, api_c, paper, paper, paper, paper, web_c, web_tint, api_c,
                ];
                let got = [
                    f.at(x, 0),
                    f.at(x, 1),
                    f.at(x, edge - 3),
                    f.at(x, edge - 2),
                    f.at(x, edge - 1),
                    f.at(x, edge),
                    f.at(x, edge + 1),
                    f.at(x, edge + 2),
                    f.at(x, edge + 3),
                    f.at(2, 0),
                ];
                if got == want.map(str::to_owned) {
                    Ok(())
                } else {
                    Err(format!("{got:?} for {want:?}"))
                }
            },
        );
    };
    looks(true);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_GROUP_BORDER", "0"]);
    lay_out(&d);
    looks(false);
}

/// Resting on a cut remote name shows it whole over the pill after it, and the pill after that stays where it was; off the bar, as before;
/// on an uncut one nothing. Negative: without hover.nix's remote key (`onRemote` taken out of `key`) the name stays cut (red, measured once).
#[test]
fn a_cut_remote_name_is_shown_whole_where_the_pointer_rests() {
    let Some(d) = hover_grid("rmthover", &[]) else {
        return;
    };
    let long = "a-remote-session-name-far-longer-than-its-cell";
    push_sessions(
        &d,
        &[
            (long, "", ""),
            ("rm-two", "", ""),
            ("rm-three", "", ""),
            ("rm-four", "", ""),
        ],
    );
    lay_out(&d);
    let pills = |t: &str| {
        t.lines()
            .filter(|l| l.contains("rm-") || l.contains("a-remote-"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let before = d
        .out
        .wait(&SEE, |t| t.contains("rm-four") && t.contains("a-remote-"));
    assert!(!before.contains(long), "cut: {before}");
    let three = column_of(&before, "rm-three");
    let (x, y) = d.at("a-remote-");
    rest(&d, (x + 3, y), "a-remote-");
    let shown = d.out.wait(&SEE, |t| t.contains(long));
    assert!(
        !shown.contains("rm-two"),
        "the next pill is under it:\n{shown}"
    );
    assert_eq!(column_of(&shown, "rm-three"), three, "{shown}");
    assert_eq!(
        column_of(&shown, "rm-four"),
        column_of(&before, "rm-four"),
        "{shown}"
    );
    // a pane: as it was
    rest(&d, (5, 5), long);
    d.out.wait(&SEE, |t| pills(t) == pills(&before));
    // an uncut one: nothing, once the move has reached the server
    let (x, y) = d.at("rm-three");
    rest(&d, (x + 3, y), "rm-three");
    d.here
        .wait(&["display-message", "-p", "#{DANEEL_HV_AT}"], |v| {
            v.trim().contains(":o2:")
        });
    assert_eq!(hover_var(&d, "T"), "");
    assert_eq!(pills(&d.out.ok(&SEE)), pills(&before));
}

/// A tab's hover and a remote pill's cover each other on their line (the audit of B3, LOW 4): resting on the cut name of api's first tab shows
/// it whole over bravo and the remote pill after it, the long remote pill after those staying where it was; resting on that remote pill, the
/// line's last cell, shows its name whole leftwards over the remote pill and bravo, the first tab staying where it was. Negative: with the
/// covered remote pills drawn all the same (remote.rs `hoverable` taken out of the hover text) the first case shows `rm-near` beside the whole
/// name (red, measured once).
#[test]
fn a_tabs_hover_and_a_remote_pills_cover_each_other() {
    let long = format!("{LONG}-and-some-more-yet");
    let Some(d) = hover_grid("rmthovermix", &[(long.as_str(), "api"), ("bravo", "api")]) else {
        return;
    };
    let far = "a-remote-session-name-far-longer-than-its-cell-and-more";
    push_sessions(&d, &[("rm-near", "api", ""), (far, "api", "")]);
    lay_out(&d);
    let before = d.out.wait(&SEE, |t| {
        t.contains("rm-near") && t.contains("a-remote-") && t.contains("2 bravo")
    });
    let row = |t: &str, text: &str| {
        t.lines()
            .position(|l| l.contains(text))
            .unwrap_or_else(|| panic!("{text:?} is not on the screen:\n{t}"))
    };
    assert!(
        row(&before, "a-name-that") == row(&before, "a-remote-")
            && row(&before, "rm-near") == row(&before, "2 bravo"),
        "the four on one line:\n{before}"
    );
    let (tab, remote) = (
        column_of(&before, "a-name-that"),
        column_of(&before, "a-remote-"),
    );
    let (x, y) = d.at("a-name-that");
    rest(&d, (x + 3, y), "a-name-that");
    let shown = d.out.wait(&SEE, |t| t.contains(long.as_str()));
    assert!(
        !shown.contains("2 bravo") && !shown.contains("rm-near"),
        "under the tab's name:\n{shown}"
    );
    assert_eq!(column_of(&shown, "a-remote-"), remote, "{shown}");
    rest(&d, (5, 5), &long);
    d.out
        .wait(&SEE, |t| t.contains("rm-near") && t.contains("2 bravo"));
    let (x, y) = d.at("a-remote-");
    rest(&d, (x + 3, y), "a-remote-");
    let shown = d.out.wait(&SEE, |t| t.contains(far));
    assert!(
        !shown.contains("2 bravo") && !shown.contains("rm-near"),
        "under the remote name:\n{shown}"
    );
    assert_eq!(column_of(&shown, "a-name-that"), tab, "{shown}");
    rest(&d, (5, 5), far);
    d.out
        .wait(&SEE, |t| t.contains("rm-near") && t.contains("2 bravo"));
}

/// The names `abcdefg#` and `##` take their cells' columns as any other (the audit of B3, MEDIUM 2: `p/` counts a `#` doubled by q/h twice):
/// each remote pill begins where the geometry says, the ones after them too. Negative: with B1's pad (remote.rs `hashes` 0) the pill after
/// `abcdefg#` begins a column early, those after `##` three (red, measured once: all three were told).
#[test]
fn remote_names_with_hashes_keep_their_columns() {
    let Some(d) = grid("rmthash", &[]) else {
        return;
    };
    push_sessions(
        &d,
        &[
            ("abcdefg#", "", ""),
            ("##", "", ""),
            ("plain", "", ""),
            ("last", "", ""),
        ],
    );
    lay_out(&d);
    d.out
        .wait(&SEE, |t| t.contains("abcdefg#") && t.contains("last"));
    daneel_lab::until(
        "every remote pill begins at its geometry's column",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let (far, geometry) = far_cells(&d);
            let seen = d.out.ok(&["capture-pane", "-p", "-N", "-t", "lab:0"]);
            let rows: Vec<Vec<char>> = seen.lines().map(|l| l.chars().collect()).collect();
            let bad: Vec<(usize, usize)> = far
                .iter()
                .map(|&entry| cell_of(&d, entry))
                // its left end there and its blank before it (the machine chip's own end is the column after it: a pill one column early
                // would show that one there)
                .filter(|&(x, y)| {
                    let at = |c: usize| rows.get(y).and_then(|r| r.get(c)).copied();
                    at(x) != Some('\u{e0b6}') || at(x - 1) != Some(' ')
                })
                .collect();
            if far.len() == 4 && bad.is_empty() {
                Ok(())
            } else {
                Err(format!(
                    "not at their columns: {bad:?} of {geometry}\n{seen}"
                ))
            }
        },
    );
}

/// What a test reads of a pill's cells: the ink of its left end, its paper, the ground of the blank before it.
type Cells = (u32, u32, u32);

/// A remote pill of a group draws in that group's colour as its tab does: bar.pill.style border, its end in the ink of alpha's end; fill, its
/// paper alpha's; on the group's tinted line the blank before it the line's tint; one of no group as before. Negative: with the slot not
/// looked up (remote.rs `Look::of` plain) the border case fails (red, measured once).
#[test]
fn a_grouped_remote_pill_draws_in_its_groups_colour() {
    let Some(d) = grid("rmtgroup", &[("alpha", "api")]) else {
        return;
    };
    let alpha = id(&d, "alpha");
    let style = |s: &str| {
        d.here
            .ok(&["set-environment", "-gh", "DANEEL_PILL_STYLE", s]);
    };
    style("border");
    push_sessions(&d, &[("rm-api", "api", ""), ("rm-none", "", "")]);
    lay_out(&d);
    d.out
        .wait(&SEE, |t| t.contains("rm-api") && t.contains("rm-none"));
    // (the end's ink, the paper `paper` cells in, the blank before it) of the cell that begins at a geometry entry: a remote pill's paper
    // after its machine chip (remote.rs: its end, the chip's 11 columns)
    let looks = |entry: (usize, usize), paper: usize| {
        let seen = d.out.ok(&["capture-pane", "-p", "-e", "-N", "-t", "lab:0"]);
        let rows = daneel_lab::parse_capture(&seen, 120, 40);
        let (x, y) = cell_of(&d, entry);
        let row = &rows[y];
        (
            row[x].style.fg,
            row[x + paper].style.bg,
            row[x - 1].style.bg,
        )
    };
    let tab_entry = |d: &Desk| {
        let (_, geometry) = far_cells(d);
        let mine = geometry
            .split(' ')
            .find_map(|p| p.strip_prefix(&format!("{alpha}:")))
            .expect("alpha's entry")
            .to_owned();
        let f: Vec<usize> = mine
            .split(':')
            .map(|v| v.parse().expect("a number"))
            .collect();
        (f[0], f[1])
    };
    let check = |what: &str, pick: &dyn Fn(Cells, Cells, Cells) -> bool| {
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(100),
            || {
                let (far, _) = far_cells(&d);
                let (tab, api, none) = (
                    looks(tab_entry(&d), 3),
                    looks(far[0], 12),
                    looks(far[1], 12),
                );
                if pick(tab, api, none) {
                    Ok(())
                } else {
                    Err(format!("alpha {tab:?}, rm-api {api:?}, rm-none {none:?}"))
                }
            },
        );
    };
    check(
        "border: the ends in the group's colour, the blank on its tint",
        &|tab, api, none| api.0 == tab.0 && api.0 != none.0 && api.2 == tab.2 && api.2 != none.2,
    );
    style("fill");
    lay_out(&d);
    check(
        "fill: the paper in the group's colour",
        &|tab, api, none| api.1 == tab.1 && api.1 != none.1,
    );
}

/// The mark of the lines under the ones shown takes its colour from the most urgent session there, another machine's too: an ask on a remote
/// line out of sight makes ▼ the asks' colour, and with the ask gone it is dim again, with no layout between (a state is a variable the mark
/// reads). Negative: without DANEEL_RMT_UB read in bar.nix's markColour ▼ stays dim (red, measured once).
#[test]
fn a_scrolled_mark_takes_its_colour_from_a_hidden_remote_ask() {
    let Some(d) = grid("rmtmarks", &[]) else {
        return;
    };
    push_remote(&d, 30);
    lay_out(&d);
    d.out
        .wait(&SEE, |t| t.contains("rm-12") && t.contains("▼5"));
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    let mark = || {
        let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
        let rows = daneel_lab::parse_capture(&seen, 120, 40);
        rows.iter()
            .find_map(|row| row.iter().find(|c| c.ch == '▼').map(|c| c.style.fg))
    };
    let shows = |what: &str, want: u32| {
        // a variable alone redraws nothing
        d.here.ok(&["refresh-client", "-S", "-t", client.trim()]);
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(100),
            || match mark() {
                Some(got) if got == want => Ok(()),
                got => Err(format!("▼ in {got:?}, want {want}")),
            },
        );
    };
    let (asks, dim) = (
        ink_of(daneel_core::theme::ASKS),
        ink_of(daneel_core::theme::DIM),
    );
    shows("▼ dim with nothing urgent", dim);
    // rm-26 is on the eighth line of host-b's, out of sight
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_RMT_U25", "_ask_"]);
    shows("▼ in the asks' colour", asks);
    d.here.ok(&["set-environment", "-gu", "DANEEL_RMT_U25"]);
    shows("▼ dim again", dim);
}

/// A desk on the lab's host `here`, whose tmux the service pushes into (tmux.push), with host-a and host-b over the lab's ssh, each a
/// session of an agent: host-a's `logs`, host-b's `dbx`. The desk is a host of the lab and not a server of its own: the lab's tmux refuses
/// any server outside its root, and what the desk runs (the layout, `bar open`, a view) reads the lab's configuration and reaches its ssh.
/// `None` without the gate's set-up (the bar's configuration, sshd).
struct Far {
    lab: lab::Lab,
    out: daneel_lab::Server,
}

impl Far {
    fn here(&self, args: &[&str]) -> String {
        self.lab.h.tmux("here", args)
    }

    /// `at`, once two reads 250 ms apart agree: right before a press on a pill that the bar may still be laying out. After the machines
    /// setting took a pill away the bar drew a passing layout first (the pill's neighbour still on the upper line) and moved it a line down
    /// after; a click on the first place reached no binding (an experiment of 30 rounds on two busy CPUs, 28 Dec: 7 such misses, `daneel menu`
    /// never ran; every click that reached it drew its menu, worst 420 ms).
    fn steady_at(&self, text: &str) -> (usize, usize) {
        daneel_lab::until(
            "two reads of the same place",
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(0),
            || {
                let one = self.at(text);
                std::thread::sleep(std::time::Duration::from_millis(250)); // sleep: a second read after a layout's time, to see it stand
                let two = self.at(text);
                if one == two {
                    Ok(one)
                } else {
                    Err(format!("{one:?} then {two:?}"))
                }
            },
        )
    }

    /// Where `text` starts on the screen, 1-based, once it is there.
    fn at(&self, text: &str) -> (usize, usize) {
        let seen = screen_once(&self.out, |t| t.contains(text));
        let found = seen
            .lines()
            .enumerate()
            .find_map(|(y, l)| l.find(text).map(|b| (l[..b].chars().count(), y)));
        let (x, y) = found.expect("just seen");
        (x + 1, y + 1)
    }

    /// A click as a hand makes it (desk.rs click_at), once `seen` is on the screen.
    fn press_at(&self, (x, y): (usize, usize), seen: &str) {
        std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: a press within 300 ms of the one before is another key, a double click's
        let to = |keys: String| self.out.press_when("lab:0", seen, &["-l", &keys]);
        to(format!("\x1b[<35;{x};{y}M"));
        to(format!("\x1b[<0;{x};{y}M"));
        std::thread::sleep(std::time::Duration::from_millis(80)); // sleep: a button is held for about that long
        to(format!("\x1b[<32;{0};{y}M\x1b[<0;{0};{y}m", x + 1));
    }

    /// A tmux command of the desk, until its output satisfies `pred`: the service's first poll goes over ssh, slower than `wait`'s 5 s on a
    /// loaded machine.
    fn until(&self, args: &[&str], pred: impl Fn(&str) -> bool) -> String {
        daneel_lab::until(
            &format!("{args:?}"),
            std::time::Duration::from_secs(20),
            std::time::Duration::from_millis(20),
            || {
                let got = self.here(args);
                if pred(&got) { Ok(got) } else { Err(got) }
            },
        )
    }

    /// The I the service gave host-b's session, once its record is there.
    fn remote_id(&self) -> String {
        let rmt = self.until(&["display-message", "-p", "#{DANEEL_RMT}"], |t| {
            t.contains("␟host-b␟")
        });
        let record = rmt
            .split('␞')
            .find(|r| r.contains("␟host-b␟"))
            .expect("host-b's record");
        record.split('␟').next().expect("its I").to_owned()
    }

    /// A right click as a hand makes it, once `seen` is on the screen: its menu opens at the release (bar.nix rightRelease).
    fn right_at(&self, (x, y): (usize, usize), seen: &str) {
        std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: a press within 300 ms of the one before is another key, a double click's
        let to = |keys: String| self.out.press_when("lab:0", seen, &["-l", &keys]);
        to(format!("\x1b[<35;{x};{y}M"));
        to(format!("\x1b[<2;{x};{y}M"));
        std::thread::sleep(std::time::Duration::from_millis(80)); // sleep: a button is held for about that long
        to(format!("\x1b[<2;{x};{y}m"));
    }

    /// A Ctrl+click (select.nix), once `seen` is on the screen.
    fn ctrl_at(&self, (x, y): (usize, usize), seen: &str) {
        std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: a press within 300 ms of the one before is another key, a double click's
        let to = |keys: String| self.out.press_when("lab:0", seen, &["-l", &keys]);
        to(format!("\x1b[<35;{x};{y}M"));
        to(format!("\x1b[<16;{x};{y}M\x1b[<16;{x};{y}m"));
    }

    /// The stand-in of the agent's `group` call (daneel-cli far_stand_in.rs) for every daneel the desk's server runs from now: its answers
    /// `script` (`HOST WORD` lines), and the file of the calls it got, which is returned.
    fn stand_in(&self, script: &str) -> std::path::PathBuf {
        let file = self.lab.h.path("far");
        std::fs::write(&file, script).expect("write");
        let file = file.to_str().expect("UTF-8").to_owned();
        self.here(&["set-environment", "-g", "DANEEL_TESTKIT_FAR", &file]);
        std::path::PathBuf::from(format!("{file}.calls"))
    }

    /// A tab of this machine named `name` in the group `group`, once the bar draws the group's name.
    fn group_tab(&self, name: &str, group: &str) {
        self.here(&["new-window", "-d", "-t", "main:", "-n", name, "/bin/sh"]);
        let id = self.here(&[
            "display-message",
            "-p",
            "-t",
            &format!("main:{name}"),
            "#{window_id}",
        ]);
        #[allow(
            clippy::disallowed_methods,
            reason = "a command of the lab's daneel that ends at once: one tmux call"
        )]
        let out = self
            .lab
            .daneel(&["group", "set", group, id.trim()])
            .output()
            .expect("daneel");
        assert!(out.status.success(), "{out:?}");
        screen_once(&self.out, |t| t.contains(&format!("▾ {group}")));
    }

    /// A press there and nothing more, once `seen` is on the screen.
    fn press_only(&self, (x, y): (usize, usize), seen: &str) {
        std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: a press within 300 ms of the one before is another key, a double click's
        let to = |keys: String| self.out.press_when("lab:0", seen, &["-l", &keys]);
        to(format!("\x1b[<35;{x};{y}M"));
        to(format!("\x1b[<0;{x};{y}M"));
    }

    /// The release of a press there, with no motion between.
    fn release_at(&self, (x, y): (usize, usize), seen: &str) {
        self.out
            .press_when("lab:0", seen, &["-l", &format!("\x1b[<0;{x};{y}m")]);
    }

    /// A drag as a hand makes it from `from` to `to`, past the lift's two cells, once `seen` is on the screen.
    fn drag(&self, (x, y): (usize, usize), (tx, ty): (usize, usize), seen: &str) {
        self.press_only((x, y), seen);
        // the press took: a tab's (DND_S) or a remote pill's (DND_R)
        let held = daneel_lab::until(
            &format!("the press at {x},{y} on {seen:?} holds it"),
            std::time::Duration::from_secs(20),
            std::time::Duration::from_millis(20),
            || {
                let got = self.here(&["display-message", "-p", "#{DND_R}#{DND_S}"]);
                if got.trim().is_empty() {
                    let env = self.here(&["show-environment", "-gh"]);
                    let env: Vec<&str> = env
                        .lines()
                        .filter(|l| l.starts_with("DND_") || l.starts_with("DANEEL_SEL"))
                        .collect();
                    let keys = self.here(&["list-clients", "-F", "#{client_key_table}"]);
                    Err(format!("{env:?} table {keys:?}\n{}", self.out.ok(&SEE)))
                } else {
                    Ok(got)
                }
            },
        );
        std::thread::sleep(std::time::Duration::from_millis(80)); // sleep: a button is held for about that long
        let to = |keys: String| self.out.press_when("lab:0", seen, &["-l", &keys]);
        to(format!("\x1b[<32;{};{y}M", x + 3));
        to(format!("\x1b[<32;{tx};{ty}M"));
        to(format!("\x1b[<0;{tx};{ty}m"));
        self.until(&["display-message", "-p", "#{DND_R}#{DND_S}"], |t| {
            t != held
        });
    }

    /// The calls the stand-in got, once there are `n`.
    fn calls(&self, file: &std::path::Path, n: usize) -> Vec<String> {
        let seen: std::cell::RefCell<Vec<String>> = std::cell::RefCell::default();
        daneel_lab::until(
            "the stand-in's calls",
            std::time::Duration::from_secs(20),
            std::time::Duration::from_millis(20),
            || {
                let got: Vec<String> = std::fs::read_to_string(file)
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect();
                if got.len() >= n {
                    Ok(got)
                } else {
                    let toast = self.here(&["display-message", "-p", "#{DANEEL_TOAST}"]);
                    if !toast.trim().is_empty() && !seen.borrow().contains(&toast) {
                        seen.borrow_mut().push(toast);
                    }
                    Err(format!(
                        "{got:?} toasts {:?}\n{}",
                        seen.borrow(),
                        self.out.ok(&SEE)
                    ))
                }
            },
        )
    }

    /// A toast that says `text`, once the service pushes it (DANEEL_TOAST: what each client shows; the end of a hosts line full of chips may
    /// leave it no room on the screen).
    fn toast(&self, text: &str) {
        let seen: std::cell::RefCell<Vec<String>> = std::cell::RefCell::default();
        daneel_lab::until(
            &format!("a toast {text:?}"),
            std::time::Duration::from_secs(20),
            std::time::Duration::from_millis(20),
            || {
                let got = self.here(&["display-message", "-p", "#{DANEEL_TOAST}"]);
                if got.contains(text) {
                    return Ok(());
                }
                if !got.trim().is_empty() && !seen.borrow().contains(&got) {
                    seen.borrow_mut().push(got.clone());
                }
                // what there is, for the failure: the drag's variables, the toasts', the screen
                let env = self.here(&["show-environment", "-gh"]);
                let env: Vec<&str> = env
                    .lines()
                    .filter(|l| {
                        l.starts_with("DND_")
                            || l.starts_with("DANEEL_TOAST")
                            || l.starts_with("DANEEL_SEL")
                    })
                    .collect();
                // only the reveal's first frames of it seen (`Out of their group` of `Out of their groups: 1 tab`): what this cannot tell
                // is whether the product failed or a busy machine's tmux took the last frame too late (a push waits 1 s, a toast lives 1.5 s);
                // the late write of an earlier frame over the last one was made on purpose and does not happen (bar.rs
                // a_stopped_bar_server_still_ends_with_the_whole_toast)
                let start = text.char_indices().nth(4).map_or(text.len(), |(i, _)| i);
                let partial = seen.borrow().iter().any(|s| s.contains(&text[..start]));
                Err(format!(
                    "{}{:?} {env:?}\n{}",
                    if partial {
                        "only the reveal's first frames came: a busy machine or the product, this cannot tell which; "
                    } else {
                        ""
                    },
                    seen.borrow(),
                    self.out.ok(&SEE)
                ))
            },
        );
    }

    /// The screen, once it shows `text`; a failure says the toast the client has too (an error a menu's item told).
    fn shows(&self, text: &str) -> String {
        daneel_lab::until(
            &format!("the screen with {text:?}"),
            std::time::Duration::from_secs(20),
            std::time::Duration::from_millis(20),
            || {
                let got = self.out.ok(&SEE);
                if got.contains(text) {
                    return Ok(got);
                }
                let toast = self.here(&["display-message", "-p", "#{DANEEL_TOAST}"]);
                Err(format!("toast {toast:?}\n{got}"))
            },
        )
    }

    /// host-b's session's record: its server (`PID-START`) and pane.
    fn far_key(&self) -> (String, String) {
        let rmt = self.until(&["display-message", "-p", "#{DANEEL_RMT}"], |t| {
            t.contains("␟host-b␟")
        });
        let record = rmt
            .split('␞')
            .find(|r| r.contains("␟host-b␟"))
            .expect("host-b's record");
        let f: Vec<&str> = record.split('␟').collect();
        (f[2].to_owned(), f[3].to_owned())
    }

    /// host-b's views open on the desk: `SESSION TARGET` of each.
    fn views(&self) -> Vec<String> {
        let all = self.here(&[
            "list-windows",
            "-a",
            "-F",
            "#{session_name} #{@daneel_host} #{@daneel_target}",
        ]);
        all.lines()
            .filter(|l| l.split(' ').nth(1) == Some("host-b"))
            .map(str::to_owned)
            .collect()
    }
}

fn far(name: &str) -> Option<(Far, lab::Service)> {
    far_agent(name, None)
}

/// `far` with `agent` as host-b's daneel-agent, put there before the service's first hello.
fn far_agent(name: &str, agent: Option<&str>) -> Option<(Far, lab::Service)> {
    let Ok(conf) = std::env::var("DANEEL_TMUX_CONF") else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "DANEEL_TMUX_CONF is not set"
        );
        eprintln!("skipped: DANEEL_TMUX_CONF is not set");
        return None;
    };
    let lab = lab::Lab::with(name, r#"{"interval_ms":500}"#, &["here"], |h| {
        format!(
            r#","tmux":{{"socket":"{}","push":true}},"self":{{"name":"here"}}"#,
            h.path("here/tmux").display()
        )
    })?;
    for (k, v) in lab.daneel(&[]).get_envs() {
        let (k, v) = (k.to_str().expect("UTF-8"), v.and_then(|v| v.to_str()));
        lab.h
            .tmux("here", &["set-environment", "-g", k, v.expect("UTF-8")]);
    }
    desk::bar_on(&|a| lab.h.tmux("here", a), &conf);
    lab.h
        .tmux("here", &["set-option", "-g", "automatic-rename", "off"]);
    lab.h
        .tmux("here", &["rename-window", "-t", "main:0", "shell"]);
    lab.h.tmux(
        "here",
        &["respawn-pane", "-k", "-t", "main:0", "exec /bin/sh"],
    );
    for (host, window) in [("host-a", "logs"), ("host-b", "dbx")] {
        lab.h.tmux(host, &["rename-window", "-t", "main:0", window]);
        lab.set_state(host, "working");
    }
    let out = daneel_lab::Server::start(&format!("{name}o"));
    out.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "40"]);
    let attach = format!(
        "exec env -u TMUX tmux -u -S '{}' attach -t main",
        lab.h.path("here/tmux").display()
    );
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    out.wait(&SEE, |t| t.contains(READY));
    if let Some(agent) = agent {
        lab.h.install_agent("host-b", agent);
    }
    let svc = lab.service();
    Some((Far { lab, out }, svc))
}

/// The screen, once it satisfies `pred` (the first poll goes over ssh: 20 s).
fn screen_once(out: &daneel_lab::Server, pred: impl Fn(&str) -> bool) -> String {
    daneel_lab::until(
        "the screen",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(20),
        || {
            let got = out.ok(&SEE);
            if pred(&got) { Ok(got) } else { Err(got) }
        },
    )
}

/// A session of host-b, read by the service over the lab's ssh, is a pill on this machine's bar, in its machine's block after this machine's
/// tab; a click on it opens its view (own::join) and the pill gives way to the view's tab in this session. In another session the pill
/// stays, and a click there goes to the view: one view, no second. B1's press is changed on purpose (plans' B4, M4): the view opens at the
/// release that ends no drag, not at the press, so that a remote pill can be dragged; the press alone opens nothing (drag.nix remotePress).
/// Negative: with `bar open` refusing every record (`find` taking every machine for one not in the configuration) nothing opened and the
/// wait for the view was red; with bar.nix's press chain running openClick on `o<I>` as B1 did, the view was there before the release.
#[test]
fn another_machines_session_is_a_pill_that_opens_its_view() {
    let Some((d, _svc)) = far("rmtopen") else {
        return;
    };
    let id = d.remote_id();
    let pill = format!("|o{id}]");
    let t = screen_once(&d.out, |t| t.contains("dbx") && t.contains("logs"));
    let line = t.lines().find(|l| l.contains("dbx")).unwrap_or_default();
    assert!(line.contains("host-b"), "{t}");
    assert!(d.views().is_empty());
    let at = d.at("dbx");
    // the press holds the pill (DND_R) and opens nothing; its release opens
    d.press_only(at, "dbx");
    d.until(&["display-message", "-p", "#{DND_R}"], |t| {
        t.trim() == format!("o{id}")
    });
    std::thread::sleep(std::time::Duration::from_millis(500)); // sleep: what a press would have opened (an ssh call) has had its time
    assert!(d.views().is_empty(), "opened at the press: {:?}", d.views());
    d.release_at(at, "dbx");
    let v = d.until(
        &[
            "list-windows",
            "-a",
            "-F",
            "#{session_name} #{@daneel_host}",
        ],
        |t| t.lines().any(|l| l == "main host-b"),
    );
    assert_eq!(d.views().len(), 1, "{v}");
    // the pill gives way in this session: the view's tab is there
    d.until(&["show-environment", "-h", "-t", "main"], |t| {
        !t.contains(&pill)
    });
    // another session keeps it, and a press there goes to the view
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    d.here(&["new-session", "-d", "-s", "two", "/bin/sh"]);
    d.here(&["switch-client", "-c", client.trim(), "-t", "two"]);
    d.until(&["show-environment", "-h", "-t", "two"], |t| {
        t.contains(&pill)
    });
    let at = d.at("dbx");
    d.press_at(at, "dbx");
    d.until(
        &["list-clients", "-F", "#{session_name} #{@daneel_host}"],
        |t| t.trim() == "main host-b",
    );
    assert_eq!(d.views().len(), 1, "a second view: {:?}", d.views());
}

/// The service stopped (SIGTERM, as systemd stops it): its lease ends, and with it the remote pills, drawn and laid out (the plan's audit,
/// MEDIUM 2). Negative: with neither the bar's lease test nor the layout's the pill stayed on the screen (each alone has its own: checks.tmux-bar
/// and bar_layout's `past_the_lease_remote_pills_go`).
#[test]
fn remote_pills_go_with_the_service() {
    let Some((d, mut svc)) = far("rmtstop") else {
        return;
    };
    d.remote_id();
    screen_once(&d.out, |t| t.contains("dbx"));
    let pid = svc.0.id().to_string();
    #[allow(
        clippy::disallowed_methods,
        reason = "kill returns at once: the signal is sent, nothing waited for"
    )]
    let killed = std::process::Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .expect("kill");
    assert!(killed.success());
    daneel_lab::until(
        "the service ends on SIGTERM",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || match svc.0.try_wait() {
            Ok(Some(_)) => Ok(()),
            other => Err(format!("{other:?}")),
        },
    );
    screen_once(&d.out, |t| !t.contains("dbx"));
    d.until(&["show-environment", "-h", "-t", "main"], |t| {
        !t.contains("DANEEL_RMT_X")
    });
}

/// A menu of the bar is drawn on the screen: its rounded top border.
fn menu_open(t: &str) -> bool {
    t.contains('╭')
}

/// A right click on another machine's pill opens that session's menu (plans' remote pills, B2): titled machine first, `host-b · main:0 dbx`,
/// with its items; never the bar's own menu any more (the audit of B1, NIT 3). An I that is no pill's (gone since the click) is said and exits
/// pane_gone, never usage. Negative (red-first): before the `o` branch in bar.nix rightRelease the same click opened the bar's own menu
/// (`Command palette`), and the wait for the title was red.
#[test]
fn a_right_click_on_a_remote_pill_opens_its_menu() {
    let Some((d, _svc)) = far("rmtmenu") else {
        return;
    };
    let id = d.remote_id();
    // its record comes from the service's rows: its session and window are known by then
    screen_once(&d.out, |t| t.contains("dbx") && t.contains("logs"));
    // what the right click runs, run here: it opens the menu on that client
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    #[allow(
        clippy::disallowed_methods,
        reason = "a command of the lab's daneel that ends at once: it opens a menu and returns"
    )]
    let out = d
        .lab
        .daneel(&["menu", "remote", &id, "5"])
        .env("DANEEL_CLIENT", client.trim())
        .output()
        .expect("daneel");
    assert!(out.status.success(), "{out:?}");
    screen_once(&d.out, |t| t.contains("Remote sessions on the bar ▸"));
    d.out
        .press_when("lab:0", "Remote sessions on the bar", &["Escape"]);
    screen_once(&d.out, |t| !menu_open(t));
    let at = d.at("dbx");
    d.right_at(at, "dbx");
    let t = screen_once(&d.out, |t| t.contains("Remote sessions on the bar ▸"));
    assert!(t.contains("host-b · main:0 dbx"), "{t}");
    for item in [
        "Open",
        "View only",
        "Peek",
        "Snooze",
        "Host host-b ▸",
        "Hide host-b from this bar",
    ] {
        assert!(t.contains(item), "{item}: {t}");
    }
    assert!(!t.contains("Command palette"), "the bar's own menu: {t}");
    d.out
        .press_when("lab:0", "Remote sessions on the bar", &["Escape"]);
    screen_once(&d.out, |t| !menu_open(t));
    // a stale I: said, pane_gone (1), not usage (2)
    #[allow(
        clippy::disallowed_methods,
        reason = "a command of the lab's daneel that ends at once: tmux answers or not"
    )]
    let out = d
        .lab
        .daneel(&["menu", "remote", "99", "5"])
        .env("DANEEL_CLIENT", client.trim())
        .output()
        .expect("daneel");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("that session is gone"),
        "{out:?}"
    );
}

/// Ctrl+click takes another machine's pill into the selection as a record of its own (`~HOST/SERVER/PANE`), drawn chosen (the chosen paper)
/// and counted on the hosts line; a right click on a chosen tab lists it machine first in the selection's menu, with what is only each
/// tab's own machine's said under the items; host-b's agent here is an older one, without `group` (the service saw it in its hello:
/// `older_agent`), so Put in group ▸ counts it out (plans' B4, L3); on the chosen pill alone, Put in group ▸ is dim with that reason and
/// Close… is host-b's own. Negative: with select.nix's `o` full match taken out of the Ctrl binding (as before B4's local part), the click
/// chose nothing and the wait for the record was red; with the service's `group_verb` not read, Put in group ▸ said `2 of 2`.
#[test]
fn a_chosen_remote_pill_is_in_the_selections_menu() {
    let Some((d, _svc)) = far_agent("rmtsel", Some(&older_agent())) else {
        return;
    };
    // room on the hosts line for `N selected`
    d.out
        .ok(&["resize-window", "-t", "lab:0", "-x", "200", "-y", "40"]);
    d.remote_id();
    screen_once(&d.out, |t| t.contains("dbx") && t.contains("logs"));
    let at = d.at("dbx");
    d.ctrl_at(at, "dbx");
    let sel = d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains("~host-b/")
    });
    assert!(!sel.contains('@'), "no tab: {sel}");
    screen_once(&d.out, |t| t.contains("1 selected"));
    // drawn in the chosen paper (a chosen tab's in cells: @daneel_rpaint's sixth colour)
    let paint = d.here(&["show-options", "-gv", "@daneel_rpaint"]);
    let bright = paint.split(' ').nth(5).expect("the chosen paper");
    let bright = u32::from_str_radix(bright.trim_start_matches('#'), 16).expect("a colour");
    let want = ground_of(bright);
    daneel_lab::until(
        "the pill in the chosen paper",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
            let rows = daneel_lab::parse_capture(&seen, 200, 40);
            let bg = rows.iter().find_map(|row| {
                let text: String = row.iter().map(|c| c.ch).collect();
                let at = text.find("dbx")?;
                Some(row[text[..at].chars().count()].style.bg)
            });
            if bg == Some(want) {
                Ok(())
            } else {
                Err(format!("{bg:?}"))
            }
        },
    );
    // the tab too: a right click on it is the selection's menu, the remote session listed machine first
    let shell = d.at("0 shell");
    d.ctrl_at(shell, "0 shell");
    d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains('@')
    });
    screen_once(&d.out, |t| t.contains("2 selected"));
    d.right_at(d.at("0 shell"), "0 shell");
    let t = screen_once(&d.out, |t| t.contains("End the selection"));
    assert!(t.contains("2 tabs · 2 machines"), "{t}");
    assert!(t.contains("host-b · main:0 dbx"), "{t}");
    assert!(
        t.contains("Export, Restart and side by side: only on each tab's own machine"),
        "{t}"
    );
    assert!(t.contains("Put in group ▸  1 of 2"), "{t}");
    d.out.press_when("lab:0", "End the selection", &["Escape"]);
    screen_once(&d.out, |t| !menu_open(t));
    // the tab out again; on the chosen pill alone, what would run on that machine is dim and says it comes later
    d.ctrl_at(d.at("0 shell"), "0 shell");
    d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        !t.contains('@') && t.contains("~host-b/")
    });
    d.right_at(d.at("dbx"), "dbx");
    let t = screen_once(&d.out, |t| t.contains("End the selection"));
    assert!(t.contains("host-b · main:0 dbx"), "{t}");
    assert!(
        t.contains("Put in group ▸ · host-b's agent is older: update it there"),
        "{t}"
    );
    // the far Close: its one question says what it leaves out, so the item is not dim here
    assert!(t.contains("Close…") && !t.contains("Close… ·"), "{t}");
    assert!(
        !t.contains("Remote sessions on the bar"),
        "the pill's own menu: {t}"
    );
    // End the selection: nothing chosen, the pill in its own paper
    d.out.press_when("lab:0", "End the selection", &["d"]);
    d.until(&["show-environment", "-gh"], |t| !t.contains("DANEEL_SEL="));
}

/// Remote sessions on the bar ▸ (the machines setting): Without host-b writes bar.remote.show = "chosen" and bar.remote.hosts = ["host-a"]
/// into local.toml, as `daneel alias` writes, and the running service takes it at once: host-b's pill goes, host-a's stays. All machines
/// brings it back. Negative: with the service not told (remote_now not called) the pill stayed until a restart and the wait for it to go was
/// red; with local.toml not written the file's assertion was.
#[test]
fn the_machines_setting_from_a_remote_pill() {
    let Some((d, _svc)) = far("rmtbar") else {
        return;
    };
    d.remote_id();
    screen_once(&d.out, |t| t.contains("dbx") && t.contains("logs"));
    d.right_at(d.steady_at("dbx"), "dbx");
    d.out
        .press_when("lab:0", "Remote sessions on the bar ▸", &["b"]);
    d.out.press_when("lab:0", "Without host-b", &["w"]);
    let local = d.lab.h.path("c/daneel/local.toml");
    let file = daneel_lab::until(
        "local.toml",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let f = std::fs::read_to_string(&local).unwrap_or_default();
            if f.contains("chosen") { Ok(f) } else { Err(f) }
        },
    );
    assert!(
        file.contains(r#"show = "chosen""#) && file.contains(r#"hosts = ["host-a"]"#),
        "{file}"
    );
    screen_once(&d.out, |t| !t.contains("dbx") && t.contains("logs"));
    d.right_at(d.steady_at("logs"), "logs");
    d.out
        .press_when("lab:0", "Remote sessions on the bar ▸", &["b"]);
    d.out.press_when("lab:0", "All machines", &["a"]);
    screen_once(&d.out, |t| t.contains("dbx") && t.contains("logs"));
    let file = std::fs::read_to_string(&local).expect("local.toml");
    assert!(file.contains(r#"show = "all""#), "{file}");
}

/// A remote pill dragged onto a group's name goes into that group on its machine (plans' B4): one call of far_group (here its stand-in) with
/// host-b's server, its pane and the group's name, a toast that says it, and no view opened; dragged onto anything else, nothing is asked and
/// the toast says that remote tabs keep their machine's order. Negative: with drag.nix's remoteOr taking every release for an open, the
/// drag opened host-b's view and no call came.
#[test]
fn a_remote_pill_dropped_on_a_groups_name_joins_that_group_there() {
    let Some((d, _svc)) = far("rmtdrop") else {
        return;
    };
    let calls = d.stand_in("");
    let (server, pane) = d.far_key();
    d.shows("dbx");
    d.group_tab("wtab", "web");
    let pill = d.at("dbx");
    let name = d.at("▾ web");
    d.drag(pill, name, "dbx");
    assert_eq!(
        d.calls(&calls, 1),
        [format!("host-b {server} set {pane} web")]
    );
    d.toast("Into web: 1 tab");
    assert!(d.views().is_empty(), "a view: {:?}", d.views());
    // onto a tab of this machine: no call, and the reason
    let shell = d.at("0 shell");
    d.drag(d.at("dbx"), shell, "dbx");
    d.toast("remote tabs keep their machine's order");
    std::thread::sleep(std::time::Duration::from_millis(300)); // sleep: a call it would make has had its time
    assert_eq!(d.calls(&calls, 1).len(), 1);
    assert!(d.views().is_empty(), "a view: {:?}", d.views());
}

/// Put in group ▸ of a remote pill's own menu lists this machine's groups and puts host-b's session into the one chosen, by far_group; where
/// host-b's answer says its tab is gone, the toast says so, machine first. Negative: with the remote pill's menu built without the B4 items,
/// the wait for Put in group ▸ was red.
#[test]
fn put_in_group_from_a_remote_pills_menu() {
    let Some((d, _svc)) = far("rmtput") else {
        return;
    };
    let calls = d.stand_in("");
    let (server, pane) = d.far_key();
    d.shows("dbx");
    d.group_tab("wtab", "web");
    d.right_at(d.at("dbx"), "dbx");
    let t = d.shows("Put in group ▸");
    for item in [
        "Send a message… · sending is not built yet",
        "Export as ▸",
        "Close…",
    ] {
        assert!(t.contains(item), "{item}: {t}");
    }
    d.out.press_when("lab:0", "Put in group ▸", &["p"]);
    d.shows("put host-b · main:0 dbx in");
    d.out
        .press_when("lab:0", "put host-b · main:0 dbx in", &["1"]);
    assert_eq!(
        d.calls(&calls, 1),
        [format!("host-b {server} set {pane} web")]
    );
    d.toast("Into web: 1 tab");
    // host-b's tab gone there: said
    std::fs::write(d.lab.h.path("far"), "host-b gone\n").expect("write");
    d.right_at(d.at("dbx"), "dbx");
    d.out.press_when("lab:0", "Put in group ▸", &["p"]);
    d.out
        .press_when("lab:0", "put host-b · main:0 dbx in", &["1"]);
    d.calls(&calls, 2);
    // cut to the toast's room
    d.toast("Into web: 0 of 1 · on host-b: that tab is go");
}

/// A mixed selection (plans' B4): a chosen tab of this machine dragged onto a group's name moves as a local drop does, into the group, and the
/// selection's remote part is grouped there by far_group; a chosen remote pill dragged there takes the whole selection the same way. One
/// toast says all of it. Negative: without group.rs `far_part`, the first drop made no call and the wait for it was red.
#[test]
fn a_mixed_selection_dropped_on_a_groups_name_takes_both_parts() {
    let Some((d, _svc)) = far("rmtmixed") else {
        return;
    };
    // room on the hosts line for `N selected`
    d.out
        .ok(&["resize-window", "-t", "lab:0", "-x", "200", "-y", "40"]);
    let calls = d.stand_in("");
    let (server, pane) = d.far_key();
    d.shows("dbx");
    d.group_tab("wtab", "web");
    d.ctrl_at(d.at("dbx"), "dbx");
    d.ctrl_at(d.at("0 shell"), "0 shell");
    d.shows("2 selected");
    d.drag(d.at("0 shell"), d.at("▾ web"), "0 shell");
    assert_eq!(
        d.calls(&calls, 1),
        [format!("host-b {server} set {pane} web")]
    );
    let groups = d.here(&[
        "list-windows",
        "-t",
        "main",
        "-F",
        "#{window_name}=#{@daneel_group}",
    ]);
    d.until(
        &[
            "list-windows",
            "-t",
            "main",
            "-F",
            "#{window_name}=#{@daneel_group}",
        ],
        |t| t.contains("shell=web"),
    );
    d.toast("Into web: 2 tabs");
    // the bar laid out again, a line fewer: a press goes by where the pills stand now
    screen_once(&d.out, |t| {
        t.lines()
            .any(|l| l.contains("▾ web") && l.contains("shell"))
            && !t
                .lines()
                .any(|l| l.contains("0 shell") && !l.contains("▾ web"))
    });
    // from the remote pill: the selection's both parts again, by `add`
    d.drag(d.at("dbx"), d.at("▾ web"), "dbx");
    let got = d.calls(&calls, 2);
    assert_eq!(
        got[1],
        format!("host-b {server} set {pane} web"),
        "{got:?} {groups}"
    );
}

/// The repository's agent as an older one: one from before `group`, which has none of the verbs after it in its CAPABILITIES line either.
fn older_agent() -> String {
    let agent = include_str!("../agent/daneel-agent");
    let older = agent.replacen(
        ",paste,put,group,group-if,end-agent,close-moved,unmark-moved,move-works,snapshot6,snapshot7,role,restart-pane,close-tab\n",
        ",paste,put\n",
        1,
    );
    assert_ne!(older, agent, "the agent's CAPABILITIES line moved");
    older
}

/// The repository's agent as one with `group` but from before its check-and-set (`group-if`).
fn agent_without_group_if() -> String {
    let agent = include_str!("../agent/daneel-agent");
    let older = agent.replacen(",group,group-if,", ",group,", 1);
    assert_ne!(older, agent, "the agent's CAPABILITIES line moved");
    older
}

/// host-b's window `main:0` (its session dbx): its group there, none as empty.
fn far_group_there(d: &Far) -> String {
    d.lab
        .h
        .tmux(
            "host-b",
            &["show-options", "-wqv", "-t", "main:0", "@daneel_group"],
        )
        .trim()
        .to_owned()
}

/// host-b's own layout as a file it touches (`@daneel_rows`, which the agent's group runs after a change, as a local change does).
fn far_rows(d: &Far) -> std::path::PathBuf {
    let rows = d.lab.h.path("b-rows");
    d.lab.h.tmux(
        "host-b",
        &[
            "set-option",
            "-g",
            "@daneel_rows",
            &format!("touch '{}'", rows.display()),
        ],
    );
    rows
}

/// The real call (plans' B4), no stand-in: a remote pill dragged onto a group's name puts host-b's window into that group on host-b's own
/// tmux server, by the repository's agent over the lab's sshd and the person's own login, and host-b's own layout runs there; the toast says
/// it was done; Take out of the pill's menu clears it there. Negative: the same with host-b's agent not saying `group` in its CAPABILITIES
/// (an_older_real_agent_is_counted_out_and_nothing_changes_there).
#[test]
fn a_remote_pill_dropped_on_a_group_joins_it_there_by_the_real_agent() {
    let Some((d, _svc)) = far("rmtreal") else {
        return;
    };
    let rows = far_rows(&d);
    d.shows("dbx");
    d.group_tab("wtab", "web");
    assert_eq!(far_group_there(&d), "");
    d.drag(d.at("dbx"), d.at("▾ web"), "dbx");
    d.toast("Into web: 1 tab");
    assert_eq!(far_group_there(&d), "web");
    assert!(d.views().is_empty(), "a view: {:?}", d.views());
    daneel_lab::until(
        "host-b's own layout ran",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            if rows.exists() {
                Ok(())
            } else {
                Err(rows.display().to_string())
            }
        },
    );
    // the service's next poll sees it: the pill's menu offers Take out, which clears it there
    let menu = daneel_lab::until(
        "Take out in the pill's menu",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(20),
        || {
            d.right_at(d.at("dbx"), "dbx");
            let t = d.shows("Put in group ▸");
            if t.contains("Take out of the group") {
                Ok(t)
            } else {
                d.out.press_when("lab:0", "Put in group ▸", &["Escape"]);
                screen_once(&d.out, |t| !menu_open(t));
                Err(t)
            }
        },
    );
    assert!(menu.contains("Take out of the group"), "{menu}");
    d.out.press_when("lab:0", "Take out of the group", &["o"]);
    d.toast("Out of their groups: 1 tab");
    assert_eq!(far_group_there(&d), "");
}

/// Close… of a remote pill, the real call over the lab's sshd and the person's own login: the one question names host-b's session machine
/// first with its state and counts the tabs by machine; its yes, though the client's active pane here runs an agent (the menu's job runs
/// with an empty `$TMUX_PANE`, so the service places it as the person's), closes that window on host-b's own tmux and nothing else there.
/// Negative: with the yes run as the client's pane (`run` for `run_person` in bar_menu.rs and menu.rs) the service refuses it and the
/// window stays (`left: asked from an agent's pane`).
#[test]
fn a_remote_pills_close_closes_its_session_there_by_the_real_agent() {
    let Some((d, _svc)) = far("rmtclose") else {
        return;
    };
    // host-b keeps another tab, so that its session and server stay
    d.lab.h.tmux(
        "host-b",
        &["new-window", "-d", "-t", "main:1", "-n", "keep"],
    );
    d.lab.set_state("here", "idle");
    d.shows("keep");
    d.right_at(d.at("dbx"), "dbx");
    d.out.press_when("lab:0", "Close…", &["X"]);
    d.shows("host-b · main:0 dbx · working");
    d.out.press_when("lab:0", "host-b: 1 tab", &["y"]);
    let left = daneel_lab::until(
        "host-b's dbx closed there",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            let w = d
                .lab
                .h
                .tmux("host-b", &["list-windows", "-a", "-F", "#{window_name}"]);
            if w.lines().any(|l| l == "dbx") {
                Err(w)
            } else {
                Ok(w)
            }
        },
    );
    assert_eq!(left.trim(), "keep");
    // the next poll has it gone from the bar
    screen_once(&d.out, |t| !t.contains("dbx"));
}

/// The far Close leaves what changed since its question and says it (D1): host-b's session idle when asked and working at the yes is left,
/// and the toast names the machine, the tab and what changed, and that asking again shows it. An older agent there (no close-tab in its
/// CAPABILITIES) gives words in the pill's menu, not a guess.
#[test]
fn a_far_close_leaves_what_changed_since_its_question() {
    let Some((d, _svc)) = far("rmtcchg") else {
        return;
    };
    d.lab.h.tmux(
        "host-b",
        &["new-window", "-d", "-t", "main:1", "-n", "keep"],
    );
    d.lab.set_state("host-b", "idle");
    d.shows("keep");
    d.right_at(d.at("dbx"), "dbx");
    d.out.press_when("lab:0", "Close…", &["X"]);
    d.shows("host-b: 1 tab");
    assert!(!d.shows("host-b · main:0 dbx").contains("dbx · working"));
    d.lab.set_state("host-b", "working");
    d.out.press_when("lab:0", "host-b: 1 tab", &["y"]);
    d.toast("host-b main:0 dbx: left, it works now");
    assert!(
        d.lab
            .h
            .tmux("host-b", &["list-windows", "-a", "-F", "#{window_name}"])
            .lines()
            .any(|l| l == "dbx")
    );
}

/// Export as ▸ of a remote pill, the real call (the agent's `history` over the person's own login, as the panel's row exports another
/// machine's): a format writes that session's text into a file of export.dir, said in the toast. Negative: the pill's item dim (as before)
/// leaves the wait for the submenu red.
#[test]
fn a_remote_pills_export_writes_its_file_by_the_real_agent() {
    let Some((d, _svc)) = far("rmtexp") else {
        return;
    };
    d.shows("dbx");
    d.right_at(d.at("dbx"), "dbx");
    d.out.press_when("lab:0", "Export as ▸", &["e"]);
    d.out.press_when("lab:0", "Plain text", &["1"]);
    d.toast("1 exported");
    let found = daneel_lab::until(
        "the file",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(100),
        || {
            let mut hit = None;
            let mut stack = vec![d.lab.h.path("")];
            while let Some(dir) = stack.pop() {
                for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() && !p.is_symlink() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|x| x == "txt")
                        && p.file_name().is_some_and(|n| {
                            let n = n.to_string_lossy();
                            n.contains("host-b") && n.contains("dbx")
                        })
                    {
                        hit = Some(p);
                    }
                }
            }
            hit.ok_or_else(|| "none yet".to_owned())
        },
    );
    assert!(
        std::fs::metadata(&found).is_ok_and(|m| m.is_file()),
        "{found:?}"
    );
}

/// A group's Close… over this machine and host-b (one name on two machines is one group): the question lists both, machine first; its yes
/// closes this machine's tab and, through the agent's group check (`g`), host-b's window of that group; host-b's tab of no group stays.
#[test]
fn a_groups_close_reaches_its_tabs_on_another_machine() {
    let Some((d, _svc)) = far("rmtcgrp") else {
        return;
    };
    d.lab.h.tmux(
        "host-b",
        &["new-window", "-d", "-t", "main:1", "-n", "keep"],
    );
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "web"],
    );
    d.group_tab("wtab", "web");
    d.shows("keep");
    let menu = daneel_lab::until(
        "host-b's dbx in the group's question",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(20),
        || {
            d.right_at(d.at("▾ web"), "web");
            d.out.press_when("lab:0", "Close…", &["X"]);
            let t = d.shows("close ");
            if t.contains("host-b · main:0 dbx") {
                Ok(t)
            } else {
                d.out.press_when("lab:0", "Keep", &["n"]);
                screen_once(&d.out, |t| !menu_open(t));
                Err(t)
            }
        },
    );
    assert!(menu.contains("here: 1 tab · host-b: 1 tab"), "{menu}");
    d.out.press_when("lab:0", "host-b: 1 tab", &["y"]);
    daneel_lab::until(
        "both closed, host-b's other tab left",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            let b = d
                .lab
                .h
                .tmux("host-b", &["list-windows", "-a", "-F", "#{window_name}"]);
            let here = d.here(&["list-windows", "-a", "-F", "#{window_name}"]);
            if b.trim() == "keep" && !here.lines().any(|l| l == "wtab") {
                Ok(())
            } else {
                Err(format!("host-b: {b} here: {here}"))
            }
        },
    );
}

/// The door from an agent's pane (its `@claude` said): `daneel group close NAME` over a group only host-b has opens no question for host-b's
/// tab and says why in words; the window there stays.
#[test]
fn the_door_from_an_agents_pane_leaves_another_machines_tabs_and_says_why() {
    let Some((d, _svc)) = far("rmtcdoor") else {
        return;
    };
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "web"],
    );
    d.lab.set_state("here", "idle");
    d.shows("dbx");
    // the service must have seen this pane's state (an agent's) before the door asks it where the caller is
    d.lab.wait("the service sees here's agent", |v| {
        lab::state(v, "here") == Some("idle")
    });
    let said = d.lab.h.path("door-said");
    let program = d.lab.daneel(&[]).get_program().to_owned();
    // run in that pane by respawning it (its pane options, @claude among them, stay): the door is asked from the agent's pane, no key typed
    let line = format!(
        "'{}' group close web >'{}' 2>&1; exec /bin/sh",
        program.to_str().expect("UTF-8"),
        said.display()
    );
    let text = daneel_lab::until(
        "the door's answer",
        std::time::Duration::from_secs(30),
        std::time::Duration::from_millis(100),
        || {
            let _ = std::fs::remove_file(&said);
            d.here(&["respawn-pane", "-k", "-t", "main:0", &line]);
            let got = daneel_lab::until(
                "its file",
                std::time::Duration::from_secs(15),
                std::time::Duration::from_millis(50),
                || {
                    std::fs::read_to_string(&said)
                        .ok()
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| "not yet".to_owned())
                },
            );
            // until the service has seen the group there
            if got.contains("host-b") {
                Ok(got)
            } else {
                Err(got)
            }
        },
    );
    assert!(text.contains("asked from an agent's pane"), "{text}");
    assert!(
        d.lab
            .h
            .tmux("host-b", &["list-windows", "-a", "-F", "#{window_name}"])
            .lines()
            .any(|l| l == "dbx")
    );
}

/// host-a's, host-b's and this machine's tab in the group web, and host-b's second tab `keep`: what the far cases below start from.
fn far_web(d: &Far) {
    for host in ["host-a", "host-b"] {
        d.lab.h.tmux(
            host,
            &["set-option", "-w", "-t", "main:0", "@daneel_group", "web"],
        );
    }
    d.lab.h.tmux(
        "host-b",
        &["new-window", "-d", "-t", "main:1", "-n", "keep"],
    );
    d.group_tab("wtab", "web");
    d.shows("keep");
}

/// The group web's Close question, once `ready` holds for it: a right click on `▾ web`, again where no menu came (the bar drawn anew between
/// the look and the click moves the pill: 3 rounds in 40 with a view tab active), or where the question is not yet the one waited for.
fn group_question(d: &Far, ready: impl Fn(&str) -> bool) -> String {
    daneel_lab::until(
        "the group's question",
        std::time::Duration::from_secs(40),
        std::time::Duration::from_millis(20),
        || {
            d.right_at(d.at("▾ web"), "web");
            let mut menu = None;
            for _ in 0..40 {
                let t = d.out.ok(&SEE);
                if menu_open(&t) {
                    menu = Some(t);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50)); // sleep: a poll of the screen for the menu, 2 s before the click again
            }
            let Some(t) = menu else {
                return Err("no menu after the click".to_owned());
            };
            if !t.contains("Close…") {
                d.out.press_when("lab:0", "╭", &["Escape"]);
                screen_once(&d.out, |t| !menu_open(t));
                return Err(t);
            }
            d.out.press_when("lab:0", "Close…", &["X"]);
            let t = d.shows("close ");
            if ready(&t) {
                Ok(t)
            } else {
                d.out.press_when("lab:0", "close ", &["Escape"]);
                screen_once(&d.out, |t| !menu_open(t));
                Err(t)
            }
        },
    )
}

/// The group's question, once the service lists both other machines' tabs in it.
fn web_question(d: &Far) -> String {
    group_question(d, |t| {
        t.contains("host-a · main:0 logs") && t.contains("host-b · main:0 dbx")
    })
}

fn windows_of(d: &Far, host: &str) -> String {
    d.lab
        .h
        .tmux(host, &["list-windows", "-a", "-F", "#{window_name}"])
}

/// (a) A machine that cannot be reached at the yes, in a close over two machines: nothing is ended there and the toast says it was not
/// reached; the other machine's tab and this machine's are closed. Negative: with a failed call said as closed (far_close.rs `act`), the
/// toast's wait is red.
#[test]
fn an_unreachable_machine_at_the_yes_ends_nothing_and_the_other_is_done() {
    let Some((d, _svc)) = far("rmtcunr") else {
        return;
    };
    far_web(&d);
    web_question(&d);
    // host-a's ssh goes: its name resolves nowhere now (ssh's own words for a connection never made)
    let cfg = d.lab.h.ssh_config();
    let text = std::fs::read_to_string(&cfg).expect("ssh_config");
    let mut out = String::new();
    let mut in_a = false;
    for l in text.lines() {
        if l.starts_with("Host ") {
            in_a = l.trim() == "Host host-a";
        }
        if in_a && l.trim_start().starts_with("ProxyCommand") {
            out.push_str("  HostName host-a.invalid\n");
        } else {
            out.push_str(l);
            out.push('\n');
        }
    }
    std::fs::write(&cfg, out).expect("write ssh_config");
    d.out.press_when("lab:0", "host-b: 1 tab", &["y"]);
    d.toast("host-a main:0 logs: not closed: not reached");
    daneel_lab::until(
        "host-b's and this machine's closed",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            let (b, here) = (
                windows_of(&d, "host-b"),
                d.here(&["list-windows", "-a", "-F", "#{window_name}"]),
            );
            if b.trim() == "keep" && !here.lines().any(|l| l == "wtab") {
                Ok(())
            } else {
                Err(format!("{b} / {here}"))
            }
        },
    );
    assert!(windows_of(&d, "host-a").lines().any(|l| l == "logs"));
}

/// host-b's agent for close-tab: `after` runs the real one, then the connection ends with no answer (ssh's 255); `before` ends it first.
/// The mode is a file; with none the real agent answers.
fn lost_agent(d: &Far) -> std::path::PathBuf {
    let real = d.lab.h.path("host-b/bin/daneel-agent.real");
    std::fs::write(&real, include_str!("../agent/daneel-agent")).expect("real agent");
    let mode = d.lab.h.path("lost-mode");
    d.lab.h.install_agent(
        "host-b",
        &format!(
            "#!/bin/sh\ncase \"$1\" in close-tab) ;; *) exec sh '{r}' \"$@\" ;; esac\nm=$(cat '{m}' 2>/dev/null)\n[ \"$m\" != before ] || exit 255\n[ \"$m\" = after ] || exec sh '{r}' \"$@\"\nsh '{r}' \"$@\" >/dev/null 2>&1\nexit 255\n",
            r = real.display(),
            m = mode.display()
        ),
    );
    mode
}

/// (b) An answer lost on the way, before the far side acted and after: the toast says "may or may not" each time; before, the tab is still
/// there and asking again (its answer lost after) closes it once; asking once more, answered, closes nothing more: it is gone, the other tab
/// stays.
/// Negative: with a lost connection said as not reached (far_group.rs `failed`), the toast's wait is red.
#[test]
fn an_answer_lost_on_the_way_says_may_or_may_not_and_asking_again_does_no_harm() {
    let Some((d, _svc)) = far("rmtclost") else {
        return;
    };
    d.lab.h.tmux(
        "host-b",
        &["new-window", "-d", "-t", "main:1", "-n", "keep"],
    );
    let mode = lost_agent(&d);
    d.shows("keep");
    let yes = dbx_yes(&d);
    std::fs::write(&mode, "before").expect("mode");
    d.right_at(d.at("dbx"), "dbx");
    d.out.press_when("lab:0", "Close…", &["X"]);
    d.out.press_when("lab:0", "host-b: 1 tab", &["y"]);
    d.toast("host-b main:0 dbx: may or may not");
    assert!(windows_of(&d, "host-b").lines().any(|l| l == "dbx"));
    std::fs::write(&mode, "after").expect("mode");
    screen_once(&d.out, |t| !menu_open(t));
    // the first toast gone first, so that the second wait reads the second close's words (second delta audit)
    d.until(&["display-message", "-p", "#{DANEEL_TOAST}"], |t| {
        !t.contains("may or may not")
    });
    d.right_at(d.at("dbx"), "dbx");
    d.out.press_when("lab:0", "Close…", &["X"]);
    d.out.press_when("lab:0", "host-b: 1 tab", &["y"]);
    d.toast("host-b main:0 dbx: may or may not");
    daneel_lab::until(
        "dbx closed there all the same",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            let b = windows_of(&d, "host-b");
            if b.trim() == "keep" { Ok(()) } else { Err(b) }
        },
    );
    // once more with the same tab, answered: it is gone, nothing else there is closed
    std::fs::write(&mode, "").expect("mode");
    d.here(&["run-shell", "-b", &yes]);
    d.toast("is gone");
    assert_eq!(windows_of(&d, "host-b").trim(), "keep");
}

/// The Close's yes for host-b's `dbx` as the menu runs it: a job of tmux with an empty $TMUX_PANE (the service places a test's own process
/// nowhere), its far token made from the service's listing now.
fn dbx_yes(d: &Far) -> String {
    let (_, v) = d.lab.ls();
    let b = lab::host(&v, "host-b").expect("host-b");
    let s = b.get("server").expect("server");
    let server = format!(
        "{}-{}",
        s.get("pid").and_then(|p| p.as_i64()).expect("pid"),
        s.get("start_time").and_then(|p| p.as_i64()).expect("start")
    );
    let row = b
        .get("panes")
        .and_then(|p| p.as_array())
        .into_iter()
        .flatten()
        .find(|p| p.get("window_name").and_then(|n| n.as_str()) == Some("dbx"))
        .expect("dbx's row");
    let int = |k: &str| row.get(k).and_then(|x| x.as_i64()).expect(k);
    let line = daneel_client::far_close::FarLine {
        host: "host-b".into(),
        label: "host-b".into(),
        server,
        window: u32::try_from(int("window_id")).expect("tab"),
        panes: vec![u32::try_from(int("pane_id")).expect("pane")],
        sessions: vec!["main".into()],
        session: "main".into(),
        index: 0,
        name: "dbx".into(),
        works: true,
        asks: false,
        done: false,
        alone: false,
        said_works: true,
        said_asks: false,
    };
    let token = daneel_client::far_close::token(&line);
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    let client = client.lines().next().expect("a client").to_owned();
    let program = d.lab.daneel(&[]).get_program().to_owned();
    let yes = format!(
        "DANEEL_CLIENT='{client}' TMUX_PANE= '{}' bar-menu close '$0' 1-1 '{token}'",
        program.to_str().expect("UTF-8")
    );
    yes
}

/// (c) Two yeses at once over the real service (two `bar-menu close` with the same far tab, started together): one close; the other is
/// told another Close closes it now; host-b's other tab stays. Negative: with the service's busy check out (service.rs far_close_in), the
/// second's words are not "another Close closes it now".
#[test]
fn two_yeses_at_once_close_a_far_tab_once() {
    let Some((d, _svc)) = far("rmtctwo") else {
        return;
    };
    d.lab.h.tmux(
        "host-b",
        &["new-window", "-d", "-t", "main:1", "-n", "keep"],
    );
    d.shows("keep");
    // both in one command list, so that they start together
    let yes = dbx_yes(&d);
    d.here(&["run-shell", "-b", &yes, ";", "run-shell", "-b", &yes]);
    daneel_lab::until(
        "dbx closed there once, keep left",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            let b = windows_of(&d, "host-b");
            if b.trim() == "keep" { Ok(()) } else { Err(b) }
        },
    );
    d.toast("dbx: left, another Close");
}

/// (d) The second yes, for the session a view tab shows there: a plain Enter as the question opens (nothing is marked: tmux 3.8a marks no
/// line in a menu with the mouse) and Esc end nothing, here or there; its `t` then ends this machine's tab, the view and the session there,
/// in one close-tab call (counted by host-b's agent: not a wait), and host-b's other tab stays. Negative: with the second yes first of the
/// items and the mouse off (close.rs MOUSE, the item order), the Enter closes host-b's session.
#[test]
fn the_views_second_yes_is_never_taken_by_enter_or_esc() {
    let Some((d, _svc)) = far("rmtcview") else {
        return;
    };
    d.lab.h.tmux(
        "host-b",
        &["new-window", "-d", "-t", "main:1", "-n", "keep"],
    );
    let calls = counting_agent(&d);
    d.shows("keep");
    let at = d.at("dbx");
    d.press_only(at, "dbx");
    d.release_at(at, "dbx");
    daneel_lab::until(
        "the view",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            if d.views().is_empty() {
                Err("none".to_owned())
            } else {
                Ok(())
            }
        },
    );
    d.group_tab("wtab", "web");
    let view = d.here(&["list-windows", "-a", "-F", "#{window_id} #{@daneel_host}"]);
    let view = view
        .lines()
        .find(|l| l.ends_with(" host-b"))
        .and_then(|l| l.split(' ').next())
        .expect("the view tab")
        .to_owned();
    d.here(&["set-option", "-w", "-t", &view, "@daneel_group", "web"]);
    for key in ["Enter", "Escape", "t"] {
        let t = group_question(&d, |t| {
            t.contains("and the sessions the views show on host-b")
        });
        assert!(
            t.contains("1 view: Close ends it here, its session there stays"),
            "{t}"
        );
        d.out
            .press_when("lab:0", "and the sessions the views show", &[key]);
        screen_once(&d.out, |t| !menu_open(t));
        if key == "t" {
            break;
        }
        assert!(
            windows_of(&d, "host-b").lines().any(|l| l == "dbx"),
            "{key}"
        );
        assert!(
            d.here(&["list-windows", "-a", "-F", "#{window_name}"])
                .lines()
                .any(|l| l == "wtab"),
            "{key}"
        );
        assert!(!d.views().is_empty(), "{key}");
    }
    daneel_lab::until(
        "dbx, the view and wtab closed, keep left",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            let (b, here) = (
                windows_of(&d, "host-b"),
                d.here(&["list-windows", "-a", "-F", "#{window_name}"]),
            );
            if b.trim() == "keep" && !here.lines().any(|l| l == "wtab") && d.views().is_empty() {
                Ok(())
            } else {
                Err(format!("{b} / {here}"))
            }
        },
    );
    // one call: the `t`'s; an Enter or Esc taken as a yes would have been one before it
    let n = std::fs::read_to_string(&calls).unwrap_or_default();
    assert_eq!(n.lines().count(), 1, "{n}");
}

/// host-b's agent, counting its close-tab calls (a line each in the file it returns) before it runs the real one.
fn counting_agent(d: &Far) -> std::path::PathBuf {
    let real = d.lab.h.path("host-b/bin/daneel-agent.real");
    std::fs::write(&real, include_str!("../agent/daneel-agent")).expect("real agent");
    let calls = d.lab.h.path("close-tab-calls");
    d.lab.h.install_agent(
        "host-b",
        &format!(
            "#!/bin/sh\n[ \"$1\" != close-tab ] || echo \"$*\" >>'{c}'\nexec sh '{r}' \"$@\"\n",
            r = real.display(),
            c = calls.display()
        ),
    );
    calls
}

/// An older agent on host-b (no close-tab): the pill's Close… is dim and says why, and asks nothing.
#[test]
fn an_older_real_agent_is_not_asked_to_close() {
    let Some((d, _svc)) = far_agent("rmtcold", Some(&older_agent())) else {
        return;
    };
    d.shows("dbx");
    d.right_at(d.at("dbx"), "dbx");
    d.shows("Close… · its daneel-agent is of before close-tab");
}

/// The negative of the real call: host-b's agent without `group` in its CAPABILITIES line (an older one) is counted out before any call:
/// the pill's menu says why, a drop onto a group's name says it in the toast, and host-b's window keeps no group and its layout does not run.
/// Negative of this one: with bar_menu/far.rs counted_out blind to the service's can_group, the wait for the menu's reason was red.
#[test]
fn an_older_real_agent_is_counted_out_and_nothing_changes_there() {
    let Some((d, _svc)) = far_agent("rmtold", Some(&older_agent())) else {
        return;
    };
    let rows = far_rows(&d);
    d.shows("dbx");
    d.group_tab("wtab", "web");
    d.right_at(d.at("dbx"), "dbx");
    d.shows("Put in group ▸ · host-b's agent is older: update it there");
    d.out.press_when("lab:0", "Put in group ▸", &["Escape"]);
    // closed before the press: a press while the menu waits out the Escape went to the menu, and the drag held nothing
    screen_once(&d.out, |t| !menu_open(t));
    d.drag(d.at("dbx"), d.at("▾ web"), "dbx");
    d.toast("Into web: 0 of 1 · host-b's agent is old");
    std::thread::sleep(std::time::Duration::from_millis(500)); // sleep: a call it would make has had its time
    assert_eq!(far_group_there(&d), "");
    assert!(!rows.exists(), "host-b's layout ran");
}

/// The panel's selection over other machines' rows (plans' B4, L4), the real calls: Snooze over host-a's asking session and host-b's done one
/// snoozes host-a's in this machine's service, as the row's own `z`, and nothing of host-b's; Mark seen over the same two marks host-b's seen
/// on host-b's own tmux server, by the repository's agent over the lab's sshd and the person's own login (far.rs `seen`, the bar's), and
/// nothing on host-a, which asks. Each is said in the footer as the bar's toast says it, and the menu counts what each reaches.
#[test]
fn the_panels_mark_seen_and_snooze_reach_another_machines_rows() {
    let Some((d, _svc)) = far("pnlfar") else {
        return;
    };
    d.lab.set_state("host-a", "ask");
    d.lab.set_state("host-b", "done");
    let state = |host: &str| {
        d.lab
            .h
            .tmux(host, &["show-options", "-pv", "-t", "main:0", "@claude"])
            .trim()
            .to_owned()
    };
    let program = d.lab.daneel(&[]).get_program().to_owned();
    let popup = format!(
        "display-popup -E -w 110 -h 36 -e DANEEL_CLIENT=#{{client_name}} '{} panel'",
        program.to_str().expect("UTF-8")
    );
    d.here(&["bind-key", "-n", "F12", "run-shell", "-C", &popup]);
    d.shows("dbx");
    d.out.press_when("lab:0", "dbx", &["F12"]);
    // NEED YOU: the ask first, then the done one; C-a takes the section
    d.shows("host-b 0 dbx");
    d.out.press_when("lab:0", "host-a 0 logs", &["Home", "C-a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    d.shows("2 of another machine left out but for Mark seen, Snooze");
    d.out.press_when("lab:0", "Snooze 15 m  1 of 2", &["z"]);
    d.shows("Snoozed 15 m: 1 tab");
    let snoozed = |v: &daneel_json::Value| {
        let mut out = Vec::new();
        for h in v
            .get("hosts")
            .and_then(|h| h.as_array())
            .into_iter()
            .flatten()
        {
            for p in h
                .get("panes")
                .and_then(|p| p.as_array())
                .into_iter()
                .flatten()
            {
                if p.get("snoozed").and_then(|z| z.as_i64()).unwrap_or(0) > 0 {
                    let host = h.get("host").and_then(|n| n.as_str()).unwrap_or("");
                    out.push(host.to_owned());
                }
            }
        }
        out
    };
    d.lab.wait("host-a's snoozed", |v| snoozed(v) == ["host-a"]);
    assert_eq!(state("host-b"), "done");
    // snoozed last: the done one first now
    d.out
        .press_when("lab:0", "Snoozed 15 m: 1 tab", &["Home", "C-a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    d.out.press_when("lab:0", "Mark seen  1 of 2", &["x"]);
    d.shows("Marked seen: 1 tab");
    assert_eq!(state("host-b"), "idle");
    assert_eq!(state("host-a"), "ask");
}

/// The panel's Mark seen over a done tab of this machine and host-b's done session in one selection: the door marks this machine's, host-b's
/// agent host-b's, and the footer counts both in one text. Then the same with host-b's tmux frozen meanwhile: this machine's tab is seen all
/// the same, held back by nothing, and host-b's is said as the bar says a call with no answer in time (far.rs `seen_why`).
#[test]
fn the_panels_mark_seen_over_this_machine_and_a_frozen_one() {
    let Some((d, _svc)) = far("pnlboth") else {
        return;
    };
    // not a shell: a shell under a state is an agent that ended (state.rs judge)
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:",
        "-n",
        "hjob",
        "exec sleep 1000",
    ]);
    let done = || {
        d.here(&["set-option", "-p", "-t", "main:hjob", "@claude", "done"]);
        d.lab.set_state("host-b", "done");
    };
    done();
    let here = || {
        d.here(&["show-options", "-pv", "-t", "main:hjob", "@claude"])
            .trim()
            .to_owned()
    };
    let there = || {
        d.lab
            .h
            .tmux(
                "host-b",
                &["show-options", "-pv", "-t", "main:0", "@claude"],
            )
            .trim()
            .to_owned()
    };
    let program = d.lab.daneel(&[]).get_program().to_owned();
    let popup = format!(
        "display-popup -E -w 110 -h 36 -e DANEEL_CLIENT=#{{client_name}} '{} panel'",
        program.to_str().expect("UTF-8")
    );
    d.here(&["bind-key", "-n", "F12", "run-shell", "-C", &popup]);
    d.shows("dbx");
    d.out.press_when("lab:0", "dbx", &["F12"]);
    let both_done = |t: &str| {
        t.contains("✓ host-b 0 dbx")
            && t.lines()
                .any(|l| l.contains("✓ here") && l.contains("1 hjob"))
    };
    screen_once(&d.out, both_done);
    // the item says what x does when it is pressed: "x   Mark seen  1 of 2" also holds "x   Mark seen", and x then left this machine's tab
    // out once, the menu open over host-b's freeze at a load of 28 ("Marked seen: 0 of 1"). Mark seen reaches this machine's only while the
    // service's last look at it answered and the panel's last read of the service did (choose.rs door_reaches; a failed read makes every
    // host Unknown, model.rs), counted when x is handled. Both rows must still be chosen too: model.rs arrange drops a chosen row that has
    // gone. An item that reaches none draws its why after the label, which this refuses as well
    let seen_all = |t: &str| {
        t.contains("2 selected")
            && t.lines().any(|l| {
                l.split_once("x   Mark seen").is_some_and(|(_, rest)| {
                    rest.split('│').next().is_some_and(|r| r.trim().is_empty())
                })
            })
    };
    d.out.press_when("lab:0", "1 hjob", &["Home", "C-a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    d.out
        .press_where("lab:0", "Mark seen of both", seen_all, &["x"]);
    d.shows("Marked seen: 2 tabs");
    assert_eq!((here(), there()), ("idle".to_owned(), "idle".to_owned()));
    // done again, as the panel shows it, then host-b's tmux stops answering
    done();
    screen_once(&d.out, both_done);
    // both chosen and the menu open while host-b answers, and then it stops: frozen first, the service may call host-b stale before the
    // keys, its row leaves the asks and C-a takes this machine's alone (red in a gate at a load of 28). A stale host keeps its rows, and
    // the selection with them (model.rs arrange)
    d.out.press_when("lab:0", "1 hjob", &["Home", "C-a"]);
    d.out
        .press_when("lab:0", "2 selected · esc ends it", &["."]);
    screen_once(&d.out, seen_all);
    let frozen = d.lab.h.freeze_tmux("host-b");
    d.out
        .press_where("lab:0", "Mark seen of both", seen_all, &["x"]);
    d.shows("Marked seen: 1 of 2 · on host-b: no answer in time");
    assert_eq!(here(), "idle");
    frozen.resume();
}

/// One session, one group on one screen: a view tab here of host-b's session, which host-b has in ops, takes ops as a real group (its
/// colour slot, @daneel_group and the mark ops); given web here, web is its session's group on this whole server: the server's group
/// colours (`@daneel_gauto`) hold web and no ops, which only host-b's word gave. Negatives: with the layout's rule taken out, the view tab had
/// no slot; with the record left to host-b's word, ops stayed beside web.
#[test]
fn a_view_tab_draws_in_its_sessions_group_and_gives_it_its_own() {
    let Some((d, _s)) = far("vgrp") else {
        return;
    };
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "ops"],
    );
    let at = d.lab.h.tmux(
        "host-b",
        &[
            "display-message",
            "-p",
            "-t",
            "main:0",
            "#{pid}-#{start_time}/#{pane_id}",
        ],
    );
    let target = format!("host-b/{}", at.trim().replace('%', ""));
    d.until(&["show-options", "-gqv", "@daneel_gauto"], |t| {
        t.contains(" ops#")
    });
    d.here(&["new-window", "-d", "-t", "main:", "-n", "view-b"]);
    daneel_lab::view_tab(|a| d.here(a), "main:view-b", &target);
    d.until(
        &["show-options", "-wqv", "-t", "main:view-b", "@daneel_gslot"],
        |t| !t.trim().is_empty(),
    );
    // a real group, taken: what every menu, fold and drop and bar.nix's name read
    let option = |o: &str| {
        d.here(&["show-options", "-wqv", "-t", "main:view-b", o])
            .trim()
            .to_owned()
    };
    d.until(
        &["show-options", "-wqv", "-t", "main:view-b", "@daneel_group"],
        |t| t.trim() == "ops",
    );
    assert_eq!(option("@daneel_gtaken"), "ops");
    // a person gives it web (daneel group set, as the menus): its own (the mark is gone: a later set of ops is the person's too, re-audit M1), and the session's only name on this server
    let id = d.here(&["display-message", "-p", "-t", "main:view-b", "#{window_id}"]);
    let id = id.trim().to_owned();
    #[expect(
        clippy::disallowed_methods,
        reason = "a command of the lab's daneel that ends at once: one tmux call"
    )]
    let o = d
        .lab
        .daneel(&["group", "set", "web", &id])
        .output()
        .expect("group set");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(option("@daneel_gtaken"), "");
    d.until(&["show-options", "-gqv", "@daneel_gauto"], |t| {
        t.contains(" web#") && !t.contains("ops")
    });
    // host-b's record still pushed: ops is gone by the rule, not with the lease
    assert!(
        d.here(&["display-message", "-p", "#{DANEEL_RMT}"])
            .contains("␟host-b␟")
    );
    // taken out by a person: none, and nothing taken again, even when host-b's group changes there (ops2 pushed by the service, then a
    // layout after it: host-a's new group zz is the barrier)
    #[expect(
        clippy::disallowed_methods,
        reason = "a command of the lab's daneel that ends at once: one tmux call"
    )]
    let o = d
        .lab
        .daneel(&["group", "clear", &id])
        .output()
        .expect("group clear");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(option("@daneel_gtaken"), "-");
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "ops2"],
    );
    // its machine's word as the service pushes it (ls has it as none now: the view tab here stands over it)
    d.until(&["display-message", "-p", "#{DANEEL_RMT}"], |t| {
        t.contains("␟ops2␟")
    });
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "zz"],
    );
    let kept = d.until(&["show-options", "-gqv", "@daneel_gauto"], |t| {
        t.contains(" zz#")
    });
    assert!(!kept.contains("ops2"), "{kept}");
    assert_eq!(option("@daneel_group"), "");
    // none: a view tab of no group stands in its machine's block, which is no group (its colour is the block's)
    assert_eq!(option("@daneel_gkey"), "#m:host-b");
    // and group ls says so: host-b's tab is the view tab's here, in none, so no group lists it (audit of the re-audit's fixes: ops2 did)
    let (ok, v) = far_door(&d, &["group", "ls"]);
    assert!(ok, "{v}");
    let groups = v
        .get("groups")
        .and_then(|g| g.as_array())
        .unwrap_or_default();
    assert!(
        !groups
            .iter()
            .any(|g| g.get("name").and_then(|n| n.as_str()) == Some("ops2")),
        "{v}"
    );
}

/// host-b's window `main:0` into `group` on host-b, as a person there would put it; then the menu of this machine's group `label` (`▾ web`),
/// once it lists host-b's tab: the service's next poll sees the change there.
fn group_menu_with_host_b(d: &Far, group: &str, label: &str) -> String {
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", group],
    );
    let in_group = format!(r#""group":"{group}""#);
    d.lab
        .wait("the service lists host-b's tab in the group", |v| {
            v.get("hosts")
                .and_then(|h| h.as_array())
                .unwrap_or_default()
                .iter()
                .any(|h| {
                    h.get("host").and_then(|n| n.as_str()) == Some("host-b")
                        && h.to_string().contains(&in_group)
                })
        });
    // the bar lays the remote pill out again after that poll: a click on a place that moved opens nothing, and is made again
    daneel_lab::until(
        "host-b's tab in the group's menu",
        std::time::Duration::from_secs(30),
        std::time::Duration::from_millis(20),
        || {
            d.right_at(d.at(label), label);
            let opened = daneel_lab::try_until(
                "the group's menu",
                std::time::Duration::from_secs(3),
                std::time::Duration::from_millis(20),
                || {
                    let t = d.out.ok(&SEE);
                    if t.contains("Rename…") {
                        Ok(t)
                    } else {
                        Err(t)
                    }
                },
            );
            match opened {
                Ok(t) if t.contains("host-b · 1 tab") => Ok(t),
                Ok(t) => {
                    d.out.press_when("lab:0", "Rename…", &["Escape"]);
                    screen_once(&d.out, |t| !menu_open(t));
                    Err(t)
                }
                Err(t) => Err(t),
            }
        },
    )
}

/// This machine's tabs as `NAME=GROUP`, once `pred` holds.
fn groups_here(d: &Far, pred: impl Fn(&str) -> bool) -> String {
    d.until(
        &[
            "list-windows",
            "-t",
            "main",
            "-F",
            "#{window_name}=#{@daneel_group}",
        ],
        pred,
    )
}

/// One name on two machines is one group (groups.md §2): Rename… on its name's menu renames it here and on host-b, there by the repository's
/// agent over the lab's sshd and the person's own login (far_group's Set over the tabs the service lists in it there); the menu counts host-b's
/// tab and names its machine first; Take out of the group then takes it out on both. Negatives: with `rename_everywhere` calling group.rs's
/// rename alone, host-b kept web and the wait for api there was red; with the menu's Take out back on `out`, host-b kept api.
#[test]
fn a_groups_rename_and_take_out_reach_every_machine_that_has_it() {
    let Some((d, _svc)) = far("grpall") else {
        return;
    };
    d.shows("dbx");
    d.group_tab("wtab", "web");
    let menu = group_menu_with_host_b(&d, "web", "▾ web");
    assert!(menu.contains("web group · 2 tabs"), "{menu}");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "api"]);
    d.out.press_when("lab:0", "› api", &["Enter"]);
    d.toast("Renamed web to api: 2 tabs");
    assert_eq!(far_group_there(&d), "api");
    groups_here(&d, |t| t.contains("wtab=api"));
    let menu = group_menu_with_host_b(&d, "api", "▾ api");
    assert!(menu.contains("api group · 2 tabs"), "{menu}");
    d.out.press_when("lab:0", "Take out of the group", &["o"]);
    d.toast("Out of api: 2 tabs");
    assert_eq!(far_group_there(&d), "");
    groups_here(&d, |t| t.contains("wtab=") && !t.contains("=api"));
}

/// A real agent with `group` but without its check (`group-if`), over the lab's sshd: a rename on every machine counts host-b out before any
/// call (the listing it would go by may be a poll old), says so, and renames here; host-b's tab keeps web. Negative: with counted_out_for
/// blind to can_group_if, host-b was renamed by the unchecked verb and the wait for the words was red.
#[test]
fn a_groups_rename_counts_out_a_real_agent_without_the_check() {
    let Some((d, _svc)) = far_agent("grpoldif", Some(&agent_without_group_if())) else {
        return;
    };
    d.shows("dbx");
    d.group_tab("wtab", "web");
    group_menu_with_host_b(&d, "web", "▾ web");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "api"]);
    d.out.press_when("lab:0", "› api", &["Enter"]);
    groups_here(&d, |t| t.contains("wtab=api"));
    d.toast("Renamed web to api: 1 of 2 · panel");
    missed(
        &d,
        "Renamed web to api: 1 of 2 · host-b's agent is older: update it there",
    );
    assert_eq!(far_group_there(&d), "web");
}

/// Rename… goes by the name its menu was opened on: a member that went to another group while the line was open does not take that group
/// along. Here wtab leaves web for db meanwhile (as another client could move it); the rename reaches web where it still is, host-b, and
/// db stays db. Negative: with rename.rs passing the member and its group read again at the Enter, wtab was api.
#[test]
fn a_groups_rename_goes_by_the_name_its_menu_was_opened_on() {
    let Some((d, _svc)) = far("grpold") else {
        return;
    };
    d.shows("dbx");
    d.group_tab("wtab", "web");
    group_menu_with_host_b(&d, "web", "▾ web");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "api"]);
    d.here(&["set-option", "-w", "-t", "main:wtab", "@daneel_group", "db"]);
    d.out.press_when("lab:0", "› api", &["Enter"]);
    d.toast("Renamed web to api: 1 tab");
    assert_eq!(far_group_there(&d), "api");
    assert!(groups_here(&d, |t| t.contains("wtab=")).contains("wtab=db"));
}

/// The panel's missed list (`daneel panel --missed`, as the counts menu opens it) in a window of its own, once it says `words`: its words
/// in one line. The window is closed after, and the bar is the client's again.
fn missed(d: &Far, words: &str) -> String {
    let panel = format!("'{}' panel --missed", env!("CARGO_BIN_EXE_daneel"));
    d.here(&["new-window", "-t", "main:", "-n", "pnl", &panel]);
    let flat = |t: &str| {
        t.split(|c: char| c.is_whitespace() || c == '│')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    // a panel that starts beside other tests' took more than the lab's 5 s to draw its list (28 Dec: a blank window, the test red only so)
    let t = flat(&daneel_lab::until(
        "the panel's missed list",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(50),
        || {
            let t = d.out.ok(&SEE);
            if flat(&t).contains(words) {
                Ok(t)
            } else {
                Err(t)
            }
        },
    ));
    d.here(&["kill-window", "-t", "main:pnl"]);
    screen_once(&d.out, |t| t.contains("│hosts") && !flat(t).contains(words));
    t
}

/// The same with host-b not reached (the stand-in's `unreached`: ssh refused before anything was asked): here renamed, host-b keeps web,
/// said as not done, machine first, with how to apply it again; then, with a listing older than host-b (its tab gone there since the
/// poll, the stand-in's `gone`), Take out says that tab is gone and offers nothing to apply again. Both calls are check-and-sets (`from` the
/// old group; a tab moved there since: the next test). Negative: with `again_there` giving None for NotReached, the wait for "still web on
/// host-b" was red.
#[test]
fn a_groups_rename_says_a_machine_not_reached_and_a_take_out_a_tab_gone_there() {
    let Some((d, _svc)) = far("grpunr") else {
        return;
    };
    let calls = d.stand_in("host-b unreached\n");
    let (server, pane) = d.far_key();
    d.shows("dbx");
    d.group_tab("wtab", "web");
    group_menu_with_host_b(&d, "web", "▾ web");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "api"]);
    d.out.press_when("lab:0", "› api", &["Enter"]);
    assert_eq!(
        d.calls(&calls, 1),
        [format!("host-b {server} set {pane} api from web")]
    );
    groups_here(&d, |t| t.contains("wtab=api"));
    d.toast("Renamed web to api: 1 of 2 · panel");
    let t = missed(
        &d,
        "still web on host-b: rename web again to apply it there · host-b not reached: nothing was asked",
    );
    assert!(!t.contains("may still be"), "{t}");
    assert_eq!(far_group_there(&d), "web");
    // host-b's tab into api there by hand; the next call finds it gone
    group_menu_with_host_b(&d, "api", "▾ api");
    std::fs::write(d.lab.h.path("far"), "host-b gone\n").expect("write");
    d.out.press_when("lab:0", "Take out of the group", &["o"]);
    assert_eq!(
        d.calls(&calls, 2)[1],
        format!("host-b {server} clear {pane} - from api")
    );
    groups_here(&d, |t| t.contains("wtab=") && !t.contains("=api"));
    d.toast("Out of api: 1 of 2 · panel");
    let t = missed(&d, "Out of api: 1 of 2 · on host-b: that tab is gone");
    assert!(!t.contains("again to apply"), "{t}");
}

/// A rename on every machine checks the old group there: host-b's tab left web since the poll (the stand-in's `moved`, what the agent's
/// group-if answers then), so it is left as it is and said so, with nothing to apply again; then an agent with `group` but not its check
/// (`old-if`) is counted out and never called, here renamed all the same. Negatives: with far.rs's everywhere sending the unchecked call,
/// the stand-in answered ok and the toast said 2 of 2; with Changed said as Gone, the wait for "in another group now" was red.
#[test]
fn a_groups_rename_leaves_a_tab_that_moved_there_and_an_agent_without_the_check() {
    let Some((d, _svc)) = far("grpmoved") else {
        return;
    };
    let calls = d.stand_in("host-b moved\n");
    let (server, pane) = d.far_key();
    d.shows("dbx");
    d.group_tab("wtab", "web");
    group_menu_with_host_b(&d, "web", "▾ web");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "api"]);
    d.out.press_when("lab:0", "› api", &["Enter"]);
    assert_eq!(
        d.calls(&calls, 1),
        [format!("host-b {server} set {pane} api from web")]
    );
    groups_here(&d, |t| t.contains("wtab=api"));
    d.toast("Renamed web to api: 1 of 2 · panel");
    let t = missed(
        &d,
        "Renamed web to api: 1 of 2 · on host-b: that tab is in another group now, left as it is",
    );
    assert!(!t.contains("again to apply"), "{t}");
    // an agent without the check: counted out before any call
    std::fs::write(d.lab.h.path("far"), "host-b old-if\n").expect("write");
    group_menu_with_host_b(&d, "api", "▾ api");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename api group › api", &["-l", "docs"]);
    d.out.press_when("lab:0", "› docs", &["Enter"]);
    groups_here(&d, |t| t.contains("wtab=docs"));
    d.toast("Renamed api to docs: 1 of 2 · panel");
    missed(
        &d,
        "Renamed api to docs: 1 of 2 · host-b's agent is older: update it there",
    );
    assert_eq!(
        d.calls(&calls, 1).len(),
        1,
        "an agent without the check was called"
    );
}

/// The service stopped: the group's Rename… does not rename here alone, which would split it from host-b's without a word; it says why and
/// changes nothing. Negative: with group_there taking no answer for no other machine, wtab was api and the wait for the words was red.
#[test]
fn a_groups_rename_without_the_service_changes_nothing_and_says_why() {
    let Some((d, mut svc)) = far("grpnosvc") else {
        return;
    };
    d.shows("dbx");
    d.group_tab("wtab", "web");
    group_menu_with_host_b(&d, "web", "▾ web");
    d.out.press_when("lab:0", "Rename…", &["Escape"]);
    screen_once(&d.out, |t| !menu_open(t));
    let pid = svc.0.id().to_string();
    #[allow(
        clippy::disallowed_methods,
        reason = "kill returns at once: the signal is sent, nothing waited for"
    )]
    let killed = std::process::Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .expect("kill");
    assert!(killed.success());
    daneel_lab::until(
        "the service ends on SIGTERM",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || match svc.0.try_wait() {
            Ok(Some(_)) => Ok(()),
            other => Err(format!("{other:?}")),
        },
    );
    d.right_at(d.at("▾ web"), "▾ web");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "api"]);
    d.out.press_when("lab:0", "› api", &["Enter"]);
    // without the service the words go to the client's status line, there for display-time only (a poll of the screen missed them in 8 of
    // 20 slow rounds); tmux's message log keeps them
    d.until(&["show-messages"], |t| {
        t.contains("nothing done: the service does not answer")
    });
    groups_here(&d, |t| t.contains("wtab=web"));
    assert_eq!(far_group_there(&d), "web");
}

/// A machine that does not answer meanwhile (host-b's tmux stopped once the new name is typed): here the group is renamed, the hosts line
/// says how many of how many with where the rest is, and the panel's missed list says host-b's part whole, machine first, with how to apply
/// it again, as one where it may or may not be done (no answer in time). Negative: with `again_there` None for all, the wait for "rename
/// web again" in the missed list was red.
#[test]
fn a_groups_rename_says_the_machine_it_did_not_reach_and_how_to_apply_it_again() {
    let Some((d, _svc)) = far("grpfrz") else {
        return;
    };
    d.shows("dbx");
    d.group_tab("wtab", "web");
    group_menu_with_host_b(&d, "web", "▾ web");
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out
        .press_when("lab:0", "rename web group › web", &["-l", "api"]);
    let frozen = Thaw(Some(d.lab.h.freeze_tmux("host-b")));
    d.out.press_when("lab:0", "› api", &["Enter"]);
    groups_here(&d, |t| t.contains("wtab=api"));
    d.toast("Renamed web to api: 1 of 2 · panel");
    let t = missed(
        &d,
        "may still be web on host-b: rename web again to apply it there",
    );
    assert!(t.contains("Renamed web to api: 1 of 2"), "{t}");
    drop(frozen);
    // measured 28 Dec in the lab: still web from its going on to 7 s after (every 100 ms for 1 s, then at 7 s): the call given up at its
    // deadline did not change it later
    std::thread::sleep(std::time::Duration::from_secs(2)); // sleep: what a late change there would have needed
    assert_eq!(far_group_there(&d), "web");
}

/// A stopped server of the lab, resumed however the test ends: the lab's teardown waits on it.
struct Thaw(Option<daneel_lab::Frozen>);

impl Drop for Thaw {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f.resume();
        }
    }
}

/// Whether a renaming of `tab` began (the bar's DANEEL_RENAMING, or the stub's "rename" line).
fn renaming(d: &Desk, log: &std::path::Path, tab: &str) -> bool {
    let echo = id(d, tab);
    let env = d.here.ok(&["show-environment", "-gh"]);
    env.lines().any(|l| l == format!("DANEEL_RENAMING={echo}"))
        || std::fs::read_to_string(log)
            .is_ok_and(|l| l.lines().any(|l| l == format!("rename {echo}")))
}

/// Which is it, when a double click on a chosen tab renames nothing at a load of 25 to 30 (the coordinator's question, 27 Dec): the
/// product (its first press or release holding the second back past tmux's 300 ms) or the test (two writes, the second late). Measured
/// here: the two presses in one write, the server stopped from before that write to 600 ms after it, rename all the same: tmux takes the
/// time of a double click when it handles the presses, and presses that come together are handled together, however slow the server; and
/// two writes 400 ms apart rename nothing. So the test's two writes: under load the second came late (`Desk::double_click` now writes
/// once). The bindings hold no queue either: every run-shell of MouseDown1Status, of @daneel_drag_finish and of DoubleClick1Status is
/// -b or -C (measured on the built configuration).
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "kill -STOP and -CONT of the lab's own server return at once"
)]
fn a_double_click_is_one_however_slow_the_server_and_two_late_writes_are_none() {
    let Some(d) = grid("dropslow", &TABS) else {
        return;
    };
    let log = d.here.root().join("stub.log");
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    let pid = d.here.ok(&["display-message", "-p", "#{pid}"]);
    let signal = |sig: &str| {
        let st = std::process::Command::new("kill")
            .args([sig, pid.trim()])
            .status();
        assert!(st.expect("spawn kill").success());
    };
    // two writes 400 ms apart on echo: no rename
    let (x, y) = d.at_settled("echo");
    let (x, y) = (x + 1, y);
    let click = format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m");
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: what came before is no first click of this one
    d.out.press_when(
        "lab:0",
        READY,
        &["-l", &format!("\x1b[<35;{x};{y}M{click}")],
    );
    std::thread::sleep(std::time::Duration::from_millis(400)); // sleep: past tmux's 300 ms, the time being measured
    d.out.press_when("lab:0", READY, &["-l", &click]);
    std::thread::sleep(std::time::Duration::from_millis(1500)); // sleep: a rename would have begun by now
    assert!(
        !renaming(&d, &log, "echo"),
        "two writes 400 ms apart renamed: the measurement is wrong"
    );
    // one write on foxtrot, a chosen tab as in the red run, while the server is stopped: renamed, and the selection ended
    choose(&d, &["delta", "foxtrot"]);
    let (x, y) = d.at_settled("foxtrot");
    let (x, y) = (x + 1, y);
    let click = format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m");
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: what came before is no first click of this one
    let both = format!("\x1b[<35;{x};{y}M{click}{click}");
    // the server goes on whatever happens below, a failure too: a stopped lab server would outlive the test (audit)
    struct Cont<'a>(&'a str);
    impl Drop for Cont<'_> {
        fn drop(&mut self) {
            let _ = std::process::Command::new("kill")
                .args(["-CONT", self.0])
                .status();
        }
    }
    signal("-STOP");
    let cont = Cont(pid.trim());
    // the outer server is not stopped, and its pane still shows the inner client's last frame
    d.out.press_when("lab:0", READY, &["-l", &both]);
    std::thread::sleep(std::time::Duration::from_millis(600)); // sleep: the server stopped, as a busy machine holds it
    drop(cont);
    d.here.wait(&["show-environment", "-gh"], |_| {
        renaming(&d, &log, "foxtrot")
    });
    assert_eq!(chosen(&d), "");
}

/// A double click whose second press comes 100 ms after the first, as a hand's does: past drag.nix's 48 ms timer (`fourth`), so the first
/// release's end of the selection runs on that timer, not on the second press (`finishNow`), which a one-write double click always takes
/// (audit of the one-write helper). Both presses still in one tmux call, so the 100 ms is tmux's own wait (run-shell -d) and no client round
/// trip under load can push the second past tmux's 300 ms (press_when_then).
#[test]
fn a_double_click_a_hand_makes_ends_the_selection_on_its_timer_and_renames() {
    let Some(d) = grid("droptimer", &TABS) else {
        return;
    };
    let log = d.here.root().join("stub.log");
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    d.out.wait(&SEE, |t| t.contains("foxtrot"));
    choose(&d, &["echo", "foxtrot"]);
    let (x, y) = d.at_settled("echo");
    let (x, y) = (x + 1, y);
    let click = format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m");
    let first = format!("\x1b[<35;{x};{y}M{click}");
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: what came before is no first click of this one
    d.out
        .press_when_then("lab:0", READY, &["-l", &first], "0.1", &["-l", &click]);
    d.here
        .wait(&["show-environment", "-gh"], |_| renaming(&d, &log, "echo"));
    current(&d, "echo");
    assert_eq!(chosen(&d), "");
}

/// What a daneel command of these tests printed: each ends by itself, its calls to other machines within their own deadlines (far.rs
/// SEEN_DEADLINE, 5 s a call).
fn door_output(c: &mut std::process::Command) -> std::process::Output {
    #[allow(
        clippy::disallowed_methods,
        reason = "a door's command ends by itself: every call it makes to another machine has its own deadline"
    )]
    c.output().expect("spawn")
}

/// A door's answer, from the lab's own daneel: whether it exited 0 and its JSON (`data`, or the whole where it failed).
fn far_door(d: &Far, args: &[&str]) -> (bool, daneel_json::Value) {
    far_door_from(d, args, None)
}

/// The same from this machine's tmux client `client`, as the bar's menus run it (DANEEL_CLIENT, inside that server).
fn far_door_from(d: &Far, args: &[&str], client: Option<&str>) -> (bool, daneel_json::Value) {
    let mut c = d.lab.daneel(&["--json"]);
    c.args(args);
    if let Some(client) = client {
        let pid = d.here(&["display-message", "-p", "#{pid}"]);
        let sock = d.lab.h.path("here/tmux");
        c.env("TMUX", format!("{},{},0", sock.display(), pid.trim()))
            .env("DANEEL_CLIENT", client);
    }
    let o = door_output(&mut c);
    let raw = String::from_utf8_lossy(&o.stdout).into_owned();
    let v = daneel_json::parse(raw.trim_end()).expect("JSON");
    let data = v.get("data").cloned().unwrap_or_else(|| v.clone());
    (o.status.success(), data)
}

/// The same door's text (no JSON): what it printed, out and err.
fn far_door_text(d: &Far, args: &[&str]) -> String {
    let o = door_output(&mut d.lab.daneel(args));
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// `MACHINE NAME:how` of each tab of a door's answer (how: done, left, not), this machine's by its tab's name, another's by its window there.
fn far_tabs_said(v: &daneel_json::Value) -> Vec<String> {
    let s = |t: &daneel_json::Value, k: &str| {
        t.get(k)
            .and_then(daneel_json::Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    v.get("tabs")
        .and_then(daneel_json::Value::as_array)
        .into_iter()
        .flatten()
        .chain(
            v.get("elsewhere")
                .and_then(daneel_json::Value::as_array)
                .into_iter()
                .flatten(),
        )
        .map(|t| {
            let how = match (
                t.get("done").and_then(daneel_json::Value::as_bool),
                t.get("left"),
            ) {
                (Some(true), _) => "done",
                (_, Some(_)) => "left",
                _ => "not",
            };
            let name = if t.get("key").is_some() {
                s(t, "named")
            } else {
                s(t, "name")
            };
            format!("{} {name}:{how}", s(t, "machine"))
        })
        .collect()
}

/// A tab of this machine named `name` running no shell (a shell under a state is an agent that ended: state.rs judge), with `state`, put in
/// `group` by the CLI, once the bar says its state.
fn far_job(d: &Far, name: &str, state: &str, group: &str) {
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:",
        "-n",
        name,
        "exec sleep 1000",
    ]);
    let at = format!("main:{name}");
    d.here(&["set-option", "-p", "-t", &at, "@claude", state]);
    let id = d.here(&["display-message", "-p", "-t", &at, "#{window_id}"]);
    let o = door_output(&mut d.lab.daneel(&["group", "set", group, id.trim()]));
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    d.until(
        &["display-message", "-p", "-t", &at, "#{E:@daneel_tab_state}"],
        |t| t.trim() == state,
    );
}

/// host-a's and host-b's windows `main:0` into `group` there, as a person there would put them, once the service lists both in it.
fn far_both_in(d: &Far, group: &str) {
    for host in ["host-a", "host-b"] {
        d.lab.h.tmux(
            host,
            &["set-option", "-w", "-t", "main:0", "@daneel_group", group],
        );
    }
    let in_group = format!(r#""group":"{group}""#);
    d.lab
        .wait("the service lists both machines' tabs in the group", |v| {
            let hosts = v
                .get("hosts")
                .and_then(|h| h.as_array())
                .unwrap_or_default();
            ["host-a", "host-b"].iter().all(|name| {
                hosts.iter().any(|h| {
                    h.get("host").and_then(|n| n.as_str()) == Some(*name)
                        && h.to_string().contains(&in_group)
                })
            })
        });
}

/// The door by a group's name reaches the group's sessions on other machines as this machine's service lists them, each said with its
/// machine: `group seen web` marks this machine's done tab seen and host-b's done session too, on host-b's own tmux by its agent over the
/// lab's sshd (the agent in the tab's second pane: the tab is taken by the pane its act holds for), and leaves host-a's, which asks; `group
/// snooze web` snoozes host-a's in this machine's service and leaves the two that no longer ask; `group export web` exports this machine's tab
/// and leaves both of theirs, said why; by a group that only other machines have, close and side refuse and say why, and nothing is asked.
/// Negatives: with `elsewhere` giving none, host-b stayed done and the answer held this machine's tab alone; with far's Snooze rule taken for
/// Mark seen's, host-a was asked there (its agent did nothing, counted as not done) instead of left; with a tab there always taken by its
/// first listed pane, host-b's was left as nothing done; with that refusal taken out, close asked nothing and exited 0.
#[test]
fn the_door_by_a_groups_name_reaches_its_sessions_on_other_machines() {
    let Some((d, _svc)) = far("doorfar") else {
        return;
    };
    let state = |host: &str| {
        d.lab
            .h
            .tmux(host, &["show-options", "-pv", "-t", "main:0", "@claude"])
            .trim()
            .to_owned()
    };
    d.shows("dbx");
    far_job(&d, "hjob", "done", "web");
    // host-b's agent in its tab's second pane, the active one: its first pane stays working
    d.lab.h.tmux(
        "host-b",
        &["split-window", "-t", "main:0", "exec sleep 1000"],
    );
    d.lab.set_state("host-a", "ask");
    d.lab.set_state("host-b", "done");
    far_both_in(&d, "web");
    let (ok, v) = far_door(&d, &["group", "seen", "web"]);
    assert!(ok, "{v}");
    assert_eq!(
        far_tabs_said(&v),
        [
            "here hjob:done",
            "host-b main:0 dbx:done",
            "host-a main:0 logs:left"
        ],
        "{v}"
    );
    assert_eq!(
        v.get("far_checked").and_then(|b| b.as_bool()),
        Some(true),
        "{v}"
    );
    assert_eq!(state("host-b"), "idle");
    assert_eq!(state("host-a"), "ask");
    // the text names each by its machine first; asked again once the service's poll has host-b seen, nothing is done to mark seen anywhere
    d.lab.wait("host-b seen in the service's listing", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("host-b"))
            .flat_map(|h| {
                h.get("panes")
                    .and_then(|p| p.as_array())
                    .unwrap_or_default()
            })
            .all(|p| p.get("state").and_then(|s| s.as_str()) != Some("done"))
    });
    let text = far_door_text(&d, &["group", "seen", "web"]);
    for line in [
        "host-b main:0 dbx  left: nothing done to mark seen",
        "host-a main:0 logs  left: nothing done to mark seen",
    ] {
        assert!(text.lines().any(|l| l == line), "{line}:\n{text}");
    }
    let (ok, v) = far_door(&d, &["group", "snooze", "web"]);
    assert!(ok, "{v}");
    assert_eq!(
        far_tabs_said(&v),
        [
            "here hjob:left",
            "host-a main:0 logs:done",
            "host-b main:0 dbx:left"
        ],
        "{v}"
    );
    let snoozed = |v: &daneel_json::Value| {
        let mut out = Vec::new();
        for h in v
            .get("hosts")
            .and_then(|h| h.as_array())
            .into_iter()
            .flatten()
        {
            for p in h
                .get("panes")
                .and_then(|p| p.as_array())
                .into_iter()
                .flatten()
            {
                if p.get("snoozed").and_then(|z| z.as_i64()).unwrap_or(0) > 0 {
                    out.push(
                        h.get("host")
                            .and_then(|n| n.as_str())
                            .unwrap_or("")
                            .to_owned(),
                    );
                }
            }
        }
        out
    };
    d.lab.wait("host-a's snoozed", |v| snoozed(v) == ["host-a"]);
    let (ok, v) = far_door(&d, &["group", "export", "web"]);
    assert!(ok, "{v}");
    assert_eq!(
        far_tabs_said(&v),
        [
            "here hjob:done",
            "host-a main:0 logs:left",
            "host-b main:0 dbx:left"
        ],
        "{v}"
    );
    let text = far_door_text(&d, &["group", "export", "web"]);
    assert!(
        text.lines()
            .any(|l| l
                == "host-b main:0 dbx  left: another machine's session: not exported from here"),
        "{text}"
    );
    // a group only other machines have: nothing of it here to close or join
    far_both_in(&d, "away");
    for verb in ["close", "side"] {
        let (ok, v) = far_door(&d, &["group", verb, "away"]);
        assert!(!ok, "{v}");
        assert!(
            v.to_string().contains(&format!(
                "{verb} does not reach another machine's sessions from here, and none of these is this machine's: nothing was done"
            )),
            "{v}"
        );
    }
    assert!(!d.out.ok(&SEE).contains("yes"), "a question opened");
}

/// A view here of host-b's session, put in the group here while host-b's own window is in it there: the door marks that session seen once,
/// by its view's tab, and lists no second row of host-b (`viewed` leaves its key out). Then without the service nothing of other machines is
/// known: this machine's part is done all the same and the answer says the others were not checked; by a name no tab here has, the refusal
/// says it too. Negatives: with `viewed` giving none, host-b's session was a second row (left: nothing done to mark seen); with
/// `checked` always true, the wait for the words was red.
#[test]
fn the_door_counts_a_viewed_session_once_and_says_when_other_machines_are_unchecked() {
    let Some((d, svc)) = far("doorview") else {
        return;
    };
    let at = d.at("dbx");
    d.press_only(at, "dbx");
    d.release_at(at, "dbx");
    let windows = d.until(
        &["list-windows", "-a", "-F", "#{window_id} #{@daneel_host}"],
        |t| t.lines().any(|l| l.ends_with(" host-b")),
    );
    let view = windows
        .lines()
        .find_map(|l| l.strip_suffix(" host-b"))
        .expect("the view's tab")
        .to_owned();
    let o = door_output(&mut d.lab.daneel(&["group", "set", "web", &view]));
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "web"],
    );
    d.lab
        .wait("the service lists host-b's tab in the group", |v| {
            v.get("hosts")
                .and_then(|h| h.as_array())
                .unwrap_or_default()
                .iter()
                .any(|h| {
                    h.get("host").and_then(|n| n.as_str()) == Some("host-b")
                        && h.to_string().contains(r#""group":"web""#)
                })
        });
    // done once the view is open and the client looks at another tab: a done tab being looked at is seen at once; the view's tab follows
    // host-b's state (the service's next poll)
    // the view opens after the release (a run-shell): the client is on it first, then goes to tab 0
    d.until(&["list-clients", "-F", "#{window_id}"], |t| {
        t.trim() == view
    });
    // and its client on host-b attached there (over ssh, later): the view session's hook there marks a done pane seen when that client
    // attaches (bar.rs, shown is seen)
    daneel_lab::until(
        "the view's client on host-b",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(20),
        || {
            let t = d
                .lab
                .h
                .tmux("host-b", &["list-clients", "-F", "#{client_name}"]);
            if t.trim().is_empty() { Err(t) } else { Ok(()) }
        },
    );
    d.here(&["select-window", "-t", "main:0"]);
    d.until(&["list-clients", "-F", "#{window_index}"], |t| {
        t.trim() == "0"
    });
    d.lab.set_state("host-b", "done");
    daneel_lab::until(
        "the view's tab says done",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(20),
        || {
            let t = d.here(&[
                "display-message",
                "-p",
                "-t",
                &view,
                "#{E:@daneel_tab_state}",
            ]);
            if t.trim() == "done" {
                Ok(())
            } else {
                let there = d.lab.h.tmux(
                    "host-b",
                    &["show-options", "-pv", "-t", "main:0", "@claude"],
                );
                Err(format!("{} here, {} on host-b", t.trim(), there.trim()))
            }
        },
    );
    let (ok, v) = far_door(&d, &["group", "seen", "web"]);
    assert!(ok, "{v}");
    let said = far_tabs_said(&v);
    assert_eq!(said.len(), 1, "{v}");
    assert!(
        said[0].starts_with("host-b ") && said[0].ends_with(":done"),
        "{v}"
    );
    assert!(
        v.get("tabs").and_then(|t| t.as_array()).unwrap_or_default()[0]
            .get("key")
            .is_none(),
        "{v}"
    );
    assert_eq!(
        d.lab
            .h
            .tmux(
                "host-b",
                &["show-options", "-pv", "-t", "main:0", "@claude"]
            )
            .trim(),
        "idle"
    );
    // a pane of here split off in the view's tab, active and asking, while host-b's tab asks too: Snooze takes each once, this machine's
    // pane by the tab here (its active pane is no view) and host-b's by the door
    d.here(&["split-window", "-t", &view, "exec sleep 1000"]);
    let split = d.here(&["display-message", "-p", "-t", &view, "#{pane_id}"]);
    let split = split.trim().to_owned();
    d.here(&["set-option", "-p", "-t", &split, "@claude", "ask"]);
    d.lab.set_state("host-b", "ask");
    d.lab.wait("the service lists host-b asking", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("host-b"))
            .any(|h| h.to_string().contains(r#""state":"blocked""#))
    });
    // and this machine's split asking: the service snoozes only a pane its listing has
    let split_id: i64 = split.trim_start_matches('%').parse().expect("a pane id");
    d.lab.wait("the service lists the split here asking", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("here"))
            .flat_map(|h| {
                h.get("panes")
                    .and_then(|p| p.as_array())
                    .unwrap_or_default()
            })
            .any(|p| {
                p.get("pane_id").and_then(|n| n.as_i64()) == Some(split_id)
                    && p.get("state").and_then(|s| s.as_str()) == Some("blocked")
            })
    });
    daneel_lab::until(
        "the view's tab says its split asks",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(20),
        || {
            let t = d.here(&[
                "display-message",
                "-p",
                "-t",
                &view,
                "#{E:@daneel_tab_state}",
            ]);
            if t.trim() == "ask" { Ok(()) } else { Err(t) }
        },
    );
    let (ok, v) = far_door(&d, &["group", "snooze", "web"]);
    assert!(ok, "{v}");
    let snoozed = |v: &daneel_json::Value| -> Vec<String> {
        let mut out = Vec::new();
        for h in v
            .get("hosts")
            .and_then(|h| h.as_array())
            .into_iter()
            .flatten()
        {
            for p in h
                .get("panes")
                .and_then(|p| p.as_array())
                .into_iter()
                .flatten()
            {
                if p.get("snoozed").and_then(|z| z.as_i64()).unwrap_or(0) > 0 {
                    let host = h.get("host").and_then(|n| n.as_str()).unwrap_or("");
                    let pane = p.get("pane_id").and_then(|n| n.as_i64()).unwrap_or(-1);
                    out.push(format!("{host} %{pane}"));
                }
            }
        }
        out.sort();
        out
    };
    let want = vec![format!("here {split}"), "host-b %0".to_owned()];
    let door = v.to_string();
    d.lab.wait(
        &format!("this machine's split and host-b's tab snoozed, the door said {door}"),
        |v| snoozed(v) == want,
    );
    // the split goes: the view's pane is the active one again
    d.here(&["kill-pane", "-t", &split]);
    // the view's pane started again as one of here (a respawn keeps the window's options, which the bar's unview hook clears only when the
    // view's pane is gone): host-b's tab is the door's again, done there and marked seen there
    d.here(&["respawn-pane", "-k", "-t", &view, "exec sleep 1000"]);
    let still = d.here(&["show-options", "-wqv", "-t", &view, "@daneel_target"]);
    assert!(
        !still.trim().is_empty(),
        "the options went with the view: nothing is tested"
    );
    d.lab.set_state("host-b", "done");
    d.lab.wait("the service lists host-b done", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("host-b"))
            .any(|h| h.to_string().contains(r#""state":"done""#))
    });
    let (ok, v) = far_door(&d, &["group", "seen", "web"]);
    assert!(ok, "{v}");
    assert!(
        far_tabs_said(&v).contains(&"host-b main:0 dbx:done".to_owned()),
        "{v}"
    );
    assert_eq!(
        d.lab
            .h
            .tmux(
                "host-b",
                &["show-options", "-pv", "-t", "main:0", "@claude"]
            )
            .trim(),
        "idle"
    );
    // the service ends once the view's tab is seen here too: a done one would be marked again, and its agent says there is nothing to see
    daneel_lab::until(
        "the view's tab no longer done",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(20),
        || {
            let t = d.here(&[
                "display-message",
                "-p",
                "-t",
                &view,
                "#{E:@daneel_tab_state}",
            ]);
            if t.trim() == "done" { Err(t) } else { Ok(()) }
        },
    );
    // the service ends: nothing of other machines is known any more
    drop(svc);
    let text = far_door_text(&d, &["group", "seen", "web"]);
    assert!(
        text.lines()
            .any(|l| l == "no listing from the service: other machines were not checked"),
        "{text}"
    );
    let (ok, v) = far_door(&d, &["group", "seen", "web"]);
    assert!(ok, "{v}");
    assert_eq!(
        v.get("far_checked").and_then(|b| b.as_bool()),
        Some(false),
        "{v}"
    );
    let (ok, v) = far_door(&d, &["group", "seen", "nowhere"]);
    assert!(!ok);
    assert!(
        v.to_string()
            .contains("no tab is in a group \\\"nowhere\\\" here; no listing from the service"),
        "{v}"
    );
}

/// `group seen --select` over a chosen remote pill and a chosen tab of this machine, from the client whose selection it is: both seen, host-b's
/// on its own tmux by its agent, each said with its machine. Negative: with the selection read without its remote part (`chosen`, as before),
/// host-b's session was not in the answer and stayed done.
#[test]
fn the_doors_selection_reaches_a_chosen_remote_pill() {
    let Some((d, _svc)) = far("doorsel") else {
        return;
    };
    // room on the hosts line for `N selected`
    d.out
        .ok(&["resize-window", "-t", "lab:0", "-x", "200", "-y", "40"]);
    d.remote_id();
    far_job(&d, "hjob", "done", "web");
    // a view tab of host-b's dbx in another session of this server (re-audit M3): no chosen tab shows it, so the chosen pill is still host-b's
    // to act on (with every view tab of the server read, the door left it out and said nothing is chosen)
    let at = d.lab.h.tmux(
        "host-b",
        &[
            "display-message",
            "-p",
            "-t",
            "main:0",
            "#{pid}-#{start_time}/#{pane_id}",
        ],
    );
    let target = format!("host-b/{}", at.trim().replace('%', ""));
    d.here(&["new-session", "-d", "-s", "other"]);
    daneel_lab::view_tab(|a| d.here(a), "other:0", &target);
    // chosen before host-b's state changes: the bar lays the remote pills out again after a poll that changed one, and a click on a place
    // that moved takes another pill
    screen_once(&d.out, |t| {
        t.contains("dbx") && t.contains("logs") && t.contains("hjob")
    });
    d.ctrl_at(d.at("dbx"), "dbx");
    d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains("~host-b/")
    });
    d.ctrl_at(d.at("hjob"), "hjob");
    d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains('@') && t.contains("~host-b/")
    });
    d.lab.set_state("host-b", "done");
    d.lab.wait("the service lists host-b done", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("host-b"))
            .any(|h| h.to_string().contains(r#""state":"done""#))
    });
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    let (ok, v) = far_door_from(&d, &["group", "seen", "--select"], Some(client.trim()));
    assert!(ok, "{v}");
    assert_eq!(
        far_tabs_said(&v),
        ["here hjob:done", "host-b main:0 dbx:done"],
        "{v}"
    );
    assert_eq!(
        d.lab
            .h
            .tmux(
                "host-b",
                &["show-options", "-pv", "-t", "main:0", "@claude"]
            )
            .trim(),
        "idle"
    );
}

/// `group set NAME --select` and `group clear --select` move the caller's client's selection as the selection menu's Put in group and Take
/// out do: this machine's tab here, the chosen remote pills on their machines. A machine that does not answer meanwhile (host-b's tmux
/// stopped) holds back nobody: here and host-a are done and host-b is said with its machine and not done (its agent gives the stopped
/// tmux up at its own 4 s, before any change there; measured 29 Dec in the lab, the whole set 4.2 s; no bound here: tests/timed.txt's). The selection stays. Clear takes out what is in a group and leaves host-b's tab, in none, said.
/// Without a client, or with windows given, `--select` is refused. Negatives: with no far part host-a kept its group and the answer had no
/// host-a row; with clear's rule for a tab in no group off, host-b was counted done.
#[test]
fn the_doors_selection_moves_into_a_group_and_out_with_one_machine_stopped() {
    let Some((d, _svc)) = far("doorgrp") else {
        return;
    };
    d.out
        .ok(&["resize-window", "-t", "lab:0", "-x", "200", "-y", "40"]);
    d.remote_id();
    far_job(&d, "hjob", "done", "web");
    screen_once(&d.out, |t| {
        t.contains("dbx") && t.contains("logs") && t.contains("hjob")
    });
    d.ctrl_at(d.at("dbx"), "dbx");
    d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains("~host-b/")
    });
    d.ctrl_at(d.at("logs"), "logs");
    d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains("~host-a/") && t.contains("~host-b/")
    });
    d.ctrl_at(d.at("hjob"), "hjob");
    let sel = d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains('@') && t.contains("~host-a/") && t.contains("~host-b/")
    });
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    // --select is a client's selection, and takes no windows
    let (ok, v) = far_door(&d, &["group", "set", "api", "--select"]);
    assert!(!ok && v.to_string().contains("run it from tmux"), "{v}");
    for args in [
        &["group", "set", "api", "@1", "--select"][..],
        &["group", "clear", "@1", "--select"],
    ] {
        let (ok, v) = far_door_from(&d, args, Some(client.trim()));
        assert!(
            !ok && v.to_string().contains("--select goes with"),
            "{args:?} {v}"
        );
    }
    let group_there = |host: &str| {
        d.lab
            .h
            .tmux(
                host,
                &["show-options", "-wqv", "-t", "main:0", "@daneel_group"],
            )
            .trim()
            .to_owned()
    };
    let frozen = Thaw(Some(d.lab.h.freeze_tmux("host-b")));
    let (ok, v) = far_door_from(
        &d,
        &["group", "set", "api", "--select"],
        Some(client.trim()),
    );
    drop(frozen);
    assert!(ok, "{v}");
    let mut said = far_tabs_said(&v);
    said.sort();
    assert_eq!(
        said,
        [
            "here hjob:done",
            "host-a main:0 logs:done",
            "host-b main:0 dbx:not"
        ],
        "{v}"
    );
    assert_eq!(v.get("verb").and_then(|s| s.as_str()), Some("set"), "{v}");
    assert_eq!(
        v.get("far_checked").and_then(|b| b.as_bool()),
        Some(true),
        "{v}"
    );
    assert_eq!(group_there("host-a"), "api");
    assert_eq!(
        d.here(&["show-options", "-wqv", "-t", "main:hjob", "@daneel_group"])
            .trim(),
        "api"
    );
    assert_eq!(
        d.here(&["display-message", "-p", "#{DANEEL_SEL}"]).trim(),
        sel.trim()
    );
    d.lab.wait("the service lists host-a in api", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("host-a"))
            .any(|h| h.to_string().contains(r#""group":"api""#))
    });
    let (ok, v) = far_door_from(&d, &["group", "clear", "--select"], Some(client.trim()));
    assert!(ok, "{v}");
    let mut said = far_tabs_said(&v);
    said.sort();
    assert_eq!(
        said,
        [
            "here hjob:done",
            "host-a main:0 logs:done",
            "host-b main:0 dbx:left"
        ],
        "{v}"
    );
    assert_eq!(group_there("host-a"), "");
    assert_eq!(group_there("host-b"), "");
    assert_eq!(
        d.here(&["show-options", "-wqv", "-t", "main:hjob", "@daneel_group"])
            .trim(),
        ""
    );
}

/// `daneel private @W`, as the tab menu's Private sends it from a client, says in its toast whose pane it marked, its machine's label first
/// and whole (a toast keeps 44 columns, toast.rs): in a view tab of host-b's session (its alias bee) host-b's pane, and with a pane of here
/// split off and active there, this machine's. Negatives: without the machine in the toast, both said the same words; the machine by its
/// name, host-b was said where its alias is.
#[test]
fn a_tabs_private_toast_names_the_machine_of_the_pane_it_marked() {
    let Some((d, _svc)) = far("privtoast") else {
        return;
    };
    let (server, pane) = d.far_key();
    let o = door_output(&mut d.lab.daneel(&["alias", "host-b", "bee"]));
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:",
        "-n",
        "vtab",
        "exec sleep 1000",
    ]);
    daneel_lab::view_tab(
        |a| d.here(a),
        "main:vtab",
        &format!("host-b/{server}/{pane}"),
    );
    let id = d.here(&["display-message", "-p", "-t", "main:vtab", "#{window_id}"]);
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    // the tab menu's own way: from the client, with no pane of its own (bar.nix: TMUX_PANE=)
    let private = || {
        let (ok, v) = far_door_from(&d, &["private", id.trim(), "on"], Some(client.trim()));
        assert!(ok, "{v}");
        v
    };
    let v = private();
    assert_eq!(
        v.get("host").and_then(|h| h.as_str()),
        Some("host-b"),
        "{v}"
    );
    d.toast("bee · private · not for the reviewer");
    let split = d.here(&[
        "split-window",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "main:vtab",
        "exec sleep 1000",
    ]);
    // the mark is the service's: a pane it has not listed yet is refused, as one that is gone
    let split: i64 = split
        .trim()
        .trim_start_matches('%')
        .parse()
        .expect("a pane id");
    d.lab.wait("the service lists the split here", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("here"))
            .flat_map(|h| {
                h.get("panes")
                    .and_then(|p| p.as_array())
                    .unwrap_or_default()
            })
            .any(|p| p.get("pane_id").and_then(|n| n.as_i64()) == Some(split))
    });
    let v = private();
    assert_eq!(v.get("host").and_then(|h| h.as_str()), Some("here"), "{v}");
    d.toast("here · private · not for the reviewer");
}

/// `daneel private @W` for a tab that is gone says so in a toast to the client that asked, as the tab menu's item sends its output nowhere.
/// Negative: with the tab read before the toast's path, as before, nothing was said.
#[test]
fn a_tabs_private_says_when_its_tab_is_gone() {
    let Some((d, _svc)) = far("privgone") else {
        return;
    };
    // a toast goes on the hosts line once the service runs and has listed this client (else tell falls back to tmux's own message, which
    // DANEEL_TOAST does not hold): both once it has drawn the other machines' pills here
    screen_once(&d.out, |t| t.contains("dbx") && t.contains("logs"));
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    let (ok, v) = far_door_from(&d, &["private", "@99999", "on"], Some(client.trim()));
    assert!(!ok, "{v}");
    // the command line's answer as before: a usage error
    assert_eq!(
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(|c| c.as_str()),
        Some("usage"),
        "{v}"
    );
    d.toast("that window is gone");
}

/// A tab's own items by its id take what the tab shows (own.rs tab_pane): in a view tab of host-b's session whose active pane is a pane of
/// here split off in it, `daneel export @W` exports that pane, and the tab menu (prefix u) offers Snooze for it though host-b's pane is
/// snoozed; with the view's pane active again, the export is host-b's pane and the menu offers Unsnooze. Negatives: with the window's target
/// taken whichever pane is active, the split's export was host-b's pane; with this machine's pane taken always, the view's export lacked
/// host-b's words; with the menu's label by the raw target (bar.nix snz by @daneel_host, not by the view), the split's menu said Unsnooze.
#[test]
fn a_view_tabs_own_items_take_the_pane_it_shows() {
    let Some((d, _svc)) = far("tabshown") else {
        return;
    };
    let (server, pane) = d.far_key();
    // host-b's pane, with words of its own (respawned: the same pane, the same key)
    d.lab.h.tmux(
        "host-b",
        &[
            "respawn-pane",
            "-k",
            "-t",
            "main:0",
            "printf 'words-of-the-pane-there\\n'; exec sleep 1000",
        ],
    );
    daneel_lab::until(
        "host-b's pane says its words",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(50),
        || {
            let t = d
                .lab
                .h
                .tmux("host-b", &["capture-pane", "-p", "-t", "main:0"]);
            if t.contains("words-of-the-pane-there") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:",
        "-n",
        "vtab",
        "exec sleep 1000",
    ]);
    daneel_lab::view_tab(
        |a| d.here(a),
        "main:vtab",
        &format!("host-b/{server}/{pane}"),
    );
    let id = d.here(&["display-message", "-p", "-t", "main:vtab", "#{window_id}"]);
    let id = id.trim();
    // split off in the view's tab, and active there
    d.here(&[
        "split-window",
        "-t",
        "main:vtab",
        "printf 'words-of-the-split-here\\n'; exec sleep 1000",
    ]);
    d.until(&["capture-pane", "-p", "-t", "main:vtab"], |t| {
        t.contains("words-of-the-split-here")
    });
    let exported = |what: &str| {
        let o = door_output(&mut d.lab.daneel(&["export", id, "--out", "-"]));
        assert!(
            o.status.success(),
            "{what}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let split = exported("the split");
    assert!(
        split.contains("words-of-the-split-here") && !split.contains("words-of-the-pane-there"),
        "{split}"
    );
    d.here(&["select-pane", "-t", "main:vtab.0"]);
    let there = exported("the view");
    assert!(
        there.contains("words-of-the-pane-there") && !there.contains("words-of-the-split-here"),
        "{there}"
    );
    // host-b's pane asks and is snoozed; the split here asks too
    d.lab.set_state("host-b", "ask");
    d.lab.wait("the service lists host-b asking", |v| {
        v.get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default()
            .iter()
            .filter(|h| h.get("host").and_then(|n| n.as_str()) == Some("host-b"))
            .any(|h| h.to_string().contains(r#""state":"blocked""#))
    });
    let o = door_output(
        &mut d
            .lab
            .daneel(&["snooze", "host-b", &server, &pane.to_string()]),
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    d.until(&["show-environment", "-gh", "DANEEL_SNOOZED"], |t| {
        t.contains("host-b/")
    });
    d.here(&["set-option", "-p", "-t", "main:vtab.1", "@claude", "ask"]);
    d.here(&["select-window", "-t", "main:vtab"]);
    d.here(&["select-pane", "-t", "main:vtab.1"]);
    let menu = |want: &str, not: &str| {
        d.out
            .press_when("lab:0", "words-of-the-split-here", &["C-b", "u"]);
        d.out.wait(&SEE, |t| t.contains(want) && !t.contains(not));
        d.out.press_when("lab:0", want, &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains(want));
    };
    menu("Snooze 15 m", "Unsnooze");
    d.here(&["select-pane", "-t", "main:vtab.0"]);
    menu("Unsnooze", "Snooze 15 m");
}

/// `group set NAME --select` over a selection of one machine that does not answer (host-b's tmux stopped) does nothing and says so: the
/// exit is an error of that kind, as the door's other verbs end where nothing was done. Always host_timeout: the agent's own 4 s kill and the
/// client's 5 s deadline both map to it, and ssh's ConnectTimeout (10 s) is past the deadline (audit, from the code). Without the service's listing, `group clear
/// --select` still asks host-b's machine (far_group goes there itself), and says it did so without knowing the groups there
/// (`far_checked` false). Negatives: with the error exit taken out, the set exited 0 with nothing done; with the no-listing words those of
/// the door's other verbs, the answer said the machines were not checked.
#[test]
fn the_doors_selection_on_a_stopped_machine_fails_and_without_the_service_still_asks_it() {
    let Some((d, svc)) = far("doorgrp2") else {
        return;
    };
    d.out
        .ok(&["resize-window", "-t", "lab:0", "-x", "200", "-y", "40"]);
    d.remote_id();
    screen_once(&d.out, |t| t.contains("dbx") && t.contains("logs"));
    d.ctrl_at(d.at("dbx"), "dbx");
    d.until(&["display-message", "-p", "#{DANEEL_SEL}"], |t| {
        t.contains("~host-b/")
    });
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    let frozen = Thaw(Some(d.lab.h.freeze_tmux("host-b")));
    let (ok, v) = far_door_from(
        &d,
        &["group", "set", "api", "--select"],
        Some(client.trim()),
    );
    drop(frozen);
    assert!(!ok, "{v}");
    let code = v
        .get("error")
        .and_then(|e| e.get("code"))
        .and_then(|c| c.as_str())
        .unwrap_or_default()
        .to_owned();
    assert_eq!(code, "host_timeout", "{v}");
    drop(svc);
    let o = door_output(
        d.lab
            .daneel(&["group", "clear", "--select"])
            .env(
                "TMUX",
                format!(
                    "{},{},0",
                    d.lab.h.path("here/tmux").display(),
                    d.here(&["display-message", "-p", "#{pid}"]).trim()
                ),
            )
            .env("DANEEL_CLIENT", client.trim()),
    );
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(
        o.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        text.lines().any(|l| l == "host-b  out of its group")
            && text.contains("other machines were asked without knowing their groups"),
        "{text}"
    );
    let (ok, v) = far_door_from(&d, &["group", "clear", "--select"], Some(client.trim()));
    assert!(ok, "{v}");
    assert_eq!(
        v.get("far_checked").and_then(|b| b.as_bool()),
        Some(false),
        "{v}"
    );
}

/// `group ls --json` lists each group's tabs on other machines too, as this machine's service lists them, with their machine and state
/// counted, and a group that only another machine has after this server's, with no colour of the bar here; without the service it says
/// nothing of theirs is known. Negatives: with no other machines read, web's machines were this one alone and api was missing; with
/// far_checked always true, the stopped service's answer said true.
#[test]
fn the_groups_list_names_their_tabs_on_other_machines() {
    let Some((d, svc)) = far("grplsfar") else {
        return;
    };
    d.shows("dbx");
    far_job(&d, "hjob", "done", "web");
    d.lab.set_state("host-b", "ask");
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "api"],
    );
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "web"],
    );
    d.lab.wait("the service lists both machines' groups", |v| {
        let hosts = v
            .get("hosts")
            .and_then(|h| h.as_array())
            .unwrap_or_default();
        let has = |host: &str, group: &str| {
            hosts.iter().any(|h| {
                h.get("host").and_then(|n| n.as_str()) == Some(host)
                    && h.to_string().contains(&format!(r#""group":"{group}""#))
            })
        };
        has("host-a", "api") && has("host-b", "web")
    });
    let (ok, v) = far_door(&d, &["group", "ls"]);
    assert!(ok, "{v}");
    assert_eq!(
        v.get("far_checked").and_then(|b| b.as_bool()),
        Some(true),
        "{v}"
    );
    let groups = v
        .get("groups")
        .and_then(|g| g.as_array())
        .unwrap_or_default();
    let group = |name: &str| {
        groups
            .iter()
            .find(|g| g.get("name").and_then(|n| n.as_str()) == Some(name))
            .unwrap_or_else(|| panic!("no group {name}: {v}"))
    };
    let said = |g: &daneel_json::Value| -> Vec<String> {
        g.get("windows")
            .and_then(|w| w.as_array())
            .unwrap_or_default()
            .iter()
            .map(|w| {
                format!(
                    "{} {} {}",
                    w.get("machine").and_then(|m| m.as_str()).unwrap_or(""),
                    w.get("name").and_then(|m| m.as_str()).unwrap_or(""),
                    w.get("state").and_then(|m| m.as_str()).unwrap_or("")
                )
            })
            .collect()
    };
    let web = group("web");
    assert_eq!(said(web), ["here hjob done", "host-b dbx ask"], "{v}");
    assert_eq!(
        web.get("machines").map(ToString::to_string).as_deref(),
        Some(r#"["here","host-b"]"#),
        "{v}"
    );
    let counts = web
        .get("counts")
        .map(ToString::to_string)
        .unwrap_or_default();
    assert!(
        counts.contains(r#""ask":1"#) && counts.contains(r#""done":1"#),
        "{counts}"
    );
    let api = group("api");
    assert_eq!(said(api), ["host-a logs busy"], "{v}");
    assert!(
        api.get("slot")
            .is_some_and(|s| *s == daneel_json::Value::Null),
        "{v}"
    );
    // a view here of host-b's tab, in web: that tab is listed once, as the view's tab; once the view has ended (its pane is one of here now,
    // the options left), the tab there is listed again
    let (server, pane) = d.far_key();
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:",
        "-n",
        "vtab",
        "exec sleep 1000",
    ]);
    daneel_lab::view_tab(
        |a| d.here(a),
        "main:vtab",
        &format!("host-b/{server}/{pane}"),
    );
    let id = d.here(&["display-message", "-p", "-t", "main:vtab", "#{window_id}"]);
    let o = door_output(&mut d.lab.daneel(&["group", "set", "web", id.trim()]));
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let host_b = |v: &daneel_json::Value| -> Vec<bool> {
        let groups = v
            .get("groups")
            .and_then(|g| g.as_array())
            .unwrap_or_default();
        groups
            .iter()
            .filter(|g| g.get("name").and_then(|n| n.as_str()) == Some("web"))
            .flat_map(|g| {
                g.get("windows")
                    .and_then(|w| w.as_array())
                    .unwrap_or_default()
            })
            .filter(|w| w.get("machine").and_then(|m| m.as_str()) == Some("host-b"))
            .map(|w| w.get("key").is_some())
            .collect()
    };
    let (_, v) = far_door(&d, &["group", "ls"]);
    assert_eq!(host_b(&v), [false], "the view's tab alone: {v}");
    d.here(&["respawn-pane", "-k", "-t", "main:vtab", "exec sleep 1000"]);
    let (_, v) = far_door(&d, &["group", "ls"]);
    assert_eq!(
        host_b(&v),
        [false, true],
        "the ended view's tab, and the tab there: {v}"
    );
    // the service ends: nothing of other machines is known
    drop(svc);
    let (ok, v) = far_door(&d, &["group", "ls"]);
    assert!(ok, "{v}");
    assert_eq!(
        v.get("far_checked").and_then(|b| b.as_bool()),
        Some(false),
        "{v}"
    );
    let groups = v
        .get("groups")
        .and_then(|g| g.as_array())
        .unwrap_or_default();
    assert_eq!(groups.len(), 1, "{v}");
    let text = far_door_text(&d, &["group", "ls"]);
    assert!(
        text.lines()
            .any(|l| l == "other machines not checked: no listing from the service"),
        "{text}"
    );
}
