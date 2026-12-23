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

/// A question for whoever reviews a language: one that changes how the whole interface reads (what does not is decided by the glossary).
pub struct Question {
    pub ask: &'static str,
    pub choices: &'static [&'static str],
    /// One of `choices`: what the tables use meanwhile.
    pub proposal: &'static str,
    pub why: &'static str,
}

/// The questions at the head of a language's review list, twelve at most.
pub fn questions(l: Lang) -> &'static [Question] {
    match l {
        Lang::En => &[],
        Lang::Es => &[
            Question {
                ask: "A tmux pane and Daneel's panel: README.es.md calls both \"panel\" (about 25 lines). Which word for Daneel's panel?",
                choices: &["tablero", "panel (both)"],
                proposal: "tablero",
                why: "a pane stays \"panel\", as the docs call it; with one word for both, \"cerrar panel\" could close either",
            },
            Question {
                ask: "Two verbs that README.es.md uses for something else: unsnooze and respawn.",
                choices: &[
                    "reactivar / relanzar",
                    "reanudar / reiniciar (README.es.md)",
                ],
                proposal: "reactivar / relanzar",
                why: "\"reanudar\" there resumes a session on another machine and \"reiniciar\" is a reboot: one word may not name two things",
            },
            Question {
                ask: "tmux's prefix table says \"kill pane\" where the pane menu says \"Close pane\", for the same pane gone.",
                choices: &[
                    "cerrar panel in both (kill stays for a tab: matar pestaña)",
                    "matar panel and cerrar panel, as the English has them",
                ],
                proposal: "cerrar panel in both (kill stays for a tab: matar pestaña)",
                why: "both ask first when something would be lost (README.es.md): one action, one word; the English of the prefix table changes too (a change of the source, not only of the translation)",
            },
            Question {
                ask: "Peek: the menus say \"Vistazo\" (a noun), README.es.md and docs/concepts.es.md say \"ojear\".",
                choices: &["Vistazo (the docs follow)", "Ojear (the menus follow)"],
                proposal: "Vistazo (the docs follow)",
                why: "the menus say it since the first draft; the other items are verbs (Abrir aquí, Renombrar…), so Ojear would match them: your ear decides",
            },
        ],
        Lang::Pl => &[
            Question {
                ask: "A tmux pane and Daneel's panel were both \"panel\". Which pair?",
                choices: &["panel / tablica", "okienko / panel"],
                proposal: "panel / tablica",
                why: "used meanwhile; \"okienko\" is how other Polish software names a split of a window (not checked here), and \"panel\" is the plain word for a dashboard",
            },
            Question {
                ask: "View only is \"Tylko podgląd\", while a view is \"widok\" and \"podgląd\" is also a preview (\"podgląd ścieżki\").",
                choices: &["Tylko podgląd", "Tylko widok"],
                proposal: "Tylko podgląd",
                why: "used meanwhile; \"Tylko widok\" would keep one word for a view everywhere",
            },
            Question {
                ask: "tmux's prefix table says \"kill pane\" (zabij panel) where the pane menu says \"Close pane\" (zamknij panel) for the same pane gone.",
                choices: &[
                    "zamknij panel in both (kill stays for a tab: zabij kartę)",
                    "zabij panel and zamknij panel, as the English has them",
                ],
                proposal: "zamknij panel in both (kill stays for a tab: zabij kartę)",
                why: "both ask first when something would be lost: one action, one word; the English of the prefix table changes too (a change of the source, not only of the translation)",
            },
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
