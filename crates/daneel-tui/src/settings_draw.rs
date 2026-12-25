//! Boards 37–40's settings popup: its frame (D6a). The model is settings.rs. Narrow (DECISION d6-narrow): under 80 columns no layers block and no
//! pending column (the count is in the header, `said` in the footer); under 56 the left column is one row, `‹ Bar ›`.

use crate::settings::{Pending, Prompt, Section, Settings, TOKEN_PREFIX, doctor_summary};
use crate::view::{
    dim_style, head_style, hints_of, lines_of, put_hints, small, too_small, trouble_style,
    words_style,
};
use daneel_core::config::edit;
use daneel_core::config::keys::{self, Apply, Scope};
use daneel_core::keymap::Claim;
use daneel_core::theme;
use daneel_i18n::help;
use daneel_i18n::settings as t;
use daneel_term::{BOLD, Frame, Style, UNDERLINE, columns, rgb};

/// The section rail: 20 columns (a title has 15), wider by as much as a title of the language is longer than 15 where its English fits
/// in them: a title whole wherever its English is, and no wider for one the English rail cuts too (Privacy & export). Computed once a
/// frame (render), no allocation.
fn left() -> usize {
    let mut over = 0;
    for s in Section::ALL {
        let t = s.title_text();
        if columns(t.en) <= 15 {
            over = over.max(columns(t.get()).saturating_sub(15));
        }
    }
    20 + over
}
const RIGHT: usize = 30;
fn selected_style() -> Style {
    Style {
        fg: rgb(theme::text()),
        bg: rgb(theme::selected()),
        attrs: 0,
    }
}
/// The hosts table's cell under the cursor, in the highlighted row.
fn cell_style() -> Style {
    Style {
        attrs: BOLD | UNDERLINE,
        ..selected_style()
    }
}
/// Every cell has the theme's ground, the blank ones too (a put keeps the bg under it): else the terminal's own shows through.
fn paint_ground(f: &mut Frame) {
    let ground = Style {
        fg: rgb(theme::text()),
        bg: rgb(theme::panel()),
        attrs: 0,
    };
    f.paint_all(ground);
}

const SPACES: &str = "                                                                                                                                ";

fn fill(f: &mut Frame, x: usize, y: usize, n: usize, style: Style) {
    let mut left = n;
    while left > 0 {
        let k = left.min(SPACES.len());
        f.put(x + n - left, y, &SPACES[..k], style, k);
        left -= k;
    }
}

fn file_short(s: Scope) -> &'static str {
    match s {
        Scope::Local => "local.toml",
        Scope::Shared => "config.toml",
        Scope::Machine => t::MACHINE_TABLE.get(),
    }
}

fn file_of(s: Scope) -> &'static str {
    match s {
        Scope::Local => "local.toml",
        Scope::Shared => "config.toml",
        Scope::Machine => "config.toml [machine]",
    }
}

fn scope_word(s: Scope) -> &'static str {
    match s {
        Scope::Local => t::SCOPE_LOCAL.get(),
        Scope::Shared => t::SCOPE_SHARED.get(),
        Scope::Machine => t::SCOPE_MACHINE.get(),
    }
}

/// The apply word of a key: by its kind, never by its name (keys.prefix.* are `Tmux`, bound when Apply has written them).
fn apply_word(a: Apply) -> &'static str {
    match a {
        Apply::Open => t::APPLY_OPEN.get(),
        Apply::Reload => help::RELOAD.get(),
        Apply::Restart => t::APPLY_RESTART.get(),
        Apply::Tmux => t::APPLY_AT_ONCE.get(),
    }
}

/// Board 37: the choices of an enum in a row, the one in effect marked; they that do not fit give the one in effect and a `▾`.
fn put_choices(
    f: &mut Frame,
    (x, y, w): (usize, usize, usize),
    words: &[&str],
    now: &str,
    (base, faint): (Style, Style),
) {
    let need: usize =
        words.iter().map(|w| columns(w)).sum::<usize>() + 2 * words.len().saturating_sub(1);
    if need > w {
        let at = f.put(x, y, now, base, w);
        f.put(
            at + 1,
            y,
            theme::glyph("▾"),
            faint,
            w.saturating_sub(at + 1 - x),
        );
        return;
    }
    let mut at = x;
    for word in words {
        let style = if *word == now {
            Style {
                attrs: BOLD | UNDERLINE,
                ..base
            }
        } else {
            faint
        };
        at = f.put(at, y, word, style, x + w - at) + 2;
    }
}

/// Board 37: a list of states as the bar draws them (`! ✗ ✓ ⧗`), `None` for a value that is not one.
fn state_glyphs(spec: Option<&keys::Key>, value: &str) -> Option<String> {
    let Some(keys::Kind::Words(words)) = spec.map(|k| k.kind) else {
        return None;
    };
    if !words.iter().all(|w| STATES.iter().any(|(s, _)| s == w)) {
        return None;
    }
    let mut out = String::new();
    for word in value.split('"').skip(1).step_by(2) {
        let (_, g) = STATES.iter().find(|(s, _)| *s == word)?;
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(theme::glyph(g));
    }
    Some(if out.is_empty() {
        t::NONE.get().to_owned()
    } else {
        out
    })
}
const STATES: [(&str, &str); 4] = [
    ("asks", "!"),
    ("error", "✗"),
    ("done", "✓"),
    ("working", "⧗"),
];

/// ` + 1 being added` (board 40), or nothing.
fn being(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        t::BEING_ADDED.fill(&[&n]).to_string()
    }
}

fn to_of(p: &Pending) -> &str {
    let table = p
        .key
        .strip_prefix("hosts.")
        .is_some_and(|r| !r.contains('.'));
    p.to.as_deref().unwrap_or(if table {
        t::REMOVED.get()
    } else {
        t::DEFAULT_PAREN.get()
    })
}

impl Settings {
    /// The popup at this size.
    pub fn render(&self, w: usize, h: usize) -> Frame {
        if too_small(w, h) {
            return small(w, h);
        }
        let mut f = Frame::new(w, h);
        paint_ground(&mut f);
        let wrong = self.wrong();
        self.header(&mut f, w, wrong);
        let wide = w >= 80;
        let rail = w >= 56;
        let mut top = 1;
        if !rail {
            f.put(
                1,
                1,
                &format!("‹ {} ›", self.section.title()),
                head_style(),
                w - 2,
            );
            top = 2;
        }
        let end = h - 2;
        let left = left();
        if rail {
            self.sections(&mut f, top, end, wide, left);
        }
        let x0 = if rail { left + 2 } else { 1 };
        let x1 = if wide { w - RIGHT - 1 } else { w - 1 };
        self.main(&mut f, x0, x1 - x0, top, end);
        if wide {
            self.pending_col(&mut f, w - RIGHT, RIGHT - 1, top, end, wrong);
        }
        let asking = match self.prompt {
            Some(Prompt::Export) => Some(t::EXPORT_PROMPT.get()),
            Some(Prompt::Import) => Some(t::IMPORT_PROMPT.get()),
            None => None,
        };
        match (&self.said, asking, &self.edit) {
            (_, Some(ask), Some(t)) => {
                let at = f.put(1, h - 2, ask, dim_style(), w - 2);
                f.put(
                    1 + at,
                    h - 2,
                    &format!("{t}█"),
                    words_style(),
                    w.saturating_sub(3 + at),
                )
            }
            (Some(s), ..) => f.put(1, h - 2, s, words_style(), w - 2),
            _ => put_hints(
                &mut f,
                (1, h - 2, w - 2),
                &if self.table() {
                    vec![
                        ("", t::HINT_FIELD.get()),
                        (" ", t::HINT_SECTION.get()),
                        (" ", t::HINT_EDIT.get()),
                        (" ", t::HINT_TOGGLE.get()),
                        (" ", t::HINT_SEARCH.get()),
                        (" · ", t::HINT_WAKE_COLOUR.get()),
                    ]
                } else {
                    vec![
                        ("", t::HINT_FIELD.get()),
                        (" ", t::HINT_SECTION.get()),
                        (" ", t::HINT_EDIT.get()),
                        (" ", t::HINT_TOGGLE.get()),
                        (" ", t::HINT_SEARCH.get()),
                    ]
                },
                1,
                dim_style(),
            ),
        };
        let foot = if self.closing {
            t::FOOT_ESC_CLOSE.get()
        } else if self.prompt.is_some() {
            t::FOOT_GO.get()
        } else if let Some(a) = self.adding.as_ref().filter(|a| a.step < 4) {
            match a.step {
                1 => t::FOOT_NEXT.get(),
                2 => t::FOOT_SSH_NAMES.get(),
                _ => t::FOOT_DELIVER.get(),
            }
        } else if self.adding.is_some() {
            t::FOOT_DOCTOR_AGAIN.get()
        } else if self
            .capture
            .as_ref()
            .is_some_and(|c| c.last.is_some() && c.field.starts_with(crate::settings::PREFIX_KEYS))
        {
            t::FOOT_TAKE_ONE.get()
        } else if self.capture.as_ref().is_some_and(|c| c.last.is_some()) {
            t::FOOT_TAKE_IT.get()
        } else if self.capture.is_some() {
            t::FOOT_ANY_KEY.get()
        } else if self.section == Section::Keys && self.search.is_none() && !self.reload.is_empty()
        {
            // R stays while a reload waits (audit D6b2 6)
            t::FOOT_KEYS_RELOAD.get()
        } else if self.section == Section::Keys && self.search.is_none() {
            t::FOOT_KEYS.get()
        } else if self.edit.is_some() && self.token_at().is_some() {
            t::FOOT_COLOUR.get()
        } else if self.theme_table() && self.reload.is_empty() {
            t::FOOT_THEME.get()
        } else if self.table() && self.reload.is_empty() {
            t::FOOT_HOSTS.get()
        } else if self.table() {
            t::FOOT_HOSTS_RELOAD.get()
        } else if !self.reload.is_empty() {
            t::FOOT_FIELDS_RELOAD.get()
        } else {
            t::FOOT_FIELDS.get()
        };
        // `esc back · close` is one key's words in two pieces: both stay (the hosts table's two footers)
        let keep = if foot == t::FOOT_HOSTS.get() || foot == t::FOOT_HOSTS_RELOAD.get() {
            2
        } else {
            1
        };
        put_hints(
            &mut f,
            (1, h - 1, w - 2),
            &hints_of(foot),
            keep,
            dim_style(),
        );
        f
    }

