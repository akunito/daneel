//! The words Daneel draws. Daneel is English only since 2026-12-23 (the owner's decision): a new text is its English alone,
//! `ID = "English";`, and nothing reviews or tests a translation. The Spanish and Polish drafts made before stay in the tables, dormant:
//! a configuration with ui.lang "es" or "pl" still parses and draws them (and English where a text has none), and nothing offers them.
//! The day it is taken up again, key words stay English (dashboard, working, kill, close…). One process draws in one language: `set` once
//! at start, `T::get` after. What a program prints on stdout or stderr stays English (it is read by scripts and agents), and so do keys,
//! ids, codes and logs.
//!
//! The surfaces' own docs name the glossary and the review lists their drafts were written by: both are in git before 2026-12-23. The
//! marks `same`, `cut_ok` and `cut_with_line` are kept for that day; `cut_ok` is still read by daneel-client's texts.rs.
//!
//! A text is a static `T`; `texts!` makes them and the surface's list that the tests walk (no empty text, the same slots in each
//! language). Slots are `{0}`, `{1}`: word order differs between languages, so a text is never cut in pieces and glued.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

pub mod actions;
pub mod client;
pub mod common;
pub mod errors;
pub mod help;
pub mod keys;
pub mod menus;
pub mod newsession;
pub mod notify;
pub mod own;
pub mod palette;
pub mod panel;
pub mod panelview;
pub mod rowmenu;
pub mod send;
pub mod sendfile;
pub mod settings;
pub mod setup;
pub mod tmux;

/// Every surface, for the tests.
pub static SURFACES: &[&Surface] = &[
    &rowmenu::ROWMENU,
    &send::SEND,
    &sendfile::SENDFILE,
    &help::HELP,
    &palette::PALETTE,
    &common::COMMON,
    &errors::ERRORS,
    &errors::SAYS,
    &errors::LINES,
    &errors::CHIPS,
    &keys::KEYS,
    &settings::SETTINGS,
    &actions::SUMMARIES,
    &client::CLIENT,
    &menus::MENUS,
    &notify::NOTIFY,
    &own::OWN,
    &setup::SETUP,
    &newsession::NEW_SESSION,
    &tmux::TMUX,
    &panel::MESSAGES,
    &panelview::WORDS,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Es,
    Pl,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::En, Lang::Es, Lang::Pl];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
            Lang::Pl => "pl",
        }
    }

    pub fn parse(s: &str) -> Option<Lang> {
        match s {
            "en" => Some(Lang::En),
            "es" => Some(Lang::Es),
            "pl" => Some(Lang::Pl),
            _ => None,
        }
    }
}

/// `ui.lang`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    Auto,
    Is(Lang),
}

impl Choice {
    pub fn parse(s: &str) -> Option<Choice> {
        if s == "auto" {
            return Some(Choice::Auto);
        }
        Lang::parse(s).map(Choice::Is)
    }

    pub fn word(self) -> &'static str {
        match self {
            Choice::Auto => "auto",
            Choice::Is(l) => l.code(),
        }
    }
}

static NOW: AtomicU8 = AtomicU8::new(0);

static DECIDED: AtomicBool = AtomicBool::new(false);

/// The language this process draws in, from now on.
pub fn set(l: Lang) {
    NOW.store(l as u8, Relaxed);
    DECIDED.store(true, Relaxed);
}

/// Whether this process has set its language: a caller that only needs one (own::tell) does not decide it again (audit: the service's
/// tell re-decided it from the unit's environment, English).
pub fn decided() -> bool {
    DECIDED.load(Relaxed)
}

pub fn now() -> Lang {
    match NOW.load(Relaxed) {
        1 => Lang::Es,
        2 => Lang::Pl,
        _ => Lang::En,
    }
}

/// The languages a speaker has reviewed: the only ones `auto` picks. A draft is drawn only when its `ui.lang` is set: a person with a
/// Spanish locale must not get one menu in unreviewed Spanish and the rest in English. None: Daneel is English only (2026-12-23).
pub const REVIEWED: &[Lang] = &[];

/// `auto`: the first of LC_ALL, LC_MESSAGES, LANG that is set and not empty, as the C library takes them for messages; `es…` is Spanish,
/// `pl…` Polish, once reviewed (REVIEWED); anything else English.
pub fn from_locale(get: impl Fn(&str) -> Option<String>) -> Lang {
    from_locale_in(REVIEWED, get)
}

