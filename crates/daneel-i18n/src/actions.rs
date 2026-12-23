//! The action registry's summaries (daneel_core::action::ACTIONS), drawn under the palette's list (`id · what it does`); `daneel actions` prints the English, untouched. Spanish: Spain, tú; Polish: a draft, chosen only by ui.lang = "pl" until a speaker reviews it.

crate::texts! {
    ACTIONS = "actions (palette: the line under the list)";

    ACTION_LIST = "list the actions", "listar las acciones", "wypisz akcje";
    /// the back of the next-that-needs-you jump: next is that jump
    CLIENT_BACK = "back to where next came from", "volver a donde estabas antes del salto al siguiente", "wróć tam, gdzie byłeś przed skokiem do następnego";
    CLIENT_NEXT = "the next pane that waits for somebody, on any host", "el siguiente panel que espera a alguien, en cualquier equipo", "następny panel, który na kogoś czeka, na dowolnym komputerze";
    CLIENT_RELOAD = "the service reads the configuration again (a restart of the user service)", "el servicio vuelve a leer la configuración (un reinicio del servicio de usuario)", "usługa ponownie czyta konfigurację (restart usługi użytkownika)";
    /// configured values against what the running service runs
    CONFIG_DIFF = "what is configured against what the running service runs", "lo configurado frente a lo que ejecuta el servicio en marcha", "to, co skonfigurowane, wobec tego, co uruchamia działająca usługa";
    CONFIG_EXPLAIN = "say what is configured, and where", "decir qué está configurado y dónde", "powiedz, co jest skonfigurowane i gdzie";
    CONFIG_EXPORT = "what the configuration sets, as TOML to carry to another machine", "lo que fija la configuración, como TOML para llevarlo a otro equipo", "to, co ustawia konfiguracja, jako TOML do przeniesienia na inny komputer";
    /// one configuration key
    CONFIG_GET = "one key: its value, default, file, scope and what applies it", "una clave: su valor, el de por defecto, fichero, ámbito y qué la aplica", "jeden klucz: wartość, domyślną, plik, zakres i to, co go stosuje";
    CONFIG_IMPORT = "every key of a file, in one checked change", "cada clave de un fichero, en un solo cambio comprobado", "każdy klucz pliku, w jednej sprawdzonej zmianie";
    CONFIG_LIST = "every key with its value and where it comes from", "cada clave con su valor y de dónde viene", "każdy klucz z wartością i tym, skąd pochodzi";
    CONFIG_SET = "set a key in local.toml", "fijar una clave en local.toml", "ustaw klucz w local.toml";
    CONFIG_UNSET = "take a key out of local.toml", "quitar una clave de local.toml", "usuń klucz z local.toml";
    CONFIG_VALIDATE = "check the configuration", "comprobar la configuración", "sprawdź konfigurację";
    DOCTOR_RUN = "check the configuration and every host", "comprobar la configuración y cada equipo", "sprawdź konfigurację i każdy komputer";
    ERROR_LIST = "list the error codes", "listar los códigos de error", "wypisz kody błędów";
    INIT_DETECT = "propose a configuration", "proponer una configuración", "zaproponuj konfigurację";
    PALETTE_SHOW = "find any action, agent pane or host by a few letters, and run it", "encontrar cualquier acción, panel de agente o equipo por unas letras y ejecutarlo", "znajdź dowolną akcję, panel agenta lub komputer po kilku literach i uruchom go";
    PANEL_CLOSE = "close the panel", "cerrar el tablero", "zamknij tablicę";
    /// the tab is a view: the pane's home is another machine
    PANEL_CLOSE_VIEW = "close the tab that shows the pane here (a view of another machine's)", "cerrar la pestaña que muestra aquí el panel (una vista del panel de otro equipo)", "zamknij kartę pokazującą tutaj panel (widok panelu z innego komputera)";
    PANEL_CONTINUE = "continue the pane's session here (not built yet)", "continuar aquí la sesión del panel (aún no disponible)", "kontynuuj tutaj sesję panelu (jeszcze niedostępne)";
    PANEL_COPY_ID = "copy the pane's target id (host/server/pane)", "copiar el id de destino del panel (equipo/servidor/panel)", "kopiuj id celu panelu (komputer/serwer/panel)";
    PANEL_DOWN = "the next pane", "el siguiente panel", "następny panel";
    PANEL_EXPORT = "export the pane", "exportar el panel", "eksportuj panel";
    PANEL_FILTER = "only show what contains a text", "mostrar solo lo que contiene un texto", "pokaż tylko to, co zawiera tekst";
    PANEL_FIRST = "the first pane", "el primer panel", "pierwszy panel";
    PANEL_FORK = "fork the pane's session here (not built yet)", "bifurcar aquí la sesión del panel (aún no disponible)", "rozwidl tutaj sesję panelu (jeszcze niedostępne)";
    PANEL_HELP = "show the keys", "mostrar las teclas", "pokaż klawisze";
    PANEL_HOST = "the menu of the pane's host", "el menú del equipo del panel", "menu komputera panelu";
    PANEL_LAST = "the last pane", "el último panel", "ostatni panel";
    PANEL_MENU = "the menu of the selected pane", "el menú del panel seleccionado", "menu wybranego panelu";
    /// the missed notifications, shown where the queue is
    PANEL_MISSED = "the notifications that were missed, in place of the queue", "los avisos perdidos, en lugar de la cola", "nieodebrane powiadomienia zamiast kolejki";
    PANEL_MOVE = "move the pane to another machine (not built yet)", "mover el panel a otro equipo (aún no disponible)", "przenieś panel na inny komputer (jeszcze niedostępne)";
    PANEL_NEW = "a new session on the selected row's host, in its folder", "una sesión nueva en el equipo de la fila seleccionada, en su carpeta", "nowa sesja na komputerze z wybranego wiersza, w jego katalogu";
    PANEL_NEXT_GROUP = "the first pane of the next machine", "el primer panel del siguiente equipo", "pierwszy panel następnego komputera";
    PANEL_OPEN = "open the pane", "abrir el panel", "otwórz panel";
    PANEL_PAGE_DOWN = "a page down", "una página abajo", "strona w dół";
    PANEL_PAGE_UP = "a page up", "una página arriba", "strona w górę";
    /// peek: read-only, no tab
    PANEL_PEEK = "a glance at the pane, read-only, no tab", "un vistazo al panel, solo lectura, sin pestaña", "zerknij na panel, tylko do odczytu, bez karty";
    PANEL_PREV_GROUP = "the first pane of the machine before", "el primer panel del equipo anterior", "pierwszy panel poprzedniego komputera";
    /// the tab is this machine's: the pane may be another's
    PANEL_RENAME = "rename the pane's tab (this machine's)", "renombrar la pestaña del panel (la de este equipo)", "zmień nazwę karty panelu (tego komputera)";
    PANEL_SEEN = "a pane that is done no longer waits", "un panel terminado ya no espera", "skończony panel już nie czeka";
    PANEL_SHOW = "show every machine's panes and pick one", "mostrar los paneles de cada equipo y elegir uno", "pokaż panele każdego komputera i wybierz jeden";
    /// snooze/unsnooze: a question off the queue for 15 minutes, or back on it
    PANEL_SNOOZE = "an ask off the queue for 15 minutes, or back on it", "posponer una pregunta durante 15 minutos, o reactivarla", "odłóż pytanie na 15 minut lub przywróć je";
    PANEL_STATE = "only show what asks, failed, is done or works", "mostrar solo lo que pregunta, ha fallado, está hecho o está en curso", "pokaż tylko to, co pyta, nie udało się, jest zrobione lub pracuje";
    /// undo, for 30 s: the last snooze, seen or rename in the panel
    PANEL_UNDO = "the last snooze, seen or rename done in the panel, for 30 s", "deshacer lo último pospuesto, visto o renombrado en el tablero, durante 30 s", "cofnij ostatnie odłożenie, widziane lub zmianę nazwy w tablicy, przez 30 s";
    PANEL_UP = "the pane before", "el panel anterior", "poprzedni panel";
    /// view only: i types into it
    PANEL_VIEW = "a view of the pane whose keys reach nothing there (i types into it)", "una vista del panel cuyas teclas no llegan allí (i escribe en él)", "widok panelu, którego klawisze tam nie docierają (i pisze w nim)";
    PANEL_WAKE = "wake the pane's host (not built yet)", "despertar el equipo del panel (aún no disponible)", "obudź komputer panelu (jeszcze niedostępne)";
    SESSION_LIST = "list the tmux panes of every host", "listar los paneles de tmux de cada equipo", "wypisz panele tmux każdego komputera";
    /// the New session dialog, as drawn on the design board 46
    SESSION_NEW = "a tmux window in a folder of a host, with an agent or a shell (board 46's dialog)", "una ventana de tmux en una carpeta de un equipo, con un agente o un shell (el diálogo del board 46)", "okno tmux w katalogu komputera, z agentem lub shellem (okno dialogowe boardu 46)";
    /// the Settings popup, as drawn on the design boards 37-40
    SETTINGS_SHOW = "every key, where it comes from, pending changes and Apply (boards 37-40's popup)", "cada clave, de dónde viene, los cambios pendientes y Apply (la ventana emergente de los boards 37-40)", "każdy klucz, skąd pochodzi, oczekujące zmiany i Apply (popup z boardów 37-40)";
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
    ("init.detect", &INIT_DETECT),
    ("palette.show", &PALETTE_SHOW),
    ("panel.close", &PANEL_CLOSE),
    ("panel.close_view", &PANEL_CLOSE_VIEW),
    ("panel.continue", &PANEL_CONTINUE),
    ("panel.copy_id", &PANEL_COPY_ID),
    ("panel.down", &PANEL_DOWN),
    ("panel.export", &PANEL_EXPORT),
    ("panel.filter", &PANEL_FILTER),
    ("panel.first", &PANEL_FIRST),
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
    ("panel.show", &PANEL_SHOW),
    ("panel.snooze", &PANEL_SNOOZE),
    ("panel.state", &PANEL_STATE),
    ("panel.undo", &PANEL_UNDO),
    ("panel.up", &PANEL_UP),
    ("panel.view", &PANEL_VIEW),
    ("panel.wake", &PANEL_WAKE),
    ("session.list", &SESSION_LIST),
    ("session.new", &SESSION_NEW),
    ("settings.show", &SETTINGS_SHOW),
];

/// An action's summary in the language set, by its id (BY_ACTION is sorted as daneel_core's ACTIONS: a test in daneel-tui holds it so).
pub fn summary(id: &str) -> Option<&'static str> {
    BY_ACTION
        .binary_search_by(|(a, _)| a.cmp(&id))
        .ok()
        .map(|i| BY_ACTION[i].1.get())
}
