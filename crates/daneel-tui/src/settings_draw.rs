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
use daneel_term::{BOLD, Frame, Style, UNDERLINE, columns, rgb};

const LEFT: usize = 20;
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
        Scope::Machine => "machine table",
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
        Scope::Local => "local",
        Scope::Shared => "shared",
        Scope::Machine => "machine",
    }
}

fn apply_word(a: Apply) -> &'static str {
    match a {
        Apply::Open => "open",
        Apply::Reload => "reload",
        Apply::Restart => "restart",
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
        "none".to_owned()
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
        format!(" + {n} being added")
    }
}

fn to_of(p: &Pending) -> &str {
    let table = p
        .key
        .strip_prefix("hosts.")
        .is_some_and(|r| !r.contains('.'));
    p.to.as_deref()
        .unwrap_or(if table { "(removed)" } else { "(default)" })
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
        if rail {
            self.sections(&mut f, top, end, wide);
        }
        let x0 = if rail { LEFT + 2 } else { 1 };
        let x1 = if wide { w - RIGHT - 1 } else { w - 1 };
        self.main(&mut f, x0, x1 - x0, top, end);
        if wide {
            self.pending_col(&mut f, w - RIGHT, RIGHT - 1, top, end, wrong);
        }
        let asking = match self.prompt {
            Some(Prompt::Export) => {
                Some("export keys to (a file that is not there yet; ~/ is home): ")
            }
            Some(Prompt::Import) => Some("import keys from (a file; ~/ is home): "),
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
                        ("", "↑↓ field"),
                        (" ", "←→ section"),
                        (" ", "⏎ edit"),
                        (" ", "space toggle"),
                        (" ", "/ search all keys"),
                        (" · ", "wake, colour: not built yet"),
                    ]
                } else {
                    vec![
                        ("", "↑↓ field"),
                        (" ", "←→ section"),
                        (" ", "⏎ edit"),
                        (" ", "space toggle"),
                        (" ", "/ search all keys"),
                    ]
                },
                1,
                dim_style(),
            ),
        };
        let foot = if self.closing {
            "esc close"
        } else if self.prompt.is_some() {
            "⏎ go · esc cancels"
        } else if let Some(a) = self.adding.as_ref().filter(|a| a.step < 4) {
            match a.step {
                1 => "⏎ next · esc cancel",
                2 => "↑↓ ssh names from ~/.ssh/config · ⏎ next · esc cancel",
                _ => {
                    "space or ↑↓ deliver · ⏎ add, off for now · joins off until the doctor passes · esc cancel"
                }
            }
        } else if self.adding.is_some() {
            "A apply · D doctor again · joins off until the doctor passes · esc cancel"
        } else if self.capture.as_ref().is_some_and(|c| c.last.is_some()) {
            "⏎ take it  tab another  ⌫ none  esc keep"
        } else if self.capture.is_some() {
            "any key is taken, esc and ⏎ too · ctrl-c cancels"
        } else if self.section == Section::Keys && self.search.is_none() && !self.reload.is_empty()
        {
            // R stays while a reload waits (audit D6b2 6)
            "K keys check  e export  P import · R reload · A apply · U revert all · Z default · esc close"
        } else if self.section == Section::Keys && self.search.is_none() {
            "K keys check  e export  P import · A apply · U revert all · u revert · Z default · esc close"
        } else if self.edit.is_some() && self.token_at().is_some() {
            "type a colour, #rrggbb · ⏎ take it · esc cancels"
        } else if self.theme_table() && self.reload.is_empty() {
            "A apply · u revert · Z default · y copy as Nix · I explain"
        } else if self.table() && self.reload.is_empty() {
            "A apply · u revert field · + add host · D doctor · E override locally · esc back · close"
        } else if self.table() {
            "R reload · A apply · u revert field · + add host · D doctor · E override locally · esc back · close"
        } else if !self.reload.is_empty() {
            "R reload the service now · A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · esc close"
        } else {
            "A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · I explain · esc close"
        };
        // `esc back · close` is one key's words in two pieces: both stay
        let keep = if foot.ends_with("esc back · close") {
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
        let left = f.put(
            1,
            0,
            &format!("daneel settings › {}", self.section.word()),
            head_style(),
            w - 2,
        );
        // right to left: esc, then what is wrong, then what is under the floor, then what is pending
        let mut x = w - 4;
        f.put(x, 0, "esc", dim_style(), 3);
        let under = if self.section == Section::Theme && self.search.is_none() {
            // the tokens, not the pairs: one that fails on four grounds is one
            let mut inks: Vec<&str> = self.theme_now().low().iter().map(|l| l.0).collect();
            inks.dedup();
            inks.len()
        } else {
            0
        };
        if under > 0 {
            let t = format!("{}{under} under {:.1}", theme::glyph("✗"), theme::FLOOR);
            x = x.saturating_sub(columns(&t) + 2);
            f.put(x, 0, &t, trouble_style(), w - x);
        }
        if wrong > 0 {
            let t = format!("{}{wrong} wrong", theme::glyph("✗"));
            x = x.saturating_sub(columns(&t) + 2);
            f.put(x, 0, &t, trouble_style(), w - x);
        }
        if !self.pending.is_empty() {
            let t = format!("●{} pending", self.pending.len());
            x = x.saturating_sub(columns(&t) + 2);
            f.put(x, 0, &t, head_style(), w - x);
        }
        // only a link of Home Manager's makes it one (audit D6a 13): a file somebody else writes, or a .json, is read-only all the same
        let install = if self
            .locked
            .iter()
            .any(|(_, why)| why.contains("Home Manager"))
        {
            "Home Manager install"
        } else {
            "files"
        };
        let install = match self.section {
            // boards 38 and 40 say what the section holds in the header
            Section::Keys if self.search.is_none() => self.preset_text(),
            Section::Hosts if self.search.is_none() => {
                let (n, new) = (
                    self.hosts().iter().filter(|h| self.filed(h)).count(),
                    self.being_added(),
                );
                format!("{n} host{}{}", if n == 1 { "" } else { "s" }, being(new))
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
        let mut t = f.source();
        let linked = match t.as_str() {
            "config.toml" | "config.json" => self.linked(Scope::Shared),
            "local.toml" | "local.json" => self.linked(Scope::Local),
            _ => false,
        };
        if linked {
            t.push_str(" · nix");
        }
        t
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

    fn sections(&self, f: &mut Frame, top: usize, end: usize, wide: bool) {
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
            fill(f, 0, y, LEFT, style);
            let x = f.put(1, y, s.title(), style, LEFT - 5);
            if p > 0 {
                f.put(x + 1, y, &format!("●{p}"), style, LEFT - 2 - x);
            }
            let n = n.to_string();
            f.put(LEFT - 1 - columns(&n), y, &n, style, 3);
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
            format!("{} · nix", self.shared)
        } else {
            self.shared.to_owned()
        };
        let layers = [
            "layers, last wins",
            "default",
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
            f.put(1, y, l, dim_style(), LEFT - 2);
        }
    }

    fn main(&self, f: &mut Frame, x: usize, mw: usize, top: usize, end: usize) {
        let shown = self.shown();
        match &self.search {
            Some(q) => {
                let cursor = if self.typing { "█" } else { "" };
                let at = f.put(x, top, &format!("search: {q}{cursor}"), head_style(), mw);
                let n = shown.len();
                let found = if self.typing {
                    format!(
                        "{n} match{} · ⏎ or ↓ to act on them",
                        if n == 1 { "" } else { "es" }
                    )
                } else {
                    format!(
                        "{n} match{} · esc ends the search here",
                        if n == 1 { "" } else { "es" }
                    )
                };
                f.put(at + 2, top, &theme::keys_text(&found), dim_style(), mw);
            }
            None if self.table() => {
                let new = self.being_added();
                let n = self.hosts().iter().filter(|h| self.filed(h)).count();
                let at = f.put(x, top, "hosts", head_style(), mw);
                let all = n + new;
                let shared = n > 0
                    && self
                        .hosts()
                        .iter()
                        .filter(|h| self.filed(h))
                        .all(|h| self.host_scope(h) == Some(Scope::Shared));
                let t = format!(
                    "{all} host{} · order, alias, on, ssh, deliver, wake, colour{}",
                    if all == 1 { "" } else { "s" },
                    if shared { " · every one shared" } else { "" }
                );
                // the pending column starts where the table ends
                let end = f.put(
                    at + 2,
                    top,
                    &t,
                    dim_style(),
                    (x + mw).saturating_sub(at + 2),
                );
                if let Some(from) = self.hosts_from() {
                    let t = format!("hosts from {from}");
                    let w = columns(&t);
                    if end + 2 + w <= x + mw {
                        f.put(x + mw - w, top, &t, dim_style(), w);
                    } else {
                        f.put(x, top + 1, &t, dim_style(), mw);
                    }
                }
            }
            None if self.theme_table() => {
                let at = f.put(x, top, "theme", head_style(), mw);
                let t = format!(
                    "{} fields · {} tokens, no colour, glyphs, the contrast rule",
                    shown.len() + theme::TOKENS.len(),
                    theme::TOKENS.len()
                );
                f.put(
                    at + 2,
                    top,
                    &t,
                    dim_style(),
                    (x + mw).saturating_sub(at + 2),
                );
            }
            None => {
                let at = f.put(x, top, self.section.word(), head_style(), mw);
                let at = f.put(
                    at + 2,
                    top,
                    &format!("{} fields", shown.len()),
                    dim_style(),
                    mw,
                );
                if self.section == Section::Keys {
                    f.put(at, top, " · panel keys", dim_style(), mw);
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
                (Some(_), _) => "no key matches: / again to change the search",
                (_, Section::Plugins) => "no plugins yet",
                _ => "no key of this section is known",
            };
            let say = if self.search.is_some() {
                "no match"
            } else {
                "nothing here yet"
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
        // "read-only" is a column longer than a scope's name (release check of f893cde: it was "read-on…")
        let only = self.locked.iter().any(|(s, _)| !self.linked(*s));
        let scope = if mw >= 44 {
            8 + 2 * usize::from(only)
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
                f.put(kx, head, "every host", dim_style(), kw);
            }
        } else {
            f.put(
                kx,
                head,
                if strip > 0 {
                    &self.fields[shown[0]].key[..strip]
                } else {
                    "key"
                },
                dim_style(),
                kw,
            );
        }
        // the add form and a cut hosts table may leave no line for it: never on the footer
        let headed = head < end;
        if headed {
            f.put(vx, head, "value", dim_style(), vw);
        }
        if with_source && headed {
            f.put(sx, head, "source", dim_style(), sw);
        }
        if with_scope && headed {
            f.put(cx, head, "scope", dim_style(), cw);
        }
        if prefix {
            f.put(
                kx,
                head + 1,
                "prefix keys · set in the Nix module",
                dim_style(),
                mw - 2,
            );
        }
        let first = head + 1 + usize::from(prefix);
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
                format!(
                    "{} · default {d} · apply: {}",
                    k.doc.get(),
                    apply_word(k.apply)
                ),
                dim_style(),
            ));
        }
        let p = sel.and_then(|s| self.pending_of(&s.key));
        if let Some(c) = &self.capture {
            notes.clear();
            let name = c.field.strip_prefix("panel.keys.").unwrap_or(&c.field);
            let mut mine = c.got.clone();
            mine.extend(c.last.clone());
            let keys = mine.join(" ");
            match (&c.last, self.claim()) {
                (None, _) => notes.push((
                    format!("{name}  {keys}█  capturing · press the new key"),
                    head_style(),
                )),
                (Some(_), Some((claim, _))) => {
                    notes.push((format!("{name}  {keys}"), head_style()));
                    let k = c.last.as_deref().unwrap_or("");
                    match claim {
                        Claim::Unfit(why) => {
                            notes.push((format!("{} {why}", theme::glyph("✗")), trouble_style()))
                        }
                        Claim::Already => notes.push((
                            format!("{} already its key", theme::glyph("✓")),
                            words_style(),
                        )),
                        Claim::Takes(other) => notes.push((
                            format!("{} takes it from {other}", theme::glyph("⚠")),
                            head_style(),
                        )),
                        Claim::Free => notes.push((
                            format!("{} no other panel action has {k}", theme::glyph("✓")),
                            words_style(),
                        )),
                    }
                    let left = self.left_keyless();
                    if !left.is_empty() {
                        let verb = if left.len() == 1 { "is" } else { "are" };
                        notes.push((
                            format!("  {} {verb} left with no key", left.join(", ")),
                            dim_style(),
                        ));
                    }
                }
                _ => {}
            }
        } else if let Some(m) = p.and_then(|p| p.wrong.as_ref()) {
            notes.push((
                format!("{} {m} · Apply waits until it is", theme::glyph("✗")),
                trouble_style(),
            ));
        } else if sel.is_some_and(|s| self.locked(s.scope).is_some()) {
            // the file may be somebody else's without being Nix's
            let nix = sel.is_some_and(|s| self.linked(s.scope));
            notes.push((
                match (nix, self.locked(Scope::Local).is_none()) {
                    (true, true) => {
                        theme::keys_text("set in Nix · ⏎ or E writes local.toml · y copy as Nix")
                            .into_owned()
                    }
                    (true, false) => "set in Nix · read-only here · y copy as Nix".to_owned(),
                    (false, true) => {
                        theme::keys_text("read-only here · ⏎ or E writes local.toml").into_owned()
                    }
                    (false, false) => "read-only here".to_owned(),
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
                // the whole line where it fits, else what matters most of it
                let at = [
                    "panel · panel.keys.*  apply: open · dim = not built yet · vim keys in grey",
                    "panel · panel.keys.*  dim = not built yet",
                    "panel · panel.keys.*",
                ]
                .into_iter()
                .find(|t| columns(t) <= mw - 2)
                .unwrap_or("panel");
                f.put(kx, y, at, dim_style(), mw - 2);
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
                                .unwrap_or_else(|| "none".to_owned());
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
                    Some(_) if self.linked(fld.scope) => "nix",
                    Some(_) => "read-only",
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
                        f.put(sx, y, "not built yet", dim_style(), sw.saturating_sub(1));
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
            let mut t = format!("↓ {} more", left.len());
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
                t.push_str(&format!(" · {k} {v}"));
            }
            f.put(kx, end - 1, &theme::keys_text(&t), dim_style(), mw - 2);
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
            (tx, "token", w_tok),
            (dx + 2, "dark", w_val - 2),
            (lx + 2, "light", w_val - 2),
            (ux, "used for", cx.saturating_sub(ux + 1)),
            (
                cx,
                if mw >= 80 {
                    "contrast dark · light"
                } else {
                    "contrast"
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
                    Some(r) => format!(
                        "↳ {} {value}  — {} yours {:.1} {mark}",
                        row.token,
                        o.file,
                        theme::shown(r)
                    ),
                    None => format!("↳ {} {value}  — {} yours {mark}", row.token, o.file),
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
                let t = match (k, p.to.as_deref()) {
                    ("enabled", Some("true") | None) => "on",
                    ("enabled", Some("false")) => "off",
                    _ => to_of(p),
                };
                return (t.to_owned(), Cellular::Pending);
            }
            let set = self
                .fields
                .iter()
                .find(|f| f.key == key)
                .and_then(|f| f.value.as_deref());
            match (k, set) {
                ("deliver", _) if h == self.me => ("built in".to_owned(), Cellular::Dim),
                ("ssh", None) if h == self.me => {
                    ("this machine · no ssh".to_owned(), Cellular::Dim)
                }
                ("enabled", Some("false")) => ("off".to_owned(), Cellular::Plain),
                ("enabled", Some(_)) => ("on".to_owned(), Cellular::Plain),
                ("enabled", None) => ("on".to_owned(), Cellular::Dim),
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
        // name, alias, on, ssh, deliver, wake, colour, now
        let widths = [nw, widest(0, 5, 24), 4, widest(2, 3, 30), 11, 14, 9, 4];
        let heads = [
            "name", "alias", "on", "ssh", "deliver", "wake", "colour", "now",
        ];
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
                let t = if room >= 15 {
                    "adding · doctor"
                } else {
                    "adding"
                };
                f.put(
                    at[7],
                    y,
                    t,
                    if on { selected_style() } else { head_style() },
                    room,
                );
            }
        }
        if cut && head + 1 + vis < rows_end {
            let (above, below) = (skip, hosts.len() - skip - vis);
            let mut t = String::new();
            if above > 0 {
                t.push_str(&format!("↑ {above} hosts above"));
            }
            if below > 0 {
                if above > 0 {
                    t.push_str(" · ");
                }
                t.push_str(&format!("↓ {below} more hosts"));
            }
            f.put(
                x + 2,
                head + 1 + vis,
                &theme::keys_text(&t),
                dim_style(),
                mw.saturating_sub(2),
            );
        }
        if let Some(a) = adding {
            let y = (head + 1 + used).min(rows_end);
            if y < end {
                let ssh = if a.ssh.is_empty() { &a.name } else { &a.ssh };
                let deliver = Settings::deliver_word(a.deliver);
                let row = [a.name.as_str(), "off", ssh.as_str(), deliver];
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
                        "adding",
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
                &theme::keys_text("⏎ edit a cell · tab cell · + add host · D doctor · X remove"),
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
            let (t, st) = match (wrong, scope.and_then(|s| self.locked(s)), spec) {
                (Some(m), ..) => (
                    format!("{} {m} · Apply waits until it is", theme::glyph("✗")),
                    trouble_style(),
                ),
                (_, Some(_), _) => (
                    if scope.is_some_and(|s| self.linked(s)) {
                        "set in Nix · read-only here"
                    } else {
                        "read-only here"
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
                        format!(
                            "{key} · {} · default {d} · apply: {}",
                            k.doc.get(),
                            apply_word(k.apply)
                        ),
                        dim_style(),
                    )
                }
                _ => (key, dim_style()),
            };
            f.put(x + 2, below, &t, st, mw.saturating_sub(2));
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
        let mut t = String::from("add host  1 name ");
        let mut dim_from = None;
        t.push_str(&tick(a.step > 1));
        t.push_str(&a.name);
        if a.step == 1 {
            t.push('█');
        } else {
            t.push_str(" › 2 ssh ");
            t.push_str(&tick(a.step > 2));
            dim_from = Some(columns(&t));
            t.push_str(&a.ssh);
            if a.step == 2 {
                t.push('█');
            } else {
                t.push_str(" › 3 deliver ");
                t.push_str(&tick(a.step > 3));
                t.push_str(Settings::deliver_word(a.deliver));
                t.push_str(" › 4 doctor");
            }
        }
        if columns(&t) > w {
            // no room for the steps before: the one that is typed, its end in sight (audit B4)
            let (name, typed) = match a.step {
                1 => ("1 name ", format!("{}█", a.name)),
                2 => ("2 ssh ", format!("{}█", a.ssh)),
                _ => ("3 deliver ", Settings::deliver_word(a.deliver).to_owned()),
            };
            dim_from = Some(columns(name));
            t = [name, &tail(&typed, w.saturating_sub(columns(name)))].concat();
        } else if a.step == 2 {
            const FROM: &str = "   ssh from ~/.ssh/config";
            if columns(&t) + columns(FROM) <= w {
                t.push_str(FROM);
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
                "4 doctor: A apply, then D · on stays off until you turn it on",
                head_style(),
                w,
            );
            y += 1;
        }
        if a.step == 2 && y < end {
            let offers = self.offers_now();
            let unread = if self.offers_unread > 0 {
                format!(
                    "{} included file{} not read",
                    self.offers_unread,
                    if self.offers_unread == 1 { "" } else { "s" }
                )
            } else {
                String::new()
            };
            let mut at = if offers.is_empty() {
                f.put(
                    x,
                    y,
                    "no other name in ~/.ssh/config: type one",
                    dim_style(),
                    w,
                )
            } else {
                f.put(x, y, "offers", dim_style(), w)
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

    /// K: the keys check of the keymap Apply would give, under a title.
    fn check_block(&self) -> Vec<(String, Style)> {
        let mut out = vec![(
            "keys check  live · daneel keys check".to_owned(),
            head_style(),
        )];
        for (ok, text) in self.keymap().check(&self.preset_name()) {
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
            &format!("pending · {}", self.pending.len()),
            head_style()
        );
        y += 1;
        if self.pending.is_empty() {
            line!(x, "nothing pending", dim_style());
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
                            &format!("{} is Home Manager's", self.shared),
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
        line!(x, "A apply  U revert all", words_style());
        if wrong > 0 {
            line!(
                x,
                &format!(
                    "apply waits: {wrong} field{} wrong",
                    if wrong == 1 { " is" } else { "s are" }
                ),
                trouble_style()
            );
        } else if self
            .pending
            .iter()
            .any(|p| keys::find(&p.key).is_some_and(|k| k.apply != Apply::Open))
        {
            line!(x, "apply reloads · snoozes end", dim_style());
        }
        if !self.reload.is_empty() && !self.closing && y < end {
            f.put(x, y, "R reload the service now", words_style(), rw);
            y += 1;
        }
        y += 1;
        // where there is room: what a write is, and the section's notes (boards 37, 38, 40); a block is whole or not there
        let wide = |t: &str| lines_of(t, rw).count();
        let mut blocks: Vec<(&str, &str)> = vec![(
            "",
            "writes are atomic, comments kept; a linked file is never written (exit 3)",
        )];
        match self.section {
            Section::Keys if self.search.is_none() => blocks.push((
                "files",
                "e export… P import…\nexport: the keys section, as TOML, to a file you name\nimport: a file's keys become pending changes, as a diff; checked like keys you press",
            )),
            Section::Hosts if self.search.is_none() => {
                blocks.push((
                    "alias",
                    "The alias is what a chip and a pill's host tag say (at most 12 columns).",
                ));
                blocks.push((
                    "on, ssh, deliver",
                    "Off: never asked, kept in the file; set in a machine's own table, it hides a host from that machine only. Streamed needs nothing installed but its panes cannot open in a tab, and its key may run anything.",
                ));
                blocks.push((
                    "add host",
                    "Name, then ssh (offered from ~/.ssh/config, as init --detect), then deliver, then the doctor live. Nothing that grants access is automated: a key line is printed for a person to add.",
                ));
                if self.linked(Scope::Shared) {
                    blocks.push((
                        "home manager",
                        "With hosts declared in Nix, an edit here writes the same key to local.toml (override locally) or is copied as Nix.",
                    ));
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
                        format!("{:.1} · {:.1}", theme::shown(a), theme::shown(b))
                    }
                    // board 39: host_tag is the one ground that is none of the four (host is checked on it); it says what the text on it measures
                    _ if token == "host_tag" && theme::DARK.lowest_on(token).is_some() => {
                        format!(
                            "on it {:.1} · {:.1}",
                            theme::shown(theme::DARK.lowest_on(token).unwrap_or(0.0)),
                            theme::shown(theme::LIGHT.lowest_on(token).unwrap_or(0.0))
                        )
                    }
                    _ if theme::DARK.lowest_on(token).is_some() => "ground".to_owned(),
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
    f.put(
        1,
        0,
        "daneel settings · the configuration does not load",
        head_style(),
        w - 2,
    );
    // `esc` only where the title leaves a gap: else it would overwrite the title's cut
    if w >= 52 {
        f.put(w - 4, 0, "esc", dim_style(), 3);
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
    let note: Vec<&str> = lines_of("… (daneel config validate shows all of it)", w - 2).collect();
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
    f.put(
        1,
        h - 1,
        "fix the file, then R reads it again · esc close",
        dim_style(),
        w - 2,
    );
    f
}