    fn header(&self, f: &mut Frame, w: usize, wrong: usize) {
        let title = t::HEADER_TITLE.fill(&[&self.section.name()]).to_string();
        let left = f.put(1, 0, &title, head_style(), w - 2);
        // right to left: esc, then what is wrong, then what is under the floor, then what is pending
        let mut x = w - 4;
        f.put(x, 0, t::ESC.get(), dim_style(), 3);
        let under = if self.section == Section::Theme && self.search.is_none() {
            // the tokens, not the pairs: one that fails on four grounds is one
            // the header names the text's floor: a pill's is doctor's to say
            let low = self.theme_now().low();
            let text = low
                .iter()
                .filter(|l| theme::floor_of(l.0, l.1) == theme::FLOOR);
            let mut inks: Vec<&str> = text.map(|l| l.0).collect();
            inks.dedup();
            inks.len()
        } else {
            0
        };
        if under > 0 {
            let word = t::UNDER
                .fill(&[
                    &theme::glyph("✗"),
                    &under,
                    &daneel_i18n::Decimal::new(theme::FLOOR, 1),
                ])
                .to_string();
            x = x.saturating_sub(columns(&word) + 2);
            f.put(x, 0, &word, trouble_style(), w - x);
        }
        if wrong > 0 {
            let word = t::WRONG
                .fill(wrong as u64, &[&theme::glyph("✗"), &wrong])
                .to_string();
            x = x.saturating_sub(columns(&word) + 2);
            f.put(x, 0, &word, trouble_style(), w - x);
        }
        if !self.pending.is_empty() {
            let word = t::HEADER_PENDING
                .fill(self.pending.len() as u64, &[&self.pending.len()])
                .to_string();
            x = x.saturating_sub(columns(&word) + 2);
            f.put(x, 0, &word, head_style(), w - x);
        }
        // only a link of Home Manager's makes it one (audit D6a 13): a file somebody else writes, or a .json, is read-only all the same
        let install = if self
            .locked
            .iter()
            .any(|(_, why)| why.contains("Home Manager"))
        {
            t::HOME_MANAGER_INSTALL.get()
        } else {
            t::FILES.get()
        };
        let install = match self.section {
            // boards 38 and 40 say what the section holds in the header
            Section::Keys if self.search.is_none() => self.preset_text(),
            Section::Hosts if self.search.is_none() => {
                let (n, new) = (
                    self.hosts().iter().filter(|h| self.filed(h)).count(),
                    self.being_added(),
                );
                let mut hosts = t::HOSTS.fill(n as u64, &[&n]).to_string();
                hosts.push_str(&being(new));
                hosts
            }
            _ => install.to_owned(),
        };
        let install = if self.me.is_empty() {
            install
        } else {
            format!("{} · {install}", self.me)
        };
        if left + 3 + columns(&install) < x {
            f.put(left + 3, 0, &install, dim_style(), x - left - 4);
        }
    }

    /// The source cell: the layer that wins, `· nix` where Home Manager links its file, and the file a pending change goes to, with a dot.
    fn source_text(&self, f: &crate::settings::Field) -> String {
        match self.pending_of(&f.key) {
            Some(p) => format!("{} ●", file_short(p.scope)),
            None => self.file_text(f),
        }
    }

    /// The file a value comes from, `· nix` where Home Manager links it.
    fn file_text(&self, f: &crate::settings::Field) -> String {
        let mut text = f.source();
        let linked = match text.as_str() {
            "config.toml" | "config.json" => self.linked(Scope::Shared),
            "local.toml" | "local.json" => self.linked(Scope::Local),
            _ => false,
        };
        if linked {
            text.push_str(t::NIX_TAG.get());
        }
        text
    }

    /// The panel's actions that are not built, with the keys the configuration gives them (board 38).
    fn unbuilt(&self) -> Vec<(&'static str, String)> {
        let km = self.keymap();
        let mut out = Vec::new();
        for (_, entries) in crate::help::SECTIONS {
            for e in *entries {
                let crate::help::K::Do(d) = e.keys else {
                    continue;
                };
                let name = daneel_core::keymap::name(d);
                if e.built || out.iter().any(|(n, _)| *n == name) {
                    continue;
                }
                let keys = km
                    .all()
                    .find(|(n, _)| *n == name)
                    .map(|(_, k)| k.join(" "))
                    .unwrap_or_default();
                out.push((name, keys));
            }
        }
        out
    }

    /// The file every host's keys come from, when it is one (board 40: `hosts from config.json · nix`).
    fn hosts_from(&self) -> Option<String> {
        let mut name: Option<String> = None;
        for fld in self
            .fields
            .iter()
            .filter(|f| !f.from.is_empty() && f.key.starts_with("hosts."))
        {
            let t = self.file_text(fld);
            match &name {
                Some(n) if *n != t => return None,
                _ => name = Some(t),
            }
        }
        name
    }

    /// `preset vim + 1 own key` (board 38).
    fn preset_text(&self) -> String {
        let n = self.own_key_count();
        format!(
            "preset {} + {n} own key{}",
            self.preset_name(),
            if n == 1 { "" } else { "s" }
        )
    }

    /// Whether Home Manager links the file a scope writes.
    fn linked(&self, s: Scope) -> bool {
        self.locked(s)
            .is_some_and(|why| why.contains("Home Manager"))
    }

    fn sections(&self, f: &mut Frame, top: usize, end: usize, wide: bool, left: usize) {
        for (i, s) in Section::ALL.iter().enumerate() {
            let y = top + i;
            if y >= end {
                return;
            }
            let (n, p) = self.counts(*s);
            let style = if *s == self.section {
                selected_style()
            } else {
                words_style()
            };
            fill(f, 0, y, left, style);
            let x = f.put(1, y, s.title(), style, left - 5);
            if p > 0 {
                f.put(x + 1, y, &format!("●{p}"), style, left - 2 - x);
            }
            let n = n.to_string();
            f.put(left - 1 - columns(&n), y, &n, style, 3);
        }
        if !wide {
            return;
        }
        let machine = if self.me.is_empty() {
            "machine.<self>".to_owned()
        } else {
            format!("machine.{}", self.me)
        };
        let shared = if self.linked(Scope::Shared) {
            format!("{}{}", self.shared, t::NIX_TAG.get())
        } else {
            self.shared.to_owned()
        };
        let layers = [
            t::LAYERS_LAST_WINS.get(),
            t::DEFAULT.get(),
            &shared,
            "config.d/*",
            &machine,
            if self.linked(Scope::Local) {
                "local.toml · nix"
            } else {
                "local.toml"
            },
        ];
        for (i, l) in layers.iter().enumerate() {
            let y = top + Section::ALL.len() + 1 + i;
            if y >= end {
                return;
            }
            f.put(1, y, l, dim_style(), left - 2);
        }
    }

