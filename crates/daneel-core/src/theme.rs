//! The colours of everything Daneel draws, as 0xRRGGBB; docs/img/legend.png is where they come from.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

pub const GROUND: u32 = 0x14181f;
pub const STATUS: u32 = 0x1b2029;
pub const TEXT: u32 = 0xc9d1dc;
/// A key or a name that must stand out from TEXT (the key strip, a host chip's name; boards Main and Legend).
pub const BRIGHT: u32 = 0xeef2f7;
pub const DIM: u32 = 0x949dad;
/// What is selected, and the tab one is in.
pub const ACTIVE: u32 = 0x82aaff;
/// Daneel's own.
pub const UI: u32 = 0xc49bff;
pub const HOST: u32 = 0x7fd4d9;
pub const ASKS: u32 = 0xff9e64;
/// Not #f07178: 4.49 on SELECTED, under the 4.5 the boards ask of every ink (Settings-theme).
pub const ERROR: u32 = 0xf27a80;
pub const DONE: u32 = 0x8fd18b;
pub const WORKING: u32 = 0xe6c07b;

pub const PILL: u32 = 0x262c37;
pub const COUNTS: u32 = 0x2b2342;
pub const HOST_CHIP: u32 = 0x20262f;
/// Behind a host's name on a tab of another machine (board Legend).
pub const HOST_TAG: u32 = 0x1f3d44;
/// The ctx chip's paper on a pane's title row, under WORKING (board 21).
pub const CTX_CHIP: u32 = 0x3a3320;
pub const TITLE: u32 = 0x211b30;
/// A failure toast's paper (board 23); the others are on TITLE.
pub const TOAST_FAILURE: u32 = 0x33202a;
pub const PANEL: u32 = 0x171b23;
pub const SELECTED: u32 = 0x2a3242;
/// Selected text in a line editor (board Rename).
pub const SELECTION: u32 = 0x3a2f55;
/// Board 21: the ground of a pane being dragged.
pub const LIFTED: u32 = 0x12151b;
pub const PREVIEW: u32 = 0x12151c;
pub const LINE: u32 = 0x2f3644;
/// The colours of the bar's groups of tabs, by slot (mockup of the grid): a group's name and, with bar.pill.style, its pills.
pub const GROUP_1: u32 = 0x7fd4d9;
pub const GROUP_2: u32 = 0xff9ec4;
pub const GROUP_3: u32 = 0xd9a0e8;
pub const GROUP_4: u32 = 0xb4ccff;
pub const GROUP_5: u32 = 0x6cc9b6;
pub const GROUP_6: u32 = 0xc49bff;
pub const GROUP_7: u32 = 0xd8c3a5;
pub const GROUP_8: u32 = 0x9fb8c9;
/// Board 22 "Drop flash", ui.motion full: after the hold a dropped tab goes from UI to ACTIVE in three frames, 75, 50 and 25 % of UI (MOST,
/// HALF, LEAST).
pub const BLEND_MOST: u32 = 0xb49fff;
pub const BLEND_HALF: u32 = 0xa3a3ff;
pub const BLEND_LEAST: u32 = 0x93a6ff;
/// Board 24: a pill whose state just became done, asks or error is tinted with its state's colour at about 25 % over PILL (the board's values;
/// not an exact mix). A host chip that is back is tinted DONE's for 300 ms.
pub const TINT_DONE: u32 = 0x2a4a31;
pub const TINT_ASKS: u32 = 0x4d3421;
pub const TINT_ERROR: u32 = 0x3d2328;
/// The same tints for the light preset (board 39, "effect tints · light theme": the state colour 16 % over white). `LIGHT` has no field for
/// them, so nothing draws them until the drawing switches to `Theme` (D6c-2). The back chip is TINT_DONE_LIGHT.
pub const TINT_DONE_LIGHT: u32 = 0xdde8de;
pub const TINT_ASKS_LIGHT: u32 = 0xefe0d6;
pub const TINT_ERROR_LIGHT: u32 = 0xf4dcdf;