/// `from_locale` with another list of reviewed languages: the tests hold what `auto` does today and what it will do.
pub fn from_locale_in(reviewed: &[Lang], get: impl Fn(&str) -> Option<String>) -> Lang {
    for k in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Some(v) = get(k).filter(|v| !v.is_empty()) {
            let l = if v.starts_with("es") {
                Lang::Es
            } else if v.starts_with("pl") {
                Lang::Pl
            } else {
                Lang::En
            };
            return if reviewed.contains(&l) { l } else { Lang::En };
        }
    }
    Lang::En
}

pub fn resolve(c: Choice, get: impl Fn(&str) -> Option<String>) -> Lang {
    match c {
        Choice::Is(l) => l,
        Choice::Auto => from_locale(get),
    }
}

/// One text in each language.
#[derive(Debug)]
pub struct T {
    pub en: &'static str,
    pub es: &'static str,
    pub pl: &'static str,
}

/// A text is its static: two are the same when they are one (a say compares by which text, not by its words).
impl PartialEq for T {
    fn eq(&self, other: &T) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for T {}

impl T {
    #[inline]
    pub fn get(&self) -> &'static str {
        self.of(now())
    }

    #[inline]
    pub fn of(&self, l: Lang) -> &'static str {
        match l {
            Lang::En => self.en,
            Lang::Es => self.es,
            Lang::Pl => self.pl,
        }
    }

    /// The text with its slots filled, written where it is formatted: no String per argument.
    pub fn fill<'a>(&self, args: &'a [&'a dyn fmt::Display]) -> Fill<'a> {
        self.fill_in(now(), args)
    }

    pub fn fill_in<'a>(&self, l: Lang, args: &'a [&'a dyn fmt::Display]) -> Fill<'a> {
        Fill {
            text: self.of(l),
            args,
        }
    }
}

pub struct Fill<'a> {
    text: &'static str,
    args: &'a [&'a dyn fmt::Display],
}

impl fmt::Display for Fill<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rest = self.text;
        while let Some(i) = rest.find('{') {
            f.write_str(&rest[..i])?;
            let after = &rest[i + 1..];
            match after.as_bytes() {
                [d @ b'0'..=b'9', b'}', ..] => {
                    if let Some(a) = self.args.get(usize::from(d - b'0')) {
                        fmt::Display::fmt(a, f)?;
                    }
                    rest = &after[2..];
                }
                _ => {
                    f.write_str("{")?;
                    rest = after;
                }
            }
        }
        f.write_str(rest)
    }
}

/// The slots a text has, as a bit set of 0-9.
pub fn slots(s: &str) -> u16 {
    let b = s.as_bytes();
    let mut set = 0;
    for w in b.windows(3) {
        if let [b'{', d @ b'0'..=b'9', b'}'] = w {
            set |= 1 << (d - b'0');
        }
    }
    set
}

/// A text that changes with a count: English and Spanish one/other, Polish one/few/many.
#[derive(Debug)]
pub struct P {
    pub en: [&'static str; 2],
    pub es: [&'static str; 2],
    pub pl: [&'static str; 3],
}

impl P {
    pub fn get(&self, n: u64) -> &'static str {
        self.of(now(), n)
    }

    /// The form for `n`, its slots filled ({0} is usually the count itself).
    pub fn fill<'a>(&self, n: u64, args: &'a [&'a dyn fmt::Display]) -> Fill<'a> {
        Fill {
            text: self.get(n),
            args,
        }
    }

    /// As `fill`, in a language other than the process's: for a surface not translated yet that says one of these texts.
    pub fn fill_in<'a>(&self, l: Lang, n: u64, args: &'a [&'a dyn fmt::Display]) -> Fill<'a> {
        Fill {
            text: self.of(l, n),
            args,
        }
    }

    pub fn of(&self, l: Lang, n: u64) -> &'static str {
        match l {
            Lang::En => self.en[usize::from(n != 1)],
            Lang::Es => self.es[usize::from(n != 1)],
            Lang::Pl => self.pl[pl_form(n)],
        }
    }
}

/// Polish: 1 one; ending in 2-4 but not 12-14 few; else many (0, 5-21, 25, 112).
pub fn pl_form(n: u64) -> usize {
    if n == 1 {
        0
    } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) {
        1
    } else {
        2
    }
}

/// A number with so many decimals, with the decimal comma of Spanish and Polish.
pub struct Decimal {
    pub value: f64,
    pub places: usize,
    pub lang: Lang,
}

impl Decimal {
    pub fn new(value: f64, places: usize) -> Decimal {
        Decimal {
            value,
            places,
            lang: now(),
        }
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.lang == Lang::En {
            return write!(f, "{:.*}", self.places, self.value);
        }
        // written through, the point turned into a comma: no buffer to outgrow (audit: 1e62 overflowed a fixed one, and a fmt::Error
        // from Display panics in to_string, which aborts the release)
        fmt::Write::write_fmt(
            &mut Comma(f),
            format_args!("{:.*}", self.places, self.value),
        )
    }
}

struct Comma<'a, 'b>(&'a mut fmt::Formatter<'b>);

impl fmt::Write for Comma<'_, '_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let mut rest = s;
        while let Some(i) = rest.find('.') {
            self.0.write_str(&rest[..i])?;
            self.0.write_str(",")?;
            rest = &rest[i + 1..];
        }
        self.0.write_str(rest)
    }
}

