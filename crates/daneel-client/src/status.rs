//! The line for a tmux status bar. tmux expands what a `#()` prints once more, and the hosts line itself again (#{E:DANEEL_HOSTS}: a `#(…)`
//! there runs, a `%` goes through strftime), so the line is built only from numbers, fixed marks, host names (letters, digits and dashes)
//! and labels with any `#` and `%` doubled: nothing a host says ever gets into it, error messages included.
//! Colours here are the running theme's, which for what is drawn on the bar is the bar's own (lib.rs `install_bar_theme`), so the pushed parts and the bar agree.

use crate::Stale;
use daneel_core::state::Counts;
use daneel_core::theme;
use daneel_core::{Code, Error};
use std::fmt::Write;
use std::time::Duration;

/// When the line cannot be known. Not blank: that is only ever a service saying that nothing waits.
pub const UNKNOWN: &str = "daneel ?\n";

pub(crate) struct HostStatus<'a> {
    pub host: &'a str,
    /// What its chip shows: hosts.<n>.alias, or the name.
    pub label: &'a str,
    /// `None` while nothing is known that still holds.
    pub counts: Option<Counts>,
    /// Panes whose data did not make sense.
    pub rejected: usize,
    /// Panes in its answer, agent or not: `Counts` skips the ones without an agent state, and a host with shells is not "nothing open".
    pub panes: usize,
    pub error: Option<&'a Error>,
    /// How old the last good answer is.
    pub age: Option<Duration>,
    pub stale: Stale,
    /// Since when it is down (unix seconds): from the second poll it missed (board 24), so one lost answer shows nothing.
    pub down: Option<i64>,
    /// Seconds east of UTC, for `since HH:MM`.
    pub utc: i64,
    /// ui.motion full and reduced: the unix time, for board 24's `◐ m:ss` (in steps of 5 s: the 1 Hz tick fell back to 0.2 Hz with the
    /// frame cost, coordinator (c)); off: `None`, `◐ since HH:MM`.
    pub tick: Option<i64>,
    /// Back from being down within the last 300 ms, in ui.motion full: the chip tinted green (board 24).
    pub back: bool,
    /// Unix seconds: its machine is off the network since then; its chip says that in place of the retrying.
    pub asleep: Option<i64>,
    /// The plan's limits as its chip draws them (limits::chip), after the host's own chip in its wide form; None: not known, no chip.
    pub limits: Option<&'a str>,
}

/// `!2 ✗1 ✓1 ⧗2 host-b ◐5m`: what waits for the user over all hosts, the most urgent first, then each host that does not answer. Blank: all is well.
pub(crate) fn line(hosts: &[HostStatus]) -> String {
    let mut total = Counts::default();
    let mut marks = String::new();
    for h in hosts {
        match (h.error, h.counts) {
            (Some(e), _) => {
                let _ = write!(marks, " {} ", h.host);
                match h.age {
                    // Waiting does not help here.
                    _ if e.needs_person() => marks.push('⚠'),
                    _ if h.asleep.is_some() => marks.push('·'),
                    // Coarse: the bar is drawn again whenever the line changes.
                    Some(a) => {
                        let s = a.as_secs();
                        let _ = match s {
                            0..60 => write!(marks, "{}", theme::glyph("◐")),
                            // ◐ while it is tried again and what it said is recent; off after that: `·` (board Legend, as the hosts line)
                            _ if a >= h.stale.after => match s {
                                0..3600 => write!(marks, "·{}m", s / 60),
                                3600..86_400 => write!(marks, "·{}h", s / 3600),
                                _ => write!(marks, "·{}d", s / 86_400),
                            },
                            60..3600 => write!(marks, "{}{}m", theme::glyph("◐"), s / 60),
                            3600..86_400 => write!(marks, "{}{}h", theme::glyph("◐"), s / 3600),
                            _ => write!(marks, "{}{}d", theme::glyph("◐"), s / 86_400),
                        };
                    }
                    None => marks.push_str(theme::glyph("◐")),
                }
            }
            (None, Some(c)) => {
                total.add(c);
                if h.rejected > 0 {
                    let _ = write!(marks, " {} ?{}", h.host, h.rejected);
                }
            }
            (None, None) => {
                let _ = write!(marks, " {} …", h.host);
            }
        }
    }
    let mut out = String::new();
    for (mark, n) in [
        ('!', total.blocked),
        (theme::glyph_char('✗'), total.error),
        (theme::glyph_char('✓'), total.done),
        (theme::glyph_char('⧗'), total.working),
    ] {
        if n > 0 {
            let _ = write!(out, " {mark}{n}");
        }
    }
    out.push_str(&marks);
    let mut out = out.trim_start().to_owned();
    out.push('\n');
    out
}

/// The two parts of the bar as docs/img/main.png has it, in tmux's own markup.
#[derive(PartialEq, Default)]
pub(crate) struct Bar {
    /// `COUNTS_WIDTH` columns, so that what comes after it never moves; with `bar.counts_fixed` false, as wide as its text.
    pub counts: String,
    pub hosts: String,
    /// The asks that are snoozed, for the tabs to show ◷: ` %5 host-b/PID-START/7 `, this machine's by pane id, another's as a tab's
    /// `@daneel_target` names it; blanks around each, for `#{m:* KEY *,…}`; empty when there is none (the bar tests it first).
    pub snoozed: String,
    /// What the counts are: asks, errors, done, working (the order they are drawn in), for what has gone up (board 24).
    pub total: [usize; 4],
    /// A chip says `◐ m:ss` (`ticks`): the service wakes at its next step.
    pub ticking: bool,
    /// hosts.<n>.alias for the view tabs (DANEEL_ALIASES), filled in by the service.
    pub aliases: String,
    /// What `fit` cut of it.
    pub cut: Cut,
}

/// Columns of the counts: the two ends of the pill, and `INNER` between them.
pub const COUNTS_WIDTH: usize = INNER + 2;
/// `!1 ✗1 ✓1 ⧗3` takes 11: there is room for two numbers of two digits.
const INNER: usize = 13;

fn asks_mark() -> (char, u32) {
    ('!', theme::asks())
}
fn rest_marks() -> [(char, u32); 3] {
    [
        (theme::glyph_char('✗'), theme::error()),
        (theme::glyph_char('✓'), theme::done()),
        (theme::glyph_char('⧗'), theme::working()),
    ]
}

/// Ink on paper.
fn ink(fg: u32, bg: u32) -> String {
    format!("#[fg=#{fg:06x},bg=#{bg:06x}]")
}

/// Ink only: inside a chip the paper is the one its head set, and every `bg=` more is bytes on a line that has a limit (the hosts line).
fn fg(color: u32) -> String {
    format!("#[fg=#{color:06x}]")
}

/// What asks for somebody differs in shape and lightness, not in hue alone: a filled plate.
fn plate(paper: u32) -> String {
    let (mark, color) = asks_mark();
    let (on, off) = (ink(theme::ground(), color), ink(theme::text(), paper));
    format!("{on}#[bold]{mark}#[nobold]{off}")
}

#[cfg(test)]
pub(crate) fn bar(hosts: &[HostStatus], own: Option<&str>, fixed: bool) -> Bar {
    bar_marked(hosts, own, fixed, 0)
}

/// `orders`: how many of the inbox's wait, marked on this machine's chip.
pub(crate) fn bar_marked(
    hosts: &[HostStatus],
    own: Option<&str>,
    fixed: bool,
    orders: usize,
) -> Bar {
    bar_of(hosts, own, fixed, orders, false, usize::MAX).0
}

/// The chips as name and glyph at every width (the pill has the counts), for `fit`: at most `max` bytes, the chips that do not fit left out
/// from the last and counted after the others (`+N`); and how many were.
pub(crate) fn lean(
    hosts: &[HostStatus],
    own: Option<&str>,
    orders: usize,
    max: usize,
) -> (String, usize) {
    let (b, dropped) = bar_of(hosts, own, true, orders, true, max);
    (b.hosts, dropped)
}

/// How urgent a host's chip is, for which to leave out first: 0 calm, 1 working, 2 done, 3 erred, 4 asking.
fn urgency(h: &HostStatus) -> u8 {
    let c = h.counts.unwrap_or_default();
    if c.blocked > 0 {
        4
    } else if h.error.is_some() || c.error > 0 {
        3
    } else if c.done > 0 {
        2
    } else {
        u8::from(c.working > 0)
    }
}

/// What the `+N` after the chips that fit takes at most, with the line's end.
const MORE: usize = 32;

