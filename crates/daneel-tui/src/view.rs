//! docs/img/panel.png is what it should look like.

use crate::model::{Line, Panel, Peek, Reading, STATES, queued, rank, says};
use daneel_client::panel::{Health, HostPanes, PaneRow, Usage, waits};
use daneel_core::theme;
use daneel_i18n::panelview as pv;
use daneel_i18n::rowmenu::{NOT_BUILT, SAVED_TO};
use daneel_term::{BOLD, Frame, ITALIC, Style, columns, rgb};
use std::borrow::Cow;
use std::time::{Duration, Instant};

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

fn text_style() -> Style {
    ink(theme::text())
}
pub(crate) fn words_style() -> Style {
    text_style()
}
pub(crate) fn dim_style() -> Style {
    faint_style()
}
pub(crate) fn trouble_style() -> Style {
    ink(theme::error())
}
pub(crate) fn head_style() -> Style {
    bold(text_style())
}
pub(crate) fn code_style() -> Style {
    on(bold(ink(theme::ui())), theme::status())
}
pub(crate) fn alarm_style() -> Style {
    bold(ink(theme::error()))
}
fn faint_style() -> Style {
    ink(theme::dim())
}
fn own_style() -> Style {
    ink(theme::ui())
}
fn warn_style() -> Style {
    ink(theme::working())
}
fn chip_style() -> Style {
    on(bold(ink(theme::ground())), theme::active())
}

// Board 29: the row menu in the colours of the bar's tmux menus (menu.rs argv: -S, -s, -H from the same tokens)
/// A row of the selection's menu: its key, its label, why it is dim, whether it is the chosen one.
type SelRow = (
    Cow<'static, str>,
    Cow<'static, str>,
    Option<Cow<'static, str>>,
    bool,
);

fn m_border_style() -> Style {
    on(ink(theme::ui()), theme::status())
}
fn m_title_style() -> Style {
    on(bold(ink(theme::ui())), theme::status())
}
fn m_text_style() -> Style {
    on(text_style(), theme::status())
}
fn m_key_style() -> Style {
    on(bold(ink(theme::ui())), theme::status())
}
fn m_dim_style() -> Style {
    on(faint_style(), theme::status())
}
fn m_why_style() -> Style {
    Style {
        attrs: ITALIC,
        ..m_dim_style()
    }
}
fn m_chosen_style() -> Style {
    on(bold(ink(theme::ground())), theme::active())
}

