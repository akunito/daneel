//! Board 31, the keys: every surface's, one meaning per key, the panel's first (they are the ones that act here). Keys the panel has are
//! shown as the configuration sets them; what is not built yet is dim. The prefix's lines are tmux's own table, read when the help opens:
//! Daneel's keys, whether something else took one, and the user's and plugins' keys apart from tmux's own, so that nothing collides.
//! `/` finds; ⏎ on a found key of the panel does it.

use crate::cursor::Cursor;
use crate::erase::erase;
use crate::model::{Panel, Then};
use daneel_core::keymap::Do;
use daneel_i18n::help as t;
use daneel_term::{BOLD, Frame, Key, Style, columns, rgb};

/// The keys of an entry: the panel's, as configured, or a fixed text (another surface's, or not built).
#[derive(Clone, Copy)]
pub(crate) enum K {
    Do(Do),
    Two(Do, Do),
    Text(&'static str),
    /// A text, and words that name the prefix key of `keymap::PREFIX`'s action at that place (the words' `{0}`); without the key when it
    /// has none: these words.
    Prefixed(&'static str, usize, &'static daneel_i18n::T),
}

pub(crate) struct Entry {
    pub(crate) keys: K,
    pub(crate) words: &'static daneel_i18n::T,
    pub(crate) built: bool,
    /// What ⏎ on it says while it is not built.
    pub(crate) why: &'static daneel_i18n::T,
}

const fn e(keys: K, words: &'static daneel_i18n::T, built: bool) -> Entry {
    Entry {
        keys,
        words,
        built,
        why: &t::NOT_BUILT_YET,
    }
}

/// An entry that is dim because it is not planned (waking a machine, README), not because it is not built yet.
const fn not_planned(keys: K, words: &'static daneel_i18n::T) -> Entry {
    Entry {
        keys,
        words,
        built: false,
        why: &t::NOT_PLANNED,
    }
}

/// A dim row and what ⏎ on it says; `None`: not dim.
type Dim = Option<&'static daneel_i18n::T>;

use K::{Do as D, Text as T, Two};

/// Board 31's sections, in its order. The prefix's two come from tmux (`Panel::prefix`).
pub(crate) const SECTIONS: &[(&daneel_i18n::T, &[Entry])] = &[
    (
        &t::EVERY_LIST,
        &[
            e(Two(Do::Up, Do::Down), &t::MOVE, true),
            e(Two(Do::First, Do::Last), &t::FIRST_LAST, true),
            e(Two(Do::PrevGroup, Do::NextGroup), &t::OTHER_HOST, true),
            e(D(Do::Open), &t::DO_IT_OPEN_HERE, true),
            e(D(Do::Close), &t::CLOSE_BACK, true),
            e(D(Do::Filter), &t::FILTER, true),
            e(D(Do::Menu), &t::MENU_OF_THIS_ROW, true),
            e(D(Do::Fold), &t::FOLD_A_GROUP, true),
            e(D(Do::Choose), &t::CHOOSE_ROW, true),
            e(D(Do::ChooseRange), &t::CHOOSE_RANGE_HELP, true),
            e(D(Do::ChooseAll), &t::CHOOSE_ALL_HELP, true),
            e(T(":"), &t::COMMAND_PALETTE, false),
            e(T("1-9"), &t::PICK_A_HOST, false),
            e(D(Do::Help), &t::THIS_SCREEN, true),
        ],
    ),
    (
        &t::FIND,
        &[
            e(D(Do::State), &t::STATES_ORDER, true),
            e(D(Do::ByProject), &t::BY_PROJECT_HELP, true),
            e(
                K::Prefixed("a", 1, &t::NEXT_NEEDS),
                &t::NEXT_NEEDS_PREFIX,
                false,
            ),
            e(
                K::Prefixed("b", 2, &t::BACK_WHERE_BEGAN_BARE),
                &t::BACK_WHERE_BEGAN,
                false,
            ),
            e(D(Do::Missed), &t::MISSED_NOTIFICATIONS, true),
            e(D(Do::Ended), &t::ENDED_SESSIONS, true),
            e(D(Do::Undo), &t::UNDO_LAST, true),
        ],
    ),
    (
        &t::A_SESSION,
        &[
            e(D(Do::View), &t::VIEW_ONLY_I_TYPES, true),
            e(D(Do::Peek), &t::PEEK_NO_TAB, true),
            e(D(Do::SendFile), &t::SEND_FILE_HELP, true),
            e(D(Do::Move), &t::MOVE_HERE_HELP, true),
            e(D(Do::Fork), &t::FORK_HERE_HELP, true),
            e(D(Do::Continue), &t::CONTINUE_HERE_HELP, true),
            e(T("T"), &t::TAKE_IT_OVER, false),
            e(D(Do::Rename), &t::RENAME_KEY, true),
            e(D(Do::Seen), &t::MARK_SEEN_KEY, true),
            // its words are SNOOZE_M, filled with the minutes where the rows are built
            e(D(Do::Snooze), &t::SNOOZE_M, true),
            e(D(Do::Export), &t::EXPORT_AS_HELP, true),
            e(T("y"), &t::COPY_KEY, false),
            e(D(Do::CopyId), &t::COPY_ITS_ID, true),
            e(T("s"), &t::SWAP_WITH, false),
            e(T("< >"), &t::SWAP_LEFT_RIGHT, true),
            e(T("t"), &t::NEW_TAB_TAB_MENU, true),
            e(T("| -"), &t::SPLIT_BESIDE, false),
            e(T("M"), &t::CLICKS_GO_TO_APP, false),
            e(T("R"), &t::RESPAWN_TAB_MENU, true),
            e(D(Do::CloseView), &t::CLOSE_VIEW_KILL, true),
        ],
    ),
    (
        &t::A_HOST,
        &[
            e(D(Do::Host), &t::HOST_HELP, true),
            e(D(Do::New), &t::NEW_SESSION_ON_HELP, true),
            not_planned(D(Do::Wake), &t::WAKE_NOT_PLANNED),
            e(T("C"), &t::RETRY_NOW_HELP, true),
            e(T("D"), &t::DOCTOR_HELP, true),
            e(T("H"), &t::HIDE_FROM_BAR_SHOW, false),
            e(T(","), &t::SETTINGS_KEY, false),
        ],
    ),
    (
        &t::COPY_MODE_TITLE,
        &[
            e(T("gy"), &t::COPY_AS_MARKDOWN_HELP, false),
            e(T("gt gi"), &t::TRANSLATE_IMPROVE, false),
            e(T("gs"), &t::SEND_TO_SESSION, false),
            e(T("go"), &t::PREVIEW_THE_PATH, false),
            e(T("gg"), &t::TOP_TMUX_G, false),
        ],
    ),
    (
        &t::A_VIEWER,
        &[
            e(T("o O"), &t::OPEN_OUTSIDE, false),
            e(T("E"), &t::EDIT_IN_EDITOR, false),
            e(T("= L W F"), &t::RAW_LINES_WRAP, false),
        ],
    ),
];

/// What the strip says of Daneel's prefix keys, in `keymap::PREFIX`'s order; the keys are the configuration's and tmux's (`prefix_keys::key_in_use`).
pub(crate) const DANEEL_PREFIX: [&daneel_i18n::T; 5] = [
    &t::DANEEL_PANEL,
    &t::NEXT_NEEDS,
    &t::BACK,
    &t::MENU_OF_THIS_TAB,
    &t::COMMAND_PALETTE,
];

const fn style(fg: u32, attrs: u8) -> Style {
    Style {
        fg: rgb(fg),
        bg: 0,
        attrs,
    }
}
fn key_style() -> Style {
    style(daneel_core::theme::ui(), BOLD)
}
fn words_style() -> Style {
    style(daneel_core::theme::text(), 0)
}
fn dim_style() -> Style {
    style(daneel_core::theme::dim(), 0)
}
fn head_style() -> Style {
    style(daneel_core::theme::text(), BOLD)
}
fn found_style() -> Style {
    Style {
        fg: rgb(daneel_core::theme::ground()),
        bg: rgb(daneel_core::theme::active()),
        attrs: BOLD,
    }
}

/// What the help draws, one line each: a section's title, an entry (keys, words, dim), or a blank.
pub(crate) enum Row {
    Title(String),
    Entry {
        keys: String,
        words: String,
        dim: Dim,
        does: Option<Do>,
    },
    Blank,
}

/// Find, and where the help is.
#[derive(Default)]
pub(crate) struct Help {
    pub(crate) find: String,
    pub(crate) typing: bool,
    /// The chosen one among the found rows, by its words and what it does.
    pub(crate) cur: Cursor<(String, Option<Do>)>,
    pub(crate) top: usize,
    /// Read from tmux when the help opens (`None`: not yet, or tmux did not answer).
    pub(crate) prefix: Option<daneel_client::prefix_keys::Server>,
    pub(crate) looked: bool,
    /// Rows of entries it had room for when last drawn: a page (PgUp, PgDn).
    pub(crate) room: usize,
}

/// A key as list-keys writes it, as it is typed: `\;` is `;`.
fn unescaped(k: &str) -> &str {
    match k.strip_prefix('\\') {
        Some(r) if r.chars().count() == 1 => r,
        _ => k,
    }
}

/// What a binding of the prefix does, in a few words (board 31's "yours"): a plugin by its name, else what its command is.
fn says(command: &str) -> String {
    // the plugins' own paths (tmux-plugins/NAME, a nix store's tmuxplugin-NAME), not any command with the word in it (audit: a user's
    // `yank-url` script is no tmux-yank)
    for (name, said) in [("yank", "tmux-yank"), ("sensible", "tmux-sensible")] {
        if [
            format!("tmux-{name}"),
            format!("tmuxplugin-{name}"),
            format!("/plugins/{name}/"),
        ]
        .iter()
        .any(|p| command.contains(p.as_str()))
        {
            return said.to_owned();
        }
    }
    if let Some(i) = command.find("/plugins/") {
        let name: String = command[i + 9..]
            .chars()
            .take_while(|c| *c != '/' && !c.is_whitespace())
            .collect();
        if !name.is_empty() {
            return name;
        }
    }
    let first = command.split_whitespace().next().unwrap_or("");
    let said = match first {
        "split-window" | "splitw" => t::SPLIT.get(),
        "new-window" | "neww" => t::NEW_TAB.get(),
        "next-window" | "next" => t::NEXT.get(),
        "previous-window" | "prev" => t::PREVIOUS.get(),
        "last-window" | "last" => t::LAST_TAB.get(),
        "select-window" | "selectw" => t::A_TAB.get(),
        "rename-window" | "renamew" => t::RENAME_CMD.get(),
        "kill-window" | "killw" => t::KILL_TAB.get(),
        "kill-pane" | "killp" => t::KILL_PANE.get(),
        "select-pane" | "selectp" | "last-pane" | "lastp" => t::PANES.get(),
        "resize-pane" | "resizep" => t::RESIZE.get(),
        "swap-window" | "swapw" | "swap-pane" | "swapp" => t::SWAP.get(),
        "copy-mode" => t::COPY_MODE.get(),
        "paste-buffer" | "pasteb" => t::PASTE.get(),
        "display-menu" | "menu" => t::YOUR_MENU.get(),
        "list-keys" | "lsk" => t::TMUX_LIST_KEYS.get(),
        "source-file" | "source" => t::RELOAD.get(),
        "choose-tree" | "choose-session" => t::SESSIONS.get(),
        "detach-client" | "detach" => t::DETACH.get(),
        "command-prompt" => t::PROMPT.get(),
        "break-pane" | "breakp" => t::BREAK_PANE.get(),
        "join-pane" | "joinp" => t::JOIN_PANE.get(),
        other => other,
    };
    said.to_owned()
}

/// A key's name as the help shows it.
fn glyph(k: &str) -> &str {
    match k {
        "Up" => daneel_core::theme::glyph("↑"),
        "Down" => daneel_core::theme::glyph("↓"),
        "Left" => daneel_core::theme::glyph("←"),
        "Right" => daneel_core::theme::glyph("→"),
        "Enter" => daneel_core::theme::glyph("⏎"),
        "Esc" => "esc",
        "Space" => daneel_core::theme::glyph("␣"),
        "PageUp" => "PgUp",
        "PageDown" => "PgDn",
        "BackTab" => "S-Tab",
        k => k,
    }
}

impl Panel {
    /// The key of `keymap::PREFIX`'s action `i` as tmux has it (once `daneel keys apply` has run), else the configuration's; `None`: none.
    pub(crate) fn prefix_key(&self, i: usize) -> Option<&str> {
        daneel_client::prefix_keys::key_in_use(
            self.help_state.prefix.as_ref(),
            i,
            &self.prefix_keys,
        )
    }

