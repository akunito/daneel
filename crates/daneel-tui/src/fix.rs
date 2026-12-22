//! Board 44's "What to do…" popup: `daneel fix --popup HOST`, from the host chip menu. What daneel_client::fix says, wrapped, never cut; C asks
//! the host again (and tells the service, which unparks it), y copies the one command or line, esc closes.

use crate::view::{
    alarm_style, code_style, dim_style, head_style, lines_of, small, too_small, trouble_style,
    words_style, wrapped,
};
use daneel_client::fix::{Fix, Tone};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_term::{Event, Frame, Key, Terminal, columns};
use std::path::Path;
use std::time::Duration;

/// What opened it, as its title says (board 44: the chip menu; the panel's host menu and the tab menu's Host ▸ open it too, Panel release
/// check F9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    Chip,
    Panel,
    Tab,
}

/// The frame as the chip menu opens it.
#[cfg(test)]
fn frame(f: &Fix, said: Option<&str>, w: usize, h: usize) -> Frame {
    frame_from(f, said, w, h, Opened::Chip)
}

/// The frame: a title, the lines by tone, and the keys; `said`: what the last key did.
pub fn frame_from(f: &Fix, said: Option<&str>, w: usize, h: usize, opened: Opened) -> Frame {
    if too_small(w, h) {
        return small(w, h);
    }
    let mut fr = Frame::new(w, h);
    let mut x = fr.put(1, 0, &f.host, head_style(), w);
    let what = match f.code {
        None => "answers",
        Some(Code::HostKeyUnknown | Code::HostKeyChanged) => "⚠ host key · a person must act",
        Some(Code::HostAuth) => "⚠ auth · a person must act",
        Some(Code::AgentMissing) => "⚠ no agent · a person must act",
        Some(Code::AgentProtocol) => "⚠ version · a person must act",
        Some(_) => "⚠ a person must act",
    };
    // how it was opened, and esc at the right, where there is room for both
    let how = match opened {
        Opened::Chip => " · from the chip menu: What to do…",
        Opened::Panel => " · from the panel's host menu: What to do…",
        Opened::Tab => " · from the tab menu's Host ▸: What to do…",
    };
    x = fr.put(
        x + 1,
        0,
        what,
        if f.code == Some(Code::HostKeyChanged) {
            alarm_style()
        } else {
            dim_style()
        },
        w,
    );
    if f.code.is_some() && x + columns(how) + 6 <= w {
        x = fr.put(x, 0, how, dim_style(), w);
    }
    if x + 6 <= w {
        fr.put(w - 4, 0, "esc", head_style(), 3);
    }
    let foot = h - 1;
    // Never cut without saying so (audit of fix-from: at 80x24 the poller line's warnings fell off): when the lines do not fit, the row above
    // the keys says where all of it is. Drawn twice then; a popup, not a hot path.
    // `y` copies only a line the person can read here (re-review: at 40x10 it copied one that was not drawn)
    let copyable = if !body(&mut Frame::new(w, h), f, w, foot).0 {
        let (_, shown) = body(&mut fr, f, w, foot - 1);
        let more = format!("… more: daneel fix {}", f.host);
        fr.put(1, foot - 1, &more, dim_style(), w.saturating_sub(2));
        shown
    } else {
        body(&mut fr, f, w, foot).1
    };
    if let Some(s) = said {
        let room = w.saturating_sub(2);
        if let Some(line) = lines_of(s, room).next() {
            fr.put(1, foot, line, trouble_style(), room);
        }
        return fr;
    }
    // the board's words where they fit, shorter where not; esc close always, a dot between
    let keys: [(&str, &str, &str, bool); 3] = [
        ("C", "check again", "again", f.code.is_some()),
        ("y", "copy the command", "copy", copyable),
        ("esc", "close", "close", true),
    ];
    let wide: usize = keys
        .iter()
        .filter(|k| k.3)
        .map(|k| k.0.chars().count() + k.1.len() + 4)
        .sum();
    let mut x = 1;
    let last = keys.iter().rposition(|k| k.3);
    for (i, (k, long, short, shown)) in keys.into_iter().enumerate() {
        if shown {
            let label = if wide < w { long } else { short };
            x = fr.put(x, foot, k, head_style(), w);
            x = fr.put(x + 1, foot, label, dim_style(), w) + 3;
            if Some(i) != last {
                fr.put(x - 2, foot, "·", dim_style(), w);
            }
        }
    }
    fr
}

