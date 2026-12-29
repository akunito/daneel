//! Choosing several tabs on the bar (nix/tmux/select.nix, `daneel select`), on the real configuration: the clicks as a terminal sends them,
//! what is chosen read back as whatever acts on it reads it, and the screen.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::{Desk, READY, SEE, desk};

const SHIFT: u8 = 4;
const ALT: u8 = 8;
const CTRL: u8 = 16;

/// A desk with these tabs after its first one, each `(name, group)`, laid out: the bar's order is zulu, echo, foxtrot, then api, then web.
fn tabs(name: &str) -> Option<Desk> {
    let d = desk(name)?;
    // for the fold's `daneel group`, as tests/bar_grid.rs has it
    let dir = d.here.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, d.here.sock());
    std::fs::write(dir.join("config.json"), config).expect("write");
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    // a name that no pane prints: a sandbox's shell greets with "built-in shell", which was clicked in the tab's place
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

/// What that client has chosen, by the format that the menus read it by, in the tabs' own order.
fn chosen(d: &Desk, client: &str) -> String {
    let format = "#{W:#{?#{E:@daneel_chosen},#{window_name} ,}}";
    d.here.ok(&["display-message", "-p", "-c", client, format])
}

fn wait_chosen(d: &Desk, client: &str, names: &str) {
    daneel_lab::until(
        &format!("chosen: {names}"),
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(30),
        || match chosen(d, client) {
            got if got.trim() == names => Ok(()),
            got => Err(format!("chosen: {got:?}")),
        },
    );
}

/// A press and release of the left button with those modifiers, as a terminal writes them.
fn bytes(cb: u8, (x, y): (usize, usize)) -> String {
    format!("\x1b[<{cb};{x};{y}M\x1b[<{cb};{x};{y}m")
}

fn send(d: &Desk, pane: &str, keys: &str) {
    d.out.press_when(pane, READY, &["-l", keys]);
}

fn click(d: &Desk, cb: u8, on: &str) {
    send(d, "lab:0", &bytes(cb, d.at(on)));
}

fn current(d: &Desk, tab: &str) {
    d.here
        .wait(&["display-message", "-p", "#{window_name}"], |t| {
            t.trim() == tab
        });
}

fn windows(d: &Desk) -> String {
    d.here
        .ok(&["list-windows", "-F", "#{window_index}:#{window_name}"])
}

fn no_variable(d: &Desk) {
    d.here
        .wait(&["show-environment", "-gh"], |t| !t.contains("DANEEL_SEL="));
}

/// The root table's Escape: empty where none is bound.
fn escape(keys: &str) -> &str {
    keys.lines()
        .find(|l| l.split_whitespace().skip_while(|w| *w != "root").nth(1) == Some("Escape"))
        .unwrap_or("")
}

fn wait_escape(d: &Desk, bound: bool) {
    d.here.wait(&["list-keys", "-T", "root"], |keys| {
        escape(keys).is_empty() != bound
    });
}

/// Escape stands between a person and vim or an agent's screen: it is bound only while something is chosen, however that ends.
#[test]
fn escape_is_bound_only_while_tabs_are_chosen() {
    let Some(d) = tabs("selbound") else {
        return;
    };
    let c = client(&d);
    let choose = |tab: &str| {
        click(&d, CTRL, "echo");
        wait_chosen(&d, &c, tab);
        wait_escape(&d, true);
    };
    wait_escape(&d, false);
    choose("echo");
    click(&d, 0, "delta");
    wait_escape(&d, false);
    // the last one taken out
    choose("echo");
    click(&d, CTRL, "echo");
    wait_escape(&d, false);
    choose("echo");
    d.out.press_when("lab:0", "1 selected · esc", &["Escape"]);
    wait_escape(&d, false);
    choose("echo");
    let clear = format!("'{}' select clear '{c}'", env!("CARGO_BIN_EXE_daneel"));
    d.here.ok(&["run-shell", &clear]);
    wait_escape(&d, false);
    choose("echo");
    d.here.ok(&["detach-client", "-t", &c]);
    wait_escape(&d, false);
    no_variable(&d);
}

