//! The panel's own words: the title line (what waits, the hosts and online counts), the filter line, the list (headings, banners, the rows'
//! states, the missed list, "nothing matches"), the host headings, the detail and preview lines, and the footer hints. The keys (esc, /, @,
//! ⌫, ⏎, ↑↓, ←→, spc), the marks (! ✗ ✓ ⧗ ◷ ◐ ● ⚠ ◆ ·) and the data (names, paths, titles, commands) are drawn as they are. Spanish: Spain,
//! tú, the glossary's words; Polish: a draft until a speaker reviews it.

crate::texts! {
    WORDS = "the panel's own words (title, search, list, headings, footer, preview)";

    /// the title while the missed list is open, when nothing is missed but a state is not known
    MISSED = "missed", "perdidos", "nieodebrane";
    /// the title while the missed list is open; {0}: how many
    MISSED_COUNT = "missed · {0}", "perdidos · {0}", "nieodebrane · {0}";
    /// the title while the service has not said what waits
    ASKING_TITLE = "asking…", "preguntando…", "odpytywanie…";
    /// the title of a narrow panel while it is not known what waits
    NOT_KNOWN = "not known", "desconocido", "nieznane";
    /// the title while it is not known what waits
    WHAT_WAITS_NOT_KNOWN = "what waits is not known", "no se sabe qué espera", "nie wiadomo, co czeka";
    /// the title when nothing is read because no host has answered yet
    ASKING_THE_HOSTS = "asking the hosts…", "leyendo equipos…", "pyta komputery…";
    /// the title when nothing waits
    NOTHING_NEEDS_YOU_TITLE = "nothing needs you", "nada te necesita", "nic nie czeka";
    /// the title, before this machine's name
    YOU_ARE_ON = "you are on ", "en ", "na ";
    /// the filter's count at the end of its field; {0}: shown, {1}: all
    FILTER_COUNT = "{0} of {1}", "{0} de {1}", "{0} z {1}";
    /// the filter field's placeholder
    FILTER_PLACEHOLDER = "filter by host, project or state", "por equipo, proyecto o estado", "komputer, projekt lub stan";
    /// the filter field's placeholder where some rows are in a group (`group:` and the name are typed as they are)
    FILTER_PLACEHOLDER_GROUPS = "filter by host, project, state or group:NAME", "por equipo, proyecto, estado o group:NOMBRE", "komputer, projekt, stan lub group:NAZWA";
    /// the title while rows are chosen; {0}: how many
    SELECTED_COUNT = "{0} selected · esc ends it", "{0} seleccionadas · esc termina", "zaznaczone: {0} · esc kończy";
    /// a group's folder row, after its machines: its rows are not shown under it
    FOLDED = "folded", "plegado", "zwinięty";
    /// a row of another machine that does not answer, under a folder, where its age goes: its state is the last one seen
    NOT_REACHED = "not reached", "sin respuesta", "brak odpowiedzi";
    /// a group's folder row, a machine of it that does not answer; {0}: the machine
    MACHINE_NOT_REACHED = "{0} not reached", "{0} sin respuesta", "{0} bez odpowiedzi";
    /// a group's folder row: how many of its rows are listed in NEED YOU instead; {0}: how many
    IN_NEED_YOU = "{0} in NEED YOU", "{0} en TE NECESITAN", "{0} w CZEKAJĄ";
    /// the fold key on a row of no group
    NOT_IN_A_GROUP = "this row is in no group", "esta fila no está en ningún grupo", "ten wiersz nie należy do żadnej grupy";
    /// the fold key with panel.groups off
    FOLDERS_OFF = "the panel shows no folders: panel.groups is off", "el tablero no muestra carpetas: panel.groups está desactivado", "tablica nie pokazuje folderów: panel.groups jest wyłączone";
    /// the "all states" chip after the filter field
    ALL_CHIP = " all ", " todo ", " wszystkie ";
    /// the list when no host is configured
    NO_MACHINES = "no machines", "sin equipos", "brak komputerów";
    /// the heading of the queue's waiting rows
    NEED_YOU_HEADING = "NEED YOU", "TE NECESITAN", "CZEKAJĄ";
    /// the heading of the inbox's orders; {0}: how many wait
    INBOX_HEADING = "INBOX · {0} waiting for a key";
    /// the title when no pane needs you and orders wait; {0}: how many
    INBOX_TITLE = "{0} in the inbox";
    /// under the orders, or in the card: how many more are not listed; {0}: how many
    INBOX_MORE = "and {0} more";
    /// an order's row; {0}: the act, {1}: where, {2}: the first line of its text, {3}: its age
    INBOX_ROW = "{0} {1} · {2} · {3}";
    /// an order's target where this panel cannot name the session's pane
    INBOX_SESSION = "a session";
    /// an order that starts a session; {0}: the project
    INBOX_NEW_IN = "new in {0}";
    /// the card's first line; {0}: the act, {1}: notify, {2}: age, {3}: time left
    CARD_FROM = "from the inbox server · {0} · notify {1} · {2} · expires in {3}";
    /// the card: who the server says made the text, the writer being this person
    CARD_OWN = "the server says: written by you";
    /// the same, a mail or a page
    CARD_OTHERS = "the server says: from outside (a mail, a page)";
    /// the same, not said
    CARD_UNKNOWN = "the server says: unknown";
    /// the card: the order carries no signature
    CARD_NOT_SIGNED = "not signed";
    /// the card: the text did not fit; {0}: its length
    CARD_CUT = "{0} · more not shown";
    /// the card: one material; {0}: its number, {1}: title, {2}: type, {3}: length
    CARD_MATERIAL = "{0}. {1} · {2} · {3} · not opened";
    /// a key on an order's row
    ORDER_ONLY = "an order is shown only: no key pastes it yet";
    /// after the queue's heading, widest: the order, with the state names and where the snoozed ones go
    ORDER_ALL = " · asks, errors, done · oldest first in each · snoozed last", " · pregunta, errores, hecho · el más antiguo primero en cada · pospuesto al final", " · pyta, błędy, zrobione · najstarsze najpierw w każdej · odłożone na końcu";
    /// after the queue's heading, middle width
    ORDER_MID = " · asks, errors, done · oldest first", " · pregunta, errores, hecho · antiguos primero", " · pyta, błędy, zrobione · najstarsze najpierw";
    /// after the queue's heading, shortest
    ORDER_SHORT = " · oldest first", " · por edad", " · najstarsze";
    /// the missed list when nothing was missed
    NOTHING_MISSED = "nothing missed", "nada perdido", "nic nieodebranego";
    /// the title of the ended list when nothing is listed and a state is not known
    ENDED = "ended";
    /// the title of the ended list; {0}: how many
    ENDED_COUNT = "ended · {0}";
    /// under the ended list's title; {0}: HH:MM since when the service has seen sessions end
    ENDED_NOTE_SINCE = "seen ending since {0} · a restart forgets";
    /// the same, the service not saying since when
    ENDED_NOTE = "seen ending · a restart forgets";
    /// the empty ended list; {0}: HH:MM
    NONE_ENDED_SINCE = "none seen ending since {0}";
    /// the empty ended list, the service not saying since when
    NONE_ENDED = "this service keeps no list of the sessions that ended";
    /// the ended list's footer hint beside ⏎
    CONTINUE_HINT = "continue";
    /// a missed entry whose pane is gone; {0}: its kind (asks, error, done)
    GONE_AFTER = "{0} · gone", "{0} · fuera", "{0} · nie ma";
    /// a missed entry whose state changed since; {0}: its kind, {1}: its state now
    NOW_AFTER = "{0} · now {1}", "{0} · ya {1}", "{0} · już {1}";
    /// the banner when no host answers
    NO_HOST_ANSWERS_BANNER = "No host answers right now. The rows below are last snapshots.", "Ningún equipo responde ahora. Las filas de abajo son las últimas capturas.", "Żaden komputer nie odpowiada teraz. Wiersze poniżej to ostatnie migawki.";
    /// the banner when nothing needs you and no agent runs
    NOTHING_NEEDS_NO_AGENT = "Nothing needs you, and no agent is running.", "Nada te necesita y no hay ningún agente en marcha.", "Nic cię nie potrzebuje i nie działa żaden agent.";
    /// the banner when this is the only machine watched
    NO_OTHER_HOST_WATCHED = "No other host is watched yet: the bar's menu adds one.", "Aún no se vigila ningún otro equipo: el menú de la barra añade uno.", "Żaden inny komputer nie jest jeszcze obserwowany: menu paska doda jeden.";
    /// the filter matched nothing; {0}: the filter text
    NO_SESSION_MATCHES = "No session matches \"{0}\".", "Ninguna sesión coincide con \"{0}\".", "Żadna sesja nie pasuje do \"{0}\".";
    /// the filter matched nothing and no host has answered
    NO_HOST_ANSWERED_YET = "No host has answered yet.", "Ningún equipo ha respondido todavía.", "Żaden komputer jeszcze nie odpowiedział.";
    /// why only a host's last snapshot was searched: it is tried again
    WHY_RECONNECTING = "is reconnecting", "se reconecta", "łączy się";
    /// why only a host's last snapshot was searched: a login or key needs a person
    WHY_NEEDS_A_PERSON = "needs a person", "necesita a una persona", "wymaga człowieka";
    /// why only a host's last snapshot was searched: it has not answered yet
    WHY_NOT_KNOWN_YET = "is not known yet", "aún no se conoce", "jeszcze nieznany";
    /// the filter matched nothing, per host; {0}: the host, {1}: why (WHY_*)
    HOST_WHY_SEARCHED = "{0} {1}: its last snapshot was searched.", "{0} {1}: se buscó en su última captura.", "{0} {1}: przeszukano jego ostatnią migawkę.";
    /// the filter matched nothing, how to get out; {0}: the edit key (⌫ while typing, else the filter key)
    ESC_CLEARS_FILTER = "esc clears the filter · {0} edits it", "esc borra el filtro · {0} lo edita", "esc czyści filtr · {0} edytuje go";
    /// a state-only list that is empty: the asks' word
    NOTHING_ASKS = "nothing asks", "nada pregunta", "nic nie pyta";
    /// a state-only list that is empty: the errors' word
    NO_ERROR = "no error", "ningún error", "brak błędów";
    /// a state-only list that is empty: the done word
    NOTHING_DONE = "nothing done", "nada hecho", "nic nie zrobiono";
    /// a state-only list that is empty: the working word
    NOTHING_WORKING = "nothing working", "nada en curso", "nic nie pracuje";
    /// a state-only list narrowed to every host
    ANYWHERE = "anywhere", "en cualquier parte", "gdziekolwiek";
    /// a state-only list narrowed to one host; {0}: the host
    ON_HOST = "on {0}", "en {0}", "na {0}";
    /// a state-only list that is empty; {0}: all, {1}: the state's empty word (NOTHING_*), {2}: where (ON_HOST or ANYWHERE)
    ONLY_NONE_OF_ALL = "only · 0 of {0} · {1} {2} · all shows every state", "solo · 0 de {0} · {1} {2} · todo muestra todos los estados", "tylko · 0 z {0} · {1} {2} · wszystko pokazuje każdy stan";
    /// a list narrowed to a host that matches nothing
    NOTHING_MATCHES_HERE = "nothing matches", "nada coincide", "nic nie pasuje";
    /// a row of a host that has not answered; {0}: how long ago (age units)
    STALE_SEEN_AGO = "stale, seen {0} ago", "obsoleto, hace {0}", "stare, sprzed {0}";
    /// appended to a stale host's row where the right edge did not say it
    STALE_APPEND = " · stale", " · obsoleto", " · stare";
    /// an asking row: the reviewer's note on that ask (daneel review), after the row's words; {0}: the review
    REVIEW_SAYS = "review: {0}";
    /// an asking row whose review does not fit whole: never cut, the review is read in daneel asks
    REVIEW_SEE_ASKS = "review: (see daneel asks)";
    /// a row of an agent not idle whose folder another one of that host works in too, after the ⑂ mark; {0}: the other's window name
    SAME_FOLDER_AS = "same folder as {0}";
    /// as SAME_FOLDER_AS, three or more in that folder; {0}: how many
    SAME_FOLDER_COUNT = "same folder ×{0}";
    /// a row's age when its last output is under a minute
    AGE_NOW = "now", "ahora", "teraz";
    /// the detail line, when the last output is under a minute
    LAST_OUTPUT_NOW = "last output now", "salida: ahora", "wyjście teraz";
    /// the detail line; {0}: how long ago (age units)
    LAST_OUTPUT_AGO = "last output {0} ago", "última salida hace {0}", "ostatnie wyjście {0} temu";
    /// a hidden host's heading, after its name
    HIDDEN = "hidden ·", "oculto ·", "ukryty ·";
    /// a host that has not answered yet, in its heading
    NOT_KNOWN_YET_HEADING = "… not known yet", "… sin datos aún", "… brak danych";
    /// a failed host's heading, once it is off; {0}: how long ago (age units)
    OFF_SEEN_AGO = "off, seen {0} ago", "apagado, hace {0}", "wył., sprzed {0}";
    /// a host tried again, in its heading; {0}: minutes, {1}: seconds (padded)
    RECONNECTING_MM_SS = "reconnecting {0}:{1}", "reconectando {0}:{1}", "łączenie {0}:{1}";
    /// a host that never answered, in its heading; {0}: the time it went down (HH:MM)
    RECONNECTING_SINCE = "reconnecting since {0}", "reconectando desde {0}", "łączenie od {0}";
    /// a healthy host's heading, when it is this machine
    HERE_HEADING = "here", "aquí", "tutaj";
    /// a healthy host's heading, when rows of it stand under the groups' folders: it counts the others
    IN_NO_GROUP_HEADING = "· in no group", "· en ningún grupo", "· bez grupy";
    /// a healthy host's heading; {0}: how long ago (age units)
    AGO_AFTER = "{0} ago", "hace {0}", "{0} temu";
    /// a healthy host's heading without a tmux server
    NO_TMUX_SERVER = "no tmux server", "tmux apagado", "tmux wyłączony";
    /// the preview header when there is no pane to show
    PREVIEW = "preview", "vista previa", "podgląd";
    /// the preview header; {0}: the host
    PREVIEW_HOST = "preview · {0} ", "vista previa · {0} ", "podgląd · {0} ";
    /// the preview's error; {0}: why (a row menu's text)
    NOT_SHOWN = "not shown: {0}", "no se muestra: {0}", "nie pokazano: {0}";
    /// the preview of another machine's pane, while it is fetched
    LOOKING = "looking…", "consultando…", "sprawdzanie…";
    /// the row menu's footer, when its keys work on the list too
    KEYS_WORK_ON_LIST = "keys work on the list too", "teclas válidas en la lista", "te klawisze też na liście";
    /// the missed list's footer, after the arrows
    CHOOSE_HINT = "choose", "elegir", "wybierz";
    /// the missed list's footer, after the back key
    BACK_HINT = "back", "atrás", "wróć";
    /// a calm panel's footer, after the new-session key
    NEW_SESSION_HINT = "new session on a host…", "sesión en un equipo…", "sesja na komputerze";
    /// the footer's keys hint label
    KEYS_LABEL = "keys", "ayuda", "pomoc";
    /// the footer's close hint label
    CLOSE_LABEL = "close", "cerrar", "zamknij";
    /// the footer's open hint label
    OPEN_LABEL = "open", "abrir", "otwórz";
    /// the footer's seen hint label
    SEEN_LABEL = "seen", "visto", "widziane";
    /// the footer's snooze hint label
    SNOOZE_LABEL = "snooze", "posponer", "odłóż";
    /// the footer's filter hint label
    FILTER_LABEL = "filter", "filtro", "filtr";
    /// the footer's state hint label
    STATE_LABEL = "state", "estado", "stan";
    /// the footer's hosts hint label, its last: dropped whole where a translation leaves no room for it (the Spanish footer is 10 columns
    /// longer than the English, the Polish 13; its words cut that much would be words no more)
    HOSTS_LABEL [cut_ok] = "hosts", "equipos", "komputery";
    /// the narrow footer's menu hint label
    MENU_LABEL [same] = "menu", "menú", "menu";
    /// the footer's note that the preview is not drawn at this width
    PREVIEW_HIDDEN = "preview hidden", "sin previa", "bez podglądu";
    /// where the text under the missed list is cut; {0}: how many lines are below
    MORE_BELOW = "↓ {0} more", "↓ {0} más", "↓ jeszcze {0}";
    /// the footer's missed hint; {0}: how many
    MISSED_FOOTER = "missed {0}", "perdidos {0}", "nieodebrane {0}";
    /// a pane whose command is a shell, its row's words
    SHELL [same] = "shell", "shell", "shell";
    /// the row of an agent that ended (a shell in front again, Ctrl-Z too, or its pane dead): faint, never counted
    AGENT_ENDED [same] = "agent ended", "agent ended", "agent ended";
    /// an ended row with the hook's last word; {0}: AGENT_ENDED, {1}: the state's word (asks, done…)
    LAST_SAID [same] = "{0} · last said {1}", "{0} · last said {1}", "{0} · last said {1}";
    /// the row of an agent's program with no state from a hook: idle, not counted
    AGENT_NO_STATE [same] = "agent · no state", "agent · no state", "agent · no state";
    /// a snoozed row under 80 columns; {0}: the hour, {1}: the minute (both padded)
    SNOOZED_BACK = "snoozed · back {0}:{1}", "pospuesto · {0}:{1}", "odłożone do {0}:{1}";
    /// a snoozed row; {0}: the state's word, {1}: its why, {2}: minutes left, {3}: the hour, {4}: the minute, {5}: the title
    SNOOZED_LEFT = "{0}{1} · snoozed {2} m, back at {3}:{4} · {5}", "{0}{1} · pospuesto {2} min, vuelve a las {3}:{4} · {5}", "{0}{1} · odłożone {2} min, z powrotem o {3}:{4} · {5}";
    /// under the minimum size; {0}: width, {1}: height, {2}: MIN width, {3}: MIN height
    TOO_SMALL = "too small: {0}×{1} · daneel needs {2}×{3} · esc closes", "demasiado pequeño: {0}×{1} · daneel necesita {2}×{3} · esc cierra", "za mały: {0}×{1} · daneel potrzebuje {2}×{3} · esc zamyka";

    @plural CARD_BYTES "the card's text length; {0}: bytes" = ["{0} byte", "{0} bytes"];
    @plural USE_OF "the title, when the use columns' shares are not over every machine; {0}: machines with numbers, {1}: all" = [" · use: {0} of {1} machine", " · use: {0} of {1} machines"];
    @plural NOT_READ_HOSTS "the title when some hosts have not answered; {0}: how many" = ["{0} host not read", "{0} hosts not read"], ["{0} equipo sin leer", "{0} equipos sin leer"], ["{0} komputer milczy", "{0} komputery milczą", "{0} komputerów milczy"];
    @plural NEED_YOU_COUNT "the title; {0}: how many panes wait" = ["{0} needs you", "{0} need you"], ["{0} te necesita", "{0} te necesitan"], ["{0} czeka", "{0} czekają", "{0} czeka"];
    @plural HOSTS_ONLY "the title, when every host is online; {0}: how many hosts" = [" · {0} host", " · {0} hosts"], [" · {0} equipo", " · {0} equipos"], [" · {0} komputer", " · {0} komputery", " · {0} komputerów"];
    @plural HOSTS_AND_ONLINE "the title's counts; {0}: how many hosts, {1}: how many online" = [" · {0} host · {1} online", " · {0} hosts · {1} online"], [" · {0} equipo · {1} en línea", " · {0} equipos · {1} en línea"], [" · {0} komputer · {1} online", " · {0} komputery · {1} online", " · {1} z {0} online"];
    @plural SEARCHED_ON "the filter matched nothing, what was searched; {0}: how many hosts" = ["Searched host, tab, folder, program, state and title on {0} host.", "Searched host, tab, folder, program, state and title on {0} hosts."], ["Se buscó equipo, pestaña, carpeta, programa, estado y título en {0} equipo.", "Se buscó equipo, pestaña, carpeta, programa, estado y título en {0} equipos."], ["Przeszukano {0} komputer: komputer, kartę, folder, program, stan i tytuł.", "Przeszukano {0} komputery: komputer, kartę, folder, program, stan i tytuł.", "Przeszukano {0} komputerów: komputer, kartę, folder, program, stan i tytuł."];
    @plural TABS_NO_AGENT "a calm host's heading; {0}: how many tabs" = ["{0} tab · no agent in it", "{0} tabs · no agent in them"], ["{0} pestaña · sin agente", "{0} pestañas · sin agente"], ["{0} karta · bez agenta", "{0} karty · bez agenta", "{0} kart · bez agenta"];
    @plural LAST_LINES "the preview header; {0}: how many lines" = [" · last {0} lines", " · last {0} lines"], [" · última {0} línea", " · últimas {0} líneas"], [" · ostatnia {0} linia", " · ostatnie {0} linie", " · ostatnich {0} linii"];
    @plural LAST_LINES_CHOSEN "the preview header of another machine's pane; {0}: how many lines" = [" · last {0} lines, as it was when chosen", " · last {0} lines, as it was when chosen"], [" · última {0} línea, como estaba al elegirla", " · últimas {0} líneas, como estaban al elegirlas"], [" · ostatnia {0} linia, taka, jaka była przy wyborze", " · ostatnie {0} linie, takie, jakie były przy wyborze", " · ostatnich {0} linii, takich, jakie były przy wyborze"];
}