fn bar_of(
    hosts: &[HostStatus],
    own: Option<&str>,
    fixed: bool,
    orders: usize,
    lean: bool,
    max: usize,
) -> (Bar, usize) {
    let mut total = Counts::default();
    // each chip's bytes and how urgent its host is, for leaving some out (only where there is a limit)
    let mut spans: Vec<(usize, usize, u8)> = Vec::new();
    let mut chips = format!(
        "{}{}",
        ink(theme::dim(), theme::status()),
        daneel_i18n::palette::KIND_HOSTS.get()
    );
    // columns the wide chips take (80 and more) and what a calm one adds from ROOMY: where the offer below has to fit beside them
    for (i, h) in hosts.iter().enumerate() {
        if let (Some(c), true) = (
            h.counts,
            h.error.is_none() || (h.stale.counts && is_stale(h)),
        ) {
            total.add(c);
        }
        let mark = chips.len();
        chips.push_str(&ink(theme::text(), theme::status()));
        // Board 27: a click on a chip is for its host (bar.nix: left, its panel; right, its menu). A range's name has room for a few
        // bytes, so the host's place in the bar (`daneel menu host @N`); written before the blank, as the counts' (tmux 3.7b's border
        // between two ranges is one cell late).
        let here = own == Some(h.host);
        let (head, label) = head(h, i + 1);
        let mut one = label.clone();
        let mut calm = String::new();
        chip(&mut one, h, here, &mut calm);
        // board 48: under 80 columns a chip is the name and a glyph (the counts are in the pill). One branch per client, as the hidden one,
        // and around the part that differs only: the head is the same (the line has a limit). The commas and braces of each variant are
        // written #, and #} for it, and the hidden branch holds it without more of them.
        let mut short = label;
        short_chip(&mut short, h);
        if here && orders > 0 {
            for chip in [&mut one, &mut short] {
                let _ = write!(chip, "{}{}{orders} ", fg(theme::ui()), theme::glyph("✉"));
            }
        }
        // board 43: a calm host says so where there is room for the words (ROOMY columns): one more branch in the wide one
        // the plan's limits last, in the wide chip only: under 80 columns the name and a glyph (board 48)
        let lim = h.limits.unwrap_or_default();
        let wide = if lean {
            escaped(&short)
        } else if calm.is_empty() && lim.is_empty() {
            escaped(&one)
        } else if calm.is_empty() {
            escaped(&format!("{one}{lim}"))
        } else {
            format!(
                "#{{?#{{e|>=|:#{{client_width}},{ROOMY}}},{},{}}}",
                escaped(&format!("{one}{calm}{lim}")),
                escaped(&format!("{one}{lim}"))
            )
        };
        let tail = format!(
            "#{{?#{{e|<|:#{{client_width}},{NARROW}}},{},{wide}}}#[norange]",
            escaped(&short)
        );
        if here {
            chips.push_str(&head);
            chips.push_str(&tail);
        } else {
            // board 27's Hide from bar, per client (own::hide's records; the hosts line is #{E:DANEEL_HOSTS}, so this is evaluated for
            // each client): the chip is a branch, where , and } are written #, and #} in what is not a conditional (measured on 3.7b and
            // 3.8a: a bare comma in the last part empties the whole branch; the nested conditional is skipped as a unit)
            let _ = write!(
                chips,
                "#{{?#{{m:*␞{} {}␞*,#{{DANEEL_HIDDEN}}}},,{}{tail}}}",
                crate::client_key!(),
                h.host,
                escaped(&head),
            );
        }
        if max != usize::MAX {
            spans.push((mark, chips.len(), urgency(h)));
        }
    }
    let mut dropped = 0;
    if chips.len() + MORE > max {
        // what a person loses least first: calm chips, then working, done, erred, asking last; within a state from the last; this machine's
        // chip never before another (it alone carries the ✉ of orders: audit, a calm own chip went first among 60 calm hosts)
        let own_at = hosts.iter().position(|h| own == Some(h.host));
        let mut order: Vec<usize> = (0..spans.len()).collect();
        order.sort_by_key(|&i| (Some(i) == own_at, spans[i].2, std::cmp::Reverse(i)));
        let mut gone = vec![false; spans.len()];
        let (mut size, mut worst) = (chips.len(), 0);
        for i in order {
            if size + MORE <= max {
                break;
            }
            size -= spans[i].1 - spans[i].0;
            gone[i] = true;
            dropped += 1;
            worst = worst.max(spans[i].2);
        }
        let mut kept = String::with_capacity(size + MORE);
        kept.push_str(&chips[..spans.first().map_or(chips.len(), |s| s.0)]);
        for (&(a, b, _), gone) in spans.iter().zip(&gone) {
            if !gone {
                kept.push_str(&chips[a..b]);
            }
        }
        // in the colour of the most urgent it hides, as the tabs' ▲N and ▼N (bar.nix markColour)
        let colour = [
            theme::dim(),
            theme::working(),
            theme::done(),
            theme::error(),
            theme::asks(),
        ][usize::from(worst)];
        let _ = write!(kept, "{} +{dropped}", fg(colour));
        chips = kept;
    }
    chips.push_str("#[default]");
    let bar = Bar {
        counts: counts(total, fixed, [false; 4]),
        hosts: chips,
        snoozed: String::new(),
        total: [total.blocked, total.error, total.done, total.working],
        ticking: hosts.iter().any(ticks),
        aliases: String::new(),
        cut: Cut::default(),
    };
    (bar, dropped)
}

/// What `fit` cut, for the log: the plain line, the chips' words, and how many aliases, snoozes and chips.
#[derive(PartialEq, Eq, Clone, Copy, Default, Debug)]
pub(crate) struct Cut {
    pub status: bool,
    pub lean: bool,
    pub aliases: usize,
    pub snoozed: usize,
    pub hosts: usize,
}

impl Cut {
    pub(crate) fn any(self) -> bool {
        self != Cut::default()
    }

    /// For `doctor` and `ls` (the service's `budget` answer): `SNOOZED ALIASES HOSTS LEAN STATUS`, numbers and 0 or 1.
    pub(crate) fn to_wire(self) -> String {
        format!(
            "{} {} {} {} {}\n",
            self.snoozed,
            self.aliases,
            self.hosts,
            u8::from(self.lean),
            u8::from(self.status)
        )
    }

    pub(crate) fn from_wire(said: &str) -> Option<Cut> {
        let mut w = said.strip_suffix('\n')?.split(' ');
        let mut n = || w.next()?.parse::<usize>().ok();
        let (snoozed, aliases, hosts, lean, status) = (n()?, n()?, n()?, n()?, n()?);
        let flag = |v: usize| (v <= 1).then_some(v == 1);
        let cut = Cut {
            snoozed,
            aliases,
            hosts,
            lean: flag(lean)?,
            status: flag(status)?,
        };
        w.next().is_none().then_some(cut)
    }

    /// `bar_budget` of `doctor --json` and `ls --json`: null where no service said it.
    pub(crate) fn json(cut: Option<Cut>) -> daneel_json::Value {
        use daneel_json::Value;
        let Some(c) = cut else {
            return Value::Null;
        };
        let n = |n: usize| Value::Int(i64::try_from(n).unwrap_or(i64::MAX));
        Value::object([
            ("over", Value::Bool(c.any())),
            ("snoozed", n(c.snoozed)),
            ("aliases", n(c.aliases)),
            ("hosts", n(c.hosts)),
            ("lean", Value::Bool(c.lean)),
            ("status", Value::Bool(c.status)),
        ])
    }

    /// `doctor`'s line, when anything was cut.
    pub(crate) fn line(self) -> Option<String> {
        if !self.any() {
            return None;
        }
        let mut dropped = Vec::new();
        for (n, one, many) in [
            (self.snoozed, "snooze", "snoozes"),
            (self.aliases, "alias", "aliases"),
            (self.hosts, "machine's chip", "machines' chips"),
        ] {
            if n > 0 {
                dropped.push(format!("{n} {}", if n == 1 { one } else { many }));
            }
        }
        let mut less = Vec::new();
        if self.lean {
            less.push("the chips without their words");
        }
        if self.status {
            less.push("the plain line cut");
        }
        let mut out = String::from("warn  budget: ");
        if !dropped.is_empty() {
            out.push_str(&dropped.join(", "));
            out.push_str(" not sent");
            if !less.is_empty() {
                out.push_str("; ");
            }
        }
        out.push_str(&less.join(", "));
        out.push_str(" (the bar's list for tmux is over 16,364 bytes)");
        Some(out)
    }
}

/// What board 24's count that goes up adds to the counts at most, drawn after `fit`.
pub(crate) const BOLD: usize = 4 * "#[bold]#[nobold]".len();

/// Of the plain line this much is kept before anything else is cut: tmux shows it at most half as wide as a client (`bar::FORMAT`), and 512
/// bytes are 170 columns of 3-byte marks (estimated: no client that wide was measured).
const STATUS_KEEP: usize = 512;

/// tmux refuses the whole of `bar::show`'s list past `bar::ARGV_MAX` (measured there), and the bar would keep its old line: past `room`
/// bytes (`bar::room`) the values are cut, what a person loses least first. (1) The plain line past STATUS_KEEP (the nix bar does not draw
/// it, a status-right shows half a client of it); (2) the chips' words, name and glyph left (the pill has the counts); (3) the view tabs'
/// aliases from the last (the machine's name shows); (4) the snoozes from the last (that tab shows its ask again: louder, nothing hidden);
/// (5) the chips from the last, `+N` after the others; (6) the rest of the plain line. Where a value has room it says it is cut: the line
/// ends in `…`, the chips in `+N`; a tab has none. `lean`: the chips as `lean` makes them, in at most so many bytes.
pub(crate) fn fit(
    room: usize,
    line: &mut String,
    bar: &mut Bar,
    lean: impl Fn(usize) -> (String, usize),
) {
    let size = |line: &String, bar: &Bar| {
        line.trim_end().len()
            + bar.counts.len()
            + BOLD
            + bar.hosts.len()
            + bar.aliases.len()
            + bar.snoozed.len()
    };
    let over = |line: &String, bar: &Bar| size(line, bar).saturating_sub(room);
    let o = over(line, bar);
    if o == 0 {
        return;
    }
    let len = line.trim_end().len();
    if len > STATUS_KEEP {
        ellipsis(line, len.saturating_sub(o).max(STATUS_KEEP));
        bar.cut.status = true;
    }
    if over(line, bar) > 0 {
        bar.hosts = lean(usize::MAX).0;
        bar.cut.lean = true;
    }
    while over(line, bar) > 0 && drop_last(&mut bar.aliases, '␞') {
        bar.cut.aliases += 1;
    }
    while over(line, bar) > 0 && drop_last(&mut bar.snoozed, ' ') {
        bar.cut.snoozed += 1;
    }
    let o = over(line, bar);
    if o > 0 {
        let (hosts, dropped) = lean(bar.hosts.len().saturating_sub(o));
        bar.hosts = hosts;
        bar.cut.hosts = dropped;
    }
    let o = over(line, bar);
    if o > 0 {
        let len = line.trim_end().len();
        ellipsis(line, len.saturating_sub(o));
        bar.cut.status = true;
    }
}