/// The states that have a mark, by `rank`. A shape each, not only a colour; what asks for somebody is a filled plate.
fn marks() -> [(&'static str, Style); STATES] {
    [
        ("!", on(bold(ink(theme::ground())), theme::asks())),
        (theme::glyph("✗"), ink(theme::error())),
        (theme::glyph("✓"), ink(theme::done())),
        (theme::glyph("⧗"), ink(theme::working())),
    ]
}

fn mark(p: &PaneRow) -> (&'static str, Style) {
    if p.snoozed > 0 {
        return (theme::glyph("◷"), faint_style());
    }
    rank(p.state).map_or((" ", text_style()), |i| marks()[i])
}

/// Room for what a pane says, and then for where it is too.
const WIDE: usize = 64;
const WIDER: usize = 100;
/// The columns a question keeps beside the `⑂` note before the note gives way (`after_words`): less says too little of what is asked.
const QUESTION_LEAST: usize = 12;

/// What follows a row's words (and its review): its agent's question, dim, cut with `…` by the room left before the age and the use
/// cells, then the `⑂` note (same.rs), whole or not at all. Both fit, or the note keeps its room where the question still has QUESTION_LEAST
/// columns (or all of its own, when shorter); else the question alone, since it is what the row asks of the person (`daneel asks` has it
/// whole), and the note only where no question fits. Measured in the frame's cells (`columns`): a wide character is two. Nothing allocated.
fn after_words(
    f: &mut Frame,
    y: usize,
    after: usize,
    end: usize,
    question: Option<&str>,
    note: Option<&str>,
) {
    let room = end.saturating_sub(after + 2);
    let note_w = note.map_or(0, |n| columns(n) + 2);
    let fits = |n: &str| columns(n) <= room;
    let Some(q) = question else {
        if let Some(n) = note.filter(|n| fits(n)) {
            f.put(after + 2, y, n, faint_style(), room);
        }
        return;
    };
    let need = columns(q).min(QUESTION_LEAST);
    if note.is_some() && room >= need + note_w {
        let at = f.put(after + 2, y, q, faint_style(), room - note_w);
        if let Some(n) = note {
            f.put(at + 2, y, n, faint_style(), note_w - 2);
        }
    } else if room >= need {
        f.put(after + 2, y, q, faint_style(), room);
    } else if let Some(n) = note.filter(|n| fits(n)) {
        f.put(after + 2, y, n, faint_style(), room);
    }
}

/// A row's use (`3h  12%  24h   8%`, usage.rs in the client) comes in at 80 columns, before the row's age, and only in a panel where some row
/// has numbers (this machine's service reads its transcripts). Under 80 it drops whole: the words keep the room.
const USAGE_WIDE: usize = 80;
const USAGE_W: usize = 17;

/// A share in hundredths of a percent, as a row says it: `<1%` for what rounds to nothing but is not.
fn percent(bp: u16) -> String {
    match bp {
        0 => "0%".to_owned(),
        1..50 => "<1%".to_owned(),
        _ => format!("{}%", (u32::from(bp) + 50) / 100),
    }
}

/// The row's two cells, `USAGE_W` wide: `…` while the service reads, `—` where there is no number.
fn usage_cells(u: Usage) -> String {
    let (a, b) = match u {
        Usage::Share { h3, h24 } => (percent(h3), percent(h24)),
        Usage::Wait => ("…".to_owned(), "…".to_owned()),
        Usage::None => ("—".to_owned(), "—".to_owned()),
    };
    format!("3h {a:>4}  24h {b:>4}")
}

impl Panel {
    /// Moves what is shown so that the selected pane is in it, and draws it.
    pub fn render(&mut self, w: usize, h: usize) -> Frame {
        self.w = w;
        if self.until.is_some_and(|u| Instant::now() >= u) {
            self.message = None;
            self.until = None;
        }
        let mut f = Frame::new(w, h);
        self.rows.clear();
        self.rows.resize(h, None);
        self.menu_rows.clear();
        self.menu_box = None;
        if w == 0 || h == 0 {
            return f;
        }
        if too_small(w, h) {
            return small(w, h);
        }
        for y in 0..h {
            f.paint(y, on(text_style(), theme::panel()));
        }
        // board 48: under 80 columns the filter row shows only while a filter is typed or set
        let search = w >= 80
            || self.typing
            || self.narrowed()
            || self.help
            || self.missed_open
            || self.ended_open;
        let head = if h >= 10 && w >= 30 {
            2 + usize::from(search)
        } else {
            0
        };
        let foot = usize::from(h >= 2);
        // 22 rows for 6 lines: the list keeps 16 whatever the preview takes. Under 80 columns there is no room for it.
        let mut look = if self.preview_drawn(w, h) {
            self.preview_lines + 2
        } else {
            0
        };
        // an order's card grows to hold its whole text, while the list keeps CARD_LEAVES rows
        if look > 0
            && let Some(o) = self.order_selected()
        {
            let want = self.card_rows(o, w) + 1;
            look = look.max(want.min((h - head - foot).saturating_sub(CARD_LEAVES)));
        }
        let body = h - head - foot - look;
        if head > 0 {
            self.title(&mut f);
            if search {
                self.search(&mut f, 1);
            }
            rule(&mut f, head - 1);
        }
        self.page = body;
        if self.help {
            self.help_text(&mut f, head, body);
        } else if self.missed_open {
            self.missed_list(&mut f, head, body);
        } else if self.ended_open {
            self.ended_list(&mut f, head, body);
        } else {
            self.list(&mut f, head, body);
        }
        if look > 0 {
            self.look_at(&mut f, head + body);
        }
        if self.help {
            self.rows.fill(None);
        } else if !self.missed_open && !self.ended_open {
            self.row_menu(&mut f, head);
            self.sel_menu_box(&mut f);
        }
        // the row menu may take the footer's row (row_menu): then it is not drawn over the box
        if foot > 0 && self.menu_box.is_none_or(|b| b.1 < h - 1) {
            f.paint(h - 1, on(text_style(), theme::status()));
            match &self.renaming {
                Some((_, edit)) => {
                    let line = edit.render(w);
                    let cells: Vec<(char, Style)> =
                        line.row(0).iter().map(|c| (c.ch, c.style)).collect();
                    f.put_styled(0, h - 1, &cells, w);
                }
                None => self.status(&mut f, h - 1, head > 0),
            }
        }
        f
    }

    /// The selected row's detail line: 1 where the body has 6 rows or more, and the panel 56 columns (board 48 draws no third line under it).
    pub(crate) fn detail_rows(&self, body: usize, w: usize) -> usize {
        usize::from(body >= 6 && w >= 56 && self.selected().is_some())
    }

    /// Whether the preview is drawn: some lines asked for, 80 columns or more, tall enough for them, and not the help. One predicate for
    /// `render` and run.rs, which must not capture what is not drawn.
    pub(crate) fn preview_drawn(&self, w: usize, h: usize) -> bool {
        self.preview_lines > 0
            && w >= 80
            && h >= 16 + self.preview_lines
            && !self.help
            && !self.missed_open
            && !self.ended_open
    }

    /// Board 29: the selected pane's menu, a box over the list under its row, or above it where there is no room below. Where neither has
    /// room, first the lines between groups go; where it still does not fit, it lies over its row and shows the items around the chosen one.
    /// Board 30: an open submenu takes the box's place.
    fn row_menu(&mut self, f: &mut Frame, above: usize) {
        use crate::rowmenu::{ITEMS, label};
        let (Some(m), Some((h, p))) = (&self.menu, self.selected()) else {
            return;
        };
        let key = |d| {
            let k = self.key_of(daneel_core::keymap::name(d));
            if k == "Space" { "spc".to_owned() } else { k }
        };
        // this level's rows (None: a line between groups) and the chosen one
        let (title, all, chosen): (String, Vec<Option<ItemText>>, usize) = match m.sub {
            Some((sub, key)) => {
                let items = self.sub_items(sub);
                let at = Self::sub_place(&items, key);
                let rows = items
                    .into_iter()
                    .map(|it| {
                        it.map(|it| {
                            (
                                it.key.to_owned(),
                                it.label,
                                it.why.or((it.key.is_empty()).then_some(Cow::Borrowed(""))),
                            )
                        })
                    })
                    .collect();
                (self.sub_title(sub), rows, at)
            }
            None => {
                let found = daneel_client::menu::state_of(h, self.own.name.as_deref());
                let asleep = match (found, h.asleep_since) {
                    (daneel_client::menu::HostState::Asleep, Some(t)) => {
                        daneel_client::menu::asleep_since(t)
                    }
                    _ => String::new(),
                };
                let state = match found {
                    daneel_client::menu::HostState::Asleep => asleep.as_str(),
                    daneel_client::menu::HostState::Off => daneel_i18n::rowmenu::OFF.get(),
                    daneel_client::menu::HostState::Reconnecting => {
                        daneel_i18n::rowmenu::RECONNECTING.get()
                    }
                    daneel_client::menu::HostState::Auth => {
                        daneel_i18n::rowmenu::PERSON_MUST_FIX.get()
                    }
                    _ if p.snoozed > 0 => daneel_i18n::rowmenu::SNOOZED.get(),
                    _ => p.state.map_or("", |s| says(s).0),
                };
                let title = if state.is_empty() {
                    format!(" {} {} {} ", self.label(&h.name), p.window, p.window_name)
                } else {
                    format!(
                        " {} {} {} · {state} ",
                        self.label(&h.name),
                        p.window,
                        p.window_name
                    )
                };
                let rows = ITEMS
                    .iter()
                    .map(|d| {
                        d.map(|d| {
                            (
                                key(d),
                                label(d, p, self.snooze_minutes, self.label(&h.name)),
                                // a left-out item's reason is never drawn: not built
                                if self.hidden(d, h) {
                                    None
                                } else {
                                    self.why_not(d)
                                },
                            )
                        })
                    })
                    .collect();
                (title, rows, m.at)
            }
        };
        let rows = f.height().saturating_sub(1);
        // where the list drew the selected row (a banner moves the list down: audits of 5d5013c)
        let sel = self
            .rows
            .iter()
            .position(|r| *r == Some(self.cur.at()))
            .unwrap_or_else(|| {
                above
                    + self
                        .line_offset(self.cur.at(), f.width())
                        .saturating_sub(self.top)
            });
        // the selected row's lines under it (a queue row's second line, the detail line) are part of the row: the box goes below them
        // (hand check D4: it covered it), except the last resort before Over, `MenuPlace::Low`, which covers them and never the row
        let n = self
            .rows
            .iter()
            .skip(sel)
            .take_while(|r| **r == Some(self.cur.at()))
            .count();
        let last = sel + n.saturating_sub(1);
        // an item left out for this host (rowmenu `hidden`), by its place in ITEMS; a submenu leaves none out
        let gone = |i: usize| {
            m.sub.is_none()
                && ITEMS
                    .get(i)
                    .copied()
                    .flatten()
                    .is_some_and(|d| self.hidden(d, h))
        };
        let gone_n = (0..all.len()).filter(|&i| gone(i)).count();
        let full = all.len() - gone_n + 2;
        let compact = all.iter().flatten().count() - gone_n + 2;
        let footer = usize::from(f.height() >= 2);
        let (lines, place, room) = menu_place(full, compact, sel, last, rows, footer);
        let mut shown: Vec<usize> = (0..all.len())
            .filter(|&i| (lines || all[i].is_some()) && !gone(i))
            .collect();
        if room == 0 {
            return;
        }
        if shown.len() > room {
            let pos = shown.iter().position(|&i| i == chosen).unwrap_or(0);
            let start = pos.saturating_sub(room / 2).min(shown.len() - room);
            shown = shown[start..start + room].to_vec();
        }
        let widest = |f: &dyn Fn(&ItemText) -> usize| {
            shown
                .iter()
                .filter_map(|&i| all[i].as_ref())
                .map(f)
                .max()
                .unwrap_or(0)
        };
        let kw = widest(&|t| columns(&t.0)).max(3);
        let mut lw = widest(&|t| columns(&t.1));
        let rw = widest(&|t| t.2.as_deref().map_or(0, columns));
        let w = f.width();
        let mut inner =
            (1 + kw + 1 + lw + if rw > 0 { 2 + rw } else { 0 } + 1).max(columns(&title) + 2);
        // A box that does not fit its panel: the reason of a greyed item is never what is lost. The labels of the rows that have one
        // give way (cut with `…`), the other rows may run into that column. A reason may be cut at the box's edge, but keeps at least
        // as many columns as "not built yet" takes, in the language drawn.
        let rwmin = rw.min(columns(NOT_BUILT.get()));
        if rw > 0 && 1 + kw + 1 + lw + 2 + rwmin + 1 + 2 > w {
            let has_why = |t: &ItemText| t.2.as_deref().is_some_and(|r| !r.is_empty());
            let (mut with_why, mut bare) = (0, 0);
            for t in shown.iter().filter_map(|&i| all[i].as_ref()) {
                let n = columns(&t.1);
                if has_why(t) {
                    with_why = with_why.max(n);
                } else {
                    bare = bare.max(n);
                }
            }
            let room = (w.saturating_sub(2 + 1 + kw + 1 + 1 + 2 + rwmin)).max(4);
            lw = with_why.min(room);
            inner = (1 + kw + 1 + lw + 2 + rw + 1)
                .max(1 + kw + 1 + bare + 1)
                .max(columns(&title) + 2);
        }
        let width = (inner + 2).min(w);
        if width < 3 {
            return;
        }
        let x0 = if w >= width + 4 { 2 } else { w - width };
        let height = shown.len() + 2;
        let y0 = match place {
            MenuPlace::Below => last + 1,
            MenuPlace::Above => sel - height,
            MenuPlace::Low(y) => y,
            MenuPlace::Over => rows.saturating_sub(height),
        };
        let end = x0 + width - 1;
        self.menu_box = Some((y0, y0 + height - 1, x0, end));
        self.rows_of = m.sub.map(|s| s.0);
        let across = |f: &mut Frame, y: usize, l: &str, r: &str| {
            f.put(x0, y, l, m_border_style(), 1);
            for x in x0 + 1..end {
                f.put(x, y, "─", m_border_style(), 1);
            }
            f.put(end, y, r, m_border_style(), 1);
        };
        across(f, y0, "╭", "╮");
        f.put(x0 + 2, y0, &title, m_title_style(), width.saturating_sub(4));
        for (n, &i) in shown.iter().enumerate() {
            let y = y0 + 1 + n;
            let Some((k, l, why)) = &all[i] else {
                across(f, y, "├", "┤");
                continue;
            };
            // the line that says where exports go is no item: a click on it is one on the box
            if !k.is_empty() {
                self.menu_rows.push((y, x0, end, i));
            }
            let chosen = i == chosen;
            let paper = if chosen {
                m_chosen_style()
            } else {
                m_text_style()
            };
            f.put(x0, y, "│", m_border_style(), 1);
            for x in x0 + 1..end {
                f.put(x, y, " ", paper, 1);
            }
            f.put(end, y, "│", m_border_style(), 1);
            let inside = end.saturating_sub(x0 + 2);
            let (ks, ls) = match (chosen, why.is_some()) {
                (true, _) => (m_chosen_style(), m_chosen_style()),
                (false, true) => (m_dim_style(), m_dim_style()),
                (false, false) => (m_key_style(), m_text_style()),
            };
            let x = x0 + 2;
            f.put(x, y, k, ks, inside);
            let lx = x + kw + 1;
            let room = end.saturating_sub(lx);
            let kept;
            let l = match l.strip_prefix(SAVED_TO.get()) {
                Some(path) if columns(l) > room => {
                    kept = format!(
                        "{}{}",
                        SAVED_TO.get(),
                        daneel_term::path_fit(path, room.saturating_sub(columns(SAVED_TO.get())))
                    );
                    kept.as_str()
                }
                _ => &l[..],
            };
            let shows_why = why.as_deref().is_some_and(|w| !w.is_empty());
            f.put(lx, y, l, ls, if shows_why { room.min(lw) } else { room });
            if let Some(why) = why.as_deref().filter(|w| !w.is_empty()) {
                let rx = lx + lw + 2;
                f.put(
                    rx,
                    y,
                    why,
                    if chosen {
                        m_chosen_style()
                    } else {
                        m_why_style()
                    },
                    end.saturating_sub(rx),
                );
            }
        }
        across(f, y0 + height - 1, "╰", "╯");
    }

    /// The selection's menu: a box over the list, its bottom on the footer's row above, at the left; its items the door's, a dim one with
    /// why; the chosen rows of other machines said over them.
    fn sel_menu_box(&mut self, f: &mut Frame) {
        use crate::choose::{FORMATS, format_label, key};
        let Some(m) = &self.sel_menu else { return };
        let (_, others) = self.chosen_tabs();
        let mut rows: Vec<Option<SelRow>> = Vec::new();
        // Colour ▸: each line's slot, for its swatch
        let mut swatches: Vec<u8> = Vec::new();
        if let Some(ci) = m.colour {
            for (n, (k, slot, line)) in self.colour_lines().into_iter().enumerate() {
                swatches.push(slot);
                rows.push(Some((Cow::Borrowed(k), Cow::Owned(line), None, n == ci)));
            }
        } else if let Some(fi) = m.export {
            for (n, (k, format)) in FORMATS.iter().enumerate() {
                rows.push(Some((
                    Cow::Borrowed(*k),
                    Cow::Borrowed(format_label(*format)),
                    None,
                    n == fi,
                )));
            }
        } else {
            if others > 0 {
                let said = daneel_i18n::rowmenu::OTHERS_REACHED
                    .fill(&[&others])
                    .to_string();
                rows.push(Some((
                    Cow::Borrowed(""),
                    Cow::Owned(said),
                    Some(Cow::Borrowed("")),
                    false,
                )));
                rows.push(None);
            }
            for it in self.sel_items() {
                rows.push(it.map(|i| {
                    (
                        Cow::Borrowed(key(i)),
                        self.sel_label(i),
                        self.sel_why(i),
                        i == m.at,
                    )
                }));
            }
        }
        let title = self.sel_title();
        let w = f.width();
        let kw = rows
            .iter()
            .flatten()
            .map(|r| columns(&r.0))
            .max()
            .unwrap_or(0)
            .max(3);
        // the items' labels place the reasons: the other machines' line, as long as most, would put them past 88 columns (audit)
        let (lw, ow) = rows.iter().flatten().fold((0, 0), |(l, o), r| {
            if r.2.as_deref() == Some("") {
                (l, o.max(columns(&r.1)))
            } else {
                (l.max(columns(&r.1)), o)
            }
        });
        let rw = rows
            .iter()
            .flatten()
            .map(|r| r.2.as_deref().map_or(0, columns))
            .max()
            .unwrap_or(0);
        let inner = (1 + kw + 1 + lw + if rw > 0 { 2 + rw } else { 0 } + 1)
            .max(1 + kw + 1 + ow + 1)
            .max(columns(&title) + 2);
        let width = (inner + 2).min(w);
        let height = rows.len() + 2;
        let bottom = f.height().saturating_sub(2);
        if width < 3 || height > bottom + 1 {
            return;
        }
        let x0 = if w >= width + 4 { 2 } else { w - width };
        let y0 = bottom + 1 - height;
        let end = x0 + width - 1;
        self.menu_box = Some((y0, y0 + height - 1, x0, end));
        let across = |f: &mut Frame, y: usize, l: &str, r: &str| {
            f.put(x0, y, l, m_border_style(), 1);
            for x in x0 + 1..end {
                f.put(x, y, "─", m_border_style(), 1);
            }
            f.put(end, y, r, m_border_style(), 1);
        };
        across(f, y0, "╭", "╮");
        f.put(x0 + 2, y0, &title, m_title_style(), width.saturating_sub(4));
        for (n, row) in rows.iter().enumerate() {
            let y = y0 + 1 + n;
            let Some((k, l, why, chosen)) = row else {
                across(f, y, "├", "┤");
                continue;
            };
            let paper = if *chosen {
                m_chosen_style()
            } else {
                m_text_style()
            };
            f.put(x0, y, "│", m_border_style(), 1);
            for x in x0 + 1..end {
                f.put(x, y, " ", paper, 1);
            }
            f.put(end, y, "│", m_border_style(), 1);
            let (ks, ls) = match (*chosen, why.is_some()) {
                (true, _) => (m_chosen_style(), m_chosen_style()),
                (false, true) => (m_dim_style(), m_dim_style()),
                (false, false) => (m_key_style(), m_text_style()),
            };
            f.put(x0 + 2, y, k, ks, end.saturating_sub(x0 + 2));
            let lx = x0 + 2 + kw + 1;
            f.put(lx, y, l, ls, end.saturating_sub(lx));
            if let Some(&slot) = swatches.get(n).filter(|&&s| s > 0) {
                let swatch = Style {
                    fg: ink(daneel_client::bar_menu::slot_colour(slot)).fg,
                    ..paper
                };
                f.put(lx, y, "■■■■", swatch, end.saturating_sub(lx).min(4));
            }
            if let Some(why) = why.as_deref().filter(|w| !w.is_empty()) {
                let rx = lx + lw + 2;
                let style = if *chosen {
                    m_chosen_style()
                } else {
                    m_why_style()
                };
                f.put(rx, y, why, style, end.saturating_sub(rx));
            }
        }
        across(f, y0 + height - 1, "╰", "╯");
    }

    fn title(&self, f: &mut Frame) {
        f.paint(0, on(text_style(), theme::title()));
        let mut x = f.put(1, 0, "daneel", bold(own_style()), f.width()) + 2;
        if self.help {
            // board 31's title: what keys these are, and the keys check
            let t = self.help_title(f.width().saturating_sub(x + 8));
            f.put(x, 0, &t, faint_style(), f.width());
            let ex = f.width().saturating_sub(5);
            f.put(ex, 0, "esc ", text_style(), 4);
            return;
        }
        if self.missed_open {
            let n = self.missed_rows.len();
            let t = match self.trouble {
                Some(_) if n == 0 => pv::MISSED.get().to_owned(),
                _ => pv::MISSED_COUNT.fill(&[&n]).to_string(),
            };
            f.put(x, 0, &t, text_style(), f.width());
            let ex = f.width().saturating_sub(5);
            f.put(ex, 0, "esc ", text_style(), 4);
            return;
        }
        if self.ended_open {
            let n = self.ended_rows.len();
            let t = match self.trouble {
                Some(_) if n == 0 => pv::ENDED.get().to_owned(),
                _ => pv::ENDED_COUNT.fill(&[&n]).to_string(),
            };
            f.put(x, 0, &t, text_style(), f.width());
            let ex = f.width().saturating_sub(5);
            f.put(ex, 0, "esc ", text_style(), 4);
            return;
        }
        let all = || self.hosts.iter().filter(|h| h.counts());
        // Snoozed: off the queue (board Panel counts it out of "need you", and shows it).
        let need = all().flat_map(|h| &h.panes).filter(|p| queued(p)).count();
        let online = self.hosts.iter().filter(|h| h.health == Health::Ok).count();
        let unread = daneel_client::panel::not_read(&self.hosts);
        let need = match need {
            // the selection, while there is one: what Esc ends first
            _ if !self.chosen.is_empty() => {
                pv::SELECTED_COUNT.fill(&[&self.chosen.len()]).to_string()
            }
            // not read is not empty (hand check b5b1d7c N6)
            _ if self.trouble == Some(crate::model::ASKING) => pv::ASKING_TITLE.get().to_owned(),
            _ if self.trouble.is_some() && f.width() < 40 => pv::NOT_KNOWN.get().to_owned(),
            _ if self.trouble.is_some() => pv::WHAT_WAITS_NOT_KNOWN.get().to_owned(),
            0 if unread > 0 && unread == self.hosts.len() => pv::ASKING_THE_HOSTS.get().to_owned(),
            0 if unread > 0 && f.width() < 56 => {
                let n = unread as u64;
                pv::NOT_READ_HOSTS.fill(n, &[&n]).to_string()
            }
            // what is not read first; then an order waits, and nothing that says nothing does
            0 => daneel_client::panel::unread_in(&self.hosts, daneel_i18n::now()).map_or_else(
                || match self.inbox.len() {
                    0 => pv::NOTHING_NEEDS_YOU_TITLE.get().to_owned(),
                    n => pv::INBOX_TITLE.fill(&[&n]).to_string(),
                },
                |w| w.into_owned(),
            ),
            n => pv::NEED_YOU_COUNT.fill(n as u64, &[&n]).to_string(),
        };
        x = f.put(x, 0, &need, text_style(), f.width());
        // A narrow panel: just the need, esc on the right; nothing about hosts or online.
        if f.width() < 56 {
            f.put(f.width().saturating_sub(3), 0, "esc", faint_style(), 3);
            return;
        }
        let hosts = self.hosts.len();
        // as much as fits, never cut: the online ones go first
        // board 43: every host online is no news
        let mut rest = if self.trouble.is_some() {
            String::new()
        } else if online == hosts {
            pv::HOSTS_ONLY.fill(hosts as u64, &[&hosts]).to_string()
        } else {
            pv::HOSTS_AND_ONLINE
                .fill(hosts as u64, &[&hosts, &online])
                .to_string()
        };
        let name = self.own.name.as_deref().unwrap_or_default();
        let here = [
            (pv::YOU_ARE_ON.get(), faint_style()),
            (name, head_style()),
            (" ", own_style()),
            (theme::glyph("◆"), own_style()),
        ];
        let here = if name.is_empty() { &here[..0] } else { &here };
        let esc = [("  esc ", text_style())];
        let parts = || here.iter().chain(&esc);
        let wide = parts().map(|p| columns(p.0)).sum::<usize>();
        // the use columns' shares leave out a machine that gave no numbers: said while some machine gives them, and only where it leaves
        // room for this machine's name (audit: it pushed that out up to about 90 columns)
        let counted = self.hosts.iter().filter(|h| h.usage).count();
        if self.trouble.is_none() && counted > 0 && counted < hosts && self.shows_usage(f.width()) {
            let said = pv::USE_OF
                .fill(hosts as u64, &[&counted, &hosts])
                .to_string();
            if x + columns(&rest) + columns(&said) + 2 + wide <= f.width() {
                rest.push_str(&said);
            }
        }
        // esc is the last thing dropped: the counts leave it its three cells and a blank on each side
        let room = f.width().saturating_sub(6);
        while x + columns(&rest) > room
            && let Some(cut) = rest.rfind(" · ")
        {
            rest.truncate(cut);
        }
        if x + columns(&rest) <= room {
            x = f.put(x, 0, &rest, faint_style(), f.width());
        }
        if x + 2 + wide <= f.width() {
            let mut x = f.width() - wide;
            for (t, s) in parts() {
                x = f.put(x, 0, t, *s, wide);
            }
        } else {
            f.put(f.width().saturating_sub(4), 0, "esc", text_style(), 3);
        }
    }

    fn search(&self, f: &mut Frame, y: usize) {
        let w = f.width();
        // the filter does not reach the list of missed ones: its row stays empty
        if self.missed_open && !self.help {
            return;
        }
        // there the ended list says what it is
        if self.ended_open && !self.help {
            let since = self.ended_since();
            let note = if since == 0 {
                Cow::Borrowed(pv::ENDED_NOTE.get())
            } else {
                Cow::Owned(pv::ENDED_NOTE_SINCE.fill(&[&self.clock(since)]).to_string())
            };
            f.put(1, y, &note, faint_style(), w.saturating_sub(1));
            return;
        }
        if self.help {
            // board 31: the same line finds a key or what it does
            f.put(1, y, "/", bold(own_style()), 1);
            for x in 3..w - 1 {
                f.put(x, y, " ", on(text_style(), theme::status()), 1);
            }
            let h = &self.help_state;
            let room = w.saturating_sub(6);
            if h.typing || !h.find.is_empty() {
                let x = f.put(
                    4,
                    y,
                    tail(&h.find, room.saturating_sub(1)),
                    on(text_style(), theme::status()),
                    room,
                );
                if h.typing {
                    f.put(x, y, " ", on(text_style(), theme::text()), 1);
                }
            } else {
                f.put(
                    4,
                    y,
                    daneel_i18n::help::FIND_PROMPT.get(),
                    on(faint_style(), theme::status()),
                    room,
                );
            }
            return;
        }
        let all = pv::ALL_CHIP.get();
        let all_w = columns(all);
        let chips = if w >= 56 { all_w + 2 * STATES + 1 } else { 0 };
        f.put(1, y, "/", bold(own_style()), 1);
        let end = w - chips - 1;
        for x in 3..end {
            f.put(x, y, " ", on(text_style(), theme::status()), 1);
        }
        let mut room = end.saturating_sub(5);
        let mut x = 4;
        if let Some(h) = &self.only_host {
            x = f.put(x, y, "@", on(own_style(), theme::status()), room);
            x = f.put(
                x,
                y,
                h,
                on(ink(theme::host()), theme::status()),
                room.saturating_sub(x - 4),
            );
            x += 1;
            room = room.saturating_sub(x - 4);
        }
        // board 43 C: how many of all are shown, at the end of the field; the filter keeps the rest of it
        let mut count = [0u8; 48];
        let count = if self.narrowed() && self.trouble.is_none() && !self.unread() {
            use std::io::Write as _;
            let mut c = &mut count[..];
            let _ = write!(
                c,
                "{}",
                pv::FILTER_COUNT.fill(&[&self.counted.0, &self.counted.1])
            );
            let n = 48 - c.len();
            std::str::from_utf8(&count[..n]).unwrap_or_default()
        } else {
            ""
        };
        let at = end.saturating_sub(columns(count) + 1);
        let room = if count.is_empty() || at <= x + 2 {
            room
        } else {
            room.min(at - x - 1)
        };
        if self.typing || !self.filter.is_empty() {
            let x = f.put(
                x,
                y,
                tail(&self.filter, room.saturating_sub(1)),
                text_style(),
                room,
            );
            if self.typing {
                f.put(x, y, " ", on(text_style(), theme::text()), 1);
            }
        } else if self.only_host.is_none() {
            let hint = if self.folders.is_empty() {
                pv::FILTER_PLACEHOLDER.get()
            } else {
                pv::FILTER_PLACEHOLDER_GROUPS.get()
            };
            f.put(x, y, hint, faint_style(), room);
        }
        if !count.is_empty() && at > x + 2 {
            f.put(
                at,
                y,
                count,
                on(faint_style(), theme::status()),
                columns(count),
            );
        }
        if chips > 0 {
            let x = end + 1;
            f.put(
                x,
                y,
                all,
                if self.only.is_none() {
                    chip_style()
                } else {
                    faint_style()
                },
                all_w,
            );
            for (i, (m, style)) in marks().iter().enumerate() {
                let style = if self.only == Some(i) {
                    chip_style()
                } else {
                    *style
                };
                f.put(x + all_w + 1 + 2 * i, y, m, style, 1);
            }
        }
    }

    fn list(&mut self, f: &mut Frame, above: usize, body: usize) {
        if self.lines.is_empty() {
            match self.trouble {
                Some(t) => {
                    wrapped(f, 1, above, t, faint_style(), body);
                }
                None if self.narrowed() => self.no_match(f, above, body),
                None => {
                    f.put(1, above, pv::NO_MACHINES.get(), faint_style(), f.width());
                }
            }
            return;
        }
        let w = f.width();
        // board 43: what the list is when there is no agent anywhere, or when no other host answers; then a blank line
        let banner = self.banner();
        let room = w.saturating_sub(2);
        let tall: usize = banner
            .iter()
            .flatten()
            .map(|(t, _)| lines_of(t, room).count())
            .sum();
        // How many screen rows each line takes: a queue row in a panel under 56 columns is two.
        let n = self.lines.len();
        let mut pref = Vec::with_capacity(n + 1);
        pref.push(0);
        for i in 0..n {
            let next = pref[i] + self.line_height(i, w);
            pref.push(next);
        }
        // only over a list that fits whole under it, its detail line too (a long one starts with its first host, whose line says ◐ or ⚠)
        let detail = usize::from(self.selected().is_some());
        let fits = pref[n] + detail + tall < body;
        let (above, body) = if tall > 0 && body >= tall + 4 && fits {
            let mut y = above;
            for (t, s) in banner.iter().flatten() {
                y += wrapped(f, 1, y, t, *s, above + body - y);
            }
            let used = y - above + 1;
            (above + used, body.saturating_sub(used))
        } else {
            (above, body)
        };
        // a page is what the list has left
        self.page = body;
        // More about the selected one takes a line of its own, below it.
        // (under 56 columns a queue row already has its words on a line of their own: board 48 draws no third)
        let more = self.detail_rows(body, w);
        let first = match self.lines.get(self.cur.at().wrapping_sub(1)) {
            Some(Line::Pane { .. } | Line::Order(_)) | None => self.cur.at(),
            // With the heading, where that is right above.
            Some(_) if body > 1 => self.cur.at() - 1,
            Some(_) => self.cur.at(),
        };
        // `top` is the first screen row shown; keep the selected row, and its detail line, in it.
        let at = self.cur.at();
        let hgt = self.line_height(at, w);
        if !self.beyond {
            let lo = pref[at] + hgt + more;
            self.top = self.top.min(pref[first]).max(lo.saturating_sub(body));
        }
        self.top = self.top.min((pref[n] + more).saturating_sub(body));
        // Past an edge with nothing beyond it in sight: the selected one is still on the screen, and the next Enter opens it.
        if self.beyond && pref[at] >= self.top && pref[at] + hgt + more <= self.top + body {
            self.beyond = false;
        }
        let cols = self.columns(w);
        let view = self.top + body;
        for (i, at) in pref.windows(2).enumerate() {
            let hgt = at[1] - at[0];
            // The detail line pushes every line after the selected one down a row.
            let start = at[0] + usize::from(more == 1 && i > self.cur.at());
            let end = start + hgt;
            // The detail line under the selected row is part of it: it is drawn even where the row itself is just off the top (audit: the
            // panel scrolled past the last pane).
            if end + usize::from(more == 1 && i == self.cur.at()) <= self.top {
                continue;
            }
            if start >= view {
                break;
            }
            let r0 = self.top.saturating_sub(start);
            let r1 = (view - start).min(hgt);
            let sel = i == self.cur.at();
            for r in r0..r1 {
                let y = above + (start + r) - self.top;
                match self.lines[i] {
                    Line::Waiting(_) => {
                        let x = f.put(1, y, pv::NEED_YOU_HEADING.get(), own_style(), f.width());
                        // The queue's order (board Panel, Legend "queue"), as much of it as fits: the order the panel, prefix a and the phone share.
                        let order = [
                            pv::ORDER_ALL.get(),
                            pv::ORDER_MID.get(),
                            pv::ORDER_SHORT.get(),
                        ]
                        .into_iter()
                        .find(|o| x + o.chars().count() < f.width())
                        .unwrap_or("");
                        f.put(x, y, order, faint_style(), f.width());
                    }
                    Line::Host(h) => self.heading(f, y, &self.hosts[h]),
                    // by project: the folder's name over the rows of every machine in it
                    Line::Project(at) => {
                        let name = self.projects.get(at).map_or("", String::as_str);
                        f.put(1, y, name, head_style(), f.width());
                    }
                    Line::Folder(at) => {
                        self.folder_row(f, y, at, sel);
                        self.rows[y] = Some(i);
                    }
                    Line::Blank => {}
                    Line::Inbox(n) => {
                        let t = pv::INBOX_HEADING.fill(&[&n]).to_string();
                        f.put(1, y, &t, own_style(), f.width());
                    }
                    Line::More(n) => {
                        let t = pv::INBOX_MORE.fill(&[&n]).to_string();
                        f.put(4, y, &t, faint_style(), f.width());
                    }
                    Line::Order(o) => {
                        self.order_row(f, y, o, sel);
                        self.rows[y] = Some(i);
                    }
                    Line::Pane {
                        host,
                        pane,
                        waiting,
                    } => {
                        if waiting && w < 56 {
                            if r == 0 {
                                self.queue_first(f, y, (host, pane), sel, &cols);
                            } else {
                                self.queue_second(f, y, (host, pane), sel);
                            }
                        } else {
                            self.row(f, y, (host, pane), waiting, sel, &cols);
                        }
                        self.rows[y] = Some(i);
                    }
                }
            }
            if more == 1 && i == self.cur.at() {
                let y = above + end - self.top;
                if y < above + body {
                    if let Some((h, p)) = self.selected() {
                        self.detail(f, y, h, p);
                    }
                    self.rows[y] = Some(self.cur.at());
                }
            }
        }
    }

    /// Board 47: the list of missed notifications in the queue's place: `16:41  ! laptop 4 mobile  asks · now working`, newest first. Under 56
    /// columns an entry is two rows, as a queue row is: where it was, and what it said, dim.
    fn missed_list(&mut self, f: &mut Frame, above: usize, body: usize) {
        let (w, n) = (f.width(), self.missed_rows.len());
        if n == 0 {
            let t = self.trouble.unwrap_or_else(|| pv::NOTHING_MISSED.get());
            f.put(1, above, t, faint_style(), w);
            return;
        }
        let tall = if w < 56 { 2 } else { 1 };
        let at = self.missed_cur.at().min(n - 1);
        // the chosen one's outcome (Move here's), whole, under the list, which keeps at least its row
        let (h, m) = self.missed_rows[at];
        let whole = match self.hosts[h].missed[m].whole.as_str() {
            "" => Vec::new(),
            t => crate::move_ask::wrapped(t, w.saturating_sub(2)),
        };
        let under = match whole.len() {
            0 => 0,
            l => (l + 1).min(body.saturating_sub(tall)),
        };
        let shown = under.saturating_sub(1);
        let e = self.hosts[h].missed[m].id;
        let mut text = std::mem::take(&mut self.missed_text);
        if text.id != e {
            text = Reading { id: e, ..text };
            text.top = 0;
        }
        text.top = text.top.min(whole.len().saturating_sub(shown));
        text.shown = shown;
        // no line fits: nothing to go on in
        text.below = if shown == 0 {
            0
        } else {
            whole.len() - text.top - shown
        };
        self.missed_text = text;
        if shown > 0 {
            rule(f, above + body - under);
            if text.below > 0 {
                let more = format!(" {} ", pv::MORE_BELOW.fill(&[&text.below.to_string()]));
                let x = w.saturating_sub(daneel_term::columns(&more) + 1);
                f.put(x, above + body - under, &more, faint_style(), w - x);
            }
            for (i, l) in whole.iter().skip(text.top).take(shown).enumerate() {
                let y = above + body - under + 1 + i;
                f.put(1, y, l, text_style(), w.saturating_sub(2));
            }
        }
        // its end drawn; keys of one batch may have passed a page that was never shown
        let read = shown > 0 && text.below == 0;
        let room = (body - under) / tall;
        if room == 0 {
            return;
        }
        // a page is entries, as `missed_key` steps them
        self.page = room;
        self.missed_top = self.missed_top.min(at).max((at + 1).saturating_sub(room));
        self.missed_top = self.missed_top.min(n.saturating_sub(room));
        // each listed entry's label once, not once per visible row
        let spots: Vec<Spot> = self
            .missed_rows
            .iter()
            .map(|&(h, m)| spot_of(self.label(&self.hosts[h].name), &self.hosts[h].missed[m]))
            .collect();
        let places: Vec<String> = spots
            .iter()
            .skip(self.missed_top)
            .take(room)
            .map(|s| s.place(spots.iter().copied()))
            .collect();
        for (row, &(h, m)) in self
            .missed_rows
            .iter()
            .enumerate()
            .skip(self.missed_top)
            .take(room)
        {
            let y = above + (row - self.missed_top) * tall;
            let e = &self.hosts[h].missed[m];
            // drawn is shown: only these are cleared when the list is left; an outcome once its end was drawn
            if (e.whole.is_empty() || (row == at && read)) && !self.missed_seen.contains(&e.id) {
                self.missed_seen.push(e.id);
            }
            let sel = row == at;
            if sel {
                for r in 0..tall {
                    f.paint(y + r, on(text_style(), theme::selected()));
                }
                f.put(0, y, theme::glyph("◆"), own_style(), 1);
            }
            let secs = (e.at + self.utc_offset).rem_euclid(86_400);
            let time = format!("{:02}:{:02}", secs / 3600, secs / 60 % 60);
            f.put(2, y, &time, faint_style(), 5);
            let (glyph, style) = match e.kind.as_str() {
                "asks" => marks()[0],
                "error" => marks()[1],
                _ => marks()[2],
            };
            f.put(9, y, glyph, style, 1);
            let name = if e.now == "gone" && e.whole.is_empty() {
                faint_style()
            } else {
                head_style()
            };
            let place = &places[row - self.missed_top];
            let words = match e.now.as_str() {
                _ if !e.whole.is_empty() => e.short.clone(),
                "gone" => pv::GONE_AFTER.fill(&[&e.kind]).to_string(),
                now if now == e.kind => e.kind.clone(),
                now => pv::NOW_AFTER.fill(&[&e.kind, &now]).to_string(),
            };
            if w < 56 {
                f.put(11, y, place, name, w.saturating_sub(11));
                f.put(11, y + 1, &words, faint_style(), w.saturating_sub(11));
            } else {
                let x = f.put(11, y, place, name, w.saturating_sub(11));
                f.put(x + 2, y, &words, faint_style(), w.saturating_sub(x + 2));
            }
        }
    }

    /// `at` (unix seconds) as HH:MM here.
    fn clock(&self, at: i64) -> String {
        let secs = (at + self.utc_offset).rem_euclid(86_400);
        format!("{:02}:{:02}", secs / 3600, secs / 60 % 60)
    }

    /// The sessions the service saw end, newest first: `16:41  laptop api  /srv/example`. Under 56 columns an entry is two rows, as a missed
    /// one is, the folder under it.
    fn ended_list(&mut self, f: &mut Frame, above: usize, body: usize) {
        let (w, n) = (f.width(), self.ended_rows.len());
        if n == 0 {
            let since = self.ended_since();
            let t = match self.trouble {
                Some(t) => Cow::Borrowed(t),
                None if since == 0 => Cow::Borrowed(pv::NONE_ENDED.get()),
                None => Cow::Owned(pv::NONE_ENDED_SINCE.fill(&[&self.clock(since)]).to_string()),
            };
            f.put(1, above, &t, faint_style(), w);
            return;
        }
        let tall = if w < 56 { 2 } else { 1 };
        let room = body / tall;
        if room == 0 {
            return;
        }
        let at = self.ended_cur.at().min(n - 1);
        self.page = room;
        self.ended_top = self.ended_top.min(at).max((at + 1).saturating_sub(room));
        self.ended_top = self.ended_top.min(n.saturating_sub(room));
        for (row, &(h, e)) in self
            .ended_rows
            .iter()
            .enumerate()
            .skip(self.ended_top)
            .take(room)
        {
            let y = above + (row - self.ended_top) * tall;
            let (host, e) = (&self.hosts[h], &self.hosts[h].ended[e]);
            if row == at {
                for r in 0..tall {
                    f.paint(y + r, on(text_style(), theme::selected()));
                }
                f.put(0, y, theme::glyph("◆"), own_style(), 1);
            }
            f.put(2, y, &self.clock(e.at), faint_style(), 5);
            let room = w.saturating_sub(9);
            let x = f.put(9, y, self.label(&host.name), faint_style(), room);
            // another machine's name never takes the folder's room: on one line it has 24 columns at most, half of what is left if less
            // (audit: a long one hid the folder, and blanks in it could draw a folder of its own)
            let left = w.saturating_sub(x + 1);
            let name_room = if w < 56 {
                left
            } else {
                left.min(24).min(left / 2)
            };
            // a host that cannot be reached now (off, asleep, not answering, its login to fix): its entries faint (the reason comes with Enter,
            // as in the row menu)
            use daneel_client::menu::HostState;
            let reachable = matches!(
                daneel_client::menu::state_of(host, self.own.name.as_deref()),
                HostState::Online | HostState::Here
            );
            let name_style = if reachable {
                head_style()
            } else {
                faint_style()
            };
            let x = f.put(x + 1, y, &e.window_name, name_style, name_room);
            let (x, y) = if w < 56 { (9, y + 1) } else { (x + 2, y) };
            let room = w.saturating_sub(x);
            // the folder's end says which it is
            let (x, room) = if columns(&e.path) > room {
                (
                    f.put(x, y, "…", faint_style(), room),
                    room.saturating_sub(1),
                )
            } else {
                (x, room)
            };
            f.put(x, y, tail(&e.path, room), faint_style(), room);
        }
    }

    /// Board 43: the lines over the list. No agent anywhere: says so. No other host answers: the rows are last snapshots, and this machine's
    /// agents still count.
    fn banner(&self) -> [Option<(&str, Style)>; 2] {
        // no host answering comes first: calm needs every host to have answered, so the two never meet
        if self.silent && !self.narrowed() {
            let own =
                (!self.own_line.is_empty()).then_some((self.own_line.as_str(), faint_style()));
            return [Some((pv::NO_HOST_ANSWERS_BANNER.get(), warn_style())), own];
        }
        [
            (self.calm && self.inbox.is_empty())
                .then_some((pv::NOTHING_NEEDS_NO_AGENT.get(), text_style())),
            // the boards have the offer on the bar, which is for states (release check of f893cde)
            (self.alone && !self.narrowed())
                .then_some((pv::NO_OTHER_HOST_WATCHED.get(), faint_style())),
        ]
    }

    /// No host has answered: there is nothing yet to count or to look in.
    fn unread(&self) -> bool {
        !self.hosts.is_empty() && daneel_client::panel::not_read(&self.hosts) == self.hosts.len()
    }

    /// Board 43 C: nothing matches. What was searched, where only a last snapshot was, and how to get out.
    fn no_match(&self, f: &mut Frame, above: usize, body: usize) {
        let all = self.counted.1;
        let room = body;
        let mut y = above;
        // where it was looked: the host it is narrowed to, or each host that has said what it has
        let searched = || {
            self.hosts.iter().filter(|h| {
                self.only_host.as_ref().is_none_or(|o| *o == h.name)
                    && (h.health != Health::Unknown || !h.panes.is_empty())
            })
        };
        if !self.filter.is_empty() {
            let said = pv::NO_SESSION_MATCHES
                .fill(&[&tail(&self.filter, 40)])
                .to_string();
            y += wrapped(f, 1, y, &said, text_style(), room);
            let n = searched().count();
            if n == 0 && self.unread() {
                let said = pv::NO_HOST_ANSWERED_YET.get();
                wrapped(f, 1, y, said, faint_style(), room.saturating_sub(y - above));
                return;
            }
            let said = pv::SEARCHED_ON.fill(n as u64, &[&n]).to_string();
            y += wrapped(
                f,
                1,
                y,
                &said,
                faint_style(),
                (above + room).saturating_sub(y),
            );
            for h in searched().filter(|h| !h.panes.is_empty()) {
                let why = match h.health {
                    Health::Failed(_) => pv::WHY_RECONNECTING.get(),
                    Health::Stuck(_) => pv::WHY_NEEDS_A_PERSON.get(),
                    Health::Unknown => pv::WHY_NOT_KNOWN_YET.get(),
                    Health::Ok => continue,
                };
                let said = pv::HOST_WHY_SEARCHED
                    .fill(&[&self.label(&h.name), &why])
                    .to_string();
                y += wrapped(
                    f,
                    1,
                    y,
                    &said,
                    faint_style(),
                    (above + room).saturating_sub(y),
                );
            }
            // after Enter the list has the keys: the filter's own key opens it again (⌫ does nothing there)
            let edit = if self.typing {
                "⌫".to_owned()
            } else {
                self.key_of("filter")
            };
            // esc and not panel.keys.close: q closes the panel, esc on a filter clears it
            let said = pv::ESC_CLEARS_FILTER.fill(&[&edit]).to_string();
            let said = said.as_str();
            wrapped(
                f,
                1,
                y + 1,
                said,
                faint_style(),
                (above + room).saturating_sub(y + 1),
            );
        } else if let Some(i) = self.only {
            let (mark, style) = marks()[i];
            let x = f.put(1, y, mark, style, f.width());
            let none = [
                &pv::NOTHING_ASKS,
                &pv::NO_ERROR,
                &pv::NOTHING_DONE,
                &pv::NOTHING_WORKING,
            ][i]
                .get();
            let place = match &self.only_host {
                Some(h) => pv::ON_HOST.fill(&[&self.label(h)]).to_string(),
                None => pv::ANYWHERE.get().to_owned(),
            };
            let said = pv::ONLY_NONE_OF_ALL
                .fill(&[&all, &none, &place])
                .to_string();
            wrapped(f, x + 1, y, &said, faint_style(), room);
        } else {
            f.put(
                1,
                y,
                pv::NOTHING_MATCHES_HERE.get(),
                faint_style(),
                f.width(),
            );
        }
    }

    fn columns(&self, w: usize) -> Columns {
        let mut c = Columns::default();
        // what a queue row's name and words need, under 80 columns
        let (mut asked, mut words) = (0, 0);
        for l in &self.lines {
            if let Line::Pane {
                host,
                pane,
                waiting,
            } = *l
            {
                let (h, p) = (&self.hosts[host], &self.hosts[host].panes[pane]);
                let at = columns(&place(h, p, Say::row(waiting, w)));
                if waiting || self.foldered(p) || self.by_project {
                    c.host = c.host.max(columns(self.label(&h.name)));
                }
                if waiting && w < 80 {
                    asked = asked.max(at);
                    let more = if h.health == Health::Ok {
                        0
                    } else {
                        columns(pv::STALE_APPEND.get())
                    };
                    words = words
                        .max(columns(&work(p, true, true, self.now, self.utc_offset).0) + more);
                }
                c.place = c.place.max(at);
                c.path = c.path.max(columns(&self.path(h, p)));
            }
        }
        c.host = c.host.min(w / 4);
        c.place = c.place.min(w / 4);
        // Under 80 a queue row's words are the state's alone (no title), so its name takes what they leave: the cap w / 4 cut `review the
        // ch…` beside a row that was half empty. Only as far as the queue's names need it, so that the other rows do not stretch the
        // column. The words of a stale host's row are longer by ` · stale`.
        if w < 80 {
            let end = if w > 30 { w - 6 } else { w };
            let free = end.saturating_sub(4 + c.host + 1 + 2 + words).min(w / 2);
            c.place = c.place.max(asked.min(free));
        }
        c.place = c.place.max(8);
        c.path = if w >= WIDER { c.path.min(w / 5) } else { 0 };
        c.usage = self.shows_usage(w);
        // Board 48: the words come in at 56 columns, not 64: at 56 the name column still has room for at least 10 cells (its cap is
        // w / 4 = 14), so the words keep their place on the one-line row.
        c.text = w >= 56;
        c
    }

    fn shows_usage(&self, w: usize) -> bool {
        w >= USAGE_WIDE
            && self
                .hosts
                .iter()
                .any(|h| h.panes.iter().any(|p| p.usage != Usage::None))
    }

    /// How many screen rows a list line takes: a queue row in a panel under 56 columns is two.
    pub(crate) fn line_height(&self, i: usize, w: usize) -> usize {
        if w < 56 && matches!(self.lines.get(i), Some(Line::Pane { waiting: true, .. })) {
            2
        } else {
            1
        }
    }

    /// The screen row where a list line starts.
    pub(crate) fn line_offset(&self, i: usize, w: usize) -> usize {
        (0..i).map(|j| self.line_height(j, w)).sum()
    }

    /// How long since `at` (Unix time), as a row's age says it.
    fn since(&self, at: i64) -> String {
        let s = u64::try_from(self.now - at).unwrap_or(0);
        if s < 60 {
            pv::AGE_NOW.get().to_owned()
        } else {
            ago(Duration::from_secs(s))
        }
    }

    /// This machine's pane of that conversation (an OpenCode one's is not in the snapshot). Two panes of one conversation have an id
    /// each and nothing here says which: neither is named.
    fn pane_of(&self, conversation: &str) -> Option<(&HostPanes, &PaneRow)> {
        let own = self.own.name.as_deref()?;
        let h = self.hosts.iter().find(|h| h.name == own)?;
        let mut of = h
            .panes
            .iter()
            .filter(|p| p.claude_session.as_ref().map(|s| s.as_str()) == Some(conversation));
        match (of.next(), of.next()) {
            (Some(p), None) => Some((h, p)),
            _ => None,
        }
    }

    /// An inbox order's row: one row, whatever its text is.
    fn order_row(&self, f: &mut Frame, y: usize, at: usize, selected: bool) {
        let o = &self.inbox[at];
        if selected {
            f.paint(y, on(text_style(), theme::selected()));
            f.put(0, y, theme::glyph("◆"), own_style(), 1);
        }
        f.put(2, y, theme::glyph("✉"), own_style(), 1);
        let place = match &o.project {
            Some(p) if o.act == "start" => Cow::Owned(pv::INBOX_NEW_IN.fill(&[p]).to_string()),
            _ => match o.conversation.as_deref().and_then(|c| self.pane_of(c)) {
                Some((h, p)) => Cow::Owned(place(h, p, Say::Apart)),
                None => Cow::Borrowed(pv::INBOX_SESSION.get()),
            },
        };
        let first = o.text.lines().find(|l| !l.trim().is_empty());
        let first = one_line(first.unwrap_or(""));
        let age = self.since(i64::try_from(o.created_at).unwrap_or(i64::MAX));
        let row = pv::INBOX_ROW
            .fill(&[&o.act, &place, &first, &age])
            .to_string();
        f.put(4, y, &row, text_style(), f.width().saturating_sub(5));
    }

    /// The selected order, where a pane's last lines show: what the server says of it, its text, its materials by name. `rows` are the
    /// lines under the rule.
    fn card(&self, f: &mut Frame, y: usize, o: &daneel_client::Waiting) {
        // the footer is under them
        let rows = f.height().saturating_sub(y + 2);
        let w = f.width();
        let room = w.saturating_sub(2);
        let age = self.since(i64::try_from(o.created_at).unwrap_or(i64::MAX));
        let left = i64::try_from(o.expires_at).unwrap_or(i64::MAX) - self.now;
        let left = ago(Duration::from_secs(u64::try_from(left).unwrap_or(0)));
        let from = pv::CARD_FROM
            .fill(&[&o.act, &o.notify, &age, &left])
            .to_string();
        let says = match o.origin {
            "own" => pv::CARD_OWN.get(),
            "others" => pv::CARD_OTHERS.get(),
            _ => pv::CARD_UNKNOWN.get(),
        };
        let rows = rows.min(self.card_rows(o, w));
        let mut at = y + 1;
        let end = y + 1 + rows;
        for (t, s) in [
            (from.as_str(), faint_style()),
            (says, faint_style()),
            (pv::CARD_NOT_SIGNED.get(), faint_style()),
        ] {
            if at < end {
                f.put(1, at, t, s, room);
                at += 1;
            }
        }
        // the length and the materials keep their rows; the text has what is left, at least one
        let after = 1 + o.materials.len();
        let text_end = end.saturating_sub(after).max(at + 1).min(end);
        let mut cut = false;
        'text: for line in o.text.lines() {
            let line = one_line(line);
            let empty = line.is_empty().then_some("");
            for part in lines_of(&line, room).chain(empty) {
                if at >= text_end {
                    cut = true;
                    break 'text;
                }
                f.put(1, at, part, text_style(), room);
                at += 1;
            }
        }
        let n = o.text.len() as u64;
        let bytes = pv::CARD_BYTES.fill(n, &[&n]).to_string();
        let bytes = if cut {
            pv::CARD_CUT.fill(&[&bytes]).to_string()
        } else {
            bytes
        };
        if at < end {
            f.put(1, at, &bytes, faint_style(), room);
            at += 1;
        }
        for (i, m) in o.materials.iter().enumerate() {
            if at >= end {
                break;
            }
            // the last row there is says how many are not listed
            let rest = o.materials.len() - i;
            let t = if at + 1 == end && rest > 1 {
                pv::INBOX_MORE.fill(&[&rest]).to_string()
            } else {
                let length = pv::CARD_BYTES.fill(m.length, &[&m.length]).to_string();
                pv::CARD_MATERIAL
                    .fill(&[&(i + 1), &m.title, &m.kind, &length])
                    .to_string()
            };
            f.put(1, at, &t, faint_style(), room);
            at += 1;
        }
    }

    /// The rows the whole card takes at that width.
    fn card_rows(&self, o: &daneel_client::Waiting, w: usize) -> usize {
        let room = w.saturating_sub(2);
        let text: usize = o
            .text
            .lines()
            .map(|l| lines_of(&one_line(l), room).count().max(1))
            .sum();
        3 + text + 1 + o.materials.len()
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
        // an agent that ended is a faint row as a stale host's (believe)
        let fresh = h.health == Health::Ok && !p.ended();
        let faint = |s: Style| if fresh { s } else { faint_style() };
        if selected {
            f.paint(y, on(text_style(), theme::selected()));
            f.put(0, y, theme::glyph("◆"), own_style(), 1);
        }
        // chosen: a bar before its mark; dim where the selection's items do not reach it (another machine's)
        if self.is_chosen(h, p) {
            let style = if self.door_reaches(h, p) {
                own_style()
            } else {
                faint_style()
            };
            f.put(1, y, theme::glyph("▌"), style, 1);
        }
        let (m, style) = mark(p);
        f.put(2, y, m, style, 1);
        let name = faint(if waiting { head_style() } else { text_style() });
        let mut x = 4;
        // under a folder its machine is said, as in NEED YOU: a folder holds the rows of every machine; so does a project
        if waiting || self.foldered(p) || self.by_project {
            let host = if waiting { name } else { faint_style() };
            f.put(x, y, self.label(&h.name), host, c.host);
            x += c.host + 1;
        }
        // a machine not reached: its row stays under its folder with the last state seen, and says so where the age goes (a heading says it
        // for the rows under it, NEED YOU's row its own way). One rule with the counts (P1's audit, LOW 3): not reached is what is not counted
        // (`counts`); a machine silent for less than stale.after, its answer still counted, is only faint, with its age
        let away = !waiting && !h.counts() && (self.in_folder(at.0, p) || self.by_project);
        let age = if away {
            Some(pv::NOT_REACHED.get().to_owned())
        } else {
            self.age(p)
        };
        // Its number last, where the line ends.
        let mut end = match &age {
            Some(t) if away && w > 30 => w.saturating_sub(2 + columns(t)),
            _ if w > 30 => w - 6,
            _ => w,
        };
        if c.usage {
            if p.agent() {
                let style = match p.usage {
                    Usage::Share { .. } => faint(text_style()),
                    _ => faint_style(),
                };
                f.put(end - USAGE_W, y, &usage_cells(p.usage), style, USAGE_W);
            }
            end -= USAGE_W + 2;
        }
        let narrow = waiting && w < 80;
        let mut place = place(h, p, Say::row(waiting, w));
        // the marks of the roles it holds, after its place (cut with it where the row is narrow)
        for r in &p.roles {
            if let Some((_, m)) = self.role_marks.iter().find(|(n, _)| n == r) {
                place.push(' ');
                place.push_str(m);
            }
        }
        if !c.text {
            f.put(x, y, &place, name, end.saturating_sub(x));
        } else {
            f.put(x, y, &place, name, c.place);
            x += c.place + 2;
            if c.path > 0 && !waiting {
                f.put(
                    x,
                    y,
                    &daneel_term::path_fit(&self.path(h, p), c.path),
                    faint_style(),
                    c.path,
                );
                x += c.path + 2;
            }
            let mut end = end;
            let mut stale_said = false;
            if waiting
                && !fresh
                && let Some(a) = h.age
            {
                let t = pv::STALE_SEEN_AGO.fill(&[&ago(a)]).to_string();
                let wide = columns(&t);
                if x + 20 + wide < end {
                    f.put(end - wide, y, &t, faint_style(), wide);
                    end -= wide + 2;
                    stale_said = true;
                }
            }
            // NEED YOU's row says its group, at its end in the group's colour, where the words keep 20 columns
            if waiting
                && let Some(g) = p.group.as_deref()
                && let Some(f0) = self
                    .folders
                    .iter()
                    .find(|f0| f0.machine.is_none() && f0.name == g)
            {
                let wide = 1 + columns(g);
                if x + 20 + wide < end {
                    let style = ink(daneel_client::bar_menu::slot_colour(f0.slot));
                    let at = f.put(end - wide, y, "▸", style, 1);
                    f.put(at, y, g, style, wide - 1);
                    end -= wide + 2;
                }
            }
            let (mut what, style) = work(p, waiting, narrow, self.now, self.utc_offset);
            // board 48: the state of a stale host's row says so after the words, where the right edge has not said it
            if narrow && !fresh && !stale_said {
                what.push_str(pv::STALE_APPEND.get());
            }
            let mut after = f.put(x, y, &what, faint(style), end.saturating_sub(x));
            // the reviewer's note (`daneel review`) after the words, labelled and in its own colour: never read as the agent's own. Whole or
            // not at all: a cut can turn its meaning round ("fine to allow, unless…"), so where it does not fit a pointer to daneel asks
            if let Some(r) = &p.review {
                let room = end.saturating_sub(after + 2);
                let said = pv::REVIEW_SAYS.fill(&[r]).to_string();
                let said = if columns(&said) <= room {
                    Cow::Owned(said)
                } else {
                    Cow::Borrowed(pv::REVIEW_SEE_ASKS.get())
                };
                if columns(&said) <= room {
                    after = f.put(after + 2, y, &said, faint(own_style()), room);
                }
            }
            // the agent's question (panel.ask_text), then two agents in one folder (same.rs)
            after_words(f, y, after, end, self.question(p), self.same_note(at));
        }
        if let Some(t) = age.filter(|_| w > 30) {
            let room = if away { columns(&t) } else { age_width() };
            f.put(
                w.saturating_sub(1 + columns(&t)),
                y,
                &t,
                faint_style(),
                room,
            );
        }
    }

    /// A queue row's first line in a panel under 56 columns: the marker, the mark, the host and where it is, cut to fit, its age right.
    fn queue_first(
        &self,
        f: &mut Frame,
        y: usize,
        at: (usize, usize),
        selected: bool,
        c: &Columns,
    ) {
        let (h, w) = (&self.hosts[at.0], f.width());
        let p = &h.panes[at.1];
        let fresh = h.health == Health::Ok;
        if selected {
            f.paint(y, on(text_style(), theme::selected()));
            f.put(0, y, theme::glyph("◆"), own_style(), 1);
        }
        if self.is_chosen(h, p) {
            let style = if self.door_reaches(h, p) {
                own_style()
            } else {
                faint_style()
            };
            f.put(1, y, theme::glyph("▌"), style, 1);
        }
        let (m, style) = mark(p);
        f.put(2, y, m, style, 1);
        let name = if fresh { head_style() } else { faint_style() };
        f.put(4, y, self.label(&h.name), name, c.host);
        let x = 4 + c.host + 1;
        let end = if w > 30 { w - 6 } else { w };
        f.put(x, y, &place(h, p, Say::Short), name, end.saturating_sub(x));
        if let Some(t) = self.age(p).filter(|_| w > 30) {
            f.put(w - 1 - columns(&t), y, &t, faint_style(), age_width());
        }
    }

    /// A queue row's second line: the words that follow the name on a wide row, dim, from under the host name.
    fn queue_second(&self, f: &mut Frame, y: usize, at: (usize, usize), selected: bool) {
        if selected {
            f.paint(y, on(text_style(), theme::selected()));
        }
        let h = &self.hosts[at.0];
        let p = &h.panes[at.1];
        let (mut what, _) = work(p, true, true, self.now, self.utc_offset);
        // board 48: as the one-line row says it
        if h.health != Health::Ok {
            what.push_str(pv::STALE_APPEND.get());
        }
        let w = f.width();
        let after = f.put(4, y, &what, faint_style(), w.saturating_sub(4));
        after_words(f, y, after, w, self.question(p), self.same_note(at));
    }

    /// The row's `⑂` note, as the last answer made it.
    fn same_note(&self, at: (usize, usize)) -> Option<&str> {
        self.same.get(at.0)?.get(at.1)?.as_deref()
    }

    /// The question its agent asks, on an asking row with panel.ask_text only: a question on a row of another state is never drawn
    /// (the service sends none then, and an answer that holds one anyway is not believed). Made once for each answer (`PaneRow::question`).
    fn question<'p>(&self, p: &'p PaneRow) -> Option<&'p str> {
        p.question.as_deref().filter(|_| {
            self.ask_text
                && !p.ended()
                && matches!(p.state, Some(daneel_core::state::AgentState::Blocked(_)))
        })
    }

    /// Since the last output.
    fn quiet(&self, p: &PaneRow) -> Option<String> {
        if p.activity <= 0 {
            return None;
        }
        Some(self.since(p.activity))
    }

    /// A row's age. One that waits: how long it has waited, `≥` where the service did not see it begin (four columns at most: `≥59m`). Any
    /// other, or one whose time is not said: the last output, by which a working agent that has stalled is seen.
    fn age(&self, p: &PaneRow) -> Option<String> {
        if p.since <= 0 || !waits(p) {
            return self.quiet(p);
        }
        let s = u64::try_from(self.now - p.since).unwrap_or(0);
        Some(match (p.since_least, s < 60) {
            (false, true) => pv::AGE_NOW.get().to_owned(),
            (false, false) => ago(Duration::from_secs(s)),
            (true, true) => format!("{}0m", theme::glyph("≥")),
            (true, false) => format!("{}{}", theme::glyph("≥"), ago(Duration::from_secs(s))),
        })
    }

    /// Where it is comes first, so that nothing a pane says passes for another's.
    fn detail(&self, f: &mut Frame, y: usize, h: &HostPanes, p: &PaneRow) {
        let w = f.width();
        let mut x = f.put(7, y, self.label(&h.name), faint_style(), w);
        let path = self.path(h, p);
        let age = match self.quiet(p) {
            Some(a) if a == pv::AGE_NOW.get() => pv::LAST_OUTPUT_NOW.get().to_owned(),
            Some(a) => pv::LAST_OUTPUT_AGO.fill(&[&a]).to_string(),
            None => String::new(),
        };
        // Where there is room, the line above has it.
        let title = if w < WIDE { p.title.as_str() } else { "" };
        for (n, t) in [&path[..], &p.command, &age, title].into_iter().enumerate() {
            if !t.is_empty() {
                // a piece that would be cut to a stump is left out, and what comes after it
                if x + 3 + columns(t).min(10) > w {
                    break;
                }
                x = f.put(x, y, " · ", faint_style(), w);
                if n == 0 {
                    x = f.put(
                        x,
                        y,
                        &daneel_term::path_fit(t, w.saturating_sub(x + 1)),
                        faint_style(),
                        w,
                    );
                } else {
                    x = f.put(x, y, t, faint_style(), w);
                }
            }
        }
    }

    pub(crate) fn path(&self, h: &HostPanes, p: &PaneRow) -> String {
        let own = self.own.name.as_deref() == Some(&h.name);
        let rest = self.own.home.as_deref().filter(|_| own);
        match rest.and_then(|home| p.path.strip_prefix(home)) {
            Some(r) if r.is_empty() || r.starts_with('/') => format!("~{r}"),
            _ => p.path.clone(),
        }
    }

    /// A row that stands under its group's folder.
    pub(crate) fn foldered(&self, p: &PaneRow) -> bool {
        p.group.is_some() && !self.folders.is_empty()
    }

    /// A row that stands under a folder: its group's, or its machine's.
    fn in_folder(&self, host: usize, p: &PaneRow) -> bool {
        self.foldered(p) || self.folders.iter().any(|f| f.machine == Some(host))
    }

    /// A group's folder: `▾ name · its machines` in its colour (`▸`, `folded` and what of it is in NEED YOU when folded), its counts at the
    /// right as a host's heading has them.
    fn folder_row(&self, f: &mut Frame, y: usize, at: usize, selected: bool) {
        let w = f.width();
        let g = &self.folders[at];
        if selected {
            f.paint(y, on(text_style(), theme::selected()));
            f.put(0, y, theme::glyph("◆"), own_style(), 1);
        }
        let mark = if g.folded {
            theme::glyph("▸")
        } else {
            theme::glyph("▾")
        };
        let mut x;
        if let Some(h) = g.machine {
            // another machine's rows in no group: its heading, folded as a group's folder is
            x = f.put(1, y, mark, head_style(), w) + 1;
            x = self.host_said(f, y, x, &self.hosts[h]);
        } else {
            let colour = ink(daneel_client::bar_menu::slot_colour(g.slot));
            x = f.put(1, y, mark, colour, w) + 1;
            x = f.put(x, y, &g.name, bold(colour), w);
            let mut first = true;
            for &m in &g.machines {
                x = f.put(x, y, if first { " · " } else { ", " }, faint_style(), w);
                let host = &self.hosts[m];
                let label = self.label(&host.name);
                if host.counts() {
                    x = f.put(x, y, label, faint_style(), w);
                } else {
                    let said = pv::MACHINE_NOT_REACHED.fill(&[&label]).to_string();
                    x = f.put(x, y, &said, faint_style(), w);
                }
                first = false;
            }
        }
        if g.folded {
            x = f.put(x, y, " · ", faint_style(), w);
            x = f.put(x, y, pv::FOLDED.get(), faint_style(), w);
        }
        if g.waiting > 0 {
            x = f.put(x, y, " · ", faint_style(), w);
            let said = pv::IN_NEED_YOU.fill(&[&g.waiting]).to_string();
            x = f.put(x, y, &said, faint_style(), w);
        }
        let idle = if w >= 80 { g.idle } else { 0 };
        counts_right(f, y, x, &g.counts, g.snoozed, idle);
    }

    fn heading(&self, f: &mut Frame, y: usize, h: &HostPanes) {
        let x = self.host_said(f, y, 1, h);
        self.heading_counts(f, y, x, h);
    }

    /// A host's name and what is known of it, as its heading says them, from `x`; where it ended.
    fn host_said(&self, f: &mut Frame, y: usize, x: usize, h: &HostPanes) -> usize {
        let w = f.width();
        let hidden = self.hides(&h.name);
        let mut x = f.put(
            x,
            y,
            self.label(&h.name),
            if hidden { faint_style() } else { head_style() },
            w,
        ) + 1;
        // board 27: still listed, dimmed and marked
        if hidden {
            x = f.put(x, y, pv::HIDDEN.get(), faint_style(), w) + 1;
        }
        let own = self.own.name.as_deref() == Some(&h.name);
        // its rows of a group stand under the folders, counted there: the heading says and counts the others (groups.md: `desk ● here · in
        // no group ⧗1`)
        let some_foldered = h.panes.iter().any(|p| self.foldered(p));
        match &h.health {
            Health::Unknown => {
                x = f.put(x, y, pv::NOT_KNOWN_YET_HEADING.get(), faint_style(), w);
            }
            // A person must fix it (board Legend): ⚠, never `!`, which is an agent that asks.
            Health::Stuck(why) => {
                x = f.put(x, y, "⚠", ink(theme::asks()), w) + 1;
                x = f.put(x, y, why, faint_style(), w);
            }
            // tailscale.program says its machine is off the network: that, in place of the retrying
            Health::Failed(why) if h.asleep_since.is_some() => {
                let at = daneel_client::clock::hm(
                    u64::try_from(h.asleep_since.unwrap_or(0)).unwrap_or(0),
                    self.utc_offset,
                );
                let said = daneel_i18n::client::ASLEEP_SINCE.fill(&[&at]).to_string();
                x = f.put(x, y, "·", faint_style(), w) + 1;
                x = f.put(x, y, &said, warn_style(), w);
                x = f.put(x, y, " · ", faint_style(), w);
                x = f.put(x, y, why, faint_style(), w);
            }
            Health::Failed(why) if h.unanswered_since.is_some() => {
                let at = daneel_client::clock::hm(
                    u64::try_from(h.unanswered_since.unwrap_or(0)).unwrap_or(0),
                    self.utc_offset,
                );
                let said = daneel_i18n::client::UNANSWERED_SINCE
                    .fill(&[&at])
                    .to_string();
                x = f.put(x, y, theme::glyph("◐"), warn_style(), w) + 1;
                x = f.put(x, y, &said, warn_style(), w);
                x = f.put(x, y, " · ", faint_style(), w);
                x = f.put(x, y, why, faint_style(), w);
            }
            Health::Failed(why) => {
                // ◐ while it is tried again and what it said is recent; after that it is off: `·` (board Legend).
                let off = h.age.is_some_and(|a| a >= h.stale.after);
                x = if off {
                    f.put(x, y, "·", faint_style(), w) + 1
                } else {
                    f.put(x, y, theme::glyph("◐"), warn_style(), w) + 1
                };
                let seen = match h.age {
                    Some(a) if a < h.stale.after => pv::STALE_SEEN_AGO.fill(&[&ago(a)]).to_string(),
                    Some(a) => pv::OFF_SEEN_AGO.fill(&[&ago(a)]).to_string(),
                    None => String::new(),
                };
                // board 44: "reconnecting 0:42" and then the message, as the bar's chip: m:ss since it went down in steps of 5 s, and for
                // one that never answered (it is never off) since when (status.rs ticks)
                if let (false, Some(d)) = (off, h.down) {
                    let said = if h.age.is_some() {
                        let e = (self.now - d).max(0) / 5 * 5;
                        pv::RECONNECTING_MM_SS
                            .fill(&[&(e / 60), &format_args!("{:02}", e % 60)])
                            .to_string()
                    } else {
                        let at = daneel_client::clock::hm(
                            u64::try_from(d).unwrap_or(0),
                            self.utc_offset,
                        );
                        pv::RECONNECTING_SINCE.fill(&[&at]).to_string()
                    };
                    x = f.put(x, y, &said, warn_style(), w);
                    x = f.put(x, y, " · ", faint_style(), w);
                } else if !seen.is_empty() {
                    x = f.put(x, y, &seen, warn_style(), w);
                    x = f.put(x, y, " · ", faint_style(), w);
                }
                x = f.put(x, y, why, faint_style(), w);
            }
            Health::Ok => {
                x = f.put(x, y, "●", ink(theme::done()), w) + 1;
                if own {
                    x = f.put(x, y, pv::HERE_HEADING.get(), faint_style(), w) + 1;
                }
                if some_foldered {
                    x = f.put(x, y, pv::IN_NO_GROUP_HEADING.get(), faint_style(), w) + 1;
                }
                // Where the hosts are asked less often, it may be so no longer.
                if let Some(a) = h.age.filter(|a| a.as_secs() >= 10) {
                    let said = pv::AGO_AFTER.fill(&[&ago(a)]).to_string();
                    x = f.put(x, y, &said, faint_style(), w) + 1;
                }
                if h.server.is_none() {
                    x = f.put(x, y, pv::NO_TMUX_SERVER.get(), faint_style(), w) + 1;
                }
                if h.rejected > 0 {
                    x = f.put(x, y, &format!("?{}", h.rejected), faint_style(), w);
                }
            }
        }
        x
    }

    /// The right of a host's heading: its counts, or while calm what it has open.
    fn heading_counts(&self, f: &mut Frame, y: usize, x: usize, h: &HostPanes) {
        let w = f.width();
        // board 43 A: what it has open, in place of the counts
        if self.calm {
            let at = self.hosts.iter().position(|o| o.name == h.name);
            let said: std::borrow::Cow<str> = match at.and_then(|i| self.tabs.get(i)).copied() {
                Some(0) | None => daneel_i18n::client::NOTHING_OPEN.get().into(),
                Some(n) => pv::TABS_NO_AGENT.fill(n as u64, &[&n]).to_string().into(),
            };
            // on the right, as the counts; not where it does not fit
            let n = columns(&said);
            if x + 1 + n < w {
                f.put(w - n - 1, y, &said, faint_style(), n);
            }
            return;
        }
        // How many there are of each, on the right.
        let mut n = [0; STATES];
        let (mut idle, mut snoozed) = (0, 0);
        for p in h.panes.iter().filter(|p| !self.foldered(p)) {
            match rank(p.state) {
                Some(0) if p.snoozed > 0 => snoozed += 1,
                Some(i) => n[i] += 1,
                // a shell is no row and no count unless panel.show_shells (ANSWER panel-shells (b))
                // an agent that ended is no count (believe)
                None if p.ended() => {}
                None if (p.agent() || self.show_shells) && w >= 80 => idle += 1,
                None => {}
            }
        }
        counts_right(f, y, x, &n, snoozed, idle);
    }

    /// The last lines of the selected pane.
    fn look_at(&self, f: &mut Frame, y: usize) {
        rule(f, y);
        let w = f.width();
        if let Some(o) = self.order_selected().filter(|_| !self.help) {
            for i in y + 1..f.height().saturating_sub(1) {
                f.paint(i, on(text_style(), theme::preview()));
            }
            self.card(f, y, o);
            return;
        }
        for i in 1..self.preview_lines + 2 {
            f.paint(y + i, on(text_style(), theme::preview()));
        }
        let Some((h, p)) = self.selected().filter(|_| !self.help) else {
            f.put(1, y + 1, pv::PREVIEW.get(), faint_style(), w);
            return;
        };
        let x = f.put(
            1,
            y + 1,
            &pv::PREVIEW_HOST.fill(&[&self.label(&h.name)]).to_string(),
            faint_style(),
            w,
        );
        let x = f.put(
            x,
            y + 1,
            &place(h, p, Say::row(false, w)),
            faint_style(),
            w / 2,
        );
        let of = match self.looking() {
            Some(Ok(of)) => of,
            Some(Err(why)) => {
                f.put(x, y + 1, &format!(" · {why}"), faint_style(), w);
                return;
            }
            None => return,
        };
        // another machine's: one look over ssh for each selection, not kept up (panel item 6)
        let n = self.preview_lines as u64;
        let said = match of {
            Peek::Here(..) => pv::LAST_LINES.fill(n, &[&n]).to_string(),
            Peek::There(..) => pv::LAST_LINES_CHOSEN.fill(n, &[&n]).to_string(),
        };
        f.put(x, y + 1, &said, faint_style(), w);
        match &self.preview {
            Some((looked, Ok(lines))) if *looked == of => {
                for (i, l) in lines.iter().enumerate() {
                    f.put_styled(1, y + 2 + i, l, w.saturating_sub(2));
                }
            }
            Some((looked, Err(why))) if *looked == of => {
                f.put(
                    1,
                    y + 2,
                    &pv::NOT_SHOWN.fill(&[&why]).to_string(),
                    faint_style(),
                    w.saturating_sub(2),
                );
            }
            _ if matches!(of, Peek::There(..)) => {
                f.put(
                    1,
                    y + 2,
                    pv::LOOKING.get(),
                    faint_style(),
                    w.saturating_sub(2),
                );
            }
            _ => {}
        }
    }

    /// `has`: there is a line for the filter elsewhere.
    fn status(&self, f: &mut Frame, y: usize, has: bool) {
        let w = f.width();
        let mut x = 1;
        if !has && (self.typing || !self.filter.is_empty()) {
            x = f.put(x, y, "/", bold(own_style()), w);
            if self.typing {
                x = f.put(
                    x,
                    y,
                    tail(&self.filter, w.saturating_sub(x + 1)),
                    text_style(),
                    w,
                );
                f.put(x, y, " ", on(text_style(), theme::text()), 1);
                return;
            }
            x = f.put(x, y, &self.filter, text_style(), w / 2) + 2;
        }
        // Where the list would be it says so too, when there is none.
        let what = self
            .message
            .as_deref()
            .or(self.trouble.filter(|_| !self.lines.is_empty()));
        if let Some(t) = what {
            // "saved to <path> (N lines)": the path keeps its file name; a line that fits is drawn as it is, with nothing allocated
            match t
                .strip_prefix(SAVED_TO.get())
                .and_then(|r| r.rsplit_once(" ("))
            {
                Some((path, rest)) if columns(t) > w.saturating_sub(x) => {
                    // the file name at least, and what is said of it cut at the line's end: a long summary (a redacted export's "at best")
                    // left the path no room at all, "saved to  (9003 lines, …"
                    let name = path.rfind('/').map_or(path, |i| &path[i..]);
                    let room = w
                        .saturating_sub(x + columns(SAVED_TO.get()) + columns(rest) + 2)
                        .max(columns(name) + 1);
                    let said = format!(
                        "{}{} ({rest}",
                        SAVED_TO.get(),
                        daneel_term::path_fit(path, room)
                    );
                    f.put(x, y, &said, warn_style(), w);
                }
                _ => {
                    f.put(x, y, t, warn_style(), w);
                }
            }
            return;
        }
        if self.help {
            // board 31's footer
            use daneel_i18n::help as t;
            let h = &self.help_state;
            if h.typing || !h.find.is_empty() {
                for (k, label) in [
                    (theme::glyph("⏎"), t::FOOT_DO_IT.get()),
                    (theme::glyph("↑↓"), t::FOOT_FOUND.get()),
                    ("esc", t::FOOT_CLEAR.get()),
                ] {
                    if x + columns(k) + 1 + columns(label) < w {
                        x = hint(f, x, y, k, label);
                    }
                }
                return;
            }
            for (k, label) in [
                ("esc", t::FOOT_BACK.get()),
                ("/", t::FOOT_FIND.get()),
                (theme::glyph("⏎"), t::FOOT_DO_IT.get()),
            ] {
                if x + columns(k) + 1 + columns(label) < w {
                    x = hint(f, x, y, k, label);
                }
            }
            // whole or not at all
            let tail = t::FOOT_ONE_MEANING.get();
            if x + columns(tail) < w {
                f.put(x, y, tail, faint_style(), w);
            }
            return;
        }
        if let Some(m) = &self.sel_menu {
            use daneel_i18n::rowmenu as t;
            let back = if m.export.is_some() || m.colour.is_some() {
                t::BACK_TO_MENU.get()
            } else {
                t::BACK_TO_LIST.get()
            };
            for (k, label) in [
                (theme::glyph("⏎"), t::DO_IT.get()),
                (theme::glyph("↑↓"), t::CHOOSE.get()),
                ("esc", back),
            ] {
                if x + columns(k) + 1 + columns(label) < w {
                    x = hint(f, x, y, k, label);
                }
            }
            return;
        }
        if let Some(m) = &self.menu {
            use daneel_i18n::rowmenu as t;
            let back = if m.sub.is_some() {
                t::BACK_TO_MENU.get()
            } else {
                t::BACK_TO_LIST.get()
            };
            for (k, label) in [
                (theme::glyph("⏎"), t::DO_IT.get()),
                (theme::glyph("↑↓"), t::CHOOSE.get()),
                ("esc", back),
            ] {
                // columns, not bytes: "volver a la lista" has no more bytes than columns, "wróć" has (audit)
                if x + columns(k) + 1 + columns(label) < w {
                    x = hint(f, x, y, k, label);
                }
            }
            // the submenu's keys are its own (board 30); the menu's work on the list too
            let also = pv::KEYS_WORK_ON_LIST.get();
            if m.sub.is_none() && x + columns(also) < w {
                f.put(x, y, also, faint_style(), w);
            }
            return;
        }
        if self.missed_open {
            // the keys as this panel has them (a preset, panel.keys): ⏎ and ↑↓ as the queue's footer writes them, esc where it closes
            let (up, down) = (self.key_of("up"), self.key_of("down"));
            let arrows = if up == "Up" && down == "Down" {
                theme::glyph("↑↓").to_owned()
            } else {
                format!("{up}{down}")
            };
            let back = if self.has_key("close", "Esc") {
                "esc".to_owned()
            } else {
                self.key_of("missed")
            };
            for (k, label) in [
                (self.key_of("open"), daneel_i18n::newsession::GO_TO_IT.get()),
                (arrows, pv::CHOOSE_HINT.get()),
                (back, pv::BACK_HINT.get()),
            ] {
                if !k.is_empty() && x + columns(&k) + 1 + columns(label) < w {
                    x = hint(f, x, y, &k, label);
                }
            }
            return;
        }
        if self.ended_open {
            let (up, down) = (self.key_of("up"), self.key_of("down"));
            let arrows = if up == "Up" && down == "Down" {
                theme::glyph("↑↓").to_owned()
            } else {
                format!("{up}{down}")
            };
            let back = if self.has_key("close", "Esc") {
                "esc".to_owned()
            } else {
                self.key_of("ended")
            };
            for (k, label) in [
                // no ⏎ continue offered where continuing is off (audit)
                (
                    if self.continues {
                        self.key_of("open")
                    } else {
                        String::new()
                    },
                    pv::CONTINUE_HINT.get(),
                ),
                (arrows, pv::CHOOSE_HINT.get()),
                (back, pv::BACK_HINT.get()),
            ] {
                if !k.is_empty() && x + columns(&k) + 1 + columns(label) < w {
                    x = hint(f, x, y, &k, label);
                }
            }
            return;
        }
        // board 43 A: nothing to open; the way on is a new session
        if self.calm && !self.lines.is_empty() {
            let close = if self.has_key("close", "Esc") {
                "esc".to_owned()
            } else {
                self.key_of("close")
            };
            let all = [
                (self.key_of("new"), pv::NEW_SESSION_HINT.get()),
                (self.key_of("help"), pv::KEYS_LABEL.get()),
                (close, pv::CLOSE_LABEL.get()),
            ];
            let gap = 3;
            let need = |skip: usize| {
                all.iter()
                    .enumerate()
                    .filter(|(i, k)| *i >= skip && !k.0.is_empty())
                    .map(|(_, k)| columns(&k.0) + 1 + columns(k.1) + gap)
                    .sum::<usize>()
            };
            let skip = usize::from(x + need(0) > w);
            let last = all.iter().rposition(|k| !k.0.is_empty());
            for (i, (k, label)) in all.iter().enumerate() {
                if i >= skip && !k.is_empty() {
                    x = hint(f, x, y, k, label);
                    // board 48: under 80 columns the hints are apart by a dot
                    if w < 80 && Some(i) != last {
                        f.put(x - 2, y, "·", faint_style(), w);
                    }
                }
            }
            return;
        }
        // A very narrow panel: only open and keys; the keys hint always, open only where its key is bound. Board 48's 45 columns are the
        // client's: its popup is all of it with a border, so the panel has 43 there (Panel release check F6: a 45-column terminal never had
        // the 45 footer).
        if w < 43 {
            let mut x = 1;
            let open = self.key_of("open");
            if !open.is_empty() {
                x = f.put(x, y, &open, head_style(), w);
                x = f.put(x + 1, y, pv::OPEN_LABEL.get(), faint_style(), w);
                x = f.put(x, y, " · ", faint_style(), w);
            }
            let help = self.key_of("help");
            if !help.is_empty() {
                x = f.put(x, y, &help, head_style(), w);
                f.put(x + 1, y, pv::KEYS_LABEL.get(), faint_style(), w);
            }
            return;
        }
        if w < 80 {
            return self.status_narrow(f, y, x);
        }
        // In this order, as many as there is room for; never without the last.
        // Board Panel's footer, of what is built: ⏎ open · x seen · z snooze · / filter · ! state · ? keys · ←→ hosts. As many as there is
        // room for, in this order; never without the keys.
        let all = [
            ("open", pv::OPEN_LABEL.get()),
            ("seen", pv::SEEN_LABEL.get()),
            ("snooze", pv::SNOOZE_LABEL.get()),
            ("filter", pv::FILTER_LABEL.get()),
            ("state", pv::STATE_LABEL.get()),
        ];
        let width = |k: &str, label: &str| columns(k) + 1 + columns(label);
        let help = self.key_of("help");
        let last = width(&help, pv::KEYS_LABEL.get());
        // Under 80 columns the preview is not drawn; its note takes a hint of its own (dim, like a label) and reserves its room before
        // the optional hints, so the optional ones yield to it, never the keys hint.
        let preview = if w < 80 && self.preview_lines > 0 {
            pv::PREVIEW_HIDDEN.get()
        } else {
            ""
        };
        // the gap hint() leaves after each hint, and then the note itself
        let before = if preview.is_empty() {
            0
        } else {
            3 + columns(preview)
        };
        let tail = last + before;
        for (name, label) in all {
            let k = self.key_of(name);
            if !k.is_empty() && x + width(&k, label) + 3 + tail < w {
                x = hint(f, x, y, &k, label);
            }
        }
        if !help.is_empty() {
            x = hint(f, x, y, &help, pv::KEYS_LABEL.get());
        }
        // board 47: what was missed; after the keys, which it never displaces
        let missed = self.key_of("missed");
        let n = self.missed_count();
        if n > 0 && !missed.is_empty() {
            let label = pv::MISSED_FOOTER.fill(&[&n]).to_string();
            if x + width(&missed, &label) + before < w {
                x = hint(f, x, y, &missed, &label);
            }
        }
        let hosts = self.key_of("next_group");
        // board 43 B: one host, nowhere to go
        if self.hosts.len() > 1
            && self.only_host.is_none()
            && !hosts.is_empty()
            && x + width(&hosts, pv::HOSTS_LABEL.get()) + before < w
        {
            x = hint(f, x, y, &hosts, pv::HOSTS_LABEL.get());
        }
        if !preview.is_empty() {
            f.put(x, y, preview, faint_style(), w);
        }
    }

    /// Board 48's footers, 43 to 79 columns (board 48's 45 is the client's: its popup gives the panel 43): `⏎ open · . menu · / filter · ? keys · preview hidden`. Whole hints, ` · ` between them; the
    /// filter hint and the preview note go together, and go first when there is no room for both.
    fn status_narrow(&self, f: &mut Frame, y: usize, mut x: usize) {
        let w = f.width();
        let note = if self.preview_lines > 0 {
            pv::PREVIEW_HIDDEN.get()
        } else {
            ""
        };
        let pair = |k: &str, label: &str| columns(k) + 1 + columns(label);
        let (open, menu, filter, help) = (
            self.key_of("open"),
            self.key_of("menu"),
            self.key_of("filter"),
            self.key_of("help"),
        );
        let (open_label, menu_label, filter_label, keys_label) = (
            pv::OPEN_LABEL.get(),
            pv::MENU_LABEL.get(),
            pv::FILTER_LABEL.get(),
            pv::KEYS_LABEL.get(),
        );
        let must = [
            (&open, open_label),
            (&menu, menu_label),
            (&help, keys_label),
        ];
        let used: usize = must
            .iter()
            .filter(|m| !m.0.is_empty())
            .map(|m| pair(m.0, m.1) + 3)
            .sum();
        let more = if filter.is_empty() {
            0
        } else {
            pair(&filter, filter_label) + 3
        } + if note.is_empty() {
            0
        } else {
            columns(note) + 3
        };
        let all = x + used + more <= w;
        let mut first = x == 1;
        let mut one = |f: &mut Frame, x: usize, k: &str, label: &str| {
            let mut x = x;
            if !first {
                x = f.put(x, y, " · ", faint_style(), w);
            }
            first = false;
            let x = f.put(x, y, k, head_style(), w);
            f.put(x + 1, y, label, faint_style(), w)
        };
        // told apart by place: two translations may be one word
        const OPEN: usize = 0;
        const FILTER: usize = 2;
        const KEYS: usize = 3;
        for (i, (k, label)) in [
            (&open, open_label),
            (&menu, menu_label),
            (&filter, filter_label),
            (&help, keys_label),
        ]
        .into_iter()
        .enumerate()
        {
            if k.is_empty() || (i == FILTER && !all) {
                continue;
            }
            if i != KEYS && i != OPEN && x + pair(k, label) + 3 + pair(&help, keys_label) > w {
                continue;
            }
            x = one(f, x, k, label);
        }
        if all && !note.is_empty() {
            f.put(x, y, " · ", faint_style(), w);
            f.put(x + 3, y, note, faint_style(), w);
        }
        let _ = x;
    }

    fn has_key(&self, name: &str, key: &str) -> bool {
        self.keys
            .all()
            .any(|(n, k)| n == name && k.iter().any(|x| x == key))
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
            return theme::glyph("←→").to_owned();
        }
        match keys(name).first().map_or("", String::as_str) {
            "Enter" => theme::glyph("⏎").to_owned(),
            k => k.to_owned(),
        }
    }
}

