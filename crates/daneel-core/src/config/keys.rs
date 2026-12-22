//! Every configuration key there is: its type, its default, the layer `daneel settings` and `config set --scope` write it to, and what has to
//! happen before a change shows (settings catalogue; board 41). Validation, `explain`, `get` and `list` read it, so a key cannot exist in one of
//! them and not in another.

/// What a value may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bool,
    /// A whole number in this range.
    Int(i64, i64),
    /// A number in this range, in thousandths (a float of the file, kept exact).
    Milli(i64, i64),
    /// One of these words.
    Enum(&'static [&'static str]),
    /// An absolute path.
    Path,
    /// A program name or path, as an argument: not empty, no leading `-`.
    Program,
    /// A machine name (`[a-z0-9][a-z0-9-]{0,31}`).
    Name,
    /// What is shown for something (`config::valid_label`): 1 to 12 columns, printable, no `#`.
    Label,
    /// A key of the panel, or a list of them.
    Keys,
    /// `W%xH%`, each a percentage in this range.
    Size(i64, i64),
    /// A list of absolute folders.
    Paths,
    /// A list of these words, each once.
    Words(&'static [&'static str]),
    /// `#rrggbb`, lower or upper case, as a string.
    Colour,
    /// `HH:MM-HH:MM`, two different times, or empty.
    Hours,
}

/// Which file `daneel settings` and `config set` write it to by default; any layer may still set it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// `config.toml` (or a `config.d/*` file): the same on every machine.
    Shared,
    /// The `[machine.<self.name>]` table of the same file.
    Machine,
    /// `local.toml`: this machine only, never shared.
    Local,
}

/// What has to happen before a change shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apply {
    /// Read when a popup starts (panel, palette, rename).
    Open,
    /// The service reads it: `daneel client reload` (a restart of the service until hot reload exists).
    Reload,
    /// The service's connections depend on it: always a full restart.
    Restart,
}

impl Scope {
    pub fn parse(s: &str) -> Option<Scope> {
        [Scope::Shared, Scope::Machine, Scope::Local]
            .into_iter()
            .find(|x| x.name() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Scope::Shared => "shared",
            Scope::Machine => "machine",
            Scope::Local => "local",
        }
    }
}

impl Apply {
    pub fn name(self) -> &'static str {
        match self {
            Apply::Open => "open",
            Apply::Reload => "reload",
            Apply::Restart => "restart",
        }
    }
}

#[derive(Debug)]
pub struct Key {
    /// Dotted; `<name>` stands for any host's name.
    pub name: &'static str,
    pub kind: Kind,
    /// As it is written in a file (`2000`, `"ssh"`, `false`); `None`: unset, and then what `unset` says.
    pub default: Option<&'static str>,
    /// When there is no default: what it amounts to.
    pub unset: &'static str,
    pub scope: Scope,
    pub apply: Apply,
    /// What it is, in a line.
    pub doc: &'static str,
}

const fn key(
    name: &'static str,
    kind: Kind,
    default: Option<&'static str>,
    unset: &'static str,
    scope: Scope,
    apply: Apply,
    doc: &'static str,
) -> Key {
    Key {
        name,
        kind,
        default,
        unset,
        scope,
        apply,
        doc,
    }
}

use Apply::{Open, Reload, Restart};
use Kind::{
    Bool, Colour, Enum, Hours, Int, Keys, Label, Milli, Name, Path, Paths, Program, Size, Words,
};
use Scope::{Local, Machine, Shared};

const PANEL_KEY: &str = "a key of the panel, or a list of them";