    fn keys(&self, d: Do) -> &[String] {
        let name = daneel_core::keymap::name(d);
        self.keys
            .all()
            .find(|(n, _)| *n == name)
            .map_or(&[][..], |k| k.1)
    }

    /// The panel's keys of one thing, as the help shows them: all of them.
    fn keys_of(&self, d: Do) -> String {
        self.keys(d)
            .iter()
            .map(|k| glyph(k))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// One key of each of a pair (board 31: ↑↓, ←→): the first that is one column wide, else the first. Under ascii the arrows are two or more
    /// columns, so a preset with letters reads as they are (vim: `kj`, `hl`, the preset's own keys), and one with only arrows reads `Up Down`.
    fn pair(&self, a: Do, b: Do) -> String {
        let one = |d| {
            let k = self.keys(d);
            k.iter()
                .map(|k| glyph(k))
                .find(|g| columns(g) == 1)
                .or_else(|| k.first().map(|k| glyph(k)))
                .unwrap_or("")
        };
        let (a, b) = (one(a), one(b));
        if columns(a) == 1 && columns(b) == 1 {
            format!("{a}{b}")
        } else {
            format!("{a} {b}")
        }
    }

    /// All of the help, as rows; with a find, only the entries that have it (and their titles).
    pub(crate) fn help_rows(&self) -> Vec<Row> {
        let find = self.help_state.find.to_lowercase();
        let mut rows = Vec::with_capacity(96);
        let section =
            |title: &str, entries: Vec<(String, String, Dim, Option<Do>)>, rows: &mut Vec<Row>| {
                let entries: Vec<_> = entries
                    .into_iter()
                    .filter(|(k, w, ..)| {
                        find.is_empty()
                            || k.to_lowercase().contains(&find)
                            || w.to_lowercase().contains(&find)
                    })
                    .collect();
                if entries.is_empty() {
                    return;
                }
                if !rows.is_empty() {
                    rows.push(Row::Blank);
                }
                rows.push(Row::Title(title.to_owned()));
                for (keys, words, dim, does) in entries {
                    rows.push(Row::Entry {
                        keys,
                        words,
                        dim,
                        does,
                    });
                }
            };
        for (title, entries) in SECTIONS {
            let v = entries
                .iter()
                .map(|en| {
                    let (keys, does) = match en.keys {
                        // board 31: "esc  close, back · q, C-c": esc first, its other keys in the words
                        K::Do(Do::Close) if self.keys(Do::Close).iter().any(|k| k == "Esc") => {
                            ("esc".to_owned(), Some(Do::Close))
                        }
                        K::Do(d) => (self.keys_of(d), Some(d)),
                        K::Two(a, b) => (self.pair(a, b), None),
                        K::Text(t) | K::Prefixed(t, ..) => (t.to_owned(), None),
                    };
                    let words = if en.keys.is(Do::Close)
                        && self.keys(Do::Close).iter().any(|k| k == "Esc")
                    {
                        let others: Vec<&str> = self
                            .keys(Do::Close)
                            .iter()
                            .filter(|k| *k != "Esc")
                            .map(|k| glyph(k))
                            .collect();
                        if others.is_empty() {
                            t::CLOSE_BACK.get().to_owned()
                        } else {
                            t::CLOSE_BACK_ESC.fill(&[&others.join(", ")]).to_string()
                        }
                    } else if en.keys.is(Do::Snooze) {
                        t::SNOOZE_M.fill(&[&self.snooze_minutes]).to_string()
                    } else if let K::Prefixed(_, i, bare) = en.keys {
                        match self.prefix_key(i) {
                            Some(k) => en.words.fill(&[&k]).to_string(),
                            None => bare.get().to_owned(),
                        }
                    } else {
                        en.words.get().to_owned()
                    };
                    (
                        keys,
                        words,
                        (!en.built).then_some(en.why),
                        does.filter(|_| en.built),
                    )
                })
                .collect();
            section(title.get(), v, &mut rows);
        }
        // the prefix: tmux's table now
        let p = self.help_state.prefix.as_ref();
        let title = p.map_or_else(
            || t::PREFIX_ANYWHERE.get().to_owned(),
            |p| t::PREFIX_KEY.fill(&[&p.prefix]).to_string(),
        );
        // an action with no key has no line
        let mut daneel: Vec<(String, String, Dim, Option<Do>)> = DANEEL_PREFIX
            .iter()
            .enumerate()
            .filter_map(|(i, w)| {
                let k = self.prefix_key(i)?;
                let w = w.get();
                // another binding took it, or nothing is bound there: dim, and says which
                let (dim, words) = match p.map(|p| (p, p.bound(k))) {
                    None => (None, w.to_owned()),
                    Some((_, None)) => (
                        Some(&t::NOT_BUILT_YET),
                        t::PREFIX_NOT_BOUND.fill(&[&w]).to_string(),
                    ),
                    Some((p, Some(_))) if !p.is_ours(i, k) => (
                        Some(&t::NOT_BUILT_YET),
                        t::PREFIX_TAKEN.fill(&[&w]).to_string(),
                    ),
                    _ => (None, w.to_owned()),
                };
                Some((unescaped(k).to_owned(), words, dim, None))
            })
            .collect();
        if let Some(k) = self.prefix_key(0) {
            let k = unescaped(k);
            let keys = if k.chars().count() == 1 {
                format!("{k}?")
            } else {
                format!("{k} ?")
            };
            daneel.push((keys, t::THIS_SCREEN.get().to_owned(), None, None));
        }
        section(&title, daneel, &mut rows);
        if let Some(p) = p {
            // board 31: one line a meaning, its keys together (`er split`, `yY tmux-yank`); tmux's own [ ] ? as the board has them, the
            // rest of tmux's own left out (hand check D4: raw commands, one key a line)
            let mut groups: Vec<(Vec<&str>, String)> = Vec::new();
            for daneel_client::prefix_keys::Bound {
                key: k, command: c, ..
            } in &p.table
            {
                let shown = ["[", "]", "?"].contains(&k.as_str());
                if (0..5).any(|i| self.prefix_key(i) == Some(k.as_str()))
                    || p.daneel_on(k)
                    || (daneel_client::own::tmux_default(k, c) && !shown)
                {
                    continue;
                }
                let what = says(c);
                match groups.iter_mut().find(|g| g.1 == what) {
                    Some(g) => g.0.push(unescaped(k)),
                    None => groups.push((vec![unescaped(k)], what)),
                }
            }
            // keys of one character side by side, as the board writes them (`jkl;`); others apart
            let yours = groups
                .into_iter()
                .map(|(keys, what)| {
                    let sep = if keys.iter().all(|k| k.chars().count() == 1) {
                        ""
                    } else {
                        " "
                    };
                    (keys.join(sep), what, None, None)
                })
                .collect();
            section(t::YOURS.get(), yours, &mut rows);
        }
        rows
    }

    /// Where the choice starts on a find (hand check D4: `/snooze ⏎ ⏎` did the dim "u undo…, snooze, seen"): the first row of the panel's
    /// own (not dim) whose words begin with the find, else the first not dim, else the first.
    fn best_found(&self) -> usize {
        let rows = self.help_rows();
        let find = self.help_state.find.to_lowercase();
        let found = Self::found(&rows);
        let entry = |i: &usize| match &rows[*i] {
            Row::Entry { words, dim, .. } => Some((words.to_lowercase(), dim.is_some())),
            _ => None,
        };
        let lit = |want_start: bool| {
            found.iter().position(|i| {
                entry(i).is_some_and(|(w, dim)| !dim && (!want_start || w.starts_with(&find)))
            })
        };
        lit(true).or_else(|| lit(false)).unwrap_or(0)
    }

    /// The found rows' identities, in their order.
    fn found_ids(&self) -> Vec<(String, Option<Do>)> {
        let entry = |r| match r {
            Row::Entry { words, does, .. } => Some((words, does)),
            _ => None,
        };
        self.help_rows().into_iter().filter_map(entry).collect()
    }

    fn help_choose(&mut self, at: usize) {
        let mut ids = self.found_ids();
        let at = at.min(ids.len().saturating_sub(1));
        let on = (at < ids.len()).then(|| ids.swap_remove(at));
        self.help_state.cur.choose(at, on);
    }

    /// The find is another.
    pub(crate) fn help_start(&mut self) {
        self.help_state.cur = Cursor::default();
        self.help_choose(self.best_found());
    }

    /// The configuration was read again, maybe with other keys, which are other rows for the same find (audit of R6).
    pub(crate) fn help_follow(&mut self) {
        if !self.help || self.help_state.find.is_empty() {
            return;
        }
        let (ids, best) = (self.found_ids(), self.best_found());
        self.help_state.cur.follow(
            // by what it does: "snooze 15 m" may say other minutes now
            |on| {
                ids.iter()
                    .position(|i| if on.1.is_some() { i.1 == on.1 } else { i == on })
            },
            |_| (!ids.is_empty()).then_some(best),
            |i| ids.get(i).cloned(),
        );
    }

    /// The found rows' places, when there is a find.
    fn found(rows: &[Row]) -> Vec<usize> {
        rows.iter()
            .enumerate()
            .filter(|(_, r)| matches!(r, Row::Entry { .. }))
            .map(|(i, _)| i)
            .collect()
    }

    /// A key while the help is shown: `/` finds, ↑↓ move (among the found rows when there is a find), ⏎ on a found key of the panel does
    /// it, esc clears the find and then goes back; q and ? go back; another key goes back too.
    pub(crate) fn help_key(&mut self, k: Key) -> Then {
        let h = &mut self.help_state;
        if h.typing {
            match k {
                Key::Char(c) if !c.is_control() && h.find.chars().count() < 40 => h.find.push(c),
                Key::Enter => h.typing = false,
                Key::Esc => {
                    h.typing = false;
                    h.find.clear();
                }
                Key::Up | Key::Down => h.typing = false,
                _ => drop(erase(&mut h.find, k)),
            }
            h.top = 0;
            self.help_start();
            if !matches!(k, Key::Up | Key::Down) {
                return Then::Stay;
            }
        }
        let d = crate::model::with_name(k, |n| self.keys.find(n));
        let finding = !self.help_state.find.is_empty();
        match (k, d) {
            (Key::Char('/'), _) => {
                self.help_state.typing = true;
                Then::Stay
            }
            (Key::Esc, _) if finding => {
                self.help_state.find.clear();
                self.help_state.cur = Cursor::default();
                Then::Stay
            }
            (Key::Up, _) | (_, Some(Do::Up)) => {
                if finding {
                    self.help_choose(self.help_state.cur.at().saturating_sub(1));
                } else {
                    self.help_state.top = self.help_state.top.saturating_sub(1);
                }
                Then::Stay
            }
            (Key::Down, _) | (_, Some(Do::Down)) => {
                if finding {
                    self.help_choose(self.help_state.cur.at() + 1);
                } else {
                    self.help_state.top = self.help_state.top.saturating_add(1);
                }
                Then::Stay
            }
            // a page of the help, not of the list (hand check D4)
            (Key::PageUp, _) | (_, Some(Do::PageUp)) => {
                self.help_state.top = self
                    .help_state
                    .top
                    .saturating_sub(self.help_state.room.max(1));
                Then::Stay
            }
            (Key::PageDown, _) | (_, Some(Do::PageDown)) => {
                self.help_state.top = self
                    .help_state
                    .top
                    .saturating_add(self.help_state.room.max(1));
                Then::Stay
            }
            // the help lists them: they move in it, as on the list (hand check D4: they closed it)
            (Key::Home, _) | (_, Some(Do::First)) => {
                self.help_choose(0);
                self.help_state.top = 0;
                Then::Stay
            }
            (Key::End, _) | (_, Some(Do::Last)) => {
                if finding {
                    self.help_choose(usize::MAX);
                } else {
                    // drawing keeps it within the rows
                    self.help_state.top = self.help_rows().len();
                }
                Then::Stay
            }
            (Key::Enter, _) if finding && self.help_state.cur.takes_slid() => {
                self.brief(daneel_i18n::common::SLID.get().to_owned());
                Then::Stay
            }
            (Key::Enter, _) if finding => {
                let rows = self.help_rows();
                let does = Self::found(&rows)
                    .get(self.help_state.cur.at())
                    .and_then(|&i| match &rows[i] {
                        Row::Entry { does, .. } => *does,
                        _ => None,
                    });
                let found = !Self::found(&rows).is_empty();
                let dim =
                    Self::found(&rows)
                        .get(self.help_state.cur.at())
                        .and_then(|&i| match &rows[i] {
                            Row::Entry { dim, .. } => *dim,
                            _ => None,
                        });
                match does {
                    // the selected pane is out of sight (`beyond`): the list's first key brings it back and does nothing else, so from here
                    // too, and it says so (audit D4d: it was silent)
                    // undo is not the row's (audit)
                    Some(d) if self.beyond && d != Do::Undo => {
                        self.close_help();
                        self.beyond = false;
                        self.brief(t::PANE_BACK_IN_SIGHT.get().to_owned());
                        Then::Stay
                    }
                    // the list of missed ones is under the help: ⏎ goes to its entry, and the queue's keys are not for it
                    Some(d) if (self.missed_open || self.ended_open) && d != Do::Undo => {
                        self.close_help();
                        if matches!(d, Do::Open | Do::Continue) && self.ended_open {
                            self.ended_go()
                        } else if d == Do::Fork && self.ended_open {
                            self.ended_fork()
                        } else if d == Do::Open {
                            self.missed_go()
                        } else {
                            self.brief(t::BACK_TO_QUEUE.get().to_owned());
                            Then::Stay
                        }
                    }
                    Some(d) => {
                        self.close_help();
                        self.list_do(d, false)
                    }
                    None => {
                        let why = if !found {
                            t::NOTHING_FOUND.get()
                        } else if let Some(why) = dim {
                            why.get()
                        } else {
                            t::KEY_TO_PRESS.get()
                        };
                        self.brief(why.to_owned());
                        Then::Stay
                    }
                }
            }
            _ => {
                self.close_help();
                Then::Stay
            }
        }
    }

    pub(crate) fn close_help(&mut self) {
        self.help = false;
        let prefix = self.help_state.prefix.take();
        self.help_state = Help {
            prefix,
            looked: true,
            ..Help::default()
        };
    }

    /// Board 31's screen in the list's place: in columns where they fit, else one that scrolls; then the mouse and the legend.
    pub(crate) fn help_text(&mut self, f: &mut Frame, above: usize, body: usize) {
        let rows = self.help_rows();
        let w = f.width();
        let found = Self::found(&rows);
        let finding = !self.help_state.find.is_empty();
        let chosen = finding
            .then(|| found.get(self.help_state.cur.at()).copied())
            .flatten();
        // the legend and the mouse take the last lines, where there is room for them
        let tail = if body >= 16 { 3 } else { 0 };
        let room = body - tail;
        self.help_state.room = room;
        // a column is 38 wide at least; when they all fit, they share the width
        let mut colw = 38;
        let cols = (w.saturating_sub(1) / colw).max(1);
        // sections never split across columns: break before a title
        let mut cut: Vec<(usize, usize)> = Vec::new(); // (first row, end) of each column
        let mut start = 0;
        let mut i = 0;
        while i < rows.len() {
            let end = rows[i..]
                .iter()
                .position(|r| matches!(r, Row::Blank))
                .map_or(rows.len(), |p| i + p);
            if end - start > room && i > start {
                cut.push((start, i));
                start = if matches!(rows[i], Row::Blank) {
                    i + 1
                } else {
                    i
                };
            }
            i = end + 1;
        }
        cut.push((start, rows.len()));
        // columns only when each one's rows fit: a section taller than the room gets a column of its own, which would be cut short with
        // no way to scroll to the rest (audit D4d: "a session" at 200x24); then one column that scrolls
        let tall = |&(a, b): &(usize, usize)| {
            rows[a..b]
                .iter()
                .rposition(|r| !matches!(r, Row::Blank))
                .map_or(0, |p| p + 1)
        };
        let columned = cut.len() <= cols && cut.iter().all(|c| tall(c) <= room);
        if columned {
            colw = w.saturating_sub(1) / cut.len();
        }
        let line = |f: &mut Frame, x: usize, y: usize, r: &Row, maxw: usize, chosen: bool| match r {
            Row::Title(t) => drop(f.put(x, y, t, head_style(), maxw)),
            Row::Entry {
                keys, words, dim, ..
            } => {
                let (ks, ws) = if chosen {
                    (found_style(), found_style())
                } else if dim.is_some() {
                    (dim_style(), dim_style())
                } else {
                    (key_style(), words_style())
                };
                let kx = f.put(x, y, keys, ks, 9.min(maxw));
                f.put(kx.max(x + 9) + 1, y, words, ws, maxw.saturating_sub(10));
            }
            Row::Blank => {}
        };
        if columned {
            for (c, (a, b)) in cut.iter().enumerate() {
                for (n, r) in rows[*a..*b].iter().enumerate().take(room) {
                    line(
                        f,
                        1 + c * colw,
                        above + n,
                        r,
                        colw.saturating_sub(2),
                        Some(a + n) == chosen,
                    );
                }
            }
        } else {
            // one column, scrolled: the chosen found row in sight
            let max_top = rows.len().saturating_sub(room);
            if let Some(c) = chosen {
                self.help_state.top = self.help_state.top.min(c).max((c + 1).saturating_sub(room));
            }
            self.help_state.top = self.help_state.top.min(max_top);
            for (n, r) in rows.iter().skip(self.help_state.top).take(room).enumerate() {
                line(
                    f,
                    1,
                    above + n,
                    r,
                    w.saturating_sub(2),
                    Some(self.help_state.top + n) == chosen,
                );
            }
        }
        if tail > 0 {
            let y = above + body - 3;
            let x = f.put(1, y, t::MOUSE.get(), head_style(), w);
            // dropped by whole pieces from the right, never cut
            let room = w.saturating_sub(x + 1);
            crate::view::put_hints(
                f,
                (x, y, room),
                &crate::view::hints_of(t::MOUSE_HINT.get()),
                0,
                dim_style(),
            );
            let y = y + 1;
            let mut x = f.put(1, y, t::LEGEND.get(), head_style(), w);
            for (m, word) in [
                ("!", t::LEGEND_ASKS.get()),
                (daneel_core::theme::glyph("✗"), t::LEGEND_ERROR.get()),
                (daneel_core::theme::glyph("✓"), t::LEGEND_DONE.get()),
                (daneel_core::theme::glyph("⧗"), t::LEGEND_WORKING.get()),
                (daneel_core::theme::glyph("◷"), t::LEGEND_SNOOZED.get()),
            ] {
                x = f.put(x, y, m, key_style(), w) + 1;
                x = f.put(x, y, word, words_style(), w) + 2;
            }
            let y = y + 1;
            let mut x = 1 + columns(t::LEGEND.get());
            for (m, word) in [
                ("●", t::LEGEND_ONLINE.get()),
                (daneel_core::theme::glyph("◐"), t::LEGEND_RECONNECTING.get()),
                ("·", t::LEGEND_OFF.get()),
                ("⚠", t::LEGEND_PERSON_MUST_FIX.get()),
            ] {
                x = f.put(x, y, m, key_style(), w) + 1;
                x = f.put(x, y, word, words_style(), w) + 2;
            }
        }
    }

    /// The help's title line (board 31): the keys check. Conflicts: one key bound to two things in `keys`; taken: Daneel's prefix keys
    /// that another binding holds now. `room`: the columns it has; it is
    /// shortened step by step (the preset goes first, then the words), so that the conflict count shows as long as it fits. Empty: nothing fits.
    pub(crate) fn help_title(&self, room: usize) -> String {
        let conflicts = {
            let all: Vec<&String> = self.keys.all().flat_map(|(_, k)| k.iter()).collect();
            all.iter()
                .enumerate()
                .filter(|(i, k)| all[..*i].contains(k))
                .count()
        };
        // tmux's prefix table unread (no answer): nothing said of it
        let ca: [&dyn std::fmt::Display; 1] = [&conflicts];
        let c = t::CONFLICTS.fill(conflicts as u64, &ca).to_string();
        let n = self.help_state.prefix.as_ref().map(|p| {
            let taken = (0..5).filter(|&i| p.taken(i, &self.prefix_keys)).count();
            let na: [&dyn std::fmt::Display; 1] = [&taken];
            t::TAKEN.fill(taken as u64, &na).to_string()
        });
        // each form is built only if the one before it did not fit
        let full = match &n {
            None => t::HELP_TITLE.fill(&[&self.keys_preset, &c]).to_string(),
            Some(n) => t::HELP_TITLE_TAKEN
                .fill(&[&self.keys_preset, &c, n])
                .to_string(),
        };
        let fits = |s: &String| columns(s) <= room;
        if fits(&full) {
            return full;
        }
        let check = n
            .as_ref()
            .map_or_else(|| c.clone(), |n| format!("{c}, {n}"));
        Some(t::HELP_TITLE_NO_PRESET.fill(&[&check]).to_string())
            .filter(fits)
            .or_else(|| Some(t::HELP_TITLE_CHECK.fill(&[&check]).to_string()).filter(fits))
            .or_else(|| Some(check).filter(fits))
            .or_else(|| Some(c).filter(fits))
            .unwrap_or_default()
    }
}

impl K {
    fn is(self, d: Do) -> bool {
        matches!(self, K::Do(x) if x == d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Own;
    use daneel_client::panel::from_wire;
    use daneel_client::prefix_keys::{Bound, Server};
    use daneel_core::keymap::Keymap;

    const ANSWER: &str = r#"{"hosts":[
        {"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[
            {"session":"s","window":1,"pane_id":1,"window_name":"api","command":"claude","state":"blocked","path":"/","title":"t","activity":5}]}]}"#;

