//! The keys of the panel: which there are, what they do, and the two sets to start from. And the five keys of tmux's prefix table.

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
    /// The rows by project (the folder's name, over every machine) or by machine.
    ByProject,
    Seen,
    Snooze,
    Help,
    Close,
    /// Board 29: the selected row's menu; its items below, each a key on the list too (letter table).
    Menu,
    View,
    Peek,
    /// Send a file…: the popup that sends a file to the pane's machine and pastes its path into its prompt (letter table: S is send to…).
    SendFile,
    Move,
    Fork,
    Continue,
    Rename,
    Export,
    CopyId,
    Host,
    Wake,
    CloseView,
    /// Board 47: the notifications that were missed, in place of the queue.
    Missed,
    /// Continue here's list: the sessions the service saw end, in place of the queue.
    Ended,
    /// Board 46: a new session, on the selected row's host and in its folder.
    New,
    /// Item 14 (decided 2026-12-22): the last snooze, seen or rename done from the panel, for 30 s.
    Undo,
    /// The group of the selected row folds or unfolds, in the panel and on the bar (this desktop's look of it).
    Fold,
    /// The row under the cursor into the selection or out of it (a folder's row: all its rows); the row menu then acts on the selection.
    Choose,
    /// Every row from the last one chosen to the cursor into the selection.
    ChooseRange,
    /// Every row of the cursor's section into the selection, or out of it where all are in.
    ChooseAll,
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
    (Do::ByProject, "by_project", &["p"], &[]),
    (Do::Seen, "seen", &["x"], &[]),
    (Do::Snooze, "snooze", &["z"], &[]),
    (Do::Help, "help", &["?"], &[]),
    (Do::Close, "close", &["q", "Esc"], &[]),
    (Do::Menu, "menu", &["."], &[]),
    (Do::View, "view", &["v"], &[]),
    (Do::Peek, "peek", &["Space"], &[]),
    (Do::SendFile, "send_file", &["S"], &[]),
    (Do::Move, "move", &["m"], &[]),
    (Do::Fork, "fork", &["f"], &[]),
    (Do::Continue, "continue", &["c"], &[]),
    (Do::Rename, "rename", &["r"], &[]),
    (Do::Export, "export", &["e"], &[]),
    (Do::CopyId, "copy_id", &["Y"], &[]),
    (Do::Host, "host", &["@"], &[]),
    (Do::Wake, "wake", &["w"], &[]),
    (Do::CloseView, "close_view", &["X"], &[]),
    (Do::Missed, "missed", &["N"], &[]),
    (Do::Ended, "ended", &["E"], &[]),
    (Do::New, "new", &["n"], &[]),
    (Do::Undo, "undo", &["u"], &[]),
    (Do::Fold, "fold", &["o"], &[]),
    (Do::Choose, "choose", &["a"], &[]),
    (Do::ChooseRange, "choose_range", &["A"], &[]),
    (Do::ChooseAll, "choose_all", &["C-a"], &[]),
];

pub const PRESETS: &[&str] = &["default", "vim"];

/// What the configuration calls it.
pub fn name(d: Do) -> &'static str {
    ALL.iter().find(|e| e.0 == d).map_or("", |e| e.1)
}