/// The lines from row 2 down to `foot` (not drawn), each whole or not at all, a label with its text. `.0` false: they did not all fit, and
/// what did not is left out; `.1`: the line that `y` copies is on the screen.
fn body(fr: &mut Frame, f: &Fix, w: usize, foot: usize) -> (bool, bool) {
    let mut y = 2;
    let mut shown = false;
    // board 44: a label has a column of its own, the longest of them and two blanks, where the popup is wide enough; else it is a line above
    let col = f
        .lines
        .iter()
        .filter(|l| l.0 == Tone::Label)
        .map(|l| columns(&l.1))
        .max()
        .map_or(1, |m| 1 + m + 2);
    let beside = w >= 56 && col <= w / 3;
    let mut label: Option<&str> = None;
    for (tone, text) in &f.lines {
        let style = match tone {
            Tone::Says => head_style(),
            Tone::Alarm => alarm_style(),
            Tone::Do => words_style(),
            Tone::Code => code_style(),
            Tone::Note => dim_style(),
            Tone::Label => {
                label = Some(text);
                continue;
            }
        };
        if y >= foot {
            return (false, shown);
        }
        // a command is copied as it is: indented, on its own lines
        let named = label.take();
        let mut at = if *tone == Tone::Code && named.is_none() {
            3
        } else {
            1
        };
        let above = match named {
            Some(l) if !beside => rows(w, 1, l),
            _ => 0,
        };
        if let Some(l) = named {
            at = if beside { col } else { 3 };
            // never a label without its text (re-review)
            if above + rows(w, at, text) > foot - y {
                return (false, shown);
            }
            if beside {
                fr.put(1, y, l, dim_style(), col - 1);
            } else {
                y += wrapped(fr, 1, y, l, dim_style(), foot - y);
            }
        }
        if rows(w, at, text) > foot.saturating_sub(y) {
            return (false, shown);
        }
        y += wrapped(fr, at, y, text, style, foot - y);
        shown |= *tone == Tone::Code && f.copy.as_deref() == Some(text.as_str());
    }
    (true, shown)
}

/// Whether the line that `y` copies is on the screen at this size, as `frame` draws it.
fn on_screen(f: &Fix, w: usize, h: usize) -> bool {
    if too_small(w, h) {
        return false;
    }
    let foot = h - 1;
    let (all, shown) = body(&mut Frame::new(w, h), f, w, foot);
    all && shown || !all && body(&mut Frame::new(w, h), f, w, foot - 1).1
}

/// Rows that `wrapped` takes for `text` at column `x`.
fn rows(w: usize, x: usize, text: &str) -> usize {
    lines_of(text, w.saturating_sub(x + 1)).count()
}

