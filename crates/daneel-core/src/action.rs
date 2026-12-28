//! The action registry: every thing Daneel can do, declared once. Data only; the dispatch lives in the binaries.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    /// Reads.
    None,
    /// Changes something; can be previewed with --dry-run.
    Confirm,
    /// Only a person may do it.
    Human,
}

impl Risk {
    pub fn name(self) -> &'static str {
        match self {
            Risk::None => "none",
            Risk::Confirm => "confirm",
            Risk::Human => "human",
        }
    }
}

#[derive(Debug)]
pub struct Action {
    pub id: &'static str,
    /// Argument names; a trailing `?` marks an optional one.
    pub args: &'static [&'static str],
    pub risk: Risk,
    pub summary: &'static str,
    /// Only there, under a key.
    pub panel: bool,
}

/// Sorted by id (a test checks it) for the binary search.
pub static ACTIONS: &[Action] = &[
    Action {
        id: "action.list",
        args: &[],
        risk: Risk::None,
        summary: "list the actions",
        panel: false,
    },
    Action {
        id: "client.back",
        args: &[],
        risk: Risk::None,
        summary: "back to where next came from",
        panel: false,
    },
    Action {
        id: "client.next",
        args: &[],
        risk: Risk::None,
        summary: "the next pane that waits for somebody, on any host",
        panel: false,
    },
    Action {
        id: "client.reload",
        args: &[],
        risk: Risk::Confirm,
        summary: "the service reads the configuration again (a restart of the user service)",
        panel: false,
    },
    Action {
        id: "config.diff",
        args: &[],
        risk: Risk::None,
        summary: "what is configured against what the running service runs",
        panel: false,
    },
    Action {
        id: "config.explain",
        args: &["key?"],
        risk: Risk::None,
        summary: "say what is configured, and where",
        panel: false,
    },
    Action {
        id: "config.export",
        args: &[],
        risk: Risk::None,
        summary: "what the configuration sets, as TOML to carry to another machine",
        panel: false,
    },
    Action {
        id: "config.get",
        args: &["key"],
        risk: Risk::None,
        summary: "one key: its value, default, file, scope and what applies it",
        panel: false,
    },
    Action {
        id: "config.import",
        args: &["file"],
        risk: Risk::Confirm,
        summary: "every key of a file, in one checked change",
        panel: false,
    },
    Action {
        id: "config.list",
        args: &[],
        risk: Risk::None,
        summary: "every key with its value and where it comes from",
        panel: false,
    },
    Action {
        id: "config.set",
        args: &["key", "value"],
        risk: Risk::Confirm,
        summary: "set a key in local.toml",
        panel: false,
    },
    Action {
        id: "config.unset",
        args: &["key"],
        risk: Risk::Confirm,
        summary: "take a key out of local.toml",
        panel: false,
    },
    Action {
        id: "config.validate",
        args: &["file?"],
        risk: Risk::None,
        summary: "check the configuration",
        panel: false,
    },
    Action {
        id: "doctor.run",
        args: &[],
        risk: Risk::None,
        summary: "check the configuration and every host",
        panel: false,
    },
    Action {
        id: "error.list",
        args: &[],
        risk: Risk::None,
        summary: "list the error codes",
        panel: false,
    },
    Action {
        id: "file.send",
        args: &["host", "server", "pane"],
        risk: Risk::Confirm,
        // Send a file's popup, from the palette (the tab it is opened over), the tab menu and the panel's row menu
        summary: "a file to the machine of the tab you are on, its path into that tab's prompt, never sent",
        panel: false,
    },
    Action {
        id: "init.detect",
        args: &[],
        risk: Risk::None,
        summary: "propose a configuration",
        panel: false,
    },
    Action {
        id: "palette.show",
        args: &[],
        risk: Risk::None,
        summary: "find any action, agent pane or host by a few letters, and run it",
        panel: false,
    },
    Action {
        id: "panel.by_project",
        args: &[],
        risk: Risk::None,
        summary: "rows by project (the folder's name, over every machine) or by machine",
        panel: true,
    },
    Action {
        id: "panel.choose",
        args: &[],
        risk: Risk::None,
        summary: "the selected row into the selection or out of it",
        panel: true,
    },
    Action {
        id: "panel.choose_all",
        args: &[],
        risk: Risk::None,
        summary: "every row of the section into the selection or out of it",
        panel: true,
    },
    Action {
        id: "panel.choose_range",
        args: &[],
        risk: Risk::None,
        summary: "every row from the last one chosen to the selected one into the selection",
        panel: true,
    },
    Action {
        id: "panel.close",
        args: &[],
        risk: Risk::None,
        summary: "close the panel",
        panel: true,
    },
    Action {
        id: "panel.close_view",
        args: &[],
        risk: Risk::Confirm,
        summary: "close the tab that shows the pane here (a view of another machine's)",
        panel: true,
    },
    Action {
        id: "panel.continue",
        args: &[],
        risk: Risk::Confirm,
        summary: "continue a session that ended on another machine here, in a new tab",
        panel: true,
    },
    Action {
        id: "panel.copy_id",
        args: &[],
        risk: Risk::Confirm,
        summary: "copy the pane's target id (host/server/pane)",
        panel: true,
    },
    Action {
        id: "panel.down",
        args: &[],
        risk: Risk::None,
        summary: "the next pane",
        panel: true,
    },
    Action {
        id: "panel.ended",
        args: &[],
        risk: Risk::None,
        summary: "the sessions that ended, in place of the queue",
        panel: true,
    },
    Action {
        id: "panel.export",
        args: &[],
        risk: Risk::None,
        summary: "export the pane",
        panel: true,
    },
    Action {
        id: "panel.filter",
        args: &[],
        risk: Risk::None,
        summary: "only show what contains a text",
        panel: true,
    },
    Action {
        id: "panel.first",
        args: &[],
        risk: Risk::None,
        summary: "the first pane",
        panel: true,
    },
    Action {
        id: "panel.fold",
        args: &[],
        risk: Risk::None,
        summary: "fold or unfold the group of the selected row",
        panel: true,
    },
    Action {
        id: "panel.fork",
        args: &[],
        risk: Risk::Confirm,
        summary: "fork the pane's session here: a new conversation from it, in a new tab",
        panel: true,
    },
    Action {
        id: "panel.help",
        args: &[],
        risk: Risk::None,
        summary: "show the keys",
        panel: true,
    },
    Action {
        id: "panel.host",
        args: &[],
        risk: Risk::None,
        summary: "the menu of the pane's host",
        panel: true,
    },
    Action {
        id: "panel.last",
        args: &[],
        risk: Risk::None,
        summary: "the last pane",
        panel: true,
    },
    Action {
        id: "panel.menu",
        args: &[],
        risk: Risk::None,
        summary: "the menu of the selected pane",
        panel: true,
    },
    Action {
        id: "panel.missed",
        args: &[],
        risk: Risk::None,
        summary: "the notifications that were missed, in place of the queue",
        panel: true,
    },
    Action {
        id: "panel.move",
        args: &[],
        risk: Risk::None,
        summary: "continue another machine's Claude session here and end it there, after one question",
        panel: true,
    },
    Action {
        id: "panel.new",
        args: &[],
        risk: Risk::None,
        summary: "a new session on the selected row's host, in its folder",
        panel: true,
    },
    Action {
        id: "panel.next_group",
        args: &[],
        risk: Risk::None,
        summary: "the first pane of the next machine",
        panel: true,
    },
    Action {
        id: "panel.open",
        args: &[],
        risk: Risk::None,
        summary: "open the pane",
        panel: true,
    },
    Action {
        id: "panel.page_down",
        args: &[],
        risk: Risk::None,
        summary: "a page down",
        panel: true,
    },
    Action {
        id: "panel.page_up",
        args: &[],
        risk: Risk::None,
        summary: "a page up",
        panel: true,
    },
    Action {
        id: "panel.peek",
        args: &[],
        risk: Risk::None,
        summary: "a glance at the pane, read-only, no tab",
        panel: true,
    },
    Action {
        id: "panel.prev_group",
        args: &[],
        risk: Risk::None,
        summary: "the first pane of the machine before",
        panel: true,
    },
    Action {
        id: "panel.rename",
        args: &[],
        risk: Risk::Confirm,
        summary: "rename the pane's tab (this machine's)",
        panel: true,
    },
    Action {
        id: "panel.seen",
        args: &[],
        risk: Risk::Confirm,
        summary: "a pane that is done no longer waits",
        panel: true,
    },
    Action {
        id: "panel.send_file",
        args: &[],
        risk: Risk::Confirm,
        summary: "a file to the pane's machine, its path into the pane's prompt, never sent",
        panel: true,
    },
    Action {
        id: "panel.show",
        args: &[],
        risk: Risk::None,
        summary: "show every machine's panes and pick one",
        panel: false,
    },
    Action {
        id: "panel.snooze",
        args: &[],
        risk: Risk::None,
        summary: "an ask off the queue for 15 minutes, or back on it",
        panel: true,
    },
    Action {
        id: "panel.state",
        args: &[],
        risk: Risk::None,
        summary: "only show what asks, failed, is done or works",
        panel: true,
    },
    Action {
        id: "panel.undo",
        args: &[],
        risk: Risk::None,
        summary: "the last snooze, seen or rename done in the panel, for 30 s",
        panel: true,
    },
    Action {
        id: "panel.up",
        args: &[],
        risk: Risk::None,
        summary: "the pane before",
        panel: true,
    },
    Action {
        id: "panel.view",
        args: &[],
        risk: Risk::None,
        summary: "a view of the pane whose keys reach nothing there (i types into it)",
        panel: true,
    },
    Action {
        id: "panel.wake",
        args: &[],
        risk: Risk::None,
        summary: "wake the pane's host (not planned)",
        panel: true,
    },
    Action {
        id: "session.find",
        args: &["words?"],
        risk: Risk::None,
        summary: "the conversations of every host that hold some words, newest first",
        panel: false,
    },
    Action {
        id: "session.list",
        args: &[],
        risk: Risk::None,
        summary: "list the tmux panes of every host",
        panel: false,
    },
    Action {
        id: "session.new",
        args: &[],
        risk: Risk::None,
        // board 46's dialog
        summary: "a tmux window in a folder of a host, with an agent or a shell",
        panel: false,
    },
    Action {
        id: "settings.show",
        args: &[],
        risk: Risk::None,
        // boards 37-40's popup
        summary: "every key, where it comes from, pending changes and Apply",
        panel: false,
    },
];

pub fn find(id: &str) -> Option<&'static Action> {
    ACTIONS
        .binary_search_by(|a| a.id.cmp(id))
        .ok()
        .map(|i| &ACTIONS[i])
}
