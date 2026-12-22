//! The tab that shows a pane of another machine.

use crate::view::{dim_style, head_style, trouble_style, words_style};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_term::{Event, Frame, Key, Terminal, columns, fits};
use daneel_transport::Ended;
use std::convert::Infallible;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// What was typed for the other machine must not be taken for an answer.
const DEAF: Duration = Duration::from_secs(1);

/// Until the pane is gone, or somebody closes it. It never connects again by itself. `runtime`: where the service is, whose last answers
/// find its pane again when that pane or its tmux there is gone (r1b-2b).
pub fn view(
    config: &Config,
    host: &Host,
    server: &str,
    pane: &str,
    runtime: Option<&Path>,
) -> Result<(), Error> {
    // R1b: the session there is named by this number, and the pane here keeps the name for Close view (`daneel-agent close`). Without one the
    // agent names it as before, and Close view closes it as before.
    let named = daneel_transport::view_number().unwrap_or_default();
    let here = std::env::var_os("TMUX_PANE").map(|h| h.to_string_lossy().into_owned());
    if let (false, Some(here)) = (named.is_empty(), &here) {
        let session = format!("_dnl_{named}");
        let set = [
            "set-option",
            "-p",
            "-t",
            here,
            "@daneel_view_session",
            &session,
        ];
        let _ = daneel_transport::local_tmux(config, &set, Duration::from_secs(2));
    }
    if let (Some(here), Some(rt)) = (&here, runtime) {
        remember(config, rt, &host.name, server, pane, here);
    }
    let (error, again) = match daneel_transport::view(config, host, server, pane, &named) {
        Ended::Well => return Ok(()),
        Ended::Broken(e) => (e, true),
        Ended::Gone(e) => (e, false),
        Ended::Lost { error, server_gone } => {
            let lost = daneel_client::again::Lost {
                server,
                pane,
                server_gone,
            };
            match find_again(config, runtime, &host.name, &lost, here.as_deref(), &error) {
                Ok(()) => return Ok(()),
                Err(e) => (e, true),
            }
        }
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

/// The keys the pane is found again by, kept on the view's pane (so two views of one tab keep their own, and the save's record of view tabs
/// keeps them), as the service saw that pane last. Nothing when it has not seen it: what was kept stays (a view brought back by a restore).
fn remember(config: &Config, runtime: &Path, host: &str, server: &str, pane: &str, here: &str) {
    let Some(list) = daneel_client::cached(config, runtime) else {
        return;
    };
    let Some(k) = daneel_client::again::keys(&list.json, host, server, pane) else {
        return;
    };
    // the last argument of a tmux command: a `;` at its end would end the command (local.rs last_arg; audit: `build;` kept as `build`)
    let place = daneel_transport::last_arg(&k.place);
    let set = [
        "set-option",
        "-p",
        "-t",
        here,
        "@daneel_view_agent",
        &k.agent,
        ";",
        "set-option",
        "-p",
        "-t",
        here,
        "@daneel_view_where",
        &place,
    ];
    let _ = daneel_transport::local_tmux(config, &set, Duration::from_secs(2));
}

/// R1b (r1b-2b, coordinator 04:20): the pane by its agent's session where it had one, else by its session and window name, in an answer of
/// the service from after it was asked to look at that host now, waited for at most 5 s; exactly one: this pane starts again as that one's
/// view, and its tab's target becomes that one where it was this view's; none or more by then: it says so, and r looks again. Never a guess.
fn find_again(
    config: &Config,
    runtime: Option<&Path>,
    host: &str,
    lost: &daneel_client::again::Lost,
    here: Option<&str>,
    why: &Error,
) -> Result<(), Error> {
    use daneel_client::again::{Found, Keys, find};
    let not_found = || {
        Error::new(Code::AgentError, format!("view of {host}: not found")).human(format!(
            "{} · no one pane there is that one by its agent's session or its window's name · r looks again",
            why.message
        ))
    };
    let (Some(here), Some(runtime)) = (here, runtime) else {
        return Err(not_found());
    };
    let kept = [
        "display-message",
        "-p",
        "-t",
        here,
        "#{@daneel_view_agent}\t#{@daneel_view_where}",
    ];
    let kept = daneel_transport::local_tmux(config, &kept, Duration::from_secs(2))
        .ok_or_else(not_found)?;
    let (agent, place) = kept
        .trim_end_matches('\n')
        .split_once('\t')
        .ok_or_else(not_found)?;
    let keys = Keys {
        agent: agent.to_owned(),
        place: place.to_owned(),
    };
    if keys.agent.is_empty() && keys.place.is_empty() {
        return Err(not_found());
    }
    // a word while it looks: the screen is the other machine's until now (audit)
    let looking =
        format!("\x1bc\x1b]2;off|{host}\x1b\\\r\n  view of {host}: looking for its pane…\r\n");
    let mut out = std::io::stdout();
    let _ = out.write_all(looking.as_bytes()).and_then(|()| out.flush());
    let poked = Instant::now();
    let _ = daneel_client::connect_now(config, runtime, host);
    let until = poked + Duration::from_secs(5);
    // none yet may be none by the next answer (an agent whose session is set after its tmux started), so only the last word is final
    let (server, pane) = loop {
        let since = i64::try_from(poked.elapsed().as_millis()).unwrap_or(i64::MAX);
        let found = daneel_client::cached(config, runtime)
            .map_or(Found::NotYet, |l| find(&l.json, host, &keys, lost, since));
        match found {
            Found::Pane { server, pane } => break (server, pane),
            Found::NotYet | Found::NotFound if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(250)); // sleep: the service polls that host
            }
            Found::NotYet | Found::NotFound => return Err(not_found()),
        }
    };
    let program = std::env::current_exe().map_err(|e| Error::new(Code::Spawn, e.to_string()))?;
    let program = program
        .to_str()
        .ok_or_else(|| Error::new(Code::Spawn, "cannot tell where daneel is"))?;
    let was = format!("{host}/{}/{}", lost.server, lost.pane);
    let target = format!("{host}/{server}/{pane}");
    // only the pane this view was started as (a `daneel view` typed in a shell is not a tab's), and the tab's target only where it is this
    // view's (two views in one tab: the other keeps its own, audit)
    let started = [
        "display-message",
        "-p",
        "-t",
        here,
        "#{pane_start_command}\t#{@daneel_target}",
    ];
    let started =
        daneel_transport::local_tmux(config, &started, Duration::from_secs(2)).unwrap_or_default();
    let (start, tab) = started
        .trim_end_matches('\n')
        .split_once('\t')
        .unwrap_or_default();
    if !start.ends_with(&format!(" view {host} {} {}", lost.server, lost.pane)) {
        return Err(
            Error::new(Code::AgentError, format!("view of {host}: found again, not shown in this pane")).human(
                "this pane was not started as that view (a `daneel view` typed in a shell, say), so it is not started again as another \
                 one · open that pane from the panel",
            ),
        );
    }
    let mut again = Vec::with_capacity(16);
    if tab == was {
        again.extend([
            "set-option",
            "-w",
            "-t",
            here,
            "@daneel_target",
            &target,
            ";",
        ]);
    }
    // its own pane: tmux ends this process here
    again.extend([
        "respawn-pane",
        "-k",
        "-t",
        here,
        program,
        "view",
        host,
        &server,
        &pane,
    ]);
    daneel_transport::local_tmux(config, &again, Duration::from_secs(2))
        .map(drop)
        .ok_or_else(|| Error::new(Code::Spawn, "the tab cannot start the view again"))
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
