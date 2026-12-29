use crate::model::{Own, Panel, Peek, Then, Undo};
use daneel_client::panel::Answer;
use daneel_client::{InboxReader, Waiting, own, panel_now, panel_rows};
use daneel_core::config::Config;
use daneel_core::{Code, Error};
use daneel_i18n::errors;
use daneel_term::{Event, Terminal};
use std::borrow::Cow;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How often the service is asked. It only says what it knows.
const EVERY: Duration = Duration::from_millis(500);
/// How long, in ms, another machine's pane stays chosen before it is asked for over ssh: a row stepped over is not. 250; only a lab build
/// sets another (daneel-cli's testkit, DANEEL_LAB_SETTLE_MS), so that a driven test's two keys need not come within 250 ms of each other on a
/// loaded machine (28 Dec: tests/open.rs stepping_over_rows_asks_for_none_of_them red in 1 of 19 gates, the row between held past 250 ms).
static SETTLE_MS: AtomicU64 = AtomicU64::new(250);

/// The settle time of `SETTLE_MS`, for a lab build.
pub fn set_settle(d: Duration) {
    SETTLE_MS.store(
        u64::try_from(d.as_millis()).unwrap_or(u64::MAX),
        Ordering::Relaxed,
    );
}

/// What has come in since the last look.
#[derive(Default)]
struct News {
    answer: Option<Answer>,
    /// The inbox's orders, read beside each answer.
    inbox: Option<Vec<Waiting>>,
    /// Of a pane, what it shows, or why another machine's is not shown.
    look: Option<(Peek, Result<String, String>)>,
    /// A configuration read again, for the main loop to take between frames: its theme, its keys, and `mine` for everything the loop asks of it.
    config: Option<Config>,
    /// The groups' looks read with the answer (`group::tag_rows`), which has its rows' groups already.
    looks: Option<Vec<daneel_client::group::GroupLook>>,
}

/// The pane to look at.
type Wanted = (Mutex<Option<Peek>>, Condvar);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unix_now() -> i64 {
    let t = SystemTime::now().duration_since(UNIX_EPOCH);
    t.map_or(0, |t| i64::try_from(t.as_secs()).unwrap_or(0))
}

/// What the panel takes from the configuration: at the start, and again when the poller has read it anew. Not `hidden`: that is this tmux client's
/// state (asked of tmux once, in `run`), not configuration, and a reload must not reach tmux.
fn configure(panel: &mut Panel, config: &Config) {
    panel.keys = config.keys.clone();
    panel.keys_preset = config.keys_preset.0;
    panel.prefix_keys = config.prefix_keys.clone();
    panel.labels = config
        .hosts
        .iter()
        .filter_map(|h| Some((h.name.clone(), h.alias.clone()?)))
        .collect();
    panel.role_marks = config
        .roles
        .iter()
        .map(|r| (r.name.clone(), r.mark.clone()))
        .collect();
    panel.snooze_minutes = config.snooze_minutes;
    panel.continues = config.sync_command.is_some();
    panel.preview_lines = usize::from(config.open.preview_lines);
    panel.show_shells(config.open.show_shells);
    panel.ask_text = config.open.ask_text;
    panel.groups_on(config.open.groups);
    panel.streamed(
        config
            .hosts
            .iter()
            .filter(|h| h.streamed)
            .map(|h| h.name.clone())
            .collect(),
    );
    panel.unsynced(
        config
            .hosts
            .iter()
            .filter(|h| !h.sync)
            .map(|h| h.name.clone())
            .collect(),
    );
    panel.sync_named = config
        .open
        .sync_names
        .iter()
        .map(|(h, _)| h.clone())
        .collect();
    // what the export menu says: "saved to ~/…" (not made until something is saved)
    panel.export_dir(
        daneel_client::export::place_shown(config.open.export_dir.as_deref()).unwrap_or_default(),
    );
    panel.help_follow();
}

/// What the main loop does with what came in: a configuration read again replaces `mine` and reaches the panel (keys, labels…), then the answer and
/// the look. True: the theme changed enough for a full redraw (the caller has installed it: that is process-wide, and this is tested).
fn take(news: News, mine: &mut Config, panel: &mut Panel, now: i64) -> bool {
    let mut redraw = false;
    if let Some(c) = news.config {
        redraw = daneel_client::needs_full_redraw(&mine.theme, &c.theme);
        configure(panel, &c);
        // a reload leaves the rows as `p` left them; a panel.by_project changed in it wins (a config set after a `p`)
        if c.open.by_project != mine.open.by_project {
            panel.by_project(c.open.by_project);
        }
        *mine = c;
    }
    if let Some(l) = news.looks {
        panel.group_looks(l);
    }
    if let Some(a) = news.answer {
        panel.news(a, now);
    }
    // after the answer: a panel's first cursor is then on a pane already
    if let Some(w) = news.inbox {
        panel.inbox(w);
    }
    if let Some((of, text)) = news.look {
        panel.look(of, text.as_deref().map_err(String::as_str));
    }
    redraw
}

/// Why the panel ended, written when it does, whichever way: `daneel/panel-end` under the runtime directory, one line (unix time, why),
/// the last ending only: a popup that has closed leaves nothing else to read. What it was made for, a panel said to end before it drew, was a
/// test's keys lost in a popup that was closing (tests/panel.rs).
struct End {
    file: std::path::PathBuf,
    why: &'static str,
}

impl Drop for End {
    fn drop(&mut self) {
        if let Some(dir) = self.file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let _ = std::fs::write(&self.file, format!("{now} {}\n", self.why));
    }
}

/// A question asked on a thread of its own, one at a time: Continue here's lease takes up to 10 s, and the panel draws, moves and resizes
/// meanwhile.
struct Asked<T>(Option<Arc<Mutex<Option<T>>>>);

impl<T: Send + 'static> Asked<T> {
    /// False: one is in flight, and this one is dropped (a second `c` asks nothing). `wake` gets a byte when the answer is in.
    fn start(
        &mut self,
        ask: impl FnOnce() -> T + Send + 'static,
        mut wake: impl Write + Send + 'static,
    ) -> Result<bool, Error> {
        if self.0.is_some() {
            return Ok(false);
        }
        let slot = Arc::new(Mutex::new(None));
        let answer = slot.clone();
        aside(move || {
            let got = ask();
            *lock(&answer) = Some(got);
            let _ = wake.write_all(&[0]);
        })?;
        self.0 = Some(slot);
        Ok(true)
    }

    /// `start`, and where it cannot (no pipe end, no thread) the panel's line says why: the panel goes on.
    fn start_or_say<W: Write + Send + 'static>(
        &mut self,
        panel: &mut Panel,
        wake: std::io::Result<W>,
        ask: impl FnOnce() -> T + Send + 'static,
    ) {
        let wake = match wake {
            Ok(w) => w,
            Err(e) => {
                panel.say(daneel_i18n::panel::NO_ANSWER_PIPE.fill(&[&e]).to_string());
                return;
            }
        };
        match self.start(ask, wake) {
            Ok(true) => {}
            Ok(false) => panel.say(daneel_i18n::panel::ONE_CONTINUE.get()),
            Err(e) => panel.say(e.said_bare().to_string()),
        }
    }

    /// The answer, once.
    fn take(&mut self) -> Option<T> {
        let got = lock(self.0.as_ref()?).take()?;
        self.0 = None;
        Some(got)
    }

    /// While in flight the panel says so, again after a key that took the line.
    fn keep_saying(&self, panel: &mut Panel) {
        if self.0.is_some() && panel.message.is_none() {
            panel.say(daneel_i18n::panel::ASKING_THE_LEASE.get());
        }
    }
}

/// One of the selection's items on its own thread (`Asked`); a second while one is done is told so, and dropped.
fn act_aside<W: Write + Send + 'static>(
    acting: &mut Asked<String>,
    panel: &mut Panel,
    wake: std::io::Result<W>,
    ask: impl FnOnce() -> String + Send + 'static,
) {
    let wake = match wake {
        Ok(w) => w,
        Err(e) => {
            panel.say(daneel_i18n::panel::NO_ANSWER_PIPE.fill(&[&e]).to_string());
            return;
        }
    };
    match acting.start(ask, wake) {
        Ok(true) => {}
        Ok(false) => panel.say(daneel_i18n::panel::ONE_DOOR.get()),
        Err(e) => panel.say(e.said_bare().to_string()),
    }
}

