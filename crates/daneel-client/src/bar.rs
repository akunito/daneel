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

/// A set-option that a hook runs fires no after-set-option (hooks run with CMDQ_STATE_NOHOOKS, measured on 3.8a), so the seen hook writes the
/// window's most urgent state again itself (bar.nix wclaudeSync, the same text: bar.nix `seen` holds them together). No word is the option
/// unset, never empty. Unloaded, the format it reads is unset: it writes nothing, or unsets a word a rollback kept.
macro_rules! wclaude_sync {
    () => {
        r##"if -F "#{!=:#{E:@daneel_tab_urgent},#{@daneel_wclaude}}" { if -F "#{E:@daneel_tab_urgent}" { set -wF @daneel_wclaude "#{E:@daneel_tab_urgent}" } { set -wu @daneel_wclaude } }"##
    };
}
/// Shown is seen (the owner's decision, 2026-12-22): a client shown a window of here sets the done of its active pane to idle (its agent's still: Panel release check F2), and nothing else.
/// Every pane on screen is shown (the owner's decision, 2026-12-27): in a window of several panes the done of each of them, tiled side by side;
/// in a zoomed one only the active pane's, the one on screen. A one-pane window is asked about its pane alone; a window of several loops over
/// its panes (`#{P:}` in the test, and run-shell -C sets each done pane by its id). Measured on 3.8a, a lab server with a client, 4000
/// switches between two one-pane windows in one source-file, best of 5, the server's instructions a switch: 292 thousand with the hook of
/// before, 326 thousand with this test (168 thousand without any); it grows with the panes, as the #{P:} test walks them on every switch
/// (wall time at load 10, the audit: 58 µs a switch between one-pane windows against 47 before, 99 µs between eight-pane ones against 35); the test that also asked whether the window is zoomed before the loop,
/// 343 to 376 thousand. run-shell -C's commands run before the sync that follows it in the hook (measured: the word is the next state at once).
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
            r##"[13]' 'if -F "#{?#{==:#{window_panes},1},#{==:#{@claude},done},#{m:*done*,#{P:#{@claude} }}}" { if -F "#{&&:#{!:#{@daneel_host}},#{&&:#{!:#{m:*daneel* view *,#{pane_start_command}}},"##,
            r##"#{L:#{?#{&&:#{==:#{client_session},#{session_name}},#{&&:#{!:#{client_control_mode}},#{m:*focused*,#{client_flags}}}},1,}}}}" { run-shell -C "#{P:#{?#{&&:#{==:#{@claude},done},#{&&:#{||:#{pane_active},#{!:#{window_zoomed_flag}}},#{!:#{m:*daneel* view *,#{pane_start_command}}}}},set -p -t #{pane_id} @claude idle ; ,}}" ; "##,
            wclaude_sync!(),
            r##" } }'"##,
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

/// `PID HELD SHOWS NAME` a client. HELD: this client's drag or any drop flash, this client's rename (a record of its own in DANEEL_RENAMES,
/// ` NAME@ID` or ` NAME^ID`: bar.nix `renames`), its session's away line.
/// SHOWS: a status line that is on (`status` is on, 2 to 13 or off; `e|>=|` reads on as 0) and has DANEEL_TOAST in it, as written (an option is
/// not expanded by `#{status-format[n]}`: measured on 3.7b and 3.8a).
pub const LISTING: &str = "#{client_pid} \
#{?#{||:#{&&:#{DND_L},#{==:#{DND_C},#{client_name}}},#{||:#{DND_E},#{||:#{m:* #{client_name}[@^]*,#{DANEEL_RENAMES}},#{@away}}}},1,0} \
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

/// Only the toasts, and the clients redrawn: what a toast's change needs, not all that `show` sets; and whether they were cut to fit
/// (`toasts_in`).
pub(crate) fn toast(config: &Config, toasts: &str) -> Option<(Vec<Client>, bool)> {
    let fits = toasts_in(toasts, TOAST_ROOM);
    let cut = matches!(fits, std::borrow::Cow::Owned(_));
    Some((frame(config, "DANEEL_TOAST", &fits, true, true)?, cut))
}

