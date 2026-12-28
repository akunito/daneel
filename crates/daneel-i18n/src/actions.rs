//! The action registry's summaries (daneel_core::action::ACTIONS), drawn under the palette's list (`id · what it does`); `daneel actions` prints the English, untouched. Spanish: Spain, tú; Polish: a draft, chosen only by ui.lang = "pl" until a speaker reviews it.

crate::texts! {
    SUMMARIES = "action summaries (the palette draws those marked drawn; `daneel actions` prints the English)";

    ACTION_LIST = "list the actions", "listar las acciones", "wypisz akcje";
    /// the back of the next-that-needs-you jump
    /// drawn: under the palette's list, when this action is selected
    CLIENT_BACK = "back to where next came from", "volver a donde estabas", "wróć na miejsce sprzed skoku";
    /// drawn: under the palette's list, when this action is selected
    CLIENT_NEXT = "the next pane that waits for somebody, on any host", "el siguiente panel que espera, en cualquier equipo", "następny czekający panel, na dowolnym komputerze";
    CLIENT_RELOAD = "the service reads the configuration again (a restart of the user service)", "el servicio vuelve a leer la configuración (un reinicio del servicio de usuario)", "usługa ponownie wczytuje konfigurację (restart usługi użytkownika)";
    /// configured values against what the running service runs
    CONFIG_DIFF = "what is configured against what the running service runs", "lo configurado frente a lo que ejecuta el servicio en marcha", "to, co skonfigurowane, wobec tego, co uruchamia działająca usługa";
    CONFIG_EXPLAIN = "say what is configured, and where", "decir qué está configurado y dónde", "powiedz, co jest skonfigurowane i gdzie";
    CONFIG_EXPORT = "what the configuration sets, as TOML to carry to another machine", "lo que fija la configuración, como TOML para llevarlo a otro equipo", "to, co ustawia konfiguracja, jako TOML do przeniesienia na inny komputer";
    /// one configuration key
    CONFIG_GET = "one key: its value, default, file, scope and what applies it", "una clave: su valor, el valor por defecto, el fichero, el ámbito y qué la aplica", "jeden klucz: jego wartość, wartość domyślna, plik, zakres i to, co go stosuje";
    CONFIG_IMPORT = "every key of a file, in one checked change", "cada clave de un fichero, en un solo cambio comprobado", "każdy klucz pliku, w jednej sprawdzonej zmianie";
    CONFIG_LIST = "every key with its value and where it comes from", "cada clave con su valor y de dónde viene", "każdy klucz z wartością i tym, skąd pochodzi";
    CONFIG_SET = "set a key in local.toml", "fijar una clave en local.toml", "ustaw klucz w local.toml";
    CONFIG_UNSET = "take a key out of local.toml", "quitar una clave de local.toml", "usuń klucz z local.toml";
    CONFIG_VALIDATE = "check the configuration", "comprobar la configuración", "sprawdź konfigurację";
    DOCTOR_RUN = "check the configuration and every host", "comprobar la configuración y cada equipo", "sprawdź konfigurację i każdy komputer";
    ERROR_LIST = "list the error codes", "listar los códigos de error", "wypisz kody błędów";
    INIT_DETECT = "propose a configuration", "proponer una configuración", "zaproponuj konfigurację";
    PALETTE_SHOW = "find any action, agent pane or host by a few letters, and run it", "encontrar cualquier acción, panel de agente o equipo con unas pocas letras y ejecutarlo", "znajdź dowolną akcję, panel agenta lub komputer po kilku literach i uruchom go";
    PANEL_BY_PROJECT = "rows by project (the folder's name, over every machine) or by machine";
    PANEL_CHOOSE = "the selected row into the selection or out of it", "la fila seleccionada entra en la selección o sale de ella", "wybrany wiersz do zaznaczenia lub z niego";
    PANEL_CHOOSE_ALL = "every row of the section into the selection or out of it", "todas las filas de la sección entran en la selección o salen de ella", "wszystkie wiersze sekcji do zaznaczenia lub z niego";
    PANEL_CHOOSE_RANGE = "every row from the last one chosen to the selected one into the selection", "todas las filas desde la última elegida hasta la seleccionada entran en la selección", "wszystkie wiersze od ostatnio wybranego do wybranego do zaznaczenia";
    PANEL_CLOSE = "close the panel", "cerrar el tablero", "zamknij tablicę";
    /// the tab is a view: the pane's home is another machine
    PANEL_CLOSE_VIEW = "close the tab that shows the pane here (a view of another machine's)", "cerrar la pestaña que muestra aquí el panel (una vista del panel de otro equipo)", "zamknij kartę pokazującą tutaj panel (widok panelu z innego komputera)";
    PANEL_CONTINUE = "continue a session that ended on another machine here, in a new tab";
    PANEL_COPY_ID = "copy the pane's target id (host/server/pane)", "copiar el id de destino del panel (equipo/servidor/panel)", "kopiuj id celu panelu (komputer/serwer/panel)";
    PANEL_DOWN = "the next pane", "el siguiente panel", "następny panel";
    PANEL_ENDED = "the sessions that ended, in place of the queue";
    PANEL_EXPORT = "export the pane", "exportar el panel", "eksportuj panel";
    PANEL_FILTER = "only show what contains a text", "mostrar solo lo que contiene un texto", "pokaż tylko to, co zawiera tekst";
    PANEL_FIRST = "the first pane", "el primer panel", "pierwszy panel";
    PANEL_FOLD = "fold or unfold the group of the selected row", "plegar o desplegar el grupo de la fila seleccionada", "zwiń lub rozwiń grupę wybranego wiersza";
    PANEL_FORK = "fork the pane's session here: a new conversation from it, in a new tab";
    PANEL_HELP = "show the keys", "mostrar las teclas", "pokaż klawisze";
    PANEL_HOST = "the menu of the pane's host", "el menú del equipo del panel", "menu komputera panelu";
    PANEL_LAST = "the last pane", "el último panel", "ostatni panel";
    PANEL_MENU = "the menu of the selected pane", "el menú del panel seleccionado", "menu wybranego panelu";
    /// the missed notifications, shown where the queue is
    PANEL_MISSED = "the notifications that were missed, in place of the queue", "los avisos perdidos, en lugar de la cola", "nieodebrane powiadomienia zamiast kolejki";
    PANEL_MOVE = "continue another machine's Claude session here and end it there, after one question";
    PANEL_NEW = "a new session on the selected row's host, in its folder", "una sesión nueva en el equipo de la fila seleccionada, en su carpeta", "nowa sesja na komputerze z wybranego wiersza, w jego katalogu";
    PANEL_NEXT_GROUP = "the first pane of the next machine", "el primer panel del siguiente equipo", "pierwszy panel następnego komputera";
    PANEL_OPEN = "open the pane", "abrir el panel", "otwórz panel";
    PANEL_PAGE_DOWN = "a page down", "una página abajo", "strona w dół";
    PANEL_PAGE_UP = "a page up", "una página arriba", "strona w górę";
    /// peek: read-only, no tab
    PANEL_PEEK = "a glance at the pane, read-only, no tab", "un vistazo al panel, solo lectura, sin pestaña", "zerknij na panel, tylko do odczytu, bez karty";
    /// drawn: under the palette's list, when this action is selected
    FILE_SEND = "a file to the machine of the tab you are on, its path into that tab's prompt, never sent", "un archivo al equipo de la pestaña en la que estás, su ruta en el prompt de esa pestaña, sin enviarla", "plik na komputer karty, na której jesteś, jego ścieżka w prompcie tej karty, nigdy niewysłana";
    /// the panel's Send a file…
    PANEL_SEND_FILE = "a file to the pane's machine, its path into the pane's prompt, never sent", "un archivo al equipo del panel, su ruta en el prompt del panel, sin enviarla", "plik na komputer panelu, jego ścieżka w prompcie panelu, nigdy niewysłana";
    PANEL_PREV_GROUP = "the first pane of the machine before", "el primer panel del equipo anterior", "pierwszy panel poprzedniego komputera";
    /// the tab is this machine's: the pane may be another's
    PANEL_RENAME = "rename the pane's tab (this machine's)", "renombrar la pestaña del panel (la de este equipo)", "zmień nazwę karty panelu (karty na tym komputerze)";
    PANEL_SEEN = "a pane that is done no longer waits", "un panel terminado ya no espera", "skończony panel już nie czeka";
    /// drawn: under the palette's list, when this action is selected
    PANEL_SHOW = "show every machine's panes and pick one", "los paneles de cada equipo, para elegir uno", "panele każdego komputera, do wyboru";
    /// snooze/unsnooze: a question off the queue for 15 minutes, or back on it
    PANEL_SNOOZE = "an ask off the queue for 15 minutes, or back on it", "posponer una pregunta durante 15 minutos o reactivarla", "odłóż pytanie na 15 minut lub przywróć je";
    /// drawn: under the palette's list, when this action is selected
    PANEL_STATE = "only show what asks, failed, is done or works", "solo: pregunta, error, hecho o en curso", "tylko: pyta, błąd, zrobione lub pracuje";
    /// undo, for 30 s: the last snooze, seen or rename in the panel
    PANEL_UNDO = "the last snooze, seen or rename done in the panel, for 30 s", "deshacer lo último pospuesto, visto o renombrado en el tablero, en los 30 s siguientes", "cofnij ostatnie odłożenie, oznaczenie jako widziane lub zmianę nazwy w tablicy, w ciągu 30 s";
    PANEL_UP = "the pane before", "el panel anterior", "poprzedni panel";
    /// view only: i types into it
    PANEL_VIEW = "a view of the pane whose keys reach nothing there (i types into it)", "una vista del panel donde tus teclas no llegan (con i escribes en él)", "widok panelu: klawisze do niego nie docierają (klawisz i: pisanie w nim)";
    PANEL_WAKE = "wake the pane's host (not planned)";
    /// drawn: under the palette's list, when this action is selected
    SESSION_FIND = "the conversations of every host that hold some words, newest first";
    SESSION_LIST = "list the tmux panes of every host", "listar los paneles de tmux de cada equipo", "wypisz panele tmux każdego komputera";
    /// the New session dialog
    /// drawn: under the palette's list, when this action is selected
    SESSION_NEW = "a tmux window in a folder of a host, with an agent or a shell", "ventana tmux en una carpeta de un equipo: agente o shell", "okno tmux w katalogu komputera, z agentem lub shellem";
    /// the Settings popup; Apply is its button, English until Settings is translated (change both together)
    /// drawn: under the palette's list, when this action is selected
    SETTINGS_SHOW = "every key, where it comes from, pending changes and Apply", "cada clave, de dónde viene, los cambios pendientes y Apply", "każdy klucz, skąd pochodzi, oczekujące zmiany i Apply";
}

