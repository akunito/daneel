//! The help screen (the `?` key in the panel, board 31): its sections and what each key does there, the prefix table's words, the brief
//! reasons a key does nothing, the mouse hint and the legend. Spanish: Spain, tú, the words of README.es.md; Polish: a draft, chosen only
//! by ui.lang = "pl" until a speaker reviews it.

crate::texts! {
    HELP = "help (panel: ?)";

    EVERY_LIST = "every list and menu", "todas las listas y menús", "wszystkie listy i menu";
    FIND = "find", "buscar", "szukaj";
    A_SESSION = "a session", "una sesión", "sesja";
    A_HOST = "a host · daneel", "un equipo · daneel", "komputer · daneel";
    COPY_MODE_TITLE = "copy mode · on a selection", "modo copia · sobre una selección", "tryb kopiowania · na zaznaczeniu";
    A_VIEWER = "a viewer", "un visor", "podglądarka";
    /// {0}: the prefix key, as tmux reports it
    PREFIX_KEY = "prefix {0} · anywhere", "prefijo {0} · en cualquier parte", "prefiks {0} · wszędzie";
    PREFIX_ANYWHERE = "prefix · anywhere", "prefijo · en cualquier parte", "prefiks · wszędzie";
    YOURS = "yours and your plugins, shown so nothing collides", "tus teclas y las de tus plugins, para que no choquen", "twoje i twoich wtyczek, by nic nie kolidowało";

    MOVE = "move", "mover", "przesuń";
    FIRST_LAST = "first · last", "primero · último", "pierwszy · ostatni";
    OTHER_HOST = "other host", "otro equipo", "inny komputer";
    DO_IT_OPEN_HERE = "do it · open here", "hacerlo · abrir aquí", "wykonaj · otwórz tutaj";
    CLOSE_BACK = "close, back · C-c", "cerrar, atrás · C-c", "zamknij, wstecz · C-c";
    /// {0}: the other close keys, joined with ", " (esc is written first)
    CLOSE_BACK_ESC = "close, back · {0}, C-c", "cerrar, atrás · {0}, C-c", "zamknij, wstecz · {0}, C-c";
    FILTER = "filter", "filtrar", "filtruj";
    MENU_OF_THIS_ROW = "menu of this row", "menú de esta fila", "menu tego wiersza";
    COMMAND_PALETTE = "command palette", "paleta de órdenes", "paleta poleceń";
    PICK_A_HOST = "pick a host, pane, link…", "elige un equipo, panel, enlace…", "wybierz komputer, panel, link…";
    THIS_SCREEN = "this screen", "esta pantalla", "ten ekran";

    STATES_ORDER = "asks → errors → done → working → all", "pregunta → errores → terminado → trabajando → todo", "pyta → błędy → zrobione → pracuje → wszystkie";
    NEXT_NEEDS_PREFIX = "next that needs you (prefix a)", "siguiente que te necesita (prefijo a)", "następny, który cię potrzebuje (prefiks a)";
    BACK_WHERE_BEGAN = "back where it began (prefix b)", "volver al sitio anterior (prefijo b)", "wróć do miejsca startu (prefiks b)";
    MISSED_NOTIFICATIONS = "missed notifications", "avisos perdidos", "nieodebrane powiadomienia";
    UNDO_LAST = "undo the last snooze, seen, rename", "deshacer lo último: posponer, visto, renombrar", "cofnij ostatnie: drzemkę, widziane, zmianę nazwy";

    VIEW_ONLY_I_TYPES = "view only · i types into it", "solo ver · i escribe en él", "tylko podgląd · i pisze do niego";
    PEEK_NO_TAB = "peek, no tab", "vistazo, sin pestaña", "zerknij, bez karty";
    MOVE_TO_HELP = "move to ▸", "mover a ▸", "przenieś do ▸";
    FORK_HERE_HELP = "fork here", "bifurcar aquí", "rozwidl tutaj";
    CONTINUE_HERE_HELP = "continue here", "continuar aquí", "kontynuuj tutaj";
    TAKE_IT_OVER = "take it over here", "quedártela aquí", "przejmij tutaj";
    RENAME_KEY = "rename", "renombrar", "zmień nazwę";
    MARK_SEEN_KEY = "mark seen", "marcar visto", "oznacz widziane";
    SNOOZE_UNSNOOZE = "snooze · unsnooze", "posponer · dejar de posponer", "drzemka · anuluj drzemkę";
    /// {0}: minutes
    SNOOZE_M = "snooze {0} m · unsnooze", "posponer {0} min · dejar de posponer", "drzemka {0} min · anuluj drzemkę";
    EXPORT_AS_HELP = "export as ▸", "exportar como ▸", "eksportuj jako ▸";
    COPY_KEY = "copy", "copiar", "kopiuj";
    COPY_ITS_ID = "copy its id", "copiar su id", "kopiuj jego id";
    SWAP_WITH = "swap with…", "intercambiar con…", "zamień z…";
    SWAP_LEFT_RIGHT = "swap left · right (tab menu)", "intercambiar izquierda · derecha (menú de pestaña)", "zamień lewo · prawo (menu karty)";
    NEW_TAB_TAB_MENU = "new tab (tab menu)", "pestaña nueva (menú de pestaña)", "nowa karta (menu karty)";
    SPLIT_BESIDE = "split beside · below", "dividir al lado · debajo", "podziel obok · poniżej";
    CLICKS_GO_TO_APP = "clicks go to the app", "los clics van a la aplicación", "kliknięcia trafiają do aplikacji";
    RESPAWN_TAB_MENU = "respawn (tab menu)", "respawn (menú de pestaña)", "respawn (menu karty)";
    CLOSE_VIEW_KILL = "close view · kill · close pane", "cerrar vista · kill · cerrar panel", "zamknij widok · kill · zamknij panel";

    HOST_HELP = "host ▸", "equipo ▸", "komputer ▸";
    NEW_SESSION_ON_HELP = "new session on…", "nueva sesión en…", "nowa sesja na…";
    WAKE_HELP = "wake", "despertar", "obudź";
    RETRY_NOW_HELP = "Retry now", "Reintentar ahora", "Ponów teraz";
    DOCTOR_HELP = "doctor", "diagnóstico", "diagnostyka";
    HIDE_FROM_BAR_SHOW = "hide from bar · show", "ocultar de la barra · mostrar", "ukryj na pasku · pokaż";
    SETTINGS_KEY = "settings", "ajustes", "ustawienia";

    COPY_AS_MARKDOWN_HELP = "copy as Markdown", "copiar como Markdown", "kopiuj jako Markdown";
    TRANSLATE_IMPROVE = "translate · improve", "traducir · mejorar", "tłumacz · popraw";
    SEND_TO_SESSION = "send to a session…", "enviar a una sesión…", "wyślij do sesji…";
    PREVIEW_THE_PATH = "preview the path", "vista previa de la ruta", "podgląd ścieżki";
    TOP_TMUX_G = "top · tmux's g", "arriba · la g de tmux", "początek · g tmux";

    OPEN_OUTSIDE = "open outside · via tunnel", "abrir fuera · por túnel", "otwórz na zewnątrz · tunelem";
    EDIT_IN_EDITOR = "edit in $EDITOR", "editar en $EDITOR", "edytuj w $EDITOR";
    RAW_LINES_WRAP = "raw · lines · wrap · follow", "crudo · líneas · ajuste · seguir", "surowy · linie · zawijanie · śledź";

    DANEEL_PANEL = "daneel panel", "panel de daneel", "panel daneela";
    NEXT_NEEDS = "next that needs you", "siguiente que te necesita", "następny, który cię potrzebuje";
    BACK = "back", "atrás", "wstecz";
    MENU_OF_THIS_TAB = "menu of this tab", "menú de esta pestaña", "menu tej karty";

    /// {0}: the word of the prefix key
    PREFIX_NOT_BOUND = "{0} · not bound", "{0} · sin asignar", "{0} · nieprzypisany";
    /// {0}: the word of the prefix key
    PREFIX_TAKEN = "{0} · taken", "{0} · ocupada", "{0} · zajęty";

    /// what split-window / splitw is called here, in the prefix table
    SPLIT = "split", "dividir", "podziel";
    NEW_TAB = "new tab", "pestaña nueva", "nowa karta";
    NEXT = "next", "siguiente", "następna";
    PREVIOUS = "previous", "anterior", "poprzednia";
    LAST_TAB = "last tab", "última pestaña", "ostatnia karta";
    A_TAB = "a tab", "una pestaña", "karta";
    RENAME_CMD = "rename", "renombrar", "zmień nazwę";
    KILL_TAB = "kill tab", "kill pestaña", "kill karta";
    KILL_PANE = "kill pane", "kill panel", "kill panel";
    PANES = "panes", "paneles", "panele";
    RESIZE = "resize", "redimensionar", "zmień rozmiar";
    SWAP = "swap", "intercambiar", "zamień";
    COPY_MODE = "copy", "copiar", "kopiuj";
    PASTE = "paste", "pegar", "wklej";
    YOUR_MENU = "your menu", "tu menú", "twoje menu";
    /// tmux's own list-keys command, as a word
    TMUX_LIST_KEYS [same] = "tmux list-keys", "tmux list-keys", "tmux list-keys";
    RELOAD = "reload", "recargar", "przeładuj";
    SESSIONS = "sessions", "sesiones", "sesje";
    DETACH = "detach", "desconectar", "odłącz";
    PROMPT = "prompt", "aviso de comandos", "wiersz poleceń";
    BREAK_PANE = "break pane", "separar panel", "wydziel panel";
    JOIN_PANE = "join pane", "unir panel", "dołącz panel";

    PANE_BACK_IN_SIGHT = "the selected pane is back in sight: do it there", "el panel seleccionado vuelve a estar a la vista: hazlo allí", "wybrany panel znów jest widoczny: zrób to tam";
    BACK_TO_QUEUE = "back to the queue first", "primero vuelve a la cola", "najpierw wróć do kolejki";
    NOTHING_FOUND = "nothing found", "no se ha encontrado nada", "nic nie znaleziono";
    NOT_BUILT_YET = "not built yet", "aún no disponible", "jeszcze niedostępne";
    KEY_TO_PRESS = "a key to press, not a thing to do from here", "una tecla que pulsar, no algo que hacer desde aquí", "klawisz do naciśnięcia, nie coś do zrobienia stąd";

    /// the label before the mouse hints, with its space
    MOUSE = "mouse ", "ratón ", "mysz ";
    /// the hints, in one sentence: · pieces, dropped whole from the right; "chip" and "pill" are the host chip and the pane pill
    MOUSE_HINT = "click: counts → panel by state · chip → panel by host · pill → go · drag a pill → move · right-click → the menu of what is under it", "clic: recuentos → panel por estado · ficha → panel por equipo · píldora → ir · arrastra una píldora → mover · clic derecho → el menú de lo que hay debajo", "klik: liczniki → panel według stanu · czip → panel według komputera · pigułka → idź · przeciągnij pigułkę → przenieś · prawy klik → menu tego, co jest pod spodem";
    /// the label before the legend, with its space
    LEGEND = "legend ", "leyenda ", "legenda ";
    LEGEND_ASKS = "asks", "pregunta", "pyta";
    LEGEND_ERROR [same] = "error", "error", "błąd";
    LEGEND_DONE = "done", "terminado", "zrobione";
    LEGEND_WORKING = "working", "trabajando", "pracuje";
    LEGEND_SNOOZED = "snoozed", "pospuesto", "odłożony";
    LEGEND_ONLINE [same] = "online", "en línea", "online";
    LEGEND_RECONNECTING = "reconnecting", "reconectando", "ponowne łączenie";
    LEGEND_OFF = "off", "apagado", "wyłączony";
    LEGEND_PERSON_MUST_FIX = "a person must fix it", "necesita que intervengas", "wymaga ręcznej interwencji";

    /// {0}: the keys preset, {1}: the conflicts count
    HELP_TITLE = "keys · preset {0} · keys check: {1} conflicts", "teclas · preajuste {0} · comprobación de teclas: {1} conflictos", "klawisze · preset {0} · sprawdzenie klawiszy: {1} konfliktów";
    /// {0}: the keys preset, {1}: the conflicts count, {2}: the taken count
    HELP_TITLE_TAKEN = "keys · preset {0} · keys check: {1} conflicts, {2} taken", "teclas · preajuste {0} · comprobación de teclas: {1} conflictos, {2} ocupadas", "klawisze · preset {0} · sprawdzenie klawiszy: {1} konfliktów, {2} zajętych";
}