/// What `frame`'s other words leave of ARGV_MAX for the toasts (a test holds it to them).
const TOAST_ROOM: usize = {
    let words = [
        "set-environment",
        "-gh",
        "DANEEL_TOAST",
        ";",
        "list-clients",
        "-F",
        LISTING,
    ];
    // and the toasts' own NUL
    let (mut n, mut i) = (1, 0);
    while i < words.len() {
        n += words[i].len() + 1;
        i += 1;
    }
    ARGV_MAX - n
};

/// The toasts in at most `max` bytes: the last entry that does not fit whole cut with `…`, or left out when not even its text began.
fn toasts_in(toasts: &str, max: usize) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    const END: &str = "…␞";
    if toasts.len() <= max {
        return Cow::Borrowed(toasts);
    }
    let mut at = max.saturating_sub(END.len());
    while !toasts.is_char_boundary(at) {
        at -= 1;
    }
    let head = &toasts[..at];
    Cow::Owned(match (head.rfind('␞'), head.rfind('␟')) {
        (Some(r), Some(t)) if t > r => format!("{head}{END}"),
        (Some(r), _) => head[..r + '␞'.len_utf8()].to_owned(),
        _ => String::new(),
    })
}

/// Board 24's pulse (pulse.rs): the tabs it tints, every client redrawn.
pub(crate) fn pulse(config: &Config, pulses: &str) -> Option<Vec<Client>> {
    frame(config, "DANEEL_PULSE", pulses, false, true)
}

/// The panes whose state is in doubt (bar.nix `doubted`: their marks dim), every client redrawn, and the layout run by that redraw: it
/// leaves a doubted ask out of the plates the picture draws (@daneel_gasked). Alone in its list, outside `room`'s: the ended agents' panes,
/// a few bytes each (` %12`, ` host-b/PID-START/12`), so not bounded yet; a quiet rule that may name many bounds it to ARGV_MAX, as `toast` does its own.
pub(crate) fn doubt(config: &Config, doubted: &str) -> Option<Vec<Client>> {
    frame(config, "DANEEL_DOUBT", doubted, false, false)
}

/// Other machines' sessions (remote.rs): its commands, in lists under ARGV_MAX; then the layout where the records changed (with the bar on
/// only, as `show`'s), else every client drawn again where `redraw` says so (no hook fires on a variable). False where a list was refused.
pub(crate) fn remote(config: &Config, change: &crate::remote::Change, redraw_too: bool) -> bool {
    let mut commands = change.commands.clone();
    if change.layout {
        commands.push(
            [
                "if-shell",
                "-F",
                "#{@daneel_rows}",
                "run-shell -b \"#{@daneel_rows}\"",
            ]
            .map(str::to_owned)
            .to_vec(),
        );
    }
    for list in crate::remote::lists(&commands, ARGV_MAX) {
        let words: Vec<&str> = list.iter().map(String::as_str).collect();
        if local_tmux(config, &words, DEADLINE).is_none() {
            return false;
        }
    }
    if !change.layout
        && redraw_too
        && let Some(c) = clients(config)
    {
        return redraw(config, &c);
    }
    true
}