    fn main(&self, f: &mut Frame, x: usize, mw: usize, top: usize, end: usize) {
        let shown = self.shown();
        match &self.search {
            Some(q) => {
                let cursor = if self.typing { "█" } else { "" };
                let label = t::SEARCH_LABEL.fill(&[&format!("{q}{cursor}")]).to_string();
                let at = f.put(x, top, &label, head_style(), mw);
                let n = shown.len();
                let found = if self.typing {
                    t::SEARCH_ACT.fill(n as u64, &[&n]).to_string()
                } else {
                    t::SEARCH_END.fill(n as u64, &[&n]).to_string()
                };
                f.put(at + 2, top, &theme::keys_text(&found), dim_style(), mw);
            }
            None if self.table() => {
                let new = self.being_added();
                let n = self.hosts().iter().filter(|h| self.filed(h)).count();
                let at = f.put(x, top, t::SEC_HOSTS_W.get(), head_style(), mw);
                let all = n + new;
                let shared = n > 0
                    && self
                        .hosts()
                        .iter()
                        .filter(|h| self.filed(h))
                        .all(|h| self.host_scope(h) == Some(Scope::Shared));
                let hosts = t::HOSTS.fill(all as u64, &[&all]).to_string();
                let tail = if shared {
                    t::EVERY_ONE_SHARED.get()
                } else {
                    ""
                };
                let sub = t::HOSTS_SUBLINE.fill(&[&hosts, &tail]).to_string();
                // the pending column starts where the table ends
                let end = f.put(
                    at + 2,
                    top,
                    &sub,
                    dim_style(),
                    (x + mw).saturating_sub(at + 2),
                );
                if let Some(from) = self.hosts_from() {
                    let from_line = t::HOSTS_FROM.fill(&[&from]).to_string();
                    let w = columns(&from_line);
                    if end + 2 + w <= x + mw {
                        f.put(x + mw - w, top, &from_line, dim_style(), w);
                    } else {
                        f.put(x, top + 1, &from_line, dim_style(), mw);
                    }
                }
            }
            None if self.theme_table() => {
                let at = f.put(x, top, t::SEC_THEME_W.get(), head_style(), mw);
                let fields = shown.len() + theme::TOKENS.len();
                let sub = t::THEME_SUBLINE
                    .fill(&[
                        &t::N_FIELDS.fill(fields as u64, &[&fields]),
                        &theme::TOKENS.len(),
                    ])
                    .to_string();
                f.put(
                    at + 2,
                    top,
                    &sub,
                    dim_style(),
                    (x + mw).saturating_sub(at + 2),
                );
            }
            None => {
                let at = f.put(x, top, self.section.name(), head_style(), mw);
                let at = f.put(
                    at + 2,
                    top,
                    &t::N_FIELDS
                        .fill(shown.len() as u64, &[&shown.len()])
                        .to_string(),
                    dim_style(),
                    mw,
                );
                if self.section == Section::Keys {
                    f.put(at, top, t::PANEL_KEYS_SUFFIX.get(), dim_style(), mw);
                }
                // the line between the head and the table's is empty; read only, no button
                if self.section == Section::General {
                    f.put(x, top + 1, &self.shift_click, dim_style(), mw);
                }
            }
        }
        // a form with no host yet still has its table: the row being added and the steps under it
        let hr = if self.table() {
            self.hosts().len() + usize::from(self.adding.as_ref().is_some_and(|a| a.step < 4))
        } else {
            0
        };
        if shown.is_empty() && hr == 0 && !self.theme_table() {
            let why = match (&self.search, self.section) {
                (Some(_), _) => t::NO_KEY_MATCHES.get(),
                (_, Section::Plugins) => t::NO_PLUGINS_YET.get(),
                _ => t::NO_KEY_OF_SECTION.get(),
            };
            let say = if self.search.is_some() {
                t::NO_MATCH.get()
            } else {
                t::NOTHING_HERE_YET.get()
            };
            f.put(x, top + 2, say, words_style(), mw);
            for (i, l) in lines_of(why, mw).take(2).enumerate() {
                f.put(x, top + 3 + i, l, dim_style(), mw);
            }
            if self.keys_check {
                for (i, (t, st)) in self.check_block().iter().enumerate() {
                    if top + 6 + i < end {
                        f.put(x, top + 6 + i, t, *st, mw);
                    }
                }
            }
            return;
        }
        // columns: mark 2, key, value, source, scope. A key name is the row's identity: where it is narrow the source shrinks and goes first, the
        // scope after the common prefix (the header says it), and only then is a name cut, in the middle, its end kept.
        let prefix = self.section == Section::Keys && self.search.is_none();
        let unbuilt = if prefix { self.unbuilt() } else { Vec::new() };
        let sources: Vec<String> = if mw >= 34 {
            shown
                .iter()
                .map(|&i| self.source_text(&self.fields[i]))
                .collect()
        } else {
            Vec::new()
        };
        let wide = {
            let most = sources.iter().map(|t| columns(t)).max().unwrap_or(0);
            let most = if prefix { most.max(13) } else { most };
            (most + 1).clamp(12, if mw >= 60 { 24 } else { 12 })
        };
        let unbuilt_keys: Vec<String> = unbuilt
            .iter()
            .map(|(n, _)| format!("panel.keys.{n}"))
            .collect();
        let names = || {
            let of = shown.iter().map(|&i| self.fields[i].key.as_str());
            of.chain(unbuilt_keys.iter().map(String::as_str))
        };
        let common = common_prefix(names());
        let longest = names().map(str::len).max().unwrap_or(0);
        // as wide as its longest word and a gap: a scope's name, or "read-only" where a scope is locked (release check of f893cde: it
        // was "read-on…"); 8 and 10 in English, and the words of another language whole
        let only = self.locked.iter().any(|(s, _)| !self.linked(*s));
        let scope = if mw >= 44 {
            let words = [Scope::Local, Scope::Shared, Scope::Machine].map(scope_word);
            let widest = words.iter().map(|w| columns(w)).max().unwrap_or(0);
            1 + if only {
                widest.max(columns(t::READ_ONLY.get()))
            } else {
                widest
            }
        } else {
            0
        };
        let (strip, sw, cw) = [
            (0, wide, scope),
            (0, 12, scope),
            (0, 8, scope),
            (0, 0, scope),
            (common, 0, scope),
            (0, 0, 0),
            (common, 0, 0),
        ]
        .into_iter()
        .filter(|&(_, sw, _)| mw >= 34 || sw == 0)
        .find(|&(strip, sw, cw)| longest - strip < key_room(mw.saturating_sub(2 + sw + cw)))
        .unwrap_or((common, 0, 0));
        let (with_scope, with_source) = (cw > 0, sw > 0);
        let rest = mw.saturating_sub(2 + sw + cw);
        let kw = (longest - strip + 1).min(key_room(rest));
        let vw = rest - kw;
        let (kx, vx, sx, cx) = (x + 2, x + 2 + kw, x + 2 + kw + vw, x + 2 + kw + vw + sw);
        let mut head = top + 2;
        if hr > 0 {
            let after = self.hosts_table(f, x, mw, head, end);
            head = after + 1;
            if head < end {
                f.put(kx, head, t::EVERY_HOST.get(), dim_style(), kw);
            }
        } else {
            f.put(
                kx,
                head,
                if strip > 0 {
                    &self.fields[shown[0]].key[..strip]
                } else {
                    t::KEY_HEAD.get()
                },
                dim_style(),
                kw,
            );
        }
        // the add form and a cut hosts table may leave no line for it: never on the footer
        let headed = head < end;
        if headed {
            f.put(vx, head, t::VALUE_HEAD.get(), dim_style(), vw);
        }
        if with_source && headed {
            f.put(sx, head, t::SOURCE_HEAD.get(), dim_style(), sw);
        }
        if with_scope && headed {
            f.put(cx, head, t::SCOPE_HEAD.get(), dim_style(), cw);
        }
        let first = head + 1;
        let room = end.saturating_sub(first);
        let on_token = self.token_at().is_some();
        let on_host = self.row() < hr || on_token;
        let row = self
            .row()
            .saturating_sub(hr)
            .min(shown.len().saturating_sub(1));
        let mut notes: Vec<(String, Style)> = Vec::with_capacity(2);
        let sel = shown
            .get(row)
            .map(|&i| &self.fields[i])
            .filter(|_| !on_host);
        if let Some(k) = sel.and_then(|s| s.spec) {
            let d = k.default.map_or_else(
                || k.unset.map_or("", |u| u.get()).to_owned(),
                edit::default_text,
            );
            notes.push((
                t::ROW_NOTE
                    .fill(&[&k.doc.get(), &d, &apply_word(k.apply)])
                    .to_string(),
                dim_style(),
            ));
        }
        let p = sel.and_then(|s| self.pending_of(&s.key));
        if let Some(c) = self
            .capture
            .as_ref()
            .filter(|c| c.field.starts_with(crate::settings::PREFIX_KEYS))
        {
            notes.clear();
            self.prefix_capture_notes(c, &mut notes);
        } else if let Some(c) = &self.capture {
            notes.clear();
            let name = c.field.strip_prefix("panel.keys.").unwrap_or(&c.field);
            let mut mine = c.got.clone();
            mine.extend(c.last.clone());
            let keys = mine.join(" ");
            match (&c.last, self.claim()) {
                (None, _) => {
                    notes.push((t::CAPTURING.fill(&[&name, &keys]).to_string(), head_style()))
                }
                (Some(_), Some((claim, _))) => {
                    notes.push((format!("{name}  {keys}"), head_style()));
                    let k = c.last.as_deref().unwrap_or("");
                    match claim {
                        Claim::Unfit(why) => {
                            notes.push((format!("{} {why}", theme::glyph("✗")), trouble_style()))
                        }
                        Claim::Already => notes.push((
                            t::ALREADY_ITS_KEY.fill(&[&theme::glyph("✓")]).to_string(),
                            words_style(),
                        )),
                        Claim::Takes(other) => notes.push((
                            t::TAKES_IT_FROM
                                .fill(&[&theme::glyph("⚠"), &other])
                                .to_string(),
                            head_style(),
                        )),
                        Claim::Free => notes.push((
                            t::NO_OTHER_PANEL
                                .fill(&[&theme::glyph("✓"), &k])
                                .to_string(),
                            words_style(),
                        )),
                    }
                    let left = self.left_keyless();
                    if !left.is_empty() {
                        let joined = left.join(", ");
                        notes.push((
                            t::CAPTURE_LEFT
                                .fill(left.len() as u64, &[&joined])
                                .to_string(),
                            dim_style(),
                        ));
                    }
                }
                _ => {}
            }
        } else if let Some(m) = p.and_then(|p| p.wrong.as_ref()) {
            notes.push((
                t::APPLY_WAITS_UNTIL
                    .fill(&[&theme::glyph("✗"), &m])
                    .to_string(),
                trouble_style(),
            ));
        } else if sel.is_some_and(|s| self.locked(s.scope).is_some()) {
            // the file may be somebody else's without being Nix's
            let nix = sel.is_some_and(|s| self.linked(s.scope));
            notes.push((
                match (nix, self.locked(Scope::Local).is_none()) {
                    (true, true) => theme::keys_text(t::SET_IN_NIX_WRITE.get()).into_owned(),
                    (true, false) => t::SET_IN_NIX_READONLY.get().to_owned(),
                    (false, true) => theme::keys_text(t::READONLY_WRITE.get()).into_owned(),
                    (false, false) => t::READ_ONLY_HERE.get().to_owned(),
                },
                dim_style(),
            ));
        }
        if self.keys_check {
            notes.extend(self.check_block());
        }
        // board 38: the panel's group has its own header line before its first key
        let group = prefix
            .then(|| {
                shown
                    .iter()
                    .position(|&i| self.fields[i].key.starts_with("panel.keys."))
            })
            .flatten();
        // board 37: rows that do not fit give their last line to a count of what is left (not under the token table, which follows the rows)
        let lines = shown.len() + notes.len() + usize::from(group.is_some()) + unbuilt.len();
        let cut = !self.theme_table() && lines > room;
        let limit = if cut { end - 1 } else { end };
        // the selected row and its notes stay in sight
        let skip = if on_host {
            0
        } else {
            (row + 1 + notes.len() + usize::from(group.is_some_and(|g| g <= row)))
                .saturating_sub(limit.saturating_sub(first))
                .min(row)
        };
        // board 38: a panel key with no own value shows the preset's keys, dim (once a frame, and only where there are such rows)
        let km = shown
            .iter()
            .any(|&i| self.fields[i].key.starts_with("panel.keys."))
            .then(|| self.keymap());
        let mut y = first;
        let mut undrawn = None;
        for (n, &i) in shown.iter().enumerate().skip(skip) {
            if y >= limit {
                undrawn = Some(n);
                break;
            }
            if group == Some(n) {
                // the whole line where it fits, else what matters most of it (panel.keys.* is the key path, kept as typed)
                let word = t::PANEL_WORD.get();
                let at = [
                    format!("{word} · panel.keys.*  {}", t::PANEL_KEYS_FULL.get()),
                    format!("{word} · panel.keys.*  {}", t::PANEL_KEYS_DIM.get()),
                    format!("{word} · panel.keys.*"),
                ]
                .into_iter()
                .find(|l| columns(l) <= mw - 2)
                .unwrap_or_else(|| word.to_owned());
                f.put(kx, y, &at, dim_style(), mw - 2);
                y += 1;
                if y >= limit {
                    undrawn = Some(n);
                    break;
                }
            }
            let fld = &self.fields[i];
            let pend = self.pending_of(&fld.key);
            let on = !on_host && n == row;
            let base = if on { selected_style() } else { words_style() };
            if on {
                fill(f, x, y, mw, selected_style());
            }
            match pend {
                Some(p) if p.wrong.is_some() => f.put(x, y, theme::glyph("✗"), trouble_on(on), 1),
                Some(_) => f.put(
                    x,
                    y,
                    "●",
                    if on { selected_style() } else { head_style() },
                    1,
                ),
                None => x,
            };
            f.put(
                kx,
                y,
                &middle(&fld.key[strip..], kw.saturating_sub(1)),
                base,
                kw.saturating_sub(1),
            );
            let dim = if on { selected_style() } else { dim_style() };
            let editing = on && self.prompt.is_none() && self.edit.is_some();
            if let (false, Some(keys::Kind::Enum(words))) = (editing, fld.spec.map(|k| k.kind)) {
                let now = match pend {
                    Some(Pending { to: Some(t), .. }) => t.clone(),
                    Some(_) => fld
                        .spec
                        .and_then(|k| k.default)
                        .map_or_else(String::new, edit::default_text),
                    None => fld.typed(),
                };
                put_choices(f, (vx, y, vw.saturating_sub(1)), words, &now, (base, dim));
            } else {
                let own;
                let (text, vstyle) = match (&self.edit, pend) {
                    (Some(t), _) if on && self.prompt.is_none() => {
                        own = format!("{t}█");
                        (own.as_str(), base)
                    }
                    (_, Some(p)) => {
                        own =
                            state_glyphs(fld.spec, to_of(p)).unwrap_or_else(|| to_of(p).to_owned());
                        (
                            own.as_str(),
                            if on { selected_style() } else { head_style() },
                        )
                    }
                    _ => match (
                        &km,
                        fld.value.is_none(),
                        fld.key.strip_prefix("panel.keys."),
                    ) {
                        (Some(km), true, Some(name)) => {
                            own = km
                                .all()
                                .find(|(n, _)| *n == name)
                                .map(|(_, k)| k.join(" "))
                                .filter(|k| !k.is_empty())
                                // every preset key taken by others (re-review D6b 2)
                                .unwrap_or_else(|| t::NONE.get().to_owned());
                            (own.as_str(), dim)
                        }
                        _ => {
                            let v = fld.shown();
                            own = state_glyphs(fld.spec, &v).unwrap_or(v);
                            (own.as_str(), base)
                        }
                    },
                };
                f.put(vx, y, text, vstyle, vw.saturating_sub(1));
            }
            if with_source {
                f.put(
                    sx,
                    y,
                    source_fit(&sources[n], sw.saturating_sub(1)),
                    dim,
                    sw.saturating_sub(1),
                );
            }
            if with_scope {
                let s = match self.locked(fld.scope) {
                    Some(_) if self.linked(fld.scope) => t::NIX_SCOPE.get(),
                    Some(_) => t::READ_ONLY.get(),
                    None => scope_word(fld.scope),
                };
                f.put(cx, y, s, dim, cw);
            }
            y += 1;
            if on {
                for (t, st) in &notes {
                    if y < end {
                        f.put(kx, y, t, *st, mw - 2);
                    }
                    y += 1;
                }
            }
        }
        // the rows of what is not built are rows of the list for the count, though nothing selects them
        let mut left: Vec<(String, &str)> = Vec::new();
        if let Some(n) = undrawn {
            for &i in &shown[n..] {
                left.push((self.fields[i].key.clone(), ""));
            }
        }
        if prefix {
            // board 38: what the panel will have and has not built yet, dim and with no row to select
            for ((_, keys), key) in unbuilt.iter().zip(&unbuilt_keys) {
                if undrawn.is_none() && y < limit {
                    f.put(
                        kx,
                        y,
                        &middle(&key[strip..], kw.saturating_sub(1)),
                        dim_style(),
                        kw.saturating_sub(1),
                    );
                    f.put(vx, y, keys, dim_style(), vw.saturating_sub(1));
                    if sw >= 14 {
                        f.put(
                            sx,
                            y,
                            help::NOT_BUILT_YET.get(),
                            dim_style(),
                            sw.saturating_sub(1),
                        );
                    }
                    y += 1;
                } else {
                    left.push((key.clone(), keys.as_str()));
                }
            }
        }
        // the count goes on a line the table and the offers do not use, and over nothing that was written there
        if cut && !left.is_empty() && end > first {
            fill(f, x, end - 1, mw, words_style());
            let mut more = t::MORE.fill(&[&left.len()]).to_string();
            for (k, v) in left.iter().take(2) {
                let v = if v.is_empty() {
                    let fld = self.fields.iter().find(|f| f.key == *k);
                    match (&km, fld) {
                        (Some(km), Some(f)) if f.value.is_none() => k
                            .strip_prefix("panel.keys.")
                            .and_then(|n| km.all().find(|(m, _)| *m == n))
                            .map_or_else(|| f.shown(), |(_, keys)| keys.join(" ")),
                        (_, Some(f)) => f.shown(),
                        _ => String::new(),
                    }
                } else {
                    (*v).to_owned()
                };
                more.push_str(&format!(" · {k} {v}"));
            }
            f.put(kx, end - 1, &theme::keys_text(&more), dim_style(), mw - 2);
        }
        if self.theme_table() {
            self.token_table(f, x, mw, y + 1, end);
        }
    }

