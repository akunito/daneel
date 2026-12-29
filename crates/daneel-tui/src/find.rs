//! The palette's Find in conversations: words typed, every host asked off the drawing thread (the palette's loop runs the search
//! and hands its answer to `found`), the conversations listed newest first as `daneel find` lists them, a cut or failed host said and never
//! "nothing found" over it. Enter on one that a pane holds goes to that pane, as the panel's rows do; on another, Continue here.

use crate::erase::erase;
use crate::palette::{Run, bold, dim_style, rule, text_style, trouble_style, ui_style, wrap};
use daneel_client::find::{Hit, Search};
use daneel_client::panel::HostPanes;
use daneel_core::{Error, theme};
use daneel_i18n::palette as t;
use daneel_term::{Frame, Key, Style, columns, rgb};

/// What a key asks of the palette.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Stay,
    Close,
    /// Search with these words; the answer comes back to `found` with this number.
    Ask(Vec<String>, u64),
    Go(Run),
}

const MAX_WORDS: usize = 64;
/// A folder's name gets at most this many columns of a row; the whole folder is under the list.
const FOLDER: usize = 24;

pub(crate) struct Finding {
    words: String,
    /// The number of the search in flight; an answer of another (Esc dropped it) is dropped.
    asked: Option<u64>,
    count: u64,
    got: Option<Search>,
    cur: usize,
    top: usize,
    said: Option<String>,
    /// This machine's name: a conversation found here that no pane holds is here already (Continue here's rule).
    own: Option<String>,
    now: i64,
    offset: i64,
    /// Said once, when the answer came or the panes changed, never per frame: each hit's time and tail, the notes under the list, the
    /// columns of the host and time.
    times: Vec<String>,
    tails: Vec<String>,
    notes: Vec<String>,
    count_text: String,
    widths: (usize, usize),
}

impl Finding {
    pub(crate) fn new(own: Option<String>, now: i64, offset: i64) -> Self {
        Finding {
            words: String::new(),
            asked: None,
            count: 0,
            got: None,
            cur: 0,
            top: 0,
            said: None,
            own,
            now,
            offset,
            times: Vec::new(),
            tails: Vec::new(),
            notes: Vec::new(),
            count_text: String::new(),
            widths: (0, 0),
        }
    }

    pub(crate) fn searching(&self) -> bool {
        self.asked.is_some()
    }

    /// The answer of search `ask`; dropped when it is not the one in flight (cancelled). `hosts`: the panes the service says, for live.
    pub(crate) fn found(&mut self, ask: u64, got: Result<Search, Error>, hosts: &[HostPanes]) {
        if self.asked != Some(ask) {
            return;
        }
        self.asked = None;
        self.cur = 0;
        self.top = 0;
        match got {
            Ok(mut s) => {
                s.live_in_rows(hosts);
                self.times = s
                    .hits
                    .iter()
                    .map(|h| {
                        h.at.map_or_else(
                            || "-".to_owned(),
                            |ms| {
                                daneel_client::clock::short(
                                    ms.div_euclid(1000),
                                    self.now,
                                    self.offset,
                                )
                            },
                        )
                    })
                    .collect();
                self.notes = s.notes().lines().map(str::to_owned).collect();
                self.count_text = t::FOUND_COUNT.fill(&[&s.hits.len()]).to_string();
                self.widths = (
                    s.hits.iter().map(|h| columns(&h.host)).max().unwrap_or(0),
                    self.times.iter().map(|t| columns(t)).max().unwrap_or(0),
                );
                self.got = Some(s);
                self.tails();
            }
            Err(e) => {
                self.got = None;
                self.said = Some(e.said_bare().to_string());
            }
        }
    }

    /// The service's panes again: which found one is live may have changed.
    pub(crate) fn news(&mut self, hosts: &[HostPanes]) {
        if let Some(s) = &mut self.got {
            s.live_in_rows(hosts);
            self.tails();
        }
    }

    fn tails(&mut self) {
        let Some(s) = &self.got else { return };
        self.tails.clear();
        for h in &s.hits {
            self.tails.push(match (&h.live, self.why_not(h)) {
                (Some((host, _, pane)), _) => t::LIVE_ON.fill(&[host, pane]).to_string(),
                (None, Some(why)) => why.to_owned(),
                (None, None) => daneel_i18n::rowmenu::CONTINUE_HERE.get().to_owned(),
            });
        }
    }