/// An Escape of the person's own is neither bound over nor taken away; a plain click still ends a selection.
#[test]
fn a_persons_own_escape_is_left_alone() {
    let Some(d) = tabs("selown") else {
        return;
    };
    let c = client(&d);
    d.here
        .ok(&["bind-key", "-n", "Escape", "set-option", "-g", "@mine", "1"]);
    let theirs = || {
        let keys = d.here.ok(&["list-keys", "-T", "root"]);
        assert!(escape(&keys).contains("@mine"), "{:?}", escape(&keys));
    };
    let choose = || {
        click(&d, CTRL, "echo");
        wait_chosen(&d, &c, "echo");
        theirs();
    };
    choose();
    // declined, and said so: a load of the bar's lines must not take "chosen and not bound" for its own to bind (bar.nix)
    let esc = || {
        d.here
            .ok(&["show-environment", "-gh"])
            .lines()
            .find(|l| l.starts_with("DANEEL_ESC="))
            .map(str::to_owned)
    };
    assert_eq!(esc().as_deref(), Some("DANEEL_ESC=0"));
    // their Escape ends nothing, so the bar does not say that it does
    d.out
        .wait(&SEE, |t| t.contains("1 selected") && !t.contains("· esc"));
    d.out.press_when("lab:0", "1 selected", &["Escape"]);
    d.here
        .wait(&["show-options", "-gqv", "@mine"], |v| v.trim() == "1");
    wait_chosen(&d, &c, "echo");
    click(&d, 0, "delta");
    no_variable(&d);
    theirs();
    choose();
    let clear = format!("'{}' select clear '{c}'", env!("CARGO_BIN_EXE_daneel"));
    d.here.ok(&["run-shell", &clear]);
    no_variable(&d);
    theirs();
    assert_eq!(esc(), None, "nothing chosen, and the mark stays");
    choose();
    // theirs taken back while tabs are chosen: the next choice binds the selection's
    d.here.ok(&["unbind-key", "-n", "Escape"]);
    click(&d, CTRL, "delta");
    wait_escape(&d, true);
    assert_eq!(esc().as_deref(), Some("DANEEL_ESC=1"));
    d.here.ok(&["run-shell", &clear]);
    no_variable(&d);
    d.here
        .ok(&["bind-key", "-n", "Escape", "set-option", "-g", "@mine", "1"]);
    choose();
    d.here.ok(&["detach-client", "-t", &c]);
    no_variable(&d);
    theirs();
    assert_eq!(esc(), None, "their client gone, and the mark stays");
}

/// Nothing on the screen shows a choice whose tab closed: the next Esc, which the program still gets, ends it and gives the key back.
#[test]
fn an_escape_ends_a_selection_whose_tab_closed() {
    let Some(d) = tabs("selclosed") else {
        return;
    };
    let c = client(&d);
    d.here.press_when(":0", "$", &["-l", "exec cat -v\n"]);
    d.here
        .wait(&["display-message", "-p", "#{pane_current_command}"], |t| {
            t.trim() == "cat"
        });
    click(&d, CTRL, "echo");
    wait_chosen(&d, &c, "echo");
    wait_escape(&d, true);
    d.here.ok(&["kill-window", "-t", "echo"]);
    d.out.wait(&SEE, |t| !t.contains("selected"));
    d.out.press_when("lab:0", READY, &["Escape"]);
    d.here
        .wait(&["capture-pane", "-p", "-t", ":0"], |t| t.contains("^["));
    wait_escape(&d, false);
    no_variable(&d);
}

/// The next choice drops the closed tab's record, so taking that choice back leaves nothing and no Escape.
#[test]
fn a_click_drops_a_closed_tab_from_the_selection() {
    let Some(d) = tabs("seldrop") else {
        return;
    };
    let c = client(&d);
    click(&d, CTRL, "echo");
    wait_chosen(&d, &c, "echo");
    d.here.ok(&["kill-window", "-t", "echo"]);
    d.out.wait(&SEE, |t| !t.contains("selected"));
    click(&d, CTRL, "alpha");
    wait_chosen(&d, &c, "alpha");
    click(&d, CTRL, "alpha");
    wait_escape(&d, false);
    no_variable(&d);
}

