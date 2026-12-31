//! The configuration tree, in JSON or TOML with the same keys.
//!
//! Layers, the last one wins: defaults, `config`, `config.d/*` in name order, the `machine.<self.name>` table, `local`. Objects merge key by key; anything
//! else replaces. An unknown key is an error: a typo must not silently leave a default in place.

pub mod edit;
pub mod keys;
mod layers;

pub use layers::{Explained, Layers};

use crate::error::{Code, Error};
use crate::keymap::{self, Keymap};
use crate::log::Level;
use crate::theme::{self, Theme};
use daneel_json::Value;
use daneel_toml::key_text;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Config {
    pub self_name: Option<String>,
    pub poll_interval: Duration,
    pub poll_timeout: Duration,
    pub ssh_program: String,
    /// `ssh -F`; the user's own ssh configuration when unset.
    pub ssh_config: Option<String>,
    /// The key the poller logs in with, instead of whatever the user's agent holds.
    pub ssh_identity: Option<String>,
    /// What moves a session's files between machines (sync.command), a lease-based sync program; none: continuing is off
    pub sync_command: Option<String>,
    /// Asked, after an ssh poll fails, whether that host's peer is offline (tailscale.program); none: never asked
    pub tailscale_program: Option<String>,
    /// The inbox server this machine reports to (docs/inbox.md); none: nothing of the inbox exists
    pub inbox: Option<Inbox>,
    /// `asks.reviewer`: the one conversation (Claude Code or OpenCode) whose pane may store a review on an open ask; none: no review is kept
    pub asks_reviewer: Option<String>,
    /// `restart.by`: `role:NAME` of a role of one holder, or a conversation id, whose pane may restart another session in place (`daneel restart`);
    /// none: no session is restarted
    pub restart_by: Option<String>,
    /// `asks.private_groups`: the groups (`@daneel_group`) whose panes' asks are withheld from the reviewer and from a caller that cannot say
    /// which pane it is; a pane can be private by a mark too (the service's state file). Each once, by `valid_group`.
    pub asks_private_groups: Vec<String>,
    /// `roles.<name>`: the roles a session may be given, sorted by name; at most ROLES_MOST.
    pub roles: Vec<RoleDef>,
    pub log_level: Level,
    /// The local tmux server's socket; where tmux would look when unset.
    pub tmux_socket: Option<String>,
    /// Whether the service puts the status line into the local tmux server.
    pub tmux_push: bool,
    pub keys: Keymap,
    /// panel.preset: what the keys start from (board 31's title says it).
    pub keys_preset: keymap::Preset,
    /// `keys.prefix.*`: what the bar binds in tmux's prefix table.
    pub prefix_keys: keymap::PrefixKeys,
    /// peek.keys.stop: `None` unset (the person's tmux prefix, else C-]); `Some(None)` none (Peek never types); else the key as tmux writes it.
    pub peek_stop: Option<Option<String>>,
    /// `stale.after_s`: a host silent for this long is off; until then what it said holds.
    pub stale_after: Duration,
    /// `counts.stale_hosts`: what a host that is stale last said is in the counts.
    pub count_stale: bool,
    /// `snooze.minutes`: how long `daneel snooze` and the panel's `z` take an ask off the queue.
    pub snooze_minutes: i64,
    /// `next.chain_s`: how long after the last `next` another one goes on with its chain (and `back` returns to where the first one began).
    pub next_chain: Duration,
    /// `reconnect.*`.
    pub reconnect: Reconnect,
    pub open: OnOpen,
    pub bar: BarSettings,
    pub bar_remote: RemoteBar,
    pub notify: NotifySettings,
    pub theme: ThemeSettings,
    /// Sorted by name.
    pub hosts: Vec<Host>,
}

/// Read when a command or a popup starts, never by the service: left out of the configuration's hash (as Keymap is), so a change needs no
/// reload and the service does not refuse the panel meanwhile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnOpen {
    /// What `daneel window` starts (window.terminal); none: nothing.
    pub window_terminal: Option<String>,
    /// The session it attaches to (window.session).
    pub window_session: String,
    /// `panel.preview_lines`; 0: no preview.
    pub preview_lines: u8,
    /// `privacy.redact_export`; `--no-redact` overrides it once.
    pub redact_export: bool,
    /// `export.format`: `txt` or `ansi`.
    pub export_format: String,
    /// `export.dir`: absolute or `~/…`; unset, `daneel` in the downloads folder.
    pub export_dir: Option<String>,
    /// `privacy.palette_history`.
    pub palette_history: bool,
    /// `panel.show_shells`: the panel lists panes with no agent too (ANSWER panel-shells (b): off, an agent inbox).
    pub show_shells: bool,
    /// `panel.groups`: the rows of a group stand under its folder.
    pub groups: bool,
    /// `panel.ask_text`: an asking row shows its agent's question, and `daneel asks` and `ls --json` give it. Off by default: conversation
    /// text on more screens is the owner's choice. The asker sends it with its request, and the service reads it again
    /// before a poll (daneel-client ask_text.rs), so it needs no reload for it.
    pub ask_text: bool,
    /// `panel.by_project`: the panel opens with its rows under their folder's name over every machine, not under their machine;
    /// `p` (keys.by_project) switches it while the panel is open.
    pub by_project: bool,
    /// `hosts.<name>.sync_name`, by host name, sorted: the word the sync program's lease line names that machine by. Move here (daneel-client
    /// move_here.rs) offers a session of a host only where it is set, and goes on only from a lease held by that word to one released by it.
    pub sync_names: Vec<(String, String)>,
}

impl OnOpen {
    /// hosts.<name>.sync_name of `host`.
    pub fn sync_name(&self, host: &str) -> Option<&str> {
        self.sync_names
            .iter()
            .find(|(h, _)| h == host)
            .map(|(_, w)| w.as_str())
    }
}

impl std::hash::Hash for OnOpen {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

/// `bar.remote.*`: other machines' sessions as pills on this bar. Left out of the configuration's hash, as hosts.<n>.alias is: `daneel bar
/// remote` (a remote pill's menu) writes them and gives them to the running service at once, whose requests must still be taken after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteBar {
    /// `bar.remote.show`: `all`, `chosen` (those of `hosts`) or `off`.
    pub show: &'static str,
    /// `bar.remote.hosts`: the machines whose sessions `chosen` puts on the bar.
    pub hosts: Vec<String>,
}

impl std::hash::Hash for RemoteBar {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

/// `ui.motion` (board 22): every effect, the movement only, or no timed decoration. An effect never says anything alone, so each mode ends
/// in the same static frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    Full,
    Reduced,
    Off,
}

impl Motion {
    pub fn word(self) -> &'static str {
        match self {
            Motion::Full => "full",
            Motion::Reduced => "reduced",
            Motion::Off => "off",
        }
    }
}

/// `theme.no_color`: auto follows NO_COLOR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoColor {
    Auto,
    On,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyphs {
    Unicode,
    Ascii,
}

/// What a token under `theme::FLOOR` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Contrast {
    Warn,
    Refuse,
    Off,
}

/// `[theme]` (board 39).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeSettings {
    /// `theme.name`: `dark` or `light`.
    pub name: &'static str,
    pub no_color: NoColor,
    pub glyphs: Glyphs,
    pub contrast: Contrast,
    /// The tokens set in `theme.tokens`, one bit each (the index in `theme::TOKENS`). Not in the hash: what is drawn does not depend on it.
    pub own: u32,
    /// The preset `name` says with every own token set.
    pub colours: Theme,
}

impl std::hash::Hash for ThemeSettings {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        (
            self.name,
            self.no_color,
            self.glyphs,
            self.contrast,
            self.colours,
        )
            .hash(h);
    }
}

impl ThemeSettings {
    /// The effective mode: `auto` is no colour when NO_COLOR is set and not empty (no-color.org); the caller read the environment.
    pub fn plain(&self, no_color_env: bool) -> bool {
        match self.no_color {
            NoColor::On => true,
            NoColor::Off => false,
            NoColor::Auto => no_color_env,
        }
    }

