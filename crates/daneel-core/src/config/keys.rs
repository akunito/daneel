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
    /// A key of tmux's prefix table, or `none` (`keymap::tmux_key`).
    PrefixKey,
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
    /// An https URL: no whitespace, quote, backslash or control character, at most 512 bytes.
    Url,
    /// A list of machines, each a `hosts.<name>` once.
    Names,
    /// A conversation id of Claude Code or OpenCode (`config::valid_conversation`), `role:NAME` (asks.reviewer: a role of one holder), or `none`.
    Conversation,
    /// `role:NAME` of a role of one holder, a conversation id (restart.by), or `none`.
    Role,
    /// A list of group names (`config::valid_group`), each once.
    Groups,
    /// The sync program's word for a machine, as its lease line names the holder (`config::valid_holder`).
    Holder,
    /// A role's mark (`config::valid_mark`): one or two cells.
    Mark,
    /// A sentence told to a session (`config::valid_role_text`): 1 to 1000 characters, the review text's rule.
    Text,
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
    /// tmux has it as soon as `daneel keys apply` runs, which `config set` and the settings' Apply do (keys.prefix.*). Not Reload: a
    /// restart of the service forgets its snoozes.
    Tmux,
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
            Apply::Tmux => "at once",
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
    /// When there is no default: what it amounts to (the CLI prints its English, the settings draw it in ui.lang).
    pub unset: Option<&'static daneel_i18n::T>,
    pub scope: Scope,
    pub apply: Apply,
    /// What it is, in a line (the CLI prints its English, the settings draw it in ui.lang).
    pub doc: &'static daneel_i18n::T,
}

