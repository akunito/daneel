//! The command palette (prefix v): the action labels, the kinds' names, the count and the small messages, the footer hints. Spanish: Spain,
//! tú, the words of README.es.md; Polish: a draft, chosen only by ui.lang = "pl" until a speaker reviews it.

crate::texts! {
    PALETTE = "command palette";

    NEXT_THAT_NEEDS_YOU = "Next that needs you", "Siguiente que te necesita", "Następny, który cię potrzebuje";
    BACK_TO_PREVIOUS = "Back to the previous place", "Volver al sitio anterior", "Wróć do poprzedniego miejsca";
    DANEEL_PANEL_ACTION = "Daneel panel", "Tablero de daneel", "Tablica daneela";
    NEW_SESSION = "New session…", "Nueva sesión…", "Nowa sesja…";
    SETTINGS = "Settings…", "Ajustes…", "Ustawienia…";
    /// the action that sends a file to the machine of the tab the palette was opened over, and pastes its path into that tab's prompt
    SEND_A_FILE = "Send a file…", "Enviar un archivo…", "Wyślij plik…";
    PANEL_ASKS = "Panel: only what asks", "Tablero: solo lo que pregunta", "Tablica: tylko to, co pyta";
    PANEL_FAILED = "Panel: only what failed", "Tablero: solo lo que ha fallado", "Tablica: tylko to, co się nie udało";
    PANEL_DONE = "Panel: only what is done", "Tablero: solo lo hecho", "Tablica: tylko to, co zrobione";
    PANEL_WORKING = "Panel: only what works", "Tablero: solo lo que está en curso", "Tablica: tylko to, co pracuje";

    /// a kind's name, in the row's right tail and the closest line
    KIND_ACTION = "action", "acción", "akcja";
    KIND_SESSION = "session", "sesión", "sesja";
    KIND_HOST = "host", "equipo", "komputer";
    KIND_GROUP = "group", "grupo", "grupa";
    KIND_ACTIONS = "actions", "acciones", "akcje";
    KIND_HOSTS = "hosts", "equipos", "komputery";
    KIND_SESSIONS = "sessions", "sesiones", "sesje";

    /// before the session's name, as the row says why it is there
    ALSO_SESSION = " · session ", " · sesión ", " · sesja ";
    /// before the folder's name, as the row says why it is there
    ALSO_FOLDER = " · folder ", " · carpeta ", " · katalog ";

    SERVICE_NOT_ANSWERED = "the service has not answered yet", "el servicio aún no ha respondido", "usługa jeszcze nie odpowiedziała";
    NOTHING_NEEDS_YOU = "nothing needs you", "nada te necesita", "nic cię nie potrzebuje";
    NOTHING_TO_RUN = "nothing to run", "nada que ejecutar", "nic do uruchomienia";

    /// {0}: how many are shown, {1}: how many there are
    COUNT = "{0} of {1}", "{0} de {1}", "{0} z {1}";
    /// the popup's title
    PALETTE_TITLE = "palette", "paleta", "paleta";
    /// before "> actions @ hosts # sessions": what the first character typed narrows to
    NARROW = "narrow with a first character:", "primer carácter:", "zawęź pierwszym znakiem:";
    RUN = "run", "ejecutar", "uruchom";
    SELECT = "select", "elegir", "wybierz";
    COMPLETE = "complete", "completar", "uzupełnij";
    /// the footer's last hint: dropped whole where a translation leaves no room for it (esc closes, as everywhere)
    CLOSE [cut_ok] = "close", "cerrar", "zamknij";
    RANKED = "ranked by match, then by how often and how lately you used it", "por coincidencia, luego por uso frecuente y reciente", "według dopasowania, potem częstotliwości i świeżości";

    NOTHING_MATCHES = "nothing matches", "no hay coincidencias", "nic nie pasuje";
    /// before the typed text, with its opening quote
    NOTHING_MATCHES_OPEN = "Nothing matches \"", "Nada coincide con \"", "Nic nie pasuje do „";


    /// after the typed text: its closing quote and the full stop
    NOTHING_MATCHES_CLOSE [same] = "\".", "\".", "”.";

    /// the label before the closest match, with its space
    CLOSEST = "closest ", "lo más parecido ", "najbliższy ";
    /// "kind · why", when the closest cannot be run (both are texts of this table)
    KIND_WHY [same] = "{0} · {1}", "{0} · {1}", "{0} · {1}";
    /// the line under the closest match, with its separator
    SELECTS_CLOSEST = "selects the closest · ", "elige lo más parecido · ", "wybiera najbliższy · ";
    CLOSES = "closes", "cierra", "zamyka";

    /// the command is a name: daneel init --detect
    NO_OTHER_HOST = "no other host is configured · daneel init --detect", "no hay otro equipo configurado · daneel init --detect", "nie skonfigurowano innego komputera · daneel init --detect";
    /// {0}: why the service has no tabs
    TABS_FROM_SERVICE = "tabs come from the service · {0}", "las pestañas vienen del servicio · {0}", "karty pochodzą z usługi · {0}";
    RECENT = "recent", "reciente", "ostatnio";

    NOT_HEARD = "not heard from yet", "aún no se sabe nada de él", "jeszcze nic od niego nie słychać";

    /// {0}: the host
    NEW_AT = "{0} › new", "{0} › nueva", "{0} › nowa";
    /// {0}: the host
    NEW_SESSION_ON_HOST = "New session on {0}", "Nueva sesión en {0}", "Nowa sesja na {0}";

    /// the palette's entry that searches the text of every host's conversations
    FIND_IN_CONVERSATIONS = "Find in conversations…";
    /// the title of the palette while it finds in conversations
    FIND_TITLE = "find in conversations";
    /// under the field, before anything is found
    FIND_HINT = "every word in one message, case ignored; none: every conversation";
    /// while the hosts are asked
    SEARCHING = "searching…";
    /// Esc while searching: the answer is dropped when it comes
    SEARCH_CANCELLED = "search cancelled";
    /// {0}: how many conversations were found
    FOUND_COUNT = "{0} found";
    /// a found conversation's tail: {0} the host whose pane holds it, {1} the pane
    LIVE_ON = "live · {0} %{1}";
    /// the footer's hint of Enter when it searches
    SEARCH = "search";
    /// the footer's hint of Enter when it opens what is selected
    FIND_OPEN = "open";
    /// the footer's hint of Esc while searching
    CANCEL = "cancel";
    @plural HOSTS_NOT_READ "under 'nothing matches': {0} hosts the service has not read yet, where a session may be" = ["{0} host not read yet", "{0} hosts not read yet"], ["{0} equipo aún sin leer", "{0} equipos aún sin leer"], ["{0} komputer jeszcze nieodczytany", "{0} komputery jeszcze nieodczytane", "{0} komputerów jeszcze nieodczytanych"];
    @plural HEALTH_OK "a host's row, at its right: it answers, with {0} panes" = ["answers · {0} pane", "answers · {0} panes"], ["responde · {0} panel", "responde · {0} paneles"], ["odpowiada · {0} panel", "odpowiada · {0} panele", "odpowiada · {0} paneli"];
}
