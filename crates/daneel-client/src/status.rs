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
#[derive(PartialEq)]
pub(crate) struct Bar {
    /// `COUNTS_WIDTH` columns, so that what comes after it never moves; with `bar.counts_fixed` false, as wide as its text.
    pub counts: String,
    pub hosts: String,
    /// The asks that are snoozed, for the tabs to show ◷: ` %5 host-b/PID-START/7 `, this machine's by pane id, another's as a tab's
    /// `@daneel_target` names it; blanks around each, for `#{m:* KEY *,…}`.
    pub snoozed: String,
    /// What the counts are: asks, errors, done, working (the order they are drawn in), for what has gone up (board 24).
    pub total: [usize; 4],
    /// A chip says `◐ m:ss` (`ticks`): the service wakes at its next step.
    pub ticking: bool,
    /// hosts.<n>.alias for the view tabs (DANEEL_ALIASES), filled in by the service.
    pub aliases: String,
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

pub(crate) fn bar(hosts: &[HostStatus], own: Option<&str>, fixed: bool) -> Bar {
    let b = bar_of(hosts, own, fixed, false);
    if b.hosts.len() <= HOSTS_MAX {
        return b;
    }
    // Too many hosts for the wide chips: name and glyph at every width (the pill has the counts) rather than a line that tmux refuses,
    // which would leave the old one on the bar for good.
    bar_of(hosts, own, fixed, true)
}

fn bar_of(hosts: &[HostStatus], own: Option<&str>, fixed: bool, lean: bool) -> Bar {
    let mut total = Counts::default();
    let mut chips = format!("{}hosts", ink(theme::dim(), theme::status()));
    // columns the wide chips take (80 and more) and what a calm one adds from ROOMY: where the offer below has to fit beside them
    let (mut wide_w, mut calm_w) = (0, 0);
    for (i, h) in hosts.iter().enumerate() {
        if let (Some(c), true) = (
            h.counts,
            h.error.is_none() || (h.stale.counts && is_stale(h)),
        ) {
            total.add(c);
        }
        chips.push_str(&ink(theme::text(), theme::status()));
        // Board 27: a click on a chip is for its host (bar.nix: left, its panel; right, its menu). A range's name has room for a few
        // bytes, so the host's place in the bar (`daneel menu host @N`); written before the blank, as the counts' (tmux 3.7b's border
        // between two ranges is one cell late).
        let here = own == Some(h.host);
        let (head, label) = head(h, i + 1);
        let mut one = label.clone();
        let mut calm = String::new();
        chip(&mut one, h, here, &mut calm);
        wide_w += plain_width(&head) + plain_width(&one);
        calm_w += plain_width(&calm);
        // board 48: under 80 columns a chip is the name and a glyph (the counts are in the pill). One branch per client, as the hidden one,
        // and around the part that differs only: the head is the same (the line has a limit). The commas and braces of each variant are
        // written #, and #} for it, and the hidden branch holds it without more of them.
        let mut short = label;
        short_chip(&mut short, h);
        // board 43: a calm host says so where there is room for the words (ROOMY columns): one more branch in the wide one
        let wide = if lean {
            escaped(&short)
        } else if calm.is_empty() {
            escaped(&one)
        } else {
            format!(
                "#{{?#{{e|>=|:#{{client_width}},{ROOMY}}},{},{}}}",
                escaped(&format!("{one}{calm}")),
                escaped(&one)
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
    }
    // boards 42 B and 43 B: this machine alone says so, and offers the setup at its hosts (bar.nix: a click on user|setup); board 43's
    // words (42's "no other host watched yet" says the same)
    // Only where there is room for it: the offer's own width and the chips' beside the other columns of the bar (this machine's
    // name, the clock; a fixed 100 let it push them out once the chip had three or four states), as a branch per client: a , in its
    // styles is written #, there. From ROOMY the chip is longer by its calm words: when that moves the threshold past ROOMY, the
    // offer is out between the two.
    if !hosts.is_empty() && hosts.iter().all(|h| own == Some(h.host)) {
        let offer = format!(
            "{} · no other host watched yet · {}#[range=user|setup]+ add a host#[norange]",
            ink(theme::dim(), theme::status()),
            ink(theme::text(), theme::status())
        );
        let (at, roomy_at) = {
            let w =
                OFFER_OTHER + own.map_or(0, daneel_term::columns) + plain_width(&offer) + wide_w;
            (w.max(OFFER_MIN), (w + calm_w).max(OFFER_MIN))
        };
        let offer = offer.replace(',', "#,");
        let _ = if at >= ROOMY || roomy_at <= ROOMY {
            write!(
                chips,
                "#{{?#{{e|>=|:#{{client_width}},{}}},{offer},}}",
                if at >= ROOMY { roomy_at } else { at }
            )
        } else {
            write!(
                chips,
                "#{{?#{{e|>=|:#{{client_width}},{ROOMY}}},#{{?#{{e|>=|:#{{client_width}},{roomy_at}}},{offer},}},#{{?#{{e|>=|:#{{client_width}},{at}}},{offer},}}}}"
            )
        };
    }
    chips.push_str("#[default]");
    Bar {
        counts: counts(total, fixed, [false; 4]),
        hosts: chips,
        snoozed: String::new(),
        total: [total.blocked, total.error, total.done, total.working],
        ticking: hosts.iter().any(ticks),
        aliases: String::new(),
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
        && h.down.is_some()
        && is_stale(h)
        && h.error.is_some_and(|e| !e.needs_person())
}

/// `! 1 asks · ⧗2 working`, or without words. `stale`: all in DIM and no plate, as numbers that may no longer be true (board Legend).
fn marks(out: &mut String, c: Counts, paper: u32, words: bool, stale: bool) {
    let rest = rest_marks();
    let mut first = true;
    for (i, (n, word)) in [
        (c.blocked, "asks"),
        (c.error, "error"),
        (c.done, "unseen"),
        (c.working, "working"),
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

/// The other columns of the bar that the "+ add a host" offer must leave beside this machine's name (the blank before the line, `hosts` and the clock), and the least
/// width it is shown at (from 100, before the chip's own width was counted).
const OFFER_OTHER: usize = 14;
const OFFER_MIN: usize = 100;

/// tmux refuses a command over 16 KB and `bar::show` sends the hosts line with the other variables in one: over this many bytes the chips
/// are the short ones only. Measured: 20 busy hosts with 25-character aliases take 9.6 KB.
const HOSTS_MAX: usize = 12_000;

/// What a text takes on the bar: its `#[…]` styles take nothing, a `#,` or `#}` is one character.
fn plain_width(s: &str) -> usize {
    let (mut n, mut rest) = (0, s);
    while let Some((before, after)) = rest.split_once("#[") {
        n += daneel_term::columns(before);
        rest = after.split_once(']').map_or("", |r| r.1);
    }
    n + daneel_term::columns(rest)
}

/// A text inside a tmux conditional's branch: what tmux reads there (`,` and `}`) is escaped.
fn escaped(s: &str) -> String {
    s.replace(',', "#,").replace('}', "#}")
}

/// What a person has to fix on a host, in a word or two (board Legend: auth, host key, no agent, version); `daneel doctor` says more.
pub(crate) fn human_word(code: Code) -> &'static str {
    match code {
        Code::HostAuth => "auth",
        Code::HostKeyUnknown | Code::HostKeyChanged => "host key",
        Code::TmuxDown => "no tmux",
        Code::AgentMissing => "no agent",
        Code::AgentProtocol => "version",
        c => c.name(),
    }
}

fn fail_word(code: Code) -> &'static str {
    match code {
        Code::HostUnreachable => "unreachable",
        Code::HostTimeout => "timed out",
        _ => "no answer",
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
        (Some(e), _) => {
            let stale = is_stale(h);
            // Board 24: ◐ while it is tried again and what it said is recent, its counts dim; after stale.after_s it is off, `·` and no counts.
            // How long (`ticks`), or since when.
            let off = !stale && h.age.is_some();
            let since = h.down.map(|d| crate::clock::hm(d.max(0) as u64, h.utc));
            let _ = match (off, &since) {
                (true, Some(t)) => write!(out, "{}· off since {t} ", of(theme::dim())),
                (true, None) => write!(out, "{}· off ", of(theme::dim())),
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
                        "{}{} {}since {t}",
                        of(theme::working()),
                        theme::glyph("◐"),
                        of(theme::dim())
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
                Some(0..60) => write!(out, " {}· stale ", of(theme::dim())),
                Some(s) => write!(out, " {}· stale, seen {}m ago ", of(theme::dim()), s / 60),
            };
        }
        (None, None) => {
            let _ = write!(out, "{}… ", of(theme::dim()));
        }
        (None, Some(c)) => {
            if own {
                let _ = write!(out, "{}here ", of(theme::dim()));
            } else {
                let _ = write!(out, "{}● ", of(theme::done()));
            }
            marks(out, c, paper, true, false);
            // board 43: a calm host says so
            if c.blocked + c.error + c.done + c.working == 0 && h.rejected == 0 {
                let said = if c.idle > 0 || h.panes > 0 {
                    "nothing running"
                } else {
                    "nothing open"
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
        // this machine alone: said, and the setup offered as a range of its own
        let alone = shown(&bar(&[ok("host-a")], Some("host-a"), true).hosts);
        assert!(
            alone.contains(" · no other host watched yet · ")
                && alone.contains("#[range=user|setup]+ add a host#[norange]"),
            "{alone}"
        );
        // only where there is room (re-audit), and a , of its styles written #, inside the branch
        let at = offer_gate(&alone).expect("gate");
        let offer = &alone[at + 33..];
        assert!(
            offer.matches(",bg=").count() == offer.matches("#,bg=").count()
                && offer.contains("#,bg="),
            "{offer}"
        );
        assert!(!shown(&bar(&[], Some("host-a"), true).hosts).contains("add a host"));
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

    /// Board 42 B: the "+ add a host" offer is shown only where the chip and the offer fit beside the rest of the bar: a chip with all four
    /// states takes more room than a calm one, so its gate is further right (it was 100 for both, the offer 44 columns).
    #[test]
    fn the_offer_waits_for_the_room_the_chip_takes() {
        let own = |counts| HostStatus {
            host: "host-a",
            label: "host-a",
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
        };
        let gate = |c| {
            let b = bar(&[own(c)], Some("host-a"), true);
            let g = offer_gate(&b.hosts).expect("gate");
            // the gate that decides below ROOMY: the last of the offer's, ahead of its words
            let words = b.hosts.find("no other host watched yet").expect("offer");
            let n = &b.hosts[..words];
            let n = &n[n.rfind("client_width},").expect("gate") + 14..];
            let n: usize = n[..n.find('}').expect("end")].parse().expect("a width");
            let chip = plain(&at_width(&b.hosts[..g], 100)).chars().count() - "hosts".len();
            let offer = " · no other host watched yet · + add a host"
                .chars()
                .count();
            (n, chip, offer)
        };
        let busy = Counts {
            blocked: 1,
            error: 1,
            done: 1,
            working: 1,
            ..Counts::default()
        };
        let (calm_at, calm_chip, offer) = gate(Counts::default());
        let (busy_at, busy_chip, _) = gate(busy);
        assert!(offer > 40, "the offer is about 44 columns: {offer}");
        // not later than it fits (second audit N4: 50 columns kept for some 20 hid it at 120 beside 70 blank ones)
        assert_eq!(calm_at, 100);
        assert!(
            busy_at > calm_at && busy_at <= 25 + offer + busy_chip,
            "{busy_at} {busy_chip} {offer}"
        );
        assert!(
            busy_at >= 14 + "host-a".len() + offer + busy_chip,
            "{busy_at} {busy_chip} {offer}"
        );
        assert!(calm_chip < busy_chip);
    }

    /// Third audit D1: the rest of the bar has this machine's whole name in it; a fixed 20 columns let the offer cover a longer one's end.
    #[test]
    fn the_offer_leaves_room_for_a_long_name() {
        for name in ["me", "host-a", "a-name-of-20-letters", "日本語の名前"] {
            let own = HostStatus {
                host: name,
                label: name,
                counts: Some(Counts {
                    blocked: 1,
                    working: 2,
                    ..Counts::default()
                }),
                rejected: 0,
                panes: 3,
                error: None,
                age: Some(Duration::from_secs(1)),
                stale: Stale::DEFAULT,
                down: None,
                utc: 0,
                tick: None,
                back: false,
            };
            let line = bar(&[own], Some(name), true).hosts;
            for w in 80..200 {
                // the offer's own gates too, each at its width
                let mut line = line.clone();
                let gate = "#{?#{e|>=|:#{client_width},";
                while let Some(at) = line.find(gate) {
                    let n: String = line[at + gate.len()..]
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .collect();
                    let from: usize = n.parse().expect("a width");
                    line = pick(&line, &format!("{gate}{n}}},"), w >= from);
                }
                let t = plain(&at_width(&line, w));
                if t.contains("add a host") {
                    // a blank before it and the clock's 8 columns (nix/tmux/bar.nix)
                    let taken = 1 + daneel_term::columns(&t) + daneel_term::columns(name) + 8;
                    assert!(taken <= w, "{name} at {w}: {taken} taken: {t}");
                }
            }
        }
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
            })
            .collect();
        let b = bar(&rows, Some("host-0"), true);
        assert!(b.hosts.len() <= HOSTS_MAX, "{}", b.hosts.len());
        assert!(!b.hosts.contains("working") && b.hosts.contains("host-39"));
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

    /// Where the gate of the "+ add a host" offer starts (its gate is the last one before the offer's words).
    fn offer_gate(s: &str) -> Option<usize> {
        let words = s.find("no other host watched yet")?;
        let gate = "#{?#{e|>=|:#{client_width},";
        let mut g = s[..words].rfind(gate)?;
        // the offer's two gates, nested: from the outer one
        let roomy = format!("{gate}{}}},", super::ROOMY);
        if s[..g].ends_with(&roomy) {
            g -= roomy.len();
        }
        Some(g)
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
        // the offer after the chips has a gate of its own and is shown as it is
        let cut = offer_gate(&out).unwrap_or(out.len());
        at_width(&out[..cut], columns) + &out[cut..]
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