/// The keys a `panel.keys.*` text says: a bare word is one key, `["a", "b"]` a list.
pub fn key_list(text: &str) -> Vec<String> {
    let t = text.trim();
    let Some(inner) = t.strip_prefix('[') else {
        return if t.is_empty() {
            Vec::new()
        } else {
            vec![t.to_owned()]
        };
    };
    let inner = inner.strip_suffix(']').unwrap_or(inner);
    let (mut out, mut cur) = (Vec::new(), String::new());
    let (mut quoted, mut escaped) = (false, false);
    for c in inner.chars() {
        if !quoted {
            quoted = c == '"';
        } else if escaped {
            cur.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = false;
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out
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
    pub fn set(&mut self, name: &str, keys: Vec<String>) {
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

    /// Board 38's check while a key is captured for `name`: whether it can be one, and whose it would take.
    pub fn claim(&self, name: &str, key: &str) -> Claim {
        if let Some(why) = unfit(key) {
            return Claim::Unfit(why);
        }
        match self.find(key) {
            None => Claim::Free,
            Some(d) if self::name(d) == name => Claim::Already,
            Some(d) => Claim::Takes(self::name(d)),
        }
    }

    /// The panel's actions with no key at all, the preset's keys taken by others having left them none.
    pub fn keyless(&self) -> impl Iterator<Item = &'static str> {
        self.all().filter(|(_, k)| k.is_empty()).map(|(n, _)| n)
    }

    /// Board 38's keys check (`daneel keys check`, doctor, the popup's K), against the preset it started from: each line ok or not and what
    /// it says. Two actions on one key cannot be here: the configuration refuses that when it loads.
    pub fn check(&self, preset: &str, prefix: &PrefixKeys) -> Vec<(bool, String)> {
        let mut out = vec![(true, "no key on two actions".to_owned())];
        let keyless: Vec<&str> = self.keyless().chain(prefix.keyless()).collect();
        out.push(match keyless.as_slice() {
            [] => (true, "every action has a key".to_owned()),
            k => (false, format!("no key: {}", k.join(", "))),
        });
        let mut moved = Vec::new();
        if let Some(p) = Keymap::preset(preset) {
            for (name, keys) in self.all() {
                for k in keys {
                    let table = if NAMED.contains(&k.as_str()) {
                        "key"
                    } else {
                        "letter"
                    };
                    let whose = p
                        .find(k)
                        .map(self::name)
                        .or_else(|| ELSEWHERE.iter().find(|(l, _)| l == k).map(|(_, w)| *w))
                        .filter(|w| *w != name);
                    if let Some(w) = whose {
                        moved.push(format!("{k} is {w}'s in the {table} table, {name}'s here"));
                    }
                }
            }
        }
        out.push(if moved.is_empty() {
            (
                true,
                "letter table: every letter means one thing".to_owned(),
            )
        } else {
            (false, moved.join("; "))
        });
        out.push((
            true,
            "C-i C-m C-h are refused: a terminal sends Tab, Enter, Backspace for them".to_owned(),
        ));
        out
    }

    /// Everything there is to do, with its name and its keys.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, &[String])> {
        self.0
            .iter()
            .zip(ALL)
            .map(|((_, keys), e)| (e.1, keys.as_slice()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// It cannot be a key, and why.
    Unfit(&'static str),
    /// It is this one's already.
    Already,
    /// Another's, which loses it.
    Takes(&'static str),
    Free,
}

/// Letters of the table that mean something on other surfaces, not the panel's own: a panel key on one of them would mean two things.
const ELSEWHERE: &[(&str, &str)] = &[("s", "swap")];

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

/// `keys.prefix.*`: each action that has a key in tmux's prefix table, and the key it has when nothing is set.
pub const PREFIX: [(&str, &str); 5] = [
    ("panel", "g"),
    ("next", "a"),
    ("back", "b"),
    ("tab_menu", "u"),
    ("palette", "v"),
];

/// The names a prefix key may be, each with tmux's word for it. Measured with 3.8a: `list-keys` prints each tmux word as it is here, with any
/// of `C-`, `M-`, `S-` before it in that order (tests/config.rs, `prefix_key_words_are_the_ones_tmux_lists`). Whoever reads `list-keys` back asks
/// with `tmux -u`: with no LANG or LC_* a key outside ASCII is printed as `_`.
const PREFIX_NAMES: &[(&str, &str)] = &[
    ("Enter", "Enter"),
    ("Tab", "Tab"),
    ("BackTab", "BTab"),
    ("Backspace", "BSpace"),
    ("Esc", "Escape"),
    ("Up", "Up"),
    ("Down", "Down"),
    ("Left", "Left"),
    ("Right", "Right"),
    ("Home", "Home"),
    ("End", "End"),
    ("PageUp", "PPage"),
    ("PageDown", "NPage"),
    ("Space", "Space"),
    ("Insert", "IC"),
    ("Delete", "DC"),
    ("F1", "F1"),
    ("F2", "F2"),
    ("F3", "F3"),
    ("F4", "F4"),
    ("F5", "F5"),
    ("F6", "F6"),
    ("F7", "F7"),
    ("F8", "F8"),
    ("F9", "F9"),
    ("F10", "F10"),
    ("F11", "F11"),
    ("F12", "F12"),
];

/// The signs that are a prefix key. With the others out, a key can stand in every tmux format, file and sh script as it is.
const PREFIX_SIGNS: &str = "!&()*+-./:<=>?@[]_|";
const REFUSED_SIGNS: &str = "#%$;,{}\"'\\~^`";

const NOT_A_PREFIX_KEY: &str = "not a key: a letter, a digit or one of ! & ( ) * + - . / : < = > ? @ [ ] _ |, or Enter, Tab, BackTab, Backspace, Esc, Up, Down, Left, Right, Home, End, PageUp, PageDown, Space, Insert, Delete or F1 to F12, with C- or M- before either and S- before a name; none for no key";

/// A `keys.prefix.*` word as tmux writes the key (`bind-key` takes it, `list-keys` prints it), or why it cannot be one. The list is Daneel's
/// own and closed: tmux takes far more (`User0`, mouse events, `0x41`, which it lists as `A`). `none` is the caller's.
pub fn tmux_key(key: &str) -> Result<String, &'static str> {
    let (mut ctrl, mut meta, mut shift) = (false, false, false);
    let mut base = key;
    // `C--` is Ctrl and `-`: a modifier is one only with something after it.
    while let [m, b'-', _, ..] = base.as_bytes() {
        let flag = match m {
            b'C' => &mut ctrl,
            b'M' => &mut meta,
            b'S' => &mut shift,
            _ => break,
        };
        if std::mem::replace(flag, true) {
            return Err(NOT_A_PREFIX_KEY);
        }
        base = &base[2..];
    }
    let word = match PREFIX_NAMES.iter().find(|(w, _)| *w == base) {
        Some((_, t)) => t,
        None => {
            let mut chars = base.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return Err(NOT_A_PREFIX_KEY);
            };
            if REFUSED_SIGNS.contains(c) {
                return Err("tmux gives this sign a meaning of its own; take another key");
            }
            if shift || !(c.is_alphabetic() || c.is_ascii_digit() || PREFIX_SIGNS.contains(c)) {
                return Err(NOT_A_PREFIX_KEY);
            }
            // In either case and with Alt: a terminal sends the same byte, after Esc for Alt. tmux 3.8a folds none of them (measured: `C-h`,
            // `C-H`, `C-M-h`, `C-M-H`, likewise i, m and `[`, are each listed as written, each a binding of its own beside `BSpace`, `Tab`,
            // `Enter` and `Escape`), so such a binding would be one that no such key press reaches.
            if ctrl {
                match c.to_ascii_lowercase() {
                    'h' | 'i' | 'm' => return Err(SENT_AS_ANOTHER),
                    '[' => return Err("a terminal sends that as Esc"),
                    _ => {}
                }
            }
            base
        }
    };
    let mut out = String::with_capacity(6 + word.len());
    for (on, m) in [(ctrl, "C-"), (meta, "M-"), (shift, "S-")] {
        if on {
            out.push_str(m);
        }
    }
    out.push_str(word);
    Ok(out)
}

/// Whether `key` (as tmux writes it) can be Peek's stop key, by the agent's own rule (agent/daneel-agent `view`): at most 16 of
/// `A-Za-z0-9^[]\-`, not a leading `-`, not Any, a mouse key, Escape (Esc must reach the agent) or a name ending in `[` (Escape by another
/// name), nor a code; in any case, as tmux reads key names. The client checks it before ssh, so an agent that would refuse it is never asked.
pub fn peek_stop_key(key: &str) -> Result<(), &'static str> {
    let ok_char =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'^' | b'[' | b']' | b'\\' | b'-');
    if key.is_empty() || key.len() > 16 || key.starts_with('-') || !key.bytes().all(ok_char) {
        return Err(
            "Peek's stop key is one key name of letters, digits, ^ [ ] \\ and -, at most 16, not starting with -",
        );
    }
    let lower = key.to_ascii_lowercase();
    if lower == "any"
        || lower.starts_with("0x")
        || ["mouse", "wheel", "drag"].iter().any(|w| lower.contains(w))
    {
        return Err("Peek's stop key has to be a key you press");
    }
    if lower == "escape" || lower.ends_with('[') {
        return Err("Esc has to reach the agent: take another key to stop typing");
    }
    Ok(())
}

/// The five prefix keys as tmux writes them, in `PREFIX`'s order; `None`: Daneel binds nothing for that action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefixKeys([Option<String>; 5]);

/// Not in the configuration's hash, as the panel's keys are not: the service never reads them.
impl Hash for PrefixKeys {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl PrefixKeys {
    /// What each action was given, in `PREFIX`'s order (`Some(None)`: none), over the defaults. A default that another action was given is
    /// taken from its own, which then has no key. Two actions given one key are the caller's to refuse.
    pub fn new(given: [Option<Option<String>>; 5]) -> Self {
        let keys = std::array::from_fn(|i| match &given[i] {
            Some(k) => k.clone(),
            None => {
                let d = PREFIX[i].1;
                let taken = given.iter().flatten().any(|k| k.as_deref() == Some(d));
                (!taken).then(|| d.to_owned())
            }
        });
        PrefixKeys(keys)
    }

    /// Each action's name and its key, as tmux writes it.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, Option<&str>)> {
        PREFIX.iter().zip(&self.0).map(|(p, k)| (p.0, k.as_deref()))
    }

    pub fn keyless(&self) -> impl Iterator<Item = &'static str> {
        self.all().filter(|(_, k)| k.is_none()).map(|(n, _)| n)
    }
}

const SENT_AS_ANOTHER: &str = "a terminal sends that as Backspace, Tab or Enter";

/// `None`: fit to be a key. Otherwise why not.
pub(crate) fn unfit(key: &str) -> Option<&'static str> {
    if NAMED.contains(&key) {
        return None;
    }
    match key {
        "C-c" => return Some("C-c always closes the panel"),
        "C-h" | "C-i" | "C-m" => return Some(SENT_AS_ANOTHER),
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

    /// The agent's rule, word for word: what it refuses is refused here first; what a prefix usually is passes.
    #[test]
    fn peek_stop_key_takes_what_the_agent_takes() {
        for k in ["C-b", "C-a", "C-]", "C-Space", "M-a", "F12", "C-\\"] {
            assert_eq!(peek_stop_key(k), Ok(()), "{k}");
        }
        for k in [
            "",
            "C-b;kill-server",
            "-x",
            "`",
            "C-b C-c",
            "Any",
            "any",
            "MouseDown1Pane",
            "wheeluppane",
            "Escape",
            "ESCAPE",
            "C-[",
            "^[",
            "C-M-[",
            "0x1b",
            "C-bbbbbbbbbbbbbbbb",
        ] {
            assert!(peek_stop_key(k).is_err(), "{k:?} passed");
        }
    }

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
                ("S", Do::SendFile),
                ("m", Do::Move),
                ("f", Do::Fork),
                ("c", Do::Continue),
                ("r", Do::Rename),
                ("e", Do::Export),
                ("Y", Do::CopyId),
                ("@", Do::Host),
                ("w", Do::Wake),
                ("X", Do::CloseView),
                ("N", Do::Missed),
                ("E", Do::Ended),
                ("n", Do::New),
                ("u", Do::Undo),
                ("o", Do::Fold),
                ("a", Do::Choose),
                ("A", Do::ChooseRange),
                ("C-a", Do::ChooseAll),
            ] {
                assert_eq!(k.find(key), Some(d), "{preset} {key}");
            }
        }
        assert_eq!(unfit("!"), None);
    }

    /// Board 38: a key captured for one action is unfit, its own, free, or another's that it takes; taking the only key leaves that one none.
    #[test]
    fn a_captured_key_says_what_it_does() {
        let mut k = Keymap::preset("default").expect("default");
        assert_eq!(
            k.claim("open", "C-c"),
            Claim::Unfit("C-c always closes the panel")
        );
        assert_eq!(k.claim("open", "Enter"), Claim::Already);
        assert_eq!(k.claim("open", "O"), Claim::Free);
        assert_eq!(k.claim("open", "x"), Claim::Takes("seen"));
        assert_eq!(k.keyless().count(), 0);
        k.set("open", vec!["x".into()]);
        assert_eq!(k.keyless().collect::<Vec<_>>(), ["seen"]);
        assert_eq!(k.claim("seen", "x"), Claim::Takes("open"));
    }

    /// Board 38's keys check: green on a preset; an own key on another's letter and an action left with none say so.
    #[test]
    fn the_keys_check_says_what_moved() {
        let k = Keymap::preset("vim").expect("vim");
        assert!(
            k.check("vim", &PrefixKeys::new(Default::default()))
                .iter()
                .all(|(ok, _)| *ok),
            "{:?}",
            k.check("vim", &PrefixKeys::new(Default::default()))
        );
        let mut k = Keymap::preset("default").expect("default");
        k.set("open", vec!["x".into()]);
        let bad: Vec<String> = k
            .check("default", &PrefixKeys::new(Default::default()))
            .into_iter()
            .filter(|(ok, _)| !ok)
            .map(|(_, t)| t)
            .collect();
        assert_eq!(
            bad,
            [
                "no key: seen",
                "x is seen's in the letter table, open's here"
            ]
        );
        // audit D6b2 5: a named key says key; s is swap's on other surfaces
        let mut k = Keymap::preset("default").expect("default");
        k.set("open", vec!["Tab".into(), "s".into()]);
        let bad: Vec<String> = k
            .check("default", &PrefixKeys::new(Default::default()))
            .into_iter()
            .filter(|(ok, _)| !ok)
            .map(|(_, t)| t)
            .collect();
        assert_eq!(
            bad,
            [
                "Tab is next_group's in the key table, open's here; s is swap's in the letter table, open's here"
            ]
        );
    }
}
