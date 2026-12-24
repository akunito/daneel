//! Puts the status line into the local tmux server.
//!
//! In hidden global environment variables, which formats can read: setting an option redraws every client in full (about 2400 bytes each on an almost
//! empty screen), this only the status line (76 bytes); both take about 7 ms. A control-mode client takes 3 ms, but redraws in full too, counts as an
//! attached client and runs the client-attached hooks. A `#()` that keeps running loses lines: tmux redraws for it once a second (all on 3.7b).

use crate::status::Bar;
use daneel_core::config::Config;
use daneel_transport::local_tmux;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// For a tmux status format. A line that is past its time is not shown: the service that would have renewed it is gone.
/// At most half as wide as the client: where there is too little room for all of the bar, tmux cuts the start of the right side, which is what waits for
/// somebody (measured on 3.7b: at 45 columns `!12 ✓3` of a long line was gone).
pub const FORMAT: &str =
    "#{=/#{e|/|:#{client_width},2}/…:#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_STATUS},daneel ?}}";

/// The counts, for the start of a line of the bar; `status::COUNTS_WIDTH` columns (unless bar.counts_fixed is false), also while nothing is known. No comma within a style: tmux splits a
/// conditional there too.
pub const COUNTS: &str = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_COUNTS},#[fg=#2b2342]#[bg=#1b2029]\u{e0b6}#[fg=#949dad]#[bg=#2b2342]daneel ?#[fg=#2b2342]#[bg=#1b2029]\u{e0b4}     #[default]}";

/// This client has a toast (`DANEEL_TOAST`: `␞PID␟TEXT␞` an entry, picked by `#{client_pid}`).
macro_rules! toast_here {
    () => {
        "#{m/r:␞#{client_pid}␟,#{DANEEL_TOAST}}"
    };
}

/// This client's toast.
macro_rules! toast_text {
    () => {
        "#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}"
    };
}

/// The cells left for the chips beside a toast: the width less the right part (this machine, "  HH:MM" unless bar.clock is off, a space),
/// the toast and its two spaces, the `…`, and the space the bar's line begins with (bar.nix `machines`); at least 1.
macro_rules! hosts_room {
    () => {
        concat!(
            "#{?#{e|<|:",
            hosts_room_raw!(),
            ",1},1,",
            hosts_room_raw!(),
            "}"
        )
    };
}

/// The chips beside a toast: cut only where they do not fit (tmux adds the `…` wherever the text changed, trailing styles too: re-audit),
/// then the styles that the cut may have left out closed (format_trim_left stops at the limit and copies no `#[…]` after it: the chip's
/// `#[norange]` and paper would run on into the toast; re-audit, read in tmux 3.8a's format-draw.c). Two styles: a comma splits a
/// conditional.
macro_rules! hosts_beside_toast {
    () => {
        concat!(
            "#{?#{e|>|:#{w:#{E:DANEEL_HOSTS}},#{e|+|:",
            hosts_room_raw!(),
            ",1}},#{=/",
            hosts_room!(),
            "/…:#{E:DANEEL_HOSTS}},#{E:DANEEL_HOSTS}}#[norange]#[default]"
        )
    };
}

macro_rules! hosts_room_raw {
    () => {
        concat!(
            "#{e|-|:#{client_width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:",
            toast_text!(),
            "},4}}}"
        )
    };
}

/// A line of the bar with every host, then this client's toast (board 23: DANEEL_TOAST, `␞PID␟TEXT␞` an entry, picked by `#{client_pid}`), and on
/// the right this one and the time (bar.clock: unless the service pushed DANEEL_CLOCK=0).
/// Where this client has a toast, the chips give way to it: cut to what the line leaves after this machine and the clock on the right and the
/// toast with its two spaces (board 23: the slot is after the chips, before the clock; Panel release check F1: a full line drew it past its
/// end, unseen). Measured on 3.8a: `#{=/N/…:…}` keeps the `#[…]` styles and counts cells, `…` one more; `#{w:…}` counts cells, not styles;
/// a limit of 0 is none, so at least 1.
pub const HOSTS: &str = concat!(
    "#{?#{e|<|:%s,#{DANEEL_UNTIL}},",
    "#{?",
    toast_here!(),
    ",",
    hosts_beside_toast!(),
    "#[range=user|toast]  ",
    toast_text!(),
    "#[norange],#{E:DANEEL_HOSTS}}",
    ",#[fg=#949dad]daneel is not running#[default]}#[align=right]#[fg=#949dad]#{DANEEL_SELF}#{?#{==:#{DANEEL_CLOCK},0},,  %H:%M} "
);