/// One text of a surface, for the tests. `same`: a translation that is rightly the English (a name, a word both languages use);
/// `cut_ok`: a translation that may be cut where the English is not (the reason beside its mark; daneel-client's texts.rs reads it).
#[derive(Debug)]
pub struct Entry {
    pub id: &'static str,
    pub t: &'static T,
    pub same: bool,
    pub cut_ok: bool,
    /// `cut_with_line`: may be cut only where the English cuts a text of its line (the help's legend at 45 columns); kept for the day the
    /// drafts are taken up again, when the width passes (in git before 2026-12-23) read it.
    pub cut_with_line: bool,
    /// Its doc comment: where exactly it is seen, what a slot holds.
    pub note: &'static str,
}

/// The drawn text of an English one of `surface`: the same text, or one ending in `{0}` whose English starts it (the rest is its value);
/// else the English. For messages that keep their English where they are printed and are looked up where they are drawn.
pub fn said_for<'a>(surface: &Surface, en: &'a str) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    let l = now();
    if l == Lang::En {
        return Cow::Borrowed(en);
    }
    for e in surface.entries {
        if e.t.en == en {
            return Cow::Borrowed(e.t.of(l));
        }
        if let Some(v) =
            e.t.en
                .strip_suffix("{0}")
                .and_then(|head| en.strip_prefix(head))
        {
            return Cow::Owned(e.t.of(l).replacen("{0}", v, 1));
        }
    }
    Cow::Borrowed(en)
}

/// Where a person sees its texts, and the texts.
#[derive(Debug)]
pub struct Surface {
    pub name: &'static str,
    pub entries: &'static [Entry],
    pub plurals: &'static [Plural],
}

/// A text that changes with a count, of a surface: `@plural ID "where" = [one, other];` in `texts!` (English only), or with its drafts
/// `= [one, other], [one, other], [one, few, many];`, `[same]` after the id.
#[derive(Debug)]
pub struct Plural {
    pub id: &'static str,
    pub p: &'static P,
    /// As `Entry::same`: a form that is rightly an English one.
    pub same: bool,
    pub note: &'static str,
}