    pub fn ascii(&self) -> bool {
        self.glyphs == Glyphs::Ascii
    }

    /// The same settings with the other preset under the person's own tokens: what draws beside a bar that is in that one.
    pub fn preset(&self, name: &str) -> Self {
        let mut t = *self;
        (t.name, t.colours) = if name == "light" {
            ("light", theme::LIGHT)
        } else {
            ("dark", theme::DARK)
        };
        for token in theme::TOKENS.iter().filter(|t| self.is_own(t)) {
            if let Some(c) = self.colours.get(token) {
                t.colours.set(token, c);
            }
        }
        t
    }

    pub fn is_own(&self, token: &str) -> bool {
        theme::TOKENS
            .iter()
            .position(|t| *t == token)
            .is_some_and(|i| self.own >> i & 1 == 1)
    }

    /// With `theme.contrast = "refuse"`: the first pair under the floor, at the token the person set (the ink's, else the ground's).
    pub fn refusal(&self) -> Option<Error> {
        let (ink, ground, r) = self
            .colours
            .low()
            .first()
            .copied()
            .filter(|_| self.contrast == Contrast::Refuse)?;
        let at = [ink, theme::token_of(ground)]
            .into_iter()
            .find(|n| self.is_own(n))
            .unwrap_or(ink);
        Some(invalid(
            &format!("theme.tokens.{at}"),
            &format!(
                "{ink} on {ground} is {:.1}, under {}",
                theme::shown(r),
                theme::floor_of(ink, ground)
            ),
        ))
    }
}

/// What the bar shows, pushed by the service beside its lines: the tmux side reads them as DANEEL_<NAME> (nix/tmux/bar.nix `pushed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BarSettings {
    /// `bar.ctx.show`: how much context the current tab's agent has used.
    pub ctx_show: bool,
    /// `bar.ctx.warn_pct`: from this many percent in yellow.
    pub ctx_warn: u8,
    /// `bar.limits.warn_pct`: a window of the plan's limits from this many percent in yellow.
    pub limits_warn: u8,
    /// `away.show_s`: how long the line of what happened while away stays.
    pub away_show: u8,
    /// `bar.clock`: the hosts line ends with the time.
    pub clock: bool,
    /// `bar.key_strip`: while prefix is held the first line says what comes next.
    pub key_strip: bool,
    /// `bar.hover`: a cut name shown whole where the pointer rests (nix/tmux/hover.nix); false binds no move.
    pub hover: bool,
    /// `mouse.drag.threshold_cells`: how far a press moves before it is a drag.
    pub drag_cells: u8,
    /// `mouse.drag.edge_pct`: the outer share of a pane that is a split at that edge.
    pub drag_edge: u8,
    /// `mouse.drag.dwell_ms`: how long a dragged tab rests on another before a drop is for that one.
    pub drag_dwell: u16,
    /// `motion.drop_flash_ms`: how long a dropped tab stays in the drag's colour; 0, not at all.
    pub drop_flash: u16,
    /// `panel.size`: the panel's popup in a wide client, percent of its width and height.
    pub panel_size: (u8, u8),
    /// Switches of the bar's mouse and of the away line: `mouse.counts_click` (panel), `mouse.right_click_menu`, `mouse.double_click`
    /// (rename), `mouse.drag.enabled`, `away.enabled`.
    pub counts_click: bool,
    pub right_menu: bool,
    pub double_click: bool,
    /// `mouse.select_one`: the modifier of the click on the bar that chooses one tab; the other takes the range.
    pub select_one: &'static str,
    pub drag_on: bool,
    pub away_on: bool,
    /// `bar.rows_max`: lines of tabs at most; the wheel on the bar scrolls the rest by lines.
    pub rows_max: u8,
    /// `bar.groups`, `bar.cell_min`, `bar.pill.style`, `bar.group.background`: the grid of tabs and its groups. `bar.group.border` is for
    /// pictures under the text only: the text bar draws the same with it or without.
    pub groups: &'static str,
    pub cell_min: u8,
    pub pill_style: &'static str,
    pub group_background: bool,
    pub group_border: bool,
    /// `bar.counts_fixed`: the counts take their 15 columns always; false, as wide as their text.
    pub counts_fixed: bool,
    /// `ui.motion`.
    pub motion: Motion,
    /// `ui.lang`: what the service resolves at start and publishes as DANEEL_LANG.
    pub lang: daneel_i18n::Choice,
    /// `notify.toast.{failure,host,result,hint}_s`, in milliseconds, in that order (board 23).
    pub toast_ms: [u32; 4],
}

/// Board 47: what is said outside tmux (`notify.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NotifySettings {
    /// `notify.providers`: the hosts line's toast, the desktop's notification.
    pub tmux: bool,
    pub desktop: bool,
    /// `notify.on`, `notify.quiet_allow`: asks, error, done as bits 1, 2, 4 ([`NOTIFY_KINDS`]).
    pub on: u8,
    pub quiet_allow: u8,
    pub delay_s: u16,
    pub away_s: u16,
    /// `notify.group_s`: how long a shown notification takes in new items by replacing itself.
    pub group_s: u16,
    /// `notify.done_group_s`: the least between two notifications for done items alone.
    pub done_group_s: u16,
    /// `notify.quiet_hours` as minutes of the day, start and end.
    pub quiet: Option<(u16, u16)>,
}

/// The words of `notify.on` and `notify.quiet_allow`, bit 1 << index.
pub const NOTIFY_KINDS: [&str; 3] = ["asks", "error", "done"];

/// `notify.quiet_hours`: "HH:MM-HH:MM" as minutes of the day; empty: none.
pub fn quiet_hours(text: &str) -> Result<Option<(u16, u16)>, &'static str> {
    const BAD: &str = "must be HH:MM-HH:MM, two different times, or empty";
    if text.is_empty() {
        return Ok(None);
    }
    let minutes = |t: &str| -> Result<u16, &'static str> {
        // two digits each: u16's parse takes a leading + (audit)
        if t.len() != 5
            || !t.bytes().enumerate().all(|(i, b)| {
                if i == 2 {
                    b == b':'
                } else {
                    b.is_ascii_digit()
                }
            })
        {
            return Err(BAD);
        }
        let (h, m) = t.split_once(':').ok_or(BAD)?;
        let (h, m): (u16, u16) = (h.parse().map_err(|_| BAD)?, m.parse().map_err(|_| BAD)?);
        if h > 23 || m > 59 || t.len() != 5 {
            return Err(BAD);
        }
        Ok(h * 60 + m)
    };
    let (a, b) = text.split_once('-').ok_or(BAD)?;
    let (a, b) = (minutes(a)?, minutes(b)?);
    if a == b { Err(BAD) } else { Ok(Some((a, b))) }
}

/// How a host that does not answer is tried again: after `min`, doubling up to `max`; answering for `stable` starts it over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reconnect {
    pub min: Duration,
    pub max: Duration,
    pub stable: Duration,
    /// A host a person must fix (board 44's ⚠) is not polled; still tried this often (ANSWER d5a-park (b)).
    pub parked: Duration,
}

impl Reconnect {
    pub const DEFAULT: Reconnect = Reconnect {
        min: Duration::from_millis(500),
        max: Duration::from_secs(120),
        stable: Duration::from_secs(60),
        parked: Duration::from_secs(600),
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub name: String,
    /// What ssh connects to: an alias of the ssh configuration or `user@host`.
    pub ssh: String,
    pub agent: String,
    /// The agent is sent along with every call: nothing has to be installed there.
    pub streamed: bool,
    pub enabled: bool,
    /// This machine: asked without ssh.
    pub local: bool,
    /// What is shown for it (hosts.<n>.alias, board 27); `None`: the name.
    pub alias: Option<String>,
    /// Folders besides the login's home where `new` may start a session (hosts.<n>.new_roots; absolute, as the host has them).
    pub new_roots: Vec<String>,
    /// hosts.<n>.sync: false where sync.command's program does not run, so none of its sessions is ever moved (Continue here not offered).
    pub sync: bool,
}

/// Without the alias: a request carries the configuration's hash, and `daneel alias` changes it in a running service, whose requests must
/// still be taken after it (and the panel's: it reloads on another hash).
impl std::hash::Hash for Host {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let Host {
            name,
            ssh,
            agent,
            streamed,
            enabled,
            local,
            alias: _,
            new_roots: _,
            sync: _,
        } = self;
        (name, ssh, agent, streamed, enabled, local).hash(state);
    }
}