    /// Board 39's token table: a row a token with both presets' values, what it is for, its contrast; an own token has a line under its row. The
    /// column of the theme in use is drawn normal, the other dim. The rows scroll to keep the cursor's in sight.
    fn token_table(&self, f: &mut Frame, x: usize, mw: usize, head: usize, end: usize) {
        if head + 1 >= end {
            return;
        }
        let rows = token_rows();
        let own = self.own_tokens();
        let mut t = if self.theme_name() == "light" {
            theme::LIGHT
        } else {
            theme::DARK
        };
        for (i, o) in own.iter().enumerate() {
            if let Some(c) = o
                .as_ref()
                .and_then(|o| o.value.as_deref())
                .and_then(edit_colour)
            {
                t.set(theme::TOKENS[i], c);
            }
        }
        let light = self.theme_name() == "light";
        let (w_tok, w_val) = (10, 10);
        let w_con = if mw >= 80 {
            21
        } else if mw >= 66 {
            15
        } else {
            11
        };
        let (tx, dx, lx) = (x + 2, x + 2 + w_tok, x + 2 + w_tok + w_val);
        let ux = lx + w_val;
        let cx = (x + mw).saturating_sub(w_con).max(ux + 1);
        for (cx, h, w) in [
            (tx, daneel_i18n::settings::TOKEN_HEAD.get(), w_tok),
            (dx + 2, daneel_i18n::settings::DARK.get(), w_val - 2),
            (lx + 2, daneel_i18n::settings::LIGHT.get(), w_val - 2),
            (
                ux,
                daneel_i18n::settings::USED_FOR.get(),
                cx.saturating_sub(ux + 1),
            ),
            (
                cx,
                if mw >= 80 {
                    daneel_i18n::settings::CONTRAST_WIDE.get()
                } else {
                    daneel_i18n::settings::CONTRAST.get()
                },
                (x + mw).saturating_sub(cx),
            ),
        ] {
            f.put(cx, head, h, dim_style(), w);
        }
        let n = self.shown().len();
        let at = self
            .row()
            .checked_sub(n)
            .filter(|i| *i < theme::TOKENS.len());
        let room = end.saturating_sub(head + 1);
        // lines before token i: a token each, and an own line under those that have a value
        let has = |i: usize| own[i].as_ref().is_some_and(|o| o.value.is_some());
        let sel = at.map_or(0, |a| a + (0..a).filter(|&i| has(i)).count());
        let skip = (sel + 1 + usize::from(at.is_some_and(has)))
            .saturating_sub(room)
            .min(sel);
        let mut y = head + 1;
        let mut line = 0;
        let plain = theme::no_color();
        for (i, row) in rows.iter().enumerate() {
            if y >= end {
                break;
            }
            let on = at == Some(i);
            if line >= skip {
                let base = if on { selected_style() } else { words_style() };
                let faint = if on { selected_style() } else { dim_style() };
                if on {
                    fill(f, x, y, mw, selected_style());
                }
                if let Some(o) = &own[i] {
                    if o.wrong {
                        f.put(x, y, theme::glyph("✗"), trouble_on(on), 1);
                    } else if o.pending {
                        f.put(
                            x,
                            y,
                            "●",
                            if on { selected_style() } else { head_style() },
                            1,
                        );
                    }
                }
                f.put(tx, y, row.token, base, w_tok - 1);
                for (vx, c, text, used) in [
                    (dx, row.dark.0, &row.dark.1, !light),
                    (lx, row.light.0, &row.light.1, light),
                ] {
                    // a space with the colour behind it; without colour a swatch of a selection's colour would look like one
                    if !plain {
                        f.put(vx, y, " ", Style { bg: rgb(c), ..base }, 1);
                    }
                    // the edit goes where the colour in use is written (the token table skipped `edit`: ⏎ typed blind)
                    let typed;
                    let text = match (&self.edit, on && used && self.prompt.is_none()) {
                        (Some(e), true) => {
                            typed = tail(&format!("{e}█"), w_val - 2);
                            typed.as_str()
                        }
                        _ => text,
                    };
                    f.put(vx + 2, y, text, if used { base } else { faint }, w_val - 2);
                }
                f.put(ux, y, row.doc, base, cx.saturating_sub(ux + 1));
                let room = (x + mw).saturating_sub(cx);
                // what is typed is no colour yet: no figures beside it
                let typing = on && no_colour_typed(self.edit.as_deref(), self.prompt.is_none());
                // the figures alone where the words before them do not fit
                let contrast = if typing {
                    ""
                } else if columns(&row.contrast) > room {
                    row.contrast.strip_prefix("on it ").unwrap_or(&row.contrast)
                } else {
                    &row.contrast
                };
                f.put(cx, y, contrast, faint, room);
                y += 1;
            }
            line += 1;
            let Some(o) = own[i].as_ref().filter(|o| o.value.is_some()) else {
                continue;
            };
            if line >= skip && y < end {
                // the value shown: what is being typed here, else the own one; what is no colour has no figure and no tick
                let editing = on && self.prompt.is_none();
                let value = match (&self.edit, editing) {
                    (Some(e), true) => e.as_str(),
                    _ => o.value.as_deref().unwrap_or_default(),
                };
                let colour = edit_colour(value);
                let r = colour.and_then(|c| {
                    let mut t = t;
                    t.set(row.token, c);
                    t.lowest(row.token).or_else(|| t.lowest_on(row.token))
                });
                let (mark, st) = match r {
                    Some(r) if r < theme::FLOOR => (theme::glyph("✗"), trouble_style()),
                    None if colour.is_none() => (theme::glyph("✗"), trouble_style()),
                    // also a token that nothing is measured on (line)
                    _ => (theme::glyph("✓"), words_style()),
                };
                let text = match r {
                    Some(r) => {
                        let ratio = daneel_i18n::Decimal::new(theme::shown(r), 1);
                        daneel_i18n::settings::YOURS_WITH
                            .fill(&[&row.token, &value, &o.file, &ratio, &mark])
                            .to_string()
                    }
                    None => daneel_i18n::settings::YOURS_PLAIN
                        .fill(&[&row.token, &value, &o.file, &mark])
                        .to_string(),
                };
                f.put(tx, y, &text, st, (x + mw).saturating_sub(tx));
                y += 1;
            }
            line += 1;
        }
    }

