//! The bar's grid with groups, on the real configuration: what the mouse does to it and what it draws. Keys, mouse and the screen only.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::{Desk, READY, SEE, desk};

/// A desk with these tabs after its shell, each `(name, group)`, laid out; `daneel group` reaches its server.
fn grid(name: &str, tabs: &[(&str, &str)]) -> Option<Desk> {
    let d = desk(name)?;
    let dir = d.here.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, d.here.sock());
    std::fs::write(dir.join("config.json"), config).expect("write");
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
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
}

/// A desk whose client has the bar's picture (our patches 0004 and 0005): 30 tabs in groups of three on one column, the terminal's answer to
/// tmux's kitty graphics query typed in (the feature), laid out until client_picture is 1. `None`: this tmux has not both patches.
fn pictured(name: &str) -> Option<(Desk, String)> {
    let patched = std::env::var("DANEEL_TMUX_PATCHES").unwrap_or_default();
    for p in ["0004-client-picture-format", "0005-popup-picture"] {
        if !patched.split(' ').any(|x| x == p) {
            eprintln!("skipped: this tmux has no {p}");
            return None;
        }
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
            lay_out(&d);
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