/// Where the row menu's box goes, from the selected row's first line `sel` and its last `last`.
#[derive(Debug, PartialEq, Eq)]
enum MenuPlace {
    Below,
    Above,
    /// From this row down to the footer's.
    Low(usize),
    Over,
}

/// The row menu's place: (with the lines between groups, where it goes, the items it has room for). `full` and `compact`: the box's
/// height with and without those lines; `rows`: the rows over the footer; `footer`: 1 where there is one. Over its row only where neither
/// side has room (at 64×24 it once covered its row). Every item stays: a box too tall for the room below takes the footer's row as well,
/// whose keys it hides while it is open, and then the row's detail line (`Low`), never the row (Send a file… made the menu a row taller:
/// at 80×24 under a banner it covered its row, and cutting an item instead hid Close view with no sign). `sel` may lie past `rows` (where
/// the row was not drawn it is computed from the list's offset): nothing here may wrap below zero.
fn menu_place(
    full: usize,
    compact: usize,
    sel: usize,
    last: usize,
    rows: usize,
    footer: usize,
) -> (bool, MenuPlace, usize) {
    let below = rows.saturating_sub(last + 1);
    if full <= below {
        (true, MenuPlace::Below, below - 2)
    } else if full <= sel {
        (true, MenuPlace::Above, sel - 2)
    } else if compact <= below {
        (false, MenuPlace::Below, below - 2)
    } else if compact <= sel {
        (false, MenuPlace::Above, sel - 2)
    } else if compact <= below + footer {
        (false, MenuPlace::Below, below + footer - 2)
    } else if compact <= (rows + footer).saturating_sub(sel + 1) {
        (false, MenuPlace::Low(rows + footer - compact), compact - 2)
    } else {
        (false, MenuPlace::Over, rows.saturating_sub(2))
    }
}

