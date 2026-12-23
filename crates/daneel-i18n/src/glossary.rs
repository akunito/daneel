//! One word for one thing, in every surface: the English words that name it and the words a translation names it by (lower case, a
//! stem where the word bends: "pospon" is posponer and pospón). The tests hold every text to it; the review lists open with it.

use crate::Lang;

pub struct Term {
    pub id: &'static str,
    /// Whole English words (or words in a row) that name it.
    pub en: &'static [&'static str],
    pub es: &'static [&'static str],
    pub pl: &'static [&'static str],
    /// Its words are its own: a translation that uses one names this thing in English too (a tmux pane and Daneel's panel).
    pub own: bool,
    pub note: &'static str,
}

impl Term {
    pub fn of(&self, l: Lang) -> &'static [&'static str] {
        match l {
            Lang::En => self.en,
            Lang::Es => self.es,
            Lang::Pl => self.pl,
        }
    }
}

pub static TERMS: &[Term] = &[
    Term {
        id: "PANE",
        en: &["pane", "panes"],
        es: &["panel"],
        pl: &["panel"],
        own: true,
        note: "a tmux pane: README.es.md already calls it panel",
    },
    Term {
        id: "PANEL",
        en: &["panel"],
        es: &["tablero"],
        pl: &["tablic"],
        own: true,
        note: "Daneel's panel: a word of its own, not the pane's",
    },
    Term {
        id: "SNOOZE",
        en: &["snooze", "snoozed"],
        es: &["pospon", "pospuest"],
        pl: &["odłóż", "odłoż"],
        own: false,
        note: "to hide what waits for some minutes",
    },
    Term {
        id: "UNSNOOZE",
        en: &["unsnooze"],
        es: &["reanudar"],
        pl: &["przywróć"],
        own: false,
        note: "to end a snooze before its time",
    },
    Term {
        id: "KILL",
        en: &["kill"],
        es: &["matar"],
        pl: &["zabij"],
        own: false,
        note: "to end a tab or a pane and what runs in it",
    },
    Term {
        id: "RESPAWN",
        en: &["respawn"],
        es: &["reiniciar"],
        pl: &["restart"],
        own: false,
        note: "to start a dead pane's command again",
    },
    Term {
        id: "PEEK",
        en: &["peek"],
        es: &["vistazo"],
        pl: &["zerknij"],
        own: false,
        note: "a pane shown live in a popup, no tab",
    },
    Term {
        id: "VIEW_ONLY",
        en: &["view only"],
        es: &["solo ver"],
        pl: &["tylko podgląd"],
        own: false,
        note: "another machine's pane in a tab that types nothing until i",
    },
];

/// The questions for whoever reviews a language, at the head of its review list: the words that repeat everywhere, settled once.
pub const QUESTIONS: &[&str] = &[
    "\"pane\" (a tmux pane) and \"panel\" (Daneel's panel) were both \"panel\". Proposal, used meanwhile: a pane stays \"panel\", as README.es.md already says (\"el panel activo de esa ventana\") and as Windows Terminal's Spanish does; Daneel's panel becomes \"tablero\" (Polish: pane \"panel\", panel \"tablica\"), so that no text names both with one word. README.es.md follows once this is decided.",
    "One action, one word in every surface: the glossary below, held by a test (a text whose English names the thing uses its word). unsnooze is \"Reanudar\" in the row menu and in the help. Change a word here and every text follows.",
];

/// Where a text's English names a term: whole words, case left out.
pub fn names(en: &str, term: &Term) -> bool {
    let low = en.to_lowercase();
    let words: Vec<&str> = low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    term.en.iter().any(|t| {
        let want: Vec<&str> = t.split(' ').collect();
        words.windows(want.len()).any(|w| w == want.as_slice())
    })
}

/// Where a translation uses one of a term's words (or stems), case left out.
pub fn uses(text: &str, term: &Term, l: Lang) -> bool {
    let low = text.to_lowercase();
    term.of(l).iter().any(|w| low.contains(w))
}