    fn panel() -> Panel {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            from_wire(&daneel_json::parse(ANSWER).expect("JSON")).expect("an answer"),
            0,
        );
        p
    }

    /// The keys check shows on a narrow terminal too: the title loses the preset, then words, and the conflict count goes last.
    #[test]
    fn the_help_title_shortens_until_the_conflict_count_fits() {
        let mut p = panel();
        assert_eq!(
            p.help_title(47),
            "keys · preset default · keys check: 0 conflicts"
        );
        assert_eq!(p.help_title(46), "keys · keys check: 0 conflicts");
        assert_eq!(p.help_title(29), "keys check: 0 conflicts");
        assert_eq!(p.help_title(22), "0 conflicts");
        assert_eq!(p.help_title(10), "");
        // as drawn: under 73 columns the whole title went
        p.help = true;
        for w in [40, 60, 72, 80] {
            let f = p.render(w, 30);
            let title: String = f.row(0).iter().map(|c| c.ch).collect();
            assert!(title.contains("0 conflicts"), "{w}: {title:?}");
            assert!(title.contains("esc "), "{w}: {title:?}");
        }
    }

    /// Item 14: u undoes what the panel did last, once, and only for 30 s; with nothing done, it says what it would undo.
    #[test]
    fn u_undoes_the_last_once_and_for_30_s() {
        use crate::model::{UNDO_FOR, Undo};
        let mut p = panel();
        assert!(matches!(p.key(Key::Char('u')), Then::Stay));
        assert!(
            p.message
                .as_deref()
                .is_some_and(|m| m.starts_with("nothing to undo"))
        );
        let seen = Undo::Seen {
            server: 1,
            pane: 1,
            command: "claude".into(),
        };
        p.did(Some(seen.clone()));
        assert_eq!(p.key(Key::Char('u')), Then::Undo(seen.clone()));
        assert!(matches!(p.key(Key::Char('u')), Then::Stay), "once");
        // done long enough ago: nothing
        p.did(Some(seen.clone()));
        let then = p.undo.as_mut().expect("kept");
        // checked: a clock that started under 31 s ago has no such instant (a VM just booted)
        let Some(past) =
            std::time::Instant::now().checked_sub(UNDO_FOR + std::time::Duration::from_secs(1))
        else {
            return;
        };
        then.0 = past;
        assert!(matches!(p.key(Key::Char('u')), Then::Stay));
        // from the help's find, with the selection past an edge or the missed list open: undo is not the row's (audit)
        for (beyond, missed) in [(true, false), (false, true)] {
            p.did(Some(seen.clone()));
            p.beyond = beyond;
            p.missed_open = missed;
            p.key(Key::Char('?'));
            typed(&mut p, "/undo");
            p.key(Key::Enter);
            assert_eq!(
                p.key(Key::Enter),
                Then::Undo(seen.clone()),
                "{beyond} {missed}"
            );
            p.missed_open = false;
        }
        // an action it cannot undo leaves nothing older to undo
        p.did(Some(seen));
        p.did(None);
        assert!(matches!(p.key(Key::Char('u')), Then::Stay));
    }