/// Board 44: under 24×6 a popup draws only why (panel, palette, what to do; the rename editor is one line by design).
pub(crate) const MIN: (usize, usize) = (24, 6);

pub(crate) fn too_small(w: usize, h: usize) -> bool {
    w < MIN.0 || h < MIN.1
}

/// "too small: 20×5 · daneel needs 24×6 · esc closes", wrapped into what there is.
pub(crate) fn small(w: usize, h: usize) -> Frame {
    let mut f = Frame::new(w, h);
    for y in 0..h {
        f.paint(y, on(text_style(), theme::panel()));
    }
    let said = pv::TOO_SMALL.fill(&[&w, &h, &MIN.0, &MIN.1]).to_string();
    // from column 0 here: every cell counts
    let room = w.max(1);
    for (y, line) in lines_of(&said, room).take(h).enumerate() {
        f.put(0, y, line, warn_style(), room);
    }
    f
}

/// Board 44: a message wraps onto the lines below, never cut; at a blank, or in a word longer than the line.
pub(crate) fn lines_of(text: &str, room: usize) -> impl Iterator<Item = &str> {
    let room = room.max(1);
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        // as many cells as `room` (daneel_term::fits keeps one for an ellipsis), and at least one character, whatever its width
        let (mut end, mut used) = (rest.len(), 0);
        for (i, c) in rest.char_indices() {
            used += columns(&rest[i..i + c.len_utf8()]);
            if used > room {
                end = if i == 0 { c.len_utf8() } else { i };
                break;
            }
        }
        let cut = end < rest.len();
        let end = match rest[..end].rfind(' ').filter(|&b| b > 0) {
            Some(b) if cut => b,
            _ => end,
        };
        let line = &rest[..end];
        rest = rest[end..].trim_start_matches(' ');
        Some(line)
    })
}

/// `text` wrapped from column `x`, at most `rows` lines; how many it took.
pub(crate) fn wrapped(
    f: &mut Frame,
    x: usize,
    y: usize,
    text: &str,
    style: Style,
    rows: usize,
) -> usize {
    let room = f.width().saturating_sub(x + 1);
    let mut used = 0;
    for line in lines_of(text, room).take(rows) {
        f.put(x, y + used, line, style, room.max(1));
        used += 1;
    }
    used
}

fn hint(f: &mut Frame, x: usize, y: usize, key: &str, label: &str) -> usize {
    let x = f.put(x, y, key, head_style(), f.width());
    f.put(x + 1, y, label, faint_style(), f.width()) + 3
}

use daneel_core::place::Spot;

fn spot_of<'a>(label: &'a str, e: &'a daneel_client::panel::Missed) -> Spot<'a> {
    Spot {
        label,
        window: e.window,
        name: &e.name,
        session: &e.session,
        pane: e.pane,
    }
}

/// A hint sentence as pieces: each with the separator before it (` · ` or two blanks), the first with none.
pub(crate) fn hints_of(text: &str) -> Vec<(&str, &str)> {
    let b = text.as_bytes();
    let (mut out, mut start, mut sep, mut i) = (Vec::new(), 0, "", 0);
    while i < b.len() {
        let (len, next) = if b[i..].starts_with(" · ".as_bytes()) {
            (" · ".len(), " · ")
        } else if b[i..].starts_with(b"  ") {
            (2, "  ")
        } else {
            i += 1;
            continue;
        };
        out.push((sep, &text[start..i]));
        (sep, i, start) = (next, i + len, i + len);
    }
    out.push((sep, &text[start..]));
    out
}

/// Hints in a row as the panel's footer draws them: a hint that does not fit is dropped whole, the last one first, and the final `keep` (the
/// esc hint) never; the keys are named as ascii needs (`keys_text`), so the row is measured after that. Returns the column after it.
pub(crate) fn put_hints(
    f: &mut Frame,
    (x, y, max): (usize, usize, usize),
    hints: &[(&str, &str)],
    keep: usize,
    style: Style,
) -> usize {
    let mapped: Vec<(&str, std::borrow::Cow<str>)> = hints
        .iter()
        .map(|&(sep, body)| (sep, theme::keys_text(body)))
        .collect();
    let mut on = vec![true; mapped.len()];
    let width = |on: &[bool]| {
        let mut first = true;
        let mut cols = 0;
        for (i, (sep, body)) in mapped.iter().enumerate() {
            if on[i] {
                cols += columns(body) + if first { 0 } else { columns(sep) };
                first = false;
            }
        }
        cols
    };
    while width(&on) > max {
        let Some(i) = (0..mapped.len().saturating_sub(keep))
            .rev()
            .find(|&i| on[i])
        else {
            break;
        };
        on[i] = false;
    }
    let mut line = String::new();
    for (i, (sep, body)) in mapped.iter().enumerate() {
        if on[i] {
            if !line.is_empty() {
                line.push_str(sep);
            }
            line.push_str(body);
        }
    }
    f.put(x, y, &line, style, max)
}

/// A line across.
fn rule(f: &mut Frame, y: usize) {
    for x in 0..f.width() {
        f.put(x, y, "─", ink(theme::line()), 1);
    }
}

/// A row menu item as drawn: its key, its label, why it is dim.
type ItemText<'a> = (
    String,
    std::borrow::Cow<'a, str>,
    Option<std::borrow::Cow<'static, str>>,
);

#[derive(Default)]
struct Columns {
    host: usize,
    place: usize,
    path: usize,
    text: bool,
    usage: bool,
}

/// How a row names its pane.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Say {
    /// A queue row under 80 columns (board 48): `4 mobile`, never the session.
    Short,
    Plain,
    /// 80 columns and more, where the row has room: the pane too (`%4`) when another pane of that window reads the same.
    Apart,
}

impl Say {
    fn row(waiting: bool, w: usize) -> Say {
        match (w >= 80, waiting) {
            (true, _) => Say::Apart,
            (false, true) => Say::Short,
            (false, false) => Say::Plain,
        }
    }
}

/// The number and the name of its window, and the session where there are several.
pub(crate) fn place(h: &HostPanes, p: &PaneRow, say: Say) -> String {
    let mut s = if say != Say::Short && h.panes.iter().any(|o| o.session != p.session) {
        format!("{}:{} {}", p.session, p.window, p.window_name)
    } else {
        format!("{} {}", p.window, p.window_name)
    };
    if say == Say::Apart
        && h.panes.iter().any(|o| {
            o.pane_id != p.pane_id
                && o.session == p.session
                && o.window == p.window
                && o.window_name == p.window_name
        })
    {
        s.push_str(&format!(" %{}", p.pane_id));
    }
    s
}

use daneel_core::state::{Degree, SHELLS};

/// What goes on in it.
/// `narrow`: a queue row under 80 columns (board 48): the state's words, never the agent's title; snoozed is `snoozed · back HH:MM`.
fn work(p: &PaneRow, waiting: bool, narrow: bool, now: i64, offset: i64) -> (String, Style) {
    // Agents put a mark of their own before the title.
    let title = match p.title.split_once(' ') {
        Some((m, rest)) if m.chars().count() == 1 && !m.is_ascii() => rest,
        _ => &p.title,
    };
    let Some(s) = p.state else {
        // believe: "agent ended · last said asks", "agent · no state"
        if p.ended() {
            let gone = pv::AGENT_ENDED.get();
            let t = match p.last {
                Some(l) => pv::LAST_SAID.fill(&[&gone, &says(l).0]).to_string(),
                None => gone.to_owned(),
            };
            return (t, faint_style());
        }
        if p.degree == Degree::NoState {
            return (pv::AGENT_NO_STATE.get().to_owned(), text_style());
        }
        // Many programs leave the title of the shell before.
        return if SHELLS.contains(&p.command.as_str()) {
            (pv::SHELL.get().to_owned(), faint_style())
        } else {
            (p.command.clone(), text_style())
        };
    };
    let (what, why) = says(s);
    let title = if title.is_empty() { &p.command } else { title };
    let t = if waiting && narrow && p.snoozed > 0 {
        let at = (p.snoozed + offset).rem_euclid(86_400) / 60;
        pv::SNOOZED_BACK
            .fill(&[
                &format_args!("{:02}", at / 60),
                &format_args!("{:02}", at % 60),
            ])
            .to_string()
    } else if waiting && narrow {
        format!("{what}{why}")
    } else if waiting && p.snoozed > 0 {
        // Board Panel: "asks a question · snoozed 15 m, back at 17:05".
        let left = ((p.snoozed - now).max(0) + 59) / 60;
        let at = (p.snoozed + offset).rem_euclid(86_400) / 60;
        pv::SNOOZED_LEFT
            .fill(&[
                &what,
                &why,
                &left,
                &format_args!("{:02}", at / 60),
                &format_args!("{:02}", at % 60),
                &title,
            ])
            .to_string()
    } else if waiting {
        format!("{what}{why} · {title}")
    } else if p.command == "claude" || *title == p.command {
        title.to_owned()
    } else {
        format!("{} · {title}", p.command)
    };
    (t, text_style())
}

/// The counts at the right of a heading or a folder row, where they fit after `x`: each state's, the snoozed, the idle (none where 0).
fn counts_right(
    f: &mut Frame,
    y: usize,
    x: usize,
    n: &[usize; STATES],
    snoozed: usize,
    idle: usize,
) {
    let w = f.width();
    let some = n.iter().copied().zip(marks()).chain([
        (snoozed, (theme::glyph("◷"), faint_style())),
        (idle, ("·", faint_style())),
    ]);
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
        let style = if style.bg == 0 { *style } else { text_style() };
        x = f.put(x, y, n, style, w) + usize::from(i + 1 < some.len());
    }
}

/// The age column at a row's end: four cells, or what `now` takes in the language drawn ("ahora", "teraz").
fn age_width() -> usize {
    columns(pv::AGE_NOW.get()).max(4)
}

/// A line of an order's text as one cell row can hold it.
fn one_line(s: &str) -> Cow<'_, str> {
    if s.contains('\t') {
        Cow::Owned(s.replace('\t', "    "))
    } else {
        Cow::Borrowed(s)
    }
}