/// `line` in at most `max` bytes, ending in `…` when it is cut; on a character's boundary.
fn ellipsis(line: &mut String, max: usize) {
    let text = line.trim_end();
    if text.len() <= max {
        return;
    }
    let mut at = max.saturating_sub('…'.len_utf8());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    line.truncate(at);
    if max >= '…'.len_utf8() {
        line.push('…');
    }
}

/// The last record of `s` (`SEP`-ended, after a first `SEP`) left out; false when there is none.
fn drop_last(s: &mut String, sep: char) -> bool {
    let Some(rest) = s.strip_suffix(sep) else {
        return false;
    };
    match rest.rfind(sep) {
        Some(i) => {
            s.truncate(i + sep.len_utf8());
            true
        }
        None => false,
    }
}

/// `bold`: board 24's "count goes up": that digit in bold for 600 ms (the service draws it again when that is over).
pub(crate) fn counts(c: Counts, fixed: bool, bold: [bool; 4]) -> String {
    let rest = rest_marks();
    let n = [c.blocked, c.error, c.done, c.working];
    let mut text = n.map(|n| n.to_string());
    // All of them, always: where there are too many, how many of the least urgent matters least.
    let width = |t: &[String; 4]| t.iter().map(|s| 1 + s.len()).sum::<usize>() + 3;
    for t in text.iter_mut().rev() {
        if t.len() > 2 {
            "+".clone_into(t);
        }
    }
    for i in (0..4).rev() {
        if width(&text) > INNER && text[i].len() > 1 {
            "+".clone_into(&mut text[i]);
        }
    }
    let paper = theme::counts();
    // A click on a count is for its own state (the bar's click opens `daneel panel STATE`). Each range is written one cell early, before the cap and
    // before the blanks: tmux 3.7b puts the border between two ranges one cell to the right of where it is written (measured, also with ASCII only;
    // with the asks range after the cap, a click on `!` was the bar's own, found by hand on a real bar).
    let mut out = String::from("#[range=user|daneel-asks]");
    out.push_str(&ink(paper, theme::status()));
    out.push('\u{e0b6}');
    for (i, t) in text.iter().enumerate() {
        if i > 0 {
            let _ = write!(
                out,
                "#[range=user|daneel-{}]",
                ["asks", "error", "done", "working"][i]
            );
        }
        if i > 0 {
            out.push(' ');
        }
        let (on, off) = if bold[i] && n[i] > 0 {
            ("#[bold]", "#[nobold]")
        } else {
            ("", "")
        };
        if n[i] == 0 {
            let mark = if i == 0 { asks_mark().0 } else { rest[i - 1].0 };
            let _ = write!(out, "{}{mark}{t}", ink(theme::dim(), paper));
        } else if i == 0 {
            let _ = write!(out, "{}{on}{t}{off}", plate(paper));
        } else {
            let (mark, color) = rest[i - 1];
            let _ = write!(out, "{}{mark}{on}{t}{off}", ink(color, paper));
        }
    }
    // What is left over goes after the pill, unless bar.counts_fixed is false.
    let room = if fixed { INNER - width(&text) } else { 0 };
    let _ = write!(
        out,
        "#[range=user|daneel]{}\u{e0b4}{:room$}#[default]",
        ink(paper, theme::status()),
        ""
    );
    out
}

/// It does not answer, and did until just now.
fn is_stale(h: &HostStatus) -> bool {
    h.error.is_some() && h.age.is_some_and(|a| a < h.stale.after)
}

/// Its chip counts how long it has been down (board 24, `◐ m:ss`): it answered until recently, a retry may help, and ui.motion moves. Not a
/// host that never answered, nor one off since stale.after_s, nor one a person must fix: those say since when, and nothing redraws them.
pub(crate) fn ticks(h: &HostStatus) -> bool {
    h.tick.is_some()
        && h.asleep.is_none()
        && h.down.is_some()
        && is_stale(h)
        && h.error.is_some_and(|e| !e.needs_person())
}

/// `! 1 asks · ⧗2 working`, or without words. `stale`: all in DIM and no plate, as numbers that may no longer be true (board Legend).
fn marks(out: &mut String, c: Counts, paper: u32, words: bool, stale: bool) {
    use daneel_i18n::client::UNSEEN;
    use daneel_i18n::help::{LEGEND_ASKS, LEGEND_ERROR, LEGEND_WORKING};
    let rest = rest_marks();
    let mut first = true;
    for (i, (n, word)) in [
        (c.blocked, LEGEND_ASKS.get()),
        (c.error, LEGEND_ERROR.get()),
        (c.done, UNSEEN.get()),
        (c.working, LEGEND_WORKING.get()),
    ]
    .into_iter()
    .enumerate()
    {
        if n == 0 {
            continue;
        }
        let before = if first || !words { " " } else { "· " };
        first = false;
        let _ = write!(out, "{}{before}", fg(theme::dim()));
        let _ = match (i, words) {
            _ if stale => {
                let mark = if i == 0 { asks_mark().0 } else { rest[i - 1].0 };
                write!(out, "{}{mark}{n}", fg(theme::dim()))
            }
            (0, true) => write!(out, "{} {n} {word} ", plate(paper)),
            (0, false) => write!(out, "{}{n}", plate(paper)),
            (_, true) => write!(out, "{}{}{n} {word} ", fg(rest[i - 1].1), rest[i - 1].0),
            (_, false) => write!(out, "{}{}{n}", fg(rest[i - 1].1), rest[i - 1].0),
        };
    }
}

/// Under this many columns the host chips shrink to a name and a glyph.
pub(crate) const NARROW: usize = 80;

/// From this many columns a calm host's chip says `· nothing running`.
pub(crate) const ROOMY: usize = 120;

/// A text inside a tmux conditional's branch: what tmux reads there (`,` and `}`) is escaped.
fn escaped(s: &str) -> String {
    s.replace(',', "#,").replace('}', "#}")
}

/// What a person has to fix on a host, in a word or two (board Legend: auth, host key, no agent, version); `daneel doctor` says more.
pub(crate) fn human_word(code: Code) -> &'static str {
    use daneel_i18n::errors::{
        CHIP_AUTH, CHIP_HOST_KEY, CHIP_NO_AGENT, CHIP_NO_TMUX, CHIP_VERSION,
    };
    match code {
        Code::HostAuth => CHIP_AUTH.get(),
        Code::HostKeyUnknown | Code::HostKeyChanged => CHIP_HOST_KEY.get(),
        Code::TmuxDown => CHIP_NO_TMUX.get(),
        Code::AgentMissing => CHIP_NO_AGENT.get(),
        Code::AgentProtocol => CHIP_VERSION.get(),
        c => c.name(),
    }
}

fn fail_word(code: Code) -> &'static str {
    use daneel_i18n::errors::{CHIP_NO_ANSWER, CHIP_TIMED_OUT, CHIP_UNREACHABLE};
    match code {
        Code::HostUnreachable => CHIP_UNREACHABLE.get(),
        Code::HostTimeout => CHIP_TIMED_OUT.get(),
        _ => CHIP_NO_ANSWER.get(),
    }
}

fn paper_of(h: &HostStatus) -> u32 {
    if h.back {
        theme::tint_done()
    } else {
        theme::host_chip()
    }
}

/// What both variants of a chip start with, once: its range, its paper and the bold, and the name when it is plain. A name with `#`, `%`,
/// `,` or `}` (valid_label refuses them, so none today) stays in each variant, escaped as a branch: there it is expanded once, as
/// measured on 3.7b; in the last part of the hidden conditional a `%` went through strftime a second time, and a bare `,` emptied the part.
fn head(h: &HostStatus, n: usize) -> (String, String) {
    let mut out = format!(
        "#[range=user|h{n}] {}#[bold] ",
        ink(theme::text(), paper_of(h))
    );
    if h.label.contains(['#', '%', ',', '}']) {
        (out, h.label.replace('#', "##").replace('%', "%%"))
    } else {
        out.push_str(h.label);
        (out, String::new())
    }
}