impl Host {
    /// What the bar, the panel and the menus show for it.
    pub fn label(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.name)
    }
}

impl Config {
    pub fn enabled_hosts(&self) -> impl Iterator<Item = &Host> {
        self.hosts.iter().filter(|h| h.enabled)
    }
}

/// `$XDG_CONFIG_HOME/daneel` or `~/.config/daneel`. As the XDG specification says, a relative XDG_CONFIG_HOME is ignored.
pub fn dir() -> Option<PathBuf> {
    let abs = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    abs("XDG_CONFIG_HOME")
        .or_else(|| abs("HOME").map(|h| h.join(".config")))
        .map(|d| d.join("daneel"))
}

/// Loads every layer of a configuration directory.
pub fn load_dir(dir: &Path) -> Result<Config, Error> {
    Layers::load(dir)?.config()
}

/// What one file says, unchecked: the tree of a file to import.
pub fn read_tree(file: &Path) -> Result<Value, Error> {
    Ok(layers::Layer::read(file, false)?.tree)
}

/// Loads one file, without layers.
pub fn load_file(file: &Path) -> Result<Config, Error> {
    Layers::file(file)?.config()
}

fn merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.iter_mut().find(|(have, _)| *have == k) {
                    Some((_, slot)) => merge(slot, v),
                    None => b.push((k, v)),
                }
            }
        }
        (b, v) => *b = v,
    }
}

/// Validates a tree.
pub fn from_value(tree: Value) -> Result<Config, Error> {
    Layers::of(tree).config()
}