/// The tokens a person may set (board 39), in the board's order; `Theme` has one field each.
pub const TOKENS: [&str; 28] = [
    "ground",
    "status",
    "text",
    "dim",
    "active",
    "ui",
    "host",
    "asks",
    "error",
    "done",
    "working",
    "pill",
    "counts",
    "host_chip",
    "host_tag",
    "title",
    "panel",
    "selected",
    "preview",
    "line",
    "group_1",
    "group_2",
    "group_3",
    "group_4",
    "group_5",
    "group_6",
    "group_7",
    "group_8",
];
/// The text tokens, checked on `GROUNDS` (board 39: "every text token on its four grounds").
pub const INKS: [&str; 9] = [
    "text", "dim", "active", "ui", "host", "asks", "error", "done", "working",
];
pub const GROUNDS: [&str; 4] = ["status", "pill", "panel", "selected"];
/// Further (ink, ground) pairs of what is drawn: the title row, the counts pill, a host chip, the preview, the terminal ground. `line` is a
/// rule, not a ground for text: it is not contrast-checked.
const EXTRA: [(&str, &str); 86] = [
    ("text", "tint_1"),
    ("text", "tint_2"),
    ("text", "tint_3"),
    ("text", "tint_4"),
    ("text", "tint_5"),
    ("text", "tint_6"),
    ("text", "tint_7"),
    ("text", "tint_8"),
    ("error", "ground"),
    ("done", "ground"),
    ("working", "ground"),
    ("text", "title"),
    ("ui", "title"),
    ("asks", "counts"),
    ("error", "counts"),
    ("done", "counts"),
    ("working", "counts"),
    ("host", "host_chip"),
    ("text", "preview"),
    ("dim", "preview"),
    ("text", "ground"),
    ("dim", "ground"),
    ("group_1", "status"),
    ("group_2", "status"),
    ("group_3", "status"),
    ("group_4", "status"),
    ("group_5", "status"),
    ("group_6", "status"),
    ("group_7", "status"),
    ("group_8", "status"),
    // a group's name and what a header or a side name stands on, its tint (`tint_N`, no token: `colour` mixes it)
    ("group_1", "tint_1"),
    ("group_2", "tint_2"),
    ("group_3", "tint_3"),
    ("group_4", "tint_4"),
    ("group_5", "tint_5"),
    ("group_6", "tint_6"),
    ("group_7", "tint_7"),
    ("group_8", "tint_8"),
    ("dim", "tint_1"),
    ("dim", "tint_2"),
    ("dim", "tint_3"),
    ("dim", "tint_4"),
    ("dim", "tint_5"),
    ("dim", "tint_6"),
    ("dim", "tint_7"),
    ("dim", "tint_8"),
    ("error", "tint_1"),
    ("error", "tint_2"),
    ("error", "tint_3"),
    ("error", "tint_4"),
    ("error", "tint_5"),
    ("error", "tint_6"),
    ("error", "tint_7"),
    ("error", "tint_8"),
    ("done", "tint_1"),
    ("done", "tint_2"),
    ("done", "tint_3"),
    ("done", "tint_4"),
    ("done", "tint_5"),
    ("done", "tint_6"),
    ("done", "tint_7"),
    ("done", "tint_8"),
    ("working", "tint_1"),
    ("working", "tint_2"),
    ("working", "tint_3"),
    ("working", "tint_4"),
    ("working", "tint_5"),
    ("working", "tint_6"),
    ("working", "tint_7"),
    ("working", "tint_8"),
    // a folded group's name, on its entry's pill
    ("group_1", "pill"),
    ("group_2", "pill"),
    ("group_3", "pill"),
    ("group_4", "pill"),
    ("group_5", "pill"),
    ("group_6", "pill"),
    ("group_7", "pill"),
    ("group_8", "pill"),
    // bar.pill.style fill: the name and every mark in `ground` on the group's colour
    ("group_1", "ground"),
    ("group_2", "ground"),
    ("group_3", "ground"),
    ("group_4", "ground"),
    ("group_5", "ground"),
    ("group_6", "ground"),
    ("group_7", "ground"),
    ("group_8", "ground"),
];
/// WCAG 2 AA for text.
pub const FLOOR: f64 = 4.5;
/// The percent of a group's colour in the ground of its lines (bar.group.background), over `status`; nix/tmux/palette.nix mixes it from
/// these lines, by the same rule for which of the two. Dark 11: its `dim` has no room left past 12. Light 9: at 10 a done mark is under
/// `FLOOR` on it.
pub const GROUP_TINT: u32 = 11;
pub const GROUP_TINT_LIGHT: u32 = 9;
/// A pill on a group's tinted line is `ground`: under this it is no pill where there is no picture under it.
pub const PILL_FLOOR: f64 = 1.25;
/// (pill, ground) pairs, held to `PILL_FLOOR`: no text on either, so not among the pairs of `Theme::lowest`.
const PILLS: [(&str, &str); 8] = [
    ("ground", "tint_1"),
    ("ground", "tint_2"),
    ("ground", "tint_3"),
    ("ground", "tint_4"),
    ("ground", "tint_5"),
    ("ground", "tint_6"),
    ("ground", "tint_7"),
    ("ground", "tint_8"),
];

/// The floor that a pair of `Theme::low` is under.
pub fn floor_of(ink: &str, ground: &str) -> f64 {
    if ink == "ground" && ground.starts_with("tint_") {
        PILL_FLOOR
    } else {
        FLOOR
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    pub ground: u32,
    pub status: u32,
    pub text: u32,
    pub dim: u32,
    pub active: u32,
    pub ui: u32,
    pub host: u32,
    pub asks: u32,
    pub error: u32,
    pub done: u32,
    pub working: u32,
    pub pill: u32,
    pub counts: u32,
    pub host_chip: u32,
    pub host_tag: u32,
    pub title: u32,
    pub panel: u32,
    pub selected: u32,
    pub preview: u32,
    pub line: u32,
    pub group_1: u32,
    pub group_2: u32,
    pub group_3: u32,
    pub group_4: u32,
    pub group_5: u32,
    pub group_6: u32,
    pub group_7: u32,
    pub group_8: u32,
}

pub const DARK: Theme = Theme {
    ground: GROUND,
    status: STATUS,
    text: TEXT,
    dim: DIM,
    active: ACTIVE,
    ui: UI,
    host: HOST,
    asks: ASKS,
    error: ERROR,
    done: DONE,
    working: WORKING,
    pill: PILL,
    counts: COUNTS,
    host_chip: HOST_CHIP,
    host_tag: HOST_TAG,
    title: TITLE,
    panel: PANEL,
    selected: SELECTED,
    preview: PREVIEW,
    line: LINE,
    group_1: GROUP_1,
    group_2: GROUP_2,
    group_3: GROUP_3,
    group_4: GROUP_4,
    group_5: GROUP_5,
    group_6: GROUP_6,
    group_7: GROUP_7,
    group_8: GROUP_8,
};

/// Board 39's light column.
pub const LIGHT: Theme = Theme {
    ground: 0xf7f8fa,
    status: 0xe8ebf0,
    text: 0x262b35,
    dim: 0x535c6b,
    active: 0x2b56c9,
    ui: 0x7339c4,
    host: 0x0b666c,
    asks: 0x9e3f00,
    error: 0xb8243a,
    done: 0x2d6e31,
    working: 0x7d5800,
    pill: 0xd9dee7,
    counts: 0xe7dff8,
    host_chip: 0xd6e4e7,
    host_tag: 0xcfe6e8,
    title: 0xebe3fa,
    panel: 0xffffff,
    selected: 0xd8e2f8,
    preview: 0xeef0f4,
    line: 0xc5ccd6,
    group_1: 0x0b666c,
    group_2: 0x9c2c63,
    group_3: 0x86338c,
    group_4: 0x2b56c9,
    group_5: 0x0f6b57,
    group_6: 0x7339c4,
    group_7: 0x81472a,
    group_8: 0x3f5a6c,
};

/// The colours that are no token, for one preset. Board 39 is silent on them: LIGHT_EXTRAS is a recorded choice (D6c-2), not the board's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extras {
    pub bright: u32,
    pub ctx_chip: u32,
    pub toast_failure: u32,
    pub selection: u32,
    pub lifted: u32,
    pub blend_most: u32,
    pub blend_half: u32,
    pub blend_least: u32,
    pub tint_done: u32,
    pub tint_asks: u32,
    pub tint_error: u32,
}