    /// Continue here's reason not to, of those the palette knows: a conversation of this machine is here already. The rest (continuing off,
    /// a host that moves no session, the folder, the lease) continue_ask says when Enter asks it.
    fn why_not(&self, h: &Hit) -> Option<&'static str> {
        (h.live.is_none() && self.own.as_deref() == Some(h.host.as_str()))
            .then(|| daneel_i18n::rowmenu::HERE_ALREADY.get())
    }

    pub(crate) fn paste(&mut self, text: &str) {
        let before = self.words.len();
        for c in text.chars().filter(|c| !c.is_control()) {
            if self.words.len() >= MAX_WORDS {
                break;
            }
            self.words.push(c);
        }
        if self.words.len() != before {
            self.typed();
        }
    }

    /// Other words: what was found was for the old ones, and so is what is being searched (audit: its answer came in under the new words, and
    /// Enter opened one of its hits): dropped when it comes, as at Esc.
    fn typed(&mut self) {
        self.asked = None;
        self.got = None;
        self.cur = 0;
        self.top = 0;
    }

    pub(crate) fn key(&mut self, k: Key) -> Step {
        self.said = None;
        let hits = self.got.as_ref().map_or(0, |s| s.hits.len());
        match k {
            Key::Esc | Key::Ctrl('c') if self.asked.is_some() => {
                self.asked = None;
                self.said = Some(t::SEARCH_CANCELLED.get().to_owned());
            }
            Key::Esc | Key::Ctrl('c') => return Step::Close,
            Key::Char(c) if !c.is_control() && self.words.len() < MAX_WORDS => {
                self.words.push(c);
                self.typed();
            }
            _ if !self.words.is_empty() && erase(&mut self.words, k) => self.typed(),
            Key::Up | Key::Ctrl('p') => self.cur = self.cur.saturating_sub(1),
            Key::Down | Key::Ctrl('n') => self.cur = (self.cur + 1).min(hits.saturating_sub(1)),
            Key::Enter if self.asked.is_some() => self.said = Some(t::SEARCHING.get().to_owned()),
            Key::Enter => {
                if let Some(h) = self.got.as_ref().and_then(|s| s.hits.get(self.cur)) {
                    match self.go(h) {
                        Ok(run) => return Step::Go(run),
                        Err(why) => self.said = Some(why.to_owned()),
                    }
                    return Step::Stay;
                }
                let words: Vec<String> = self.words.split_whitespace().map(str::to_owned).collect();
                if !daneel_client::find::words_ok(&words) {
                    self.said = Some(daneel_client::find::WORDS_RULE.to_owned());
                    return Step::Stay;
                }
                self.count += 1;
                self.asked = Some(self.count);
                self.got = None;
                return Step::Ask(words, self.count);
            }
            _ => {}
        }
        Step::Stay
    }

    /// Enter on a found one: its pane where one holds it, else Continue here; `Err`: why not, to be said.
    fn go(&self, h: &Hit) -> Result<Run, &'static str> {
        if let Some((host, server, pane)) = &h.live {
            return Ok(Run::Show {
                host: host.clone(),
                server: *server,
                pane: *pane,
            });
        }
        if let Some(why) = self.why_not(h) {
            return Err(why);
        }
        let id =
            daneel_client::SessionId::parse(&h.found.session).ok_or("not a conversation's id")?;
        Ok(Run::Continue {
            host: h.host.clone(),
            id,
            path: h.found.folder.clone(),
        })
    }

    pub(crate) fn render(&mut self, w: usize, h: usize, said: Option<&str>) -> Frame {
        let mut f = Frame::new(w, h);
        for y in 0..h {
            f.paint(
                y,
                Style {
                    bg: rgb(theme::panel()),
                    ..text_style()
                },
            );
        }
        let state = if self.asked.is_some() {
            t::SEARCHING.get()
        } else if self.got.is_some() {
            self.count_text.as_str()
        } else {
            ""
        };
        let right = w.saturating_sub(1 + columns(state));
        f.put(right, 0, state, dim_style(), w);
        let x = f.put(1, 0, t::FIND_TITLE.get(), bold(ui_style()), w);
        let field = Style {
            bg: rgb(theme::status()),
            ..text_style()
        };
        let end = right.saturating_sub(2);
        for c in x + 1..end {
            f.put(c, 0, " ", field, 1);
        }
        let room = end.saturating_sub(x + 3);
        let c = f.put(
            x + 2,
            0,
            crate::palette::tail(&self.words, room),
            field,
            room,
        );
        f.put(
            c,
            0,
            " ",
            Style {
                bg: rgb(theme::text()),
                ..text_style()
            },
            1,
        );
        let big = h >= 12;
        let mut y = 1;
        if big {
            rule(&mut f, 1);
            f.put(1, 2, t::FIND_HINT.get(), dim_style(), w - 2);
            rule(&mut f, 3);
            y = 4;
        }
        let foot = if big { 5 } else { 1 };
        let hits = self.got.as_ref().map_or(&[][..], |s| s.hits.as_slice());
        let notes = if self.got.is_some() {
            self.notes.len()
        } else {
            0
        };
        // the notes take up to half the list's height (at least two lines); what does not fit goes on their last line, joined: a host not
        // read is always said (the header's promise; hunt: a third failed host was dropped under a full list)
        let room = h.saturating_sub(y + foot);
        let rows = room.saturating_sub(notes.min(2.max(room / 2)));
        if self.cur < self.top {
            self.top = self.cur;
        } else if rows > 0 && self.cur >= self.top + rows {
            self.top = self.cur + 1 - rows;
        }
        if self.asked.is_some() {
            f.put(1, y, t::SEARCHING.get(), dim_style(), w - 2);
        }
        let shown = hits.len().saturating_sub(self.top).min(rows);
        for r in 0..shown {
            let i = self.top + r;
            self.row(&mut f, y + r, i, i == self.cur);
        }
        // under the list: each host not read, or not all of it; with none found, what that means
        let lines = h.saturating_sub(foot).saturating_sub(y + shown);
        if self.got.is_some() && lines > 0 {
            let n = self.notes.len();
            for (k, note) in self.notes.iter().take(lines.min(n)).enumerate() {
                let at = y + shown + k;
                if k + 1 == lines && n > lines {
                    let mut rest = self.notes[k..].join(" · ");
                    // too wide for the line: the hosts by name only, as "nothing found" says them (audit: the last host was cut off)
                    if daneel_term::columns(&rest) > w.saturating_sub(2)
                        && let Some(g) = &self.got
                    {
                        rest = format!("not read: {}", g.not_read());
                    }
                    f.put(1, at, &rest, dim_style(), w - 2);
                } else {
                    f.put(1, at, note, dim_style(), w - 2);
                }
            }
        }
        let said = said.or(self.said.as_deref());
        if big {
            rule(&mut f, h - 5);
            match (said, hits.get(self.cur)) {
                (Some(said), _) => {
                    f.put(1, h - 4, said, trouble_style(), w - 2);
                }
                (None, Some(hit)) => {
                    let head = daneel_term::path_fit(&hit.found.folder, w - 2);
                    let x = f.put(1, h - 4, &head, bold(text_style()), w - 2);
                    let x = f.put(x, h - 4, " · ", dim_style(), w - 2);
                    wrap(&mut f, x, h - 4, &hit.found.context, dim_style());
                }
                (None, None) => {}
            }
            rule(&mut f, h - 2);
        }
        if !big && let Some(said) = said {
            f.put(1, h - 1, said, trouble_style(), w - 2);
            return f;
        }
        let enter = if self.got.as_ref().is_some_and(|s| !s.hits.is_empty()) {
            t::FIND_OPEN.get()
        } else {
            t::SEARCH.get()
        };
        let esc = if self.asked.is_some() {
            t::CANCEL.get()
        } else {
            t::CLOSE.get()
        };
        let mut x = 1;
        for (i, (k, word)) in [
            (theme::glyph("⏎"), enter),
            (theme::glyph("↑↓"), t::SELECT.get()),
            ("esc", esc),
        ]
        .into_iter()
        .enumerate()
        {
            // esc, the way out, is always drawn, as the palette's own footer
            let keep = if i == 2 {
                0
            } else {
                3 + columns("esc") + 1 + columns(esc)
            };
            if x + columns(k) + 1 + columns(word) + keep > w {
                continue;
            }
            x = f.put(x, h - 1, k, bold(text_style()), w);
            x = f.put(x + 1, h - 1, word, dim_style(), w);
            x = (x + 3).min(w);
        }
        f
    }

    /// host, time, the folder's name, the context; at the right where it is live, or Continue here, or why not. Foreign text (folder,
    /// context) goes through the frame's cells as the rows' does; widths are the frame's.
    fn row(&self, f: &mut Frame, y: usize, i: usize, selected: bool) {
        let w = f.width();
        let Some(hit) = self.got.as_ref().and_then(|s| s.hits.get(i)) else {
            return;
        };
        if selected {
            f.paint(
                y,
                Style {
                    bg: rgb(theme::selected()),
                    ..text_style()
                },
            );
        }
        let tail = self.tails.get(i).map_or("", String::as_str);
        let tail_x = w.saturating_sub(1 + columns(tail));
        let ink = if hit.live.is_some() {
            bold(ui_style())
        } else {
            dim_style()
        };
        f.put(tail_x, y, tail, ink, w);
        let end = tail_x.saturating_sub(2);
        let (host_w, time_w) = self.widths;
        let mut x = 1;
        x = f
            .put(x, y, &hit.host, bold(text_style()), end.saturating_sub(x))
            .max(1 + host_w)
            + 2;
        let time = self.times.get(i).map_or("", String::as_str);
        if x < end {
            x = f.put(x, y, time, dim_style(), end - x).max(x + time_w) + 2;
        }
        let folder = hit.found.folder.trim_end_matches('/');
        let name = folder
            .rsplit('/')
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or(folder);
        if x < end {
            x = f.put(x, y, name, text_style(), FOLDER.min(end - x)) + 2;
        }
        if x < end {
            f.put(x, y, &hit.found.context, dim_style(), end - x);
        }
    }
}
