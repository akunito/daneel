//! docs/img/panel.png is what it should look like.

use crate::model::{Line, Panel, STATES, queued, rank, says};
use daneel_client::panel::{Health, HostPanes, PaneRow};
use daneel_core::{action, theme};
use daneel_term::{BOLD, Frame, Style, columns, rgb};
use std::time::Duration;

const fn ink(fg: u32) -> Style {
    Style {
        fg: rgb(fg),
        bg: 0,
        attrs: 0,
    }
}

const fn bold(s: Style) -> Style {
    Style { attrs: BOLD, ..s }
}

const fn on(s: Style, paper: u32) -> Style {
    Style {
        bg: rgb(paper),
        ..s
    }
}

const TEXT: Style = ink(theme::TEXT);
pub(crate) const WORDS: Style = TEXT;
pub(crate) const DIM: Style = FAINT;
pub(crate) const TROUBLE: Style = ink(theme::ERROR);
pub(crate) const HEAD: Style = bold(TEXT);
const FAINT: Style = ink(theme::DIM);
const OWN: Style = ink(theme::UI);
const WARN: Style = ink(theme::WORKING);
const CHIP: Style = on(bold(ink(theme::GROUND)), theme::ACTIVE);

/// The states that have a mark, by `rank`. A shape each, not only a colour; what asks for somebody is a filled plate.
const MARKS: [(&str, Style); STATES] = [
    ("!", on(bold(ink(theme::GROUND)), theme::ASKS)),
    ("✗", ink(theme::ERROR)),
    ("✓", ink(theme::DONE)),
    ("⧗", ink(theme::WORKING)),
];

/// What each mark means, by `rank` (board Legend). The bar counts them on every machine; a click on one opens this panel with only those.
const LEGEND: [(&str, &str); STATES] = [
    ("asks", "waits for a permission or an answer"),
    ("error", "the agent stopped on a failure"),
    ("done", "finished, not looked at yet; x marks it seen"),
    ("working", "a turn is running"),
];

fn mark(p: &PaneRow) -> (&'static str, Style) {
    if p.snoozed > 0 {
        return ("◷", FAINT);
    }
    rank(p.state).map_or((" ", TEXT), |i| MARKS[i])
}

/// Room for what a pane says, and then for where it is too.
const WIDE: usize = 64;
const WIDER: usize = 100;

impl Panel {
    /// Moves what is shown so that the selected pane is in it, and draws it.
    pub fn render(&mut self, w: usize, h: usize) -> Frame {
        let mut f = Frame::new(w, h);
        if w == 0 || h == 0 {
            return f;
        }
        for y in 0..h {
            f.paint(y, on(TEXT, theme::PANEL));
        }
        let head = if h >= 10 && w >= 30 { 3 } else { 0 };
        let foot = usize::from(h >= 2);
        // 22 rows for 6 lines: the list keeps 16 whatever the preview takes.
        let n = self.preview_lines;
        let look = if n > 0 && h >= 16 + n && !self.help {
            n + 2
        } else {
            0
        };
        let body = h - head - foot - look;
        if head > 0 {
            self.title(&mut f);
            self.search(&mut f, 1);
            rule(&mut f, 2);
        }
        self.page = body;
        if self.help {
            self.help_text(&mut f, head, body);
        } else {
            self.list(&mut f, head, body);
        }
        if look > 0 {
            self.look_at(&mut f, head + body);
        }
        if foot > 0 {
            f.paint(h - 1, on(TEXT, theme::STATUS));
            self.status(&mut f, h - 1, head > 0);
        }
        f
    }

    fn title(&self, f: &mut Frame) {
        f.paint(0, on(TEXT, theme::TITLE));
        let mut x = f.put(1, 0, "daneel", bold(OWN), f.width()) + 2;
        let all = || self.hosts.iter().filter(|h| h.counts());
        // Snoozed: off the queue (board Panel counts it out of "need you", and shows it).
        let need = all().flat_map(|h| &h.panes).filter(|p| queued(p)).count();
        let online = self.hosts.iter().filter(|h| h.health == Health::Ok).count();
        x = f.put(x, 0, &format!("{need} need you"), TEXT, f.width());
        let hosts = self.hosts.len();
        let s = if hosts == 1 { "" } else { "s" };
        let rest = format!(" · {hosts} host{s} · {online} online");
        x = f.put(x, 0, &rest, FAINT, f.width());
        let name = self.own.name.as_deref().unwrap_or_default();
        let here = [("you are on ", FAINT), (name, HEAD), (" ◆", OWN)];
        let here = if name.is_empty() { &here[..0] } else { &here };
        let esc = [("  esc ", TEXT)];
        let parts = || here.iter().chain(&esc);
        let wide = parts().map(|p| columns(p.0)).sum::<usize>();
        if x + 2 + wide <= f.width() {
            let mut x = f.width() - wide;
            for (t, s) in parts() {
                x = f.put(x, 0, t, *s, wide);
            }
        }
    }