pub const DARK_EXTRAS: Extras = Extras {
    bright: BRIGHT,
    ctx_chip: CTX_CHIP,
    toast_failure: TOAST_FAILURE,
    selection: SELECTION,
    lifted: LIFTED,
    blend_most: BLEND_MOST,
    blend_half: BLEND_HALF,
    blend_least: BLEND_LEAST,
    tint_done: TINT_DONE,
    tint_asks: TINT_ASKS,
    tint_error: TINT_ERROR,
};

/// Each mix is the share `t` of the first colour over the second, per channel, rounded half away from zero (a test recomputes them):
/// ctx_chip = WORKING light 16 % over white, toast_failure = ERROR light 16 % over white, selection = UI light 20 % over white,
/// blend_* = UI light over ACTIVE light at 75, 50 and 25 %; bright = the light ground's dark twin #14181f; lifted = #eceef2.
pub const LIGHT_EXTRAS: Extras = Extras {
    bright: 0x14181f,
    ctx_chip: 0xeae4d6,
    toast_failure: 0xf4dcdf,
    selection: 0xe3d7f3,
    lifted: 0xeceef2,
    blend_most: 0x6140c5,
    blend_half: 0x4f48c7,
    blend_least: 0x3d4fc8,
    tint_done: TINT_DONE_LIGHT,
    tint_asks: TINT_ASKS_LIGHT,
    tint_error: TINT_ERROR_LIGHT,
};

impl Extras {
    pub fn array(&self) -> [u32; 11] {
        [
            self.bright,
            self.ctx_chip,
            self.toast_failure,
            self.selection,
            self.lifted,
            self.blend_most,
            self.blend_half,
            self.blend_least,
            self.tint_done,
            self.tint_asks,
            self.tint_error,
        ]
    }
}

/// What this process draws with: DARK until `install`. A process installs when it has loaded its configuration, before it draws, and
/// again when that changes (the panel) or the bar's theme does (the service). The stores are not one atomic step: what another thread draws
/// during the call may have colours of both, once. Tests and goldens install nothing and so draw DARK.
/// Measured (x86-64, release, 1e8 iterations through `black_box`, `cost_of_an_accessor`): 0.47 ns per accessor, the same as reading the
/// constant (the loop's own cost); a Relaxed load is a plain `mov`.
static RUNNING: [AtomicU32; 28] = [
    AtomicU32::new(GROUND),
    AtomicU32::new(STATUS),
    AtomicU32::new(TEXT),
    AtomicU32::new(DIM),
    AtomicU32::new(ACTIVE),
    AtomicU32::new(UI),
    AtomicU32::new(HOST),
    AtomicU32::new(ASKS),
    AtomicU32::new(ERROR),
    AtomicU32::new(DONE),
    AtomicU32::new(WORKING),
    AtomicU32::new(PILL),
    AtomicU32::new(COUNTS),
    AtomicU32::new(HOST_CHIP),
    AtomicU32::new(HOST_TAG),
    AtomicU32::new(TITLE),
    AtomicU32::new(PANEL),
    AtomicU32::new(SELECTED),
    AtomicU32::new(PREVIEW),
    AtomicU32::new(LINE),
    AtomicU32::new(GROUP_1),
    AtomicU32::new(GROUP_2),
    AtomicU32::new(GROUP_3),
    AtomicU32::new(GROUP_4),
    AtomicU32::new(GROUP_5),
    AtomicU32::new(GROUP_6),
    AtomicU32::new(GROUP_7),
    AtomicU32::new(GROUP_8),
];
static RUNNING_EXTRAS: [AtomicU32; 11] = [
    AtomicU32::new(BRIGHT),
    AtomicU32::new(CTX_CHIP),
    AtomicU32::new(TOAST_FAILURE),
    AtomicU32::new(SELECTION),
    AtomicU32::new(LIFTED),
    AtomicU32::new(BLEND_MOST),
    AtomicU32::new(BLEND_HALF),
    AtomicU32::new(BLEND_LEAST),
    AtomicU32::new(TINT_DONE),
    AtomicU32::new(TINT_ASKS),
    AtomicU32::new(TINT_ERROR),
];

/// No colour (board 39): what the drawing reads once, `install` sets it. The environment is read where the configuration is loaded, never here.
static NO_COLOR: AtomicBool = AtomicBool::new(false);
static ASCII: AtomicBool = AtomicBool::new(false);

#[inline]
pub fn no_color() -> bool {
    NO_COLOR.load(Relaxed)
}

