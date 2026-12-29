//! What the panel is looked at doing: drawn directly (crates/daneel-tui/tests/golden.rs) and by the program itself in tmux (tests/panel.rs), and the same
//! golden files for both.
#![allow(dead_code, reason = "each test file uses its own part")]

pub struct Scene {
    /// And the name of its file.
    pub name: &'static str,
    pub w: usize,
    pub h: usize,
    /// What the service says.
    pub answer: &'static str,
    /// As `tmux send-keys` takes them.
    pub keys: &'static [&'static str],
}

pub const HOSTS: &str = include_str!("../fixtures/panel.json");
/// Two groups over two machines: infra (api done, deploy working, db working on host-b), web (front asks, docs done), notes in none.
pub const GROUPS: &str = include_str!("../fixtures/panel-groups.json");
/// Other machines in the groups: infra over host-a (here), host-b and host-c (not reached), ml only on host-b, host-b's logs and host-c's old in
/// no group, host-a's notes in none.
pub const REMOTE: &str = include_str!("../fixtures/panel-remote.json");

const fn grouped(name: &'static str, w: usize, h: usize, keys: &'static [&'static str]) -> Scene {
    Scene {
        name,
        w,
        h,
        answer: GROUPS,
        keys,
    }
}
pub const MISSED: &str = include_str!("../fixtures/panel-missed.json");
pub const OTHER: &str = r#"{"other_config":true}"#;
/// Continue here's list: two sessions seen ending (16:32 and 16:41), the service seeing since 16:00.
pub const ENDED: &str = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":700,"server":{"pid":10,"start_time":100},"panes":[]},{"host":"host-b","current":true,"age_ms":700,"server":{"pid":11,"start_time":101},"panes":[]}],"ended":{"since":1800028800,"items":[{"host":"host-b","id":"1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","window_name":"review the change","path":"/srv/example/a/path/that/does/not/end/where/one/would/like/it/to","at":1800031260},{"host":"host-a","id":"0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","window_name":"api","path":"/srv/example/api","at":1800030720}]}}"#;
/// This machine's rows with their sessions' shares of the use (`use`, usage.rs): 12.34 % / 8 %, under 1 % / 92 %, the service still reading;
/// an OpenCode row and another machine's row have no numbers. Only host-a's numbers count (its `"use":true`): the header says 1 of 2.
pub const USAGE: &str = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":700,"use":true,"server":{"pid":10,"start_time":100},"panes":[{"session":"api","window":0,"pane_id":0,"window_name":"api","command":"claude","state":"working","path":"/srv/example/api","title":"","claude_session":"0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","use":[1234,800]},{"session":"web","window":1,"pane_id":1,"window_name":"web","command":"claude","state":"done","path":"/srv/example/web","title":"","claude_session":"1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","use":[30,9200]},{"session":"docs","window":2,"pane_id":2,"window_name":"docs","command":"claude","state":"idle","path":"/srv/example/docs","title":"","claude_session":"2f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","use":"wait"},{"session":"notes","window":3,"pane_id":3,"window_name":"notes","command":"opencode","state":"idle","path":"/srv/example/notes","title":"","opencode_session":"ses_1"}]},{"host":"host-b","current":true,"age_ms":700,"server":{"pid":11,"start_time":101},"panes":[{"session":"s","window":0,"pane_id":0,"window_name":"review","command":"claude","state":"working","path":"/srv/example","title":"","claude_session":"3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3"}]}]}"#;
pub const NONE_ENDED: &str = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":700,"server":{"pid":10,"start_time":100},"panes":[]}],"ended":{"since":1800028800,"items":[]}}"#;

const fn ended(name: &'static str, w: usize, h: usize, answer: &'static str) -> Scene {
    Scene {
        name,
        w,
        h,
        answer,
        keys: &["E"],
    }
}

const fn scene(name: &'static str, w: usize, h: usize, keys: &'static [&'static str]) -> Scene {
    Scene {
        name,
        w,
        h,
        answer: HOSTS,
        keys,
    }
}

pub const SCENES: &[Scene] = &[
    scene("panel-45x20", 45, 20, &[]),
    scene("panel-64x24", 64, 24, &[]),
    scene("panel-120x40", 120, 40, &[]),
    // Further down than there is room for.
    scene("scrolled-45x8", 45, 8, &["End"]),
    scene("tiny-12x3", 12, 3, &["Down"]),
    scene("seen-64x24", 64, 24, &["Tab", "Tab", "x"]),
    scene("filter-64x24", 64, 24, &["/", "v", "i", "m"]),
    scene(
        "filtered-64x24",
        64,
        24,
        &["/", "W", "i", "D", "e", "Enter"],
    ),
    scene("nothing-45x20", 45, 20, &["/", "z", "z", "z"]),
    scene("help-64x24", 64, 24, &["?"]),
    scene("help-150x40", 150, 40, &["?"]),
    // a section taller than the room: one column that scrolls, down to the last of "a session" (audit D4d)
    scene(
        "help-200x24",
        200,
        24,
        &[
            "?", "PageDown", "Down", "Down", "Down", "Down", "Down", "Down",
        ],
    ),
    scene(
        "help-find-64x24",
        64,
        24,
        &["?", "/", "s", "n", "o", "o", "Enter"],
    ),
    // `!` (letter table): only what asks.
    scene("asks-64x24", 64, 24, &["!"]),
    // Board 29: the selected row's menu, and in a panel too low for all of it
    scene("menu-64x24", 64, 24, &["."]),
    scene("menu-45x12", 45, 12, &["Down", ".", "Down"]),
    // board 30: a ▸ item's submenu in the box's place
    scene("export-64x24", 64, 24, &["e"]),
    // 45 columns (measured on 3.8a): a greyed item still says why
    scene("export-45x20", 45, 20, &["e"]),
    scene("host-menu-45x20", 45, 20, &["@"]),
    scene("help-45x20", 45, 20, &["?"]),
    // Board 47: `N` lists what was missed in the queue's place, and says so when nothing was
    Scene {
        name: "panel-missed-120x30",
        w: 120,
        h: 30,
        answer: MISSED,
        keys: &["N"],
    },
    scene("panel-missed-empty-64x24", 64, 24, &["N"]),
    Scene {
        name: "panel-missed-45x20",
        w: 45,
        h: 20,
        answer: MISSED,
        keys: &["N"],
    },
    // the use of this machine's sessions: two columns from 80 wide, none at 45
    Scene {
        name: "panel-usage-120x24",
        w: 120,
        h: 24,
        answer: USAGE,
        keys: &[],
    },
    Scene {
        name: "panel-usage-45x20",
        w: 45,
        h: 20,
        answer: USAGE,
        keys: &[],
    },
    ended("panel-ended-100x40", 100, 40, ENDED),
    ended("panel-ended-45x20", 45, 20, ENDED),
    ended("panel-ended-empty-100x40", 100, 40, NONE_ENDED),
    ended("panel-ended-empty-45x20", 45, 20, NONE_ENDED),
    Scene {
        name: "other-45x20",
        w: 45,
        h: 20,
        answer: OTHER,
        keys: &[],
    },
    // groups: each one's folder after NEED YOU, this machine's first, its rows under it; NEED YOU's rows say theirs
    grouped("groups-120x30", 120, 30, &[]),
    grouped("groups-45x20", 45, 20, &[]),
    grouped(
        "groups-filter-64x24",
        64,
        24,
        &["/", "g", "r", "o", "u", "p", ":", "w", "e", "b", "Enter"],
    ),
    // a selection by keys: two rows of this machine and one of host-b (dim, left out), the count, and its menu
    grouped(
        "groups-selection-100x30",
        100,
        30,
        &["a", "Down", "a", "Down", "Down", "Down", "Down", "a", "."],
    ),
    grouped("groups-selection-45x20", 45, 20, &["a", "Down", "a"]),
    // another machine's rows in their groups' folders and in a folder of their machine's; a machine not reached keeps its rows, dim
    Scene {
        name: "remote-120x30",
        w: 120,
        h: 30,
        answer: REMOTE,
        keys: &[],
    },
    Scene {
        name: "remote-45x20",
        w: 45,
        h: 20,
        answer: REMOTE,
        keys: &[],
    },
    // `A`: from front, chosen, every row down to the cursor's (deploy), an open folder's line taking none of its own; C-a: every row of the
    // cursor's section, infra's, its row in NEED YOU (api) too
    grouped(
        "groups-range-100x30",
        100,
        30,
        &["a", "Down", "Down", "Down", "Down", "A"],
    ),
    grouped(
        "groups-section-100x30",
        100,
        30,
        &["Down", "Down", "Down", "Down", "C-a"],
    ),
    // Esc ends the selection first: the filter typed after it stays, narrowing the list, and the panel is open
    grouped(
        "groups-esc-100x30",
        100,
        30,
        &["a", "/", "o", "p", "s", "Enter", "Escape"],
    ),
    // last of the groups' scenes: in tmux the fold is kept in this desktop's looks, for the scenes after it too
    grouped(
        "groups-folded-100x24",
        100,
        24,
        &["Down", "Down", "Down", "o"],
    ),
];

/// Of the status bar (tests/bar.rs).
pub const BARS: &[&str] = &["bar-45", "bar-64", "bar-120"];