/// Until esc. `name` is a configured host.
pub fn popup(
    config: &Config,
    host: &Host,
    runtime: Option<&Path>,
    opened: Opened,
) -> Result<(), Error> {
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    let checking = Fix {
        host: host.name.clone(),
        code: Some(Code::Unknown),
        lines: vec![(Tone::Note, "asking it…".to_owned())],
        copy: None,
    };
    let (w, h) = terminal.size();
    let _ = terminal.show(frame_from(&checking, None, w, h, opened));
    let mut f = daneel_client::fix::fix(config, host, runtime);
    let mut said: Option<String> = None;
    loop {
        let (w, h) = terminal.size();
        if terminal
            .show(frame_from(&f, said.as_deref(), w, h, opened))
            .is_err()
        {
            return Ok(());
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            match e {
                Event::Quit | Event::Key(Key::Esc | Key::Char('q') | Key::Ctrl('c')) => {
                    return Ok(());
                }
                Event::Key(Key::Char('C')) => {
                    let (w, h) = terminal.size();
                    let _ = terminal.show(frame_from(&checking, None, w, h, opened));
                    // the service tries it at once too (and unparks it); none running is no reason not to look
                    if let Some(rt) = runtime {
                        let _ = daneel_client::connect_now(config, rt, &host.name);
                    }
                    f = daneel_client::fix::fix(config, host, runtime);
                    said = None;
                }
                Event::Key(Key::Char('y')) => {
                    let (w, h) = terminal.size();
                    said = Some(match &f.copy {
                        Some(_) if !on_screen(&f, w, h) => {
                            format!("not on the screen: daneel fix {} prints it", f.host)
                        }
                        Some(c) => match daneel_client::own::copy(config, c) {
                            Ok(()) => "copied".to_owned(),
                            Err(why) => why.to_owned(),
                        },
                        None => "nothing to copy".to_owned(),
                    });
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(f: &Frame) -> String {
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// Board 44: the whole fingerprint, wrapped and never cut, also at 40 columns (ANSWER d5a-fingerprint); the keys there are.
    #[test]
    fn the_popup_draws_all_of_it() {
        let fp = "SHA256:/xu59ymcHvOfPo0IGhzo9sX8wH5JtKNtdbKFMQa5s6o";
        let f = Fix {
            host: "host-b".to_owned(),
            code: Some(Code::HostKeyUnknown),
            lines: vec![
                (
                    Tone::Says,
                    "the host's SSH key is not in known_hosts".to_owned(),
                ),
                (
                    Tone::Note,
                    format!("ssh was offered ssh-ed25519 {fp} (as host-b sent it: not checked)"),
                ),
                (
                    Tone::Code,
                    "ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub".to_owned(),
                ),
            ],
            copy: Some("ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub".to_owned()),
        };
        for w in [40, 64, 100] {
            let t = text(&frame(&f, None, w, 20));
            let joined: String = t.split_whitespace().collect();
            assert!(
                joined.contains(fp.trim_start_matches("SHA256:")),
                "{w}:\n{t}"
            );
            // (the title's "What to do…" is the only one)
            assert!(!t.lines().skip(1).any(|l| l.contains('…')), "{w}:\n{t}");
            assert!(
                t.contains("C ") && t.contains("y copy") && t.contains("esc close"),
                "{w}:\n{t}"
            );
        }
        assert!(
            text(&frame(&f, None, 100, 20))
                .contains("C check again · y copy the command · esc close")
        );
        let none = Fix {
            copy: None,
            ..f.clone()
        };
        assert!(!text(&frame(&none, None, 80, 20)).contains("y copy"));
        assert!(text(&frame(&f, Some("copied"), 80, 20)).contains("copied"));
        assert!(text(&frame(&f, None, 20, 5)).contains("too small"));
    }

    /// The poller's line and its warnings, as `fix` explains a refused service key: at the size of an 80x24 terminal's popup they do not all
    /// fit, and the row above the keys says so and where all of it is (audit of fix-from); where they fit, no such row.
    #[test]
    fn a_popup_that_cannot_show_all_says_so() {
        let c = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-b":{"agent":"/opt/daneel/bin/daneel-agent"}}}"#)
                .expect("JSON"),
        )
        .expect("config");
        let host = c
            .hosts
            .iter()
            .find(|h| h.name == "host-b")
            .expect("host-b")
            .clone();
        let public = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHk2b3VGx9P2c6m0L1o0w2b1cY9qPjzv1x5vQm8N0aAb daneel".to_owned();
        let auth = Error::new(Code::HostAuth, "the host refused the SSH login");
        let f = daneel_client::fix::explain(&host, &auth, None, Some(("/k/id", Ok(&public))));
        assert!(
            f.copy
                .as_deref()
                .is_some_and(|l| l.contains("from=\"ADDRESS\"")),
            "{f:?}"
        );
        let more = "… more: daneel fix host-b";
        for (w, h) in [(62, 12), (64, 12)] {
            let t = text(&frame(&f, None, w, h));
            assert!(t.contains(more), "{w}x{h}:\n{t}");
            // the keys stay, below it
            assert!(
                t.lines().last().is_some_and(|l| l.contains("esc")),
                "{w}x{h}:\n{t}"
            );
        }
        let t = text(&frame(&f, None, 100, 30));
        assert!(
            !t.contains(more) && t.contains("goes on to the next line"),
            "\n{t}"
        );
        assert!(on_screen(&f, 100, 30) && t.contains("y copy"), "\n{t}");
        // too small for the line itself: no `y`, and the key refuses (re-review: at 40x10 it copied a line not drawn)
        let t = text(&frame(&f, None, 40, 10));
        assert!(
            !on_screen(&f, 40, 10) && !t.contains("y copy") && !t.contains("restrict,"),
            "\n{t}"
        );
        // never a label without its text, at any size (re-review: "if they match" stood alone at 60x9)
        let changed = Error::new(Code::HostKeyChanged, "the host's key changed");
        let offered = daneel_transport::Offered::Key {
            kind: "ssh-ed25519",
            sha256: "SHA256:/xu59ymcHvOfPo0IGhzo9sX8wH5JtKNtdbKFMQa5s6o".to_owned(),
        };
        let k = daneel_client::fix::explain(&host, &changed, Some(&offered), None);
        for w in 24..100 {
            for h in 6..30 {
                let t = text(&frame(&k, None, w, h));
                for (label, then) in [
                    ("if they match", "add the key"),
                    ("on host-b itself", "ssh-keygen"),
                    ("check it", "at its console"),
                    ("ssh was offered", "ED25519"),
                ] {
                    assert!(
                        !t.contains(label) || t.contains(then),
                        "{w}x{h}: {label}\n{t}"
                    );
                }
            }
        }
    }

    /// Board 44: the title says how it was opened and has esc at the right; each label has a column, or a line above where it is narrow.
    #[test]
    fn the_popup_has_a_title_and_a_label_column() {
        let f = Fix {
            host: "host-b".to_owned(),
            code: Some(Code::HostKeyUnknown),
            lines: vec![
                (
                    Tone::Says,
                    "the host's SSH key is not in known_hosts".to_owned(),
                ),
                (Tone::Label, "ssh was offered".to_owned()),
                (Tone::Note, "ED25519 SHA256:abc (unchecked)".to_owned()),
                (Tone::Label, "on host-b itself".to_owned()),
                (
                    Tone::Code,
                    "ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub".to_owned(),
                ),
            ],
            copy: None,
        };
        let wide = text(&frame(&f, None, 100, 12));
        let lines: Vec<&str> = wide.lines().collect();
        assert!(
            lines[0].contains(
                "host-b ⚠ host key · a person must act · from the chip menu: What to do…"
            ) && lines[0].trim_end().ends_with("esc"),
            "{wide}"
        );
        // Panel release check F9: opened from the panel, the title says so
        let tab = text(&frame_from(&f, None, 110, 12, Opened::Tab));
        assert!(
            tab.lines()
                .next()
                .is_some_and(|l| l.contains("· from the tab menu's Host ▸: What to do…")),
            "{tab}"
        );
        let panel = text(&frame_from(&f, None, 110, 12, Opened::Panel));
        assert!(
            panel
                .lines()
                .next()
                .is_some_and(|l| l.contains("· from the panel's host menu: What to do…")
                    && !l.contains("chip menu")),
            "{panel}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.trim() == "ssh was offered   ED25519 SHA256:abc (unchecked)"),
            "{wide}"
        );
        assert!(
            lines.iter().any(|l| l
                .trim_start()
                .starts_with("on host-b itself  ssh-keygen -lf")),
            "{wide}"
        );
        let narrow = text(&frame(&f, None, 40, 14));
        let lines: Vec<&str> = narrow.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.trim() == "ssh was offered")
            .expect("label line");
        assert!(
            lines[at + 1].trim_start().starts_with("ED25519 SHA256:abc"),
            "{narrow}"
        );
    }
}