/// Board 39's ascii table, for the glyphs daneel draws at run time (not the Nix-embedded formats). Anything not in the table is itself.
/// `├` and `└` map to two cells (`|-`, `` `- ``): they must not reach a one-cell site, which uses `glyph_char`. `⚠` is not the board's: `!`
/// (the asks mark), so the doctor's and the checks' lines read in ascii.
#[inline]
pub fn glyph(g: &'static str) -> &'static str {
    if !ASCII.load(Relaxed) {
        return g;
    }
    match g {
        "✗" => "x",
        "✓" => "+",
        "⧗" => "*",
        "◐" => "~",
        "◷" => "z",
        "◆" => ">",
        "│" => "|",
        "├" => "|-",
        "└" => "`-",
        "▾" => "v",
        "▸" => ">",
        "▌" => "|",
        "⚠" => "!",
        // one cell, as a row's age has four
        "≥" => ">",
        "✉" => "@",
        // two agents in one folder (a fork)
        "⑂" => "Y",
        // keys as the footers and the help write them: names, as wide as the key's own
        "⏎" => "Enter",
        "↑↓" => "Up/Dn",
        "←→" => "Left/Right",
        "↑" => "Up",
        "↓" => "Down",
        "←" => "Left",
        "→" => "Right",
        "␣" => "Space",
        _ => g,
    }
}

/// The glyph as a char, for the places that hold one; ascii maps to the first char of the table's text.
#[inline]
pub fn glyph_char(c: char) -> char {
    if !ASCII.load(Relaxed) {
        return c;
    }
    match c {
        '✗' => 'x',
        '✓' => '+',
        '⧗' => '*',
        '◐' => '~',
        '◷' => 'z',
        '◆' => '>',
        '│' | '├' => '|',
        '└' => '`',
        '▾' => 'v',
        '▸' => '>',
        '▌' => '|',
        '⚠' => '!',
        '✉' => '@',
        _ => c,
    }
}

/// A text from elsewhere (the doctor's, a check's) as it is shown: its marks as `glyph_char` maps them.
pub fn ascii_text(s: &str) -> std::borrow::Cow<'_, str> {
    if !ASCII.load(Relaxed) || !s.chars().any(|c| glyph_char(c) != c) {
        return std::borrow::Cow::Borrowed(s);
    }
    std::borrow::Cow::Owned(s.chars().map(glyph_char).collect())
}

