//! The tab that shows a pane of another machine.

use crate::view::{dim_style, head_style, trouble_style, words_style};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_term::{Event, Frame, Key, Terminal, columns, fits};
use daneel_transport::Ended;
use std::convert::Infallible;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::time::{Duration, Instant};

/// What was typed for the other machine must not be taken for an answer.
const DEAF: Duration = Duration::from_secs(1);

/// Until the pane is gone, or somebody closes it. It never connects again by itself.
pub fn view(config: &Config, host: &Host, server: &str, pane: &str) -> Result<(), Error> {
    // R1b: the session there is named by this number, and the pane here keeps the name for Close view (`daneel-agent close`). Without one the
    // agent names it as before, and Close view closes it as before.
    let named = daneel_transport::view_number().unwrap_or_default();
    if let (false, Some(here)) = (named.is_empty(), std::env::var_os("TMUX_PANE")) {
        let session = format!("_dnl_{named}");
        let set = [
            "set-option",
            "-p",
            "-t",
            &here.to_string_lossy(),
            "@daneel_view_session",
            &session,
        ];
        let _ = daneel_transport::local_tmux(config, &set, Duration::from_secs(2));
    }
    let (error, again) = match daneel_transport::view(config, host, server, pane, &named) {
        Ended::Well => return Ok(()),
        Ended::Broken(e) => (e, true),
        Ended::Gone(e) => (e, false),
    };
    // Whatever whoever wrote there last left on: the other screen, the mouse, the keys. And the tab says that there is nothing behind it.
    let reset = format!("\x1bc\x1b]2;off|{}\x1b\\", host.name);
    let mut out = std::io::stdout();
    let _ = out.write_all(reset.as_bytes()).and_then(|()| out.flush());
    let mut terminal = Terminal::open().map_err(|_| error.clone())?;
    let start = Instant::now();
    loop {
        let (w, h) = terminal.size();
        if terminal
            .show(frame(&host.name, &error, again, w, h))
            .is_err()
        {
            return Ok(());
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            match e {
                Event::Quit => return Ok(()),
                Event::Key(_) if start.elapsed() < DEAF => {}
                Event::Key(Key::Enter | Key::Esc | Key::Char('q') | Key::Ctrl('c' | 'd')) => {
                    return Ok(());
                }
                Event::Key(Key::Char('r')) if again => {
                    drop(terminal);
                    let Err(e) = once_more();
                    return Err(e);
                }
                _ => {}
            }
        }
    }
}

/// All over again: the terminal can be taken only once in the life of a program.
fn once_more() -> Result<Infallible, Error> {
    let fail = |e: std::io::Error| Error::new(Code::Spawn, e.to_string());
    let program = std::env::current_exe().map_err(fail)?;
    Err(fail(
        std::process::Command::new(program)
            .args(std::env::args_os().skip(1))
            .exec(),
    ))
}

fn frame(host: &str, error: &Error, again: bool, w: usize, h: usize) -> Frame {
    let mut f = Frame::new(w, h);
    let head = format!("{host} is not shown here any more");
    let keys = if again {
        "r tries again · Enter closes this"
    } else {
        "Enter closes this"
    };
    let lines = [
        Some((head.as_str(), head_style())),
        None,
        Some((error.message.as_str(), trouble_style())),
        error.human.as_deref().map(|h| (h, words_style())),
        None,
        Some((keys, dim_style())),
    ];
    let wide = lines.iter().flatten().map(|l| columns(l.0)).max();
    let x = w.saturating_sub(wide.unwrap_or(0)) / 2;
    let x = x.max(usize::from(w > 2));
    let mut y = h.saturating_sub(lines.len()) / 2;
    for l in lines {
        if y >= h {
            break;
        }
        if let Some((mut text, style)) = l {
            // All of it, in as many lines as it takes: it says what to do.
            let room = w.saturating_sub(x + 1).max(1);
            while !text.is_empty() && y < h {
                let (all, _) = fits(text, room);
                let cut = match text.get(..all) {
                    Some(part) if all < text.len() => {
                        part.rfind(' ').filter(|i| *i > 0).unwrap_or(all)
                    }
                    _ => text.len(),
                };
                if cut == 0 {
                    break;
                }
                f.put(x, y, &text[..cut], style, room);
                text = text[cut..].trim_start();
                y += 1;
            }
        } else {
            y += 1;
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_all_of_it_in_any_terminal() {
        let e = Error::new(
            Code::HostKeyUnknown,
            "the host's SSH key is not in known_hosts — ñ",
        )
        .human("check the key's fingerprint and add it to known_hosts");
        for w in 0..120 {
            for h in 0..12 {
                let f = frame("host-b", &e, w % 2 == 0, w, h);
                assert_eq!((f.width(), f.height()), (w, h));
            }
        }
        let f = frame("host-b", &e, true, 40, 14);
        let text: String = (0..14)
            .flat_map(|y| f.row(y).iter().map(|c| c.ch).chain([' ']))
            .collect();
        let words: Vec<_> = text.split_whitespace().collect();
        let all = "host-b is not shown here any more the host's SSH key is not in known_hosts — ñ check the key's fingerprint and add it to known_hosts r tries again · Enter closes this";
        assert_eq!(words.join(" "), all);
    }
}