    fn search(&self, f: &mut Frame, y: usize) {
        let w = f.width();
        let chips = if w >= 56 { 5 + 2 * STATES + 1 } else { 0 };
        f.put(1, y, "/", bold(OWN), 1);
        let end = w - chips - 1;
        for x in 3..end {
            f.put(x, y, " ", on(TEXT, theme::STATUS), 1);
        }
        let mut room = end.saturating_sub(5);
        let mut x = 4;
        if let Some(h) = &self.only_host {
            x = f.put(x, y, "@", on(OWN, theme::STATUS), room);
            x = f.put(
                x,
                y,
                h,
                on(ink(theme::HOST), theme::STATUS),
                room.saturating_sub(x - 4),
            );
            x += 1;
            room = room.saturating_sub(x - 4);
        }
        if self.typing || !self.filter.is_empty() {
            let x = f.put(x, y, tail(&self.filter, room.saturating_sub(1)), TEXT, room);
            if self.typing {
                f.put(x, y, " ", on(TEXT, theme::TEXT), 1);
            }
        } else if self.only_host.is_none() {
            f.put(x, y, "filter by host, project or state", FAINT, room);
        }
        if chips > 0 {
            let x = end + 1;
            f.put(
                x,
                y,
                " all ",
                if self.only.is_none() { CHIP } else { FAINT },
                5,
            );
            for (i, (m, style)) in MARKS.iter().enumerate() {
                let style = if self.only == Some(i) { CHIP } else { *style };
                f.put(x + 6 + 2 * i, y, m, style, 1);
            }
        }
    }

    fn list(&mut self, f: &mut Frame, above: usize, body: usize) {
        if self.lines.is_empty() {
            let text = match self.trouble {
                Some(t) => t,
                None if self.narrowed() => "nothing matches",
                None => "no machines",
            };
            f.put(1, above, text, FAINT, f.width());
            return;
        }
        // More about the selected one takes a line of its own, below it.
        let more = usize::from(body >= 6 && self.selected().is_some());
        let first = match self.lines.get(self.at.wrapping_sub(1)) {
            Some(Line::Pane { .. }) | None => self.at,
            // With the heading, where that is right above.
            Some(_) if body > 1 => self.at - 1,
            Some(_) => self.at,
        };
        if !self.beyond {
            let last = self.at + more;
            self.top = self.top.min(first).max((last + 1).saturating_sub(body));
        }
        let all = self.lines.len() + more;
        self.top = self.top.min(all.saturating_sub(body));
        // Past an edge with nothing beyond it in sight: the selected one is still on the screen, and the next Enter opens it.
        if self.beyond && self.at >= self.top && self.at + more < self.top + body {
            self.beyond = false;
        }
        let cols = self.columns(f.width());
        for (y, v) in (self.top..all).take(body).enumerate() {
            let y = above + y;
            if more == 1 && v == self.at + 1 {
                if let Some((h, p)) = self.selected() {
                    self.detail(f, y, h, p);
                }
                continue;
            }
            let i = v - usize::from(more == 1 && v > self.at);
            match self.lines[i] {
                Line::Waiting(_) => {
                    let x = f.put(1, y, "NEED YOU", OWN, f.width());
                    // The queue's order (board Panel, Legend "queue"), as much of it as fits: the order the panel, prefix a and the phone share.
                    let order = [
                        " · asks, errors, done · oldest first in each · snoozed last",
                        " · asks, errors, done · oldest first",
                        " · oldest first",
                    ]
                    .into_iter()
                    .find(|o| x + o.chars().count() < f.width())
                    .unwrap_or("");
                    f.put(x, y, order, FAINT, f.width());
                }
                Line::Host(h) => self.heading(f, y, &self.hosts[h]),
                Line::Blank => {}
                Line::Pane {
                    host,
                    pane,
                    waiting,
                } => self.row(f, y, (host, pane), waiting, i == self.at, &cols),
            }
        }
    }