    /// The hosts table (board 40): a header and a row a host; the cursor's cell has its own style, and the line under the rows says what the cell is.
    /// Columns that do not fit are left out, from the right. The line after the last row.
    fn hosts_table(&self, f: &mut Frame, x: usize, mw: usize, head: usize, end: usize) -> usize {
        let hosts = self.hosts();
        let text = |h: &str, k: &str| -> (String, Cellular) {
            let key = format!("hosts.{h}.{k}");
            if let Some(p) = self.pending_of(&key) {
                let word = match (k, p.to.as_deref()) {
                    ("enabled", Some("true") | None) => t::ON.get(),
                    ("enabled", Some("false")) => help::LEGEND_OFF.get(),
                    _ => to_of(p),
                };
                return (word.to_owned(), Cellular::Pending);
            }
            let set = self
                .fields
                .iter()
                .find(|f| f.key == key)
                .and_then(|f| f.value.as_deref());
            match (k, set) {
                ("deliver", _) if h == self.me => (t::BUILT_IN.get().to_owned(), Cellular::Dim),
                ("ssh", None) if h == self.me => {
                    (t::THIS_MACHINE_NO_SSH.get().to_owned(), Cellular::Dim)
                }
                ("enabled", Some("false")) => (help::LEGEND_OFF.get().to_owned(), Cellular::Plain),
                ("enabled", Some(_)) => (t::ON.get().to_owned(), Cellular::Plain),
                ("enabled", None) => (t::ON.get().to_owned(), Cellular::Dim),
                (_, Some(v)) => (v.to_owned(), Cellular::Plain),
                ("alias" | "ssh", None) => (h.to_owned(), Cellular::Dim),
                (_, None) => (
                    keys::find(&key)
                        .and_then(|k| k.default)
                        .map_or_else(String::new, edit::default_text),
                    Cellular::Dim,
                ),
            }
        };
        let cells: Vec<[(String, Cellular); 4]> = hosts
            .iter()
            .map(|h| {
                let t = |k: &str| text(h, k);
                [t("alias"), t("enabled"), t("ssh"), t("deliver")]
            })
            .collect();
        let widest = |i: usize, least: usize, most: usize| {
            let n = cells.iter().map(|c| columns(&c[i].0)).max().unwrap_or(0);
            (n.max(least) + 2).min(most)
        };
        let label = |h: &str| -> String {
            if self.removing(h) {
                format!("− {h}")
            } else if !self.filed(h) {
                format!("+{h}")
            } else {
                h.to_owned()
            }
        };
        let labels: Vec<String> = hosts.iter().map(|h| label(h)).collect();
        let adding = self.adding.as_ref().filter(|a| a.step < 4);
        let extra = adding.map(|a| format!("+{}", a.name));
        let nw = labels
            .iter()
            .chain(extra.iter())
            .map(|l| columns(l))
            .max()
            .unwrap_or(0)
            .max(4)
            + 2;
        // name, alias, on, ssh, deliver, wake, colour, now: the on column as wide as its words (on, off), every column as its head and a
        // gap at least (the English is narrower than each, so its widths are as they were)
        let on = 1 + columns(t::ON.get()).max(columns(help::LEGEND_OFF.get()));
        let mut widths = [
            nw,
            widest(0, 5, 24),
            on.max(4),
            widest(2, 3, 30),
            11,
            14,
            9,
            4,
        ];
        let heads = [
            t::NAME.get(),
            t::ALIAS.get(),
            t::ON.get(),
            t::SSH.get(),
            t::DELIVER.get(),
            help::WAKE_HELP.get(),
            t::COLOUR.get(),
            t::NOW.get(),
        ];
        for (w, h) in widths.iter_mut().zip(heads) {
            *w = (*w).max(columns(h) + 1);
        }
        let mut at = [0usize; 8];
        let mut used = 2;
        let mut shown = 0;
        for (i, w) in widths.iter().enumerate() {
            if used + w - 2 > mw {
                break;
            }
            at[i] = x + used;
            used += w;
            shown = i + 1;
        }
        for i in 0..shown {
            f.put(
                at[i],
                head,
                heads[i],
                dim_style(),
                widths[i].saturating_sub(1),
            );
        }
        // the add form keeps its rows (its own, the two lines under the table, the step's two): what is typed is never below the end
        let rows_end = if adding.is_some() {
            end.saturating_sub(5).max(head + 1)
        } else {
            end
        };
        // the rows that fit; cut, the last of them is the count, and the window follows the cursor's host (under the hosts, the cursor is on a
        // field: the table gives it `FIELD_LINES` lines and shows the first hosts)
        const FIELD_LINES: usize = 7;
        let cap = rows_end.saturating_sub(head + 1);
        let cap = if adding.is_some() {
            cap
        } else if self.row() >= hosts.len() {
            cap.saturating_sub(FIELD_LINES).max(2)
        } else {
            // the hint line and the cell's own help keep theirs
            cap.saturating_sub(2).max(cap.min(2))
        };
        let cut = hosts.len() > cap;
        let vis = if cut {
            cap.saturating_sub(1)
        } else {
            hosts.len()
        };
        let skip = if cut && self.row() < hosts.len() {
            (self.row() + 1).saturating_sub(vis).min(hosts.len() - vis)
        } else {
            0
        };
        let used = vis + usize::from(cut);
        for (n, h) in hosts.iter().enumerate().skip(skip).take(vis) {
            let y = head + 1 + n - skip;
            if y >= rows_end {
                break;
            }
            let on = self.row() == n;
            let base = if on { selected_style() } else { words_style() };
            if on {
                fill(f, x, y, mw, selected_style());
            }
            let own = format!("hosts.{h}.");
            let removed = self.removing(h);
            let (pending, wrong) = self
                .pending
                .iter()
                .filter(|p| p.key.starts_with(&own) || p.key.strip_prefix("hosts.") == Some(*h))
                .fold((false, false), |(_, b), p| (true, b || p.wrong.is_some()));
            if wrong {
                f.put(x, y, theme::glyph("✗"), trouble_on(on), 1);
            } else if pending {
                f.put(
                    x,
                    y,
                    "●",
                    if on { selected_style() } else { head_style() },
                    1,
                );
            }
            let name_style = if removed { trouble_on(on) } else { base };
            f.put(
                at[0],
                y,
                &labels[n],
                name_style,
                widths[0].saturating_sub(1),
            );
            for (c, (t, kind)) in cells[n].iter().enumerate() {
                let col = c + 1;
                if col >= shown {
                    break;
                }
                let editing = on && self.cell == c && self.prompt.is_none();
                let own;
                let (t, style) = match (&self.edit, editing) {
                    (Some(e), true) => {
                        own = format!("{e}█");
                        (own.as_str(), cell_style())
                    }
                    _ if editing => (t.as_str(), cell_style()),
                    _ => (
                        t.as_str(),
                        match (kind, on) {
                            _ if removed && !on => dim_style(),
                            (Cellular::Pending, false) => head_style(),
                            (Cellular::Dim, false) => dim_style(),
                            _ => base,
                        },
                    ),
                };
                f.put(at[col], y, t, style, widths[col].saturating_sub(1));
            }
            for &cx in at.iter().take(shown).skip(5) {
                f.put(
                    cx,
                    y,
                    "—",
                    if on { selected_style() } else { dim_style() },
                    1,
                );
            }
            if shown == 8 && !self.filed(h) {
                let room = (x + mw).saturating_sub(at[7]);
                let word = if room >= 15 {
                    t::ADDING_DOCTOR.get()
                } else {
                    t::ADDING.get()
                };
                f.put(
                    at[7],
                    y,
                    word,
                    if on { selected_style() } else { head_style() },
                    room,
                );
            }
        }
        if cut && head + 1 + vis < rows_end {
            let (above, below) = (skip, hosts.len() - skip - vis);
            let mut count = String::new();
            if above > 0 {
                count.push_str(&t::HOSTS_ABOVE.fill(above as u64, &[&above]).to_string());
            }
            if below > 0 {
                if above > 0 {
                    count.push_str(" · ");
                }
                count.push_str(&t::MORE_HOSTS.fill(below as u64, &[&below]).to_string());
            }
            f.put(
                x + 2,
                head + 1 + vis,
                &theme::keys_text(&count),
                dim_style(),
                mw.saturating_sub(2),
            );
        }
        if let Some(a) = adding {
            let y = (head + 1 + used).min(rows_end);
            if y < end {
                let ssh = if a.ssh.is_empty() { &a.name } else { &a.ssh };
                let deliver = Settings::deliver_word(a.deliver);
                let row = [
                    a.name.as_str(),
                    help::LEGEND_OFF.get(),
                    ssh.as_str(),
                    deliver,
                ];
                f.put(x, y, "●", head_style(), 1);
                f.put(
                    at[0],
                    y,
                    extra.as_deref().unwrap_or(""),
                    head_style(),
                    widths[0].saturating_sub(1),
                );
                for (c, t) in row.iter().enumerate() {
                    if c + 1 < shown {
                        f.put(
                            at[c + 1],
                            y,
                            t,
                            head_style(),
                            widths[c + 1].saturating_sub(1),
                        );
                    }
                }
                for &cx in at.iter().take(shown).skip(5) {
                    f.put(cx, y, "—", dim_style(), 1);
                }
                if shown == 8 {
                    f.put(
                        at[7],
                        y,
                        t::ADDING.get(),
                        head_style(),
                        (x + mw).saturating_sub(at[7]),
                    );
                }
            }
        }
        let below = match adding {
            Some(_) => (head + 1 + used).min(rows_end) + 1,
            None => head + 1 + used,
        };
        if below < end {
            // board 40: wake and reorder are not built, so they are not in the line
            f.put(
                x + 2,
                below,
                &theme::keys_text(t::HOSTS_HINT.get()),
                dim_style(),
                mw.saturating_sub(2),
            );
        }
        let below = below + 1;
        if below < end
            && let Some(key) = self.cell_key()
        {
            let spec = keys::find(&key);
            let field = self.fields.iter().find(|f| f.key == key);
            let scope = field.map(|f| f.scope).or(spec.map(|k| k.scope));
            let wrong = self.pending_of(&key).and_then(|p| p.wrong.as_ref());
            let (text, st) = match (wrong, scope.and_then(|s| self.locked(s)), spec) {
                (Some(m), ..) => (
                    t::APPLY_WAITS_UNTIL
                        .fill(&[&theme::glyph("✗"), &m])
                        .to_string(),
                    trouble_style(),
                ),
                (_, Some(_), _) => (
                    if scope.is_some_and(|s| self.linked(s)) {
                        t::SET_IN_NIX_READONLY_HERE.get()
                    } else {
                        t::READ_ONLY_HERE.get()
                    }
                    .to_owned(),
                    dim_style(),
                ),
                (_, _, Some(k)) => {
                    let d = k.default.map_or_else(
                        || k.unset.map_or("", |u| u.get()).to_owned(),
                        edit::default_text,
                    );
                    (
                        t::CELL_NOTE
                            .fill(&[&key, &k.doc.get(), &d, &apply_word(k.apply)])
                            .to_string(),
                        dim_style(),
                    )
                }
                _ => (key, dim_style()),
            };
            f.put(x + 2, below, &text, st, mw.saturating_sub(2));
        }
        let mut y = below + 1;
        if let Some(a) = &self.adding {
            y = self.steps(f, x + 2, mw.saturating_sub(2), y, end, a);
        }
        if let Some(d) = self.doctor.as_ref().filter(|d| d.done) {
            let title = format!("daneel doctor --host {}", d.host);
            let summary = doctor_summary(&d.text);
            // the summary goes beside the title where both fit, else under it
            let one = columns(&title) + 3 + columns(&summary) <= mw.saturating_sub(2);
            if y < end {
                if one {
                    f.put(
                        x + 2,
                        y,
                        &format!("{title}   {summary}"),
                        head_style(),
                        mw.saturating_sub(2),
                    );
                } else {
                    f.put(x + 2, y, &title, head_style(), mw.saturating_sub(2));
                }
            }
            y += 1;
            if !one {
                if y < end {
                    f.put(x + 2, y, &summary, head_style(), mw.saturating_sub(2));
                }
                y += 1;
            }
            // board 40: a mark a line (ok, a person must act, optional) and the fix as its own indented lines
            for l in d.text.lines() {
                let (mark, st, body, fix) = if let Some(b) = l.strip_prefix("ok") {
                    (theme::glyph("✓"), words_style(), b, false)
                } else if let Some(b) = l.strip_prefix("FAIL") {
                    (theme::glyph("⚠"), trouble_style(), b, false)
                } else if let Some(b) = l.strip_prefix("warn") {
                    ("·", dim_style(), b, false)
                } else if let Some(b) = l.trim_start().strip_prefix("for you to do:") {
                    ("", dim_style(), b, true)
                } else {
                    ("", dim_style(), l, false)
                };
                let body = body.trim_start();
                if fix {
                    // the doctor's marks are read in English (its text is the CLI's), its lead is drawn in the person's language
                    let lead = daneel_i18n::errors::FIX_LEAD.get();
                    let pad = columns(lead) + 1;
                    for (i, t) in lines_of(body, mw.saturating_sub(9 + pad)).enumerate() {
                        if y < end {
                            let lead = if i == 0 { lead } else { "" };
                            f.put(
                                x + 9,
                                y,
                                &format!("{lead:pad$}{t}"),
                                st,
                                mw.saturating_sub(9),
                            );
                        }
                        y += 1;
                    }
                } else {
                    if y < end {
                        let at = f.put(x + 4, y, mark, st, 1);
                        f.put(
                            at + 1,
                            y,
                            &theme::ascii_text(body),
                            st,
                            mw.saturating_sub(6),
                        );
                    }
                    y += 1;
                }
            }
        }
        y
    }

