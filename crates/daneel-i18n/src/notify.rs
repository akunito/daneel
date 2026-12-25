//! The desktop notification's words (daneel-infra notify: sent by the client service in its language).

crate::texts! {
    NOTIFY = "desktop notifications";

    /// a host that comes back after it was stale: its one line; {0}: the host
    IS_BACK = "{0} is back", "{0} ha vuelto", "{0} wrócił";
    /// one item's line: where it is; {0}: the host, {1}: the tab, {2}: the tab's name, {3}: the pane, {4}: what it says (asks, error, done)
    ITEM_WHERE = "{0} · tab {1}{2}{3} {4}", "{0} · pestaña {1}{2}{3} {4}", "{0} · karta {1}{2}{3} {4}";
    /// a button: the body of a group, the next item that needs you
    GO_TO_NEXT = "Go to the next", "Ir al siguiente", "Przejdź do następnego";
    /// a button of a group
    OPEN_PANEL = "Open the panel", "Abrir el tablero", "Otwórz tablicę";
    /// a button of one item, and its body
    OPEN = "Open", "Abrir", "Otwórz";
    /// a button of one item that asks; {0}: minutes
    SNOOZE_BUTTON = "Snooze {0} m", "Posponer {0} min", "Odłóż na {0} min";
    /// the end of a group's body, after the items it names; {0}: how many it does not
    GROUP_MORE = "+{0} more", "+{0} más", "+{0} więcej";

    @plural HOSTS_BACK "a group's title when only hosts came back (two or more); {0}: how many" = ["{0} host is back", "{0} hosts are back"], ["{0} equipo ha vuelto", "{0} equipos han vuelto"], ["{0} komputer wrócił", "{0} komputery wróciły", "{0} komputerów wróciło"];
    @plural NEED_YOU "a group's title; {0}: how many items ask or have an error" = ["{0} needs you", "{0} need you"], ["{0} te necesita", "{0} te necesitan"], ["{0} potrzebuje cię", "{0} potrzebują cię", "{0} potrzebuje cię"];
    @plural FINISHED "a group's title, alone or after the ones that need you; {0}: how many sessions are done" = ["{0} finished", "{0} finished"], ["{0} ha terminado", "{0} han terminado"], ["{0} skończył", "{0} skończyły", "{0} skończyło"];
    @plural BACK_ASKS "the line of a host that is back: its items that ask, by the count" = ["{0} asks", "{0} asks"], ["{0} pregunta", "{0} preguntas"], ["{0} pyta", "{0} pytają", "{0} pyta"];
    @plural BACK_ERRORS [same] "the line of a host that is back: its items with an error" = ["{0} error", "{0} error"], ["{0} error", "{0} errores"], ["{0} błąd", "{0} błędy", "{0} błędów"];
    @plural BACK_DONE "the line of a host that is back: its items that are done" = ["{0} done", "{0} done"], ["{0} hecho", "{0} hechos"], ["{0} zrobiony", "{0} zrobione", "{0} zrobionych"];
}