/// The start of a view tab's header: the line under all of it (`$line`: a style and its colour), the machine as the bar's chip, and `›`.
macro_rules! view_chip {
    ($line:literal) => {
        concat!(
            $line,
            "#[bg=#1f3d44]#[fg=#7fd4d9] #{@daneel_host} #[bg=default]#[fg=#949dad] \u{203a} "
        )
    };
}

/// Is there room for `$words` columns, the machine's name `$times` times and 12 of the tab's name?
macro_rules! view_room {
    ($words:literal, $times:literal) => {
        concat!(
            "#{e|>=|:#{pane_width},#{e|+|:",
            $words,
            ",#{e|*|:",
            $times,
            ",#{w:@daneel_host}}}}"
        )
    };
}
/// "input goes to HOST", and HOST once more in the state: 47 columns of words beside them (tmux's two of border, the chip, the longest state, and
/// the `…` that tmux adds to what it has cut).
macro_rules! view_input {
    () => {
        view_room!("59", "3")
    };
}
/// "viewed from SELF" besides, with 30 columns for the place and the name: with longer ones it can stay while the place goes (their real width
/// would be measured twice at each drawing).
macro_rules! view_self {
    () => {
        concat!(
            "#{&&:#{DANEEL_SELF},#{e|>=|:#{pane_width},#{e|+|:#{e|+|:92,#{w:DANEEL_SELF}},#{e|*|:3,#{w:@daneel_host}}}}}"
        )
    };
}
/// View only's " · i type into it": where "input goes to" would be and there is room for it besides 12 of the tab's name (" · VIEW ONLY · i type
/// into it" is 29 columns where " · input goes to HOST" is 17 and the name once: 59, the name twice and 12).
macro_rules! view_hint {
    () => {
        concat!("#{&&:", view_input!(), ",", view_room!("71", "2"), "}")
    };
}
/// The columns that are left for the tab's name. View only (`@daneel_view_ro`): " · VIEW ONLY · i type into it" (29 columns) where
/// " · input goes to HOST" (17 and the name) would be, " · VIEW ONLY" (12) in its place without the hint, and " · VIEW ONLY" (12) more where
/// there is no room for "input goes to".
macro_rules! view_left {
    () => {
        concat!(
            "#{e|-|:#{e|-|:#{pane_width},#{?",
            view_input!(),
            ",#{e|+|:#{?",
            view_self!(),
            ",#{e|+|:62,#{w:DANEEL_SELF}},47},#{e|*|:3,#{w:@daneel_host}}},#{e|+|:28,#{w:@daneel_host}}}},#{?@daneel_view_ro,#{?",
            view_input!(),
            ",#{?",
            view_hint!(),
            ",#{e|-|:12,#{w:@daneel_host}},#{e|-|:0,#{e|+|:5,#{w:@daneel_host}}}},12},0}}"
        )
    };
}

/// View only, and no room for 8 columns of the tab's name beside VIEW ONLY: the name gives way (the tab's pill has it), VIEW ONLY and the state stay.
macro_rules! view_no_name {
    () => {
        concat!("#{&&:#{@daneel_view_ro},#{e|<|:", view_left!(), ",8}}")
    };
}

/// Does the title say where the window is, and is there room for all of it: `FOLDER › INDEX:NAME`, two columns more than `NAME|INDEX FOLDER`?
macro_rules! view_where {
    () => {
        concat!(
            "#{&&:#{m/r:[|][0-9]+ [^|]+$,#{pane_title}},#{e|>=|:",
            view_left!(),
            ",#{e|+|:2,#{w:#{s/^[^|]*[|]//:#{q/h:pane_title}}}}}}"
        )
    };
}