    /// The add flow's line under the table (and, on step 2, the ssh names on offer). The line after them.
    fn steps(
        &self,
        f: &mut Frame,
        x: usize,
        w: usize,
        mut y: usize,
        end: usize,
        a: &crate::settings::Adding,
    ) -> usize {
        let tick = |done: bool| {
            if done {
                [theme::glyph("✓"), " "].concat()
            } else {
                String::new()
            }
        };
        let mut t = t::ADD_STEPS_START.get().to_owned();
        let mut dim_from = None;
        t.push_str(&tick(a.step > 1));
        t.push_str(&a.name);
        if a.step == 1 {
            t.push('█');
        } else {
            t.push_str(daneel_i18n::settings::STEP_2_SSH.get());
            t.push_str(&tick(a.step > 2));
            dim_from = Some(columns(&t));
            t.push_str(&a.ssh);
            if a.step == 2 {
                t.push('█');
            } else {
                t.push_str(daneel_i18n::settings::STEP_3_DELIVER.get());
                t.push_str(&tick(a.step > 3));
                t.push_str(Settings::deliver_word(a.deliver));
                t.push_str(daneel_i18n::settings::STEP_4_DOCTOR.get());
            }
        }
        if columns(&t) > w {
            // no room for the steps before: the one that is typed, its end in sight (audit B4)
            let (name, typed) = match a.step {
                1 => (
                    daneel_i18n::settings::STEP_1_NAME.get(),
                    format!("{}█", a.name),
                ),
                2 => (
                    daneel_i18n::settings::STEP_2_SSH_CUT.get(),
                    format!("{}█", a.ssh),
                ),
                _ => (
                    daneel_i18n::settings::STEP_3_DELIVER_CUT.get(),
                    Settings::deliver_word(a.deliver).to_owned(),
                ),
            };
            dim_from = Some(columns(name));
            t = [name, &tail(&typed, w.saturating_sub(columns(name)))].concat();
        } else if a.step == 2 {
            let from = daneel_i18n::settings::STEP_FROM_CONFIG.get();
            if columns(&t) + columns(from) <= w {
                t.push_str(from);
            }
        }
        if y < end {
            f.put(x, y, &t, head_style(), w);
            // the prefilled ssh is a suggestion until a key touches it
            if let (true, Some(c)) = (a.fresh && a.step == 2, dim_from)
                && c < w
            {
                f.put(x + c, y, &a.ssh, dim_style(), w - c);
            }
        }
        y += 1;
        if a.step == 4 && y < end {
            f.put(
                x,
                y,
                daneel_i18n::settings::STEP_4_LINE.get(),
                head_style(),
                w,
            );
            y += 1;
        }
        if a.step == 2 && y < end {
            let offers = self.offers_now();
            let unread = if self.offers_unread > 0 {
                daneel_i18n::settings::INCLUDED_NOT_READ
                    .fill(self.offers_unread as u64, &[&self.offers_unread])
                    .to_string()
            } else {
                String::new()
            };
            let mut at = if offers.is_empty() {
                f.put(
                    x,
                    y,
                    daneel_i18n::settings::NO_OTHER_NAME.get(),
                    dim_style(),
                    w,
                )
            } else {
                f.put(x, y, daneel_i18n::settings::OFFERS.get(), dim_style(), w)
            };
            for (i, o) in offers.iter().enumerate() {
                let style = if i == a.offer {
                    selected_style()
                } else {
                    words_style()
                };
                at = f.put(
                    at + 1,
                    y,
                    &format!(" {o} "),
                    style,
                    (x + w).saturating_sub(at + 1),
                );
            }
            if !unread.is_empty() {
                f.put(
                    at + 2,
                    y,
                    &format!("· {unread}"),
                    dim_style(),
                    (x + w).saturating_sub(at + 2),
                );
            }
            y += 1;
        }
        y
    }