pub static BY_ACTION: &[(&str, &crate::T)] = &[
    ("action.list", &ACTION_LIST),
    ("client.back", &CLIENT_BACK),
    ("client.next", &CLIENT_NEXT),
    ("client.reload", &CLIENT_RELOAD),
    ("config.diff", &CONFIG_DIFF),
    ("config.explain", &CONFIG_EXPLAIN),
    ("config.export", &CONFIG_EXPORT),
    ("config.get", &CONFIG_GET),
    ("config.import", &CONFIG_IMPORT),
    ("config.list", &CONFIG_LIST),
    ("config.set", &CONFIG_SET),
    ("config.unset", &CONFIG_UNSET),
    ("config.validate", &CONFIG_VALIDATE),
    ("doctor.run", &DOCTOR_RUN),
    ("error.list", &ERROR_LIST),
    ("file.send", &FILE_SEND),
    ("init.detect", &INIT_DETECT),
    ("palette.show", &PALETTE_SHOW),
    ("panel.by_project", &PANEL_BY_PROJECT),
    ("panel.choose", &PANEL_CHOOSE),
    ("panel.choose_all", &PANEL_CHOOSE_ALL),
    ("panel.choose_range", &PANEL_CHOOSE_RANGE),
    ("panel.close", &PANEL_CLOSE),
    ("panel.close_view", &PANEL_CLOSE_VIEW),
    ("panel.continue", &PANEL_CONTINUE),
    ("panel.copy_id", &PANEL_COPY_ID),
    ("panel.down", &PANEL_DOWN),
    ("panel.ended", &PANEL_ENDED),
    ("panel.export", &PANEL_EXPORT),
    ("panel.filter", &PANEL_FILTER),
    ("panel.first", &PANEL_FIRST),
    ("panel.fold", &PANEL_FOLD),
    ("panel.fork", &PANEL_FORK),
    ("panel.help", &PANEL_HELP),
    ("panel.host", &PANEL_HOST),
    ("panel.last", &PANEL_LAST),
    ("panel.menu", &PANEL_MENU),
    ("panel.missed", &PANEL_MISSED),
    ("panel.move", &PANEL_MOVE),
    ("panel.new", &PANEL_NEW),
    ("panel.next_group", &PANEL_NEXT_GROUP),
    ("panel.open", &PANEL_OPEN),
    ("panel.page_down", &PANEL_PAGE_DOWN),
    ("panel.page_up", &PANEL_PAGE_UP),
    ("panel.peek", &PANEL_PEEK),
    ("panel.prev_group", &PANEL_PREV_GROUP),
    ("panel.rename", &PANEL_RENAME),
    ("panel.seen", &PANEL_SEEN),
    ("panel.send_file", &PANEL_SEND_FILE),
    ("panel.show", &PANEL_SHOW),
    ("panel.snooze", &PANEL_SNOOZE),
    ("panel.state", &PANEL_STATE),
    ("panel.undo", &PANEL_UNDO),
    ("panel.up", &PANEL_UP),
    ("panel.view", &PANEL_VIEW),
    ("panel.wake", &PANEL_WAKE),
    ("session.find", &SESSION_FIND),
    ("session.list", &SESSION_LIST),
    ("session.new", &SESSION_NEW),
    ("settings.show", &SETTINGS_SHOW),
];

/// An action's summary in the language set, by its id. BY_ACTION is daneel_core's ACTIONS, held so by daneel-tui's
/// the_actions_table_is_the_registry, and ACTIONS is sorted by id, held by daneel-core's actions_are_sorted_for_the_search: the search
/// stands on both.
pub fn summary(id: &str) -> Option<&'static str> {
    BY_ACTION
        .binary_search_by(|(a, _)| a.cmp(&id))
        .ok()
        .map(|i| BY_ACTION[i].1.get())
}