/// Until somebody closes it. `reload`: the configuration as it is by then. `config_file`: the `--config` it was started with, which Move
/// here's child is given too.
#[allow(
    clippy::too_many_arguments,
    reason = "the panel's options as main.rs reads them, each one word; a struct of them would be built once, here"
)]
pub fn run(
    config: &Config,
    reload: impl Fn() -> Option<Config> + Send + 'static,
    runtime: &Path,
    state: Option<&str>,
    host: Option<&str>,
    keys: bool,
    missed: bool,
    config_file: Option<&Path>,
) -> Result<(), Error> {
    if config.enabled_hosts().next().is_none() {
        return Err(Error::new(
            Code::NoHosts,
            "the configuration has no enabled hosts",
        ));
    }
    let mut end = End {
        file: runtime.join("daneel/panel-end"),
        why: "an action of the panel",
    };
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let (mut woken, mut waker) = std::io::pipe().map_err(failed)?;
    let home = std::env::var("HOME").ok().filter(|h| h.len() > 1);
    let name = config.self_name.clone();
    let mut panel = Panel::new(config.keys.clone(), Own { name, home });
    configure(&mut panel, config);
    // what `p` last chose wins over the setting at the start; read here only, not at a reload
    let by = crate::recent::by_project_path().and_then(|f| crate::recent::by_project(&f));
    panel.by_project(by.unwrap_or(config.open.by_project));
    panel.hidden = own::hidden(config).unwrap_or_default();
    if let Some(s) = state {
        panel.only(s);
    }
    if let Some(h) = host {
        panel.only_host(h);
    }
    // `panel --keys`: the bar menu's "Keys and help" (board 28)
    panel.help = keys;
    // `panel --missed`: the counts menu's Notifications… (decided 2026-12-22); Escape goes on to the queue, as from N
    if missed {
        panel.missed_show();
    }
    panel.utc_offset(daneel_client::utc_offset());
    let service = runtime.to_owned();
    let mut terminal = match Terminal::open() {
        Ok(t) => t,
        Err(e) => {
            end.why = "no terminal";
            return Err(failed(e));
        }
    };
    // board 29: a right click on a row opens its menu (a popup passes the mouse only once asked); without it the keys still do all
    let _ = terminal.mouse();
    let news = Arc::new(Mutex::new(News::default()));
    let wanted = Arc::new(Wanted::default());
    let remote = Arc::new(Wanted::default());
    // Neither is ever joined: it may be waiting for an answer when this ends. A key does not.
    let (slot, want, mut wake) = (
        news.clone(),
        wanted.clone(),
        waker.try_clone().map_err(failed)?,
    );
    // the configuration the preview asks tmux with: the poller replaces it on a reload (an Arc, so each capture takes it without a copy)
    let current = Arc::new(Mutex::new(Arc::new(config.clone())));
    let for_preview = current.clone();
    aside(move || {
        loop {
            let now = lock(&want.0).clone();
            if let Some(Peek::Here(server, pane)) = &now {
                let here = lock(&for_preview).clone();
                let text = own::capture(&here, *server, *pane).unwrap_or_default();
                lock(&slot).look = Some((Peek::Here(*server, *pane), Ok(text)));
                if wake.write_all(&[0]).is_err() {
                    return;
                }
            }
            let same = |w: &mut Option<Peek>| *w == now;
            drop(want.1.wait_timeout_while(lock(&want.0), EVERY, same));
        }
    })?;
    // Panel item 6: another machine's pane, on a thread of its own so that a slow ssh (up to 15 s) never holds this machine's preview; one call
    // at a time, once for each time it is chosen and has stayed chosen a moment (stepping over rows starts no ssh: audit), and never again to a
    // host that refused this person's login or its host key in this panel's run (sshd holds failed logins against the address, OpenSSH 10
    // PerSourcePenalties: one for each row chosen would hold back the person's own ssh too, audit).
    let (slot, want, mut wake) = (
        news.clone(),
        remote.clone(),
        waker.try_clone().map_err(failed)?,
    );
    let for_remote = current.clone();
    aside(move || {
        let mut looked: Option<Peek> = None;
        let mut refused: Vec<String> = Vec::new();
        loop {
            let now = lock(&want.0).clone();
            if now.is_none() {
                looked = None;
            }
            if let Some(Peek::There(host, server, pane)) = now.as_ref().filter(|_| looked != now) {
                let (held, t) = want
                    .1
                    .wait_timeout_while(
                        lock(&want.0),
                        Duration::from_millis(SETTLE_MS.load(Ordering::Relaxed)),
                        |w| *w == now,
                    )
                    .unwrap_or_else(PoisonError::into_inner);
                let settled = t.timed_out() && *held == now;
                drop(held);
                if !settled {
                    continue;
                }
                let text = if refused.contains(host) {
                    Err(errors::REFUSED_LOGIN.fill(&[host]).to_string())
                } else {
                    let here = lock(&for_remote).clone();
                    let id = format!("{}-{}", server.pid, server.start_time);
                    let p = u32::try_from(*pane).unwrap_or(u32::MAX);
                    match here.enabled_hosts().find(|h| &h.name == host) {
                        Some(h) => daneel_client::export::tail(&here, h, &id, p).map_err(|e| {
                            if matches!(
                                e.code,
                                Code::HostAuth | Code::HostKeyChanged | Code::HostKeyUnknown
                            ) {
                                refused.push(host.clone());
                                errors::NOT_ASKED_AGAIN.fill(&[&e.said_bare()]).to_string()
                            } else {
                                e.said_bare().to_string()
                            }
                        }),
                        None => Err(errors::NOT_IN_CONFIG.get().to_owned()),
                    }
                };
                looked.clone_from(&now);
                lock(&slot).look = now.clone().map(|of| (of, text));
                if wake.write_all(&[0]).is_err() {
                    return;
                }
                continue;
            }
            let same = |w: &mut Option<Peek>| *w == now;
            drop(want.1.wait_while(lock(&want.0), same));
        }
    })?;
    let asked_wake = waker.try_clone().map_err(failed)?;
    let mut asked: Asked<Result<own::Continued, Cow<'static, str>>> = Asked(None);
    // Move here…: what only the hub can say, before its question (the lease, the folder here), on a thread as Continue here's lease
    let mut moving: Asked<Result<daneel_client::move_here::Asked, Cow<'static, str>>> = Asked(None);
    let mut question: Option<daneel_client::move_here::Asked> = None;
    // the selection's Mark seen, Snooze, Export and Put in group…: tmux calls with 3 s deadlines each, captures and files, on a thread of
    // their own, the panel drawing and taking keys meanwhile (audit); what each says comes back for the footer
    let mut acting: Asked<String> = Asked(None);
    let here = runtime.to_owned();
    let (mut config, runtime, slot) = (config.clone(), runtime.to_owned(), news.clone());
    let mut mine = config.clone();
    aside(move || {
        let mut inbox = InboxReader::default();
        // the last tags read: a read that fails or is slow keeps them (no folder comes and goes); none before the first
        let mut tags: Option<daneel_client::group::Tags> = None;
        loop {
            // the panel's own list: with panel.ask_text the asking rows' questions
            let mut answer = panel_rows(&config, &runtime, config.open.ask_text);
            // Which of the two has the old one?
            if answer == Answer::OtherConfig
                && let Some(c) = reload().filter(|c| *c != config)
            {
                *lock(&current) = Arc::new(c.clone());
                lock(&slot).config = Some(c.clone());
                if waker.write_all(&[0]).is_err() {
                    return;
                }
                config = c;
                answer = panel_rows(&config, &runtime, config.open.ask_text);
            }
            // empty, with nothing read, under a configuration with no inbox
            let waiting = inbox.waiting(&config);
            let mut publish =
                |answer: Answer, looks: Option<Vec<daneel_client::group::GroupLook>>| {
                    let had = {
                        let mut news = lock(&slot);
                        news.inbox = Some(waiting.clone());
                        if looks.is_some() {
                            news.looks = looks;
                        }
                        news.answer.replace(answer)
                    };
                    had.is_some() || waker.write_all(&[0]).is_ok()
                };
            // each row's group, as ls --json has it: two calls of tmux with each answer, none a frame. The first answer goes out before them,
            // untagged: what Enter on opening goes to never waits for the tags (audit: the palette's `>next` went nowhere)
            if let Answer::Hosts(hosts) = &mut answer {
                if tags.is_none() && !publish(Answer::Hosts(hosts.clone()), None) {
                    return;
                }
                if let Some(t) = daneel_client::group::tags_now(&config, hosts) {
                    tags = Some(t);
                }
                let looks = tags
                    .as_ref()
                    .map(|t| daneel_client::group::tag_rows(&config, hosts, t));
                if !publish(answer, looks) {
                    return;
                }
            } else if !publish(answer, None) {
                return;
            }
            std::thread::sleep(EVERY);
        }
    })?;
    // one exit for every way out: what the list of missed ones showed is seen, whichever key or menu ended the panel (board 47)
    let result = (|| -> Result<(), Error> {
        loop {
            // board 31: tmux's prefix table, read once when the help opens
            if panel.help && !panel.help_state.looked {
                panel.help_state.prefix = daneel_client::prefix_keys::local(&mine);
                panel.help_state.looked = true;
            }
            // the menu has just opened: which views are here, once (Close view is dim on a pane that has none)
            if panel.menu.is_some() && !panel.looked {
                panel.views = own::views(&mine);
                panel.looked = true;
            }
            asked.keep_saying(&mut panel);
            moving.keep_saying(&mut panel);
            let (w, h) = terminal.size();
            // Gone, and nobody left to tell.
            if terminal.show(panel.render(w, h)).is_err() {
                end.why = "a draw failed";
                return Ok(());
            }
            // Nothing is captured while the preview is hidden (under 80 columns): the worker would keep asking for it on every selection.
            let look = if panel.preview_drawn(w, h) {
                panel.looking().and_then(Result::ok)
            } else {
                None
            };
            let (this, there) = match look {
                Some(Peek::There(..)) => (None, look),
                _ => (look, None),
            };
            for (wants, look) in [(&wanted, this), (&remote, there)] {
                let mut now = lock(&wants.0);
                if *now != look {
                    *now = look;
                    wants.1.notify_one();
                }
            }
            for (i, e) in terminal
                .wait(Some(woken.as_fd()), Duration::from_secs(60))
                .into_iter()
                .enumerate()
            {
                // Between two events of one batch, the layout as a draw would leave it: `render` ends a `beyond` whose row is still in sight
                // and makes the click map the rows' of now. Without it, Home on the first pane and then '.' in one batch lost the '.' (1 in
                // 240 presses under load, 28 Dec), and a click after a new answer took the row of the last draw.
                // (only before a key or a click: a burst of the wheel builds no frame per notch, audit)
                if i > 0 && matches!(e, Event::Key(_) | Event::Mouse(_)) {
                    drop(panel.render(w, h));
                }
                panel.acting = acting.0.is_some();
                match e {
                    Event::Quit => {
                        end.why = terminal.quit_why();
                        return Ok(());
                    }
                    Event::Key(_) | Event::Mouse(_) => match match e {
                        Event::Mouse(m) => panel.mouse(m),
                        Event::Key(k) => panel.key(k),
                        _ => Then::Stay,
                    } {
                        Then::Stay => {}
                        Then::ByProject(on) => {
                            if let Some(f) = crate::recent::by_project_path() {
                                let _ = crate::recent::save_by_project(on, &f);
                            }
                        }
                        Then::Close => {
                            end.why = "closed by a key";
                            return Ok(());
                        }
                        Then::Open { server, pane } => match own::open(&mine, server, pane) {
                            Ok(()) => {
                                return Ok(());
                            }
                            Err(why) => panel.say(why),
                        },
                        Then::MissedDone(ids) => {
                            // not told: the list goes on at the next start of the service, which forgets it anyway
                            let _ = daneel_client::missed_clear(&mine, &service, &ids);
                        }
                        Then::Continue {
                            host,
                            id,
                            path,
                            group,
                        } => {
                            let config = mine.clone();
                            let ask = move || {
                                own::continue_ask(&config, &host, &id, &path, group.as_deref())
                            };
                            asked.start_or_say(&mut panel, asked_wake.try_clone(), ask);
                        }
                        Then::Move {
                            host,
                            server,
                            pane,
                            id,
                            session,
                            window,
                            window_name,
                            path,
                            group,
                            state,
                        } => {
                            let config = mine.clone();
                            let ask = move || {
                                let row = daneel_client::move_here::Row {
                                    host: &host,
                                    server: &server,
                                    pane,
                                    id,
                                    session: &session,
                                    window,
                                    window_name: &window_name,
                                    path: &path,
                                    group: group.as_deref(),
                                    state,
                                };
                                daneel_client::move_here::ask(&config, &row)
                            };
                            moving.start_or_say(&mut panel, asked_wake.try_clone(), ask);
                        }
                        // no question to ask first (no lease): the folder checks and one tmux call, as Open's
                        Then::Fork {
                            host,
                            id,
                            path,
                            group,
                        } => match own::fork_open(&mine, &host, &id, &path, group.as_deref()) {
                            Ok(()) => return Ok(()),
                            Err(why) => panel.say(why),
                        },
                        Then::PeekAt {
                            host,
                            server,
                            pane,
                            title,
                        } => {
                            let found = mine.enabled_hosts().find(|h| h.name == host);
                            let server = format!("{}-{}", server.pid, server.start_time);
                            match found.map(|h| own::peek_later(&mine, h, &server, pane, &title)) {
                                Some(Ok(())) => return Ok(()),
                                Some(Err(why)) => panel.say(why),
                                None => panel.say(errors::NOT_IN_CONFIG.get()),
                            }
                        }
                        Then::SendAt {
                            host,
                            server,
                            pane,
                            title,
                        } => {
                            let found = mine.enabled_hosts().find(|h| h.name == host);
                            let server = format!("{}-{}", server.pid, server.start_time);
                            match found.map(|h| own::send_later(&mine, h, &server, pane, &title)) {
                                Some(Ok(())) => return Ok(()),
                                Some(Err(why)) => panel.say(why),
                                None => panel.say(errors::NOT_IN_CONFIG.get()),
                            }
                        }
                        Then::Look { host, server, pane } => {
                            let found = mine.enabled_hosts().find(|h| h.name == host);
                            let server = format!("{}-{}", server.pid, server.start_time);
                            match found.map(|h| own::look(&mine, h, &server, pane)) {
                                Some(Ok(())) => return Ok(()),
                                Some(Err(why)) => panel.say(why),
                                None => panel.say(errors::NOT_IN_CONFIG.get()),
                            }
                        }
                        Then::Join { host, server, pane } => {
                            let found = mine.enabled_hosts().find(|h| h.name == host);
                            let server = format!("{}-{}", server.pid, server.start_time);
                            match found.map(|h| own::join(&mine, h, &server, pane)) {
                                Some(Ok(())) => {
                                    return Ok(());
                                }
                                Some(Err(why)) => panel.say(why),
                                None => panel.say(errors::NOT_IN_CONFIG.get()),
                            }
                        }
                        Then::Snooze {
                            host,
                            server,
                            pane,
                            on,
                        } => {
                            let minutes = if on { mine.snooze_minutes } else { 0 };
                            let done = snooze(&mine, &service, &host, server, pane, minutes);
                            panel.did(done.is_ok().then_some(Undo::Snooze {
                                host,
                                server,
                                pane,
                                on,
                            }));
                            panel.say(match done {
                                Ok(()) if on => Cow::Owned(
                                    daneel_i18n::panel::SNOOZED_FOR
                                        .fill(&[&minutes])
                                        .to_string(),
                                ),
                                Ok(()) => Cow::Borrowed(daneel_i18n::panel::BACK_IN_QUEUE.get()),
                                Err(why) => why,
                            })
                        }
                        Then::Seen { server, pane } => match own::seen(&mine, server, pane) {
                            Ok(Some(command)) => {
                                panel.did(Some(Undo::Seen {
                                    server,
                                    pane,
                                    command,
                                }));
                                panel.say(daneel_i18n::panel::SEEN_NO_LONGER_WAITS.get());
                            }
                            // audit: nothing changed, nothing to undo
                            Ok(None) => {
                                panel.did(None);
                                panel.say(daneel_i18n::panel::NOT_DONE_ANY_MORE.get());
                            }
                            Err(why) => {
                                panel.did(None);
                                panel.say(why);
                            }
                        },
                        Then::Rename { server, pane, name } => {
                            match own::rename(&mine, server, pane, &name) {
                                Ok(was) => {
                                    panel.did(Some(Undo::Rename { server, pane, was }));
                                    panel.say(daneel_i18n::panel::RENAMED.get());
                                }
                                Err(why) => {
                                    panel.did(None);
                                    panel.say(why);
                                }
                            }
                        }
                        // item 14: what the panel did last, back; `u` took it, so it is not undone twice
                        Then::Undo(Undo::Snooze {
                            host,
                            server,
                            pane,
                            on,
                        }) => {
                            let minutes = if on { 0 } else { mine.snooze_minutes };
                            panel.say(
                                match snooze(&mine, &service, &host, server, pane, minutes) {
                                    Ok(()) if on => Cow::Borrowed(
                                        daneel_i18n::panel::UNDONE_BACK_IN_QUEUE.get(),
                                    ),
                                    Ok(()) => daneel_i18n::panel::SNOOZED_AGAIN
                                        .fill(&[&minutes])
                                        .to_string()
                                        .into(),
                                    Err(why) => {
                                        Cow::Owned(errors::NOT_UNDONE.fill(&[&why]).to_string())
                                    }
                                },
                            )
                        }
                        Then::Undo(Undo::Seen {
                            server,
                            pane,
                            command,
                        }) => panel.say(match own::unseen(&mine, server, pane, &command) {
                            Ok(()) => Cow::Borrowed(daneel_i18n::panel::UNDONE_DONE_AGAIN.get()),
                            Err(why) => Cow::Owned(errors::NOT_UNDONE.fill(&[&why]).to_string()),
                        }),
                        Then::Undo(Undo::Rename { server, pane, was }) => {
                            panel.say(match own::rename_back(&mine, server, pane, &was) {
                                Ok(true) => {
                                    Cow::Borrowed(daneel_i18n::panel::UNDONE_TMUX_NAMES.get())
                                }
                                Ok(false) => Cow::Owned(
                                    daneel_i18n::panel::UNDONE_NAMED
                                        .fill(&[&was.name])
                                        .to_string(),
                                ),
                                Err(why) => {
                                    Cow::Owned(errors::NOT_UNDONE.fill(&[&why]).to_string())
                                }
                            })
                        }
                        // panel item 5: another machine's pane, over the person's own ssh; it blocks, so it is said first (as Export)
                        Then::SeenThere {
                            host,
                            server,
                            pane,
                            command,
                        } => {
                            panel.did(None);
                            let Some(h) = mine.enabled_hosts().find(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            panel.say(
                                daneel_i18n::panel::MARKING_SEEN_ON
                                    .fill(&[&panel.label(&host)])
                                    .to_string(),
                            );
                            let (cols, rows) = terminal.size();
                            let _ = terminal.show(panel.render(cols, rows));
                            let id = format!("{}-{}", server.pid, server.start_time);
                            let p = u32::try_from(pane).unwrap_or(u32::MAX);
                            let said = match daneel_transport::remote_seen(&mine, h, &id, p, THERE)
                            {
                                Ok(was) => {
                                    // the panel shows the service's answers: one now, not at its next poll
                                    let _ = daneel_client::connect_now(&mine, &service, &host);
                                    // one whose program unseen cannot name is no undo (audit)
                                    if was && daneel_transport::sendable_command(&command) {
                                        panel.did(Some(Undo::SeenThere {
                                            host,
                                            server,
                                            pane,
                                            command,
                                        }));
                                    }
                                    Cow::Borrowed(if was {
                                        "seen: it no longer waits"
                                    } else {
                                        "it is not done any more"
                                    })
                                }
                                Err(e) => Cow::Owned(daneel_client::far_group::failed_words(
                                    &e,
                                    &errors::MAYBE_MARKED_SEEN,
                                    &errors::NOT_MARKED_SEEN,
                                )),
                            };
                            panel.say(said);
                        }
                        Then::RenameThere {
                            host,
                            server,
                            pane,
                            name,
                        } => {
                            panel.did(None);
                            let Some(h) = mine.enabled_hosts().find(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            panel.say(
                                daneel_i18n::panel::RENAMING_ON
                                    .fill(&[&panel.label(&host)])
                                    .to_string(),
                            );
                            let (cols, rows) = terminal.size();
                            let _ = terminal.show(panel.render(cols, rows));
                            let id = format!("{}-{}", server.pid, server.start_time);
                            let p = u32::try_from(pane).unwrap_or(u32::MAX);
                            let said = match daneel_transport::remote_retitle(
                                &mine, h, &id, p, &name, THERE,
                            ) {
                                Ok(was) => {
                                    let _ = daneel_client::connect_now(&mine, &service, &host);
                                    // an agent of before renamed it without saying what was; an old name rename cannot send back
                                    // (a `\`, as tmux shows a control character too, `!`, `'`) is no undo either
                                    let back = was.filter(|w| {
                                        daneel_transport::new::name_ok(&w.old).is_ok()
                                            && daneel_transport::new::name_ok(&w.left).is_ok()
                                    });
                                    panel.did(back.map(|was| Undo::RenameThere {
                                        host,
                                        server,
                                        pane,
                                        was,
                                    }));
                                    Cow::Borrowed("renamed")
                                }
                                Err(e) => Cow::Owned(daneel_client::far_group::failed_words(
                                    &e,
                                    &errors::MAYBE_RENAMED,
                                    &errors::NOT_RENAMED,
                                )),
                            };
                            panel.say(said);
                        }
                        Then::Undo(Undo::SeenThere {
                            host,
                            server,
                            pane,
                            command,
                        }) => {
                            let Some(h) = mine.enabled_hosts().find(|h| h.name == host) else {
                                panel.say(
                                    errors::NOT_UNDONE
                                        .fill(&[&errors::NOT_IN_CONFIG.get()])
                                        .to_string(),
                                );
                                continue;
                            };
                            panel.say(
                                daneel_i18n::panel::UNDOING_ON
                                    .fill(&[&panel.label(&host)])
                                    .to_string(),
                            );
                            let (cols, rows) = terminal.size();
                            let _ = terminal.show(panel.render(cols, rows));
                            let id = format!("{}-{}", server.pid, server.start_time);
                            let p = u32::try_from(pane).unwrap_or(u32::MAX);
                            let said = match daneel_transport::remote_unseen(
                                &mine, h, &id, p, &command, THERE,
                            ) {
                                Ok(true) => {
                                    let _ = daneel_client::connect_now(&mine, &service, &host);
                                    Cow::Borrowed(daneel_i18n::panel::UNDONE_DONE_AGAIN.get())
                                }
                                Ok(false) => {
                                    Cow::Borrowed(daneel_i18n::panel::NOT_UNDONE_CHANGED.get())
                                }
                                Err(e) => Cow::Owned(daneel_client::far_group::failed_words(
                                    &e,
                                    &errors::MAYBE_UNDONE,
                                    &errors::NOT_UNDONE,
                                )),
                            };
                            panel.say(said);
                        }
                        Then::Undo(Undo::RenameThere {
                            host,
                            server,
                            pane,
                            was,
                        }) => {
                            let Some(h) = mine.enabled_hosts().find(|h| h.name == host) else {
                                panel.say(
                                    errors::NOT_UNDONE
                                        .fill(&[&errors::NOT_IN_CONFIG.get()])
                                        .to_string(),
                                );
                                continue;
                            };
                            panel.say(
                                daneel_i18n::panel::UNDOING_ON
                                    .fill(&[&panel.label(&host)])
                                    .to_string(),
                            );
                            let (cols, rows) = terminal.size();
                            let _ = terminal.show(panel.render(cols, rows));
                            let id = format!("{}-{}", server.pid, server.start_time);
                            let p = u32::try_from(pane).unwrap_or(u32::MAX);
                            let said = match daneel_transport::remote_unrename(
                                &mine, h, &id, p, &was, THERE,
                            ) {
                                Ok(Some(true)) => {
                                    let _ = daneel_client::connect_now(&mine, &service, &host);
                                    Cow::Borrowed(daneel_i18n::panel::UNDONE_TMUX_NAMES.get())
                                }
                                Ok(Some(false)) => {
                                    let _ = daneel_client::connect_now(&mine, &service, &host);
                                    Cow::Owned(
                                        daneel_i18n::panel::UNDONE_NAMED
                                            .fill(&[&was.old])
                                            .to_string(),
                                    )
                                }
                                Ok(None) => {
                                    Cow::Borrowed(daneel_i18n::panel::NOT_UNDONE_TAB_CHANGED.get())
                                }
                                Err(e) => Cow::Owned(daneel_client::far_group::failed_words(
                                    &e,
                                    &errors::MAYBE_UNDONE,
                                    &errors::NOT_UNDONE,
                                )),
                            };
                            panel.say(said);
                        }
                        Then::Copy(id) => match own::copy(&mine, &id) {
                            Ok(()) => {
                                panel.say(daneel_i18n::panel::COPIED_ID.fill(&[&id]).to_string())
                            }
                            Err(why) => panel.say(why),
                        },
                        Then::Export {
                            host,
                            server,
                            pane,
                            format,
                        } => {
                            use daneel_client::export::{Format, save};
                            let Some(h) = mine.enabled_hosts().find(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            let server = format!("{}-{}", server.pid, server.start_time);
                            let format = Format::parse(format).unwrap_or(Format::Txt);
                            // it blocks (ssh for another machine's): say so first (audit D4c)
                            panel.say(daneel_i18n::panel::EXPORTING.get());
                            let (cols, rows) = terminal.size();
                            let _ = terminal.show(panel.render(cols, rows));
                            let pane = u32::try_from(pane).unwrap_or(u32::MAX);
                            panel.say(
                                match save(&mine, h, &server, pane, format, mine.open.redact_export)
                                {
                                    Ok((path, e)) => {
                                        // the row menu's own prefix, which view.rs finds to fit the path
                                        format!(
                                            "{}{} ({})",
                                            daneel_i18n::rowmenu::SAVED_TO.get(),
                                            path.display(),
                                            e.summary()
                                        )
                                    }
                                    Err(e) => {
                                        errors::EXPORT_FAILED.fill(&[&e.said_bare()]).to_string()
                                    }
                                },
                            )
                        }
                        Then::CopyMarkdown { host, server, pane } => {
                            use daneel_client::export::{COPY_MAX, Format, pane_of};
                            let Some(h) = mine.enabled_hosts().find(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            let server = format!("{}-{}", server.pid, server.start_time);
                            panel.say(daneel_i18n::panel::COPYING.get());
                            let (cols, rows) = terminal.size();
                            let _ = terminal.show(panel.render(cols, rows));
                            let pane = u32::try_from(pane).unwrap_or(u32::MAX);
                            let made = pane_of(
                                &mine,
                                h,
                                &server,
                                pane,
                                Format::Md,
                                mine.open.redact_export,
                                COPY_MAX,
                                &daneel_client::export::stamp(),
                            );
                            panel.say(match made {
                                Ok(e) => match own::copy_long(&mine, &e.bytes) {
                                    Ok(true) => daneel_i18n::panel::COPIED_MARKDOWN
                                        .fill(&[&e.summary()])
                                        .to_string(),
                                    Ok(false) => daneel_i18n::panel::BUFFER_ONLY
                                        .fill(&[&e.summary()])
                                        .to_string(),
                                    Err(why) => errors::NOT_COPIED.fill(&[&why]).to_string(),
                                },
                                Err(e) => errors::NOT_COPIED.fill(&[&e.said_bare()]).to_string(),
                            })
                        }
                        Then::Connect(host) => {
                            panel.say(match daneel_client::connect_now(&mine, &service, &host) {
                                Ok(()) => daneel_i18n::panel::TRYING_NOW.fill(&[&host]).to_string(),
                                Err(e) => e.said_bare().to_string(),
                            })
                        }
                        // board 46: the dialog in the panel's popup, in its place
                        Then::New(host) => {
                            drop(terminal);
                            return crate::newsession::popup(&mine, Some(&host), "~/", Some(&here));
                        }
                        Then::NewAt(host, folder) => {
                            drop(terminal);
                            return crate::newsession::popup(
                                &mine,
                                host.as_deref(),
                                &folder,
                                Some(&here),
                            );
                        }
                        // the selection's items: the door, as for a group or `--select` (bar_menu/door.rs)
                        Then::Door { act, windows } => {
                            let (config, service) = (mine.clone(), service.clone());
                            let ask = move || {
                                let program = std::env::current_exe()
                                    .map(|p| p.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                let over = daneel_client::bar_menu::door::Over::Windows(
                                    &windows.ids,
                                    windows.server,
                                );
                                match daneel_client::bar_menu::door::run(
                                    &config,
                                    Some(&service),
                                    act,
                                    over,
                                    &program,
                                ) {
                                    Ok(d) => door_said(act, &d.data, config.snooze_minutes),
                                    Err(e) => e.said_bare().to_string(),
                                }
                            };
                            act_aside(&mut acting, &mut panel, asked_wake.try_clone(), ask);
                        }
                        // other machines' rows too: on the same thread, after this machine's tabs (Mark seen's calls take up to 5 s each)
                        Then::DoorFar { act, windows, far } => {
                            let (config, service) = (mine.clone(), service.clone());
                            let ask = move || door_far(&config, &service, act, &windows, &far);
                            act_aside(&mut acting, &mut panel, asked_wake.try_clone(), ask);
                        }
                        // Close… and Restart… ask on this client, where the panel was: it goes first
                        Then::DoorAsk { act, windows } => {
                            match own::ask_later(&mine, act.word(), windows.server, &windows.ids) {
                                Ok(()) => {
                                    end.why = "the selection's question";
                                    return Ok(());
                                }
                                Err(why) => panel.say(why),
                            }
                        }
                        Then::PutInGroup { name, windows, far } if far.is_empty() => {
                            let config = mine.clone();
                            let ask = move || {
                                let ids: Vec<String> =
                                    windows.ids.iter().map(|w| format!("@{w}")).collect();
                                let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                                match daneel_client::group::set_on(
                                    &config,
                                    windows.server,
                                    &name,
                                    &ids,
                                ) {
                                    Ok(()) => daneel_i18n::panel::PUT_IN_GROUP_DONE
                                        .fill(&[&name, &ids.len()])
                                        .to_string(),
                                    Err(e) => e.said_bare().to_string(),
                                }
                            };
                            act_aside(&mut acting, &mut panel, asked_wake.try_clone(), ask);
                        }
                        // other machines' rows too (plans' B4, L4): grouped there through far_group, the bar's same function, one text
                        Then::PutInGroup { name, windows, far } => {
                            let ask = far_grouped(&mine, &panel.hosts, Some(name), windows, far);
                            act_aside(&mut acting, &mut panel, asked_wake.try_clone(), ask);
                        }
                        Then::TakeOut { windows, far } => {
                            let ask = far_grouped(&mine, &panel.hosts, None, windows, far);
                            act_aside(&mut acting, &mut panel, asked_wake.try_clone(), ask);
                        }
                        // this desktop's look of the group, as the bar's click on its name: the bar is laid out again
                        Then::Fold { name, folded } => {
                            if let Err(e) = daneel_client::group::fold(&mine, &name, folded) {
                                panel.say(e.said_bare().to_string());
                            }
                        }
                        // the menus' items over groups, by the bar's same verbs (`daneel group fold|swap|rename|colour`)
                        // each, past one that fails, as the bar's fold-each: how many and the first why
                        Then::FoldGroups(names) => {
                            let got: Vec<Result<String, Error>> = names
                                .iter()
                                .map(|n| {
                                    daneel_client::group::fold(&mine, n, true)
                                        .map(|()| String::new())
                                })
                                .collect();
                            let counted = &daneel_i18n::menus::FOLD_SOME;
                            if let Err(e) = daneel_client::bar_menu::summed(&got, counted) {
                                panel.say(e.said_bare().to_string());
                            }
                        }
                        Then::Swap { server, one, other } => {
                            let (one, other) = (format!("@{one}"), format!("@{other}"));
                            if let Err(e) =
                                daneel_client::group::swap_on(&mine, server, &one, &other)
                            {
                                panel.say(e.said_bare().to_string());
                            }
                        }
                        // this machine's alone as group.rs renames it; with other machines' tabs in it, there too, set aside as Put in group…
                        Then::RenameGroup { old, new } => {
                            let there =
                                daneel_client::bar_menu::far::there(&mine, &panel.hosts, &old);
                            if there.is_empty() {
                                if let Err(e) =
                                    daneel_client::group::rename_named(&mine, &old, &new)
                                {
                                    panel.say(e.said_bare().to_string());
                                }
                            } else {
                                let ask = everywhere(&mine, &panel.hosts, there, old, Some(new));
                                act_aside(&mut acting, &mut panel, asked_wake.try_clone(), ask);
                            }
                        }
                        // as Rename…: this machine's alone at once, with other machines' set aside
                        Then::GroupOut { name } => {
                            let there =
                                daneel_client::bar_menu::far::there(&mine, &panel.hosts, &name);
                            if there.is_empty() {
                                let out = daneel_client::group::named_here(&mine, &name).and_then(
                                    |ids| {
                                        let ids: Vec<&str> =
                                            ids.iter().map(String::as_str).collect();
                                        // none given is the caller's window to group.rs
                                        if ids.is_empty() {
                                            return Ok(());
                                        }
                                        daneel_client::group::clear(&mine, &ids)
                                    },
                                );
                                if let Err(e) = out {
                                    panel.say(e.said_bare().to_string());
                                }
                            } else {
                                let ask = everywhere(&mine, &panel.hosts, there, name, None);
                                act_aside(&mut acting, &mut panel, asked_wake.try_clone(), ask);
                            }
                        }
                        Then::Colour { name, slot } => {
                            if let Err(e) =
                                daneel_client::group::colour(&mine, &name, &slot.to_string())
                            {
                                panel.say(e.said_bare().to_string());
                            }
                        }
                        Then::Doctor => match own::doctor_later(&mine) {
                            Ok(()) => return Ok(()),
                            Err(why) => panel.say(why),
                        },
                        Then::Settings => match own::settings_later(&mine) {
                            Ok(()) => return Ok(()),
                            Err(why) => panel.say(why),
                        },
                        // its place on the bar, as `daneel fix @N` counts
                        Then::Fix(host) => {
                            let Some(at) = mine.enabled_hosts().position(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            match own::fix_later(&mine, at + 1) {
                                Ok(()) => return Ok(()),
                                Err(why) => panel.say(why),
                            }
                        }
                        // a name of this configuration only: it goes into a tmux command
                        Then::Alias(host) => {
                            let Some(h) = mine.hosts.iter().find(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            match own::alias_later(&mine, &h.name, h.label()) {
                                Ok(()) => return Ok(()),
                                Err(why) => panel.say(why),
                            }
                        }
                        Then::Hide(host, on) => {
                            let Some(h) = mine.hosts.iter().find(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            match own::hide(&mine, &h.name, on) {
                                Ok(()) => {
                                    panel.hidden.retain(|x| *x != h.name);
                                    if on {
                                        panel.hidden.push(h.name.clone());
                                    }
                                    panel.say(if on {
                                        daneel_i18n::panel::HIDDEN_FROM_BAR.get()
                                    } else {
                                        daneel_i18n::panel::SHOWN_IN_BAR.get()
                                    });
                                }
                                Err(why) => panel.say(why),
                            }
                        }
                        // the host as this configuration names it, as for a view (join): nothing the service says goes into a tmux format
                        Then::CloseView { host, server, pane } => {
                            let server = format!("{}-{}", server.pid, server.start_time);
                            let Some(host) = mine.enabled_hosts().find(|h| h.name == host) else {
                                panel.say(errors::NOT_IN_CONFIG.get());
                                continue;
                            };
                            panel.say(match own::close_view(&mine, &host.name, &server, pane) {
                                Ok(how) | Err(how) => how,
                            })
                        }
                    },
                    Event::Paste(t) => panel.paste(&t),
                    Event::Resize => {}
                    Event::Ready => {
                        // The end of it: whoever asks the service is gone.
                        if !matches!(woken.read(&mut [0; 16]), Ok(1..)) {
                            return Err(Error::new(Code::Unknown, "internal error"));
                        }
                        let new = std::mem::take(&mut *lock(&news));
                        if let Some(c) = &new.config {
                            daneel_client::install_theme(&c.theme);
                        }
                        if take(new, &mut mine, &mut panel, unix_now()) {
                            terminal.redraw();
                        }
                        if let Some(got) = asked.take() {
                            match got.and_then(|c| own::continue_open(&mine, &c)) {
                                Ok(()) => return Ok(()),
                                Err(why) => panel.say(why),
                            }
                        }
                        // the question is drawn once the list has gone, in this same popup (one question, no verb: move_ask.rs)
                        match moving.take() {
                            Some(Ok(a)) => {
                                question = Some(a);
                                end.why = "the move's question";
                                return Ok(());
                            }
                            Some(Err(why)) => panel.say(why),
                            None => {}
                        }
                        if let Some(said) = acting.take() {
                            panel.say(said);
                        }
                    }
                }
            }
        }
    })();
    leave(&mine, &service, &panel, acting.0.is_some());
    let Some(mut a) = question else {
        return result;
    };
    // the panel's terminal went with the loop's closure (it owns it): the question opens its own on the same popup
    let does = match crate::move_ask::ask(std::mem::take(&mut a.lines), a.waits())? {
        crate::move_ask::Answer::Keep => return result,
        crate::move_ask::Answer::Move => daneel_client::move_here::Does::Move,
        crate::move_ask::Answer::Wait => daneel_client::move_here::Does::Wait,
    };
    a.plan.does = does;
    if let Err(why) = daneel_client::move_here::start(&a.plan, config_file) {
        daneel_client::move_here::not_started(&mine, &a.plan, &why);
    }
    result
}

/// The panel ends: what its list of missed ones showed is seen too (board 47: cleared when the panel is closed after `N` showed it).
/// `acting`: one of the selection's items was still being done; its thread ends with the panel, and what it did not reach yet (other
/// machines' calls, one after another) is not done: a toast says so, where the client is known.
fn leave(config: &Config, service: &Path, panel: &Panel, acting: bool) {
    let ids = panel.missed_shown();
    if !ids.is_empty() {
        let _ = daneel_client::missed_clear(config, service, &ids);
    }
    if acting && let Some(client) = own::whose(config) {
        own::tell(
            config,
            &client,
            daneel_client::toast::Kind::Hint,
            "panel",
            daneel_i18n::panel::LEFT_ACTING.get(),
        );
    }
}

/// A change of another machine's pane over ssh (panel item 5): own_login's ConnectTimeout (10 s), then the agent's tmux limit (4 s) for each of
/// rename's two calls, and a little more (audit: 15 s cut a slow rename that had been done).
const THERE: std::time::Duration = std::time::Duration::from_secs(20);

/// A thread that is never joined. Without one the popup would stay empty and not say why, so it does not open.
fn aside(f: impl FnOnce() + Send + 'static) -> Result<(), Error> {
    match std::thread::Builder::new().spawn(f) {
        Ok(_) => Ok(()),
        Err(e) => Err(Error::new(
            Code::Spawn,
            format!("no thread to look with: {e}"),
        )),
    }
}

/// What the door did over the selection, for the footer: the item, how many of how many, and why the first left out was.
fn door_said(
    act: daneel_client::bar_menu::door::Act,
    data: &daneel_json::Value,
    minutes: i64,
) -> String {
    use daneel_client::bar_menu::door::Act;
    let item = match act {
        Act::Seen => crate::choose::Item::Seen,
        Act::Snooze => crate::choose::Item::Snooze,
        Act::Side => crate::choose::Item::Side,
        _ => crate::choose::Item::Export,
    };
    let what = crate::choose::label(item, minutes);
    let what = what.trim_end_matches(" ▸");
    let (done, all, why) = door_counts(act, data);
    if done == all {
        daneel_i18n::panel::DOOR_RESULT
            .fill(&[&what, &done, &all])
            .to_string()
    } else {
        daneel_i18n::panel::DOOR_RESULT_LEFT
            .fill(&[&what, &done, &all, &(all - done), &why])
            .to_string()
    }
}

/// The door's answer: how many it did, of how many, and why the first left out was.
fn door_counts(
    act: daneel_client::bar_menu::door::Act,
    data: &daneel_json::Value,
) -> (i64, i64, &str) {
    use daneel_client::bar_menu::door::Act;
    use daneel_json::Value;
    let int = |k: &str| data.get(k).and_then(Value::as_i64).unwrap_or(0);
    let list = |k: &str| data.get(k).and_then(Value::as_array).unwrap_or_default();
    // side's answer is its lists (door.rs `side`): the joined, those a failing list missed, those left out, each with its why
    let (done, not, left) = if act == Act::Side {
        let n = |k: &str| list(k).len() as i64;
        (n("joined"), n("missed"), n("left"))
    } else {
        (int("done"), int("not"), int("left"))
    };
    let all = done + not + left;
    fn first_why(l: &[Value]) -> Option<&str> {
        l.iter()
            .find(|t| t.get("done").and_then(Value::as_bool) != Some(true))
            .and_then(|t| t.get("why"))
            .and_then(Value::as_str)
    }
    let why = if act == Act::Side {
        first_why(list("missed")).or_else(|| first_why(list("left")))
    } else {
        first_why(list("tabs"))
    }
    .unwrap_or_default();
    (done, all, why)
}

/// The selection's Mark seen or Snooze over this machine's tabs (the door, as `Then::Door`) and other machines' rows (`far`, keys): Mark seen
/// there by their agents' `seen` over the person's own login, the bar's (far.rs `seen`: a machine left at its first failure), Snooze by this
/// machine's service, as the row's own `z`. Said in one text as the bar says it (far.rs `said`), machine by machine.
fn door_far(
    config: &Config,
    service: &Path,
    act: daneel_client::bar_menu::door::Act,
    windows: &crate::model::Tabs,
    far: &[String],
) -> String {
    use daneel_client::bar_menu::door::{self, Act};
    use daneel_client::bar_menu::far as there;
    let mut here = there::Here::default();
    if !windows.ids.is_empty() {
        let program = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let over = door::Over::Windows(&windows.ids, windows.server);
        let got = door::run(config, Some(service), act, over, &program);
        here = door_here(
            act,
            got.as_ref()
                .map(|d| &d.data)
                .map_err(|e| e.said_bare().to_string()),
            windows.ids.len(),
        );
    }
    let keys: Vec<&str> = far.iter().map(String::as_str).collect();
    let (what, got) = if act == Act::Seen {
        let got = there::seen(config, &keys);
        // the panel shows the service's answers: those machines' now, not at their next poll (as the row's own Mark seen)
        let mut asked: Vec<&str> = Vec::new();
        for (key, one) in keys.iter().zip(&got) {
            if let (Ok(()), Some((host, ..))) = (&one.got, daneel_client::remote::key_parts(key))
                && !asked.contains(&host)
            {
                asked.push(host);
                let _ = daneel_client::connect_now(config, service, host);
            }
        }
        (daneel_i18n::menus::FAR_SEEN.get().to_owned(), got)
    } else {
        let minutes = config.snooze_minutes;
        let got = keys
            .iter()
            .map(|key| snooze_key(config, service, key, minutes))
            .collect();
        let what = daneel_i18n::menus::FAR_SNOOZED
            .fill(&[&minutes])
            .to_string();
        (what, got)
    };
    there::said(&what, &here, &got).1
}

/// This machine's part of `door_far`, of `n` tabs: what the door answered, or why it did not act. An empty why is none.
fn door_here(
    act: daneel_client::bar_menu::door::Act,
    got: Result<&daneel_json::Value, String>,
    n: usize,
) -> daneel_client::bar_menu::far::Here {
    use daneel_client::bar_menu::far::Here;
    match got {
        Ok(data) => {
            let (done, all, why) = door_counts(act, data);
            Here {
                done: usize::try_from(done).unwrap_or(0),
                all: usize::try_from(all).unwrap_or(0),
                why: (done < all && !why.is_empty()).then(|| why.to_owned()),
            }
        }
        Err(why) => Here {
            done: 0,
            all: n,
            why: (!why.is_empty()).then_some(why),
        },
    }
}

/// The service's snooze of another machine's row by its key, as `snooze` (the row's own `z`): what came of it, for far.rs `said`.
fn snooze_key(
    config: &Config,
    service: &Path,
    key: &str,
    minutes: i64,
) -> daneel_client::bar_menu::far::One {
    use daneel_client::bar_menu::far::{One, Why};
    use daneel_client::far_group::{Outcome, UNCONFIGURED};
    let found = daneel_client::remote::key_parts(key).and_then(|(host, server, pane)| {
        let h = config
            .enabled_hosts()
            .find(|h| h.name == host && !h.local)?;
        Some((h, server, pane))
    });
    let Some((h, server, pane)) = found else {
        return One {
            label: key.split('/').next().unwrap_or(key).to_owned(),
            got: Err(Why::Was(Outcome::Refused(UNCONFIGURED))),
        };
    };
    One {
        label: h.label().to_owned(),
        got: snooze_id(config, service, &h.name, server, pane, minutes)
            .map_err(|why| Why::Said(why.into_owned())),
    }
}

/// Where the palette keeps what was used; `None` with privacy.palette_history false: nothing read, nothing written.
fn history_file(config: &Config) -> Option<std::path::PathBuf> {
    crate::recent::path().filter(|_| config.open.palette_history)
}

/// A search's number and its answer (palette::Then::Find).
type Found = (u64, Result<daneel_client::find::Search, Error>);

/// The answer of search `ask` left for the loop, unless a later search's is there: one that was cancelled may end after the one asked since,
/// and before the loop has taken that one's answer (the palette then said searching… for good).
fn newest(slot: &mut Option<Found>, ask: u64, got: Result<daneel_client::find::Search, Error>) {
    if slot.as_ref().is_none_or(|(a, _)| *a < ask) {
        *slot = Some((ask, got));
    }
}

/// `daneel palette`, until somebody closes it or picks something. `Some`: the panel that is to take its place, for the caller to start once the
/// terminal is let go of.
pub fn palette(config: &Config, runtime: &Path) -> Result<Option<crate::Run>, Error> {
    use crate::palette::{Palette, Run, Then};
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let (mut woken, mut waker) = std::io::pipe().map_err(failed)?;
    let home = std::env::var("HOME").ok().filter(|h| h.len() > 1);
    let file = history_file(config);
    let uses = file.as_deref().map(crate::recent::load).unwrap_or_default();
    let keys = own::keys(config);
    let mut p = Palette::new(uses, keys, config.self_name.clone(), home, unix_now());
    let mut terminal = Terminal::open().map_err(failed)?;
    let news: Arc<Mutex<Option<Answer>>> = Arc::default();
    // Find in conversations' answers and Continue here's lease, each from a thread of its own, wake the loop through the same pipe
    let found_wake = waker.try_clone().map_err(failed)?;
    let found: Arc<Mutex<Option<Found>>> = Arc::default();
    let mut asked: Asked<Result<own::Continued, Cow<'static, str>>> = Asked(None);
    let (slot, here, runtime) = (news.clone(), config.clone(), runtime.to_owned());
    // Never joined: it may be waiting for an answer when this ends.
    aside(move || {
        let mut tags: Option<daneel_client::group::Tags> = None;
        let mut publish = |answer: Answer| {
            let had = lock(&slot).replace(answer);
            had.is_some() || waker.write_all(&[0]).is_ok()
        };
        loop {
            let mut answer = panel_now(&here, &runtime);
            // the groups, for `group:NAME`, as the panel's poll has them: the first answer before them, untagged (audit: `>next` from a
            // palette that had no answer yet went nowhere)
            if let Answer::Hosts(hosts) = &mut answer {
                if tags.is_none() && !publish(Answer::Hosts(hosts.clone())) {
                    return;
                }
                if let Some(t) = daneel_client::group::tags_now(&here, hosts) {
                    tags = Some(t);
                }
                if let Some(t) = &tags {
                    daneel_client::group::tag_rows(&here, hosts, t);
                }
            }
            if !publish(answer) {
                return;
            }
            std::thread::sleep(EVERY);
        }
    })?;
    let mut hosts = Vec::new();
    // Why there are no hosts; `Some` until the first answer.
    let mut down: Option<&'static str> = Some("");
    let save = |p: &mut Palette, id: &str| {
        if let Some(f) = &file {
            // Not remembered is no reason not to go.
            let _ = crate::recent::save(p.used(id), f);
        }
    };
    loop {
        let (w, h) = terminal.size();
        if terminal.show(p.render(w, h)).is_err() {
            return Ok(None);
        }
        for e in terminal.wait(Some(woken.as_fd()), Duration::from_secs(60)) {
            match e {
                Event::Quit => return Ok(None),
                Event::Key(k) => match p.key(k) {
                    Then::Stay => {}
                    Then::Close => return Ok(None),
                    // off the drawing thread: the hosts take up to the transport's deadline; Esc drops the answer (`found`)
                    Then::Find { words, ask } => {
                        let (config, slot) = (config.clone(), found.clone());
                        let started = found_wake.try_clone().map_err(|e| e.to_string()).and_then(
                            |mut wake| {
                                aside(move || {
                                    let got = daneel_client::find::search(&config, &words);
                                    newest(&mut lock(&slot), ask, got);
                                    let _ = wake.write_all(&[0]);
                                })
                                .map_err(|e| e.said_bare().to_string())
                            },
                        );
                        if let Err(why) = started {
                            p.found(ask, Err(Error::new(Code::Spawn, why)), &hosts);
                        }
                    }
                    Then::Run(Run::Find, id) => {
                        save(&mut p, &id);
                        p.begin_find(daneel_client::utc_offset());
                    }
                    // the lease is asked off the drawing thread, as the panel's Continue here (up to 10 s), then the tab opened
                    Then::Run(Run::Continue { host, id, path }, _) => {
                        let config = config.clone();
                        let ask = move || own::continue_ask(&config, &host, &id, &path, None);
                        match found_wake
                            .try_clone()
                            .map_err(|e| e.to_string())
                            .and_then(|w| {
                                asked.start(ask, w).map_err(|e| e.said_bare().to_string())
                            }) {
                            Ok(true) => p.say(daneel_i18n::panel::ASKING_THE_LEASE.get()),
                            Ok(false) => p.say(daneel_i18n::panel::ONE_CONTINUE.get()),
                            Err(why) => p.say(&why),
                        }
                    }
                    Then::Run(run, id) => {
                        let done = match &run {
                            Run::Panel { .. } | Run::New(_) | Run::Settings | Run::SendFile => {
                                save(&mut p, &id);
                                return Ok(Some(run));
                            }
                            Run::Next => own::next(config, &hosts),
                            Run::Back => own::back(config),
                            Run::Show { host, server, pane } => {
                                own::show(config, host, *server, *pane)
                            }
                            // taken above
                            Run::Find | Run::Continue { .. } => continue,
                        };
                        match done {
                            Ok(()) => {
                                save(&mut p, &id);
                                return Ok(None);
                            }
                            Err(why) => p.say(why),
                        }
                    }
                },
                Event::Paste(t) => p.paste(&t),
                Event::Mouse(_) => {}
                Event::Resize => {}
                Event::Ready => {
                    if !matches!(woken.read(&mut [0; 16]), Ok(1..)) {
                        return Err(Error::new(Code::Unknown, "internal error"));
                    }
                    if let Some((ask, got)) = lock(&found).take() {
                        p.found(ask, got, &hosts);
                    }
                    if let Some(got) = asked.take() {
                        match got.and_then(|c| own::continue_open(config, &c)) {
                            Ok(()) => return Ok(None),
                            Err(why) => p.say(&why),
                        }
                    }
                    // Every half second: made anew only when it says something else.
                    match lock(&news).take() {
                        Some(Answer::Hosts(h)) if h != hosts || down.is_some() => {
                            p.news(&h);
                            hosts = h;
                            down = None;
                        }
                        Some(Answer::Hosts(_)) | None => {}
                        Some(other) => {
                            let why = other.trouble().unwrap_or_default();
                            if down != Some(why) {
                                hosts.clear();
                                p.no_hosts(why);
                                down = Some(why);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The service's snooze of one pane (`minutes` 0: unsnooze), and why not in the panel's words.
fn snooze(
    config: &Config,
    service: &Path,
    host: &str,
    server: daneel_client::panel::ServerId,
    pane: i64,
    minutes: i64,
) -> Result<(), Cow<'static, str>> {
    let id = format!("{}-{}", server.pid, server.start_time);
    let pane = u32::try_from(pane).unwrap_or(u32::MAX);
    snooze_id(config, service, host, &id, pane, minutes)
}

/// `snooze` by the server's `PID-START`.
fn snooze_id(
    config: &Config,
    service: &Path,
    host: &str,
    id: &str,
    pane: u32,
    minutes: i64,
) -> Result<(), Cow<'static, str>> {
    daneel_client::snooze_why(config, service, host, id, pane, minutes).map_err(|(why, _)| {
        use daneel_client::Unsnoozed;
        Cow::Borrowed(match why {
            Unsnoozed::NotSnoozed => errors::NOT_SNOOZED_NOW.get(),
            Unsnoozed::NotAsking => errors::NO_LONGER_ASKS.get(),
            Unsnoozed::Older => errors::RESTART_FOR_SNOOZE.get(),
            Unsnoozed::NoService => daneel_client::no_service(),
            Unsnoozed::Refused => errors::SNOOZE_NOT_TAKEN.get(),
        })
    })
}

/// The selection's Put in group… (`name`) or Take out over this machine's tabs and other machines' rows (`far`, keys), as the work set aside
/// runs it: what to say of it.
fn far_grouped(
    config: &daneel_core::config::Config,
    hosts: &[daneel_client::panel::HostPanes],
    name: Option<String>,
    windows: crate::model::Tabs,
    far: Vec<String>,
) -> impl FnOnce() -> String + Send + 'static {
    let (config, hosts) = (config.clone(), hosts.to_vec());
    move || {
        let ids: Vec<String> = windows.ids.iter().map(|w| format!("@{w}")).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let far: Vec<&str> = far.iter().map(String::as_str).collect();
        daneel_client::bar_menu::far::panel_group(
            &config,
            &hosts,
            name.as_deref(),
            windows.server,
            &ids,
            &far,
        )
    }
}

/// A group's Rename… (`new`) or Take out on every machine that has it, as the work set aside runs it: what to say of it.
fn everywhere(
    config: &daneel_core::config::Config,
    hosts: &[daneel_client::panel::HostPanes],
    there: Vec<daneel_client::bar_menu::far::There>,
    old: String,
    new: Option<String>,
) -> impl FnOnce() -> String + Send + 'static {
    let (config, hosts) = (config.clone(), hosts.to_vec());
    move || match daneel_client::bar_menu::far::everywhere(
        &config,
        &hosts,
        &there,
        &old,
        new.as_deref(),
    ) {
        Ok(done) => done.said().1,
        Err(e) => e.said_bare().to_string(),
    }
}

#[cfg(test)]
mod tests {
    /// Find in conversations: a cancelled search that ends late, after the one asked since and before the loop looks, leaves that one's answer.
    #[test]
    fn a_late_answer_does_not_take_the_place_of_a_newer_one() {
        use daneel_client::find::Search;
        let of = |private| {
            Ok(Search {
                private,
                ..Search::default()
            })
        };
        let mut slot = None;
        super::newest(&mut slot, 2, of(2));
        super::newest(&mut slot, 1, of(1));
        assert!(matches!(&slot, Some((2, Ok(s))) if s.private == 2));
        super::newest(&mut slot, 3, of(3));
        assert!(matches!(&slot, Some((3, Ok(s))) if s.private == 3));
    }

    /// The selection's Mark seen and Snooze over other machines' rows alone are said as the bar says them, machine by machine: a machine that
    /// left the configuration is counted out with its reason, before any call or service.
    #[test]
    fn other_machines_rows_are_said_as_the_bar_says_them() {
        use daneel_client::bar_menu::door::Act;
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("valid");
        let service = std::path::Path::new("/nonexistent");
        let far = ["host-z/1-2/3".to_owned()];
        let none = crate::model::Tabs::default();
        assert_eq!(
            super::door_far(&config, service, Act::Seen, &none, &far),
            "Marked seen: 0 of 1 · host-z is not in the configuration any more"
        );
        assert_eq!(
            super::door_far(&config, service, Act::Snooze, &none, &far),
            "Snoozed 15 m: 0 of 1 · host-z is not in the configuration any more"
        );
    }

    /// This machine's tabs and other machines' rows in one text, as the bar's: the door's count and its first why with theirs, machine by
    /// machine; an empty why is none, and the door's refusal counts every tab here as not done.
    #[test]
    fn this_machines_tabs_and_other_machines_rows_are_said_together() {
        use daneel_client::bar_menu::door::Act;
        use daneel_client::bar_menu::far::{Here, One, Why, said};
        use daneel_client::far_group::Outcome;
        let json = |t: &str| daneel_json::parse(t).expect("JSON");
        let one = json(
            r#"{"done":1,"not":1,"left":0,"tabs":[{"done":true},{"done":false,"why":"it is not done any more"}]}"#,
        );
        let here = super::door_here(Act::Seen, Ok(&one), 2);
        assert_eq!(
            here,
            Here {
                done: 1,
                all: 2,
                why: Some("it is not done any more".to_owned())
            }
        );
        let far = [
            One {
                label: "host-b".to_owned(),
                got: Ok(()),
            },
            One {
                label: "host-c".to_owned(),
                got: Err(Why::Was(Outcome::NotReached)),
            },
        ];
        assert_eq!(
            said("Marked seen", &here, &far).1,
            "Marked seen: 2 of 4 · here: it is not done any more · host-c not reached: nothing was asked"
        );
        let both = json(r#"{"done":2,"not":0,"left":0,"tabs":[{"done":true},{"done":true}]}"#);
        let here = super::door_here(Act::Seen, Ok(&both), 2);
        assert_eq!(
            said("Marked seen", &here, &far[..1]).1,
            "Marked seen: 3 tabs"
        );
        let blank = json(r#"{"done":0,"not":1,"left":0,"tabs":[{"done":false,"why":""}]}"#);
        assert_eq!(super::door_here(Act::Seen, Ok(&blank), 1).why, None);
        let refused = super::door_here(Act::Snooze, Err("tmux did not answer".to_owned()), 2);
        assert_eq!(
            said("Snoozed 15 m", &refused, &far[..1]).1,
            "Snoozed 15 m: 1 of 3 · here: tmux did not answer"
        );
        assert_eq!(super::door_here(Act::Seen, Err(String::new()), 1).why, None);
    }

    /// privacy.palette_history false: the palette has no file to read or write.
    #[test]
    fn no_history_when_the_setting_says_so() {
        let c = |t: &str| {
            daneel_core::config::from_value(daneel_json::parse(t).expect("JSON")).expect("valid")
        };
        let on = c(r#"{"hosts":{"host-a":{}}}"#);
        let off = c(r#"{"hosts":{"host-a":{}},"privacy":{"palette_history":false}}"#);
        assert_eq!(super::history_file(&on), crate::recent::path());
        assert_eq!(super::history_file(&off), None);
    }

    /// A reload leaves the rows as `p` left them; a panel.by_project changed in the reload wins. Negative: the same setting again changes
    /// nothing.
    #[test]
    fn a_reload_keeps_what_p_chose_unless_the_setting_changed() {
        let c = |t: &str| {
            daneel_core::config::from_value(daneel_json::parse(t).expect("JSON")).expect("valid")
        };
        let socket = daneel_lab::LabRoot::place("run-by").join("none");
        let cfg = |on: bool| {
            c(&format!(
                r#"{{"hosts":{{"host-a":{{}}}},"panel":{{"by_project":{on}}},"tmux":{{"socket":"{}"}}}}"#,
                socket.display()
            ))
        };
        let mut mine = cfg(false);
        let mut panel = super::Panel::new(
            mine.keys.clone(),
            super::Own {
                name: None,
                home: None,
            },
        );
        super::configure(&mut panel, &mine);
        panel.by_project(true);
        let again = |mine: &mut daneel_core::config::Config, panel: &mut super::Panel, on: bool| {
            let news = super::News {
                config: Some(cfg(on)),
                ..super::News::default()
            };
            super::take(news, mine, panel, 0);
        };
        again(&mut mine, &mut panel, false);
        assert!(panel.by_project, "a reload undid p");
        again(&mut mine, &mut panel, true);
        assert!(panel.by_project);
        panel.by_project(false);
        again(&mut mine, &mut panel, true);
        assert!(!panel.by_project, "the same setting again undid p");
        again(&mut mine, &mut panel, false);
        assert!(!panel.by_project);
        panel.by_project(false);
        again(&mut mine, &mut panel, true);
        assert!(panel.by_project, "a changed setting did not win");
    }

    /// D6c's News carries the whole configuration: after a reload `mine` is the new one and a key changed in it works (found: it stayed the start one).
    #[test]
    fn a_configuration_read_again_replaces_mine_and_the_keys() {
        use daneel_core::keymap::Claim;
        let c = |t: &str| {
            daneel_core::config::from_value(daneel_json::parse(t).expect("JSON")).expect("valid")
        };
        // A socket under the lab root that nothing listens on: should any code here reach tmux, it reaches the lab's none and never the live server.
        let socket = daneel_lab::LabRoot::place("run-take").join("none");
        let mut mine = c(&format!(
            r#"{{"hosts":{{"host-a":{{}}}},"tmux":{{"socket":"{}"}}}}"#,
            socket.display()
        ));
        let after = c(&format!(
            r#"{{"hosts":{{"host-a":{{"alias":"alpha","sync":false,"sync_name":"HOST_A"}}}},"panel":{{"keys":{{"filter":["F"]}}}},"tmux":{{"socket":"{}"}}}}"#,
            socket.display()
        ));
        let mut panel = super::Panel::new(
            mine.keys.clone(),
            super::Own {
                name: None,
                home: None,
            },
        );
        super::configure(&mut panel, &mine);
        panel.hidden = vec!["host-z".to_owned()];
        assert!(panel.unsynced.is_empty());
        assert!(panel.sync_named.is_empty());
        assert_eq!(panel.keys.claim("filter", "F"), Claim::Free);
        let news = super::News {
            config: Some(after.clone()),
            ..super::News::default()
        };
        assert!(!super::take(news, &mut mine, &mut panel, 0), "same theme");
        assert_eq!(mine, after);
        assert_eq!(panel.keys.claim("filter", "F"), Claim::Already);
        assert_eq!(
            panel.keys.claim("filter", "/"),
            Claim::Free,
            "the old key is gone"
        );
        assert_eq!(
            panel.labels,
            vec![("host-a".to_owned(), "alpha".to_owned())]
        );
        // hosts.<name>.sync reaches the panel, or its menu and ended list offer Continue here again (audit: no test held this line)
        assert_eq!(panel.unsynced, ["host-a"]);
        // hosts.<name>.sync_name too, or Move here… stays dim with "is not set" after the person set it
        assert_eq!(panel.sync_named, ["host-a"]);
        assert_eq!(
            panel.hidden,
            ["host-z"],
            "hidden is this client's tmux state: a reload does not ask tmux again"
        );
        // the help's found row is looked for again, among the other keys (R6)
        use daneel_term::Key;
        for k in "?/filter".chars().map(Key::Char).chain([Key::Enter]) {
            panel.key(k);
        }
        panel
            .help_state
            .cur
            .choose(usize::MAX, Some(("gone".to_owned(), None)));
        let news = super::News {
            config: Some(after.clone()),
            ..super::News::default()
        };
        super::take(news, &mut mine, &mut panel, 0);
        assert!(panel.help_state.cur.slid());
        // news without a configuration leaves them alone
        super::take(super::News::default(), &mut mine, &mut panel, 0);
        assert_eq!(mine, after);
    }

    /// The lease question is off the event loop: start returns at once, a second one is dropped, the line stays said after a key.
    #[test]
    fn the_lease_is_asked_without_holding_the_panel() {
        use std::io::Read;
        use std::sync::mpsc;
        use std::time::Duration;
        let (mut woken, wake) = std::io::pipe().expect("a pipe");
        let (answer, hub) = mpsc::channel::<u8>();
        let mut asked: super::Asked<Option<u8>> = super::Asked(None);
        // the deadline: a start that asked inline would hang here without it
        let ask = move || hub.recv_timeout(Duration::from_secs(5)).ok();
        assert!(
            asked
                .start(ask, wake.try_clone().expect("clone"))
                .expect("a thread")
        );
        assert!(asked.take().is_none(), "the hub has not answered yet");
        assert!(
            !asked.start(|| Some(9), wake).expect("no thread"),
            "a second c asks nothing"
        );
        let mut panel = super::Panel::new(
            daneel_core::keymap::Keymap::preset("default").expect("there is one"),
            super::Own {
                name: None,
                home: None,
            },
        );
        asked.keep_saying(&mut panel);
        panel.key(daneel_term::Key::Down);
        asked.keep_saying(&mut panel);
        assert_eq!(
            panel.message.as_deref(),
            Some(daneel_i18n::panel::ASKING_THE_LEASE.get())
        );
        answer.send(7).expect("the thread waits");
        woken.read_exact(&mut [0]).expect("woken");
        assert_eq!(asked.take(), Some(Some(7)));
        panel.key(daneel_term::Key::Down);
        asked.keep_saying(&mut panel);
        assert_eq!(panel.message, None);
    }

    /// No pipe end for the answer: said on the line, nothing in flight.
    #[test]
    fn an_ask_that_cannot_start_is_said_and_the_panel_goes_on() {
        let mut asked: super::Asked<u8> = super::Asked(None);
        let mut panel = super::Panel::new(
            daneel_core::keymap::Keymap::preset("default").expect("there is one"),
            super::Own {
                name: None,
                home: None,
            },
        );
        let none: std::io::Result<std::io::PipeWriter> =
            Err(std::io::Error::other("no more files"));
        asked.start_or_say(&mut panel, none, || 1);
        let said = panel.message.as_deref().unwrap_or_default();
        assert_eq!(said, "no pipe for the answer: no more files");
        assert!(asked.0.is_none());
    }

    /// A second Continue here while one is asked is told so, not dropped without a word.
    #[test]
    fn a_second_continue_is_told_to_wait() {
        let (_woken, wake) = std::io::pipe().expect("a pipe");
        let (answer, hub) = std::sync::mpsc::channel::<()>();
        let mut asked: super::Asked<bool> = super::Asked(None);
        let mut panel = super::Panel::new(
            daneel_core::keymap::Keymap::preset("default").expect("there is one"),
            super::Own {
                name: None,
                home: None,
            },
        );
        let first = move || hub.recv_timeout(std::time::Duration::from_secs(5)).is_ok();
        asked.start_or_say(&mut panel, wake.try_clone(), first);
        assert_eq!(panel.message, None);
        asked.start_or_say(&mut panel, Ok(wake), || false);
        assert_eq!(
            panel.message.as_deref(),
            Some("one Continue here at a time")
        );
        let _ = answer.send(());
    }
}