    fn columns(&self, w: usize) -> Columns {
        let mut c = Columns::default();
        for l in &self.lines {
            if let Line::Pane {
                host,
                pane,
                waiting,
            } = *l
            {
                let (h, p) = (&self.hosts[host], &self.hosts[host].panes[pane]);
                if waiting {
                    c.host = c.host.max(h.name.len());
                }
                c.place = c.place.max(columns(&place(h, p)));
                c.path = c.path.max(columns(&self.path(h, p)));
            }
        }
        c.host = c.host.min(w / 4);
        c.place = c.place.min(w / 4).max(8);
        c.path = if w >= WIDER { c.path.min(w / 5) } else { 0 };
        c.text = w >= WIDE;
        c
    }

    fn row(
        &self,
        f: &mut Frame,
        y: usize,
        at: (usize, usize),
        waiting: bool,
        selected: bool,
        c: &Columns,
    ) {
        let (h, w) = (&self.hosts[at.0], f.width());
        let p = &h.panes[at.1];
        let fresh = h.health == Health::Ok;
        let faint = |s: Style| if fresh { s } else { FAINT };
        if selected {
            f.paint(y, on(TEXT, theme::SELECTED));
            f.put(0, y, "◆", OWN, 1);
        }
        let (m, style) = mark(p);
        f.put(2, y, m, style, 1);
        let name = faint(if waiting { HEAD } else { TEXT });
        let mut x = 4;
        if waiting {
            f.put(x, y, &h.name, name, c.host);
            x += c.host + 1;
        }
        let age = self.age(p);
        // Its number last, where the line ends.
        let end = if w > 30 { w - 6 } else { w };
        let place = place(h, p);
        if !c.text {
            f.put(x, y, &place, name, end.saturating_sub(x));
        } else {
            f.put(x, y, &place, name, c.place);
            x += c.place + 2;
            if c.path > 0 && !waiting {
                f.put(x, y, tail(&self.path(h, p), c.path), FAINT, c.path);
                x += c.path + 2;
            }
            let mut end = end;
            if waiting
                && !fresh
                && let Some(a) = h.age
            {
                let t = format!("stale, seen {} ago", ago(a));
                let wide = columns(&t);
                if x + 20 + wide < end {
                    f.put(end - wide, y, &t, FAINT, wide);
                    end -= wide + 2;
                }
            }
            let (what, style) = work(p, waiting, self.now, self.utc_offset);
            f.put(x, y, &what, faint(style), end.saturating_sub(x));
        }
        if let Some(t) = age.filter(|_| w > 30) {
            f.put(w - 1 - t.len(), y, &t, FAINT, 4);
        }
    }

    /// Since the last output.
    fn age(&self, p: &PaneRow) -> Option<String> {
        if p.activity <= 0 {
            return None;
        }
        let s = u64::try_from(self.now - p.activity).unwrap_or(0);
        Some(if s < 60 {
            "now".to_owned()
        } else {
            ago(Duration::from_secs(s))
        })
    }

    /// Where it is comes first, so that nothing a pane says passes for another's.
    fn detail(&self, f: &mut Frame, y: usize, h: &HostPanes, p: &PaneRow) {
        let w = f.width();
        let mut x = f.put(7, y, &h.name, FAINT, w);
        let path = self.path(h, p);
        let age = match self.age(p) {
            Some(a) if a == "now" => "last output now".to_owned(),
            Some(a) => format!("last output {a} ago"),
            None => String::new(),
        };
        // Where there is room, the line above has it.
        let title = if w < WIDE { p.title.as_str() } else { "" };
        for t in [&path, &p.command, &age, title] {
            if !t.is_empty() {
                x = f.put(x, y, " · ", FAINT, w);
                x = f.put(x, y, t, FAINT, w);
            }
        }
    }

    fn path(&self, h: &HostPanes, p: &PaneRow) -> String {
        let own = self.own.name.as_deref() == Some(&h.name);
        let rest = self.own.home.as_deref().filter(|_| own);
        match rest.and_then(|home| p.path.strip_prefix(home)) {
            Some(r) if r.is_empty() || r.starts_with('/') => format!("~{r}"),
            _ => p.path.clone(),
        }
    }