/// The header of a view tab (its pane-border-format, board 45): where the pane is, whose it is, what its agent waits for. The title is `STATE|NAME`,
/// or `STATE|NAME|INDEX FOLDER` from an agent that knows `where`, while the view is live and `off|HOST` after it ended (matched whole: the remote's state word cannot claim it), and anything without a `|` is a view
/// still connecting. The name goes through q/h so a `#` in it shows as typed; the colours are the theme's (a test keeps them in step).
/// The line under it is the board's: purple live, yellow connecting, grey and dashed lost; an underline of its own colour over the row, which the
/// blanks at the end fill (tmux cuts them at the pane's width, and draws them in place of its border; measured on 3.8). A terminal without
/// coloured underlines has it in the text's colour. What does not fit goes in this order: "viewed from", the folder and the index, "input goes to" with the machine's name in
/// the state (the chip has it), the end of the tab's name down to 8 columns. The state is whole from 36 columns and the machine's name on.
pub const VIEW_HEADER: &str = concat!(
    "#{?#{==:#{pane_title},off|#{@daneel_host}},",
    view_chip!("#[dashed-underscore]#[us=#949dad]"),
    "\u{25d0} connection lost \u{b7} r tries again \u{b7} Enter closes",
    ",#{?#{m:*|*,#{pane_title}},",
    view_chip!("#[underscore]#{?@daneel_view_ro,#[us=#82aaff],#[us=#c49bff]}"),
    "#{?",
    view_no_name!(),
    ",,#{?",
    view_where!(),
    ",#{s/^[0-9]+ //:#{s/^.*[|]//:#{q/h:pane_title}}} \u{203a} #[fg=#eef2f7]#[bold]#{s/ .*$//:#{s/^.*[|]//:#{q/h:pane_title}}}:,#[fg=#eef2f7]#[bold]}#{=/#{?#{e|<|:",
    view_left!(),
    ",8},8,",
    view_left!(),
    "}/\u{2026}:#{s/^[^|]*[|]//;s/[|][0-9]* [^|]*$//:#{q/h:pane_title}}}}#[nobold]#[fg=#949dad]",
    "#{?",
    view_self!(),
    ", \u{b7} viewed from #{DANEEL_SELF},}",
    // View only says so whatever the width: what is typed reaches nothing
    "#{?@daneel_view_ro,#{?",
    view_no_name!(),
    ",, \u{b7} }#[fg=#82aaff]#[bold]VIEW ONLY#[nobold]#{?",
    view_hint!(),
    ",#[fg=#949dad] \u{b7} i type into it,}#[fg=#949dad],#{?",
    view_input!(),
    ", \u{b7} input goes to #{@daneel_host},}}",
    "#{?#{||:#{m:busy|*,#{pane_title}},#{m:working|*,#{pane_title}}},#[fg=#949dad] \u{b7} #[fg=#e6c07b]\u{29d7}#[fg=#e6c07b] #{?",
    view_input!(),
    ",#{@daneel_host}: ,}working,",
    "#{?#{m:blocked:permission|*,#{pane_title}},#[fg=#949dad] \u{b7} #[bg=#ff9e64]#[fg=#14181f]#[bold]!#[nobold]#[bg=default]#[fg=#ff9e64] #{?",
    view_input!(),
    ",#{@daneel_host}: ,}asks permission,",
    "#{?#{m:blocked:question|*,#{pane_title}},#[fg=#949dad] \u{b7} #[bg=#ff9e64]#[fg=#14181f]#[bold]!#[nobold]#[bg=default]#[fg=#ff9e64] #{?",
    view_input!(),
    ",#{@daneel_host}: ,}asks question,",
    "#{?#{m:blocked:auth|*,#{pane_title}},#[fg=#949dad] \u{b7} #[bg=#ff9e64]#[fg=#14181f]#[bold]!#[nobold]#[bg=default]#[fg=#ff9e64] #{?",
    view_input!(),
    ",#{@daneel_host}: ,}asks auth,",
    "#{?#{||:#{m:ask|*,#{pane_title}},#{m:blocked|*,#{pane_title}}},#[fg=#949dad] \u{b7} #[bg=#ff9e64]#[fg=#14181f]#[bold]!#[nobold]#[bg=default]#[fg=#ff9e64] #{?",
    view_input!(),
    ",#{@daneel_host}: ,}asks,",
    "#{?#{m:error|*,#{pane_title}},#[fg=#949dad] \u{b7} #[fg=#f27a80]\u{2717}#[fg=#f27a80] #{?",
    view_input!(),
    ",#{@daneel_host}: ,}error,",
    "#{?#{m:done|*,#{pane_title}},#[fg=#949dad] \u{b7} #[fg=#8fd18b]\u{2713}#[fg=#8fd18b] #{?",
    view_input!(),
    ",#{@daneel_host}: ,}done,}}}}}}}",
    ",",
    view_chip!("#[underscore]#[us=#e6c07b]"),
    "connecting\u{2026}}}#{R: ,#{pane_width}}#[default]"
);