fn build(tree: &Value) -> Result<Config, Error> {
    let t = Table::new(tree, "")?;
    t.only(&keys::sections())?;

    let s = t.table("self")?;
    s.only(&keys::under("self"))?;
    let self_name = s.str("name")?.map(str::to_owned);
    if let Some(n) = &self_name {
        check_name(n, "self.name")?;
    }

    let p = t.table("poll")?;
    p.only(&keys::under("poll"))?;
    let interval = p.int("interval_ms", 500, 3_600_000)?.unwrap_or(2000);
    let timeout = p.int("timeout_ms", 100, 60_000)?.unwrap_or(5000);

    let h = t.table("ssh")?;
    h.only(&keys::under("ssh"))?;
    let ssh_program = h.str("program")?.unwrap_or("ssh").to_owned();
    if bad_word(&ssh_program) {
        return Err(invalid("ssh.program", "must be a program name or path"));
    }
    let ssh_config = h.str("config")?.map(str::to_owned);
    if ssh_config
        .as_deref()
        .is_some_and(|c| !c.starts_with('/') || bad_word(c))
    {
        return Err(invalid("ssh.config", "must be an absolute path"));
    }

    let ssh_identity = h.str("identity")?.map(str::to_owned);
    if ssh_identity
        .as_deref()
        .is_some_and(|c| !c.starts_with('/') || bad_word(c) || c.contains(['"', '%']))
    {
        // ssh would read those two as part of its own syntax.
        return Err(invalid(
            "ssh.identity",
            "must be an absolute path without quotes or percent signs",
        ));
    }

    let y = t.table("sync")?;
    y.only(&keys::under("sync"))?;
    // "none", the docs' word for unset, is unset (audit: it turned continuing on)
    let sync_command = y
        .str("command")?
        .filter(|c| *c != "none")
        .map(str::to_owned);
    // a name found on PATH, or an absolute path: a relative one would be found from the project folder the tab runs in (audit)
    if sync_command.as_deref().is_some_and(|c| {
        bad_word(c) || c.ends_with(';') || (c.contains('/') && !c.starts_with('/'))
    }) {
        return Err(invalid(
            "sync.command",
            "must be a program name or an absolute path",
        ));
    }

    let ts = t.table("tailscale")?;
    ts.only(&keys::under("tailscale"))?;
    // as sync.command
    let tailscale_program = ts
        .str("program")?
        .filter(|c| *c != "none")
        .map(str::to_owned);
    if tailscale_program.as_deref().is_some_and(|c| {
        bad_word(c) || c.ends_with(';') || (c.contains('/') && !c.starts_with('/'))
    }) {
        return Err(invalid(
            "tailscale.program",
            "must be a program name or an absolute path",
        ));
    }

    let ib = t.table("inbox")?;
    ib.only(&keys::under("inbox"))?;
    let inbox_url = ib.str("url")?.filter(|u| *u != "none");
    let token_file = ib.str("token_file")?;
    let report_window = ib.bool("report_window")?.unwrap_or(false);
    if let Some(u) = inbox_url
        && !valid_url(u)
    {
        return Err(invalid(
            "inbox.url",
            "must be an https URL without spaces, quotes or backslashes",
        ));
    }
    if token_file.is_some_and(|f| !f.starts_with('/') || bad_word(f)) {
        return Err(invalid("inbox.token_file", "must be an absolute path"));
    }
    let inbox = match (inbox_url, token_file) {
        (None, _) => None,
        (Some(_), None) => {
            return Err(invalid(
                "inbox.token_file",
                "is needed with inbox.url: the file with this machine's token",
            ));
        }
        (Some(_), Some(_)) if self_name.is_none() => {
            return Err(invalid(
                "inbox.url",
                "needs self.name: the report says which machine it is",
            ));
        }
        (Some(u), Some(f)) => Some(Inbox {
            url: u.trim_end_matches('/').to_owned(),
            token_file: f.into(),
            report_window,
        }),
    };

    let a = t.table("asks")?;
    a.only(&keys::under("asks"))?;
    let asks_reviewer = a.str("reviewer")?.filter(|c| *c != "none");
    if asks_reviewer.is_some_and(|c| c.strip_prefix("role:").is_none() && !valid_conversation(c)) {
        return Err(invalid(
            "asks.reviewer",
            "must be a conversation id: 1 to 128 of a-z, A-Z, 0-9, ., - and _, role:NAME of a role of one holder, or none",
        ));
    }
    let asks_reviewer = asks_reviewer.map(str::to_owned);
    let asks_private_groups = match a.get("private_groups") {
        None => Vec::new(),
        Some(Value::Array(list)) => {
            let mut out: Vec<String> = Vec::with_capacity(list.len());
            for v in list {
                match v.as_str() {
                    Some(g) if valid_group(g) && !out.iter().any(|o| o == g) => {
                        out.push(g.to_owned())
                    }
                    _ => {
                        return Err(invalid(
                            &a.at("private_groups"),
                            "must be a list of group names, each once (1 to 24 characters, no blank at an end, no control or invisible character, # or %)",
                        ));
                    }
                }
            }
            out
        }
        Some(v) => return Err(wrong(&a.at("private_groups"), "a list of group names", v)),
    };

    let roles = roles(&t.table("roles")?)?;
    // role:NAME: whoever holds that role, which must be one of one holder (a role of many would make several reviewers)
    if let Some(name) = asks_reviewer
        .as_deref()
        .and_then(|r| r.strip_prefix("role:"))
        && !roles.iter().any(|d| d.name == name && d.one)
    {
        return Err(invalid(
            "asks.reviewer",
            &format!("role:{name} names no role of one holder (roles.{name}.holders = \"one\")"),
        ));
    }

    // restart.by: a role of one holder, or a conversation id (as asks.reviewer: that conversation's pane, the asking process in it)
    let r = t.table("restart")?;
    r.only(&keys::under("restart"))?;
    let restart_by = r.str("by")?.filter(|c| *c != "none").map(str::to_owned);
    if let Some(by) = &restart_by {
        let ok = match by.strip_prefix("role:") {
            Some(name) => roles.iter().any(|d| d.name == name && d.one),
            None => valid_conversation(by),
        };
        if !ok {
            return Err(invalid(
                "restart.by",
                "must be role:NAME of a role of one holder (roles.NAME.holders = \"one\"), a conversation id (1 to 128 of a-z, A-Z, 0-9, ., - and _), or none",
            ));
        }
    }

    let l = t.table("log")?;
    l.only(&keys::under("log"))?;
    let log_level = match l.str("level")? {
        None => Level::Info,
        Some(s) => Level::parse(s)
            .ok_or_else(|| invalid("log.level", "must be debug, info, warn or error"))?,
    };

    let x = t.table("tmux")?;
    x.only(&keys::under("tmux"))?;
    let tmux_socket = x.str("socket")?.map(str::to_owned);
    if tmux_socket
        .as_deref()
        .is_some_and(|c| !c.starts_with('/') || bad_word(c))
    {
        return Err(invalid("tmux.socket", "must be an absolute path"));
    }
    let tmux_push = x.bool("push")?.unwrap_or(false);
    if tmux_push && self_name.is_none() {
        // The line would leave out this machine without saying so.
        return Err(invalid("tmux.push", "needs self.name"));
    }

    let (keys, keys_preset) = keys(&t.table("panel")?)?;
    let prefix_keys = prefix_keys(&t.table("keys")?)?;
    let peek_stop = peek_stop(&t.table("peek")?)?;

    let st = t.table("stale")?;
    st.only(&keys::under("stale"))?;
    let stale_after = st.int("after_s", 60, 86_400)?.unwrap_or(600);
    let co = t.table("counts")?;
    co.only(&keys::under("counts"))?;
    let count_stale = co.bool("stale_hosts")?.unwrap_or(true);
    let sn = t.table("snooze")?;
    sn.only(&keys::under("snooze"))?;
    let snooze_minutes = sn.int("minutes", 1, 240)?.unwrap_or(15);
    let nx = t.table("next")?;
    nx.only(&keys::under("next"))?;
    let next_chain = nx.int("chain_s", 60, 3600)?.unwrap_or(600);
    let rc = t.table("reconnect")?;
    rc.only(&keys::under("reconnect"))?;
    let reconnect = Reconnect {
        min: rc
            .millis("min_s", 100, 10_000)?
            .map_or(Reconnect::DEFAULT.min, Duration::from_millis),
        max: rc
            .int("max_s", 10, 3600)?
            .map_or(Reconnect::DEFAULT.max, Duration::from_secs),
        stable: rc
            .int("stable_s", 10, 3600)?
            .map_or(Reconnect::DEFAULT.stable, Duration::from_secs),
        parked: rc
            .int("parked_recheck_s", 60, 86_400)?
            .map_or(Reconnect::DEFAULT.parked, Duration::from_secs),
    };
    // Unreachable with today's ranges (min_s ≤ 10 ≤ max_s); kept for when one of them changes.
    if reconnect.min > reconnect.max {
        return Err(invalid(
            "reconnect.min_s",
            "must not be longer than reconnect.max_s",
        ));
    }
    let pv = t.table("privacy")?;
    pv.only(&keys::under("privacy"))?;
    let ex = t.table("export")?;
    ex.only(&keys::under("export"))?;
    let export_format = match ex.str("format")? {
        None => "txt",
        Some(f @ ("txt" | "ansi" | "md")) => f,
        Some(_) => return Err(invalid("export.format", "must be txt, ansi or md")),
    };
    let export_dir = ex.str("dir")?.map(str::to_owned);
    if export_dir
        .as_deref()
        .is_some_and(|d| !(d.starts_with('/') || d.starts_with("~/")) || bad_word(d))
    {
        return Err(invalid(
            "export.dir",
            "must be an absolute path or one under ~/",
        ));
    }
    let bt = t.table("bar")?;
    bt.only(&keys::under("bar"))?;
    let bc = bt.table("ctx")?;
    bc.only(&keys::under("bar.ctx"))?;
    let bl = bt.table("limits")?;
    bl.only(&keys::under("bar.limits"))?;
    let pill = bt.table("pill")?;
    pill.only(&keys::under("bar.pill"))?;
    let group = bt.table("group")?;
    group.only(&keys::under("bar.group"))?;
    let remote = bt.table("remote")?;
    remote.only(&keys::under("bar.remote"))?;
    let mo = t.table("mouse")?;
    mo.only(&keys::under("mouse"))?;
    let md = mo.table("drag")?;
    md.only(&keys::under("mouse.drag"))?;
    let mt = t.table("motion")?;
    mt.only(&keys::under("motion"))?;
    let ui = t.table("ui")?;
    ui.only(&keys::under("ui"))?;
    let th = t.table("theme")?;
    th.only(&keys::under("theme"))?;
    let tk = th.table("tokens")?;
    tk.only(&keys::under("theme.tokens"))?;
    let theme = theme_settings(&th, &tk)?;
    let aw = t.table("away")?;
    aw.only(&keys::under("away"))?;
    let nf = t.table("notify")?;
    nf.only(&keys::under("notify"))?;
    let nt = nf.table("toast")?;
    nt.only(&keys::under("notify.toast"))?;
    let shown = |k: &str, d: u64| nt.millis(k, 500, 10_000).map(|v| v.unwrap_or(d) as u32);
    let bits = |k: &str, d: u8| -> Result<u8, Error> {
        Ok(match nf.words(k, &NOTIFY_KINDS)? {
            None => d,
            Some(ws) => ws.iter().fold(0, |b, w| {
                b | 1 << NOTIFY_KINDS.iter().position(|k| k == w).unwrap_or(0)
            }),
        })
    };
    let providers = nf.words("providers", &["tmux", "desktop", "none"])?;
    if providers
        .as_ref()
        .is_some_and(|p| p.contains(&"none") && p.len() > 1)
    {
        return Err(invalid(&nf.at("providers"), "none is alone or not there"));
    }
    let provider = |w: &str| providers.as_ref().is_none_or(|p| p.contains(&w));
    let notify = NotifySettings {
        tmux: provider("tmux"),
        desktop: provider("desktop"),
        on: bits("on", 0b111)?,
        quiet_allow: bits("quiet_allow", 0)?,
        delay_s: nf.int("delay_s", 1, 300)?.unwrap_or(10) as u16,
        away_s: nf.int("away_s", 30, 3600)?.unwrap_or(300) as u16,
        group_s: nf.int("group_s", 0, 3600)?.unwrap_or(30) as u16,
        done_group_s: nf.int("done_group_s", 0, 3600)?.unwrap_or(300) as u16,
        quiet: match nf.str("quiet_hours")? {
            None => None,
            Some(t) => quiet_hours(t).map_err(|why| invalid(&nf.at("quiet_hours"), why))?,
        },
    };
    let bar = BarSettings {
        ctx_show: bc.bool("show")?.unwrap_or(true),
        ctx_warn: bc.int("warn_pct", 50, 99)?.unwrap_or(85) as u8,
        limits_warn: bl.int("warn_pct", 1, 100)?.unwrap_or(80) as u8,
        away_show: aw.int("show_s", 2, 60)?.unwrap_or(8) as u8,
        clock: bt.bool("clock")?.unwrap_or(true),
        key_strip: bt.bool("key_strip")?.unwrap_or(true),
        hover: bt.bool("hover")?.unwrap_or(true),
        drag_cells: md.int("threshold_cells", 1, 4)?.unwrap_or(2) as u8,
        drag_edge: md.int("edge_pct", 10, 40)?.unwrap_or(25) as u8,
        drag_dwell: md.int("dwell_ms", 150, 1000)?.unwrap_or(350) as u16,
        drop_flash: mt.int("drop_flash_ms", 0, 1000)?.unwrap_or(200) as u16,
        counts_click: word(&mo, "counts_click", "panel")?,
        right_menu: mo.bool("right_click_menu")?.unwrap_or(true),
        double_click: word(&mo, "double_click", "rename")?,
        select_one: choice(&mo, "select_one", &["ctrl", "alt"])?,
        drag_on: md.bool("enabled")?.unwrap_or(true),
        away_on: aw.bool("enabled")?.unwrap_or(true),
        rows_max: bt.int("rows_max", 1, 12)?.unwrap_or(4) as u8,
        groups: choice(&bt, "groups", &["side", "header", "off"])?,
        cell_min: bt.int("cell_min", 18, 80)?.unwrap_or(24) as u8,
        pill_style: choice(&pill, "style", &["neutral", "fill", "border", "bare"])?,
        group_background: group.bool("background")?.unwrap_or(true),
        group_border: group.bool("border")?.unwrap_or(true),
        counts_fixed: bt.bool("counts_fixed")?.unwrap_or(true),
        toast_ms: [
            shown("failure_s", 4000)?,
            shown("host_s", 1500)?,
            shown("result_s", 1500)?,
            shown("hint_s", 3000)?,
        ],
        motion: match ui.str("motion")? {
            None | Some("full") => Motion::Full,
            Some("reduced") => Motion::Reduced,
            Some("off") => Motion::Off,
            Some(_) => return Err(invalid(&ui.at("motion"), "must be full, reduced or off")),
        },
        lang: match ui.str("lang")? {
            None => daneel_i18n::Choice::Auto,
            Some(s) => daneel_i18n::Choice::parse(s)
                .ok_or_else(|| invalid(&ui.at("lang"), "must be auto, en, es or pl"))?,
        },
        panel_size: match t.table("panel")?.str("size")? {
            None => (66, 68),
            Some(s) => size(s).ok_or_else(|| {
                invalid(
                    "panel.size",
                    "must be W%xH%, each from 30 to 100, as 66%x68%",
                )
            })?,
        },
    };
    let w = t.table("window")?;
    w.only(&keys::under("window"))?;
    // "none", as sync.command: no terminal is started, `daneel window` says how to open one by hand
    let window_terminal = match w.str("terminal")? {
        None => Some("kitty".to_owned()),
        Some("none") => None,
        // a name found on PATH, or an absolute path, as sync.command
        Some(c) if bad_word(c) || c.ends_with(';') || (c.contains('/') && !c.starts_with('/')) => {
            return Err(invalid(
                "window.terminal",
                "must be a program name or an absolute path",
            ));
        }
        Some(c) => Some(c.to_owned()),
    };
    let window_session = w.str("session")?.unwrap_or("main");
    if !valid_name(window_session) {
        return Err(invalid(
            "window.session",
            "must be 1 to 32 of a-z, 0-9 and -, not starting with -",
        ));
    }
    let window_session = window_session.to_owned();

    let mut open = OnOpen {
        sync_names: Vec::new(),
        window_terminal,
        window_session,
        preview_lines: t.table("panel")?.int("preview_lines", 0, 20)?.unwrap_or(6) as u8,
        redact_export: pv.bool("redact_export")?.unwrap_or(true),
        export_format: export_format.to_owned(),
        export_dir,
        palette_history: pv.bool("palette_history")?.unwrap_or(true),
        show_shells: t.table("panel")?.bool("show_shells")?.unwrap_or(false),
        groups: t.table("panel")?.bool("groups")?.unwrap_or(true),
        ask_text: t.table("panel")?.bool("ask_text")?.unwrap_or(false),
        by_project: t.table("panel")?.bool("by_project")?.unwrap_or(false),
    };

    let mut hosts = Vec::new();
    let hs = t.table("hosts")?;
    for (name, v) in hs.entries {
        let path = key_text(&["hosts", name]);
        check_name(name, &path)?;
        let h = Table::new(v, &path)?;
        h.only(&keys::under("hosts.<name>"))?;
        let ssh = h.str("ssh")?.unwrap_or(name);
        // It goes on ssh's command line, where a leading dash would be an option.
        if !ssh_name_ok(ssh) {
            return Err(invalid(
                &format!("{path}.ssh"),
                "must be a host name or an ssh alias",
            ));
        }
        let agent = h.str("agent")?.unwrap_or("daneel-agent");
        if bad_word(agent) {
            return Err(invalid(
                &format!("{path}.agent"),
                "must be a program name or path",
            ));
        }
        let streamed = match h.str("deliver")? {
            None | Some("installed") => false,
            Some("streamed") => true,
            Some(_) => {
                return Err(invalid(
                    &format!("{path}.deliver"),
                    "must be installed or streamed",
                ));
            }
        };
        let alias = h.str("alias")?;
        if alias.is_some_and(|a| !valid_label(a)) {
            return Err(invalid(
                &format!("{path}.alias"),
                "must be 1 to 12 columns of printable characters, without # or %",
            ));
        }
        let path_roots = format!("{path}.new_roots");
        let new_roots = match h.get("new_roots") {
            None => Vec::new(),
            Some(Value::Array(a)) => {
                let mut roots = Vec::with_capacity(a.len());
                for v in a {
                    let r = v
                        .as_str()
                        .ok_or_else(|| wrong(&path_roots, "a list of absolute folders", v))?;
                    // as the agent's folder check: absolute, no . or .. part, no control character (they go on ssh's command line)
                    let parts_ok = !r.split('/').any(|p| p == "." || p == "..");
                    // / would hold everything (coordinator's audit); the agent refuses a root that is / once its links are followed
                    let everything = r.trim_end_matches('/').is_empty();
                    // ' and \ as in a folder (a login shell outside the sh family); a leading //, which bash as sh keeps through cd -P
                    if !r.starts_with('/')
                        || r.starts_with("//")
                        || r.contains(['\'', '\\'])
                        || everything
                        || !parts_ok
                        || r.chars().any(char::is_control)
                        || r.len() > 1024
                    {
                        return Err(invalid(
                            &path_roots,
                            &format!("{r:?}: must be an absolute folder"),
                        ));
                    }
                    roots.push(r.to_owned());
                }
                if roots.len() > 16 {
                    return Err(invalid(&path_roots, "at most 16 folders"));
                }
                roots
            }
            Some(v) => return Err(wrong(&path_roots, "a list of absolute folders", v)),
        };
        if let Some(w) = h.str("sync_name")? {
            if !valid_holder(w) {
                return Err(invalid(
                    &format!("{path}.sync_name"),
                    "must be 1 to 32 of A-Z, a-z, 0-9, _ and -, not starting with -: the sync program's word for that machine",
                ));
            }
            open.sync_names.push((name.clone(), w.to_owned()));
        }
        hosts.push(Host {
            name: name.clone(),
            ssh: ssh.to_owned(),
            agent: agent.to_owned(),
            streamed,
            enabled: h.bool("enabled")?.unwrap_or(true),
            local: self_name.as_deref() == Some(name),
            alias: alias.filter(|a| a != name).map(str::to_owned),
            new_roots,
            sync: h.bool("sync")?.unwrap_or(true),
        });
    }
    if let Some(n) = &self_name
        && !hosts.iter().any(|h| h.local)
    {
        hosts.push(Host {
            name: n.clone(),
            ssh: n.clone(),
            agent: "daneel-agent".to_owned(),
            streamed: false,
            enabled: true,
            local: true,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        });
    }
    hosts.sort_by(|a, b| a.name.cmp(&b.name));
    open.sync_names.sort();
    // bar.remote.hosts: machines of hosts.<name>, each once
    let remote_show = choice(&remote, "show", &["all", "chosen", "off"])?;
    let bar_remote_hosts = match remote.get("hosts") {
        None => Vec::new(),
        Some(Value::Array(a)) => {
            let mut out: Vec<String> = Vec::with_capacity(a.len());
            for v in a {
                match v.as_str() {
                    Some(n) if hosts.iter().any(|h| h.name == n) && !out.iter().any(|o| o == n) => {
                        out.push(n.to_owned());
                    }
                    _ => {
                        return Err(invalid(
                            &remote.at("hosts"),
                            "must be a list of hosts.<name>, each once",
                        ));
                    }
                }
            }
            out
        }
        Some(v) => return Err(wrong(&remote.at("hosts"), "a list of hosts.<name>", v)),
    };

    Ok(Config {
        self_name,
        poll_interval: Duration::from_millis(interval),
        poll_timeout: Duration::from_millis(timeout),
        ssh_program,
        ssh_config,
        ssh_identity,
        sync_command,
        tailscale_program,
        inbox,
        asks_reviewer,
        asks_private_groups,
        restart_by,
        roles,
        log_level,
        tmux_socket,
        tmux_push,
        keys,
        keys_preset,
        prefix_keys,
        peek_stop,
        stale_after: Duration::from_secs(stale_after),
        count_stale,
        snooze_minutes: snooze_minutes as i64,
        next_chain: Duration::from_secs(next_chain),
        reconnect,
        open,
        bar,
        bar_remote: RemoteBar {
            show: remote_show,
            hosts: bar_remote_hosts,
        },
        notify,
        theme,
        hosts,
    })
}

