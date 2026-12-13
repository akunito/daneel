//! The keys of the panel: which there are, what they do, and the two sets to start from.

use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Open,
    Down,
    Up,
    PageDown,
    PageUp,
    First,
    Last,
    NextGroup,
    PrevGroup,
    Filter,
    State,
    Seen,
    Snooze,
    Help,
    Close,
    /// Board 29: the selected row's menu; its items below, each a key on the list too (letter table).
    Menu,
    View,
    Peek,
    Move,
    Fork,
    Continue,
    Rename,
    Export,
    CopyId,
    Host,
    Wake,
    CloseView,
}

/// What it does, its name under `panel.keys` (and, after `panel.`, in the action registry), its keys, and the ones it has besides in `vim`.
type Entry = (
    Do,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

/// In the order of the help.
const ALL: &[Entry] = &[
    (Do::Open, "open", &["Enter"], &[]),
    (Do::Down, "down", &["Down"], &["j"]),
    (Do::Up, "up", &["Up"], &["k"]),
    (Do::PageDown, "page_down", &["PageDown"], &["C-d"]),
    (Do::PageUp, "page_up", &["PageUp"], &["C-u"]),
    (Do::First, "first", &["Home"], &["g"]),
    (Do::Last, "last", &["End"], &["G"]),
    (Do::NextGroup, "next_group", &["Tab", "Right"], &["l"]),
    (Do::PrevGroup, "prev_group", &["BackTab", "Left"], &["h"]),
    (Do::Filter, "filter", &["/"], &[]),
    (Do::State, "state", &["!"], &[]),
    (Do::Seen, "seen", &["x"], &[]),
    (Do::Snooze, "snooze", &["z"], &[]),
    (Do::Help, "help", &["?"], &[]),
    (Do::Close, "close", &["q", "Esc"], &[]),
    (Do::Menu, "menu", &["."], &[]),
    (Do::View, "view", &["v"], &[]),
    (Do::Peek, "peek", &["Space"], &[]),
    (Do::Move, "move", &["m"], &[]),
    (Do::Fork, "fork", &["f"], &[]),
    (Do::Continue, "continue", &["c"], &[]),
    (Do::Rename, "rename", &["r"], &[]),
    (Do::Export, "export", &["e"], &[]),
    (Do::CopyId, "copy_id", &["Y"], &[]),
    (Do::Host, "host", &["@"], &[]),
    (Do::Wake, "wake", &["w"], &[]),
    (Do::CloseView, "close_view", &["X"], &[]),
];

pub const PRESETS: &[&str] = &["default", "vim"];

/// What the configuration calls it.
pub fn name(d: Do) -> &'static str {
    ALL.iter().find(|e| e.0 == d).map_or("", |e| e.1)
}

/// The names of everything that has a key.
pub fn names() -> impl Iterator<Item = &'static str> {
    ALL.iter().map(|e| e.1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap(Vec<(Do, Vec<String>)>);

/// panel.preset's name, for the help's title. Not in the hash either, as the keys are not: other keys are not another configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset(pub &'static str);

impl Hash for Preset {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// Nothing about it: what the service knows does not depend on the keys, and what it is asked with is a hash of the configuration.
impl Hash for Keymap {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl Keymap {
    pub fn preset(name: &str) -> Option<Self> {
        let vim = name == "vim";
        PRESETS.contains(&name).then(|| {
            let keys = |e: &Entry| {
                let more = if vim { e.3 } else { &[] };
                e.2.iter().chain(more).map(|k| (*k).to_owned()).collect()
            };
            Keymap(ALL.iter().map(|e| (e.0, keys(e))).collect())
        })
    }

    /// The keys of one thing instead of those it has, and of whatever else had them. A preset that gets a new key one day must not spoil a configuration.
    pub(crate) fn set(&mut self, name: &str, keys: Vec<String>) {
        for (_, had) in &mut self.0 {
            had.retain(|k| !keys.contains(k));
        }
        if let Some(i) = ALL.iter().position(|e| e.1 == name) {
            self.0[i].1 = keys;
        }
    }

    pub fn find(&self, key: &str) -> Option<Do> {
        self.0
            .iter()
            .find(|(_, keys)| keys.iter().any(|k| k == key))
            .map(|(d, _)| *d)
    }

    /// Everything there is to do, with its name and its keys.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, &[String])> {
        self.0
            .iter()
            .zip(ALL)
            .map(|((_, keys), e)| (e.1, keys.as_slice()))
    }
}

/// Keys by name; the others are one character, or `C-` and a letter.
const NAMED: &[&str] = &[
    "Enter",
    "Tab",
    "BackTab",
    "Backspace",
    "Esc",
    "Up",
    "Down",
    "Left",
    "Right",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Space",
];

/// `None`: fit to be a key. Otherwise why not.
pub(crate) fn unfit(key: &str) -> Option<&'static str> {
    if NAMED.contains(&key) {
        return None;
    }
    match key {
        "C-c" => return Some("C-c always closes the panel"),
        "C-h" | "C-i" | "C-m" => return Some("a terminal sends that as Backspace, Tab or Enter"),
        _ => {}
    }
    let mut c = key.strip_prefix("C-").unwrap_or(key).chars();
    let ok = match (c.next(), c.next()) {
        (Some(c), None) if key.len() > c.len_utf8() => c.is_ascii_lowercase(),
        (Some(c), None) => !c.is_control() && !c.is_whitespace(),
        _ => false,
    };
    (!ok).then_some("not a key: one character, C- and a lower-case letter, or Enter, Tab, BackTab, Backspace, Esc, Up, Down, Left, Right, Home, End, PageUp, PageDown or Space")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The letter table: one meaning per key on every surface. `!` is the state filter everywhere (`s` is swap).
    #[test]
    fn the_keys_are_the_letter_tables() {
        for preset in PRESETS {
            let k = Keymap::preset(preset).expect("a preset");
            assert_eq!(k.find("!"), Some(Do::State), "{preset}");
            assert_eq!(k.find("s"), None, "{preset}: s is swap");
            assert_eq!(k.find("x"), Some(Do::Seen), "{preset}");
            assert_eq!(k.find("z"), Some(Do::Snooze), "{preset}");
            assert_eq!(k.find("?"), Some(Do::Help), "{preset}");
            for (key, d) in [
                (".", Do::Menu),
                ("v", Do::View),
                ("Space", Do::Peek),
                ("m", Do::Move),
                ("f", Do::Fork),
                ("c", Do::Continue),
                ("r", Do::Rename),
                ("e", Do::Export),
                ("Y", Do::CopyId),
                ("@", Do::Host),
                ("w", Do::Wake),
                ("X", Do::CloseView),
            ] {
                assert_eq!(k.find(key), Some(d), "{preset} {key}");
            }
        }
        assert_eq!(unfit("!"), None);
    }
}