/// In the order of the catalogue.
pub const ALL: &[Key] = &[
    key(
        "self.name",
        Name,
        None,
        "",
        Local,
        Restart,
        "this machine's name; its machine.<name> table goes before everything but local",
    ),
    key(
        "hosts.<name>.ssh",
        Program,
        None,
        "the name",
        Shared,
        Reload,
        "what ssh connects to: an alias of the ssh configuration or user@host",
    ),
    key(
        "hosts.<name>.agent",
        Program,
        Some("\"daneel-agent\""),
        "",
        Shared,
        Reload,
        "the program that answers on that host",
    ),
    key(
        "hosts.<name>.deliver",
        Enum(&["installed", "streamed"]),
        Some("\"installed\""),
        "",
        Shared,
        Reload,
        "streamed: the agent is sent along with every call",
    ),
    key(
        "hosts.<name>.enabled",
        Bool,
        Some("true"),
        "",
        Shared,
        Reload,
        "false: listed in the configuration, not asked",
    ),
    key(
        "hosts.<name>.alias",
        Label,
        None,
        "the name",
        Shared,
        Reload,
        "what the bar, the panel and the menus show for it; the name stays what commands use",
    ),
    key(
        "hosts.<name>.new_roots",
        Paths,
        None,
        "the login's home only",
        Shared,
        Open,
        "folders besides the login's home where New session may start one (their real paths, links followed)",
    ),
    key(
        "tmux.push",
        Bool,
        Some("false"),
        "",
        Machine,
        Restart,
        "the service keeps the bar's lines in the local tmux server",
    ),
    key(
        "tmux.socket",
        Path,
        None,
        "found as tmux would",
        Local,
        Restart,
        "the local tmux server's socket",
    ),
    key(
        "panel.preset",
        Enum(crate::keymap::PRESETS),
        Some("\"default\""),
        "",
        Machine,
        Open,
        "the panel's keys: default or vim",
    ),
    key(
        "panel.size",
        Size(30, 100),
        Some("\"66%x68%\""),
        "",
        Machine,
        Reload,
        "the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%)",
    ),
    key(
        "panel.preview_lines",
        Int(0, 20),
        Some("6"),
        "",
        Machine,
        Open,
        "lines of the selected pane under the panel's list; 0: none",
    ),
    key(
        "panel.show_shells",
        Bool,
        Some("false"),
        "",
        Shared,
        Open,
        "the panel lists panes with no agent in them too; off, it lists agents only",
    ),
    key(
        "panel.keys.open",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.down",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.up",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.page_down",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.page_up",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.first",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.last",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.next_group",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.prev_group",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.filter",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.state",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.seen",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.snooze",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.help",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.close",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.menu",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.rename",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.export",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.copy_id",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.host",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.close_view",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.missed",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.new",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.undo",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.view",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "panel.keys.peek",
        Keys,
        None,
        "the preset's",
        Machine,
        Open,
        PANEL_KEY,
    ),
    key(
        "poll.interval_ms",
        Int(500, 3_600_000),
        Some("2000"),
        "",
        Shared,
        Reload,
        "how often the hosts are asked",
    ),
    key(
        "poll.timeout_ms",
        Int(100, 60_000),
        Some("5000"),
        "",
        Shared,
        Reload,
        "how long an answer may take",
    ),
    key(
        "ssh.program",
        Program,
        Some("\"ssh\""),
        "",
        Shared,
        Restart,
        "the ssh client",
    ),
    key(
        "ssh.config",
        Path,
        None,
        "the user's own",
        Local,
        Restart,
        "ssh -F: another ssh configuration",
    ),
    key(
        "ssh.identity",
        Path,
        None,
        "the user's keys",
        Local,
        Restart,
        "the key the service logs in with (absolute, no \" or %)",
    ),
    key(
        "log.level",
        Enum(&["debug", "info", "warn", "error"]),
        Some("\"info\""),
        "",
        Machine,
        Reload,
        "how much the service logs",
    ),
    key(
        "stale.after_s",
        Int(60, 86_400),
        Some("600"),
        "",
        Shared,
        Reload,
        "a host silent this long is off (·); until then what it said holds (◐)",
    ),
    key(
        "counts.stale_hosts",
        Bool,
        Some("true"),
        "",
        Shared,
        Reload,
        "what a stale host last said is in the counts",
    ),
    key(
        "snooze.minutes",
        Int(1, 240),
        Some("15"),
        "",
        Shared,
        Reload,
        "how long snooze takes an ask off the queue (the panel's z, the tab menu)",
    ),
    key(
        "next.chain_s",
        Int(60, 3600),
        Some("600"),
        "",
        Shared,
        Reload,
        "how long after the last next (prefix a) another one goes on with its chain, and back returns to where it began",
    ),
    key(
        "reconnect.min_s",
        Milli(100, 10_000),
        Some("0.5"),
        "",
        Shared,
        Reload,
        "a host that does not answer is tried again after this, then twice as long each time",
    ),
    key(
        "reconnect.max_s",
        Int(10, 3600),
        Some("120"),
        "",
        Shared,
        Reload,
        "the longest wait before a host that does not answer is tried again",
    ),
    key(
        "reconnect.stable_s",
        Int(10, 3600),
        Some("60"),
        "",
        Shared,
        Reload,
        "answering this long starts the waits over from reconnect.min_s",
    ),
    key(
        "reconnect.parked_recheck_s",
        Int(60, 86_400),
        Some("600"),
        "",
        Shared,
        Reload,
        "a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files",
    ),
    key(
        "privacy.redact_export",
        Bool,
        Some("true"),
        "",
        Shared,
        Open,
        "an export hides what looks like a secret; --no-redact does not, once",
    ),
    key(
        "privacy.palette_history",
        Bool,
        Some("true"),
        "",
        Machine,
        Open,
        "the palette keeps what was used, how often and how lately; false: nothing read or written",
    ),
    key(
        "export.format",
        Enum(&["txt", "ansi", "md"]),
        Some("\"txt\""),
        "",
        Machine,
        Open,
        "what an export is written as; --format once",
    ),
    key(
        "export.dir",
        Path,
        None,
        "daneel in the downloads folder",
        Machine,
        Open,
        "where exports go: an absolute path or one under ~/, made only yours",
    ),
    key(
        "bar.rows_max",
        Int(1, 4),
        Some("4"),
        "",
        Machine,
        Reload,
        "how many lines of tabs the bar may take; the last of them scrolls",
    ),
    key(
        "bar.counts_fixed",
        Bool,
        Some("true"),
        "",
        Machine,
        Reload,
        "the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way)",
    ),
    key(
        "bar.key_strip",
        Bool,
        Some("true"),
        "",
        Machine,
        Reload,
        "while prefix is held the first line of the bar says what comes next",
    ),
    key(
        "bar.clock",
        Bool,
        Some("true"),
        "",
        Machine,
        Reload,
        "the hosts line ends with this machine's name and the time",
    ),
    key(
        "bar.ctx.show",
        Bool,
        Some("true"),
        "",
        Shared,
        Reload,
        "the current tab shows how much context its agent has used",
    ),
    key(
        "bar.ctx.warn_pct",
        Int(50, 99),
        Some("85"),
        "",
        Shared,
        Reload,
        "from this many percent the context is shown in yellow",
    ),
    key(
        "away.show_s",
        Int(2, 60),
        Some("8"),
        "",
        Shared,
        Reload,
        "how long the line of what happened while you were away stays",
    ),
    key(
        "mouse.counts_click",
        Enum(&["panel", "off"]),
        Some("\"panel\""),
        "",
        Shared,
        Reload,
        "a click on a count opens the panel with only those; off: nothing",
    ),
    key(
        "mouse.right_click_menu",
        Bool,
        Some("true"),
        "",
        Shared,
        Reload,
        "a right click on a tab opens Daneel's tab menu; false: tmux's own",
    ),
    key(
        "mouse.double_click",
        Enum(&["rename", "off"]),
        Some("\"rename\""),
        "",
        Shared,
        Reload,
        "a double click on a tab renames it; off: nothing",
    ),
    key(
        "mouse.drag.enabled",
        Bool,
        Some("true"),
        "",
        Shared,
        Reload,
        "a tab can be dragged; false: a press on it does what tmux does",
    ),
    key(
        "away.enabled",
        Bool,
        Some("true"),
        "",
        Shared,
        Reload,
        "the line of what happened while you were away",
    ),
    key(
        "mouse.drag.threshold_cells",
        Int(1, 4),
        Some("2"),
        "",
        Shared,
        Reload,
        "how many cells a press on a tab moves before it is a drag",
    ),
    key(
        "mouse.drag.edge_pct",
        Int(10, 40),
        Some("25"),
        "",
        Shared,
        Reload,
        "the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps",
    ),
    key(
        "mouse.drag.dwell_ms",
        Int(150, 1000),
        Some("350"),
        "",
        Shared,
        Reload,
        "how long a dragged tab rests on another before a drop is for that one",
    ),
    key(
        "ui.motion",
        Enum(&["full", "reduced", "off"]),
        Some("\"full\""),
        "",
        Machine,
        Reload,
        "every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame",
    ),
    key(
        "ui.lang",
        Enum(&["auto", "en", "es", "pl"]),
        Some("\"auto\""),
        "",
        Machine,
        Reload,
        "the language of the panel, menus and messages; auto: from the locale (LANG); Polish only by this setting while it is a draft",
    ),
    key(
        "theme.name",
        Enum(&["dark", "light"]),
        Some("\"dark\""),
        "",
        Machine,
        Reload,
        "the colour set; each token below replaces one of its colours",
    ),
    key(
        "theme.no_color",
        Enum(&["auto", "on", "off"]),
        Some("\"auto\""),
        "",
        Machine,
        Reload,
        "on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws",
    ),
    key(
        "theme.glyphs",
        Enum(&["unicode", "ascii"]),
        Some("\"unicode\""),
        "",
        Machine,
        Reload,
        "ascii: plain characters for the marks",
    ),
    key(
        "theme.contrast",
        Enum(&["warn", "refuse", "off"]),
        Some("\"warn\""),
        "",
        Machine,
        Reload,
        "what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing",
    ),
    key(
        "theme.tokens.ground",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "terminal ground",
    ),
    key(
        "theme.tokens.status",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "the bar",
    ),
    key(
        "theme.tokens.text",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "text",
    ),
    key(
        "theme.tokens.dim",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "secondary text",
    ),
    key(
        "theme.tokens.active",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "selected, this tab",
    ),
    key(
        "theme.tokens.ui",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "daneel's own",
    ),
    key(
        "theme.tokens.host",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "host names",
    ),
    key(
        "theme.tokens.asks",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "asks",
    ),
    key(
        "theme.tokens.error",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "error",
    ),
    key(
        "theme.tokens.done",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "done",
    ),
    key(
        "theme.tokens.working",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "working",
    ),
    key(
        "theme.tokens.pill",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "a pill",
    ),
    key(
        "theme.tokens.counts",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "the counts pill",
    ),
    key(
        "theme.tokens.host_chip",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "hosts-line chip",
    ),
    key(
        "theme.tokens.host_tag",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "host tag in a pill",
    ),
    key(
        "theme.tokens.title",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "popup title",
    ),
    key(
        "theme.tokens.panel",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "popup ground",
    ),
    key(
        "theme.tokens.selected",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "selected row",
    ),
    key(
        "theme.tokens.preview",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "preview pane",
    ),
    key(
        "theme.tokens.line",
        Colour,
        None,
        "the theme's",
        Machine,
        Reload,
        "rules; not contrast-checked, it is no ground for text",
    ),
    // board 47: notifications outside tmux (the engine is daneel-infra's notify)
    key(
        "notify.providers",
        Words(&["tmux", "desktop", "none"]),
        Some("[\"tmux\", \"desktop\"]"),
        "",
        Machine,
        Reload,
        "where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither",
    ),
    key(
        "notify.on",
        Words(&["asks", "error", "done"]),
        Some("[\"asks\", \"error\", \"done\"]"),
        "",
        Shared,
        Reload,
        "what is said outside tmux; done only when no client shows that window",
    ),
    key(
        "notify.delay_s",
        Int(1, 300),
        Some("10"),
        "",
        Shared,
        Reload,
        "how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll)",
    ),
    key(
        "notify.away_s",
        Int(30, 3600),
        Some("300"),
        "",
        Shared,
        Reload,
        "a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long",
    ),
    key(
        "notify.group_s",
        Int(0, 3600),
        Some("30"),
        "",
        Shared,
        Reload,
        "how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new)",
    ),
    key(
        "notify.quiet_hours",
        Hours,
        Some("\"\""),
        "",
        Shared,
        Reload,
        "HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end",
    ),
    key(
        "notify.quiet_allow",
        Words(&["asks", "error", "done"]),
        Some("[]"),
        "",
        Shared,
        Reload,
        "what is said through quiet hours anyway",
    ),
    key(
        "notify.toast.failure_s",
        Milli(500, 10_000),
        Some("4"),
        "",
        Shared,
        Reload,
        "how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠) (board 23)",
    ),
    key(
        "notify.toast.host_s",
        Milli(500, 10_000),
        Some("1.5"),
        "",
        Shared,
        Reload,
        "how long a toast is shown on the hosts line: a host drops or comes back (◐ ●) (board 23)",
    ),
    key(
        "notify.toast.result_s",
        Milli(500, 10_000),
        Some("1.5"),
        "",
        Shared,
        Reload,
        "how long a toast is shown on the hosts line: what you just did (◆) (board 23)",
    ),
    key(
        "notify.toast.hint_s",
        Milli(500, 10_000),
        Some("3"),
        "",
        Shared,
        Reload,
        "how long a toast is shown on the hosts line: a hint (?) (board 23)",
    ),
    key(
        "motion.drop_flash_ms",
        Int(0, 1000),
        Some("200"),
        "",
        Shared,
        Reload,
        "how long a dropped tab stays in the drag's colour; 0: not at all",
    ),
];

