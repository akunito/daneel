//! One word for one thing, in every surface: the English words that name it and the words a translation names it by (lower case).
//! A word ending in `*` is a stem matched at a word's start (`kill*`: kill, kills, killed; `pospon*`: posponer, pospón is listed on its
//! own, as ó is not o). The tests hold every text to it; the review lists open with it and with the questions of their language.

use crate::Lang;

pub struct Term {
    pub id: &'static str,
    /// Words, or words in a row, that name it in English.
    pub en: &'static [&'static str],
    pub es: &'static [&'static str],
    pub pl: &'static [&'static str],
    /// Its words are its own: a translation that uses one names this thing in English too (a tmux pane and Daneel's panel).
    pub own: bool,
    /// Texts whose English word is something else there (VIEW_IN_TAB: "View it in a tab" is the verb).
    pub except: &'static [&'static str],
    /// What it is, in no language's terms: the review lists of every language show it.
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
        es: &["panel*"],
        pl: &["panel*"],
        own: true,
        except: &[],
        note: "a tmux pane",
    },
    Term {
        id: "PANEL",
        en: &["panel", "panels"],
        es: &["tablero*"],
        pl: &["tablic*"],
        own: true,
        except: &[],
        note: "Daneel's panel (the command stays `daneel panel`)",
    },
    Term {
        id: "STALE",
        en: &["stale"],
        es: &["obsolet*"],
        // "nieaktualne" is cut at the panel row's right edge where "stale, seen {0} ago" is whole: "stare" (what is shown is old) everywhere;
        // the word itself, not a stem: "star" is in the English "start" of the Spanish review list's head
        pl: &["stare"],
        own: false,
        except: &[],
        note: "a host silent for a while: what is shown of it is old",
    },
    Term {
        id: "SNOOZE",
        en: &["snooz*"],
        es: &["pospon*", "pospón", "pospuest*"],
        pl: &["odłóż", "odłoż*"],
        own: false,
        except: &[],
        note: "to hide what waits for some minutes",
    },
    Term {
        id: "UNSNOOZE",
        en: &["unsnooz*"],
        es: &["reactiv*"],
        pl: &["przywróć", "przywróc*"],
        own: false,
        except: &[],
        note: "to end a snooze before its time",
    },
    Term {
        id: "KILL",
        en: &["kill*"],
        es: &["mata*"],
        pl: &["zabij*"],
        own: false,
        except: &[],
        note: "to end a tab, or a pane, and what runs in it (tmux's kill-window, kill-pane; in a pill's menu it asks first when something would be lost, as the README says)",
    },
    Term {
        id: "CLOSE_PANE",
        en: &["close pane", "close panes"],
        es: &["cerrar panel*"],
        // the stem holds "zamknij" and the infinitive a question takes, "zamknąć"
        pl: &["zamkn* panel*"],
        own: false,
        except: &[],
        note: "the pane menu's Close pane (it asks first when something would be lost, as Kill does, the README says)",
    },
    Term {
        id: "RESPAWN",
        en: &["respawn*"],
        es: &["relanz*"],
        pl: &["restartuj*"],
        own: false,
        except: &[],
        note: "to start a dead pane's command again",
    },
    Term {
        id: "PEEK",
        en: &["peek*"],
        es: &["vistazo*"],
        pl: &["zerknij*"],
        own: false,
        except: &[],
        note: "a pane shown live in a popup, no tab (a noun on the menus)",
    },
    Term {
        id: "VIEW_ONLY",
        en: &["view only"],
        es: &["solo ver"],
        pl: &["tylko podgląd"],
        own: false,
        except: &[],
        note: "another machine's pane in a tab that types nothing until i",
    },
    Term {
        id: "VIEW",
        en: &["view", "views"],
        es: &["vista*"],
        pl: &["widok*"],
        own: false,
        except: &["VIEW_IN_TAB"],
        note: "a tab showing another machine's pane (view only is a kind of it)",
    },
    Term {
        id: "DOCTOR",
        en: &["doctor"],
        es: &["diagnóstic*"],
        pl: &["diagnosty*"],
        own: false,
        // the command, kept as it is typed
        except: &["LINES_SHOWN", "STILL", "NEEDS_PERSON", "LINE_CHECK"],
        note: "the check of every machine (the command stays `daneel doctor`)",
    },
    Term {
        id: "HOST",
        en: &["host", "hosts", "machine", "machines", "machine's"],
        es: &["equipo*"],
        pl: &["komputer*"],
        own: false,
        // "host" only inside what stays as typed (user@host, known_hosts, a hosts.<name> key), or the chip's short "host key" -> "clave";
        // the panel title's Polish count for 5 hosts and more says "{1} z {0} online": "komputerów" is cut where English is whole
        except: &[
            "HOSTS_AND_ONLINE",
            "HOSTS_NAME_SSH",
            "CHIP_HOST_KEY",
            "INSTALL_AGENT_OR_STREAM",
            "KEY_CHANGED",
            "KEY_UNKNOWN",
            "SSH_NEEDS_NAME",
        ],
        note: "a computer Daneel reads, this one or another (a machine and a host are one word)",
    },
];

