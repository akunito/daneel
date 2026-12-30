//! The status line in the local tmux server's bar, as its clients see it: they are attached inside another private server.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/scenes.rs"]
mod scenes;
mod support;

use daneel_client::{BAR_COUNTS, BAR_COUNTS_WIDTH, BAR_FORMAT, BAR_HOSTS, SEEN_HOOKS, VIEW_HEADER};
use daneel_json::Value;
use daneel_lab::{Hosts, Server, check_golden, frame_text, parse_capture, tmux_present, until};
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, Instant};
use support::*;

const POLL: &str = r#"{"interval_ms":500}"#;

/// This machine is `host-c`.
fn own(push: bool) -> impl Fn(&Hosts) -> String {
    move |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":{push}}}"#,
            h.path("host-c/tmux").display()
        )
    }
}

impl Lab {
    fn bar(test: &str, poll: &str, push: bool) -> Option<Self> {
        let l = Self::with(test, poll, &["host-c", "outer"], own(push))?;
        // A pane whose client ends is to stay, for the next one.
        l.h.tmux("outer", &["set-option", "-g", "remain-on-exit", "on"]);
        l.h.tmux("outer", &["new-window", "-d"]);
        l.attach();
        Some(l)
    }

    /// Two clients. Nothing but a push draws their bars again: no interval.
    fn attach(&self) {
        let t = |args: &[&str]| self.h.tmux("host-c", args);
        t(&["set-option", "-g", "status-interval", "0"]);
        t(&["set-option", "-g", "status-right-length", "60"]);
        t(&[
            "set-option",
            "-g",
            "status-right",
            &format!("[{BAR_FORMAT}]"),
        ]);
        let attach = format!(
            "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach -t main",
            self.h.path("host-c/tmux").display()
        );
        for w in ["main:0", "main:1"] {
            self.h
                .tmux("outer", &["respawn-pane", "-k", "-t", w, &attach]);
        }
        for w in 0..2 {
            self.wait_bar(w, "attached", |b| b.is_some());
        }
    }

    /// What is between the brackets.
    fn bar_of(&self, window: usize) -> Option<String> {
        let t = format!("main:{window}");
        let frame = self.h.tmux("outer", &["capture-pane", "-p", "-t", &t]);
        let l = frame.lines().last()?;
        Some(l[l.rfind('[')? + 1..l.rfind(']')?].to_owned())
    }

    #[track_caller]
    fn wait_bar(&self, window: usize, what: &str, pred: impl Fn(Option<&str>) -> bool) -> Duration {
        let t = Instant::now();
        daneel_lab::until(
            what,
            Duration::from_secs(20),
            Duration::from_millis(5),
            || {
                let b = self.bar_of(window);
                if pred(b.as_deref()) {
                    Ok(t.elapsed())
                } else {
                    Err(format!("{b:?}"))
                }
            },
        )
    }

    #[track_caller]
    fn both_show(&self, want: &str) {
        for w in 0..2 {
            self.wait_bar(w, want, |b| b == Some(want));
        }
    }

    fn until(&self) -> u64 {
        let v = self
            .h
            .tmux("host-c", &["show-environment", "-gh", "DANEEL_UNTIL"]);
        let (_, n) = v.split_once('=').expect("a value");
        n.parse().expect("a number")
    }
}

fn now() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.expect("after 1970").as_secs()
}

#[test]
fn the_bar_counts_every_machine() {
    let Some(l) = Lab::bar("bar1", POLL, true) else {
        return;
    };
    l.both_show("daneel ?");
    let _s = l.service();
    l.both_show("");
    // Each on its own, this machine first.
    for (host, set, want) in [
        ("host-c", "ask", "!1"),
        ("host-a", "busy", "!1 ⧗1"),
        ("host-b", "done", "!1 ✓1 ⧗1"),
        ("host-c", "wait", "✓1 ⧗1"),
    ] {
        l.set_state(host, set);
        let took = l.wait_bar(0, want, |b| b == Some(want));
        assert!(took < Duration::from_millis(1000), "{want}: {took:?}");
        l.both_show(want);
    }
    let (_, v) = l.ls();
    assert!(
        source(&v) == Some("service") && ok(&v, "host-c") && state(&v, "host-c") == Some("idle"),
        "{v}"
    );
    assert_eq!(l.calls("host-c"), 0, "this machine was asked over ssh");
    // One that leaves does not keep the other from being drawn.
    l.h.tmux("outer", &["kill-window", "-t", "main:1"]);
    l.set_state("host-a", "ask");
    l.wait_bar(0, "one client", |b| b == Some("!1 ✓1"));
}

