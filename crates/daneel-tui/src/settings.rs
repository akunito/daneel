//! Boards 37–40's settings popup (D6): the model. The registry's keys in the board's sections, each one's value and where it comes from
//! (config explain), what is pending, and Apply. The frame is draw's; what needs the disk (a check, Apply, a reload) is the popup loop's (Ask).

use crate::cursor::Cursor;
use crate::erase::erase;
pub use crate::settings_draw::broken_frame;
use daneel_core::Error;
use daneel_core::config::keys::{self, Kind, Scope};
use daneel_core::config::{Explained, edit};
use daneel_core::keymap::{self, Claim, Keymap, PrefixKeys, key_list};
use daneel_i18n::errors;
use daneel_i18n::settings as t;
use daneel_json::Value as Json;
use daneel_term::Key;
use std::path::{Path, PathBuf};

/// The board's left column, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Hosts,
    Bar,
    Mouse,
    Keys,
    Theme,
    Motion,
    Notifications,
    Privacy,
    Plugins,
    Advanced,
}

impl Section {
    pub const ALL: [Section; 11] = [
        Section::General,
        Section::Hosts,
        Section::Bar,
        Section::Mouse,
        Section::Keys,
        Section::Theme,
        Section::Motion,
        Section::Notifications,
        Section::Privacy,
        Section::Plugins,
        Section::Advanced,
    ];

    pub fn title(self) -> &'static str {
        self.title_text().get()
    }

    /// Its title in every language (the rail's width compares the drawn ones with the English).
    pub fn title_text(self) -> &'static daneel_i18n::T {
        match self {
            Section::General => &t::SEC_GENERAL,
            Section::Hosts => &t::SEC_HOSTS,
            Section::Bar => &t::SEC_BAR,
            Section::Mouse => &t::SEC_MOUSE,
            Section::Keys => &t::SEC_KEYS,
            Section::Theme => &t::SEC_THEME,
            Section::Motion => &t::SEC_MOTION,
            Section::Notifications => &t::SEC_NOTIFICATIONS,
            Section::Privacy => &t::SEC_PRIVACY,
            Section::Plugins => &t::SEC_PLUGINS,
            Section::Advanced => &t::SEC_ADVANCED,
        }
    }

    /// As `daneel settings SECTION` takes it: the English word, compared with the command line.
    pub fn word(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Hosts => "hosts",
            Section::Bar => "bar",
            Section::Mouse => "mouse",
            Section::Keys => "keys",
            Section::Theme => "theme",
            Section::Motion => "motion",
            Section::Notifications => "notifications",
            Section::Privacy => "privacy",
            Section::Plugins => "plugins",
            Section::Advanced => "advanced",
        }
    }

    /// The section's word as the header and the main head draw it.
    pub fn name(self) -> &'static str {
        match self {
            Section::General => t::SEC_GENERAL_W.get(),
            Section::Hosts => t::SEC_HOSTS_W.get(),
            Section::Bar => t::SEC_BAR_W.get(),
            Section::Mouse => t::SEC_MOUSE_W.get(),
            Section::Keys => t::SEC_KEYS_W.get(),
            Section::Theme => t::SEC_THEME_W.get(),
            Section::Motion => t::SEC_MOTION_W.get(),
            Section::Notifications => t::SEC_NOTIFICATIONS_W.get(),
            Section::Privacy => t::SEC_PRIVACY_W.get(),
            Section::Plugins => t::SEC_PLUGINS_W.get(),
            Section::Advanced => t::SEC_ADVANCED_W.get(),
        }
    }

    pub fn parse(w: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.word() == w)
    }

    /// Where a key is shown (design-d6.md, section map): by its first part; the panel's keys and preset are Keys, the rest of panel General.
    pub fn of(key: &str) -> Section {
        let mut parts = key.split('.');
        match (parts.next().unwrap_or(""), parts.next().unwrap_or("")) {
            ("panel", "keys" | "preset") | ("keys" | "peek", _) => Section::Keys,
            ("ui", "motion") | ("motion", _) => Section::Motion,
            ("self" | "ui" | "log" | "next" | "snooze" | "stale" | "panel" | "window", _) => {
                Section::General
            }
            ("hosts" | "ssh" | "poll" | "reconnect" | "tailscale" | "inbox", _) => Section::Hosts,
            ("bar" | "counts" | "away", _) => Section::Bar,
            ("mouse", _) => Section::Mouse,
            ("theme", _) => Section::Theme,
            ("notify", _) => Section::Notifications,
            ("privacy" | "export", _) => Section::Privacy,
            ("plugins", _) => Section::Plugins,
            _ => Section::Advanced,
        }
    }
}

/// One key as the table shows it.
#[derive(Clone, Debug)]
pub struct Field {
    pub key: String,
    pub spec: Option<&'static keys::Key>,
    /// In effect, as it would be typed; `None`: set nowhere (then `shown` is the default).
    pub value: Option<String>,
    /// The layers that set it, the winner first (config explain); empty: the default.
    pub from: Vec<String>,
    /// For each of `from`: whether it is this machine's table.
    pub machine: Vec<bool>,
    /// Where a change goes: the layer that wins now when it is local.toml or this machine's table (a change anywhere else would not show),
    /// else the registry's scope (audit D6a 3).
    pub scope: Scope,
}

/// What kind of layer a source is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Local,
    Machine,
    /// `config.toml` or `config.json`.
    Config,
    /// A file of `config.d`, which goes after config.toml.
    Part,
    /// The machine table of a `config.d` file, which goes after config.toml's (re-review 4).
    PartMachine,
}

fn layer_of(source: &str, machine: bool) -> Layer {
    // a source is `/path/file.toml` or `/path/file.toml:LINE`
    let path = source
        .rsplit_once(':')
        .filter(|(_, n)| n.bytes().all(|b| b.is_ascii_digit()))
        .map_or(source, |(p, _)| p);
    let path = Path::new(path);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let parent = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
        .unwrap_or("");
    match (machine, name, parent) {
        (true, _, "config.d") => Layer::PartMachine,
        (true, ..) => Layer::Machine,
        (_, "local.toml" | "local.json", _) => Layer::Local,
        (_, _, "config.d") => Layer::Part,
        _ => Layer::Config,
    }
}

impl Field {
    fn of(e: Explained) -> Field {
        let spec = keys::find(&e.key);
        let registry = spec.map_or(Scope::Shared, |k| k.scope);
        let first = e
            .from
            .first()
            .map(|s| layer_of(s, e.machine.first() == Some(&true)));
        let scope = match first {
            Some(Layer::Local) => Scope::Local,
            Some(Layer::Machine) if registry != Scope::Local => Scope::Machine,
            _ => registry,
        };
        Field {
            // a key `[` alone, written bare, would read as a list (audit D6b 4)
            value: e.value.as_ref().map(|v| match (v, spec.map(|k| k.kind)) {
                (Json::Str(one), Some(keys::Kind::Keys)) => keys_text(std::slice::from_ref(one)),
                _ => text_of(v),
            }),
            from: e.from,
            machine: e.machine,
            key: e.key,
            spec,
            scope,
        }
    }

    /// What the value cell says: the value, or the default, or what an unset key amounts to (words, not a value).
    pub fn shown(&self) -> String {
        match (&self.value, self.spec) {
            (Some(v), _) => v.clone(),
            (None, Some(k)) => k.default.map_or_else(
                || k.unset.map_or("", |u| u.get()).to_owned(),
                edit::default_text,
            ),
            (None, None) => String::new(),
        }
    }

    /// The value as one would type it: the value or the default; empty when there is neither (audit D6a 6: `unset` is prose).
    pub fn typed(&self) -> String {
        match (&self.value, self.spec.and_then(|k| k.default)) {
            (Some(v), _) => v.clone(),
            (None, Some(d)) => edit::default_text(d),
            (None, None) => String::new(),
        }
    }

    /// The source cell: `default`, `local.toml`, `machine table`, `config.toml` or `config.d/NAME`.
    pub fn source(&self) -> String {
        let Some(s) = self.from.first() else {
            return t::DEFAULT.get().to_owned();
        };
        let path = s
            .rsplit_once(':')
            .filter(|(_, n)| n.bytes().all(|b| b.is_ascii_digit()))
            .map_or(s.as_str(), |(p, _)| p);
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path);
        match layer_of(s, self.machine.first() == Some(&true)) {
            Layer::Machine => t::MACHINE_TABLE.get().to_owned(),
            Layer::Part => format!("config.d/{name}"),
            Layer::PartMachine => format!("config.d/{name} [machine]"),
            _ => name.to_owned(),
        }
    }

    /// Whether the layer a scope writes sets this key now (Z unsets only what is there).
    fn set_in(&self, scope: Scope) -> bool {
        self.from.iter().enumerate().any(|(i, s)| {
            let l = layer_of(s, self.machine.get(i) == Some(&true));
            matches!(
                (scope, l),
                (Scope::Local, Layer::Local)
                    | (Scope::Machine, Layer::Machine)
                    | (Scope::Shared, Layer::Config)
            )
        })
    }

    /// A file of config.d wins over config.toml: a shared change there would not show, nor a machine one where its machine table sets it.
    fn hidden(&self) -> Option<String> {
        let first = self.from.first()?;
        let layer = layer_of(first, self.machine.first() == Some(&true));
        let hides = matches!(
            (self.scope, layer),
            (Scope::Shared, Layer::Part | Layer::PartMachine)
                | (Scope::Machine, Layer::PartMachine)
        );
        hides.then(|| t::HIDDEN_SETS_AFTER.fill(&[&self.source()]).to_string())
    }
}

/// A value of the configuration as a person would type it back: text bare, a list as TOML writes one.
pub fn text_of(v: &Json) -> String {
    match v {
        Json::Str(s) => s.clone(),
        Json::Array(a) => {
            let items: Vec<String> = a
                .iter()
                .map(|x| match x {
                    Json::Str(s) => daneel_core::config::edit::toml_str(s),
                    other => text_of(other),
                })
                .collect();
            format!("[{}]", items.join(", "))
        }
        Json::Bool(b) => b.to_string(),
        Json::Int(n) => n.to_string(),
        other => other.to_string(),
    }
}

/// A change not made yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub key: String,
    /// `None`: unset there (Z).
    pub to: Option<String>,
    /// What it was, for the diff.
    pub was: String,
    pub scope: Scope,
    /// What the check said is wrong with it.
    pub wrong: Option<String>,
}

pub use daneel_core::config::edit::Edits;
/// Apply's plan: one change a file.
pub type Plan = Vec<(Scope, Edits)>;

/// What the popup loop is asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Check the pending changes (dry), then `checked`.
    Check,
    /// Write them, then `applied`.
    Apply,
    /// `daneel client reload` (R, after an Apply of reload or restart keys).
    Reload,
    /// Put this in a tmux buffer (y, copy as Nix).
    Copy(String),
    /// e: write the Keys section to a file that is not there yet (board 38).
    Export(PathBuf),
    /// P: read a file; what it says of the keys becomes pending changes (board 38).
    Import(PathBuf),
    /// D on a host row: run the doctor for that host (a blocking call, so the loop draws "doctor of …" first).
    Doctor(String),
    Leave,
}

/// Board 40's add-host flow: 1 name, 2 ssh, 3 deliver, then (after ⏎) 4 doctor, which waits for A.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adding {
    pub step: usize,
    pub name: String,
    pub ssh: String,
    /// Index into the enum words of `hosts.<name>.deliver`.
    pub deliver: usize,
    /// The ssh line is still the name it was prefilled with: the first typed character replaces it, any other key keeps it.
    pub fresh: bool,
    /// The highlighted ssh offer; `usize::MAX`: none yet (the line holds the name, or what was typed).
    pub offer: usize,
}

/// The last doctor run of a host: the report's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doctored {
    /// Which run: a report of an older one (esc, then D again) is not this one's.
    pub run: u64,
    pub host: String,
    pub text: String,
    /// False while the run is on its thread: nothing to show but the footer's "doctor of …".
    pub done: bool,
}

/// `N checks · K ok · P need a person · O optional` (board 40), counted from a doctor report: an `ok` line is ok, a `FAIL` one needs a person,
/// a `warn` one is optional.
pub fn doctor_summary(text: &str) -> String {
    let (mut ok, mut need, mut optional) = (0u64, 0u64, 0u64);
    for l in text.lines() {
        if l.starts_with("ok ") {
            ok += 1;
        } else if l.starts_with("FAIL ") {
            need += 1;
        } else if l.starts_with("warn ") {
            optional += 1;
        }
    }
    let all = ok + need + optional;
    format!(
        "{} · {} · {} · {}",
        t::DOCTOR_CHECKS.fill(all, &[&all]),
        t::DOCTOR_OK.fill(&[&ok]),
        t::DOCTOR_NEED.fill(need, &[&need]),
        t::DOCTOR_OPTIONAL.fill(optional, &[&optional])
    )
}

/// Board 38: a key being captured for one `panel.keys.*` field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    pub field: String,
    /// Keys already taken with Tab.
    pub got: Vec<String>,
    /// The key just pressed, waiting for ⏎, Tab, ⌫ or esc; `None`: the next key is the one.
    pub last: Option<String>,
    /// Where the change goes when it is not the field's own scope (its file is locked: local.toml).
    pub scope: Option<Scope>,
}

/// What the text-edit line is asking a file name for (board 38); `None` there: a field's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    Export,
    Import,
}

/// What the token table says of a token that has a value of its own, or a change pending.
#[derive(Clone, Debug, Default)]
pub struct OwnToken {
    pub value: Option<String>,
    pub pending: bool,
    pub wrong: bool,
    pub file: String,
}

const KEYS_PREFIX: &str = "panel.keys.";
/// `keys.prefix.*`: one key each, or none, bound in tmux at once by `daneel keys apply` (no reload of the service).
pub(crate) const PREFIX_KEYS: &str = "keys.prefix.";
const HOSTS_PREFIX: &str = "hosts.";
pub(crate) const TOKEN_PREFIX: &str = "theme.tokens.";
/// The keys every host shares, in board 40's order.
const EVERY_HOST: [&str; 4] = [
    "poll.interval_ms",
    "ssh.identity",
    "poll.timeout_ms",
    "ssh.config",
];
/// The hosts table's cells the cursor visits: `hosts.<h>.<this>`.
pub const CELLS: [&str; 4] = ["alias", "enabled", "ssh", "deliver"];

/// What another panel key becomes when its key is taken: the key, its keys, and the scope the change goes to.
type Others = (String, String, Option<Scope>);

/// A terminal key as keymap names it.
fn key_name(k: Key) -> String {
    match k {
        Key::Char(' ') => "Space".to_owned(),
        Key::Char(c) => c.to_string(),
        Key::Ctrl(c) => format!("C-{c}"),
        Key::Enter => "Enter".to_owned(),
        Key::Tab => "Tab".to_owned(),
        Key::BackTab => "BackTab".to_owned(),
        Key::Backspace => "Backspace".to_owned(),
        Key::Esc => "Esc".to_owned(),
        Key::Up => "Up".to_owned(),
        Key::Down => "Down".to_owned(),
        Key::Left => "Left".to_owned(),
        Key::Right => "Right".to_owned(),
        Key::Home => "Home".to_owned(),
        Key::End => "End".to_owned(),
        Key::PageUp => "PageUp".to_owned(),
        Key::PageDown => "PageDown".to_owned(),
    }
}

/// The text of keys: one is bare, several a TOML list. A lone `[` is a list too: bare, `edit::typed` would read it as the start of one.
fn keys_text(keys: &[String]) -> String {
    if let [one] = keys
        && !one.starts_with('[')
    {
        return one.clone();
    }
    let items: Vec<String> = keys
        .iter()
        .map(|k| daneel_core::config::edit::toml_str(k))
        .collect();
    format!("[{}]", items.join(", "))
}

pub struct Settings {
    pub fields: Vec<Field>,
    pub section: Section,
    /// The row among what is shown.
    /// The rows are the hosts table's, then the section's fields, then the token table's.
    cur: Cursor<Row>,
    pub pending: Vec<Pending>,
    /// The text being typed into the current field (⏎ edit).
    pub edit: Option<String>,
    /// `edit` is a file name for e or P, not a value.
    pub prompt: Option<Prompt>,
    /// K: the keys check block is shown in the notes.
    pub keys_check: bool,
    /// Where the edit being typed goes when its field's file is locked (local.toml).
    edit_scope: Option<Scope>,
    /// ⏎ on a `panel.keys.*` or `keys.prefix.*` row: the next key is the new one (board 38).
    pub capture: Option<Capture>,
    /// tmux's prefix table and what `daneel keys apply` keeps there, for the clash lines of a captured prefix key; `None`: tmux did not answer.
    pub tmux: Option<daneel_client::prefix_keys::Server>,
    /// `/`: the search; while there is one, every section's keys that match are shown.
    pub search: Option<String>,
    /// The search is being typed: letters go to it. ⏎ or ↓ ends the typing and keeps it, so the keys act on what it found.
    pub typing: bool,
    /// Scopes whose file is not written here, and why (edit::writable).
    pub locked: Vec<(Scope, String)>,
    /// The shared layer's file: config.json, which Home Manager links, or config.toml (`shared_file`).
    pub shared: &'static str,
    /// A line for the footer: what was done, or what waits.
    pub said: Option<String>,
    /// The last `daneel terminal check`, as doctor says it; read once when the popup opens, drawn under General's head.
    pub shift_click: String,
    /// Keys applied that need the service to read again (R).
    pub reload: Vec<String>,
    /// This machine's name (self.name), for the header and the layers; empty when there is none.
    pub me: String,
    /// The hosts table's cursor: an index of `CELLS`.
    pub cell: usize,
    /// The hosts in the files' order (`Layers::host_order`); `explain` sorts by key.
    pub order: Vec<String>,
    /// How many files ssh's Include names were not read for the offers.
    pub offers_unread: usize,
    /// `+` on the hosts table: the add flow.
    pub adding: Option<Adding>,
    /// ssh names of ~/.ssh/config that may become hosts (the caller leaves out the hosts it knows).
    pub offers: Vec<String>,
    /// D: the report shown under the table.
    pub doctor: Option<Doctored>,
    doctor_runs: u64,
    /// `scan_hosts`, kept: every key event and frame asks for it many times. Recomputed by `rehost` wherever fields, pending changes or the
    /// order change (new, key, paste, import, applied, set_order); `hosts` checks it in debug builds.
    host_list: Vec<String>,
    /// esc with changes pending asks once.
    leaving: bool,
    /// Left, and still here for the service's reload: no key but esc and C-c does anything.
    pub(crate) closing: bool,
}

/// What the cursor is on, whatever its row becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    Host(String),
    /// A field or a token by its key, and how far below the hosts it is.
    Below(String, usize),
}

impl Settings {
    /// From what `config explain` says of every key. A key with `<name>` in it is a host's that is not set anywhere: the hosts table adds those
    /// (D6d), not a row of its own.
    pub fn new(explained: Vec<Explained>, locked: Vec<(Scope, String)>, section: Section) -> Self {
        let mut fields: Vec<Field> = explained
            .into_iter()
            .filter(|e| !e.key.contains('<'))
            .map(Field::of)
            .collect();
        // the registry's order inside a section, which is the catalogue's; by name: ALL is a const, so its entries need not be at one address
        // (ptr::eq found none, measured)
        // a host's keys all rank alike and sort by nothing else: the stable sort keeps the file's order, which is the table's
        fields.sort_by_cached_key(|f| {
            let rank = f
                .spec
                .and_then(|k| keys::ALL.iter().position(|r| r.name == k.name))
                .unwrap_or(usize::MAX);
            if f.key.starts_with(HOSTS_PREFIX) {
                let first = keys::ALL
                    .iter()
                    .position(|r| r.name.starts_with(HOSTS_PREFIX))
                    .unwrap_or(0);
                return (Section::of(&f.key) as usize, first, String::new());
            }
            (Section::of(&f.key) as usize, rank, f.key.clone())
        });
        let mut s = Settings {
            fields,
            section,
            cur: Cursor::default(),
            pending: Vec::new(),
            edit: None,
            prompt: None,
            keys_check: false,
            edit_scope: None,
            capture: None,
            tmux: None,
            search: None,
            typing: false,
            locked,
            shared: "config.toml",
            said: None,
            shift_click: String::new(),
            reload: Vec::new(),
            me: String::new(),
            cell: 0,
            order: Vec::new(),
            offers_unread: 0,
            adding: None,
            offers: Vec::new(),
            doctor: None,
            doctor_runs: 0,
            host_list: Vec::new(),
            leaving: false,
            closing: false,
        };
        s.rehost();
        s
    }

    /// Whether the hosts table is drawn: the Hosts section, not searching.
    pub fn table(&self) -> bool {
        self.section == Section::Hosts && self.search.is_none()
    }

    /// Whether the token table (board 39) is drawn under the Theme fields: the Theme section, not searching.
    pub fn theme_table(&self) -> bool {
        self.section == Section::Theme && self.search.is_none()
    }