/// Another session shows none of the chosen tabs: the selection ends with the switch. A switch to a tab of the same session keeps it.
#[test]
fn a_switch_of_session_ends_the_selection() {
    let Some(d) = tabs("selsession") else {
        return;
    };
    let c = client(&d);
    click(&d, CTRL, "echo");
    wait_chosen(&d, &c, "echo");
    d.here.ok(&["switch-client", "-c", &c, "-t", ":delta"]);
    current(&d, "delta");
    wait_chosen(&d, &c, "echo");
    wait_escape(&d, true);
    d.here
        .ok(&["new-session", "-d", "-s", "other", "exec sleep 1000"]);
    d.here.ok(&["switch-client", "-c", &c, "-t", "other"]);
    wait_escape(&d, false);
    no_variable(&d);
}

/// Three presses that reach tmux at once are a click, a second and a third one: each toggles its tab, and nothing comes late to undo it.
#[test]
fn three_fast_ctrl_clicks_toggle_three_tabs() {
    let Some(d) = tabs("selfast") else {
        return;
    };
    let before = windows(&d);
    let all: String = ["alpha", "charlie", "echo"]
        .iter()
        .map(|t| bytes(CTRL, d.at(t)))
        .collect();
    send(&d, "lab:0", &all);
    wait_chosen(&d, &client(&d), "alpha charlie echo");
    // a click on one of them again takes it out; two fast ones are two changes, the late double click none
    let twice = bytes(CTRL, d.at("charlie")).repeat(2);
    send(&d, "lab:0", &twice);
    wait_chosen(&d, &client(&d), "alpha charlie echo");
    send(&d, "lab:0", &bytes(CTRL, d.at("echo")).repeat(2));
    d.out.wait(&SEE, |t| t.contains("3 selected · esc"));
    wait_chosen(&d, &client(&d), "alpha charlie echo");
    // tmux's own Ctrl+click swaps the tab with the current one
    assert_eq!(windows(&d), before);
    current(&d, "zulu");
}

#[test]
fn alt_and_shift_take_the_range_in_the_bars_order() {
    for modifier in [ALT, SHIFT] {
        let Some(d) = tabs(&format!("selrange{modifier}")) else {
            return;
        };
        let c = client(&d);
        click(&d, CTRL, "foxtrot");
        wait_chosen(&d, &c, "foxtrot");
        // on the bar: zulu echo foxtrot | alpha bravo | charlie delta
        click(&d, modifier, "charlie");
        wait_chosen(&d, &c, "alpha bravo charlie foxtrot");
        d.out.wait(&SEE, |t| t.contains("4 selected · esc"));
        // the verb gives them in the bar's order
        let session = d.here.ok(&["list-sessions", "-F", "#{session_id}"]);
        let ls = format!(
            "'{}' select ls '{c}' '{session}'",
            env!("CARGO_BIN_EXE_daneel")
        );
        let ids = d.here.ok(&["run-shell", &ls]);
        let names: Vec<String> = ids
            .lines()
            .map(|id| {
                d.here
                    .ok(&["display-message", "-p", "-t", id, "#{window_name}"])
            })
            .collect();
        assert_eq!(names, ["foxtrot", "alpha", "bravo", "charlie"], "{ids}");
        // a plain click ends it and goes there
        click(&d, 0, "delta");
        current(&d, "delta");
        no_variable(&d);
        d.out.wait(&SEE, |t| !t.contains("selected"));
        // with nothing chosen a range begins at the current tab
        click(&d, modifier, "bravo");
        wait_chosen(&d, &c, "bravo charlie delta");
    }
}