    fn heading(&self, f: &mut Frame, y: usize, h: &HostPanes) {
        let w = f.width();
        let mut x = f.put(1, y, &h.name, HEAD, w) + 1;
        let own = self.own.name.as_deref() == Some(&h.name);
        match &h.health {
            Health::Unknown => {
                x = f.put(x, y, "… not known yet", FAINT, w);
            }
            // A person must fix it (board Legend): ⚠, never `!`, which is an agent that asks.
            Health::Stuck(why) => {
                x = f.put(x, y, "⚠", ink(theme::ASKS), w) + 1;
                x = f.put(x, y, why, FAINT, w);
            }
            Health::Failed(why) => {
                // ◐ while it is tried again and what it said is recent; after that it is off: `·` (board Legend).
                let off = h.age.is_some_and(|a| a >= h.stale.after);
                x = if off {
                    f.put(x, y, "·", FAINT, w) + 1
                } else {
                    f.put(x, y, "◐", WARN, w) + 1
                };
                let seen = match h.age {
                    Some(a) if a < h.stale.after => format!("stale, seen {} ago", ago(a)),
                    Some(a) => format!("off, seen {} ago", ago(a)),
                    None => String::new(),
                };
                if !seen.is_empty() {
                    x = f.put(x, y, &seen, WARN, w);
                    x = f.put(x, y, " · ", FAINT, w);
                }
                x = f.put(x, y, why, FAINT, w);
            }
            Health::Ok => {
                x = f.put(x, y, "●", ink(theme::DONE), w) + 1;
                if own {
                    x = f.put(x, y, "here", FAINT, w) + 1;
                }
                // Where the hosts are asked less often, it may be so no longer.
                if let Some(a) = h.age.filter(|a| a.as_secs() >= 10) {
                    x = f.put(x, y, &format!("{} ago", ago(a)), FAINT, w) + 1;
                }
                if h.server.is_none() {
                    x = f.put(x, y, "no tmux server", FAINT, w) + 1;
                }
                if h.rejected > 0 {
                    x = f.put(x, y, &format!("?{}", h.rejected), FAINT, w);
                }
            }
        }
        // How many there are of each, on the right.
        let mut n = [0; STATES];
        let (mut idle, mut snoozed) = (0, 0);
        for p in &h.panes {
            match rank(p.state) {
                Some(0) if p.snoozed > 0 => snoozed += 1,
                Some(i) => n[i] += 1,
                None => idle += 1,
            }
        }
        let some = n
            .iter()
            .copied()
            .zip(MARKS)
            .chain([(snoozed, ("◷", FAINT)), (idle, ("·", FAINT))]);
        let some: Vec<_> = some
            .filter(|s| s.0 > 0)
            .map(|(n, (m, style))| (m, style, n.to_string()))
            .collect();
        let wide: usize = some.iter().map(|s| 2 + s.2.len()).sum();
        if x + 1 + wide > w {
            return;
        }
        let mut x = w - wide;
        for (i, (m, style, n)) in some.iter().enumerate() {
            x = f.put(x, y, m, *style, 1);
            // Only the mark is on a plate.
            let style = if style.bg == 0 { *style } else { TEXT };
            x = f.put(x, y, n, style, w) + usize::from(i + 1 < some.len());
        }
    }

    /// The last lines of the selected pane.
    fn look_at(&self, f: &mut Frame, y: usize) {
        rule(f, y);
        for i in 1..self.preview_lines + 2 {
            f.paint(y + i, on(TEXT, theme::PREVIEW));
        }
        let w = f.width();
        let Some((h, p)) = self.selected().filter(|_| !self.help) else {
            f.put(1, y + 1, "preview", FAINT, w);
            return;
        };
        let x = f.put(1, y + 1, &format!("preview · {} ", h.name), FAINT, w);
        let x = f.put(x, y + 1, &place(h, p), FAINT, w / 2);
        let Some((server, pane)) = self.local() else {
            f.put(x, y + 1, " · so far only of this machine's panes", FAINT, w);
            return;
        };
        f.put(
            x,
            y + 1,
            &format!(" · last {} lines", self.preview_lines),
            FAINT,
            w,
        );
        if let Some((s, p, lines)) = &self.preview
            && (*s, *p) == (server, pane)
        {
            for (i, l) in lines.iter().enumerate() {
                f.put_styled(1, y + 2 + i, l, w.saturating_sub(2));
            }
        }
    }

