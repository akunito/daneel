//! Board 44's "What to do…" popup: `daneel fix --popup HOST`, from the host chip menu. What daneel_client::fix says, wrapped, never cut; C asks
//! the host again (and tells the service, which unparks it), y copies the one command or line, esc closes.

use crate::view::{
    alarm_style, code_style, dim_style, head_style, lines_of, small, too_small, trouble_style,
    words_style, wrapped,
};
use daneel_client::fix::{Fix, Tone};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_term::{Event, Frame, Key, Terminal};
use std::path::Path;
use std::time::Duration;

/// The frame: a title, the lines by tone, and the keys; `said`: what the last key did.
pub fn frame(f: &Fix, said: Option<&str>, w: usize, h: usize) -> Frame {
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
    let _ = x;
    let mut y = 2;
    let foot = h - 1;
    for (tone, text) in &f.lines {
        let style = match tone {
            Tone::Says => head_style(),
            Tone::Alarm => alarm_style(),
            Tone::Do => words_style(),
            Tone::Code => code_style(),
            Tone::Note => dim_style(),
        };
        if y >= foot {
            break;
        }
        // a command is copied as it is: indented, on its own lines
        let at = if *tone == Tone::Code { 3 } else { 1 };
        y += wrapped(&mut fr, at, y, text, style, foot - y);
    }
    if let Some(s) = said {
        let room = w.saturating_sub(2);
        if let Some(line) = lines_of(s, room).next() {
            fr.put(1, foot, line, trouble_style(), room);
        }
        return fr;
    }
    // the board's words where they fit, shorter where not; esc close always
    let keys: [(&str, &str, &str, bool); 3] = [
        ("C", "check again", "again", f.code.is_some()),
        ("y", "copy the command", "copy", f.copy.is_some()),
        ("esc", "close", "close", true),
    ];
    let wide: usize = keys
        .iter()
        .filter(|k| k.3)
        .map(|k| k.0.chars().count() + k.1.len() + 4)
        .sum();
    let mut x = 1;
    for (k, long, short, shown) in keys {
        if shown {
            let label = if wide < w { long } else { short };
            x = fr.put(x, foot, k, head_style(), w);
            x = fr.put(x + 1, foot, label, dim_style(), w) + 3;
        }
    }
    fr
}

/// Until esc. `name` is a configured host.
pub fn popup(config: &Config, host: &Host, runtime: Option<&Path>) -> Result<(), Error> {
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    let checking = Fix {
        host: host.name.clone(),
        code: Some(Code::Unknown),
        lines: vec![(Tone::Note, "asking it…".to_owned())],
        copy: None,
    };
    let (w, h) = terminal.size();
    let _ = terminal.show(frame(&checking, None, w, h));
    let mut f = daneel_client::fix::fix(config, host, runtime);
    let mut said: Option<String> = None;
    loop {
        let (w, h) = terminal.size();
        if terminal.show(frame(&f, said.as_deref(), w, h)).is_err() {
            return Ok(());
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            match e {
                Event::Quit | Event::Key(Key::Esc | Key::Char('q') | Key::Ctrl('c')) => {
                    return Ok(());
                }
                Event::Key(Key::Char('C')) => {
                    let (w, h) = terminal.size();
                    let _ = terminal.show(frame(&checking, None, w, h));
                    // the service tries it at once too (and unparks it); none running is no reason not to look
                    if let Some(rt) = runtime {
                        let _ = daneel_client::connect_now(config, rt, &host.name);
                    }
                    f = daneel_client::fix::fix(config, host, runtime);
                    said = None;
                }
                Event::Key(Key::Char('y')) => {
                    said = Some(match &f.copy {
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
            assert!(!t.contains('…'), "{w}:\n{t}");
            assert!(
                t.contains("C ") && t.contains("y copy") && t.contains("esc close"),
                "{w}:\n{t}"
            );
        }
        assert!(
            text(&frame(&f, None, 100, 20))
                .contains("C check again   y copy the command   esc close")
        );
        let none = Fix {
            copy: None,
            ..f.clone()
        };
        assert!(!text(&frame(&none, None, 80, 20)).contains("y copy"));
        assert!(text(&frame(&f, Some("copied"), 80, 20)).contains("copied"));
        assert!(text(&frame(&f, None, 20, 5)).contains("too small"));
    }
}