/// With mouse.drag.enabled false a press on a tab is tmux's own, and on a chosen tab it ends the selection at once (a drag never begins).
#[test]
fn with_the_drag_off_a_press_on_a_chosen_tab_ends_the_selection() {
    let Some(d) = tabs("seldragoff") else {
        return;
    };
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_DRAG_ON", "0"]);
    let c = client(&d);
    click(&d, CTRL, "echo");
    click(&d, CTRL, "foxtrot");
    wait_chosen(&d, &c, "echo foxtrot");
    send(
        &d,
        "lab:0",
        &format!("\x1b[<0;{};{}M", d.at("echo").0, d.at("echo").1),
    );
    current(&d, "echo");
    no_variable(&d);
    d.out.wait(&SEE, |t| !t.contains("selected"));
}

#[test]
fn a_ctrl_click_on_a_groups_name_takes_its_tabs_in_and_out() {
    let Some(d) = tabs("selgroup") else {
        return;
    };
    let c = client(&d);
    click(&d, CTRL, "echo");
    wait_chosen(&d, &c, "echo");
    click(&d, CTRL, "▾ api");
    wait_chosen(&d, &c, "alpha bravo echo");
    click(&d, CTRL, "▾ web");
    wait_chosen(&d, &c, "alpha bravo charlie delta echo");
    click(&d, CTRL, "▾ api");
    wait_chosen(&d, &c, "charlie delta echo");
    // a plain click on the name still folds, and the selection stays
    click(&d, 0, "▾ api");
    d.out
        .wait(&SEE, |t| t.contains("▸ api 2") && t.contains("3 selected"));
    wait_chosen(&d, &c, "charlie delta echo");
    // chosen while folded: all of it, though no pill shows it
    click(&d, CTRL, "▸ api");
    wait_chosen(&d, &c, "alpha bravo charlie delta echo");
}

/// Shift+click on a group's name takes the range from the last chosen tab to that name, and the whole group with it, as the bar's click
/// sends it (select.rs `click`, On::Group with How::Range; its unit test `a_range_to_a_header_takes_the_whole_group`). Negative: with a range
/// to a header that stopped at the header, delta (web's second tab) was not chosen.
#[test]
fn a_shift_click_on_a_groups_name_takes_the_range_and_the_whole_group() {
    let Some(d) = tabs("selshname") else {
        return;
    };
    let c = client(&d);
    click(&d, CTRL, "foxtrot");
    wait_chosen(&d, &c, "foxtrot");
    // on the bar: zulu echo foxtrot | alpha bravo | charlie delta
    click(&d, SHIFT, "▾ web");
    wait_chosen(&d, &c, "alpha bravo charlie delta foxtrot");
    d.out.wait(&SEE, |t| t.contains("5 selected · esc"));
}

/// Escape is taken from the program only where there is something to end; and a paste while tabs are chosen keeps both its markers.
#[test]
fn esc_ends_a_selection_and_else_reaches_the_program() {
    let Some(d) = tabs("selesc") else {
        return;
    };
    let c = client(&d);
    d.here
        .press_when(":0", "$", &["-l", "printf '\\033[?2004h'; exec cat -v\n"]);
    d.here
        .wait(&["display-message", "-p", "#{pane_current_command}"], |t| {
            t.trim() == "cat"
        });
    let shows = |text: &str| {
        d.here
            .wait(&["capture-pane", "-p", "-t", ":0"], |t| t.contains(text));
    };
    d.out.press_when("lab:0", READY, &["Escape"]);
    d.out.press_when("lab:0", "^[", &["-l", "one\r"]);
    shows("^[one");
    click(&d, CTRL, "echo");
    wait_chosen(&d, &c, "echo");
    send(&d, "lab:0", "\x1b[200~pasted\x1b[201~\r");
    shows("^[[200~pasted^[[201~");
    wait_chosen(&d, &c, "echo");
    second(&d);
    // waited for before anything else is typed: ESC and a letter close together are one key, M-o, which no binding takes (escape-time)
    let escapes = || {
        d.here
            .ok(&["capture-pane", "-p", "-t", ":0"])
            .matches("^[")
            .count()
    };
    let before = escapes();
    d.out.press_when("lab:1", READY, &["Escape"]);
    d.here.wait(&["capture-pane", "-p", "-t", ":0"], |t| {
        t.matches("^[").count() > before
    });
    send(&d, "lab:1", "other\r");
    shows("^[other");
    wait_chosen(&d, &c, "echo");
    d.out.press_when("lab:0", "1 selected · esc", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("selected"));
    no_variable(&d);
    send(&d, "lab:0", "two\r");
    shows("two");
    let pane = d.here.ok(&["capture-pane", "-p", "-t", ":0"]);
    assert!(!pane.contains("^[two"), "{pane}");
}

