//! The configuration keys' descriptions, drawn in the settings catalogue and beside a key wherever it is explained. English is the key's
//! own `doc`; the CLI keeps printing the English. Spanish: Spain, tú; Polish: a draft until a speaker reviews it.

crate::texts! {
    KEYS = "configuration keys (settings: a key's description line; the CLI prints the English)";

    /// settings, self: this machine's name; its machine.<name> table goes before everything but local
    SELF_NAME = "this machine's name; its machine.<name> table goes before everything but local", "el nombre de este equipo; su tabla machine.<name> va antes que todo salvo lo local", "nazwa tego komputera; jego tabela machine.<name> ma pierwszeństwo przed wszystkim oprócz local";
    /// settings, hosts: what ssh connects to: an alias of the ssh configuration or user@host
    HOSTS_NAME_SSH = "what ssh connects to: an alias of the ssh configuration or user@host", "a qué se conecta ssh: un alias de la configuración de ssh o user@host", "z czym łączy się ssh: alias z konfiguracji ssh lub user@host";
    /// settings: what an unset hosts.<name>.ssh amounts to
    HOSTS_NAME_SSH_UNSET = "the name", "el nombre", "nazwa";
    /// settings, hosts: the program that answers on that host
    HOSTS_NAME_AGENT = "the program that answers on that host", "el programa que responde en ese equipo", "program, który odpowiada na tym komputerze";
    /// settings, hosts: streamed: the agent is sent along with every call
    HOSTS_NAME_DELIVER = "streamed: the agent is sent along with every call", "streamed: el agente va con cada llamada", "streamed: agent jest wysyłany z każdym wywołaniem";
    /// settings, hosts: false: listed in the configuration, not asked
    HOSTS_NAME_ENABLED = "false: listed in the configuration, not asked", "false: aparece en la configuración, no se le pregunta", "false: widnieje w konfiguracji, nie jest pytany";
    /// settings, hosts: what the bar, the panel and the menus show for it; the name stays what commands use
    HOSTS_NAME_ALIAS = "what the bar, the panel and the menus show for it; the name stays what commands use", "lo que muestran la barra, el tablero y los menús; el nombre sigue siendo lo que usan las órdenes", "co pokazują pasek, tablica i menu; nazwa pozostaje tym, czego używają polecenia";
    /// settings: what an unset hosts.<name>.alias amounts to
    HOSTS_NAME_ALIAS_UNSET = "the name", "el nombre", "nazwa";
    /// settings, hosts: folders besides the login's home where New session may start one (their real paths, links followed)
    HOSTS_NAME_NEW_ROOTS = "folders besides the login's home where New session may start one (their real paths, links followed)", "carpetas además del home del usuario donde Nueva sesión puede iniciar una (sus rutas reales, siguiendo los enlaces)", "foldery oprócz katalogu domowego loginu, gdzie Nowa sesja może rozpocząć jedną (ich prawdziwe ścieżki, podążając za linkami)";
    /// settings: what an unset hosts.<name>.new_roots amounts to
    HOSTS_NAME_NEW_ROOTS_UNSET = "the login's home only", "solo el home del usuario", "tylko katalog domowy loginu";
    /// settings, hosts: false where the sync program does not run: none of its sessions is moved, Continue here is not offered for them
    HOSTS_NAME_SYNC = "false where the sync program does not run: none of its sessions is moved, Continue here is not offered for them";
    /// settings, hosts: the word the sync program's lease line names that machine by; Move here checks that machine holds the lease, then that it released it
    HOSTS_NAME_SYNC_NAME = "the sync program's word for that machine, as its lease line names the holder: Move here asks that it holds the session's lease, then that it released it";
    /// settings: what an unset hosts.<name>.sync_name amounts to
    HOSTS_NAME_SYNC_NAME_UNSET = "not set: Move here is not offered for its sessions";
    /// settings, tmux: the service keeps the bar's lines in the local tmux server
    TMUX_PUSH = "the service keeps the bar's lines in the local tmux server", "el servicio guarda las líneas de la barra en el servidor tmux local", "usługa przechowuje linie paska na lokalnym serwerze tmux";
    /// settings, tmux: the local tmux server's socket
    TMUX_SOCKET = "the local tmux server's socket", "el socket del servidor tmux local", "socket lokalnego serwera tmux";
    /// settings: what an unset tmux.socket amounts to
    TMUX_SOCKET_UNSET = "found as tmux would", "se encuentra como lo haría tmux", "znajdowane tak, jak zrobiłby to tmux";
    /// settings, panel: the panel's keys: default or vim
    PANEL_PRESET = "the panel's keys: default or vim", "las teclas del tablero: default o vim", "klawisze tablicy: default lub vim";
    /// settings, panel: the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%)
    PANEL_SIZE = "the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%)", "el popup del tablero, ancho x alto del cliente, en un cliente de 140 columnas o más (más estrecho: 96%x90%)", "okno podręczne tablicy, szerokość x wysokość klienta, w kliencie o 140 kolumnach lub więcej (węższy: 96%x90%)";
    /// settings, panel: lines of the selected pane under the panel's list; 0: none
    PANEL_PREVIEW_LINES = "lines of the selected pane under the panel's list; 0: none", "líneas del panel seleccionado bajo la lista del tablero; 0: ninguna", "linie wybranego panelu pod listą tablicy; 0: żadna";
    /// settings, panel: the panel lists panes with no agent in them too; off, it lists agents only
    PANEL_SHOW_SHELLS = "the panel lists panes with no agent in them too; off, it lists agents only", "el tablero lista también paneles sin agente; off, lista solo agentes", "tablica pokazuje też panele bez agenta; off, pokazuje tylko agentów";
    /// settings, panel: the rows of a group stand under its folder
    PANEL_GROUPS = "the rows of a group stand under its folder, which folds; off, every row is under its host", "las filas de un grupo van bajo su carpeta, que se pliega; off, cada fila va bajo su equipo", "wiersze grupy stoją pod jej folderem, który się zwija; off, każdy wiersz jest pod swoim komputerem";
    PANEL_BY_PROJECT_DEFAULT = "the panel opens with its rows by project (the folder's name, over every machine) rather than by machine; what p chose last wins at the start, and this setting changed wins over p";
    /// settings, panel: an asking row shows its agent's question; daneel asks and ls --json give it
    PANEL_ASK_TEXT = "an asking row shows the question its agent wrote, dim after its words; daneel asks and ls --json give it too; off, the question is shown nowhere";
    /// settings, panel: a key of the panel, or a list of them
    PANEL_KEY = "a key of the panel, or a list of them", "una tecla del tablero, o una lista de ellas", "klawisz tablicy lub ich lista";
    /// settings, keys: keys.prefix.panel
    KEYS_PREFIX_PANEL = "the key after tmux's prefix that opens the panel, or none";
    /// settings, keys: peek.keys.stop
    PEEK_KEYS_STOP = "the key that stops typing into a pane from Peek (Peek is read-only again), or none for a Peek that never types";
    /// settings, keys: peek.keys.stop when unset
    PEEK_KEYS_STOP_UNSET = "your tmux prefix (C-] when it has none)";
    /// settings, keys: keys.prefix.next
    KEYS_PREFIX_NEXT = "the key after tmux's prefix that goes to the next pane that asks for somebody, or none";
    /// settings, keys: keys.prefix.back
    KEYS_PREFIX_BACK = "the key after tmux's prefix that goes back to where next began, or none";
    /// settings, keys: keys.prefix.tab_menu
    KEYS_PREFIX_TAB_MENU = "the key after tmux's prefix that opens the tab menu, or none";
    /// settings, keys: keys.prefix.palette
    KEYS_PREFIX_PALETTE = "the key after tmux's prefix that opens the palette, or none";
    /// settings: what an unset panel.keys.open amounts to
    PANEL_KEYS_OPEN_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.down amounts to
    PANEL_KEYS_DOWN_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.up amounts to
    PANEL_KEYS_UP_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.page_down amounts to
    PANEL_KEYS_PAGE_DOWN_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.page_up amounts to
    PANEL_KEYS_PAGE_UP_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.first amounts to
    PANEL_KEYS_FIRST_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.last amounts to
    PANEL_KEYS_LAST_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.next_group amounts to
    PANEL_KEYS_NEXT_GROUP_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.prev_group amounts to
    PANEL_KEYS_PREV_GROUP_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.filter amounts to
    PANEL_KEYS_FILTER_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.by_project amounts to
    PANEL_KEYS_BY_PROJECT_UNSET = "the preset's";
    /// settings: what an unset panel.keys.state amounts to
    PANEL_KEYS_STATE_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.seen amounts to
    PANEL_KEYS_SEEN_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.snooze amounts to
    PANEL_KEYS_SNOOZE_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.help amounts to
    PANEL_KEYS_HELP_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.close amounts to
    PANEL_KEYS_CLOSE_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.menu amounts to
    PANEL_KEYS_MENU_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.rename amounts to
    PANEL_KEYS_RENAME_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.export amounts to
    PANEL_KEYS_EXPORT_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.copy_id amounts to
    PANEL_KEYS_COPY_ID_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.host amounts to
    PANEL_KEYS_HOST_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.close_view amounts to
    PANEL_KEYS_CLOSE_VIEW_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.missed amounts to
    PANEL_KEYS_MISSED_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.fork amounts to
    PANEL_KEYS_FORK_UNSET = "the preset's";
    /// settings: what an unset panel.keys.continue amounts to
    PANEL_KEYS_CONTINUE_UNSET = "the preset's";
    /// settings, panel keys: what an unset panel.keys.move amounts to
    PANEL_KEYS_MOVE_UNSET = "the preset's";
    /// settings: what an unset panel.keys.ended amounts to
    PANEL_KEYS_ENDED_UNSET = "the preset's";
    /// settings: what an unset panel.keys.new amounts to
    PANEL_KEYS_NEW_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.undo amounts to
    PANEL_KEYS_UNDO_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.fold amounts to
    PANEL_KEYS_FOLD_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.choose amounts to
    PANEL_KEYS_CHOOSE_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.choose_range amounts to
    PANEL_KEYS_CHOOSE_RANGE_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.choose_all amounts to
    PANEL_KEYS_CHOOSE_ALL_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.view amounts to
    PANEL_KEYS_VIEW_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.peek amounts to
    PANEL_KEYS_PEEK_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings: what an unset panel.keys.send_file amounts to
    PANEL_KEYS_SEND_FILE_UNSET = "the preset's", "las del preajuste", "z presetu";
    /// settings, poll: how often the hosts are asked
    POLL_INTERVAL_MS = "how often the hosts are asked", "cada cuánto se pregunta a los equipos", "jak często komputery są pytane";
    /// settings, poll: how long an answer may take
    POLL_TIMEOUT_MS = "how long an answer may take", "cuánto puede tardar una respuesta", "jak długo może trwać odpowiedź";
    /// settings, ssh: the ssh client
    SSH_PROGRAM = "the ssh client", "el cliente ssh", "klient ssh";
    /// settings, ssh: ssh -F: another ssh configuration
    SSH_CONFIG = "ssh -F: another ssh configuration", "ssh -F: otra configuración de ssh", "ssh -F: inna konfiguracja ssh";
    /// settings: what an unset ssh.config amounts to
    SSH_CONFIG_UNSET = "the user's own", "el propio del usuario", "własny użytkownika";
    /// settings, ssh: the key the service logs in with (absolute, no " or %)
    SSH_IDENTITY = "the key the service logs in with (absolute, no \" or %)", "la clave con la que inicia sesión el servicio (absoluta, sin \" ni %)", "klucz, którym loguje się usługa (bezwzględna ścieżka, bez \" ani %)";
    /// settings: what an unset ssh.identity amounts to
    SSH_IDENTITY_UNSET = "the user's keys", "las claves del usuario", "klucze użytkownika";
    SYNC_COMMAND = "the program that moves a session's files between machines, a lease-based sync program, spoken to by its lease and wrap-strict commands (one that never forks) for Continue here and by its wrap with --fork-session for Fork here, never through a shell";
    /// settings: what an unset sync.command amounts to
    SYNC_COMMAND_UNSET = "none: continuing and forking a session are off";
    /// settings, window: the program `daneel window` starts
    WINDOW_TERMINAL = "the terminal that daneel window starts: kitty, a program name or an absolute path; none: start nothing, say how to open one by hand";
    /// settings, window: the session `daneel window` attaches to
    WINDOW_SESSION = "the tmux session that daneel window attaches to, started if it is not there";
    /// settings: the tailscale program, asked whether a silent host is offline
    TAILSCALE_PROGRAM = "the tailscale command, asked after a host fails to answer whether that machine is offline: it is then said to be asleep or off";
    /// settings: what an unset tailscale.program amounts to
    TAILSCALE_PROGRAM_UNSET = "none: a host that does not answer is only retried";
    /// settings: the inbox server this machine reports its sessions to (docs/inbox.md)
    INBOX_URL = "the inbox server's base URL (https): this machine's service reports its agent sessions' states there, with the token of inbox.token_file";
    /// settings: what an unset inbox.url amounts to
    INBOX_URL_UNSET = "none: no inbox, nothing is sent";
    /// settings: the file with this machine's inbox token
    INBOX_TOKEN_FILE = "the file holding this machine's inbox token (0600, read at each call, never on a command line)";
    /// settings: what an unset inbox.token_file amounts to
    INBOX_TOKEN_FILE_UNSET = "none: needed with inbox.url";
    /// settings: whether the report names each session's window
    INBOX_REPORT_WINDOW = "whether the inbox report names each session's window (what its name says goes to the server)";
    /// settings: the one conversation whose pane may store a review on an open ask (daneel review)
    ASKS_REVIEWER = "the conversation id (Claude Code or OpenCode) whose pane may store a review on an open ask with daneel review, or role:NAME, the holder of that role of one holder: a note shown beside the ask, never an answer to it";
    /// settings: what an unset asks.reviewer amounts to
    ASKS_REVIEWER_UNSET = "none: no review is kept";
    /// settings: the role whose holder may restart another session in place (daneel restart)
    RESTART_BY = "role:NAME of a role of one holder, or a conversation id: that conversation's pane may restart another idle session in place with daneel restart (the same conversation resumed in the same pane); a person's Restart in the menus is not this";
    /// settings: what an unset restart.by amounts to
    RESTART_BY_UNSET = "none: no session is restarted in place";
    /// settings: the groups whose panes' asks the reviewer does not see (daneel asks says only how many)
    ASKS_PRIVATE_GROUPS = "the groups (as daneel group names them) whose panes' asks the reviewer, and a caller outside tmux, does not see: daneel asks says only how many; a tab is made private by its menu too";
    /// settings, roles: the role's mark on the pill and the panel's row
    ROLES_NAME_MARK = "the role's mark on the pill and on the panel's row: one or two cells, printable, no blank, # or %";
    /// settings: what an unset roles.<name>.mark amounts to
    ROLES_NAME_MARK_UNSET = "the name's first character";
    /// settings, roles: one holder over every machine, or many
    ROLES_NAME_HOLDERS = "one: a single session holds it over every machine, the newest assignment wins; many: any number of sessions";
    /// settings, roles: what the session is told at its next prompt when it gets the role
    ROLES_NAME_GAINED = "what the session is told at its next prompt when it gets the role (this machine's own text, never sent to another machine)";
    /// settings: what an unset roles.<name>.gained amounts to
    ROLES_NAME_GAINED_UNSET = "The person gave this session the role NAME in Daneel.";
    /// settings, roles: what the session is told at its next prompt when the role is taken from it
    ROLES_NAME_LOST = "what the session is told at its next prompt when the role is taken from it (this machine's own text)";
    /// settings: what an unset roles.<name>.lost amounts to
    ROLES_NAME_LOST_UNSET = "The person took the role NAME from this session in Daneel.";
    /// settings, roles: true: while on, the session gets only what a person types
    ROLES_NAME_HOLD = "true: while the role is on, Daneel types nothing into the session and its prompt hook refuses every prompt no person typed (other sessions' messages, scheduled prompts, task notifications)";
    /// settings, log: how much the service logs
    LOG_LEVEL = "how much the service logs", "cuánto registra el servicio", "jak dużo loguje usługa";
    /// settings, stale: a host silent this long is off (·); until then what it said holds (◐)
    STALE_AFTER_S = "a host silent this long is off (·); until then what it said holds (◐)", "un equipo en silencio tanto tiempo está apagado (·); hasta entonces vale lo que dijo (◐)", "komputer milczący tak długo jest wyłączony (·); do tego czasu obowiązuje to, co powiedział (◐)";
    /// settings, counts: what a stale host last said is in the counts
    COUNTS_STALE_HOSTS = "what a stale host last said is in the counts", "lo último que dijo un equipo obsoleto está en los recuentos", "liczniki mają ostatnie dane komputera, nawet gdy są stare";
    /// settings, snooze: how long snooze takes an ask off the queue (the panel's z, the tab menu)
    SNOOZE_MINUTES = "how long snooze takes an ask off the queue (the panel's z, the tab menu)", "cuánto tiempo posponer quita una petición de la cola (la z del tablero, el menú de la pestaña)", "jak długo odłożenie zdejmuje prośbę z kolejki (z tablicy, menu karty)";
    /// settings, next: how long after the last `daneel next` another one goes on with its chain (whatever key it is on, or none)
    NEXT_CHAIN_S = "how long after the last daneel next another one goes on with its chain, and back returns to where it began";
    /// settings, reconnect: a host that does not answer is tried again after this, then twice as long each time
    RECONNECT_MIN_S = "a host that does not answer is tried again after this, then twice as long each time", "un equipo que no responde se reintenta pasado este tiempo, y luego el doble de tiempo cada vez", "komputer, który nie odpowiada, jest ponawiany po tym czasie, potem za każdym razem dwa razy dłużej";
    /// settings, reconnect: the longest wait before a host that does not answer is tried again
    RECONNECT_MAX_S = "the longest wait before a host that does not answer is tried again", "la espera más larga antes de reintentar un equipo que no responde", "najdłuższe oczekiwanie, zanim komputer, który nie odpowiada, zostanie ponowiony";
    /// settings, reconnect: answering this long starts the waits over from reconnect.min_s
    RECONNECT_STABLE_S = "answering this long starts the waits over from reconnect.min_s", "responder durante este tiempo reinicia las esperas desde reconnect.min_s", "odpowiadanie przez taki czas zaczyna oczekiwania od nowa, od reconnect.min_s";
    /// settings, reconnect: a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files
    RECONNECT_PARKED_RECHECK_S = "a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files", "un equipo que necesita que intervengas (⚠) no se consulta; aun así se reintenta con esta frecuencia, y al momento tras Conectar ahora (C), un diagnóstico que lo alcance, una reanudación o un cambio de los archivos de ssh", "komputer wymagający ręcznej interwencji (⚠) nie jest odpytywany; mimo to jest ponawiany tak często, a natychmiast po Połącz teraz (C), diagnostyce, która do niego dotrze, wznowieniu lub zmianie plików ssh";
    /// settings, privacy: an export hides what looks like a secret; --no-redact does not, once
    PRIVACY_REDACT_EXPORT = "an export hides what looks like a secret; --no-redact does not, once", "una exportación oculta lo que parece un secreto; --no-redact no, una vez", "eksport ukrywa to, co wygląda na sekret; --no-redact nie, jednorazowo";
    /// settings, privacy: the palette keeps what was used, how often and how lately; false: nothing read or written
    PRIVACY_PALETTE_HISTORY = "the palette keeps what was used, how often and how lately; false: nothing read or written", "la paleta guarda lo usado, cuántas veces y cuándo fue la última; false: no se lee ni escribe nada", "paleta zapamiętuje, co było używane, jak często i jak niedawno; false: nic nie jest odczytywane ani zapisywane";
    /// settings, export: what an export is written as; --format once
    EXPORT_FORMAT = "what an export is written as; --format once", "en qué formato se escribe una exportación; --format una vez", "w jakim formacie zapisywany jest eksport; --format jednorazowo";
    /// settings, export: where exports go: an absolute path or one under ~/, made only yours
    EXPORT_DIR = "where exports go: an absolute path or one under ~/, made only yours", "adónde van las exportaciones: una ruta absoluta o una bajo ~/, hecha solo tuya", "dokąd trafiają eksporty: ścieżka bezwzględna albo pod ~/, dostępna tylko dla ciebie";
    /// settings: what an unset export.dir amounts to
    EXPORT_DIR_UNSET = "daneel in the downloads folder", "daneel en la carpeta de descargas", "daneel w folderze Pobrane";
    /// settings, bar: how many lines of tabs the bar may take; the wheel on the bar scrolls the rest
    BAR_ROWS_MAX = "how many lines of tabs the bar may take; the wheel scrolls the rest", "cuántas líneas de pestañas puede ocupar la barra; la rueda desplaza el resto", "ile linii kart może zająć pasek; resztę przewija kółko";
    /// settings, bar: how the groups of tabs are drawn: the name at the left, on a line of its own, or not at all
    BAR_GROUPS = "where a group of tabs is named: at its left (side), on a line of its own (header), or nowhere (off)", "dónde se nombra un grupo de pestañas: a su izquierda (side), en una línea propia (header) o en ningún sitio (off)", "gdzie widać nazwę grupy kart: z lewej (side), w osobnej linii (header) albo nigdzie (off)";
    /// settings, bar: the least width of a tab's cell; the columns follow from it
    BAR_CELL_MIN = "the least width of a tab, in cells; as many columns as fit", "el ancho mínimo de una pestaña, en celdas; tantas columnas como quepan", "najmniejsza szerokość karty w komórkach; tyle kolumn, ile się zmieści";
    /// settings, bar: how a tab of a group is coloured
    BAR_PILL_STYLE = "how a tab shows its group's colour: not (neutral), filled, at its ends (border); bare draws no ends", "cómo muestra una pestaña el color de su grupo: de ninguna forma (neutral), rellena o en los bordes (border); bare no dibuja bordes", "jak karta pokazuje kolor grupy: wcale (neutral), wypełniona, na końcach (border); bare nie rysuje końców";
    /// settings, bar: a tint under a whole group
    BAR_GROUP_BACKGROUND = "a tint of its colour under a whole group", "un tinte de su color bajo todo el grupo", "odcień koloru pod całą grupą";
    /// settings, bar: a contour around a group; only the pictures drawn under the text have one
    BAR_GROUP_BORDER = "a contour around each group, where the bar has pictures; text has none", "un contorno en torno a cada grupo, donde la barra tenga imágenes; el texto no lo tiene", "obwódka wokół każdej grupy, gdy pasek ma obrazki; w tekście jej nie ma";
    /// settings, bar: other machines' sessions as pills on this bar: every machine's, the machines of bar.remote.hosts, or none
    BAR_REMOTE_SHOW = "other machines' sessions as tabs on this bar: every machine's (all), those of bar.remote.hosts (chosen), or none (off)", "las sesiones de otras máquinas como pestañas en esta barra: las de todas (all), las de bar.remote.hosts (chosen) o ninguna (off)", "sesje innych maszyn jako karty na tym pasku: wszystkich (all), tych z bar.remote.hosts (chosen) albo żadnej (off)";
    /// settings, bar: the machines whose sessions bar.remote.show chosen shows
    BAR_REMOTE_HOSTS = "the machines whose sessions bar.remote.show = chosen puts on this bar", "las máquinas cuyas sesiones pone en esta barra bar.remote.show = chosen", "maszyny, których sesje bar.remote.show = chosen kładzie na tym pasku";
    /// settings, bar: the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way)
    BAR_COUNTS_FIXED = "the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way)", "los recuentos ocupan siempre sus 15 columnas, para que nada detrás se mueva; false: tan anchos como su texto (las líneas se maquetan para 15 de todas formas)", "liczniki zawsze zajmują swoje 15 kolumn, by nic za nimi się nie przesuwało; false: tak szerokie jak ich tekst (linie i tak są rozplanowane na 15)";
    /// settings, bar: a cut name shown whole under a resting pointer (nix/tmux/hover.nix)
    BAR_HOVER = "the pointer resting on a tab or a group name cut to fit shows it whole (our tmux only); each move over the bar then redraws it, about 5 ms with 30 tabs; false binds no move", "el puntero sobre una pestaña o un nombre de grupo cortado para caber lo muestra entero (solo con nuestro tmux); cada movimiento sobre la barra la vuelve a dibujar, unos 5 ms con 30 pestañas; false no asocia ningún movimiento", "kursor nad kartą lub nazwą grupy przyciętą, by się zmieściła, pokazuje ją całą (tylko z naszym tmux); każdy ruch nad paskiem rysuje go wtedy od nowa, około 5 ms przy 30 kartach; false nie wiąże żadnego ruchu";
    /// settings, bar: the key strip (nix/tmux/bar.nix: in the hosts line's lead, only while the client is in the prefix table, so not while a
    /// press on a tab is held, which is in the drag's table)
    BAR_KEY_STRIP = "after the prefix key, until the next one, the hosts line says what comes next; not while a tab is held";
    /// settings, bar: the hosts line ends with this machine's name and the time
    BAR_CLOCK = "the hosts line ends with this machine's name and the time", "la línea de equipos termina con el nombre de este equipo y la hora", "linia komputerów kończy się nazwą tego komputera i godziną";
    /// settings, bar: the current tab shows how much context its agent has used
    BAR_CTX_SHOW = "the current tab shows how much context its agent has used", "la pestaña actual muestra cuánto contexto ha usado su agente", "bieżąca karta pokazuje, ile kontekstu użył jej agent";
    BAR_LIMITS_WARN_PCT = "from this many percent a window of the plan's limits (5h, 7d, after this machine's chip) is shown in yellow";
    /// settings, bar: from this many percent the context is shown in yellow
    BAR_CTX_WARN_PCT = "from this many percent the context is shown in yellow", "a partir de este porcentaje el contexto se muestra en amarillo", "od tego procentu kontekst jest pokazywany na żółto";
    /// settings, away: how long the line of what happened while you were away stays
    AWAY_SHOW_S = "how long the line of what happened while you were away stays", "cuánto tiempo se queda la línea de lo ocurrido mientras estabas fuera", "jak długo pozostaje linia tego, co się działo, gdy cię nie było";
    /// settings, mouse: a click on a count opens the panel with only those; off: nothing
    MOUSE_COUNTS_CLICK = "a click on a count opens the panel with only those; off: nothing", "un clic en un recuento abre el tablero solo con esos; off: nada", "klik na licznik otwiera tablicę tylko z nimi; off: nic";
    /// settings, mouse: a right click on a tab opens Daneel's tab menu; false: tmux's own
    MOUSE_RIGHT_CLICK_MENU = "a right click on a tab opens Daneel's tab menu; false: tmux's own", "un clic derecho en una pestaña abre el menú de pestaña de Daneel; false: el propio de tmux", "prawy klik na kartę otwiera menu karty Daneela; false: własne tmux";
    /// settings, mouse: a double click on a tab renames it; off: nothing
    MOUSE_DOUBLE_CLICK = "a double click on a tab renames it; off: nothing", "un doble clic en una pestaña la renombra; off: nada", "podwójny klik na kartę zmienia jej nazwę; off: nic";
    /// settings, mouse: whether Ctrl or Alt takes one tab; the other takes the range
    MOUSE_SELECT_ONE = "the click on the bar that chooses a tab or takes it out; the other one takes all up to it, as Shift does", "el clic en la barra que elige una pestaña o la quita; el otro toma todas hasta ella, como Shift", "które kliknięcie na pasku wybiera kartę lub ją usuwa; drugie bierze wszystkie do niej, tak jak Shift";
    /// settings, mouse: a tab can be dragged; false: a press on it does what tmux does
    MOUSE_DRAG_ENABLED = "a tab can be dragged; false: a press on it does what tmux does", "una pestaña se puede arrastrar; false: pulsarla hace lo que hace tmux", "kartę można przeciągać; false: naciśnięcie robi to, co robi tmux";
    /// settings, away: the line of what happened while you were away
    AWAY_ENABLED = "the line of what happened while you were away", "la línea de lo ocurrido mientras estabas fuera", "linia tego, co się działo, gdy cię nie było";
    /// settings, mouse: how many cells a press on a tab moves before it is a drag
    MOUSE_DRAG_THRESHOLD_CELLS = "how many cells a press on a tab moves before it is a drag", "cuántas celdas se mueve una pulsación en una pestaña antes de ser un arrastre", "o ile komórek przesunie się naciśnięcie na karcie, zanim stanie się przeciąganiem";
    /// settings, mouse: the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps
    MOUSE_DRAG_EDGE_PCT = "the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps", "la parte exterior de un panel, en porcentaje, donde soltar lo divide por ese borde; el centro intercambia", "zewnętrzna część panelu, w procentach, gdzie upuszczenie dzieli go przy tej krawędzi; środek zamienia";
    /// settings, mouse: how long a dragged tab rests on another before a drop is for that one
    MOUSE_DRAG_DWELL_MS = "how long a dragged tab rests on another before a drop is for that one", "cuánto descansa una pestaña arrastrada sobre otra antes de que soltar sea para esa", "jak długo przeciągana karta spoczywa na innej, zanim upuszczenie będzie dla tej";
    /// settings, ui: every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame
    UI_MOTION = "every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame", "todos los efectos; reduced: nada se mueve; off: sin decoración temporizada. Cada uno termina en el mismo fotograma estático", "wszystkie efekty; reduced: nic się nie porusza; off: bez dekoracji czasowej. Każdy kończy się tą samą statyczną klatką";
    /// settings, ui (offered nowhere since 2026-12-23: config get ui.lang tells it): the language drawn; es and pl are unreviewed drafts
    UI_LANG = "the language drawn: en; es and pl are unreviewed drafts, and auto is English";
    /// settings, theme: the colour set; each token below replaces one of its colours
    THEME_NAME = "the colour set; each token below replaces one of its colours", "el conjunto de colores; cada token de abajo reemplaza uno de sus colores", "zestaw kolorów; każdy token poniżej zastępuje jeden z jego kolorów";
    /// settings, theme: on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws
    THEME_NO_COLOR = "on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws", "on: sin color, solo peso y marcas, en el dibujo propio de daneel; la barra y los menús son de tmux: del módulo de Nix. auto: cuando NO_COLOR está definido en el entorno del proceso que dibuja", "on: bez kolorów, tylko waga i znaki, we własnym rysowaniu daneela; pasek i menu należą do tmux: do modułu Nix. auto: gdy NO_COLOR jest ustawione w środowisku procesu, który rysuje";
    /// settings, theme: ascii: plain characters for the marks
    THEME_GLYPHS = "ascii: plain characters for the marks", "ascii: caracteres simples para las marcas", "ascii: zwykłe znaki dla oznaczeń";
    /// settings, theme: what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing
    THEME_CONTRAST = "what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing", "qué hace un token por debajo de 4.5 sobre su fondo: warn avisa en el diagnóstico y en `theme check`; refuse rechaza la configuración; off: nada", "co robi token poniżej 4.5 na swoim tle: warn ostrzega w diagnostyce i w `theme check`; refuse odrzuca konfigurację; off: nic";
    /// settings, theme: terminal ground
    THEME_TOKENS_GROUND = "terminal ground", "fondo del terminal", "tło terminala";
    /// settings: what an unset theme.tokens.ground amounts to
    THEME_TOKENS_GROUND_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: the bar
    THEME_TOKENS_STATUS = "the bar", "la barra", "pasek";
    /// settings: what an unset theme.tokens.status amounts to
    THEME_TOKENS_STATUS_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: text
    THEME_TOKENS_TEXT = "text", "texto", "tekst";
    /// settings: what an unset theme.tokens.text amounts to
    THEME_TOKENS_TEXT_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: secondary text
    THEME_TOKENS_DIM = "secondary text", "texto secundario", "tekst drugorzędny";
    /// settings: what an unset theme.tokens.dim amounts to
    THEME_TOKENS_DIM_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: selected, this tab
    THEME_TOKENS_ACTIVE = "selected, this tab", "seleccionado, esta pestaña", "wybrana, ta karta";
    /// settings: what an unset theme.tokens.active amounts to
    THEME_TOKENS_ACTIVE_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: daneel's own
    THEME_TOKENS_UI = "daneel's own", "lo propio de daneel", "własne daneela";
    /// settings: what an unset theme.tokens.ui amounts to
    THEME_TOKENS_UI_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: host names
    THEME_TOKENS_HOST = "host names", "nombres de equipos", "nazwy komputerów";
    /// settings: what an unset theme.tokens.host amounts to
    THEME_TOKENS_HOST_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: asks
    THEME_TOKENS_ASKS = "asks", "pregunta", "pyta";
    /// settings: what an unset theme.tokens.asks amounts to
    THEME_TOKENS_ASKS_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: error
    THEME_TOKENS_ERROR [same] = "error", "error", "błąd";
    /// settings: what an unset theme.tokens.error amounts to
    THEME_TOKENS_ERROR_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: done
    THEME_TOKENS_DONE = "done", "hecho", "zrobione";
    /// settings: what an unset theme.tokens.done amounts to
    THEME_TOKENS_DONE_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: working
    THEME_TOKENS_WORKING = "working", "en curso", "pracuje";
    /// settings: what an unset theme.tokens.working amounts to
    THEME_TOKENS_WORKING_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: a pill
    THEME_TOKENS_PILL = "a pill", "una píldora", "pigułka";
    /// settings: what an unset theme.tokens.pill amounts to
    THEME_TOKENS_PILL_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: the counts pill
    THEME_TOKENS_COUNTS = "the counts pill", "la píldora de recuentos", "pigułka liczników";
    /// settings: what an unset theme.tokens.counts amounts to
    THEME_TOKENS_COUNTS_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: hosts-line chip
    THEME_TOKENS_HOST_CHIP = "hosts-line chip", "ficha de la línea de equipos", "czip linii komputerów";
    /// settings: what an unset theme.tokens.host_chip amounts to
    THEME_TOKENS_HOST_CHIP_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: host tag in a pill
    THEME_TOKENS_HOST_TAG = "host tag in a pill", "etiqueta de equipo en una píldora", "znacznik komputera w pigułce";
    /// settings: what an unset theme.tokens.host_tag amounts to
    THEME_TOKENS_HOST_TAG_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: popup title
    THEME_TOKENS_TITLE = "popup title", "título del popup", "tytuł okna podręcznego";
    /// settings: what an unset theme.tokens.title amounts to
    THEME_TOKENS_TITLE_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: popup ground
    THEME_TOKENS_PANEL = "popup ground", "fondo del popup", "tło okna podręcznego";
    /// settings: what an unset theme.tokens.panel amounts to
    THEME_TOKENS_PANEL_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: selected row
    THEME_TOKENS_SELECTED = "selected row", "fila seleccionada", "wybrany wiersz";
    /// settings: what an unset theme.tokens.selected amounts to
    THEME_TOKENS_SELECTED_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: preview pane
    THEME_TOKENS_PREVIEW = "preview pane", "panel de vista previa", "panel podglądu";
    /// settings: what an unset theme.tokens.preview amounts to
    THEME_TOKENS_PREVIEW_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: rules; not contrast-checked, it is no ground for text
    THEME_TOKENS_LINE = "rules; not contrast-checked, it is no ground for text", "líneas; sin comprobación de contraste, no es fondo para texto", "linie; bez sprawdzania kontrastu, to nie tło dla tekstu";
    /// settings: what an unset theme.tokens.line amounts to
    THEME_TOKENS_LINE_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, theme: the colour of a group of tabs in the bar, one of eight, given automatically or chosen
    THEME_TOKENS_GROUP = "a colour of the bar's groups of tabs", "un color de los grupos de pestañas de la barra", "kolor grup kart na pasku";
    /// settings: what an unset theme.tokens.group_N amounts to
    THEME_TOKENS_GROUP_UNSET = "the theme's", "el del tema", "z motywu";
    /// settings, notify: where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither
    NOTIFY_PROVIDERS = "where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither", "dónde se dice lo que te espera: el aviso en la línea de equipos, la notificación del escritorio (notify-send); none: ninguno", "gdzie mówi się to, co na ciebie czeka: komunikat na linii komputerów, powiadomienie pulpitu (notify-send); none: żadne";
    /// settings, notify: what is said outside tmux; done only when no client shows that window
    NOTIFY_ON = "what is said outside tmux; done only when no client shows that window", "qué se dice fuera de tmux; done solo cuando ningún cliente muestra esa ventana", "co jest mówione poza tmux; done tylko wtedy, gdy żaden klient nie pokazuje tego okna";
    /// settings, notify: how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll)
    NOTIFY_DELAY_S = "how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll)", "cuánto espera algo antes de decirse, y se vuelve a leer entonces: si se responde dentro, no se envía nada (se comprueba en cada consulta)", "jak długo coś czeka, zanim zostanie powiedziane, i jest wtedy ponownie odczytane: odpowiedź w tym czasie, nic nie jest wysyłane (sprawdzane przy każdym odpycie)";
    /// settings, notify: a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long
    NOTIFY_AWAY_S = "a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long", "se avisa al escritorio de un equipo mientras uno de sus clientes está conectado y su terminal perdió el foco, o se usó dentro de este tiempo", "pulpit komputera jest powiadamiany, gdy jeden z jego klientów jest podłączony i jego terminal stracił fokus, albo był używany w ciągu tego czasu";
    /// settings, notify: how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new)
    NOTIFY_GROUP_S = "how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new)", "cuánto tiempo una notificación admite nuevos elementos reemplazándose: después, un elemento nuevo se muestra como notificación nueva (0: siempre nueva)", "jak długo powiadomienie przyjmuje nowe elementy, zastępując siebie: po tym czasie nowy element jest pokazywany jako nowe powiadomienie (0: zawsze nowe)";
    /// settings, notify: the least between a notification that told finished sessions and the next one for finished sessions alone: they are collected meanwhile, an ask or error never waits (0: each as it comes)
    NOTIFY_DONE_GROUP_S = "the least between a notification that told finished sessions and the next one for finished sessions alone: they are collected meanwhile, an ask or error never waits (0: each as it comes)", "el mínimo entre una notificación que dijo sesiones terminadas y la siguiente solo de sesiones terminadas: mientras tanto se reúnen, una pregunta o un error nunca espera (0: cada una al llegar)", "najmniej między powiadomieniem o zakończonych sesjach a następnym tylko o zakończonych: w tym czasie są zbierane, pytanie ani błąd nigdy nie czeka (0: każda od razu)";
    /// settings, notify: HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end
    NOTIFY_QUIET_HOURS = "HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end", "HH:MM-HH:MM de la hora de este equipo en que el escritorio permanece en silencio (el aviso y el tablero no); lo que siga esperando se dice al terminar", "HH:MM-HH:MM czasu tego komputera, gdy pulpit milczy (komunikat i tablica nie); to, co nadal czeka, zostaje powiedziane, gdy się kończą";
    /// settings, notify: what is said through quiet hours anyway
    NOTIFY_QUIET_ALLOW = "what is said through quiet hours anyway", "qué se dice durante las horas de silencio de todas formas", "co jest mówione mimo godzin ciszy";
    /// settings, notify: how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠)
    NOTIFY_TOAST_FAILURE_S = "how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠)", "cuánto tiempo se muestra un aviso en la línea de equipos: tu acción falló, o un equipo necesita a una persona (✗ ⚠)", "jak długo komunikat jest pokazywany na linii komputerów: twoja akcja się nie powiodła albo komputer potrzebuje człowieka (✗ ⚠)";
    /// settings, notify: how long a toast is shown on the hosts line: a host drops or comes back (◐ ●)
    NOTIFY_TOAST_HOST_S = "how long a toast is shown on the hosts line: a host drops or comes back (◐ ●)", "cuánto tiempo se muestra un aviso en la línea de equipos: un equipo se cae o vuelve (◐ ●)", "jak długo komunikat jest pokazywany na linii komputerów: komputer odpada lub wraca (◐ ●)";
    /// settings, notify: how long a toast is shown on the hosts line: what you just did (◆)
    NOTIFY_TOAST_RESULT_S = "how long a toast is shown on the hosts line: what you just did (◆)", "cuánto tiempo se muestra un aviso en la línea de equipos: lo que acabas de hacer (◆)", "jak długo komunikat jest pokazywany na linii komputerów: to, co właśnie zostało zrobione (◆)";
    /// settings, notify: how long a toast is shown on the hosts line: a hint (?)
    NOTIFY_TOAST_HINT_S = "how long a toast is shown on the hosts line: a hint (?)", "cuánto tiempo se muestra un aviso en la línea de equipos: una pista (?)", "jak długo komunikat jest pokazywany na linii komputerów: podpowiedź (?)";
    /// settings, motion: how long a dropped tab stays in the drag's colour; 0: not at all
    MOTION_DROP_FLASH_MS = "how long a dropped tab stays in the drag's colour; 0: not at all", "cuánto tiempo una pestaña soltada se queda en el color del arrastre; 0: nada", "jak długo upuszczona karta pozostaje w kolorze przeciągania; 0: wcale";
}