fn keys(p: &Table) -> Result<(Keymap, keymap::Preset), Error> {
    p.only(&keys::under("panel"))?;
    let preset = p.str("preset")?.unwrap_or("default");
    let named = keymap::PRESETS
        .iter()
        .copied()
        .find(|n| *n == preset)
        .unwrap_or("default");
    let mut map = Keymap::preset(preset).ok_or_else(|| {
        let m = format!("must be one of: {}", keymap::PRESETS.join(", "));
        invalid("panel.preset", &m)
    })?;
    let k = p.table("keys")?;
    k.only(&keys::under("panel.keys"))?;
    let mut own: Vec<(String, &str)> = Vec::new();
    for (name, v) in k.entries {
        let path = k.at(name);
        let words = match v {
            Value::Array(a) => a.as_slice(),
            v => std::slice::from_ref(v),
        };
        let mut list = Vec::with_capacity(words.len());
        for w in words {
            let key = w
                .as_str()
                .ok_or_else(|| wrong(&path, "a key or a list of keys", w))?;
            if let Some(why) = keymap::unfit(key) {
                return Err(invalid(&path, &format!("{key:?}: {why}")));
            }
            if let Some((_, other)) = own.iter().find(|(k, _)| k == key) {
                let m = if other == name {
                    format!("{key} is there twice")
                } else {
                    format!("{key} is also the key of {}", k.at(other))
                };
                return Err(invalid(&path, &m));
            }
            own.push((key.to_owned(), name));
            list.push(key.to_owned());
        }
        map.set(name, list);
    }
    Ok((map, keymap::Preset(named)))
}