    /// A prefix key's capture: the key, what it would do among the five, and the clash check's lines (what it hides in tmux), before
    /// anything is written.
    fn prefix_capture_notes(&self, c: &crate::settings::Capture, notes: &mut Vec<(String, Style)>) {
        let name = c
            .field
            .strip_prefix(crate::settings::PREFIX_KEYS)
            .unwrap_or(&c.field);
        let Some(k) = c.last.as_deref() else {
            notes.push((t::CAPTURING.fill(&[&name, &""]).to_string(), head_style()));
            return;
        };
        notes.push((format!("{name}  {k}"), head_style()));
        let Some((claim, word)) = self.prefix_claim() else {
            return;
        };
        let word = word.unwrap_or_default();
        notes.push(match claim {
            Claim::Unfit(why) => (format!("{} {why}", theme::glyph("✗")), trouble_style()),
            Claim::Already => (
                t::ALREADY_ITS_KEY.fill(&[&theme::glyph("✓")]).to_string(),
                words_style(),
            ),
            Claim::Takes(other) => (
                t::TAKES_IT_FROM
                    .fill(&[&theme::glyph("⚠"), &other])
                    .to_string(),
                head_style(),
            ),
            Claim::Free => (
                t::NO_OTHER_PREFIX
                    .fill(&[&theme::glyph("✓"), &word])
                    .to_string(),
                words_style(),
            ),
        });
        if let Claim::Takes(other) = claim {
            notes.push((t::CAPTURE_LEFT.fill(1, &[&other]).to_string(), dim_style()));
        }
        for l in self.prefix_clashes() {
            notes.push((format!("{} {l}", theme::glyph("⚠")), trouble_style()));
        }
    }

    /// K: the keys check of the keymap Apply would give, under a title.
    fn check_block(&self) -> Vec<(String, Style)> {
        let mut out = vec![(t::KEYS_CHECK_LIVE.get().to_owned(), head_style())];
        for (ok, text) in self
            .keymap()
            .check(&self.preset_name(), &self.prefix_keys())
        {
            out.push(if ok {
                (format!("{} {text}", theme::glyph("✓")), words_style())
            } else {
                (format!("{} {text}", theme::glyph("⚠")), head_style())
            });
        }
        out
    }

