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
    DO_IT_OPEN_HERE = "do it · open here", "ejecutar · abrir aquí", "wykonaj · otwórz tutaj";
    CLOSE_BACK = "close, back · C-c", "cerrar, atrás · C-c", "zamknij, wstecz · C-c";
    /// {0}: the other close keys, joined with ", " (esc is written first)
    CLOSE_BACK_ESC = "close, back · {0}, C-c", "cerrar, atrás · {0}, C-c", "zamknij, wstecz · {0}, C-c";
    FILTER = "filter", "filtrar", "filtruj";
    MENU_OF_THIS_ROW = "menu of this row", "menú de esta fila", "menu tego wiersza";
    /// the help: what the fold key does
    FOLD_A_GROUP = "fold or unfold a group", "plegar o desplegar un grupo", "zwiń lub rozwiń grupę";
    /// the help: the selection keys
    CHOOSE_ROW = "choose a row · the menu acts on them", "elegir una fila · el menú actúa sobre ellas", "wybierz wiersz · menu działa na nich";
    CHOOSE_RANGE_HELP = "choose every row up to here", "elegir todas las filas hasta aquí", "wybierz wszystkie wiersze do tego";
    CHOOSE_ALL_HELP = "choose every row of the section", "elegir todas las filas de la sección", "wybierz wszystkie wiersze sekcji";
    COMMAND_PALETTE = "command palette", "paleta de órdenes", "paleta poleceń";
    /// the help's words column is 27 cells at its narrowest (three columns of 38, a key column of 10): written for it
    PICK_A_HOST = "pick a host, pane, link…", "elegir equipo, panel…", "wskaż komputer, panel…";
    THIS_SCREEN = "this screen", "esta pantalla", "ten ekran";

    BY_PROJECT_HELP = "rows by project (the folder's name, over every machine) or by machine";
    STATES_ORDER = "asks → errors → done → working → all", "pregunta → errores → hecho → en curso → todo", "pyta → błędy → zrobione → pracuje → wszystkie";
    /// {0}: keys.prefix.next's key as tmux writes it (NEXT_NEEDS where it has none)
    NEXT_NEEDS_PREFIX = "next that needs you (prefix {0})", "siguiente pendiente (prefijo {0})", "następny do zrobienia (prefiks {0})";
    /// {0}: keys.prefix.back's key as tmux writes it (BACK_WHERE_BEGAN_BARE where it has none)
    BACK_WHERE_BEGAN = "back where it began (prefix {0})", "volver atrás (prefijo {0})", "wróć na start (prefiks {0})";
    /// BACK_WHERE_BEGAN where keys.prefix.back is none
    BACK_WHERE_BEGAN_BARE = "back where it began";
    MISSED_NOTIFICATIONS = "missed notifications", "avisos perdidos", "nieodebrane powiadomienia";
    ENDED_SESSIONS = "ended sessions";
    UNDO_LAST = "undo the last snooze, seen, rename", "deshacer lo último: posponer, visto, renombrar", "cofnij ostatnie: odłożenie, widziane, zmianę nazwy";

    VIEW_ONLY_I_TYPES = "view only · i types into it", "solo ver · i escribe en él", "tylko podgląd · i pisze";
    PEEK_NO_TAB = "peek, no tab", "vistazo, sin pestaña", "zerknij, bez karty";
    SEND_FILE_HELP = "send a file, its path into the prompt", "enviar un archivo, su ruta al prompt", "wyślij plik, ścieżka do promptu";
    MOVE_HERE_HELP = "move here…";
    FORK_HERE_HELP = "fork here", "bifurcar aquí", "rozwidl tutaj";
    CONTINUE_HERE_HELP = "continue here", "continuar aquí", "kontynuuj tutaj";
    TAKE_IT_OVER = "take it over here", "tomar el control aquí", "przejmij tutaj";
    RENAME_KEY = "rename", "renombrar", "zmień nazwę";
    MARK_SEEN_KEY = "mark seen", "marcar visto", "oznacz widziane";
    /// {0}: minutes
    SNOOZE_M = "snooze {0} m · unsnooze", "posponer {0} min · reactivar", "odłóż na {0} min · przywróć";
    EXPORT_AS_HELP = "export as ▸", "exportar como ▸", "eksportuj jako ▸";
    COPY_KEY = "copy", "copiar", "kopiuj";
    COPY_ITS_ID = "copy its id", "copiar su id", "kopiuj jego id";
    SWAP_WITH = "swap with…", "intercambiar con…", "zamień z…";
    SWAP_LEFT_RIGHT = "swap left · right (tab menu)", "intercambiar izquierda · derecha (menú de pestaña)", "zamień lewo · prawo (menu karty)";
    NEW_TAB_TAB_MENU = "new tab (tab menu)", "pestaña nueva, en su menú", "nowa karta (menu karty)";
    SPLIT_BESIDE = "split beside · below", "dividir al lado · debajo", "podziel obok · poniżej";
    CLICKS_GO_TO_APP = "clicks go to the app", "clics a la aplicación", "kliknięcia do aplikacji";
    RESPAWN_TAB_MENU = "respawn (tab menu)", "relanzar (menú de pestaña)", "restartuj (menu karty)";
    CLOSE_VIEW_KILL = "close view · kill · close pane", "cerrar vista · matar · cerrar panel", "zamknij widok · zabij · zamknij panel";

    HOST_HELP = "host ▸", "equipo ▸", "komputer ▸";
    NEW_SESSION_ON_HELP = "new session on…", "nueva sesión en…", "nowa sesja na…";
    WAKE_HELP = "wake", "despertar", "obudź";
    /// the help's dim wake row: waking a machine is not part of the design (README), as the settings say (HINT_WAKE_COLOUR)
    WAKE_NOT_PLANNED = "wake: not planned", "despertar: no previsto", "obudź: nieplanowane";
    RETRY_NOW_HELP = "Retry now", "Reintentar ahora", "Ponów teraz";
    DOCTOR_HELP = "doctor", "diagnóstico", "diagnostyka";
    HIDE_FROM_BAR_SHOW = "hide from bar · show", "ocultar en barra · mostrar", "ukryj na pasku · pokaż";
    SETTINGS_KEY = "settings", "ajustes", "ustawienia";

    COPY_AS_MARKDOWN_HELP = "copy as Markdown", "copiar como Markdown", "kopiuj jako Markdown";
    TRANSLATE_IMPROVE = "translate · improve", "traducir · mejorar", "tłumacz · popraw";
    SEND_TO_SESSION = "send to a session…", "enviar a una sesión…", "wyślij do sesji…";
    PREVIEW_THE_PATH = "preview the path", "previsualizar la ruta", "podgląd ścieżki";
    TOP_TMUX_G = "top · tmux's g", "arriba · la g de tmux", "początek · g tmux";

    OPEN_OUTSIDE = "open outside · via tunnel", "abrir fuera · por túnel", "otwórz osobno · tunelem";
    EDIT_IN_EDITOR = "edit in $EDITOR", "editar en $EDITOR", "edytuj w $EDITOR";
    /// a viewer not built yet, drawn dim: cut at its edge, its first words stay
    RAW_LINES_WRAP [cut_ok] = "raw · lines · wrap · follow", "crudo · líneas · ajuste · seguir", "surowy · linie · zawijanie · śledź";

    DANEEL_PANEL = "daneel panel", "tablero de daneel", "tablica daneela";
    NEXT_NEEDS = "next that needs you", "siguiente que te necesita", "następny do zrobienia";
    BACK = "back", "volver", "wstecz";
    MENU_OF_THIS_TAB = "menu of this tab", "menú de esta pestaña", "menu tej karty";

    /// {0}: the word of the prefix key
    PREFIX_NOT_BOUND = "{0} · not bound", "{0} · sin asignar", "{0} · nieprzypisany";
    /// {0}: the word of the prefix key
    PREFIX_TAKEN = "{0} · taken", "{0} · en uso", "{0} · zajęty";

    /// what split-window / splitw is called here, in the prefix table
    SPLIT = "split", "dividir", "podziel";
    NEW_TAB = "new tab", "pestaña nueva", "nowa karta";
    NEXT = "next", "siguiente", "następna";
    PREVIOUS = "previous", "anterior", "poprzednia";
    LAST_TAB = "last tab", "última pestaña", "ostatnia karta";
    A_TAB = "a tab", "una pestaña", "karta";
    RENAME_CMD = "rename", "renombrar", "zmień nazwę";
    KILL_TAB = "kill tab", "matar pestaña", "zabij kartę";
    KILL_PANE = "kill pane", "matar panel", "zabij panel";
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
    PROMPT = "prompt", "línea de órdenes", "wiersz poleceń";
    BREAK_PANE = "break pane", "separar panel", "wydziel panel";
    JOIN_PANE = "join pane", "unir panel", "dołącz panel";

    PANE_BACK_IN_SIGHT = "the selected pane is back in sight: do it there", "el panel seleccionado vuelve a estar a la vista: hazlo allí", "wybrany panel znów jest widoczny: zrób to tam";
    BACK_TO_QUEUE = "back to the queue first", "primero vuelve a la cola", "najpierw wróć do kolejki";
    NOTHING_FOUND = "nothing found", "no se ha encontrado nada", "nic nie znaleziono";
    NOT_BUILT_YET = "not built yet", "aún no disponible", "jeszcze niedostępne";
    /// ⏎ on a dim row that is not planned (the help's wake row, WAKE_NOT_PLANNED)
    NOT_PLANNED = "not planned", "no previsto", "nieplanowane";
    KEY_TO_PRESS = "a key to press, not a thing to do from here", "una tecla que pulsar, no algo que hacer desde aquí", "klawisz do naciśnięcia, nie coś do zrobienia stąd";

    /// the label before the mouse hints, with its space
    MOUSE = "mouse ", "ratón ", "mysz ";
    /// the hints, in one sentence: · pieces, dropped whole from the right; "chip" and "pill" are the host chip and the pane pill
    MOUSE_HINT = "click: counts → panel by state · chip → panel by host · pill → go · drag a pill → move · right-click → the menu of what is under it", "clic: recuentos → tablero por estado · ficha → tablero por equipo · píldora → ir · arrastra una píldora → mover · clic derecho → el menú de lo que hay debajo", "klik: liczniki → tablica według stanu · czip → tablica według komputera · pigułka → idź · przeciągnij pigułkę → przenieś · prawy klik → menu tego, co jest pod spodem";
    /// the label before the legend, with its space
    LEGEND = "legend ", "leyenda ", "legenda ";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_ASKS [cut_with_line] = "asks", "pregunta", "pyta";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_ERROR [same, cut_with_line] = "error", "error", "błąd";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_DONE [cut_with_line] = "done", "hecho", "zrobione";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_WORKING [cut_with_line] = "working", "en curso", "pracuje";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_SNOOZED [cut_with_line] = "snoozed", "pospuesto", "odłożony";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_ONLINE [same, cut_with_line] = "online", "en línea", "online";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_RECONNECTING [cut_with_line] = "reconnecting", "reconectando", "łączenie";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_OFF [cut_with_line] = "off", "apagado", "wyłączony";
    /// the legend: cut at its edge only where the English line is cut too (at 45 columns)
    LEGEND_PERSON_MUST_FIX [cut_with_line] = "a person must fix it", "arréglalo tú", "napraw ręcznie";

    /// the find field's placeholder, under the help's title
    FIND_PROMPT = "find a key or what it does", "busca una tecla o lo que hace", "znajdź klawisz lub to, co robi";
    /// the help's footer, after esc
    FOOT_BACK = "back", "atrás", "wróć";
    /// the help's footer, after /
    FOOT_FIND = "find", "buscar", "szukaj";
    /// the help's footer, after ⏎: Enter on a row the find found does what that key does
    FOOT_DO_IT = "on a found row: do it", "ejecutar resultado", "wykonaj znalezione";
    /// the help's footer while finding, after ↑↓
    FOOT_FOUND = "the found ones", "resultados", "znalezione";
    /// the help's footer while finding, after esc: empties the find
    FOOT_CLEAR = "clear", "borrar", "wyczyść";
    /// the help's footer, at its right when there is room for all of it
    FOOT_ONE_MEANING = "one meaning per key on every surface", "cada tecla hace lo mismo en todas partes", "każdy klawisz znaczy to samo wszędzie";

    /// the help's title: {0} the keys preset, {1} CONFLICTS (its count and word)
    HELP_TITLE = "keys · preset {0} · keys check: {1}", "teclas · preajuste {0} · {1}", "klawisze · preset {0} · {1}";
    /// the help's title: {0} the keys preset, {1} CONFLICTS, {2} TAKEN (each its count and word)
    HELP_TITLE_TAKEN = "keys · preset {0} · keys check: {1}, {2}", "teclas · preajuste {0} · {1}, {2}", "klawisze · preset {0} · {1}, {2}";

    /// the help's title, narrower: without the preset; {0}: CONFLICTS, and TAKEN after a comma
    HELP_TITLE_NO_PRESET = "keys · keys check: {0}", "teclas · {0}", "klawisze · {0}";
    /// the help's title, narrower still: the keys check alone; {0} as above
    HELP_TITLE_CHECK = "keys check: {0}", "{0}", "{0}";

    @plural CONFLICTS "the help's title: how many keys collide" = ["{0} conflict", "{0} conflicts"], ["{0} conflicto", "{0} conflictos"], ["{0} konflikt", "{0} konflikty", "{0} konfliktów"];
    @plural TAKEN "the help's title: how many of Daneel's prefix keys another binding took" = ["{0} taken", "{0} taken"], ["{0} en uso", "{0} en uso"], ["{0} zajęty", "{0} zajęte", "{0} zajętych"];
}