/// A hint sentence with its keys named when ascii is installed (⏎ Enter, ↑↓ Up/Dn, ←→ Left/Right, a lone ↑ ↓ ←). A lone `→` is not mapped: in
/// the sentences it is prose ("a → b", "→ file"), never a key; a key `→` is only ever half of `←→`.
/// Borrowed, and no scan, while ascii is off.
pub fn keys_text(s: &str) -> std::borrow::Cow<'_, str> {
    if !ASCII.load(Relaxed) || !s.contains(['⏎', '↑', '↓', '←']) {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 16);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match (c, it.peek()) {
            ('↑', Some('↓')) => {
                it.next();
                out.push_str("Up/Dn");
            }
            ('←', Some('→')) => {
                it.next();
                out.push_str("Left/Right");
            }
            ('⏎', _) => out.push_str("Enter"),
            ('↑', _) => out.push_str("Up"),
            ('↓', _) => out.push_str("Down"),
            ('←', _) => out.push_str("Left"),
            _ => out.push(c),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// `name` is the configuration's `theme.name`: the extras follow the preset, `light` or else dark. `no_color` is the effective mode (the caller
/// resolved `auto` against NO_COLOR), `ascii` is `theme.glyphs`.
pub fn install(t: &Theme, name: &str, no_color: bool, ascii: bool) {
    NO_COLOR.store(no_color, Relaxed);
    ASCII.store(ascii, Relaxed);
    let tokens = [
        t.ground,
        t.status,
        t.text,
        t.dim,
        t.active,
        t.ui,
        t.host,
        t.asks,
        t.error,
        t.done,
        t.working,
        t.pill,
        t.counts,
        t.host_chip,
        t.host_tag,
        t.title,
        t.panel,
        t.selected,
        t.preview,
        t.line,
        t.group_1,
        t.group_2,
        t.group_3,
        t.group_4,
        t.group_5,
        t.group_6,
        t.group_7,
        t.group_8,
    ];
    for (a, v) in RUNNING.iter().zip(tokens) {
        a.store(v, Relaxed);
    }
    let extras = if name == "light" {
        LIGHT_EXTRAS
    } else {
        DARK_EXTRAS
    };
    for (a, v) in RUNNING_EXTRAS.iter().zip(extras.array()) {
        a.store(v, Relaxed);
    }
}

macro_rules! running {
    ($arr:ident: $($i:expr => $name:ident),* $(,)?) => {
        $(
            #[inline]
            pub fn $name() -> u32 {
                $arr[$i].load(Relaxed)
            }
        )*
    };
}
running!(RUNNING: 0 => ground, 1 => status, 2 => text, 3 => dim, 4 => active, 5 => ui, 6 => host, 7 => asks, 8 => error, 9 => done,
    10 => working, 11 => pill, 12 => counts, 13 => host_chip, 14 => host_tag, 15 => title, 16 => panel, 17 => selected, 18 => preview,
    19 => line, 20 => group_1, 21 => group_2, 22 => group_3, 23 => group_4, 24 => group_5, 25 => group_6, 26 => group_7, 27 => group_8);
running!(RUNNING_EXTRAS: 0 => bright, 1 => ctx_chip, 2 => toast_failure, 3 => selection, 4 => lifted, 5 => blend_most, 6 => blend_half,
    7 => blend_least, 8 => tint_done, 9 => tint_asks, 10 => tint_error);

impl Theme {
    pub fn get(&self, token: &str) -> Option<u32> {
        Some(match token {
            "ground" => self.ground,
            "status" => self.status,
            "text" => self.text,
            "dim" => self.dim,
            "active" => self.active,
            "ui" => self.ui,
            "host" => self.host,
            "asks" => self.asks,
            "error" => self.error,
            "done" => self.done,
            "working" => self.working,
            "pill" => self.pill,
            "counts" => self.counts,
            "host_chip" => self.host_chip,
            "host_tag" => self.host_tag,
            "title" => self.title,
            "panel" => self.panel,
            "selected" => self.selected,
            "preview" => self.preview,
            "line" => self.line,
            "group_1" => self.group_1,
            "group_2" => self.group_2,
            "group_3" => self.group_3,
            "group_4" => self.group_4,
            "group_5" => self.group_5,
            "group_6" => self.group_6,
            "group_7" => self.group_7,
            "group_8" => self.group_8,
            _ => return None,
        })
    }

    /// False: no such token.
    pub fn set(&mut self, token: &str, v: u32) -> bool {
        let slot = match token {
            "ground" => &mut self.ground,
            "status" => &mut self.status,
            "text" => &mut self.text,
            "dim" => &mut self.dim,
            "active" => &mut self.active,
            "ui" => &mut self.ui,
            "host" => &mut self.host,
            "asks" => &mut self.asks,
            "error" => &mut self.error,
            "done" => &mut self.done,
            "working" => &mut self.working,
            "pill" => &mut self.pill,
            "counts" => &mut self.counts,
            "host_chip" => &mut self.host_chip,
            "host_tag" => &mut self.host_tag,
            "title" => &mut self.title,
            "panel" => &mut self.panel,
            "selected" => &mut self.selected,
            "preview" => &mut self.preview,
            "line" => &mut self.line,
            "group_1" => &mut self.group_1,
            "group_2" => &mut self.group_2,
            "group_3" => &mut self.group_3,
            "group_4" => &mut self.group_4,
            "group_5" => &mut self.group_5,
            "group_6" => &mut self.group_6,
            "group_7" => &mut self.group_7,
            "group_8" => &mut self.group_8,
            _ => return false,
        };
        *slot = v;
        true
    }

    /// Every (ink, ground) pair that is checked: `INKS` on `GROUNDS`, host on host_tag, then `EXTRA`.
    fn pairs() -> impl Iterator<Item = (&'static str, &'static str)> {
        INKS.into_iter()
            .flat_map(|i| GROUNDS.into_iter().map(move |g| (i, g)))
            .chain([("host", "host_tag")])
            .chain(EXTRA)
    }

    /// The lowest ratio of `token` as an ink over its grounds; `None`: it is no ink.
    pub fn lowest(&self, token: &str) -> Option<f64> {
        Self::pairs()
            .filter(|p| p.0 == token)
            .filter_map(|(i, g)| Some(contrast(self.get(i)?, self.colour(g)?)))
            .reduce(f64::min)
    }

    /// A ground of `pairs`: a token, or `tint_N` mixed as palette.nix does.
    fn colour(&self, name: &str) -> Option<u32> {
        let Some(n) = name.strip_prefix("tint_") else {
            return self.get(name);
        };
        let group = self.get(&format!("group_{n}"))?;
        // palette.nix's rule: the ground of the bar is brighter than its text, by the sum of the channels
        let sum = |c: u32| ((c >> 16) & 0xff) + ((c >> 8) & 0xff) + (c & 0xff);
        let share = if sum(self.status) > sum(self.text) {
            GROUP_TINT_LIGHT
        } else {
            GROUP_TINT
        };
        let part = |s: u32| {
            (((group >> s) & 0xff) * share + ((self.status >> s) & 0xff) * (100 - share) + 50) / 100
        };
        Some(part(16) << 16 | part(8) << 8 | part(0))
    }

    /// The lowest ratio of an ink over `token` as a ground; `None`: it is no ground.
    pub fn lowest_on(&self, token: &str) -> Option<f64> {
        Self::pairs()
            .filter(|p| p.1 == token)
            .filter_map(|(i, g)| Some(contrast(self.get(i)?, self.colour(g)?)))
            .reduce(f64::min)
    }

    /// Every ink on every ground under `FLOOR`, plus host on host_tag and the pairs of `EXTRA`, then the pills under `PILL_FLOOR`: (ink,
    /// ground, ratio), in the order of `INKS` then `GROUNDS`, then `EXTRA`, then `PILLS`.
    pub fn low(&self) -> Vec<(&'static str, &'static str, f64)> {
        let mut out = Vec::new();
        let mut one = |ink: &'static str, ground: &'static str| {
            if let (Some(i), Some(g)) = (self.get(ink), self.colour(ground)) {
                let r = contrast(i, g);
                if r < floor_of(ink, ground) {
                    out.push((ink, ground, r));
                }
            }
        };
        for ink in INKS {
            for ground in GROUNDS {
                one(ink, ground);
            }
            if ink == "host" {
                one(ink, "host_tag");
            }
        }
        for (ink, ground) in EXTRA.into_iter().chain(PILLS) {
            one(ink, ground);
        }
        out
    }
}

/// The token a ground of `Theme::low` is made of: `tint_N` is its group's.
pub fn token_of(ground: &'static str) -> &'static str {
    let Some(n) = ground.strip_prefix("tint_") else {
        return ground;
    };
    let group = TOKENS
        .into_iter()
        .find(|t| t.strip_prefix("group_") == Some(n));
    group.unwrap_or(ground)
}

/// A ratio as said to a person, one decimal, cut and not rounded: 4.49 is never "4.5, under 4.5".
pub fn shown(r: f64) -> f64 {
    (r * 10.0).floor() / 10.0
}

/// WCAG 2 contrast ratio of two colours.
pub fn contrast(a: u32, b: u32) -> f64 {
    let lum = |c: u32| {
        let ch = |s: u32| {
            let v = f64::from((c >> s) & 0xff) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    static INSTALLING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn mix(a: u32, b: u32, t: f64) -> u32 {
        let ch = |s: u32| {
            let (x, y) = (f64::from((a >> s) & 0xff), f64::from((b >> s) & 0xff));
            ((x * t + y * (1.0 - t)).round() as u32) << s
        };
        ch(16) | ch(8) | ch(0)
    }

    #[test]
    fn the_light_extras_are_their_formulas() {
        let e = LIGHT_EXTRAS;
        assert_eq!(e.ctx_chip, mix(LIGHT.working, 0xffffff, 0.16));
        assert_eq!(e.toast_failure, mix(LIGHT.error, 0xffffff, 0.16));
        assert_eq!(e.selection, mix(LIGHT.ui, 0xffffff, 0.20));
        assert_eq!(e.blend_most, mix(LIGHT.ui, LIGHT.active, 0.75));
        assert_eq!(e.blend_half, mix(LIGHT.ui, LIGHT.active, 0.50));
        assert_eq!(e.blend_least, mix(LIGHT.ui, LIGHT.active, 0.25));
        // the board's own tints are the same formula
        assert_eq!(e.tint_done, mix(LIGHT.done, 0xffffff, 0.16));
        assert_eq!(e.tint_asks, mix(LIGHT.asks, 0xffffff, 0.16));
        assert_eq!(e.tint_error, mix(LIGHT.error, 0xffffff, 0.16));
    }

    /// The inks drawn on the extras' grounds: the chip's text and ctx figure, the failure toast's text and mark, the selected text of a line
    /// editor.
    #[test]
    fn the_light_inks_can_be_read_on_the_light_extras() {
        let e = LIGHT_EXTRAS;
        for (what, ink, ground) in [
            ("working on ctx_chip", LIGHT.working, e.ctx_chip),
            ("text on ctx_chip", LIGHT.text, e.ctx_chip),
            ("error on toast_failure", LIGHT.error, e.toast_failure),
            ("text on toast_failure", LIGHT.text, e.toast_failure),
            ("bright on selection", e.bright, e.selection),
            ("text on selection", LIGHT.text, e.selection),
            ("bright on lifted", e.bright, e.lifted),
            ("text on tint_done", LIGHT.text, e.tint_done),
        ] {
            let c = contrast(ink, ground);
            eprintln!("{what}: {c:.2}");
            assert!(c >= FLOOR, "{what}: {c:.2}");
        }
    }

    #[test]
    fn the_lowest_ratio_is_over_the_grounds_of_an_ink() {
        let r = shown(DARK.lowest("text").expect("ink"));
        let by_hand = [
            "status", "pill", "panel", "selected", "title", "preview", "ground",
        ]
        .into_iter()
        .map(str::to_owned)
        .chain((1..=8).map(|n| format!("tint_{n}")))
        .map(|g| contrast(DARK.text, DARK.colour(&g).expect("a ground")))
        .fold(f64::MAX, f64::min);
        assert_eq!(r, shown(by_hand));
        assert!(DARK.lowest("pill").is_none() && DARK.lowest_on("pill").is_some());
        assert!(DARK.lowest("line").is_none() && DARK.lowest_on("line").is_none());
        let mut t = DARK;
        t.dim = 0x6b7487;
        assert!(t.lowest("dim").expect("ink") < FLOOR);
    }

    #[test]
    fn install_changes_what_the_accessors_say_and_dark_restores_it() {
        let _one = INSTALLING.lock().unwrap_or_else(|e| e.into_inner());
        install(&LIGHT, "light", false, false);
        assert_eq!(
            (text(), panel(), line(), ground()),
            (LIGHT.text, LIGHT.panel, LIGHT.line, LIGHT.ground)
        );
        assert_eq!(
            (bright(), selection(), tint_done()),
            (LIGHT_EXTRAS.bright, LIGHT_EXTRAS.selection, TINT_DONE_LIGHT)
        );
        assert_eq!(
            RUNNING.each_ref().map(|a| a.load(Relaxed)),
            TOKENS.map(|n| LIGHT.get(n).expect("token"))
        );
        install(&DARK, "dark", false, false);
        assert_eq!(
            (text(), panel(), line(), ground()),
            (TEXT, PANEL, LINE, GROUND)
        );
        assert_eq!(
            (bright(), selection(), blend_half(), tint_error()),
            (BRIGHT, SELECTION, BLEND_HALF, TINT_ERROR)
        );
        assert_eq!(
            RUNNING.each_ref().map(|a| a.load(Relaxed)),
            TOKENS.map(|n| DARK.get(n).expect("token"))
        );
        // light tokens with a custom name keep the dark extras
        install(&LIGHT, "dark", false, false);
        assert_eq!((text(), bright()), (LIGHT.text, BRIGHT));
        install(&DARK, "dark", false, false);
    }

    #[test]
    #[ignore = "a measurement"]
    fn cost_of_an_accessor() {
        let _one = INSTALLING.lock().unwrap_or_else(|e| e.into_inner());
        let n = 100_000_000u32;
        for _ in 0..2 {
            let t = std::time::Instant::now();
            let mut sum = 0u32;
            for _ in 0..n {
                sum = sum.wrapping_add(std::hint::black_box(text()));
            }
            let a = t.elapsed();
            let t = std::time::Instant::now();
            let mut sum2 = 0u32;
            for _ in 0..n {
                sum2 = sum2.wrapping_add(std::hint::black_box(TEXT));
            }
            eprintln!(
                "accessor {:.3} ns, const {:.3} ns ({sum} {sum2})",
                a.as_secs_f64() * 1e9 / f64::from(n),
                t.elapsed().as_secs_f64() * 1e9 / f64::from(n)
            );
        }
    }

    /// Every state's ink stays readable on every ground it is drawn on (4.5:1, WCAG AA for text): the selected row is the darkest test.
    /// Each blend step is that share of UI over ACTIVE, channel by channel, rounded.
    #[test]
    fn the_blend_goes_from_ui_to_active() {
        let mix = |t: f64| {
            let ch = |s: u32| {
                let (u, a) = (f64::from((UI >> s) & 0xff), f64::from((ACTIVE >> s) & 0xff));
                ((u * t + a * (1.0 - t)).round() as u32) << s
            };
            ch(16) | ch(8) | ch(0)
        };
        assert_eq!(
            [BLEND_MOST, BLEND_HALF, BLEND_LEAST],
            [mix(0.75), mix(0.5), mix(0.25)]
        );
    }

    /// The groups whose colour is a state's: a tab of theirs filled with it would read as that state.
    fn state_coloured(t: &Theme) -> Vec<(&'static str, &'static str)> {
        let groups = TOKENS.iter().filter(|n| n.starts_with("group_"));
        groups
            .flat_map(|&g| ["asks", "error", "done", "working"].map(|s| (g, s)))
            .filter(|&(g, s)| t.get(g) == t.get(s))
            .collect()
    }

    #[test]
    fn no_group_has_a_states_colour() {
        assert_eq!(state_coloured(&DARK), []);
        assert_eq!(state_coloured(&LIGHT), []);
        let mut t = DARK;
        t.group_5 = t.done;
        assert_eq!(state_coloured(&t), [("group_5", "done")]);
    }

    /// The tints are checked too: a dim that reads on the bar and on no group's ground, and a group too dark for a filled tab.
    #[test]
    fn a_tint_and_a_fill_under_the_floor_are_told() {
        let mut t = DARK;
        t.dim = 0x838c9c;
        assert!(
            contrast(t.dim, t.status) >= FLOOR,
            "the control: it reads on the bar"
        );
        let low = t.low();
        assert!(
            low.iter().any(|l| (l.0, l.1) == ("dim", "tint_4")),
            "{low:?}"
        );
        assert_eq!(token_of("tint_4"), "group_4");
        assert_eq!(token_of("status"), "status");
        let mut t = DARK;
        t.group_2 = 0x555a66;
        let low = t.low();
        assert!(
            low.iter().any(|l| (l.0, l.1) == ("group_2", "ground")),
            "{low:?}"
        );
    }

    /// A pill on a group's tinted line is `ground`: at 1.25:1 from every tint, or it is no pill where there is no picture.
    #[test]
    fn a_pill_stands_out_on_every_tint() {
        for theme in [DARK, LIGHT] {
            for n in 1..=8 {
                let tint = theme.colour(&format!("tint_{n}")).expect("tint");
                let sep = contrast(theme.ground, tint);
                assert!(sep >= 1.25, "tint_{n} of {:06x}: {sep}", theme.status);
                assert!(contrast(theme.text, tint) >= FLOOR, "tint_{n}");
                assert!(contrast(theme.text, theme.ground) >= FLOOR);
            }
        }
        let mut t = DARK;
        t.ground = t.colour("tint_1").expect("tint");
        let low = t.low();
        assert!(
            low.iter().any(|l| (l.0, l.1) == ("ground", "tint_1")),
            "{low:?}"
        );
    }

    /// A tinted pill or chip keeps its name readable (WCAG AA, 4.5).
    #[test]
    fn text_can_be_read_on_a_tint() {
        for tint in [TINT_DONE, TINT_ASKS, TINT_ERROR] {
            assert!(
                contrast(TEXT, tint) >= 4.5,
                "{tint:06x}: {}",
                contrast(TEXT, tint)
            );
        }
        // board 39's light text
        let light_text = 0x262b35;
        for tint in [TINT_DONE_LIGHT, TINT_ASKS_LIGHT, TINT_ERROR_LIGHT] {
            assert!(contrast(light_text, tint) >= 4.5, "{tint:06x}");
        }
    }

    #[test]
    fn the_marks_can_be_read_where_they_are_drawn() {
        for (name, ink) in [
            ("asks", ASKS),
            ("error", ERROR),
            ("done", DONE),
            ("working", WORKING),
            ("text", TEXT),
            ("dim", DIM),
            ("host", HOST),
        ] {
            for (ground, g) in [
                ("panel", PANEL),
                ("selected", SELECTED),
                ("status", STATUS),
                ("pill", PILL),
            ] {
                let c = contrast(ink, g);
                assert!(c >= 4.5, "{name} on {ground}: {c:.2}");
            }
        }
        assert!(
            contrast(HOST, HOST_TAG) >= 4.5,
            "host on its tag: {:.2}",
            contrast(HOST, HOST_TAG)
        );
    }

    #[test]
    fn the_contrast_is_the_one_of_the_standard() {
        assert!((contrast(0xffffff, 0x000000) - 21.0).abs() < 1e-9);
        assert!((contrast(0x777777, 0xffffff) - 4.48).abs() < 0.01);
    }

    #[test]
    fn the_presets_have_no_low_pair() {
        assert_eq!(DARK.low(), []);
        assert_eq!(LIGHT.low(), []);
    }

    #[test]
    fn dark_is_the_constants_and_a_known_pair_has_its_ratio() {
        assert_eq!(
            (DARK.ground, DARK.host_chip, DARK.line),
            (GROUND, HOST_CHIP, LINE)
        );
        let r = contrast(DARK.text, DARK.status);
        assert!((10.6..10.7).contains(&r), "{r}");
        assert!((contrast(0x6b7487, DARK.status) - 3.48).abs() < 0.01);
    }

    #[test]
    fn a_token_by_name() {
        assert_eq!(TOKENS.len(), 28);
        let mut t = DARK;
        for (i, name) in TOKENS.iter().enumerate() {
            assert!(t.get(name).is_some(), "{name}");
            assert!(t.set(name, 0x010203 + i as u32), "{name}");
            assert_eq!(t.get(name), Some(0x010203 + i as u32));
        }
        assert_eq!(t.get("nope"), None);
        assert!(!t.set("nope", 0));
        assert!(INKS.iter().chain(&GROUNDS).all(|n| TOKENS.contains(n)));
    }

    #[test]
    fn a_low_ink_is_named_with_its_ground_and_ratio() {
        let mut t = DARK;
        assert!(t.set("dim", 0x6b7487));
        let low = t.low();
        // six grounds, and the eight groups' tints
        assert_eq!(low.len(), 14, "{low:?}");
        assert_eq!(low[3].1, "selected");
        assert_eq!((low[4].1, low[5].1), ("preview", "ground"));
        assert!((low[3].2 - 2.74).abs() < 0.01, "{low:?}");
        let (ink, ground, r) = low[0];
        assert_eq!((ink, ground), ("dim", "status"));
        assert!(r < FLOOR && r > 2.0, "{r}");
        assert!(low.iter().all(|(i, _, _)| *i == "dim"));
        // host on its tag is held too
        let mut t = DARK;
        t.set("host_tag", 0x7fd4d9);
        assert!(
            t.low()
                .iter()
                .any(|(i, g, _)| (*i, *g) == ("host", "host_tag"))
        );
    }

    /// 4.49 is not "4.5, under 4.5": the shown ratio is cut, never rounded up (audit D6c-1).
    #[test]
    fn a_ratio_under_the_floor_is_shown_under_it() {
        let mut t = DARK;
        t.set("error", 0xf07178);
        let low = t.low();
        // this error, and no other ink; `selected` first
        assert!(low.iter().all(|l| l.0 == "error"), "{low:?}");
        assert_eq!((low[0].0, low[0].1), ("error", "selected"));
        assert!(low[0].2 < FLOOR);
        assert!(shown(low[0].2) < FLOOR, "{}", shown(low[0].2));
        assert_eq!(format!("{:.1}", shown(low[0].2)), "4.4");
        assert_eq!(format!("{:.1}", shown(2.74)), "2.7");
        assert_eq!(format!("{:.1}", shown(10.0)), "10.0");
    }

    /// Every settable ground has its inks checked, and `line` (a rule) is not one.
    #[test]
    fn every_ground_has_its_inks_checked() {
        let pairs =
            |t: &Theme| -> Vec<(&str, &str)> { t.low().iter().map(|(i, g, _)| (*i, *g)).collect() };
        for (ground, inks) in [
            ("title", &["text", "ui"][..]),
            ("counts", &["asks", "error", "done", "working"]),
            ("host_chip", &["host"]),
            ("preview", &["text", "dim"]),
            ("ground", &["text", "dim"]),
            ("host_tag", &["host"]),
        ] {
            let mut t = DARK;
            for ink in inks {
                let mut one = DARK;
                one.set(ground, one.get(ink).expect("ink"));
                assert!(
                    pairs(&one).contains(&(*ink, ground)),
                    "{ink} on {ground}: {:?}",
                    one.low()
                );
                t.set(ground, t.get(ink).expect("ink"));
            }
        }
        let mut t = DARK;
        t.set("line", TEXT);
        t.set("title", t.text);
        assert!(pairs(&t).contains(&("text", "title")));
        let mut t = LIGHT;
        t.set("line", 0x000000);
        assert_eq!(t.low(), []);
    }

    #[test]
    fn the_glyph_table_maps_when_ascii_is_installed() {
        let _one = INSTALLING.lock().unwrap_or_else(|e| e.into_inner());
        let all = ["✗", "✓", "⧗", "◐", "◷", "◆", "│", "├", "└", "▾", "⚠"];
        install(&DARK, "dark", false, false);
        assert!(all.iter().all(|g| glyph(g) == *g));
        assert!(
            ["⏎", "↑↓", "←→", "↑", "↓", "←", "→"]
                .iter()
                .all(|g| glyph(g) == *g)
        );
        install(&DARK, "dark", true, true);
        assert!(no_color());
        assert_eq!(
            all.map(glyph),
            ["x", "+", "*", "~", "z", ">", "|", "|-", "`-", "v", "!"]
        );
        assert_eq!(glyph("●"), "●");
        assert_eq!(
            ["⏎", "↑↓", "←→", "↑", "↓", "←", "→", "␣"].map(glyph),
            [
                "Enter",
                "Up/Dn",
                "Left/Right",
                "Up",
                "Down",
                "Left",
                "Right",
                "Space"
            ]
        );
        assert_eq!(ascii_text("✓ ok ⚠ no"), "+ ok ! no");
        assert_eq!(glyph_char('✗'), 'x');
        assert_eq!(
            keys_text("↑↓ row ←→ go ⏎ ok ← back → file ↓"),
            "Up/Dn row Left/Right go Enter ok Left back → file Down"
        );
        assert!(matches!(keys_text("plain"), std::borrow::Cow::Borrowed(_)));
        install(&DARK, "dark", false, false);
        assert!(!no_color() && glyph_char('✗') == '✗');
    }
}