/// peek.keys.stop: a key as keys.prefix.* takes it, and one the agent takes as Peek's stop key, or none.
fn peek_stop(t: &Table) -> Result<Option<Option<String>>, Error> {
    t.only(&keys::under("peek"))?;
    let k = t.table("keys")?;
    k.only(&keys::under("peek.keys"))?;
    let path = k.at("stop");
    match k.str("stop")? {
        None => Ok(None),
        Some("none") => Ok(Some(None)),
        Some(key) => {
            let word =
                keymap::tmux_key(key).map_err(|why| invalid(&path, &format!("{key:?}: {why}")))?;
            keymap::peek_stop_key(&word)
                .map_err(|why| invalid(&path, &format!("{key:?}: {why}")))?;
            Ok(Some(Some(word)))
        }
    }
}

fn prefix_keys(k: &Table) -> Result<keymap::PrefixKeys, Error> {
    k.only(&keys::under("keys"))?;
    let p = k.table("prefix")?;
    p.only(&keys::under("keys.prefix"))?;
    let mut given: [Option<Option<String>>; 5] = Default::default();
    for (name, v) in p.entries {
        let path = p.at(name);
        let key = v.as_str().ok_or_else(|| wrong(&path, "a key or none", v))?;
        let word = if key == "none" {
            None
        } else {
            let word =
                keymap::tmux_key(key).map_err(|why| invalid(&path, &format!("{key:?}: {why}")))?;
            // compared as tmux writes them: C-M-x and M-C-x are one key
            if let Some(i) = given
                .iter()
                .position(|g| g.as_ref().is_some_and(|g| g.as_ref() == Some(&word)))
            {
                let m = format!("{key} is also the key of {}", p.at(keymap::PREFIX[i].0));
                return Err(invalid(&path, &m));
            }
            Some(word)
        };
        if let Some(i) = keymap::PREFIX.iter().position(|(n, _)| n == name) {
            given[i] = Some(word);
        }
    }
    Ok(keymap::PrefixKeys::new(given))
}

fn invalid(path: &str, message: &str) -> Error {
    Error::new(Code::ConfigInvalid, message).at(path)
}

fn wrong(path: &str, want: &str, got: &Value) -> Error {
    let got = match got {
        Value::Bool(_) | Value::Int(_) | Value::Float(_) => got.to_string(),
        v => v.kind().to_owned(),
    };
    invalid(path, &format!("must be {want}, not {got}"))
}