/// `desk●`, `server◐`, `tablet⚠`, `old·`, `new…`: the name and one glyph (board 48, under 80 columns).
fn short_chip(out: &mut String, h: &HostStatus) {
    let of = fg;
    out.push_str("#[nobold]");
    let _ = match (h.error, h.counts) {
        (Some(e), _) if e.needs_person() => write!(out, "{}⚠ ", of(theme::asks())),
        (Some(_), _) if h.asleep.is_some() => write!(out, "{}· ", of(theme::dim())),
        (Some(_), _) if is_stale(h) => {
            write!(out, "{}{} ", of(theme::working()), theme::glyph("◐"))
        }
        (Some(_), _) if h.age.is_some() => write!(out, "{}· ", of(theme::dim())),
        (Some(_), _) => write!(out, "{}{} ", of(theme::working()), theme::glyph("◐")),
        (None, None) => write!(out, "{}… ", of(theme::dim())),
        (None, Some(_)) => write!(out, "{}● ", of(theme::done())),
    };
}

/// `calm`: what a host with nothing to count adds where there is room.
fn chip(out: &mut String, h: &HostStatus, own: bool, calm: &mut String) {
    let paper = paper_of(h);
    let of = fg;
    // valid_label refuses # and %, so this copies nothing today; but the hosts line is expanded again (#{E:DANEEL_HOSTS}), where a # would
    // be #(…) run by tmux and a % strftime (audit D4e-2, measured on 3.7b and 3.8a): one relaxed check must not become that
    out.push_str(" #[nobold]");
    match (h.error, h.counts) {
        // A person must fix it (board Legend): ⚠, never `!`, which is an agent that asks.
        (Some(e), _) if e.needs_person() => {
            // What the person has to fix, in a word or two (board Legend: auth, host key, no agent, version); `daneel doctor` says more.
            let what = human_word(e.code);
            let _ = write!(out, "{}⚠ {what} ", of(theme::asks()));
        }
        (Some(_), _) if h.asleep.is_some() => {
            let at = h.asleep.unwrap_or_default().max(0) as u64;
            let _ = write!(
                out,
                "{}· {} ",
                of(theme::dim()),
                daneel_i18n::client::ASLEEP_SINCE.fill(&[&crate::clock::hm(at, h.utc)])
            );
            // what it said lately, dim as any host that does not answer
            match h.counts {
                Some(c) if is_stale(h) => marks(out, c, paper, false, true),
                _ => {}
            }
        }
        (Some(e), _) => {
            let stale = is_stale(h);
            // Board 24: ◐ while it is tried again and what it said is recent, its counts dim; after stale.after_s it is off, `·` and no counts.
            // How long (`ticks`), or since when.
            let off = !stale && h.age.is_some();
            let since = h.down.map(|d| crate::clock::hm(d.max(0) as u64, h.utc));
            let _ = match (off, &since) {
                (true, Some(t)) => write!(
                    out,
                    "{}· {} {} ",
                    of(theme::dim()),
                    daneel_i18n::rowmenu::OFF.get(),
                    daneel_i18n::client::SINCE.fill(&[t])
                ),
                (true, None) => write!(
                    out,
                    "{}· {} ",
                    of(theme::dim()),
                    daneel_i18n::rowmenu::OFF.get()
                ),
                (false, Some(t)) => match (h.tick, h.down) {
                    // how long it has been down, m:ss, in steps of 5 s
                    (Some(now), Some(d)) if ticks(h) => {
                        let e = (now - d).max(0) / 5 * 5;
                        write!(
                            out,
                            "{}{} {}{}:{:02}",
                            of(theme::working()),
                            theme::glyph("◐"),
                            of(theme::dim()),
                            e / 60,
                            e % 60
                        )
                    }
                    _ => write!(
                        out,
                        "{}{} {}{}",
                        of(theme::working()),
                        theme::glyph("◐"),
                        of(theme::dim()),
                        daneel_i18n::client::SINCE.fill(&[t])
                    ),
                },
                (false, None) => write!(out, "{}{}", of(theme::working()), theme::glyph("◐")),
            };
            if off {
                return;
            }
            if let (true, Some(c)) = (stale, h.counts) {
                marks(out, c, paper, false, true);
            }
            // board 24: "· stale, seen 14 s ago"; by the minute here, as the bar is drawn again only when the line changes (the seconds wait for the
            // 1 Hz frames of the frame-cost decision)
            let _ = match h.age.map(|a| a.as_secs()) {
                // board 44's "server ◐ 0:42 no route to host": a fixed word for the failure, never what ssh said (above). Only here, in
                // place of "no answer": one word more for each host down would push the toast off this line when the network goes (audit)
                None => write!(out, " {}{} ", of(theme::dim()), fail_word(e.code)),
                Some(0..60) => write!(
                    out,
                    " {}· {} ",
                    of(theme::dim()),
                    daneel_i18n::client::STALE.get()
                ),
                Some(s) => write!(
                    out,
                    " {}· {} ",
                    of(theme::dim()),
                    daneel_i18n::client::STALE_SEEN.fill(&[&(s / 60)])
                ),
            };
        }
        (None, None) => {
            let _ = write!(out, "{}… ", of(theme::dim()));
        }
        (None, Some(c)) => {
            if own {
                let _ = write!(
                    out,
                    "{}{} ",
                    of(theme::dim()),
                    daneel_i18n::rowmenu::HERE.get()
                );
            } else {
                let _ = write!(out, "{}● ", of(theme::done()));
            }
            marks(out, c, paper, true, false);
            // board 43: a calm host says so
            if c.blocked + c.error + c.done + c.working == 0 && h.rejected == 0 {
                let said = if c.idle > 0 || h.panes > 0 {
                    daneel_i18n::client::NOTHING_RUNNING.get()
                } else {
                    daneel_i18n::client::NOTHING_OPEN.get()
                };
                let _ = write!(calm, "{}· {said} ", of(theme::dim()));
            }
            if h.rejected > 0 {
                let _ = write!(out, "{}?{} ", of(theme::dim()), h.rejected);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The plan's limits: after the chip of the host that has them, from 80 columns (NARROW) only; a host without has none.
    /// Negative: under 80 columns, and with none known, not drawn.
    #[test]
    fn the_plans_limits_stand_after_their_hosts_wide_chip() {
        let chip = crate::limits::chip(
            &crate::limits::Limits {
                five_hour: None,
                seven_day: Some(crate::limits::Window { pct: 81, reset: 0 }),
            },
            80,
        );
        let ok = |host, limits| HostStatus {
            host,
            label: host,
            counts: Some(Counts::default()),
            rejected: 0,
            panes: 1,
            error: None,
            age: Some(Duration::ZERO),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits,
        };
        let hosts = [ok("host-a", Some(chip.as_str())), ok("host-b", None)];
        let line = bar_marked(&hosts, Some("host-a"), true, 2).hosts;
        for width in [100, 200] {
            let drawn = plain(&at_width(&line, width));
            // last on its chip: after the inbox's mark
            assert!(drawn.find("✉2") < drawn.find("7d"), "{width}: {drawn}");
            assert_eq!(drawn.matches("7d 81%%").count(), 1, "{width}: {drawn}");
            let (own, _) = drawn.split_once("host-b").expect("both");
            assert!(own.contains("7d 81%%"), "{width}: {drawn}");
            assert!(!drawn.contains("5h"), "{width}: {drawn}");
        }
        assert!(!plain(&at_width(&line, 70)).contains("7d"), "narrow");
        let none = [ok("host-a", None), ok("host-b", None)];
        let line = bar_marked(&none, Some("host-a"), true, 0).hosts;
        assert!(!plain(&at_width(&line, 200)).contains("7d"));
    }

    /// The inbox's mark: on this machine's chip alone, at every width; none with no order.
    #[test]
    fn waiting_orders_are_marked_on_this_machines_chip() {
        let ok = |host| HostStatus {
            host,
            label: host,
            counts: Some(Counts::default()),
            rejected: 0,
            panes: 1,
            error: None,
            age: Some(Duration::ZERO),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let hosts = [ok("host-a"), ok("host-b")];
        for width in [70, 100, 200] {
            let drawn = |n| {
                plain(&at_width(
                    &bar_marked(&hosts, Some("host-a"), true, n).hosts,
                    width,
                ))
            };
            let with = drawn(2);
            assert_eq!(with.matches('✉').count(), 1, "{width}: {with}");
            let (own, other) = with.split_once("host-b").expect("both");
            assert!(
                own.contains("✉2") && !other.contains('✉'),
                "{width}: {with}"
            );
            assert!(!drawn(0).contains('✉'), "{width}");
        }
    }

    /// Board 27 (D4a): each chip is a range of its own, h1, h2… in the hosts' order (`daneel menu host @N`), its blank in it.
    #[test]
    fn each_chip_is_a_click_of_its_own() {
        let ok = |host| HostStatus {
            host,
            label: host,
            counts: Some(Counts::default()),
            rejected: 0,
            panes: 0,
            error: None,
            age: Some(Duration::from_secs(1)),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let b = bar(&[ok("host-a"), ok("host-b")], None, true);
        let hosts = shown(&b.hosts);
        let (a, z) = (
            hosts.find("#[range=user|h1] ").expect("h1"),
            hosts.find("#[range=user|h2] ").expect("h2"),
        );
        assert!(
            a < hosts.find("host-a").expect("a") && z < hosts.find("host-b").expect("b") && a < z,
            "{hosts}"
        );
        assert_eq!(hosts.matches("#[norange]").count(), 2, "{hosts}");
        assert!(!hosts.contains("add a host"), "{hosts}");
        // this machine alone is no more than its chip: a bar is for states (release check of f893cde)
        let alone = shown_at(&bar(&[ok("host-a")], Some("host-a"), true).hosts, 200);
        assert!(
            alone.contains("nothing open")
                && !alone.contains("host watched")
                && !alone.contains("add a host"),
            "{alone}"
        );
    }

    /// Board 48: under 80 columns a host that is off says `·` and one not known yet says `…`, never the green `●` of one that answers.
    #[test]
    fn the_narrow_chips_of_an_off_host_and_one_not_known_yet_are_not_green() {
        let off = Error::new(Code::HostTimeout, "x");
        let h = |counts, error, age| HostStatus {
            host: "host-b",
            label: "host-b",
            counts,
            rejected: 0,
            panes: 0,
            error,
            age,
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let narrow = |h| plain(&at_width(&bar(&[h], Some("host-a"), true).hosts, 70));
        let gone = narrow(h(None, Some(&off), Some(Duration::from_secs(100_000))));
        assert!(gone.contains("host-b·") && !gone.contains('●'), "{gone}");
        let new = narrow(h(None, None, None));
        assert!(new.contains("host-b…") && !new.contains('●'), "{new}");
        let ok = narrow(h(
            Some(Counts::default()),
            None,
            Some(Duration::from_secs(1)),
        ));
        assert!(ok.contains("host-b●"), "{ok}");
    }

    /// The bar's words in Spanish: in a child process of this test binary, as the language is one per process and the tests here run beside
    /// each other in English.
    #[test]
    fn the_bars_words_are_drawn_in_the_services_language() {
        let o = std::process::Command::new(std::env::current_exe().expect("exe"))
            .args([
                "--exact",
                "status::tests::spanish_bar",
                "--ignored",
                "--test-threads=1",
            ])
            .env("DANEEL_SPANISH_BAR", "1")
            .output()
            .expect("run");
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(
            o.status.success() && out.contains("1 passed"),
            "{out}{}",
            String::from_utf8_lossy(&o.stderr)
        );
    }

    #[test]
    #[ignore = "run by the_bars_words_are_drawn_in_the_services_language, in its own process"]
    fn spanish_bar() {
        if std::env::var_os("DANEEL_SPANISH_BAR").is_none() {
            return;
        }
        daneel_i18n::set(daneel_i18n::Lang::Es);
        let h = HostStatus {
            host: "host-b",
            label: "host-b",
            counts: Some(Counts::default()),
            rejected: 0,
            panes: 0,
            error: None,
            age: Some(Duration::from_secs(1)),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let line = plain(&bar(&[h], Some("host-a"), true).hosts);
        assert!(line.contains("equipos"), "{line}");
        // where it is wide, a calm host says so in words (nothing open)
        assert!(line.contains("nada abierto"), "{line}");
        assert!(
            !line.contains("nothing open") && !line.contains("hosts"),
            "{line}"
        );
    }

    /// 20 busy hosts with long aliases: the pushed line stays far enough under tmux's 16 KB for a command (all of `bar::show`'s variables go
    /// in one).
    #[test]
    fn twenty_busy_hosts_with_long_aliases_fit_in_the_pushed_line() {
        let names: Vec<String> = (0..20).map(|i| format!("host-{i}")).collect();
        let labels: Vec<String> = (0..20)
            .map(|i| format!("a-long-alias-for-host-{i:02}"))
            .collect();
        let busy = Counts {
            blocked: 12,
            error: 3,
            done: 15,
            working: 8,
            idle: 2,
        };
        let rows: Vec<HostStatus> = (0..20)
            .map(|i| HostStatus {
                host: &names[i],
                label: &labels[i],
                counts: Some(busy),
                rejected: 0,
                panes: 40,
                error: None,
                age: Some(Duration::from_secs(1)),
                stale: Stale::DEFAULT,
                down: None,
                utc: 0,
                tick: None,
                back: false,
                asleep: None,
                limits: None,
            })
            .collect();
        let b = bar(&rows, Some("host-0"), true);
        assert!(b.hosts.len() < 10_240, "{}", b.hosts.len());
        assert!(b.hosts.contains("working"), "the wide chips stay");
        // far past what tmux takes: the short chips only, still under the limit, none of the words
        let many = 40;
        let (names, labels): (Vec<_>, Vec<_>) = (0..many)
            .map(|i| (format!("host-{i}"), format!("a-long-alias-for-host-{i:02}")))
            .unzip();
        let rows: Vec<HostStatus> = (0..many)
            .map(|i| HostStatus {
                host: &names[i],
                label: &labels[i],
                counts: Some(busy),
                rejected: 0,
                panes: 40,
                error: None,
                age: Some(Duration::from_secs(1)),
                stale: Stale::DEFAULT,
                down: None,
                utc: 0,
                tick: None,
                back: false,
                asleep: None,
                limits: None,
            })
            .collect();
        // past the room `bar::show`'s list leaves: the short chips only, all of them, none of the words
        let (mut line, mut b) = (line(&rows), bar(&rows, Some("host-0"), true));
        let wide = b.hosts.len();
        fit(12_000, &mut line, &mut b, |max| {
            lean(&rows, Some("host-0"), 0, max)
        });
        assert!(
            wide > 12_000 && b.hosts.len() < 12_000,
            "{wide} {}",
            b.hosts.len()
        );
        assert!(!b.hosts.contains("working") && b.hosts.contains("host-39"));
        assert_eq!(
            b.cut,
            Cut {
                lean: true,
                ..Cut::default()
            }
        );
        // and in fewer bytes than all of them take, the last are left out and counted
        let all = b.hosts.len();
        let (some, dropped) = lean(&rows, Some("host-0"), 0, all / 2);
        assert!(some.len() <= all / 2, "{} {all}", some.len());
        assert!(some.contains("host-0") && !some.contains("host-39"));
        assert!((15..25).contains(&dropped), "{dropped}");
        assert!(
            plain(&some).ends_with(&format!(" +{dropped}")),
            "{}",
            plain(&some)
        );
    }

    /// This machine's chip goes last, calm or not: it alone carries the ✉ of orders.
    #[test]
    fn this_machines_chip_is_left_out_last() {
        let many = 60;
        let names: Vec<String> = (0..many).map(|i| format!("host-{i:02}")).collect();
        let rows: Vec<HostStatus> = (0..many)
            .map(|i| status_row(&names[i], Counts::default()))
            .collect();
        let own = Some(names[many - 1].as_str());
        let all = lean(&rows, own, 3, usize::MAX).0.len();
        let (some, dropped) = lean(&rows, own, 3, all / 3);
        assert!(dropped > 20, "{dropped}");
        assert!(some.contains("host-59"), "this machine's chip is kept");
        assert!(some.contains(theme::glyph("✉")), "and its orders with it");
    }

    /// No chip kept is calmer than one left out, and within a state they go from the last: erred and done hosts are not calm.
    #[test]
    fn chips_go_by_urgency_then_from_the_last() {
        let names: Vec<String> = (0..40).map(|i| format!("host-{i:02}")).collect();
        let of = |n: u32| match n {
            0 => Counts::default(),
            1 => Counts {
                working: 1,
                ..Counts::default()
            },
            2 => Counts {
                done: 1,
                ..Counts::default()
            },
            _ => Counts {
                error: 1,
                ..Counts::default()
            },
        };
        // the states mixed, so that an order by place alone would fail
        let state = |i: usize| ((i * 7) % 4) as u32;
        let rows: Vec<HostStatus> = (0..40)
            .map(|i| status_row(&names[i], of(state(i))))
            .collect();
        let all = lean(&rows, None, 0, usize::MAX).0.len();
        let (some, dropped) = lean(&rows, None, 0, all * 2 / 5);
        assert!(dropped > 15 && dropped < 35, "{dropped}");
        let kept = |i: usize| some.contains(names[i].as_str());
        for a in 0..40 {
            for b in 0..40 {
                if kept(a) && !kept(b) {
                    assert!(
                        state(b) < state(a) || (state(b) == state(a) && b > a),
                        "{} (state {}) kept, {} (state {}) left out",
                        names[a],
                        state(a),
                        names[b],
                        state(b)
                    );
                }
            }
        }
    }

    fn status_row(name: &str, c: Counts) -> HostStatus<'_> {
        HostStatus {
            host: name,
            label: name,
            counts: Some(c),
            rejected: 0,
            panes: 1,
            error: None,
            age: Some(Duration::from_secs(1)),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        }
    }

    /// Chips left out to fit go calm first and asking last, from the last within a state; `+N` is in the colour of the most urgent it hides.
    #[test]
    fn chips_left_out_are_the_calm_ones_first() {
        let many = 40;
        let names: Vec<String> = (0..many).map(|i| format!("host-{i:02}")).collect();
        let calm = Counts::default();
        let asks = Counts {
            blocked: 1,
            ..Counts::default()
        };
        let row = |i: usize, c: Counts| HostStatus {
            host: &names[i],
            label: &names[i],
            counts: Some(c),
            rejected: 0,
            panes: 1,
            error: None,
            age: Some(Duration::from_secs(1)),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        // the one that asks is the last
        let rows: Vec<HostStatus> = (0..many)
            .map(|i| row(i, if i == many - 1 { asks } else { calm }))
            .collect();
        let all = lean(&rows, None, 0, usize::MAX).0.len();
        let (some, dropped) = lean(&rows, None, 0, all / 2);
        assert!(
            some.len() <= all / 2 && dropped > 10,
            "{} {dropped}",
            some.len()
        );
        assert!(some.contains("host-39"), "the one that asks keeps its chip");
        assert!(
            some.contains("host-00") && !some.contains("host-38"),
            "calm ones go from the last"
        );
        let mark = |s: &str| s.rsplit("#[fg=").next().map(|m| m[..7].to_owned());
        assert_eq!(
            mark(&some),
            Some(format!("#{:06x}", theme::dim())),
            "only calm ones hidden"
        );
        // every one asks: those hidden are asking ones, and +N says so in their colour
        let rows: Vec<HostStatus> = (0..many).map(|i| row(i, asks)).collect();
        let all = lean(&rows, None, 0, usize::MAX).0.len();
        let (some, dropped) = lean(&rows, None, 0, all / 2);
        assert!(dropped > 10 && plain(&some).ends_with(&format!(" +{dropped}")));
        assert_eq!(mark(&some), Some(format!("#{:06x}", theme::asks())));
    }

    /// What the service says of its last fit, to `doctor` (a line) and to `ls --json` (`bar_budget`).
    #[test]
    fn what_was_cut_is_said_to_doctor_and_ls() {
        assert_eq!(Cut::default().line(), None);
        let cut = Cut {
            status: false,
            lean: true,
            aliases: 2,
            snoozed: 150,
            hosts: 0,
        };
        assert_eq!(
            cut.line().as_deref(),
            Some(
                "warn  budget: 150 snoozes, 2 aliases not sent; the chips without their words (the bar's list for tmux is over 16,364 bytes)"
            )
        );
        let one = Cut {
            status: true,
            snoozed: 1,
            aliases: 1,
            hosts: 1,
            lean: true,
        };
        assert_eq!(
            one.line().as_deref(),
            Some(
                "warn  budget: 1 snooze, 1 alias, 1 machine's chip not sent; the chips without their words, the plain line cut (the bar's list for tmux is over 16,364 bytes)"
            )
        );
        let lean = Cut {
            lean: true,
            ..Cut::default()
        };
        assert_eq!(
            lean.line().as_deref(),
            Some(
                "warn  budget: the chips without their words (the bar's list for tmux is over 16,364 bytes)"
            )
        );
        for c in [Cut::default(), cut, one, lean] {
            assert_eq!(Cut::from_wire(&c.to_wire()), Some(c), "{c:?}");
        }
        assert_eq!(cut.to_wire(), "150 2 0 1 0\n");
        // an older service answers nothing; a broken answer is no answer
        for bad in [
            "",
            "1 2 3 1\n",
            "1 2 3 1 2\n",
            "a 2 3 1 0\n",
            "1 2 3 1 0 9\n",
        ] {
            assert_eq!(Cut::from_wire(bad), None, "{bad:?}");
        }
        assert_eq!(Cut::json(None), daneel_json::Value::Null);
        assert_eq!(
            Cut::json(Some(cut)).to_string(),
            r#"{"over":true,"snoozed":150,"aliases":2,"hosts":0,"lean":true,"status":false}"#
        );
        assert_eq!(
            Cut::json(Some(Cut::default())).to_string(),
            r#"{"over":false,"snoozed":0,"aliases":0,"hosts":0,"lean":false,"status":false}"#
        );
    }

    /// Board 48: under 80 columns a chip is the name and a glyph; board 43: a calm host says so from ROOMY columns. One line, three clients.
    #[test]
    fn a_chip_shrinks_under_80_columns_and_a_calm_one_speaks_where_there_is_room() {
        let ok = |host, counts| HostStatus {
            host,
            label: host,
            counts: Some(counts),
            rejected: 0,
            panes: 0,
            error: None,
            age: Some(Duration::from_secs(1)),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let gone = Error::new(Code::HostAuth, "x").human("y");
        let mut lost = ok("host-c", Counts::default());
        lost.error = Some(&gone);
        let busy = Counts {
            working: 2,
            idle: 1,
            ..Counts::default()
        };
        let calm = Counts {
            idle: 3,
            ..Counts::default()
        };
        let b = bar(
            &[
                ok("host-a", calm),
                ok("host-b", busy),
                lost,
                ok("host-d", Counts::default()),
            ],
            Some("host-a"),
            true,
        );
        let at = |w| plain(&shown_at(&b.hosts, w));
        let narrow = at(70);
        assert!(
            narrow.contains(" host-a● ")
                && narrow.contains(" host-b● ")
                && narrow.contains(" host-c⚠ ")
                && narrow.contains(" host-d● "),
            "{narrow}"
        );
        assert!(
            !narrow.contains("working") && !narrow.contains("nothing"),
            "{narrow}"
        );
        let wide = at(100);
        assert!(
            wide.contains("host-b ●  ⧗2 working") && wide.contains("host-c ⚠ auth"),
            "{wide}"
        );
        assert!(!wide.contains("nothing"), "{wide}");
        let roomy = at(130);
        assert!(
            roomy.contains("host-a here · nothing running")
                && roomy.contains("host-d ● · nothing open"),
            "{roomy}"
        );
        assert!(!roomy.contains("working · nothing"), "{roomy}");
    }

    /// Audit D3a: `◐ m:ss` only for a host that answered lately and that a retry may bring back; one that never answered, one off since
    /// stale.after_s, one a person must fix: since when, and nothing wakes for them.
    #[test]
    fn only_a_host_that_answered_lately_counts() {
        let (gone, human) = (
            Error::new(Code::HostTimeout, "x"),
            Error::new(Code::HostAuth, "x"),
        );
        let h = |error, age: Option<u64>| HostStatus {
            host: "host-b",
            label: "host-b",
            counts: None,
            rejected: 0,
            panes: 0,
            error: Some(error),
            age: age.map(Duration::from_secs),
            stale: Stale::DEFAULT,
            down: Some(1000),
            utc: 0,
            tick: Some(1067),
            back: false,
            asleep: None,
            limits: None,
        };
        let drawn = |h: HostStatus| bar(&[h], None, true);
        let recent = drawn(h(&gone, Some(5)));
        assert!(
            recent.ticking && recent.hosts.contains("1:05"),
            "{}",
            recent.hosts
        );
        for (what, x) in [
            ("never answered", h(&gone, None)),
            ("off", h(&gone, Some(86_400))),
            ("a person", h(&human, Some(5))),
        ] {
            let b = drawn(x);
            assert!(
                !b.ticking && !b.hosts.contains("1:05"),
                "{what}: {}",
                b.hosts
            );
        }
    }

    /// A host whose machine is off the network says since when, in place of the retrying, and nothing redraws it.
    #[test]
    fn a_host_asleep_says_since_when() {
        let gone = Error::new(Code::HostTimeout, "x");
        let h = |age| HostStatus {
            host: "host-b",
            label: "host-b",
            counts: Some(Counts::default()),
            rejected: 0,
            panes: 1,
            error: Some(&gone),
            age: Some(Duration::from_secs(age)),
            stale: Stale::DEFAULT,
            down: Some(3700),
            utc: 0,
            tick: Some(3800),
            back: false,
            asleep: Some(3600),
            limits: None,
        };
        for age in [5, 90_000] {
            let drawn = bar(&[h(age)], None, true).hosts;
            assert!(
                drawn.contains("asleep or off since 01:00") && !drawn.contains('◐'),
                "{drawn}"
            );
            assert!(!ticks(&h(age)));
            assert!(line(&[h(age)]).contains("host-b ·"), "{}", line(&[h(age)]));
        }
    }

    /// Board 44: a setup gap is ⚠ with its word (no agent, version); the same code for a fault a retry may mend is ◐.
    #[test]
    fn a_setup_gap_is_for_a_person() {
        let missing = Error::new(Code::AgentMissing, "x").human("install it");
        let old = Error::new(Code::AgentProtocol, "x").human("update it");
        let cut = Error::new(Code::AgentProtocol, "the answer is too large");
        let h = |error| HostStatus {
            host: "host-b",
            label: "host-b",
            counts: None,
            rejected: 0,
            panes: 0,
            error: Some(error),
            age: Some(Duration::from_secs(5)),
            stale: Stale::DEFAULT,
            down: Some(1000),
            utc: 0,
            tick: Some(1067),
            back: false,
            asleep: None,
            limits: None,
        };
        let drawn = |e| bar(&[h(e)], None, true);
        assert!(
            drawn(&missing).hosts.contains("⚠ no agent"),
            "{}",
            drawn(&missing).hosts
        );
        assert!(
            drawn(&old).hosts.contains("⚠ version"),
            "{}",
            drawn(&old).hosts
        );
        let b = drawn(&cut);
        assert!(
            !b.hosts.contains('⚠') && b.hosts.contains('◐') && b.ticking,
            "{}",
            b.hosts
        );
    }

    /// `stale.after_s` and `counts.stale_hosts` change what the line and the counts say of a host that does not answer.
    #[test]
    fn how_long_a_silent_host_counts_is_a_setting() {
        let gone = Error::new(Code::HostTimeout, "x");
        let c = Counts {
            blocked: 1,
            ..Counts::default()
        };
        let host = |age, stale| HostStatus {
            host: "host-b",
            label: "host-b",
            counts: Some(c),
            rejected: 0,
            panes: 0,
            error: Some(&gone),
            age: Some(Duration::from_secs(age)),
            stale,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let soon = Stale {
            after: Duration::from_secs(60),
            counts: true,
        };
        assert_eq!(line(&[host(300, Stale::DEFAULT)]), "host-b ◐5m\n");
        assert_eq!(line(&[host(300, soon)]), "host-b ·5m\n");
        let none = bar(&[], None, true).counts;
        let counted = |stale| bar(&[host(30, stale)], None, true).counts != none;
        assert!(counted(Stale::DEFAULT));
        assert!(counted(soon));
        assert!(!counted(Stale {
            counts: false,
            ..Stale::DEFAULT
        }));
    }

    #[test]
    fn lines() {
        let counts = |blocked, error, done, working| Counts {
            idle: 9,
            working,
            done,
            error,
            blocked,
        };
        let ok = |c| HostStatus {
            host: "host-a",
            label: "host-a",
            counts: Some(c),
            rejected: 0,
            panes: 0,
            error: None,
            age: Some(Duration::ZERO),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let hostile = Error::new(Code::HostUnreachable, "#[fg=red]#(id) %H");
        let human = Error::new(Code::HostAuth, "x");
        let bad = |error, age: Option<u64>| HostStatus {
            host: "host-b",
            label: "host-b",
            counts: Some(counts(7, 7, 7, 7)),
            rejected: 0,
            panes: 0,
            error: Some(error),
            age: age.map(Duration::from_secs),
            stale: Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        for (hosts, want) in [
            (vec![], ""),
            (vec![ok(counts(0, 0, 0, 0))], ""),
            (
                vec![ok(counts(2, 1, 1, 2)), ok(counts(1, 0, 0, 0))],
                "!3 ✗1 ✓1 ⧗2",
            ),
            (vec![ok(counts(0, 0, 1, 0))], "✓1"),
            // A host that fails is not counted: what it last said may no longer be so.
            (
                vec![ok(counts(1, 0, 0, 0)), bad(&hostile, Some(42))],
                "!1 host-b ◐",
            ),
            // ◐ while it is tried again and what it said is under ten minutes old; off after that: `·` (board Legend, as the hosts line)
            (vec![bad(&hostile, Some(300))], "host-b ◐5m"),
            (vec![bad(&hostile, Some(754))], "host-b ·12m"),
            (vec![bad(&hostile, Some(7300))], "host-b ·2h"),
            (vec![bad(&hostile, Some(86_400 * 3))], "host-b ·3d"),
            (vec![bad(&hostile, None)], "host-b ◐"),
            (
                vec![HostStatus {
                    rejected: 3,
                    panes: 0,
                    ..ok(counts(1, 0, 0, 0))
                }],
                "!1 host-a ?3",
            ),
            (vec![bad(&human, Some(5))], "host-b ⚠"),
            (
                vec![HostStatus {
                    host: "host-c",
                    label: "host-c",
                    counts: None,
                    rejected: 0,
                    panes: 0,
                    error: None,
                    age: None,
                    stale: Stale::DEFAULT,
                    down: None,
                    utc: 0,
                    tick: None,
                    back: false,
                    asleep: None,
                    limits: None,
                }],
                "host-c …",
            ),
        ] {
            let got = line(&hosts);
            assert_eq!(got, format!("{want}\n"));
            assert!(!got.contains(['#', '%']));
        }
    }

    const HIDES: &str = concat!("#{?#{m:*␞", crate::client_key!(), " ");

    /// The index of the `}` that ends what `s` starts inside, past braces opened and escapes (`#,` `#}` …) in it.
    fn close(s: &str) -> usize {
        let b = s.as_bytes();
        let (mut depth, mut i) = (0, 0);
        while i < b.len() {
            match (b[i], b.get(i + 1)) {
                (b'#', Some(b'{')) => {
                    depth += 1;
                    i += 2;
                }
                (b'#', Some(b',' | b'#' | b'}' | b':')) => i += 2,
                (b'}', _) if depth == 0 => return i,
                (b'}', _) => {
                    depth -= 1;
                    i += 1;
                }
                _ => i += 1,
            }
        }
        panic!("no end in {s}");
    }

    /// Each `marker` branch of `s`, the first where `first`, else the second; what is inside it is left as it is.
    fn pick(s: &str, marker: &str, first: bool) -> String {
        let (mut out, mut rest) = (String::new(), s);
        while let Some(i) = rest.find(marker) {
            out.push_str(&rest[..i]);
            let body = &rest[i + marker.len()..];
            let end = close(body);
            let b = body.as_bytes();
            let mut split = 0;
            let mut depth = 0;
            while !(depth == 0 && b[split] == b',') {
                match (b[split], b.get(split + 1)) {
                    (b'#', Some(b'{')) => {
                        depth += 1;
                        split += 2;
                    }
                    (b'#', Some(b',' | b'#' | b'}' | b':')) => split += 2,
                    (b'}', _) => {
                        depth -= 1;
                        split += 1;
                    }
                    _ => split += 1,
                }
            }
            out.push_str(if first {
                &body[..split]
            } else {
                &body[split + 1..end]
            });
            rest = &body[end + 1..];
        }
        out + rest
    }

    /// Each chip's width branches, as a client of `columns` columns gets them, its escapes undone.
    fn at_width(s: &str, columns: usize) -> String {
        let narrow = format!("#{{?#{{e|<|:#{{client_width}},{}}},", super::NARROW);
        let roomy = format!("#{{?#{{e|>=|:#{{client_width}},{}}},", super::ROOMY);
        let s = pick(s, &narrow, columns < super::NARROW);
        pick(&s, &roomy, columns >= super::ROOMY)
            .replace("#,", ",")
            .replace("#}", "}")
    }

    /// The hosts line as a client of 100 columns that hides nothing gets it (#{E:DANEEL_HOSTS}): each hidden-or-not branch taken, the width
    /// branch of a wide one, `#,` and `#}` unescaped.
    fn shown(s: &str) -> String {
        shown_at(s, 100)
    }

    pub(crate) fn shown_at(s: &str, columns: usize) -> String {
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = rest.find(HIDES) {
            out.push_str(&rest[..i]);
            let body = &rest[i..];
            let body = &body[body.find("},,").expect("the test's end") + 3..];
            let end = close(body);
            out.push_str(&body[..end]);
            rest = &body[end + 1..];
        }
        out.push_str(rest);
        at_width(&out, columns)
    }

    /// Board 27's Hide from bar: every chip but this machine's is a branch that a client's record in DANEEL_HIDDEN takes away; what tmux
    /// reads in a branch (, and }) is escaped, so an alias with them shows as it is.
    #[test]
    fn a_chip_a_client_can_hide() {
        let h = |host, label| HostStatus {
            host,
            label,
            counts: Some(Counts::default()),
            rejected: 0,
            panes: 0,
            error: None,
            age: Some(Duration::from_secs(1)),
            stale: crate::Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let b = bar(
            &[h("host-a", "here"), h("host-b", "a,b}c")],
            Some("host-a"),
            true,
        );
        assert_eq!(b.hosts.matches(HIDES).count(), 1, "{}", b.hosts);
        assert!(
            b.hosts
                .contains("#{?#{m:*␞#{client_pid}.#{client_created} host-b␞*,#{DANEEL_HIDDEN}},,"),
            "{}",
            b.hosts
        );
        assert!(
            b.hosts.contains("a#,b#}c #[nobold]"),
            "escaped in its branch: {}",
            b.hosts
        );
        assert!(plain(&shown(&b.hosts)).contains(" a,b}c "), "{}", b.hosts);
    }

    /// The hosts line is expanded again: a label that got past valid_label with # or % in it is shown as it is, never run or strftimed.
    #[test]
    fn a_label_is_never_a_format() {
        let h = HostStatus {
            host: "host-b",
            label: "a#(x)%Y",
            counts: Some(Counts::default()),
            rejected: 0,
            panes: 0,
            error: None,
            age: Some(Duration::from_secs(1)),
            stale: crate::Stale::DEFAULT,
            down: None,
            utc: 0,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let b = bar(&[h], Some("host-a"), true);
        assert!(
            b.hosts.contains("a##(x)%%Y #[nobold]") && !b.hosts.contains("a#(x)"),
            "{}",
            b.hosts
        );
    }

    /// What tmux draws of it, for lines with no formats in them.
    pub(crate) fn plain(s: &str) -> String {
        let mut out = String::new();
        let mut rest = s;
        while let Some((before, after)) = rest.split_once("#[") {
            out.push_str(before);
            rest = after.split_once(']').expect("closed").1;
        }
        out + rest
    }

    /// Board 24, "count goes up": the digit that rose in bold, the others as they were, the width the same; a 0 never.
    #[test]
    fn a_count_that_rose_is_bold() {
        let c = Counts {
            idle: 0,
            working: 3,
            done: 0,
            error: 2,
            blocked: 1,
        };
        let plainly = counts(c, true, [false; 4]);
        let bolder = counts(c, true, [false, true, true, false]);
        assert!(bolder.contains("#[bold]2#[nobold]"), "{bolder}");
        assert_eq!(
            bolder.matches("#[bold]").count(),
            plainly.matches("#[bold]").count() + 1,
            "the 0 of done is not bold"
        );
        assert_eq!(plain(&bolder), plain(&plainly));
    }

    /// Each count a range of its own, from the blank before it (tmux 3.7b draws a border between ranges one cell late), and the end of the pill the
    /// bar's own (`daneel`): nothing of it is a place where a click does nothing.
    #[test]
    fn each_count_is_a_click_of_its_own() {
        let c = counts(
            Counts {
                idle: 0,
                working: 3,
                done: 2,
                error: 0,
                blocked: 1,
            },
            true,
            [false; 4],
        );
        let at = |r: &str| c.find(&format!("#[range=user|{r}]")).expect(r);
        let ranges = [
            "daneel-asks",
            "daneel-error",
            "daneel-done",
            "daneel-working",
            "daneel",
        ]
        .map(at);
        assert!(ranges.is_sorted(), "{c}");
        for r in &ranges[1..4] {
            assert!(
                c[*r..].split_once(']').expect("closed").1.starts_with(' '),
                "{c}"
            );
        }
        assert!(!c.contains("norange"), "{c}");
    }

    #[test]
    fn the_counts_are_always_as_wide() {
        let ns = [0, 1, 9, 10, 99, 100, 12_345];
        for i in 0..ns.len().pow(4) {
            let [blocked, error, done, working] = [0, 1, 2, 3].map(|d| ns[i / 7usize.pow(d) % 7]);
            let c = Counts {
                idle: 3,
                working,
                done,
                error,
                blocked,
            };
            let text = plain(&counts(c, true, [false; 4]));
            assert_eq!(text.chars().count(), COUNTS_WIDTH, "{c:?}: {text:?}");
            for mark in ['!', '✗', '✓', '⧗'] {
                assert!(text.contains(mark), "{c:?}: {text:?}");
            }
        }
        for (c, want) in [
            ((0, 0, 0, 0), "!0 ✗0 ✓0 ⧗0"),
            ((1, 1, 1, 3), "!1 ✗1 ✓1 ⧗3"),
            ((2, 0, 10, 12), "!2 ✗0 ✓10 ⧗12"),
            ((2, 10, 10, 12), "!2 ✗10 ✓10 ⧗+"),
            ((100, 0, 0, 1), "!+ ✗0 ✓0 ⧗1"),
        ] {
            let c = Counts {
                idle: 0,
                blocked: c.0,
                error: c.1,
                done: c.2,
                working: c.3,
            };
            assert_eq!(
                plain(&counts(c, true, [false; 4])),
                format!("{:COUNTS_WIDTH$}", format!("\u{e0b6}{want}\u{e0b4}"))
            );
        }
    }

    /// bar.counts_fixed false: the pill alone, no blanks after it; the same marks and numbers.
    #[test]
    fn the_counts_as_wide_as_their_text() {
        for (c, want) in [
            ((0, 0, 0, 0), "!0 ✗0 ✓0 ⧗0"),
            ((2, 10, 10, 12), "!2 ✗10 ✓10 ⧗+"),
        ] {
            let c = Counts {
                idle: 0,
                blocked: c.0,
                error: c.1,
                done: c.2,
                working: c.3,
            };
            assert_eq!(
                plain(&counts(c, false, [false; 4])),
                format!("\u{e0b6}{want}\u{e0b4}")
            );
        }
    }

    #[test]
    fn a_chip_for_every_host() {
        let human = Error::new(Code::HostAuth, "#[fg=red]#(id) %H");
        let gone = Error::new(Code::HostTimeout, "#[fg=red]#(id) %H");
        let far = Error::new(
            Code::HostUnreachable,
            "ssh: connect to host x port 22: #(id) %H",
        );
        let key = Error::new(Code::HostKeyChanged, "x");
        let host = |host, error, age| HostStatus {
            host,
            label: host,
            counts: Some(Counts {
                idle: 5,
                working: 2,
                done: 1,
                error: 0,
                blocked: 1,
            }),
            rejected: 0,
            panes: 0,
            error,
            age: Some(Duration::from_secs(age)),
            stale: Stale::DEFAULT,
            // 16:52:30 UTC, shown an hour east
            down: error.map(|_| 1_797_180_750),
            utc: 3600,
            tick: None,
            back: false,
            asleep: None,
            limits: None,
        };
        let b = bar(
            &[
                host("host-a", None, 0),
                HostStatus {
                    counts: Some(Counts::default()),
                    rejected: 2,
                    panes: 0,
                    ..host("host-b", None, 0)
                },
                host("host-c", Some(&gone), 59),
                host("host-d", Some(&gone), 754),
                // never answered: the word alone
                HostStatus {
                    counts: None,
                    age: None,
                    ..host("host-h", Some(&far), 0)
                },
                host("host-e", Some(&human), 7200),
                host("host-g", Some(&key), 7200),
                HostStatus {
                    counts: None,
                    ..host("host-f", None, 0)
                },
            ],
            Some("host-a"),
            true,
        );
        assert_eq!(
            plain(&shown(&b.hosts)),
            "hosts  host-a here  ! 1 asks · ✓1 unseen · ⧗2 working   host-b ● ?2   host-c ◐ since 17:52 !1 ✓1 ⧗2 · stale   host-d · off since 17:52   host-h ◐ since 17:52 unreachable   host-e ⚠ auth   host-g ⚠ host key   host-f … "
        );
        // Board Legend: ◐ only while it retries; stale counts dim, no colour of a state (they may be wrong); ⚠ (a person must fix it) in the
        // asks' colour, never `!`, which is an agent that asks.
        let shown_hosts = shown(&b.hosts);
        let part = |from: &str, to: &str| {
            let h = &shown_hosts;
            h[h.find(from).expect("from")..h.find(to).expect("to")].to_owned()
        };
        let dim = format!("fg=#{:06x}", theme::DIM);
        let stale = part("host-c", "host-d");
        for state in [theme::ASKS, theme::DONE, theme::WORKING] {
            let c = format!("fg=#{state:06x}");
            assert!(
                !stale[stale.find('◐').expect("◐") + 3..].contains(&c),
                "stale counts in a state's colour: {stale}"
            );
        }
        assert!(stale.contains(&dim));
        let off = part("host-d", "host-h");
        assert!(
            !shown_hosts.contains("ssh") && !shown_hosts.contains("#(id)"),
            "{shown_hosts}"
        );
        assert!(
            !off.contains('◐') && off.contains(&format!("{dim}]·")),
            "{off}"
        );
        let auth = part("host-e", "host-f");
        assert!(
            auth.contains(&format!("fg=#{:06x}]⚠ auth", theme::ASKS)),
            "{auth}"
        );
        // Those of the hosts that answer, or did until just now.
        assert!(plain(&b.counts).contains("!2 ✗0 ✓2 ⧗4"));
        // Nothing for tmux to run or to fill in: the hosts line is expanded again (#{E:DANEEL_HOSTS}), and its only formats are the hide
        // branches, five #{ each (#{?, #{m:, #{client_pid}, #{client_created}, #{DANEEL_HIDDEN}).
        for s in [&shown(&b.hosts), &b.counts] {
            assert!(
                !s.contains("#(") && !s.contains("#{") && !s.contains('%'),
                "{s}"
            );
        }
        // and the width branch of each chip: #{?, #{e|<|: and #{client_width}
        let width = format!("#{{?#{{e|<|:#{{client_width}},{}}},", super::NARROW);
        assert_eq!(
            b.hosts.matches("#{").count(),
            5 * b.hosts.matches(HIDES).count() + 3 * b.hosts.matches(&width).count(),
            "{}",
            b.hosts
        );
        assert!(!b.hosts.contains("#(") && !b.hosts.contains('%'));
    }

    /// The hosts line, the counts pill and the settings popup are drawn in the installed theme: LIGHT's colours appear, DARK's own colours do not.
    #[test]
    fn the_pushed_bar_follows_the_installed_theme() {
        if !crate::alone("status::tests::the_pushed_bar_follows_the_installed_theme") {
            return;
        }
        use daneel_core::theme::{DARK, DARK_EXTRAS, LIGHT, LIGHT_EXTRAS};
        let _one = crate::THEME.lock().unwrap_or_else(|e| e.into_inner());
        theme::install(&LIGHT, "light", false, false);
        let c = Counts {
            blocked: 1,
            error: 1,
            done: 1,
            working: 1,
            idle: 0,
        };
        let off = Error::new(Code::HostTimeout, "x");
        let host = |error, counts| HostStatus {
            host: "host-b",
            label: "host-b",
            counts,
            rejected: 1,
            panes: 0,
            error,
            age: Some(Duration::from_secs(5)),
            stale: Stale::DEFAULT,
            down: Some(1000),
            utc: 0,
            tick: Some(1067),
            back: true,
            asleep: None,
            limits: None,
        };
        let b = bar(&[host(None, Some(c)), host(Some(&off), None)], None, true);
        let popup = crate::menu::settings_popup("daneel", "bar")
            .argv("c", None, 80)
            .join(" ");
        let all = [b.hosts, b.counts, counts(c, true, [true; 4]), popup].join("\n");
        theme::install(&DARK, "dark", false, false);
        let mut own_dark: Vec<u32> = DARK_EXTRAS.array().to_vec();
        own_dark.extend(theme::TOKENS.iter().filter_map(|t| DARK.get(t)));
        let light: Vec<u32> = theme::TOKENS
            .iter()
            .filter_map(|t| LIGHT.get(t))
            .chain(LIGHT_EXTRAS.array())
            .collect();
        for c in own_dark.iter().filter(|c| !light.contains(c)) {
            assert!(!all.contains(&format!("#{c:06x}")), "{c:06x} in {all}");
        }
        for token in ["counts", "text", "dim"] {
            let c = LIGHT.get(token).expect(token);
            assert!(
                all.contains(&format!("#{c:06x}")),
                "{token} {c:06x} not in {all}"
            );
        }
    }
}