/// Shown is seen (the owner's decision, 2026-12-22): a client shown a window of here sets the done of its active pane to idle (its agent's still: Panel release check F2), and nothing else.
/// nix/seen-hooks.conf is this, for bar.nix to load (a test holds the file equal to it). What fires when a client is shown a window, measured on
/// 3.8a: session-window-changed (select-window, a key or a click, switch-client within the session, the current window killed),
/// client-session-changed (attach, switch-client to another session; attach fires client-attached too, which adds nothing) and client-focus-in.
/// session-window-changed names no client (hook_client is empty), so one test for all three, a loop over the clients: one that looks at that
/// session, not in control mode, with focus. Focus only means something with focus-events on (without it no terminal reports losing it), and
/// tmux gives it back with any session change of that client (server_client_set_session, server-client.c:463: a switch-client, or its session
/// killed with detach-on-destroy off), so such a change sees with no focus-in (audit, measured on 3.8a). A client that is exiting, dead or
/// suspended is not in the loop (sort.c, sort_get_clients). A view's tab (@daneel_host) or a pane with own.rs show's words is the other
/// machine's: its view session's hook does that there. A hook runs after the whole command list that fired it, but its target pane is the one
/// of when the event fired (measured on 3.8a): `select-window ; set @claude done` in one list ends seen, and own.rs show's new-window, which
/// sets @daneel_host in the same list, is a view's tab by then; while `select-window ; select-pane` in one list unsets the window's old
/// active pane and leaves the selected one done (so `back` and `go` switch to the pane in one switch-client, which makes it active first), and
/// `select-window -t 2 ; select-window -t 3` marks 2 seen though no client drew it. The done first and the rest only behind it: a window switch with two clients
/// attached took 25.9 µs against 17.7 without the hooks and 21.8 with one that only runs `if -F 0`; the whole test in one if was 27.7, and
/// with the pane done it costs about 43 more, once (measured on 3.8a, 4000 switches in one source-file, the best of five).
macro_rules! seen_hook {
    ($hook:literal) => {
        concat!(
            "set-hook -g '",
            $hook,
            r##"[13]' 'if -F "#{==:#{@claude},done}" { if -F "#{&&:#{!:#{@daneel_host}},#{&&:#{!:#{m:*daneel* view *,#{pane_start_command}}},"##,
            r##"#{L:#{?#{&&:#{==:#{client_session},#{session_name}},#{&&:#{!:#{client_control_mode}},#{m:*focused*,#{client_flags}}}},1,}}}}" { set -p @claude idle } }'"##,
            "\n"
        )
    };
}
pub const SEEN_HOOKS: &str = concat!(
    seen_hook!("session-window-changed"),
    seen_hook!("client-session-changed"),
    seen_hook!("client-focus-in")
);

/// How long a line may be shown, and how often it is renewed.
const VALID: Duration = Duration::from_secs(30);
pub(crate) const RENEW: Duration = Duration::from_secs(10);

pub(crate) const DEADLINE: Duration = Duration::from_secs(1);

/// All that is shown, at once, always, and every bar drawn again: a server that has only just started has neither, and a bar drawn while the line was out of
/// date says so until it is drawn again. Not with `run-shell -C '#{L:refresh-client …}'`, which needs no list: on 3.7b each one leaves 0.7 KB in the server.
/// A client of the local server, as the service needs it for toasts: its pid, its name, and whether its slot is held now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Client {
    pub pid: u32,
    pub name: String,
    /// Its slot waits (board 23): it drags a tab or a drop flashes, it renames a tab, its session shows the away line.
    pub held: bool,
    /// One of its status lines reads DANEEL_TOAST (the hosts line): a client without one is told by tmux's message instead (audit D3 M4).
    pub shows: bool,
}