    fn pending_col(
        &self,
        f: &mut Frame,
        x: usize,
        rw: usize,
        top: usize,
        end: usize,
        wrong: usize,
    ) {
        let mut y = top;
        macro_rules! line {
            ($x:expr, $t:expr, $s:expr) => {
                if y < end {
                    f.put($x, y, $t, $s, rw.saturating_sub($x - x));
                }
                y += 1;
            };
        }
        line!(
            x,
            &t::PENDING_COL_HEAD.fill(&[&self.pending.len()]).to_string(),
            head_style()
        );
        y += 1;
        if self.pending.is_empty() {
            line!(x, t::NOTHING_PENDING.get(), dim_style());
        }
        for scope in [Scope::Local, Scope::Shared, Scope::Machine] {
            let mut any = false;
            for p in self.pending.iter().filter(|p| p.scope == scope) {
                if !any {
                    any = true;
                    line!(x, &format!("→ {}", file_of(scope)), head_style());
                    // board 37: why it is the local file that gets the change
                    if scope == Scope::Local && self.linked(Scope::Shared) {
                        line!(
                            x,
                            &t::IS_HOME_MANAGERS.fill(&[&self.shared]).to_string(),
                            dim_style()
                        );
                    }
                }
                let (mark, st) = if p.wrong.is_some() {
                    (theme::glyph("✗"), trouble_style())
                } else {
                    ("●", words_style())
                };
                // board 40: a key is never cut, the line wraps
                let text = format!("{mark} {}  {} → {}", p.key, p.was, to_of(p));
                for (i, l) in lines_of(&text, rw.saturating_sub(2)).enumerate() {
                    line!(x + 2 * usize::from(i > 0), l, st);
                }
                if let Some(m) = &p.wrong {
                    line!(x + 2, m, dim_style());
                }
            }
            if any {
                y += 1;
            }
        }
        line!(x, t::PENDING_FOOT.get(), words_style());
        if wrong > 0 {
            line!(
                x,
                &t::APPLY_WAITS_WRONG
                    .fill(wrong as u64, &[&wrong])
                    .to_string(),
                trouble_style()
            );
        } else if self.pending.iter().any(|p| {
            keys::find(&p.key).is_some_and(|k| !matches!(k.apply, Apply::Open | Apply::Tmux))
        }) {
            line!(x, t::APPLY_RELOADS.get(), dim_style());
        }
        if !self.reload.is_empty() && !self.closing && y < end {
            f.put(x, y, t::RELOAD_NOW.get(), words_style(), rw);
            y += 1;
        }
        y += 1;
        // where there is room: what a write is, and the section's notes (boards 37, 38, 40); a block is whole or not there
        let wide = |t: &str| lines_of(t, rw).count();
        let mut blocks: Vec<(&str, &str)> = vec![("", t::WRITES_ATOMIC.get())];
        match self.section {
            Section::Keys if self.search.is_none() => {
                blocks.push((t::FILES.get(), t::EXPORT_IMPORT_BLOCK.get()))
            }
            Section::Hosts if self.search.is_none() => {
                blocks.push((t::ALIAS.get(), t::ALIAS_BLOCK.get()));
                blocks.push((t::ON_SSH_DELIVER_TITLE.get(), t::ON_SSH_DELIVER_BLOCK.get()));
                blocks.push((t::ADD_HOST_TITLE.get(), t::ADD_HOST_BLOCK.get()));
                if self.linked(Scope::Shared) {
                    blocks.push((t::HOME_MANAGER_TITLE.get(), t::HOME_MANAGER_BLOCK.get()));
                }
            }
            _ => {}
        }
        for (title, text) in blocks {
            let lines: usize = text.split('\n').map(wide).sum();
            let need = lines + usize::from(!title.is_empty());
            if y + need > end {
                break;
            }
            if !title.is_empty() {
                f.put(x, y, title, head_style(), rw);
                y += 1;
            }
            for part in text.split('\n') {
                for l in lines_of(part, rw) {
                    f.put(x, y, &theme::keys_text(l), dim_style(), rw);
                    y += 1;
                }
            }
            y += 1;
        }
    }
}

/// How a table cell's text is inked: its own value, the default or the name that stands for it, a change not applied.
#[derive(Clone, Copy)]
enum Cellular {
    Plain,
    Dim,
    Pending,
}

fn trouble_on(on: bool) -> Style {
    if on {
        Style {
            bg: rgb(theme::selected()),
            ..trouble_style()
        }
    } else {
        trouble_style()
    }
}

/// Whether a text that is no colour is being typed.
fn no_colour_typed(edit: Option<&str>, in_cell: bool) -> bool {
    in_cell && edit.is_some_and(|e| edit_colour(e).is_none())
}

/// What a token row says of the presets, which never changes: formatted once.
struct TokenRow {
    token: &'static str,
    dark: (u32, String),
    light: (u32, String),
    doc: &'static str,
    contrast: String,
}

// built once: its docs are in the language of the first frame, which is the popup's (it installs ui.lang once, at its start)
fn token_rows() -> &'static [TokenRow] {
    static ROWS: std::sync::OnceLock<Vec<TokenRow>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        theme::TOKENS
            .iter()
            .map(|&token| {
                let (d, l) = (
                    theme::DARK.get(token).unwrap_or(0),
                    theme::LIGHT.get(token).unwrap_or(0),
                );
                let contrast = match (theme::DARK.lowest(token), theme::LIGHT.lowest(token)) {
                    (Some(a), Some(b)) => {
                        format!(
                            "{} · {}",
                            daneel_i18n::Decimal::new(theme::shown(a), 1),
                            daneel_i18n::Decimal::new(theme::shown(b), 1)
                        )
                    }
                    // board 39: host_tag is the one ground that is none of the four (host is checked on it); it says what the text on it measures
                    _ if token == "host_tag" && theme::DARK.lowest_on(token).is_some() => {
                        let a = daneel_i18n::Decimal::new(
                            theme::shown(theme::DARK.lowest_on(token).unwrap_or(0.0)),
                            1,
                        );
                        let b = daneel_i18n::Decimal::new(
                            theme::shown(theme::LIGHT.lowest_on(token).unwrap_or(0.0)),
                            1,
                        );
                        t::ON_IT.fill(&[&a, &b]).to_string()
                    }
                    _ if theme::DARK.lowest_on(token).is_some() => t::GROUND.get().to_owned(),
                    _ => "—".to_owned(),
                };
                TokenRow {
                    token,
                    dark: (d, format!("#{d:06x}")),
                    light: (l, format!("#{l:06x}")),
                    doc: keys::find(&format!("{TOKEN_PREFIX}{token}")).map_or("", |k| k.doc.get()),
                    contrast,
                }
            })
            .collect()
    })
}

/// A source that does not fit is a shorter whole word (`config` of `config.toml`), never a cut one.
fn source_fit(text: &str, room: usize) -> &str {
    if columns(text) <= room {
        return text;
    }
    let head = text.split(" · ").next().unwrap_or(text);
    let stem = head.split('.').next().unwrap_or(head);
    // `machine table ●`: its mark, then its second word
    let bare = head.trim_end_matches(" ●");
    let word = stem.split(' ').next().unwrap_or(stem);
    [head, bare, stem, word]
        .into_iter()
        .find(|t| columns(t) <= room)
        .unwrap_or(text)
}

/// What of `rest` columns the key may take, the gap after it included: 55%, or all but 8 for the value.
fn key_room(rest: usize) -> usize {
    (rest * 55 / 100).max(rest.saturating_sub(8))
}

/// The length of the longest prefix, ending in a dot, that two or more keys all start with; 0: none.
fn common_prefix<'a>(mut keys: impl Iterator<Item = &'a str>) -> usize {
    let Some(first) = keys.next() else { return 0 };
    let mut n = first.rfind('.').map_or(0, |i| i + 1);
    let mut rows = 1;
    for k in keys {
        rows += 1;
        while n > 0 && !k.starts_with(&first[..n]) {
            n = first[..n - 1].rfind('.').map_or(0, |i| i + 1);
        }
    }
    if rows < 2 { 0 } else { n }
}

/// A name that does not fit, cut in the middle: the end is what tells `page_up` from `page_down`.
fn middle(key: &str, w: usize) -> std::borrow::Cow<'_, str> {
    if key.len() <= w || w < 4 || !key.is_ascii() {
        return key.into();
    }
    let keep = w - 1;
    let head = keep * 2 / 5;
    format!("{}…{}", &key[..head], &key[key.len() - (keep - head)..]).into()
}

/// The last `w` columns of `text`, cut at the front with a `…`: a field being typed in keeps its end, where the cursor is.
fn tail(text: &str, w: usize) -> String {
    if columns(text) <= w {
        return text.to_owned();
    }
    let mut at = text.len();
    for (i, _) in text.char_indices().rev() {
        if columns(&text[i..]) + 1 > w {
            break;
        }
        at = i;
    }
    format!("…{}", &text[at..])
}

fn edit_colour(v: &str) -> Option<u32> {
    daneel_core::config::colour(v)
}

/// DECISION d6a-broken: the popup on a configuration that does not load. The error as `daneel config validate` says it, wrapped.
pub fn broken_frame(e: &daneel_core::Error, w: usize, h: usize) -> Frame {
    if too_small(w, h) {
        return small(w, h);
    }
    let mut f = Frame::new(w, h);
    paint_ground(&mut f);
    f.put(1, 0, t::BROKEN_TITLE.get(), head_style(), w - 2);
    // `esc` only where the title leaves a gap: else it would overwrite the title's cut
    if w >= 52 {
        f.put(w - 4, 0, t::ESC.get(), dim_style(), 3);
    }
    let mut text = e.said().to_string();
    if let Some(human) = e.to_do_said() {
        let _ = std::fmt::Write::write_fmt(
            &mut text,
            format_args!("\n{}", daneel_i18n::errors::FOR_YOU_TO_DO.fill(&[&human])),
        );
    }
    let mut lines: Vec<&str> = Vec::new();
    for para in text.split('\n') {
        if para.is_empty() {
            lines.push("");
        }
        lines.extend(lines_of(para, w - 2));
    }
    let room = h - 4;
    let note: Vec<&str> = lines_of(t::BROKEN_NOTE.get(), w - 2).collect();
    let cut = lines.len() > room;
    let shown = if cut {
        room - note.len().min(room - 1)
    } else {
        room
    };
    for (i, line) in lines.iter().take(shown).enumerate() {
        f.put(1, 2 + i, line, trouble_style(), w - 2);
    }
    if cut {
        for (i, line) in note.iter().take(room - shown).enumerate() {
            f.put(1, 2 + shown + i, line, dim_style(), w - 2);
        }
    }
    f.put(1, h - 1, t::BROKEN_FOOT.get(), dim_style(), w - 2);
    f
}