    /// The token the cursor is on, when it is on the table: the table's rows come after the section's fields.
    pub fn token_at(&self) -> Option<&'static str> {
        if !self.theme_table() {
            return None;
        }
        let n = self.shown().len();
        daneel_core::theme::TOKENS
            .get(self.cur.at().checked_sub(n)?)
            .copied()
    }

    /// `theme.name` as it would be with the pending changes.
    pub fn theme_name(&self) -> String {
        let now = self
            .fields
            .iter()
            .find(|f| f.key == "theme.name")
            .map_or_else(String::new, |f| self.now(f));
        if now == "light" {
            now
        } else {
            "dark".to_owned()
        }
    }

    /// Every token's own value, pending included, in one pass over the fields and the pending changes.
    pub fn own_tokens(&self) -> [Option<OwnToken>; daneel_core::theme::TOKENS.len()] {
        let mut out: [Option<OwnToken>; daneel_core::theme::TOKENS.len()] =
            [const { None }; daneel_core::theme::TOKENS.len()];
        let at = |key: &str| {
            let t = key.strip_prefix(TOKEN_PREFIX)?;
            daneel_core::theme::TOKENS.iter().position(|x| *x == t)
        };
        for f in &self.fields {
            if let (Some(i), Some(v)) = (at(&f.key), &f.value) {
                out[i] = Some(OwnToken {
                    value: Some(v.clone()),
                    pending: false,
                    wrong: false,
                    file: f.source(),
                });
            }
        }
        for p in &self.pending {
            if let Some(i) = at(&p.key) {
                out[i] = Some(OwnToken {
                    value: p.to.clone(),
                    pending: true,
                    wrong: p.wrong.is_some(),
                    file: t::PENDING.get().to_owned(),
                });
            }
        }
        out
    }

    /// The value a token has of its own, pending included; `None`: the preset's.
    pub fn token_own(&self, token: &str) -> Option<String> {
        let key = format!("{TOKEN_PREFIX}{token}");
        match self.pending_of(&key) {
            Some(p) => p.to.clone(),
            None => self
                .fields
                .iter()
                .find(|f| f.key == key)
                .and_then(|f| f.value.clone()),
        }
    }

    /// The preset `theme.name` says, with every own token (pending included) that is a colour.
    pub fn theme_now(&self) -> daneel_core::theme::Theme {
        use daneel_core::theme;
        let mut t = if self.theme_name() == "light" {
            theme::LIGHT
        } else {
            theme::DARK
        };
        for token in theme::TOKENS {
            if let Some(c) = self
                .token_own(token)
                .and_then(|v| daneel_core::config::colour(&v))
            {
                t.set(token, c);
            }
        }
        t
    }

    /// The cursor's token as a field: the one there is, or one built from the registry (not set anywhere, scoped as the registry says), added
    /// after the others of the Theme section. `None`, with why in `said`, when it cannot be changed.
    fn token_cell(&mut self) -> Option<Field> {
        let key = format!("{TOKEN_PREFIX}{}", self.token_at()?);
        let at = self.fields.iter().position(|f| f.key == key);
        let f = match at {
            Some(i) => self.fields[i].clone(),
            None => Field::of(Explained {
                default: keys::find(&key).and_then(|k| k.default),
                key,
                value: None,
                from: Vec::new(),
                machine: Vec::new(),
            }),
        };
        if let Some(why) = self.why_not(&f, self.target(&f)) {
            self.said = Some(why);
            return None;
        }
        if at.is_none() {
            let at = self
                .fields
                .iter()
                .rposition(|f| Section::of(&f.key) == Section::Theme)
                .map_or(self.fields.len(), |i| i + 1);
            self.fields.insert(at, f.clone());
        }
        Some(f)
    }

    /// The host a key belongs to: `hosts.h.k` or the leaf `hosts.h` an empty table is; a `<name>` template is none.
    fn host_of(key: &str) -> Option<&str> {
        let rest = key.strip_prefix(HOSTS_PREFIX)?;
        let h = rest.rsplit_once('.').map_or(rest, |(h, _)| h);
        (!h.starts_with('<')).then_some(h)
    }

    /// The hosts in the order of `order` (the files'); the others (those the configuration does not
    /// know yet: pending adds) come last. A `<name>` template is none.
    pub fn hosts(&self) -> Vec<&str> {
        debug_assert!(
            self.host_list
                .iter()
                .map(String::as_str)
                .eq(self.scan_hosts()),
            "the host list is stale: rehost()"
        );
        let mut out: Vec<&str> = self.host_list.iter().map(String::as_str).collect();
        // board 40: this machine's own row is the first
        if let Some(i) = out.iter().position(|h| *h == self.me) {
            out[..=i].rotate_right(1);
        }
        out
    }

    /// The host list again, after fields, pending changes or the order changed.
    pub fn rehost(&mut self) {
        self.host_list = self.scan_hosts().into_iter().map(str::to_owned).collect();
    }

    /// The files' order of the hosts, from `Layers::host_order`.
    pub fn set_order(&mut self, order: Vec<String>) {
        self.order = order;
        self.relist(false);
    }

    pub fn row(&self) -> usize {
        self.cur.at()
    }

    /// To that row, if there is one.
    pub fn go(&mut self, row: usize) {
        let row = row.min(self.rows().saturating_sub(1));
        let on = self.row_id(row);
        self.cur.choose(row, on);
    }

    /// In another list: a section, a search, its end. Nothing slid there.
    fn start_at(&mut self, row: usize) {
        self.cur = Cursor::default();
        self.go(row);
    }

    /// R6, for the random sequence: the cursor's item is the one at its row.
    #[cfg(test)]
    pub(crate) fn cursor_holds(&self) -> bool {
        let on = self.cur.on();
        self.rows() == 0 || on.is_none() || self.row_id(self.row()).as_ref() == on
    }

    #[cfg(test)]
    pub(crate) fn cursor(&self) -> &Cursor<Row> {
        &self.cur
    }

    /// None: there is no such row, as in a search that finds nothing.
    fn row_id(&self, row: usize) -> Option<Row> {
        let hosts = self.host_rows();
        if row < hosts {
            return Some(Row::Host(self.hosts()[row].to_owned()));
        }
        let below = row - hosts;
        let shown = self.shown();
        let key = match shown.get(below) {
            Some(&i) => Some(self.fields[i].key.clone()),
            None if self.theme_table() => daneel_core::theme::TOKENS
                .get(below - shown.len())
                .map(|t| format!("{TOKEN_PREFIX}{t}")),
            None => None,
        };
        Some(Row::Below(key?, below))
    }

    /// The row of a field that is listed or of a token on the table.
    fn row_of(&self, key: &str) -> Option<usize> {
        let shown = self.shown();
        let field = shown.iter().position(|&i| self.fields[i].key == key);
        let token = || {
            let t = key
                .strip_prefix(TOKEN_PREFIX)
                .filter(|_| self.theme_table())?;
            let i = daneel_core::theme::TOKENS.iter().position(|x| *x == t)?;
            Some(shown.len() + i)
        };
        Some(self.host_rows() + field.or_else(token)?)
    }

    /// After the hosts, the fields or their order changed: the cursor follows its host or its key (a search lists the hosts' fields too), else
    /// it stays as far below the hosts as it was (F0). `own`: a key of one's own did it, which is no slide.
    fn relist(&mut self, own: bool) {
        self.rehost();
        let slid = self.cur.slid();
        let (hosts, rows) = (self.host_rows(), self.rows());
        let below = match self.cur.on() {
            Some(Row::Below(_, b)) => Some(*b),
            _ => None,
        };
        let mut cur = std::mem::take(&mut self.cur);
        cur.follow(
            |on| match on {
                Row::Host(h) if self.table() => self.hosts().iter().position(|x| x == h),
                Row::Below(k, _) => self.row_of(k),
                Row::Host(_) => None,
            },
            |at| {
                let last = rows.checked_sub(1)?;
                Some(below.map_or(at, |b| hosts + b).min(last))
            },
            |i| self.row_id(i),
        );
        self.cur = cur;
        // how far below the hosts it is now
        self.go(self.row());
        if own && !slid {
            self.cur.meant();
        }
    }

    fn scan_hosts(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        // a cell built for a host that is only pending has no file behind it
        for f in self.fields.iter().filter(|f| !f.from.is_empty()) {
            if let Some(h) = Self::host_of(&f.key)
                && !out.contains(&h)
            {
                out.push(h);
            }
        }
        for p in &self.pending {
            if let Some(h) = Self::host_of(&p.key)
                && !out.contains(&h)
            {
                out.push(h);
            }
        }
        // stable: hosts of equal rank keep the key order, pending ones last
        out.sort_by_cached_key(|h| self.order.iter().position(|o| o == h).unwrap_or(usize::MAX));
        out
    }

    /// Whether a file sets a key of this host (a host that only the pending changes or a synthesized cell know is not filed).
    pub fn filed(&self, host: &str) -> bool {
        self.fields
            .iter()
            .any(|f| !f.from.is_empty() && Self::host_of(&f.key) == Some(host))
    }

    /// The one scope every key set for a host comes from: `Ok(None)` when no file sets any (a host being added). Refused, with why, when
    /// the host is set in several files or in config.d, which nothing here writes.
    fn host_home(&self, h: &str) -> Result<Option<Scope>, String> {
        let mut layer: Option<Layer> = None;
        for f in self
            .fields
            .iter()
            .filter(|f| Self::host_of(&f.key) == Some(h))
        {
            for (i, src) in f.from.iter().enumerate() {
                let l = layer_of(src, f.machine.get(i) == Some(&true));
                if layer.is_some_and(|x| x != l) {
                    return Err(t::HOST_IN_MANY_FILES.fill(&[&h]).to_string());
                }
                layer = Some(l);
            }
        }
        match layer {
            None => Ok(None),
            Some(Layer::Local) => Ok(Some(Scope::Local)),
            Some(Layer::Machine) => Ok(Some(Scope::Machine)),
            Some(Layer::Config) => Ok(Some(Scope::Shared)),
            Some(Layer::Part | Layer::PartMachine) => {
                Err(t::HOST_IN_CONFIG_D.fill(&[&h]).to_string())
            }
        }
    }

    /// The one scope a filed host lives in; `None` when no file sets it, or several do.
    pub(crate) fn host_scope(&self, h: &str) -> Option<Scope> {
        self.host_home(h).ok().flatten()
    }

    /// Hosts being added: the pending ones, in the table's order.
    pub fn being_added(&self) -> usize {
        self.hosts().iter().filter(|h| !self.filed(h)).count()
            + usize::from(self.adding.as_ref().is_some_and(|a| a.step < 4))
    }

    /// Whether the host's whole table is pending removal.
    pub fn removing(&self, host: &str) -> bool {
        self.pending
            .iter()
            .any(|p| p.to.is_none() && p.key.strip_prefix(HOSTS_PREFIX) == Some(host))
    }

    /// How many rows of the table come before the fields.
    fn host_rows(&self) -> usize {
        if self.table() { self.hosts().len() } else { 0 }
    }

    /// The host the cursor is on, when it is on the table.
    pub fn host_at(&self) -> Option<&str> {
        if !self.table() {
            return None;
        }
        self.hosts().get(self.cur.at()).copied()
    }

    /// The key of the cell the cursor is on.
    pub fn cell_key(&self) -> Option<String> {
        Some(format!(
            "{HOSTS_PREFIX}{}.{}",
            self.host_at()?,
            CELLS[self.cell]
        ))
    }

    /// Rows in all: the table's, then the fields'.
    fn rows(&self) -> usize {
        self.host_rows()
            + self.shown().len()
            + if self.theme_table() {
                daneel_core::theme::TOKENS.len()
            } else {
                0
            }
    }

    /// The fields the table shows: the section's, or every match of the search. The hosts table has the hosts' keys.
    pub fn shown(&self) -> Vec<usize> {
        match &self.search {
            Some(q) if !q.is_empty() => {
                let q = q.to_lowercase();
                (0..self.fields.len())
                    .filter(|&i| {
                        let f = &self.fields[i];
                        f.key.contains(&q)
                            || f.spec.is_some_and(|k| {
                                k.doc.get().to_lowercase().contains(&q)
                                    || k.doc.en.to_lowercase().contains(&q)
                            })
                    })
                    .collect()
            }
            _ => {
                let table = self.table();
                let tokens = self.theme_table();
                let mut out: Vec<usize> = (0..self.fields.len())
                    .filter(|&i| {
                        let k = &self.fields[i].key;
                        Section::of(k) == self.section
                            && !(table && k.starts_with(HOSTS_PREFIX))
                            && !(tokens && k.starts_with(TOKEN_PREFIX))
                    })
                    .collect();
                if table {
                    // board 40's order of the keys every host shares; the others keep the registry's
                    out.sort_by_key(|&i| {
                        EVERY_HOST
                            .iter()
                            .position(|k| *k == self.fields[i].key)
                            .unwrap_or(EVERY_HOST.len())
                    });
                }
                out
            }
        }
    }

    /// The field the row is on; on a host row, the cell's, when it has one.
    pub fn current(&self) -> Option<&Field> {
        let h = self.host_rows();
        if self.cur.at() < h {
            let key = self.cell_key()?;
            return self.fields.iter().find(|f| f.key == key);
        }
        let shown = self.shown();
        match shown.get(self.cur.at() - h) {
            Some(&i) => Some(&self.fields[i]),
            None => {
                let key = format!("{TOKEN_PREFIX}{}", self.token_at()?);
                self.fields.iter().find(|f| f.key == key)
            }
        }
    }

    /// Whether the cursor is on a cell of this machine's own row that is built in: not its alias, nor its `on` where a file switched it off
    /// (it is off then: nothing polls it), which is to be switched on again there.
    fn own_cell(&self) -> bool {
        self.host_at().is_some_and(|h| h == self.me)
            && match CELLS[self.cell] {
                "alias" => false,
                "enabled" => !self.cell_key().is_some_and(|k| {
                    let set = self.fields.iter().find(|f| f.key == k);
                    set.is_some_and(|f| f.value.as_deref() == Some("false"))
                }),
                _ => true,
            }
    }

    fn own_reason(&self) -> String {
        t::OWN_MACHINE.fill(&[&self.me]).to_string()
    }

    /// The cursor's cell as a field: the one there is, or one built from the registry's `<name>` key (not set anywhere, Shared) and added after
    /// its host's others. `None`, with why in `said`, when it cannot be changed.
    fn host_cell(&mut self) -> Option<Field> {
        let key = self.cell_key()?;
        if self.own_cell() {
            self.said = Some(self.own_reason());
            return None;
        }
        if let Some(h) = self.host_at()
            && self.removing(h)
        {
            self.said = Some(t::MARKED_REMOVAL.fill(&[&h]).to_string());
            return None;
        }
        let at = self.fields.iter().position(|f| f.key == key);
        let f = match at {
            Some(i) => self.fields[i].clone(),
            None => {
                // a cell the host's file does not have yet goes where the host lives, not to the registry's Shared
                let home = match self.host_home(self.host_at()?) {
                    Ok(h) => h,
                    Err(why) => {
                        self.said = Some(why);
                        return None;
                    }
                };
                let mut f = Field::of(Explained {
                    default: keys::find(&key).and_then(|k| k.default),
                    key: key.clone(),
                    value: None,
                    from: Vec::new(),
                    machine: Vec::new(),
                });
                f.scope = home.unwrap_or(Scope::Shared);
                f
            }
        };
        if let Some(why) = self.why_not(&f, self.target(&f)) {
            self.said = Some(why);
            return None;
        }
        if at.is_none() {
            let own = format!("{HOSTS_PREFIX}{}.", self.host_at()?);
            let at = self
                .fields
                .iter()
                .rposition(|f| f.key.starts_with(&own))
                .map_or(self.fields.len(), |i| i + 1);
            self.fields.insert(at, f.clone());
        }
        Some(f)
    }

    /// How many fields a section has, and how many of them are pending (the left column).
    pub fn counts(&self, s: Section) -> (usize, usize) {
        let n = self
            .fields
            .iter()
            .filter(|f| Section::of(&f.key) == s)
            .count();
        // board 39: the rail counts the tokens too (Theme 24), the registry's own fields or not
        let n = if s == Section::Theme {
            self.fields
                .iter()
                .filter(|f| Section::of(&f.key) == s && !f.key.starts_with(TOKEN_PREFIX))
                .count()
                + daneel_core::theme::TOKENS.len()
        } else {
            n
        };
        let p = self
            .pending
            .iter()
            .filter(|p| Section::of(&p.key) == s)
            .count();
        (n, p)
    }

    pub fn pending_of(&self, key: &str) -> Option<&Pending> {
        self.pending.iter().find(|p| p.key == key)
    }

    /// Why a scope's file is not written here, if it is not.
    pub fn locked(&self, s: Scope) -> Option<&str> {
        self.locked
            .iter()
            .find(|(x, _)| *x == s)
            .map(|(_, why)| why.as_str())
    }

    pub fn wrong(&self) -> usize {
        self.pending.iter().filter(|p| p.wrong.is_some()).count()
    }

    /// Where the current field's next change goes: its pending one's scope, else its own (audit D6a 2).
    fn target(&self, f: &Field) -> Scope {
        self.pending_of(&f.key).map_or(f.scope, |p| p.scope)
    }

    /// What the current field's value is now, pending included.
    fn now(&self, f: &Field) -> String {
        self.pending_of(&f.key)
            .and_then(|p| p.to.clone())
            .unwrap_or_else(|| f.typed())
    }

    /// Why the current field cannot be changed where its change would go, if it cannot.
    fn why_not(&self, f: &Field, scope: Scope) -> Option<String> {
        if f.spec.is_none() {
            return Some(t::NOT_A_KEY.fill(&[&f.key]).to_string());
        }
        if let Some(why) = self.locked(scope) {
            return Some(t::READ_ONLY_HERE_WHY.fill(&[&f.key, &why]).to_string());
        }
        if scope != Scope::Local && self.pending_of(&f.key).is_none() {
            return f.hidden();
        }
        None
    }

    /// Pasted, not typed (audit D6a 5): into the value or the search being typed, up to the first line's end; never a command.
    pub fn paste(&mut self, text: &str) {
        self.paste_in(text);
        self.relist(true);
    }

    fn paste_in(&mut self, text: &str) {
        let line: String = text.chars().take_while(|c| !c.is_control()).collect();
        if let Some(a) = self.adding.as_mut().filter(|a| a.step < 4) {
            match a.step {
                1 => a.name.push_str(&line),
                2 => {
                    if std::mem::take(&mut a.fresh) && line.chars().any(|c| !c.is_whitespace()) {
                        a.ssh.clear();
                    }
                    a.ssh.extend(line.chars().filter(|c| !c.is_whitespace()));
                    a.offer = usize::MAX;
                }
                _ => {}
            }
        } else if let Some(t) = &mut self.edit {
            t.push_str(&line);
        } else if let (Some(q), true) = (&mut self.search, self.typing) {
            q.push_str(&line);
            self.start_at(0);
        }
    }

    /// The keys of a `panel.keys.*` field now, pending included; `None`: it has no value (the preset's keys stand).
    fn own_keys(&self, f: &Field) -> Option<Vec<String>> {
        let text = match self.pending_of(&f.key) {
            Some(p) => p.to.clone(),
            None => f.value.clone(),
        };
        text.map(|t| key_list(&t))
    }

    /// The preset in effect, pending included.
    pub fn preset_name(&self) -> String {
        let f = self.fields.iter().find(|f| f.key == "panel.preset");
        let name = f.and_then(|f| match self.pending_of(&f.key) {
            Some(p) => p.to.clone(),
            None => f.value.clone(),
        });
        name.filter(|n| Keymap::preset(n).is_some())
            .unwrap_or_else(|| "default".to_owned())
    }

    /// The prefix keys, pending included. A text that is no key counts as unset here: Apply's check says what is wrong with it.
    pub fn prefix_keys(&self) -> PrefixKeys {
        let mut given: [Option<Option<String>>; 5] = Default::default();
        for f in &self.fields {
            let Some(name) = f.key.strip_prefix("keys.prefix.") else {
                continue;
            };
            let text = match self.pending_of(&f.key) {
                Some(p) => p.to.as_deref(),
                None => f.value.as_deref(),
            };
            if let (Some(i), Some(t)) = (keymap::PREFIX.iter().position(|p| p.0 == name), text) {
                given[i] = match t {
                    "none" => Some(None),
                    t => keymap::tmux_key(t).ok().map(Some),
                };
            }
        }
        PrefixKeys::new(given)
    }

    /// How many `panel.keys.*` have a value of their own, pending included.
    pub fn own_key_count(&self) -> usize {
        self.fields
            .iter()
            .filter(|f| f.key.starts_with(KEYS_PREFIX) && self.own_keys(f).is_some())
            .count()
    }

    /// The keymap in effect: the preset, then each own value, pending included (what the panel would load).
    pub fn keymap(&self) -> Keymap {
        let mut km = Keymap::preset(&self.preset_name()).unwrap_or_else(|| {
            Keymap::preset("default").unwrap_or_else(|| unreachable!("default is a preset"))
        });
        for f in &self.fields {
            if let (Some(name), Some(keys)) = (f.key.strip_prefix(KEYS_PREFIX), self.own_keys(f)) {
                km.set(name, keys);
            }
        }
        km
    }

    /// What the captured key would do, and the first action it would leave with no key. `None`: nothing is captured yet.
    pub fn claim(&self) -> Option<(Claim, Option<&'static str>)> {
        let c = self.capture.as_ref()?;
        let k = c.last.as_deref()?;
        let name = c.field.strip_prefix(KEYS_PREFIX)?;
        let mut km = self.keymap();
        if !c.got.is_empty() {
            km.set(name, c.got.clone());
        }
        Some((km.claim(name, k), self.left_keyless().first().copied()))
    }

    /// Every action that had keys and would have none once the capture (the keys kept with tab and the one waiting) is taken (re-review D6b 1).
    pub fn left_keyless(&self) -> Vec<&'static str> {
        let Some(c) = self.capture.as_ref() else {
            return Vec::new();
        };
        let (Some(k), Some(name)) = (c.last.as_deref(), c.field.strip_prefix(KEYS_PREFIX)) else {
            return Vec::new();
        };
        let before = self.keymap();
        let mut after = before.clone();
        let mut mine = c.got.clone();
        mine.push(k.to_owned());
        after.set(name, mine);
        let had = |n: &str| before.all().any(|(m, keys)| m == n && !keys.is_empty());
        after.keyless().filter(|n| *n != name && had(n)).collect()
    }

    /// The action of `keymap::PREFIX` that a `keys.prefix.*` field is of.
    fn prefix_index(field: &str) -> Option<usize> {
        let name = field.strip_prefix(PREFIX_KEYS)?;
        keymap::PREFIX.iter().position(|p| p.0 == name)
    }

    /// What the captured prefix key would do: unfit, already this action's, taken from another (which is then left with none), or free; and
    /// the key as tmux writes it. `None`: no prefix key is captured yet.
    pub fn prefix_claim(&self) -> Option<(Claim, Option<String>)> {
        let c = self.capture.as_ref()?;
        let i = Self::prefix_index(&c.field)?;
        let k = c.last.as_deref()?;
        let word = match keymap::tmux_key(k) {
            Ok(w) => w,
            Err(why) => return Some((Claim::Unfit(why), None)),
        };
        let now = self.prefix_keys();
        let claim = match now.all().position(|(_, key)| key == Some(word.as_str())) {
            None => Claim::Free,
            Some(j) if j == i => Claim::Already,
            Some(j) => Claim::Takes(keymap::PREFIX[j].0),
        };
        Some((claim, Some(word)))
    }

    /// The clash check's lines of the captured prefix key: what it would hide in tmux, before anything is written.
    pub fn prefix_clashes(&self) -> Vec<String> {
        let (Some(c), Some(p)) = (self.capture.as_ref(), self.tmux.as_ref()) else {
            return Vec::new();
        };
        match (Self::prefix_index(&c.field), self.prefix_claim()) {
            (Some(i), Some((_, Some(word)))) => daneel_client::prefix_keys::shadows(p, i, &word),
            _ => Vec::new(),
        }
    }

    /// A capture of a prefix key: one key, no list. ⏎ takes it (and takes it from the action that has it as its own: that one gets none), ⌫
    /// is none, esc and C-c leave everything as it was.
    fn capturing_prefix(&mut self, k: Key) -> Option<Ask> {
        let c = self.capture.as_mut()?;
        let Some(last) = c.last.clone() else {
            if k == Key::Ctrl('c') {
                self.capture = None;
            } else {
                c.last = Some(key_name(k));
            }
            return None;
        };
        match k {
            Key::Enter => {
                let (claim, _) = self.prefix_claim()?;
                let Capture { field, scope, .. } = self.capture.clone()?;
                if let Claim::Unfit(why) = claim {
                    let kept = self.prefix_shown(&field);
                    let name = field.strip_prefix(PREFIX_KEYS).unwrap_or(&field);
                    self.said = Some(
                        t::CAPTURE_REFUSED
                            .fill(&[&name, &last, &daneel_core::theme::glyph("✗"), &why, &kept])
                            .to_string(),
                    );
                    return None;
                }
                // the other action's own value goes to none (two actions on one key do not load); a default only is taken by itself
                let other = match claim {
                    Claim::Takes(o) => self
                        .fields
                        .iter()
                        .find(|f| f.key.strip_prefix(PREFIX_KEYS) == Some(o))
                        .filter(|f| self.pending_of(&f.key).is_some() || f.value.is_some())
                        .map(|f| f.key.clone()),
                    _ => None,
                };
                if let Some(o) = &other
                    && let Some(f) = self.fields.iter().find(|f| f.key == *o)
                    && let Some(why) = self.why_not(f, scope.unwrap_or_else(|| self.target(f)))
                {
                    let kept = self.prefix_shown(&field);
                    let name = field.strip_prefix(PREFIX_KEYS).unwrap_or(&field);
                    self.said = Some(
                        t::CAPTURE_REFUSED
                            .fill(&[&name, &last, &daneel_core::theme::glyph("✗"), &why, &kept])
                            .to_string(),
                    );
                    return None;
                }
                self.capture = None;
                let mut ask = self.change_key(&field, Some(last), scope);
                if let Some(o) = other {
                    let into = scope.filter(|_| {
                        self.fields
                            .iter()
                            .find(|f| f.key == o)
                            .is_some_and(|f| self.locked(self.target(f)).is_some())
                    });
                    ask = self.change_key(&o, Some("none".to_owned()), into).or(ask);
                }
                ask
            }
            Key::Backspace => {
                let Capture { field, scope, .. } = self.capture.take()?;
                self.change_key(&field, Some("none".to_owned()), scope)
            }
            Key::Esc | Key::Ctrl('c') => {
                self.capture = None;
                None
            }
            _ => None,
        }
    }

    /// A prefix key's value as it would be after Apply, as the capture's refusal names what is kept.
    fn prefix_shown(&self, field: &str) -> String {
        let i = Self::prefix_index(field).unwrap_or(0);
        self.prefix_keys()
            .all()
            .nth(i)
            .and_then(|(_, k)| k.map(str::to_owned))
            .unwrap_or_else(|| t::NONE.get().to_owned())
    }

    fn capturing(&mut self, k: Key) -> Option<Ask> {
        if self
            .capture
            .as_ref()
            .is_some_and(|c| c.field.starts_with(PREFIX_KEYS))
        {
            return self.capturing_prefix(k);
        }
        let c = self.capture.as_mut()?;
        let Some(last) = c.last.clone() else {
            if k == Key::Ctrl('c') {
                self.capture = None;
            } else {
                c.last = Some(key_name(k));
            }
            return None;
        };
        match k {
            Key::Enter => return self.take(),
            Key::Tab => {
                if let Some((Claim::Unfit(why), _)) = self.claim() {
                    self.said =
                        Some(self.refused(&self.capture.as_ref()?.field.clone(), &last, why));
                    return None;
                }
                if let Some(c) = &mut self.capture {
                    if !c.got.contains(&last) {
                        c.got.push(last);
                    }
                    c.last = None;
                }
            }
            Key::Backspace => {
                let Capture { field, scope, .. } = self.capture.take()?;
                return self.change_key(&field, Some("[]".to_owned()), scope);
            }
            Key::Esc | Key::Ctrl('c') => self.capture = None,
            _ => {}
        }
        None
    }

    /// ⏎ on a captured key: this field gets `got + [it]`, and the field that had it as its own key loses it.
    /// The other panel keys' own values without `given`, for the fields not in `skip`: what each becomes ([] when nothing is left). Refused as a
    /// whole, with why, when one of them cannot be changed: none of the change is made then.
    fn without(
        &self,
        skip: &[&str],
        given: &[String],
        into: Option<Scope>,
    ) -> Result<Vec<Others>, (String, String)> {
        let mut others = Vec::new();
        for f in &self.fields {
            if skip.contains(&f.key.as_str()) || !f.key.starts_with(KEYS_PREFIX) {
                continue;
            }
            let Some(mut had) = self.own_keys(f) else {
                continue;
            };
            let before = had.len();
            had.retain(|x| !given.contains(x));
            if had.len() == before {
                continue;
            }
            // a capture into local.toml (its own file is locked): the other action that has the key in a locked file loses it there too
            let at = self.target(f);
            let scope = into.filter(|_| self.locked(at).is_some());
            if let Some(why) = self.why_not(f, scope.unwrap_or(at)) {
                return Err((f.key.clone(), why));
            }
            others.push((f.key.clone(), keys_text(&had), scope));
        }
        Ok(others)
    }

    /// Board 38's note of a refused capture: what was tried, why not, and what the action keeps.
    fn refused(&self, field: &str, tried: &str, why: &str) -> String {
        let name = field.strip_prefix(KEYS_PREFIX).unwrap_or(field);
        let kept = self
            .keymap()
            .all()
            .find(|(n, _)| *n == name)
            .map(|(_, k)| k.join(" "))
            .filter(|k| !k.is_empty())
            .unwrap_or_else(|| t::NONE.get().to_owned());
        t::CAPTURE_REFUSED
            .fill(&[&name, &tried, &daneel_core::theme::glyph("✗"), &why, &kept])
            .to_string()
    }

    fn take(&mut self) -> Option<Ask> {
        let (claim, _) = self.claim()?;
        let c = self.capture.clone()?;
        let k = c.last.clone()?;
        if let Claim::Unfit(why) = claim {
            self.said = Some(self.refused(&c.field, &k, why));
            return None;
        }
        let mut mine = c.got;
        if !mine.contains(&k) {
            mine.push(k.clone());
        }
        // every key given (those kept with tab too, audit D6b 2) leaves the other actions that have it as their own: two own keys on one key
        // are an error of the configuration. What is left is written, [] when nothing is: an unset would bring the preset's keys back, and
        // fails where the value is in the shared file under a machine-scoped key (audit D6b 1, measured: "not set in config.toml").
        let others = match self.without(&[c.field.as_str()], &mine, c.scope) {
            Ok(o) => o,
            Err((other, _)) => {
                let why = t::ALSO_KEY_OF.fill(&[&k, &other]).to_string();
                self.said = Some(self.refused(&c.field, &k, &why));
                return None;
            }
        };
        self.capture = None;
        let mut ask = self.change_key(&c.field, Some(keys_text(&mine)), c.scope);
        for (key, to, scope) in others {
            ask = self.change_key(&key, Some(to), scope).or(ask);
        }
        ask
    }

    /// ⏎ (or E on a field with no value): a capture for a panel key, else a text edit. Where the field's file is locked and local.toml is not,
    /// the change goes to local.toml.
    fn start(&mut self, over: bool) -> Option<Ask> {
        let f = self.current()?;
        let own = self.target(f);
        let scope = if over || (self.locked(own).is_some() && f.spec.is_some()) {
            Scope::Local
        } else {
            own
        };
        if let Some(why) = self.why_not(f, scope) {
            self.said = Some(match self.locked(own) {
                Some(first) if scope != own => {
                    let why = format!("{first}; {why}");
                    t::READ_ONLY_HERE_WHY.fill(&[&f.key, &why]).to_string()
                }
                _ => why,
            });
            return None;
        }
        let into = (scope != own).then_some(scope);
        if f.key.starts_with(KEYS_PREFIX) || f.key.starts_with(PREFIX_KEYS) {
            self.capture = Some(Capture {
                field: f.key.clone(),
                scope: into,
                ..Capture::default()
            });
        } else {
            self.edit = Some(self.now(f));
            self.edit_scope = into;
        }
        self.said = None;
        None
    }

    /// `change` for the field of that key, selected or not.
    fn change_key(&mut self, key: &str, to: Option<String>, scope: Option<Scope>) -> Option<Ask> {
        let f = self.fields.iter().find(|f| f.key == key)?.clone();
        self.change_field(&f, to, scope)
    }

    pub fn key(&mut self, k: Key) -> Option<Ask> {
        let ask = self.key_in(k);
        self.relist(true);
        ask
    }

    fn key_in(&mut self, k: Key) -> Option<Ask> {
        if k != Key::Esc {
            self.leaving = false;
        }
        if self.capture.is_some() {
            return self.capturing(k);
        }
        if self.adding.as_ref().is_some_and(|a| a.step < 4) {
            return self.adding_key(k);
        }
        if let Some(text) = &mut self.edit {
            match k {
                Key::Char(c) if !c.is_control() => text.push(c),
                Key::Esc => {
                    self.edit = None;
                    self.edit_scope = None;
                    self.prompt = None;
                }
                Key::Enter => {
                    let text = self.edit.take().unwrap_or_default();
                    return match self.prompt.take() {
                        Some(p) => named(p, &text),
                        None => {
                            let scope = self.edit_scope.take();
                            self.change(Some(text), scope)
                        }
                    };
                }
                _ => drop(erase(text, k)),
            }
            return None;
        }
        if self.typing {
            let q = self.search.get_or_insert_with(String::new);
            match k {
                Key::Char(c) if !c.is_control() => q.push(c),
                Key::Enter | Key::Down => self.typing = false,
                Key::Esc => {
                    self.typing = false;
                    self.search = None;
                }
                _ => drop(erase(q, k)),
            }
            self.start_at(0);
            return None;
        }
        let acts = matches!(
            k,
            Key::Enter | Key::Char(' ' | 'u' | 'Z' | 'E' | 'y' | 'I' | 'D' | 'X')
        );
        if acts && self.cur.takes_slid() {
            self.said = Some(crate::model::SLID.to_owned());
            return None;
        }
        match k {
            Key::Tab | Key::BackTab if self.host_at().is_some() => {
                let n = CELLS.len();
                self.cell = if k == Key::Tab {
                    (self.cell + 1) % n
                } else {
                    (self.cell + n - 1) % n
                };
            }
            Key::Up => self.go(self.row().saturating_sub(1)),
            Key::Down => self.go(self.row() + 1),
            Key::Home => self.go(0),
            Key::End => self.go(usize::MAX),
            Key::Left | Key::Right if self.search.is_none() => {
                let i = Section::ALL
                    .iter()
                    .position(|s| *s == self.section)
                    .unwrap_or(0);
                let n = Section::ALL.len();
                let i = if k == Key::Left {
                    (i + n - 1) % n
                } else {
                    (i + 1) % n
                };
                self.section = Section::ALL[i];
                self.start_at(0);
            }
            Key::Char('/') => {
                self.search = Some(String::new());
                self.typing = true;
                self.start_at(0);
            }
            Key::Char('K') => self.keys_check = !self.keys_check,
            Key::Char('+') if self.table() => return self.start_adding(),
            Key::Char('D') if self.host_at().is_some() => {
                let h = self.host_at()?.to_owned();
                if !self.filed(&h) {
                    self.said = Some(t::NOT_WRITTEN_APPLY.fill(&[&h]).to_string());
                    return None;
                }
                if self.doctor.as_ref().is_some_and(|d| !d.done) {
                    self.said = Some(t::DOCTOR_RUNNING.get().to_owned());
                    return None;
                }
                self.said = Some(t::DOCTOR_OF.fill(&[&h]).to_string());
                self.doctor_runs += 1;
                self.doctor = Some(Doctored {
                    run: self.doctor_runs,
                    host: h.clone(),
                    text: String::new(),
                    done: false,
                });
                return Some(Ask::Doctor(h));
            }
            Key::Char('E' | 'Z' | 'y' | 'I') if self.own_cell() => {
                self.said = Some(self.own_reason());
                return None;
            }
            Key::Char('X') if self.host_at().is_some() => return self.remove_host(),
            Key::Char(c @ ('e' | 'P')) if self.section == Section::Keys => {
                self.prompt = Some(if c == 'e' {
                    Prompt::Export
                } else {
                    Prompt::Import
                });
                self.edit = Some(String::new());
                self.said = None;
            }
            Key::Esc if self.keys_check => self.keys_check = false,
            Key::Esc if self.doctor.is_some() => {
                // a run still going is dropped: its result finds nobody to show it
                if self.doctor.take().is_some_and(|d| !d.done) {
                    self.said = None;
                }
            }
            Key::Esc if self.adding.is_some() => return self.cancel_adding(),
            // the search ends where its field is: that field's section, at it
            Key::Esc if self.search.is_some() => {
                let at = self.current().map(|f| f.key.clone());
                self.search = None;
                if let Some(key) = at {
                    self.section = Section::of(&key);
                    // a host's key is a cell of the table now
                    let host = key
                        .strip_prefix(HOSTS_PREFIX)
                        .and_then(|r| r.rsplit_once('.'));
                    let row = match host {
                        Some((h, part)) if self.table() => {
                            if let Some(c) = CELLS.iter().position(|c| *c == part) {
                                self.cell = c;
                            }
                            self.hosts().iter().position(|x| *x == h).unwrap_or(0)
                        }
                        _ => self.row_of(&key).unwrap_or(self.host_rows()),
                    };
                    self.start_at(row);
                } else {
                    self.start_at(0);
                }
            }
            Key::Enter if self.host_at().is_some() => {
                let f = self.host_cell()?;
                if matches!(f.spec.map(|k| k.kind), Some(Kind::Bool | Kind::Enum(_))) {
                    return self.toggle();
                }
                self.edit = Some(self.now(&f));
            }
            Key::Enter if self.token_at().is_some() => {
                let f = self.token_cell()?;
                let token = self.token_at()?;
                let own = self.now(&f);
                // typed over: the colour it has now, to change a digit of
                self.edit = Some(if own.is_empty() {
                    let c = self.theme_now().get(token).unwrap_or(0);
                    format!("#{c:06x}")
                } else {
                    own
                });
            }
            Key::Enter => return self.start(false),
            Key::Char(' ') => return self.toggle(),
            Key::Char('u') if self.host_at().is_some_and(|h| self.removing(h)) => {
                let key = format!("{HOSTS_PREFIX}{}", self.host_at()?);
                self.pending.retain(|p| p.key != key);
                return Some(Ask::Check);
            }
            Key::Char('u') => {
                let key = self.current()?.key.clone();
                self.pending.retain(|p| p.key != key);
                return Some(Ask::Check);
            }
            Key::Char('U') => {
                self.pending.clear();
                self.adding = None;
                self.relist(true);
                self.said = Some(t::EVERY_CHANGE_REVERTED.get().to_owned());
            }
            Key::Char('Z') => {
                let f = self.current()?;
                let scope = self.target(f);
                if f.spec.is_none() {
                    self.said = self.why_not(f, scope);
                    return None;
                }
                // audit D6a 8: only what that layer sets can be taken out of it
                if !f.set_in(scope) {
                    self.said = Some(if f.from.is_empty() {
                        t::DEFAULT_ALREADY.fill(&[&f.key]).to_string()
                    } else {
                        t::NOT_SET_IN
                            .fill(&[&f.key, &scope_file(scope), &f.source()])
                            .to_string()
                    });
                    return None;
                }
                return self.change(None, None);
            }
            Key::Char('E') => {
                let f = self.current()?;
                let to = self.now(f);
                if to.is_empty() && f.value.is_none() {
                    return self.start(true);
                }
                return self.change(Some(to), Some(Scope::Local));
            }
            Key::Char('y') => {
                let f = self.current()?;
                let v = self.now(f);
                if v.is_empty() && f.value.is_none() {
                    let one = daneel_core::theme::keys_text(t::TYPES_ONE.get());
                    self.said = Some(t::NO_VALUE_TO_COPY.fill(&[&f.key, &one]).to_string());
                    return None;
                }
                return Some(Ask::Copy(edit::nix_setting(&f.key, &v)));
            }
            Key::Char('I') => {
                let f = self.current()?;
                self.said = Some(if f.from.is_empty() {
                    t::SET_NOWHERE_DEFAULT.fill(&[&f.key]).to_string()
                } else {
                    format!("{}: {}", f.key, f.from.join(t::OVER.get()))
                });
            }
            Key::Char('A') => {
                if self.pending.is_empty() {
                    self.said = Some(t::NOTHING_TO_APPLY.get().to_owned());
                } else if self.wrong() > 0 {
                    let n = self.wrong();
                    self.said = Some(t::APPLY_WAITS_WRONG.fill(n as u64, &[&n]).to_string());
                } else {
                    return Some(Ask::Apply);
                }
            }
            Key::Char('R') if !self.reload.is_empty() => return Some(Ask::Reload),
            Key::Esc if self.pending.is_empty() || self.leaving => return Some(Ask::Leave),
            Key::Esc => {
                let n = self.pending.len();
                self.leaving = true;
                self.said = Some(t::PENDING_NOT_APPLIED.fill(n as u64, &[&n]).to_string());
            }
            Key::Ctrl('c') => return Some(Ask::Leave),
            _ => {}
        }
        None
    }

    /// The words of `hosts.<name>.deliver`, and the default's.
    fn deliver_words() -> (&'static [&'static str], usize) {
        let spec = keys::find("hosts.x.deliver");
        let words = match spec.map(|k| k.kind) {
            Some(Kind::Enum(w)) => w,
            _ => &[],
        };
        let default = spec
            .and_then(|k| k.default)
            .map(edit::default_text)
            .and_then(|d| words.iter().position(|w| *w == d))
            .unwrap_or(0);
        (words, default)
    }

    /// The word of `hosts.<name>.deliver` at an index of its enum.
    pub fn deliver_word(i: usize) -> &'static str {
        Self::deliver_words().0.get(i).copied().unwrap_or("")
    }

    /// The ssh names to offer: the caller's, minus the hosts there are now (pending ones too) and the names their ssh already connects to.
    pub fn offers_now(&self) -> Vec<&str> {
        let hosts = self.hosts();
        // the ssh each host connects to, once: pending over the file's
        let mut used: Vec<&str> = Vec::with_capacity(hosts.len());
        for h in &hosts {
            let key = format!("{HOSTS_PREFIX}{h}.ssh");
            let ssh = match self.pending.iter().find(|p| p.key == key) {
                Some(p) => p.to.as_deref(),
                None => self
                    .fields
                    .iter()
                    .find(|f| f.key == key)
                    .and_then(|f| f.value.as_deref()),
            };
            used.extend(ssh);
        }
        self.offers
            .iter()
            .map(String::as_str)
            .filter(|o| !hosts.contains(o) && !used.contains(o))
            .collect()
    }

    /// Why a name cannot be a new host, if it cannot.
    fn name_problem(&self, name: &str) -> Option<String> {
        if name.is_empty() {
            return Some(t::HOST_NEEDS_NAME.get().to_owned());
        }
        if name.starts_with('<') {
            return Some(t::NAME_STARTS_LT.get().to_owned());
        }
        if name.chars().count() > 32 {
            return Some(t::NAME_32_CHARS.get().to_owned());
        }
        // the configuration's own rule (a name becomes a tmux session's, a file's): nothing taken here is refused at Check
        if !daneel_core::config::valid_name(name) {
            return Some(t::NAME_RULE.get().to_owned());
        }
        if self.hosts().contains(&name) {
            return Some(t::HOST_ALREADY.fill(&[&name]).to_string());
        }
        None
    }

    /// `+`: step 1. A key of the hosts' shared file, so a read-only one refuses here, not after the typing.
    fn start_adding(&mut self) -> Option<Ask> {
        if let Some(why) = self.locked(Scope::Shared) {
            // where a host goes instead, for whoever has this popup before them: no option of the command line, and E is for a value
            self.said = Some(if why.contains("Home Manager") {
                t::HM_WRITES.fill(&[&self.shared]).to_string()
            } else {
                t::HOSTS_GO_INTO.fill(&[&self.shared]).to_string()
            });
            return None;
        }
        let (_, default) = Self::deliver_words();
        self.adding = Some(Adding {
            step: 1,
            name: String::new(),
            ssh: String::new(),
            deliver: default,
            fresh: false,
            offer: usize::MAX,
        });
        self.said = None;
        None
    }

    /// Esc: the flow ends, and what it made pending goes with it.
    fn cancel_adding(&mut self) -> Option<Ask> {
        let a = self.adding.take()?;
        let own = format!("{HOSTS_PREFIX}{}.", a.name);
        if a.step == 4 {
            self.pending.retain(|p| !p.key.starts_with(&own));
        }
        self.said = Some(t::ADDING_CANCELLED.fill(&[&a.name]).to_string());
        self.relist(true);
        Some(Ask::Check)
    }

    fn pushed(&mut self, key: String, to: String) {
        let was = keys::find(&key).map_or_else(String::new, |k| {
            k.default.map_or_else(
                || k.unset.map_or("", |u| u.get()).to_owned(),
                edit::default_text,
            )
        });
        self.pending.push(Pending {
            key,
            to: Some(to),
            was,
            scope: Scope::Shared,
            wrong: None,
        });
    }

    /// The doctor's report arrived: shown unless esc dropped the run meanwhile.
    pub fn doctored(&mut self, run: u64, text: String) {
        if let Some(d) = self.doctor.as_mut().filter(|d| !d.done && d.run == run) {
            d.text = text;
            d.done = true;
            self.said = None;
        }
    }

    /// The keys of steps 1 to 3.
    fn adding_key(&mut self, k: Key) -> Option<Ask> {
        let mut a = self.adding.take()?;
        let (words, default) = Self::deliver_words();
        let n = self.offers_now().len();
        if !matches!(k, Key::Char(_)) {
            a.fresh = false;
        }
        match (a.step, k) {
            (_, Key::Esc | Key::Ctrl('c')) => {
                self.adding = Some(a);
                return self.cancel_adding();
            }
            (1, Key::Char(c)) if !c.is_control() => a.name.push(c),
            (1, k) if erase(&mut a.name, k) => {}
            (1, Key::Enter) => match self.name_problem(&a.name) {
                Some(why) => self.said = Some(why),
                None => {
                    self.said = None;
                    a.ssh = a.name.clone();
                    a.fresh = true;
                    a.offer = usize::MAX;
                    a.step = 2;
                }
            },
            (2, Key::Char(c)) if !c.is_control() && !c.is_whitespace() => {
                if std::mem::take(&mut a.fresh) {
                    a.ssh.clear();
                }
                a.ssh.push(c);
                a.offer = usize::MAX;
            }
            (2, k) if erase(&mut a.ssh, k) => a.offer = usize::MAX,
            (2, Key::Up | Key::Down) if n > 0 => {
                a.offer = match (k, a.offer) {
                    (Key::Down, usize::MAX) => 0,
                    (Key::Up, usize::MAX) => n - 1,
                    (Key::Down, i) => (i + 1) % n,
                    (_, i) => (i + n - 1) % n,
                };
                if let Some(o) = self.offers_now().get(a.offer) {
                    a.ssh = (*o).to_owned();
                }
            }
            (2, Key::Enter) => {
                if a.ssh.is_empty() {
                    self.said = Some(t::SSH_NEEDS_NAME.get().to_owned());
                } else {
                    self.said = None;
                    a.step = 3;
                }
            }
            (3, Key::Char(' ') | Key::Down) if !words.is_empty() => {
                a.deliver = (a.deliver + 1) % words.len();
            }
            (3, Key::Up) if !words.is_empty() => {
                a.deliver = (a.deliver + words.len() - 1) % words.len();
            }
            (3, Key::Enter) => {
                let own = format!("{HOSTS_PREFIX}{}", a.name);
                self.pushed(format!("{own}.ssh"), a.ssh.clone());
                if a.deliver != default
                    && let Some(w) = words.get(a.deliver)
                {
                    self.pushed(format!("{own}.deliver"), (*w).to_owned());
                }
                self.pushed(format!("{own}.enabled"), "false".to_owned());
                self.rehost();
                if let Some(i) = self.hosts().iter().position(|h| *h == a.name) {
                    self.go(i);
                    self.cell = 0;
                }
                a.step = 4;
                self.adding = Some(a);
                self.said = None;
                return Some(Ask::Check);
            }
            _ => {}
        }
        self.adding = Some(a);
        None
    }

    /// X: the host's whole table is pending removal, in the file its keys are set in; a host that is only pending is dropped instead.
    fn remove_host(&mut self) -> Option<Ask> {
        let h = self.host_at()?.to_owned();
        if !self.filed(&h) {
            let own = format!("{HOSTS_PREFIX}{h}.");
            self.pending.retain(|p| !p.key.starts_with(&own));
            if self.adding.as_ref().is_some_and(|a| a.name == h) {
                self.adding = None;
            }
            self.relist(true);
            self.said = Some(t::NOT_WRITTEN_DROPPED.fill(&[&h]).to_string());
            return Some(Ask::Check);
        }
        if self.removing(&h) {
            self.said = Some(t::MARKED_REMOVAL_ALREADY.fill(&[&h]).to_string());
            return None;
        }
        let scope = match self.host_home(&h) {
            Ok(Some(scope)) => scope,
            Ok(None) => return None,
            Err(why) => {
                self.said = Some(why);
                return None;
            }
        };
        if let Some(why) = self.locked(scope) {
            let key = format!("hosts.{h}");
            self.said = Some(t::READ_ONLY_HERE_WHY.fill(&[&key, &why]).to_string());
            return None;
        }
        // the removal replaces them: a cell edit pending in another file would write the host back
        let own = format!("{HOSTS_PREFIX}{h}.");
        let before = self.pending.len();
        self.pending.retain(|p| !p.key.starts_with(&own));
        let dropped = before - self.pending.len();
        self.pending.push(Pending {
            key: format!("{HOSTS_PREFIX}{h}"),
            to: None,
            was: "table".to_owned(),
            scope,
            wrong: None,
        });
        self.said = if dropped > 0 {
            Some(
                t::REMOVAL_DROPPED
                    .fill(dropped as u64, &[&dropped, &h])
                    .to_string(),
            )
        } else if h == self.me {
            let tail = if scope == Scope::Shared {
                t::LOSE_HOST_SHARED.get()
            } else {
                ""
            };
            Some(
                t::REMOVE_SELF
                    .fill(&[&h, &scope_file(scope), &tail])
                    .to_string(),
            )
        } else {
            None
        };
        Some(Ask::Check)
    }

    /// space: a boolean flips, a word of a list goes to the next one.
    fn toggle(&mut self) -> Option<Ask> {
        if self.host_at().is_some() {
            if !matches!(CELLS[self.cell], "enabled" | "deliver") {
                if self.own_cell() {
                    self.said = Some(self.own_reason());
                }
                return None;
            }
            self.host_cell()?;
        }
        let f = self.current()?;
        let now = self.now(f);
        let next = match f.spec.map(|k| k.kind) {
            Some(Kind::Bool) => (now != "true").to_string(),
            Some(Kind::Enum(words)) => {
                let i = words
                    .iter()
                    .position(|w| *w == now)
                    .map_or(0, |i| (i + 1) % words.len());
                words[i].to_owned()
            }
            _ => return None,
        };
        self.change(Some(next), None)
    }

    /// A field's change becomes pending (or stops being, when it is what is in effect, in the scope it would go to).
    fn change(&mut self, to: Option<String>, scope: Option<Scope>) -> Option<Ask> {
        // ⏎ ⏎ on a token offers the preset's colour: committing it unchanged must not make it the person's own (from the table or from a
        // search row: by the field's key, re-review D6c)
        let token = self
            .current()
            .and_then(|f| f.key.strip_prefix(TOKEN_PREFIX))
            .map(str::to_owned);
        if let (Some(token), Some(t)) = (token.as_deref(), &to)
            && self.token_own(token).is_none()
            && self
                .theme_now()
                .get(token)
                .is_some_and(|c| format!("#{c:06x}") == t.to_lowercase())
        {
            return None;
        }
        let f = self.current()?.clone();
        self.change_field(&f, to, scope)
    }

    fn change_field(&mut self, f: &Field, to: Option<String>, scope: Option<Scope>) -> Option<Ask> {
        let scope = scope.unwrap_or_else(|| self.target(f));
        if let Some(why) = self.why_not(f, scope) {
            self.said = Some(why);
            return None;
        }
        self.pending.retain(|p| p.key != f.key);
        let same = scope == f.scope && to.is_some() && to.as_deref() == f.value.as_deref();
        if !same {
            self.pending.push(Pending {
                key: f.key.clone(),
                to,
                was: f.shown(),
                scope,
                wrong: None,
            });
        }
        Some(Ask::Check)
    }

    /// P's file, read: what it says of the preset and of `panel.keys.*` becomes pending, as typed values do; the rest is counted, not read.
    pub fn import(&mut self, tree: &Json) {
        self.import_in(tree);
        self.relist(true);
    }

    fn import_in(&mut self, tree: &Json) {
        let (changes, left) = import_changes(tree);
        // a key the file gives leaves the other actions' own values, as a captured one does (audit D6b2 1): two own keys on one key would
        // stop Apply; refused as a whole when one of those cannot be changed
        let skip: Vec<&str> = changes.iter().map(|(k, _)| k.as_str()).collect();
        let given: Vec<String> = changes
            .iter()
            .filter(|(k, _)| k.starts_with(KEYS_PREFIX))
            .flat_map(|(_, t)| key_list(t))
            .collect();
        // all or nothing: the file's own fields first, then the others (re-review D6b2 1: a locked imported field after the others had
        // changed left a key taken from one and given to none)
        for (key, _) in &changes {
            if let Some(f) = self.fields.iter().find(|f| f.key == *key)
                && let Some(why) = self.why_not(f, self.target(f))
            {
                self.said = Some(format!("nothing imported: {why}"));
                return;
            }
        }
        let others = match self.without(&skip, &given, None) {
            Ok(o) => o,
            Err((_, why)) => {
                self.said = Some(format!("nothing imported: {why}"));
                return;
            }
        };
        let from_file = changes.len();
        let (mut done, mut moved) = (0, 0);
        for (n, (key, text)) in changes
            .into_iter()
            .chain(others.into_iter().map(|(k, t, _)| (k, t)))
            .enumerate()
        {
            // what is in effect already, as keys and not as text ("n" is ["n"]), is no change
            let now = self.fields.iter().find(|f| f.key == key).and_then(|f| {
                match self.pending_of(&f.key) {
                    Some(p) => p.to.clone(),
                    None => f.value.clone(),
                }
            });
            let same_keys = key.starts_with(KEYS_PREFIX)
                && now.as_deref().map(key_list) == Some(key_list(&text));
            if same_keys || now.as_deref() == Some(text.as_str()) {
                continue;
            }
            if self.change_key(&key, Some(text), None).is_some() {
                // only what changes something counts (audit D6b2 4); the others apart (re-review D6b2 2)
                if n < from_file {
                    done += 1;
                } else {
                    moved += 1;
                }
            }
        }
        let mut said = t::IMPORTED.fill(done as u64, &[&done]).to_string();
        if moved > 0 {
            said.push_str(
                &t::OTHER_ACTION_LOSE
                    .fill(moved as u64, &[&moved])
                    .to_string(),
            );
        }
        said.push_str(
            &t::OTHER_SETTING_LEFT
                .fill(left as u64, &[&left])
                .to_string(),
        );
        self.said = Some(said);
    }

    /// Apply's plan: the pending changes by the file they go to.
    pub fn plan(&self) -> Plan {
        let mut out: Plan = Vec::new();
        for p in &self.pending {
            let e = (p.key.clone(), p.to.clone());
            match out.iter_mut().find(|(s, _)| *s == p.scope) {
                Some((_, v)) => v.push(e),
                None => out.push((p.scope, vec![e])),
            }
        }
        out
    }

    /// What a dry run of the plan said: the key it is about is wrong; with no key, every pending change is (audit D6a 4), with what to do.
    pub fn checked(&mut self, error: Option<&Error>) {
        for p in &mut self.pending {
            p.wrong = None;
        }
        let Some(e) = error else { return };
        let says = match e.to_do_said() {
            Some(h) => format!("{} · {h}", e.said_bare()),
            None => e.said_bare().to_string(),
        };
        // a machine-scoped key is written to [machine.<self>], and the error says that path
        let path = e.path.as_deref().map(|x| {
            x.strip_prefix("machine.")
                .and_then(|r| r.strip_prefix(self.me.as_str()))
                .and_then(|r| r.strip_prefix('.'))
                .filter(|_| !self.me.is_empty())
                .unwrap_or(x)
        });
        let at = self
            .pending
            .iter()
            .position(|p| path.is_some_and(|x| x == p.key || p.key.starts_with(&format!("{x}."))));
        match at {
            Some(i) => self.pending[i].wrong = Some(says),
            None => {
                for p in &mut self.pending {
                    p.wrong = Some(says.clone());
                }
            }
        }
    }

    /// After Apply: what was written leaves the pending list, its keys show their new value, and what needs a reload says so. `explained`:
    /// what the files say now, `None` when the configuration no longer loads (the rows stay, the written changes go all the same).
    pub fn applied(
        &mut self,
        written: &[Scope],
        failed: Option<&Error>,
        explained: Option<Vec<Explained>>,
    ) {
        // before the first key the cursor is on what the popup opened with
        if self.cur.on().is_none() {
            self.go(self.row());
        }
        let own = match self.cur.on() {
            // the last key that a file has of a host takes its row too; with only some of them pending, somebody else took it
            Some(Row::Host(h)) => {
                let mut its = self
                    .fields
                    .iter()
                    .filter(|f| !f.from.is_empty() && Self::host_of(&f.key) == Some(h));
                self.removing(h)
                    || self.filed(h)
                        && its.all(|f| self.pending_of(&f.key).is_some_and(|p| p.to.is_none()))
            }
            Some(Row::Below(k, _)) => {
                self.pending_of(k).is_some_and(|p| p.to.is_none())
                    || Self::host_of(k).is_some_and(|h| self.removing(h))
            }
            None => false,
        };
        self.applied_in(written, failed, explained);
        self.relist(own);
    }

    fn applied_in(
        &mut self,
        written: &[Scope],
        failed: Option<&Error>,
        explained: Option<Vec<Explained>>,
    ) {
        let (done, kept): (Vec<Pending>, Vec<Pending>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|p| written.contains(&p.scope));
        self.pending = kept;
        let written = !done.is_empty();
        for p in &done {
            // not `!= Open`: what is bound in tmux at once (keys.prefix.*) needs no reload, which would forget the snoozes
            let needs = keys::find(&p.key)
                .is_some_and(|k| matches!(k.apply, keys::Apply::Reload | keys::Apply::Restart));
            if needs && !self.reload.contains(&p.key) {
                self.reload.push(p.key.clone());
            }
        }
        if let Some(explained) = explained {
            let keep = (self.section, self.search.take(), self.typing);
            let mut fresh = Settings::new(explained, std::mem::take(&mut self.locked), keep.0);
            fresh.shared = self.shared;
            fresh.pending = std::mem::take(&mut self.pending);
            fresh.offers = std::mem::take(&mut self.offers);
            fresh.doctor = self.doctor.take();
            fresh.order = std::mem::take(&mut self.order);
            fresh.offers_unread = self.offers_unread;
            fresh.adding = self.adding.take();
            fresh.reload = std::mem::take(&mut self.reload);
            fresh.me = std::mem::take(&mut self.me);
            fresh.keys_check = self.keys_check;
            fresh.tmux = self.tmux.take();
            fresh.cur = std::mem::take(&mut self.cur);
            fresh.cell = self.cell;
            fresh.search = keep.1;
            fresh.typing = keep.2;
            *self = fresh;
            self.rehost();
        }
        // step 4 waited for the host to be written
        let adding = self.adding.take().filter(|a| {
            let own = format!("{HOSTS_PREFIX}{}.", a.name);
            a.step < 4 || self.pending.iter().any(|p| p.key.starts_with(&own))
        });
        self.adding = adding;
        let n = done.len();
        self.said = Some(match failed {
            None if self.reload.is_empty() => t::APPLIED_SHOWN.fill(&[&n]).to_string(),
            None => t::APPLIED_RELOAD.fill(&[&n]).to_string(),
            Some(e) if written && !self.reload.is_empty() => errors::WRITTEN_THEN_RELOAD
                .fill(&[&e.said_bare()])
                .to_string(),
            Some(e) if written => errors::WRITTEN_THEN.fill(&[&e.said_bare()]).to_string(),
            Some(e) => errors::NOTHING_WRITTEN.fill(&[&e.said_bare()]).to_string(),
        });
        // what is still pending is what the error is about
        if let Some(e) = failed {
            self.checked(Some(e));
        }
    }
}