/// `PID HELD SHOWS NAME` a client. HELD: this client's drag or any drop flash, this client's rename (DANEEL_RENAMER), its session's away line.
/// SHOWS: a status line that is on (`status` is on, 2 to 13 or off; `e|>=|` reads on as 0) and has DANEEL_TOAST in it, as written (an option is
/// not expanded by `#{status-format[n]}`: measured on 3.7b and 3.8a).
const LISTING: &str = "#{client_pid} \
#{?#{||:#{&&:#{DND_L},#{==:#{DND_C},#{client_name}}},#{||:#{DND_E},#{||:#{==:#{DANEEL_RENAMER},#{client_name}},#{@away}}}},1,0} \
#{?#{&&:#{!=:#{status},off},#{||:#{m:*DANEEL_TOAST*,#{status-format[0]}#{status-left}#{status-right}},#{||:#{&&:#{e|>=|:#{status},2},#{m:*DANEEL_TOAST*,#{status-format[1]}}},#{||:#{&&:#{e|>=|:#{status},3},#{m:*DANEEL_TOAST*,#{status-format[2]}}},#{||:#{&&:#{e|>=|:#{status},4},#{m:*DANEEL_TOAST*,#{status-format[3]}}},#{&&:#{e|>=|:#{status},5},#{m:*DANEEL_TOAST*,#{status-format[4]}}}}}}}},1,0} \
#{client_name}";

/// Board 47's away rule: each client of this machine's tmux, whether its terminal has focus and its last key (unix seconds). Measured on
/// 3.7b with focus-events on: `focused` is in client_flags from the attach, goes with ESC [ O and comes back with ESC [ I; client_activity
/// moves on a key (1 s steps). Without focus-events a client stays focused.
pub fn presence(config: &Config) -> Option<Vec<(bool, i64)>> {
    let listed = local_tmux(
        config,
        &["list-clients", "-F", "#{client_flags} #{client_activity}"],
        DEADLINE,
    )?;
    Some(presence_of(&listed))
}

/// What each client looks at: its pid, its current window (the number of @N) and the target of the view in it (empty on
/// others). Measured on 3.7b: list-clients gives each client's own current window, and that window's options.
pub fn looking(config: &Config) -> Option<Vec<(u32, u32, String)>> {
    let what = format!(
        "#{{client_pid}} #{{window_id}} {}",
        crate::own::SHOWN_TARGET
    );
    let listed = local_tmux(config, &["list-clients", "-F", &what], DEADLINE)?;
    Some(looking_of(&listed))
}

fn looking_of(listed: &str) -> Vec<(u32, u32, String)> {
    listed
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, ' ');
            let pid = f.next()?.parse().ok()?;
            let window = f.next()?.strip_prefix('@')?.parse().ok()?;
            Some((pid, window, f.next().unwrap_or("").to_owned()))
        })
        .collect()
}

fn presence_of(listed: &str) -> Vec<(bool, i64)> {
    listed
        .lines()
        .filter_map(|l| {
            let (flags, at) = l.rsplit_once(' ')?;
            // a control-mode client (iTerm2's -CC, a script) is nobody's terminal: not counted (audit; whether it is focused unmeasured)
            if flags.split(',').any(|f| f == "control-mode") {
                return None;
            }
            Some((flags.split(',').any(|f| f == "focused"), at.parse().ok()?))
        })
        .collect()
}

fn clients_of(listed: &str) -> Vec<Client> {
    listed
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(4, ' ');
            let (pid, held, shows, name) = (
                f.next()?.parse().ok()?,
                f.next()? == "1",
                f.next()? == "1",
                f.next()?,
            );
            Some(Client {
                pid,
                name: name.to_owned(),
                held,
                shows,
            })
        })
        .collect()
}

/// Only the toasts, and the clients redrawn: what a toast's change needs, not all that `show` sets.
pub(crate) fn toast(config: &Config, toasts: &str) -> Option<Vec<Client>> {
    frame(config, "DANEEL_TOAST", toasts, true)
}

/// Board 24's pulse (pulse.rs): the tabs it tints, every client redrawn.
pub(crate) fn pulse(config: &Config, pulses: &str) -> Option<Vec<Client>> {
    frame(config, "DANEEL_PULSE", pulses, false)
}