/// Hand check F4: one theme at a time. The service's colours on the bar are those of the theme the bar was loaded in (@daneel_theme, which its
/// lines set), whatever theme.name says by now; loaded again in the other theme, the next push has that one's.
#[test]
fn the_service_draws_in_the_bars_theme() {
    let own = |h: &Hosts| {
        format!(
            "{},\"theme\":{{\"name\":\"light\",\"tokens\":{{\"asks\":\"#aa0011\"}}}}",
            own(true)(h)
        )
    };
    let Some(l) = Lab::with("bartheme", POLL, &["host-c", "outer"], own) else {
        return;
    };
    let set = |v: &str| {
        l.h.tmux("host-c", &["set-option", "-g", "@daneel_theme", v])
    };
    set("dark");
    let _s = l.service();
    let shows = |what: &str, has: u32, not: u32| {
        let (has, not) = (format!("#{has:06x}"), format!("#{not:06x}"));
        until(
            what,
            Duration::from_secs(20),
            Duration::from_millis(10),
            || {
                let c = l.h.tmux(
                    "host-c",
                    &["display-message", "-p", "#{DANEEL_COUNTS}#{DANEEL_HOSTS}"],
                );
                if c.contains(&has) && !c.contains(&not) {
                    Ok(())
                } else {
                    Err(c)
                }
            },
        )
    };
    use daneel_core::theme::{DARK, LIGHT};
    l.set_state("host-a", "ask");
    shows("a dark bar has the dark counts", DARK.counts, LIGHT.counts);
    // over the bar's preset, the person's own token stays
    shows("their asks", 0x00aa_0011, LIGHT.counts);
    // and a menu on that bar, which a process of its own opens: the same theme (menu.rs), seen by a client that has RGB
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-as",
            "terminal-features",
            "xterm-256color:RGB",
        ],
    );
    l.h.tmux("outer", &["set-option", "-g", "remain-on-exit", "on"]);
    l.h.tmux("outer", &["new-window", "-d"]);
    l.attach();
    // what a bar with Daneel's menus has; nothing here runs them
    for name in ["@daneel_panel_cmd", "@daneel_palette_cmd"] {
        l.h.tmux(
            "host-c",
            &["set-option", "-g", name, "display-message 'x @ARGS@'"],
        );
    }
    let menu = |ground: u32| {
        let client =
            l.h.tmux("host-c", &["list-clients", "-F", "#{client_name}"])
                .lines()
                .next()
                .expect("a client")
                .to_owned();
        let out = l
            .daneel(&["menu", "bar", "2"])
            .env("DANEEL_CLIENT", client)
            .output()
            .expect("run");
        assert!(out.status.success(), "{out:?}");
        let (r, g, b) = (ground >> 16, ground >> 8 & 255, ground & 255);
        let sgr = format!("48;2;{r};{g};{b}");
        until(
            "the menu's ground",
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let both: String = ["main:0", "main:1"]
                    .map(|w| l.h.tmux("outer", &["capture-pane", "-e", "-p", "-t", w]))
                    .concat();
                if both.contains(&sgr) {
                    Ok(())
                } else {
                    Err(both)
                }
            },
        );
        l.attach();
    };
    menu(DARK.status);
    set("light");
    menu(LIGHT.status);
    l.set_state("host-a", "busy");
    shows("loaded light, the light ones", LIGHT.counts, DARK.counts);
    // the rename line, a program of its own over the hosts line: the bar's theme on it, not the configuration's (audit)
    set("dark");
    let window =
        l.h.tmux("host-c", &["display-message", "-p", "#{window_id}"]);
    let mut run = vec!["new-session", "-d", "-s", "ren", "-x", "80", "-y", "3"];
    let cmd = format!(
        "exec env -i PATH='{}' HOME='{}' XDG_CONFIG_HOME='{}' XDG_RUNTIME_DIR='{}' TERM=xterm-256color '{}' rename '{}'",
        l.h.client_path().to_string_lossy(),
        l.h.path("").display(),
        l.h.path("c").display(),
        l.h.runtime().display(),
        env!("CARGO_BIN_EXE_daneel"),
        window.trim()
    );
    run.push(&cmd);
    l.h.tmux("outer", &run);
    let (r, g, b) = (DARK.panel >> 16, DARK.panel >> 8 & 255, DARK.panel & 255);
    until(
        "the rename line in the bar's theme",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let s =
                l.h.tmux("outer", &["capture-pane", "-e", "-p", "-t", "ren"]);
            if s.contains(&format!("48;2;{r};{g};{b}")) {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
    l.set_state("host-a", "ask");
    shows("dark again", DARK.counts, LIGHT.counts);
    // a bar that does not say (not Daneel's module): the configuration's
    l.h.tmux("host-c", &["set-option", "-gu", "@daneel_theme"]);
    l.set_state("host-a", "busy");
    shows("the configuration's", LIGHT.counts, DARK.counts);
}

/// Board 24, "count goes up": the digit that rose is bold for 600 ms (ui.motion full, the default), then drawn again without.
#[test]
fn a_count_that_goes_up_is_bold_for_a_moment() {
    let Some(l) = Lab::bar("barbold", POLL, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    let counts = || {
        l.h.tmux("host-c", &["display-message", "-p", "#{DANEEL_COUNTS}"])
    };
    l.set_state("host-a", "ask");
    let ms = Duration::from_millis;
    daneel_lab::until("bold", ms(3000), ms(10), || {
        let c = counts();
        if c.contains("#[bold]1#[nobold]") {
            Ok(())
        } else {
            Err(c)
        }
    });
    // and then gone. How long it lasts is the service's own clock (service.rs bold_at, its unit test): measured here, from the first bold seen,
    // it read 391 and 477 ms of 600 on loaded machines (two gates, 2026-12-24), as the first sight comes late
    daneel_lab::until("not bold", ms(3000), ms(10), || {
        let c = counts();
        if c.contains("1") && !c.contains("#[bold]1#[nobold]") {
            Ok(())
        } else {
            Err(c)
        }
    });
    // a count that goes down is not: no digit in bold once the ask is gone (the plain line has no `!` left: audit D3a, the counts' text
    // always has the asks' range)
    l.set_state("host-a", "wait");
    daneel_lab::until("down, and no digit bold", ms(3000), ms(10), || {
        let c = counts();
        let plain =
            l.h.tmux("host-c", &["display-message", "-p", "#{DANEEL_STATUS}"]);
        let bold = ('0'..='9').any(|d| c.contains(&format!("#[bold]{d}")));
        if plain.contains('!') || bold {
            Err(format!("{plain} {c}"))
        } else {
            Ok(())
        }
    });
}

/// Board 24's pulse, as the coordinator's (c): a tab of this machine that becomes done is tinted for a moment (DANEEL_PULSE names it), then
/// not; the one the clients look at never.
#[test]
fn a_tab_that_becomes_done_is_tinted_for_a_moment() {
    let Some(l) = Lab::bar("barpulse", POLL, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    let w =
        l.h.tmux(
            "host-c",
            &["new-window", "-d", "-P", "-F", "#{window_id}", "-t", "main"],
        )
        .trim()
        .to_owned();
    let pulse = || {
        l.h.tmux("host-c", &["display-message", "-p", "[#{DANEEL_PULSE}]"])
    };
    let ms = Duration::from_millis;
    std::thread::sleep(ms(1000)); // sleep: two polls (interval_ms 500), so that the service knows what the window was before
    l.h.tmux("host-c", &["set-option", "-p", "-t", &w, "@claude", "done"]);
    let want = format!(" {w}:d ");
    daneel_lab::until("pulsed", ms(3000), ms(5), || {
        let p = pulse();
        if p.contains(&want) { Ok(()) } else { Err(p) }
    });
    // what the bar draws of it: checks.tmux-bar (this lab's tmux has tmux's own tabs)
    daneel_lab::until("over", ms(3000), ms(5), || {
        let p = pulse();
        if p == "[]" { Ok(()) } else { Err(p) }
    });
    // the window the clients look at: never, watched for three polls (a tint lasts 300 ms: one look at the end would miss it, audit D3a)
    l.set_state("host-c", "done");
    let end = std::time::Instant::now() + ms(1500);
    while std::time::Instant::now() < end {
        assert_eq!(pulse(), "[]", "the window the clients look at pulsed");
        std::thread::sleep(ms(20)); // sleep: a look every 20 ms is enough for a 300 ms tint, and spares the machine
    }
}

/// Board 28 (D4a): `daneel menu` opens the menu of what was right-clicked on that client, built from what the service knows, and an item's
/// key does what it says. The bar's popups are stand-ins here (this lab's tmux has no Daneel bar): what an item runs is shown as a message.
#[test]
fn the_bar_menus_open_on_their_client() {
    let Some(l) = Lab::bar("barmenu", POLL, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    // as the bar stores it: a { } block of two sizes, with what run-shell -C is to expand escaped (##). 32 # come out as the bound key
    // shows them (measured: 4; with 8 both end at one, which says nothing); an item that did not double them shows fewer.
    let block = l.h.path("menu.conf");
    std::fs::write(
        &block,
        "set -g @daneel_panel_cmd { if -F \"#{e|<|:#{client_width},140}\" { run-shell -C \"display-message -d 3000 'narrow ##{client_width} ################################end panel @ARGS@'\" } { run-shell -C \"display-message -d 3000 'wide panel @ARGS@'\" } }\n",
    )
    .expect("write");
    t(&["source-file", &block.display().to_string()]);
    t(&[
        "set-option",
        "-g",
        "@daneel_palette_cmd",
        "display-message -d 3000 'opened palette'",
    ]);
    // what a menu's item runs in the background has the server's environment: this lab's, as a real one has the user's
    t(&[
        "set-environment",
        "-g",
        "XDG_CONFIG_HOME",
        &l.h.path("c").display().to_string(),
    ]);
    t(&[
        "set-environment",
        "-g",
        "XDG_RUNTIME_DIR",
        &l.h.runtime().display().to_string(),
    ]);
    let client = t(&["list-clients", "-F", "#{client_name}"])
        .lines()
        .next()
        .expect("a client")
        .to_owned();
    let screens = || {
        (0..2)
            .map(|w| {
                l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")])
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let ms = Duration::from_millis;
    let open = |what: &[&str]| {
        let out = l
            .daneel(&[&["menu"], what].concat())
            .env("DANEEL_CLIENT", &client)
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "menu {what:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let shows = |what: &str, all: &[&str]| {
        daneel_lab::until(what, ms(3000), ms(20), || {
            let s = screens();
            if all.iter().all(|w| s.contains(w)) {
                Ok(())
            } else {
                Err(s)
            }
        });
    };
    let key = |k: &str| {
        for w in ["main:0", "main:1"] {
            l.h.tmux("outer", &["send-keys", "-t", w, k]);
        }
    };
    // the reference: the same block bound to a key, as the bar's own bindings are; the menu's item must do what the key does
    let bound = l.h.path("bind.conf");
    std::fs::write(
        &bound,
        "bind -n F12 { if -F \"#{e|<|:#{client_width},140}\" { run-shell -C \"display-message -d 3000 'key ##{client_width} ################################end'\" } { run-shell -C \"display-message -d 3000 'key wide'\" } }\n",
    )
    .expect("write");
    t(&["source-file", &bound.display().to_string()]);
    key("F12");
    shows("the key's", &["key "]);
    let said = screens();
    let by_key = said
        .lines()
        .find_map(|l| l.split_once("key ").map(|(_, r)| r.trim_end().to_owned()))
        .expect("the key's message");
    assert!(by_key.ends_with("##end"), "{by_key:?}");
    // the bar's own: its items, the greyed ones with their phase; ? opens the panel on its keys
    open(&["bar", "3"]);
    shows(
        "the bar menu",
        &[
            "Daneel panel",
            "Command palette",
            "Keys and help",
            "Settings…",
        ],
    );
    key("?");
    shows("its ? item", &[&format!("narrow {by_key} panel --keys")]);
    daneel_lab::until("the bar menu closed", ms(3000), ms(20), || {
        let s = screens();
        if s.contains("Command palette") {
            Err(s)
        } else {
            Ok(())
        }
    });
    // a host's chip: @1 is the bar's first host; online, so no Connect now
    open(&["host", "@1", "3"]);
    shows(
        "the host menu",
        &["host-a — online", "Panel for host-a", "Doctor"],
    );
    assert!(
        !screens().contains("Retry now"),
        "an online host has no Retry now"
    );
    key("Escape");
    // closed before the next opens: an Escape that came late would close that one (it failed so beside the other tests)
    daneel_lab::until("closed", ms(3000), ms(20), || {
        let s = screens();
        if s.contains("Panel for host-a") {
            Err(s)
        } else {
            Ok(())
        }
    });
    // board 30: a tab's submenus open at the tab (W). Export as ▸: 1 saves the pane as plain text and tells the client where it went
    let window = t(&["display-message", "-p", "-c", &client, "#{window_id}"]);
    let window = window.trim();
    open(&["export", window, "W"]);
    shows(
        "the export menu",
        &[
            "Plain text · the pane",
            "Markdown transcript",
            "Rebuilt screen",
            "View it in a tab · not built yet",
            "Copy as Markdown",
            "saved to ",
        ],
    );
    // panel item 9: Markdown transcript is lit
    assert!(
        !screens().contains("Markdown transcript · not built"),
        "{}",
        screens()
    );
    key("1");
    shows("exported", &["· exported"]);
    // hand check D4: what an item's run-shell printed (the file's path) took the active pane into view mode; nothing may show there
    std::thread::sleep(ms(500)); // sleep: run-shell's output comes when the command ends, a moment after its toast
    let modes = t(&[
        "list-panes",
        "-a",
        "-F",
        "#{pane_id} #{pane_in_mode} #{pane_mode}",
    ]);
    assert!(
        !modes.lines().any(|l| l.split(' ').nth(1) == Some("1")),
        "a pane went into a mode: {modes}"
    );
    // panel item 9: y copies the Markdown transcript to the client's clipboard (tmux's buffer here) and the client hears it
    open(&["export", window, "W"]);
    shows("the export menu", &["Copy as Markdown"]);
    // lit, while the menu is open (audit: looked at with it closed, it said nothing)
    assert!(
        !screens().contains("Copy as Markdown · not built"),
        "{}",
        screens()
    );
    let on = ["main:0", "main:1"]
        .into_iter()
        .find(|w| {
            l.h.tmux("outer", &["capture-pane", "-p", "-t", w])
                .contains("Copy as Markdown")
        })
        .expect("the menu, on one of them");
    l.h.press_when("outer", on, "Copy as Markdown", &["y"]);
    shows("copied", &["copied as Markdown"]);
    let buffer = t(&["show-buffer"]);
    assert!(buffer.starts_with("# "), "{buffer:?}");
    // as after 1: nothing it printed takes a pane into view mode
    std::thread::sleep(ms(500)); // sleep: run-shell's output comes when the command ends, a moment after its toast
    let modes = t(&[
        "list-panes",
        "-a",
        "-F",
        "#{pane_id} #{pane_in_mode} #{pane_mode}",
    ]);
    assert!(
        !modes.lines().any(|l| l.split(' ').nth(1) == Some("1")),
        "a pane went into a mode after y: {modes}"
    );
    // Host ▸: the host chip menu of the machine the tab shows, this one
    open(&["tab-host", window, "W"]);
    shows("the tab's host menu", &["host-c — here", "Doctor"]);
    key("Escape");
    daneel_lab::until("closed", ms(3000), ms(20), || {
        let s = screens();
        if s.contains("host-c — here") {
            Err(s)
        } else {
            Ok(())
        }
    });
    // a tab that shows another machine's pane (as a view tab: @daneel_target): its Host ▸ is that machine's chip menu
    t(&["new-window", "-d", "-n", "view-a", "sleep 1000"]);
    let view = t(&["display-message", "-p", "-t", ":view-a", "#{window_id}"]);
    let view = view.trim();
    t(&[
        "set-option",
        "-w",
        "-t",
        view,
        "@daneel_target",
        "host-a/12-34/5",
    ]);
    // it is not the current window: display-menu -t @W -x W -y W shows nothing for such a one (measured on 3.7b and 3.8a; on 3.8a this
    // failed), so the submenu at a tab opens at the client's current tab
    open(&["tab-host", view, "W"]);
    shows(
        "the view tab's host menu",
        &["host-a — online", "Panel for host-a"],
    );
    key("Escape");
    daneel_lab::until("closed", ms(3000), ms(20), || {
        let s = screens();
        if s.contains("host-a — online") {
            Err(s)
        } else {
            Ok(())
        }
    });
    // New session… of the tab menu: the dialog (a popup), on the tab's machine, for each kind of tab
    for tab in [window, view] {
        open(&["tab-new", tab, "W"]);
        shows("the new session dialog", &[" new session "]);
        key("Escape");
        daneel_lab::until("the dialog closed", ms(3000), ms(20), || {
            let s = screens();
            if s.contains(" new session ") {
                Err(s)
            } else {
                Ok(())
            }
        });
    }
    // not a window: refused before anything opens
    let out = l
        .daneel(&["menu", "export", "%1", "W"])
        .env("DANEEL_CLIENT", &client)
        .output()
        .expect("run");
    assert!(
        !out.status.success()
            && String::from_utf8_lossy(&out.stderr).contains("menu export @WINDOW"),
        "{out:?}"
    );
    // a bar without the palette's popup still has the other menus (audit D4a: one failed call took them all)
    t(&["set-option", "-gu", "@daneel_palette_cmd"]);
    // the counts: an ask, then z snoozes every ask through the service
    l.set_state("host-a", "ask");
    daneel_lab::until("asks", ms(3000), ms(20), || {
        let c = t(&["display-message", "-p", "#{DANEEL_STATUS}"]);
        if c.contains('!') { Ok(()) } else { Err(c) }
    });
    open(&["counts", "3"]);
    shows(
        "the counts menu",
        &[
            "needs you · 1 asks",
            "Snooze all asks (1)",
            "Notifications…",
        ],
    );
    key("z");
    daneel_lab::until("snoozed", ms(5000), ms(20), || {
        let c = t(&["display-message", "-p", "#{DANEEL_STATUS}"]);
        if c.contains('!') { Err(c) } else { Ok(()) }
    });
    // Notifications… (decided 2026-12-22): the panel on its missed list (tests/panel.rs has the panel's side)
    open(&["counts", "3"]);
    shows("the counts menu", &["Notifications…"]);
    let on = ["main:0", "main:1"]
        .into_iter()
        .find(|w| {
            l.h.tmux("outer", &["capture-pane", "-p", "-t", w])
                .contains("Notifications…")
        })
        .expect("the menu's window");
    l.h.press_when("outer", on, "Notifications…", &["N"]);
    shows("its N item", &["panel --missed"]);
    // board 30 in the panel, in its popup: @ then D closes the panel, and doctor's popup comes in its place
    let panel = format!(
        "display-popup -c '{client}' -E -w 90% -h 90% \"DANEEL_CLIENT='{client}' '{}' panel\"",
        env!("CARGO_BIN_EXE_daneel")
    );
    t(&["run-shell", "-b", "-C", &panel]);
    shows("the panel", &["3 hosts"]);
    key("@");
    shows("its host menu", &["Doctor", "Panel for "]);
    key("D");
    shows("doctor's popup", &[" doctor "]);
    daneel_lab::until("the panel gone", ms(3000), ms(20), || {
        let s = screens();
        // the panel's title ("nothing needs you · 3 hosts"), which doctor never says
        if s.contains("3 hosts") {
            Err(s)
        } else {
            Ok(())
        }
    });
    key("Escape");
    // without a client to open it on: refused, with why
    let out = l.daneel(&["menu", "bar", "3"]).output().expect("run");
    assert!(
        !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("DANEEL_CLIENT")
    );
}

/// Hand check D4: the menus that `daneel menu` builds closed at the right button's release. tmux closes a menu that another process
/// (run-shell, then display-menu) opened while the button was down; opened from the release, it stays (bar.nix: MouseUp3Status). Real
/// clicks on a host chip, with a running service and the real `daneel menu`: on the release it stays; on the press it is gone, as it was.
#[test]
fn a_bar_menu_stays_after_the_release() {
    let Some(l) = Lab::bar("barrel", POLL, true) else {
        return;
    };
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    t(&[
        "set-option",
        "-g",
        "status-right",
        &format!("[{BAR_HOSTS}]"),
    ]);
    t(&["set-option", "-g", "status-right-length", "200"]);
    for (k, v) in [
        ("XDG_CONFIG_HOME", l.h.path("c")),
        ("XDG_RUNTIME_DIR", l.h.runtime().to_path_buf()),
    ] {
        t(&["set-environment", "-g", k, &v.display().to_string()]);
    }
    t(&[
        "set-option",
        "-g",
        "@daneel_panel_cmd",
        "display-message 'panel @ARGS@'",
    ]);
    t(&["set-option", "-g", "mouse", "on"]);
    // a client asks its terminal for the mouse at a redraw after `mouse on`: a click before that never comes (the outer pane says when)
    for c in t(&["list-clients", "-F", "#{client_name}"]).lines() {
        t(&["refresh-client", "-t", c]);
    }
    daneel_lab::until(
        "the mouse asked for",
        Duration::from_millis(5000),
        Duration::from_millis(20),
        || {
            let f = l.h.tmux(
                "outer",
                &["display-message", "-p", "-t", "main:0", "#{mouse_sgr_flag}"],
            );
            if f.trim() == "1" { Ok(()) } else { Err(f) }
        },
    );
    let _s = l.service();
    let ms = Duration::from_millis;
    let frame = |w: usize| {
        l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")])
    };
    daneel_lab::until("the chips", ms(10000), ms(20), || {
        let f = frame(0);
        if f.lines().last().is_some_and(|l| l.contains(" host-a ")) {
            Ok(())
        } else {
            Err(f)
        }
    });
    let menu = format!(
        "run-shell -b \"DANEEL_CLIENT='#{{client_name}}' '{}' menu host '@#{{s/^h//:mouse_status_range}}' #{{mouse_x}}\"",
        env!("CARGO_BIN_EXE_daneel")
    );
    // the menu is on one client: the one of window 0's outer pane. Whether it was there while the button was down, and after the release.
    let click = |key: &str| {
        t(&[
            "bind-key",
            "-n",
            key,
            &format!("if -F '#{{m/r:^h[0-9]+$,#{{mouse_status_range}}}}' {{ {menu} }}"),
        ]);
        let f = frame(0);
        let y = f.lines().count();
        let last = f.lines().last().unwrap_or("");
        let x = last[..last.find(" host-a").expect("its chip")]
            .chars()
            .count()
            + 3;
        let ev = |e: char| {
            l.h.tmux(
                "outer",
                &[
                    "send-keys",
                    "-t",
                    "main:0",
                    "-l",
                    &format!("\x1b[<2;{x};{y}{e}"),
                ],
            )
        };
        let shown = || frame(0).contains("host-a — online");
        // within: whether it shows at some point in that time
        let within = |d: Duration| {
            let start = Instant::now();
            loop {
                if shown() {
                    return true;
                }
                if start.elapsed() > d {
                    return false;
                }
                std::thread::sleep(ms(20)); // sleep: looking again for a menu that may never come
            }
        };
        ev('M');
        // a hand's press: 600 ms, the menu opened from the press long before its end
        let down = within(ms(600));
        ev('m');
        std::thread::sleep(ms(500)); // sleep: what the release closes is gone by then
        let after = within(ms(1500));
        l.h.tmux("outer", &["send-keys", "-t", "main:0", "Escape"]);
        daneel_lab::until("closed", ms(3000), ms(20), || {
            if shown() { Err(frame(0)) } else { Ok(()) }
        });
        t(&["unbind-key", "-n", key]);
        (down, after)
    };
    // as bar.nix has it: the press on a chip does nothing (tmux's own binding there is its window menu, which would take the release)
    t(&["bind-key", "-n", "MouseDown3Status", "if -F 0 {}"]);
    assert_eq!(
        click("MouseUp3Status"),
        (false, true),
        "opened on the release, the menu stays"
    );
    assert_eq!(
        click("MouseDown3Status"),
        (true, true),
        "opened on the press it stays too with -O (without it the release closed it: why bar.nix opens on the release, which it still does)"
    );
    // Hand check D4, round 2: a left click on an item runs it. A menu that `daneel menu` opens is not one of a mouse binding, so tmux
    // gives it the mouse only with -M (tmux(1)); without it the click closed the menu and ran nothing, and with -O as well (menu.rs).
    t(&[
        "bind-key",
        "-n",
        "MouseUp3Status",
        &format!("if -F '#{{m/r:^h[0-9]+$,#{{mouse_status_range}}}}' {{ {menu} }}"),
    ]);
    let at = |f: &str, what: &str| -> Option<(usize, usize)> {
        f.lines()
            .enumerate()
            .find_map(|(y, l)| l.find(what).map(|i| (l[..i].chars().count() + 2, y + 1)))
    };
    let f = frame(0);
    let (x, y) = at(f.lines().last().unwrap_or(""), " host-a ")
        .map(|(x, _)| (x + 1, f.lines().count()))
        .expect("its chip");
    let sgr = |b: u8, x: usize, y: usize, e: char| {
        l.h.tmux(
            "outer",
            &[
                "send-keys",
                "-t",
                "main:0",
                "-l",
                &format!("\x1b[<{b};{x};{y}{e}"),
            ],
        )
    };
    sgr(2, x, y, 'M');
    sgr(2, x, y, 'm');
    let (ix, iy) = daneel_lab::until("the host menu", ms(3000), ms(20), || {
        let f = frame(0);
        at(&f, "Panel for host-a").ok_or(f)
    });
    // a hand's pointer moves to the item first: a mouse menu asks for every motion, and in tmux 3.7b's menu.c a motion with no button
    // down is a release, which closes a menu without -O (hand check D4, round 3: with -M alone the menu went at the first move). Motion
    // reports are SGR button 35 (3 + 32).
    sgr(35, ix + 3, iy + 1, 'M');
    std::thread::sleep(ms(50)); // sleep: a pointer's moves come apart in time
    sgr(35, ix + 1, iy, 'M');
    std::thread::sleep(ms(50)); // sleep: a pointer's moves come apart in time
    sgr(0, ix, iy, 'M');
    sgr(0, ix, iy, 'm');
    // with -O the item runs at the press; its message may be gone from the screen by the time it is read: tmux's log has it
    daneel_lab::until("the item ran", ms(3000), ms(20), || {
        let said = t(&["show-messages"]);
        if said.contains("message: panel --host @1") {
            Ok(())
        } else {
            Err(said)
        }
    });
}

/// Board 27's "Rename (alias)…" (D4e): `daneel alias` changes what the bar shows for a host in the running service, with no restart (which
/// would forget its snoozes): from the command line, and from tmux's prompt, whose text no shell reads. The lab's shared file is a
/// config.json, which is not written: the alias goes to local.toml, and that is said.
#[test]
fn a_host_alias_without_a_restart() {
    let Some(l) = Lab::bar("alias", POLL, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    for (k, v) in [
        ("XDG_CONFIG_HOME", l.h.path("c")),
        ("XDG_RUNTIME_DIR", l.h.runtime().to_path_buf()),
    ] {
        t(&["set-environment", "-g", k, &v.display().to_string()]);
    }
    t(&[
        "set-option",
        "-g",
        "@daneel_panel_cmd",
        "display-message 'panel @ARGS@'",
    ]);
    let client = t(&["list-clients", "-F", "#{client_name}"])
        .lines()
        .next()
        .expect("a client")
        .to_owned();
    let ms = Duration::from_millis;
    let var = |k: &str| t(&["show-environment", "-gh", k]);
    let bar_has = |what: &str, want: &str| {
        daneel_lab::until(what, ms(5000), ms(20), || {
            let h = var("DANEEL_HOSTS");
            if h.contains(want) { Ok(()) } else { Err(h) }
        });
    };
    let alias = |args: &[&str]| {
        let out = l
            .daneel(&[&["alias"], args].concat())
            .output()
            .expect("run");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    // from the command line: the chip and the view tabs' records, in the running service
    let (ok, said, err) = alias(&["host-a", "lap top"]);
    assert!(ok, "{err}");
    assert!(
        said.contains("host-a · shown as lap top") && said.contains("local.toml"),
        "{said}"
    );
    assert!(
        !said.contains("when the service runs"),
        "the running service took it: {said}"
    );
    bar_has("the alias on the bar", " lap top#{?");
    assert!(var("DANEEL_ALIASES").contains("␞host-a␟lap top␞"));
    let local = std::fs::read_to_string(l.h.path("c/daneel/local.toml")).expect("local.toml");
    assert!(local.contains("lap top"), "{local}");
    // as it is shown, with no argument
    assert_eq!(alias(&["host-a"]).1, "lap top\n");
    // what is no alias is refused, and changes nothing
    let (ok, _, err) = alias(&["host-a", "a#{b}"]);
    assert!(!ok && err.contains("12 columns"), "{err}");
    // from the host menu's r: tmux's prompt with the alias in it; what is typed reaches daneel as it is (a shell would have run $(id))
    let out = l
        .daneel(&["menu", "host", "@1", "3"])
        .env("DANEEL_CLIENT", &client)
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let keys = |k: &[&str]| t(&[&["send-keys", "-K", "-c", &client], k].concat());
    let screens = || {
        (0..2)
            .map(|w| {
                l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")])
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let shows = |what: &str, want: &str| {
        daneel_lab::until(what, ms(3000), ms(20), || {
            let s = screens();
            if s.contains(want) { Ok(()) } else { Err(s) }
        });
    };
    shows("the host menu", "Rename (alias)");
    keys(&["r"]);
    shows("the prompt", "alias of host-a");
    keys(&["C-u"]);
    keys(&["-l", "a\"b $(id) c"]);
    keys(&["Enter"]);
    bar_has("the typed alias", " a\"b $(id) c#{?");
    assert!(var("DANEEL_ALIASES").contains("␞host-a␟a\"b $(id) c␞"));
    daneel_lab::until("the prompt's variable gone", ms(3000), ms(20), || {
        let all = t(&["show-environment", "-gh"]);
        if all.contains("DANEEL_ALIAS_IN") {
            Err(all)
        } else {
            Ok(())
        }
    });
    // empty: its name again
    let (ok, said, err) = alias(&["host-a", ""]);
    assert!(
        ok && said.contains("host-a · shown by its name"),
        "{said} {err}"
    );
    bar_has("the name again", " host-a#{?");
    assert_eq!(var("DANEEL_ALIASES").trim_end(), "DANEEL_ALIASES=␞");
    // audits D4e: % goes through strftime and is refused; --config is one file, not where a change goes
    let (ok, _, err) = alias(&["host-a", "%s"]);
    assert!(!ok && err.contains("without # or %"), "{err}");
    let other = l.h.path("other.json");
    std::fs::write(&other, r#"{"hosts":{"host-a":{}}}"#).expect("write");
    let out = l
        .daneel(&[
            "--config",
            &other.display().to_string(),
            "alias",
            "host-a",
            "x",
        ])
        .output()
        .expect("run");
    assert!(
        !out.status.success()
            && String::from_utf8_lossy(&out.stderr).contains("--config is one file")
    );
    // a ~ first and a comma come back whole in the prompt: ⏎ on it keeps them (the prompt did not open for `~…`; -I was cut at the comma)
    let (ok, _, err) = alias(&["host-a", "~a,b"]);
    assert!(ok, "{err}");
    // as the variable has it: a chip that a client can hide is a branch, where a comma is #,
    bar_has("~ and a comma", "~a#,b #[nobold]");
    let out = l
        .daneel(&["menu", "host", "@1", "3"])
        .env("DANEEL_CLIENT", &client)
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    shows("the host menu again", "Rename (alias)");
    keys(&["r"]);
    shows("the prompt with ~a,b", "~a,b");
    keys(&["Enter"]);
    daneel_lab::until("the prompt's variable gone again", ms(3000), ms(20), || {
        let all = t(&["show-environment", "-gh"]);
        if all.contains("DANEEL_ALIAS_IN") {
            Err(all)
        } else {
            Ok(())
        }
    });
    assert!(
        var("DANEEL_ALIASES").contains("␞host-a␟~a,b␞"),
        "{}",
        var("DANEEL_ALIASES")
    );
    // a refused one from the prompt is said to the client (its output goes nowhere: audit of the hand check D4, it was silent)
    let out = l
        .daneel(&["menu", "host", "@1", "3"])
        .env("DANEEL_CLIENT", &client)
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    shows("the host menu a third time", "Rename (alias)");
    keys(&["r"]);
    shows("the prompt again", "alias of host-a");
    keys(&["C-u"]);
    keys(&["-l", "%s"]);
    keys(&["Enter"]);
    // these clients have no hosts line: the service tells them by tmux's message, which is in the client's log
    daneel_lab::until("the refusal told", ms(5000), ms(20), || {
        let said = t(&["show-messages", "-t", &client]);
        // the log has the command: its # doubled, as tmux draws a message
        if said.contains("without ## or %") {
            Ok(())
        } else {
            Err(said)
        }
    });
    assert!(var("DANEEL_ALIASES").contains("␞host-a␟~a,b␞"), "unchanged");
}

/// docs/img/main.png: the counts are always as wide, whatever they say, and every host has its chip.
#[test]
fn the_bar_of_the_pictures() {
    let Some(l) = Lab::bar("pics", POLL, true) else {
        return;
    };
    let counts = format!("{BAR_COUNTS}│ here");
    for (option, value) in [
        ("status", "2"),
        ("status-format[0]", &counts),
        ("status-format[1]", BAR_HOSTS),
    ] {
        l.h.tmux("host-c", &["set-option", "-g", option, value]);
    }
    let client =
        l.h.tmux("host-c", &["list-clients", "-F", "#{client_name}"]);
    for c in client.lines() {
        l.h.tmux("host-c", &["refresh-client", "-S", "-t", c]);
    }
    let lines = || {
        let t = l.h.tmux("outer", &["capture-pane", "-p", "-t", "main:0"]);
        let n = t.lines().count();
        let mut last = t.lines().skip(n.saturating_sub(2)).map(str::to_owned);
        (
            last.next().unwrap_or_default(),
            last.next().unwrap_or_default(),
        )
    };
    let wait = |what: &str, pred: &dyn Fn(&str, &str) -> bool| {
        daneel_lab::until(
            what,
            Duration::from_secs(20),
            Duration::from_millis(5),
            || {
                let (a, b) = lines();
                if pred(&a, &b) {
                    Ok(())
                } else {
                    Err(format!("\n{a}\n{b}"))
                }
            },
        )
    };
    let at = |a: &str| a.split('│').next().map_or(0, |s| s.chars().count());
    wait("no service", &|a, b| {
        a.starts_with("\u{e0b6}daneel ?\u{e0b4}     │ here")
            && b.starts_with("daneel is not running")
    });
    let _s = l.service();
    wait("nothing waits", &|a, b| {
        a.starts_with("\u{e0b6}!0 ✗0 ✓0 ⧗0\u{e0b4}  │ here")
            && b.starts_with("hosts  host-a ●   host-b ●   host-c here ")
    });
    for (host, set, pill, chip) in [
        ("host-c", "ask", "!1 ✗0 ✓0 ⧗0", "host-c here  ! 1 asks "),
        ("host-a", "busy", "!1 ✗0 ✓0 ⧗1", "host-a ●  ⧗1 working "),
        ("host-b", "error", "!1 ✗1 ✓0 ⧗1", "host-b ●  ✗1 error "),
        ("host-b", "done", "!1 ✗0 ✓1 ⧗1", "host-b ●  ✓1 unseen "),
    ] {
        l.set_state(host, set);
        wait(pill, &|a, b| {
            assert_eq!(at(a), BAR_COUNTS_WIDTH, "{a}");
            a.starts_with(&format!("\u{e0b6}{pill}\u{e0b4}  │ here")) && b.contains(chip)
        });
    }
}

/// A click on every cell of the bar's two lines, at 45, 64 and 120 columns, the counts as the deployed bar has them (` #[range=user|daneel]` before
/// them): each count opens its own panel, from its mark on; what is not Daneel's is no range of its. tmux 3.7b draws a range's border one cell late,
/// so the `!` right after the cap was the outer range's (found by hand on a real bar: ba4fcbe; P1-3 of the methodology handoff made it every cell).
#[test]
fn a_click_on_each_count() {
    let Some(l) = Lab::bar("click", POLL, true) else {
        return;
    };
    let line = format!(" #[range=user|daneel]{BAR_COUNTS}#[norange] │ here");
    for (option, value) in [
        ("status", "2"),
        ("status-format[0]", line.as_str()),
        ("status-format[1]", BAR_HOSTS),
        ("mouse", "on"),
    ] {
        l.h.tmux("host-c", &["set-option", "-g", option, value]);
    }
    // Clicks close together are double and triple clicks to tmux.
    for key in [
        "MouseDown1Status",
        "DoubleClick1Status",
        "TripleClick1Status",
    ] {
        l.h.tmux(
            "host-c",
            &[
                "bind-key",
                "-n",
                key,
                "set-option",
                "-gF",
                "@hit",
                "#{mouse_status_range}",
            ],
        );
    }
    // A click on no range is a StatusDefault one (tmux): "-" for that.
    for key in [
        "MouseDown1StatusDefault",
        "DoubleClick1StatusDefault",
        "TripleClick1StatusDefault",
    ] {
        l.h.tmux(
            "host-c",
            &["bind-key", "-n", key, "set-option", "-g", "@hit", "-"],
        );
    }
    let _s = l.service();
    l.set_state("host-c", "ask");
    l.set_state("host-a", "busy");
    let rows = || -> usize {
        l.h.tmux(
            "outer",
            &["display-message", "-p", "-t", "main:0", "#{pane_height}"],
        )
        .parse()
        .expect("height")
    };
    // The bar's two lines, the last rows of the outer pane.
    let lines = || {
        let t = l.h.tmux("outer", &["capture-pane", "-p", "-t", "main:0"]);
        let all: Vec<&str> = t.lines().collect();
        let n = all.len();
        (
            all.get(n.wrapping_sub(2)).copied().unwrap_or("").to_owned(),
            all.last().copied().unwrap_or("").to_owned(),
        )
    };
    let click = |x: usize, y: usize| {
        l.h.tmux("host-c", &["set-option", "-g", "@hit", "none"]);
        for e in ['M', 'm'] {
            let ev = format!("\x1b[<0;{x};{y}{e}");
            l.h.tmux("outer", &["send-keys", "-t", "main:0", "-l", &ev]);
        }
        let what = format!("a click at column {x}, row {y}");
        daneel_lab::until(
            &what,
            Duration::from_secs(5),
            Duration::from_millis(5),
            || {
                let hit = l.h.tmux("host-c", &["show-options", "-gv", "@hit"]);
                if hit != "none" { Ok(hit) } else { Err(hit) }
            },
        )
    };
    l.h.tmux("outer", &["set-option", "-g", "window-size", "manual"]);
    for width in [45, 64, 120] {
        l.h.tmux(
            "outer",
            &[
                "resize-window",
                "-t",
                "main:0",
                "-x",
                &width.to_string(),
                "-y",
                "24",
            ],
        );
        let (a, b) = daneel_lab::until(
            "the counts drawn",
            Duration::from_secs(20),
            Duration::from_millis(5),
            || {
                let (a, b) = lines();
                if a.contains("!1 ✗0 ✓0 ⧗1") && a.chars().count() <= width {
                    Ok((a, b))
                } else {
                    Err(a)
                }
            },
        );
        let rows = rows();
        // What each cell of the counts line belongs to: a count's mark and its digits to its state; the caps as measured (3.7b draws a range's
        // border one cell late: the left cap is no range's there, and the right one the last count's); a blank between two to either.
        let cells: Vec<char> = a.chars().collect();
        let mut own: Vec<Vec<&str>> = Vec::with_capacity(cells.len());
        let mut state = "";
        let mut past = false;
        for &c in &cells {
            own.push(match c {
                '\u{e0b6}' => vec!["daneel-asks", "-"],
                '!' => {
                    state = "daneel-asks";
                    vec![state]
                }
                '✗' => {
                    state = "daneel-error";
                    vec![state]
                }
                '✓' => {
                    state = "daneel-done";
                    vec![state]
                }
                '⧗' => {
                    state = "daneel-working";
                    vec![state]
                }
                '0'..='9' | '+' if !past && !state.is_empty() => vec![state],
                '\u{e0b4}' => {
                    past = true;
                    vec!["daneel-working", "daneel"]
                }
                ' ' if past => vec!["daneel", "-"],
                ' ' => Vec::new(),
                _ => vec!["-"],
            });
        }
        // A blank between two takes either neighbour's; before the pill, none.
        for x in 0..own.len() {
            if own[x].is_empty() {
                let left = own[..x]
                    .iter()
                    .rev()
                    .find(|o| !o.is_empty())
                    .cloned()
                    .unwrap_or_else(|| vec![""]);
                let right = own[x + 1..]
                    .iter()
                    .find(|o| !o.is_empty())
                    .cloned()
                    .unwrap_or_else(|| vec![""]);
                own[x] = left.into_iter().chain(right).collect();
            }
        }
        let mut wrong = Vec::new();
        for (x, want) in own.iter().enumerate() {
            let hit = click(x + 1, rows - 1);
            if !want.contains(&hit.as_str()) {
                wrong.push(format!(
                    "column {} ({:?}): {hit:?}, not one of {want:?}",
                    x + 1,
                    cells[x]
                ));
            }
        }
        assert!(
            wrong.is_empty(),
            "{width} columns, {a:?}:\n{}",
            wrong.join("\n")
        );
        // The hosts line: each chip its host's (h1, h2… in the bar's order, board 27, D4a), from the blank before its name; before the first
        // none; the cells between two chips either's (the border one cell late, as above); after the last its or none. Every cell at one
        // width (each click takes about 0.15 s, measured).
        if width != 64 {
            continue;
        }
        let hc: Vec<char> = b.chars().collect();
        // a chip's name, or the start of one cut at the line's end: with a state on host-a (⧗1 working, as the poll may have seen it or
        // not) the third chip is cut to "host" at 64 columns (found failing once in the sandbox, h3 for h2)
        let name = ['h', 'o', 's', 't', '-'];
        let starts: Vec<usize> = (1..hc.len())
            .filter(|&x| {
                hc[x - 1] == ' '
                    && (hc[x..].starts_with(&name)
                        || (hc.len() - x < name.len() && name.starts_with(&hc[x..])))
            })
            .collect();
        // (the name of this machine at the right end is no chip)
        let starts = &starts[..starts.len().min(3)];
        assert!(starts.len() >= 2, "the chips of {b:?}");
        let end = hc.iter().rposition(|c| *c != ' ').unwrap_or(0);
        let mut wrong = Vec::new();
        for (x, c) in hc.iter().enumerate() {
            // the chip whose name starts at or after this cell's next one: its blank before the name is its own
            let i = starts.iter().rposition(|&s| s <= x + 1);
            let mut want: Vec<String> = match i {
                None => vec!["-".into()],
                Some(i) => vec![format!("h{}", i + 1)],
            };
            // the two cells before a chip's blank, and its border: either neighbour's
            if let Some(n) = starts.iter().position(|&s| s > x + 1)
                && x + 3 >= starts[n]
            {
                want.push(format!("h{}", n + 1));
                if n == 0 {
                    want.push("-".into());
                }
            }
            if x > end {
                want.push("-".into());
            }
            // 64 columns: a chip is its name and a glyph (board 48), so the blanks after one are the line's
            if i.is_some_and(|i| x > starts[i] + 7 && (*c == ' ' || i + 1 == starts.len())) {
                want.push("-".into());
            }
            let hit = click(x + 1, rows);
            if !want.contains(&hit) {
                wrong.push(format!(
                    "column {} ({c:?}): {hit:?}, not one of {want:?}",
                    x + 1
                ));
            }
        }
        assert!(
            wrong.is_empty(),
            "{width} columns, the hosts line {b:?}:\n{}",
            wrong.join("\n")
        );
    }
}

/// Board 47 (D5e): the desktop's notification, through notify-send and busctl as the service finds them on its PATH (here fakes that note
/// their arguments). An ask is shown once it waited notify.delay_s; a done window a client shows is not; an answer closes it; a restarted
/// service adopts what was shown instead of sending it again, and closes it; a close that fails keeps the id, so the next one replaces it.
/// A clean stop (SIGTERM, as a reload) closes it, and the service after it does not tell the done one again.
#[test]
fn the_desktop_is_told_what_waits() {
    let Some(l) = Lab::with("notify", POLL, &["host-c", "outer"], |h| {
        format!("{},\"notify\":{{\"delay_s\":1}}", own(true)(h))
    }) else {
        return;
    };
    let said = l.h.path("notified");
    // busctl fails once while this file is there
    let fail = l.h.path("fail-close");
    let fail_once = format!("if [ -f '{0}' ]; then rm '{0}'; exit 1; fi", fail.display());
    for (name, out) in [("notify-send", "echo 7"), ("busctl", fail_once.as_str())] {
        let file = l.h.path("guard").join(name);
        daneel_lab::write_program(
            &file,
            &format!(
                "#!/bin/sh\necho \"{name} $*\" >>'{}'\n{out}\n",
                said.display()
            ),
        );
    }
    l.h.tmux("outer", &["set-option", "-g", "remain-on-exit", "on"]);
    l.h.tmux("outer", &["new-window", "-d"]);
    l.attach();
    let lines = || std::fs::read_to_string(&said).unwrap_or_default();
    let wait = |what: &str, pred: &dyn Fn(&str) -> bool| {
        daneel_lab::until(
            what,
            Duration::from_secs(15),
            Duration::from_millis(20),
            || {
                let t = lines();
                if pred(&t) { Ok(()) } else { Err(t) }
            },
        )
    };
    // this machine's window that both clients show: done there is seen, not sent
    l.set_state("host-c", "done");
    let service = l.service();
    l.set_state("host-a", "ask");
    wait("the ask shown", &|t| {
        t.contains("-a daneel -p -u critical -- host-a · tab 0 claude asks")
    });
    l.set_state("host-a", "busy");
    wait("closed", &|t| {
        t.contains("busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications CloseNotification u 7")
    });
    l.set_state("host-a", "error");
    wait("the error shown", &|t| {
        t.contains("-u normal -- host-a · tab 0 claude error")
    });
    // a close that fails keeps the id: what comes next replaces it (-r), not a second one beside it
    std::fs::write(&fail, "").expect("write");
    l.set_state("host-a", "busy");
    wait("the close failed", &|t| {
        t.matches("CloseNotification u 7").count() == 2
    });
    l.set_state("host-a", "ask");
    wait("the ask in its place", &|t| {
        t.contains("-r 7 -- host-a · tab 0 claude asks")
    });
    // a restart: what was shown is adopted, not sent again, and closed when it goes
    drop(service);
    let mut service = l.service();
    l.wait("both hosts", served);
    std::thread::sleep(Duration::from_secs(3)); // sleep: three of the notification thread's seconds, past notify.delay_s
    l.set_state("host-a", "busy");
    wait("closed after the restart", &|t| {
        t.matches("CloseNotification u 7").count() == 3
    });
    let t = lines();
    assert_eq!(t.matches("notify-send").count(), 3, "{t}");
    // done is told once; its next finish is collected (notify.done_group_s), an ask is not held by it
    l.set_state("host-a", "done");
    wait("the done one", &|t| {
        t.contains("-u normal -- host-a · tab 0 claude done")
    });
    // a clean restart: the way out closes it, and what was told is kept for the next service, which does not tell it again
    stop_with(&mut service, "-TERM");
    wait("closed on the way out", &|t| {
        t.matches("CloseNotification u 7").count() == 4
    });
    let _service = l.service();
    l.wait("both hosts", served);
    std::thread::sleep(Duration::from_secs(3)); // sleep: three of the notification thread's seconds, past notify.delay_s
    assert_eq!(lines().matches("notify-send").count(), 4, "{}", lines());
    // its next finish is told (notify.done_group_s starts again with the service)
    l.set_state("host-a", "busy");
    std::thread::sleep(Duration::from_secs(3)); // sleep: three of the notification thread's seconds, so that it sees the pane work
    l.set_state("host-a", "done");
    wait("the next finish", &|t| {
        t.matches("notify-send").count() == 5
    });
    l.set_state("host-a", "busy");
    wait("closed when it works again", &|t| {
        t.matches("CloseNotification u 7").count() == 5
    });
    l.set_state("host-a", "done");
    std::thread::sleep(Duration::from_secs(3)); // sleep: three of the notification thread's seconds, past notify.delay_s
    assert_eq!(lines().matches("notify-send").count(), 5, "{}", lines());
    l.set_state("host-a", "ask");
    wait("the ask", &|t| t.matches("claude asks").count() == 3);
    let t = lines();
    assert_eq!(t.matches("notify-send").count(), 6, "{t}");
    assert!(!t.contains("host-c"), "{t}");
}

/// The same without a service, and with doctor.
#[test]
fn this_machine_needs_no_ssh() {
    let Some(l) = Lab::with("local", POLL, &["host-c"], own(false)) else {
        return;
    };
    l.set_state("host-c", "ask");
    let (_, v) = l.ls();
    assert!(
        source(&v) == Some("hosts") && state(&v, "host-c") == Some("blocked"),
        "{v}"
    );
    let doctor = || {
        let o = l.daneel(&["--json", "doctor"]).output().expect("spawn");
        (o.status.code(), String::from_utf8(o.stdout).expect("utf-8"))
    };
    let (rc, out) = doctor();
    assert_eq!(rc, Some(0), "{out}");
    assert_eq!(l.calls("host-c"), 0);
    // Frozen, it holds up neither itself for long nor the others.
    let frozen = l.h.freeze_tmux("host-c");
    let (took, v) = l.ls();
    assert!(
        took < Duration::from_secs(6) && !ok(&v, "host-c") && ok(&v, "host-a"),
        "{took:?} {v}"
    );
    frozen.resume();
    l.h.stop_tmux("host-c");
    let (rc, out) = doctor();
    assert!(rc == Some(3) && out.contains("tmux_down"), "{rc:?} {out}");
    let (_, v) = l.ls();
    assert!(
        ok(&v, "host-c") && host(&v, "host-c").and_then(|h| h.get("server")) == Some(&Value::Null),
        "{v}"
    );
}

/// What people put in their tmux configuration is what the tests draw.
#[test]
fn the_documented_format_is_this_one() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let doc = std::fs::read_to_string(format!("{root}/docs/configuration.md")).expect("read");
    assert!(doc.contains(&format!("'{BAR_FORMAT}'")));
    for f in [BAR_COUNTS, BAR_HOSTS] {
        assert!(doc.contains(f), "{f}");
    }
    assert!(doc.contains(&format!("a pill that is {BAR_COUNTS_WIDTH} columns wide")));
}

#[test]
fn nothing_is_pushed_unless_told_to() {
    let Some(l) = Lab::bar("bar2", POLL, false) else {
        return;
    };
    let _s = l.service();
    l.set_state("host-a", "ask");
    l.wait_status("the change", |s| s == "!1\n");
    std::thread::sleep(Duration::from_millis(700)); // sleep: a few polls in which nothing may be pushed
    l.both_show("daneel ?");
    let env = l.h.tmux("host-c", &["show-environment", "-gh"]);
    assert!(!env.contains("DANEEL_"), "{env}");
}

/// A line whose service is gone does not stay for good, one whose service runs does not run out.
#[test]
fn the_line_is_only_as_good_as_its_service() {
    let Some(l) = Lab::bar("bar3", POLL, true) else {
        return;
    };
    l.set_state("host-a", "ask");
    // bar.rows_max: the layout (here a script that counts its runs) runs again when the one there was made for another value, and only then.
    let (ran, layout) = (l.h.path("rows-ran"), l.h.path("rows.sh"));
    daneel_lab::write_program(&layout, &format!("#!/bin/sh\necho >>{}\n", ran.display()));
    let layout = layout.to_str().unwrap();
    l.h.tmux("host-c", &["set-option", "-g", "@daneel_rows", layout]);
    l.h.tmux(
        "host-c",
        &["set-option", "-g", "@daneel_rows_at", "3/24/side"],
    );
    let runs = || std::fs::read_to_string(&ran).map_or(0, |t| t.lines().count());
    let s = l.service();
    l.both_show("!1");
    let t0 = Instant::now();
    while runs() == 0 && t0.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(50)); // sleep: run-shell -b runs it after the push returned
    }
    assert!(runs() > 0, "the layout was not run again for 3 → 4");
    l.h.tmux(
        "host-c",
        &["set-option", "-g", "@daneel_rows_at", "4/24/side"],
    );
    std::thread::sleep(Duration::from_millis(300)); // sleep: a run of a push before it ends
    let settled = runs();
    // What the tmux side reads of the settings comes with the line (snooze.minutes, bar.ctx.*; here their defaults).
    for (k, v) in [
        ("SNOOZE_M", "15"),
        ("CTX_SHOW", "1"),
        ("CTX_WARN", "85"),
        ("AWAY_S", "8"),
        ("CLOCK", "1"),
        ("KEY_STRIP", "1"),
        ("DRAG_CELLS", "2"),
        ("DRAG_EDGE", "25"),
        ("DRAG_DWELL", "350"),
        ("DROP_FLASH", "200"),
        ("PANEL_W", "66"),
        ("PANEL_H", "68"),
        ("COUNTS_CLICK", "1"),
        ("RIGHT_MENU", "1"),
        ("DOUBLE_CLICK", "1"),
        ("DRAG_ON", "1"),
        ("AWAY_ON", "1"),
        ("ROWS_MAX", "4"),
        ("MOTION", "full"),
        // ui.lang auto, decided from the tmux server's locale, which the lab pins to English
        ("LANG", "en"),
    ] {
        let m = l.h.tmux(
            "host-c",
            &["show-environment", "-gh", &format!("DANEEL_{k}")],
        );
        assert_eq!(m.trim_end(), format!("DANEEL_{k}={v}"));
    }
    let first = l.until();
    assert!((now() + 15..=now() + 31).contains(&first));
    std::thread::sleep(Duration::from_secs(12)); // sleep: the line's end is renewed only as time passes
    assert!(l.until() > first, "not renewed");
    assert_eq!(runs(), settled, "the layout ran again for 4 → 4");
    drop(s);
    l.h.tmux("host-c", &["set-option", "-g", "status-interval", "1"]);
    std::thread::sleep(Duration::from_millis(1500)); // sleep: a redraw or two at the new status-interval, which must change nothing
    l.both_show("!1");
    // As if the half minute had passed.
    let past = (now() - 1).to_string();
    l.h.tmux("host-c", &["set-environment", "-gh", "DANEEL_UNTIL", &past]);
    l.both_show("daneel ?");
}

/// Release check of f893cde: after a stop the bar had the old counts for half a minute. A service that is told to stop takes them away at once,
/// with a tmux that draws by itself every 15 s only; one that is killed cannot. A restart (a reload, Apply) shows no gap.
#[test]
fn a_service_that_is_stopped_takes_its_line_away() {
    let Some(l) = Lab::bar("barstop", POLL, true) else {
        return;
    };
    l.set_state("host-a", "ask");
    l.h.tmux("host-c", &["set-option", "-g", "status-interval", "15"]);
    let mut s = l.service();
    l.both_show("!1");
    // the next one comes at once
    stop_with(&mut s, "-TERM");
    drop(s);
    let mut s = l.service();
    let from = Instant::now();
    while from.elapsed() < Duration::from_secs(4) {
        for w in 0..2 {
            let bar = l.bar_of(w);
            assert_ne!(
                bar.as_deref(),
                Some("daneel ?"),
                "after {:?}",
                from.elapsed()
            );
        }
        std::thread::sleep(Duration::from_millis(20)); // sleep: looks at the bar again, for the whole of what the last service left
    }
    l.both_show("!1");
    // nobody comes
    let took = stop_with(&mut s, "-TERM");
    assert!(took < Duration::from_secs(1), "{took:?}");
    let from = Instant::now();
    l.both_show("daneel ?");
    assert!(
        from.elapsed() < Duration::from_secs(4),
        "{:?}",
        from.elapsed()
    );
    // a killed one leaves its line, for as long as it is good
    drop(s);
    let mut s = l.service();
    l.both_show("!1");
    s.0.kill().expect("kill");
    std::thread::sleep(Duration::from_millis(2500)); // sleep: longer than a stop leaves it
    l.both_show("!1");
}

/// The same without the desktop's notifications: the stop is heard for the bar alone (audit: a mutation that heard it only for the desktop
/// lived).
#[test]
fn a_service_without_the_desktop_takes_its_line_away_too() {
    let Some(l) = Lab::with("barstopnd", POLL, &["host-c", "outer"], |h| {
        format!("{},\"notify\":{{\"providers\":[\"tmux\"]}}", own(true)(h))
    }) else {
        return;
    };
    l.h.tmux("outer", &["set-option", "-g", "remain-on-exit", "on"]);
    l.h.tmux("outer", &["new-window", "-d"]);
    l.attach();
    l.set_state("host-a", "ask");
    l.h.tmux("host-c", &["set-option", "-g", "status-interval", "15"]);
    let mut s = l.service();
    l.both_show("!1");
    let took = stop_with(&mut s, "-TERM");
    assert!(took < Duration::from_secs(1), "{took:?}");
    let from = Instant::now();
    l.both_show("daneel ?");
    assert!(
        from.elapsed() < Duration::from_secs(4),
        "{:?}",
        from.elapsed()
    );
}

/// A tmux server that does not answer holds up a stop for seconds, not for the ten that systemd waits before it kills (a push in flight and the
/// last word each wait one).
#[test]
fn a_frozen_tmux_does_not_hold_a_stop() {
    let Some(l) = Lab::bar("barfrozen", POLL, true) else {
        return;
    };
    let mut s = l.service();
    l.wait_bar(0, "a line", |b| b != Some("daneel ?"));
    let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
    let signal = |s: &str| {
        daneel_lab::assert_ok(
            &std::process::Command::new("kill")
                .args([s, pid.trim()])
                .output()
                .expect("kill"),
        )
    };
    signal("-STOP");
    let took = stop_with(&mut s, "-TERM");
    signal("-CONT");
    assert!(took < Duration::from_secs(4), "{took:?}");
}

/// A toast whose reveal the bar's tmux could not take (its server stopped from before the toast to well past it, as a busy machine holds one)
/// still ends whole once the server goes on, while the toast lives: no late write of an earlier frame stays over the last one. The audit's
/// hypothesis for a driven test that saw only the reveal's second frame for a toast's whole life (a timed-out frame-2 write run after
/// frame 3), made to happen on purpose.
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "kill -STOP and -CONT of the lab's own server return at once"
)]
fn a_stopped_bar_server_still_ends_with_the_whole_toast() {
    let Some(l) = Lab::bar("toastlate", POLL, true) else {
        return;
    };
    l.h.tmux(
        "host-c",
        &["set-option", "-g", "status-right-length", "200"],
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-g",
            "status-right",
            &format!("[{BAR_HOSTS}]"),
        ],
    );
    let _service = l.service();
    l.wait("both hosts", served);
    let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
    let signal = |s: &str| {
        daneel_lab::assert_ok(
            &std::process::Command::new("kill")
                .args([s, pid.trim()])
                .output()
                .expect("kill"),
        )
    };
    // the server goes on whatever happens below, a failure too
    struct Cont(String);
    impl Drop for Cont {
        fn drop(&mut self) {
            let _ = std::process::Command::new("kill")
                .args(["-CONT", self.0.trim()])
                .status();
        }
    }
    signal("-STOP");
    let cont = Cont(pid.clone());
    l.set_state("host-a", "ask");
    l.wait("host-a's ask, seen by the service", |v| {
        state(v, "host-a") == Some("blocked")
    });
    // the reveal's three frames are due within 48 ms, and a push waits 1 s for tmux: held past both, then let go while the toast lives
    std::thread::sleep(Duration::from_millis(300)); // sleep: the server stopped through the reveal, the time being made
    drop(cont);
    let whole = "asks · prefix a goes there";
    let mut seen: Vec<String> = Vec::new();
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        let t =
            l.h.tmux("host-c", &["display-message", "-p", "#{DANEEL_TOAST}"]);
        if t.contains(whole) {
            return;
        }
        if !t.trim().is_empty() && !seen.contains(&t) {
            seen.push(t);
        }
        std::thread::sleep(Duration::from_millis(10)); // sleep: sampled, every value the bar takes is kept for the failure
    }
    panic!("the whole toast never came after the server went on: {seen:?}");
}

/// ANSWER d5e (2), board 47: an ask or error that is new is a toast on the hosts line, "· prefix a goes there", for each client that
/// does not look at that pane: not the client whose window is this machine's pane, nor the one whose window is a view tab of another
/// machine's pane (@daneel_target); notify.on leaves a kind out (and only that kind).
#[test]
fn a_new_ask_is_a_toast() {
    let Some(l) = Lab::bar("agtoast", POLL, true) else {
        return;
    };
    // toasts go to the clients whose bar has the hosts line
    l.h.tmux(
        "host-c",
        &["set-option", "-g", "status-right-length", "200"],
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-g",
            "status-right",
            &format!("[{BAR_HOSTS}]"),
        ],
    );
    // client b looks at another session; client a at main:0, marked as a view tab of host-a's pane
    let clients = l.h.tmux(
        "host-c",
        &["list-clients", "-F", "#{client_pid} #{client_name}"],
    );
    let mut c = clients
        .lines()
        .map(|x| x.split_once(' ').expect("pid name"));
    let ((a, _), (b, b_name)) = (c.next().expect("a"), c.next().expect("b"));
    l.h.tmux("host-c", &["new-session", "-d", "-s", "side"]);
    l.h.tmux("host-c", &["switch-client", "-c", b_name, "-t", "side"]);
    let server =
        l.h.tmux("host-a", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let pane = l.h.tmux(
        "host-a",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    let target = format!(
        "host-a/{}/{}",
        server.trim(),
        pane.trim().trim_start_matches('%')
    );
    daneel_lab::view_tab(|a| l.h.tmux("host-c", a), "main:0", &target);
    let mut service = l.service();
    l.wait("both hosts", served);
    // what each client's slot shows: ␞PID␟TEXT␞…
    let of = |pid: &str| {
        let t =
            l.h.tmux("host-c", &["display-message", "-p", "#{DANEEL_TOAST}"]);
        t.split('␞')
            .find_map(|e| e.strip_prefix(pid)?.strip_prefix('␟').map(str::to_owned))
            .unwrap_or_default()
    };
    let wait = |what: &str, pid: &str, want: &str| {
        daneel_lab::until(
            what,
            Duration::from_secs(10),
            Duration::from_millis(10),
            || {
                let t = of(pid);
                if t.contains(want) { Ok(()) } else { Err(t) }
            },
        )
    };
    let never = |pid: &str, not: &str| {
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            let t = of(pid);
            assert!(!t.contains(not), "{pid}: {t}");
            std::thread::sleep(Duration::from_millis(20)); // sleep: a negative check, sampled through three polls
        }
    };
    // host-a's ask: b is told; a looks at it in its view tab
    l.set_state("host-a", "ask");
    // the whole text: a toast comes in three frames (board 22's reveal)
    wait("b told host-a's ask", b, "asks · prefix a goes there");
    assert!(of(b).contains("host-a 0 "), "{}", of(b));
    never(a, "host-a");
    // The view has ended, and the tab is one of here (pane.nix `unview`). The service must have its pane before it asks, or that is no news.
    for o in ["@daneel_host", "@daneel_target"] {
        l.h.tmux("host-c", &["set-option", "-w", "-u", "-t", "main:0", o]);
    }
    // an agent of here in front (the lab's fake: believe ends a state over another program)
    let plain = format!(
        "exec {} -c 'sleep 1000; exit 0'",
        l.h.fake_agent("host-c").display()
    );
    l.h.tmux("host-c", &["respawn-pane", "-k", "-t", "main:0", &plain]);
    // tmux gives a tab its program's name when it likes, seconds later or not at all while nobody looks, and a toast keeps the name it was made
    // with (red in two gates, 2026-12-21, the second one waiting for it): the test names the tab itself
    l.h.tmux("host-c", &["rename-window", "-t", "main:0", "sleep"]);
    l.set_state("host-c", "busy");
    l.wait("host-c's pane, working", |v| {
        let named = |h: &Value| h.to_string().contains("\"window_name\":\"sleep\"");
        state(v, "host-c") == Some("working") && host(v, "host-c").is_some_and(named)
    });
    // this machine's ask in main:0, a's window: b is told, a is not
    l.set_state("host-c", "ask");
    wait(
        "b told host-c's ask",
        b,
        "host-c 0 sleep asks · prefix a goes there",
    );
    never(a, "host-c");
    // notify.on without asks: an ask is no toast, an error is
    drop(service);
    let file = l.h.path("c/daneel/config.json");
    let text = std::fs::read_to_string(&file).expect("read");
    let text = format!(
        "{},\"notify\":{{\"on\":[\"error\"]}}}}",
        text.trim_end().strip_suffix('}').expect("an object")
    );
    std::fs::write(&file, text).expect("write");
    l.set_state("host-a", "busy");
    service = l.service();
    l.wait("both hosts again", served);
    l.set_state("host-a", "ask");
    never(b, "asks · prefix a");
    l.set_state("host-a", "error");
    wait(
        "the error told",
        b,
        "host-a 0 claude error · prefix a goes there",
    );
    drop(service);
}

/// The panel in a window of the outer server (main:2), 120x30, as a person would have it open.
fn start_panel(l: &Lab) {
    start_panel_in(l, "main:2");
}

/// The same in another window of the outer server.
fn start_panel_in(l: &Lab, window: &str) {
    let env: Vec<String> = l
        .daneel(&[])
        .get_envs()
        .map(|(k, v)| {
            format!(
                "{}={}",
                k.to_str().expect("UTF-8"),
                v.and_then(|v| v.to_str()).expect("UTF-8")
            )
        })
        .collect();
    let cmd = format!(
        "exec env {} TZ=UTC {} panel",
        env.iter()
            .map(|e| format!("'{e}'"))
            .collect::<Vec<_>>()
            .join(" "),
        env!("CARGO_BIN_EXE_daneel")
    );
    l.h.tmux("outer", &["new-window", "-d", "-t", window, &cmd]);
    l.h.tmux(
        "outer",
        &["resize-window", "-t", window, "-x", "120", "-y", "30"],
    );
}

/// The Panel phase's done-when: marking seen on one client clears it on all. Seen is the option of the pane on this machine's tmux server
/// (own.rs seen), so `x` in one panel is gone from both clients' bars and from a second panel, within the bar's bound of R1a (2.5 s).
#[test]
fn seen_on_one_client_is_seen_on_all() {
    let Some(l) = Lab::bar("seentwo", POLL, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    l.set_state("host-c", "done");
    l.both_show("✓1");
    start_panel_in(&l, "main:2");
    start_panel_in(&l, "main:3");
    let row = |w: &str| l.h.tmux("outer", &["capture-pane", "-p", "-t", w]);
    for w in ["main:2", "main:3"] {
        daneel_lab::until(
            "the done row",
            Duration::from_secs(15),
            Duration::from_millis(10),
            || {
                let t = row(w);
                if t.contains("✓ host-c 0") {
                    Ok(())
                } else {
                    Err(t)
                }
            },
        );
    }
    l.h.press_when("outer", "main:2", "✓ host-c 0", &["x"]);
    let t = Instant::now();
    let mut took = [Duration::ZERO; 2];
    for (w, d) in took.iter_mut().enumerate() {
        l.wait_bar(w, "seen", |b| b == Some(""));
        *d = t.elapsed();
    }
    daneel_lab::until(
        "the second panel",
        Duration::from_secs(15),
        Duration::from_millis(10),
        || {
            let s = row("main:3");
            if s.contains("✓ host-c 0") {
                Err(s)
            } else {
                Ok(())
            }
        },
    );
    let panel = t.elapsed();
    let bound = Duration::from_millis(2500);
    assert!(
        took.iter().all(|d| *d <= bound) && panel <= bound,
        "bars {took:?}, second panel {panel:?}"
    );
    let opt = l.h.tmux(
        "host-c",
        &["show-options", "-pqv", "-t", "main:0", "@claude"],
    );
    assert!(opt.trim() == "idle", "the pane says {opt:?}");
}

/// Shown is seen (the owner's decision, 2026-12-22): the bar's hooks (SEEN_HOOKS, as nix/tmux/bar.nix loads them) unset the done of the panes
/// on screen of a window of here that a client is shown (every pane side by side, the owner's decision of 2026-12-27; zoomed: tests/bar_grid.rs):
/// by a window switch, by a switch to its session, and when a client gains focus; on both clients' bars and in a panel. An ask, a view's tab
/// (@daneel_host, or a pane running the view command) and a window that only a control-mode client or clients without focus look at keep theirs.
#[test]
fn a_done_window_shown_is_seen() {
    let Some(l) = Lab::bar("shownseen", POLL, true) else {
        return;
    };
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    // the lab's fake agent in front of each: believe ends a done over a plain shell
    let agent = l.h.fake_agent("host-c").display().to_string();
    let conf = l.h.path("seen.conf");
    std::fs::write(&conf, SEEN_HOOKS).expect("write");
    t(&["source-file", conf.to_str().expect("UTF-8")]);
    // as tmux-sensible has it: the clients' terminals say when they gain and lose focus
    t(&["set-option", "-g", "focus-events", "on"]);
    t(&["new-window", "-d", "-t", "main:1", &agent]);
    t(&["new-window", "-d", "-t", "main:2", &agent]);
    t(&["split-window", "-d", "-t", "main:2", &agent]);
    t(&["new-window", "-d", "-t", "main:3", &agent]);
    t(&["set-option", "-w", "-t", "main:3", "@daneel_host", "host-a"]);
    // the words of a view's pane (own.rs show), which the service does not count as a pane of here; given as one string tmux would quote
    // it in pane_start_command, and PANE_FILTER's $ would not match (measured on 3.8a)
    t(&[
        "new-window",
        "-d",
        "-t",
        "main:4",
        "/bin/sh",
        "-c",
        "exec sleep 600",
        "daneel",
        "view",
        "host-a",
        "12-34",
        "5",
    ]);
    t(&["new-session", "-d", "-s", "side", &agent]);
    t(&["new-window", "-d", "-t", "side:7", &agent]);
    let set = |p: &str, s: &str| {
        t(&["set-option", "-p", "-t", p, "@claude", s]);
    };
    for p in ["main:1", "main:2.1", "main:3", "main:4", "side:7"] {
        set(p, "done");
    }
    set("main:2.0", "ask");
    let state = |p: &str| t(&["show-options", "-pqv", "-t", p, "@claude"]);
    let _s = l.service();
    l.both_show("!1 ✓4");
    start_panel(&l);
    panel_wait(&l, "the done rows", &|p| {
        p.contains("✓ host-c main:1 claude") && p.contains("✓ host-c side:7 claude")
    });

    // a window switch in the session both clients look at
    t(&["select-window", "-t", "main:1"]);
    l.both_show("!1 ✓3");
    panel_wait(&l, "the row of the window shown gone", &|p| {
        !p.contains("✓ host-c main:1 claude")
            && p.contains("✓ host-c side:7 claude")
            && p.contains("✓ host-c main:2 claude")
    });
    assert_eq!(state("main:1"), "idle");
    for w in ["main:2", "main:3", "main:4"] {
        t(&["select-window", "-t", w]);
    }
    // main:2's inactive pane is on screen beside its asking one: seen
    l.both_show("!1 ✓2");
    // a control-mode client in the other session: a window switch there is seen by nobody
    let control = format!(
        "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} -C attach -t side",
        l.h.path("host-c/tmux").display()
    );
    l.h.tmux("outer", &["new-window", "-d", "-t", "main:5", &control]);
    until(
        "the control-mode client",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let c = t(&[
                "list-clients",
                "-F",
                "#{client_session} #{client_control_mode}",
            ]);
            if c.contains("side 1") { Ok(()) } else { Err(c) }
        },
    );
    // a hook of a command from outside runs in the server's own queue before the next command comes in (hooks.c, server.c, 3.8a)
    t(&["select-window", "-t", "side:7"]);
    assert_eq!(
        state("side:7"),
        "done",
        "shown to a control-mode client only"
    );
    // a client switched to that session is shown it; the hooks of the switches before it have run by then (one queue, in order)
    let a = l.h.tmux(
        "outer",
        &["display-message", "-p", "-t", "main:0", "#{pane_tty}"],
    );
    t(&["switch-client", "-c", &a, "-t", "side"]);
    l.both_show("!1 ✓1");
    panel_wait(&l, "the row of the session's window gone", &|p| {
        !p.contains("✓ host-c side:7 claude")
    });
    let kept = ["main:2.0", "main:2.1", "main:3", "main:4", "side:7"].map(state);
    assert_eq!(kept, ["ask", "idle", "done", "done", "idle"]);

    // neither client has focus: a done window shown is not seen until one gains it
    set("main:1", "done");
    l.both_show("!1 ✓2");
    for w in ["main:0", "main:1"] {
        l.h.press_when("outer", w, "!1 ✓2", &["-H", "1b", "5b", "4f"]);
    }
    until(
        "no client with focus",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let c = t(&["list-clients", "-F", "#{client_flags}"]);
            if c.lines()
                .all(|f| !f.contains("focused") || f.contains("control-mode"))
            {
                Ok(())
            } else {
                Err(c)
            }
        },
    );
    t(&["select-window", "-t", "main:1"]);
    assert_eq!(state("main:1"), "done", "shown to a client without focus");
    l.h.press_when("outer", "main:1", "!1 ✓2", &["-H", "1b", "5b", "49"]);
    l.both_show("!1 ✓1");
    assert_eq!(state("main:1"), "idle");
}

/// prefix b to a place whose pane is not its window's active one (audit of shown-seen, L1): the pane it lands on is seen. As `switch-client ;
/// select-pane` the hook saw the window with its old active pane. Since every pane on screen is seen (2026-12-27), the one beside it too.
#[test]
fn prefix_b_sees_the_pane_it_lands_on() {
    let Some(l) = Lab::bar("backseen", POLL, true) else {
        return;
    };
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    let conf = l.h.path("seen.conf");
    std::fs::write(&conf, SEEN_HOOKS).expect("write");
    t(&["source-file", conf.to_str().expect("UTF-8")]);
    t(&["new-window", "-d", "-t", "main:2", "/bin/sh"]);
    t(&["split-window", "-d", "-t", "main:2", "/bin/sh"]);
    for p in ["main:2.0", "main:2.1"] {
        t(&["set-option", "-p", "-t", p, "@claude", "done"]);
    }
    // where the chain of client A began, as `place` writes it: the pane beside the window's active one
    let a = l.h.tmux(
        "outer",
        &["display-message", "-p", "-t", "main:0", "#{pane_tty}"],
    );
    let pid = t(&["display-message", "-p", "-c", &a, "#{client_pid}"]);
    let to = t(&[
        "display-message",
        "-p",
        "-t",
        "main:2.1",
        "#{session_id}:#{window_id}.#{pane_id}",
    ]);
    t(&["set-environment", "-gh", &format!("DANEEL_BACK_{pid}"), &to]);
    let env: Vec<String> = l
        .daneel(&[])
        .get_envs()
        .map(|(k, v)| {
            format!(
                "'{}={}'",
                k.to_str().expect("UTF-8"),
                v.and_then(|v| v.to_str()).expect("UTF-8")
            )
        })
        .collect();
    let back = format!(
        "DANEEL_CLIENT='#{{client_name}}' exec env {} {} back",
        env.join(" "),
        env!("CARGO_BIN_EXE_daneel")
    );
    t(&["bind-key", "b", "run-shell", "-b", &back]);
    l.h.press_when("outer", "main:0", "[daneel ?]", &["C-b", "b"]);
    let state = |p: &str| t(&["show-options", "-pqv", "-t", p, "@claude"]);
    until(
        "the pane b went to, seen",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let s = state("main:2.1");
            if s.trim() == "idle" {
                Ok(())
            } else {
                Err(format!("{s:?}, beside it {:?}", state("main:2.0")))
            }
        },
    );
    let at = t(&[
        "display-message",
        "-p",
        "-c",
        &a,
        "#{window_index}.#{pane_index}",
    ]);
    assert_eq!((at.as_str(), state("main:2.0").as_str()), ("2.1", "idle"));
}

/// Waits until the panel's screen satisfies `pred`.
#[track_caller]
fn panel_wait(l: &Lab, what: &str, pred: &dyn Fn(&str) -> bool) {
    daneel_lab::until(
        what,
        Duration::from_secs(15),
        Duration::from_millis(10),
        || {
            let t = l.h.tmux("outer", &["capture-pane", "-p", "-t", "main:2"]);
            if pred(&t) { Ok(()) } else { Err(t) }
        },
    );
}

/// Board 47 (d5e-missed): an ask that was toasted is in the panel's list `N`, newest first, and leaving the list clears it.
#[test]
fn what_was_toasted_is_in_the_missed_list_until_it_is_seen() {
    let Some(l) = Lab::bar("agmissed", POLL, true) else {
        return;
    };
    l.h.tmux(
        "host-c",
        &["set-option", "-g", "status-right-length", "200"],
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-g",
            "status-right",
            &format!("[{BAR_HOSTS}]"),
        ],
    );
    // the second client looks at another session, so host-a's pane is not what it looks at: it is toasted
    let clients = l.h.tmux(
        "host-c",
        &["list-clients", "-F", "#{client_pid} #{client_name}"],
    );
    let (b, b_name) = clients
        .lines()
        .nth(1)
        .and_then(|x| x.split_once(' '))
        .expect("b");
    l.h.tmux("host-c", &["new-session", "-d", "-s", "side"]);
    l.h.tmux("host-c", &["switch-client", "-c", b_name, "-t", "side"]);
    let _service = l.service();
    l.wait("both hosts", served);
    start_panel(&l);
    let panel = || l.h.tmux("outer", &["capture-pane", "-p", "-t", "main:2"]);
    let wait = |what: &str, pred: &dyn Fn(&str) -> bool| panel_wait(&l, what, pred);
    let press = |k: &str| {
        l.h.tmux("outer", &["send-keys", "-t", "main:2", k]);
    };
    wait("the queue", &|t| {
        t.contains("host-a") && t.contains("host-b")
    });
    assert!(
        !panel().contains("missed"),
        "nothing was missed yet:\n{}",
        panel()
    );
    l.set_state("host-a", "ask");
    // a toast for b, whose bar has the hosts line
    daneel_lab::until(
        "b toasted",
        Duration::from_secs(10),
        Duration::from_millis(10),
        || {
            let t =
                l.h.tmux("host-c", &["display-message", "-p", "#{DANEEL_TOAST}"]);
            if t.contains(b) && t.contains("asks · prefix a goes there") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    wait("the footer counts it", &|t| t.contains("N missed 1"));
    press("N");
    wait("the list", &|t| {
        t.contains("missed · 1")
            && t.lines()
                .any(|r| r.contains("! host-a 0 claude") && r.contains("asks"))
    });
    // leaving it clears what it showed
    press("Escape");
    wait("the queue again, nothing missed", &|t| {
        t.contains("NEED YOU") && !t.contains("N missed")
    });
    press("N");
    wait("an empty list", &|t| {
        t.contains("missed · 0") && t.contains("nothing missed")
    });
    press("N");
    wait("the queue", &|t| t.contains("NEED YOU"));
    // seen: this machine's window that neither client shows asks (a toast for both, so an entry); a client then shows it, and the
    // entry goes without anybody leaving a list
    l.h.tmux("host-c", &["new-window", "-d", "-t", "main:1"]);
    l.h.tmux(
        "host-c",
        &["set-option", "-p", "-t", "main:1", "@claude", "ask"],
    );
    wait("host-c's ask is missed", &|t| t.contains("N missed 1"));
    l.h.tmux("host-c", &["select-window", "-t", "main:1"]);
    wait("seen: it goes by itself", &|t| !t.contains("N missed"));
    // another machine's pane that a client shows in a view tab (its @daneel_target) is seen, though that machine's snapshot says nobody looks
    let server =
        l.h.tmux("host-a", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let pane = l.h.tmux(
        "host-a",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    l.set_state("host-a", "busy");
    // the service must have seen it work, or the ask that follows is no news
    wait("it works", &|t| t.contains("1 needs you"));
    l.set_state("host-a", "ask");
    wait("host-a's ask is missed again", &|t| {
        t.contains("N missed 1")
    });
    let target = format!(
        "host-a/{}/{}",
        server.trim(),
        pane.trim().trim_start_matches('%')
    );
    // the window the client that is not on `side` shows
    l.h.tmux("host-c", &["select-window", "-t", "main:0"]);
    daneel_lab::view_tab(|a| l.h.tmux("host-c", a), "main:0", &target);
    wait("seen in a view tab: it goes by itself", &|t| {
        !t.contains("N missed")
    });
}

/// Board 47: a desktop notification makes its entry too. A done one is never a toast (only asks and errors are), so only the notify path
/// can make this entry.
#[test]
fn a_desktop_notification_is_in_the_missed_list() {
    let Some(l) = Lab::with("agmissed2", POLL, &["host-c", "outer"], |h| {
        format!("{},\"notify\":{{\"delay_s\":1}}", own(true)(h))
    }) else {
        return;
    };
    let said = l.h.path("notified");
    for (name, out) in [("notify-send", "echo 7"), ("busctl", "true")] {
        let file = l.h.path("guard").join(name);
        daneel_lab::write_program(
            &file,
            &format!(
                "#!/bin/sh\necho \"{name} $*\" >>'{}'\n{out}\n",
                said.display()
            ),
        );
    }
    l.h.tmux("outer", &["set-option", "-g", "remain-on-exit", "on"]);
    l.h.tmux("outer", &["new-window", "-d"]);
    l.attach();
    let _service = l.service();
    l.wait("both hosts", served);
    start_panel(&l);
    panel_wait(&l, "the queue", &|t| {
        t.contains("host-a") && !t.contains("missed")
    });
    l.set_state("host-a", "done");
    daneel_lab::until(
        "the desktop is told",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let t = std::fs::read_to_string(&said).unwrap_or_default();
            if t.contains("host-a · tab 0 claude done") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    panel_wait(&l, "the footer counts it", &|t| t.contains("N missed 1"));
    l.h.tmux("outer", &["send-keys", "-t", "main:2", "N"]);
    panel_wait(&l, "the list", &|t| {
        t.contains("missed · 1")
            && t.lines()
                .any(|r| r.contains("✓ host-a 0 claude") && r.contains("done"))
    });
    // the same pane asks now: the notification is replaced, and the entry with it (one a pane, as what it is now)
    l.set_state("host-a", "ask");
    panel_wait(&l, "the entry is an ask now", &|t| {
        t.contains("missed · 1")
            && t.lines()
                .any(|r| r.contains("! host-a 0 claude") && r.trim_end().ends_with("asks"))
    });
}

/// Board 47 (D5e cut 2b): a desktop notification's buttons. notify-send is a fake that understands `-A` as the real one does (measured, 0.8.8: it
/// prints the id, waits, prints the invoked action's name): it makes a fifo named by its pid, prints the id, and prints what the test writes
/// into the fifo. It dies of SIGTERM as the real one does (`read` is a builtin: nothing is left waiting behind the shell).
fn buttons_lab(test: &str) -> Option<(Lab, std::path::PathBuf, std::path::PathBuf)> {
    buttons_lab_with(test, "\"delay_s\":1")
}

/// `buttons_lab` with other notify settings (the inside of the `notify` object).
fn buttons_lab_with(
    test: &str,
    notify: &str,
) -> Option<(Lab, std::path::PathBuf, std::path::PathBuf)> {
    let notify = notify.to_owned();
    let l = Lab::with(test, POLL, &["host-c", "outer"], move |h| {
        format!("{},\"notify\":{{{notify}}}", own(true)(h))
    })?;
    let said = l.h.path("notified");
    let calls = l.h.path("calls-fifo");
    std::fs::create_dir_all(&calls).expect("mkdir");
    let script = format!(
        "#!/bin/sh\necho \"notify-send $*\" >>'{said}'\nif [ -f '{fail}' ]; then rm '{fail}'; exit 1; fi\ncase \" $* \" in *' -A '*) n=$(cat '{dir}/seq' 2>/dev/null || echo 0); n=$((n+1)); echo $n >'{dir}/seq'; f=\"{dir}/$(printf %05d $n)-$$.fifo\"; mkfifo \"$f\" ;; esac\nif [ -f '{slow}' ]; then sleep 0.4; fi\nv=\"$*\"; id=$((6+${{n:-1}}))\ncase \" $* \" in *' -r '*) id=${{v#* -r }}; id=${{id%% *}} ;; esac\nif [ -f '{next}' ]; then id=$(cat '{next}'); fi\necho $id\ncase \" $* \" in *' -A '*) read a <\"$f\"; echo \"$a\" ;; esac\n",
        said = said.display(),
        fail = l.h.path("fail-next").display(),
        slow = l.h.path("slow-id").display(),
        next = l.h.path("next-id").display(),
        dir = calls.display()
    );
    // records its calls; while `busctl-hangs` exists it does not answer in time, while `busctl-fails` does it fails, and with
    // `busctl-gone` it says what busctl prints for an error the bus answers (measured, systemd 260: `Call failed: …`, rc 1; without a bus
    // `Failed to connect to …`)
    let busctl = format!(
        "#!/bin/sh\necho \"busctl $*\" >>'{}'\nif [ -f '{}' ]; then sleep 30; fi\nif [ -f '{}' ]; then exit 1; fi\nif [ -f '{}' ]; then echo 'Call failed: no such notification' >&2; exit 1; fi\nif [ -f '{denied}' ]; then echo \"Call failed: $(cat '{denied}')\" >&2; exit 1; fi\n",
        l.h.path("busctl-said").display(),
        l.h.path("busctl-hangs").display(),
        l.h.path("busctl-fails").display(),
        l.h.path("busctl-gone").display(),
        denied = l.h.path("busctl-denied").display()
    );
    for (name, body) in [
        ("notify-send", script.as_str()),
        ("busctl", busctl.as_str()),
    ] {
        let file = l.h.path("guard").join(name);
        daneel_lab::write_program(&file, body);
    }
    l.h.tmux("outer", &["set-option", "-g", "remain-on-exit", "on"]);
    l.h.tmux("outer", &["new-window", "-d"]);
    l.attach();
    Some((l, said, calls))
}

/// The pids of the fake notify-send children, as their fifos name them (`SEQUENCE-PID.fifo`), in the order they were started.
fn fakes(calls: &std::path::Path) -> Vec<u32> {
    let mut names: Vec<String> = std::fs::read_dir(calls)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".fifo")
                .map(str::to_owned)
        })
        .collect();
    names.sort_unstable();
    names
        .iter()
        .filter_map(|n| n.split_once('-')?.1.parse().ok())
        .collect()
}

/// `kill -0`, as a program with an argv: whether the process is there (a zombie is: a child that is not reaped counts as alive).
fn alive(pid: u32) -> bool {
    std::process::Command::new("sh")
        .args(["-c", "kill -0 \"$1\" 2>/dev/null", "sh", &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success())
}

#[track_caller]
fn wait_said(said: &std::path::Path, what: &str, pred: impl Fn(&str) -> bool) {
    daneel_lab::until(
        what,
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let t = std::fs::read_to_string(said).unwrap_or_default();
            if pred(&t) { Ok(()) } else { Err(t) }
        },
    );
}

/// The one fake that waits, once it is there.
#[track_caller]
fn the_fake(calls: &std::path::Path, nth: usize) -> u32 {
    daneel_lab::until(
        "the fake notify-send waits",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            fakes(calls)
                .get(nth)
                .copied()
                .ok_or(format!("{:?}", fakes(calls)))
        },
    )
}

fn press(calls: &std::path::Path, pid: u32, name: &str) {
    let suffix = format!("-{pid}.fifo");
    let fifo = std::fs::read_dir(calls)
        .expect("read")
        .flatten()
        .find(|e| e.file_name().to_string_lossy().ends_with(&suffix))
        .expect("the fifo of that fake");
    // opening a fifo waits for its reader: a dead one is a failure, not a hang
    assert!(alive(pid), "the fake {pid} is gone: {:?}", fakes(calls));
    std::fs::write(fifo.path(), format!("{name}\n")).expect("press");
}

/// "Open" (and a click on the body, the default action) takes the client to the window of the pane that asks.
#[test]
fn the_desktop_buttons_open_the_pane() {
    let Some((l, said, calls)) = buttons_lab("btn-open") else {
        return;
    };
    // a window that no client shows, on this machine: its ask is sent
    l.h.tmux("host-c", &["new-window", "-d", "-t", "main:5"]);
    l.h.tmux(
        "host-c",
        &["set-option", "-p", "-t", "main:5", "@claude", "ask"],
    );
    let _service = l.service();
    wait_said(&said, "the ask shown with its buttons", |t| {
        t.contains(
            "-A default=Open -A open=Open -A snooze=Snooze 15 m -a daneel -p -u critical -- host-c · tab 5",
        )
    });
    let pid = the_fake(&calls, 0);
    let shown = || {
        l.h.tmux("host-c", &["list-clients", "-F", "#{window_index}"])
    };
    assert_eq!(shown().lines().collect::<Vec<_>>(), ["0", "0"]);
    press(&calls, pid, "default");
    daneel_lab::until(
        "every client is at the window",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let s = shown();
            if s.lines().all(|w| w == "5") {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
}

/// "Snooze 15 m" snoozes the item: the counts and the panel's queue say so.
#[test]
fn the_desktop_buttons_snooze() {
    let Some((l, said, calls)) = buttons_lab("btn-snooze") else {
        return;
    };
    let _service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    wait_said(&said, "the ask shown", |t| {
        t.contains("-- host-a · tab 0 claude asks")
    });
    let (_, v) = l.ls();
    assert_eq!(counts(&v, "blocked"), 1, "{v}");
    press(&calls, the_fake(&calls, 0), "snooze");
    l.wait("snoozed: not in the counts, still listed", |v| {
        counts(v, "blocked") == 0
            && counts(v, "snoozed") == 1
            && state(v, "host-a") == Some("blocked")
    });
}

fn counts(v: &Value, key: &str) -> i64 {
    v.get("counts")
        .and_then(|c| c.get(key))
        .and_then(Value::as_i64)
        .unwrap_or(-1)
}

/// A second item replaces the notification: the first notify-send is killed and reaped (none left of it, not even a zombie), and the new one
/// has the group's buttons. A press on the group's "Open the panel" does not touch the items.
#[test]
fn a_replace_kills_the_old_child_and_the_service_the_last() {
    let Some((l, said, calls)) = buttons_lab("btn-replace") else {
        return;
    };
    let service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    let first = the_fake(&calls, 0);
    assert!(alive(first));
    l.set_state("host-b", "ask");
    wait_said(&said, "the group", |t| {
        t.contains("-A default=Go to the next -A next=Go to the next -A panel=Open the panel -a daneel -p -u critical -r 7 -- 2 need you")
    });
    let second = the_fake(&calls, 1);
    daneel_lab::until(
        "the first child is gone, reaped",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            if alive(first) {
                Err(format!("{first} is still there"))
            } else {
                Ok(())
            }
        },
    );
    assert!(alive(second));
    // the service ends: its child goes with it
    drop(service);
    daneel_lab::until(
        "the last child is gone",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            if alive(second) {
                Err(format!("{second} is still there"))
            } else {
                Ok(())
            }
        },
    );
}

/// Board 47 (notify.group_s): the group's body is one line, the items two spaces apart; with group_s 0 a second item is a new notification
/// (no `-r`), where the default 30 s replaces it (`-r 7`, the test above).
#[test]
fn after_group_s_a_new_item_is_a_new_notification_on_one_line() {
    let Some((l, said, _)) = buttons_lab_with("btn-groups", "\"delay_s\":1,\"group_s\":0") else {
        return;
    };
    let _service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    wait_said(&said, "the first", |t| {
        t.contains("-- host-a · tab 0 claude asks")
    });
    l.set_state("host-b", "ask");
    wait_said(&said, "the group", |t| t.contains("-- 2 need you"));
    let t = std::fs::read_to_string(&said).unwrap_or_default();
    let call = t
        .lines()
        .find(|l| l.contains("-- 2 need you"))
        .unwrap_or("");
    assert!(
        !call.contains(" -r "),
        "a new notification, not a replace: {call}"
    );
    assert!(
        t.contains("2 need you ! host-a · tab 0 claude asks  ! host-b · tab 0 claude asks"),
        "one line, two spaces apart: {t}"
    );
}

/// A lab with group_s 0 and one ask on the screen (id 7), of window 5 here: the next item is a new notification.
fn one_shown(test: &str) -> Option<(Lab, std::path::PathBuf, std::path::PathBuf, u32, Service)> {
    let (l, said, calls) = buttons_lab_with(test, "\"delay_s\":1,\"group_s\":0")?;
    l.h.tmux("host-c", &["new-window", "-d", "-t", "main:5"]);
    let service = l.service();
    l.wait("both hosts", served);
    let ask = ["set-option", "-p", "-t", "main:5", "@claude", "ask"];
    l.h.tmux("host-c", &ask);
    let first = the_fake(&calls, 0);
    wait_said(
        &l.h.runtime().join("daneel/notify"),
        "the first is noted",
        |t| t.starts_with("7\n"),
    );
    Some((l, said, calls, first, service))
}

/// notify.group_s over: the new one is shown, then the old one is closed and its child ends; the new child serves the buttons.
#[test]
fn a_new_notification_closes_the_old_one() {
    let Some((l, _, calls, first, _service)) = one_shown("btn-new") else {
        return;
    };
    l.set_state("host-a", "ask");
    wait_said(&l.h.path("busctl-said"), "the old one is closed", |t| {
        t.contains("CloseNotification u 7")
    });
    let second = the_fake(&calls, 1);
    assert!(!alive(first) && alive(second));
    let t = std::fs::read_to_string(l.h.path("busctl-said")).unwrap_or_default();
    assert_eq!(t.lines().count(), 1, "only the old one: {t}");
    wait_said(
        &l.h.runtime().join("daneel/notify"),
        "the new one is noted",
        |t| t.starts_with("8\n"),
    );
}

/// Audit 3b: a new notification that cannot be shown leaves the old one on the screen, with its buttons.
#[test]
fn a_new_notification_that_fails_keeps_the_old_one() {
    let Some((l, _, calls, first, _service)) = one_shown("btn-newfail") else {
        return;
    };
    std::fs::write(l.h.path("fail-next"), "").expect("write");
    l.set_state("host-a", "ask");
    daneel_lab::until(
        "the failing call ran",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            if l.h.path("fail-next").exists() {
                Err("not yet".to_owned())
            } else {
                Ok(())
            }
        },
    );
    assert!(alive(first), "the old one lost its buttons");
    assert_eq!(fakes(&calls), [first]);
    let t = std::fs::read_to_string(l.h.path("busctl-said")).unwrap_or_default();
    assert!(!t.contains("CloseNotification"), "it was closed: {t}");
    // the first press still goes through
    press(&calls, first, "open");
    daneel_lab::until(
        "every client is at the window that asks",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let w =
                l.h.tmux("host-c", &["list-clients", "-F", "#{window_index}"]);
            if w.lines().all(|w| w == "5") {
                Ok(())
            } else {
                Err(w)
            }
        },
    );
}

/// Audit 3a: where the old one cannot be closed, the next items replace, so that no more than one is left behind.
#[test]
fn notifications_do_not_pile_up_when_none_can_be_closed() {
    let Some((l, said, calls, _, _service)) = one_shown("btn-pile") else {
        return;
    };
    std::fs::write(l.h.path("busctl-fails"), "").expect("write");
    l.set_state("host-a", "ask");
    the_fake(&calls, 1);
    wait_said(
        &l.h.runtime().join("daneel/notify"),
        "the second is noted, and the one left behind",
        |t| t.starts_with("8 7\n"),
    );
    l.set_state("host-b", "ask");
    wait_said(&said, "the third replaces the second", |t| {
        t.lines().any(|l| l.contains("-r 8 -- 3 need you"))
    });
}

/// Second audit N3: one that could not be closed is tried again at the next notification, and by a stop.
#[test]
fn a_notification_left_behind_is_closed_later() {
    let Some((l, said, calls, _, mut service)) = one_shown("btn-left") else {
        return;
    };
    let fails = l.h.path("busctl-fails");
    let closes = |n: usize| {
        wait_said(&l.h.path("busctl-said"), "one more try to close 7", |t| {
            t.matches("CloseNotification u 7").count() >= n
        });
    };
    std::fs::write(&fails, "").expect("write");
    l.set_state("host-a", "ask");
    the_fake(&calls, 1);
    closes(1);
    // the next one replaces the second, and 7 is tried again: still not closed, so the file has both for whoever comes after
    l.set_state("host-b", "ask");
    wait_said(&said, "the third", |t| t.contains("-r 8 -- 3 need you"));
    closes(2);
    wait_said(&l.h.runtime().join("daneel/notify"), "both noted", |t| {
        t.starts_with("8 7\n")
    });
    std::fs::remove_file(&fails).expect("remove");
    stop_with(&mut service, "-TERM");
    let t = std::fs::read_to_string(l.h.path("busctl-said")).unwrap_or_default();
    assert!(t.contains("CloseNotification u 8"), "{t}");
    assert_eq!(t.matches("CloseNotification u 7").count(), 3, "{t}");
}

/// Third audit D2: a notification server that started again gives the id of the one left behind to the new one, which is not closed then.
#[test]
fn the_one_on_the_screen_is_never_taken_for_the_one_left_behind() {
    let Some((l, said, calls, _, _service)) = one_shown("btn-same") else {
        return;
    };
    let fails = l.h.path("busctl-fails");
    std::fs::write(&fails, "").expect("write");
    l.set_state("host-a", "ask");
    the_fake(&calls, 1);
    let noted = |what: &str, want: &'static str| {
        wait_said(&l.h.runtime().join("daneel/notify"), what, |t| {
            t.starts_with(want)
        });
    };
    noted("7 is left behind", "8 7\n");
    std::fs::remove_file(&fails).expect("remove");
    std::fs::write(l.h.path("next-id"), "7").expect("write");
    let before = std::fs::read_to_string(l.h.path("busctl-said")).unwrap_or_default();
    l.set_state("host-b", "ask");
    wait_said(&said, "the third", |t| t.contains("-- 3 need you"));
    noted("7 is on the screen, none is left", "7\n");
    let after = std::fs::read_to_string(l.h.path("busctl-said")).unwrap_or_default();
    assert_eq!(
        after.matches("CloseNotification u 7").count(),
        before.matches("CloseNotification u 7").count(),
        "the new one was closed: {after}"
    );
}

/// Third audit D3: an error the bus answers means that it is no longer there: nothing is left behind, and the next item is a new one again.
#[test]
fn an_error_of_the_bus_leaves_nothing_behind() {
    let Some((l, said, calls, _, _service)) = one_shown("btn-err") else {
        return;
    };
    std::fs::write(l.h.path("busctl-gone"), "").expect("write");
    l.set_state("host-a", "ask");
    the_fake(&calls, 1);
    wait_said(&l.h.path("busctl-said"), "7 is closed", |t| {
        t.contains("CloseNotification u 7")
    });
    l.set_state("host-b", "ask");
    wait_said(&said, "the third", |t| t.contains("-- 3 need you"));
    let t = std::fs::read_to_string(&said).unwrap_or_default();
    assert!(!t.contains(" -r "), "a new notification each: {t}");
}

/// Audit of hc5: a refusal is an error the bus answers too, and the notification is still there.
#[test]
fn a_refused_close_is_left_behind() {
    // the bus's own words, and those of sd-bus and GLib for a server without the method (the second one measured, systemd 260)
    for (i, words) in [
        "Access denied",
        "Unknown method CloseNotification or interface x.",
        "No such method",
    ]
    .into_iter()
    .enumerate()
    {
        refused(&format!("btn-denied{i}"), words);
    }
}

fn refused(name: &str, words: &str) {
    let Some((l, said, calls, _, _service)) = one_shown(name) else {
        return;
    };
    std::fs::write(l.h.path("busctl-denied"), words).expect("write");
    l.set_state("host-a", "ask");
    the_fake(&calls, 1);
    wait_said(&l.h.runtime().join("daneel/notify"), "7 is left", |t| {
        t.starts_with("8 7\n")
    });
    l.set_state("host-b", "ask");
    wait_said(&said, "the third replaces", |t| {
        t.contains("-r 8 -- 3 need you")
    });
}

/// Hand check b5b1d7c N2: a key's or a menu item's command whose configuration does not load says why to its client. It said nothing there,
/// and prefix a put the pane into view mode with "returned 1".
#[test]
fn a_binding_says_why_when_the_configuration_does_not_load() {
    let Some(l) = Lab::bar("bindbroken", POLL, true) else {
        return;
    };
    let clients =
        l.h.tmux("host-c", &["list-clients", "-F", "#{client_name}"]);
    let client = clients.lines().next().expect("a client").to_owned();
    let file = l.h.path("c/daneel/config.json");
    let good = std::fs::read_to_string(&file).expect("read");
    std::fs::write(&file, good.replacen('{', r#"{"bogus_key":1,"#, 1)).expect("write");
    let tmpdir = l.h.path("tmpdir");
    std::fs::create_dir_all(&tmpdir).expect("mkdir");
    // SOCKET,PID,SESSION, as run-shell has it: the pid is looked at
    let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
    let tmux = format!("{},{},0", l.h.path("host-c/tmux").display(), pid.trim());
    let screens = || {
        (0..2)
            .map(|w| {
                l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")])
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    for args in [
        &["next"][..],
        &["back"],
        &["seen", "@0"],
        &["snooze", "@0"],
        &["menu", "counts", "3"],
        &["toast", "dismiss"],
    ] {
        // the message of the one before goes first
        l.h.tmux(
            "host-c",
            &["display-message", "-c", &client, "-d", "1", "-"],
        );
        daneel_lab::until(
            "a clean line",
            Duration::from_secs(10),
            Duration::from_millis(20),
            || {
                let s = screens();
                if s.contains("bogus_key") {
                    Err(s)
                } else {
                    Ok(())
                }
            },
        );
        let out = l
            .daneel(args)
            .env("DANEEL_CLIENT", &client)
            .env("TMUX_TMPDIR", &tmpdir)
            .env("TMUX", &tmux)
            .output()
            .expect("run");
        assert!(!out.status.success(), "{args:?}");
        daneel_lab::until(
            &format!("{args:?} says why"),
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let s = screens();
                if s.contains("bogus_key") {
                    Ok(())
                } else {
                    Err(s)
                }
            },
        );
    }
}

/// One that was dismissed by hand (its child ends by itself) is not left behind, whatever closing it again answers.
#[test]
fn a_dismissed_notification_is_not_left_behind() {
    let Some((l, said, calls, first, _service)) = one_shown("btn-gone") else {
        return;
    };
    std::fs::write(l.h.path("busctl-fails"), "").expect("write");
    // a dismissal: the child ends and names no button
    press(&calls, first, "");
    l.set_state("host-a", "ask");
    the_fake(&calls, 1);
    l.set_state("host-b", "ask");
    wait_said(&said, "the third", |t| t.contains("-- 3 need you"));
    let t = std::fs::read_to_string(&said).unwrap_or_default();
    assert!(!t.contains(" -r "), "a new notification each: {t}");
}

/// The `-A` list that went to notify-send, exactly (argv as the fake logged it): `default` is only the body's click and swaync draws no button
/// for it, so `open` is named too. Only an ask has a Snooze button.
fn sent_exactly(test: &str, state: &str, want: &str) {
    let Some((l, said, _)) = buttons_lab(test) else {
        return;
    };
    let _service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", state);
    wait_said(&said, "the notification was sent", |t| {
        t.lines()
            .any(|r| r.ends_with(want.rsplit_once(" tab ").map_or("", |w| w.1)))
    });
    let t = std::fs::read_to_string(&said).unwrap_or_default();
    let line = t.lines().find(|r| r.contains("host-a")).unwrap_or("");
    assert_eq!(line, want, "{t}");
}

#[test]
fn the_buttons_sent_for_an_ask() {
    sent_exactly(
        "btn-argv-ask",
        "ask",
        "notify-send -A default=Open -A open=Open -A snooze=Snooze 15 m -a daneel -p -u critical -- host-a · tab 0 claude asks",
    );
}

#[test]
fn the_buttons_sent_for_an_error() {
    sent_exactly(
        "btn-error",
        "error",
        "notify-send -A default=Open -A open=Open -a daneel -p -u normal -- host-a · tab 0 claude error",
    );
}

#[test]
fn the_buttons_sent_for_a_done_one() {
    sent_exactly(
        "btn-argv-done",
        "done",
        "notify-send -A default=Open -A open=Open -a daneel -p -u normal -- host-a · tab 0 claude done",
    );
}

#[test]
fn the_buttons_sent_for_a_group() {
    let Some((l, _, _, _s)) = group_up("btn-argv-group") else {
        return;
    };
    let t = std::fs::read_to_string(l.h.path("notified")).unwrap_or_default();
    let line = t.lines().find(|r| r.contains("-A")).unwrap_or("");
    assert!(
        line.starts_with("notify-send -A default=Go to the next -A next=Go to the next -A panel=Open the panel -a daneel -p -u critical -- 2 need you"),
        "{t}"
    );
}

/// `open` is what swaync shows as a button: it does what the body's click does, also for the second pane of a split window.
#[test]
fn the_open_button_goes_to_the_pane_that_asks() {
    let Some((l, said, calls)) = buttons_lab("btn-open-split") else {
        return;
    };
    l.h.tmux("host-c", &["new-window", "-d", "-t", "main:5"]);
    l.h.tmux("host-c", &["split-window", "-d", "-t", "main:5"]);
    let panes = l.h.tmux(
        "host-c",
        &["list-panes", "-t", "main:5", "-F", "#{pane_id}"],
    );
    let second = panes.lines().nth(1).expect("a second pane").to_owned();
    l.h.tmux(
        "host-c",
        &["set-option", "-p", "-t", &second, "@claude", "ask"],
    );
    let _service = l.service();
    wait_said(&said, "the ask of the second pane", |t| {
        t.contains("-- host-c · tab 5")
    });
    let t = std::fs::read_to_string(&said).unwrap_or_default();
    assert!(
        !t.contains("main:5") && !t.contains('%'),
        "a quiet sibling pane makes the text say more: {t}"
    );
    press(&calls, the_fake(&calls, 0), "open");
    daneel_lab::until(
        "every client is at the window, the asking pane active",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let w =
                l.h.tmux("host-c", &["list-clients", "-F", "#{window_index}"]);
            let p = l.h.tmux(
                "host-c",
                &["display-message", "-p", "-t", "main:5", "#{pane_id}"],
            );
            if w.lines().all(|w| w == "5") && p.trim() == second {
                Ok(())
            } else {
                Err(format!("{w} {p} want {second}"))
            }
        },
    );
}

/// `next` is the group's button as swaync draws it: it goes to the first of the queue, as the body's click does.
#[test]
fn the_next_button_goes_to_the_next() {
    let Some((l, calls, pid, _service)) = group_up("btn-next-named") else {
        return;
    };
    press(&calls, pid, "next");
    daneel_lab::until(
        "every client is at one of the asking windows",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let s =
                l.h.tmux("host-c", &["list-clients", "-F", "#{window_index}"]);
            if s.lines().all(|w| w == "5" || w == "6") {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
}

/// Waits for the service to end after `signal` and returns how long that took.
fn stop_with(service: &mut Service, signal: &str) -> Duration {
    let t = Instant::now();
    let status = std::process::Command::new("kill")
        .args([signal, &service.0.id().to_string()])
        .status()
        .expect("kill");
    assert!(status.success());
    daneel_lab::until(
        "the service ended",
        Duration::from_secs(15),
        Duration::from_millis(10),
        || match service.0.try_wait() {
            Ok(Some(_)) => Ok(()),
            other => Err(format!("{other:?}")),
        },
    );
    t.elapsed()
}

/// A stopped service closes the notification it shows (busctl CloseNotification of its id) and leaves no notify-send behind.
#[test]
fn a_stopped_service_closes_its_notification() {
    let Some((l, said, calls)) = buttons_lab("btn-stop") else {
        return;
    };
    let mut service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    wait_said(&said, "the ask shown", |t| t.contains("-- host-a"));
    let fake = the_fake(&calls, 0);
    let busctl = l.h.path("busctl-said");
    assert!(
        !std::fs::read_to_string(&busctl)
            .unwrap_or_default()
            .contains("CloseNotification")
    );
    stop_with(&mut service, "-TERM");
    let t = std::fs::read_to_string(&busctl).unwrap_or_default();
    assert!(t.contains("CloseNotification u 7"), "{t}");
    daneel_lab::until(
        "no notify-send is left",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            if alive(fake) {
                Err(format!("{fake} is still there"))
            } else {
                Ok(())
            }
        },
    );
}

/// A bus that does not answer holds the stop for a second, not for ever.
#[test]
fn a_stop_does_not_wait_for_a_silent_bus() {
    let Some((l, said, _)) = buttons_lab("btn-stop-hang") else {
        return;
    };
    let mut service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    wait_said(&said, "the ask shown", |t| t.contains("-- host-a"));
    // the call is logged before its id is known to the service: the file says that it is
    daneel_lab::until(
        "the service knows the id",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let t =
                std::fs::read_to_string(l.h.runtime().join("daneel/notify")).unwrap_or_default();
            if t.starts_with('7') { Ok(()) } else { Err(t) }
        },
    );
    std::fs::write(l.h.path("busctl-hangs"), "").expect("write");
    let took = stop_with(&mut service, "-TERM");
    assert!(took < Duration::from_millis(2500), "{took:?}");
    let t = std::fs::read_to_string(l.h.path("busctl-said")).unwrap_or_default();
    assert!(t.contains("CloseNotification u 7"), "{t}");
}

/// Two sessions, each with a window 1 "agent" that asks: the group's lines read differently (the missed list's rule). One asking while
/// another session's window 1 has the same name: its text names the session.
#[test]
fn alike_panes_are_told_apart_in_the_notification() {
    let Some((l, said, _)) = buttons_lab("btn-alike") else {
        return;
    };
    l.h.tmux(
        "host-c",
        &["new-window", "-d", "-t", "main:1", "-n", "agent"],
    );
    l.h.tmux("host-c", &["new-session", "-d", "-s", "work", "-n", "x"]);
    l.h.tmux(
        "host-c",
        &["new-window", "-d", "-t", "work:1", "-n", "agent"],
    );
    l.h.tmux(
        "host-c",
        &["set-option", "-p", "-t", "main:1", "@claude", "ask"],
    );
    let _service = l.service();
    wait_said(&said, "the single ask names its session", |t| {
        t.contains("-- host-c · tab main:1 agent asks")
    });
    l.h.tmux(
        "host-c",
        &["set-option", "-p", "-t", "work:1", "@claude", "ask"],
    );
    wait_said(&said, "the group tells the two apart", |t| {
        t.contains("host-c · tab main:1 agent asks") && t.contains("host-c · tab work:1 agent asks")
    });
}

/// Audit B3: stopped while notify-send has not said its id yet: the stop waits for it a little, and closes what then is on the screen.
#[test]
fn a_stop_during_a_show_closes_what_it_shows() {
    let Some((l, said, _)) = buttons_lab("btn-stop-show") else {
        return;
    };
    std::fs::write(l.h.path("slow-id"), "").expect("write");
    let mut service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    wait_said(&said, "notify-send was started", |t| {
        t.contains("-- host-a")
    });
    let took = stop_with(&mut service, "-TERM");
    let t = std::fs::read_to_string(l.h.path("busctl-said")).unwrap_or_default();
    assert!(t.contains("CloseNotification u 7"), "{t:?} after {took:?}");
    assert!(took < Duration::from_millis(2500), "{took:?}");
}

/// Audit B5: a service that was started with SIGHUP ignored (nohup) keeps that, also with the desktop's notifications on.
#[test]
fn a_service_under_nohup_outlives_its_terminal() {
    let Some((l, _, _)) = buttons_lab("btn-nohup") else {
        return;
    };
    let d = l.daneel(&["client", "run"]);
    let mut c = std::process::Command::new("/bin/sh");
    c.env_clear()
        .args(["-c", "trap '' HUP; exec \"$@\"", "sh"])
        .arg(d.get_program())
        .args(d.get_args());
    for (k, v) in d.get_envs() {
        if let Some(v) = v {
            c.env(k, v);
        }
    }
    let null = std::process::Stdio::null;
    c.stdin(null()).stdout(null()).stderr(null());
    let mut service = Service(c.spawn().expect("spawn"));
    l.wait("both hosts", served);
    let status = std::process::Command::new("kill")
        .args(["-HUP", &service.0.id().to_string()])
        .status()
        .expect("kill");
    assert!(status.success());
    std::thread::sleep(Duration::from_millis(500)); // sleep: that nothing happens has no event to wait for; without the fix it ended in 11 ms
    assert!(matches!(service.0.try_wait(), Ok(None)), "it ended");
    let took = stop_with(&mut service, "-TERM");
    assert!(took < Duration::from_millis(2500), "{took:?}");
}

/// A new child that fails leaves the old one, and its buttons, alone: the old one is killed only once the new one gave its id.
#[test]
fn a_failed_replace_keeps_the_old_child() {
    let Some((l, said, calls)) = buttons_lab("btn-keep") else {
        return;
    };
    let _service = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    let first = the_fake(&calls, 0);
    // the next notify-send logs its call and fails with no id
    std::fs::write(l.h.path("fail-next"), "").expect("write");
    l.set_state("host-b", "ask");
    wait_said(&said, "the group was tried", |t| {
        t.contains("-- 2 need you")
    });
    daneel_lab::until(
        "the failing call ran",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            if l.h.path("fail-next").exists() {
                Err("not yet".to_owned())
            } else {
                Ok(())
            }
        },
    );
    assert!(
        alive(first),
        "the old child was killed by a replace that failed"
    );
    assert_eq!(fakes(&calls), [first]);
}

/// Two asks on this machine in windows that no client shows: one notification, "2 need you", with its fake waiting.
fn group_up(test: &str) -> Option<(Lab, std::path::PathBuf, u32, Service)> {
    let (l, said, calls) = buttons_lab(test)?;
    for w in ["main:5", "main:6"] {
        l.h.tmux("host-c", &["new-window", "-d", "-t", w]);
    }
    let service = l.service();
    l.wait("both hosts", served);
    // both in one tmux call: in two, a step of the service between them made a notification of the first, whose fake the group then killed, and
    // the press waited for ever on a fifo that nobody read (audit, once in 8 parallel runs)
    let ask = |w| ["set-option", "-p", "-t", w, "@claude", "ask"];
    l.h.tmux(
        "host-c",
        &[&ask("main:5")[..], &[";"], &ask("main:6")].concat(),
    );
    wait_said(&said, "the group", |t| {
        t.contains("-A default=Go to the next -A next=Go to the next -A panel=Open the panel")
    });
    let pid = the_fake(&calls, 0);
    Some((l, calls, pid, service))
}

/// A group's "Go to the next" (and a click on its body) takes the client to the first of the queue, as prefix a does.
#[test]
fn the_group_button_goes_to_the_next() {
    let Some((l, calls, pid, _service)) = group_up("btn-next") else {
        return;
    };
    let shown = || {
        l.h.tmux("host-c", &["list-clients", "-F", "#{window_index}"])
    };
    assert_eq!(shown().lines().collect::<Vec<_>>(), ["0", "0"]);
    press(&calls, pid, "default");
    daneel_lab::until(
        "every client is at one of the asking windows",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let s = shown();
            if s.lines().all(|w| w == "5" || w == "6") {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
}

/// A group's "Open the panel" opens the panel's popup on a client: its screen shows the panel.
#[test]
fn the_group_button_opens_the_panel() {
    let Some((l, calls, pid, _service)) = group_up("btn-panel") else {
        return;
    };
    // what the popup's program finds its configuration and the service by
    for (k, v) in [
        ("XDG_CONFIG_HOME", l.h.path("c")),
        ("XDG_RUNTIME_DIR", l.h.runtime().to_path_buf()),
    ] {
        l.h.tmux(
            "host-c",
            &["set-environment", "-g", k, &v.display().to_string()],
        );
    }
    press(&calls, pid, "panel");
    // display-popup run from outside tmux waits until its popup closes (measured): the press must not wait for it, fail, or toast a failure
    let log = l.h.path("service.log");
    daneel_lab::until(
        "the press is logged",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let t = std::fs::read_to_string(&log).unwrap_or_default();
            if t.contains("notify.pressed") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    let t = std::fs::read_to_string(&log).unwrap_or_default();
    let said = t
        .lines()
        .find(|l| l.contains("notify.pressed"))
        .unwrap_or("");
    assert!(said.contains("\"panel\""), "{said}");
    assert!(!said.contains("failed"), "{said}");
    daneel_lab::until(
        "a client shows the panel",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let t: String = ["main:0", "main:1"]
                .iter()
                .map(|w| l.h.tmux("outer", &["capture-pane", "-p", "-t", w]))
                .collect();
            // (a popup of under 80 columns has no filter row, board 48)
            if t.contains("NEED YOU") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    // Closing the popup ends its tmux client. The service must reap it: no zombie child of the service stays (`ps -A -o ppid=,stat=,comm=`).
    let service = _service.0.id().to_string();
    let children = || {
        let out = std::process::Command::new("ps")
            .args(["-A", "-o", "ppid=,stat=,comm="])
            .output()
            .expect("ps");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| {
                let mut f = l.split_whitespace();
                let (ppid, stat, comm) = (f.next()?, f.next()?, f.next()?);
                (ppid == service).then(|| (stat.to_owned(), comm.to_owned()))
            })
            .collect::<Vec<(String, String)>>()
    };
    for w in ["main:0", "main:1"] {
        l.h.tmux("outer", &["send-keys", "-t", w, "q"]);
    }
    daneel_lab::until(
        "the popup's tmux client has ended",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let c = children();
            if c.iter()
                .any(|(st, comm)| comm == "tmux" && !st.starts_with('Z'))
            {
                Err(format!("{c:?}"))
            } else {
                Ok(())
            }
        },
    );
    daneel_lab::until(
        "no zombie child of the service",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let c = children();
            if c.iter().any(|(st, _)| st.starts_with('Z')) {
                Err(format!("{c:?}"))
            } else {
                Ok(())
            }
        },
    );
}

/// Board 23: the toast's slot is after the host chips, before this machine and the clock, whatever the width: where the chips fill the line
/// they are cut to leave it room (Panel release check F1: at 120 columns with three hosts no toast was ever seen, drawn past the line's end).
#[test]
fn a_toast_is_seen_on_a_full_hosts_line() {
    let Some(l) = Lab::bar("bar6f", POLL, true) else {
        return;
    };
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    // the hosts line as the bar has it (daneel-lab: status-format[1])
    t(&["set-option", "-g", "status", "2"]);
    t(&["set-option", "-g", "status-format[1]", BAR_HOSTS]);
    l.h.tmux("outer", &["set-option", "-g", "window-size", "manual"]);
    let _s = l.service();
    let config = daneel_core::config::load_dir(&l.h.path("c/daneel")).expect("config");
    let runtime = l.h.runtime();
    // the last line with its styles, and its text without them: one capture for both, or the styles could be of a later draw (measured
    // under load, 1 round in about 120: the line read whole was the last width's toast, still up, drawn at the new width; the toast sent for
    // it replaced it from its first frame, the glyph alone, the chips took its room and two were cut, and that was the capture with styles)
    let last = || {
        let e =
            l.h.tmux("outer", &["capture-pane", "-pe", "-t", "main:0"])
                .lines()
                .last()
                .unwrap_or("")
                .to_owned();
        let mut text = String::with_capacity(e.len());
        let mut parts = e.split("\x1b[");
        text.push_str(parts.next().unwrap_or(""));
        for p in parts {
            text.push_str(p.split_once('m').map_or("", |(_, rest)| rest));
        }
        (text, e)
    };
    // the line to its cell, at each width (re-audit: a room a cell off either way passed a looser check): the chips cut where they do
    // not fit, the toast whole, this machine and the clock whole at the end
    // each width its own toast, of the same length: the line waited for is the one drawn with it, not with the last width's
    for (w, chips, n) in [
        (40, "hosts …", 2),
        (44, "hosts  hos…", 4),
        (48, "hosts  host-a●…", 8),
    ] {
        let toast = daneel_client::toast::Toast {
            kind: daneel_client::toast::Kind::Result,
            glyph: '◆',
            subject: "seen".to_owned(),
            text: format!("{n} web · seen"),
        };
        l.h.tmux(
            "outer",
            &[
                "resize-window",
                "-t",
                "main:0",
                "-x",
                &w.to_string(),
                "-y",
                "12",
            ],
        );
        let narrow = daneel_lab::until(
            "the client that wide",
            Duration::from_secs(10),
            Duration::from_millis(20),
            || {
                let c = l.h.tmux(
                    "host-c",
                    &["list-clients", "-F", "#{client_name} #{client_width}"],
                );
                c.lines()
                    .find(|c| c.ends_with(&format!(" {w}")))
                    .and_then(|c| c.split(' ').next())
                    .map(str::to_owned)
                    .ok_or(c)
            },
        );
        daneel_lab::until(
            "the service takes the toast",
            Duration::from_secs(10),
            Duration::from_millis(50),
            || {
                daneel_client::send_toast(&config, &runtime, Some(&narrow), &toast)
                    .map_err(|e| e.message)
            },
        );
        // the line itself is what is waited for (re-audit: the last width's line, its toast still up, could be read before the redraw)
        let want = format!("{chips}   ◆ {n} web · seen  host-c  ");
        let e = daneel_lab::until(
            "the line at that width",
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let (s, e) = last();
                let ok = s.len() == want.len() + 5
                    && s.starts_with(&want)
                    && s[want.len()..].bytes().enumerate().all(|(i, b)| {
                        if i == 2 {
                            b == b':'
                        } else {
                            b.is_ascii_digit()
                        }
                    });
                ok.then_some(e).ok_or(format!("{w}: {s:?}"))
            },
        );
        // past the cut the chip's styles end (re-audit: tmux's trim copies none after its limit, and the toast took the chip's paper and bold):
        // at the gap before the toast nothing is bold, and its paper is not the paper the … was drawn on where the cut is inside a chip
        let cut = e.find('…').expect("the …");
        let gap = cut + '…'.len_utf8() + e[cut..].find(' ').expect("the gap") - '…'.len_utf8();
        let (bold, paper) = sgr_at(&e[..gap]);
        assert!(!bold, "{w}: bold at the toast's gap: {e:?}");
        if w > 40 {
            assert_ne!(
                paper,
                sgr_at(&e[..cut]).1,
                "{w}: the chip's paper at the toast's gap: {e:?}"
            );
        }
    }
}

/// Bold, and the paper (its SGR parameters; None for the default), after the SGR sequences of `s`: each form of background (4N, 10N,
/// 48;5;N, 48;2;R;G;B, 49, 0) and of bold (1, 22, 0), as capture-pane -e may write them whatever the status style.
fn sgr_at(s: &str) -> (bool, Option<String>) {
    let (mut bold, mut paper) = (false, None);
    for seq in s.split("\x1b[").skip(1) {
        let Some(params) = seq.split_once('m').map(|(p, _)| p) else {
            continue;
        };
        let p: Vec<&str> = params.split(';').collect();
        let mut i = 0;
        while i < p.len() {
            match p[i] {
                "" | "0" => (bold, paper) = (false, None),
                "1" => bold = true,
                "22" => bold = false,
                "49" => paper = None,
                "38" | "58" => i += if p.get(i + 1) == Some(&"5") { 2 } else { 4 },
                "48" => {
                    let n = if p.get(i + 1) == Some(&"5") { 2 } else { 4 };
                    paper = Some(p[i..(i + n + 1).min(p.len())].join(";"));
                    i += n;
                }
                c if c.len() == 2 && c.starts_with('4') || c.len() == 3 && c.starts_with("10") => {
                    paper = Some(c.to_owned())
                }
                _ => {}
            }
            i += 1;
        }
    }
    (bold, paper)
}

#[test]
fn sgr_at_reads_each_form() {
    let p = |s: &str| sgr_at(s);
    assert_eq!(p("\x1b[42m x"), (false, Some("42".to_owned())));
    assert_eq!(p("\x1b[104m"), (false, Some("104".to_owned())));
    assert_eq!(
        p("\x1b[48;5;17m\x1b[1m"),
        (true, Some("48;5;17".to_owned()))
    );
    assert_eq!(
        p("\x1b[38;2;40;41;42;48;2;1;2;3m"),
        (false, Some("48;2;1;2;3".to_owned()))
    );
    assert_eq!(p("\x1b[38;2;40;41;42m"), (false, None));
    assert_eq!(p("\x1b[1;42m\x1b[22m"), (false, Some("42".to_owned())));
    assert_eq!(p("\x1b[1;42m\x1b[0m"), (false, None));
    assert_eq!(p("\x1b[42m\x1b[49m"), (false, None));
}

/// Board 23: a toast for one client is on its hosts line only, one for every client on both, and each goes when its time is up.
#[test]
fn a_toast_is_for_its_client() {
    let Some(l) = Lab::bar("bar6", POLL, true) else {
        return;
    };
    l.h.tmux(
        "host-c",
        &["set-option", "-g", "status-right-length", "200"],
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-g",
            "status-right",
            &format!("[{BAR_HOSTS}]"),
        ],
    );
    let _s = l.service();
    let line = |w: usize| {
        let t = format!("main:{w}");
        let f = l.h.tmux("outer", &["capture-pane", "-p", "-t", &t]);
        f.lines().last().unwrap_or("").to_owned()
    };
    let wait = |what: &str, pred: &dyn Fn(&str, &str) -> bool| {
        daneel_lab::until(
            what,
            Duration::from_secs(10),
            Duration::from_millis(10),
            || {
                let (a, b) = (line(0), line(1));
                if pred(&a, &b) {
                    Ok(())
                } else {
                    Err(format!(
                        "{a:?} {b:?} DANEEL_TOAST={:?}",
                        l.h.tmux("host-c", &["display-message", "-p", "#{DANEEL_TOAST}"])
                    ))
                }
            },
        )
    };
    wait("the hosts line", &|a, b| {
        a.contains("hosts") && b.contains("hosts")
    });
    let config = daneel_core::config::load_dir(&l.h.path("c/daneel")).expect("config");
    let runtime = l.h.runtime();
    let clients =
        l.h.tmux("host-c", &["list-clients", "-F", "#{client_name}"]);
    let first = clients.lines().next().expect("a client").to_owned();
    let send = |to: Option<&str>, kind, glyph, subject: &str, text: &str| {
        let t = daneel_client::toast::Toast {
            kind,
            glyph,
            subject: subject.to_owned(),
            text: text.to_owned(),
        };
        daneel_lab::until(
            "the service takes the toast",
            Duration::from_secs(10),
            Duration::from_millis(50),
            || daneel_client::send_toast(&config, &runtime, to, &t).map_err(|e| e.message),
        );
    };
    use daneel_client::toast::Kind;
    send(Some(&first), Kind::Result, '◆', "seen", "2 web · seen");
    wait("on one client only", &|a, b| {
        a.contains("◆ 2 web · seen") != b.contains("◆ 2 web · seen")
    });
    // the chips stay on the line beside it
    let shows = if line(0).contains('◆') {
        line(0)
    } else {
        line(1)
    };
    assert!(
        shows.contains("host-a") && shows.find("host-a") < shows.find('◆'),
        "{shows}"
    );
    // a % of the text is not the time: tmux takes the time out of the format, not out of what a variable holds
    send(Some(&first), Kind::Result, '◆', "seen", "100% · %H:%M");
    wait("as it was said", &|a, b| {
        a.contains("◆ 100% · %H:%M") || b.contains("◆ 100% · %H:%M")
    });
    send(None, Kind::Host, '●', "host-b", "host-b back online");
    wait("on both", &|a, b| {
        a.contains("● host-b back online") && b.contains("● host-b back online")
    });
    // a host toast lasts 1.5 s, then the result that waited has the rest of its time, then nothing
    wait("all gone", &|a, b| {
        !(a.contains("back online")
            || b.contains("back online")
            || a.contains("2 web · seen")
            || b.contains("2 web · seen"))
    });
    // a right click on it takes it away, for that client (the bar's binding does what this one does: daneel toast dismiss)
    let bin = env!("CARGO_BIN_EXE_daneel");
    let cmd = format!(
        "XDG_CONFIG_HOME={} XDG_RUNTIME_DIR={} DANEEL_CLIENT='#{{client_name}}' {bin} toast dismiss",
        l.h.path("c").display(),
        runtime.display()
    );
    let bind =
        format!("if -F '#{{==:#{{mouse_status_range}},toast}}' {{ run-shell -b \"{cmd}\" }}");
    l.h.tmux("host-c", &["set-option", "-g", "mouse", "on"]);
    // as bar.nix: the toast goes at the release (gone at the press, the release opened the bar's menu), and the press does nothing there
    // (tmux's own press opens its window menu, which takes the release)
    l.h.tmux(
        "host-c",
        &["bind-key", "-n", "MouseDown3Status", "if -F 0 {}"],
    );
    l.h.tmux("host-c", &["bind-key", "-n", "MouseUp3Status", &bind]);
    // a failure lasts 4 s: gone within 2 s is the click's doing
    send(Some(&first), Kind::Failure, '✗', "move", "move refused");
    wait("to right-click", &|a, b| {
        a.contains("✗ move refused") || b.contains("✗ move refused")
    });
    let w = usize::from(!line(0).contains("✗ move refused"));
    let frame =
        l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")]);
    let y = frame.lines().count();
    let last = frame.lines().last().unwrap_or("");
    let x = last[..last.find('✗').expect("✗")].chars().count() + 2;
    for e in ['M', 'm'] {
        let ev = format!("\x1b[<2;{x};{y}{e}");
        l.h.tmux(
            "outer",
            &["send-keys", "-t", &format!("main:{w}"), "-l", &ev],
        );
    }
    daneel_lab::until(
        "dismissed",
        Duration::from_secs(2),
        Duration::from_millis(10),
        || {
            let (a, b) = (line(0), line(1));
            if a.contains("move refused") || b.contains("move refused") {
                Err(format!("{a:?} {b:?}"))
            } else {
                Ok(())
            }
        },
    );
    // a host that stops answering: from its second missed poll every client hears it, and when it is back
    let agent = l.h.path("host-b").join("bin/daneel-agent");
    let good = std::fs::read_to_string(&agent).expect("read");
    l.h.install_agent("host-b", "#!/bin/sh\nexit 255\n");
    wait("lost, on both", &|a, b| {
        a.contains("◐ host-b lost · retrying") && b.contains("◐ host-b lost · retrying")
    });
    l.h.install_agent("host-b", &good);
    wait("back, on both", &|a, b| {
        a.contains("● host-b back online") && b.contains("● host-b back online")
    });
}

/// A host that goes again soon after an outage is said lost within a poll or two, not after the outage's carried wait (release check T1;
/// service.rs Backoff, whose unit tests pin the waits alone). The waits grow 0.5, 1, 2, 4, 8 s: at the fifth failed poll the host is put back,
/// found 8 s later, and taken away again well before reconnect.stable_s (60 s). The first miss is then tried again in 0.5 s; with the carried
/// wait it would be 16 s.
#[test]
fn a_host_gone_again_soon_is_said_lost_at_once() {
    let Some(l) = Lab::bar("bar19", POLL, true) else {
        return;
    };
    l.h.tmux(
        "host-c",
        &["set-option", "-g", "status-right-length", "200"],
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-g",
            "status-right",
            &format!("[{BAR_HOSTS}]"),
        ],
    );
    let _s = l.service();
    let wait = |what: &str, secs: u64, pred: &dyn Fn(&str) -> bool| {
        daneel_lab::until(
            what,
            Duration::from_secs(secs),
            Duration::from_millis(10),
            || {
                let f = l.h.tmux("outer", &["capture-pane", "-p", "-t", "main:0"]);
                let line = f.lines().last().unwrap_or("");
                if pred(line) {
                    Ok(())
                } else {
                    Err(format!("{line:?}"))
                }
            },
        )
    };
    wait("the hosts line", 10, &|t| t.contains("hosts"));
    l.wait("host-b answers", |v| ok(v, "host-b"));
    let agent = l.h.path("host-b").join("bin/daneel-agent");
    let good = std::fs::read_to_string(&agent).expect("read");
    // each failed poll leaves a line: the agent counts its own runs
    let polls = l.h.path("failed");
    let gone = format!("#!/bin/sh\necho >> '{}'\nexit 255\n", polls.display());
    l.h.install_agent("host-b", &gone);
    let t0 = Instant::now();
    wait("lost", 10, &|t| t.contains("host-b lost · retrying"));
    daneel_lab::until(
        "five failed polls",
        Duration::from_secs(20),
        Duration::from_millis(50),
        || match std::fs::read_to_string(&polls).map_or(0, |t| t.lines().count()) {
            n if n >= 5 => Ok(()),
            n => Err(n.to_string()),
        },
    );
    eprintln!("five failed polls after {:?}", t0.elapsed());
    l.h.install_agent("host-b", &good);
    wait("back", 20, &|t| t.contains("host-b back online"));
    // both toasts over: what is seen from here on is the second outage's
    wait("the toasts gone", 10, &|t| {
        !t.contains("host-b lost") && !t.contains("back online")
    });
    l.h.install_agent("host-b", &gone);
    let t1 = Instant::now();
    // a poll, the quick retry, and room for a busy machine; far under the 16 s of the carried wait
    wait("lost again, soon", 8, &|t| {
        t.contains("host-b lost · retrying")
    });
    eprintln!("said lost again after {:?}", t1.elapsed());
}

/// A server that starts again knows nothing: it may say so, but not that nothing waits.
#[test]
fn a_new_tmux_server_gets_the_line() {
    let Some(l) = Lab::bar("bar4", POLL, true) else {
        return;
    };
    l.set_state("host-a", "ask");
    let _s = l.service();
    l.both_show("!1");
    l.h.stop_tmux("host-c");
    l.h.start_tmux("host-c");
    l.attach();
    let took = l.wait_bar(0, "the line", |b| {
        assert_ne!(b, Some(""), "says that nothing waits");
        b == Some("!1")
    });
    assert!(took < Duration::from_secs(13), "{took:?}");
    l.both_show("!1");
    l.set_state("host-a", "wait");
    l.both_show("");
}

#[test]
fn a_frozen_tmux_server_holds_up_nothing() {
    // The polls' timeout: at 600 ms no ssh poll answered in a gate at a load of ~90 (the bar "host-a ◐ host-b ◐" for 20 s, 2026-12-26); at
    // 2000 ms the changes measured as at 600 (unfrozen ~480 ms each, frozen the first ~680 ms and the rest ~440 ms, 4 runs).
    let Some(l) = Lab::bar("bar5", r#"{"interval_ms":500,"timeout_ms":2000}"#, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    // The same changes from the same state (idle, the line drawn ""), first with nothing frozen, then with this machine's server frozen
    // while the line is drawn "" (a toast of the first run may still end in it, which only keeps the bar inside a call longer). Held up, a change waits out a push (1 s, the bar's
    // deadline): ~1 s more for each change after the first if a push were in the poll's path, up to 1 s while the bar is inside a call if
    // the poll waited on the bar's thread. A busy machine slows both runs alike. The times are printed: a measurement, out of the gate
    // (coordinator, 12:55: a bound that measures the machine). The line after the server goes on says what the frozen run left (✓1). Five
    // changes, not three: a stall of the machine in one of them is outvoted (held_up).
    let changes = [
        ("ask", "blocked"),
        ("busy", "working"),
        ("done", "done"),
        ("ask", "blocked"),
        ("done", "done"),
    ];
    let reset = || {
        l.set_state("host-a", "wait");
        l.wait("idle", |v| state(v, "host-a") == Some("idle"));
        l.both_show("");
    };
    let run = || -> Vec<Duration> {
        changes
            .iter()
            .map(|(set, want)| {
                l.set_state("host-a", set);
                l.wait(want, |v| state(v, "host-a") == Some(*want))
            })
            .collect()
    };
    reset();
    let free = run();
    reset();
    let frozen = l.h.freeze_tmux("host-c");
    let held = run();
    eprintln!("a frozen server: unfrozen {free:?}, frozen {held:?}");
    assert!(!held_up(&free, &held), "unfrozen {free:?}, frozen {held:?}");
    let logged = |ev: &str| {
        daneel_lab::until(
            ev,
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
                // The last thing it says about the bar.
                if log
                    .lines()
                    .rfind(|l| l.contains(r#""ev":"bar."#))
                    .is_some_and(|l| l.contains(ev))
                {
                    Ok(())
                } else {
                    Err(log)
                }
            },
        )
    };
    logged("bar.down");
    frozen.resume();
    l.both_show("✓1");
    // The line may be there first: a push that was killed is still done once the server goes on.
    logged("bar.up");
}

/// Whether the changes seen with a server frozen took longer than the same ones unfrozen allow: the middle one frozen more than half a push
/// (500 ms) over the middle one unfrozen. Held up, every change after the first waits out a push (1 s, a timer: a busy machine does not
/// shorten it), so four of five are late; a stall of the machine is one or two changes, which the middle one does not see. Measured
/// unfrozen and frozen alike on a calm machine: 430-510 ms each. Red before (twice the slowest unfrozen one against every frozen one): at a
/// load of ~30, one frozen change of 1.75 s against 0.50 s unfrozen (2026-12-26). Its limits: a stall over three of the five frozen changes
/// alone is still red; a hold-up of the bar's thread alone (up to 1 s, the next poll waiting on it) is seen only when it costs the middle
/// change over 500 ms.
fn held_up(free: &[Duration], frozen: &[Duration]) -> bool {
    let middle = |v: &[Duration]| {
        let mut v = v.to_vec();
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or_default()
    };
    middle(frozen) > middle(free) + Duration::from_millis(500)
}

/// Its negative: changes that each wait out a 1 s push after the first are held up, on a calm machine and on a busy one; changes as
/// quick as unfrozen, as slow as a busy machine makes both, or one or two stalled ones among quick ones, are not.
#[test]
fn held_up_tells_a_wait_from_a_busy_machine() {
    let ms = |v: &[u64]| {
        v.iter()
            .map(|m| Duration::from_millis(*m))
            .collect::<Vec<_>>()
    };
    let calm = ms(&[430, 490, 500, 470, 480]);
    assert!(held_up(&calm, &ms(&[450, 1430, 1490, 1500, 1480])));
    assert!(held_up(
        &ms(&[800, 900, 900, 850, 950]),
        &ms(&[850, 1800, 1900, 1900, 1850])
    ));
    // the bar's thread holding up the next poll: about 1 s a change
    assert!(held_up(&calm, &ms(&[480, 1100, 1050, 1150, 1000])));
    assert!(!held_up(&calm, &ms(&[490, 500, 500, 470, 460])));
    assert!(!held_up(
        &ms(&[900, 1100, 1200, 1000, 950]),
        &ms(&[1000, 1500, 1700, 1100, 1200])
    ));
    // the red run of 2026-12-26 (one change of 1.75 s), and two stalls
    assert!(!held_up(&calm, &ms(&[480, 1750, 490, 500, 470])));
    assert!(!held_up(&calm, &ms(&[1300, 1750, 490, 500, 470])));
    // the middle ones, not the slowest or the mean; half a push over is not held up
    assert!(held_up(
        &ms(&[430, 2000, 480, 470, 450]),
        &ms(&[450, 1100, 990, 1000, 400])
    ));
    assert!(!held_up(&calm, &ms(&[980, 980, 980, 980, 980])));
    assert!(held_up(&calm, &ms(&[981, 981, 981, 981, 981])));
}

/// With no socket in the configuration, the server is found where the environment says, and only there.
#[test]
fn the_tmux_server_is_the_one_meant() {
    let Some(l) = Lab::with("which", POLL, &["host-c"], own(true)) else {
        return;
    };
    let uid = std::fs::metadata("/proc/self").expect("proc").uid();
    let dir = l.h.runtime().join(format!("tmux-{uid}"));
    std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700)
        .create(&dir)
        .expect("mkdir");
    let socket = dir.join("default");
    let socket = socket.to_str().expect("utf-8");
    let default = |args: &[&str]| {
        let mut c = std::process::Command::new("tmux");
        let o = daneel_lab::lab_env(&mut c, &l.h.path("decoy"))
            .args(["-S", socket, "-f", "/dev/null"])
            .args(args)
            .output()
            .expect("spawn");
        assert!(o.status.success(), "{o:?}");
        String::from_utf8(o.stdout).expect("utf-8")
    };
    default(&["new-session", "-d", "-s", "decoy", "/bin/sh"]);
    let has = || default(&["show-environment", "-gh"]).contains("DANEEL_STATUS");
    let s = l.service();
    l.wait("the configured one", |v| served(v) && ok(v, "host-c"));
    std::thread::sleep(Duration::from_millis(300)); // sleep: a push to the wrong server would have come by now
    assert!(!has(), "another server than the configured one was changed");
    let session = |v: &Value| {
        let p = host(v, "host-c")?.get("panes")?.as_array()?.first()?;
        Some(p.get("session")?.as_str()?.to_owned())
    };
    assert_eq!(session(&l.ls().1).as_deref(), Some("main"));
    drop(s);

    let file = l.h.path("c/daneel/config.json");
    let text = std::fs::read_to_string(&file).expect("read");
    let key = format!(r#""socket":"{}","#, l.h.path("host-c/tmux").display());
    assert!(text.contains(&key), "{text}");
    std::fs::write(&file, text.replace(&key, "")).expect("write");
    let _s = l.service();
    l.wait("the one of the environment", |v| {
        served(v) && session(v).as_deref() == Some("decoy")
    });
    daneel_lab::until(
        "the push",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            if has() {
                Ok(())
            } else {
                Err("never pushed".to_owned())
            }
        },
    );
    assert_eq!(l.h.refused(), None);
}

/// Which server it is, with no socket in the configuration. Without TMUX_TMPDIR the runtime directory has one, so that /tmp is never looked at.
#[test]
fn the_environment_names_the_tmux_server() {
    use std::os::unix::fs::PermissionsExt;
    let Some(l) = Lab::with("env", POLL, &[], |_| {
        r#","self":{"name":"host-c"}"#.to_owned()
    }) else {
        return;
    };
    let uid = std::fs::metadata("/proc/self").expect("proc").uid();
    let base = |name: &str| {
        if name == "r" {
            l.h.runtime()
        } else {
            l.h.path(name)
        }
    };
    let chmod = |name: &str, mode| {
        let dir = base(name).join(format!("tmux-{uid}"));
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).expect("chmod");
    };
    for name in ["one", "r"] {
        let dir = base(name).join(format!("tmux-{uid}"));
        std::fs::create_dir_all(&dir).expect("mkdir");
        chmod(name, 0o700);
        let mut c = std::process::Command::new("tmux");
        let o = daneel_lab::lab_env(&mut c, &l.h.path(name))
            .arg("-S")
            .arg(dir.join("default"))
            .args([
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-s",
                name,
                "/bin/sh",
            ])
            .output()
            .expect("spawn");
        assert!(o.status.success(), "{o:?}");
    }
    std::fs::create_dir(l.h.path("empty")).expect("mkdir");
    let session = |tmpdir: Option<&str>| {
        let mut c = l.daneel(&["--json", "ls"]);
        // The agent obeys this one; daneel's own choice goes before it.
        c.env("DANEEL_TMUX_SOCKET", "/nonexistent");
        match tmpdir {
            Some(d) => c.env("TMUX_TMPDIR", l.h.path(d)),
            None => c.env_remove("TMUX_TMPDIR"),
        };
        let o = c.output().expect("spawn");
        let v = daneel_json::parse(String::from_utf8(o.stdout).expect("utf-8").trim_end());
        let v = v.expect("JSON");
        let h = host(v.get("data").expect("data"), "host-c")
            .expect("host-c")
            .clone();
        assert!(ok(v.get("data").expect("data"), "host-c"), "{v}");
        let p = h
            .get("panes")
            .and_then(Value::as_array)
            .and_then(<[Value]>::first);
        p.and_then(|p| p.get("session"))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    assert_eq!(session(Some("one")).as_deref(), Some("one"));
    assert_eq!(session(None).as_deref(), Some("r"), "XDG_RUNTIME_DIR");
    assert_eq!(
        session(Some("empty")),
        None,
        "only TMUX_TMPDIR when there is one"
    );
    // Anyone could have made it.
    chmod("one", 0o707);
    assert_eq!(session(Some("one")), None, "a directory open to others");
    chmod("one", 0o700);
    assert_eq!(session(Some("one")).as_deref(), Some("one"));
    assert_eq!(l.h.refused(), None, "went looking by itself");

    // A service that watches another server than this shell would is not believed.
    let _s = l.service();
    l.wait("the service", |v| served(v) && ok(v, "host-c"));
    let mut c = l.daneel(&["status"]);
    c.env("TMUX_TMPDIR", l.h.path("one"));
    assert_eq!(c.output().expect("spawn").stdout, b"daneel ?\n");
    let mut c = l.daneel(&["--json", "ls"]);
    c.env("TMUX_TMPDIR", l.h.path("one"));
    let out = String::from_utf8(c.output().expect("spawn").stdout).expect("utf-8");
    assert!(out.contains(r#""source":"hosts""#), "{out}");
}

/// The lab's own guard: a service that goes for a server outside is caught.
#[test]
fn the_lab_keeps_other_servers_out_of_reach() {
    let Some(l) = Lab::with("guard", POLL, &["host-c"], own(true)) else {
        return;
    };
    let file = l.h.path("c/daneel/config.json");
    let text = std::fs::read_to_string(&file).expect("read");
    let ours = l.h.path("host-c/tmux");
    let other = "/nonexistent/tmux";
    std::fs::write(&file, text.replace(ours.to_str().expect("utf-8"), other)).expect("write");
    let _s = l.service();
    let r = daneel_lab::until(
        "the refusal",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || l.h.refused().ok_or_else(|| "not caught".to_owned()),
    );
    assert!(r.contains(other), "{r}");
    drop(_s);
    l.h.refused();
}

/// The gate for the bar: 95 of 100 changes, remote and local, are drawn within 2.5 s at the real interval, at no more than 35 calls a minute.
/// `DANEEL_D2_EVENTS=60 cargo test -p daneel-cli --test bar -- --ignored --nocapture`
#[test]
#[ignore = "takes minutes"]
fn gate_bar_latency() {
    let Some(l) = Lab::bar("gatebar", r#"{"interval_ms":2000}"#, true) else {
        panic!("the gate needs tmux and sshd");
    };
    let events: usize =
        std::env::var("DANEEL_D2_EVENTS").map_or(20, |n| n.parse().expect("a number"));
    // A job in the bar, as real ones have; every push runs it again.
    let left = format!("#(date +%%N >>{0}; echo x)", l.h.path("jobs").display());
    l.h.tmux("host-c", &["set-option", "-g", "status-left", &left]);
    let _s = l.service();
    l.both_show("");
    let (t, before) = (Instant::now(), l.calls("host-a"));
    let mut times = Vec::with_capacity(events);
    let mut x = 0x9E37_79B9_u64;
    for i in 0..events {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        std::thread::sleep(Duration::from_millis((x >> 40) % 2000)); // sleep: changes spread over the interval, on purpose
        let host = ["host-a", "host-c"][i % 2];
        let (set, want) = [("ask", "!1"), ("busy", "⧗1"), ("done", "✓1")][i % 3];
        let start = Instant::now();
        l.set_state(host, set);
        for w in 0..2 {
            l.wait_bar(w, want, |b| b == Some(want));
        }
        times.push(start.elapsed());
        l.set_state(host, "wait");
        l.both_show("");
    }
    let minutes = t.elapsed().as_secs_f64() / 60.0;
    let rate = (l.calls("host-a") - before) as f64 / minutes;
    times.sort();
    let p95 = times[(events * 95).div_ceil(100) - 1];
    eprintln!(
        "bar: {events} events, median {:?}, p95 {p95:?}, max {:?}, {rate:.1} calls/min",
        times[events / 2],
        times[events - 1]
    );
    assert!(p95 <= Duration::from_millis(2500) && rate <= 35.0);
    assert!(events >= 20, "too few to mean anything");
}

/// What there is room for in a narrow bar, one line for each thing it can say. tmux draws it on its own here, without a service.
#[test]
fn the_bar_looks_as_it_should() {
    if !tmux_present() {
        return;
    }
    let (s, out) = (Server::start("barin"), Server::start("barout"));
    for (k, v) in [
        ("status-style", "default"),
        // 3.8 underlines it unless told otherwise.
        ("window-status-current-style", "default"),
        ("status-interval", "0"),
        ("status-right-length", "100"),
        ("status-right", BAR_FORMAT),
        ("status-left", "[#S] "),
    ] {
        s.ok(&["set-option", "-g", k, v]);
    }
    s.ok(&["set-option", "-g", "window-status-format", "#I:#W"]);
    s.ok(&["set-option", "-g", "window-status-current-format", "#I:#W*"]);
    s.ok(&["rename-window", "-t", "lab:0", "editor"]);
    s.ok(&["new-window", "-d", "-t", "lab:1", "-n", "agent"]);
    out.ok(&["set-option", "-g", "status", "off"]);
    out.ok(&["resize-window", "-t", "lab:0", "-x", "45", "-y", "4"]);
    let attach = format!(
        "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach",
        s.sock()
    );
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    for (name, w) in scenes::BARS.iter().zip([45, 64, 120]) {
        out.ok(&[
            "resize-window",
            "-t",
            "lab:0",
            "-x",
            &w.to_string(),
            "-y",
            "4",
        ]);
        let width = w.to_string();
        s.wait(&["list-clients", "-F", "#{client_width}"], |c| c == width);
        let client = s.ok(&["list-clients", "-F", "#{client_name}"]);
        let mut rows = Vec::new();
        for (i, (line, until)) in [
            ("", "9999999999"),
            ("!2 ✗1 ✓1 ⧗2", "9999999999"),
            (
                "!12 ✓3 ⧗24 host-b ◐5m host-c ⚠ host-d … host-e ?3",
                "9999999999",
            ),
            ("!2 ✗1 ✓1 ⧗2", "0"),
        ]
        .into_iter()
        .enumerate()
        {
            s.ok(&["set-environment", "-gh", "DANEEL_STATUS", line]);
            s.ok(&["set-environment", "-gh", "DANEEL_UNTIL", until]);
            // Something that says this one has been drawn.
            let nth = format!("[{i}] ");
            s.ok(&["set-option", "-g", "status-left", &nth]);
            s.ok(&["refresh-client", "-S", "-t", &client]);
            out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
                t.lines()
                    .nth(3)
                    .is_some_and(|l| l.starts_with(nth.trim_end()))
            });
            let frame = out.ok(&["capture-pane", "-peN", "-t", "lab:0"]);
            rows.extend(parse_capture(&frame, w, 4).pop());
        }
        check_golden(name, &frame_text(rows.iter().map(Vec::as_slice)));
    }
}

/// bar.clock: the hosts line ends with the time unless the service pushed DANEEL_CLOCK=0; with no service, as by default.
#[test]
fn the_clock_is_a_setting() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("clock");
    s.ok(&["set-environment", "-gh", "DANEEL_SELF", "host-c"]);
    let line = || s.ok(&["display-message", "-p", BAR_HOSTS]);
    let time = |l: &str| {
        l.trim_end()
            .rsplit(' ')
            .next()
            .is_some_and(|t| t.len() == 5 && t.as_bytes()[2] == b':')
    };
    assert!(time(&line()), "{}", line());
    s.ok(&["set-environment", "-gh", "DANEEL_CLOCK", "1"]);
    assert!(time(&line()), "{}", line());
    s.ok(&["set-environment", "-gh", "DANEEL_CLOCK", "0"]);
    assert!(line().trim_end().ends_with("host-c"), "{}", line());
}

/// Board 27's Hide from bar (D4e): `daneel hide` takes a host's chip off one client's bar only, the host menu then offers Show in bar,
/// and `daneel show` puts it back; this machine's chip cannot go.
#[test]
fn a_host_hidden_from_one_bar() {
    let Some(l) = Lab::bar("hide", POLL, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    for (k, v) in [
        ("XDG_CONFIG_HOME", l.h.path("c")),
        ("XDG_RUNTIME_DIR", l.h.runtime().to_path_buf()),
    ] {
        t(&["set-environment", "-g", k, &v.display().to_string()]);
    }
    t(&[
        "set-option",
        "-g",
        "@daneel_panel_cmd",
        "display-message 'panel @ARGS@'",
    ]);
    t(&["set-option", "-g", "status-right-length", "200"]);
    t(&[
        "set-option",
        "-g",
        "status-right",
        &format!("[#{{@mark}}{BAR_HOSTS}]"),
    ]);
    for w in 0..2 {
        l.wait_bar(w, "every chip", |b| {
            b.is_some_and(|b| b.contains("host-a") && b.contains("host-b"))
        });
    }
    // client 0 is the one in the outer window 0: its tty
    let tty = l.h.tmux(
        "outer",
        &["display-message", "-p", "-t", "main:0", "#{pane_tty}"],
    );
    let client = tty.trim().to_owned();
    assert!(
        t(&["list-clients", "-F", "#{client_name}"])
            .lines()
            .any(|c| c == client)
    );
    // as run-shell gives it: socket, server, session
    let tmux = t(&["display-message", "-p", "#{socket_path},#{pid},0"]);
    let run = |args: &[&str]| {
        let out = l
            .daneel(args)
            .env("DANEEL_CLIENT", &client)
            .env("TMUX", tmux.trim())
            .output()
            .expect("run");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    // a stand-in for the bar's layout script, which `hide` and `show` run; @daneel_rows_at at bar.rows_max, or the service would run it too
    let ran = l.h.path("rows-ran");
    let layout = format!("echo ran >>'{}'", ran.display());
    t(&["set-option", "-g", "@daneel_rows_at", "4/24/side"]);
    t(&["set-option", "-g", "@daneel_rows", &layout]);
    let layouts = |n: usize| {
        daneel_lab::until(
            "the layout's runs",
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let got = std::fs::read_to_string(&ran).unwrap_or_default();
                if got.lines().count() == n {
                    Ok(())
                } else {
                    Err(format!("{got:?}, not {n} lines"))
                }
            },
        )
    };
    let (ok, said, err) = run(&["hide", "host-b"]);
    layouts(1);
    assert!(
        ok && said.contains("host-b · hidden from this bar"),
        "{said}{err}"
    );
    // every client drawn again after the change, each read once it shows the mark (hide redraws its own client only: an old frame of
    // client 1 would pass for one that kept host-b)
    t(&["set-option", "-g", "@mark", "1"]);
    for c in t(&["list-clients", "-F", "#{client_name}"]).lines() {
        t(&["refresh-client", "-S", "-t", c]);
    }
    l.wait_bar(0, "host-b gone from client 0", |b| {
        b.is_some_and(|b| b.starts_with('1') && b.contains("host-a") && !b.contains("host-b"))
    });
    l.wait_bar(1, "host-b still on client 1", |b| {
        b.is_some_and(|b| b.starts_with('1') && b.contains("host-b"))
    });
    // this machine's chip stays
    let (ok, _, err) = run(&["hide", "host-c"]);
    assert!(!ok && err.contains("always on the bar"), "{err}");
    // the host menu of client 0 offers to show it again
    let (ok, _, err) = run(&["menu", "host", "@2", "3"]);
    assert!(ok, "{err}");
    daneel_lab::until(
        "Show in bar",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            let s = l.h.tmux("outer", &["capture-pane", "-p", "-t", "main:0"]);
            if s.contains("Show in bar") && !s.contains("Hide from bar") {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
    t(&["send-keys", "-K", "-c", &client, "q"]);
    let (ok, said, err) = run(&["show", "@2"]);
    assert!(
        ok && said.contains("host-b · shown in this bar"),
        "{said}{err}"
    );
    layouts(2);
    l.wait_bar(0, "host-b back on client 0", |b| {
        b.is_some_and(|b| b.contains("host-b"))
    });
    assert_eq!(
        t(&["show-environment", "-gh", "DANEEL_HIDDEN"]).trim_end(),
        "DANEEL_HIDDEN=␞"
    );
}

/// Measured on the lab's tmux: display-message -p keeps `##` as `##` (the style parser turns it into one `#`), so the text is read as tmux draws it: the `#[...]` blocks out, then `##` as `#`.
fn drawn(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('#') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("##") {
            out.push('#');
            rest = r;
        } else if let Some(r) = rest.strip_prefix("#[") {
            rest = r.split_once(']').map_or("", |(_, t)| t);
        } else {
            out.push('#');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn the_view_header_says_where_and_what() {
    use daneel_core::theme::{ACTIVE, ASKS, DIM, DONE, ERROR, GROUND, HOST, HOST_TAG, UI, WORKING};
    if !tmux_present() {
        return;
    }
    let s = Server::start("vhead");
    let wide = |w: &str| s.ok(&["resize-window", "-t", "0", "-x", w, "-y", "10"]);
    wide("120");
    // -u: the flake sandbox has no UTF-8 locale, and tmux prints every non-ASCII character as _ without it (measured 2026-12-14, the
    // gate; the working tree passed with a UTF-8 locale)
    s.ok(&["set-option", "-w", "-t", "0", "@daneel_host", "host-b"]);
    s.ok(&["set-environment", "-gh", "DANEEL_SELF", "host-a"]);
    let pane = s.ok(&["-u", "display-message", "-p", "#{pane_id}"]);
    // Measured on the lab's tmux: select-pane -T expands formats in the title (`#{pid}` became a number), which a real title never does; the title comes by OSC 2, as an agent's does.
    let raw = |title: &str| {
        s.ok(&[
            "respawn-pane",
            "-k",
            "-t",
            &pane,
            "-e",
            &format!("T={title}"),
            "printf '\\033]2;%s\\033\\\\' \"$T\"; exec sleep 600",
        ]);
        until(
            "the title is set",
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let got = s.ok(&["-u", "display-message", "-p", "-t", &pane, "#{pane_title}"]);
                (got == title).then_some(()).ok_or(got)
            },
        );
        s.ok(&["-u", "display-message", "-p", "-t", &pane, VIEW_HEADER])
    };
    // the blanks that fill the row are the line's, not words
    let words = |r: &str| drawn(r).trim_end().to_owned();
    let said = |title: &str| words(&raw(title));
    let live = |name: &str, tail: &str| {
        format!(
            " host-b  \u{203a} {name} \u{b7} viewed from host-a \u{b7} input goes to host-b{tail}"
        )
    };
    let colour = |c: u32, glyph: &str| format!("#[fg=#{c:06x}]{glyph}");
    // board 45: the asks' mark on its plate, as on the bar
    let plate = format!("#[bg=#{ASKS:06x}]#[fg=#{GROUND:06x}]#[bold]!");
    let cases = [
        (
            "blocked:permission|mobile",
            live("mobile", " \u{b7} ! host-b: asks permission"),
            Some(plate.clone()),
        ),
        (
            "blocked:question|mobile",
            live("mobile", " \u{b7} ! host-b: asks question"),
            Some(plate.clone()),
        ),
        (
            "blocked:auth|mobile",
            live("mobile", " \u{b7} ! host-b: asks auth"),
            Some(plate.clone()),
        ),
        (
            "ask|mobile",
            live("mobile", " \u{b7} ! host-b: asks"),
            Some(plate.clone()),
        ),
        (
            "blocked|mobile",
            live("mobile", " \u{b7} ! host-b: asks"),
            Some(plate.clone()),
        ),
        (
            "error|api",
            live("api", " \u{b7} \u{2717} host-b: error"),
            Some(colour(ERROR, "\u{2717}")),
        ),
        (
            "done|web",
            live("web", " \u{b7} \u{2713} host-b: done"),
            Some(colour(DONE, "\u{2713}")),
        ),
        (
            "busy|x",
            live("x", " \u{b7} \u{29d7} host-b: working"),
            Some(colour(WORKING, "\u{29d7}")),
        ),
        (
            "working|x",
            live("x", " \u{b7} \u{29d7} host-b: working"),
            Some(colour(WORKING, "\u{29d7}")),
        ),
        ("idle|x", live("x", ""), None),
        ("wait|x", live("x", ""), None),
        ("|x", live("x", ""), None),
        (
            "done|a|b",
            live("a|b", " \u{b7} \u{2713} host-b: done"),
            None,
        ),
        (
            "done|a,b}c",
            live("a,b}c", " \u{b7} \u{2713} host-b: done"),
            None,
        ),
        // the window's index and its folder after the name, from an agent that was asked for them (board 45: host, project, window)
        (
            "ask|web|4 mobile",
            live("mobile \u{203a} 4:web", " \u{b7} ! host-b: asks"),
            Some(plate.clone()),
        ),
        (
            "|a|b|12 two words",
            live("two words \u{203a} 12:a|b", ""),
            None,
        ),
        // the window is in another session by now: no index
        ("|web| mobile", live("web", ""), None),
        // a dead pane has no folder: no empty place between two \u{203a}
        ("|web|4 ", live("web", ""), None),
        // a name that ends in a | and something else than those two
        ("|a|b c", live("a|b c", ""), None),
        // the remote's state word cannot claim the lost line: only the tab's own `off|HOST` is it
        ("off|mobile", live("mobile", ""), None),
        (
            "off|host-b",
            " host-b  \u{203a} \u{25d0} connection lost \u{b7} r tries again \u{b7} Enter closes"
                .to_owned(),
            None,
        ),
        // no `|`: a fresh pane (its title is the host name), connecting, an ssh prompt, an older agent
        (
            "plain",
            " host-b  \u{203a} connecting\u{2026}".to_owned(),
            None,
        ),
    ];
    for (title, want, glyph) in &cases {
        let r = raw(title);
        assert_eq!(&words(&r), want, "{title}");
        // the machine as a chip, and the line under the whole row in the state's colour
        assert!(
            r.contains(&format!("#[bg=#{HOST_TAG:06x}]#[fg=#{HOST:06x}] host-b ")),
            "{title}: {r}"
        );
        let line = match *title {
            "off|host-b" => format!("#[dashed-underscore]#[us=#{DIM:06x}]"),
            "plain" => format!("#[underscore]#[us=#{WORKING:06x}]"),
            _ => format!("#[underscore]#[us=#{UI:06x}]"),
        };
        assert!(r.starts_with(&line), "{title}: {r}");
        assert!(drawn(&r).ends_with(&" ".repeat(120)), "{title}: {r:?}");
        if let Some(g) = glyph {
            assert!(r.contains(g.as_str()), "{title}: {r}");
        }
    }

    // A name that is a format or a style shows as typed, and adds no style of its own.
    let hostile = "error|#[fg=red]#{pid}#";
    let (plain, bad) = (raw("error|api"), raw(hostile));
    assert_eq!(
        words(&bad),
        live("#[fg=red]#{pid}#", " \u{b7} \u{2717} host-b: error")
    );
    assert!(bad.contains("##[fg=red]##{pid}##"), "{bad}");
    // the one `#[` more is the name's own, as `##[`: text to the style parser
    assert_eq!(plain.matches("#[").count() + 1, bad.matches("#[").count());

    // what does not fit goes, the state last: 92 columns of words, three times host-b and host-a leave 30 for the place; without "viewed from" 59
    // leave 12 for the name
    let at = |w: &str, title: &str| {
        wide(w);
        said(title)
    };
    let rest = "\u{b7} input goes to host-b \u{b7} ! host-b: asks";
    assert!(at("116", "ask|web").contains("viewed from host-a"));
    assert_eq!(
        at("115", "ask|web"),
        format!(" host-b  \u{203a} web {rest}")
    );
    assert_eq!(at("77", "ask|web"), format!(" host-b  \u{203a} web {rest}"));
    assert_eq!(at("76", "ask|web"), " host-b  \u{203a} web \u{b7} ! asks");
    // the project and the index go as one, before "input goes to", and never in part: 47 and three times host-b leave 18 for them and the name
    let place = "ask|web|4 mobile";
    let full = format!(" host-b  \u{203a} mobile \u{203a} 4:web {rest}");
    assert_eq!(at("115", place), full);
    assert_eq!(at("79", place), full);
    assert_eq!(at("78", place), format!(" host-b  \u{203a} web {rest}"));
    // the longest state and name the agent sends, at every width (tmux's border takes two columns): the state is whole
    let name = "a".repeat(40);
    let title = format!("blocked:permission|{name}|123 {}", "p".repeat(20));
    raw(&title);
    for w in 42..=170 {
        wide(&w.to_string());
        let text = words(&s.ok(&["-u", "display-message", "-p", "-t", &pane, VIEW_HEADER]));
        assert!(text.ends_with("asks permission"), "{w}: {text}");
        assert!(text.chars().count() <= w - 2, "{w}: {text}");
        let shown = text.chars().filter(|c| *c == 'a').count();
        assert!(shown >= 7, "{w}: {text}");
        let folder = text.chars().filter(|c| *c == 'p').count();
        assert!([1, 2, 21, 22].contains(&folder), "{w}: {text}");
    }
    wide("170");
    assert!(said(&title).contains(&name));
    wide("120");

    s.ok(&["set-environment", "-gru", "DANEEL_SELF"]);
    assert_eq!(
        said("done|web"),
        " host-b  \u{203a} web \u{b7} input goes to host-b \u{b7} \u{2713} host-b: done"
    );
    // View only (board 45): blue under it, and VIEW ONLY at every width, with "i type into it" where "input goes to" would be
    s.ok(&["set-option", "-p", "-t", &pane, "@daneel_view_ro", "1"]);
    assert_eq!(
        said("done|web"),
        " host-b  \u{203a} web \u{b7} VIEW ONLY \u{b7} i type into it \u{b7} \u{2713} host-b: done"
    );
    assert!(
        raw("done|web").contains(&format!("#[us=#{ACTIVE:06x}]")),
        "{}",
        raw("done|web")
    );
    assert!(!raw("done|web").contains(&format!("#[us=#{UI:06x}]")));
    assert_eq!(
        at("76", "ask|web"),
        " host-b  \u{203a} web \u{b7} VIEW ONLY \u{b7} ! asks"
    );
    raw(&title);
    for w in 42..=170 {
        wide(&w.to_string());
        let text = words(&s.ok(&["-u", "display-message", "-p", "-t", &pane, VIEW_HEADER]));
        assert!(text.contains("VIEW ONLY"), "{w}: {text}");
        assert!(text.ends_with("asks permission"), "{w}: {text}");
        assert!(text.chars().count() <= w - 2, "{w}: {text}");
        // the name gives way where 8 columns of it do not fit beside VIEW ONLY: 11 of chip, 9 of name, 12 of VIEW ONLY, 20 of state
        let named = text.chars().filter(|c| *c == 'a').count() >= 8;
        assert!(
            named || text.contains("\u{203a} VIEW ONLY \u{b7}"),
            "{w}: {text}"
        );
        assert!(named || w < 54, "{w}: {text}");
    }
    s.ok(&["set-option", "-p", "-u", "-t", &pane, "@daneel_view_ro"]);
    s.ok(&["kill-server"]);
}

/// F5 a: with a configuration that does not load, the bar's menu still opens: Settings first, the rest greyed with why. It used to open nothing.
#[test]
fn the_bar_menu_opens_with_a_configuration_that_does_not_load() {
    let Some(l) = Lab::bar("barbroken", POLL, true) else {
        return;
    };
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    t(&[
        "set-option",
        "-g",
        "@daneel_panel_cmd",
        "display-message 'panel @ARGS@'",
    ]);
    for (k, v) in [
        ("XDG_CONFIG_HOME", l.h.path("c")),
        ("XDG_RUNTIME_DIR", l.h.runtime().to_path_buf()),
    ] {
        t(&["set-environment", "-g", k, &v.display().to_string()]);
    }
    let client = t(&["list-clients", "-F", "#{client_name}"])
        .lines()
        .next()
        .expect("a client")
        .to_owned();
    // no configuration, no tmux.socket: the server that ran the binding, as run-shell names it; the default place has none
    let file = l.h.path("c/daneel/config.json");
    let tmpdir = l.h.path("tmpdir");
    std::fs::create_dir_all(&tmpdir).expect("mkdir");
    let tmux = format!("{},1,0", l.h.path("host-c/tmux").display());
    let good = std::fs::read_to_string(&file).expect("read");
    std::fs::write(&file, good.replacen('{', r#"{"bogus_key":1,"#, 1)).expect("write");
    let out = l
        .daneel(&["menu", "bar", "3"])
        .env("DANEEL_CLIENT", &client)
        .env("TMUX_TMPDIR", &tmpdir)
        .env("TMUX", &tmux)
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "menu bar: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let ms = Duration::from_millis;
    let s = daneel_lab::until("the bar menu", ms(3000), ms(20), || {
        // two clients are attached, and which of them tmux lists first is its own affair
        let both: Vec<String> = (0..2)
            .map(|w| {
                l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")])
            })
            .collect();
        match both.iter().find(|s| s.contains("Settings")) {
            Some(s) => Ok(s.clone()),
            None => Err(both.join("\n")),
        }
    });
    assert!(s.contains("the configuration does not load"), "{s}");
    let at = |w: &str| s.lines().position(|l| l.contains(w));
    assert!(
        at("Settings").is_some() && at("Settings") < at("Daneel panel"),
        "Settings first:\n{s}"
    );
}

/// Board 48 / audit 5: the tab menu's New session… popup takes the whole width of a client under 80 columns, and not of a wider one.
#[test]
fn the_tab_menus_dialog_is_full_width_under_80_columns() {
    let Some(l) = Lab::bar("barnarrow", POLL, true) else {
        return;
    };
    let _s = l.service();
    l.both_show("");
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    for (k, v) in l.daneel(&[]).get_envs() {
        let (k, v) = (k.to_str().expect("UTF-8"), v.and_then(|v| v.to_str()));
        t(&["set-environment", "-g", k, v.expect("UTF-8")]);
    }
    t(&[
        "set-option",
        "-g",
        "@daneel_palette_cmd",
        "display-message x",
    ]);
    t(&[
        "set-option",
        "-g",
        "@daneel_panel_cmd",
        "display-message x @ARGS@",
    ]);
    let ms = Duration::from_millis;
    let client = t(&["list-clients", "-F", "#{client_name} #{window_id}"]);
    let mut on = client.lines().next().expect("a client").split(' ');
    let (client, window) = (on.next().unwrap().to_owned(), on.next().unwrap().to_owned());
    // the outer window that shows that client: the one whose capture has the bar
    for width in [70, 130] {
        for w in ["main:0", "main:1"] {
            l.h.tmux(
                "outer",
                &[
                    "resize-window",
                    "-t",
                    w,
                    "-x",
                    &width.to_string(),
                    "-y",
                    "30",
                ],
            );
        }
        daneel_lab::until("the client's width", ms(5000), ms(20), || {
            let w = t(&["display-message", "-p", "-c", &client, "#{client_width}"]);
            if w.trim() == width.to_string() {
                Ok(())
            } else {
                Err(w)
            }
        });
        let out = l
            .daneel(&["menu", "tab-new", &window, "W"])
            .env("DANEEL_CLIENT", &client)
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        // the popup's top border carries the title: it runs from the first column to the last at the full width
        let top = daneel_lab::until("the popup", ms(5000), ms(20), || {
            let s = (0..2)
                .map(|w| {
                    l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")])
                })
                .collect::<Vec<_>>();
            s.iter()
                .flat_map(|s| s.lines())
                .find(|l| l.contains(" new session "))
                .map(str::to_owned)
                .ok_or_else(|| s.join("\n"))
        });
        let full = top.starts_with('╭') && top.trim_end().ends_with('╮');
        let cols = top.trim_end().chars().count();
        assert_eq!(
            (full, cols == width),
            (width < 80, width < 80),
            "{width} columns: {top:?}"
        );
        for w in ["main:0", "main:1"] {
            l.h.tmux("outer", &["send-keys", "-t", w, "Escape"]);
        }
        daneel_lab::until("the popup closed", ms(5000), ms(20), || {
            let s = (0..2)
                .map(|w| {
                    l.h.tmux("outer", &["capture-pane", "-p", "-t", &format!("main:{w}")])
                })
                .collect::<String>();
            if s.contains(" new session ") {
                Err(s)
            } else {
                Ok(())
            }
        });
    }
}

/// the plan's limits: what the status line wrote (`$XDG_STATE_HOME/daneel/limits`, its mtime the writing time) stands after this
/// machine's chip on the hosts line as tmux draws it, `%` as it is (the line is expanded again with strftime: the chip writes `%%`). A
/// window past its reset goes at the next bar; no file, no chip. Negative first: before the file, nothing.
#[test]
fn the_plans_limits_stand_after_this_machines_chip() {
    let Some(l) = Lab::bar("limits", POLL, true) else {
        return;
    };
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    t(&["set-option", "-g", "status-right-length", "200"]);
    t(&[
        "set-option",
        "-g",
        "status-right",
        &format!("[{BAR_HOSTS}]"),
    ]);
    let file = l.h.path("state/daneel/limits");
    std::fs::create_dir_all(file.parent().expect("dir")).expect("mkdir");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let _s = l.service();
    l.wait_bar(0, "the hosts line", |b| {
        b.is_some_and(|b| b.contains("host-c"))
    });
    let b = l.bar_of(0).unwrap_or_default();
    assert!(!b.contains("7d"), "{b}");
    std::fs::write(
        &file,
        format!("5h 12 {} 7d 81.5 {}\n", now + 3600, now + 7200),
    )
    .expect("write");
    l.wait_bar(0, "the limits", |b| {
        b.is_some_and(|b| b.contains("host-c") && b.contains("5h 12% · 7d 81%"))
    });
    let b = l.bar_of(0).unwrap_or_default();
    assert!(!b.contains("%%"), "{b}");
    assert!(b.find("host-c") < b.find("5h 12%"), "{b}");
    // the 5-hour window past its reset: the 7-day alone
    std::fs::write(&file, format!("5h 12 {} 7d 81 {}\n", now - 1, now + 7200)).expect("write");
    l.wait_bar(0, "the 7-day alone", |b| {
        b.is_some_and(|b| b.contains("7d 81%") && !b.contains("5h"))
    });
    std::fs::remove_file(&file).expect("rm");
    l.wait_bar(0, "no chip", |b| {
        b.is_some_and(|b| b.contains("host-c") && !b.contains("7d"))
    });
}