/// A file name typed after e or P: `~/` is the home directory when there is one.
fn expand_home(name: &str, home: Option<&std::ffi::OsStr>) -> PathBuf {
    match (name.strip_prefix("~/"), home) {
        (Some(rest), Some(h)) => Path::new(h).join(rest),
        _ => PathBuf::from(name),
    }
}

/// ⏎ on the file name: nothing for an empty one.
fn named(p: Prompt, text: &str) -> Option<Ask> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let path = expand_home(t, std::env::var_os("HOME").as_deref());
    // a relative name would be the popup's folder, which nobody sees: made whole, and said so (audit D6b2 2)
    let path = std::path::absolute(&path).unwrap_or(path);
    Some(match p {
        Prompt::Export => Ask::Export(path),
        Prompt::Import => Ask::Import(path),
    })
}

/// How many values a tree holds (an empty table none).
fn leaves(v: &Json) -> usize {
    match v {
        Json::Object(o) => o.iter().map(|(_, x)| leaves(x)).sum(),
        _ => 1,
    }
}

/// What an import takes of a file's tree: `(key, text as typed)` for `panel.preset`, each known `panel.keys.*` with a word or a list of
/// words and each `keys.prefix.*` with a word, and how many values it leaves out.
pub fn import_changes(tree: &Json) -> (Vec<(String, String)>, usize) {
    let (mut out, mut left) = (Vec::new(), 0);
    let Json::Object(top) = tree else {
        return (out, leaves(tree));
    };
    for (k, v) in top {
        if let (Json::Object(o), "keys") = (v, k.as_str()) {
            for (part, pv) in o {
                let (Json::Object(prefix), "prefix") = (pv, part.as_str()) else {
                    left += leaves(pv);
                    continue;
                };
                for (name, kv) in prefix {
                    let key = format!("keys.prefix.{name}");
                    match kv {
                        Json::Str(w) if keys::find(&key).is_some() => out.push((key, w.clone())),
                        _ => left += leaves(kv),
                    }
                }
            }
            continue;
        }
        let (Json::Object(panel), "panel") = (v, k.as_str()) else {
            left += leaves(v);
            continue;
        };
        for (pk, pv) in panel {
            match (pk.as_str(), pv) {
                ("preset", Json::Str(s)) => out.push(("panel.preset".to_owned(), s.clone())),
                ("keys", Json::Object(keys)) => {
                    for (name, kv) in keys {
                        let key = format!("{KEYS_PREFIX}{name}");
                        let words: Option<Vec<String>> = match kv {
                            Json::Str(s) => Some(vec![s.clone()]),
                            Json::Array(a) => a
                                .iter()
                                .map(|x| match x {
                                    Json::Str(s) => Some(s.clone()),
                                    _ => None,
                                })
                                .collect(),
                            _ => None,
                        };
                        match words {
                            Some(w) if keys::find(&key).is_some() => out.push((key, keys_text(&w))),
                            _ => left += leaves(kv),
                        }
                    }
                }
                _ => left += leaves(pv),
            }
        }
    }
    (out, left)
}

/// e: the Keys section as the files say it (applied, not pending), in a file that is not there yet. What to say.
pub fn export_keys(dir: &Path, path: &Path, pending: bool) -> String {
    use std::io::Write;
    let made = daneel_core::config::Layers::load(dir).and_then(|l| {
        let me = l
            .config()
            .ok()
            .and_then(|c| c.self_name)
            .unwrap_or_else(|| "this machine".to_owned());
        let (toml, _) = edit::export(&l, Some("keys"))?;
        Ok(format!(
            "# daneel keys · exported from {me} · import with daneel config import\n{toml}"
        ))
    });
    let text = match made {
        Ok(t) => t,
        Err(e) => return e.said_bare().to_string(),
    };
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path);
    let wrote = file.and_then(|mut f| {
        f.write_all(text.as_bytes()).inspect_err(|_| {
            // a half file would refuse every later export to that name (audit D6b2 3)
            let _ = std::fs::remove_file(path);
        })
    });
    match wrote {
        Ok(()) => {
            let tail = if pending { t::PENDING_NOT_IN.get() } else { "" };
            t::KEYS_WRITTEN_TO
                .fill(&[&path.display(), &tail])
                .to_string()
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            errors::THERE_ALREADY.fill(&[&path.display()]).to_string()
        }
        Err(e) => errors::NOT_WRITTEN_AT
            .fill(&[&path.display(), &e])
            .to_string(),
    }
}

/// P: a file's keys as pending changes; one that does not read says why and changes nothing.
pub fn import_keys(s: &mut Settings, path: &Path) {
    match daneel_core::config::read_tree(path) {
        Ok(tree) => s.import(&tree),
        Err(e) => s.said = Some(e.said_bare().to_string()),
    }
}

/// The shared layer's file as it is: config.json where there is one (Home Manager links that name), else config.toml. Layers refuse both.
pub fn shared_file(dir: &Path) -> &'static str {
    if std::fs::symlink_metadata(dir.join("config.json")).is_ok() {
        "config.json"
    } else {
        "config.toml"
    }
}

/// The file a scope writes, as the pending list names it.
pub fn scope_file(s: Scope) -> &'static str {
    match s {
        Scope::Local => "local.toml",
        Scope::Machine => "config.toml [machine]",
        Scope::Shared => "config.toml",
    }
}

/// The plan, dry: what is wrong with it as a whole.
pub fn check(dir: &Path, plan: &[(Scope, Edits)]) -> Option<Error> {
    edit::set_plan(dir, plan, true).err()
}

/// Apply (DECISION d6-write, audit D6a 1): every file's new text checked together, nothing written unless all of it is right; then each file
/// atomically, under one lock. Whether anything was written, and what went wrong.
pub fn apply(dir: &Path, plan: &[(Scope, Edits)]) -> (Vec<Scope>, Option<Error>) {
    let scopes = |files: &[edit::Change]| -> Vec<Scope> {
        let mut out = Vec::new();
        for c in files {
            if c.file.file_name().is_some_and(|n| n == "local.toml") {
                out.push(Scope::Local);
            } else {
                out.extend([Scope::Shared, Scope::Machine]);
            }
        }
        out
    };
    match edit::set_plan(dir, plan, false) {
        Err(e) => (Vec::new(), Some(e)),
        Ok(p) => match p.write() {
            Ok(()) => (scopes(&p.changes), None),
            // re-review 3: the files before the failing one are written, their changes made; the rest stay pending
            Err((n, e)) => (scopes(&p.changes[..n]), Some(e)),
        },
    }
}

/// The locked scopes of a configuration directory: someone else's file (edit::writable), and the machine table while this machine has no
/// name (audit D6a 4).
pub fn locked(dir: &Path) -> Vec<(Scope, String)> {
    let named = daneel_core::config::Layers::load(dir)
        .and_then(|l| l.config())
        .is_ok_and(|c| c.self_name.is_some());
    [Scope::Shared, Scope::Machine, Scope::Local]
        .into_iter()
        .filter_map(|s| match edit::writable(dir, s) {
            Err(e) => Some((
                s,
                e.to_do_said()
                    .map_or_else(|| e.said_bare().to_string(), |t| t.to_string()),
            )),
            Ok(()) if s == Scope::Machine && !named => {
                Some((s, errors::NO_NAME_LOCKED.get().to_owned()))
            }
            Ok(()) => None,
        })
        .collect()
}

/// The popup (`daneel settings [SECTION]`), in this terminal: the panel's popup, or a shell's.
pub fn popup(
    dir: &Path,
    section: Section,
    offers: Vec<String>,
    offers_unread: usize,
    runtime: Option<&Path>,
) -> Result<(), Error> {
    use daneel_core::Code;
    use daneel_core::config::Layers;
    use daneel_term::{Event, Terminal};
    use std::io::{Read, Write};
    use std::os::fd::AsFd;
    use std::time::Duration;
    let explain = || Layers::load(dir).and_then(|l| l.explain(None));
    let io = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(io)?;
    // DECISION d6a-broken: a configuration that does not load opens the popup on the error (DARK, the default theme), not a flash and exit.
    let rows = loop {
        match loads(dir) {
            Ok(rows) => break rows,
            // no configuration at all is not a broken file: the CLI says it, and setup is the way in
            Err(e) if e.code == Code::ConfigMissing => return Err(e),
            Err(e) => {
                if !broken_screen(&mut terminal, &e) {
                    return Ok(());
                }
            }
        }
    };
    let mut s = Settings::new(rows, locked(dir), section);
    s.shared = shared_file(dir);
    s.me = name(dir);
    s.tmux = tmux_prefix(dir);
    s.shift_click = shift_click();
    s.offers = offers;
    s.offers_unread = offers_unread;
    s.set_order(host_order(dir));
    let dry = |s: &mut Settings| {
        let plan = s.plan();
        let error = if plan.is_empty() {
            None
        } else {
            check(dir, &plan)
        };
        s.checked(error.as_ref());
    };
    let (mut woken, wake) = std::io::pipe().map_err(io)?;
    let (tx, rx) = std::sync::mpsc::channel::<Heard>();
    // leaving waits for these: a doctor closes its ssh connection when it ends, and one cut off leaves it up to ControlPersist
    let mut doctors: Vec<(String, std::thread::JoinHandle<()>)> = Vec::new();
    let mut reloads = Reloads {
        wake: &wake,
        tx: tx.clone(),
        runtime: runtime.map(Path::to_path_buf),
        runs: None,
        next: None,
    };
    'ui: loop {
        let (w, h) = terminal.size();
        if terminal.show(s.render(w, h)).is_err() {
            break;
        }
        for e in terminal.wait(Some(woken.as_fd()), Duration::from_secs(60)) {
            let ask = match e {
                Event::Quit => break 'ui,
                Event::Key(k) => s.key(k),
                Event::Paste(t) => {
                    s.paste(&t);
                    None
                }
                Event::Ready => {
                    let _ = woken.read(&mut [0; 16]);
                    for heard in rx.try_iter() {
                        match heard {
                            Heard::Reloaded(done, keys, result) => {
                                reloads.heard(&mut s, done, keys, result)
                            }
                            Heard::Doctor(run, text) => s.doctored(run, text),
                        }
                    }
                    None
                }
                _ => None,
            };
            match ask {
                None => {}
                Some(Ask::Leave) => break 'ui,
                Some(Ask::Check) => dry(&mut s),
                Some(Ask::Export(path)) => {
                    s.said = Some(export_keys(dir, &path, !s.pending.is_empty()));
                }
                Some(Ask::Import(path)) => {
                    import_keys(&mut s, &path);
                    dry(&mut s);
                }
                Some(Ask::Apply) => {
                    let (written, failed) = apply(dir, &s.plan());
                    let at_once = s.pending.iter().any(|p| {
                        written.contains(&p.scope)
                            && keys::find(&p.key).is_some_and(|k| k.apply == keys::Apply::Tmux)
                    });
                    // re-review 1: an Apply may name this machine (or lock a file): what is writable, and the name, are read again
                    s.locked = locked(dir);
                    s.shared = shared_file(dir);
                    s.me = name(dir);
                    // what the files say now; a configuration that no longer loads keeps its rows, and what was written leaves the pending list
                    s.applied(&written, failed.as_ref(), explain().ok());
                    s.set_order(host_order(dir));
                    if at_once {
                        // bound in tmux now, the service left alone (its snoozes and missed list are in its memory); what was written of
                        // them is bound even when another file failed
                        let bound = keys_apply(dir, runtime);
                        let said = s.said.take().unwrap_or_default();
                        s.said = Some(keys_said(said, failed.is_some(), bound));
                        s.tmux = tmux_prefix(dir);
                    }
                    // until the service reads it, it answers nobody who did (hand check b5b1d7c N6: an empty panel): not left to R
                    if failed.is_none() && !s.reload.is_empty() {
                        let n = s.said.as_deref().and_then(|t| t.split(" · ").next());
                        let done = n.unwrap_or(t::APPLIED.get()).to_owned();
                        reloads.ask(&mut s, Some(done));
                    }
                }
                Some(Ask::Copy(line)) => {
                    let told = Layers::load(dir)
                        .and_then(|l| l.config())
                        .map_err(|e| e.said_bare().to_string())
                        .and_then(|c| daneel_client::own::copy(&c, &line).map_err(str::to_owned));
                    s.said = Some(match told {
                        Ok(()) => t::COPIED.fill(&[&line]).to_string(),
                        Err(why) => errors::NOT_COPIED_WHY.fill(&[&why, &line]).to_string(),
                    });
                }
                Some(Ask::Doctor(host)) => {
                    // no early return here: a doctor still running is joined on the way out (final re-review)
                    // one that did not start is over, its report says why: else it would be "running" until esc
                    let run = s.doctor.as_ref().map_or(0, |d| d.run);
                    let mut wake = match wake.try_clone() {
                        Ok(w) => w,
                        Err(e) => {
                            s.doctored(run, errors::NO_DOCTOR.fill(&[&e]).to_string());
                            continue;
                        }
                    };
                    let tx = tx.clone();
                    let (dir, runtime) = (dir.to_path_buf(), runtime.map(Path::to_path_buf));
                    let name = host.clone();
                    let started = std::thread::Builder::new().spawn(move || {
                        let text = doctor_text(&dir, &host, runtime.as_deref());
                        let _ = tx.send(Heard::Doctor(run, text));
                        let _ = wake.write_all(&[1]);
                    });
                    doctors.retain(|(_, h)| !h.is_finished());
                    match started {
                        Ok(handle) => doctors.push((name, handle)),
                        Err(e) => {
                            s.doctored(run, errors::NO_DOCTOR_THREAD.fill(&[&e]).to_string());
                        }
                    }
                }
                Some(Ask::Reload) => reloads.ask(&mut s, None),
            }
        }
    }
    let wrong = reloads.wait(&mut s, &rx, &mut |s, limit| {
        let (w, h) = terminal.size();
        let _ = terminal.show(s.render(w, h));
        let events = terminal.wait(Some(woken.as_fd()), limit);
        if events.contains(&Event::Ready) {
            let _ = woken.read(&mut [0; 16]);
        }
        let key = |k| events.contains(&Event::Key(k));
        if events.contains(&Event::Quit) {
            Turn::Gone
        } else if key(Key::Esc) || key(Key::Ctrl('c')) {
            Turn::Out
        } else {
            Turn::Nothing
        }
    });
    join_doctors(&mut s, &mut doctors, &mut |s| {
        let (w, h) = terminal.size();
        let _ = terminal.show(s.render(w, h));
    });
    if let Some(what) = wrong
        && let Ok(c) = Layers::load(dir).and_then(|l| l.config())
        && let Some(client) = daneel_client::own::whose(&c)
    {
        // the service has other settings and takes no toast; long, as the popup closes right after it
        daneel_client::own::tell_long(&c, &client, &what);
    }
    Ok(())
}

/// What the files say, once the configuration loads as a whole (the theme it sets is installed); else what `daneel config validate` says.
fn loads(dir: &Path) -> Result<Vec<Explained>, Error> {
    let layers = daneel_core::config::Layers::load(dir)?;
    daneel_client::install_theme(&layers.config()?.theme);
    layers.explain(None)
}

/// The error screen until R reads the files again (true: read them now) or the popup is left (false).
fn broken_screen(terminal: &mut daneel_term::Terminal, e: &Error) -> bool {
    use daneel_term::{Event, Key};
    use std::time::Duration;
    loop {
        let (w, h) = terminal.size();
        if terminal.show(broken_frame(e, w, h)).is_err() {
            return false;
        }
        for ev in terminal.wait(None, Duration::from_secs(60)) {
            match ev {
                Event::Quit | Event::Key(Key::Esc | Key::Char('q') | Key::Ctrl('c')) => {
                    return false;
                }
                Event::Key(Key::Char('R' | 'r')) => return true,
                _ => {}
            }
        }
    }
}

