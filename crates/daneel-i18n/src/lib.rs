//! The words Daneel draws. Daneel is English only since 2026-12-23 (the owner's decision): a new text is its English alone,
//! `ID = "English";`, and nothing reviews or tests a translation. The Spanish and Polish drafts made before stay in the tables, dormant:
//! a configuration with ui.lang "es" or "pl" still parses and draws them (and English where a text has none), and nothing offers them.
//! The day it is taken up again, key words stay English (dashboard, working, kill, close…). One process draws in one language: `set` once
//! at start, `T::get` after. What a program prints on stdout or stderr stays English (it is read by scripts and agents), and so do keys,
//! ids, codes and logs.
//!
//! A text is a static `T`; `texts!` makes them and the surface's list that the tests walk (no empty text, the same slots in each
//! language). Slots are `{0}`, `{1}`: word order differs between languages, so a text is never cut in pieces and glued.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

pub mod actions;
pub mod client;
pub mod common;
pub mod daily;
pub mod errors;
pub mod glossary;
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
pub mod settings;
pub mod setup;
pub mod tmux;

/// Every surface, for the tests and the review list.
pub static SURFACES: &[&Surface] = &[
    &rowmenu::ROWMENU,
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
/// Spanish locale must not get one menu in unreviewed Spanish and the rest in English. Spanish joins after a speaker's review (the plan's
/// last landing), Polish after a speaker's.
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

/// One text of a surface, for the tests and the review list. `same`: a translation that is rightly the English (a name, a word both
/// languages use); `cut_ok`: a translation the width test lets be cut where the English is not (the reason beside its mark).
#[derive(Debug)]
pub struct Entry {
    pub id: &'static str,
    pub t: &'static T,
    pub same: bool,
    pub cut_ok: bool,
    /// `cut_with_line`: may be cut only where the English cuts a text of its line, the others with this mark (the help's legend, cut at
    /// its edge in English at 45 columns): never where its whole line is whole in English (audit: a plain cut_ok hid cuts at 64). The
    /// test knows places, not lines: one English cut excuses every text with this mark at that place, so give it to one line's texts only.
    pub cut_with_line: bool,
    /// Its doc comment: where exactly it is seen, what a slot holds; the review list shows it.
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

/// Where a person sees its texts (the review list's third column), and the texts.
#[derive(Debug)]
pub struct Surface {
    pub name: &'static str,
    pub entries: &'static [Entry],
    pub plurals: &'static [Plural],
}

/// A text that changes with a count, of a surface: `@plural ID [same] "where" = [one, other], [one, other], [one, few, many];` in `texts!`.
#[derive(Debug)]
pub struct Plural {
    pub id: &'static str,
    pub p: &'static P,
    /// As `Entry::same`: a form that is rightly an English one.
    pub same: bool,
    pub note: &'static str,
}

/// The statics of one surface and its list: `ID [same, cut_ok] = "en", "es", "pl";` (the marks optional). A mark it does not know does not
/// compile:
/// ```
/// daneel_i18n::texts! { S = "s"; A [cut_ok, same] = "a", "a", "c"; }
/// assert!(S.entries[0].cut_ok && S.entries[0].same);
/// ```
/// ```compile_fail
/// daneel_i18n::texts! { S = "s"; A [cut_okk] = "a", "b", "c"; }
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

/// The list a person reviews a language by: English, the translation, where it is seen. Generated from the table (review-es.md,
/// review-pl.md beside this crate, checked by a test), never typed.
pub fn review(l: Lang) -> String {
    let mut out = format!(
        "# Daneel's interface in {}: the list to review\n\nGenerated from crates/daneel-i18n (`DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n`); do not edit. Write corrections beside it, by id.\n\n",
        match l {
            Lang::En => "English",
            Lang::Es => "Spanish",
            Lang::Pl => "Polish",
        },
    );
    // English has nothing to review: its list is the texts alone, one row a pair (no file holds it; nothing reads it but a caller)
    if l == Lang::En {
        out.push_str("| id | en | en | where |\n|---|---|---|---|\n");
        for r in pairs(l, SURFACES.iter().flat_map(|s| rows_of(s, l, false))) {
            out.push_str(&r.line());
        }
        return out;
    }
    let qs = glossary::questions(l);
    out.push_str(&format!(
        "Three parts: A, the questions ({}), each with its choices and what the tables use meanwhile; B, what you see every day, screen by screen in the order of the screen, each text where it is drawn: read these closely; C, everything else, an annex. A line is one English and one translation: the ids that share it stand together.\n\n## A. Questions\n\n",
        qs.len()
    ));
    for (i, q) in qs.iter().enumerate() {
        out.push_str(&format!(
            "{}. {}\n   - choices: {}\n   - proposal: {} ({})\n",
            i + 1,
            q.ask,
            q.choices.join(" · "),
            q.proposal,
            q.why
        ));
    }
    out.push_str("\n### One word per thing (glossary.rs): decided for every text\n\nA word ending in * stands for any ending of it.\n\n| thing | en | ");
    out.push_str(l.code());
    out.push_str(" | what it is |\n|---|---|---|---|\n");
    for t in glossary::TERMS {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            t.id,
            t.en.join(", "),
            t.of(l).join(", "),
            t.note
        ));
    }
    // B: each screen's rows, where = the text's note (the place on that screen); a pair already in an earlier row joins it
    let head = format!("| id | en | {} | where |\n|---|---|---|---|\n", l.code());
    out.push_str("\n## B. What you see every day\n");
    let mut shown: Vec<Row> = Vec::new();
    let mut in_b: Vec<(&'static str, &'static str)> = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    for screen in daily::DAILY {
        let rows: Vec<Row> = screen
            .rows
            .iter()
            .filter_map(|(s, id)| {
                in_b.push((s.name, id));
                row_of(s, id, l, true)
            })
            .collect();
        // a pair an earlier screen shows joins its row there, this screen named: no line twice
        let mut rows = pairs(l, rows.into_iter());
        rows.retain_mut(|r| {
            match shown
                .iter()
                .position(|b| b.en == r.en && b.there == r.there)
            {
                Some(b) => {
                    let r = std::mem::replace(
                        r,
                        Row {
                            ids: Vec::new(),
                            en: String::new(),
                            there: String::new(),
                            wheres: Vec::new(),
                        },
                    );
                    for id in r.ids {
                        if !shown[b].ids.contains(&id) {
                            shown[b].ids.push(id);
                        }
                    }
                    // the same text's own note again is only the screen's name (audit: Peek's note stood twice)
                    for w in r.wheres {
                        let w = if shown[b].wheres.contains(&w) {
                            screen.name.to_owned()
                        } else {
                            format!("{}: {w}", screen.name)
                        };
                        shown[b].wheres.push(w);
                    }
                    false
                }
                None => true,
            }
        });
        shown.extend(rows);
        ends.push(shown.len());
    }
    // a pair that B shows takes the id and its surface into that row (audit: dropped, 17 Spanish ids were nowhere)
    let mut rest: Vec<Row> = Vec::new();
    for s in SURFACES {
        for r in rows_of(s, l, false) {
            if in_b.contains(&(s.name, r.ids[0])) {
                continue;
            }
            match shown
                .iter_mut()
                .find(|b| b.en == r.en && b.there == r.there)
            {
                Some(b) => {
                    b.ids.extend(r.ids);
                    b.wheres.extend(r.wheres);
                }
                None => rest.push(r),
            }
        }
    }
    let mut from = 0;
    for (screen, end) in daily::DAILY.iter().zip(ends) {
        out.push_str(&format!("\n### {}\n\n{head}", screen.name));
        for r in &shown[from..end] {
            out.push_str(&r.line());
        }
        from = end;
    }
    // C: the rest, its surface as where; a pair that B shows joined its row there
    out.push_str(&format!(
        "\n## C. The rest (an annex: the surface is where it is)\n\n{head}"
    ));
    for r in pairs(l, rest.into_iter()) {
        out.push_str(&r.line());
    }
    out
}