/// One variable set and the clients redrawn, those with a hosts line only (`toasts`) or all; `gate`: without the layout's run (DANEEL_FRAME).
fn frame(config: &Config, var: &str, value: &str, toasts: bool, gate: bool) -> Option<Vec<Client>> {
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
    if shown.is_empty() {
        return Some(clients);
    }
    let mut redraw = Vec::with_capacity(5 * shown.len() + 10);
    if gate {
        redraw.extend(["set-environment", "-gh", "DANEEL_FRAME", "1", ";"]);
    }
    for c in &shown {
        redraw.extend(["refresh-client", "-S", "-t", c.name.as_str(), ";"]);
    }
    if gate {
        redraw.extend([
            "run-shell",
            "-d",
            "0",
            "-C",
            "set-environment -gu DANEEL_FRAME",
        ]);
    } else {
        redraw.pop();
    }
    if local_tmux(config, &redraw, DEADLINE).is_none() {
        if gate {
            let _ = local_tmux(
                config,
                &["set-environment", "-gu", "DANEEL_FRAME"],
                DEADLINE,
            );
        }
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

/// And keys.prefix.next's key as `daneel keys apply` bound it, after 0x1f (display-message -p passes it as it is: measured on 3.8a), for the
/// toasts that name it.
pub(crate) const THEME: [&str; 3] = [
    "display-message",
    "-p",
    "#{@daneel_theme}\x1f#{@daneel_key_next_at}",
];

pub(crate) fn theme(config: &Config) -> &'static str {
    let said = local_tmux(config, &THEME, DEADLINE);
    theme_of(config, said.as_deref().map(|s| said_of(s).0))
}

/// THEME's answer: the theme, and the next key (empty: none, or a bar older than apply).
pub(crate) fn said_of(said: &str) -> (&str, &str) {
    let (theme, next) = said.split_once('\x1f').unwrap_or((said, ""));
    (theme, next.trim())
}

/// What tmux takes of one call from outside: the words after its own options (`-N -u -S PATH` do not count), each with its NUL, at most this
/// many bytes, for one command and for a list alike (client.c packs them into one message of at most 16384 bytes, less its 16-byte header and
/// the 4-byte argc). Measured on 3.8a in a lab, `set-environment -gh V` and n bytes: n = 16341 (16364 bytes of words) is set; 16342 to
/// 16357 exit 1 with "failed to send command", from 16358 "command too long", and nothing of it is set. A list of two such commands at 16364
/// bytes is set, at 16365 neither is: the whole list is refused and every old value stays. Bytes, not characters (5450 `␞`, 16350 bytes, is
/// refused). To the service a refusal is `show` returning None (stderr is not read): `bar.down` is logged, it tries again on every pass,
/// and the bar keeps its old line until DANEEL_UNTIL runs out, then says that daneel is not running.
pub(crate) const ARGV_MAX: usize = 16_364;
/// And at most this many words, whatever their bytes: 1001 are "command too long" in the client (measured on 3.8a, a list of 1003 and one
/// command of 1001). `show` sends a fixed number of them, held under it by a test.
pub(crate) const ARGV_WORDS: usize = 1_000;

/// What a list of words costs of `ARGV_MAX`.
pub(crate) fn cost(words: &[&str]) -> usize {
    words.iter().map(|w| w.len() + 1).sum()
}

/// The numbers `show` sets, written once per call.
struct Small {
    until: String,
    snooze: String,
    ctx_warn: String,
    away: String,
    cells: String,
    edge: String,
    dwell: String,
    flash: String,
    pw: String,
    ph: String,
    rows: String,
    cell_min: String,
}

impl Small {
    fn of(config: &Config, until: u64) -> Small {
        let b = &config.bar;
        Small {
            until: until.to_string(),
            snooze: config.snooze_minutes.to_string(),
            ctx_warn: b.ctx_warn.to_string(),
            away: b.away_show.to_string(),
            cells: b.drag_cells.to_string(),
            edge: b.drag_edge.to_string(),
            dwell: b.drag_dwell.to_string(),
            flash: b.drop_flash.to_string(),
            pw: b.panel_size.0.to_string(),
            ph: b.panel_size.1.to_string(),
            rows: b.rows_max.to_string(),
            cell_min: b.cell_min.to_string(),
        }
    }
}

const HOVER_STALE: &str = "#{&&:#{@daneel_hv_bind},#{!=:#{DANEEL_HOVER},#{DANEEL_HV_ON}}}";
const HOVER_RUN: &str =
    "run-shell -C \"#{?#{DANEEL_HOVER},#{@daneel_hv_bind},#{@daneel_hv_unbind}}\"";

fn flag(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

/// The one list `show` sends; without the toasts, those go alone (`toast`).
fn words<'a>(
    config: &'a Config,
    s: &'a Small,
    line: &'a str,
    bar: &'a Bar,
    toasts: Option<&'a str>,
    lang: &'a str,
) -> Vec<&'a str> {
    let one;
    let toast: &[&str] = match toasts {
        Some(t) => {
            one = ["set-environment", "-gh", "DANEEL_TOAST", t, ";"];
            &one
        }
        None => &[],
    };
    [
        &["set-environment", "-gh", "DANEEL_STATUS", line, ";"][..],
        &["set-environment", "-gh", "DANEEL_COUNTS", &bar.counts, ";"],
        &["set-environment", "-gh", "DANEEL_HOSTS", &bar.hosts, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_SELF",
            config.self_name.as_deref().unwrap_or_default(),
            ";",
        ],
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
        &["set-environment", "-gh", "DANEEL_UNTIL", &s.until, ";"],
        // What the tab menu says (snooze.minutes); the bar falls back to nix/settings-defaults.json until it is there.
        &["set-environment", "-gh", "DANEEL_SNOOZE_M", &s.snooze, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_CTX_SHOW",
            flag(config.bar.ctx_show),
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_CTX_WARN",
            &s.ctx_warn,
            ";",
        ],
        &["set-environment", "-gh", "DANEEL_AWAY_S", &s.away, ";"],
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
        &[
            "set-environment",
            "-gh",
            "DANEEL_HOVER",
            flag(config.bar.hover),
            ";",
        ],
        // bar.hover changed: the hover's binds or their undo (nix/tmux/hover.nix, which keeps DANEEL_HV_ON). A configuration without them runs
        // nothing; run-shell -C only where they differ.
        &["if-shell", "-F", HOVER_STALE, HOVER_RUN, ";"],
        &["set-environment", "-gh", "DANEEL_DRAG_CELLS", &s.cells, ";"],
        &["set-environment", "-gh", "DANEEL_DRAG_EDGE", &s.edge, ";"],
        &["set-environment", "-gh", "DANEEL_DRAG_DWELL", &s.dwell, ";"],
        &["set-environment", "-gh", "DANEEL_DROP_FLASH", &s.flash, ";"],
        &["set-environment", "-gh", "DANEEL_PANEL_W", &s.pw, ";"],
        &["set-environment", "-gh", "DANEEL_PANEL_H", &s.ph, ";"],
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
        &["set-environment", "-gh", "DANEEL_ROWS_MAX", &s.rows, ";"],
        &[
            "set-environment",
            "-gh",
            "DANEEL_BAR_GROUPS",
            config.bar.groups,
            ";",
        ],
        &[
            "set-environment",
            "-gh",
            "DANEEL_CELL_MIN",
            &s.cell_min,
            ";",
        ],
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
        &["set-environment", "-gh", "DANEEL_LANG", lang, ";"],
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
        toast,
        // a toast frame's gate, left set by a service that ended between its two calls: this frame runs the layout
        &["set-environment", "-gu", "DANEEL_FRAME", ";"],
        // before the clients, so that it is the first line, with or without them
        &THEME,
        &[";", "list-clients", "-F", LISTING],
    ]
    .concat()
}