/// One of `words`, the first when the key is not there.
fn choice(t: &Table, key: &str, words: &[&'static str]) -> Result<&'static str, Error> {
    let Some(said) = t.str(key)? else {
        return Ok(words[0]);
    };
    words
        .iter()
        .find(|&&w| w == said)
        .copied()
        .ok_or_else(|| invalid(&t.at(key), &format!("must be {}", words.join(", "))))
}

/// An on/off key with a word for on: true for that word or unset, false for `off`.
fn word(t: &Table, key: &str, on: &str) -> Result<bool, Error> {
    match t.str(key)? {
        None => Ok(true),
        Some(w) if w == on => Ok(true),
        Some("off") => Ok(false),
        Some(_) => Err(invalid(&t.at(key), &format!("must be {on} or off"))),
    }
}

/// One of `words` (the key's own, from the registry's order), the first when absent.
fn pick(t: &Table, key: &str, words: &[&'static str]) -> Result<usize, Error> {
    match t.str(key)? {
        None => Ok(0),
        Some(w) => words
            .iter()
            .position(|x| *x == w)
            .ok_or_else(|| invalid(&t.at(key), &format!("must be {}", words.join(", ")))),
    }
}

/// `#rrggbb`, either case.
pub fn colour(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(h, 16).ok()
}

fn theme_settings(th: &Table, tk: &Table) -> Result<ThemeSettings, Error> {
    let name = ["dark", "light"][pick(th, "name", &["dark", "light"])?];
    let no_color =
        [NoColor::Auto, NoColor::On, NoColor::Off][pick(th, "no_color", &["auto", "on", "off"])?];
    let glyphs = [Glyphs::Unicode, Glyphs::Ascii][pick(th, "glyphs", &["unicode", "ascii"])?];
    let contrast = [Contrast::Warn, Contrast::Refuse, Contrast::Off]
        [pick(th, "contrast", &["warn", "refuse", "off"])?];
    let mut colours = if name == "light" {
        theme::LIGHT
    } else {
        theme::DARK
    };
    let mut own = 0u32;
    for (i, token) in theme::TOKENS.iter().enumerate() {
        let Some(v) = tk.str(token)? else { continue };
        let c = colour(v).ok_or_else(|| invalid(&tk.at(token), "must be #rrggbb"))?;
        colours.set(token, c);
        own |= 1 << i;
    }
    Ok(ThemeSettings {
        name,
        no_color,
        glyphs,
        contrast,
        own,
        colours,
    })
}

/// `W%xH%`, each 30 to 100.
fn size(s: &str) -> Option<(u8, u8)> {
    let (w, h) = s.split_once('x')?;
    let one = |p: &str| {
        p.strip_suffix('%')?
            .parse::<u8>()
            .ok()
            .filter(|n| (30..=100).contains(n))
    };
    Some((one(w)?, one(h)?))
}

/// A conversation id as `asks.reviewer` takes it: Claude Code's is a UUID, OpenCode's `ses_` and letters and digits; 1 to 128 of a-z, A-Z,
/// 0-9, `.`, `-` and `_`: what the agent's list keeps as it is (its other characters become `_`).
pub fn valid_conversation(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// hosts.<n>.sync_name: one word of a lease line (`STATE HOLDER AGE TTL FREE`), never `-` (the line's "no holder"): 1 to 32 of A-Z, a-z,
/// 0-9, `_` and `-`, not starting with `-`. The installed lease-based sync program writes its machine word as `[A-Z0-9_]{1,32}` (read in
/// it: plans' audit of Move, M2); the rule takes that and a little more, nothing that could split or end the line.
pub fn valid_holder(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A label (hosts.<n>.alias): 1 to 12 columns, counted from above (anything from U+1100 on as two, which tmux may draw as one), so that it
/// never takes more; printable, no space at either end; no `#` (tmux would read a format or a style in it), no `%` (the status line and
/// the prompt's text go through strftime: audits D4e, `%s` drew the time) and not ␞ or ␟ (what separates
/// the records of DANEEL_ALIASES and DANEEL_HIDDEN); none of the characters that join with the one before or take no column.
pub fn valid_label(s: &str) -> bool {
    let joins = |c: char| matches!(c, '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}');
    let mut cols = 0;
    for c in s.chars() {
        if c.is_control() || joins(c) || matches!(c, '#' | '%' | '␞' | '␟') {
            return false;
        }
        cols += if c < '\u{1100}' { 1 } else { 2 };
    }
    (1..=12).contains(&cols)
        && !s.starts_with(char::is_whitespace)
        && !s.ends_with(char::is_whitespace)
}

/// A role of `roles.<name>`: its name is the table's key (`valid_group`'s rule), and only the name, on or off and a stamp ever
/// cross the wire or sit on a pane: the texts are this machine's own, told to a session by its own prompt hook.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RoleDef {
    pub name: String,
    /// `roles.<name>.mark`: one or two cells (`valid_mark`); unset, the name's first character.
    pub mark: String,
    /// `roles.<name>.holders = "one"`: a single session holds it over every machine.
    pub one: bool,
    /// `roles.<name>.gained`; none: `role_gained`'s sentence.
    pub gained: Option<String>,
    /// `roles.<name>.lost`; none: `role_lost`'s sentence.
    pub lost: Option<String>,
    /// `roles.<name>.hold`: Daneel types nothing into the session and its hook lets only a person's prompt through.
    pub hold: bool,
}

/// Roles at most: each is a menu line and a pass over every pane's roles.
pub const ROLES_MOST: usize = 16;
/// A role's text at most, in characters.
pub const ROLE_TEXT_MOST: usize = 1000;

impl RoleDef {
    /// What the session is told when it gets the role.
    pub fn gained_text(&self) -> String {
        self.gained
            .clone()
            .unwrap_or_else(|| role_gained(&self.name))
    }

    /// What the session is told when the role is taken from it.
    pub fn lost_text(&self) -> String {
        self.lost.clone().unwrap_or_else(|| role_lost(&self.name))
    }
}

/// The sentence for a role this machine has no text of: never a text from the wire or a pane.
pub fn role_gained(name: &str) -> String {
    format!("The person gave this session the role {name} in Daneel.")
}

/// The sentence for a role taken off that this machine has no text of.
pub fn role_lost(name: &str) -> String {
    format!("The person took the role {name} from this session in Daneel.")
}

fn roles(r: &Table) -> Result<Vec<RoleDef>, Error> {
    let mut out: Vec<RoleDef> = Vec::with_capacity(r.entries.len());
    for (name, v) in r.entries {
        let path = key_text(&["roles", name]);
        if !valid_role_name(name) {
            return Err(invalid(
                &path,
                "a role's name is a group name that does not end with ;: 1 to 24 characters, no blank at an end, no control or invisible character, # or %",
            ));
        }
        let t = Table::new(v, &path)?;
        t.only(&keys::under("roles.<name>"))?;
        let mark = match t.str("mark")? {
            Some(m) if valid_mark(m) => m.to_owned(),
            Some(_) => {
                return Err(invalid(
                    &format!("{path}.mark"),
                    "must be one or two cells, printable, no blank, # or %",
                ));
            }
            // the name's first character, where that is a mark by itself
            None => match name.chars().next().map(String::from) {
                Some(m) if valid_mark(&m) => m,
                _ => {
                    return Err(invalid(
                        &format!("{path}.mark"),
                        "is needed: the name's first character is no mark by itself",
                    ));
                }
            },
        };
        let one = match t.str("holders")? {
            None | Some("many") => false,
            Some("one") => true,
            Some(_) => return Err(invalid(&format!("{path}.holders"), "must be one or many")),
        };
        let text = |k: &str| -> Result<Option<String>, Error> {
            match t.str(k)? {
                None => Ok(None),
                Some(x) if valid_role_text(x) => Ok(Some(x.to_owned())),
                Some(_) => Err(invalid(
                    &format!("{path}.{k}"),
                    "must be 1 to 1000 characters on one line: no control, format or invisible character, no blank at an end, no two spaces in a row",
                )),
            }
        };
        let gained = text("gained")?;
        let lost = text("lost")?;
        let hold = t.bool("hold")?.unwrap_or(false);
        if out.iter().any(|o| o.mark == mark) {
            return Err(invalid(
                &format!("{path}.mark"),
                "is another role's mark too",
            ));
        }
        out.push(RoleDef {
            name: name.clone(),
            mark,
            one,
            gained,
            lost,
            hold,
        });
    }
    if out.len() > ROLES_MOST {
        return Err(invalid("roles", "has more than 16 roles"));
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// A role's name: a group name (`valid_group`) that does not end with `;`. Measured on tmux 3.8a: an argv word that ends with `;` is a command
/// separator, `set-option -p -t m:0 @x 'c:a%1+evil;'` stored `c:a%1+evil` and ended the command there (`\;` keeps a `;`); a pane's
/// `@daneel_roles` ends with its last role's name.
pub fn valid_role_name(name: &str) -> bool {
    valid_group(name) && !name.ends_with(';')
}

/// A role's mark: one or two cells (a character from U+1100 on counts two, as `valid_label`), printable, no blank, `#` or `%`.
pub fn valid_mark(s: &str) -> bool {
    let mut cols = 0;
    for c in s.chars() {
        if c.is_control() || c.is_whitespace() || unseen(c) || matches!(c, '#' | '%') {
            return false;
        }
        cols += if c < '\u{1100}' { 1 } else { 2 };
    }
    (1..=2).contains(&cols)
}

/// A role's text (gained, lost): 1 to ROLE_TEXT_MOST characters by the review text's rule (daneel_proto's `order::text_rule`, no blank at an
/// end, no space but U+0020 and never two in a row, no filler that draws as nothing). Refused, never cleaned.
pub fn valid_role_text(s: &str) -> bool {
    let n = s.chars().count();
    (1..=ROLE_TEXT_MOST).contains(&n)
        && daneel_proto::order::text_rule(s, true)
        && !s.starts_with(char::is_whitespace)
        && !s.ends_with(char::is_whitespace)
        && !s.contains("  ")
        && !s.chars().any(|c| {
            (c.is_whitespace() && c != ' ')
                || matches!(
                    c,
                    '\u{34f}'
                        | '\u{115f}'
                        | '\u{1160}'
                        | '\u{3164}'
                        | '\u{ffa0}'
                        | '\u{17b4}'
                        | '\u{17b5}'
                )
        })
}

/// The one rule for a group's name (`@daneel_group`, `daneel group`, asks.private_groups). No `#` (a format) and no `%` (strftime, where the
/// bar reads it with `#{E:}`); nothing that could make it pass for another group's: no unseen character, no blank at an end. A name is only
/// ever data: a word of an argv for `set-option`, never in a format, a range or a command.
pub fn valid_group(name: &str) -> bool {
    let mut n = 0;
    let mut before: Option<char> = None;
    for c in name.chars() {
        if c.is_control() || c == '#' || c == '%' || unseen(c) {
            return false;
        }
        // a variation selector only where it changes a drawing (an emoji or another non-ASCII letter): after ASCII, or first, it draws
        // nothing and "api" + U+FE0E looks as "api"; a combining mark first draws on nothing (re-audit)
        if (('\u{FE00}'..='\u{FE0F}').contains(&c) && !before.is_some_and(|b| !b.is_ascii()))
            || (combining(c) && before.is_none())
        {
            return false;
        }
        before = Some(c);
        n += 1;
    }
    (1..=24).contains(&n)
        && !name.starts_with(char::is_whitespace)
        && !name.ends_with(char::is_whitespace)
}

/// What draws nothing or turns the text around: every format character (Unicode's Cf), the line and paragraph separators, the blank letters
/// and the combining grapheme joiner; and U+FFFD, which is what a byte that is not UTF-8 reads as. Variation selectors stay: emoji have them.
pub fn unseen(c: char) -> bool {
    matches!(
        c,
        '\u{AD}'
            | '\u{34F}'
            | '\u{600}'..='\u{605}'
            | '\u{61C}'
            | '\u{6DD}'
            | '\u{70F}'
            | '\u{890}'..='\u{891}'
            | '\u{8E2}'
            | '\u{115F}'..='\u{1160}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{FFFD}'
            | '\u{110BD}'
            | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E007F}'
            // the supplementary variation selectors (no emoji has them) and the Braille blank, which draws nothing
            | '\u{E0100}'..='\u{E01EF}'
            | '\u{2800}'
    )
}

/// The combining marks' main blocks: one first in a name has nothing to sit on.
fn combining(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

/// `[a-z0-9][a-z0-9-]{0,31}`: host names become tmux session names, file names and arguments.
pub fn valid_name(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=32).contains(&b.len())
        && b[0] != b'-'
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

fn check_name(name: &str, path: &str) -> Result<(), Error> {
    if valid_name(name) {
        Ok(())
    } else {
        Err(invalid(
            path,
            "a machine name is 1 to 32 lower-case letters, digits and dashes, not starting with a dash",
        ))
    }
}

/// Not fit to be an argument of a program: empty, an option, or with control characters.
/// What `hosts.<name>.ssh` may be: a host name or an ssh alias that is safe on ssh's command line.
pub fn ssh_name_ok(ssh: &str) -> bool {
    // U+FFFD: text cleaned of what it held, never the name it was (final re-review)
    !(bad_word(ssh)
        || ssh.contains(char::is_whitespace)
        || ssh.contains("@-")
        || ssh.contains('\u{fffd}'))
}

/// inbox.url: https only; nothing curl's config or a shell could read as its own syntax, and no `{}` `[]`, which curl would read as a pattern of
/// several URLs (no IPv6 literal host, then: a name is needed).
pub fn valid_url(u: &str) -> bool {
    u.len() <= 512
        && u.strip_prefix("https://")
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
        && !u.contains(|c: char| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, '"' | '\\' | '\'' | '{' | '}' | '[' | ']')
        })
}

/// What the inbox needs (docs/inbox.md, the report): set only with inbox.url, inbox.token_file and self.name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Inbox {
    /// Without a trailing slash: the calls add `/v1/…`.
    pub url: String,
    pub token_file: std::path::PathBuf,
    pub report_window: bool,
}

fn bad_word(s: &str) -> bool {
    s.is_empty() || s.starts_with('-') || s.contains(char::is_control)
}

struct Table<'a> {
    entries: &'a [(String, Value)],
    path: String,
}

impl<'a> Table<'a> {
    fn new(v: &'a Value, path: &str) -> Result<Self, Error> {
        match v.as_object() {
            Some(entries) => Ok(Table {
                entries,
                path: path.to_owned(),
            }),
            None => Err(wrong(path, "an object", v)),
        }
    }

    fn at(&self, key: &str) -> String {
        if self.path.is_empty() {
            key_text(&[key])
        } else {
            format!("{}.{}", self.path, key_text(&[key]))
        }
    }

    fn get(&self, key: &str) -> Option<&'a Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn only(&self, known: &[&str]) -> Result<(), Error> {
        match self
            .entries
            .iter()
            .find(|(k, _)| !known.contains(&k.as_str()))
        {
            Some((k, _)) => Err(invalid(
                &self.at(k),
                &format!(
                    "unknown key; known here: {}",
                    known
                        .iter()
                        .filter(|k| !keys::dormant(&self.at(k)))
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )),
            None => Ok(()),
        }
    }

    /// An absent table is an empty one.
    fn table(&self, key: &str) -> Result<Table<'a>, Error> {
        match self.get(key) {
            Some(v) => Table::new(v, &self.at(key)),
            None => Ok(Table {
                entries: &[],
                path: self.at(key),
            }),
        }
    }

    fn str(&self, key: &str) -> Result<Option<&'a str>, Error> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => v
                .as_str()
                .map(Some)
                .ok_or_else(|| wrong(&self.at(key), "a string", v)),
        }
    }

    /// A list of these words, each once.
    fn words(&self, key: &str, known: &[&str]) -> Result<Option<Vec<&'a str>>, Error> {
        let Some(v) = self.get(key) else {
            return Ok(None);
        };
        let want = || format!("a list of {}", known.join(", "));
        let Value::Array(a) = v else {
            return Err(wrong(&self.at(key), &want(), v));
        };
        let mut out: Vec<&'a str> = Vec::with_capacity(a.len());
        for w in a {
            match w.as_str() {
                Some(w) if known.contains(&w) && !out.contains(&w) => out.push(w),
                _ => {
                    return Err(invalid(
                        &self.at(key),
                        &format!("must be {}, each once", want()),
                    ));
                }
            }
        }
        Ok(Some(out))
    }

    fn bool(&self, key: &str) -> Result<Option<bool>, Error> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => v
                .as_bool()
                .map(Some)
                .ok_or_else(|| wrong(&self.at(key), "a boolean", v)),
        }
    }

    /// Seconds, whole or not, as milliseconds in this range: `0.5` is 500.
    fn millis(&self, key: &str, min: u64, max: u64) -> Result<Option<u64>, Error> {
        let Some(v) = self.get(key) else {
            return Ok(None);
        };
        let ms = match v {
            Value::Int(n) => n.checked_mul(1000).and_then(|m| u64::try_from(m).ok()),
            // Whole milliseconds: 0.1 is not exact in binary.
            Value::Float(f) if f.is_finite() && *f >= 0.0 => Some((f * 1000.0).round() as u64),
            _ => return Err(wrong(&self.at(key), "a number of seconds", v)),
        };
        match ms {
            Some(n) if (min..=max).contains(&n) => Ok(Some(n)),
            _ => Err(invalid(
                &self.at(key),
                &format!(
                    "must be from {} to {} seconds",
                    min as f64 / 1000.0,
                    max as f64 / 1000.0
                ),
            )),
        }
    }

    fn int(&self, key: &str, min: u64, max: u64) -> Result<Option<u64>, Error> {
        let Some(v) = self.get(key) else {
            return Ok(None);
        };
        let n = v
            .as_i64()
            .ok_or_else(|| wrong(&self.at(key), "a whole number", v))?;
        match u64::try_from(n) {
            Ok(n) if (min..=max).contains(&n) => Ok(Some(n)),
            _ => Err(invalid(&self.at(key), &format!("must be {min} to {max}"))),
        }
    }
}