    /// The keys, and below them what the marks mean (board Legend), where there is room for it.
    fn help_text(&self, f: &mut Frame, above: usize, body: usize) {
        let mut y = above;
        for (name, keys) in self.keys.all().take(body) {
            let x = f.put(1, y, &keys.join(" "), HEAD, 16);
            let what = action::find(&format!("panel.{name}")).map_or("", |a| a.summary);
            // The registry's words say the default; the panel says what snooze.minutes is.
            let own = (name == "snooze")
                .then(|| what.replace("15 minutes", &format!("{} minutes", self.snooze_minutes)));
            f.put(
                x.max(17) + 1,
                y,
                own.as_deref().unwrap_or(what),
                TEXT,
                f.width(),
            );
            y += 1;
        }
        // The marks, and the snoozed one: with their title where there is room for it.
        // Where room is short, first its title goes, then the blank line before it.
        let marks = LEGEND.len() + 1;
        let room = (above + body).saturating_sub(y);
        if room < marks {
            return;
        }
        if room > marks {
            y += 1;
        }
        if room > marks + 1 {
            f.put(1, y, "the marks, here and in the bar", FAINT, f.width());
            y += 1;
        }
        let says = format!(
            "{} minutes off the queue; shown here only; z",
            self.snooze_minutes
        );
        let snoozed = (("◷", FAINT), ("snoozed", says.as_str()));
        let all = MARKS.iter().copied().zip(LEGEND).chain([snoozed]);
        for ((m, st), (word, says)) in all {
            let x = f.put(1, y, m, st, 2) + 1;
            let x = f.put(x, y, word, HEAD, 9);
            f.put(x.max(12) + 1, y, says, TEXT, f.width());
            y += 1;
        }
    }

    /// `has`: there is a line for the filter elsewhere.
    fn status(&self, f: &mut Frame, y: usize, has: bool) {
        let w = f.width();
        let mut x = 1;
        if !has && (self.typing || !self.filter.is_empty()) {
            x = f.put(x, y, "/", bold(OWN), w);
            if self.typing {
                x = f.put(x, y, tail(&self.filter, w.saturating_sub(x + 1)), TEXT, w);
                f.put(x, y, " ", on(TEXT, theme::TEXT), 1);
                return;
            }
            x = f.put(x, y, &self.filter, TEXT, w / 2) + 2;
        }
        // Where the list would be it says so too, when there is none.
        let what = self
            .message
            .as_deref()
            .or(self.trouble.filter(|_| !self.lines.is_empty()));
        if let Some(t) = what {
            f.put(x, y, t, WARN, w);
            return;
        }
        if self.help {
            f.put(x, y, "any key goes back", FAINT, w);
            return;
        }
        // In this order, as many as there is room for; never without the last.
        // Board Panel's footer, of what is built: ⏎ open · x seen · z snooze · / filter · ! state · ? keys · ←→ hosts. As many as there is
        // room for, in this order; never without the keys.
        let all = [
            ("open", "open"),
            ("seen", "seen"),
            ("snooze", "snooze"),
            ("filter", "filter"),
            ("state", "state"),
        ];
        let width = |k: &str, label: &str| columns(k) + 1 + label.len();
        let help = self.key_of("help");
        let last = width(&help, "keys");
        for (name, label) in all {
            let k = self.key_of(name);
            if !k.is_empty() && x + width(&k, label) + 3 + last < w {
                x = hint(f, x, y, &k, label);
            }
        }
        if !help.is_empty() {
            x = hint(f, x, y, &help, "keys");
        }
        let hosts = self.key_of("next_group");
        if !hosts.is_empty() && x + width(&hosts, "hosts") < w {
            hint(f, x, y, &hosts, "hosts");
        }
    }

    /// The key of something, as it is shown; empty: it has none.
    fn key_of(&self, name: &str) -> String {
        let keys = |n: &str| {
            self.keys
                .all()
                .find(|(k, _)| *k == n)
                .map_or(&[][..], |k| k.1)
        };
        let has = |n: &str, k: &str| keys(n).iter().any(|x| x == k);
        if name == "next_group" && has("next_group", "Right") && has("prev_group", "Left") {
            return "←→".to_owned();
        }
        match keys(name).first().map_or("", String::as_str) {
            "Enter" => "⏎".to_owned(),
            k => k.to_owned(),
        }
    }
}