/// The statics of one surface and its list: a new text is `ID = "English";`, one made before `ID [same, cut_ok] = "en", "es", "pl";` (the
/// marks optional). A mark it does not know does not compile, nor a text with one draft and not the other, nor a plural so:
/// ```
/// daneel_i18n::texts! { S = "s"; A [cut_ok, same] = "a", "a", "c"; B = "b"; @plural N "n" = ["{0} x", "{0} xs"]; }
/// assert!(S.entries[0].cut_ok && S.entries[0].same);
/// assert_eq!(B.of(daneel_i18n::Lang::Es), "b");
/// ```
/// ```compile_fail
/// daneel_i18n::texts! { S = "s"; A [cut_okk] = "a", "b", "c"; }
/// ```
/// ```compile_fail
/// daneel_i18n::texts! { S = "s"; A = "a", "b"; }
/// ```
/// ```compile_fail
/// daneel_i18n::texts! { S = "s"; @plural N "n" = ["{0} x", "{0} xs"], ["{0} y", "{0} ys"]; }
/// ```
#[macro_export]
macro_rules! texts {
    ($(#[$sm:meta])* $surface:ident = $name:literal; $( $(#[doc = $doc:literal])* $id:ident $([$($flag:ident),*])? = $en:literal $(, $es:literal, $pl:literal)?; )*
     $( @plural $pid:ident $([$($pflag:ident),*])? $pnote:literal = [$en1:literal, $en2:literal] $(, [$es1:literal, $es2:literal], [$pl1:literal, $pl2:literal, $pl3:literal])?; )*) => {
        $( $(#[doc = $doc])* pub static $id: $crate::T = $crate::T { en: $en, es: $crate::or_en!($($es)?; $en), pl: $crate::or_en!($($pl)?; $en) }; )*
        $( #[doc = $pnote] pub static $pid: $crate::P = $crate::P {
            en: [$en1, $en2],
            es: [$crate::or_en!($($es1)?; $en1), $crate::or_en!($($es2)?; $en2)],
            pl: [$crate::or_en!($($pl1)?; $en1), $crate::or_en!($($pl2)?; $en2), $crate::or_en!($($pl3)?; $en2)],
        }; )*
        $(#[$sm])*
        pub static $surface: $crate::Surface = $crate::Surface {
            name: $name,
            entries: &[ $( $crate::Entry {
                id: stringify!($id),
                t: &$id,
                same: $crate::marked!(same; $($($flag)*)?),
                cut_ok: $crate::marked!(cut_ok; $($($flag)*)?),
                cut_with_line: $crate::marked!(cut_with_line; $($($flag)*)?),
                note: concat!("" $(, $doc)*),
            }, )* ],
            plurals: &[ $( $crate::Plural {
                id: stringify!($pid),
                p: &$pid,
                same: $crate::marked!(same; $($($pflag)*)?),
                note: $pnote,
            }, )* ],
        };
    };
}

/// A text's other language, or its English where it has none: Daneel is English only since 2026-12-23, so a new text is written
/// `ID = "English";` (a plural `= ["one", "many"];`) and the drafts of es and pl draw it in English.
#[doc(hidden)]
#[macro_export]
macro_rules! or_en {
    (; $en:literal) => {
        $en
    };
    ($x:literal; $en:literal) => {
        $x
    };
}

/// Only the known marks: a misspelt one (`cut_okk`) matches no rule and does not compile (audit: it was read as no mark).
#[doc(hidden)]
#[macro_export]
macro_rules! marked {
    (same; ) => { false };
    (same; same $($r:ident)*) => { true };
    (same; cut_ok $($r:ident)*) => { $crate::marked!(same; $($r)*) };
    (same; cut_with_line $($r:ident)*) => { $crate::marked!(same; $($r)*) };
    (cut_ok; ) => { false };
    (cut_ok; cut_ok $($r:ident)*) => { true };
    (cut_ok; same $($r:ident)*) => { $crate::marked!(cut_ok; $($r)*) };
    (cut_ok; cut_with_line $($r:ident)*) => { $crate::marked!(cut_ok; $($r)*) };
    (cut_with_line; ) => { false };
    (cut_with_line; cut_with_line $($r:ident)*) => { true };
    (cut_with_line; same $($r:ident)*) => { $crate::marked!(cut_with_line; $($r)*) };
    (cut_with_line; cut_ok $($r:ident)*) => { $crate::marked!(cut_with_line; $($r)*) };
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod english_only {
    use super::Lang;

    crate::texts! {
        ONLY = "a surface of this test";
        /// a new text: its English alone
        ALONE = "in English alone";
        /// one made before, with its drafts
        DRAFTED = "with drafts", "con borradores", "z wersjami";
        @plural ALONE_N "a new plural" = ["{0} pane", "{0} panes"];
    }

    /// English only (2026-12-23): a text written in English alone draws it in every language, a plural's every form too (Polish's few and
    /// many both its many), and the drafts made before stay. The negative is DRAFTED: the macro gives a language its own where it has one.
    #[test]
    fn a_text_in_english_alone_draws_it_in_every_language() {
        for l in [Lang::En, Lang::Es, Lang::Pl] {
            assert_eq!(ALONE.of(l), "in English alone");
            assert_eq!(ALONE_N.of(l, 1), "{0} pane");
            assert_eq!(ALONE_N.of(l, 3), "{0} panes");
            assert_eq!(ALONE_N.of(l, 5), "{0} panes");
        }
        assert_eq!(DRAFTED.of(Lang::Es), "con borradores");
        assert_eq!(DRAFTED.of(Lang::Pl), "z wersjami");
        assert_eq!(ONLY.entries.len(), 2);
    }
}
