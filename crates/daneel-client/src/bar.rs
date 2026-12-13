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

/// A line of the bar with every host, and on the right this one and the time (bar.clock: unless the service pushed DANEEL_CLOCK=0).
pub const HOSTS: &str = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_HOSTS},#[fg=#949dad]daneel is not running#[default]}#[align=right]#[fg=#949dad]#{DANEEL_SELF}#{?#{==:#{DANEEL_CLOCK},0},,  %H:%M} ";

/// How long a line may be shown, and how often it is renewed.
const VALID: Duration = Duration::from_secs(30);
pub(crate) const RENEW: Duration = Duration::from_secs(10);

const DEADLINE: Duration = Duration::from_secs(1);

/// All that is shown, at once, always, and every bar drawn again: a server that has only just started has neither, and a bar drawn while the line was out of
/// date says so until it is drawn again. Not with `run-shell -C '#{L:refresh-client …}'`, which needs no list: on 3.7b each one leaves 0.7 KB in the server.
pub(crate) fn show(config: &Config, line: &str, bar: &Bar) -> bool {
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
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
    let clients = [
        &["set-environment", "-gh", "DANEEL_STATUS", line, ";"][..],
        &["set-environment", "-gh", "DANEEL_COUNTS", &bar.counts, ";"],
        &["set-environment", "-gh", "DANEEL_HOSTS", &bar.hosts, ";"],
        &["set-environment", "-gh", "DANEEL_SELF", own, ";"],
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
            "DANEEL_MOTION",
            config.bar.motion.word(),
            ";",
        ],
        // bar.rows_max: line 0's #() runs the layout at the next status-interval anyway; this runs it now, when the one there is for another value.
        // A configuration without @daneel_rows (older) runs nothing. Measured on 3.7b and 3.8a: runs when they differ, not when equal or without it.
        &[
            "if-shell",
            "-F",
            "#{&&:#{@daneel_rows},#{!=:#{@daneel_rows_at},#{DANEEL_ROWS_MAX}}}",
            "run-shell -b \"#{@daneel_rows}\"",
            ";",
        ],
        &["list-clients", "-F", "#{client_name}"],
    ]
    .concat();
    let Some(clients) = local_tmux(config, &clients, DEADLINE) else {
        return false;
    };
    let mut redraw = Vec::new();
    for c in clients.lines() {
        redraw.extend(["refresh-client", "-S", "-t", c, ";"]);
    }
    redraw.pop();
    // A client that has left since is an error, and the ones after it are not drawn: the caller tries again.
    redraw.is_empty() || local_tmux(config, &redraw, DEADLINE).is_some()
}