/// One variable set and the clients redrawn, those with a hosts line only (`toasts`) or all.
fn frame(config: &Config, var: &str, value: &str, toasts: bool) -> Option<Vec<Client>> {
    let args = [
        "set-environment",
        "-gh",
        var,
        value,
        ";",
        "list-clients",
        "-F",
        LISTING,
    ];
    let clients = clients_of(&local_tmux(config, &args, DEADLINE)?);
    let shown: Vec<&Client> = clients.iter().filter(|c| c.shows || !toasts).collect();
    // Line 0's #() runs the layout on every refresh-client -S (measured); a toast's frame does not need it. DANEEL_FRAME gates it, set for
    // the redraw and unset by a timer after it: run-shell without -b holds the queue until its timer, and the redraw comes first. Measured
    // on 3.7b and 3.8a with a client attached, 10 frames each: unset in the same list 10 runs, by `run-shell -d 0 -C` after the refreshes 0,
    // the timer before them 10. A refresh that fails (a client that left) skips the timer: unset at once then.
    let mut redraw = vec!["set-environment", "-gh", "DANEEL_FRAME", "1", ";"];
    for c in &shown {
        redraw.extend(["refresh-client", "-S", "-t", c.name.as_str(), ";"]);
    }
    redraw.extend([
        "run-shell",
        "-d",
        "0",
        "-C",
        "set-environment -gu DANEEL_FRAME",
    ]);
    if shown.is_empty() {
        return Some(clients);
    }
    if local_tmux(config, &redraw, DEADLINE).is_none() {
        let _ = local_tmux(
            config,
            &["set-environment", "-gu", "DANEEL_FRAME"],
            DEADLINE,
        );
        return None;
    }
    Some(clients)
}

/// The clients alone: whether a held slot opened (no hook says so), without drawing anything.
pub(crate) fn clients(config: &Config) -> Option<Vec<Client>> {
    Some(clients_of(&local_tmux(
        config,
        &["list-clients", "-F", LISTING],
        DEADLINE,
    )?))
}

fn redraw(config: &Config, clients: &[Client]) -> bool {
    let mut redraw = Vec::new();
    for c in clients {
        redraw.extend(["refresh-client", "-S", "-t", c.name.as_str(), ";"]);
    }
    redraw.pop();
    // A client that has left since is an error, and the ones after it are not drawn: the caller tries again.
    redraw.is_empty() || local_tmux(config, &redraw, DEADLINE).is_some()
}

/// The theme the bar was loaded in, or the configuration's.
fn theme_of(config: &Config, said: Option<&str>) -> &'static str {
    // a value set by hand may have blanks
    match said.map(str::trim) {
        Some("light") => "light",
        Some("dark") => "dark",
        _ => config.theme.name,
    }
}

const THEME: [&str; 3] = ["display-message", "-p", "#{@daneel_theme}"];

pub(crate) fn theme(config: &Config) -> &'static str {
    theme_of(config, local_tmux(config, &THEME, DEADLINE).as_deref())
}