    fn typed(p: &mut Panel, s: &str) {
        for c in s.chars() {
            p.key(Key::Char(c));
        }
    }

    fn entries(p: &Panel) -> Vec<(String, String, bool)> {
        p.help_rows()
            .into_iter()
            .filter_map(|r| match r {
                Row::Entry {
                    keys, words, dim, ..
                } => Some((keys, words, dim.is_some())),
                _ => None,
            })
            .collect()
    }

    fn drawn(p: &mut Panel, w: usize, h: usize) -> String {
        let f = p.render(w, h);
        daneel_lab::frame_text((0..f.height()).map(|y| f.row(y)))
    }

    /// keys.prefix.panel = "C-g" and next = "none", applied by `daneel keys apply` in a private tmux: the help names C-g,
    /// says nothing of prefix a or g, and gives next's and back's words without the key that next has not. A default key the test plants
    /// is found by the same search (the search can fail).
    #[test]
    fn the_help_names_the_prefix_keys_in_use() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("helppfx");
        // the commands as the bar's lines set them, and the real `daneel keys apply`: each action on its key, next on none
        for a in ["panel", "next", "back", "tab_menu", "palette"] {
            t.ok(&[
                "set-option",
                "-g",
                &format!("@daneel_key_{a}_cmd"),
                &format!("run-shell -b \"daneel {a}\""),
            ]);
        }
        // a binding of the user's with the word daneel in it, on the key next had by default
        t.ok(&[
            "bind-key",
            "-T",
            "prefix",
            "a",
            "run-shell",
            "my-daneel-notes",
        ]);
        let mut config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"keys":{"prefix":{"panel":"C-g","next":"none"}}}"#)
                .expect("JSON"),
        )
        .expect("config");
        config.tmux_socket = Some(t.sock().to_owned());
        let sock = std::path::PathBuf::from(t.sock());
        daneel_client::prefix_keys::apply(
            Some(&config),
            &sock,
            None,
            false,
            std::time::Duration::from_secs(5),
        )
        .expect("keys apply");
        let mut p = panel();
        p.prefix_keys = config.prefix_keys.clone();
        p.help_state.prefix = daneel_client::prefix_keys::local(&config);
        assert!(p.help_state.prefix.is_some(), "tmux answers");
        p.help = true;
        let e = entries(&p);
        assert!(
            e.iter()
                .any(|(k, w, dim)| k == "C-g" && w == "daneel panel" && !dim),
            "{e:?}"
        );
        assert!(
            e.iter().any(|(k, w, _)| k == "C-g ?" && w == "this screen"),
            "{e:?}"
        );
        assert!(
            e.iter()
                .any(|(k, w, _)| k == "a" && w == "next that needs you"),
            "{e:?}"
        );
        assert!(
            e.iter()
                .any(|(k, w, _)| k == "b" && w == "back where it began (prefix b)"),
            "{e:?}"
        );
        // the user's a is listed as theirs, and nothing is taken: next has no key to be taken from
        assert_eq!(
            p.help_title(usize::MAX),
            "keys · preset default · keys check: 0 conflicts, 0 taken"
        );
        for (w, h) in [(200, 60), (150, 40), (64, 24)] {
            let text = drawn(&mut p, w, h);
            for key in ["g", "a"] {
                assert!(
                    !daneel_lab::names_prefix_key(&text, key),
                    "{w}x{h} prefix {key}:\n{text}"
                );
            }
            if w == 200 {
                assert!(text.contains("C-g"), "{text}");
                let planted = format!("{text}\nnext that needs you (prefix a)");
                assert!(
                    daneel_lab::names_prefix_key(&planted, "a"),
                    "the search finds a planted one"
                );
            }
        }
        // the configuration's keys where tmux did not answer: the defaults as they always were
        let mut d = panel();
        d.help = true;
        let e = entries(&d);
        assert!(
            e.iter()
                .any(|(k, w, _)| k == "a" && w == "next that needs you (prefix a)")
        );
        assert!(e.iter().any(|(k, w, _)| k == "g?" && w == "this screen"));
        assert!(daneel_lab::names_prefix_key(&drawn(&mut d, 200, 60), "a"));
        assert!(!daneel_lab::names_prefix_key(
            "prefix ab prefix C-a xprefix a",
            "a"
        ));
    }

    /// The host menu says "Retry now" (menu.rs, rowmenu.rs): the help says the same, not "connect now".
    #[test]
    fn the_help_says_retry_now() {
        let mut p = panel();
        p.key(Key::Char('?'));
        let words: Vec<String> = entries(&p).into_iter().map(|e| e.1).collect();
        assert!(words.iter().any(|w| w == "Retry now"), "{words:?}");
        assert!(
            !words.iter().any(|w| w.contains("connect now")),
            "{words:?}"
        );
    }

    #[test]
    fn find_and_do() {
        let mut p = panel();
        p.key(Key::Char('?'));
        assert!(p.help);
        typed(&mut p, "/unsnooze");
        assert!(p.help_state.typing);
        let found = entries(&p);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "z");
        // ⏎ ends the typing, the second does it: the selected pane goes off the queue, and the help closes
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert!(p.help);
        assert!(
            matches!(
                p.key(Key::Enter),
                Then::Snooze {
                    pane: 1,
                    on: true,
                    ..
                }
            ),
            "snoozed"
        );
        assert!(!p.help);
        assert!(p.help_state.find.is_empty());
    }

    /// Hand check D4: `/snooze ⏎ ⏎` snoozes (the dim "u undo the last move, snooze, seen" comes first in the list); PgDn steps by the
    /// help's own room; Home and End move in the help, which lists them, and do not close it.
    #[test]
    fn the_hand_check_keys() {
        let mut p = panel();
        p.key(Key::Char('?'));
        typed(&mut p, "/snooze");
        p.key(Key::Enter);
        assert!(
            matches!(
                p.key(Key::Enter),
                Then::Snooze {
                    pane: 1,
                    on: true,
                    ..
                }
            ),
            "snoozed"
        );
        p.key(Key::Char('?'));
        p.help_state.room = 5;
        p.page = 30;
        p.key(Key::PageDown);
        assert_eq!(p.help_state.top, 5);
        p.key(Key::PageUp);
        assert_eq!(p.help_state.top, 0);
        p.key(Key::End);
        assert!(
            p.help && p.help_state.top > 5,
            "End: the last rows, still the help"
        );
        p.key(Key::Home);
        assert!(
            p.help && p.help_state.top == 0,
            "Home: the first rows, still the help"
        );
        // End and then more: no overflow (audit of the hand check D4)
        p.key(Key::End);
        p.key(Key::PageDown);
        p.key(Key::Down);
        assert!(p.help);
        assert_eq!(super::says("run-shell ~/bin/yank-url"), "run-shell");
        assert_eq!(
            super::says("run-shell /nix/store/x-tmuxplugin-yank-1/share/tmux-plugins/yank/y.sh"),
            "tmux-yank"
        );
    }

    #[test]
    fn a_dim_one_is_not_done() {
        let mut p = panel();
        p.key(Key::Char('?'));
        typed(&mut p, "/swap with");
        p.key(Key::Enter);
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert!(p.help, "still the help");
        assert_eq!(p.message.as_deref(), Some("not built yet"));
    }

    /// The wake row is dim because waking a machine is not planned, not because it is not built yet: ⏎ on it says what the row says.
    #[test]
    fn the_wake_row_says_not_planned() {
        let mut p = panel();
        p.key(Key::Char('?'));
        typed(&mut p, "/wake: not");
        p.key(Key::Enter);
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert!(p.help, "still the help");
        assert_eq!(p.message.as_deref(), Some("not planned"));
        // another dim row still says not built yet
        let mut p = panel();
        p.key(Key::Char('?'));
        typed(&mut p, "/swap with");
        p.key(Key::Enter);
        p.key(Key::Enter);
        assert_eq!(p.message.as_deref(), Some("not built yet"));
    }

    #[test]
    fn a_paste_in_the_help() {
        // typing the find: it goes there
        let mut p = panel();
        p.key(Key::Char('?'));
        p.key(Key::Char('/'));
        p.paste("rename\n");
        assert!(
            p.help && p.help_state.find == "rename",
            "{:?}",
            p.help_state.find
        );
        assert!(p.filter.is_empty());
        // not typing: the help goes, cleanly, and the list filters
        p.key(Key::Enter);
        p.paste("api");
        assert!(!p.help);
        assert!(p.help_state.find.is_empty() && !p.help_state.typing);
        assert_eq!(p.filter, "api");
    }

    #[test]
    fn enter_says_why_it_does_nothing() {
        let mut p = panel();
        p.key(Key::Char('?'));
        typed(&mut p, "/zzzz");
        p.key(Key::Enter);
        p.key(Key::Enter);
        assert_eq!(p.message.as_deref(), Some("nothing found"));
        p.key(Key::Esc);
        typed(&mut p, "/move");
        p.key(Key::Enter);
        // ↑↓ move first: a key to press
        p.key(Key::Enter);
        assert_eq!(
            p.message.as_deref(),
            Some("a key to press, not a thing to do from here")
        );
        // the selected pane out of sight: it comes back, and that is said
        p.key(Key::Esc);
        p.key(Key::Esc);
        p.key(Key::Up);
        assert!(p.beyond);
        p.key(Key::Char('?'));
        typed(&mut p, "/unsnooze");
        p.key(Key::Enter);
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert!(!p.help && !p.beyond);
        assert_eq!(
            p.message.as_deref(),
            Some("the selected pane is back in sight: do it there")
        );
    }

    #[test]
    fn esc_clears_then_goes_back() {
        let mut p = panel();
        p.key(Key::Char('?'));
        typed(&mut p, "/rename");
        p.key(Key::Enter);
        // rename, and undo's "the last snooze, seen, rename"
        assert_eq!(entries(&p).len(), 2);
        p.key(Key::Esc);
        assert!(p.help && p.help_state.find.is_empty());
        assert!(entries(&p).len() > 30, "all of it again");
        p.key(Key::Esc);
        assert!(!p.help);
        // another key goes back too, and does nothing else
        p.key(Key::Char('?'));
        assert!(matches!(p.key(Key::Char('x')), Then::Stay));
        assert!(!p.help);
    }

    #[test]
    fn the_prefix_lines() {
        assert!(daneel_client::own::tmux_default("c", "new-window"));
        assert!(daneel_client::own::tmux_default("=", "choose-buffer -Z"));
        assert!(
            !daneel_client::own::tmux_default("c", "split-window -h"),
            "the key is tmux's, the command is not"
        );
        assert!(!daneel_client::own::tmux_default("e", "split-window"));
        let mut p = panel();
        p.help_state.prefix = Some(Server {
            prefix: "C-o".to_owned(),
            table: [
                ("g", "run-shell -b \"daneel panel\""),
                ("b", "run-shell -b \"daneel back\""),
                ("u", "run-shell -b \"daneel menu\""),
                ("v", "run-shell -b \"daneel palette\""),
                ("a", "select-pane -L"),
                ("c", "new-window"),
                ("e", "split-window -h"),
                ("r", "split-window -v"),
                ("j", "select-pane -L"),
                ("k", "select-pane -D"),
                ("l", "select-pane -U"),
                ("\\;", "select-pane -R"),
                ("y", "run-shell -b '/x/plugins/tmux-yank/scripts/copy.sh'"),
                (
                    "Y",
                    "run-shell -b '/x/plugins/tmux-yank/scripts/copy.sh -p'",
                ),
                ("[", "copy-mode"),
                ("?", "list-keys -N"),
            ]
            .iter()
            .map(|(k, c)| Bound {
                key: (*k).to_owned(),
                repeat: false,
                note: String::new(),
                command: (*c).to_owned(),
            })
            .collect(),
            ..Server::default()
        });
        let rows = p.help_rows();
        let titles: Vec<String> = rows
            .iter()
            .filter_map(|r| {
                if let Row::Title(t) = r {
                    Some(t.clone())
                } else {
                    None
                }
            })
            .collect();
        assert!(
            titles.contains(&"prefix C-o · anywhere".to_owned()),
            "{titles:?}"
        );
        let e = entries(&p);
        let a = e
            .iter()
            .find(|(k, w, _)| k == "a" && w.ends_with("· taken"))
            .expect("prefix a");
        assert!(
            a.2 && a.1.contains("taken"),
            "another binding took a: {a:?}"
        );
        let g = e
            .iter()
            .find(|(k, w, _)| k == "g" && w == "daneel panel")
            .expect("prefix g");
        assert!(!g.2);
        // yours: e only (c is tmux's own, a and the others are Daneel's keys)
        let yours = rows
            .iter()
            .position(|r| matches!(r, Row::Title(t) if t.starts_with("yours")))
            .expect("yours");
        let after: Vec<&Row> = rows[yours + 1..]
            .iter()
            .take_while(|r| !matches!(r, Row::Blank))
            .collect();
        // board 31's shape (hand check D4): one line a meaning with its keys together, `;` as typed, tmux's own [ and ? shown and its c not
        let got: Vec<(String, String)> = after
            .iter()
            .filter_map(|r| match r {
                Row::Entry { keys, words, .. } => Some((keys.clone(), words.clone())),
                _ => None,
            })
            .collect();
        let want: Vec<(String, String)> = [
            ("er", "split"),
            ("jkl;", "panes"),
            ("yY", "tmux-yank"),
            ("[", "copy"),
            ("?", "tmux list-keys"),
        ]
        .iter()
        .map(|(k, w)| ((*k).to_owned(), (*w).to_owned()))
        .collect();
        assert_eq!(got, want);
        assert_eq!(
            p.help_title(usize::MAX),
            "keys · preset default · keys check: 0 conflicts, 1 taken"
        );
        p.help_state.prefix = None;
        assert_eq!(
            p.help_title(usize::MAX),
            "keys · preset default · keys check: 0 conflicts"
        );
        // esc first, its other keys in the words (board 31)
        let e = entries(&p);
        assert!(
            e.iter()
                .any(|(k, w, _)| k == "esc" && w == "close, back · q, C-c"),
            "{e:?}"
        );
    }

    /// Audit of R6: the configuration is read again with other keys while a find is open: the chosen row stays chosen, or ⏎ says that it is gone.
    #[test]
    fn a_found_row_is_followed_through_other_keys() {
        let (mut moved, mut gone) = (0, 0);
        for name in daneel_core::keymap::PRESETS {
            for find in 'a'..='z' {
                let mut p = panel();
                p.key(Key::Char('?'));
                typed(&mut p, &format!("/{find}"));
                p.key(Key::Enter);
                p.key(Key::Down);
                let chosen = |p: &Panel| entries(p).get(p.help_state.cur.at()).map(|e| e.1.clone());
                let was = chosen(&p);
                let at = p.help_state.cur.at();
                p.keys = Keymap::preset(name).expect("there is one");
                p.help_follow();
                let there = entries(&p).iter().any(|e| Some(&e.1) == was.as_ref());
                if there {
                    assert_eq!(chosen(&p), was, "{name} {find}");
                } else if was.is_some() && chosen(&p).is_some() {
                    gone += 1;
                    assert!(matches!(p.key(Key::Enter), Then::Stay));
                    assert_eq!(
                        p.message.as_deref(),
                        Some(crate::model::SLID),
                        "{name} {find}"
                    );
                }
                moved += usize::from(p.help_state.cur.at() != at);
            }
        }
        assert!(moved > 0 && gone > 0, "{moved} moved, {gone} gone");
    }

    /// Re-review of R6: "snooze 15 m" is "snooze 30 m" when the configuration says so, and does the same.
    #[test]
    fn a_found_row_with_other_words() {
        let mut p = panel();
        p.key(Key::Char('?'));
        typed(&mut p, "/snooze");
        p.key(Key::Enter);
        let chosen = |p: &Panel| entries(p).get(p.help_state.cur.at()).map(|e| e.1.clone());
        let was = chosen(&p);
        p.snooze_minutes += 15;
        p.help_follow();
        assert_ne!(chosen(&p), was);
        assert!(!p.help_state.cur.slid());
    }
}