/// Leaving: a doctor thread still running is waited for, so that it closes its ssh connection (else it stays up to ControlPersist).
fn join_doctors(
    s: &mut Settings,
    handles: &mut Vec<(String, std::thread::JoinHandle<()>)>,
    show: &mut dyn FnMut(&Settings),
) {
    let running: Vec<&str> = handles
        .iter()
        .filter(|(_, h)| !h.is_finished())
        .map(|(n, _)| n.as_str())
        .collect();
    if !running.is_empty() {
        let joined = running.join(", ");
        s.said = Some(t::WAITING_FOR_DOCTOR.fill(&[&joined]).to_string());
        show(s);
    }
    for (_, h) in handles.drain(..) {
        let _ = h.join();
    }
}

/// What a thread of the popup tells its loop.
enum Heard {
    /// What Apply had said (None: R), the keys that waited for it, and how it went.
    Reloaded(Option<String>, Vec<String>, Result<(), String>),
    Doctor(u64, String),
}

/// The hosts in the files' order (the configuration's own list is sorted by name); empty when it does not load.
fn host_order(dir: &Path) -> Vec<String> {
    daneel_core::config::Layers::load(dir)
        .and_then(|l| l.host_order())
        .unwrap_or_default()
}

/// What `daneel doctor --host NAME` says, its failures in the person's language: the marks (`FAIL`, `for you to do:`) stay the CLI's,
/// for settings_draw to read, and it draws them in the person's words.
fn doctor_text(dir: &Path, host: &str, runtime: Option<&Path>) -> String {
    let loaded = daneel_core::config::Layers::load(dir).and_then(|l| l.config());
    match loaded.and_then(|c| daneel_client::doctor_host(&c, host, runtime)) {
        Ok(r) => said_doctor(&r),
        Err(e) => format!("FAIL  {host}: {}\n", e.said_bare()),
    }
}

/// The doctor's text with each failed host's lines said again from its error: `FAIL  NAME: …` and the `for you to do:` line under it.
fn said_doctor(r: &daneel_client::Report) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(r.text.len());
    let mut lines = r.text.lines().peekable();
    while let Some(l) = lines.next() {
        let failed = l.strip_prefix("FAIL  ").and_then(|rest| {
            r.failed.iter().find(|(n, _)| {
                rest.strip_prefix(n.as_str())
                    .is_some_and(|t| t.starts_with(": "))
            })
        });
        let Some((name, e)) = failed else {
            out.push_str(l);
            out.push('\n');
            continue;
        };
        let _ = writeln!(out, "FAIL  {name}: {}", e.said());
        if lines
            .peek()
            .is_some_and(|n| n.trim_start().starts_with("for you to do:"))
        {
            lines.next();
            if let Some(t) = e.to_do_said() {
                let _ = writeln!(out, "      for you to do: {t}");
            }
        }
    }
    out
}

/// Doctor's line about the last terminal check, with the command that makes one where the line does not have it.
fn shift_click() -> String {
    let last = daneel_client::terminal::last();
    let mut line = daneel_client::terminal::line(last.as_ref(), daneel_client::utc_offset_cached());
    if !line.contains("daneel terminal check") {
        line.push_str(" · daneel terminal check");
    }
    line
}

/// This machine's name (self.name), or empty.
fn name(dir: &Path) -> String {
    daneel_core::config::Layers::load(dir)
        .and_then(|l| l.config())
        .ok()
        .and_then(|c| c.self_name)
        .unwrap_or_default()
}

/// What happened while the settings wait for the service, on the way out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Nothing,
    /// esc or C-c.
    Out,
    /// The terminal is gone: nothing more comes from it, at once each time.
    Gone,
}

/// Nothing to tell when the popup is gone: a service reads the files when it starts.
fn no_service() -> &'static str {
    daneel_client::no_service()
}

/// The service reads the configuration again, in a thread that wakes the loop when it is done: one at a time (audit of hc5: the second of two at
/// once found no service in the gap of the first one's restart, and the first one's own check met settings newer than its own).
struct Reloads<'a> {
    wake: &'a std::io::PipeWriter,
    tx: std::sync::mpsc::Sender<Heard>,
    runtime: Option<PathBuf>,
    runs: Option<std::thread::JoinHandle<()>>,
    /// Asked for while one runs: one more after it.
    next: Option<Option<String>>,
}

impl Reloads<'_> {
    /// `done`: an Apply's own reload, with what it said (None: R): that one starts no service where none runs.
    fn ask(&mut self, s: &mut Settings, done: Option<String>) {
        if self.runs.is_none() {
            return self.start(s, done);
        }
        let then = t::SERVICE_READS_AFTER.get();
        s.said = Some(
            done.as_ref()
                .map_or(then.to_owned(), |d| format!("{d} · {then}")),
        );
        self.next = Some(done);
    }

    fn start(&mut self, s: &mut Settings, done: Option<String>) {
        use std::io::Write;
        let keys = std::mem::take(&mut s.reload);
        let now = t::RELOADING.get();
        s.said = Some(
            done.as_ref()
                .map_or(now.to_owned(), |d| format!("{d} · {now}")),
        );
        let (tx, runtime, kept) = (self.tx.clone(), self.runtime.clone(), keys.clone());
        let started = self.wake.try_clone().and_then(|mut wake| {
            std::thread::Builder::new()
                .name("reload".to_owned())
                .spawn(move || {
                    let none = done.is_some()
                        && runtime.is_none_or(|r| {
                            matches!(daneel_client::running(&r), daneel_client::Running::None)
                        });
                    let result = if none {
                        Err(no_service().to_owned())
                    } else {
                        reload()
                    };
                    let _ = tx.send(Heard::Reloaded(done, keys, result));
                    let _ = wake.write_all(&[1]);
                })
        });
        match started {
            Ok(h) => self.runs = Some(h),
            Err(e) => {
                s.said = Some(errors::NOT_RELOADED.fill(&[&e]).to_string());
                s.reload = kept;
            }
        }
    }

    fn heard(
        &mut self,
        s: &mut Settings,
        done: Option<String>,
        keys: Vec<String>,
        result: Result<(), String>,
    ) {
        if let Some(h) = self.runs.take() {
            let _ = h.join();
        }
        let said = match result {
            Ok(()) => t::SERVICE_READ_AGAIN.get().to_owned(),
            Err(e) => {
                // still to be read: R stays
                for k in keys {
                    if !s.reload.contains(&k) {
                        s.reload.push(k);
                    }
                }
                errors::NOT_RELOADED.fill(&[&e]).to_string()
            }
        };
        if let Some(next) = self.next.take()
            && !s.reload.is_empty()
        {
            return self.start(s, next);
        }
        s.said = Some(done.map_or(said.clone(), |d| format!("{d} · {said}")));
    }

    /// Leaving: a reload that was begun is waited for, one more after it too (left at once it was never sent, and the service kept the old
    /// settings: audit of hc5). `turn` shows it and waits for something to happen; true: left all the same (a manager that hangs held the popup
    /// for up to 100 s), and the reload ends with this program (daneel-sys `new_session`, PDEATHSIG; seen with a systemctl that hangs), though
    /// systemd goes on with what it was asked. What to tell the client then, or of a reload that failed: nobody sees this popup any more.
    fn wait(
        &mut self,
        s: &mut Settings,
        rx: &std::sync::mpsc::Receiver<Heard>,
        turn: &mut dyn FnMut(&Settings, std::time::Duration) -> Turn,
    ) -> Option<String> {
        use std::time::{Duration, Instant};
        let mut wrong = None;
        // no key counts for the first half second, nor those that came in it: an esc that is held would leave before the reload was sent
        let sent = Instant::now() + Duration::from_millis(500);
        s.closing = self.runs.is_some();
        while self.runs.is_some() {
            s.said = Some(t::WAITING_FOR_SERVICE.get().to_owned());
            let left = sent.saturating_duration_since(Instant::now());
            let limit = if left.is_zero() {
                Duration::from_secs(1)
            } else {
                left
            };
            let out = turn(s, limit);
            let heard = match out {
                Turn::Gone => rx.recv_timeout(left).ok(),
                _ => rx.try_recv().ok(),
            };
            match heard {
                Some(Heard::Reloaded(done, keys, result)) => {
                    wrong = result
                        .as_ref()
                        .err()
                        .filter(|e| *e != no_service())
                        .cloned();
                    self.heard(s, done, keys, result);
                }
                Some(Heard::Doctor(..)) => {}
                None if out == Turn::Gone || out == Turn::Out && left.is_zero() => {
                    return Some(t::LEFT_BEFORE_RELOAD.get().to_owned());
                }
                None => {}
            }
        }
        s.closing = false;
        wrong.map(|e| errors::SERVICE_NOT_RELOADED.fill(&[&e]).to_string())
    }
}

/// tmux's prefix table and what `daneel keys apply` keeps there, for the clash lines; `None` without a configuration that loads or a tmux.
fn tmux_prefix(dir: &Path) -> Option<daneel_client::prefix_keys::Server> {
    let c = daneel_core::config::Layers::load(dir)
        .and_then(|l| l.config())
        .ok()?;
    daneel_client::prefix_keys::local(&c)
}

/// `daneel keys apply` in this process (prefix_keys.rs, the same binary): it binds the prefix keys whose configuration is not what tmux has,
/// and leaves the others (a key the user took back stays theirs). Without `--load`, which is the tmux configuration's. No service restart.
/// What the footer says after an Apply that binds keys.prefix.*: `said`, Apply's own words; `failed`, whether a file was not written.
fn keys_said(
    said: String,
    failed: bool,
    bound: Result<daneel_client::prefix_keys::Outcome, String>,
) -> String {
    use daneel_client::prefix_keys::Outcome;
    let done = said.split([':', '·']).next().unwrap_or_default().trim();
    match (failed, bound) {
        (false, Ok(Outcome::Bound)) => t::KEYS_BOUND.fill(&[&done]).to_string(),
        (false, Ok(Outcome::NotLoaded)) => t::KEYS_NOT_LOADED.fill(&[&done]).to_string(),
        (false, Ok(Outcome::NoServer)) => t::KEYS_NO_SERVER.fill(&[&done]).to_string(),
        (false, Err(why)) => t::KEYS_NOT_BOUND.fill(&[&done, &why]).to_string(),
        (true, Ok(_)) => said,
        (true, Err(why)) => t::KEYS_NOT_BOUND.fill(&[&said, &why]).to_string(),
    }
}

fn keys_apply(
    dir: &Path,
    runtime: Option<&Path>,
) -> Result<daneel_client::prefix_keys::Outcome, String> {
    let c = daneel_core::config::Layers::load(dir)
        .and_then(|l| l.config())
        .map_err(|e| e.said_bare().to_string())?;
    daneel_client::prefix_keys::apply_configured(&c, runtime)
}