/// The questions for whoever reviews a language, at the head of its review list: the words that repeat everywhere, settled once.
pub fn questions(l: Lang) -> &'static [&'static str] {
    match l {
        Lang::En => &[],
        Lang::Es => &[
            "\"pane\" (a tmux pane) and \"panel\" (Daneel's panel) were both \"panel\", and README.es.md uses \"panel\" for both: for a pane (\"el panel activo de esa ventana\", \"los paneles de tmux\") and for Daneel's panel (\"Panel — prefijo g\", \"El panel (`daneel panel`)\", about 25 lines). Proposal, used meanwhile: a pane stays \"panel\"; Daneel's panel becomes \"tablero\", so that no text names both with one word. It costs those README lines; the command stays `daneel panel`.",
            "One action, one word in every surface: the glossary below, held by a test (a text whose English names the thing uses its word). Two words changed so that none names two things: unsnooze is \"reactivar\" (README.es.md uses \"reanudar\" for resuming a session on another machine), respawn is \"relanzar\" (\"reiniciar\" is a reboot there).",
            "kill and close pane: tmux's prefix table says \"kill pane\" (matar panel) where the pane menu says \"Close pane\" (cerrar panel) for the same pane gone (Kill in a pill's menu and Close pane both ask first when something would be lost: README.es.md). Proposal: the prefix table's English becomes \"close pane\" too, so both read \"cerrar panel\"; kill stays for a tab (\"matar pestaña\").",
            "Peek: the menus say \"Vistazo\" (a noun), README.es.md and docs/concepts.es.md say \"ojear\". Proposal: Vistazo, and the docs follow.",
        ],
        Lang::Pl => &[
            "\"pane\" (a tmux pane) and \"panel\" (Daneel's panel) were both \"panel\". Used meanwhile: a pane is \"panel\", Daneel's panel is \"tablica\". The alternative to weigh: a pane is \"okienko\" (as other Polish software names a split of a window; not checked here) and Daneel's panel keeps \"panel\", the plain Polish word for a dashboard.",
            "One action, one word in every surface: the glossary below, held by a test. View only is \"Tylko podgląd\", while a view is \"widok\" and \"podgląd\" is also a preview (\"podgląd ścieżki\"): should view only be \"Tylko widok\"?",
            "kill and close pane: tmux's prefix table says \"kill pane\" (zabij panel) where the pane menu says \"Close pane\" (zamknij panel) for the same pane gone. Proposal: the prefix table's English becomes \"close pane\" too; kill stays for a tab (\"zabij kartę\").",
        ],
    }
}

/// The words of a text, lower case, less those of another term's words in a row that holds one of this term's words ("view only" is
/// VIEW_ONLY, not VIEW): taken out by words, so that "close panes" is CLOSE_PANE's whole and leaves no "s" (audit).
#[cfg(test)]
fn words_for(text: &str, term: &Term, l: Lang) -> Vec<String> {
    let mut words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    for o in TERMS.iter().filter(|o| o.id != term.id) {
        for f in o.of(l).iter().filter(|f| f.contains(' ')) {
            let row: Vec<&str> = f.split(' ').collect();
            if !row.iter().any(|w| {
                term.of(l)
                    .iter()
                    .any(|t| matches(w.trim_end_matches('*'), t))
            }) {
                continue;
            }
            let mut i = 0;
            while i + row.len() <= words.len() {
                if words[i..i + row.len()]
                    .iter()
                    .zip(&row)
                    .all(|(a, b)| matches(a, b))
                {
                    words.drain(i..i + row.len());
                } else {
                    i += 1;
                }
            }
        }
    }
    words
}

/// A word against a glossary word: whole, or a stem when it ends in `*`.
#[cfg(test)]
fn matches(word: &str, t: &str) -> bool {
    match t.strip_suffix('*') {
        Some(stem) => word.starts_with(stem),
        None => word == t,
    }
}

/// Where a text names a term in a language: its words (or words in a row) in the text's words.
#[cfg(test)]
pub(crate) fn names(text: &str, term: &Term, l: Lang) -> bool {
    let words = words_for(text, term, l);
    term.of(l).iter().any(|t| {
        let want: Vec<&str> = t.split(' ').collect();
        words
            .windows(want.len())
            .any(|w| w.iter().zip(&want).all(|(a, b)| matches(a, b)))
    })
}