/// One line of a review list: the ids that share one English and one translation, and where they are drawn.
struct Row {
    ids: Vec<&'static str>,
    en: String,
    there: String,
    wheres: Vec<String>,
}

impl Row {
    fn line(&self) -> String {
        format!(
            "| {} | {} | {} | {} |\n",
            self.ids.join(", "),
            self.en,
            self.there,
            self.wheres.join(" · ")
        )
    }
}

/// A text as a table cell: a | escaped, a newline as <br> (it ended the Markdown row)
fn cell(t: &str) -> String {
    t.replace('|', "\\|").replace('\n', "<br>")
}

/// A text of a surface as a line: `exact`, its note alone (part B: the screen is the heading); else the surface's name (part C).
fn row_of(s: &Surface, id: &str, l: Lang, exact: bool) -> Option<Row> {
    let where_ = |note: &str| {
        if exact {
            cell(note.trim())
        } else {
            s.name.to_owned()
        }
    };
    if let Some(e) = s.entries.iter().find(|e| e.id == id) {
        return Some(Row {
            ids: vec![e.id],
            en: cell(e.t.en),
            there: cell(e.t.of(l)),
            wheres: vec![where_(e.note)],
        });
    }
    let p = s
        .plurals
        .iter()
        // an id daily.rs names that is not there: tests.rs's daily_faults says which
        .find(|p| p.id == id)?;
    let forms = |f: &[&str]| cell(&f.join(" / "));
    let there = match l {
        Lang::En => forms(&p.p.en),
        Lang::Es => forms(&p.p.es),
        Lang::Pl => forms(&p.p.pl),
    };
    let by = match l {
        Lang::Pl => "1 / 2-4 / 5+",
        _ => "1 / other",
    };
    Some(Row {
        ids: vec![p.id],
        en: forms(&p.p.en),
        there,
        wheres: vec![format!("{} (by the count: {by})", where_(p.note))],
    })
}

fn rows_of(s: &'static Surface, l: Lang, exact: bool) -> impl Iterator<Item = Row> {
    s.entries
        .iter()
        .map(|e| e.id)
        .chain(s.plurals.iter().map(|p| p.id))
        .filter_map(move |id| row_of(s, id, l, exact))
}

/// Rows with one English and one translation joined into the first of them, in the order of their first id.
fn pairs(_l: Lang, rows: impl Iterator<Item = Row>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for r in rows {
        match out.iter_mut().find(|o| o.en == r.en && o.there == r.there) {
            Some(o) => {
                o.ids.extend(r.ids);
                for w in r.wheres {
                    if !o.wheres.contains(&w) {
                        o.wheres.push(w);
                    }
                }
            }
            None => out.push(r),
        }
    }
    out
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
