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

/// Until the pane is gone, or somebody closes it. Ended so that it may try again (not a refused login), it waits for the service to see its
/// host come back (r1b-2c: service.rs retry_views starts it again), or for r. `runtime`: where the service is, whose last answers
/// find its pane again when that pane or its tmux there is gone (r1b-2b).
pub fn view(
    config: &Config,
    host: &Host,
    server: &str,
    pane: &str,
    runtime: Option<&Path>,
) -> Result<(), Error> {
    // what the tab waits for until the other machine's screen draws over it: its tmux calls here and the ssh login came before any word, and
    // the tab was empty for as long (measured on busy builders, 1 Jan: 0.6 s as a rule, up to 27 s, the process start of a tmux call 21 s of
    // it once, the login 14 s once; a slow link is the same for a person). English, as the view's other words (find_again's, keys_for).
    {
        let mut out = std::io::stdout();
        // home and clear only, not a reset: the pane's title (the bar's STATE|NAME, bar.rs a fresh pane's) and modes are left as they are
        let _ = write!(
            out,
            "\x1b[H\x1b[2J\r\n  view of {}: connecting…\r\n",
            host.name
        )
        .and_then(|()| out.flush());
    }
    // R1b: the session there is named by this number, and the pane here keeps the name for Close view (`daneel-agent close`). Without one the
    // agent names it as before, and Close view closes it as before.
    let named = daneel_transport::view_number().unwrap_or_default();
    let here = std::env::var_os("TMUX_PANE").map(|h| h.to_string_lossy().into_owned());
    // View only (board 45), never a word of the start command, by which every finder of a view tab knows it (audit). Fail closed (re-audit):
    // DANEEL_VIEW_RO=1 in the pane's own environment (own::look's new-window -e, the save filter's restore), which no hook can move to
    // another pane, and this pane's option @daneel_view_ro, which the header reads and every restart keeps (r, found again, the service's
    // retry: their process has no such environment); a pane whose mode cannot be told shows nothing, and r asks again.
    let read_only = view_only(config, here.as_deref());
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
    if let Some(here) = &here {
        // r1b-2c: a view that runs waits for nothing
        let unmark = [
            "set-option",
            "-p",
            "-u",
            "-t",
            here,
            "@daneel_view_wait",
            ";",
            "set-option",
            "-p",
            "-u",
            "-t",
            here,
            "@daneel_view_pid",
        ];
        let _ = daneel_transport::local_tmux(config, &unmark, Duration::from_secs(2));
    }
    if let (Some(here), Some(rt)) = (&here, runtime) {
        remember(config, rt, &host.name, server, pane, here);
    }
    // r1b-2c (coordinator 09:45): the login through, the other views that wait for this host start again; a thread of its own, as the view
    // goes on for hours
    // The view the service started first starts the rest, one the person started (r, the panel) one, and one of the rest none: each automatic
    // login one at a time after a login that worked, and never two views starting each other again (audit: when the tmux there is not
    // running both end after their login).
    let next = match std::env::var("DANEEL_VIEW_AUTO").as_deref() {
        Ok("first") => Some(daneel_client::again::Retry::Rest),
        Ok("rest") => None,
        // the person's, whatever the variable may hold there
        _ => Some(daneel_client::again::Retry::One),
    };
    let (login, logged) = std::sync::mpsc::channel::<bool>();
    // when the login was through, for the mark below (again.rs LOGGED_FOR)
    let rest = {
        let (config, name) = (config.clone(), host.name.clone());
        std::thread::Builder::new()
            .spawn(move || {
                // true: the login is through (the transport); false: the view ended without
                let at = (logged.recv() == Ok(true)).then(std::time::Instant::now);
                if let (Some(_), Some(next)) = (at, next) {
                    daneel_client::again::retry_views(&config, &name, next);
                }
                at
            })
            .ok()
    };
    let ended = match read_only {
        Ok(read_only) => daneel_transport::view(
            config,
            host,
            server,
            pane,
            &named,
            if read_only {
                daneel_transport::How::Look
            } else {
                daneel_transport::How::Type
            },
            "",
            Some(login.clone()),
        ),
        Err(e) => Ended::Broken(e),
    };
    // as it ends, not after the join: the thread may still be in retry_views' two tmux calls (audit)
    let end = std::time::Instant::now();
    let _ = login.send(false);
    drop(login);
    let shown = if next == Some(daneel_client::again::Retry::One) {
        daneel_client::again::LOGGED_FOR
    } else {
        daneel_client::again::LOGGED_FOR_AUTO
    };
    let at = rest.and_then(|rest| rest.join().ok().flatten());
    let logged = at.is_some_and(|at| end.duration_since(at) >= shown);
    // a view whose login never went through has shown nothing: its frame says it could not be opened
    let opened = at.is_some();
    let (error, again) = match ended {
        // the far client leaves its screen: the words of the start are still on this one (a pane kept by remain-on-exit showed them: audit)
        Ended::Well => {
            let mut out = std::io::stdout();
            let _ = out.write_all(b"\x1b[H\x1b[2J").and_then(|()| out.flush());
            return Ok(());
        }
        // `i` in View only: this pane no longer View only, and the view again, to type into (the person's: its login may ask)
        Ended::Typing => {
            if let Some(here) = &here {
                let typing = ["set-option", "-p", "-u", "-t", here, "@daneel_view_ro"];
                if daneel_transport::local_tmux(config, &typing, Duration::from_secs(2)).is_none() {
                    return Err(Error::new(
                        Code::Spawn,
                        "the tab cannot be made one to type into",
                    ));
                }
            }
            return once_more(true).map(|_| ());
        }
        // Peek's only: a tab is never a peek
        Ended::Open | Ended::LookAt => return Ok(()),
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
    // R1b, r1b-2c (coordinator 07:45): ended as its host did not answer, it waits for that host: the service starts it again when it has an
    // answer of it after a failed one (service.rs retry_views). Never after a refused login: sshd holds those against this machine's address
    // (OpenSSH 10 PerSourcePenalties), which would hold back the person's own ssh too.
    // Only a pane started as this very view (audit, critical: a `daneel view` typed in a shell marked the shell, which the service would then
    // start again: the shell and what ran in it gone); and every ending that may try again but a refused login or a host key (the service's own
    // poll gates the retry: a host that went and came back).
    let refused = matches!(
        error.code,
        Code::HostAuth | Code::HostKeyChanged | Code::HostKeyUnknown
    );
    if refused {
        // coordinator 09:45: one refused, none of that host is tried again by itself
        daneel_client::again::refused(config, &host.name);
    }
    // nor a view whose ssh could not be started (not on the PATH): its host coming back mends nothing (audit)
    let marked = match (&here, again && !refused && error.code != Code::Spawn) {
        (Some(here), true) => {
            let started = ["display-message", "-p", "-t", here, "#{pane_start_command}"];
            let started = daneel_transport::local_tmux(config, &started, Duration::from_secs(2))
                .unwrap_or_default();
            let this = started
                .trim_end()
                .ends_with(&format!(" view {} {server} {pane}", host.name));
            if this {
                let pid = std::process::id().to_string();
                // logged: shown and then lost, which the service starts again while the host answers (again.rs Retry::Logged)
                let logged: &[&str] = if logged {
                    &["set-option", "-p", "-t", here, "@daneel_view_logged", "1"]
                } else {
                    &["set-option", "-p", "-u", "-t", here, "@daneel_view_logged"]
                };
                let mut mark = vec![
                    "set-option",
                    "-p",
                    "-t",
                    here,
                    "@daneel_view_wait",
                    &host.name,
                    ";",
                    "set-option",
                    "-p",
                    "-t",
                    here,
                    "@daneel_view_pid",
                    &pid,
                    ";",
                ];
                mark.extend_from_slice(logged);
                let _ = daneel_transport::local_tmux(config, &mark, Duration::from_secs(2));
            }
            this
        }
        _ => false,
    };
    let mut keys = keys_for(&host.name, &error, again, marked);
    let mut marked = marked;
    // closed (anything but r): it waits for nothing any more (audit: with remain-on-exit the dead pane kept its mark, and a view closed came back)
    let unmark = |marked: bool| {
        if let (true, Some(here)) = (marked, &here) {
            let unmark = ["set-option", "-p", "-u", "-t", here, "@daneel_view_wait"];
            let _ = daneel_transport::local_tmux(config, &unmark, Duration::from_secs(2));
        }
    };
    // Whatever whoever wrote there last left on: the other screen, the mouse, the keys. And the tab says that there is nothing behind it.
    let reset = format!("\x1bc\x1b]2;off|{}\x1b\\", host.name);
    let mut out = std::io::stdout();
    let _ = out.write_all(reset.as_bytes()).and_then(|()| out.flush());
    let mut terminal = Terminal::open().map_err(|_| error.clone())?;
    // still marked? A nudge before the terminal was open went unheard (audit)
    let others_refused = || {
        let Some(here) = &here else { return false };
        let mark = ["display-message", "-p", "-t", here, "#{@daneel_view_wait}"];
        let now = daneel_transport::local_tmux(config, &mark, Duration::from_secs(2));
        now.is_some_and(|m| m.trim().is_empty())
    };
    let refused_words = || {
        format!(
            "r tries again, not by itself: another view of {} was refused · Enter closes this",
            host.name
        )
    };
    if marked && others_refused() {
        marked = false;
        keys = refused_words();
    }
    let start = Instant::now();
    loop {
        let (w, h) = terminal.size();
        if terminal
            .show(frame(&host.name, opened, &error, &keys, w, h))
            .is_err()
        {
            unmark(marked);
            return Ok(());
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            match e {
                Event::Quit => {
                    unmark(marked);
                    return Ok(());
                }
                // nudged (again.rs refused): another view of this host was refused, and this one waits no more
                Event::Resize if marked => {
                    if others_refused() {
                        marked = false;
                        keys = refused_words();
                    }
                }
                Event::Key(_) if start.elapsed() < DEAF => {}
                Event::Key(Key::Enter | Key::Esc | Key::Char('q') | Key::Ctrl('c' | 'd')) => {
                    unmark(marked);
                    return Ok(());
                }
                Event::Key(Key::Char('r')) if again => {
                    drop(terminal);
                    let Err(e) = once_more(false);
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
    let Some(list) = daneel_client::cached_host(config, runtime, host) else {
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
        Error::new(Code::AgentError, format!("view of {host}: not found"))
            .says(&daneel_i18n::errors::NOT_FOUND_AGAIN, &[&why.message])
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
        let found = daneel_client::cached_host(config, runtime, host)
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
        return Err(Error::new(
            Code::AgentError,
            format!("view of {host}: found again, not shown in this pane"),
        )
        .says(&daneel_i18n::errors::NOT_STARTED_AS_VIEW, &[]));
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
    // its own pane: tmux ends this process here. A view the service started stays one (r1b-2c audit): respawn-pane gives the new process
    // tmux's environment, not this one's
    // only the two values the service gives: any other word ending in `;` would end the tmux command (audit)
    let auto = match std::env::var("DANEEL_VIEW_AUTO").as_deref() {
        Ok("first") => Some("DANEEL_VIEW_AUTO=first"),
        Ok("rest") => Some("DANEEL_VIEW_AUTO=rest"),
        _ => None,
    };
    again.extend(["respawn-pane", "-k"]);
    if let Some(auto) = auto {
        again.extend(["-e", auto]);
    }
    again.extend(["-t", here, program, "view", host, &server, &pane]);
    daneel_transport::local_tmux(config, &again, Duration::from_secs(2))
        .map(drop)
        .ok_or_else(|| Error::new(Code::Spawn, "the tab cannot start the view again"))
}

/// View only: `DANEEL_VIEW_RO=1` (set on this pane's option too, or nothing is shown), `0` a view to type into (every view pane Daneel makes
/// says which: Enter, v, the restore, `i`), else, a pane without the word (of before, typed by hand), this pane's option; `Err` where it
/// cannot be told (the gate's tests/threads.rs: a tmux that does not answer).
fn view_only(config: &Config, here: Option<&str>) -> Result<bool, Error> {
    let word = std::env::var_os(VIEW_RO);
    let typing = word.as_deref().is_some_and(|v| v == "0");
    let env = word.is_some_and(|v| v == "1");
    let Some(here) = here else { return Ok(env) };
    // 0 still asks: a 0 in tmux's own environment (set there by hand) reaches a pane respawned without one, whose option says View only
    // (re-audit); where tmux does not answer, the word holds
    if typing {
        let ro = ["display-message", "-p", "-t", here, "#{@daneel_view_ro}"];
        return Ok(
            daneel_transport::local_tmux(config, &ro, Duration::from_secs(2))
                .is_some_and(|v| v.trim() == "1"),
        );
    }
    let unsure = || {
        Error::new(
            Code::TmuxDown,
            "this tab cannot tell whether it is View only: nothing is shown",
        )
        .says(&daneel_i18n::errors::TRY_AGAIN_OR_CLOSE, &[])
    };
    let wait = Duration::from_secs(2);
    if env {
        let set = ["set-option", "-p", "-t", here, "@daneel_view_ro", "1"];
        return daneel_transport::local_tmux(config, &set, wait)
            .map(|_| true)
            .ok_or_else(unsure);
    }
    let ro = ["display-message", "-p", "-t", here, "#{@daneel_view_ro}"];
    daneel_transport::local_tmux(config, &ro, wait)
        .map(|v| v.trim() == "1")
        .ok_or_else(unsure)
}

/// The environment's word for View only (own::look, the save filter's restore).
const VIEW_RO: &str = "DANEEL_VIEW_RO";

/// All over again: the terminal can be taken only once in the life of a program. `typing`: `i` in View only, its word now 0 (its pane's
/// option is unset already); r keeps the word, so a View only whose option could not be set stays one.
fn once_more(typing: bool) -> Result<Infallible, Error> {
    let fail = |e: std::io::Error| Error::new(Code::Spawn, e.to_string());
    let program = std::env::current_exe().map_err(fail)?;
    let mut c = std::process::Command::new(program);
    c.args(std::env::args_os().skip(1))
        // r is the person's: a prompt may be answered (service.rs retry_views starts a view with it, for nobody to answer one)
        .env_remove("DANEEL_VIEW_AUTO");
    if typing {
        c.env(VIEW_RO, "0");
    }
    Err(fail(c.exec()))
}

/// What the keys do, and whether it tries again by itself (r1b-2c).
fn keys_for(host: &str, error: &Error, again: bool, marked: bool) -> String {
    match (again, error.code) {
        (false, _) => "Enter closes this".to_owned(),
        (true, _) if marked => {
            format!("r tries again, or by itself the next time the service sees {host} come back · Enter closes this")
        }
        // the coordinator's rule is the refused login's (a host key error is not marked either, and says only r)
        (true, Code::HostAuth) => {
            "r tries again, not by itself: a refused login is held against this machine · Enter closes this".to_owned()
        }
        (true, _) => "r tries again · Enter closes this".to_owned(),
    }
}

/// `opened`: the view's login went through, and it showed its host until it ended; else it never showed anything.
fn frame(host: &str, opened: bool, error: &Error, keys: &str, w: usize, h: usize) -> Frame {
    let mut f = Frame::new(w, h);
    let head = if opened {
        format!("{host} is not shown here any more")
    } else {
        format!("{host} could not be opened")
    };
    let (said, to_do) = (
        error.said_bare().to_string(),
        error.to_do_said().map(|t| t.to_string()),
    );
    let lines = [
        Some((head.as_str(), head_style())),
        None,
        Some((said.as_str(), trouble_style())),
        to_do.as_deref().map(|h| (h, words_style())),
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
                let f = frame(
                    "host-b",
                    true,
                    &e,
                    &keys_for("host-b", &e, w % 2 == 0, false),
                    w,
                    h,
                );
                assert_eq!((f.width(), f.height()), (w, h));
            }
        }
        let f = frame(
            "host-b",
            true,
            &e,
            &keys_for("host-b", &e, true, false),
            40,
            14,
        );
        let text: String = (0..14)
            .flat_map(|y| f.row(y).iter().map(|c| c.ch).chain([' ']))
            .collect();
        let words: Vec<_> = text.split_whitespace().collect();
        let all = "host-b is not shown here any more the host's SSH key is not in known_hosts — ñ check the key's fingerprint and add it to known_hosts r tries again · Enter closes this";
        assert_eq!(words.join(" "), all);
    }

    /// A view that never showed anything (no ssh on the tmux server's PATH, from a click) says it could not be opened, and what to set.
    #[test]
    fn a_view_that_never_opened_says_so() {
        let e = daneel_transport::cannot_run(
            "ssh",
            Some("ssh.program"),
            &std::io::Error::from(std::io::ErrorKind::NotFound),
        );
        let f = frame(
            "host-b",
            false,
            &e,
            &keys_for("host-b", &e, true, false),
            60,
            14,
        );
        let text: String = (0..14)
            .flat_map(|y| f.row(y).iter().map(|c| c.ch).chain([' ']))
            .collect();
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            words.starts_with("host-b could not be opened cannot run ssh: ")
                && words.contains("set ssh.program to its full path"),
            "{words}"
        );
    }
}