/// A second terminal on the same session.
fn second(d: &Desk) -> String {
    let first = client(d);
    let attach = format!("exec env -u TMUX tmux -u -S '{}' attach", d.here.sock());
    d.out.ok(&["new-window", "-d", "-t", "lab:1", &attach]);
    d.out
        .ok(&["resize-window", "-t", "lab:1", "-x", "120", "-y", "40"]);
    let both = d.here.wait(&["list-clients", "-F", "#{client_name}"], |t| {
        t.lines().count() == 2
    });
    d.out.wait(&["capture-pane", "-p", "-t", "lab:1"], |t| {
        t.contains("foxtrot") && t.contains(READY)
    });
    both.lines()
        .find(|c| *c != first)
        .expect("the other")
        .to_owned()
}

/// A client's record as it stands in the variable: a tty's name alone is the start of another's (`/dev/pts/1`, `/dev/pts/11`).
fn record(client: &str) -> String {
    format!(" {client}@")
}

#[test]
fn two_clients_have_their_own_selections_and_each_goes_with_its_client() {
    let Some(d) = tabs("seltwo") else {
        return;
    };
    let one = client(&d);
    let two = second(&d);
    click(&d, CTRL, "alpha");
    wait_chosen(&d, &one, "alpha");
    for tab in ["bravo", "echo"] {
        send(&d, "lab:1", &bytes(CTRL, d.at(tab)));
    }
    wait_chosen(&d, &two, "bravo echo");
    wait_chosen(&d, &one, "alpha");
    d.out.wait(&SEE, |t| t.contains("1 selected · esc"));
    d.out.wait(&["capture-pane", "-p", "-t", "lab:1"], |t| {
        t.contains("2 selected · esc")
    });
    // Escape of the one is not the other's
    d.out.press_when("lab:0", "1 selected", &["Escape"]);
    wait_chosen(&d, &one, "");
    wait_chosen(&d, &two, "bravo echo");
    // one's end does not take Escape from the other
    wait_escape(&d, true);
    click(&d, CTRL, "alpha");
    wait_chosen(&d, &one, "alpha");
    d.here.ok(&["detach-client", "-t", &two]);
    let left = d
        .here
        .wait(&["show-environment", "-gh", "DANEEL_SEL"], |t| {
            !t.contains(&record(&two))
        });
    assert!(left.contains(&record(&one)), "{left}");
    d.here.ok(&["detach-client", "-t", &one]);
    no_variable(&d);
    wait_escape(&d, false);
}

#[test]
fn with_select_one_alt_the_two_clicks_are_swapped() {
    let Some(d) = tabs("selalt") else {
        return;
    };
    let c = client(&d);
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_SELECT_ONE", "alt"]);
    click(&d, ALT, "foxtrot");
    wait_chosen(&d, &c, "foxtrot");
    click(&d, ALT, "bravo");
    wait_chosen(&d, &c, "bravo foxtrot");
    click(&d, CTRL, "delta");
    wait_chosen(&d, &c, "bravo charlie delta foxtrot");
}

