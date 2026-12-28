//! The panel's row menu (board 30) and its submenus: items, the reasons an item is dim, its short messages. Spanish: Spain, tú, the words of
//! README.es.md (equipo, en línea, Solo ver; Peek is Vistazo, where the README says ojear: a question of the review list); Polish: a draft, chosen only by ui.lang = "pl" until a speaker reviews it.

crate::texts! {
    ROWMENU = "row menu (panel: . or right click on a row)";

    /// item: goes to the pane, in this terminal
    OPEN_HERE = "Open here", "Abrir aquí", "Otwórz tutaj";
    /// item: shows another machine's pane in a tab, read-only
    VIEW_ONLY = "View only", "Solo ver", "Tylko podgląd";
    /// the item that shows the pane live in a popup, read-only (a noun)
    PEEK = "Peek", "Vistazo", "Zerknij";
    /// the item that opens the popup which sends a file to the pane's machine and pastes its path into the pane's prompt
    SEND_FILE = "Send a file…", "Enviar un archivo…", "Wyślij plik…";
    /// item: continues another machine's Claude session here and ends it there, after one question
    MOVE_HERE = "Move here…";
    /// item: starts a new conversation from the agent's conversation, in a new tab on this machine (a copy; the original goes on where it is); no ellipsis: it acts at once, asking nothing
    FORK_HERE = "Fork here", "Bifurcar aquí", "Rozwidl tutaj";
    /// item, dim beside "not built yet": the agent's conversation would go on on this machine
    CONTINUE_HERE = "Continue here", "Continuar aquí", "Kontynuuj tutaj";
    /// item: renames the pane's tab
    RENAME = "Rename…", "Renombrar…", "Zmień nazwę…";
    /// item: a done pane leaves the queue
    MARK_SEEN = "Mark seen", "Marcar visto", "Oznacz widziane";
    /// item: a snoozed pane is back in the queue
    UNSNOOZE = "Unsnooze", "Reactivar", "Przywróć";
    /// {0}: minutes
    SNOOZE = "Snooze {0} m", "Posponer {0} min", "Odłóż na {0} min";
    /// item: opens the submenu of export formats
    EXPORT_AS = "Export as ▸", "Exportar como ▸", "Eksportuj jako ▸";
    /// before ": why", when an export cannot start
    EXPORT = "Export", "Exportar", "Eksport";
    /// item: copies the pane's id (HOST/PID-START/PANE)
    COPY_TARGET_ID = "Copy target id", "Copiar id de destino", "Kopiuj id celu";
    /// item: opens the Host submenu of the row's machine; {0}: the host as shown
    HOST = "Host {0} ▸", "Equipo {0} ▸", "Komputer {0} ▸";
    /// item: wakes the row's machine (Wake-on-LAN); {0}: the host as shown
    WAKE = "Wake {0}", "Despertar {0}", "Obudź {0}";
    /// item: ends the view of that pane open on this machine
    CLOSE_VIEW = "Close view", "Cerrar vista", "Zamknij widok";

    /// beside an item that does nothing yet, dim
    NOT_BUILT = "not built yet", "aún no disponible", "jeszcze niedostępne";
    /// why Continue here is dim: no sync.command in the configuration
    CONTINUING_IS_OFF = "continuing is off: set sync.command";
    /// why Continue here is dim on an OpenCode pane
    OPENCODE_NEVER_COPIED = "OpenCode sessions are never copied";
    /// why Continue here is dim on this machine's pane
    HERE_ALREADY = "it is here already";
    /// why Continue here is dim: the host has not answered for long
    OFF_MAYBE_OPEN = "off: its session may still be open";
    /// why Continue here is dim: the host's machine is off the network
    ASLEEP_OR_OFF = "asleep or off: its session may still be open";
    /// why Continue here is dim: the host missed an answer and is asked again
    NOT_ANSWERING_NOW = "not answering just now: its session may still be open";
    /// why Continue here is dim: the host answers, but a person must fix the connection first (its login, its key, its agent)
    MUST_BE_FIXED = "a person must fix its connection: its session may still be open";
    /// why Continue here is dim: an agent runs in the pane
    OPEN_THERE = "open there";
    /// why Continue here is dim: the pane has no session id
    NO_SESSION = "no session to continue";
    /// why Move here… is dim: no sync.command in the configuration
    MOVING_IS_OFF = "moving is off: set sync.command";
    /// why Move here… is dim: the host has no sync_name; {0}: the host's name, as in the configuration key
    NO_SYNC_NAME = "hosts.{0}.sync_name is not set";
    /// why Move here… is dim: the host's agent has no end-agent verb (an older one); {0}: the host
    AGENT_TOO_OLD_TO_MOVE = "{0}'s agent is older: update it there";
    /// why Move here… is dim: the pane has no session id
    NO_SESSION_TO_MOVE = "no session id";
    /// why Move here… is dim: no agent runs in the pane any more (its session has ended there)
    ENDED_THERE = "it has ended there: Continue here takes it";
    /// why Move here… is dim: the same session is in another pane too
    OPEN_TWICE = "that session is in another tab too: close one first";
    /// why Move here… is dim on a pane of Daneel's own (a view of another machine's pane)
    IS_A_VIEW_MOVE = "it is a view: move it from its own row";
    /// why Fork here is dim: no sync.command in the configuration
    FORKING_IS_OFF = "forking is off: set sync.command";
    /// why Fork here is dim on a pane of Daneel's own (a view of another machine's pane): the pane it shows is forked from its own row
    IS_A_VIEW = "it is a view: fork it from its own row";
    /// why Fork here is dim: the pane has no session id
    NO_SESSION_TO_FORK = "no session id";
    /// why Continue here is not offered for a host whose sessions are never moved; {0}: the host's name, as in the configuration key (also the
    /// refusal of the verb itself)
    NO_SYNC_THERE = "hosts.{0}.sync is false: its sessions are not moved";
    /// the line under the export items, before the folder
    SAVED_TO = "saved to ", "se guarda en ", "zapisywane w ";
    /// why an item is dim: the host answers but has no tmux server
    NO_SERVER = "no tmux server answers there", "allí no responde ningún servidor tmux", "żaden serwer tmux tam nie odpowiada";
    /// {0}: the host
    IS_ASLEEP = "{0} is asleep or off";
    /// {0}: the host
    IS_OFF = "{0} is off", "{0} está apagado", "{0} jest wyłączony";
    /// {0}: the host
    IS_RECONNECTING = "{0} is reconnecting", "{0}: reconectando", "{0}: łączenie";
    /// {0}: the host
    MUST_FIX = "{0}: a person must fix it", "{0}: necesita que intervengas", "{0}: wymaga ręcznej interwencji";
    /// {0}: the host
    IS_ONLINE = "{0} is online", "{0} está en línea", "{0} jest online";
    THIS_DOES_NOT_ANSWER = "this machine does not answer", "este equipo no responde", "ten komputer nie odpowiada";
    ONLY_HERE_SO_FAR = "so far only on this machine", "de momento solo en este equipo", "na razie tylko na tym komputerze";
    RUNS_HERE = "it runs here: Enter goes to it", "se ejecuta aquí: Intro va a él", "działa tu: Enter tam przenosi";
    TYPING_VIEW_OPEN = "a view to type into is open for it: Enter goes to it", "ya tiene abierta una vista para escribir: Intro te lleva a ella", "ma otwarty widok do pisania: Enter tam przenosi";
    AGENT_SENT_SHOW = "its agent is sent along with every call: to show a pane it has to be installed there", "su agente va con cada llamada: para mostrar un panel tiene que estar instalado allí", "agent jest wysyłany z każdym wywołaniem: by pokazać panel, musi być tam zainstalowany";
    /// why Send a file… is dim: the host's agent is not installed there
    AGENT_SENT_SEND = "its agent is sent along with every call: to send a file there it has to be installed there", "su agente va con cada llamada: para enviar un archivo allí tiene que estar instalado allí", "agent jest wysyłany z każdym wywołaniem: by wysłać tam plik, musi być tam zainstalowany";
    AGENT_SENT_CHANGE = "its agent is sent along with every call: to change a pane there it has to be installed there", "su agente va con cada llamada: para cambiar un panel allí tiene que estar instalado allí", "agent jest wysyłany z każdym wywołaniem: by zmienić tam panel, musi być tam zainstalowany";
    /// why Mark seen is dim: the agent has not finished
    NOT_DONE = "it is not done", "no ha terminado", "nie skończył";
    /// why Snooze is dim: the agent asks nothing
    DOES_NOT_ASK = "it does not ask", "no pregunta nada", "o nic nie pyta";
    NO_VIEW_RUNS_HERE = "it is no view: it runs here", "no es una vista: se ejecuta aquí", "to nie widok: działa tutaj";
    /// why Close view is dim: no view of that pane is open on this machine
    NOT_OPEN_HERE = "not open here", "no está abierto aquí", "nie jest tu otwarty";
    MACHINE_YOU_ARE_ON = "it is the machine you are on", "es el equipo en el que estás", "to komputer, na którym jesteś";
    /// WoL: Wake-on-LAN, as README.es.md names it; the long forms were cut at 45 columns
    NO_WAKE_ADDRESS = "no wake address", "sin dirección WoL", "brak adresu WoL";
    /// said at the bottom when a key needs a row and none is selected
    NOTHING_SELECTED = "nothing is selected", "no hay nada seleccionado", "nic nie jest zaznaczone";
    /// said at the bottom when the selected pane has closed meanwhile
    PANE_GONE = "that pane is gone", "ese panel ya no existe", "tego panelu już nie ma";

    PLAIN_TEXT = "Plain text · the pane", "Texto plano · el panel", "Zwykły tekst · panel";
    MARKDOWN_TRANSCRIPT = "Markdown transcript", "Transcripción en Markdown", "Zapis w Markdown";
    REBUILT_SCREEN = "Rebuilt screen · its colours", "Pantalla reconstruida · sus colores", "Odtworzony ekran · z kolorami";
    /// as wide as the English: at 45 columns the label column is no wider (the export submenu)
    VIEW_IN_TAB = "View it in a tab", "Verlo en pestaña", "Pokaż w karcie";
    COPY_MARKDOWN = "Copy as Markdown", "Copiar como Markdown", "Kopiuj jako Markdown";
    /// {0}: the host
    PANEL_FOR = "Panel for {0}", "Tablero de {0}", "Tablica dla {0}";
    /// {0}: the host
    NEW_SESSION_ON = "New session on {0}…", "Nueva sesión en {0}…", "Nowa sesja na {0}…";
    /// why New session is dim in the Host submenu
    NOT_ONLINE = "not online", "no está en línea", "nie jest online";
    WHAT_TO_DO = "What to do…", "Qué hacer…", "Co zrobić…";
    RETRY_NOW = "Retry now", "Reintentar ahora", "Ponów teraz";
    /// the Host submenu's item that checks the connection to that host
    DOCTOR = "Doctor", "Diagnóstico", "Diagnostyka";
    RENAME_ALIAS = "Rename (alias)…", "Renombrar (alias)…", "Zmień nazwę (alias)…";
    SHOW_IN_BAR = "Show in bar", "Mostrar en la barra", "Pokaż na pasku";
    HIDE_FROM_BAR = "Hide from bar", "Ocultar de la barra", "Ukryj na pasku";
    /// {0}: the host
    SETTINGS_FOR = "Settings for {0}…", "Ajustes de {0}…", "Ustawienia: {0}…";

    /// the export submenu's title: {0} the host, {1} the tab
    /// a tab's name makes it any width: cut at its end, it keeps what it exports and of which host
    EXPORT_TITLE [cut_ok] = " export {0} · {1} as ", " exportar {0} · {1} como ", " eksport {0} · {1} jako ";
    /// the Host submenu's title, after the host: its state (this machine)
    HERE = "here", "aquí", "tutaj";
    /// the Host submenu's title, after the host: its state
    ONLINE [same] = "online", "en línea", "online";
    /// the Host submenu's and the row menu's title, after the host or pane: its state
    RECONNECTING = "reconnecting", "reconectando", "ponowne łączenie";
    /// the Host submenu's and the row menu's title: its state (a login or key needs you)
    PERSON_MUST_FIX = "a person must fix it", "necesita que intervengas", "wymaga ręcznej interwencji";
    /// the Host submenu's and the row menu's title: its state (the host does not answer)
    OFF = "off", "apagado", "wyłączony";
    /// the row menu's title, after the pane: it is snoozed
    SNOOZED = "snoozed", "pospuesto", "odłożony";

    /// the selection's menu: the door's question for these tabs
    SEL_CLOSE = "Close…", "Cerrar…", "Zamknij…";
    SEL_RESTART = "Restart…", "Reiniciar…", "Uruchom ponownie…";
    /// the selection's menu: a line to type the group's name in
    SEL_PUT_IN_GROUP = "Put in group…", "Poner en grupo…", "Dodaj do grupy…";
    SEL_END = "End the selection", "Terminar la selección", "Zakończ zaznaczenie";
    /// the selection's menu: its tabs out of their groups, another machine's too
    SEL_TAKE_OUT = "Take out of the group";
    /// why Take out is dim
    NONE_IN_A_GROUP = "none of them is in a group";
    /// the selection's menu, over its items: {0} chosen rows of other machines, which only Mark seen, Snooze and the group items reach
    OTHERS_REACHED = "{0} of another machine left out but for Mark seen, Snooze and groups";
    /// the selection's Export as ▸
    AS_PLAIN_TEXT = "Plain text", "Texto plano", "Zwykły tekst";
    AS_ITS_COLOURS = "With its colours", "Con sus colores", "Z kolorami";
    /// why the selection's items are dim: no chosen row is this machine's
    NONE_OF_THIS_MACHINE = "no row of this machine: these act on its tabs", "ninguna fila de este equipo: actúan sobre sus pestañas", "żaden wiersz tego komputera: działają na jego kartach";
    NONE_OF_THEM_DONE = "none of them is done", "ninguna está hecha", "żaden nie jest zrobiony";
    NONE_OF_THEM_ASKS = "none of them asks", "ninguna pregunta", "żaden nie pyta";
    /// why Close… and Restart… are dim: {0} how many sessions the chosen tabs are in
    IN_SESSIONS = "in {0} sessions: it asks about one", "en {0} sesiones: pregunta por una", "w {0} sesjach: pyta o jedną";
    /// why Swap the two is dim: the two tabs are in different groups, and the bar orders by group first
    NOT_IN_ONE_GROUP = "not in one group";
    /// why Swap the two is dim; {0}: how many sessions the two tabs are in
    SWAP_SESSIONS = "in {0} sessions: tabs trade places in one";
    /// why Show side by side in one tab is dim; {0}: how many sessions the tabs are in
    SIDE_SESSIONS = "in {0} sessions: it joins one session's tabs";
    /// why a group's Rename… is dim: it has tabs on another machine, which the rename here would leave under the old name
    RENAME_FAR = "it has tabs on another machine too";
    /// the line where the joined group's name is typed; {0}: how many groups
    JOIN_LINE = "join {0} groups into";
    /// the line where the group's name is typed; {0}: how many tabs
    PUT_IN_GROUP_LINE = "put {0} in group", "poner {0} en el grupo", "dodaj {0} do grupy";
    /// the selection's menu's title; {0}: how many are chosen
    SEL_TITLE = " {0} selected ", " {0} seleccionadas ", " zaznaczone: {0} ";
    /// the selection's menu, over its items: {0} chosen rows of other machines that it leaves out
    OTHERS_LEFT_OUT = "{0} of another machine left out: these act on this machine's tabs", "{0} de otro equipo fuera: actúan sobre las pestañas de este", "{0} z innego komputera pominięte: działają na kartach tego";

    /// "label: why", when an item cannot be done (both are texts of this table); one text, so that a language can order them its way
    ITEM_WHY [same] = "{0}: {1}", "{0}: {1}", "{0}: {1}";
    /// the footer while the menu is open: ⏎ …
    DO_IT = "do it", "ejecutar", "wykonaj";
    /// the footer while the menu is open: ↑↓ …
    CHOOSE = "choose", "elegir", "wybierz";
    /// the footer while the menu is open: esc …
    BACK_TO_LIST = "back to the list", "a la lista", "wróć do listy";
    /// the footer while a submenu is open: esc …
    BACK_TO_MENU = "back to the menu", "al menú", "wróć do menu";
}