fn hint(f: &mut Frame, x: usize, y: usize, key: &str, label: &str) -> usize {
    let x = f.put(x, y, key, HEAD, f.width());
    f.put(x + 1, y, label, FAINT, f.width()) + 3
}

/// A line across.
fn rule(f: &mut Frame, y: usize) {
    for x in 0..f.width() {
        f.put(x, y, "─", ink(theme::LINE), 1);
    }
}

#[derive(Default)]
struct Columns {
    host: usize,
    place: usize,
    path: usize,
    text: bool,
}

/// The number and the name of its window, and the session where there are several.
fn place(h: &HostPanes, p: &PaneRow) -> String {
    if h.panes.iter().any(|o| o.session != p.session) {
        format!("{}:{} {}", p.session, p.window, p.window_name)
    } else {
        format!("{} {}", p.window, p.window_name)
    }
}

const SHELLS: [&str; 7] = ["sh", "bash", "zsh", "fish", "dash", "ksh", "nu"];

/// What goes on in it.
fn work(p: &PaneRow, waiting: bool, now: i64, offset: i64) -> (String, Style) {
    // Agents put a mark of their own before the title.
    let title = match p.title.split_once(' ') {
        Some((m, rest)) if m.chars().count() == 1 && !m.is_ascii() => rest,
        _ => &p.title,
    };
    let Some(s) = p.state else {
        // Many programs leave the title of the shell before.
        return if SHELLS.contains(&p.command.as_str()) {
            ("shell".to_owned(), FAINT)
        } else {
            (p.command.clone(), TEXT)
        };
    };
    let (what, why) = says(s);
    let title = if title.is_empty() { &p.command } else { title };
    let t = if waiting && p.snoozed > 0 {
        // Board Panel: "asks a question · snoozed 15 m, back at 17:05".
        let left = ((p.snoozed - now).max(0) + 59) / 60;
        let at = (p.snoozed + offset).rem_euclid(86_400) / 60;
        format!(
            "{what}{why} · snoozed {left} m, back at {:02}:{:02} · {title}",
            at / 60,
            at % 60
        )
    } else if waiting {
        format!("{what}{why} · {title}")
    } else if p.command == "claude" || *title == p.command {
        title.to_owned()
    } else {
        format!("{} · {title}", p.command)
    };
    (t, TEXT)
}

/// How long ago.
fn ago(age: Duration) -> String {
    let s = age.as_secs();
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        3600..86_400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86_400),
    }
}

/// The end of a text, in so many columns.
fn tail(s: &str, max: usize) -> &str {
    let mut from = 0;
    while columns(&s[from..]) > max && from < s.len() {
        from += s[from..].chars().next().map_or(1, char::len_utf8);
    }
    &s[from..]
}

#[cfg(test)]
mod tests {
    use crate::model::{Own, Panel};
    use daneel_client::panel::from_wire;
    use daneel_core::keymap::Keymap;

    fn text(p: &mut Panel, w: usize, h: usize) -> String {
        let f = p.render(w, h);
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// panel.preview_lines: as many lines as it says, none with 0, and the list keeps its 16 rows.
    #[test]
    fn the_preview_is_as_long_as_the_setting() {
        let answer = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[{"session":"s","window":1,"pane_id":1,"window_name":"w1","command":"claude","state":"blocked","path":"/","title":"t","activity":5}]}]}"#;
        let panel = |n: usize| {
            let mut p = Panel::new(
                Keymap::preset("default").expect("there is one"),
                Own {
                    name: Some("host-a".to_owned()),
                    home: None,
                },
            );
            p.preview_lines = n;
            p.news(
                from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
                0,
            );
            p
        };
        let shown = |n: usize, h: usize| text(&mut panel(n), 80, h);
        assert!(shown(6, 22).contains("last 6 lines"), "{}", shown(6, 22));
        assert!(!shown(0, 24).contains("preview"), "{}", shown(0, 24));
        assert!(shown(3, 19).contains("last 3 lines"), "{}", shown(3, 19));
        assert!(
            !shown(3, 18).contains("preview"),
            "too short: the list first"
        );
        // A preview of 20 lines in 22 rows would leave no list: none is drawn, and nothing underflows.
        assert!(!shown(20, 22).contains("preview"));
        let mut p = panel(3);
        p.look(1, 1, "a\nb\nc\nd\ne\n");
        assert_eq!(p.preview.as_ref().map(|(_, _, l)| l.len()), Some(3));
    }
}