/// The chosen pill is the light one, and the current tab among them keeps its own colour on its ends.
#[test]
fn a_chosen_pill_is_light() {
    let Some(d) = tabs("selpaint") else {
        return;
    };
    let c = client(&d);
    click(&d, CTRL, "zulu");
    click(&d, CTRL, "bravo");
    wait_chosen(&d, &c, "zulu bravo");
    let light = colour(daneel_core::theme::BRIGHT);
    let cells = |name: &str| {
        let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
        let rows = daneel_lab::parse_capture(&seen, 120, 40);
        rows.iter().rev().find_map(|row| {
            let text: String = row.iter().map(|c| c.ch).collect();
            let at = text[..text.find(name)?].chars().count();
            let left = text.chars().take(at).collect::<Vec<_>>();
            let cap = left.iter().rposition(|&c| c == '\u{e0b6}')?;
            Some((row[at].style.bg, row[cap].style.fg))
        })
    };
    daneel_lab::until(
        "bravo light, zulu light with the current tab's ends, alpha as it was",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let (zulu, bravo, alpha) = (cells("zulu"), cells("bravo"), cells("alpha"));
            let ok = bravo == Some((light, light))
                && zulu.is_some_and(|s| s.0 == light && s.1 != light)
                && alpha.is_some_and(|a| a.0 != light);
            if ok {
                Ok(())
            } else {
                Err(format!("zulu {zulu:?}, bravo {bravo:?}, alpha {alpha:?}"))
            }
        },
    );
}

/// The colour of a captured cell that has `colour` under it or on it.
fn colour(colour: u32) -> u32 {
    let (r, g, b) = (colour >> 16, (colour >> 8) & 0xff, colour & 0xff);
    daneel_lab::parse_capture(&format!("\x1b[48;2;{r};{g};{b}mx"), 1, 1)[0][0]
        .style
        .bg
}

/// Where our tmux draws the picture under the bar (patch 0004) the pills are cells without a background: the picture draws a chosen one
/// too, and is sent again when the choice changes.
#[test]
fn a_chosen_pill_shows_over_the_picture() {
    const P: &str = "0004-client-picture-format";
    match std::env::var("DANEEL_TMUX_PATCHES") {
        Ok(v) if v.split(' ').any(|p| p == P) => {}
        _ => {
            eprintln!("skipped: this tmux has no {P}");
            return;
        }
    }
    let Some(d) = tabs("selpicture") else {
        return;
    };
    // only the runs that a change of the selection asks for lay out from here: no #() on line 0 (the service's frames leave it out the same
    // way), which reruns the layout at a redraw and would draw the new picture with those runs taken out
    d.here.ok(&["set-environment", "-g", "DANEEL_FRAME", "1"]);
    // the terminal's answer to tmux's kitty graphics query: the client has the feature, and a layout gives it a picture
    let ok: Vec<String> = "\x1b_Gi=1140850687;OK\x1b\\"
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect();
    let keys: Vec<&str> = std::iter::once("-H")
        .chain(ok.iter().map(String::as_str))
        .collect();
    d.out.press_when("lab:0", READY, &keys);
    let c = client(&d);
    daneel_lab::until(
        "the client has a picture",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(50),
        || {
            d.here.ok(&["run-shell", "#{@daneel_rows}"]);
            match d
                .here
                .ok(&["display-message", "-p", "-c", &c, "#{client_picture}"])
                .trim()
            {
                "1" => Ok(()),
                other => Err(format!("client_picture {other:?}")),
            }
        },
    );
    // the last picture tmux took, per client
    let sent = || d.here.ok(&["show-options", "-gqv", "@daneel_pics"]);
    let until_sent = |what: &str, want: &dyn Fn(&str) -> bool| {
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(30),
            || match sent() {
                got if want(&got) => Ok(()),
                got => Err(format!("pictures: {got:?}")),
            },
        );
    };
    let before = sent();
    click(&d, CTRL, "bravo");
    wait_chosen(&d, &c, "bravo");
    d.out.wait(&SEE, |t| t.contains("1 selected · esc"));
    until_sent("a picture with the chosen pill", &|now| now != before);
    let light = colour(daneel_core::theme::BRIGHT);
    daneel_lab::until(
        "bravo's cells bright on the picture",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let seen = d.out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
            let rows = daneel_lab::parse_capture(&seen, 120, 40);
            // the name's cell, and the line's last cell, which nothing paints where there is a picture
            let cells = |name: &str| {
                rows.iter().rev().find_map(|row| {
                    let text: String = row.iter().map(|c| c.ch).collect();
                    let at = text[..text.find(name)?].chars().count();
                    Some((row[at].style, row.last()?.style.bg))
                })
            };
            match (cells("alpha"), cells("bravo")) {
                (Some(a), Some(b)) if b.0.bg == b.1 && b.0.fg == light && a.0.fg != light => Ok(()),
                got => Err(format!("alpha, bravo: {got:?}")),
            }
        },
    );
    // ended by Esc, and by a plain click on the current tab, which moves no window: the picture is the first one again
    d.out.press_when("lab:0", "1 selected", &["Escape"]);
    until_sent("the picture without it, after Esc", &|now| now == before);
    click(&d, CTRL, "bravo");
    until_sent("chosen again", &|now| now != before);
    click(&d, 0, "zulu");
    until_sent("the picture without it, after a plain click", &|now| {
        now == before
    });
    // and by the verb that the menus use
    std::thread::sleep(std::time::Duration::from_millis(350)); // sleep: longer than tmux's double-click time, which has no option
    click(&d, CTRL, "bravo");
    until_sent("chosen a third time", &|now| now != before);
    d.here
        .ok(&["run-shell", &format!("#{{@daneel_select_cmd}} clear '{c}'")]);
    until_sent("the picture without it, after select clear", &|now| {
        now == before
    });
}