/// The rows an order's card leaves to the list, at least.
const CARD_LEAVES: usize = 10;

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
    use super::{MenuPlace, faint_style, menu_place};
    use crate::model::{Own, Panel};
    use daneel_client::panel::from_wire;
    use daneel_core::keymap::Keymap;

    fn text(p: &mut Panel, w: usize, h: usize) -> String {
        let f = p.render(w, h);
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// A row's age is how long it has waited, not since its last output; a lower bound is said as one.
    #[test]
    fn a_rows_age_is_how_long_it_has_waited() {
        for (since, least, want) in [(700, false, "5m"), (700, true, "≥5m"), (990, true, "≥0m")]
        {
            let wire = format!(
                r#"{{"hosts":[{{"host":"host-a","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{{"session":"s","window":1,"pane_id":1,"window_name":"w1","command":"claude","state":"blocked","path":"/","title":"t","activity":1000,"since":{since},"since_least":{least}}}]}}]}}"#
            );
            let mut p = Panel::new(
                Keymap::preset("default").expect("there is one"),
                Own {
                    name: Some("host-a".to_owned()),
                    home: None,
                },
            );
            p.news(
                daneel_client::panel::from_wire(&daneel_json::parse(&wire).expect("JSON"))
                    .expect("an answer"),
                1000,
            );
            let drawn = text(&mut p, 100, 20);
            let row = drawn.lines().find(|l| l.contains("w1")).expect("its row");
            // the right edge of the row
            assert!(row.trim_end().ends_with(want), "{want}: {row:?}");
        }
    }

    /// The queue lists the ask that has waited longest first, though it redraws all the time.
    #[test]
    fn the_panels_queue_goes_by_how_long_it_has_waited() {
        let pane = |id: u32, name: &str, since: i64, activity: i64| {
            format!(
                r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":"blocked","path":"/","title":"t","activity":{activity},"since":{since}}}"#
            )
        };
        let wire = format!(
            r#"{{"hosts":[{{"host":"host-a","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{},{}]}}]}}"#,
            pane(1, "newer", 900, 901),
            pane(2, "older", 100, 1000)
        );
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            daneel_client::panel::from_wire(&daneel_json::parse(&wire).expect("JSON"))
                .expect("an answer"),
            1000,
        );
        let drawn = text(&mut p, 100, 20);
        let at = |w: &str| drawn.find(w).unwrap_or_else(|| panic!("{w}: {drawn}"));
        assert!(at("older") < at("newer"), "{drawn}");
    }

    /// A working agent's age stays its last output, whenever it began to work: a stalled one shows. One that waits says how long.
    #[test]
    fn only_a_row_that_waits_is_aged_by_its_state() {
        let pane = |id: u32, name: &str, state: &str, activity: i64| {
            format!(
                r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":"{state}","path":"/","title":"t","activity":{activity},"since":100}}"#
            )
        };
        let wire = format!(
            r#"{{"hosts":[{{"host":"host-a","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{},{},{}]}}]}}"#,
            pane(1, "asking", "blocked", 1000),
            pane(2, "stalled", "working", 400),
            pane(3, "busy", "working", 1000)
        );
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            daneel_client::panel::from_wire(&daneel_json::parse(&wire).expect("JSON"))
                .expect("an answer"),
            1000,
        );
        let drawn = text(&mut p, 100, 20);
        for (name, age) in [("asking", "15m"), ("stalled", "10m"), ("busy", "now")] {
            let row = drawn.lines().find(|l| l.contains(name)).expect("its row");
            assert!(row.trim_end().ends_with(age), "{name}: {row:?}");
        }
    }

    /// Hand check b5b1d7c N6, as a class: what could not be read is not empty. No title, list, count or footer says that nothing waits, was
    /// missed or is there, over an answer that is none, one without rows or with the rows of before, or one of hosts that have not answered.
    #[test]
    fn a_panel_that_could_not_read_does_not_say_that_nothing_waits() {
        use daneel_client::panel::Answer;
        let rows = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[{"session":"s","window":1,"pane_id":1,"window_name":"w1","command":"claude","state":"blocked","path":"/","title":"t","activity":5}]}]}"#;
        let unknown = r#"{"hosts":[{"host":"host-a","ok":false,"current":false},{"host":"host-b","ok":false,"current":false}]}"#;
        // the usual moment after a restart: this machine's own host has answered, the others not yet (re-audit of hc5)
        let some = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[]},{"host":"host-b","ok":false,"current":false},{"host":"host-c","ok":false,"current":false}]}"#;
        let failed = r#"{"hosts":[{"host":"host-b","ok":false,"current":true,"age_ms":90000000,"error":{"code":"timeout","message":"no answer"},"panes":[]}]}"#;
        let read = |t: &str| from_wire(&daneel_json::parse(t).expect("JSON")).expect("an answer");
        for before in [None, Some(Answer::Hosts(Vec::new())), Some(read(rows))] {
            for now in [
                None,
                Some(Answer::OtherConfig),
                Some(Answer::OtherVersion),
                Some(Answer::NoService),
                Some(Answer::Silent),
                Some(read(unknown)),
                Some(read(some)),
                Some(read(failed)),
            ] {
                if now.is_none() && before.is_some() {
                    continue;
                }
                for w in [30, 38, 45, 56, 64, 100] {
                    let mut p = Panel::new(
                        Keymap::preset("default").expect("there is one"),
                        Own {
                            name: Some("host-a".to_owned()),
                            home: None,
                        },
                    );
                    if let Some(b) = &before {
                        p.news(b.clone(), 0);
                    }
                    if let Some(n) = &now {
                        p.news(n.clone(), 0);
                    }
                    let at = format!("{w}, {before:?}, {now:?}");
                    let t = text(&mut p, w, 20);
                    for no in ["nothing needs you", "0 hosts", "0 of 0", "waits is not esc"] {
                        assert!(!t.contains(no), "{at}, {no}:\n{t}");
                    }
                    if matches!(now, Some(Answer::OtherConfig)) && w >= 38 {
                        assert!(
                            t.contains("old settings: daneel client reload"),
                            "{at}:\n{t}"
                        );
                    }
                    if now.is_none() {
                        assert!(t.contains("asking…"), "{at}:\n{t}");
                    }
                    if now == Some(read(some)) {
                        assert!(t.contains("2 hosts not read"), "{at}:\n{t}");
                    }
                    let mut filtered = |q: &str| {
                        for c in q.chars() {
                            p.key(daneel_term::Key::Char(c));
                        }
                        let t = text(&mut p, w, 20);
                        p.key(daneel_term::Key::Esc);
                        t
                    };
                    let t = filtered("/x");
                    let known = now == Some(read(some)) || now == Some(read(failed));
                    let count = t.contains(" of ") || t.contains("on 0 hosts");
                    assert!(known || !count, "{at}, the filter's count:\n{t}");
                    // a service that has just started has missed nothing: only without an answer is it not known
                    if matches!(now, Some(Answer::Hosts(_))) {
                        continue;
                    }
                    p.key(daneel_term::Key::Char('N'));
                    let t = text(&mut p, w, 20);
                    let said = t.contains("nothing missed") || t.contains("missed · 0");
                    assert!(!said, "{at}, the missed list:\n{t}");
                }
            }
        }
    }

    /// F6 of the same: a piece of the detail line that would be cut to a letter or two is left out.
    #[test]
    fn the_detail_line_ends_in_no_stump() {
        let answer = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[{"session":"s","window":1,"pane_id":1,"window_name":"w1","command":"claude","state":"blocked","path":"/srv/a/long/way","title":"new checkout and more words of it","activity":5}]}]}"#;
        for w in 56..100 {
            let mut p = Panel::new(
                Keymap::preset("default").expect("there is one"),
                Own {
                    name: Some("host-a".to_owned()),
                    home: None,
                },
            );
            p.news(
                from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
                0,
            );
            let t = text(&mut p, w, 24);
            let line = t
                .lines()
                .find(|l| l.contains("/srv/a/long/way · claude"))
                .unwrap_or_else(|| panic!("{w}: no detail line\n{t}"));
            let last = line.trim_end().rsplit(" · ").next().unwrap_or("");
            assert!(
                !last.ends_with('…') || last.chars().count() >= 10,
                "{w}: {line}"
            );
        }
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
        p.look(crate::model::Peek::Here(1, 1), Ok("a\nb\nc\nd\ne\n"));
        assert_eq!(
            p.preview
                .as_ref()
                .and_then(|(_, l)| l.as_ref().ok())
                .map(Vec::len),
            Some(3)
        );
    }

    /// Panel item 6: another machine's pane is looked at where it answers and its agent is installed; elsewhere the preview says why not.
    #[test]
    fn another_machines_preview_where_it_can_be() {
        use crate::model::Peek;
        let answer = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", true, &[]),
            host("host-b", true, &[pane(1, 1, r#""done""#)])
        );
        let mut p = with(&answer);
        assert!(
            matches!(p.looking(), Some(Ok(Peek::There(ref h, _, 1))) if h == "host-b"),
            "{:?}",
            p.looking()
        );
        let t = text(&mut p, 80, 24);
        assert!(
            t.contains("as it was when chosen") && t.contains("looking…"),
            "{t}"
        );
        // an answer for another pane is never shown under this one, nor one of another server with the same number (audit)
        let Some(Ok(Peek::There(_, server, _))) = p.looking() else {
            panic!("{:?}", p.looking());
        };
        let other = daneel_client::panel::ServerId {
            start_time: server.start_time + 1,
            ..server
        };
        for of in [
            Peek::There("host-b".into(), other, 1),
            Peek::There("host-b".into(), server, 2),
        ] {
            p.look(of, Ok("NOT THIS ONE"));
            let t = text(&mut p, 80, 24);
            assert!(!t.contains("NOT THIS ONE") && t.contains("looking…"), "{t}");
        }
        p.look(Peek::There("host-b".into(), server, 1), Ok("THIS ONE"));
        assert!(text(&mut p, 80, 24).contains("THIS ONE"));
        p.look(
            Peek::There("host-b".into(), server, 1),
            Err("that pane is gone"),
        );
        assert!(text(&mut p, 80, 24).contains("not shown: that pane is gone"));
        p.streamed(vec!["host-b".to_owned()]);
        let t = text(&mut p, 80, 24);
        assert!(
            t.contains("· its agent is sent along with every call"),
            "{t}"
        );
        assert!(matches!(p.looking(), Some(Err(_))));
    }

    /// The row menu's place: a selected row reckoned past the last row (not drawn) lies Over, it does not wrap below zero (audit of the
    /// send-file popup: an unguarded subtraction); Low covers the detail line and never the row.
    #[test]
    fn the_row_menu_finds_a_place_at_any_size() {
        assert_eq!(menu_place(10, 8, 6, 6, 5, 1), (false, MenuPlace::Over, 3));
        assert_eq!(menu_place(10, 8, 7, 7, 5, 0), (false, MenuPlace::Over, 3));
        let (_, place, room) = menu_place(16, 13, 10, 11, 23, 1);
        assert_eq!((place, room), (MenuPlace::Low(11), 11));
        // at the smallest sizes drawn, with the menu open on the first and the last row: the box stays in the frame
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[pane(1, 1, r#""working""#), pane(2, 2, r#""done""#)]
            )
        );
        for (w, h) in [(24, 6), (25, 7), (30, 8), (56, 9), (24, 12)] {
            for down in [false, true] {
                let mut p = with(&answer);
                if down {
                    p.key(daneel_term::Key::Down);
                }
                p.key(daneel_term::Key::Char('.'));
                let f = p.render(w, h);
                let (top, bottom, left, right) = p.menu_box.expect("the menu is drawn");
                assert!(
                    top <= bottom && bottom < h && left <= right && right < w,
                    "{w}×{h}: box {top}..{bottom}, {left}..{right}"
                );
                drop(f);
            }
        }
    }

    /// Board 44: under 24×6 a popup says only that, in what room there is; at 24×6 it draws.
    #[test]
    fn too_small_says_so() {
        let mut p = with(&format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""working""#)])
        ));
        let t = text(&mut p, 23, 6);
        let words = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            words.contains("too small: 23×6 · daneel needs 24×6 · esc closes"),
            "{t}"
        );
        assert!(p.rows.iter().all(Option::is_none), "nothing to click");
        let t = text(&mut p, 12, 3);
        assert!(t.starts_with("too small: "), "{t}");
        assert!(!text(&mut p, 24, 6).contains("too small"));
        let mut pal =
            crate::palette::Palette::new(crate::recent::Uses::default(), Vec::new(), None, None, 0);
        let f = pal.render(30, 5);
        let t: String = (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
            .collect();
        assert!(t.contains("too small: 30×5"), "{t}");
    }

    /// Board 44: wrapped at a blank, never cut; a word longer than the line is split; a wide character that does not fit still moves on.
    #[test]
    fn a_message_wraps_and_is_never_cut() {
        let l: Vec<&str> = super::lines_of("Searched host, project and title", 16).collect();
        assert_eq!(l, ["Searched host,", "project and", "title"]);
        let l: Vec<&str> = super::lines_of("abcdefghij", 4).collect();
        assert_eq!(l, ["abcd", "efgh", "ij"]);
        let l: Vec<&str> = super::lines_of("中文", 1).collect();
        assert_eq!(l, ["中", "文"]);
        assert_eq!(super::lines_of("", 10).count(), 0);
    }

    fn with(answer: &str) -> Panel {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
            0,
        );
        p
    }

    fn pane(id: u32, window: u32, state: &str) -> String {
        format!(
            r#"{{"session":"s","window":{window},"pane_id":{id},"window_name":"w{window}","command":"zsh","state":{state},"path":"/","title":"","activity":5}}"#
        )
    }

    fn host(name: &str, ok: bool, panes: &[String]) -> String {
        let error = if ok {
            String::new()
        } else {
            r#""error":{"code":"host_timeout","message":"no answer"},"#.to_owned()
        };
        format!(
            r#"{{"host":"{name}",{error}"current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{}]}}"#,
            panes.join(",")
        )
    }

    /// F6: esc is in the header at every width, the last thing dropped (after the counts words); the footers and the help drop whole hints
    /// and words, and never cut one of their own.
    #[test]
    fn esc_is_in_the_header_at_every_width() {
        let answer = format!(
            r#"{{"hosts":[{},{},{},{},{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""blocked""#)]),
            host("host-b", true, &[pane(1, 1, "null")]),
            host("host-c", true, &[]),
            host("host-d", true, &[]),
            host("host-e", true, &[]),
        );
        for w in [30, 45, 55, 56, 57, 60, 62, 64, 70, 80, 100, 140] {
            let t = text(&mut with(&answer), w, 24);
            let head = t.lines().next().unwrap_or("").trim_end().to_owned();
            assert!(head.ends_with("esc"), "{w}: {head:?}");
            assert!(head.starts_with(" daneel"), "{w}: {head:?}");
        }
        // the counts words go first: at 64 the first row says esc and what fits of the counts
        let t = text(&mut with(&answer), 64, 24);
        assert!(
            t.lines().next().unwrap_or("").contains("1 needs you"),
            "{t}"
        );
    }

    /// The header says how many machines' use the shares are over when that is not all of them, and only where the use columns show.
    /// Negatives: every machine counted, none counted, a panel under 80 columns (no use columns), one at 80 where it would push out this
    /// machine's name.
    #[test]
    fn the_header_says_when_the_shares_leave_a_machine_out() {
        let claude = r#"{"session":"s","window":0,"pane_id":0,"window_name":"w","command":"claude","state":"working","path":"/","title":"","claude_session":"0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","use":[5000,5000]}"#;
        let answer = |a: bool, b: bool, c: bool| {
            let h = |name: &str, counted: bool| {
                host(name, true, &[claude.to_owned()]).replacen(
                    r#""current""#,
                    if counted {
                        r#""use":true,"current""#
                    } else {
                        r#""current""#
                    },
                    1,
                )
            };
            format!(
                r#"{{"hosts":[{},{},{}]}}"#,
                h("host-a", a),
                h("host-b", b),
                h("host-c", c)
            )
        };
        let head = |answer: &str, w: usize| {
            text(&mut with(answer), w, 24)
                .lines()
                .next()
                .unwrap_or("")
                .to_owned()
        };
        let some = answer(true, true, false);
        assert!(
            head(&some, 120).contains("· 3 hosts · use: 2 of 3 machines"),
            "{}",
            head(&some, 120)
        );
        assert!(head(&some, 120).ends_with("esc "), "{}", head(&some, 120));
        for (what, answer, w) in [
            ("all", answer(true, true, true), 120),
            ("none", answer(false, false, false), 120),
            ("under 80", some.clone(), 79),
        ] {
            let h = head(&answer, w);
            assert!(
                !h.contains("use:") && h.trim_end().ends_with("esc"),
                "{what}: {h:?}"
            );
        }
        // at 80 with a host offline the counts are long: the use segment gives way, never "you are on host-a ◆" (audit: it pushed that out
        // up to about 90 columns); at 100 both fit
        let offline = some.replacen(
            r#"{"host":"host-c","#,
            r#"{"host":"host-c","error":{"code":"host_timeout","message":"no answer"},"#,
            1,
        );
        let h = head(&offline, 80);
        assert!(
            h.contains("· 3 hosts · 2 online")
                && !h.contains("use:")
                && h.contains("you are on host-a ◆  esc"),
            "{h:?}"
        );
        let h = head(&offline, 100);
        assert!(
            h.contains("use: 2 of 3 machines") && h.contains("you are on host-a ◆  esc"),
            "{h:?}"
        );
    }

    /// F6: at 64×24 the help and the menu's footers have no word cut by …, in either order of hints.
    #[test]
    fn no_word_of_the_panel_is_cut_at_64() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""blocked""#)])
        );
        let mut p = with(&answer);
        p.help = true;
        let t = text(&mut p, 64, 24);
        let last = t.lines().next_back().unwrap_or("");
        assert!(last.contains("esc back") && !last.contains('…'), "{last:?}");
        let mouse = t.lines().find(|l| l.contains("mouse")).unwrap_or("");
        assert!(!mouse.contains('…'), "{mouse:?}");
    }

    /// F6: two panes of one window read alike in the queue; from 80 columns the row names the pane too.
    #[test]
    fn alike_panes_of_one_window_name_the_pane_at_80() {
        // each in a folder of its own: two in one would add a note that names the other's pane (same.rs) at any width
        let alike = |id: u32| {
            format!(
                r#"{{"session":"s","window":1,"pane_id":{id},"window_name":"agent","command":"claude","state":"blocked","path":"/srv/{id}","title":"","activity":5}}"#
            )
        };
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[alike(4), alike(7)])
        );
        let wide = text(&mut with(&answer), 80, 24);
        assert!(
            wide.contains("1 agent %4") && wide.contains("1 agent %7"),
            "{wide}"
        );
        let narrow = text(&mut with(&answer), 64, 24);
        assert!(!narrow.contains('%'), "{narrow}");
    }

    /// Board 43 A: no agent anywhere. The title says nothing needs you; the list says so, and each host what it has open, not each shell.
    #[test]
    fn no_agent_anywhere() {
        let answer = format!(
            r#"{{"hosts":[{},{},{}]}}"#,
            host(
                "host-a",
                true,
                &[pane(1, 1, "null"), pane(2, 2, "null"), pane(3, 3, "null")]
            ),
            host("host-b", true, &[pane(1, 1, "null")]),
            host("host-c", true, &[]),
        );
        let t = text(&mut with(&answer), 64, 20);
        assert!(!t.contains("online"), "every host online is no news:\n{t}");
        for want in [
            "nothing needs you · 3 hosts",
            "n new session on a host… · ? keys · esc close",
            "Nothing needs you, and no agent is running.",
            "3 tabs · no agent in them",
            "1 tab · no agent in it",
            "nothing open",
        ] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
        // one that waits: "1 needs you", and the list as ever
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[pane(1, 1, r#""done""#), pane(2, 2, "null")]
            ),
        );
        let t = text(&mut with(&answer), 64, 20);
        assert!(
            t.contains("1 needs you · 1 host") && !t.contains("online"),
            "{t}"
        );
        assert!(!t.contains("no agent"), "{t}");
        // board 43 B: one host, no ←→ hosts in the footer
        assert!(!t.contains("hosts "), "{t}");
    }

    /// ANSWER panel-shells (b): the panel is an agent inbox: a shell (no agent state) is no row, and no `·` count, unless panel.show_shells.
    #[test]
    fn shells_are_listed_only_when_asked() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[
                    pane(1, 1, r#""working""#),
                    pane(2, 2, "null"),
                    pane(3, 3, r#""idle""#)
                ]
            ),
        );
        let mut p = with(&answer);
        let t = text(&mut p, 80, 20);
        assert!(
            t.contains("w1") && t.contains("w3") && !t.contains("w2"),
            "{t}"
        );
        p.show_shells(true);
        let t = text(&mut p, 80, 20);
        assert!(
            t.contains("w1") && t.contains("w2") && t.contains("w3"),
            "{t}"
        );
    }

    /// Panel release check F2: a pane that runs an agent is a row with no state too (an agent with no hook of Daneel's), counted with the
    /// idle `·`, and the panel is not "no agent is running"; a shell with no state is still none, and one an agent left idle is a row.
    #[test]
    fn an_agent_with_no_state_is_a_row() {
        let of = |id: u32, command: &str| {
            pane(id, id, "null").replace(r#""command":"zsh""#, &format!(r#""command":"{command}""#))
        };
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[
                    of(1, "claude"),
                    of(2, "zsh"),
                    of(3, "opencode"),
                    // a wrapper's pane, `zsh -c "…claude…; exec zsh"`, its done seen: idle (own.rs seen)
                    pane(4, 4, r#""idle""#),
                    of(5, "bwrap"),
                    of(6, "claudex")
                ]
            )
        );
        let mut p = with(&answer);
        let t = text(&mut p, 80, 20);
        assert!(
            ["w1", "w3", "w4", "w5"].iter().all(|w| t.contains(w))
                && !t.contains("w2")
                && !t.contains("w6"),
            "{t}"
        );
        assert!(t.contains("·4") && !t.contains("no agent"), "{t}");
    }

    /// believe, as the service sends it (degree, why): an agent that ended is a faint row with its last word and no count; another program
    /// in front keeps its state, counted; an agent with no state is "agent · no state" in the idle class; a wrapper's sh with a state is counted as that state.
    /// Negative: the same panes from a service of before (no degree) end nothing: the ended ones count as their state again.
    #[test]
    fn an_ended_agent_is_a_faint_row_without_a_count() {
        let of = |id: u32, command: &str, state: &str, believed: Option<(&str, &str)>| {
            let mut p = pane(id, id, state)
                .replace(r#""command":"zsh""#, &format!(r#""command":"{command}""#));
            if let Some((degree, why)) = believed {
                p = p.replace(
                    r#""activity":5"#,
                    &format!(r#""activity":5,"degree":"{degree}","why":"{why}""#),
                );
            }
            p
        };
        let answer = |b: bool| {
            let w = |d, y| b.then_some((d, y));
            format!(
                r#"{{"hosts":[{}]}}"#,
                host(
                    "host-a",
                    true,
                    &[
                        of(1, "zsh", r#""done""#, w("ended", "ended")),
                        of(2, "vi", r#""blocked""#, w("unconfirmed", "not_in_front")),
                        of(3, "claude", "null", w("no_state", "no_state")),
                        of(4, "sh", r#""working""#, w("unconfirmed", "wrapper")),
                    ]
                )
            )
        };
        let mut p = with(&answer(true));
        let t = text(&mut p, 100, 20);
        for want in ["agent ended · last said done", "agent · no state"] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
        // one working, one asks (vi in front: unconfirmed, still counted), the no-state agent idle; the ended done is no count
        assert!(
            t.contains("⧗1") && t.contains("·1") && t.contains("!1"),
            "{t}"
        );
        assert!(!t.contains("✓1"), "{t}");
        let mut old = with(&answer(false));
        let t = text(&mut old, 100, 20);
        assert!(
            t.contains("✓1") && t.contains("!1") && !t.contains("agent ended"),
            "{t}"
        );
    }

    /// Board 43 C: a filter that matches nothing says what was searched, on how many hosts, which of them only in a last snapshot, and how
    /// to get out; the count says 0 of N.
    #[test]
    fn a_filter_that_matches_nothing_says_what_it_searched() {
        let answer = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""working""#)]),
            host("host-b", false, &[pane(1, 1, r#""done""#)]),
        );
        let mut p = with(&answer);
        for c in "/zzz".chars() {
            p.key(daneel_term::Key::Char(c));
        }
        p.key(daneel_term::Key::Enter);
        let t = text(&mut p, 100, 20);
        for want in [
            "No session matches \"zzz\".",
            "Searched host, tab, folder, program, state and title on 2 hosts.",
            "host-b is reconnecting: its last snapshot was searched.",
            "esc clears the filter · / edits it",
            "0 of 2",
        ] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
    }

    /// Audits of 5d5013c: under a banner the row menu still goes below its row, never over it; the count leaves the filter its own room;
    /// "no agent is running" only when every host has answered, and no host answering is said first.
    #[test]
    fn what_the_audits_of_the_empty_states_found() {
        let answer = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", true, &[pane(1, 1, "null"), pane(2, 2, "null")]),
            host("host-b", true, &[pane(1, 1, "null")]),
        );
        let mut p = with(&answer);
        p.show_shells(true);
        let t = text(&mut p, 80, 24);
        assert!(t.contains("no agent is running"), "{t}");
        p.key(daneel_term::Key::Char('.'));
        let f = p.render(80, 24);
        let at = p
            .rows
            .iter()
            .position(|r| *r == Some(p.cur.at()))
            .expect("the selected row is drawn");
        let (top, bottom, _, _) = p.menu_box.expect("the menu is drawn");
        assert!(
            at < top || at > bottom,
            "row {at} under the box {top}..{bottom}:\n{}",
            (0..f.height())
                .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
                .collect::<String>()
        );
        drop(f);
        // and every item is there, the first and the last (a cut one was gone with no sign): the box takes the footer's row
        let t = text(&mut p, 80, 24);
        for item in ["Open here", "Send a file…", "Close view"] {
            assert!(t.contains(item), "{item}:\n{t}");
        }
        assert!(
            !t.contains("esc back to the list"),
            "the footer under the box:\n{t}"
        );
        // a long filter and its count (the shells shown: of none listed the count is 0 of 0, F7)
        let mut p = with(&answer);
        p.show_shells(true);
        p.key(daneel_term::Key::Char('/'));
        for c in "abcdefghijklmnopqrstuvwxyz0123456789XY".chars() {
            p.key(daneel_term::Key::Char(c));
        }
        let t = text(&mut p, 64, 20);
        let search = t.lines().nth(1).expect("the search line");
        assert!(
            search.contains("XY") && search.contains("0 of 3"),
            "{search}"
        );
        // a host that failed may have agents: not calm, and the banner says the hosts do not answer
        let answer = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", true, &[pane(1, 1, "null")]),
            host("host-b", false, &[]),
        );
        let t = text(&mut with(&answer), 80, 24);
        assert!(
            !t.contains("no agent is running") && t.contains("No host answers"),
            "{t}"
        );
        // nor a host not heard from yet
        let answer = format!(
            r#"{{"hosts":[{},{{"host":"host-b","ok":true,"current":false}}]}}"#,
            host("host-a", true, &[pane(1, 1, "null")]),
        );
        let t = text(&mut with(&answer), 80, 24);
        assert!(!t.contains("no agent is running"), "{t}");
        // this machine alone: where the first host is added, over the agents too, and not while something is looked for
        for state in ["null", r#""working""#] {
            let one = host("host-a", true, &[pane(1, 1, state)]);
            let mut p = with(&format!(r#"{{"hosts":[{one}]}}"#));
            let t = text(&mut p, 80, 24);
            assert!(
                t.contains("No other host is watched yet: the bar's menu"),
                "{t}"
            );
            p.key(daneel_term::Key::Char('/'));
            p.key(daneel_term::Key::Char('p'));
            let t = text(&mut p, 80, 24);
            assert!(!t.contains("No other host"), "{t}");
            // two hosts, one of them not heard from
            let t = text(
                &mut with(&format!(
                    r#"{{"hosts":[{one},{{"host":"host-b","ok":true,"current":false}}]}}"#
                )),
                80,
                24,
            );
            assert!(!t.contains("No other host"), "{t}");
        }
        // the filter finds a host by the alias it is shown as
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""working""#)])
        );
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: None,
                home: None,
            },
        );
        p.labels = vec![("host-a".to_owned(), "Desk".to_owned())];
        p.news(
            from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
            0,
        );
        for c in "/desk".chars() {
            p.key(daneel_term::Key::Char(c));
        }
        let t = text(&mut p, 80, 24);
        assert!(t.contains("w1") && !t.contains("No session matches"), "{t}");
    }

    /// A row of a session that holds roles shows their marks after its place, in the order the service sends them; a role the configuration
    /// does not have shows nothing.
    #[test]
    fn a_row_shows_the_marks_of_its_roles() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[pane(1, 1, r#""working""#).replace(
                    r#""activity":5"#,
                    r#""activity":5,"roles":["lead","gone","held"]"#
                )]
            )
        );
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: None,
                home: None,
            },
        );
        p.role_marks = vec![
            ("lead".to_owned(), "★".to_owned()),
            ("held".to_owned(), "H".to_owned()),
        ];
        p.news(
            from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
            0,
        );
        let t = text(&mut p, 80, 24);
        assert!(t.contains("1 w1 ★ H"), "{t}");
        p.role_marks.clear();
        let t = text(&mut p, 80, 24);
        assert!(t.contains("1 w1") && !t.contains("★"), "{t}");
    }

    /// Board 43 C: no other host answers: the rows are last snapshots, and this machine's agents still count.
    #[test]
    fn no_host_answers() {
        let answer = format!(
            r#"{{"hosts":[{},{},{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""working""#)]),
            host("host-b", false, &[pane(1, 1, r#""done""#)]),
            host("host-c", false, &[]),
        );
        let t = text(&mut with(&answer), 80, 24);
        for want in [
            "No host answers right now. The rows below are last snapshots.",
            "host-a is here: its own agents still count.",
        ] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
        let answer = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""working""#)]),
            host("host-b", true, &[pane(1, 1, r#""done""#)]),
        );
        assert!(!text(&mut with(&answer), 80, 24).contains("No host answers"));
    }

    /// Board 44: a host that is tried again says "reconnecting 0:42" (since it went down, as the bar's ◐ m:ss) and then the message.
    #[test]
    fn a_reconnecting_host_says_for_how_long() {
        let answer = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""working""#)]),
            host("host-b", false, &[pane(1, 1, r#""done""#)])
                .replace(r#""current":true"#, r#""current":true,"down_at":-42"#),
        );
        let t = text(&mut with(&answer), 80, 24);
        assert!(t.contains("host-b ◐ reconnecting 0:40 · no answer"), "{t}");
        // audit: one that never answered counts no clock for ever, but says since when (as the bar)
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-b", false, &[])
                .replace(r#""current":true"#, r#""current":true,"down_at":3600"#)
                .replace(r#""age_ms":1,"#, "")
        );
        let t = text(&mut with(&answer), 80, 24);
        assert!(
            t.contains("host-b ◐ reconnecting since 01:00 · no answer"),
            "{t}"
        );
        // not known since when: as before
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-b", false, &[pane(1, 1, r#""done""#)])
        );
        let t = text(&mut with(&answer), 80, 24);
        assert!(
            // the header (the preview's reason is the row menu's, `state_of`)
            t.contains("host-b ◐ stale, seen 0s ago · no answer") && !t.contains("◐ reconnecting"),
            "{t}"
        );
    }

    #[test]
    fn a_host_asleep_or_never_answered_says_so_in_its_line() {
        for (field, said) in [
            (
                "asleep_since",
                "host-b · asleep or off since 01:00 · no answer",
            ),
            (
                "unanswered_since",
                "host-b ◐ not answered since the service started at 01:00 · no answer",
            ),
        ] {
            let answer = format!(
                r#"{{"hosts":[{}]}}"#,
                host("host-b", false, &[pane(1, 1, r#""done""#)]).replace(
                    r#""current":true"#,
                    &format!(r#""current":true,"{field}":3600"#)
                )
            );
            let t = text(&mut with(&answer), 100, 24);
            assert!(t.contains(said), "{t}");
        }
    }

    /// Audit (board 48): a page is the list's rows; under 56 columns a queue pane is two of them, so PageDown moves half as many panes.
    #[test]
    fn a_page_is_rows() {
        let panes: Vec<String> = (1..=24).map(|i| pane(i, i, r#""blocked""#)).collect();
        let answer = format!(r#"{{"hosts":[{}]}}"#, host("host-a", true, &panes));
        let moved = |w| {
            let mut p = with(&answer);
            let _ = p.render(w, 20);
            let (from, rows) = (p.cur.at(), p.page.saturating_sub(1).max(1));
            p.key(daneel_term::Key::PageDown);
            (p.cur.at() - from, rows)
        };
        let (wide, rows) = moved(60);
        assert_eq!(wide, rows, "a line a pane");
        let (narrow, rows) = moved(50);
        assert_eq!(narrow, rows.div_ceil(2), "two rows a pane");
    }

    /// Narrow layouts: under 80 columns no preview; under 56 each queue row is two lines; under 43 (the panel in a 45-column client's popup) the footer is only open and keys; a
    /// click on either line of a two-line row selects it.
    #[test]
    fn narrow_layouts() {
        let answer = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host(
                "host-a",
                true,
                &[
                    pane(1, 1, r#""blocked""#),
                    // a folder of its own: two agents in one would add a note to the words (same.rs)
                    pane(2, 2, r#""done""#).replace(r#""path":"/""#, r#""path":"/srv/b""#)
                ]
            ),
            host("host-b", true, &[pane(3, 1, r#""working""#)]),
        );
        let mut p = with(&answer);
        // The preview is drawn only at 100 columns; under 80 the footer says it is hidden, and the preview header is not drawn.
        let t100 = text(&mut p, 100, 40);
        assert!(
            t100.contains("preview") && !t100.contains("preview hidden"),
            "{t100}"
        );
        let t64 = text(&mut p, 64, 24);
        assert!(
            t64.contains("preview hidden") && !t64.contains("preview ·"),
            "the footer says the preview is hidden, no preview area:\n{t64}"
        );
        let t50 = text(&mut p, 50, 20);
        // board 48: 45 to 55 columns say `⏎ open · . menu · ? keys`; the filter hint and the note come where both fit
        assert!(
            t50.contains("⏎ open · . menu · ? keys") && !t50.contains("preview ·"),
            "{t50}"
        );
        assert!(
            t64.contains("⏎ open · . menu · / filter · ? keys · preview hidden"),
            "{t64}"
        );
        // Under 56 columns a queue row is two lines: the host and window first, the state words on the next.
        let lines: Vec<&str> = t50.lines().collect();
        let words = lines
            .iter()
            .position(|l| l.trim() == "asks")
            .expect("the ask's words");
        assert!(
            lines[words - 1].contains("host-a") && lines[words - 1].contains("w1"),
            "the first line has the host and window:\n{t50}"
        );
        // The narrow title says only the need: no hosts.
        assert!(!lines[0].contains("hosts"), "{}", lines[0]);
        // Under 45 columns the footer is only open and keys.
        let t40 = text(&mut p, 40, 20);
        assert_eq!(
            t40.lines().last().expect("the footer").trim(),
            "⏎ open · ? keys",
            "{t40}"
        );
        // A click on the second line of a two-line row selects that row.
        let mut q = with(&answer);
        q.key(daneel_term::Key::Down);
        let _ = q.render(50, 20);
        let first = q
            .rows
            .iter()
            .position(|r| *r == Some(1))
            .expect("the first queue row's first line");
        assert_eq!(
            q.rows[first + 1],
            Some(1),
            "its second line is the same row"
        );
        q.mouse(daneel_term::Mouse {
            button: 0,
            x: 4,
            y: u16::try_from(first + 1).unwrap(),
            press: true,
        });
        assert_eq!(q.cur.at(), 1, "a click on the second line selects the row");
    }

    const MISSED: &str = include_str!("../../../tests/fixtures/panel-missed.json");

    fn missed_panel() -> Panel {
        with(MISSED)
    }

    /// Board 47: `N` shows the list in the queue's place, newest first, with the state each item has now.
    #[test]
    fn n_lists_what_was_missed_newest_first() {
        use daneel_term::Key;
        let mut p = missed_panel();
        let queue = text(&mut p, 120, 30);
        assert!(queue.contains("N missed 5"), "the footer says so:\n{queue}");
        assert_eq!(p.key(Key::Char('N')), crate::model::Then::Stay);
        let t = text(&mut p, 120, 30);
        let words = |t: &str| {
            t.lines()
                .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
        };
        let lines = words(&t);
        assert!(lines[0].contains("missed · 5"), "{t}");
        let rows: Vec<&str> = lines
            .iter()
            .map(String::as_str)
            .map(|l| l.trim_start_matches('◆').trim_start())
            .filter(|l| l.starts_with(char::is_numeric))
            .collect();
        assert_eq!(
            rows,
            [
                "16:41 ! host-b 0 agent asks",
                "16:32 ! host-a 1 editor asks · now working",
                "16:20 ✗ host-a 4 evil error",
                "15:58 ✓ host-e 0 agent done",
                "15:10 ! host-a 7 deploy asks · gone",
            ],
            "{t}"
        );
        assert!(!t.contains("NEED YOU"), "the queue is not shown:\n{t}");
    }

    /// Esc and N go back to the queue and send what was shown; nothing shown, nothing sent; an entry that comes while it is open is shown, so
    /// it is sent, and one that comes after is not.
    #[test]
    fn esc_and_n_go_back_and_clear_what_was_shown() {
        use crate::model::Then;
        use daneel_term::Key;
        for back in [Key::Esc, Key::Char('N')] {
            let mut p = missed_panel();
            p.key(Key::Char('N'));
            let _ = text(&mut p, 120, 30);
            let Then::MissedDone(mut ids) = p.key(back) else {
                panic!("the clear");
            };
            ids.sort_unstable();
            assert_eq!(ids, [5, 6, 7, 8, 9], "{back:?}");
            assert!(!p.missed_open);
            assert!(p.missed_shown().is_empty());
            // gone here at once, and the queue's footer with it
            assert_eq!(p.missed_count(), 0);
            assert!(!text(&mut p, 120, 30).contains("missed"));
        }
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        let _ = text(&mut p, 120, 30);
        let more = MISSED.replacen(
            r#""missed": ["#,
            r#""missed": [{"id":10,"host":"host-b","server":{"pid":11,"start_time":101},"pane":1,"window":1,"name":"vim","kind":"error","at":1800031400,"now":"error"},"#,
            1,
        );
        assert_ne!(more, MISSED, "the fixture has the field as written here");
        p.news(
            from_wire(&daneel_json::parse(&more).expect("JSON")).expect("an answer"),
            0,
        );
        let _ = text(&mut p, 120, 30);
        let Then::MissedDone(ids) = p.key(Key::Esc) else {
            panic!("the clear");
        };
        assert!(ids.contains(&10), "{ids:?}");
        // after it is closed an entry that comes is not what was shown
        let mut q = missed_panel();
        q.key(Key::Char('N'));
        let _ = text(&mut q, 120, 30);
        q.key(Key::Esc);
        q.news(
            from_wire(&daneel_json::parse(&more).expect("JSON")).expect("an answer"),
            0,
        );
        assert!(q.missed_shown().is_empty());
        // an empty list has nothing to send
        let mut e = with(include_str!("../../../tests/fixtures/panel.json"));
        assert_eq!(e.key(Key::Char('N')), Then::Stay);
        assert_eq!(e.key(Key::Esc), Then::Stay);
        assert!(!e.missed_open);
    }

    /// An outcome in the list (Move here's) says it short on its line and whole under the list while it is the chosen one, whatever the width;
    /// it is seen, and cleared, only once all of it was drawn: not from a row that was not chosen, nor from a body too low for it.
    #[test]
    fn an_outcome_is_read_whole_under_the_list_and_cleared_only_then() {
        use crate::model::Then;
        use daneel_term::Key;
        let whole = "host-b did not answer: Claude may or may not have ended there; nothing was opened here; it can go on on host-b with `claude --resume 0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3` there, or here with Continue here once host-b has released it";
        // the pane of the newest entry, which has one of its own too; a little older than that
        let more = MISSED.replacen(
            r#""missed": ["#,
            &format!(r#""missed": [{{"id":10,"host":"host-b","server":{{"pid":11,"start_time":101}},"pane":0,"window":0,"name":"agent","kind":"error","at":1800031100,"now":"gone","short":"nothing opened here","whole":"{whole}"}},"#),
            1,
        );
        assert_ne!(more, MISSED, "the fixture has the field as written here");
        let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        for (w, h) in [(180, 30), (80, 24), (50, 24)] {
            let mut p = with(&more);
            p.key(Key::Char('N'));
            let t = text(&mut p, w, h);
            assert!(t.contains("nothing opened here"), "{w}: {t}");
            assert!(!t.contains("may or may not"), "not the chosen one: {t}");
            assert!(!p.missed_shown().contains(&10), "{w}");
            let at = p
                .missed_rows
                .iter()
                .position(|&(h, m)| p.hosts[h].missed[m].id == 10);
            for _ in 0..at.expect("listed") {
                p.key(Key::Down);
            }
            // too low for all of it: not read
            let _ = text(&mut p, w, 3);
            assert!(!p.missed_shown().contains(&10), "{w}: cut");
            let t = text(&mut p, w, h);
            assert!(flat(&t).contains(whole), "{w}: {t}");
            // the next answer leaves it chosen, though its pane has another entry
            p.news(
                from_wire(&daneel_json::parse(&more).expect("JSON")).expect("an answer"),
                0,
            );
            let t = text(&mut p, w, h);
            assert!(flat(&t).contains(whole), "{w}: {t}");
            let Then::MissedDone(ids) = p.key(Key::Esc) else {
                panic!("the clear");
            };
            assert!(ids.contains(&10), "{w}");
        }
        // a small popup: it is cut with a sign, ↓ goes on in it before it goes to the next entry, and its end read is read
        let mut cut = 0;
        for h in 8..16 {
            let mut p = with(&more);
            p.key(Key::Char('N'));
            let row = p
                .missed_rows
                .iter()
                .position(|&(h, m)| p.hosts[h].missed[m].id == 10);
            let at = row.expect("listed");
            for _ in 0..at {
                p.key(Key::Down);
            }
            let mut t = text(&mut p, 50, h);
            let mut seen = String::new();
            for _ in 0..20 {
                seen.push_str(&t);
                if p.missed_shown().contains(&10) {
                    break;
                }
                let sign = t
                    .split("↓ ")
                    .skip(1)
                    .any(|r| r.starts_with(|c: char| c.is_ascii_digit()));
                assert!(sign, "no sign of the rest at {h}: {t}");
                cut += 1;
                p.key(Key::Down);
                t = text(&mut p, 50, h);
                assert_eq!(p.missed_cur.at(), at, "{h}: {t}");
            }
            assert!(p.missed_shown().contains(&10), "{h}: {t}");
            for word in whole.split(' ') {
                assert!(seen.contains(word), "{h}: {word} not shown: {seen}");
            }
            p.key(Key::Down);
            assert_eq!(p.missed_cur.at(), at + 1, "{h}");
        }
        assert!(cut > 0, "no height cut it");
    }

    /// ⏎ goes to the pane as the queue's ⏎ does (here: a tab; another machine's: a view), and says so when the pane is gone.
    #[test]
    fn enter_goes_to_the_pane_if_it_is_still_there() {
        use crate::model::Then;
        use daneel_term::Key;
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        // the first: host-b's pane 0
        assert!(matches!(p.key(Key::Enter), Then::Join { pane: 0, .. }));
        // the second: this machine's pane 1
        p.key(Key::Down);
        assert_eq!(
            p.key(Key::Enter),
            Then::Open {
                server: 10,
                pane: 1
            }
        );
        // the last: gone
        p.key(Key::End);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert_eq!(p.message.as_deref(), Some("that pane is gone"));
        assert!(p.missed_open, "it stays");
        // q closes the panel
        assert_eq!(p.key(Key::Char('q')), Then::Close);
    }

    /// Hand check (F0): the list changed its order under the cursor (an entry made again ~10 s after its toast) and Enter opened another pane.
    /// The cursor follows its entry, by id, through news that reorders the list or puts a new one on top.
    #[test]
    fn the_cursor_follows_its_entry_through_news() {
        use crate::model::Then;
        use daneel_term::Key;
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        p.key(Key::Down);
        p.key(Key::Down);
        // the third, newest first: id 7, this machine's pane 6
        let news = |p: &mut Panel, answer: &str| {
            p.news(
                from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
                0,
            );
        };
        // id 7 becomes the newest; and a new entry 10 goes on top
        let reordered = MISSED
            .replacen(r#""id": 7, "host": "host-a", "server": {"pid": 10, "start_time": 100}, "pane": 6, "window": 4, "name": "evil", "kind": "error", "at": 1800030000"#,
                r#""id": 7, "host": "host-a", "server": {"pid": 10, "start_time": 100}, "pane": 6, "window": 4, "name": "evil", "kind": "error", "at": 1800039000"#, 1)
            .replacen(r#""missed": ["#, r#""missed": [{"id": 10, "host": "host-e", "server": {"pid": 12, "start_time": 102}, "pane": 1, "window": 0, "name": "agent", "kind": "error", "at": 1800039999, "now": "error"}, "#, 1);
        assert_ne!(reordered.matches("1800039").count(), 0);
        assert_eq!(
            reordered.matches("1800039").count(),
            2,
            "both edits applied"
        );
        news(&mut p, &reordered);
        assert_eq!(
            p.key(Key::Enter),
            Then::Open {
                server: 10,
                pane: 6
            }
        );
        // its pane asks anew: another entry (another id, on top), the same pane
        let anew = reordered
            .replacen(r#""id": 7, "#, r#""id": 70, "#, 1)
            .replacen("1800039000", "1800040000", 1);
        assert_ne!(anew, reordered);
        news(&mut p, &anew);
        assert_eq!(
            p.key(Key::Enter),
            Then::Open {
                server: 10,
                pane: 6
            }
        );
        // it left the list (seen on another client): what slid under the cursor is not opened by a key that was on its way
        let from = reordered.find(r#"{"id": 7, "#).expect("the entry");
        let to = from + reordered[from..].find("}, {").expect("one after it") + 3;
        news(
            &mut p,
            &format!("{}{}", &reordered[..from], &reordered[to..]),
        );
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert_eq!(p.message.as_deref(), Some(crate::model::SLID));
        assert_ne!(p.key(Key::Enter), Then::Stay, "the second one is meant");
    }

    /// F0's class in the queue: the selected pane goes (closed, or out of a filter) and the one that slid under the cursor is not opened, marked
    /// or snoozed by a key pressed for the other. The first key says so; a move, a click or the second key is meant.
    #[test]
    fn a_key_does_not_act_on_what_slid_under_the_cursor() {
        use crate::model::Then;
        use daneel_term::Key;
        let wire = |panes: &[String]| format!(r#"{{"hosts":[{}]}}"#, host("host-a", true, panes));
        let news = |p: &mut Panel, answer: &str| {
            p.news(
                from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
                0,
            );
        };
        let ask = r#""blocked""#;
        let two = wire(&[pane(1, 1, ask), pane(2, 2, ask), pane(3, 3, ask)]);
        let one = wire(&[pane(2, 2, ask), pane(3, 3, ask)]);
        let open = |pane| Then::Open { server: 1, pane };
        let mut p = with(&two);
        assert_eq!(p.key(Key::Enter), open(1));
        let start = || {
            let mut p = with(&two);
            news(&mut p, &one);
            p
        };
        for k in [Key::Enter, Key::Char('z'), Key::Char('n')] {
            let mut p = start();
            assert_eq!(p.key(k), Then::Stay, "{k:?}");
            assert_eq!(p.message.as_deref(), Some(crate::model::SLID));
            assert_ne!(p.key(k), Then::Stay, "the second {k:?} is meant");
        }
        // news that says the same does not make it meant
        let mut p = start();
        news(&mut p, &one);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        // a move is a choice
        let mut p = start();
        p.key(Key::Down);
        assert_eq!(p.key(Key::Enter), open(3));
        // Home where it already is is not (open.rs pressed Home on the first row, then ⏎, and was told to press again)
        let mut p = start();
        p.key(Key::Home);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert_eq!(p.message.as_deref(), Some(crate::model::SLID));
        // the menu that closed with its pane
        let mut p = with(&two);
        p.key(Key::Char('.'));
        assert!(p.menu.is_some());
        news(&mut p, &one);
        assert!(p.menu.is_none());
        assert_eq!(p.key(Key::Enter), Then::Stay);
        // the menu is of the selected pane too (audit A4): . then z snoozed the wrong one
        let mut p = start();
        assert_eq!(p.key(Key::Char('.')), Then::Stay);
        assert!(p.menu.is_none());
        assert_eq!(p.message.as_deref(), Some(crate::model::SLID));
        // the ⏎ that only ends the typing of a filter chooses nothing; another letter does
        let mut p = with(&two);
        p.key(Key::Char('/'));
        p.key(Key::Char('w'));
        news(&mut p, &one);
        p.key(Key::Enter);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        let mut p = with(&two);
        p.key(Key::Char('/'));
        news(&mut p, &one);
        p.key(Key::Char('w'));
        p.key(Key::Enter);
        assert_eq!(p.key(Key::Enter), open(2));
        // a click on a row is a choice, one beside the rows is none
        let click = |p: &mut Panel, y: usize| {
            p.mouse(daneel_term::Mouse {
                button: 0,
                x: 5,
                y: y as u16,
                press: true,
            })
        };
        let mut p = start();
        text(&mut p, 120, 30);
        click(&mut p, 0);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        let mut p = start();
        text(&mut p, 120, 30);
        let y = p.rows.iter().position(Option::is_some).expect("a row");
        click(&mut p, y);
        assert_eq!(p.key(Key::Enter), open(2));
        // a key that chooses nothing leaves it as it is
        let mut p = start();
        p.key(Key::Char('?'));
        p.key(Key::Esc);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        // a configuration read again arranges the list too
        let shell = "null";
        let mut p = with(&wire(&[pane(1, 1, shell), pane(2, 2, r#""working""#)]));
        p.show_shells(true);
        while p.selected().is_some_and(|(_, r)| r.pane_id != 1) {
            p.key(Key::Down);
        }
        assert_eq!(p.key(Key::Enter), open(1));
        p.show_shells(false);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert_eq!(p.message.as_deref(), Some(crate::model::SLID));
        // z keeps it in the list: what happens to it later is not that key's doing (audit A2)
        let mut p = with(&two);
        assert!(matches!(p.key(Key::Char('z')), Then::Snooze { .. }));
        news(&mut p, &two);
        let snoozed = two.replacen(
            r#""state":"blocked""#,
            r#""state":"blocked","snoozed_until":9999999999"#,
            1,
        );
        news(&mut p, &snoozed);
        assert!(
            p.selected()
                .is_some_and(|(_, r)| r.pane_id == 1 && r.snoozed > 0)
        );
        news(&mut p, &one);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        // one's own key made it leave a filter: the next is what one goes on with
        let done = r#""done""#;
        let mut p = with(&wire(&[pane(1, 1, done), pane(2, 2, done)]));
        p.only("done");
        assert_eq!(p.key(Key::Char('x')), Then::Seen { server: 1, pane: 1 });
        news(&mut p, &wire(&[pane(1, 1, r#""idle""#), pane(2, 2, done)]));
        assert_eq!(p.key(Key::Char('x')), Then::Seen { server: 1, pane: 2 });
    }

    /// Audit A3, A4: the queue under the missed list and the list itself slide each by itself; the help's find opens an entry as ⏎ does.
    #[test]
    fn the_queue_and_the_missed_list_slide_each_by_itself() {
        use crate::model::{SLID, Then};
        use daneel_term::Key;
        let news = |p: &mut Panel, answer: &str| {
            p.news(
                from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
                0,
            );
        };
        // without the pane the queue's cursor is on
        let mut p = missed_panel();
        let (host, id) = p
            .selected()
            .map(|(h, r)| (h.name.clone(), r.pane_id))
            .expect("one is selected");
        assert_eq!(
            (host.as_str(), id),
            ("host-a", 2),
            "the fixture's first ask"
        );
        let less = MISSED.replacen(
            r#""window_id": 2, "pane_id": 2, "#,
            r#""window_id": 2, "pane_id": 72, "#,
            1,
        );
        assert_ne!(less, MISSED);
        p.key(Key::Char('N'));
        news(&mut p, &less);
        assert!(
            matches!(p.key(Key::Enter), Then::Join { pane: 0, .. }),
            "its entry did not move"
        );
        p.key(Key::Esc);
        assert_eq!(p.key(Key::Enter), Then::Stay, "the queue's did");
        assert_eq!(p.message.as_deref(), Some(SLID));
        // the entry goes, and ⏎ on the help's found row is the same ⏎
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        let from = MISSED.find(r#"{"id": 9, "#).expect("the entry");
        let to = from + MISSED[from..].find("}, {").expect("one after it") + 3;
        let gone = format!("{}{}", &MISSED[..from], &MISSED[to..]);
        news(&mut p, &gone);
        p.key(Key::Char('?'));
        for c in "/open".chars() {
            p.key(Key::Char(c));
        }
        p.key(Key::Enter);
        if p.help {
            p.key(Key::Enter);
        }
        assert!(!p.help && p.missed_open);
        assert_eq!(p.message.as_deref(), Some(SLID));
        // shown anew, it starts anew
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        news(&mut p, &gone);
        p.missed_open = false;
        p.key(Key::Char('N'));
        assert_ne!(p.key(Key::Enter), Then::Stay);
    }

    const ENDED_A: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const ENDED_B: &str = "1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

    /// Two hosts, each with a session that ended (host-b's later, its tab there in the group infra), the service seeing since 14:00.
    fn ended_answer(since: i64, entries: bool) -> String {
        let item = |host: &str, id: &str, name: &str, at: i64, group: &str| {
            format!(
                r#"{{"host":"{host}","id":"{id}","window_name":"{name}","path":"/srv/example/{name}","at":{at},"group":{group}}}"#
            )
        };
        let items = if entries {
            [
                item("host-a", ENDED_A, "api", 55_000, "null"),
                item("host-b", ENDED_B, "web", 58_000, r#""infra""#),
            ]
            .join(",")
        } else {
            String::new()
        };
        let host = |h: &str| {
            format!(
                r#"{{"host":"{h}","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[]}}"#
            )
        };
        format!(
            r#"{{"hosts":[{},{}],"ended":{{"since":{since},"items":[{items}]}}}}"#,
            host("host-a"),
            host("host-b")
        )
    }

    #[test]
    fn e_lists_what_ended_newest_first_and_enter_continues() {
        use daneel_term::Key;
        let mut p = with(&ended_answer(50_400, true));
        p.continues = true;
        assert_eq!(p.key(Key::Char('E')), crate::model::Then::Stay);
        let t = text(&mut p, 100, 30);
        let lines: Vec<String> = t
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        assert!(lines[0].contains("ended · 2"), "{t}");
        assert!(
            lines[1].contains("seen ending since 14:00 · a restart forgets"),
            "{t}"
        );
        let rows: Vec<&str> = lines
            .iter()
            .map(|l| l.trim_start_matches('◆').trim_start())
            .filter(|l| l.starts_with(char::is_numeric))
            .collect();
        assert_eq!(
            rows,
            [
                "16:06 host-b web /srv/example/web",
                "15:16 host-a api /srv/example/api"
            ],
            "{t}"
        );
        // the first row, host-b's: continued; host-a's is this machine's own (the panel is host-a): refused with the row menu's words
        let b = crate::model::Then::Continue {
            host: "host-b".to_owned(),
            id: daneel_client::SessionId::parse(ENDED_B).expect("an id"),
            path: "/srv/example/web".to_owned(),
            // the group its tab had there (ended.rs, snapshot4): the tab here opens in it
            group: Some("infra".to_owned()),
        };
        assert_eq!(p.key(Key::Enter), b);
        assert_eq!(p.key(Key::Char('c')), b, "`c` too");
        p.key(Key::Down);
        assert_eq!(p.key(Key::Enter), crate::model::Then::Stay);
        assert_eq!(p.message.as_deref(), Some("it is here already"));
        p.key(Key::Up);
        // news that puts a newer entry first: the chosen one stays chosen (audit: the same answer again proved nothing)
        let newer = ended_answer(50_400, true).replacen(
            r#""items":["#,
            r#""items":[{"host":"host-b","id":"2f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","window_name":"db","path":"/srv/example/db","at":59000},"#,
            1,
        );
        assert!(newer.contains("/srv/example/db"), "{newer}");
        p.news(
            from_wire(&daneel_json::parse(&newer).expect("JSON")).expect("an answer"),
            0,
        );
        assert_eq!(p.key(Key::Enter), b);
        p.continues = false;
        assert_eq!(p.key(Key::Enter), crate::model::Then::Stay);
        assert_eq!(
            p.message.as_deref(),
            Some("continuing is off: set sync.command")
        );
        for back in [Key::Esc, Key::Char('E')] {
            p.ended_show();
            assert_eq!(p.key(back), crate::model::Then::Stay, "{back:?}");
            assert!(!p.ended_open, "{back:?}");
        }
        // q closes the panel, as in the missed list
        p.ended_show();
        assert_eq!(p.key(Key::Char('q')), crate::model::Then::Close);
    }

    /// `f` on an ended entry forks it, by the row menu's reasons: this machine's own entry too (Continue here refuses it), not with sync none.
    #[test]
    fn f_on_an_ended_entry_forks_it_this_machines_own_too() {
        use daneel_term::Key;
        let mut p = with(&ended_answer(50_400, true));
        p.continues = true;
        p.key(Key::Char('E'));
        let fork =
            |host: &str, id: &str, path: &str, group: Option<&str>| crate::model::Then::Fork {
                host: host.to_owned(),
                id: daneel_client::SessionId::parse(id).expect("an id"),
                path: path.to_owned(),
                group: group.map(str::to_owned),
            };
        assert_eq!(
            p.key(Key::Char('f')),
            fork("host-b", ENDED_B, "/srv/example/web", Some("infra"))
        );
        p.key(Key::Down);
        let own = p.key(Key::Char('f'));
        assert!(
            matches!(&own, crate::model::Then::Fork { host, path, .. } if host == "host-a" && path == "/srv/example/api"),
            "{own:?}"
        );
        p.continues = false;
        assert_eq!(p.key(Key::Char('f')), crate::model::Then::Stay);
        assert_eq!(
            p.message.as_deref(),
            Some("forking is off: set sync.command")
        );
    }

    /// An off host's entries are drawn faint; a host that answers keeps its names drawn as heads.
    #[test]
    fn an_off_hosts_ended_entries_are_faint() {
        use daneel_term::Key;
        let off = ended_answer(50_400, true).replacen(
            r#"{"host":"host-b","current":true,"age_ms":1"#,
            r#"{"host":"host-b","current":true,"ok":false,"error":{"code":"host_timeout","message":"no"},"age_ms":90000000"#,
            1,
        );
        assert_ne!(
            off,
            ended_answer(50_400, true),
            "host-b's health in the answer"
        );
        let style_of = |answer: &str, word: &str| {
            let mut p = with(answer);
            p.continues = true;
            p.key(Key::Char('E'));
            let f = p.render(100, 30);
            (0..f.height())
                .find_map(|y| {
                    let row: String = f.row(y).iter().map(|c| c.ch).collect();
                    let x = row.find(&format!(" {word} "))?;
                    // the first row is the chosen one, on another background: the ink is what says it
                    let st = f.row(y)[row[..x + 1].chars().count()].style;
                    Some((st.fg, st.attrs))
                })
                .expect("the entry")
        };
        assert_eq!(
            style_of(&ended_answer(50_400, true), "web"),
            style_of(&ended_answer(50_400, true), "api")
        );
        assert_ne!(
            style_of(&off, "web"),
            style_of(&off, "api"),
            "host-b off: faint"
        );
        let faint = super::faint_style();
        assert_eq!(style_of(&off, "web"), (faint.fg, faint.attrs));
    }

    /// hosts.<name>.sync = false: that host's sessions are never moved, so the list of what can be continued leaves them out.
    #[test]
    fn a_host_that_moves_no_session_has_none_in_the_ended_list() {
        use daneel_term::Key;
        let mut p = with(&ended_answer(50_400, true));
        p.continues = true;
        p.key(Key::Char('E'));
        assert_eq!(p.ended_rows.len(), 2);
        p.unsynced(vec!["host-b".to_owned()]);
        let t = text(&mut p, 100, 30);
        assert!(
            t.contains("ended · 1") && !t.contains("/srv/example/web"),
            "{t}"
        );
        assert!(t.contains("/srv/example/api"), "{t}");
        // this machine's own (the panel is host-a): kept, Enter says it is here already, as with sync on
        p.unsynced(vec!["host-a".to_owned()]);
        let t = text(&mut p, 100, 30);
        assert!(
            t.contains("ended · 2") && t.contains("/srv/example/api"),
            "{t}"
        );
        p.unsynced(Vec::new());
        assert_eq!(p.ended_rows.len(), 2, "back when it syncs again");
    }

    #[test]
    fn an_empty_ended_list_says_since_when() {
        use daneel_term::Key;
        for (since, said) in [
            (50_400, "none seen ending since 14:00"),
            (0, "this service keeps no list of the sessions that ended"),
        ] {
            let mut p = with(&ended_answer(since, false));
            p.key(Key::Char('E'));
            let t = text(&mut p, 100, 30);
            let row = t.lines().find(|l| l.contains(said)).expect("said");
            assert_eq!(row.trim(), said, "{t}");
            assert_eq!(p.key(Key::Enter), crate::model::Then::Stay, "nothing there");
        }
    }

    /// An empty list says so, and the queue's footer has no `N missed`.
    #[test]
    fn nothing_missed_says_so() {
        use daneel_term::Key;
        let mut p = with(include_str!("../../../tests/fixtures/panel.json"));
        assert!(!text(&mut p, 120, 30).contains("missed"));
        p.key(Key::Char('N'));
        let t = text(&mut p, 64, 24);
        assert!(t.contains("nothing missed"), "{t}");
        assert!(
            t.lines().next().is_some_and(|l| l.contains("missed · 0")),
            "{t}"
        );
    }

    /// Panel release check F7: the filter's count is of the panes the panel would list, not of those it never lists (a shell, shells hidden):
    /// an agent and a shell, the agent's name typed, is `1 of 1`; with the shells shown, `1 of 2`.
    #[test]
    fn the_filter_counts_what_it_could_list() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[pane(1, 1, r#""done""#), pane(2, 2, "null")]
            ),
        );
        for (shells, want) in [(false, "1 of 1"), (true, "1 of 2")] {
            let mut p = with(&answer);
            p.show_shells(shells);
            p.key(daneel_term::Key::Char('/'));
            for c in "w1".chars() {
                p.key(daneel_term::Key::Char(c));
            }
            let t = text(&mut p, 80, 20);
            let search = t.lines().nth(1).expect("the search line");
            assert!(search.contains(want), "{shells}: {search}");
        }
    }

    /// Panel release check F6: board 48's 45 columns are the client's, whose popup gives the panel 43: there the footer is the 45 one (with
    /// `. menu`), and only under 43 open and keys.
    #[test]
    fn a_45_column_client_has_the_45_footer() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[pane(1, 1, r#""done""#)]),
        );
        let mut p = with(&answer);
        let foot = |p: &mut Panel, w| {
            text(p, w, 18)
                .lines()
                .last()
                .expect("the footer")
                .trim()
                .to_owned()
        };
        let at43 = foot(&mut p, 43);
        assert!(at43.contains(". menu") && at43.contains("? keys"), "{at43}");
        assert_eq!(foot(&mut p, 42), "⏎ open · ? keys");
    }

    /// Board 48's narrow rules hold: under 43 columns (a 45-column client's popup) the footer is open and keys only; the hint comes after the keys, never in their place;
    /// an entry is two rows under 56, as a queue row is.
    #[test]
    fn the_missed_hint_and_list_keep_the_narrow_rules() {
        use daneel_term::Key;
        let mut p = missed_panel();
        let t40 = text(&mut p, 40, 20);
        assert_eq!(
            t40.lines().last().expect("the footer").trim(),
            "⏎ open · ? keys",
            "{t40}"
        );
        for w in [45, 56, 64, 80, 120] {
            let t = text(&mut p, w, 24);
            let foot = t.lines().last().expect("the footer");
            assert!(foot.contains("? keys"), "{w}: {foot}");
            if foot.contains("missed") {
                assert!(foot.find("? keys") < foot.find("N missed"), "{w}: {foot}");
            }
        }
        p.key(Key::Char('N'));
        let t = text(&mut p, 45, 24);
        let rows: Vec<&str> = t.lines().filter(|l| l.contains("host-")).collect();
        assert_eq!(rows.len(), 5, "{t}");
        assert!(t.contains("asks · now working"), "{t}");
        let first = t.lines().position(|l| l.contains("16:41")).expect("a row");
        assert!(
            t.lines().nth(first + 1).expect("below").contains("asks"),
            "{t}"
        );
        // no room: nothing breaks
        for (w, h) in [(24, 6), (30, 8), (45, 7)] {
            let _ = text(&mut p, w, h);
        }
    }

    /// The help lists N, as built.
    #[test]
    fn the_help_lists_n() {
        use daneel_term::Key;
        let mut p = missed_panel();
        p.key(Key::Char('?'));
        let t = text(&mut p, 150, 40);
        assert!(t.contains("missed notifications"), "{t}");
    }

    /// Under `theme.glyphs = ascii` the panel's footers and the help name their keys (Enter, Up/Dn) and carry no ⏎ or arrow.
    #[test]
    fn the_footer_and_help_keys_are_ascii_when_ascii_is_installed() {
        if !crate::settings::tests::alone(
            "view::tests::the_footer_and_help_keys_are_ascii_when_ascii_is_installed",
        ) {
            return;
        }
        use daneel_core::theme;
        use daneel_term::Key;
        let keys = ['⏎', '↑', '↓', '←', '→'];
        let screens = |ascii: bool| {
            theme::install(&theme::DARK, "dark", false, ascii);
            let mut p = missed_panel();
            let mut out = vec![text(&mut p, 100, 24), text(&mut p, 40, 20)];
            p.key(Key::Char('N'));
            out.push(text(&mut p, 100, 24));
            p.key(Key::Char('N'));
            p.key(Key::Char('?'));
            out.push(text(&mut p, 150, 60));
            out
        };
        let unicode = screens(false);
        let ascii = screens(true);
        theme::install(&theme::DARK, "dark", false, false);
        assert!(unicode[0].contains("⏎ open") && unicode[1].contains("⏎ open · ? keys"));
        assert!(ascii[1].contains("Enter open · ? keys"), "{}", ascii[1]);
        assert!(
            ascii[2].contains("Enter go to it") && ascii[2].contains("Up/Dn choose"),
            "{}",
            ascii[2]
        );
        for (i, t) in ascii.iter().enumerate() {
            // the list's own marks and prose arrows are not keys
            let keyed: Vec<&str> = t
                .lines()
                .filter(|l| l.contains(keys) && !l.contains(" → ") && !l.contains("click:"))
                .collect();
            assert!(keyed.is_empty(), "screen {i}: {keyed:?}");
        }
    }

    /// The label rule: unique stays; the same label reads the session; the same session too reads the pane; no session known, the pane.
    #[test]
    fn a_label_that_collides_reads_the_session_and_then_the_pane() {
        use daneel_core::place::Spot;
        let spot = |session: &'static str, pane: i64| Spot {
            label: "host-a",
            window: 1,
            name: "zsh",
            session,
            pane,
        };
        let all = [spot("main", 4), spot("work", 5), spot("work", 6)];
        let place = |i: usize| all[i].place(all.iter().copied());
        assert_eq!(place(0), "host-a main:1 zsh");
        assert_eq!(place(1), "host-a work:1 zsh %5");
        assert_eq!(place(2), "host-a work:1 zsh %6");
        let alone = [
            spot("main", 4),
            Spot {
                name: "vim",
                ..spot("main", 5)
            },
        ];
        assert_eq!(alone[0].place(alone.iter().copied()), "host-a 1 zsh");
        let unknown = [spot("", 7), spot("main", 8)];
        assert_eq!(unknown[0].place(unknown.iter().copied()), "host-a 1 zsh %7");
        assert_eq!(
            unknown[1].place(unknown.iter().copied()),
            "host-a main:1 zsh"
        );
        // Release check of 185f14b, D3: a name in two sessions collides whatever the numbers (`# desk 14 vim`, `# desk 2 vim`); in one
        // session the numbers tell them apart
        let at = |session: &'static str, window: i64, pane: i64| Spot {
            window,
            name: "vim",
            ..spot(session, pane)
        };
        let two = [at("main", 14, 1), at("misc", 2, 2), at("main", 3, 3)];
        let place = |i: usize| two[i].place(two.iter().copied());
        assert_eq!(place(0), "host-a main:14 vim");
        assert_eq!(place(1), "host-a misc:2 vim");
        assert_eq!(place(2), "host-a main:3 vim");
        let one = [at("main", 14, 1), at("main", 2, 2)];
        assert_eq!(one[0].place(one.iter().copied()), "host-a 14 vim");
    }

    /// Hand check (hc3): three entries of three panes that all read `host-a 1 zsh` tell themselves apart in the list; a unique one is as it was.
    #[test]
    fn the_list_tells_entries_of_one_label_apart() {
        use daneel_term::Key;
        let base = include_str!("../../../tests/fixtures/panel.json");
        let entry = |id: u32, session: &str, pane: u32, name: &str, at: i64| {
            format!(
                r#"{{"id":{id},"host":"host-a","server":{{"pid":10,"start_time":100}},"pane":{pane},"window":1,"session":"{session}","name":"{name}","kind":"done","at":{at},"now":"done"}}"#
            )
        };
        let list = [
            entry(1, "main", 4, "zsh", 1_800_031_300),
            entry(2, "work", 5, "zsh", 1_800_031_200),
            entry(3, "work", 6, "zsh", 1_800_031_100),
            entry(4, "main", 7, "vim", 1_800_031_000),
        ];
        let text_ = base.trim_end().strip_suffix('}').expect("an object");
        let mut p = with(&format!("{text_},\"missed\":[{}]}}", list.join(",")));
        p.key(Key::Char('N'));
        let t = text(&mut p, 100, 20);
        for want in [
            "host-a main:1 zsh",
            "host-a work:1 zsh %5",
            "host-a work:1 zsh %6",
            "host-a 1 vim",
        ] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
    }

    /// `answer` with `n` missed entries of host-a's pane 1 (one each), newest first.
    fn many_missed(n: usize) -> Panel {
        let base = include_str!("../../../tests/fixtures/panel.json");
        let entries: Vec<String> = (0..n)
            .map(|i| {
                format!(
                    r#"{{"id":{},"host":"host-a","server":{{"pid":10,"start_time":100}},"pane":1,"window":1,"name":"editor","kind":"asks","at":{},"now":"working"}}"#,
                    100 + i,
                    1_800_031_000 - 60 * i
                )
            })
            .collect();
        let text = base.trim_end().strip_suffix('}').expect("an object");
        with(&format!("{text},\"missed\":[{}]}}", entries.join(",")))
    }

    /// Shown means drawn: a list longer than the screen clears only the rows that were on it, and scrolling shows more.
    #[test]
    fn only_the_drawn_rows_are_cleared() {
        use crate::model::Then;
        use daneel_term::Key;
        let mut p = many_missed(30);
        p.key(Key::Char('N'));
        let t = text(&mut p, 64, 12);
        let drawn = t.lines().filter(|l| l.contains("editor")).count();
        assert!(drawn > 0 && drawn < 30, "{t}");
        assert_eq!(p.missed_shown().len(), drawn);
        // down past the screen: the rows that come into view are shown too
        for _ in 0..12 {
            p.key(Key::Down);
        }
        let _ = text(&mut p, 64, 12);
        assert!(p.missed_shown().len() > drawn);
        let Then::MissedDone(ids) = p.key(Key::Esc) else {
            panic!("the clear");
        };
        assert!(ids.len() < 30, "{}", ids.len());
        // what was not drawn is still listed
        assert_eq!(p.missed_count(), 30 - ids.len());
    }

    /// A page is as many entries as the screen holds, also where an entry is two rows (under 56 columns): not two pages.
    #[test]
    fn a_page_of_the_list_is_one_screen() {
        use daneel_term::Key;
        let mut p = many_missed(30);
        p.key(Key::Char('N'));
        let t = text(&mut p, 45, 20);
        // the entries on the screen, counted off it (each is two rows here)
        let room = t.lines().filter(|l| l.contains("editor")).count();
        assert!(room > 1 && room < 30, "{t}");
        assert_eq!(p.page, room);
        p.key(Key::PageDown);
        assert_eq!(p.missed_cur.at(), room - 1);
        let _ = text(&mut p, 45, 20);
        // it is still in sight
        assert!(p.missed_cur.at() >= p.missed_top && p.missed_cur.at() < p.missed_top + room);
    }

    /// With no room for even one entry nothing is drawn, so nothing lands in the rows under it (the footer's).
    #[test]
    fn no_room_draws_no_entry() {
        use daneel_term::Key;
        let mut p = many_missed(3);
        p.key(Key::Char('N'));
        let mut f = daneel_term::Frame::new(45, 8);
        p.missed_list(&mut f, 3, 1);
        for y in 3..8 {
            assert!(f.row(y).iter().all(|c| c.ch == ' '), "row {y}");
        }
        assert!(p.missed_shown().is_empty());
    }

    /// `?` over the list: its ⏎ goes to the list's entry, never to the queue's hidden selection; anything else says to go back first.
    #[test]
    fn help_over_the_list_acts_on_the_list() {
        use crate::model::Then;
        use daneel_term::Key;
        let find = |p: &mut Panel, what: &str| {
            p.key(Key::Char('?'));
            p.key(Key::Char('/'));
            for c in what.chars() {
                p.key(Key::Char(c));
            }
            p.key(Key::Enter);
        };
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        find(&mut p, "open here");
        // the first entry is host-b's pane 0
        assert!(matches!(
            p.key(Key::Enter),
            Then::Join { ref host, pane: 0, .. } if host == "host-b"
        ));
        assert!(!p.help);
        assert!(p.missed_open);
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        find(&mut p, "snooze");
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert_eq!(p.message.as_deref(), Some("back to the queue first"));
        assert!(p.missed_open);
    }

    /// The list's footer has the panel's own keys.
    #[test]
    fn the_list_footer_follows_the_keys() {
        use daneel_term::Key;
        let mut p = missed_panel();
        p.key(Key::Char('N'));
        let foot = |p: &mut Panel| text(p, 120, 30).lines().last().expect("footer").to_owned();
        let f = foot(&mut p);
        assert!(
            f.contains("⏎ go to it") && f.contains("↑↓ choose") && f.contains("esc back"),
            "{f}"
        );
        p.keys.set("open", vec!["o".into()]);
        p.keys.set("close", vec!["q".into()]);
        p.keys.set("down", vec!["j".into()]);
        p.keys.set("up", vec!["k".into()]);
        let f = foot(&mut p);
        assert!(
            f.contains("o go to it") && f.contains("kj choose") && f.contains("N back"),
            "{f}"
        );
        assert!(!f.contains('⏎') && !f.contains("esc"), "{f}");
    }

    /// Board 48: a pane with its own title, in a session of its own.
    fn titled(id: u32, session: &str, state: &str, title: &str) -> String {
        format!(
            r#"{{"session":"{session}","window":{id},"pane_id":{id},"window_name":"w{id}","command":"claude","state":{state},"path":"/srv/x","title":"{title}","activity":5}}"#
        )
    }

    /// Board 48, under 80 columns: the filter row only while a filter is typed or set (and always from 80); the rule moves up.
    #[test]
    fn under_80_the_filter_row_shows_only_with_a_filter() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[titled(1, "s", r#""blocked""#, "may it run")]
            )
        );
        let mut p = with(&answer);
        for (w, h) in [(64, 24), (45, 20), (79, 24)] {
            let t = text(&mut p, w, h);
            assert!(!t.contains("filter by host"), "{w}:\n{t}");
            assert!(
                t.lines().nth(1).is_some_and(|l| l.starts_with('─')),
                "{w}:\n{t}"
            );
        }
        assert!(text(&mut p, 80, 24).contains("filter by host"));
        p.key(daneel_term::Key::Char('/'));
        p.key(daneel_term::Key::Char('x'));
        let t = text(&mut p, 64, 24);
        assert!(t.lines().nth(1).is_some_and(|l| l.contains("/  x")), "{t}");
    }

    /// Board 48, under 80 columns: a queue row is the host, the window's number and name, the state's words and the age; no session, no title.
    #[test]
    fn under_80_a_queue_row_is_host_window_words() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[
                    titled(1, "s1", r#""blocked""#, "may it run the tests"),
                    titled(2, "s2", r#""done""#, "footer links")
                ]
            )
        );
        let mut p = with(&answer);
        let wide = text(&mut p, 100, 24);
        assert!(
            wide.contains("s1:1 w1") && wide.contains("may it run the tests"),
            "{wide}"
        );
        let t = text(&mut p, 64, 24);
        let row = t.lines().find(|l| l.contains("w1")).expect("the ask");
        assert!(!row.contains("s1:") && !row.contains("may it run"), "{t}");
        assert!(row.contains("host-a 1 w1") && row.contains("asks"), "{t}");
        let narrow = text(&mut p, 45, 20);
        assert!(
            !narrow.contains("may it run") && !narrow.contains("s1:"),
            "{narrow}"
        );
    }

    /// Board 48: a snoozed row says `snoozed · back HH:MM` under 80 columns; a host heading there leaves out the idle count.
    #[test]
    fn under_80_snoozed_says_when_it_is_back_and_the_heading_has_no_idle() {
        let mut snoozed = titled(1, "s", r#""blocked""#, "t");
        snoozed = snoozed.replace(r#""activity":5"#, r#""activity":5,"snoozed_until":1000"#);
        let idle = titled(2, "s", r#""idle""#, "t");
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[snoozed, idle])
        );
        let mut p = with(&answer);
        let t = text(&mut p, 64, 24);
        assert!(t.contains("snoozed · back 00:16"), "{t}");
        let heading = t
            .lines()
            .find(|l| l.contains("host-a ● here"))
            .expect("heading");
        assert!(!heading.contains('·'), "no idle count under 80: {heading}");
        let wide = text(&mut p, 100, 24);
        let heading = wide
            .lines()
            .find(|l| l.contains("host-a ● here"))
            .expect("heading");
        assert!(heading.contains("·1"), "idle counted from 80: {heading}");
    }

    /// Board 48: no third line under the selected row under 56 columns.
    #[test]
    fn no_detail_line_under_56() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[titled(1, "s", r#""blocked""#, "t")])
        );
        let mut p = with(&answer);
        assert!(text(&mut p, 64, 24).contains("last output"));
        assert!(!text(&mut p, 50, 24).contains("last output"));
    }

    /// The reviewer's note on an ask (`daneel review`) after the row's words, labelled `review:` in its own colour, whole or not at all (a
    /// pointer to `daneel asks`); a row with none says nothing of it; a text the rule refuses never reaches the frame (from_wire drops it).
    #[test]
    fn an_asking_row_shows_its_review_labelled() {
        let review = |r: &str| {
            titled(1, "s", r#""blocked""#, "t").replace(
                r#""activity":5"#,
                &format!(r#""activity":5,"review":{}"#, daneel_json::Value::from(r)),
            )
        };
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[
                    review(
                        "REVIEWED only reads the log, fine to allow: it changes nothing anywhere"
                    ),
                    // a folder of its own: two agents in one would name each other (same.rs)
                    titled(2, "s", r#""blocked""#, "t2").replace("/srv/x", "/srv/y")
                ]
            )
        );
        let mut p = with(&answer);
        let t = text(&mut p, 160, 24);
        let row = |t: &str, w: &str| {
            t.lines()
                .filter(|l| l.contains(w) && !l.contains("preview"))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let one = row(&t, "w1");
        assert!(
            one.iter()
                .any(|l| l.contains("asks") && l.contains("review: REVIEWED only reads the log, fine to allow: it changes nothing anywhere")),
            "{t}"
        );
        assert!(row(&t, "w2").iter().all(|l| !l.contains("review:")), "{t}");
        // its own colour: not the words' style
        let f = p.render(160, 24);
        let y = (0..f.height())
            .find(|&y| {
                let line: String = f.row(y).iter().map(|c| c.ch).collect();
                line.contains("review: REVIEWED")
            })
            .expect("the row");
        let line: Vec<char> = f.row(y).iter().map(|c| c.ch).collect();
        let at = line
            .windows(7)
            .position(|w| w.iter().collect::<String>() == "review:")
            .expect("the label");
        let words = line
            .windows(4)
            .position(|w| w.iter().collect::<String>() == "asks")
            .expect("the words");
        assert_ne!(f.row(y)[at].style, f.row(y)[words].style, "{t}");
        // never cut (a cut can turn its meaning round): whole where it fits, else a pointer to daneel asks; at every width, and at the boundary
        const WHOLE: &str =
            "review: REVIEWED only reads the log, fine to allow: it changes nothing anywhere";
        const POINTER: &str = "review: (see daneel asks)";
        let mut fitted = None;
        for w in 80..=200 {
            let t = text(&mut p, w, 24);
            let r = row(&t, "w1")
                .into_iter()
                .find(|l| l.contains("asks"))
                .expect("the row");
            let whole = r.contains(WHOLE);
            assert!(
                whole || !r.contains("review: REV"),
                "a cut review at {w}:\n{t}"
            );
            if whole && fitted.is_none() {
                fitted = Some(w);
            }
            assert!(!whole || fitted.is_some());
            if !whole && w > 100 {
                assert!(fitted.is_none(), "whole at a narrower width only:\n{t}");
            }
            if w == 100 {
                assert!(r.contains(POINTER) && !r.contains('…'), "{t}");
            }
        }
        let w = fitted.expect("whole at some width");
        let mut r = |w| {
            let t = text(&mut p, w, 24);
            row(&t, "w1")
                .into_iter()
                .find(|l| l.contains("asks"))
                .expect("the row")
        };
        let (at, below) = (r(w), r(w - 1));
        assert!(
            at.contains(WHOLE) && below.contains(POINTER),
            "{w}: {at}\n{below}"
        );
        // a hostile text never arrives
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[review("fine\u{1b}]52;c;eA==\u{7}")])
        );
        let mut p = with(&answer);
        let t = text(&mut p, 160, 24);
        assert!(!t.contains("review:") && !t.contains("52;c"), "{t}");
    }

    /// An agent's row with the question its agent asks, in a folder of its own.
    fn asked(id: u32, state: &str, question: &str) -> String {
        titled(id, "s", state, "t")
            .replace(
                r#""activity":5"#,
                &format!(
                    r#""activity":5,"question":{}"#,
                    daneel_json::Value::from(question)
                ),
            )
            .replace("/srv/x", &format!("/srv/{id}"))
    }

    /// The frame's line of that row (its window's name, not the preview's).
    fn line_of(p: &mut Panel, w: usize, name: &str) -> Vec<char> {
        let f = p.render(w, 24);
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<Vec<char>>())
            .find(|l| {
                let s: String = l.iter().collect();
                s.contains(&format!(" {name} ")) && !s.contains("preview")
            })
            .unwrap_or_else(|| panic!("no row of {name}"))
    }

    /// With panel.ask_text an asking row draws its agent's question dim after its words, whole or cut with `…` by the row's room,
    /// never over the age (the row's last columns are the same with it and without, at every width); text tmux would read as a format is
    /// drawn as text and a control character as U+FFFD; a working row with a question (an answer that should not hold one) never draws it.
    /// Off, the default, no question text reaches the frame at any width (the negative).
    #[test]
    fn an_asking_row_shows_its_question_with_the_setting() {
        const Q: &str = "Allow Bash: rm -rf build #[fg=red]#{pid} \u{1b}[31m and then the tests of every crate in the workspace?";
        const SHOWN: &str = "Allow Bash: rm -rf build #[fg=red]#{pid} \u{fffd}[31m and then the tests of every crate in the workspace?";
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[
                    asked(1, r#""blocked""#, Q),
                    asked(2, r#""working""#, "STALE question of before")
                ]
            )
        );
        let mut p = with(&answer);
        assert!(!p.ask_text, "off by default");
        let mut off = Vec::new();
        for w in [45, 50, 64, 80, 100, 120, 160, 200, 240] {
            let t = text(&mut p, w, 24);
            assert!(
                !t.contains("Allow")
                    && !t.contains("STALE")
                    && !t.contains("#[fg")
                    && !t.contains('\u{fffd}'),
                "{w}:\n{t}"
            );
            if w >= 64 {
                off.push((w, line_of(&mut p, w, "w1")));
            }
        }
        p.ask_text = true;
        let t = text(&mut p, 240, 24);
        let one: String = line_of(&mut p, 240, "w1").iter().collect();
        assert!(one.contains("asks") && one.contains(SHOWN), "{t}");
        assert!(!t.contains("STALE"), "a working row's question:\n{t}");
        // dim: the faint style, not the words'
        let f = p.render(240, 24);
        let y = (0..f.height())
            .find(|&y| {
                f.row(y)
                    .iter()
                    .map(|c| c.ch)
                    .collect::<String>()
                    .contains("Allow Bash")
            })
            .expect("the row");
        let line: Vec<char> = f.row(y).iter().map(|c| c.ch).collect();
        let at = line
            .windows(5)
            .position(|w| w.iter().collect::<String>() == "Allow")
            .expect("the question");
        // (on the selection's paper: the first row is selected)
        assert_eq!(f.row(y)[at].style.fg, faint_style().fg);
        let words = line
            .windows(4)
            .position(|w| w.iter().collect::<String>() == "asks")
            .expect("the words");
        assert_ne!(f.row(y)[at].style, f.row(y)[words].style);
        // never over the age; whole, or cut with `…`
        let mut cut = 0;
        for (w, before) in &off {
            let now = line_of(&mut p, *w, "w1");
            assert_eq!(now[w - 6..], before[w - 6..], "the age at {w}");
            let s: String = now.iter().collect();
            if !s.contains(SHOWN) {
                cut += 1;
                assert!(s.contains("Allow") && s.contains('…'), "{w}: {s}");
            }
        }
        assert!(
            cut > 0 && cut < off.len(),
            "cut at some widths, whole at others"
        );
    }

    /// A question of wide characters is measured as the frame measures them, two cells each: cut, it never splits one, never runs
    /// into the age, and the `…` is in the row's room.
    #[test]
    fn a_wide_question_is_measured_in_cells() {
        const Q: &str = "\u{3053}\u{306e}\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{3092}\u{524a}\u{9664}\u{3057}\u{3066}\u{3082}\u{3088}\u{308d}\u{3057}\u{3044}\u{3067}\u{3059}\u{304b}\u{ff1f}\u{8a31}\u{53ef}\u{304c}\u{5fc5}\u{8981}\u{3067}\u{3059}";
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[asked(1, r#""blocked""#, Q)])
        );
        let mut p = with(&answer);
        let mut before = Vec::new();
        for w in 64..=160 {
            before.push(line_of(&mut p, w, "w1"));
        }
        p.ask_text = true;
        let mut whole = false;
        for (i, w) in (64..=160).enumerate() {
            let now = line_of(&mut p, w, "w1");
            assert_eq!(now[w - 6..], before[i][w - 6..], "the age at {w}");
            let first = Q.chars().next().expect("a character");
            let Some(start) = now.iter().position(|&c| c == first) else {
                continue;
            };
            // each wide character is followed by its second cell
            let mut k = start;
            while k < now.len() && now[k] != '…' && now[k] != ' ' {
                assert!(
                    daneel_term::columns(&now[k].to_string()) == 2 && now.get(k + 1) == Some(&'\0'),
                    "{w}: a split character at {k}: {:?}",
                    now.iter().collect::<String>()
                );
                k += 2;
            }
            let s: String = now.iter().filter(|&&c| c != '\0').collect();
            whole |= s.contains(Q);
        }
        assert!(whole, "whole at some width");
    }

    /// The question beside the `⑂` note of two agents in one folder: both where they fit; the note keeps its room while the
    /// question still has 12 columns; narrower, the question alone (cut), never the note cut; under 56 columns, on the row's second line.
    #[test]
    fn a_question_and_the_same_folder_note_share_the_row() {
        const Q: &str = "Allow Bash: cargo build --release in this folder and then run every test?";
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host(
                "host-a",
                true,
                &[
                    asked(1, r#""blocked""#, Q).replace("/srv/1", "/srv/same"),
                    asked(2, r#""working""#, "x").replace("/srv/2", "/srv/same")
                ]
            )
        );
        let mut p = with(&answer);
        p.ask_text = true;
        let (mut both, mut alone) = (false, false);
        for w in 64..=240 {
            let s: String = line_of(&mut p, w, "w1").iter().collect();
            let note = s.contains('⑂');
            let question = s.contains("Allow");
            if note {
                assert!(s.contains("⑂ same folder as"), "a cut note at {w}: {s}");
            }
            both |= note && question;
            alone |= question && !note;
            // where the note is, the question before it has at least 12 columns, or is whole
            if note && question {
                let q = s
                    .split("Allow")
                    .nth(1)
                    .and_then(|r| r.split('⑂').next())
                    .expect("text");
                assert!(
                    daneel_term::columns(q.trim_end()) + 5 >= 12 || s.contains(Q),
                    "{w}: {s}"
                );
            }
        }
        assert!(
            both && alone,
            "both at some widths, the question alone at others"
        );
        let t = text(&mut p, 50, 24);
        let at = t.lines().position(|l| l.contains("w1")).expect("the row");
        let second = t.lines().nth(at + 1).expect("its second line");
        assert!(second.contains("Allow") && second.contains('…'), "{t}");
    }

    /// Board 48: a stale host's row says `· stale` after its words, where the right edge does not.
    #[test]
    fn a_stale_hosts_row_says_so_after_its_words() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", false, &[titled(1, "s", r#""blocked""#, "t")])
        );
        let mut p = with(&answer);
        let t = text(&mut p, 64, 24);
        let row = t.lines().find(|l| l.contains("w1")).expect("the ask");
        assert!(row.contains("asks · stale"), "{t}");
    }

    /// Board 48: under 80 columns the name takes the room the state's words leave (cap w / 4 cut `review the ch…` at 64), and a
    /// stale host's second line at 45 says `· stale` as the one-line row does.
    #[test]
    fn a_narrow_row_gives_the_name_the_free_room_and_a_stale_queue_row_says_so() {
        let named = |name: &str| {
            titled(1, "s", r#""blocked""#, "t").replace("\"w1\"", &format!("\"{name}\""))
        };
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[named("review the change")])
        );
        let mut p = with(&answer);
        let t = text(&mut p, 64, 24);
        assert!(t.contains("1 review the change") && !t.contains('…'), "{t}");
        // not at the cost of the words
        assert!(t.contains("asks"), "{t}");
        let stale = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-b", false, &[titled(1, "s", r#""blocked""#, "t")])
        );
        let mut p = with(&stale);
        for w in [45, 50, 55] {
            let t = text(&mut p, w, 20);
            assert!(
                t.lines()
                    .any(|l| l.trim_start().starts_with("asks") && l.contains("· stale")),
                "{w}:\n{t}"
            );
        }
    }

    /// Board 48's footers: `⏎ open · . menu · / filter · ? keys · preview hidden` at 64, `⏎ open · . menu · ? keys` at 45; whole hints.
    #[test]
    fn the_narrow_footers_are_the_boards() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[titled(1, "s", r#""blocked""#, "t")])
        );
        let mut p = with(&answer);
        p.preview_lines = 6;
        let last = |t: &str| t.lines().last().unwrap_or_default().trim().to_owned();
        assert_eq!(
            last(&text(&mut p, 64, 24)),
            "⏎ open · . menu · / filter · ? keys · preview hidden"
        );
        assert_eq!(last(&text(&mut p, 45, 20)), "⏎ open · . menu · ? keys");
        for w in 45..80 {
            let l = last(&text(&mut p, w, 20));
            assert!(
                l.starts_with("⏎ open · . menu") && l.contains("? keys"),
                "{w}: {l}"
            );
        }
    }

    /// Board 43 A: the calm panel's footer drops its first hint (`n new session on a host…`) when the three do not fit, never esc; whole hints.
    #[test]
    fn the_calm_footer_drops_its_first_hint_and_keeps_esc() {
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[pane(1, 1, "null")])
        );
        let mut p = with(&answer);
        let last = |p: &mut Panel, w, h| {
            let t = text(p, w, h);
            t.lines().last().unwrap_or_default().trim().to_owned()
        };
        assert_eq!(
            last(&mut p, 64, 20),
            "n new session on a host… · ? keys · esc close"
        );
        let narrow = last(&mut p, 45, 20);
        assert!(
            !narrow.contains("new session") && narrow.ends_with("esc close"),
            "{narrow}"
        );
    }

    /// Board 43 A + 46: `n` on a row is a new session on its host and in its folder; where there is no row, on any host.
    #[test]
    fn n_is_a_new_session_on_the_rows_host_and_folder() {
        use crate::model::Then;
        use daneel_term::Key;
        let answer = format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[titled(1, "s", r#""blocked""#, "t")])
        );
        let mut p = with(&answer);
        assert_eq!(
            p.key(Key::Char('n')),
            Then::NewAt(Some("host-a".to_owned()), "/srv/x".to_owned())
        );
        let mut calm = with(&format!(
            r#"{{"hosts":[{}]}}"#,
            host("host-a", true, &[pane(1, 1, "null")])
        ));
        // the heading of a host is selected: that host, and no folder
        assert_eq!(
            calm.key(Key::Char('n')),
            Then::NewAt(Some("host-a".to_owned()), "~/".to_owned())
        );
        let t = text(&mut calm, 100, 20);
        assert!(
            t.lines()
                .last()
                .is_some_and(|l| l.trim() == "n new session on a host…   ? keys   esc close"),
            "{t}"
        );
    }

    /// Audit of R6: as in the palette, a movement key on the emptied list of missed ones.
    #[test]
    fn a_move_on_an_empty_missed_list_chooses_nothing() {
        use daneel_term::Key;
        let entry = |id: u64, pane: i64| {
            format!(
                r#"{{"host":"host-a","id":{id},"at":{id},"server":{{"pid":1,"start_time":2}},"pane":{pane},"window":1,"name":"w","kind":"asks","now":"asks"}}"#
            )
        };
        let answer = |missed: &str| {
            let panes = [pane(1, 1, r#""blocked""#), pane(2, 2, r#""blocked""#)];
            let h = host("host-a", true, &panes);
            let all = format!(r#"{{"hosts":[{h}],"missed":[{missed}]}}"#);
            from_wire(&daneel_json::parse(&all).expect("JSON")).expect("an answer")
        };
        for k in [
            None,
            Some(Key::Down),
            Some(Key::Up),
            Some(Key::Home),
            Some(Key::End),
        ] {
            let mut p = with(MISSED);
            p.news(answer(&entry(1, 1)), 0);
            p.key(Key::Char('N'));
            assert_eq!(p.missed_rows.len(), 1);
            p.news(answer(""), 0);
            assert_eq!(p.missed_rows.len(), 0);
            if let Some(k) = k {
                p.key(k);
            }
            p.news(answer(&entry(2, 2)), 0);
            assert_eq!(p.missed_rows.len(), 1);
            assert!(
                matches!(p.key(Key::Enter), crate::model::Then::Stay),
                "{k:?}"
            );
            assert_eq!(p.message.as_deref(), Some(crate::model::SLID), "{k:?}");
        }
    }

    /// Audit of R6: esc takes the filter away, typed or not: what is under the cursor then was asked for. And a filter starts at its first match.
    #[test]
    fn another_filter_is_a_choice() {
        use daneel_term::Key;
        let wire = |second: &str| {
            let of = |state: &str, n| pane(n, n, state);
            let all = [
                of(r#""blocked""#, 1),
                of(second, 2),
                of(r#""done""#, 3),
                of(r#""done""#, 4),
            ];
            from_wire(
                &daneel_json::parse(&format!(r#"{{"hosts":[{}]}}"#, host("host-a", true, &all)))
                    .expect("JSON"),
            )
            .expect("an answer")
        };
        for how in ["state", "typed", "entered"] {
            let mut p = with(MISSED);
            p.news(wire(r#""done""#), 0);
            if how == "state" {
                p.only("done");
            } else {
                for c in "/done".chars() {
                    p.key(Key::Char(c));
                }
                if how == "entered" {
                    p.key(Key::Enter);
                }
            }
            let first = p.selected().map(|(_, r)| r.pane_id).expect("one");
            assert_ne!(first, 1, "{how}: the first that matches");
            p.news(wire(r#""working""#), 0);
            p.key(Key::Esc);
            assert!(
                !matches!(p.key(Key::Enter), crate::model::Then::Stay),
                "{how}: {:?}",
                p.message
            );
        }
    }

    /// A filter starts at its first match, wherever the cursor was, unless what it is on matches too.
    #[test]
    fn a_filter_starts_at_its_first_match() {
        use daneel_term::Key;
        let (done, working) = (r#""done""#, r#""working""#);
        let all = [
            pane(1, 1, done),
            pane(2, 2, done),
            pane(3, 3, working),
            pane(4, 4, working),
        ];
        let mut p = with(&format!(r#"{{"hosts":[{}]}}"#, host("host-a", true, &all)));
        let on = |p: &Panel| p.selected().map(|(_, r)| r.pane_id).expect("one");
        p.key(Key::Home);
        let first = on(&p);
        p.key(Key::Down);
        let second = on(&p);
        assert!(first < 3 && second < 3, "the done ones are first");
        p.only("done");
        assert_eq!(on(&p), second, "it matches too");
        p.key(Key::Esc);
        p.key(Key::End);
        assert!(on(&p) > 2);
        p.only("done");
        assert_eq!(on(&p), first);
    }

    /// The same pane number on a server that was started anew is another pane.
    #[test]
    fn a_pane_of_another_server_is_another_one() {
        use daneel_term::Key;
        let h = host("host-a", true, &[pane(1, 1, r#""blocked""#)]);
        let of = |h: &str| {
            from_wire(&daneel_json::parse(&format!(r#"{{"hosts":[{h}]}}"#)).expect("JSON"))
                .expect("an answer")
        };
        let mut p = with(&format!(r#"{{"hosts":[{h}]}}"#));
        p.key(Key::Home);
        assert!(!p.cur.slid());
        let anew = h.replace(r#""start_time":2"#, r#""start_time":99"#);
        assert_ne!(anew, h);
        p.news(of(&anew), 0);
        assert!(p.cur.slid());
        assert!(matches!(p.key(Key::Enter), crate::model::Then::Stay));
    }

    /// The same of a missed one: a server started anew gives its panes' numbers again.
    #[test]
    fn a_missed_one_of_another_server_is_another_one() {
        use daneel_term::Key;
        let answer = |start: i64| {
            let h = host("host-a", true, &[pane(1, 1, r#""blocked""#)]);
            let all = format!(
                r#"{{"hosts":[{h}],"missed":[{{"host":"host-a","id":1,"at":1,"server":{{"pid":1,"start_time":{start}}},"pane":1,"window":1,"name":"w","kind":"asks","now":"asks"}}]}}"#
            );
            from_wire(&daneel_json::parse(&all).expect("JSON")).expect("an answer")
        };
        let mut p = with(MISSED);
        p.news(answer(2), 0);
        p.key(Key::Char('N'));
        p.news(answer(2), 0);
        assert!(!p.missed_cur.slid());
        p.news(answer(99), 0);
        assert!(p.missed_cur.slid());
        assert!(matches!(p.key(Key::Enter), crate::model::Then::Stay));
    }
}

/// The inbox's section and card.
#[cfg(test)]
pub(crate) mod inbox_tests {
    use crate::model::{Own, Panel};
    use daneel_client::panel::from_wire;
    use daneel_client::{Material, Waiting};
    use daneel_core::keymap::Keymap;
    use daneel_term::Key;

    pub(crate) const PANES: &str = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[{"session":"s","window":1,"pane_id":1,"window_name":"w1","command":"claude","state":"blocked","path":"/srv/a","title":"t","activity":5}]}]}"#;

    fn text(p: &mut Panel, w: usize, h: usize) -> String {
        let f = p.render(w, h);
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    pub(crate) fn order(n: u64, text: &str) -> Waiting {
        Waiting {
            id: format!("order-{n}"),
            act: "leave",
            session: Some("r".to_owned()),
            conversation: None,
            project: None,
            text: text.into(),
            notify: "normal",
            origin: "others",
            materials: Vec::new(),
            created_at: 1000,
            expires_at: 8200,
        }
    }

    pub(crate) fn panel(orders: Vec<Waiting>) -> Panel {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            from_wire(&daneel_json::parse(PANES).expect("JSON")).expect("an answer"),
            1120,
        );
        p.inbox(orders);
        p
    }

    #[test]
    fn no_order_no_section() {
        let t = text(&mut panel(Vec::new()), 100, 30);
        assert!(!t.contains("INBOX") && t.contains("NEED YOU"), "{t}");
    }

    #[test]
    fn three_orders_are_listed_and_the_rest_counted() {
        let mut orders: Vec<Waiting> = (1..=5).map(|n| order(n, &format!("say {n}"))).collect();
        orders[1].act = "start";
        orders[1].project = Some("p1".to_owned());
        let t = text(&mut panel(orders), 100, 30);
        let lines: Vec<&str> = t.lines().map(str::trim_end).collect();
        let at = lines
            .iter()
            .position(|l| l.contains("INBOX · 5 waiting for a key"))
            .unwrap_or_else(|| panic!("{t}"));
        assert_eq!(lines[at + 1], "  ✉ leave a session · say 1 · 2m", "{t}");
        assert_eq!(lines[at + 2], "  ✉ start new in p1 · say 2 · 2m", "{t}");
        assert_eq!(lines[at + 3], "  ✉ leave a session · say 3 · 2m", "{t}");
        assert_eq!(lines[at + 4], "    and 2 more", "{t}");
        assert_eq!(lines[at + 5], "", "{t}");
        assert!(lines[at + 6].contains("NEED YOU"), "{t}");
    }

    #[test]
    fn a_long_text_is_one_row_of_its_first_line() {
        let long = format!("{}\nSECOND LINE", "word ".repeat(400));
        for w in [40, 60, 100] {
            let mut p = panel(vec![order(1, &long)]);
            let t = text(&mut p, w, 15);
            let lines: Vec<&str> = t.lines().map(str::trim_end).collect();
            let at = lines
                .iter()
                .position(|l| l.contains('✉'))
                .unwrap_or_else(|| panic!("{t}"));
            assert!(lines[at].ends_with('…'), "{w}: {t}");
            assert_eq!(lines[at + 1], "", "{w}: {t}");
            assert!(lines[at + 2].contains("NEED YOU"), "{w}: {t}");
            assert!(!t.contains("SECOND"), "{w}: {t}");
        }
        // a short first line leaves room for the second, which still is not there
        let t = text(&mut panel(vec![order(1, "short\nSECOND")]), 100, 30);
        assert!(t.contains("· short · 2m") && !t.contains("SECOND"), "{t}");
    }

    #[test]
    fn a_row_shows_the_first_line_that_has_words() {
        let t = text(&mut panel(vec![order(1, "\n  \nthen this")]), 100, 30);
        assert!(t.contains("· then this · 2m"), "{t}");
    }

    #[test]
    fn a_host_not_read_is_said_before_the_inbox() {
        let two = PANES.replace("\"blocked\"", "\"idle\"").replace(
            "]}]}",
            r#"]},{"host":"host-b","ok":false,"current":false}]}"#,
        );
        let mut p = panel(vec![order(1, "say")]);
        p.news(
            from_wire(&daneel_json::parse(&two).expect("JSON")).expect("an answer"),
            1120,
        );
        let t = text(&mut p, 100, 30);
        let title = t.lines().next().expect("a title");
        assert!(
            title.contains("nothing yet · 1 host not read") && !title.contains("in the inbox"),
            "{t}"
        );
    }

    #[test]
    fn two_panes_of_a_conversation_are_named_by_neither() {
        const CONV: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let mut o = order(1, "say");
        o.conversation = Some(CONV.to_owned());
        let mut p = panel(vec![o]);
        let pane = format!(r#""activity":5,"claude_session":"{CONV}"}}"#);
        let one = PANES.replace(r#""activity":5}"#, &pane);
        let second = one.split_once(r#""panes":["#).expect("panes").1;
        let second = second.strip_suffix("]}]}").expect("the end");
        let two = one.replace(
            "]}]}",
            &format!(
                ",{}]}}]}}",
                second.replace(r#""pane_id":1"#, r#""pane_id":2"#)
            ),
        );
        p.news(
            from_wire(&daneel_json::parse(&two).expect("JSON")).expect("an answer"),
            1120,
        );
        let t = text(&mut p, 100, 30);
        assert!(t.contains("✉ leave a session · say"), "{t}");
    }

    #[test]
    fn a_selected_order_shows_its_card() {
        let mut o = order(1, "first line\n\nsecond\tline");
        o.materials = vec![Material {
            title: "the log".to_owned(),
            kind: "txt".to_owned(),
            length: 12,
        }];
        let mut p = panel(vec![o]);
        assert!(!text(&mut p, 100, 30).contains("from the inbox server"));
        p.key(Key::Up);
        let t = text(&mut p, 100, 30);
        let lines: Vec<&str> = t.lines().map(str::trim).collect();
        let at = lines
            .iter()
            .position(|l| {
                *l == "from the inbox server · leave · notify normal · 2m · expires in 1h"
            })
            .unwrap_or_else(|| panic!("{t}"));
        assert_eq!(
            lines[at + 1..at + 8],
            [
                "the server says: from outside (a mail, a page)",
                "not signed",
                "first line",
                "",
                "second    line",
                "23 bytes",
                "1. the log · txt · 12 bytes · not opened",
            ],
            "{t}"
        );
        assert!(!t.contains("last 6 lines"), "{t}");
    }

    #[test]
    fn a_card_that_does_not_fit_says_so() {
        let mut o = order(1, &"a line\n".repeat(50));
        o.materials = vec![Material {
            title: "the log".to_owned(),
            kind: "txt".to_owned(),
            length: 1,
        }];
        let mut p = panel(vec![o]);
        p.key(Key::Up);
        let t = text(&mut p, 100, 24);
        assert!(t.contains("350 bytes · more not shown"), "{t}");
        assert!(t.contains("1. the log · txt · 1 byte · not opened"), "{t}");
        assert!(t.contains("INBOX") && t.contains("NEED YOU"), "{t}");
    }

    #[test]
    fn a_leave_names_the_pane_of_its_conversation() {
        const CONV: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let mut known = order(1, "say");
        known.conversation = Some(CONV.to_owned());
        let mut unknown = order(2, "say");
        unknown.conversation = Some("ffffffff-9b3d-4e5f-a6b7-c8d9e0f1a2b3".to_owned());
        let mut p = panel(vec![known, unknown]);
        let answer = PANES.replace(
            r#""activity":5"#,
            &format!(r#""activity":5,"claude_session":"{CONV}""#),
        );
        p.news(
            from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
            1120,
        );
        let t = text(&mut p, 100, 30);
        assert!(t.contains("✉ leave 1 w1 · say · 2m"), "{t}");
        assert!(t.contains("✉ leave a session · say · 2m"), "{t}");
    }

    #[test]
    fn the_title_counts_the_orders_in_place_of_nothing() {
        let idle = PANES.replace("\"blocked\"", "\"idle\"");
        let none = PANES.replace(
            r#""command":"claude","state":"blocked","#,
            r#""command":"sh","#,
        );
        for answer in [idle, none] {
            let news =
                || from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer");
            let mut p = panel(Vec::new());
            p.news(news(), 1120);
            let t = text(&mut p, 100, 30);
            assert!(t.contains("nothing needs you"), "{t}");
            p.inbox(vec![order(1, "say")]);
            let t = text(&mut p, 100, 30).to_lowercase();
            assert!(t.contains("1 in the inbox"), "{t}");
            assert!(!t.contains("nothing needs you"), "{t}");
        }
    }

    #[test]
    fn a_filter_hides_the_section() {
        let mut p = panel(vec![order(1, "say")]);
        p.key(Key::Char('/'));
        p.key(Key::Char('w'));
        let t = text(&mut p, 100, 30);
        assert!(!t.contains("INBOX") && !t.contains('✉'), "{t}");
        p.key(Key::Esc);
        assert!(text(&mut p, 100, 30).contains("INBOX"));
        p.only("asks");
        assert!(!text(&mut p, 100, 30).contains("INBOX"));
        p.only("all");
        p.only_host("host-b");
        assert!(!text(&mut p, 100, 30).contains("INBOX"));
        p.only_host("host-a");
        assert!(text(&mut p, 100, 30).contains("INBOX"));
    }
}

/// Two agents in one folder: the rows' dim `⑂` note.
#[cfg(test)]
mod same_folder_tests {
    use crate::model::{Own, Panel};
    use daneel_client::panel::from_wire;
    use daneel_core::keymap::Keymap;

    fn agent(id: u32, name: &str, state: &str, path: &str) -> String {
        format!(
            r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":{state},"path":"{path}","title":"t{id}","activity":5}}"#
        )
    }

    fn host(name: &str, panes: &[String]) -> String {
        format!(
            r#"{{"host":"{name}","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{}]}}"#,
            panes.join(",")
        )
    }

    fn panel(hosts: &[String]) -> Panel {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        let answer = format!(r#"{{"hosts":[{}]}}"#, hosts.join(","));
        p.news(
            from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
            0,
        );
        p
    }

    fn text(p: &mut Panel, w: usize, h: usize) -> String {
        let f = p.render(w, h);
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// The list's row of that window: its name before any note, and its title (the preview's lines have no title).
    fn row<'a>(t: &'a str, name: &str, title: &str) -> &'a str {
        t.lines()
            .find(|l| {
                let before = l.split('⑂').next().unwrap_or("");
                before.contains(&format!(" {name} ")) && before.contains(title)
            })
            .unwrap_or_else(|| panic!("no row of {name}:\n{t}"))
    }

    /// Two agents working or asking in one folder (a trailing / is the same folder) each name the other as its row does; a third elsewhere
    /// says nothing; an asking one in NEED YOU is marked there.
    #[test]
    fn two_working_in_one_folder_are_both_marked() {
        let mut p = panel(&[host(
            "host-a",
            &[
                agent(1, "alpha", r#""working""#, "/srv/x"),
                agent(2, "beta", r#""blocked""#, "/srv/x/"),
                agent(3, "gamma", r#""working""#, "/srv/y"),
            ],
        )]);
        let t = text(&mut p, 160, 24);
        assert!(
            row(&t, "alpha", "t1").contains("⑂ same folder as 2 beta"),
            "{t}"
        );
        assert!(
            row(&t, "beta", "t2").contains("⑂ same folder as 1 alpha"),
            "{t}"
        );
        assert!(!row(&t, "gamma", "t3").contains('⑂'), "{t}");
        // dim, as the row's other notes: not the words' style
        let f = p.render(160, 24);
        let y = (0..f.height())
            .find(|&y| {
                let l: String = f.row(y).iter().map(|c| c.ch).collect();
                l.contains("same folder as 2 beta")
            })
            .expect("the row");
        let l: Vec<char> = f.row(y).iter().map(|c| c.ch).collect();
        let at = l.iter().position(|c| *c == '⑂').expect("the mark");
        // the panel's ground stays under it: the ink is what tells
        assert_eq!(f.row(y)[at].style.fg, super::faint_style().fg, "{t}");
    }

    /// Three or more: each says how many, not one name.
    #[test]
    fn three_in_one_folder_say_how_many() {
        let mut p = panel(&[host(
            "host-a",
            &[
                agent(1, "alpha", r#""working""#, "/srv/x"),
                agent(2, "beta", r#""working""#, "/srv/x"),
                agent(3, "gamma", r#""blocked""#, "/srv/x"),
                agent(4, "delta", r#""done""#, "/srv/x"),
            ],
        )]);
        let t = text(&mut p, 160, 24);
        assert!(!row(&t, "delta", "t4").contains('⑂'), "{t}");
        for (n, title) in [("alpha", "t1"), ("beta", "t2"), ("gamma", "t3")] {
            let r = row(&t, n, title);
            assert!(
                r.contains("⑂ same folder ×3") && !r.contains("same folder as"),
                "{t}"
            );
        }
    }

    /// No mark: the other one idle, done or in error (a done agent writes nothing until it is prompted, and then it works again); folders
    /// that only share a prefix; the same folder on two machines; an agent that ended (no state).
    #[test]
    fn no_mark_for_idle_prefix_or_another_machine() {
        for hosts in [
            vec![host(
                "host-a",
                &[
                    agent(1, "alpha", r#""working""#, "/srv/x"),
                    agent(2, "beta", r#""idle""#, "/srv/x"),
                ],
            )],
            vec![host(
                "host-a",
                &[
                    agent(1, "alpha", r#""working""#, "/srv/x"),
                    agent(2, "beta", r#""done""#, "/srv/x"),
                    agent(3, "gamma", r#""error""#, "/srv/x"),
                ],
            )],
            vec![host(
                "host-a",
                &[
                    agent(1, "alpha", r#""working""#, "/a/b"),
                    agent(2, "beta", r#""working""#, "/a/bc"),
                ],
            )],
            vec![
                host("host-a", &[agent(1, "alpha", r#""working""#, "/srv/x")]),
                host("host-b", &[agent(2, "beta", r#""working""#, "/srv/x")]),
            ],
            vec![host(
                "host-a",
                &[
                    agent(1, "alpha", r#""working""#, "/srv/x"),
                    agent(2, "beta", "null", "/srv/x"),
                ],
            )],
        ] {
            let mut p = panel(&hosts);
            let t = text(&mut p, 160, 24);
            assert!(t.contains("alpha"), "{t}");
            assert!(!t.contains('⑂') && !t.contains("same folder"), "{t}");
        }
    }

    /// Whole or not at all: at every width the note is whole or absent, never cut, and there is a width it just fits at.
    #[test]
    fn a_note_that_does_not_fit_is_not_drawn_cut() {
        let mut p = panel(&[host(
            "host-a",
            &[
                agent(1, "alpha", r#""working""#, "/srv/x"),
                agent(2, "a-window-with-a-long-name", r#""working""#, "/srv/x"),
            ],
        )]);
        const WHOLE: &str = "⑂ same folder as 2 a-window-with-a-long-name";
        let mut fitted = None;
        for w in 30..=200 {
            let t = text(&mut p, w, 24);
            let r = t
                .lines()
                .find(|l| l.split('⑂').next().unwrap_or("").contains(" alpha"))
                .unwrap_or_else(|| panic!("no row at {w}:\n{t}"));
            let whole = r.contains(WHOLE);
            assert!(whole || !r.contains('⑂'), "cut at {w}:\n{t}");
            if whole {
                fitted.get_or_insert(w);
            } else {
                assert!(
                    fitted.is_none(),
                    "whole at a narrower width only, not at {w}:\n{t}"
                );
            }
        }
        let w = fitted.expect("whole at some width");
        assert!(w > 56, "{w}");
    }

    /// The other is named as its row names it: a pane split off in the same window with the same name says its pane (`%N`), so that neither
    /// reads as pointing at itself; the session where there are several.
    #[test]
    fn a_split_pane_is_named_apart() {
        let split =
            agent(5, "delta", r#""working""#, "/srv/z").replace(r#""window":5"#, r#""window":4"#);
        let mut p = panel(&[host(
            "host-a",
            &[
                agent(4, "delta", r#""working""#, "/srv/z"),
                split,
                agent(6, "eps", r#""working""#, "/srv/q")
                    .replace(r#""session":"s""#, r#""session":"web""#),
                agent(7, "zeta", r#""blocked""#, "/srv/q"),
            ],
        )]);
        let t = text(&mut p, 160, 24);
        assert!(
            t.contains("⑂ same folder as s:4 delta %5")
                && t.contains("⑂ same folder as s:4 delta %4"),
            "{t}"
        );
        assert!(
            t.contains("⑂ same folder as web:6 eps") && t.contains("⑂ same folder as s:7 zeta"),
            "{t}"
        );
    }

    /// A review and the note on one row: both where both fit, the note after it; where only the review fits, the review whole and no note;
    /// never the note without the review, never either cut.
    #[test]
    fn a_review_and_the_note_share_a_row() {
        let reviewed = agent(1, "alpha", r#""blocked""#, "/srv/x").replace(
            r#""activity":5"#,
            r#""activity":5,"review":"fine to allow it""#,
        );
        let mut p = panel(&[host(
            "host-a",
            &[reviewed, agent(2, "beta", r#""working""#, "/srv/x")],
        )]);
        const REVIEW: &str = "review: fine to allow it";
        const NOTE: &str = "⑂ same folder as 2 beta";
        let (mut both, mut review_only) = (false, false);
        for w in 80..=200 {
            let t = text(&mut p, w, 24);
            let r = t
                .lines()
                .find(|l| {
                    l.split('⑂').next().unwrap_or("").contains(" alpha") && l.contains("asks")
                })
                .unwrap_or_else(|| panic!("no row at {w}:\n{t}"));
            let (has_review, has_note) = (r.contains(REVIEW), r.contains(NOTE));
            assert!(has_note || !r.contains('⑂'), "a cut note at {w}:\n{t}");
            assert!(
                !has_note || has_review,
                "the note without the review at {w}:\n{t}"
            );
            if has_note {
                assert!(r.find(REVIEW) < r.find(NOTE), "{t}");
            }
            both |= has_review && has_note;
            review_only |= has_review && !has_note;
        }
        assert!(both && review_only, "{both} {review_only}");
    }

    /// A wide name (two columns a character) is whole or absent at every width, never cut; a control character in a name never reaches the
    /// frame.
    #[test]
    fn wide_and_control_names_in_the_note() {
        let mut p = panel(&[host(
            "host-a",
            &[
                agent(1, "alpha", r#""working""#, "/srv/x"),
                agent(2, "設計の窓", r#""working""#, "/srv/x"),
                agent(3, "gamma", r#""working""#, "/srv/y"),
                agent(4, "a\\u0001b\\u009bc", r#""working""#, "/srv/y"),
            ],
        )]);
        const WIDE: &str = "⑂ same folder as 2 設計の窓";
        let mut seen = false;
        for w in 56..=200 {
            let f = p.render(w, 24);
            let t: String = (0..f.height())
                .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
                .collect();
            // `\0` is the frame's second cell of a wide character
            assert!(
                !t.chars().any(|c| !matches!(c, '\n' | '\0')
                    && (c < ' ' || ('\u{7f}'..='\u{9f}').contains(&c))),
                "a control character at {w}:\n{t}"
            );
            let t: String = t.chars().filter(|c| *c != '\0').collect();
            let r = t
                .lines()
                .find(|l| l.split('⑂').next().unwrap_or("").contains(" alpha"))
                .unwrap_or_else(|| panic!("no row at {w}:\n{t}"));
            assert!(r.contains(WIDE) || !r.contains('⑂'), "cut at {w}:\n{t}");
            seen |= r.contains(WIDE);
        }
        assert!(seen, "the wide note is drawn somewhere");
    }
}