const fn key(
    name: &'static str,
    kind: Kind,
    default: Option<&'static str>,
    unset: Option<&'static daneel_i18n::T>,
    scope: Scope,
    apply: Apply,
    doc: &'static daneel_i18n::T,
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

use Apply::{Open, Reload, Restart, Tmux};
use Kind::{
    Bool, Colour, Conversation, Enum, Groups, Holder, Hours, Int, Keys, Label, Mark, Milli, Name,
    Names, Path, Paths, PrefixKey, Program, Role, Size, Text, Url, Words,
};
use Scope::{Local, Machine, Shared};

/// In the order of the catalogue.
pub const ALL: &[Key] = &[
    key(
        "self.name",
        Name,
        None,
        None,
        Local,
        Restart,
        &daneel_i18n::keys::SELF_NAME,
    ),
    key(
        "hosts.<name>.ssh",
        Program,
        None,
        Some(&daneel_i18n::keys::HOSTS_NAME_SSH_UNSET),
        Shared,
        Reload,
        &daneel_i18n::keys::HOSTS_NAME_SSH,
    ),
    key(
        "hosts.<name>.agent",
        Program,
        Some("\"daneel-agent\""),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::HOSTS_NAME_AGENT,
    ),
    key(
        "hosts.<name>.deliver",
        Enum(&["installed", "streamed"]),
        Some("\"installed\""),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::HOSTS_NAME_DELIVER,
    ),
    key(
        "hosts.<name>.enabled",
        Bool,
        Some("true"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::HOSTS_NAME_ENABLED,
    ),
    key(
        "hosts.<name>.alias",
        Label,
        None,
        Some(&daneel_i18n::keys::HOSTS_NAME_ALIAS_UNSET),
        Shared,
        Reload,
        &daneel_i18n::keys::HOSTS_NAME_ALIAS,
    ),
    key(
        "hosts.<name>.new_roots",
        Paths,
        None,
        Some(&daneel_i18n::keys::HOSTS_NAME_NEW_ROOTS_UNSET),
        Shared,
        Open,
        &daneel_i18n::keys::HOSTS_NAME_NEW_ROOTS,
    ),
    key(
        "hosts.<name>.sync",
        Bool,
        Some("true"),
        None,
        Shared,
        Open,
        &daneel_i18n::keys::HOSTS_NAME_SYNC,
    ),
    key(
        "hosts.<name>.sync_name",
        Holder,
        None,
        Some(&daneel_i18n::keys::HOSTS_NAME_SYNC_NAME_UNSET),
        Shared,
        Open,
        &daneel_i18n::keys::HOSTS_NAME_SYNC_NAME,
    ),
    key(
        "tmux.push",
        Bool,
        Some("false"),
        None,
        Machine,
        Restart,
        &daneel_i18n::keys::TMUX_PUSH,
    ),
    key(
        "tmux.socket",
        Path,
        None,
        Some(&daneel_i18n::keys::TMUX_SOCKET_UNSET),
        Local,
        Restart,
        &daneel_i18n::keys::TMUX_SOCKET,
    ),
    key(
        "panel.preset",
        Enum(crate::keymap::PRESETS),
        Some("\"default\""),
        None,
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_PRESET,
    ),
    key(
        "panel.size",
        Size(30, 100),
        Some("\"66%x68%\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::PANEL_SIZE,
    ),
    key(
        "panel.preview_lines",
        Int(0, 20),
        Some("6"),
        None,
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_PREVIEW_LINES,
    ),
    key(
        "panel.show_shells",
        Bool,
        Some("false"),
        None,
        Shared,
        Open,
        &daneel_i18n::keys::PANEL_SHOW_SHELLS,
    ),
    key(
        "panel.groups",
        Bool,
        Some("true"),
        None,
        Shared,
        Open,
        &daneel_i18n::keys::PANEL_GROUPS,
    ),
    key(
        "panel.by_project",
        Bool,
        Some("false"),
        None,
        Shared,
        Open,
        &daneel_i18n::keys::PANEL_BY_PROJECT_DEFAULT,
    ),
    key(
        "panel.ask_text",
        Bool,
        Some("false"),
        None,
        Shared,
        Open,
        &daneel_i18n::keys::PANEL_ASK_TEXT,
    ),
    key(
        "panel.keys.open",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_OPEN_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.down",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_DOWN_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.up",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_UP_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.page_down",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_PAGE_DOWN_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.page_up",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_PAGE_UP_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.first",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_FIRST_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.last",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_LAST_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.next_group",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_NEXT_GROUP_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.prev_group",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_PREV_GROUP_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.filter",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_FILTER_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.state",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_STATE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.by_project",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_BY_PROJECT_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.seen",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_SEEN_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.snooze",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_SNOOZE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.help",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_HELP_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.close",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_CLOSE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.menu",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_MENU_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.rename",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_RENAME_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.export",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_EXPORT_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.copy_id",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_COPY_ID_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.host",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_HOST_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.close_view",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_CLOSE_VIEW_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.missed",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_MISSED_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.fork",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_FORK_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.move",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_MOVE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.continue",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_CONTINUE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.ended",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_ENDED_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.new",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_NEW_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.undo",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_UNDO_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.fold",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_FOLD_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.choose",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_CHOOSE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.choose_range",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_CHOOSE_RANGE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.choose_all",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_CHOOSE_ALL_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.view",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_VIEW_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.peek",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_PEEK_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    key(
        "panel.keys.send_file",
        Keys,
        None,
        Some(&daneel_i18n::keys::PANEL_KEYS_SEND_FILE_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PANEL_KEY,
    ),
    // Peek's typing: the key that stops it (its value is checked as the agent checks it: keymap::peek_stop_key)
    key(
        "peek.keys.stop",
        PrefixKey,
        None,
        Some(&daneel_i18n::keys::PEEK_KEYS_STOP_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::PEEK_KEYS_STOP,
    ),
    key(
        "keys.prefix.panel",
        PrefixKey,
        Some("\"g\""),
        None,
        Machine,
        Tmux,
        &daneel_i18n::keys::KEYS_PREFIX_PANEL,
    ),
    key(
        "keys.prefix.next",
        PrefixKey,
        Some("\"a\""),
        None,
        Machine,
        Tmux,
        &daneel_i18n::keys::KEYS_PREFIX_NEXT,
    ),
    key(
        "keys.prefix.back",
        PrefixKey,
        Some("\"b\""),
        None,
        Machine,
        Tmux,
        &daneel_i18n::keys::KEYS_PREFIX_BACK,
    ),
    key(
        "keys.prefix.tab_menu",
        PrefixKey,
        Some("\"u\""),
        None,
        Machine,
        Tmux,
        &daneel_i18n::keys::KEYS_PREFIX_TAB_MENU,
    ),
    key(
        "keys.prefix.palette",
        PrefixKey,
        Some("\"v\""),
        None,
        Machine,
        Tmux,
        &daneel_i18n::keys::KEYS_PREFIX_PALETTE,
    ),
    key(
        "poll.interval_ms",
        Int(500, 3_600_000),
        Some("2000"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::POLL_INTERVAL_MS,
    ),
    key(
        "poll.timeout_ms",
        Int(100, 60_000),
        Some("5000"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::POLL_TIMEOUT_MS,
    ),
    key(
        "ssh.program",
        Program,
        Some("\"ssh\""),
        None,
        Shared,
        Restart,
        &daneel_i18n::keys::SSH_PROGRAM,
    ),
    key(
        "ssh.config",
        Path,
        None,
        Some(&daneel_i18n::keys::SSH_CONFIG_UNSET),
        Local,
        Restart,
        &daneel_i18n::keys::SSH_CONFIG,
    ),
    key(
        "ssh.identity",
        Path,
        None,
        Some(&daneel_i18n::keys::SSH_IDENTITY_UNSET),
        Local,
        Restart,
        &daneel_i18n::keys::SSH_IDENTITY,
    ),
    key(
        "sync.command",
        Program,
        None,
        Some(&daneel_i18n::keys::SYNC_COMMAND_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::SYNC_COMMAND,
    ),
    key(
        "window.terminal",
        Program,
        Some("\"kitty\""),
        None,
        Machine,
        Open,
        &daneel_i18n::keys::WINDOW_TERMINAL,
    ),
    key(
        "window.session",
        Name,
        Some("\"main\""),
        None,
        Shared,
        Open,
        &daneel_i18n::keys::WINDOW_SESSION,
    ),
    key(
        "tailscale.program",
        Program,
        None,
        Some(&daneel_i18n::keys::TAILSCALE_PROGRAM_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::TAILSCALE_PROGRAM,
    ),
    key(
        "inbox.url",
        Url,
        None,
        Some(&daneel_i18n::keys::INBOX_URL_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::INBOX_URL,
    ),
    key(
        "inbox.token_file",
        Path,
        None,
        Some(&daneel_i18n::keys::INBOX_TOKEN_FILE_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::INBOX_TOKEN_FILE,
    ),
    key(
        "inbox.report_window",
        Bool,
        Some("false"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::INBOX_REPORT_WINDOW,
    ),
    key(
        "asks.reviewer",
        Conversation,
        None,
        Some(&daneel_i18n::keys::ASKS_REVIEWER_UNSET),
        Local,
        Reload,
        &daneel_i18n::keys::ASKS_REVIEWER,
    ),
    key(
        "restart.by",
        Role,
        None,
        Some(&daneel_i18n::keys::RESTART_BY_UNSET),
        Local,
        Reload,
        &daneel_i18n::keys::RESTART_BY,
    ),
    key(
        "asks.private_groups",
        Groups,
        Some("[]"),
        None,
        Local,
        Reload,
        &daneel_i18n::keys::ASKS_PRIVATE_GROUPS,
    ),
    key(
        "roles.<name>.mark",
        Mark,
        None,
        Some(&daneel_i18n::keys::ROLES_NAME_MARK_UNSET),
        Shared,
        Reload,
        &daneel_i18n::keys::ROLES_NAME_MARK,
    ),
    key(
        "roles.<name>.holders",
        Enum(&["one", "many"]),
        Some("\"many\""),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::ROLES_NAME_HOLDERS,
    ),
    key(
        "roles.<name>.gained",
        Text,
        None,
        Some(&daneel_i18n::keys::ROLES_NAME_GAINED_UNSET),
        Shared,
        Reload,
        &daneel_i18n::keys::ROLES_NAME_GAINED,
    ),
    key(
        "roles.<name>.lost",
        Text,
        None,
        Some(&daneel_i18n::keys::ROLES_NAME_LOST_UNSET),
        Shared,
        Reload,
        &daneel_i18n::keys::ROLES_NAME_LOST,
    ),
    key(
        "roles.<name>.hold",
        Bool,
        Some("false"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::ROLES_NAME_HOLD,
    ),
    key(
        "log.level",
        Enum(&["debug", "info", "warn", "error"]),
        Some("\"info\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::LOG_LEVEL,
    ),
    key(
        "stale.after_s",
        Int(60, 86_400),
        Some("600"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::STALE_AFTER_S,
    ),
    key(
        "counts.stale_hosts",
        Bool,
        Some("true"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::COUNTS_STALE_HOSTS,
    ),
    key(
        "snooze.minutes",
        Int(1, 240),
        Some("15"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::SNOOZE_MINUTES,
    ),
    key(
        "next.chain_s",
        Int(60, 3600),
        Some("600"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NEXT_CHAIN_S,
    ),
    key(
        "reconnect.min_s",
        Milli(100, 10_000),
        Some("0.5"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::RECONNECT_MIN_S,
    ),
    key(
        "reconnect.max_s",
        Int(10, 3600),
        Some("120"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::RECONNECT_MAX_S,
    ),
    key(
        "reconnect.stable_s",
        Int(10, 3600),
        Some("60"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::RECONNECT_STABLE_S,
    ),
    key(
        "reconnect.parked_recheck_s",
        Int(60, 86_400),
        Some("600"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::RECONNECT_PARKED_RECHECK_S,
    ),
    key(
        "privacy.redact_export",
        Bool,
        Some("true"),
        None,
        Shared,
        Open,
        &daneel_i18n::keys::PRIVACY_REDACT_EXPORT,
    ),
    key(
        "privacy.palette_history",
        Bool,
        Some("true"),
        None,
        Machine,
        Open,
        &daneel_i18n::keys::PRIVACY_PALETTE_HISTORY,
    ),
    key(
        "export.format",
        Enum(&["txt", "ansi", "md"]),
        Some("\"txt\""),
        None,
        Machine,
        Open,
        &daneel_i18n::keys::EXPORT_FORMAT,
    ),
    key(
        "export.dir",
        Path,
        None,
        Some(&daneel_i18n::keys::EXPORT_DIR_UNSET),
        Machine,
        Open,
        &daneel_i18n::keys::EXPORT_DIR,
    ),
    key(
        "bar.rows_max",
        Int(1, 12),
        Some("4"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_ROWS_MAX,
    ),
    key(
        "bar.groups",
        Enum(&["side", "header", "off"]),
        Some("\"side\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_GROUPS,
    ),
    key(
        "bar.cell_min",
        Int(18, 80),
        Some("24"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_CELL_MIN,
    ),
    key(
        "bar.pill.style",
        Enum(&["neutral", "fill", "border", "bare"]),
        Some("\"neutral\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_PILL_STYLE,
    ),
    key(
        "bar.group.background",
        Bool,
        Some("true"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_GROUP_BACKGROUND,
    ),
    key(
        "bar.group.border",
        Bool,
        Some("true"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_GROUP_BORDER,
    ),
    key(
        "bar.remote.show",
        Enum(&["all", "chosen", "off"]),
        Some("\"all\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_REMOTE_SHOW,
    ),
    key(
        "bar.remote.hosts",
        Names,
        Some("[]"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_REMOTE_HOSTS,
    ),
    key(
        "bar.counts_fixed",
        Bool,
        Some("true"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_COUNTS_FIXED,
    ),
    key(
        "bar.key_strip",
        Bool,
        Some("true"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_KEY_STRIP,
    ),
    key(
        "bar.hover",
        Bool,
        Some("true"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_HOVER,
    ),
    key(
        "bar.clock",
        Bool,
        Some("true"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::BAR_CLOCK,
    ),
    key(
        "bar.ctx.show",
        Bool,
        Some("true"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::BAR_CTX_SHOW,
    ),
    key(
        "bar.ctx.warn_pct",
        Int(50, 99),
        Some("85"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::BAR_CTX_WARN_PCT,
    ),
    key(
        "bar.limits.warn_pct",
        Int(1, 100),
        Some("80"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::BAR_LIMITS_WARN_PCT,
    ),
    key(
        "away.show_s",
        Int(2, 60),
        Some("8"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::AWAY_SHOW_S,
    ),
    key(
        "mouse.counts_click",
        Enum(&["panel", "off"]),
        Some("\"panel\""),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_COUNTS_CLICK,
    ),
    key(
        "mouse.right_click_menu",
        Bool,
        Some("true"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_RIGHT_CLICK_MENU,
    ),
    key(
        "mouse.double_click",
        Enum(&["rename", "off"]),
        Some("\"rename\""),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_DOUBLE_CLICK,
    ),
    key(
        "mouse.select_one",
        Enum(&["ctrl", "alt"]),
        Some("\"ctrl\""),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_SELECT_ONE,
    ),
    key(
        "mouse.drag.enabled",
        Bool,
        Some("true"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_DRAG_ENABLED,
    ),
    key(
        "away.enabled",
        Bool,
        Some("true"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::AWAY_ENABLED,
    ),
    key(
        "mouse.drag.threshold_cells",
        Int(1, 4),
        Some("2"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_DRAG_THRESHOLD_CELLS,
    ),
    key(
        "mouse.drag.edge_pct",
        Int(10, 40),
        Some("25"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_DRAG_EDGE_PCT,
    ),
    key(
        "mouse.drag.dwell_ms",
        Int(150, 1000),
        Some("350"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOUSE_DRAG_DWELL_MS,
    ),
    key(
        "ui.motion",
        Enum(&["full", "reduced", "off"]),
        Some("\"full\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::UI_MOTION,
    ),
    key(
        "ui.lang",
        Enum(&["auto", "en", "es", "pl"]),
        Some("\"auto\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::UI_LANG,
    ),
    key(
        "theme.name",
        Enum(&["dark", "light"]),
        Some("\"dark\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_NAME,
    ),
    key(
        "theme.no_color",
        Enum(&["auto", "on", "off"]),
        Some("\"auto\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_NO_COLOR,
    ),
    key(
        "theme.glyphs",
        Enum(&["unicode", "ascii"]),
        Some("\"unicode\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_GLYPHS,
    ),
    key(
        "theme.contrast",
        Enum(&["warn", "refuse", "off"]),
        Some("\"warn\""),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_CONTRAST,
    ),
    key(
        "theme.tokens.ground",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUND_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUND,
    ),
    key(
        "theme.tokens.status",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_STATUS_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_STATUS,
    ),
    key(
        "theme.tokens.text",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_TEXT_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_TEXT,
    ),
    key(
        "theme.tokens.dim",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_DIM_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_DIM,
    ),
    key(
        "theme.tokens.active",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_ACTIVE_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_ACTIVE,
    ),
    key(
        "theme.tokens.ui",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_UI_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_UI,
    ),
    key(
        "theme.tokens.host",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_HOST_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_HOST,
    ),
    key(
        "theme.tokens.asks",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_ASKS_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_ASKS,
    ),
    key(
        "theme.tokens.error",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_ERROR_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_ERROR,
    ),
    key(
        "theme.tokens.done",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_DONE_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_DONE,
    ),
    key(
        "theme.tokens.working",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_WORKING_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_WORKING,
    ),
    key(
        "theme.tokens.pill",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_PILL_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_PILL,
    ),
    key(
        "theme.tokens.counts",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_COUNTS_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_COUNTS,
    ),
    key(
        "theme.tokens.host_chip",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_HOST_CHIP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_HOST_CHIP,
    ),
    key(
        "theme.tokens.host_tag",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_HOST_TAG_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_HOST_TAG,
    ),
    key(
        "theme.tokens.title",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_TITLE_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_TITLE,
    ),
    key(
        "theme.tokens.panel",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_PANEL_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_PANEL,
    ),
    key(
        "theme.tokens.selected",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_SELECTED_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_SELECTED,
    ),
    key(
        "theme.tokens.preview",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_PREVIEW_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_PREVIEW,
    ),
    key(
        "theme.tokens.line",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_LINE_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_LINE,
    ),
    key(
        "theme.tokens.group_1",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    key(
        "theme.tokens.group_2",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    key(
        "theme.tokens.group_3",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    key(
        "theme.tokens.group_4",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    key(
        "theme.tokens.group_5",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    key(
        "theme.tokens.group_6",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    key(
        "theme.tokens.group_7",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    key(
        "theme.tokens.group_8",
        Colour,
        None,
        Some(&daneel_i18n::keys::THEME_TOKENS_GROUP_UNSET),
        Machine,
        Reload,
        &daneel_i18n::keys::THEME_TOKENS_GROUP,
    ),
    // board 47: notifications outside tmux (the engine is daneel-infra's notify)
    key(
        "notify.providers",
        Words(&["tmux", "desktop", "none"]),
        Some("[\"tmux\", \"desktop\"]"),
        None,
        Machine,
        Reload,
        &daneel_i18n::keys::NOTIFY_PROVIDERS,
    ),
    key(
        "notify.on",
        Words(&["asks", "error", "done"]),
        Some("[\"asks\", \"error\", \"done\"]"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_ON,
    ),
    key(
        "notify.delay_s",
        Int(1, 300),
        Some("10"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_DELAY_S,
    ),
    key(
        "notify.away_s",
        Int(30, 3600),
        Some("300"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_AWAY_S,
    ),
    key(
        "notify.group_s",
        Int(0, 3600),
        Some("30"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_GROUP_S,
    ),
    key(
        "notify.done_group_s",
        Int(0, 3600),
        Some("300"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_DONE_GROUP_S,
    ),
    key(
        "notify.quiet_hours",
        Hours,
        Some("\"\""),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_QUIET_HOURS,
    ),
    key(
        "notify.quiet_allow",
        Words(&["asks", "error", "done"]),
        Some("[]"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_QUIET_ALLOW,
    ),
    key(
        "notify.toast.failure_s",
        Milli(500, 10_000),
        Some("4"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_TOAST_FAILURE_S,
    ),
    key(
        "notify.toast.host_s",
        Milli(500, 10_000),
        Some("1.5"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_TOAST_HOST_S,
    ),
    key(
        "notify.toast.result_s",
        Milli(500, 10_000),
        Some("1.5"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_TOAST_RESULT_S,
    ),
    key(
        "notify.toast.hint_s",
        Milli(500, 10_000),
        Some("3"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::NOTIFY_TOAST_HINT_S,
    ),
    key(
        "motion.drop_flash_ms",
        Int(0, 1000),
        Some("200"),
        None,
        Shared,
        Reload,
        &daneel_i18n::keys::MOTION_DROP_FLASH_MS,
    ),
];

/// Keys a configuration may hold that nothing offers: no settings row, no `config list` line, no docs line, no "known here". ui.lang:
/// Daneel is English only since 2026-12-23, and its es and pl still parse and draw their drafts, so that no configuration breaks.
pub const DORMANT: &[&str] = &["ui.lang"];

/// Whether a key (its dotted name) is one of [`DORMANT`].
pub fn dormant(name: &str) -> bool {
    DORMANT.contains(&name)
}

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
        None => k.unset.map(|u| u.en),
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
            assert!(!k.doc.en.is_empty(), "{}: no doc", k.name);
            assert!(
                k.default.is_some() || k.unset.is_some() || k.name == "self.name",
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
                Kind::Paths | Kind::Names | Kind::Groups => d.starts_with('['),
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
                Kind::Path
                | Kind::Program
                | Kind::Name
                | Kind::Label
                | Kind::Keys
                | Kind::Url
                | Kind::Conversation
                | Kind::Role
                | Kind::Holder
                | Kind::Mark
                | Kind::Text => d.starts_with('"') && d.ends_with('"') && d.len() > 2,
                Kind::PrefixKey => crate::keymap::tmux_key(d.trim_matches('"')).is_ok(),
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
                "peek",
                "keys",
                "poll",
                "ssh",
                "sync",
                "window",
                "tailscale",
                "inbox",
                "asks",
                "restart",
                "roles",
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
        assert_eq!(under("theme.tokens").len(), 28);
        assert_eq!(
            under("hosts.<name>"),
            [
                "ssh",
                "agent",
                "deliver",
                "enabled",
                "alias",
                "new_roots",
                "sync",
                "sync_name"
            ]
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