/// And the theme the bar is in, as `theme`.
pub(crate) fn show(
    config: &Config,
    line: &str,
    bar: &Bar,
    toasts: &str,
) -> Option<(Vec<Client>, &'static str)> {
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return None;
    };
    let until = (now + VALID).as_secs().to_string();
    let own = config.self_name.as_deref().unwrap_or_default();
    let snooze = config.snooze_minutes.to_string();
    let (ctx_show, ctx_warn) = (
        if config.bar.ctx_show { "1" } else { "0" },
        config.bar.ctx_warn.to_string(),
    );
    let away = config.bar.away_show.to_string();
    let (cells, edge) = (
        config.bar.drag_cells.to_string(),
        config.bar.drag_edge.to_string(),
    );
    let (dwell, flash) = (
        config.bar.drag_dwell.to_string(),
        config.bar.drop_flash.to_string(),
    );
    let (pw, ph) = (
        config.bar.panel_size.0.to_string(),
        config.bar.panel_size.1.to_string(),
    );
    let flag = |on: bool| if on { "1" } else { "0" };
    let rows = config.bar.rows_max.to_string();
    let cell_min = config.bar.cell_min.to_string();
    let clients = [
        &["set-environment", "-gh", "DANEEL_STATUS", line, ";"][..],
        &["set-environment", "-gh", "DANEEL_COUNTS", &bar.counts, ";"],
        &["set-environment", "-gh", "DANEEL_HOSTS", &bar.hosts, ";"],
        &["set-environment", "-gh", "DANEEL_SELF", own, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_ALIASES",
            &bar.aliases,
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_SNOOZED",
            &bar.snoozed,
            ";",
        ],
        &["set-environment", "-gh", "DANEEL_UNTIL", &until, ";"],
        // What the tab menu says (snooze.minutes); the bar falls back to nix/settings-defaults.json until it is there.
        &["set-environment", "-gh", "DANEEL_SNOOZE_M", &snooze, ";"],
        &["set-environment", "-gh", "DANEEL_CTX_SHOW", ctx_show, ";"],
        &["set-environment", "-gh", "DANEEL_CTX_WARN", &ctx_warn, ";"],
        &["set-environment", "-gh", "DANEEL_AWAY_S", &away, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_CLOCK",
            flag(config.bar.clock),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_KEY_STRIP",
            flag(config.bar.key_strip),
            ";",
        ],
        &["set-environment", "-gh", "DANEEL_DRAG_CELLS", &cells, ";"],
        &["set-environment", "-gh", "DANEEL_DRAG_EDGE", &edge, ";"],
        &["set-environment", "-gh", "DANEEL_DRAG_DWELL", &dwell, ";"],
        &["set-environment", "-gh", "DANEEL_DROP_FLASH", &flash, ";"],
        &["set-environment", "-gh", "DANEEL_PANEL_W", &pw, ";"],
        &["set-environment", "-gh", "DANEEL_PANEL_H", &ph, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_COUNTS_CLICK",
            flag(config.bar.counts_click),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_RIGHT_MENU",
            flag(config.bar.right_menu),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_DOUBLE_CLICK",
            flag(config.bar.double_click),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_SELECT_ONE",
            config.bar.select_one,
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_DRAG_ON",
            flag(config.bar.drag_on),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_AWAY_ON",
            flag(config.bar.away_on),
            ";",
        ],
        &["set-environment", "-gh", "DANEEL_ROWS_MAX", &rows, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_BAR_GROUPS",
            config.bar.groups,
            ";",
        ],
        &["set-environment", "-gh", "DANEEL_CELL_MIN", &cell_min, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_PILL_STYLE",
            config.bar.pill_style,
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_GROUP_BG",
            flag(config.bar.group_background),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_GROUP_BORDER",
            flag(config.bar.group_border),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_MOTION",
            config.bar.motion.word(),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_LANG",
            crate::lang::service(config).code(),
            ";",
        ],
        // bar.rows_max, bar.cell_min, bar.groups: line 0's #() runs the layout at the next status-interval anyway; this runs it now, when the one
        // there is for other values.
        // A configuration without @daneel_rows (older) runs nothing. Measured on 3.7b and 3.8a: runs when they differ, not when equal or without it.
        &[
            "if-shell",
            "-F",
            crate::bar_layout::STALE,
            "run-shell -b \"#{@daneel_rows}\"",
            ";",
        ],
        &["set-environment", "-gh", "DANEEL_TOAST", toasts, ";"],
        // a toast frame's gate, left set by a service that ended between its two calls: this frame runs the layout
        &["set-environment", "-gu", "DANEEL_FRAME", ";"],
        // before the clients, so that it is the first line, with or without them
        &THEME,
        &[";", "list-clients", "-F", LISTING],
    ]
    .concat();
    let said = local_tmux(config, &clients, DEADLINE)?;
    let (theme, clients) = said.split_once('\n').unwrap_or((&said, ""));
    let (theme, clients) = (theme_of(config, Some(theme)), clients_of(clients));
    redraw(config, &clients).then_some((clients, theme))
}

/// How long the line of a service that was told to stop is still believed: a restart (a reload, Apply) is over in that time, and shows no gap.
/// DANEEL_UNTIL holds whole seconds, so it is 2 to 3 s.
const LEFT: u64 = 3;

