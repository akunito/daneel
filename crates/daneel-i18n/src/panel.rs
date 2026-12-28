//! The panel's own messages: the footer line after an action (snooze, seen, rename, undo, copy, export), the banner about this machine, and
//! the screen of a popup whose configuration does not load. Spanish: Spain, tú, the glossary's words; Polish: a draft until a speaker reviews it.

crate::texts! {
    MESSAGES = "panel messages (the footer line after an action, the banner, the screen when the configuration does not load)";

    /// the footer line after the selection's Mark seen, Snooze or Export: {0} the item, {1} how many tabs it was done to, {2} of how many
    DOOR_RESULT = "{0} · {1} of {2} tabs", "{0} · {1} de {2} pestañas", "{0} · {1} z {2} kart";
    /// the same, some left out: {3} how many, {4} why (the door's words)
    DOOR_RESULT_LEFT = "{0} · {1} of {2} tabs · {3} left: {4}", "{0} · {1} de {2} pestañas · {3} fuera: {4}", "{0} · {1} z {2} kart · pominięte {3}: {4}";
    /// a toast after the panel closed while one of the selection's items was being done: the rest of it is not done, nor said
    LEFT_ACTING = "the panel closed while it acted: some of it may not be done, look at the rows";
    /// said to a second item of the selection while the first is still being done, on its own thread
    ONE_DOOR = "one action at a time: the last is still being done", "una acción a la vez: la anterior aún sigue", "jedna akcja naraz: poprzednia jeszcze trwa";
    /// the footer line after the selection's Put in group…; {0}: the group, {1}: how many tabs
    PUT_IN_GROUP_DONE = "{1} in group {0}", "{1} en el grupo {0}", "{1} w grupie {0}";
    /// the footer line after Snooze; {0}: minutes; English says "minutes" for one as well
    SNOOZED_FOR = "snoozed for {0} minutes: off the queue, still shown", "pospuesto {0} min: fuera de la cola, a la vista", "odłożone na {0} min: poza kolejką, nadal widoczne";
    /// the footer line after Unsnooze: the pane waits again
    BACK_IN_QUEUE = "back in the queue", "de vuelta en la cola", "z powrotem w kolejce";
    /// the footer line after Mark seen
    SEEN_NO_LONGER_WAITS = "seen: it no longer waits", "visto: ya no espera", "widziane: już nie czeka";
    /// marking seen changed nothing: the pane had left done meanwhile
    NOT_DONE_ANY_MORE = "it is not done any more", "ya no está hecho", "już nie jest zrobione";
    /// the footer line after a tab's rename
    RENAMED = "renamed", "renombrado", "zmieniono nazwę";
    /// the footer line after u undid a snooze
    UNDONE_BACK_IN_QUEUE = "undone: back in the queue", "deshecho: en la cola", "cofnięto: znów w kolejce";
    /// the footer line after u undid an Unsnooze; {0}: minutes
    SNOOZED_AGAIN = "snoozed again, {0} min", "pospuesto: {0} min", "znów odłożone, {0} min";
    /// the footer line after u undid a Mark seen
    UNDONE_DONE_AGAIN = "undone: done again", "deshecho: ya hecho", "cofnięto: zrobione";
    /// a rename undone: the tab has no name of its own again, tmux's
    UNDONE_TMUX_NAMES = "undone: tmux names it again", "deshecho: nombre de tmux", "cofnięto: nazwa od tmux";
    /// the footer line after u undid a rename; {0}: the tab's name before the rename
    UNDONE_NAMED = "undone: {0} again", "deshecho: {0}", "cofnięto: {0}";
    /// said while Continue here asks the sync program for the lease, before any tab opens
    ASKING_THE_LEASE = "asking the hub…";
    /// said to a second Continue here while the first one's lease is asked
    ONE_CONTINUE = "one Continue here at a time";
    /// Continue here's thread could not be given a pipe to answer on; {0}: the system's words
    NO_ANSWER_PIPE = "no pipe for the answer: {0}";
    /// {0}: the host as shown
    MARKING_SEEN_ON = "marking seen on {0}…", "marcando en {0}…", "oznaczanie w {0}…";
    /// {0}: the host as shown
    RENAMING_ON = "renaming on {0}…", "renombrando en {0}…", "zmiana nazwy w {0}…";
    /// {0}: the host as shown
    UNDOING_ON = "undoing on {0}…", "deshaciendo en {0}…", "cofanie w {0}…";
    NOT_UNDONE_CHANGED = "not undone: it has changed since: left as it is", "no deshecho: ha cambiado, se queda así", "nie cofnięto: zmieniło się, zostaje bez zmian";
    NOT_UNDONE_TAB_CHANGED = "not undone: its tab has changed since: left as it is", "no deshecho: su pestaña ha cambiado, se queda así", "nie cofnięto: karta się zmieniła, zostaje bez zmian";
    /// the footer line after Copy target id; {0}: the target id copied
    COPIED_ID = "copied: {0}", "copiado: {0}", "skopiowano: {0}";
    EXPORTING = "exporting…", "exportando…", "eksportowanie…";
    COPYING = "copying…", "copiando…", "kopiowanie…";
    /// the footer line after Copy as Markdown; {0}: what was copied (lines, size)
    COPIED_MARKDOWN = "copied as Markdown ({0})", "Markdown copiado ({0})", "Markdown w schowku ({0})";
    /// {0}: what was copied (lines, size)
    BUFFER_ONLY = "in a tmux buffer only, no client to copy it to ({0})", "solo en un búfer tmux, sin cliente ({0})", "tylko w buforze tmux, bez klienta ({0})";
    /// {0}: the host's name
    TRYING_NOW = "trying {0} now", "probando {0} ahora", "próba z {0} teraz";
    HIDDEN_FROM_BAR = "hidden from this bar", "oculto en esta barra", "ukryte na tym pasku";
    SHOWN_IN_BAR = "shown in this bar", "visible en esta barra", "widoczne na tym pasku";
    /// u with nothing to undo: what can be undone, and for how long
    NOTHING_TO_UNDO = "nothing to undo: a snooze, seen or rename is, for 30 s", "nada que deshacer (posponer, visto o renombrar: 30 s)", "nic do cofnięcia (odłożenie, widziane, nazwa: 30 s)";
    /// the banner when this machine is one of the hosts; {0}: its name as shown
    OWN_HERE = "{0} is here: its own agents still count.", "{0} es este equipo: sus propios agentes siguen contando.", "{0} to ten komputer: jego własne agenty nadal się liczą.";

    /// the title of the panel's screen when its configuration does not load
    UNLOADED_PANEL = "daneel panel · the configuration does not load", "tablero de daneel · la configuración no carga", "tablica daneela · nie wczytuje konfiguracji";
    /// the title of the palette's screen when its configuration does not load
    UNLOADED_PALETTE = "daneel palette · the configuration does not load", "paleta de daneel · la configuración no carga", "paleta daneela · konfiguracja się nie wczytuje";
    /// its keys, with S for the settings popup; the key first in each part, as drawn
    UNLOADED_KEYS = "R read it again · S settings · esc close", "R releer · S ajustes · esc cerrar", "R wczytaj · S ustawienia · esc zamknij";
    /// its keys, without settings (--config)
    UNLOADED_KEYS_BARE = "R read it again · esc close", "R releer · esc cerrar", "R wczytaj · esc zamknij";
}