/// The key a dotted path is, with a host's name in place of `<name>`.
pub fn find(path: &str) -> Option<&'static Key> {
    ALL.iter().find(|k| same(k.name, path))
}

/// Whether `path` is `name`, `<name>` matching any one part.
pub fn same(name: &str, path: &str) -> bool {
    let (mut a, mut b) = (name.split('.'), path.split('.'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x == y || x.starts_with('<') => {}
            _ => return false,
        }
    }
}

/// The parts of a section a key may have there (`poll` → `interval_ms`, `timeout_ms`), in the registry's order: what validation accepts.
pub fn under(section: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for k in ALL {
        let Some(rest) = k
            .name
            .strip_prefix(section)
            .and_then(|r| r.strip_prefix('.'))
        else {
            continue;
        };
        let part = rest.split('.').next().unwrap_or(rest);
        if !out.contains(&part) {
            out.push(part);
        }
    }
    out
}

/// The top-level tables, in the registry's order.
pub fn sections() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for k in ALL {
        let first = k.name.split('.').next().unwrap_or(k.name);
        if !out.contains(&first) {
            out.push(first);
        }
    }
    out
}

/// What it amounts to when it is not set, in words.
pub fn default_text(k: &Key) -> Option<&'static str> {
    match k.default {
        Some(d) => Some(d.trim_matches('"')),
        None => Some(k.unset).filter(|u| !u.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// nix/settings-defaults.json: the defaults the tmux side falls back to while no service has pushed what it runs, read by Nix with
    /// builtins.fromJSON (no build at evaluation). Written from the registry: DANEEL_UPDATE_GOLDEN=1 rewrites it.
    #[test]
    fn the_defaults_of_the_tmux_side_are_the_registrys() {
        let mut want = String::from("{\n");
        let rows: Vec<String> = ALL
            .iter()
            .filter(|k| !k.name.contains('<'))
            .filter_map(|k| Some(format!("  \"{}\": {}", k.name, k.default?)))
            .collect();
        want.push_str(&rows.join(",\n"));
        want.push_str("\n}\n");
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../nix/settings-defaults.json"
        );
        if std::env::var_os("DANEEL_UPDATE_GOLDEN").is_some() {
            std::fs::write(file, &want).expect("write");
        }
        let have = std::fs::read_to_string(file).unwrap_or_default();
        assert!(
            have == want,
            "nix/settings-defaults.json is not the registry's: DANEEL_UPDATE_GOLDEN=1 cargo test -p daneel-core\n{want}"
        );
    }

    /// One row per key; each default is a value of its own type, and of the file's syntax.
    #[test]
    fn every_key_is_once_and_its_default_fits() {
        for (i, k) in ALL.iter().enumerate() {
            assert!(
                !ALL[..i].iter().any(|o| o.name == k.name),
                "{} twice",
                k.name
            );
            assert!(!k.doc.is_empty(), "{}: no doc", k.name);
            assert!(
                k.default.is_some() || !k.unset.is_empty() || k.name == "self.name",
                "{}: neither a default nor what unset means",
                k.name
            );
            let Some(d) = k.default else { continue };
            let ok = match k.kind {
                Kind::Bool => d == "true" || d == "false",
                Kind::Int(lo, hi) => d.parse::<i64>().is_ok_and(|n| (lo..=hi).contains(&n)),
                Kind::Milli(lo, hi) => d
                    .parse::<f64>()
                    .is_ok_and(|n| ((lo as f64) / 1000.0..=(hi as f64) / 1000.0).contains(&n)),
                Kind::Enum(words) => d
                    .strip_prefix('"')
                    .and_then(|d| d.strip_suffix('"'))
                    .is_some_and(|w| words.contains(&w)),
                Kind::Size(lo, hi) => d.trim_matches('"').split_once('x').is_some_and(|(w, h)| {
                    [w, h].iter().all(|p| {
                        p.strip_suffix('%')
                            .and_then(|n| n.parse::<i64>().ok())
                            .is_some_and(|n| (lo..=hi).contains(&n))
                    })
                }),
                Kind::Paths => d.starts_with('['),
                Kind::Words(words) => {
                    d.starts_with('[')
                        && d.trim_matches(['[', ']'])
                            .split(", ")
                            .filter(|w| !w.is_empty())
                            .all(|w| {
                                w.strip_prefix('"')
                                    .and_then(|w| w.strip_suffix('"'))
                                    .is_some_and(|w| words.contains(&w))
                            })
                }
                Kind::Hours => {
                    d.starts_with('"')
                        && d.ends_with('"')
                        && crate::config::quiet_hours(d.trim_matches('"')).is_ok()
                }
                // no key of this kind has a default today; this holds one that gets it to the same shape
                Kind::Colour => {
                    d.len() == 9
                        && d.starts_with("\"#")
                        && d.ends_with('"')
                        && d[2..8].bytes().all(|b| b.is_ascii_hexdigit())
                }
                Kind::Path | Kind::Program | Kind::Name | Kind::Label | Kind::Keys => {
                    d.starts_with('"') && d.ends_with('"') && d.len() > 2
                }
            };
            assert!(ok, "{}: default {d} is not a {:?}", k.name, k.kind);
        }
    }

    #[test]
    fn sections_and_what_is_under_them() {
        assert_eq!(
            sections(),
            [
                "self",
                "hosts",
                "tmux",
                "panel",
                "poll",
                "ssh",
                "log",
                "stale",
                "counts",
                "snooze",
                "next",
                "reconnect",
                "privacy",
                "export",
                "bar",
                "away",
                "mouse",
                "ui",
                "theme",
                "notify",
                "motion"
            ]
        );
        assert_eq!(under("poll"), ["interval_ms", "timeout_ms"]);
        assert_eq!(
            under("theme"),
            ["name", "no_color", "glyphs", "contrast", "tokens"]
        );
        assert_eq!(under("theme.tokens").len(), 20);
        assert_eq!(
            under("hosts.<name>"),
            ["ssh", "agent", "deliver", "enabled", "alias", "new_roots"]
        );
        assert!(
            same("hosts.<name>.ssh", "hosts.host-a.ssh")
                && !same("hosts.<name>.ssh", "hosts.host-a.ssh.x")
        );
        assert_eq!(
            find("poll.interval_ms").map(|k| k.apply),
            Some(Apply::Reload)
        );
    }
}