/// The end of a service that was told to stop: its line is good for `LEFT` more, and tmux itself draws each bar then, by its name, when this process
/// is gone (not with `#{L:}`, as `RENEW`'s note says). Before, the old counts stayed for `VALID` and until tmux next drew by itself. A service that is
/// killed leaves them so. A frozen tmux holds it up for `DEADLINE`, as the first call does not come back.
pub(crate) fn leave(config: &Config) {
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return;
    };
    let until = (now.as_secs() + LEFT).to_string();
    // set in the call that lists: a frozen tmux runs it when it goes on, and the line goes at its next drawing (audit, measured)
    let first = [
        "set-environment",
        "-gh",
        "DANEEL_UNTIL",
        &until,
        ";",
        "list-clients",
        "-F",
        LISTING,
    ];
    let Some(listed) = local_tmux(config, &first, DEADLINE) else {
        return;
    };
    let mut later = String::new();
    for c in clients_of(&listed) {
        // a name of a client is its terminal's path: no quote in it, and one that had one would be no command
        if !c.name.contains(['\'', '"', '\\', ';', '{', '}', '#']) {
            later.push_str(&format!("refresh-client -S -t '{}' ; ", c.name));
        }
    }
    if !later.is_empty() {
        let after = LEFT.to_string();
        let _ = local_tmux(
            config,
            &["run-shell", "-b", "-C", "-d", &after, &later],
            DEADLINE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the toasts of asks read (ANSWER d5e (2)): a client's window and a view tab's target.
    #[test]
    fn what_each_client_looks_at() {
        assert_eq!(
            looking_of("12 @2 \n13 @1 host-b/1-2/7\nbad\n14 2 x\n"),
            [(12, 2, String::new()), (13, 1, "host-b/1-2/7".to_owned())]
        );
    }

    /// Board 47's away rule reads these (focus measured on 3.7b: see presence).
    #[test]
    fn presence_of_the_clients() {
        assert_eq!(
            presence_of(
                "attached,focused,UTF-8 1797274264\nattached,UTF-8 1797274265\nnot a line\nattached x\nattached,control-mode,UTF-8 1797274266\n"
            ),
            [(true, 1797274264), (false, 1797274265)]
        );
    }

    /// nix/view-header.txt is VIEW_HEADER, for pane.nix to read; DANEEL_UPDATE_GOLDEN=1 rewrites it.
    #[test]
    fn the_view_header_file_is_the_format() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../nix/view-header.txt");
        if std::env::var_os("DANEEL_UPDATE_GOLDEN").is_some() {
            std::fs::write(file, VIEW_HEADER).expect("write");
        }
        let have = std::fs::read_to_string(file).unwrap_or_default();
        assert!(
            have == VIEW_HEADER,
            "nix/view-header.txt is not VIEW_HEADER: DANEEL_UPDATE_GOLDEN=1 cargo test -p daneel-client\n{VIEW_HEADER}"
        );
    }

    /// nix/seen-hooks.conf is SEEN_HOOKS, for bar.nix to read; DANEEL_UPDATE_GOLDEN=1 rewrites it.
    #[test]
    fn the_seen_hooks_file_is_the_hooks() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../nix/seen-hooks.conf");
        if std::env::var_os("DANEEL_UPDATE_GOLDEN").is_some() {
            std::fs::write(file, SEEN_HOOKS).expect("write");
        }
        let have = std::fs::read_to_string(file).unwrap_or_default();
        assert!(
            have == SEEN_HOOKS,
            "nix/seen-hooks.conf is not SEEN_HOOKS: DANEEL_UPDATE_GOLDEN=1 cargo test -p daneel-client\n{SEEN_HOOKS}"
        );
        assert_eq!(SEEN_HOOKS.lines().count(), 3);
    }

    /// The header's colours are the theme's.
    #[test]
    fn the_view_header_uses_the_theme() {
        use daneel_core::theme::{
            ACTIVE, ASKS, BRIGHT, DIM, DONE, ERROR, GROUND, HOST, HOST_TAG, UI, WORKING,
        };
        // ACTIVE: View only's blue (board 45)
        let mut want: Vec<String> = [
            ACTIVE, ASKS, BRIGHT, DIM, DONE, ERROR, GROUND, HOST, HOST_TAG, UI, WORKING,
        ]
        .iter()
        .map(|c| format!("{c:06x}"))
        .collect();
        // every `fg=#`, `bg=#` and `us=#`
        let mut colours: Vec<String> = VIEW_HEADER
            .split("=#")
            .skip(1)
            .map(|r| r.chars().take(6).collect())
            .collect();
        for v in [&mut want, &mut colours] {
            v.sort_unstable();
            v.dedup();
        }
        assert_eq!(colours, want);
    }
}