fn until_now() -> Option<u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    Some((now + VALID).as_secs())
}

/// The bytes of `ARGV_MAX` that the bar's own values may take together (DANEEL_STATUS, _COUNTS, _HOSTS, _ALIASES and _SNOOZED, without their
/// NULs): what the rest of `show`'s list leaves, without the toasts. The same for as long as the service runs (DANEEL_UNTIL has 10 digits
/// until 2286, DANEEL_LANG 2 letters).
pub(crate) fn room(config: &Config) -> usize {
    let s = Small::of(config, until_now().unwrap_or(9_999_999_999));
    let none = Bar::default();
    // every language's code has two letters (a test holds them): no need to ask tmux which it is
    ARGV_MAX.saturating_sub(cost(&words(config, &s, "", &none, None, "en")))
}

/// And the theme the bar is in, as `theme`, and whether the toasts went too: when they do not fit beside the rest (`status::fit` leaves
/// them no room of their own), the caller sends them alone; `next_at` becomes `@daneel_key_next_at`.
pub(crate) fn show(
    config: &Config,
    line: &str,
    bar: &Bar,
    toasts: &str,
    next_at: &mut String,
) -> Option<(Vec<Client>, &'static str, bool)> {
    let s = Small::of(config, until_now()?);
    let lang = crate::lang::service(config).code();
    let mut list = words(config, &s, line, bar, Some(toasts), lang);
    let toasted = cost(&list) <= ARGV_MAX;
    if !toasted {
        list = words(config, &s, line, bar, None, lang);
    }
    let said = local_tmux(config, &list, DEADLINE)?;
    let (theme, clients) = said.split_once('\n').unwrap_or((&said, ""));
    let (theme, next) = said_of(theme);
    if next != next_at.as_str() {
        next_at.clear();
        next_at.push_str(next);
    }
    let (theme, clients) = (theme_of(config, Some(theme)), clients_of(clients));
    redraw(config, &clients).then_some((clients, theme, toasted))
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
    use crate::status::{self, BOLD, Cut};
    use daneel_core::state::Counts;
    use std::fmt::Write as _;

    fn config() -> Config {
        daneel_core::config::from_value(daneel_json::parse("{}").expect("JSON")).expect("config")
    }

    /// Counts with every number up and in bold: the most bytes `status::fit` keeps for them.
    fn counts(bold: bool) -> String {
        let c = Counts {
            blocked: 1,
            error: 2,
            done: 3,
            working: 4,
            idle: 0,
        };
        status::counts(c, true, [bold; 4])
    }

    /// A bar whose values take `size` bytes with the counts' bold: `hosts` bytes of chips, aliases, then snoozes of 9 bytes and the line's
    /// rest.
    fn sized(size: usize, hosts: usize) -> (String, Bar) {
        let mut b = Bar {
            counts: counts(false),
            hosts: "h".repeat(hosts),
            aliases: "␞host-a␟desk␞host-b␟lap␞".to_owned(),
            snoozed: " ".to_owned(),
            ..Bar::default()
        };
        let mut line = "! 1 asks".to_owned();
        let base = line.len() + b.counts.len() + BOLD + b.hosts.len() + b.aliases.len() + 1;
        let mut i = 0;
        while base + b.snoozed.len() - 1 + 9 <= size {
            let _ = write!(b.snoozed, "%{i:07} ");
            i += 1;
        }
        let rest = size - (base + b.snoozed.len() - 1);
        line.push_str(&"x".repeat(rest));
        line.push('\n');
        (line, b)
    }

    /// What `show` would send of it: the counts in bold, as they may be after the fit.
    fn sent(config: &Config, line: &str, b: &Bar) -> usize {
        let s = Small::of(config, 9_999_999_999);
        let mut b2 = Bar {
            counts: counts(true),
            hosts: b.hosts.clone(),
            aliases: b.aliases.clone(),
            snoozed: b.snoozed.clone(),
            ..Bar::default()
        };
        b2.cut = b.cut;
        cost(&words(config, &s, line.trim_end(), &b2, None, "en"))
    }

    /// tmux takes `show`'s list up to ARGV_MAX bytes and refuses all of it past that (measured there): values that take the room to the byte
    /// go whole and fill the list to the byte; one byte more and the first cut is made, the list under the limit again.
    #[test]
    fn the_list_fits_tmux_to_the_byte() {
        let config = config();
        let room = room(&config);
        assert!((14_000..16_000).contains(&room), "{room}");
        let lean = |max: usize| ("l".repeat(max.min(2_000)), 0);
        let (mut line, mut b) = sized(room, 9_000);
        let before = (line.clone(), b.snoozed.clone());
        status::fit(room, &mut line, &mut b, lean);
        assert_eq!(b.cut, Cut::default());
        assert_eq!((line.clone(), b.snoozed.clone()), before);
        assert_eq!(sent(&config, &line, &b), ARGV_MAX);
        let s = Small::of(&config, 9_999_999_999);
        let n = words(&config, &s, "", &b, Some(""), "en").len();
        assert!(n <= ARGV_WORDS, "{n} words");
        // what `room` takes for DANEEL_LANG
        for l in daneel_i18n::Lang::ALL {
            assert_eq!(l.code().len(), 2, "{l:?}");
        }
        // one byte over: the chips' words go first, the rest is whole
        let (mut line, mut b) = sized(room + 1, 9_000);
        assert_eq!(sent(&config, &line, &b), ARGV_MAX + 1);
        status::fit(room, &mut line, &mut b, lean);
        assert_eq!(
            b.cut,
            Cut {
                lean: true,
                ..Cut::default()
            }
        );
        assert!(sent(&config, &line, &b) <= ARGV_MAX);
        assert!(b.hosts.starts_with('l') && b.snoozed.len() > 1_000);
    }

    /// Past the room, what a person loses least goes first: the plain line down to what a client shows of it, the chips' words, the aliases
    /// and the snoozes from the last, the chips from the last (`+N`), the rest of the plain line (`…`).
    #[test]
    fn cuts_go_in_order_of_what_a_person_loses_least() {
        // chips that cost as much short as wide, so that every step is reached; 60 of 100 bytes, ` +N` after those that fit
        let lean = |max: usize| {
            let n = if max >= 6_000 {
                60
            } else {
                max.saturating_sub(3) / 100
            };
            let more = if n < 60 { " +N" } else { "" };
            ("c".repeat(n * 100) + more, 60 - n)
        };
        let size = |line: &String, b: &Bar| {
            line.trim_end().len()
                + b.counts.len()
                + BOLD
                + b.hosts.len()
                + b.aliases.len()
                + b.snoozed.len()
        };
        let mut aliases = "␞host-a␟desk␞".to_owned();
        aliases.push_str(&"host-c␟a-long-alias␞".repeat(10));
        let mut snoozed = " ".to_owned();
        for i in 0..400 {
            let _ = write!(snoozed, "%{i:07} ");
        }
        let whole = Bar {
            counts: counts(false),
            hosts: "w".repeat(6_000),
            aliases,
            snoozed,
            ..Bar::default()
        };
        let all = size(&format!("{}\n", "s".repeat(1_000)), &whole);
        let step = |over: usize| {
            let mut line = format!("{}\n", "s".repeat(1_000));
            let mut b = Bar {
                counts: whole.counts.clone(),
                hosts: whole.hosts.clone(),
                aliases: whole.aliases.clone(),
                snoozed: whole.snoozed.clone(),
                ..Bar::default()
            };
            status::fit(all - over, &mut line, &mut b, lean);
            assert!(size(&line, &b) <= all - over, "{over}");
            (line, b)
        };
        assert_eq!(step(0).1.cut, Cut::default());
        // the plain line first, as far as 512 bytes, and says so
        let (line, b) = step(300);
        assert_eq!(
            b.cut,
            Cut {
                status: true,
                ..Cut::default()
            }
        );
        assert!(line.len() == 700 && line.ends_with('…'), "{}", line.len());
        // then the chips' words, then the aliases from the last
        let (line, b) = step(600);
        assert_eq!(
            b.cut,
            Cut {
                status: true,
                lean: true,
                aliases: 5,
                ..Cut::default()
            }
        );
        assert_eq!(line.len(), 512);
        assert!(
            b.aliases.starts_with("␞host-a␟desk␞host-c"),
            "{}",
            b.aliases
        );
        // the snoozes only when no alias is left, from the last: the first stay
        let (_, b) = step(1_000);
        assert_eq!((b.cut.aliases, b.cut.snoozed, b.cut.hosts), (11, 29, 0));
        assert_eq!(b.aliases, "␞");
        assert!(b.snoozed.starts_with(" %0000000 %0000001 ") && b.snoozed.ends_with("%0000370 "));
        // then the chips from the last, said after the others
        let (line, b) = step(488 + 256 + 3_600 + 1_000);
        assert_eq!((b.cut.snoozed, b.cut.hosts), (400, 11));
        assert!(b.hosts.ends_with(" +N") && b.snoozed == " " && line.len() == 512);
        // and last the rest of the plain line
        let (line, b) = step(488 + 256 + 3_600 + 6_000 + 200);
        assert_eq!((b.cut.hosts, b.hosts.as_str()), (60, " +N"));
        assert!(
            line.len() <= 512 - 200 + 3 && line.ends_with('…'),
            "{}",
            line.len()
        );
    }

    /// The measurement behind ARGV_MAX, on the installed tmux, and `show` on it: a list one byte over is refused whole and the old values
    /// stay; a bar that would be refused so (a full hosts line, 150 snoozes of another machine) arrives once fitted, and toasts that do not
    /// fit beside it are said to go alone.
    #[test]
    fn a_list_tmux_would_refuse_arrives_fitted() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("cmdb");
        let get = |v: &str| {
            // -u: without a UTF-8 locale (the gate's) tmux writes each character that is not ASCII as `_` (measured on 3.8a)
            t.ok(&["-u", "display-message", "-p", &format!("#{{{v}}}")])
        };
        let set = |words: &[&str]| t.tmux(words).status.success();
        for (n, taken) in [(ARGV_MAX - 23, true), (ARGV_MAX - 22, false)] {
            let v = "x".repeat(n);
            let words = ["set-environment", "-gh", "V", &v];
            assert_eq!(cost(&words), if taken { ARGV_MAX } else { ARGV_MAX + 1 });
            assert_eq!(set(&words), taken, "{n}");
        }
        // two commands: the list counts as a whole
        let two = |a: &str, b: &str| {
            let words = [
                "set-environment",
                "-gh",
                "A",
                a,
                ";",
                "set-environment",
                "-gh",
                "B",
                b,
            ];
            (cost(&words), set(&words))
        };
        assert!(two("old", "old").1);
        let (a, b) = ("y".repeat(8_158), "y".repeat(8_159));
        assert_eq!(two(&a, &b), (ARGV_MAX + 1, false), "one byte over");
        assert_eq!(
            (get("A"), get("B")),
            ("old".to_owned(), "old".to_owned()),
            "the whole list refused"
        );
        assert_eq!(two(&a, &a), (ARGV_MAX, true));
        assert_eq!(get("B"), a);

        let mut config = config();
        config.tmux_socket = Some(t.sock().to_owned());
        // the hosts line as long as the old cap let it be, and 150 snoozes of another machine
        let mut b = Bar {
            counts: counts(false),
            hosts: "#[fg=#cdd6f4]".repeat(12_000 / 13),
            aliases: "␞host-b␟lap top␞".to_owned(),
            snoozed: " ".to_owned(),
            ..Bar::default()
        };
        for i in 0..150 {
            let _ = write!(b.snoozed, "host-b/123456-1700000000/{i} ");
        }
        let mut line = "! 3 asks · ⧗2 working\n".to_owned();
        assert!(
            show(&config, line.trim_end(), &b, "", &mut String::new()).is_none(),
            "refused as it is"
        );
        let snoozed = b.snoozed.clone();
        status::fit(room(&config), &mut line, &mut b, |max| {
            ("#[fg=#cdd6f4]h ".repeat(200).chars().take(max).collect(), 0)
        });
        assert!(b.cut.lean && b.cut.snoozed == 0, "{:?}", b.cut);
        let toast = format!("␞1␟{}␞", "t".repeat(16_000));
        let (_, _, toasted) =
            show(&config, line.trim_end(), &b, &toast, &mut String::new()).expect("arrives");
        assert!(!toasted, "the toasts go alone");
        assert_eq!(get("DANEEL_SNOOZED"), snoozed);
        assert_eq!(get("DANEEL_HOSTS"), b.hosts);
        assert_eq!(get("DANEEL_TOAST"), "");
        let (_, _, toasted) = show(
            &config,
            line.trim_end(),
            &b,
            "␞1␟saved␞",
            &mut String::new(),
        )
        .expect("arrives");
        assert!(toasted);
        assert_eq!(get("DANEEL_TOAST"), "␞1␟saved␞");
    }

    /// The toasts sent alone fit tmux's list too: cut at the end with `…`, each entry still closed, the rest whole.
    #[test]
    fn toasts_alone_fit_the_list() {
        let words = |v: &str| {
            cost(&[
                "set-environment",
                "-gh",
                "DANEEL_TOAST",
                v,
                ";",
                "list-clients",
                "-F",
                LISTING,
            ])
        };
        assert_eq!(words(""), ARGV_MAX - TOAST_ROOM);
        let entry = |pid: u32, n: usize| format!("{pid}␟{}␞", "t".repeat(n));
        let mut many = "␞".to_owned();
        for pid in 0..200 {
            many.push_str(&entry(pid, 100));
        }
        assert!(words(&many) > ARGV_MAX);
        let fit = toasts_in(&many, TOAST_ROOM);
        assert!(words(&fit) <= ARGV_MAX, "{}", fit.len());
        assert!(fit.ends_with("…␞") && many.starts_with(fit.trim_end_matches("…␞")));
        // what fits is left as it is
        let few = format!("␞{}{}", entry(1, 10), entry(2, 10));
        assert_eq!(toasts_in(&few, TOAST_ROOM), few);
        // cut inside an entry's text: that one ends in …; inside its pid: left out
        assert_eq!(
            toasts_in(&few, few.len() - 2),
            format!("␞{}2␟ttttt…␞", entry(1, 10))
        );
        assert_eq!(
            toasts_in(&few, 3 + entry(1, 10).len() + 7),
            format!("␞{}", entry(1, 10))
        );
        assert_eq!(toasts_in(&few, 2), "");
    }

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