/// `daneel client reload`, this daneel's own, or why it did not.
fn reload() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|_| t::DANEEL_NOT_FOUND.get().to_owned())?;
    // longer than what it waits for itself (daneel-cli: systemctl, then the service's answer)
    let end = std::time::Duration::from_secs(60);
    let mut c = std::process::Command::new(me);
    // what goes wrong is this popup's to say, not a message of tmux over it (main.rs `load`)
    c.env_remove("DANEEL_CLIENT");
    match daneel_transport::run(c.args(["client", "reload"]), end, 64 * 1024) {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let line = err.lines().find(|l| !l.trim().is_empty());
            Err(line.unwrap_or(t::IT_FAILED.get()).trim().to_owned())
        }
        Err(daneel_transport::RunError::Timeout) => {
            Err(t::NO_ANSWER_IN.fill(&[&end.as_secs()]).to_string())
        }
        Err(e) => Err(format!("{e:?}")),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A test that installs the running theme runs again alone, in a child of this test binary: the theme is the process's, and a test
    /// drawing beside it saw ascii or no colour (measured: 4 failures in 60 runs of this binary). True in the child, where the test goes on.
    pub(crate) fn alone(name: &str) -> bool {
        if std::env::var_os("DANEEL_TEST_ALONE").is_some() {
            return true;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--test-threads=1"])
            .env("DANEEL_TEST_ALONE", "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        // a name that matches no test would pass with nothing run
        assert!(
            out.status.success() && text.contains("1 passed"),
            "{text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        false
    }
    use daneel_core::Code;

    /// A source as explain gives it: a path, with a line.
    pub(crate) fn ex(key: &str, value: Option<Json>, from: &[&str]) -> Explained {
        Explained {
            key: key.to_owned(),
            value,
            default: None,
            from: from.iter().map(|s| format!("/c/daneel/{s}:3")).collect(),
            machine: vec![false; from.len()],
        }
    }

    fn sample() -> Settings {
        // log.level: this machine's table sets it, so Z can take it out of there
        let mut level = ex(
            "log.level",
            Some(Json::Str("warn".into())),
            &["config.toml"],
        );
        level.machine = vec![true];
        Settings::new(
            vec![
                ex("bar.clock", None, &[]),
                ex("bar.rows_max", Some(Json::Int(3)), &["config.toml"]),
                level,
                ex("panel.preset", None, &[]),
                ex("tmux.socket", None, &[]),
                ex("hosts.<name>.ssh", None, &[]),
            ],
            Vec::new(),
            Section::Bar,
        )
    }

    fn select(s: &mut Settings, key: &str) {
        s.section = Section::of(key);
        let row = s
            .shown()
            .iter()
            .position(|&i| s.fields[i].key == key)
            .expect(key);
        s.go(row);
    }

    /// Every key of the registry is in one section; Plugins has none yet (board 11).
    /// Audit R3: an item of a list goes back as TOML reads it, control characters too (two copies by hand left them out).
    #[test]
    fn list_items_are_typed_back_as_toml() {
        for v in ["a\tb", "one\ntwo", "q\"\\", "\u{1b}[2J", "plain"] {
            let list = Json::Array(vec![Json::Str(v.to_owned()), Json::Str("z".to_owned())]);
            let typed = super::text_of(&list);
            assert_eq!(typed, super::keys_text(&[v.to_owned(), "z".to_owned()]));
            let back = daneel_core::config::edit::typed("panel.keys.new", &typed);
            assert!(!typed.contains(char::is_control), "{typed:?}");
            assert_eq!(format!("{back:?}").matches("Str(").count(), 2, "{back:?}");
        }
    }

    #[test]
    fn every_key_has_a_section() {
        for k in keys::ALL {
            let s = Section::of(k.name);
            assert!(Section::ALL.contains(&s), "{}", k.name);
            assert!(!matches!(s, Section::Plugins), "{} in {s:?}", k.name);
        }
        assert_eq!(Section::of("theme.name"), Section::Theme);
        assert_eq!(Section::of("theme.tokens.dim"), Section::Theme);
        assert_eq!(Section::of("panel.keys.open"), Section::Keys);
        assert_eq!(Section::of("panel.preset"), Section::Keys);
        assert_eq!(Section::of("panel.size"), Section::General);
        assert_eq!(Section::of("ui.motion"), Section::Motion);
        assert_eq!(Section::of("hosts.host-a.alias"), Section::Hosts);
        for s in Section::ALL {
            assert_eq!(Section::parse(s.word()), Some(s));
        }
    }

    #[test]
    fn rows_of_a_section_and_of_a_search() {
        let mut s = sample();
        let keys: Vec<&str> = s
            .shown()
            .iter()
            .map(|&i| s.fields[i].key.as_str())
            .collect();
        assert_eq!(
            keys,
            ["bar.rows_max", "bar.clock"],
            "the registry's order; a host with <name> is no row"
        );
        assert_eq!(
            s.current().map(Field::source).as_deref(),
            Some("config.toml"),
            "the file's name, not its path"
        );
        s.key(Key::Right);
        assert_eq!(s.section, Section::Mouse);
        s.key(Key::Left);
        s.key(Key::Left);
        assert_eq!(s.section, Section::Hosts);
    }

    /// Board 40: three hosts in the file's order; this machine is none of them (it would be the first row).
    fn table() -> Settings {
        let mut s = Settings::new(
            vec![
                ex(
                    "hosts.host-b.ssh",
                    Some(Json::Str("host-b.example.org".into())),
                    &["config.toml"],
                ),
                ex(
                    "hosts.host-a.ssh",
                    Some(Json::Str("host-a".into())),
                    &["config.toml"],
                ),
                ex(
                    "hosts.host-b.enabled",
                    Some(Json::Bool(false)),
                    &["config.toml"],
                ),
                ex(
                    "hosts.host-c.deliver",
                    Some(Json::Str("streamed".into())),
                    &["config.toml"],
                ),
                ex("hosts.<name>.alias", None, &[]),
                ex("poll.interval_ms", Some(Json::Int(2000)), &["config.toml"]),
                ex("ssh.connect_timeout_ms", None, &[]),
            ],
            Vec::new(),
            Section::Hosts,
        );
        s.me = "host-z".to_owned();
        s
    }

    #[test]
    fn hosts_are_listed_in_the_files_order() {
        let s = table();
        assert_eq!(s.hosts(), ["host-b", "host-a", "host-c"], "no <name>");
        let keys: Vec<&str> = s
            .shown()
            .iter()
            .map(|&i| s.fields[i].key.as_str())
            .collect();
        assert_eq!(keys, ["poll.interval_ms", "ssh.connect_timeout_ms"]);
        assert!(keys.iter().all(|k| !k.starts_with("hosts.")), "{keys:?}");
        let f = s.render(140, 30);
        let text: String = (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("host-b.example.org"), "{text}");
        assert!(text.contains("3 hosts"), "{text}");
    }

    #[test]
    fn tab_and_backtab_move_the_cell() {
        let mut s = table();
        assert_eq!(CELLS[s.cell], "alias");
        s.key(Key::Tab);
        assert_eq!(CELLS[s.cell], "enabled");
        s.key(Key::Tab);
        s.key(Key::Tab);
        assert_eq!(CELLS[s.cell], "deliver");
        s.key(Key::Tab);
        assert_eq!(CELLS[s.cell], "alias", "round");
        s.key(Key::BackTab);
        assert_eq!(CELLS[s.cell], "deliver");
        s.key(Key::Down);
        s.key(Key::Down);
        s.key(Key::Down);
        s.key(Key::Tab);
        assert_eq!(
            CELLS[s.cell], "deliver",
            "tab on a field row does not move it"
        );
    }

    #[test]
    fn enter_on_alias_edits_a_key_that_had_no_field() {
        let mut s = table();
        s.key(Key::Down);
        assert_eq!(s.host_at(), Some("host-a"));
        assert!(s.fields.iter().all(|f| f.key != "hosts.host-a.alias"));
        s.key(Key::Enter);
        assert_eq!(s.edit.as_deref(), Some(""));
        for c in "ha".chars() {
            s.key(Key::Char(c));
        }
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        let p = s.pending_of("hosts.host-a.alias").expect("pending");
        assert_eq!((p.to.as_deref(), p.scope), (Some("ha"), Scope::Shared));
        let f = s.fields.iter().find(|f| f.key == "hosts.host-a.alias");
        assert!(
            f.is_some_and(|f| f.spec.is_some()),
            "built from the template"
        );
        assert_eq!(s.hosts(), ["host-b", "host-a", "host-c"]);
        // a field of its own: the same edit again starts from the pending text
        s.key(Key::Enter);
        assert_eq!(s.edit.as_deref(), Some("ha"));
    }

    #[test]
    fn on_toggles_and_deliver_cycles() {
        let mut s = table();
        s.key(Key::Tab);
        assert_eq!(s.key(Key::Char(' ')), Some(Ask::Check));
        let p = s.pending_of("hosts.host-b.enabled").expect("pending");
        assert_eq!(p.to.as_deref(), Some("true"), "host-b was off");
        s.key(Key::Enter);
        assert!(
            s.pending_of("hosts.host-b.enabled").is_none(),
            "back to what it is: no change"
        );
        s.key(Key::Down);
        s.key(Key::Char(' '));
        assert_eq!(
            s.pending_of("hosts.host-a.enabled")
                .and_then(|p| p.to.clone())
                .as_deref(),
            Some("false"),
            "no field before: the default is on"
        );
        s.key(Key::Tab);
        s.key(Key::Tab);
        s.key(Key::Char(' '));
        assert_eq!(
            s.pending_of("hosts.host-a.deliver")
                .and_then(|p| p.to.clone())
                .as_deref(),
            Some("streamed")
        );
        s.key(Key::Enter);
        assert_eq!(
            s.pending_of("hosts.host-a.deliver")
                .and_then(|p| p.to.clone())
                .as_deref(),
            Some("installed")
        );
        s.cell = 0;
        assert_eq!(s.key(Key::Char(' ')), None, "space on alias does nothing");
    }

    #[test]
    fn down_from_the_last_host_goes_to_the_first_field() {
        let mut s = table();
        for _ in 0..2 {
            s.key(Key::Down);
        }
        assert_eq!(s.host_at(), Some("host-c"));
        assert!(s.current().is_none() || s.current().is_some_and(|f| f.key.starts_with("hosts.")));
        s.key(Key::Down);
        assert_eq!(s.host_at(), None);
        assert_eq!(
            s.current().map(|f| f.key.as_str()),
            s.shown().first().map(|&i| s.fields[i].key.as_str())
        );
        s.key(Key::End);
        assert_eq!(s.row(), 3 + s.shown().len() - 1);
        s.key(Key::Home);
        assert_eq!(s.host_at(), Some("host-b"));
    }

    #[test]
    fn a_locked_scope_refuses_a_cell() {
        let mut s = table();
        s.locked = vec![(Scope::Shared, "set it in Home Manager".to_owned())];
        s.key(Key::Down);
        assert_eq!(s.key(Key::Enter), None);
        assert!(s.edit.is_none());
        assert_eq!(
            s.said.as_deref(),
            Some("hosts.host-a.alias is read-only here: set it in Home Manager")
        );
        assert!(
            s.fields.iter().all(|f| f.key != "hosts.host-a.alias"),
            "no field for a refused cell"
        );
        s.key(Key::Tab);
        assert_eq!(s.key(Key::Char(' ')), None);
        assert!(s.pending.is_empty());
    }

    /// The driven test's bug: a search took every letter, so what it found could not be changed; esc lost it.
    #[test]
    fn a_search_finds_and_then_the_keys_act() {
        let mut s = sample();
        s.key(Key::Char('/'));
        for c in "clock".chars() {
            s.key(Key::Char(c));
        }
        assert!(s.typing);
        assert_eq!(s.current().map(|f| f.key.as_str()), Some("bar.clock"));
        s.key(Key::Enter);
        assert!(!s.typing, "⏎ ends the typing, the search stays");
        assert_eq!(s.search.as_deref(), Some("clock"));
        assert_eq!(
            s.key(Key::Char(' ')),
            Some(Ask::Check),
            "space acts on the match"
        );
        assert_eq!(
            s.pending_of("bar.clock").and_then(|p| p.to.as_deref()),
            Some("false")
        );
        s.section = Section::General;
        s.key(Key::Esc);
        assert_eq!(s.search, None);
        assert_eq!(
            (s.section, s.current().map(|f| f.key.clone())),
            (Section::Bar, Some("bar.clock".into())),
            "where the match was"
        );
        s.key(Key::Char('/'));
        s.paste("level\nrm -rf");
        assert_eq!(
            s.search.as_deref(),
            Some("level"),
            "a paste: the first line, and no command"
        );
        s.key(Key::Esc);
        assert_eq!(s.search, None, "esc while typing ends the search");
    }

    #[test]
    fn a_change_is_pending_until_applied() {
        let mut s = sample();
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.edit.as_deref(), Some("3"));
        s.key(Key::Backspace);
        s.paste("2\n");
        assert_eq!(s.edit.as_deref(), Some("2"));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        assert_eq!(
            s.pending,
            [Pending {
                key: "bar.rows_max".into(),
                to: Some("2".into()),
                was: "3".into(),
                scope: Scope::Machine,
                wrong: None
            }]
        );
        // back to what it is: nothing pending
        s.key(Key::Enter);
        s.key(Key::Backspace);
        s.key(Key::Char('3'));
        s.key(Key::Enter);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
        // space flips a boolean; u reverts it
        s.key(Key::Down);
        assert_eq!(s.key(Key::Char(' ')), Some(Ask::Check));
        assert_eq!(
            s.pending_of("bar.clock").and_then(|p| p.to.as_deref()),
            Some("false")
        );
        s.key(Key::Char('u'));
        assert!(s.pending.is_empty());
        s.key(Key::Char('E'));
        let p = s.pending_of("bar.clock").cloned().expect("pending");
        assert_eq!(
            (p.scope, p.to.as_deref()),
            (Scope::Local, Some("true")),
            "E: the value shown, to local.toml"
        );
        s.key(Key::Char('U'));
        assert!(s.pending.is_empty());
    }

    /// Audit D6a 8, 11, 6: Z takes out only what its layer sets; a default is a default; prose is no value.
    #[test]
    fn z_e_and_y_need_something_to_work_on() {
        let mut s = sample();
        select(&mut s, "bar.clock");
        assert_eq!(s.key(Key::Char('Z')), None);
        assert!(
            s.said
                .as_deref()
                .is_some_and(|m| m.contains("default already")),
            "{:?}",
            s.said
        );
        select(&mut s, "bar.rows_max");
        assert_eq!(
            s.key(Key::Char('Z')),
            None,
            "machine scope, set in the shared part only"
        );
        assert!(
            s.said
                .as_deref()
                .is_some_and(|m| m.contains("not set in config.toml [machine]")),
            "{:?}",
            s.said
        );
        select(&mut s, "log.level");
        assert_eq!(s.key(Key::Char('Z')), Some(Ask::Check));
        assert_eq!(s.pending_of("log.level").map(|p| p.to.clone()), Some(None));
        select(&mut s, "tmux.socket");
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(
            s.edit.as_deref(),
            Some(""),
            "no default: an empty value, not the registry's words"
        );
        s.key(Key::Esc);
        assert_eq!(s.key(Key::Char('E')), None);
        assert_eq!(s.key(Key::Char('y')), None);
        assert!(s.pending_of("tmux.socket").is_none());
    }

    /// Audit D6a 3: a key that local.toml or this machine's table sets is changed there, or the change would not show.
    #[test]
    fn a_change_goes_where_it_wins() {
        let mut local = ex(
            "bar.counts_fixed",
            Some(Json::Bool(true)),
            &["local.toml", "config.toml"],
        );
        local.machine = vec![false, false];
        let mut table = ex(
            "log.level",
            Some(Json::Str("warn".into())),
            &["config.toml"],
        );
        table.machine = vec![true];
        let part = ex(
            "poll.interval_ms",
            Some(Json::Int(900)),
            &["config.d/team.toml", "config.toml"],
        );
        let mut s = Settings::new(vec![local, table, part], Vec::new(), Section::Bar);
        select(&mut s, "bar.counts_fixed");
        assert_eq!(
            s.current().map(|f| (f.scope, f.source())),
            Some((Scope::Local, "local.toml".into()))
        );
        select(&mut s, "log.level");
        assert_eq!(
            s.current().map(|f| (f.scope, f.source())),
            Some((Scope::Machine, "machine table".into()))
        );
        select(&mut s, "poll.interval_ms");
        assert_eq!(
            s.current().map(Field::source).as_deref(),
            Some("config.d/team.toml")
        );
        assert_eq!(
            s.key(Key::Enter),
            None,
            "config.d wins over config.toml: refused"
        );
        assert!(
            s.said
                .as_deref()
                .is_some_and(|m| m.contains("change it there")),
            "{:?}",
            s.said
        );
        assert_eq!(s.key(Key::Char('E')), Some(Ask::Check), "E still overrides");
    }

    #[test]
    fn apply_waits_for_what_is_wrong_and_esc_asks_once() {
        let mut s = sample();
        s.key(Key::Enter);
        s.key(Key::Char('9'));
        s.key(Key::Enter);
        let e = Error::new(Code::ConfigInvalid, "must be 1 to 4").at("bar.rows_max");
        s.checked(Some(&e));
        assert_eq!(s.wrong(), 1);
        assert_eq!(s.key(Key::Char('A')), None);
        assert_eq!(s.said.as_deref(), Some("apply waits: 1 field is wrong"));
        // an error about no key marks every change, with what to do
        let e = Error::new(Code::ConfigInvalid, "no self.name").human("set it");
        s.checked(Some(&e));
        assert_eq!(s.pending[0].wrong.as_deref(), Some("no self.name · set it"));
        s.checked(None);
        assert_eq!(s.key(Key::Char('A')), Some(Ask::Apply));
        assert_eq!(s.key(Key::Esc), None, "pending: esc asks first");
        assert_eq!(s.key(Key::Esc), Some(Ask::Leave));
    }

    /// Audit D6a 2: after E on a field whose own file is read-only, its value can still be changed (in local.toml).
    #[test]
    fn a_locked_scope_is_read_only_and_e_overrides_locally() {
        let mut s = sample();
        s.locked = vec![(Scope::Machine, "set it in Home Manager".into())];
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.edit.as_deref(), Some("3"), "⏎ edits into local.toml");
        s.key(Key::Esc);
        assert!(s.edit.is_none() && s.pending.is_empty());
        assert_eq!(s.key(Key::Char(' ')), None);
        assert_eq!(s.key(Key::Char('E')), Some(Ask::Check));
        assert_eq!(
            s.pending_of("bar.rows_max").map(|p| p.scope),
            Some(Scope::Local)
        );
        s.key(Key::Enter);
        assert_eq!(s.edit.as_deref(), Some("3"), "the override can be edited");
        s.key(Key::Backspace);
        s.key(Key::Char('2'));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        let p = s.pending_of("bar.rows_max").cloned().expect("pending");
        assert_eq!((p.scope, p.to.as_deref()), (Scope::Local, Some("2")));
        assert_eq!(
            s.key(Key::Char('y')),
            Some(Ask::Copy(
                "programs.daneel.settings.bar.rows_max = 2;".into()
            ))
        );
    }

    #[test]
    fn the_plan_is_one_list_a_file() {
        let mut s = sample();
        s.key(Key::Char('E'));
        select(&mut s, "bar.clock");
        s.key(Key::Char(' '));
        select(&mut s, "log.level");
        s.key(Key::Char('Z'));
        let plan = s.plan();
        let of = |sc: Scope| -> Vec<&str> {
            plan.iter()
                .filter(|(x, _)| *x == sc)
                .flat_map(|(_, v)| v.iter().map(|(k, _)| k.as_str()))
                .collect()
        };
        assert_eq!(of(Scope::Local), ["bar.rows_max"], "E: local.toml");
        assert_eq!(of(Scope::Machine), ["bar.clock", "log.level"]);
    }

    #[test]
    fn the_nix_line_types_by_kind() {
        assert_eq!(
            edit::nix_setting("log.level", "debug"),
            "programs.daneel.settings.log.level = \"debug\";"
        );
        assert_eq!(
            edit::nix_setting("poll.interval_ms", "3000"),
            "programs.daneel.settings.poll.interval_ms = 3000;"
        );
        assert_eq!(
            edit::nix_setting("hosts.host-a.alias", "true"),
            "programs.daneel.settings.hosts.host-a.alias = \"true\";"
        );
        // a list: typed bare, written as Nix writes one (audit D6a 7)
        assert_eq!(
            edit::nix_setting("notify.on", "asks, error"),
            "programs.daneel.settings.notify.on = [ \"asks\" \"error\" ];"
        );
    }

    /// DECISION d6-write, audit D6a 1: the files are checked together; a wrong one and neither is written; two in one Apply.
    #[test]
    fn apply_writes_every_file_or_none() {
        let d = std::env::temp_dir().join(format!("dt-settings-apply-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("mkdir");
        let config = "[hosts.host-a]\n";
        std::fs::write(d.join("config.toml"), config).expect("write");
        let wrong = vec![
            (
                Scope::Local,
                vec![("log.level".to_owned(), Some("debug".to_owned()))],
            ),
            (
                Scope::Shared,
                vec![("poll.interval_ms".to_owned(), Some("-1".to_owned()))],
            ),
        ];
        let (written, failed) = apply(&d, &wrong);
        assert!(written.is_empty());
        assert_eq!(
            failed.expect("refused").path.as_deref(),
            Some("poll.interval_ms")
        );
        assert!(
            !d.join("local.toml").exists(),
            "the right file was not written either"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("config.toml")).expect("read"),
            config
        );
        let right = vec![
            (
                Scope::Local,
                vec![("log.level".to_owned(), Some("debug".to_owned()))],
            ),
            (
                Scope::Shared,
                vec![("poll.interval_ms".to_owned(), Some("3000".to_owned()))],
            ),
        ];
        let (written, failed) = apply(&d, &right);
        assert_eq!(written, [Scope::Local, Scope::Shared, Scope::Machine]);
        assert!(failed.is_none(), "{failed:?}");
        let local = std::fs::read_to_string(d.join("local.toml")).expect("read");
        let shared = std::fs::read_to_string(d.join("config.toml")).expect("read");
        assert!(local.contains("level = \"debug\""), "{local}");
        assert!(shared.contains("interval_ms = 3000"), "{shared}");
        // no self.name: the machine table cannot be written (audit D6a 4)
        assert_eq!(
            locked(&d).iter().map(|(s, _)| *s).collect::<Vec<_>>(),
            [Scope::Machine]
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Audit D6a 9, 10: after Apply the row is on a field, and what was written leaves the list even when the files no longer load.
    #[test]
    fn after_apply_the_row_and_the_list_are_right() {
        let mut s = sample();
        select(&mut s, "bar.clock");
        s.key(Key::Char(' '));
        s.applied(
            &[Scope::Shared, Scope::Machine],
            None,
            Some(vec![ex(
                "bar.rows_max",
                Some(Json::Int(3)),
                &["config.toml"],
            )]),
        );
        assert!(s.pending.is_empty());
        assert_eq!(s.row(), 0, "one row left");
        assert!(s.current().is_some());
        assert_eq!(s.reload, ["bar.clock"]);
        s.key(Key::Char(' '));
        s.applied(
            &[Scope::Shared, Scope::Machine],
            Some(&Error::new(Code::ConfigInvalid, "x")),
            None,
        );
        assert!(s.pending.is_empty(), "written: not pending again");
    }

    /// Re-review 3: local.toml written, config.toml failed: its changes stay pending, marked.
    #[test]
    fn a_half_written_apply_keeps_what_was_not() {
        let mut s = sample();
        select(&mut s, "bar.clock");
        s.key(Key::Char('E'));
        select(&mut s, "bar.rows_max");
        s.key(Key::Char(' '));
        s.key(Key::Enter);
        s.key(Key::Backspace);
        s.key(Key::Char('2'));
        s.key(Key::Enter);
        assert_eq!(s.pending.len(), 2);
        s.applied(
            &[Scope::Local],
            Some(&Error::new(Code::ConfigWrite, "disk full")),
            None,
        );
        assert_eq!(
            s.pending.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(),
            ["bar.rows_max"]
        );
        assert_eq!(s.pending[0].wrong.as_deref(), Some("disk full"));
        assert_eq!(
            s.said.as_deref(),
            Some("written, then: disk full · R reloads the service")
        );
    }

    /// Re-review 4: a config.d file's machine table goes after config.toml's: a machine change there would not show.
    #[test]
    fn a_machine_table_of_config_d_hides_config_toml() {
        let mut level = ex(
            "log.level",
            Some(Json::Str("warn".into())),
            &["config.d/team.toml"],
        );
        level.machine = vec![true];
        let mut s = Settings::new(vec![level], Vec::new(), Section::General);
        select(&mut s, "log.level");
        assert_eq!(
            s.current().map(Field::source).as_deref(),
            Some("config.d/team.toml [machine]")
        );
        assert_eq!(s.key(Key::Enter), None);
        assert!(
            s.said
                .as_deref()
                .is_some_and(|m| m.contains("change it there")),
            "{:?}",
            s.said
        );
        assert_eq!(s.key(Key::Char('Z')), None, "not config.toml's to take out");
        assert_eq!(s.key(Key::Char('E')), Some(Ask::Check));
    }

    /// A Apply that wrote nothing keeps its changes and says what is wrong.
    #[test]
    fn a_refused_apply_keeps_the_changes() {
        let mut s = sample();
        select(&mut s, "bar.clock");
        s.key(Key::Char(' '));
        let e = Error::new(Code::ConfigInvalid, "no").at("bar.clock");
        s.applied(&[], Some(&e), None);
        assert_eq!(s.pending.len(), 1);
        assert_eq!(s.wrong(), 1);
        assert_eq!(s.said.as_deref(), Some("nothing written: no"));
    }

    /// panel.keys.open is `Enter` in the default preset; `down` has its own `["n"]`; `up` has no value.
    fn keyed() -> Settings {
        Settings::new(
            vec![
                ex("panel.preset", None, &[]),
                ex("panel.keys.open", None, &[]),
                ex(
                    "panel.keys.down",
                    Some(Json::Array(vec![Json::Str("n".into())])),
                    &["local.toml"],
                ),
                ex("panel.keys.up", None, &[]),
                ex("panel.keys.seen", None, &[]),
                ex("keys.prefix.panel", None, &[]),
                ex("keys.prefix.next", None, &[]),
            ],
            Vec::new(),
            Section::Keys,
        )
    }

    /// K's keys check is of what Apply would give: a pending prefix key that takes another's default says so.
    #[test]
    fn a_pending_prefix_key_is_in_the_keys_check() {
        let mut s = keyed();
        assert_eq!(s.prefix_keys().keyless().count(), 0);
        s.import(&daneel_json::parse(r#"{"keys":{"prefix":{"panel":"a"}}}"#).expect("JSON"));
        assert_eq!(s.prefix_keys().keyless().collect::<Vec<_>>(), ["next"]);
    }

    fn capture_on(s: &mut Settings, key: &str) {
        select(s, key);
        s.key(Key::Enter);
        assert!(s.capture.is_some(), "{:?}", s.said);
        assert!(s.edit.is_none());
    }

    fn pend<'a>(s: &'a Settings, key: &str) -> Option<&'a str> {
        s.pending_of(key).and_then(|p| p.to.as_deref())
    }

    /// The Keys section with the five prefix keys, next given `x` in a file.
    fn prefixed() -> Settings {
        let mut rows: Vec<Explained> = ["panel", "back", "tab_menu", "palette"]
            .iter()
            .map(|a| ex(&format!("keys.prefix.{a}"), None, &[]))
            .collect();
        rows.push(ex(
            "keys.prefix.next",
            Some(Json::Str("x".into())),
            &["local.toml"],
        ));
        rows.push(ex("panel.keys.open", None, &[]));
        Settings::new(rows, Vec::new(), Section::Keys)
    }

    /// A prefix key is captured as the panel's are, one key: ⏎ takes it, written as typed; the five are what Apply would bind.
    #[test]
    fn a_prefix_key_is_captured() {
        let mut s = prefixed();
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Ctrl('g'));
        assert_eq!(
            s.prefix_claim(),
            Some((Claim::Free, Some("C-g".to_owned())))
        );
        let text = frame_rows(&s.render(120, 30));
        assert!(
            text.contains("panel  C-g") && text.contains("no other prefix action has C-g"),
            "{text}"
        );
        assert!(text.contains("⏎ take it  ⌫ none  esc keep"), "{text}");
        // one key: tab adds none
        s.key(Key::Tab);
        assert_eq!(s.capture.as_ref().map(|c| c.got.len()), Some(0));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        assert!(s.capture.is_none());
        assert_eq!(pend(&s, "keys.prefix.panel"), Some("C-g"));
        assert_eq!(s.prefix_keys().all().next(), Some(("panel", Some("C-g"))));
        // ⌫ is none
        capture_on(&mut s, "keys.prefix.back");
        s.key(Key::Char('q'));
        s.key(Key::Backspace);
        assert_eq!(pend(&s, "keys.prefix.back"), Some("none"));
        assert_eq!(s.prefix_keys().keyless().collect::<Vec<_>>(), ["back"]);
    }

    /// After an Apply of keys.prefix.* the footer says what tmux has: bound, a server without the bar, no server, or why not; with a file
    /// not written, Apply's own words.
    #[test]
    fn the_apply_of_a_prefix_key_says_what_tmux_has() {
        use daneel_client::prefix_keys::Outcome;
        let said =
            |failed, bound| keys_said("applied 1: keys.prefix.panel".to_owned(), failed, bound);
        assert_eq!(
            said(false, Ok(Outcome::Bound)),
            "applied 1: bound in tmux at once"
        );
        assert_eq!(
            said(false, Ok(Outcome::NotLoaded)),
            "applied 1 · the bar is not loaded in this tmux server: it binds them when it loads"
        );
        assert_eq!(
            said(false, Ok(Outcome::NoServer)),
            "applied 1 · no tmux server runs here: the bar binds them when it loads"
        );
        assert_eq!(
            said(false, Err("refused".to_owned())),
            "applied 1 · not bound in tmux: refused · daneel keys apply"
        );
        assert_eq!(
            said(true, Ok(Outcome::Bound)),
            "applied 1: keys.prefix.panel"
        );
    }

    /// esc after the key, or C-c before one, leaves everything as it was; a key that cannot be one is refused, and nothing is pending.
    #[test]
    fn esc_in_a_prefix_capture_changes_nothing() {
        let mut s = prefixed();
        let before = s.prefix_keys();
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Char('G'));
        s.key(Key::Esc);
        assert!(s.capture.is_none() && s.pending.is_empty());
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Ctrl('c'));
        assert!(s.capture.is_none() && s.pending.is_empty());
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Char('#'));
        assert!(matches!(s.prefix_claim(), Some((Claim::Unfit(_), None))));
        s.key(Key::Enter);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
        assert!(
            s.said
                .as_deref()
                .is_some_and(|w| w.contains("tried # · ✗ tmux gives this sign")),
            "{:?}",
            s.said
        );
        assert_eq!(s.prefix_keys(), before);
    }

    /// next's own x, taken by the panel: next gets none, written (two actions on one key would not load); a default taken needs nothing
    /// written, the other is left without one by the configuration's rule.
    #[test]
    fn a_prefix_key_taken_from_another() {
        let mut s = prefixed();
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Char('x'));
        assert_eq!(
            s.prefix_claim(),
            Some((Claim::Takes("next"), Some("x".to_owned())))
        );
        let text = frame_rows(&s.render(120, 30));
        assert!(
            text.contains("takes it from next") && text.contains("next is left with no key"),
            "{text}"
        );
        s.key(Key::Enter);
        assert_eq!(pend(&s, "keys.prefix.panel"), Some("x"));
        assert_eq!(pend(&s, "keys.prefix.next"), Some("none"));
        capture_on(&mut s, "keys.prefix.back");
        s.key(Key::Char('u'));
        assert_eq!(
            s.prefix_claim(),
            Some((Claim::Takes("tab_menu"), Some("u".to_owned())))
        );
        s.key(Key::Enter);
        assert_eq!(pend(&s, "keys.prefix.tab_menu"), None);
        assert_eq!(
            s.prefix_keys().keyless().collect::<Vec<_>>(),
            ["next", "tab_menu"]
        );
    }

    /// The clash check's lines, before anything is written: what the key hides in tmux now.
    #[test]
    fn a_prefix_capture_shows_the_clash_lines() {
        let mut s = prefixed();
        let bound = |key: &str, command: &str| daneel_client::prefix_keys::Bound {
            key: key.into(),
            repeat: false,
            note: String::new(),
            command: command.into(),
        };
        s.tmux = Some(daneel_client::prefix_keys::Server {
            prefix: "C-b".into(),
            table: vec![bound("m", "select-pane -m"), bound("y", "resize-pane -L")],
            ..Default::default()
        });
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Char('y'));
        let text = frame_rows(&s.render(140, 30));
        assert!(
            text.contains("⚠ prefix y (panel) shadows yours: resize-pane -L"),
            "{text}"
        );
        assert!(s.pending.is_empty(), "shown before anything is pending");
        s.key(Key::Esc);
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Char('m'));
        assert_eq!(
            s.prefix_clashes(),
            ["prefix m (panel) shadows tmux's own: select-pane -m"]
        );
        s.key(Key::Esc);
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Ctrl('b'));
        assert_eq!(
            s.prefix_clashes(),
            ["prefix C-b (panel) is your prefix key too: pressing it twice no longer sends it"]
        );
    }

    /// The five rows take the place of the note that they were Nix's; their apply word is at once, and an Apply of them asks no reload.
    #[test]
    fn the_prefix_rows_apply_at_once_and_no_reload() {
        let mut s = prefixed();
        select(&mut s, "keys.prefix.panel");
        let text = frame_rows(&s.render(220, 30));
        assert!(!text.contains("set in the Nix module"), "{text}");
        assert!(
            text.contains("keys.prefix.panel") && text.contains("apply: at once"),
            "{text}"
        );
        capture_on(&mut s, "keys.prefix.panel");
        s.key(Key::Char('G'));
        s.key(Key::Enter);
        let scope = s.pending[0].scope;
        s.applied(&[scope], None, None);
        assert!(s.reload.is_empty(), "{:?}", s.reload);
        assert!(s.pending.is_empty());
    }

    #[test]
    fn a_capture_takes_esc_and_enter_as_the_key_and_ctrl_c_cancels() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.paste("zzz");
        assert_eq!(
            s.capture.as_ref().unwrap().last,
            None,
            "a paste is not a key"
        );
        s.key(Key::Esc);
        assert_eq!(s.capture.as_ref().unwrap().last.as_deref(), Some("Esc"));
        s.key(Key::Esc);
        assert!(s.capture.is_none(), "esc keeps the old keys once captured");
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Enter);
        assert_eq!(s.capture.as_ref().unwrap().last.as_deref(), Some("Enter"));
        s.key(Key::Esc);
        capture_on(&mut s, "panel.keys.open");
        assert_eq!(
            s.key(Key::Ctrl('c')),
            None,
            "ctrl-c cancels, it does not leave"
        );
        assert!(s.capture.is_none() && s.pending.is_empty());
        for (k, name) in [
            (Key::Char(' '), "Space"),
            (Key::Ctrl('d'), "C-d"),
            (Key::BackTab, "BackTab"),
            (Key::Char('é'), "é"),
        ] {
            assert_eq!(key_name(k), name);
        }
    }

    #[test]
    fn a_locked_or_hidden_field_does_not_start_a_capture() {
        let mut s = keyed();
        s.locked = vec![
            (Scope::Machine, "set in Nix".to_owned()),
            (Scope::Local, "set in Nix".to_owned()),
        ];
        select(&mut s, "panel.keys.open");
        s.key(Key::Enter);
        assert!(s.capture.is_none());
        assert!(s.said.as_deref().is_some_and(|w| w.contains("read-only")));
    }

    /// Hand check: a default panel key on a linked config.toml could not be captured (⏎ said E, E said ⏎).
    #[test]
    fn a_locked_scope_with_a_writable_local_captures_and_edits_into_local() {
        {
            let scope = Scope::Machine;
            for via in [Key::Enter, Key::Char('E')] {
                let mut s = keyed();
                s.locked = vec![(scope, "set in Nix".to_owned())];
                select(&mut s, "panel.keys.up");
                s.key(via);
                assert!(s.capture.is_some(), "{scope:?} {via:?}: {:?}", s.said);
                s.key(Key::Char('p'));
                assert_eq!(s.key(Key::Enter), Some(Ask::Check), "{:?}", s.said);
                let p = s.pending_of("panel.keys.up").cloned().expect("pending");
                assert_eq!((p.scope, p.to.as_deref()), (Scope::Local, Some("p")));
            }
        }
        let mut s = sample();
        s.locked = vec![(Scope::Machine, "set in Nix".to_owned())];
        select(&mut s, "bar.rows_max");
        s.key(Key::Enter);
        assert_eq!(s.edit.as_deref(), Some("3"), "{:?}", s.said);
        s.key(Key::Char('4'));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        let p = s.pending_of("bar.rows_max").cloned().expect("pending");
        assert_eq!((p.scope, p.to.as_deref()), (Scope::Local, Some("34")));
    }

    #[test]
    fn both_locked_refuse_with_the_why() {
        let mut s = keyed();
        s.locked = vec![
            (Scope::Machine, "set in Nix".to_owned()),
            (Scope::Local, "local is linked".to_owned()),
        ];
        for via in [Key::Enter, Key::Char('E')] {
            select(&mut s, "panel.keys.up");
            s.key(via);
            assert!(s.capture.is_none() && s.edit.is_none());
            assert!(
                s.said
                    .as_deref()
                    .is_some_and(|w| w.contains("local is linked")),
                "{via:?} {:?}",
                s.said
            );
        }
    }

    #[test]
    fn the_note_of_a_locked_row_says_what_writes_local() {
        let mut s = keyed();
        s.locked = vec![(Scope::Machine, "set it in Home Manager".to_owned())];
        select(&mut s, "panel.keys.up");
        let t = screen_at(&s, 140, 45);
        assert!(
            t.contains("set in Nix · ⏎ or E writes local.toml · y copy as Nix"),
            "{t}"
        );
    }

    #[test]
    fn a_free_key_is_taken() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('o'));
        assert_eq!(s.claim(), Some((Claim::Free, None)));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        assert!(s.capture.is_none());
        assert_eq!(pend(&s, "panel.keys.open"), Some("o"));
        assert_eq!(s.pending.len(), 1);
    }

    #[test]
    fn a_key_of_the_preset_is_taken_from_it_with_one_change() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('/'));
        assert_eq!(s.claim(), Some((Claim::Takes("filter"), Some("filter"))));
        s.key(Key::Enter);
        assert_eq!(
            s.pending.len(),
            1,
            "filter has no value of its own to change"
        );
        assert_eq!(pend(&s, "panel.keys.open"), Some("/"));
    }

    #[test]
    fn a_key_of_an_own_value_is_taken_from_it_with_a_second_change() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('n'));
        assert_eq!(s.claim(), Some((Claim::Takes("down"), Some("down"))));
        s.key(Key::Enter);
        assert_eq!(pend(&s, "panel.keys.open"), Some("n"));
        assert_eq!(
            pend(&s, "panel.keys.down"),
            Some("[]"),
            "nothing is left: none, not unset (the preset's would come back; audit D6b 1)"
        );
        // with a second key left, the list stays
        let mut s = keyed();
        s.fields[2].value = Some("[\"n\", \"m\"]".to_owned());
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('n'));
        assert_eq!(s.claim(), Some((Claim::Takes("down"), None)));
        s.key(Key::Enter);
        assert_eq!(pend(&s, "panel.keys.down"), Some("m"));
        assert_eq!(
            s.keymap().find("m").map(daneel_core::keymap::name),
            Some("down")
        );
        assert_eq!(
            s.keymap().find("n").map(daneel_core::keymap::name),
            Some("open")
        );
    }

    #[test]
    fn a_key_that_cannot_be_one_is_refused() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Ctrl('h'));
        assert!(
            matches!(s.claim(), Some((Claim::Unfit(_), _))),
            "{:?}",
            s.claim()
        );
        assert_eq!(s.key(Key::Enter), None);
        assert!(s.pending.is_empty() && s.capture.is_some());
        assert!(s.said.is_some());
        s.key(Key::Tab);
        assert_eq!(
            s.capture.as_ref().unwrap().got.len(),
            0,
            "tab does not keep it either"
        );
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Enter);
        assert_eq!(s.claim(), Some((Claim::Already, None)));
    }

    #[test]
    fn tab_keeps_a_key_and_waits_for_another() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('o'));
        s.key(Key::Tab);
        assert_eq!(s.capture.as_ref().unwrap().got, ["o"]);
        assert_eq!(s.capture.as_ref().unwrap().last, None);
        s.key(Key::Char('O'));
        assert_eq!(s.claim(), Some((Claim::Free, None)));
        s.key(Key::Enter);
        assert_eq!(pend(&s, "panel.keys.open"), Some("[\"o\", \"O\"]"));
        assert_eq!(
            s.keymap().find("o").map(daneel_core::keymap::name),
            Some("open")
        );
    }

    #[test]
    fn backspace_gives_no_key_and_esc_keeps() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('o'));
        s.key(Key::Backspace);
        assert_eq!(pend(&s, "panel.keys.open"), Some("[]"));
        assert!(s.capture.is_none());
        assert_eq!(s.keymap().keyless().collect::<Vec<_>>(), ["open", "new"]);
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('o'));
        s.key(Key::Esc);
        assert!(s.capture.is_none() && s.pending.is_empty());
    }

    #[test]
    fn the_header_counts_own_keys_pending_included() {
        let mut s = keyed();
        assert_eq!(s.own_key_count(), 1);
        assert_eq!(s.preset_name(), "default");
        capture_on(&mut s, "panel.keys.up");
        s.key(Key::Char('K'));
        s.key(Key::Enter);
        assert_eq!(s.own_key_count(), 2);
        select(&mut s, "panel.preset");
        s.key(Key::Enter);
        for _ in 0.."default".len() {
            s.key(Key::Backspace);
        }
        for c in "vim".chars() {
            s.key(Key::Char(c));
        }
        s.key(Key::Enter);
        assert_eq!(s.preset_name(), "vim");
        let text = frame_rows(&s.render(120, 30));
        assert!(text.contains("preset vim + 2 own keys"), "{text}");
        assert!(!text.contains("set in the Nix module"), "{text}");
    }

    #[test]
    fn keys_as_text_and_back() {
        for keys in [
            vec!["a"],
            vec!["a", "b"],
            vec!["["],
            vec!["\""],
            vec!["\\", "\"x"],
            vec![],
        ] {
            let keys: Vec<String> = keys.into_iter().map(str::to_owned).collect();
            assert_eq!(key_list(&keys_text(&keys)), keys, "{}", keys_text(&keys));
        }
        assert_eq!(keys_text(&["a".to_owned()]), "a");
        assert_eq!(keys_text(&["[".to_owned()]), "[\"[\"]");
    }

    fn frame_rows(f: &daneel_term::Frame) -> String {
        daneel_lab::frame_text((0..f.height()).map(|y| f.row(y)))
    }

    /// Audit D6b 2: a key kept with tab leaves the other action's own keys too; and a locked other refuses the whole take (audit D6b 3).
    #[test]
    fn every_key_taken_leaves_the_others_and_a_locked_other_refuses_all() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('n'));
        s.key(Key::Tab);
        s.key(Key::Char('o'));
        assert_eq!(
            s.claim(),
            Some((Claim::Free, Some("down"))),
            "n, kept with tab, leaves down none: the screen says so"
        );
        s.key(Key::Enter);
        assert_eq!(pend(&s, "panel.keys.open"), Some("[\"n\", \"o\"]"));
        assert_eq!(pend(&s, "panel.keys.down"), Some("[]"), "n was down's own");
        let mut s = keyed();
        s.locked = vec![(Scope::Local, "read-only".to_owned())];
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('n'));
        s.key(Key::Enter);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
        assert!(s.said.is_some());
    }

    /// Two keys captured one after the other, each the only key of another action: the note names both, not the last one's only.
    #[test]
    fn the_capture_names_every_action_left_with_no_key() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('n'));
        s.key(Key::Tab);
        s.key(Key::Up);
        let mut left = s.left_keyless();
        left.sort_unstable();
        assert_eq!(left, ["down", "up"]);
        let t = frame_rows(&s.render(120, 30));
        assert!(
            t.contains("down, up are left with no key")
                || t.contains("up, down are left with no key"),
            "{t}"
        );
    }

    /// Audit: on a linked config.toml where `seen` has W as its own value, capturing W for `snooze` writes both into local.toml.
    #[test]
    fn a_capture_into_local_takes_the_key_from_a_locked_other_there_too() {
        let mut s = Settings::new(
            vec![
                ex("panel.preset", None, &[]),
                ex("panel.keys.snooze", None, &[]),
                ex(
                    "panel.keys.seen",
                    Some(Json::Str("W".into())),
                    &["config.toml"],
                ),
            ],
            Vec::new(),
            Section::Keys,
        );
        s.locked = vec![
            (Scope::Shared, "linked".to_owned()),
            (Scope::Machine, "linked".to_owned()),
        ];
        capture_on(&mut s, "panel.keys.snooze");
        s.key(Key::Char('W'));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check), "{:?}", s.said);
        let of = |k: &str| s.pending_of(k).map(|p| (p.scope, p.to.clone()));
        assert_eq!(
            of("panel.keys.snooze"),
            Some((Scope::Local, Some("W".into())))
        );
        assert_eq!(
            of("panel.keys.seen"),
            Some((Scope::Local, Some("[]".into())))
        );
    }

    /// Audit D6b 4: a key `[` alone, read from a file, is that key, not an empty list.
    #[test]
    fn a_bracket_key_is_read_as_itself() {
        let f = Field::of(ex(
            "panel.keys.filter",
            Some(Json::Str("[".into())),
            &["local.toml"],
        ));
        assert_eq!(key_list(f.value.as_deref().unwrap_or_default()), ["["]);
    }

    /// Audit D6b 1, on disk: down = ["n"] in the shared file under the machine-scoped key; taking n from it checks clean.
    #[test]
    fn taking_a_shared_own_key_checks_clean() {
        let d = std::env::temp_dir().join(format!("dt-settings-take-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("mkdir");
        // removed even when an expect below fails (re-review D6b 3)
        struct Gone(std::path::PathBuf);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _gone = Gone(d.clone());
        std::fs::write(d.join("config.toml"), "[panel.keys]\ndown = [\"n\"]\n").expect("write");
        std::fs::write(d.join("local.toml"), "[self]\nname = \"host-a\"\n").expect("write");
        let explained = daneel_core::config::Layers::load(&d)
            .and_then(|l| l.explain(None))
            .expect("explain");
        let mut s = Settings::new(explained, locked(&d), Section::Keys);
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('n'));
        s.key(Key::Enter);
        assert_eq!(pend(&s, "panel.keys.down"), Some("[]"));
        let e = check(&d, &s.plan());
        assert!(e.is_none(), "{e:?}");
    }
    fn screen(s: &Settings) -> String {
        screen_at(s, 120, 30)
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dt-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        d
    }

    fn type_in(s: &mut Settings, text: &str) {
        for c in text.chars() {
            s.key(Key::Char(c));
        }
    }

    fn screen_at(s: &Settings, w: usize, h: usize) -> String {
        let f = s.render(w, h);
        (0..f.height())
            .map(|y| {
                f.row(y)
                    .iter()
                    .filter(|c| c.ch != '\0')
                    .map(|c| c.ch)
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Hand check: K in the real popup showed nothing, with every key of the section listed.
    #[test]
    fn k_shows_the_keys_check_at_a_real_size_on_every_row() {
        let d = tmp("k-real");
        std::fs::write(d.join("local.toml"), "[self]\nname = \"host-a\"\n").expect("write");
        let mut s = Settings::new(
            daneel_core::config::Layers::load(&d)
                .and_then(|l| l.explain(None))
                .expect("explain"),
            Vec::new(),
            Section::Keys,
        );
        let n = s.shown().len();
        assert!(n >= 16, "{n}");
        s.locked = vec![(Scope::Machine, "set in Home Manager".to_owned())];
        for (w, h) in [
            (140, 45),
            (100, 30),
            (120, 24),
            (80, 24),
            (70, 20),
            (60, 18),
        ] {
            for row in 0..n {
                s.go(row);
                s.keys_check = true;
                let t = screen_at(&s, w, h);
                assert!(t.contains("keys check"), "{w}x{h} row {row}\n{t}");
                assert!(
                    t.contains("no key on two actions"),
                    "{w}x{h} row {row}\n{t}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Board 38 K: a block in the notes, in any section; esc hides it and does not leave.
    #[test]
    fn k_shows_the_keys_check_and_esc_hides_it() {
        let mut s = keyed();
        assert!(!screen(&s).contains("keys check\n"));
        s.key(Key::Char('K'));
        let t = screen(&s);
        assert!(t.contains("keys check"), "{t}");
        assert!(t.contains("✓ no key on two actions"), "{t}");
        assert_eq!(s.key(Key::Esc), None, "esc with the block shown hides it");
        assert!(!s.keys_check);
        s.key(Key::Char('K'));
        s.key(Key::Char('K'));
        assert!(!s.keys_check, "K again hides it");
        s.section = Section::Bar;
        s.key(Key::Char('K'));
        assert!(s.keys_check, "any section");
        assert_eq!(s.key(Key::Esc), None);
        assert_eq!(s.key(Key::Esc), Some(Ask::Leave));
    }

    /// The block is about the pending keymap: an action left without a key is a warning.
    #[test]
    fn the_keys_check_follows_what_is_pending() {
        let mut s = keyed();
        s.key(Key::Char('K'));
        capture_on(&mut s, "panel.keys.down");
        s.key(Key::Char('z'));
        s.key(Key::Backspace);
        assert_eq!(pend(&s, "panel.keys.down"), Some("[]"));
        let t = screen(&s);
        assert!(t.contains("⚠ no key: down"), "{t}");
    }

    #[test]
    fn e_and_p_ask_for_a_file_name() {
        let mut s = keyed();
        s.key(Key::Char('e'));
        assert_eq!(s.prompt, Some(Prompt::Export));
        assert_eq!(s.edit.as_deref(), Some(""), "it starts empty");
        assert!(screen(&s).contains("export keys to"));
        type_in(&mut s, "a/b.toml");
        s.key(Key::Backspace);
        s.paste("l\nignored");
        assert_eq!(
            s.key(Key::Enter),
            Some(Ask::Export(
                std::path::absolute("a/b.toml").expect("absolute")
            )),
            "a relative name is made whole (audit D6b2 2)"
        );
        assert_eq!((s.prompt, s.edit.as_deref()), (None, None));
        s.key(Key::Char('P'));
        assert_eq!(s.prompt, Some(Prompt::Import));
        type_in(&mut s, "in.toml");
        assert_eq!(
            s.key(Key::Enter),
            Some(Ask::Import(
                std::path::absolute("in.toml").expect("absolute")
            ))
        );
        // empty: nothing; esc: nothing, and the field's edit is not touched
        s.key(Key::Char('e'));
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!((s.prompt, s.edit.as_deref()), (None, None));
        s.key(Key::Char('e'));
        type_in(&mut s, "x");
        assert_eq!(s.key(Key::Esc), None);
        assert_eq!((s.prompt, s.edit.as_deref()), (None, None));
        assert!(s.pending.is_empty());
    }

    #[test]
    fn a_tilde_is_the_home_directory() {
        use std::ffi::OsStr;
        let home = Some(OsStr::new("/h"));
        assert_eq!(expand_home("~/k.toml", home), PathBuf::from("/h/k.toml"));
        assert_eq!(expand_home("~/k.toml", None), PathBuf::from("~/k.toml"));
        assert_eq!(expand_home("~k.toml", home), PathBuf::from("~k.toml"));
        assert_eq!(expand_home("/a/k.toml", home), PathBuf::from("/a/k.toml"));
    }

    #[test]
    fn e_and_p_do_nothing_outside_keys() {
        let mut s = sample();
        for c in ['e', 'P'] {
            assert_eq!(s.key(Key::Char(c)), None);
            assert_eq!((s.prompt, s.edit.as_deref()), (None, None));
        }
        // ⏎ on a field still edits it
        s.key(Key::Enter);
        assert!(s.edit.is_some() && s.prompt.is_none());
    }

    #[test]
    fn an_import_takes_the_preset_and_the_keys_and_counts_the_rest() {
        let tree = daneel_json::parse(
            r#"{"panel":{"preset":"vim","keys":{"open":"o","down":["n","["],"nope":"z","up":[1]},"size":"big"},"keys":{"prefix":{"next":"F5","back":["x"],"nope":"y"}},"log":{"level":"warn","x":{"y":1}},"hosts":{"h":{}}}"#,
        )
        .expect("JSON");
        let (changes, left) = import_changes(&tree);
        assert_eq!(
            changes,
            [
                ("panel.preset".to_owned(), "vim".to_owned()),
                ("panel.keys.open".to_owned(), "o".to_owned()),
                ("panel.keys.down".to_owned(), "[\"n\", \"[\"]".to_owned()),
                ("keys.prefix.next".to_owned(), "F5".to_owned()),
            ]
        );
        // nope (not a key), up (not words), size, back (not a word), prefix.nope, log.level, log.x.y
        assert_eq!(left, 7);
        let mut s = keyed();
        s.import(&tree);
        assert_eq!(pend(&s, "panel.preset"), Some("vim"));
        assert_eq!(pend(&s, "panel.keys.open"), Some("o"));
        assert_eq!(pend(&s, "panel.keys.down"), Some("[\"n\", \"[\"]"));
        assert_eq!(
            s.said.as_deref(),
            Some("imported 4 keys · 7 other settings left out (config import takes those)")
        );
        assert_eq!(import_changes(&Json::Int(1)), (Vec::new(), 1));
    }

    /// The popup loop's two: export writes a header and the TOML and never over a file; import of that file gives the same pending values.
    #[test]
    fn an_export_is_refused_over_a_file_and_an_import_reads_it_back() {
        let d = tmp("export");
        std::fs::write(
            d.join("config.toml"),
            "[panel]\npreset = \"vim\"\n[panel.keys]\nopen = \"o\"\ndown = [\"n\", \"j\"]\n",
        )
        .expect("write");
        std::fs::write(d.join("local.toml"), "[self]\nname = \"host-a\"\n").expect("write");
        let out = d.join("out.toml");
        let said = export_keys(&d, &out, true);
        assert_eq!(
            said,
            format!(
                "keys written to {} (pending changes are not in it: A applies them)",
                out.display()
            )
        );
        let text = std::fs::read_to_string(&out).expect("read");
        assert!(
            text.starts_with(
                "# daneel keys · exported from host-a · import with daneel config import\n"
            ),
            "{text}"
        );
        assert!(text.contains("preset = \"vim\"") && text.contains("down = [\"n\", \"j\"]"));
        let said = export_keys(&d, &out, false);
        assert_eq!(
            said,
            format!("{} is there already: nothing written", out.display())
        );
        assert_eq!(std::fs::read_to_string(&out).expect("read"), text);

        // into an empty configuration: the same values pending
        let e = tmp("import");
        std::fs::write(e.join("local.toml"), "[self]\nname = \"host-b\"\n").expect("write");
        let explained = daneel_core::config::Layers::load(&e)
            .and_then(|l| l.explain(None))
            .expect("explain");
        let mut s = Settings::new(explained, locked(&e), Section::Keys);
        import_keys(&mut s, &out);
        assert_eq!(pend(&s, "panel.preset"), Some("vim"), "{:?}", s.said);
        assert_eq!(pend(&s, "panel.keys.open"), Some("o"));
        assert_eq!(pend(&s, "panel.keys.down"), Some("[\"n\", \"j\"]"));
        assert!(
            s.said
                .as_deref()
                .is_some_and(|m| m.starts_with("imported 3 keys · 0 other settings")),
            "{:?}",
            s.said
        );
        assert_eq!(check(&e, &s.plan()).map(|e| e.message), None);
        assert_eq!(
            std::fs::read_to_string(e.join("config.toml")).unwrap_or_default(),
            ""
        );

        // a file that does not parse: its error, nothing pending
        let bad = e.join("bad.toml");
        std::fs::write(&bad, "[panel\n").expect("write");
        let mut t = Settings::new(
            daneel_core::config::Layers::load(&e)
                .and_then(|l| l.explain(None))
                .expect("explain"),
            Vec::new(),
            Section::Keys,
        );
        import_keys(&mut t, &bad);
        assert!(t.pending.is_empty() && t.said.is_some(), "{:?}", t.said);
        import_keys(&mut t, &e.join("missing.toml"));
        assert!(t.pending.is_empty() && t.said.is_some());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&e);
    }

    /// Audit D6b2 1, 3, 4: an imported key leaves the other actions' own values (checks clean on disk); a locked one refuses the whole
    /// import; what changes nothing is not counted; an export over a dangling link is refused and makes nothing there.
    #[test]
    fn an_import_leaves_the_others_and_counts_what_changes() {
        let d = tmp("import-others");
        std::fs::write(d.join("config.toml"), "[panel.keys]\ndown = [\"n\"]\n").expect("write");
        std::fs::write(d.join("local.toml"), "[self]\nname = \"host-a\"\n").expect("write");
        std::fs::write(d.join("in.toml"), "[panel.keys]\nopen = \"n\"\n").expect("write");
        let load = |d: &Path| {
            let e = daneel_core::config::Layers::load(d)
                .and_then(|l| l.explain(None))
                .expect("explain");
            Settings::new(e, locked(d), Section::Keys)
        };
        let tree = daneel_core::config::read_tree(&d.join("in.toml")).expect("read");
        let mut s = load(&d);
        s.import(&tree);
        assert_eq!(pend(&s, "panel.keys.open"), Some("n"));
        assert_eq!(pend(&s, "panel.keys.down"), Some("[]"), "n was down's own");
        assert!(
            s.said
                .as_deref()
                .is_some_and(|t| t.starts_with("imported 1 key · 1 other action loses a key ·")),
            "{:?}",
            s.said
        );
        let e = check(&d, &s.plan());
        assert!(e.is_none(), "{e:?}");
        // a locked other: nothing at all
        let mut s = load(&d);
        s.locked = vec![
            (Scope::Machine, "read-only".to_owned()),
            (Scope::Shared, "read-only".to_owned()),
        ];
        s.import(&tree);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
        assert!(
            s.said
                .as_deref()
                .is_some_and(|t| t.starts_with("nothing imported")),
            "{:?}",
            s.said
        );
        // an imported field that cannot change (no self.name: no machine table) changes nothing at all, the others neither
        let e = tmp("import-locked");
        std::fs::write(e.join("local.toml"), "[panel.keys]\ndown = [\"n\"]\n").expect("write");
        let mut s = load(&e);
        s.import(&tree);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
        assert!(
            s.said
                .as_deref()
                .is_some_and(|t| t.starts_with("nothing imported")),
            "{:?}",
            s.said
        );
        std::fs::remove_dir_all(&e).expect("rm");
        // the value in effect already: nothing counted
        std::fs::write(d.join("same.toml"), "[panel.keys]\ndown = [\"n\"]\n").expect("write");
        let mut s = load(&d);
        s.import(&daneel_core::config::read_tree(&d.join("same.toml")).expect("read"));
        assert!(
            s.said
                .as_deref()
                .is_some_and(|t| t.starts_with("imported 0 keys")),
            "{:?}",
            s.said
        );
        // a dangling link is a file that is there
        let link = d.join("link.toml");
        std::os::unix::fs::symlink(d.join("nowhere.toml"), &link).expect("symlink");
        let said = export_keys(&d, &link, false);
        assert!(
            said.ends_with("is there already: nothing written"),
            "{said}"
        );
        assert!(!d.join("nowhere.toml").exists());
        std::fs::remove_dir_all(&d).expect("rm");
    }

    fn add_start(offers: &[&str]) -> Settings {
        let mut s = table();
        s.offers = offers.iter().map(|o| (*o).to_owned()).collect();
        s.key(Key::Char('+'));
        s
    }

    /// Board 40: a name is the configuration's (lower-case letters, digits, -; 1 to 32), not a host; otherwise the flow stays on step 1.
    #[test]
    fn a_new_hosts_name_follows_the_rules() {
        let mut s = add_start(&[]);
        assert_eq!(s.adding.as_ref().map(|a| a.step), Some(1));
        let long = "x".repeat(33);
        for (typed, why) in [
            ("", "needs a name"),
            ("a b", "lower-case letters"),
            ("é", "lower-case letters"),
            ("Tab", "lower-case letters"),
            ("a_b", "lower-case letters"),
            ("-a", "lower-case letters"),
            ("<name>", "cannot start with <"),
            ("host-a", "is a host already"),
            (long.as_str(), "at most 32"),
        ] {
            s.adding.as_mut().expect("flow").name.clear();
            type_in(&mut s, typed);
            s.said = None;
            assert_eq!(s.key(Key::Enter), None);
            assert!(
                s.said.as_deref().is_some_and(|t| t.contains(why)),
                "{typed:?}: {:?}",
                s.said
            );
            assert_eq!(s.adding.as_ref().map(|a| a.step), Some(1), "{typed:?}");
        }
        s.adding.as_mut().expect("flow").name.clear();
        type_in(&mut s, &"y".repeat(32));
        s.key(Key::Enter);
        assert_eq!(s.adding.as_ref().map(|a| a.step), Some(2));
        let mut s = add_start(&[]);
        type_in(&mut s, "tab-1-x");
        s.key(Key::Backspace);
        s.key(Key::Enter);
        let a = s.adding.as_ref().expect("flow");
        assert_eq!(
            (a.step, a.name.as_str(), a.ssh.as_str()),
            (2, "tab-1-", "tab-1-")
        );
        // a pending host counts as one
        let mut s = add_start(&[]);
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        s.key(Key::Enter);
        s.key(Key::Enter);
        s.key(Key::Esc);
        s.key(Key::Char('+'));
        type_in(&mut s, "host-a");
        s.key(Key::Enter);
        assert_eq!(s.adding.as_ref().map(|a| a.step), Some(1));
    }

    fn no_hosts() -> Settings {
        Settings::new(
            vec![ex("hosts.<name>.alias", None, &[])],
            Vec::new(),
            Section::Hosts,
        )
    }

    /// Release check of 185f14b, D1: where Home Manager links the shared file, `+` names that file (it said config.toml for a config.json).
    #[test]
    fn adding_a_host_names_the_linked_file() {
        for (file, linked) in [
            ("config.json", true),
            ("config.toml", true),
            ("config.json", false),
        ] {
            let mut s = no_hosts();
            s.shared = file;
            let why = if linked {
                "set it in Home Manager (programs.daneel.settings)"
            } else {
                "change it there"
            };
            s.locked = vec![(Scope::Shared, why.to_owned())];
            s.key(Key::Char('+'));
            let said = s.said.clone().unwrap_or_default();
            assert!(
                said.contains(file)
                    && !said.contains(if file == "config.json" {
                        "config.toml"
                    } else {
                        "config.json"
                    }),
                "{said}"
            );
        }
    }

    /// F1: with 0 hosts `+` changed the title and footer only; name, ssh and deliver were typed blind.
    #[test]
    fn the_add_form_is_drawn_with_no_hosts_too() {
        let mut s = no_hosts();
        s.key(Key::Char('+'));
        type_in(&mut s, "hostb");
        let t = screen(&s);
        assert!(t.contains("add host  1 name hostb█"), "{t}");
        s.key(Key::Enter);
        let t = screen(&s);
        assert!(t.contains("2 ssh hostb█"), "{t}");
        assert!(t.contains("+hostb"), "the row being added: {t}");
        type_in(&mut s, "x");
        let t = screen(&s);
        assert!(t.contains("2 ssh x█"), "{t}");
        s.key(Key::Enter);
        let t = screen(&s);
        assert!(t.contains("3 deliver installed"), "{t}");
    }

    /// Audit B4: what is typed is in sight also where the line has no room for the steps before it, and with more hosts than rows.
    #[test]
    fn the_add_form_shows_what_is_typed_at_every_size() {
        for n in [0, 1, 3, 12, 40] {
            for (w, h) in [
                (140, 30),
                (120, 30),
                (90, 30),
                (90, 14),
                (64, 24),
                (50, 20),
                (40, 16),
            ] {
                let mut fields = vec![ex("hosts.<name>.alias", None, &[])];
                fields.extend((0..n).map(|i| {
                    let key = format!("hosts.box-{i:02}.enabled");
                    ex(&key, Some(Json::Bool(true)), &["config.toml"])
                }));
                let mut s = Settings::new(fields, Vec::new(), Section::Hosts);
                s.me = "host-a".to_owned();
                s.key(Key::Char('+'));
                assert_eq!(s.hosts().len(), n);
                let at = format!("{n} hosts, {w}x{h}");
                type_in(&mut s, "a-host-of-mine");
                let t = screen_at(&s, w, h);
                assert!(t.contains("of-mine█"), "{at}, the name:\n{t}");
                s.key(Key::Enter);
                type_in(&mut s, "a-host-of-mine.example.org");
                let t = screen_at(&s, w, h);
                assert!(t.contains("example.org█"), "{at}, ssh:\n{t}");
                s.key(Key::Enter);
                let t = screen_at(&s, w, h);
                assert!(t.contains("3 deliver installed"), "{at}, deliver:\n{t}");
            }
        }
    }

    /// Fidelity H2: with many hosts the cursor on a field under the table underflowed, the count line was written over a host row or the ssh
    /// offers, and the table did not scroll to the cursor's host.
    #[test]
    fn many_hosts_scroll_and_the_cursor_row_is_drawn() {
        for n in [0, 1, 3, 12, 24, 60] {
            for (w, h) in [
                (140, 30),
                (120, 30),
                (90, 24),
                (90, 14),
                (64, 24),
                (50, 20),
                (120, 12),
                (120, 10),
                (90, 8),
                (90, 6),
            ] {
                for adding in [false, true] {
                    let mut fields = vec![ex("hosts.<name>.alias", None, &[])];
                    fields.extend((0..n).map(|i| {
                        let key = format!("hosts.hh{i:02}.enabled");
                        ex(&key, Some(Json::Bool(true)), &["config.toml"])
                    }));
                    fields.push(ex(
                        "poll.interval_ms",
                        Some(Json::Int(2111)),
                        &["config.toml"],
                    ));
                    fields.push(ex(
                        "ssh.connect_timeout_ms",
                        Some(Json::Int(3222)),
                        &["config.toml"],
                    ));
                    let mut s = Settings::new(fields, Vec::new(), Section::Hosts);
                    s.me = "hh00".to_owned();
                    if adding {
                        s.key(Key::Char('+'));
                        type_in(&mut s, "zz");
                    }
                    let hosts: Vec<String> = s.hosts().iter().map(|h| (*h).to_owned()).collect();
                    for r in 0..s.rows() {
                        s.go(r);
                        let at = format!("{n} hosts, {w}x{h}, row {r}, adding {adding}");
                        let t = screen_at(&s, w, h);
                        // nothing over the hint lines or the footer; under 14 rows only that nothing panics
                        for l in t.lines().filter(|l| l.contains("esc cancel")) {
                            assert!(!l.contains("source"), "{at}, a header on it:\n{t}");
                        }
                        if h < 14 {
                            continue;
                        }
                        if !adding && r < hosts.len() && h > 14 {
                            assert!(t.contains("tab cell"), "{at}, no hint line:\n{t}");
                        }
                        if let Some(host) = hosts.get(r) {
                            assert!(t.contains(host.as_str()), "{at}, the host:\n{t}");
                        } else if !adding {
                            let v = ["2111", "3222"][r - hosts.len()];
                            assert!(t.contains(v), "{at}, the field:\n{t}");
                        }
                        if !adding
                            && r < hosts.len()
                            && hosts.iter().skip(1).any(|h| !t.contains(h.as_str()))
                        {
                            assert!(
                                [" more host", " host above", " hosts above"]
                                    .iter()
                                    .any(|c| t.contains(c)),
                                "{at}, hosts cut with no count:\n{t}"
                            );
                        }
                        for l in t.lines().filter(|l| l.contains('↓')) {
                            assert!(
                                !l.contains("hh") && !l.contains('—') && !l.contains("adding"),
                                "{at}, a count line over another text:\n{t}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Fidelity H3: `panel.keys.new` and seven more built actions had a key in the keymap and none in the registry, so `config set` said
    /// "unknown key" and rebinding their key warned with no way out. Every built action has its registry key; one not built has none.
    #[test]
    fn every_keymap_action_has_its_registry_key() {
        let mut seen = Vec::new();
        for (_, entries) in crate::help::SECTIONS {
            for e in *entries {
                let crate::help::K::Do(d) = e.keys else {
                    continue;
                };
                let name = daneel_core::keymap::name(d);
                seen.push(name);
                let said = daneel_core::action::ACTIONS
                    .iter()
                    .find(|x| x.id.strip_prefix("panel.") == Some(name));
                if let Some(x) = said {
                    // wake is not planned (README): not built either
                    let not =
                        x.summary.contains("not built yet") || x.summary.contains("not planned");
                    assert_eq!(!not, e.built, "{}", x.id);
                }
                let key = format!("panel.keys.{name}");
                assert_eq!(
                    keys::find(&key).is_some(),
                    e.built,
                    "{key}, built: {}",
                    e.built
                );
            }
        }
        for name in daneel_core::keymap::names() {
            if !seen.contains(&name) {
                assert!(
                    keys::find(&format!("panel.keys.{name}")).is_some(),
                    "{name}"
                );
            }
        }
        for k in keys::ALL
            .iter()
            .filter(|k| k.name.starts_with("panel.keys."))
        {
            let name = &k.name["panel.keys.".len()..];
            assert!(
                daneel_core::keymap::names().any(|n| n == name),
                "{}",
                k.name
            );
        }
    }

    /// Fidelity H4: this machine's on, ssh and deliver are built in. Its row said `off` where the file said so while the refusal said `on`, and
    /// E, Z, y and I still acted on its cells; every key refuses them with one reason, only the alias is editable.
    #[test]
    fn this_machines_cells_are_refused_by_every_key_and_it_reads_on() {
        let mut s = hosts_in(&[
            (
                "hosts.host-a.alias",
                Some(Json::Str("mine".into())),
                &["config.toml"],
                false,
            ),
            (
                "hosts.host-a.enabled",
                Some(Json::Bool(true)),
                &["config.toml"],
                false,
            ),
            (
                "hosts.host-a.ssh",
                Some(Json::Str("host-a.example.org".into())),
                &["config.toml"],
                false,
            ),
            (
                "hosts.host-a.deliver",
                Some(Json::Str("streamed".into())),
                &["config.toml"],
                false,
            ),
            (
                "hosts.host-b.enabled",
                Some(Json::Bool(true)),
                &["config.toml"],
                false,
            ),
        ]);
        s.me = "host-a".to_owned();
        s.set_order(vec!["host-a".to_owned(), "host-b".to_owned()]);
        assert_eq!(s.host_at(), Some("host-a"));
        let shown = screen_at(&s, 140, 30);
        let line = shown
            .lines()
            .find(|l| l.contains("host-a") && l.contains("mine"))
            .expect("its row");
        assert!(!line.contains(" off"), "its on is built in:\n{line}");
        assert!(line.contains(" on "), "{line}");
        for cell in 1..4 {
            for k in [
                Key::Char('E'),
                Key::Char('Z'),
                Key::Char('y'),
                Key::Char('I'),
                Key::Enter,
                Key::Char(' '),
            ] {
                s.cell = cell;
                s.said = None;
                let ask = s.key(k);
                assert!(
                    ask.is_none() && s.pending.is_empty(),
                    "cell {cell}, {k:?}: {ask:?}"
                );
                assert!(
                    s.said
                        .as_deref()
                        .is_some_and(|t| t.contains("is this machine")),
                    "cell {cell}, {k:?}: {:?}",
                    s.said
                );
            }
        }
        // its alias stays editable
        s.cell = 0;
        s.said = None;
        s.key(Key::Enter);
        assert!(s.edit.is_some(), "{:?}", s.said);
        s.key(Key::Esc);
        // X: its table is in a file, and the line says what goes
        s.said = None;
        assert_eq!(s.key(Key::Char('X')), Some(Ask::Check));
        assert!(
            s.said
                .as_deref()
                .is_some_and(|t| t.contains("this machine") && t.contains("removes")),
            "{:?}",
            s.said
        );
    }

    /// Second audit N1: this machine switched off in a file is off (nothing polls it), so its row says so and can be switched on there.
    #[test]
    fn this_machine_switched_off_says_so_and_is_switched_on() {
        let mut s = hosts_in(&[
            (
                "hosts.host-a.enabled",
                Some(Json::Bool(false)),
                &["config.toml"],
                false,
            ),
            (
                "hosts.host-b.enabled",
                Some(Json::Bool(true)),
                &["config.toml"],
                false,
            ),
        ]);
        s.me = "host-a".to_owned();
        s.set_order(vec!["host-a".to_owned(), "host-b".to_owned()]);
        let row = |s: &Settings| {
            let t = screen_at(s, 140, 30);
            t.lines()
                .find(|l| l.contains("built in"))
                .expect("its row")
                .to_owned()
        };
        assert!(row(&s).contains(" off "), "{}", row(&s));
        s.cell = CELLS.iter().position(|c| *c == "enabled").expect("cell");
        assert_eq!(s.key(Key::Char(' ')), Some(Ask::Check), "{:?}", s.said);
        assert_eq!(s.pending.len(), 1);
        assert_eq!(s.pending[0].to.as_deref(), Some("true"));
        assert!(row(&s).contains(" on "), "{}", row(&s));
    }

    /// Fidelity H5: nothing else on the hosts screen says that tab moves between the cells.
    #[test]
    fn the_hosts_hint_says_tab_moves_between_cells() {
        let s = table();
        assert!(screen_at(&s, 140, 30).contains("tab cell"));
    }

    /// Fidelity H6: in Settings > keys at 120x30 the rows of what is not built were cut with no count (wake was missing, no "more" line).
    #[test]
    fn cut_keys_rows_say_how_many_are_left() {
        for (w, h) in [(140, 40), (120, 30), (100, 30), (90, 24), (64, 24)] {
            let fields: Vec<Explained> = keys::ALL
                .iter()
                .filter(|k| k.name.starts_with("panel.keys.") || k.name == "panel.preset")
                .map(|k| ex(k.name, None, &[]))
                .collect();
            let n = fields.len();
            let mut s = Settings::new(fields, Vec::new(), Section::Keys);
            for r in [0, n / 2, n - 1] {
                s.go(r);
                let t = screen_at(&s, w, h);
                assert!(
                    t.contains("wake") || t.contains(" more"),
                    "{w}x{h}, row {r}: rows cut with no count:\n{t}"
                );
            }
        }
    }

    /// Fidelity H6: the count is exact: the rows drawn and the rows it says are cut make all of them, the actions not built among them.
    #[test]
    fn the_keys_count_is_exact() {
        let all: Vec<&str> = keys::ALL
            .iter()
            .map(|k| k.name)
            .filter(|n| n.starts_with("panel.keys.") || *n == "panel.preset")
            .collect();
        let unbuilt: Vec<String> = daneel_core::keymap::names()
            .filter(|n| keys::find(&format!("panel.keys.{n}")).is_none())
            .map(|n| format!("panel.keys.{n}"))
            .collect();
        assert!(!unbuilt.is_empty());
        // fewer fields: the ones that fit while the actions not built do not are where the count goes missing
        for take in [all.len(), 18, 14, 10, 6] {
            let fields: Vec<Explained> = all[..take].iter().map(|k| ex(k, None, &[])).collect();
            let names: Vec<String> = fields
                .iter()
                .map(|e| e.key.clone())
                .chain(unbuilt.iter().cloned())
                .collect();
            let s = Settings::new(fields, Vec::new(), Section::Keys);
            for (w, h) in [(120, 30), (140, 24), (100, 20), (120, 18)] {
                let t = screen_at(&s, w, h);
                let drawn = names
                    .iter()
                    .filter(|n| {
                        t.lines()
                            .filter(|l| !l.contains('↓'))
                            .any(|l| l.split_whitespace().any(|x| x == n.as_str()))
                    })
                    .count();
                let more = t
                    .lines()
                    .find_map(|l| {
                        let r = l.split("↓ ").nth(1)?;
                        r.split_whitespace().next()?.parse::<usize>().ok()
                    })
                    .unwrap_or(0);
                assert_eq!(drawn + more, names.len(), "{take} fields, {w}x{h}:\n{t}");
            }
        }
    }

    /// Fidelity H6: a source that does not fit is a whole shorter word, never `config…`.
    #[test]
    fn a_source_that_does_not_fit_is_a_shorter_whole_word() {
        let mut s = Settings::new(
            vec![
                ex(
                    "panel.preset",
                    Some(Json::Str("vim".into())),
                    &["config.toml"],
                ),
                ex(
                    "panel.keys.down",
                    Some(Json::Str("u".into())),
                    &["local.toml"],
                ),
            ],
            Vec::new(),
            Section::Keys,
        );
        s.go(0);
        let t = screen_at(&s, 100, 30);
        assert!(!t.contains("config…") && !t.contains("local.…"), "{t}");
        assert!(t.contains("config ") || t.contains("config.toml"), "{t}");
    }

    /// F1: the ssh line starts as the name, unseen: the first typed character replaces it (a selection's rule); Backspace, Enter and the
    /// arrows keep it. One rule with hosts present too. Any other edit of this popup appends to its value: that is the rule of a stored value.
    #[test]
    fn the_first_character_replaces_the_ssh_prefill_and_other_keys_keep_it() {
        for with_hosts in [false, true] {
            let start = || {
                let mut s = if with_hosts {
                    add_start(&["box-1"])
                } else {
                    no_hosts()
                };
                if !with_hosts {
                    s.key(Key::Char('+'));
                }
                type_in(&mut s, "hostb");
                s.key(Key::Enter);
                s
            };
            let ssh = |s: &Settings| s.adding.as_ref().map(|a| a.ssh.clone());
            let mut s = start();
            type_in(&mut s, "hosta.invalid");
            assert_eq!(ssh(&s).as_deref(), Some("hosta.invalid"), "{with_hosts}");
            let mut s = start();
            s.key(Key::Backspace);
            assert_eq!(ssh(&s).as_deref(), Some("host"), "{with_hosts}");
            type_in(&mut s, "z");
            assert_eq!(ssh(&s).as_deref(), Some("hostz"), "touched: appends");
            let mut s = start();
            s.key(Key::Left);
            type_in(&mut s, "z");
            assert_eq!(ssh(&s).as_deref(), Some("hostbz"), "an arrow keeps it");
            let mut s = start();
            s.key(Key::Enter);
            assert_eq!(
                s.adding.as_ref().map(|a| (a.step, a.ssh.as_str())),
                Some((3, "hostb"))
            );
            let mut s = start();
            s.paste("pasted.example.org");
            assert_eq!(
                ssh(&s).as_deref(),
                Some("pasted.example.org"),
                "a paste replaces too"
            );
        }
        let mut s = no_hosts();
        s.key(Key::Char('+'));
        type_in(&mut s, "hostb");
        s.key(Key::Enter);
        let at = |s: &Settings| {
            let f = s.render(120, 30);
            let (y, x) = (0..f.height())
                .find_map(|y| {
                    let row: String = f.row(y).iter().map(|c| c.ch).collect();
                    row.find("2 ssh ").map(|x| (y, x + 6))
                })
                .expect("the ssh step line");
            let st = f.row(y)[x].style;
            (st.fg, st.attrs)
        };
        let (dim, head) = (crate::view::dim_style(), crate::view::head_style());
        assert_eq!(at(&s), (dim.fg, dim.attrs), "the prefill is dim");
        type_in(&mut s, "q");
        assert_eq!(at(&s), (head.fg, head.attrs), "typed text is not");
    }

    /// `+` does nothing outside the table, while searching or typing.
    /// Release check of f893cde: who writes the file decides the words, and the column has them whole.
    #[test]
    fn a_locked_file_is_said_as_what_it_is() {
        for (why, column, note) in [
            (
                "set it in Home Manager",
                " nix ",
                "set in Nix · ⏎ or E writes local.toml · y copy as Nix",
            ),
            (
                "change it there",
                " read-only ",
                "read-only here · ⏎ or E writes local.toml",
            ),
        ] {
            let mut s = keyed();
            s.locked = vec![(Scope::Machine, why.to_owned())];
            select(&mut s, "panel.keys.open");
            for w in [100, 140] {
                let t = screen_at(&s, w, 45);
                assert!(
                    t.contains(column) && t.contains(note.split(" · y").next().unwrap_or(note)),
                    "{w}:\n{t}"
                );
                assert!(
                    !t.contains("read-on…") && (why.contains("Home") || !t.contains("Nix ·")),
                    "{w}:\n{t}"
                );
            }
        }
    }

    #[test]
    fn plus_is_for_the_table_only() {
        let mut s = table();
        s.section = Section::General;
        s.key(Key::Char('+'));
        assert!(s.adding.is_none());
        let mut s = table();
        s.key(Key::Char('/'));
        s.key(Key::Char('+'));
        assert!(s.adding.is_none());
        assert_eq!(s.search.as_deref(), Some("+"));
        for (why, says) in [
            (
                "set it in Home Manager",
                "programs.daneel.settings.hosts.NAME.ssh",
            ),
            ("change it there", "add the host by hand"),
        ] {
            let mut s = table();
            s.locked = vec![(Scope::Shared, why.to_owned())];
            s.key(Key::Char('+'));
            assert!(s.adding.is_none());
            let said = s.said.as_deref().unwrap_or_default();
            assert!(said.contains(says) && !said.contains("--"), "{said}");
        }
    }

    /// The ssh line starts as the name; the offers are the caller's names that are not hosts; up and down choose, typing leaves the choice.
    #[test]
    fn the_ssh_step_offers_names_that_are_not_hosts() {
        let mut s = add_start(&["host-a", "box-1", "box-2"]);
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        assert_eq!(s.offers_now(), ["box-1", "box-2"], "host-a is a host");
        let ssh = |s: &Settings| s.adding.as_ref().map(|a| (a.ssh.clone(), a.offer));
        assert_eq!(ssh(&s), Some(("tablet".to_owned(), usize::MAX)));
        s.key(Key::Down);
        assert_eq!(ssh(&s), Some(("box-1".to_owned(), 0)));
        s.key(Key::Down);
        s.key(Key::Down);
        assert_eq!(ssh(&s), Some(("box-1".to_owned(), 0)), "wraps");
        s.key(Key::Up);
        assert_eq!(ssh(&s), Some(("box-2".to_owned(), 1)));
        type_in(&mut s, "x");
        assert_eq!(ssh(&s), Some(("box-2x".to_owned(), usize::MAX)));
        let f = s.render(140, 30);
        let text = (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("offers  box-1   box-2"), "{text}");
        for _ in 0..6 {
            s.key(Key::Backspace);
        }
        assert_eq!(s.key(Key::Enter), None);
        assert!(
            s.said.as_deref().is_some_and(|t| t.contains("ssh needs")),
            "{:?}",
            s.said
        );
        assert_eq!(s.adding.as_ref().map(|a| a.step), Some(2));
        // none to offer: the arrows do nothing
        let mut s = add_start(&[]);
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        s.key(Key::Down);
        assert_eq!(ssh(&s), Some(("tablet".to_owned(), usize::MAX)));
    }

    #[test]
    fn the_deliver_step_cycles_the_registry_words() {
        let mut s = add_start(&[]);
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        s.key(Key::Enter);
        let at = |s: &Settings| s.adding.as_ref().map(|a| Settings::deliver_word(a.deliver));
        assert_eq!(s.adding.as_ref().map(|a| a.step), Some(3));
        assert_eq!(at(&s), Some("installed"), "the default first");
        s.key(Key::Char(' '));
        assert_eq!(at(&s), Some("streamed"));
        s.key(Key::Char(' '));
        assert_eq!(at(&s), Some("installed"));
        s.key(Key::Up);
        assert_eq!(at(&s), Some("streamed"));
        s.key(Key::Down);
        assert_eq!(at(&s), Some("installed"));
    }

    fn added(deliver_streamed: bool) -> Settings {
        let mut s = add_start(&["box-1"]);
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        s.key(Key::Down);
        s.key(Key::Enter);
        if deliver_streamed {
            s.key(Key::Char(' '));
        }
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        s
    }

    #[test]
    fn an_add_makes_two_or_three_shared_changes_and_esc_drops_them() {
        let s = added(false);
        let got: Vec<(&str, Option<&str>, Scope)> = s
            .pending
            .iter()
            .map(|p| (p.key.as_str(), p.to.as_deref(), p.scope))
            .collect();
        assert_eq!(
            got,
            [
                ("hosts.tablet.ssh", Some("box-1"), Scope::Shared),
                ("hosts.tablet.enabled", Some("false"), Scope::Shared),
            ],
            "deliver is the default: not written"
        );
        assert_eq!(s.adding.as_ref().map(|a| a.step), Some(4));
        assert_eq!(s.hosts().last(), Some(&"tablet"));
        assert!(!s.filed("tablet"));
        assert_eq!(s.being_added(), 1);
        let f = s.render(140, 30);
        let text = (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            text.contains("4 doctor: A apply, then D · on stays off until you turn it on"),
            "{text}"
        );
        assert!(text.contains("+tablet"), "{text}");
        assert!(text.contains("3 hosts + 1 being added"), "{text}");
        assert!(text.contains("adding"), "{text}");
        let mut s = added(true);
        let keys: Vec<&str> = s.pending.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "hosts.tablet.ssh",
                "hosts.tablet.deliver",
                "hosts.tablet.enabled"
            ]
        );
        assert_eq!(s.pending[1].to.as_deref(), Some("streamed"));
        // a cell of the new host is edited like another's
        s.cell = 0;
        s.key(Key::Enter);
        type_in(&mut s, "tb");
        s.key(Key::Enter);
        assert!(s.pending_of("hosts.tablet.alias").is_some(), "{:?}", s.said);
        // esc at step 4 drops the add
        assert_eq!(s.key(Key::Esc), Some(Ask::Check));
        assert!(
            s.pending.is_empty() && s.adding.is_none(),
            "{:?}",
            s.pending
        );
        assert_eq!(s.hosts(), ["host-b", "host-a", "host-c"]);
        // esc at an earlier step: nothing was made
        let mut s = add_start(&[]);
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        assert_eq!(s.key(Key::Esc), Some(Ask::Check));
        assert!(s.pending.is_empty() && s.adding.is_none());
    }

    #[test]
    fn d_asks_for_the_doctor_of_a_written_host_only() {
        let mut s = table();
        s.go(1);
        assert_eq!(
            s.key(Key::Char('D')),
            Some(Ask::Doctor("host-a".to_owned()))
        );
        let mut s = added(false);
        assert_eq!(s.host_at(), Some("tablet"));
        assert_eq!(s.key(Key::Char('D')), None);
        assert_eq!(
            s.said.as_deref(),
            Some("tablet is not written yet: A apply, then D")
        );
        let mut s = table();
        s.section = Section::General;
        assert_eq!(s.key(Key::Char('D')), None);
    }

    #[test]
    fn the_doctor_summary_counts_ok_need_a_person_and_optional_lines() {
        let text = "ok    host-a: agent 0.1, tmux 3.7b\nFAIL  host-b: no route\n      for you to do: start it\nwarn  keys: x\nok    host-c: agent 0.1, tmux 3.7b\n";
        assert_eq!(
            doctor_summary(text),
            "4 checks · 2 ok · 1 needs a person · 1 optional"
        );
        assert_eq!(
            doctor_summary(""),
            "0 checks · 0 ok · 0 need a person · 0 optional"
        );
    }

    #[test]
    fn x_marks_a_host_for_removal_and_u_takes_it_back() {
        let mut s = table();
        s.go(2);
        assert_eq!(s.key(Key::Char('X')), Some(Ask::Check));
        let p = &s.pending[0];
        assert_eq!(
            (p.key.as_str(), p.to.as_deref(), p.scope),
            ("hosts.host-c", None, Scope::Shared)
        );
        assert!(s.removing("host-c"));
        let text = screen(&s);
        assert!(text.contains("− host-c"), "{text}");
        assert!(text.contains("● hosts.host-c  table →"), "{text}");
        assert!(text.contains("(removed)"), "{text}");
        // its cells are not edited meanwhile
        s.key(Key::Enter);
        assert!(
            s.edit.is_none()
                && s.said
                    .as_deref()
                    .is_some_and(|t| t.contains("marked for removal"))
        );
        assert_eq!(s.key(Key::Char('X')), None);
        assert_eq!(s.pending.len(), 1);
        assert_eq!(s.key(Key::Char('u')), Some(Ask::Check));
        assert!(s.pending.is_empty() && !s.removing("host-c"));
    }

    #[test]
    fn x_on_a_host_in_two_files_is_refused_and_on_a_pending_one_drops_it() {
        let mut s = Settings::new(
            vec![
                ex(
                    "hosts.host-b.ssh",
                    Some(Json::Str("b".into())),
                    &["config.toml"],
                ),
                ex(
                    "hosts.host-b.alias",
                    Some(Json::Str("hb".into())),
                    &["local.toml"],
                ),
            ],
            Vec::new(),
            Section::Hosts,
        );
        assert_eq!(s.key(Key::Char('X')), None);
        assert!(s.pending.is_empty());
        assert_eq!(
            s.said.as_deref(),
            Some("host-b is set in more than one file: remove it in each with daneel config unset")
        );
        let mut s = added(false);
        s.go(3);
        assert_eq!(s.key(Key::Char('X')), Some(Ask::Check));
        assert!(s.pending.is_empty() && s.adding.is_none());
        assert_eq!(s.hosts().len(), 3);
        // a read-only file refuses
        let mut s = table();
        s.locked = vec![(Scope::Shared, "linked".to_owned())];
        s.go(2);
        assert_eq!(s.key(Key::Char('X')), None);
        assert!(s.pending.is_empty());
    }

    fn on_disk(d: &Path) -> Settings {
        let explained = daneel_core::config::Layers::load(d)
            .and_then(|l| l.explain(None))
            .expect("explain");
        let mut s = Settings::new(explained, locked(d), Section::Hosts);
        s.offers = vec!["tablet".to_owned()];
        s
    }

    /// Board 40 on disk: an add, then Apply, writes the table; an X, then Apply, takes it out; the dry check is clean both times.
    #[test]
    fn an_add_and_a_removal_are_written_and_check_clean() {
        let d = tmp("addremove");
        std::fs::write(d.join("config.toml"), "[hosts.host-a]\nssh = \"host-a\"\n").expect("write");
        let mut s = on_disk(&d);
        s.key(Key::Char('+'));
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        s.key(Key::Enter);
        s.key(Key::Char(' '));
        s.key(Key::Enter);
        assert!(check(&d, &s.plan()).is_none(), "{:?}", check(&d, &s.plan()));
        let (written, failed) = apply(&d, &s.plan());
        assert!(failed.is_none(), "{failed:?}");
        s.applied(
            &written,
            None,
            daneel_core::config::Layers::load(&d)
                .and_then(|l| l.explain(None))
                .ok(),
        );
        assert!(
            s.pending.is_empty() && s.adding.is_none(),
            "{:?}",
            s.pending
        );
        let text = std::fs::read_to_string(d.join("config.toml")).expect("read");
        assert!(text.contains("[hosts.tablet]"), "{text}");
        assert!(text.contains("ssh = \"tablet\""), "{text}");
        assert!(text.contains("deliver = \"streamed\""), "{text}");
        assert!(text.contains("enabled = false"), "{text}");
        assert!(s.filed("tablet"), "the row is a written host now");
        // X on it
        let row = s.hosts().iter().position(|h| *h == "tablet").expect("row");
        s.go(row);
        assert_eq!(s.key(Key::Char('X')), Some(Ask::Check));
        assert_eq!(
            s.plan(),
            [(Scope::Shared, vec![("hosts.tablet".to_owned(), None)])]
        );
        assert!(check(&d, &s.plan()).is_none(), "{:?}", check(&d, &s.plan()));
        let (written, failed) = apply(&d, &s.plan());
        assert!(failed.is_none(), "{failed:?}");
        s.applied(
            &written,
            None,
            daneel_core::config::Layers::load(&d)
                .and_then(|l| l.explain(None))
                .ok(),
        );
        let text = std::fs::read_to_string(d.join("config.toml")).expect("read");
        assert!(!text.contains("tablet"), "{text}");
        assert!(text.contains("[hosts.host-a]"), "{text}");
        assert_eq!(s.hosts(), ["host-a"]);
        std::fs::remove_dir_all(&d).expect("rm");
    }

    fn hosts_in(files: &[(&str, Option<Json>, &[&str], bool)]) -> Settings {
        let explained = files
            .iter()
            .map(|(k, v, from, machine)| {
                let mut e = ex(k, v.clone(), from);
                e.machine = vec![*machine; from.len()];
                e
            })
            .collect();
        Settings::new(explained, Vec::new(), Section::Hosts)
    }

    fn edit_alias(s: &mut Settings) {
        s.cell = 0;
        s.key(Key::Enter);
        type_in(s, "hb");
        s.key(Key::Enter);
    }

    /// Audit 1: a cell the host's file does not have goes where the host lives, never to config.toml for every machine.
    #[test]
    fn a_new_cell_goes_where_its_host_lives() {
        let ssh = Some(Json::Str("b".into()));
        let mut s = hosts_in(&[("hosts.host-b.ssh", ssh.clone(), &["local.toml"], false)]);
        edit_alias(&mut s);
        assert_eq!(s.pending.len(), 1, "{:?}", s.said);
        assert_eq!(
            (s.pending[0].key.as_str(), s.pending[0].scope),
            ("hosts.host-b.alias", Scope::Local)
        );
        let mut s = hosts_in(&[("hosts.host-b.ssh", ssh.clone(), &["config.toml"], true)]);
        edit_alias(&mut s);
        assert_eq!(s.pending[0].scope, Scope::Machine, "{:?}", s.said);
        let mut s = hosts_in(&[("hosts.host-b.ssh", ssh.clone(), &["config.toml"], false)]);
        edit_alias(&mut s);
        assert_eq!(s.pending[0].scope, Scope::Shared);
        let mut s = hosts_in(&[("hosts.host-b.ssh", ssh.clone(), &["config.d/x.toml"], false)]);
        edit_alias(&mut s);
        assert!(s.pending.is_empty());
        assert!(
            s.said.as_deref().is_some_and(|t| t.contains("config.d")),
            "{:?}",
            s.said
        );
        let mut s = hosts_in(&[
            ("hosts.host-b.ssh", ssh, &["config.toml"], false),
            (
                "hosts.host-b.enabled",
                Some(Json::Bool(false)),
                &["local.toml"],
                false,
            ),
        ]);
        edit_alias(&mut s);
        assert!(s.pending.is_empty());
        assert!(
            s.said
                .as_deref()
                .is_some_and(|t| t.contains("more than one file")),
            "{:?}",
            s.said
        );
        // a host being added is Shared
        let mut s = added(false);
        edit_alias(&mut s);
        assert_eq!(
            s.pending_of("hosts.tablet.alias").map(|p| p.scope),
            Some(Scope::Shared)
        );
    }

    fn explained_of(d: &Path) -> Settings {
        let mut s = on_disk(d);
        s.set_order(host_order(d));
        s
    }

    /// Audit 2: the table is in the file's order, not explain's key order; a pending add is last.
    #[test]
    fn the_table_is_in_the_files_order() {
        let d = tmp("order");
        std::fs::write(
            d.join("config.toml"),
            "[hosts.zeta]\nssh = \"z\"\n\n[hosts.mid]\nssh = \"m\"\n\n[hosts.alpha]\nssh = \"a\"\n",
        )
        .expect("write");
        let mut s = explained_of(&d);
        assert_eq!(s.hosts(), ["zeta", "mid", "alpha"]);
        s.set_order(Vec::new());
        assert_eq!(
            s.hosts(),
            ["alpha", "mid", "zeta"],
            "explain's order, without the configuration's"
        );
        let mut s = explained_of(&d);
        s.key(Key::Char('+'));
        type_in(&mut s, "aaa");
        for _ in 0..3 {
            s.key(Key::Enter);
        }
        assert_eq!(s.hosts(), ["zeta", "mid", "alpha", "aaa"]);
        std::fs::remove_dir_all(&d).expect("rm");
    }

    /// Audit 3: `hosts.alpha = {}` is a host, its cells are built, and X removes it.
    #[test]
    fn an_empty_host_table_is_a_host() {
        let d = tmp("emptytable");
        std::fs::write(
            d.join("config.toml"),
            "[hosts.alpha]\n\n[hosts.beta]\nssh = \"b\"\n",
        )
        .expect("write");
        let mut s = explained_of(&d);
        assert_eq!(s.hosts(), ["alpha", "beta"]);
        assert!(s.filed("alpha"));
        edit_alias(&mut s);
        assert_eq!(s.pending[0].key, "hosts.alpha.alias");
        assert_eq!(s.pending[0].scope, Scope::Shared);
        assert_eq!(s.key(Key::Char('X')), Some(Ask::Check));
        assert_eq!(
            s.plan(),
            [(Scope::Shared, vec![("hosts.alpha".to_owned(), None)])]
        );
        assert!(check(&d, &s.plan()).is_none(), "{:?}", check(&d, &s.plan()));
        let (written, failed) = apply(&d, &s.plan());
        assert!(failed.is_none(), "{failed:?}");
        s.applied(
            &written,
            None,
            daneel_core::config::Layers::load(&d)
                .and_then(|l| l.explain(None))
                .ok(),
        );
        let text = std::fs::read_to_string(d.join("config.toml")).expect("read");
        assert!(
            !text.contains("alpha") && text.contains("[hosts.beta]"),
            "{text}"
        );
        std::fs::remove_dir_all(&d).expect("rm");
    }

    /// Audit 5: the removal replaces the host's pending cell edits, which would write the host back from another file.
    #[test]
    fn x_drops_the_hosts_pending_edits() {
        let mut s = table();
        s.go(2);
        s.pending.push(Pending {
            key: "hosts.host-c.alias".to_owned(),
            to: Some("hc".to_owned()),
            was: "host-c".to_owned(),
            scope: Scope::Local,
            wrong: None,
        });
        assert_eq!(s.key(Key::Char('X')), Some(Ask::Check));
        assert_eq!(s.pending.len(), 1);
        assert_eq!(s.pending[0].key, "hosts.host-c");
        assert!(
            s.said
                .as_deref()
                .is_some_and(|t| t.contains("1 pending change of host-c dropped")),
            "{:?}",
            s.said
        );
    }

    /// Audit 6: three filed hosts and one being added say so.
    #[test]
    fn the_header_counts_the_filed_hosts() {
        let mut s = add_start(&[]);
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        let text = screen(&s);
        assert!(text.contains("3 hosts + 1 being added"), "{text}");
        assert!(!text.contains("every one shared"), "{text}");
    }

    /// Audit 7: in step 4 a paste goes to the cell's edit line and to the search.
    #[test]
    fn a_paste_after_the_add_goes_to_the_edit_line() {
        let mut s = added(false);
        s.cell = 0;
        s.key(Key::Enter);
        s.paste("pasted\nnot this");
        assert_eq!(s.edit.as_deref(), Some("pasted"));
        s.key(Key::Esc);
        s.key(Key::Char('/'));
        s.paste("ssh");
        assert_eq!(s.search.as_deref(), Some("ssh"));
    }

    /// Audit 8: D shows "doctor of …" at once; the report is shown when it comes, and dropped when esc closed the run.
    #[test]
    fn the_doctor_runs_aside_and_esc_drops_it() {
        let mut s = table();
        s.go(1);
        assert_eq!(
            s.key(Key::Char('D')),
            Some(Ask::Doctor("host-a".to_owned()))
        );
        assert_eq!(s.said.as_deref(), Some("doctor of host-a…"));
        assert_eq!(s.key(Key::Char('D')), None, "one at a time");
        s.doctored(1, "ok    host-a: agent 1, tmux 3.7b\n".to_owned());
        assert!(s.said.is_none());
        let text = screen(&s);
        assert!(
            text.contains("daneel doctor --host host-a")
                && text.contains("1 check · 1 ok · 0 need a person · 0 optional"),
            "{text}"
        );
        s.key(Key::Esc);
        assert!(s.doctor.is_none());
        s.key(Key::Char('D'));
        s.key(Key::Esc);
        assert!(s.doctor.is_none() && s.said.is_none());
        s.doctored(1, "ok    host-a\n".to_owned());
        assert!(s.doctor.is_none(), "the result of a dropped run is dropped");
    }

    /// Audit 9: names the hosts' ssh already reaches are not offered.
    #[test]
    fn offers_leave_out_the_ssh_names_of_hosts() {
        let mut s = add_start(&["host-b.example.org", "box-1", "host-a"]);
        s.key(Key::Esc);
        s.offers_unread = 2;
        s.key(Key::Char('+'));
        type_in(&mut s, "tablet");
        s.key(Key::Enter);
        assert_eq!(s.offers_now(), ["box-1"]);
        let text = screen(&s);
        assert!(text.contains("2 included files not read"), "{text}");
    }

    /// Audit 10: this machine shows no-ssh only when it sets none.
    #[test]
    fn this_machine_shows_its_ssh_when_it_has_one() {
        let mut s = hosts_in(&[(
            "hosts.host-a.alias",
            Some(Json::Str("ha".into())),
            &["config.toml"],
            false,
        )]);
        s.me = "host-a".to_owned();
        let text = screen(&s);
        assert!(text.contains("this machine · no ssh"), "{text}");
        let mut s = hosts_in(&[(
            "hosts.host-a.ssh",
            Some(Json::Str("ha".into())),
            &["config.toml"],
            false,
        )]);
        s.me = "host-a".to_owned();
        assert!(!screen(&s).contains("no ssh"));
    }

    /// Re-review 1: leaving waits for a running doctor, after saying so on the frame; a finished one is not waited for.
    #[test]
    fn leaving_waits_for_a_running_doctor() {
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = closed.clone();
        let running = std::thread::spawn(move || {
            let _ = wait.recv();
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        let done = std::thread::spawn(|| {});
        while !done.is_finished() {
            std::thread::yield_now();
        }
        let mut s = table();
        let mut handles = vec![("host-b".to_owned(), done), ("host-a".to_owned(), running)];
        let mut said = Vec::new();
        // the frame is shown before the wait; showing it lets the thread finish, so the join returns only after it closed
        join_doctors(&mut s, &mut handles, &mut |s| {
            said.push(s.said.clone());
            let _ = go.send(());
        });
        assert!(closed.load(std::sync::atomic::Ordering::SeqCst), "joined");
        assert!(handles.is_empty());
        assert_eq!(said.len(), 1, "one frame");
        assert!(
            said[0].as_deref() == Some("waiting for the doctor of host-a to close its connection…"),
            "{said:?}"
        );
        // none running: no frame
        let mut handles = vec![("host-a".to_owned(), std::thread::spawn(|| {}))];
        let mut frames = 0;
        // a thread that ended is waited for without a frame
        while !handles[0].1.is_finished() {
            std::thread::yield_now();
        }
        join_doctors(&mut s, &mut handles, &mut |_| frames += 1);
        assert_eq!(frames, 0);
    }

    /// Re-audit of hc5: leaving while a reload runs. A key held down does not leave before the reload was sent; meanwhile R is not offered; no
    /// service running is nothing to tell, any other failure is.
    #[test]
    fn leaving_waits_for_the_reload() {
        for (says, told) in [
            (Err(no_service().to_owned()), None),
            (Ok(()), None),
            (
                Err("no answer".to_owned()),
                Some("the service was not reloaded: no answer".to_owned()),
            ),
        ] {
            let mut s = table();
            s.reload = vec!["bar.clock".to_owned()];
            let (_woken, wake) = std::io::pipe().expect("a pipe");
            let (tx, rx) = std::sync::mpsc::channel();
            let mut r = Reloads {
                wake: &wake,
                tx: tx.clone(),
                runtime: None,
                runs: Some(std::thread::Builder::new().spawn(|| {}).expect("a thread")),
                next: None,
            };
            let mut sender = None;
            let mut keys = 0;
            let got = r.wait(&mut s, &rx, &mut |s, _| {
                assert!(s.closing);
                if sender.is_none() {
                    let (tx, says) = (tx.clone(), says.clone());
                    let answer = std::thread::Builder::new().spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(100)); // sleep: the reload takes a while
                        let _ = tx.send(Heard::Doctor(1, String::new()));
                        let _ = tx.send(Heard::Reloaded(None, Vec::new(), says));
                    });
                    sender = answer.ok();
                }
                std::thread::sleep(std::time::Duration::from_millis(5)); // sleep: a key every 5 ms
                keys += 1;
                Turn::Out
            });
            assert_eq!(got, told);
            assert!(keys > 1, "each key was read, and none left");
            assert!(!s.closing && r.runs.is_none());
            sender.expect("a thread").join().expect("join");
        }
        // one that does not end: a key after the half second leaves, and so does a terminal that is gone, not before it was sent
        for turn in [Turn::Out, Turn::Gone] {
            let mut s = table();
            let (_woken, wake) = std::io::pipe().expect("a pipe");
            let (tx, rx) = std::sync::mpsc::channel();
            let mut r = Reloads {
                wake: &wake,
                tx,
                runtime: None,
                runs: Some(std::thread::Builder::new().spawn(|| {}).expect("a thread")),
                next: None,
            };
            let (start, mut turns) = (std::time::Instant::now(), 0);
            let got = r.wait(&mut s, &rx, &mut |_, _| {
                std::thread::sleep(std::time::Duration::from_millis(5)); // sleep: a key every 5 ms
                turns += 1;
                turn
            });
            assert!(got.is_some_and(|t| t.starts_with("left before")));
            assert!(start.elapsed() >= std::time::Duration::from_millis(500));
            assert!(turn != Turn::Gone || turns == 1, "no busy loop: {turns}");
        }
    }

    /// Re-review 2: after esc and D again, the first run's report is not the second's.
    #[test]
    fn an_older_runs_report_is_not_the_new_ones() {
        let mut s = table();
        s.go(1);
        s.key(Key::Char('D'));
        let first = s.doctor.as_ref().map(|d| d.run).expect("run");
        s.key(Key::Esc);
        s.key(Key::Char('D'));
        let second = s.doctor.as_ref().map(|d| d.run).expect("run");
        assert_ne!(first, second);
        s.doctored(first, "ok    host-a: old\n".to_owned());
        assert!(s.doctor.as_ref().is_some_and(|d| !d.done), "still running");
        assert_eq!(s.said.as_deref(), Some("doctor of host-a…"));
        s.doctored(second, "ok    host-a: new\n".to_owned());
        assert!(
            s.doctor
                .as_ref()
                .is_some_and(|d| d.done && d.text.contains("new"))
        );
    }

    /// Fidelity H1: the rows are `hosts()` (this machine first) everywhere; with this machine in the middle of the files' order the cursor stayed on the same index, not on the same host.
    #[test]
    fn the_cursor_keeps_its_host_with_this_machine_in_the_middle() {
        let order = || {
            vec![
                "host-b".to_owned(),
                "host-a".to_owned(),
                "host-c".to_owned(),
            ]
        };
        let mine = || {
            let mut s = table();
            s.me = "host-a".to_owned();
            s.set_order(order());
            s
        };
        let s = mine();
        assert_eq!(s.hosts(), ["host-a", "host-b", "host-c"]);
        assert_eq!(s.host_at(), Some("host-a"), "opening: the first row");
        for r in 0..3 {
            let want = mine().hosts()[r].to_owned();
            let on = |what: &str, s: &Settings| {
                assert_eq!(s.host_at(), Some(want.as_str()), "row {r}: {what}");
            };
            let mut s = mine();
            s.go(r);
            s.applied(&[], None, None);
            on("applied", &s);
            s.set_order(order());
            on("set_order", &s);
            s.set_order(vec![
                "host-c".to_owned(),
                "host-a".to_owned(),
                "host-b".to_owned(),
            ]);
            on("another order", &s);
            s.key(Key::Char('+'));
            s.key(Key::Esc);
            on("+ cancelled", &s);
            s.key(Key::Char('X'));
            s.applied(&[], None, None);
            on("X, applied", &s);
        }
        // the sequence of the audit: Home Down Tab Space A switches host-b off, the cursor stays on it
        let mut s = mine();
        s.go(2);
        s.key(Key::Home);
        s.key(Key::Down);
        s.key(Key::Tab);
        s.key(Key::Char(' '));
        s.applied(&[], None, None);
        assert_eq!(s.host_at(), Some("host-b"));
    }

    /// Re-review 5: the kept host list follows adds, cancels, removals, the order and Apply.
    #[test]
    fn the_host_list_follows_every_change() {
        let mut s = table();
        let same = |s: &Settings| assert_eq!(s.hosts(), s.scan_hosts());
        s.key(Key::Char('+'));
        type_in(&mut s, "tablet");
        for _ in 0..3 {
            s.key(Key::Enter);
        }
        same(&s);
        assert_eq!(s.hosts(), ["host-b", "host-a", "host-c", "tablet"]);
        s.set_order(vec!["tablet".to_owned(), "host-c".to_owned()]);
        same(&s);
        assert_eq!(s.hosts(), ["tablet", "host-c", "host-b", "host-a"]);
        s.key(Key::Esc);
        assert_eq!(s.hosts(), ["host-c", "host-b", "host-a"]);
        s.key(Key::Char('X'));
        same(&s);
        s.key(Key::Char('U'));
        same(&s);
        s.applied(&[], None, None);
        same(&s);
    }

    /// R6: U takes back a host that was being added, and the cursor stays on its field under the table (it went to the next one).
    #[test]
    fn the_cursor_stays_on_its_field_when_a_host_goes() {
        let mut s = table();
        s.pushed("hosts.new.ssh".to_owned(), "new".to_owned());
        s.relist(true);
        assert_eq!(s.hosts().len(), 4);
        let on = |s: &Settings| s.current().map(|f| f.key.clone());
        s.go(4);
        assert_eq!(on(&s).as_deref(), Some("poll.interval_ms"));
        s.key(Key::Char('U'));
        assert_eq!((s.hosts().len(), s.row()), (3, 3));
        assert_eq!(on(&s).as_deref(), Some("poll.interval_ms"));
        // a field that is gone with a host: as far below the table as it was
        let left = vec![
            ex(
                "hosts.host-b.ssh",
                Some(Json::Str("b".into())),
                &["config.toml"],
            ),
            ex("ssh.connect_timeout_ms", None, &[]),
            ex("ssh.program", None, &[]),
        ];
        let mut t = table();
        t.go(3);
        t.applied(&[], None, Some(left));
        assert_eq!((t.row(), on(&t).as_deref()), (1, Some("ssh.program")));
        // it was nobody's doing but one's own: the next key acts
        s.go(2);
        s.key(Key::Char('U'));
        assert_eq!(s.key(Key::Char('X')), Some(Ask::Check));
    }

    /// R6: a host that somebody else took out of the files meanwhile: the first key that would act on what slid under the cursor says so.
    #[test]
    fn a_key_does_not_act_on_a_host_that_slid_there() {
        let after = |own: bool| {
            let mut s = table();
            s.go(1);
            assert_eq!(s.host_at(), Some("host-a"));
            if own {
                s.key(Key::Char('X'));
                assert!(s.removing("host-a"));
            }
            let left = ["host-b", "host-c"].map(|h| {
                ex(
                    &format!("hosts.{h}.ssh"),
                    Some(Json::Str(h.into())),
                    &["config.toml"],
                )
            });
            s.applied(&[Scope::Shared], None, Some(left.into()));
            assert_eq!(s.host_at(), Some("host-c"));
            s
        };
        let mut s = after(false);
        assert_eq!(s.key(Key::Char('X')), None);
        assert_eq!(s.said.as_deref(), Some(crate::model::SLID));
        assert!(!s.removing("host-c"));
        s.key(Key::Char('X'));
        assert!(s.removing("host-c"), "the second one is meant");
        let mut s = after(false);
        s.key(Key::Char('K'));
        assert_eq!(s.key(Key::Char('X')), None);
        assert!(
            !s.removing("host-c"),
            "a key about something else is no choice"
        );
        let mut s = after(false);
        s.key(Key::Up);
        s.key(Key::Char('X'));
        assert!(s.removing("host-b"), "a move is a choice");
        let mut s = after(true);
        s.key(Key::Char('X'));
        assert!(s.removing("host-c"), "one's own removal is no slide");
    }

    /// F0's class: Apply reads the files again, and a host that came before the cursor's (or another order) leaves the cursor on its host, its
    /// cell, or its field below the table.
    #[test]
    fn the_cursor_follows_its_host_through_apply_and_the_order() {
        let mut s = table();
        s.key(Key::Down);
        s.key(Key::Tab);
        let cell = s.cell_key();
        assert_eq!(s.host_at(), Some("host-a"));
        let row = s.row();
        s.set_order(vec!["host-a".to_owned(), "host-c".to_owned()]);
        assert_ne!(s.row(), row, "this order moves it");
        assert_eq!(s.cell_key(), cell);
        let now = || {
            vec![
                ex(
                    "hosts.zed.ssh",
                    Some(Json::Str("zed".into())),
                    &["config.toml"],
                ),
                ex(
                    "hosts.host-b.ssh",
                    Some(Json::Str("b".into())),
                    &["config.toml"],
                ),
                ex(
                    "hosts.host-a.ssh",
                    Some(Json::Str("a".into())),
                    &["config.toml"],
                ),
                ex("poll.interval_ms", Some(Json::Int(2000)), &["config.toml"]),
            ]
        };
        s.set_order(Vec::new());
        s.applied(&[], None, Some(now()));
        assert_eq!(s.hosts(), ["zed", "host-b", "host-a"]);
        assert_eq!(s.cell_key(), cell);
        // below the table
        let mut s = table();
        s.key(Key::End);
        while s.current().is_none_or(|f| f.key != "poll.interval_ms") {
            assert_ne!(s.row(), 0, "it is listed");
            s.key(Key::Up);
        }
        let mut more = now();
        more.push(ex(
            "hosts.yak.ssh",
            Some(Json::Str("y".into())),
            &["config.toml"],
        ));
        more.push(ex(
            "hosts.host-c.ssh",
            Some(Json::Str("c".into())),
            &["config.toml"],
        ));
        s.applied(&[], None, Some(more));
        assert_eq!(
            s.current().map(|f| f.key.as_str()),
            Some("poll.interval_ms")
        );
    }

    /// Audit A6: in a search the row is a field, and Apply can put others before it.
    #[test]
    fn the_cursor_follows_its_field_in_a_search_through_apply() {
        let on = |v: bool| Some(Json::Bool(v));
        let mut s = table();
        s.key(Key::Char('/'));
        type_in(&mut s, ".enabled");
        s.key(Key::Enter);
        while s.current().is_none_or(|f| f.key != "hosts.host-b.enabled") {
            let row = s.row();
            s.key(Key::Down);
            assert_ne!(s.row(), row, "it is found");
        }
        s.applied(
            &[],
            None,
            Some(vec![
                ex("hosts.aaa.enabled", on(true), &["config.toml"]),
                ex("hosts.aab.enabled", on(true), &["config.toml"]),
                ex("hosts.host-b.enabled", on(false), &["config.toml"]),
            ]),
        );
        assert_eq!(
            s.current().map(|f| f.key.as_str()),
            Some("hosts.host-b.enabled")
        );
    }

    /// A list changed behind the cache's back is caught in debug builds, which tests are.
    #[test]
    #[should_panic(expected = "host list is stale")]
    fn a_stale_host_list_is_caught() {
        let mut s = table();
        s.pending.push(Pending {
            key: "hosts.zed.ssh".to_owned(),
            to: Some("z".to_owned()),
            was: String::new(),
            scope: Scope::Shared,
            wrong: None,
        });
        let _ = s.hosts();
    }

    fn theme_sample(locked: Vec<(Scope, String)>) -> Settings {
        Settings::new(
            vec![
                ex(
                    "theme.name",
                    Some(Json::Str("dark".into())),
                    &["config.toml"],
                ),
                ex("theme.no_color", None, &[]),
                ex("theme.glyphs", None, &[]),
                ex("theme.contrast", None, &[]),
                ex(
                    "theme.tokens.dim",
                    Some(Json::Str("#6b7487".into())),
                    &["local.toml"],
                ),
            ],
            locked,
            Section::Theme,
        )
    }

    /// Board 39: the four settings come first, the token table after them; a token set in a file is its row, not one of the fields.
    #[test]
    fn the_token_table_follows_the_four_settings() {
        let mut s = theme_sample(Vec::new());
        assert_eq!(s.shown().len(), 4);
        assert_eq!(s.rows(), 4 + daneel_core::theme::TOKENS.len());
        assert_eq!(s.token_at(), None);
        for _ in 0..4 {
            s.key(Key::Down);
        }
        assert_eq!(s.token_at(), Some("ground"));
        assert!(s.current().is_none(), "ground has no field yet");
        s.key(Key::End);
        assert_eq!(s.token_at(), Some("group_8"));
        // a search lists fields as rows, no table
        s.key(Key::Char('/'));
        for c in "tokens".chars() {
            s.key(Key::Char(c));
        }
        assert!(!s.theme_table() && s.token_at().is_none());
        assert_eq!(
            s.shown().len(),
            1,
            "theme.tokens.dim is a row of the search"
        );
    }

    /// ⏎ on a token with no field builds one from the registry (Machine scope), edits it with its colour in the preset, and a pending change goes to
    /// `theme.tokens.<token>`.
    #[test]
    fn enter_on_a_token_edits_its_key() {
        let mut s = theme_sample(Vec::new());
        for _ in 0..4 {
            s.key(Key::Down);
        }
        s.key(Key::Enter);
        assert_eq!(
            s.edit.as_deref(),
            Some("#14181f"),
            "the preset's colour to start from"
        );
        let f = s
            .fields
            .iter()
            .find(|f| f.key == "theme.tokens.ground")
            .expect("built");
        assert_eq!(f.scope, Scope::Machine);
        for _ in 0..7 {
            s.key(Key::Backspace);
        }
        for c in "#102030".chars() {
            s.key(Key::Char(c));
        }
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        assert_eq!(s.pending.len(), 1);
        assert_eq!(s.pending[0].key, "theme.tokens.ground");
        assert_eq!(s.pending[0].to.as_deref(), Some("#102030"));
        assert_eq!(s.pending[0].scope, Scope::Machine);
        assert_eq!(s.token_own("ground").as_deref(), Some("#102030"));
        assert_eq!(s.theme_now().ground, 0x10_20_30);
        // an own token that is set: u reverts it, and the cursor stays on the row
        assert_eq!(s.token_at(), Some("ground"));
        s.key(Key::Char('u'));
        assert!(s.pending.is_empty());
    }

    #[test]
    fn a_locked_scope_refuses_a_token_edit() {
        let why = "set it in Home Manager".to_owned();
        let mut s = theme_sample(vec![(Scope::Machine, why)]);
        for _ in 0..4 {
            s.key(Key::Down);
        }
        s.key(Key::Enter);
        assert!(s.edit.is_none());
        assert!(
            s.said.as_deref().is_some_and(|m| m.contains("read-only")),
            "{:?}",
            s.said
        );
    }

    /// A refused token is the error of `machine.<self>.theme.tokens.X`: only that row is wrong, not every pending one.
    #[test]
    fn a_machine_path_marks_its_own_row() {
        let mut s = theme_sample(Vec::new());
        s.me = "host-a".to_owned();
        s.pending = ["theme.tokens.dim", "theme.glyphs"]
            .map(|k| Pending {
                key: k.to_owned(),
                to: Some("x".to_owned()),
                was: String::new(),
                scope: Scope::Machine,
                wrong: None,
            })
            .to_vec();
        let mut e = Error::new(daneel_core::Code::Unknown, "dim on panel is 3.0, under 4.5");
        e.path = Some("machine.host-a.theme.tokens.dim".to_owned());
        s.checked(Some(&e));
        assert!(s.pending[0].wrong.is_some() && s.pending[1].wrong.is_none());
    }

    /// Without colour a swatch is a plain blank: a swatch whose colour is one of the reversed backgrounds would look like a selection.
    #[test]
    fn no_swatch_without_colour() {
        if !alone("settings::tests::no_swatch_without_colour") {
            return;
        }
        use daneel_core::theme;
        let s = theme_sample(Vec::new());
        let swatch = |s: &Settings| {
            let f = s.render(120, 30);
            for y in 0..f.height() {
                let row = f.row(y);
                let text: String = row.iter().map(|c| c.ch).collect();
                if let Some(x) = text.find("#14181f") {
                    let cell = row[text[..x].chars().count() - 2];
                    return cell.style.bg;
                }
            }
            panic!("no ground row");
        };
        assert_eq!(swatch(&s), daneel_term::rgb(theme::GROUND));
        theme::install(&theme::DARK, "dark", true, false);
        let plain = swatch(&s);
        theme::install(&theme::DARK, "dark", false, false);
        assert_eq!(
            plain,
            daneel_term::rgb(theme::panel()),
            "a blank on the ground, not a swatch"
        );
    }

    /// Under ascii the settings footers and notes name their keys: no ⏎ or arrow key is drawn (a prose → is not a key).
    #[test]
    fn the_hints_hold_no_key_glyphs_when_ascii_is_installed() {
        if !alone("settings::tests::the_hints_hold_no_key_glyphs_when_ascii_is_installed") {
            return;
        }
        use daneel_core::theme;
        let drawn = |s: &Settings| {
            let f = s.render(140, 30);
            (0..f.height())
                .flat_map(|y| f.row(y).iter().map(|c| c.ch).chain(['\n']))
                .collect::<String>()
        };
        let frames = |ascii: bool| {
            theme::install(&theme::DARK, "dark", false, ascii);
            let mut s = sample();
            let mut out = vec![drawn(&s), drawn(&table())];
            s.key(Key::Char('/'));
            out.push(drawn(&s));
            out
        };
        let unicode = frames(false);
        let ascii = frames(true);
        theme::install(&theme::DARK, "dark", false, false);
        assert!(
            unicode[0].contains("↑↓ field ←→ section ⏎ edit"),
            "{}",
            unicode[0]
        );
        assert!(
            ascii[0].contains("Up/Dn field Left/Right section Enter edit"),
            "{}",
            ascii[0]
        );
        for t in &ascii {
            assert!(!t.contains(['⏎', '↑', '↓', '←']), "{t}");
        }
    }

    /// Footers are hints that go whole, never cut: at 64 and 80 columns, ascii or not, esc stays and no `…` is drawn. A status message that is
    /// data (it holds an arrow) is shown as it is.
    #[test]
    fn the_footers_drop_whole_hints_and_keep_esc() {
        if !alone("settings::tests::the_footers_drop_whole_hints_and_keep_esc") {
            return;
        }
        use daneel_core::theme;
        let last_rows = |s: &Settings, w: usize| {
            let f = s.render(w, 24);
            (f.height() - 2..f.height())
                .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
                .collect::<Vec<_>>()
        };
        for ascii in [false, true] {
            theme::install(&theme::DARK, "dark", false, ascii);
            for w in [64, 80] {
                for s in [sample(), table()] {
                    let rows = last_rows(&s, w);
                    let want = if s.table() {
                        "esc back · close"
                    } else {
                        "esc close"
                    };
                    assert!(rows[1].contains(want), "{ascii} {w}: {rows:?}");
                    assert!(
                        rows.iter().all(|r| !r.contains('…')),
                        "{ascii} {w}: {rows:?}"
                    );
                }
            }
            // the add flow's steps: esc stays (re-review: step 3's note was kept and esc dropped)
            for w in [64, 80] {
                for step in 1..=3 {
                    let mut s = table();
                    s.adding = Some(Adding {
                        step,
                        name: "host-n".to_owned(),
                        ssh: "host-n".to_owned(),
                        deliver: 0,
                        fresh: false,
                        offer: usize::MAX,
                    });
                    let rows = last_rows(&s, w);
                    assert!(
                        rows.iter().any(|r| r.contains("esc cancel")),
                        "{ascii} {w} step {step}: {rows:?}"
                    );
                }
            }
            let mut s = sample();
            s.said = Some("diff a ↑ b ⏎".to_owned());
            let rows = last_rows(&s, 80);
            assert!(rows[0].contains("diff a ↑ b ⏎"), "{ascii}: {rows:?}");
        }
        theme::install(&theme::DARK, "dark", false, false);
    }

    /// In ascii the doctor's text is shown with the table's marks: its ✓ and ⚠ are not in a font that has none of them.
    #[test]
    fn the_doctors_marks_are_ascii_when_ascii_is_installed() {
        if !alone("settings::tests::the_doctors_marks_are_ascii_when_ascii_is_installed") {
            return;
        }
        use daneel_core::theme;
        let mut s = table();
        s.doctor = Some(Doctored {
            run: 1,
            host: "host-b".to_owned(),
            text: "ok ✓ tmux\nFAIL ⚠ agent\n".to_owned(),
            done: true,
        });
        let drawn = |s: &Settings| {
            let f = s.render(140, 30);
            (0..f.height())
                .flat_map(|y| f.row(y).iter().map(|c| c.ch).chain(['\n']))
                .collect::<String>()
        };
        assert!(drawn(&s).contains("✓ ✓ tmux"));
        theme::install(&theme::DARK, "dark", false, true);
        let t = drawn(&s);
        theme::install(&theme::DARK, "dark", false, false);
        assert!(t.contains("+ + tmux") && t.contains("! ! agent"), "{t}");
    }

    /// ⏎ ⏎ on a token with no value of its own commits the preset's colour that ⏎ offered: that is no change.
    #[test]
    fn a_token_committed_as_the_preset_is_no_change() {
        let mut s = theme_sample(Vec::new());
        for _ in 0..4 {
            s.key(Key::Down);
        }
        s.key(Key::Enter);
        assert_eq!(s.key(Key::Enter), None);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
        // a different colour is one
        s.key(Key::Enter);
        s.key(Key::Backspace);
        s.key(Key::Char('1'));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        assert_eq!(s.pending.len(), 1);
        // from a search row too (re-review D6c): the preset's colour typed there is no change either
        let mut s = theme_sample(Vec::new());
        for _ in 0..4 {
            s.key(Key::Down);
        }
        s.key(Key::Enter);
        s.key(Key::Esc);
        s.key(Key::Char('/'));
        for c in "tokens.ground".chars() {
            s.key(Key::Char(c));
        }
        s.key(Key::Enter);
        assert_eq!(
            s.current().map(|f| f.key.as_str()),
            Some("theme.tokens.ground"),
            "the search row"
        );
        s.key(Key::Enter);
        while s.edit.as_deref().is_some_and(|t| !t.is_empty()) {
            s.key(Key::Backspace);
        }
        for c in "#14181F".chars() {
            s.key(Key::Char(c));
        }
        s.key(Key::Enter);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
    }

    /// DECISION d6a-broken: the error screen wraps long messages and never cuts one, at 100x30 and 64x24.
    #[test]
    fn the_broken_screen_wraps_the_error() {
        let long = "x".repeat(150);
        let e = Error::new(
            Code::ConfigSyntax,
            format!("expected a number, found {long}"),
        )
        .from_file("/c/daneel/config.toml:7")
        .human("fix that line");
        for (w, h) in [(100, 30), (64, 24)] {
            let f = broken_frame(&e, w, h);
            let t = frame_rows(&f);
            // frame_text ends each row with a bar
            let flat: String = t
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '|')
                .collect();
            assert!(
                t.contains("daneel settings · the configuration does not load"),
                "{t}"
            );
            assert!(
                t.contains("fix the file, then R reads it again · esc close"),
                "{t}"
            );
            assert!(
                t.contains("/c/daneel/config.toml:7: expected a number"),
                "{t}"
            );
            assert!(flat.contains(&long), "{w}x{h}: the message is whole: {t}");
            assert!(t.contains("for you to do: fix that line"), "{t}");
            assert!(!t.contains('…'), "{t}");
        }
    }

    /// Every surface paints the theme's ground: with LIGHT installed every cell of the popup has a bg of its own (the terminal's dark one showed through the
    /// blank cells and the dark inks of LIGHT were nearly unreadable); the others are a selection or a swatch.
    #[test]
    fn every_cell_has_the_themes_ground_in_light() {
        if !alone("settings::tests::every_cell_has_the_themes_ground_in_light") {
            return;
        }
        use daneel_core::theme;
        theme::install(&theme::LIGHT, "light", false, false);
        let mut allowed = vec![
            daneel_term::rgb(theme::panel()),
            daneel_term::rgb(theme::selected()),
        ];
        for t in theme::TOKENS {
            allowed.extend(
                [theme::DARK.get(t), theme::LIGHT.get(t)]
                    .into_iter()
                    .flatten()
                    .map(daneel_term::rgb),
            );
        }
        let mut frames = vec![
            sample().render(100, 30),
            sample().render(64, 24),
            theme_sample(Vec::new()).render(120, 30),
            keyed().render(100, 30),
            broken_frame(
                &Error::new(Code::ConfigSyntax, "bad").from_file("/c/daneel/config.toml:1"),
                100,
                30,
            ),
        ];
        let mut on_token = theme_sample(Vec::new());
        for _ in 0..4 {
            on_token.key(Key::Down);
        }
        frames.push(on_token.render(120, 30));
        let ground = daneel_term::rgb(theme::panel());
        let mut grounded = 0;
        for (n, f) in frames.iter().enumerate() {
            for y in 0..f.height() {
                for (x, c) in f.row(y).iter().enumerate() {
                    assert!(
                        allowed.contains(&c.style.bg),
                        "frame {n} cell {x},{y} has bg {:#x}",
                        c.style.bg
                    );
                    grounded += usize::from(c.style.bg == ground);
                }
            }
        }
        theme::install(&theme::DARK, "dark", false, false);
        assert!(
            grounded > 10_000,
            "the blank cells are the ground: {grounded}"
        );
    }

    /// ⏎ on a token row drew nothing (the token table never read `edit`): the edit line and its hint are on the screen.
    #[test]
    fn enter_on_a_token_shows_the_edit_and_its_hint() {
        let mut s = theme_sample(Vec::new());
        for _ in 0..4 {
            s.key(Key::Down);
        }
        let before = frame_rows(&s.render(120, 30));
        assert!(!before.contains("█"));
        s.key(Key::Enter);
        s.key(Key::Backspace);
        s.key(Key::Char('7'));
        let t = frame_rows(&s.render(120, 30));
        assert!(
            t.contains("#141817█"),
            "the typed text with its cursor: {t}"
        );
        assert!(
            t.contains("type a colour, #rrggbb · ⏎ take it · esc cancels"),
            "{t}"
        );
    }

    fn on_token(s: &mut Settings, token: &str) {
        let at = daneel_core::theme::TOKENS
            .iter()
            .position(|t| *t == token)
            .expect(token);
        s.go(s.shown().len() + at);
    }

    /// F3: typing into a token cell showed the head of old+typed (`#262b35…`); the cell shows the end of the text, with the cursor.
    #[test]
    fn a_token_edit_shows_what_is_typed_in_the_cell() {
        let mut s = theme_sample(Vec::new());
        on_token(&mut s, "text");
        s.key(Key::Enter);
        type_in(&mut s, "#ff00");
        let line = screen_at(&s, 120, 30)
            .lines()
            .find(|l| l.contains(" text "))
            .expect("the token row")
            .to_owned();
        assert!(line.contains("#ff00█"), "the end of the text: {line}");
        assert!(
            line.contains('…') && !line.contains("#c9d1dc"),
            "not its head: {line}"
        );
        // short enough: whole
        let mut s = theme_sample(Vec::new());
        on_token(&mut s, "text");
        s.key(Key::Enter);
        for _ in 0..7 {
            s.key(Key::Backspace);
        }
        type_in(&mut s, "#ff00");
        assert!(screen_at(&s, 120, 30).contains("#ff00█"));
    }

    /// F3: the own line's contrast and mark belong to the value shown; a text that is no colour has no figure and no tick, but the wrong mark.
    #[test]
    fn a_token_edit_that_is_no_colour_has_no_contrast_figure_or_tick() {
        let own_line = |s: &Settings| {
            screen_at(s, 120, 30)
                .lines()
                .find(|l| l.contains("↳ dim"))
                .expect("the own line")
                .to_owned()
        };
        let mut s = theme_sample(Vec::new());
        for f in s.fields.iter_mut().filter(|f| f.key == "theme.tokens.dim") {
            f.value = Some("#c9d1dc".to_owned());
        }
        on_token(&mut s, "dim");
        let before = own_line(&s);
        assert!(before.contains("yours") && before.contains('✓'), "{before}");
        s.key(Key::Enter);
        for _ in 0..7 {
            s.key(Key::Backspace);
        }
        type_in(&mut s, "#ff00");
        let line = own_line(&s);
        assert!(
            line.contains('✗') && !line.contains('✓') && !line.contains("yours 1"),
            "{line}"
        );
        assert!(line.contains("#ff00"), "{line}");
        // hand check b5b1d7c F6: nor has its row the presets' figures while what is typed is no colour
        let row = |s: &Settings| {
            screen_at(s, 120, 30)
                .lines()
                .find(|l| l.contains(" dim ") && !l.contains('↳'))
                .expect("the token's row")
                .to_owned()
        };
        assert!(!row(&s).contains(" · "), "{}", row(&s));
        for _ in 0..4 {
            s.key(Key::Backspace);
        }
        type_in(&mut s, "ffffff");
        assert!(row(&s).contains(" · "), "{}", row(&s));
        let valid = own_line(&s);
        assert!(valid.contains("#ffffff"), "{valid}");
        assert!(valid.contains("yours") && !valid.contains('✗'), "{valid}");
        assert_ne!(
            valid.split("yours").nth(1),
            before.split("yours").nth(1),
            "{valid} / {before}"
        );
        // a token that nothing is measured on (audit B6): a colour is right, with no figure
        let mut s = theme_sample(Vec::new());
        for f in s.fields.iter_mut().filter(|f| f.key == "theme.tokens.dim") {
            f.key = "theme.tokens.line".to_owned();
            f.value = Some("#445566".to_owned());
        }
        on_token(&mut s, "line");
        let t = screen_at(&s, 120, 30);
        let line = t.lines().find(|l| l.contains("↳ line")).expect("its line");
        assert!(line.contains('✓') && !line.contains('✗'), "{line}");
        // after ⏎ the invalid value is pending and wrong: its row says so too
        let mut s = theme_sample(Vec::new());
        on_token(&mut s, "dim");
        s.key(Key::Enter);
        for _ in 0..7 {
            s.key(Key::Backspace);
        }
        type_in(&mut s, "#ff00");
        s.key(Key::Enter);
        assert_eq!(s.pending.len(), 1);
        s.pending[0].wrong = Some("not a colour".to_owned());
        let line = own_line(&s);
        assert!(line.contains('✗') && !line.contains('✓'), "{line}");
    }

    /// F6: at 64 and 50 columns `panel.keys.page…` stood for page_down and page_up alike. In a section, no two rows draw the same key text, and
    /// none ends in a cut: a name is whole, or its common prefix goes, or it is cut in the middle with its end kept.
    #[test]
    fn no_two_rows_of_a_section_draw_the_same_key_at_narrow_widths() {
        let selected = daneel_term::rgb(daneel_core::theme::selected());
        for (w, h) in [(64, 24), (50, 20), (40, 16)] {
            for section in Section::ALL {
                let all: Vec<Explained> = keys::ALL
                    .iter()
                    .filter(|k| Section::of(k.name) == section)
                    .map(|k| ex(k.name, None, &[]))
                    .collect();
                if all.is_empty() {
                    continue;
                }
                let mut s = Settings::new(all, Vec::new(), section);
                s.me = "host-a".to_owned();
                let mut seen: Vec<(String, String)> = Vec::new();
                for i in 0..s.shown().len() {
                    s.go(i);
                    let f = s.render(w, h);
                    let Some(text) = (0..f.height())
                        .find_map(|y| selected_run(&f, y, selected, if w >= 56 { 20 } else { 0 }))
                    else {
                        continue;
                    };
                    let key = text.trim_start_matches(['●', '✗', ' ']);
                    let key = key.split_whitespace().next().unwrap_or("").to_owned();
                    let field = s.fields[s.shown()[i]].key.clone();
                    assert!(!key.ends_with('…'), "{w}x{h} {section:?}: {key} of {field}");
                    if let Some((_, other)) = seen.iter().find(|(k, _)| *k == key) {
                        panic!("{w}x{h} {section:?}: {field} and {other} both read {key}");
                    }
                    seen.push((key, field));
                }
            }
        }
    }

    /// F6: when even the key alone does not fit, the common prefix goes (the header says it), and then a name is cut in the middle with its end.
    #[test]
    fn a_key_too_long_loses_its_prefix_and_then_its_middle() {
        let all = ["recheck", "retry"]
            .iter()
            .map(|n| {
                ex(
                    &format!("panel.keys.reconnect_parked_{n}_seconds"),
                    None,
                    &[],
                )
            })
            .collect();
        let s = Settings::new(all, Vec::new(), Section::Keys);
        let t = screen_at(&s, 40, 16);
        assert!(t.contains("panel.keys."), "the header says the prefix: {t}");
        assert!(!t.contains("panel.keys.reconnect"), "{t}");
        let rows: Vec<&str> = t
            .lines()
            .filter(|l| l.contains("…") && l.contains("seconds"))
            .collect();
        assert_eq!(rows.len(), 2, "{t}");
        assert_ne!(rows[0], rows[1], "{t}");
        assert!(
            rows[0].contains("recheck_seconds") && rows[1].contains("retry_seconds"),
            "the end is kept: {t}"
        );
    }

    /// The text of the longest run of selected-background cells on a row.
    fn selected_run(f: &daneel_term::Frame, y: usize, bg: u32, from: usize) -> Option<String> {
        let row = f.row(y);
        let (mut best, mut at) = ((0, 0), None);
        for (x, c) in row.iter().enumerate().skip(from) {
            match (c.style.bg == bg, at) {
                (true, None) => at = Some(x),
                (false, Some(a)) => {
                    if x - a > best.1 - best.0 {
                        best = (a, x);
                    }
                    at = None;
                }
                _ => {}
            }
        }
        if let Some(a) = at.filter(|a| row.len() - a > best.1 - best.0) {
            best = (a, row.len());
        }
        (best.1 > best.0).then(|| {
            row[best.0..best.1]
                .iter()
                .filter(|c| c.ch != '\0')
                .map(|c| c.ch)
                .collect()
        })
    }

    /// `w` is `wake`'s in the default preset: the capture says so, and says wake is left with no key.
    #[test]
    fn a_key_held_by_a_presets_default_is_named_in_the_capture() {
        let mut s = keyed();
        capture_on(&mut s, "panel.keys.open");
        s.key(Key::Char('w'));
        assert_eq!(s.claim(), Some((Claim::Takes("wake"), Some("wake"))));
        for (w, h) in [(140, 45), (100, 30), (64, 24)] {
            let t = screen_at(&s, w, h);
            assert!(t.contains("takes it from wake"), "{w}x{h}: {t}");
        }
        let t = screen_at(&s, 140, 45);
        assert!(t.contains("wake is left with no key"), "{t}");
    }

    /// A narrow screen keeps the title's cut whole (no `esc` over it), and an error taller than the screen ends with a line that says so.
    #[test]
    fn the_broken_screen_does_not_overwrite_the_title_or_cut_silently() {
        let e =
            Error::new(Code::ConfigSyntax, "x".repeat(2000)).from_file("/c/daneel/config.toml:1");
        let t = frame_rows(&broken_frame(&e, 40, 24));
        let first = t.lines().next().unwrap_or_default();
        assert!(first.contains('…') && !first.contains("esc"), "{first}");
        let flat: String = t
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '|')
            .collect();
        assert!(flat.contains("…(daneelconfigvalidateshowsallofit)"), "{t}");
        let e = Error::new(Code::ConfigSyntax, "x".repeat(5000));
        let t = frame_rows(&broken_frame(&e, 100, 30));
        assert!(
            t.contains("… (daneel config validate shows all of it)"),
            "{t}"
        );
        let t = frame_rows(&broken_frame(
            &Error::new(Code::ConfigSyntax, "short"),
            100,
            30,
        ));
        assert!(!t.contains("validate shows all of it"), "{t}");
    }

    /// Whether the changes pending take that key out.
    pub(crate) fn taken(s: &Settings, key: &str) -> bool {
        s.pending_of(key).is_some_and(|p| p.to.is_none())
            || Settings::host_of(key).is_some_and(|h| s.removing(h))
    }

    pub(crate) fn searching(s: &Settings) -> (bool, bool) {
        (s.search.is_some(), s.current().is_none())
    }

    /// The same host or the same key, however far below the hosts.
    pub(crate) fn same(a: Option<&Row>, b: Option<&Row>) -> bool {
        match (a, b) {
            (Some(Row::Below(a, _)), Some(Row::Below(b, _))) => a == b,
            _ => a == b,
        }
    }

    /// Whether what the cursor was on had a removal of one's own pending: the row that goes then is no slide.
    pub(crate) fn undoing(s: &Settings, on: Option<&Row>) -> bool {
        let goes = |k: &str| s.pending.iter().any(|p| p.key == k && p.to.is_none());
        match on {
            // each key of it that a file has: a host with no key has no row
            Some(Row::Host(h)) => {
                let its = format!("hosts.{h}.");
                let filed = s
                    .fields
                    .iter()
                    .filter(|f| f.key.starts_with(&its) && !f.from.is_empty());
                s.removing(h) || (filed.clone().count() > 0 && filed.clone().all(|f| goes(&f.key)))
            }
            Some(Row::Below(k, _)) => {
                s.pending_of(k).is_some_and(|p| p.to.is_none())
                    || Settings::host_of(k).is_some_and(|h| s.removing(h))
            }
            None => false,
        }
    }

    fn left(names: &[&str]) -> Vec<Explained> {
        let host = |h: &&str| {
            ex(
                &format!("hosts.{h}.ssh"),
                Some(Json::Str((*h).into())),
                &["config.toml"],
            )
        };
        let mut v: Vec<Explained> = names.iter().map(host).collect();
        v.push(ex(
            "poll.interval_ms",
            Some(Json::Int(2000)),
            &["config.toml"],
        ));
        v.push(ex("ssh.connect_timeout_ms", None, &[]));
        v.push(ex("bar.clock", None, &[]));
        v
    }

    /// The first host is gone by somebody else's hand, and the cursor is on what slid there.
    fn slid() -> Settings {
        let mut s = table();
        assert_eq!(s.host_at(), Some("host-b"));
        s.go(0);
        s.applied(&[], None, Some(left(&["host-a", "host-c"])));
        assert_eq!((s.host_at(), s.cur.slid()), (Some("host-a"), true));
        s.said = None;
        s
    }

    /// Audit of R6: each key that acts on the row says so first, and the keys that do not leave it said for the next.
    #[test]
    fn every_key_that_acts_asks_first() {
        for k in [Key::Enter]
            .into_iter()
            .chain(" uZEyIDX".chars().map(Key::Char))
        {
            let mut s = slid();
            s.key(Key::Char('K'));
            assert_eq!(s.key(k), None, "{k:?}");
            assert_eq!(s.said.as_deref(), Some(crate::model::SLID), "{k:?}");
            assert!(
                s.pending.is_empty() && s.edit.is_none() && s.doctor.is_none(),
                "{k:?}"
            );
        }
    }

    /// The same before any key was pressed.
    #[test]
    fn a_host_that_goes_before_the_first_key() {
        let mut s = table();
        s.applied(&[], None, Some(left(&["host-a", "host-c"])));
        s.key(Key::Char('X'));
        assert_eq!(s.said.as_deref(), Some(crate::model::SLID));
    }

    /// Audit of R6: another section, a search or its end is another list, where nothing slid (the first Space there was stopped).
    #[test]
    fn another_list_is_a_choice() {
        let toggles = |mut s: Settings, how: &str| {
            assert_eq!(
                s.current().map(|f| f.key.as_str()),
                Some("bar.clock"),
                "{how}"
            );
            s.key(Key::Char(' '));
            assert_eq!(s.pending.len(), 1, "{how}: {:?}", s.said);
        };
        let mut s = slid();
        s.key(Key::Right);
        toggles(s, "another section");
        let mut s = slid();
        s.key(Key::Char('/'));
        type_in(&mut s, "bar.clock");
        s.key(Key::Enter);
        toggles(s, "a search");
        let mut s = slid();
        s.key(Key::Char('/'));
        s.paste("bar.clock");
        s.key(Key::Enter);
        toggles(s, "a search pasted");
        let mut s = slid();
        s.key(Key::Char('/'));
        type_in(&mut s, "bar.clock");
        s.key(Key::Enter);
        s.key(Key::Esc);
        toggles(s, "the end of a search");
    }

    /// Audit of R6: a search that finds nothing has no item to be on; its end is at the top of the table, not at the field under it.
    #[test]
    fn a_search_that_finds_nothing() {
        let mut s = table();
        s.go(2);
        s.key(Key::Char('/'));
        type_in(&mut s, "zzzz");
        s.key(Key::Enter);
        assert!(s.cur.on().is_none());
        s.applied(&[], None, Some(left(&["host-b", "host-c"])));
        assert!(!s.cur.slid());
        s.key(Key::Char('I'));
        assert_ne!(
            s.said.as_deref(),
            Some(crate::model::SLID),
            "there is no item"
        );
        s.key(Key::Esc);
        assert_eq!(s.host_at(), Some("host-b"));
        s.key(Key::Char('X'));
        assert!(s.removing("host-b"), "{:?}", s.said);
    }

    /// Audit of R6: one's own Z or X, applied, takes the row away in a search too, and stops no key.
    #[test]
    fn ones_own_removal_is_no_slide_in_a_search_either() {
        for whole in [false, true] {
            let mut s = table();
            if whole {
                s.go(0);
                s.key(Key::Char('X'));
            }
            s.key(Key::Char('/'));
            type_in(&mut s, "hosts.");
            s.key(Key::Enter);
            while s.current().is_some_and(|f| f.key != "hosts.host-b.ssh") {
                let row = s.row();
                s.key(Key::Down);
                assert_ne!(s.row(), row, "it is listed");
            }
            assert_eq!(
                s.current().map(|f| f.key.as_str()),
                Some("hosts.host-b.ssh")
            );
            if !whole {
                s.key(Key::Char('Z'));
            }
            assert_eq!(s.pending.len(), 1);
            s.applied(&[Scope::Shared], None, Some(left(&["host-a", "host-c"])));
            assert!(s.current().is_some_and(|f| f.key != "hosts.host-b.ssh"));
            assert!(!s.cur.slid(), "the whole host: {whole}");
        }
    }

    /// A search that finds nothing any more waits for what it had found.
    #[test]
    fn a_found_field_that_comes_back() {
        let mut s = table();
        s.applied(&[], None, Some(left(&["host-a"])));
        s.key(Key::Char('/'));
        type_in(&mut s, "bar.clock");
        s.key(Key::Enter);
        let without = |v: Vec<Explained>| v.into_iter().filter(|e| e.key != "bar.clock").collect();
        s.applied(&[], None, Some(without(left(&["host-a"]))));
        assert!(s.current().is_none() && !s.cur.slid());
        s.applied(&[], None, Some(left(&["host-a"])));
        s.key(Key::Char(' '));
        assert_eq!(s.pending.len(), 1, "{:?}", s.said);
    }

    /// A token's row is followed by its key when a field over the table comes or goes.
    #[test]
    fn a_token_row_is_followed() {
        let rows = |more: bool| {
            let mut v = vec![ex("theme.name", None, &[])];
            if more {
                v.push(ex("theme.contrast", None, &[]));
            }
            v
        };
        let mut s = Settings::new(rows(false), Vec::new(), Section::Theme);
        s.go(4);
        let token = s.token_at().expect("a token");
        s.applied(&[], None, Some(rows(true)));
        assert_eq!((s.token_at(), s.row()), (Some(token), 5));
    }

    /// Re-review of R6: the row a search had found went by one's own hand, and nothing is left: its end is at the top, not under the table.
    #[test]
    fn the_end_of_a_search_whose_only_row_went() {
        for whole in [false, true] {
            let mut s = table();
            s.go(0);
            let h = s.host_at().expect("a host").to_owned();
            if whole {
                s.key(Key::Char('X'));
            }
            s.key(Key::Char('/'));
            type_in(&mut s, &format!("hosts.{h}.ssh"));
            s.key(Key::Enter);
            if !whole {
                s.key(Key::Char('Z'));
            }
            let others: Vec<&str> = ["host-a", "host-b", "host-c"]
                .into_iter()
                .filter(|o| *o != h)
                .collect();
            s.applied(&[Scope::Shared], None, Some(left(&others)));
            assert!(s.current().is_none());
            s.key(Key::Esc);
            assert_eq!(
                (s.row(), s.host_at().is_some()),
                (0, true),
                "the whole host: {whole}"
            );
        }
    }

    /// Re-review of R6: Z on the one key that a file has of a host takes its row too. One key of two does not: who took the host then?
    #[test]
    fn a_hosts_last_key_is_ones_own_too() {
        let two = |hs: &[&str]| {
            let mut v = left(hs);
            if hs.contains(&"host-b") {
                v.push(ex(
                    "hosts.host-b.alias",
                    Some(Json::Str("b".into())),
                    &["config.toml"],
                ));
            }
            v
        };
        for (host, cell, slides) in [("host-a", "ssh", false), ("host-b", "alias", true)] {
            let mut s = Settings::new(
                two(&["host-a", "host-b", "host-c"]),
                Vec::new(),
                Section::Hosts,
            );
            while s.host_at() != Some(host) {
                s.key(Key::Down);
            }
            while CELLS[s.cell] != cell {
                s.key(Key::Tab);
            }
            s.key(Key::Char('Z'));
            assert_eq!(s.pending.len(), 1, "{host}: {:?}", s.said);
            let rest: Vec<&str> = ["host-a", "host-b", "host-c"]
                .into_iter()
                .filter(|h| *h != host)
                .collect();
            s.applied(&[Scope::Shared, Scope::Machine], None, Some(two(&rest)));
            assert_eq!(s.cur.slid(), slides, "{host}");
        }
    }
}

#[cfg(test)]
mod said_doctor_tests {
    use daneel_core::{Code, Error, Exit};

    /// The doctor's text said again from its errors is the CLI's text in English: only failed hosts' lines are made again, each from its
    /// own error, and a host whose name begins another's is not taken for it.
    #[test]
    fn english_is_the_doctors_own_text() {
        let e = Error::new(Code::TmuxDown, "no tmux server is running")
            .says(&daneel_i18n::errors::START_TMUX_ON, &["host-b"]);
        let plain = Error::new(Code::HostTimeout, "host-bb did not answer in time");
        let text = format!(
            "ok    host-a: agent 1, tmux 3.8a\nFAIL  host-b: {e}\n      for you to do: {}\nFAIL  host-bb: {plain}\nwarn  keys: x\n",
            e.to_do().unwrap_or_default()
        );
        let r = daneel_client::Report {
            text: text.clone(),
            json: daneel_json::Value::Null,
            exit: Exit::Error,
            failed: vec![("host-bb".to_owned(), plain), ("host-b".to_owned(), e)],
        };
        assert_eq!(super::said_doctor(&r), text);
        let none = daneel_client::Report {
            failed: Vec::new(),
            ..r
        };
        assert_eq!(super::said_doctor(&none), text);
    }
}
