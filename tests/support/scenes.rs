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
pub const MISSED: &str = include_str!("../fixtures/panel-missed.json");
pub const OTHER: &str = r#"{"other_config":true}"#;
/// Continue here's list: two sessions seen ending (16:32 and 16:41), the service seeing since 16:00.
pub const ENDED: &str = r#"{"hosts":[{"host":"host-a","current":true,"age_ms":700,"server":{"pid":10,"start_time":100},"panes":[]},{"host":"host-b","current":true,"age_ms":700,"server":{"pid":11,"start_time":101},"panes":[]}],"ended":{"since":1800028800,"items":[{"host":"host-b","id":"1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","window_name":"review the change","path":"/srv/example/a/path/that/does/not/end/where/one/would/like/it/to","at":1800031260},{"host":"host-a","id":"0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","window_name":"api","path":"/srv/example/api","at":1800030720}]}}"#;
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
];

/// Of the status bar (tests/bar.rs).
pub const BARS: &[&str] = &["bar-45", "bar-64", "bar-120"];