/// Two Ctrl+clicks sent back to back, the first one's write of DANEEL_SEL slowed: neither is lost. Each click's `daneel select` reads the
/// variable, changes this client's records and writes them; if the second click's run could read before the first one's write, the first
/// write would take the second's pill out (the coordinator's reading of two red runs at a load of 30 to 40). The binding's run-shell without
/// -b holds the client's queue, so the second waits (select.nix `act`): this measures that it does. The slowing is in the tmux that the first
/// run calls, before its `set-environment`, so the window between its read and its write is 1.5 s (red with `run-shell -b`, measured).
#[test]
fn two_quick_clicks_while_the_first_is_slow_are_both_kept() {
    let Some(d) = tabs("selquick") else {
        return;
    };
    let c = client(&d);
    let real = d.here.ok(&["show-options", "-gqv", "@daneel_select_cmd"]);
    let root = d.here.root();
    let (mark, slowed) = (root.join("first"), root.join("slowed"));
    std::fs::create_dir_all(root.join("slow/bin")).expect("mkdir");
    let program = |path: &std::path::Path, text: String| daneel_lab::write_program(path, &text);
    let select = root.join("slow/select");
    program(
        &select,
        format!(
            "#!/bin/sh\nif [ ! -e '{m}' ]; then : >'{m}'; SLOW_WRITE=1; export SLOW_WRITE; fi\nREAL_TMUX=$(command -v tmux); export REAL_TMUX\nPATH='{bin}':$PATH exec {real} \"$@\"\n",
            m = mark.display(),
            bin = root.join("slow/bin").display(),
            real = real.trim()
        ),
    );
    program(
        &root.join("slow/bin/tmux"),
        format!(
            "#!/bin/sh\nif [ -n \"${{SLOW_WRITE:-}}\" ]; then case \" $* \" in *' set-environment '*) : >'{s}'; sleep 1.5 ;; esac; fi\nexec \"$REAL_TMUX\" \"$@\"\n",
            s = slowed.display()
        ),
    );
    d.here.ok(&[
        "set-option",
        "-g",
        "@daneel_select_cmd",
        select.to_str().expect("utf-8"),
    ]);
    // one write of the terminal: both presses reach tmux at once, the second while the first's select waits to write
    let both = format!(
        "{}{}",
        bytes(CTRL, d.at("bravo")),
        bytes(CTRL, d.at("echo"))
    );
    send(&d, "lab:0", &both);
    wait_chosen(&d, &c, "bravo echo");
    assert!(
        slowed.exists(),
        "the first click's write was not slowed: this tested nothing"
    );
    // a late write would undo one of them
    std::thread::sleep(std::time::Duration::from_secs(2)); // sleep: longer than the slowed write
    assert_eq!(chosen(&d, &c).trim(), "bravo echo");
}
