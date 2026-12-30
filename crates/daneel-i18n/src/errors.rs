//! What went wrong, by error code: the words a drawn surface shows for an error in the chosen language. `en` is each code's own `doc`
//! (daneel-core's `codes!` names its entry here, and a core test holds them equal); the CLI keeps printing the English message.
//! Spanish: Spain, tú; Polish: a draft until a speaker reviews it.

crate::texts! {
    ERRORS = "error lines (panel, settings, setup, new session, tabs: what went wrong)";

    UNKNOWN_COMMAND = "no such command", "no existe esa orden", "nie ma takiego polecenia";
    USAGE = "wrong arguments", "argumentos incorrectos", "nieprawidłowe argumenty";
    CONFIG_MISSING = "no configuration file", "no hay archivo de configuración", "brak pliku konfiguracji";
    CONFIG_READ = "a configuration file cannot be read", "no se puede leer un archivo de configuración", "nie można odczytać pliku konfiguracji";
    CONFIG_SYNTAX = "a configuration file cannot be parsed", "no se puede interpretar un archivo de configuración", "nie można przetworzyć pliku konfiguracji";
    CONFIG_INVALID = "a configuration value is wrong", "un valor de la configuración no es válido", "wartość w konfiguracji jest nieprawidłowa";
    CONFIG_WRITE = "the configuration cannot be written", "no se puede escribir la configuración", "nie można zapisać konfiguracji";
    MANAGED_FILE = "the configuration file is somebody else's to write", "el archivo de configuración lo escribe otro programa", "plik konfiguracji zapisuje inny program";
    NO_HOSTS = "the configuration has no enabled hosts", "la configuración no tiene equipos activos", "konfiguracja nie ma włączonych komputerów";
    SPAWN = "an external program could not be started", "no se pudo iniciar un programa externo", "nie udało się uruchomić zewnętrznego programu";
    HOST_KEY_UNKNOWN = "the host's SSH key is not in known_hosts", "la clave SSH del equipo no está en known_hosts", "klucza SSH komputera nie ma w known_hosts";
    /// what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview
    HOST_KEY_CHANGED = "the host's SSH key is not the known one", "la clave SSH del equipo no es la conocida", "klucz SSH komputera nie jest znanym kluczem";
    /// what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview
    HOST_AUTH = "the host refused the SSH login", "el equipo rechazó el inicio de sesión SSH", "komputer odrzucił logowanie SSH";
    /// what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview
    HOST_UNREACHABLE = "the SSH connection failed", "falló la conexión SSH", "połączenie SSH nie powiodło się";
    /// what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview
    HOST_TIMEOUT = "the host did not answer in time", "el equipo no respondió a tiempo", "komputer nie odpowiedział na czas";
    AGENT_MISSING = "daneel-agent is not installed on the host", "daneel-agent no está instalado en el equipo", "daneel-agent nie jest zainstalowany na komputerze";
    AGENT_PROTOCOL = "the agent's answer is not understood", "no se entiende la respuesta del agente", "odpowiedź agenta jest niezrozumiała";
    AGENT_ERROR = "the agent reported an error", "el agente informó de un error", "agent zgłosił błąd";
    /// what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview
    TMUX_DOWN = "no tmux server is running on the host", "no hay ningún servidor tmux en marcha en el equipo", "na komputerze nie działa żaden serwer tmux";
    NO_RUNTIME_DIR = "XDG_RUNTIME_DIR is not set", "XDG_RUNTIME_DIR no está definido", "XDG_RUNTIME_DIR nie jest ustawiony";
    ALREADY_RUNNING = "the client service is already running", "el servicio cliente ya está en marcha", "usługa klienta już działa";
    UNKNOWN = "the client service does not know", "el servicio cliente no lo sabe", "usługa klienta tego nie wie";
    NO_SERVICE = "no client service is running, or it does not answer", "no hay servicio cliente en marcha, o no responde", "usługa klienta nie działa lub nie odpowiada";
    NO_TERMINAL = "there is no terminal to draw in", "no hay terminal donde dibujar", "nie ma terminala do rysowania";
    OUTPUT = "the output could not be written", "no se pudo escribir la salida", "nie udało się zapisać wyjścia";
    CODE_PANE_GONE = "the pane, or its tmux server, is gone", "el panel, o su servidor tmux, ya no está", "panelu lub jego serwera tmux już nie ma";
    TOO_LARGE = "more than can be taken at once", "más de lo que cabe de una vez", "więcej, niż można przyjąć naraz";
    FILE_EXISTS = "the file is already there, and nothing is overwritten", "el archivo ya existe, y no se sobrescribe nada", "plik już istnieje i nic nie zostaje nadpisane";
    FILE_WRITE = "a file cannot be written", "no se puede escribir un archivo", "nie można zapisać pliku";
    FOLDER_NOT_PRIVATE = "the folder is not one that only you can use", "la carpeta no es solo tuya", "folder nie jest dostępny tylko dla ciebie";
    NAME_TAKEN = "a window of that name is already there", "ya hay una ventana con ese nombre", "okno o tej nazwie już istnieje";
    FOLDER_MISSING = "the folder does not exist there, and daneel never creates one", "la carpeta no existe allí, y daneel nunca crea ninguna", "folder tam nie istnieje, a daneel nigdy go nie tworzy";
    OUTSIDE_HOME = "the folder is not in the home of that host's login, where daneel starts sessions", "la carpeta no está en el home del usuario de ese equipo, donde daneel inicia las sesiones", "folder nie leży w katalogu domowym loginu na tym komputerze, gdzie daneel uruchamia sesje";
    PROGRAM_MISSING = "the program is not on that host's PATH", "el programa no está en el PATH de ese equipo", "programu nie ma w PATH tego komputera";
    NOT_PASTED = "nothing was pasted: the pane is not an agent at its prompt";
    TIMEOUT = "what was waited for did not come in time";
    NOT_REVIEWER = "only the pane of the conversation that asks.reviewer names may review an ask";
    NO_ASK = "that pane has no open ask";
    NOT_RESTARTER = "only the pane restart.by names (its role's confirmed holder, or that conversation) may restart another session in place";
    RESTART_STOPPED = "the restart stopped after Claude was ended, or came back changed: a person looks at the pane, then daneel restart clear";
    RESTART_REFUSED = "that session is not restarted in place now: one of its checks refuses it (daneel restart --dry-run says which)";
    PRIVATE_REFUSED = "only a shell's pane of this machine may take a private mark off or see the marks";
    WAITED_NOT_KNOWN = "what was waited on can no longer be known: its host stopped answering, its pane closed or its terminal server changed";
}

crate::texts! {
    SAYS = "error lines: what to do (after what went wrong)";

    /// configuration words (deliver = "installed") stay as they are typed
    INSTALL_AGENT_SET_DELIVER = "install the agent on that host and set deliver = \"installed\"", "instala el agente en ese equipo y pon deliver = \"installed\"", "zainstaluj agenta na tym komputerze i ustaw deliver = \"installed\"";
    /// {0}: the host
    INSTALL_AGENT_OR_STREAM = "install daneel-agent there (same version as here); or set hosts.{0}.deliver = \"streamed\" where you log in with your own key, not ssh.identity's (streamed, a key must be allowed to run anything)", "instala daneel-agent allí (la misma versión que aquí); o pon hosts.{0}.deliver = \"streamed\" donde entres con tu propia clave, no con la de ssh.identity (con streamed, una clave tiene que poder ejecutar cualquier cosa)", "zainstaluj tam daneel-agent (tę samą wersję co tutaj); albo ustaw hosts.{0}.deliver = \"streamed\" tam, gdzie logujesz się własnym kluczem, nie kluczem z ssh.identity (przy streamed klucz musi móc uruchamiać wszystko)";
    /// {0}: the host, {1}: this daneel's version
    UPDATE_AGENT_ON = "update daneel-agent on {0} to {1}, the version of daneel here", "actualiza daneel-agent en {0} a la {1}, la versión de daneel de aquí", "zaktualizuj daneel-agent na {0} do {1}, wersji daneel tutaj";
    /// {0}: the host, {1}: the protocol its agent speaks
    UPDATE_DANEEL_HERE = "update daneel here to the version of {0}'s daneel-agent: it speaks protocol {1}", "actualiza daneel aquí a la versión del daneel-agent de {0}: habla el protocolo {1}", "zaktualizuj daneel tutaj do wersji daneel-agent z {0}: używa protokołu {1}";
    INSTALL_AGENT_BESIDE = "install daneel-agent beside daneel, of the same version", "instala daneel-agent junto a daneel, de la misma versión", "zainstaluj daneel-agent obok daneel, w tej samej wersji";
    /// {0}: a program by name (ssh), {1}: the setting that names it (ssh.program)
    SET_PROGRAM_PATH = "{0} is not on this PATH (a click, a key or a popup has the tmux server's, not a shell's): set {1} to its full path", "{0} no está en este PATH (un clic, una tecla o una ventana emergente tienen el del servidor de tmux, no el de una shell): pon en {1} su ruta completa", "{0} nie ma w tym PATH (kliknięcie, klawisz albo okienko mają PATH serwera tmux, nie powłoki): ustaw w {1} jego pełną ścieżkę";
    /// {0}: a program by name that has no setting of its own (tmux)
    ON_SERVER_PATH = "{0} is not on this PATH (a click, a key or a popup has the tmux server's, not a shell's): add its folder to the PATH the tmux server starts with", "{0} no está en este PATH (un clic, una tecla o una ventana emergente tienen el del servidor de tmux, no el de una shell): añade su carpeta al PATH con el que arranca el servidor de tmux", "{0} nie ma w tym PATH (kliknięcie, klawisz albo okienko mają PATH serwera tmux, nie powłoki): dodaj jego folder do PATH, z którym startuje serwer tmux";
    KEY_CHANGED = "find out why the key changed before trusting it, then replace it in known_hosts", "averigua por qué cambió la clave antes de confiar en ella, y después sustitúyela en known_hosts", "ustal, dlaczego klucz się zmienił, zanim mu zaufasz, a potem zastąp go w known_hosts";
    KEY_REVOKED = "do not use the host until you know why its key was revoked", "no uses el equipo hasta saber por qué se revocó su clave", "nie używaj komputera, dopóki nie wiesz, dlaczego jego klucz unieważniono";
    KEY_UNKNOWN = "check the key's fingerprint and add it to known_hosts", "comprueba la huella de la clave y añádela a known_hosts", "sprawdź odcisk klucza i dodaj go do known_hosts";
    AUTHORISE_KEY = "authorise this machine's SSH key on the host", "autoriza la clave SSH de este equipo en el otro equipo", "autoryzuj klucz SSH tego komputera na drugim komputerze";
    /// {0}: the host
    START_TMUX_ON = "start tmux on {0}", "inicia tmux en {0}", "uruchom tmux na {0}";
    /// {0}: the host
    INSTALL_TMUX_ON = "install tmux on {0}", "instala tmux en {0}", "zainstaluj tmux na {0}";
    /// settings: an Apply that sets machine keys and unsets self.name; "(E)" is the key that overrides
    MACHINE_KEYS_FIRST = "apply the machine keys before taking the name out, or set them in local.toml (E)", "aplica los ajustes del equipo antes de quitar el nombre, o ponlos en local.toml (E)", "zastosuj ustawienia komputera przed usunięciem nazwy albo ustaw je w local.toml (E)";
    /// settings: a machine key while self.name is not set ("General" is the settings section)
    NAME_THIS_MACHINE = "give this machine a name (General, self.name), or override it here in local.toml (E)", "dale un nombre a este equipo (General, self.name), o sobrescríbelo aquí en local.toml (E)", "nadaj temu komputerowi nazwę (General, self.name) albo nadpisz to tutaj w local.toml (E)";
    /// the command line's (config set, config import), and the setup popup's import: the options stay as they are typed
    SET_NAME_OR_SCOPE = "set self.name in local.toml, or use --scope shared or local", "define self.name en local.toml, o usa --scope shared o local", "ustaw self.name w local.toml albo użyj --scope shared lub local";
    /// a local.json beside local.toml
    MOVE_INTO_LOCAL = "move what it says into local.toml", "pasa su contenido a local.toml", "przenieś jego zawartość do local.toml";
    /// settings: a file Home Manager links; y is the key that copies the line
    SET_IN_HOME_MANAGER = "set it in Home Manager (programs.daneel.settings; y copies the line), or override it here in local.toml (E)", "ponlo en Home Manager (programs.daneel.settings; y copia la línea), o sobrescríbelo aquí en local.toml (E)", "ustaw to w Home Manager (programs.daneel.settings; y kopiuje wiersz) albo nadpisz to tutaj w local.toml (E)";
    /// settings: a config.json beside config.toml, written by somebody else
    CHANGE_THERE_OR_LOCAL = "change it there, or override it here in local.toml (E)", "cámbialo allí, o sobrescríbelo aquí en local.toml (E)", "zmień to tam albo nadpisz to tutaj w local.toml (E)";
    /// the command line's and the setup popup's: a config.json beside config.toml
    CHANGE_THERE_OR_SCOPE = "change it there, or use --scope local", "cámbialo allí, o usa --scope local", "zmień to tam albo użyj --scope local";
    /// a file that is a link something else writes
    CHANGE_THERE = "change it there", "cámbialo allí", "zmień to tam";
    /// {0}: the line Home Manager would need and the command for this machine alone, made by the command line (configuration words)
    NIX_LINE [same] = "{0}", "{0}", "{0}";
    /// export: the folder exports go to is not private; {0}: the folder
    MAKE_PRIVATE = "make it one: chmod 700 {0}", "hazla así: chmod 700 {0}", "zrób to: chmod 700 {0}";
    /// export: 99 files of that name are there
    MOVE_SOME_AWAY = "move some of them away", "mueve algunos a otro sitio", "przenieś część z nich gdzie indziej";
    /// export: the file is there already
    ANOTHER_NAME = "choose another name, or move that file away", "elige otro nombre, o mueve ese archivo a otro sitio", "wybierz inną nazwę albo przenieś ten plik gdzie indziej";
    /// a view's tab: its pane was not found again; {0}: why the view ended (the English message)
    NOT_FOUND_AGAIN = "{0} · no one pane there is that one by its agent's session or its window's name · r looks again", "{0} · allí ningún panel es ese, ni por la sesión de su agente ni por el nombre de su ventana · r vuelve a buscar", "{0} · żaden panel tam nie jest tym ani po sesji agenta, ani po nazwie okna · r szuka ponownie";
    /// a view's tab: found again, but the tab cannot start it
    NOT_STARTED_AS_VIEW = "this pane was not started as that view (a `daneel view` typed in a shell, say), so it is not started again as another one · open that pane from the panel", "este panel no se inició como esa vista (un `daneel view` escrito en una shell, por ejemplo), así que no se reinicia como otra · abre ese panel desde el tablero", "ten panel nie został uruchomiony jako ten widok (np. `daneel view` wpisany w powłoce), więc nie zostanie uruchomiony ponownie jako inny · otwórz ten panel z tablicy";
    /// a view's tab: its tmux does not say whether it is View only; r and Enter are keys
    TRY_AGAIN_OR_CLOSE = "r tries again · Enter closes this", "r lo intenta de nuevo · Enter cierra esto", "r próbuje ponownie · Enter zamyka to";
    /// setup: Home Manager writes the configuration, and the lines for it were shown
    LINES_SHOWN = "the lines to add were shown: put them there, then daneel doctor", "ya se mostraron las líneas que añadir: ponlas allí y después daneel doctor", "pokazano wiersze do dodania: wstaw je tam, a potem daneel doctor";
}

crate::texts! {
    LINES = "error lines: each surface's own words around an error (panel, settings, setup, new session)";

    /// before what a person has to do (setup, settings, a configuration that does not load); {0}: what to do
    FOR_YOU_TO_DO = "for you to do: {0}", "lo que te toca: {0}", "do zrobienia: {0}";
    /// settings, doctor: the lead of what to do, its lines indented under it
    FIX_LEAD = "fix:", "arreglo:", "naprawa:";
    /// settings, after Apply; {0}: what went wrong; R is the key
    WRITTEN_THEN_RELOAD = "written, then: {0} · R reloads the service", "escrito, y después: {0} · R recarga el servicio", "zapisano, potem: {0} · R przeładowuje usługę";
    /// settings, after Apply; {0}: what went wrong
    WRITTEN_THEN = "written, then: {0}", "escrito, y después: {0}", "zapisano, potem: {0}";
    /// settings, after Apply; {0}: what went wrong
    NOTHING_WRITTEN = "nothing written: {0}", "no se escribió nada: {0}", "nic nie zapisano: {0}";
    /// settings, export of the keys; {0}: the file, {1}: the system's reason
    NOT_WRITTEN_AT = "{0}: not written: {1}", "{0}: no se escribió: {1}", "{0}: nie zapisano: {1}";
    /// settings, export of the keys; {0}: the file
    THERE_ALREADY = "{0} is there already: nothing written", "{0} ya existe: no se escribió nada", "{0} już istnieje: nic nie zapisano";
    /// settings, y: {0}: why, {1}: the line
    NOT_COPIED_WHY = "not copied ({0}): {1}", "no copiado ({0}): {1}", "nie skopiowano ({0}): {1}";
    /// settings: the doctor of a host could not start; {0}: the system's reason
    NO_DOCTOR = "no doctor: {0}", "no hay diagnóstico: {0}", "brak diagnostyki: {0}";
    /// settings; {0}: the system's reason
    NO_DOCTOR_THREAD = "no doctor, no thread for it: {0}", "no hay diagnóstico, ni hilo para él: {0}", "brak diagnostyki, brak dla niej wątku: {0}";
    /// settings: the service did not read the configuration again; {0}: why
    NOT_RELOADED = "not reloaded: {0}", "no recargado: {0}", "nie przeładowano: {0}";
    /// told after the settings popup closed; {0}: why
    SERVICE_NOT_RELOADED = "the service was not reloaded: {0}", "el servicio no se recargó: {0}", "usługi nie przeładowano: {0}";
    /// settings: why the machine fields are read-only; "General" is the section, E the key
    NO_NAME_LOCKED = "this machine has no name: set self.name (General) first, or E overrides in local.toml", "este equipo no tiene nombre: define antes self.name (General), o E lo sobrescribe en local.toml", "ten komputer nie ma nazwy: najpierw ustaw self.name (General) albo E nadpisze to w local.toml";
    /// new session: {0}: what went wrong, {1}: what to do, {2}: the error code, {3}: its exit number
    TO_DO_CODE = "{0} · for you to do: {1} ({2}, {3})", "{0} · lo que te toca: {1} ({2}, {3})", "{0} · do zrobienia: {1} ({2}, {3})";
    /// new session: the folders of the host could not be listed; {0}: why
    NO_FOLDERS_LISTED = "no folders listed: {0}", "no se listaron carpetas: {0}", "nie wylistowano folderów: {0}";
    /// setup, writing; {0}: what went wrong
    NOTHING_WAS_WRITTEN = "nothing was written: {0}", "no se escribió nada: {0}", "nic nie zostało zapisane: {0}";
    /// setup, writing; {0}: the files written, {1}: what went wrong
    WRITTEN_THEN_LOOK = "{0} written, then: {1} · look at it before going on", "{0} escrito, y después: {1} · revísalo antes de seguir", "zapisano {0}, potem: {1} · sprawdź to, zanim przejdziesz dalej";
    /// setup; {0}: the system's reason
    NOT_CHECKED_THREAD = "not checked, no thread for it: {0}", "sin comprobar, no hay hilo para ello: {0}", "nie sprawdzono, brak dla tego wątku: {0}";
    /// setup: a file changed between the plan and the write; ⏎ is the key
    CHANGED_MEANWHILE = "a file changed meanwhile: nothing was written · ⏎ shows the change again", "un archivo cambió mientras tanto: no se escribió nada · ⏎ vuelve a mostrar el cambio", "plik zmienił się w międzyczasie: nic nie zapisano · ⏎ pokazuje zmianę ponownie";
    /// panel, a peek at another machine's pane; {0}: what went wrong (a refused login or key)
    NOT_ASKED_AGAIN = "{0} · not asked again in this panel", "{0} · no se vuelve a preguntar en este tablero", "{0} · ta tablica nie zapyta ponownie";
    /// panel, a peek; {0}: the host
    REFUSED_LOGIN = "{0} refused your login: not asked again in this panel", "{0} rechazó tu inicio de sesión: no se vuelve a preguntar en este tablero", "{0} odrzucił twoje logowanie: ta tablica nie zapyta ponownie";
    /// panel: a row's machine left the configuration
    NOT_IN_CONFIG = "that machine is not in this configuration", "ese equipo no está en esta configuración", "tego komputera nie ma w tej konfiguracji";
    /// panel, u; {0}: why
    NOT_UNDONE = "not undone: {0}", "no deshecho: {0}", "nie cofnięto: {0}";
    /// panel; {0}: why
    NOT_MARKED_SEEN = "not marked seen: {0}", "no marcado como visto: {0}", "nie oznaczono jako widziane: {0}";
    /// panel; {0}: why
    NOT_RENAMED = "not renamed: {0}", "no renombrado: {0}", "nie zmieniono nazwy: {0}";
    /// panel: the connection went once the command may have gone; {0}: why
    MAYBE_MARKED_SEEN = "it may or may not be marked seen there: {0}";
    /// panel: the connection went once the command may have gone; {0}: why
    MAYBE_RENAMED = "it may or may not be renamed there: {0}";
    /// panel, u on another machine: the connection went once the command may have gone; {0}: why
    MAYBE_UNDONE = "it may or may not be undone there: {0}";
    /// panel; {0}: why
    EXPORT_FAILED = "export failed: {0}", "falló la exportación: {0}", "eksport nie powiódł się: {0}";
    /// panel; {0}: why
    NOT_COPIED = "not copied: {0}", "no copiado: {0}", "nie skopiowano: {0}";
    /// panel: Unsnooze of a pane that is not snoozed now
    NOT_SNOOZED_NOW = "it is not snoozed any more", "ya no está pospuesto", "nie jest już odłożony";
    /// panel: Snooze of a pane that asks nothing now
    NO_LONGER_ASKS = "it no longer asks", "ya no pregunta nada", "już o nic nie pyta";
    /// panel: a service of before, which has no snooze
    RESTART_FOR_SNOOZE = "restart the service: it does not know snooze", "reinicia el servicio: no sabe posponer", "uruchom usługę ponownie: nie zna polecenia „odłóż”";
    /// panel: the service refused the snooze
    SNOOZE_NOT_TAKEN = "the service did not take it", "el servicio no lo aceptó", "usługa tego nie przyjęła";
    /// panel footer (45 columns, whole) and settings: no service, with the user unit's command
    NO_SERVICE_UNIT = "no service: systemctl --user start daneel", "sin servicio: systemctl --user start daneel", "brak usługi: systemctl --user start daneel";
    /// panel footer (45 columns, whole) and settings: no service, with the command that runs one
    NO_SERVICE_RUN = "no service is running: daneel client run", "ningún servicio en marcha: daneel client run", "usługa nie działa: daneel client run";
}

crate::texts! {
    CHIPS = "bar: a host chip's word for its error (board Legend), short: twenty hosts share one line";

    /// bar chip, after the host's name: its SSH login was refused; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_AUTH = "auth", "acceso", "logowanie";
    /// bar chip, after the host's name: its SSH host key is unknown or changed; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_HOST_KEY = "host key", "clave", "klucz";
    /// bar chip, after the host's name: no tmux server runs there; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_NO_TMUX = "no tmux", "sin tmux", "brak tmux";
    /// bar chip, after the host's name: Daneel's agent is not installed there; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_NO_AGENT = "no agent", "sin agente", "brak agenta";
    /// bar chip, after the host's name: its agent's answer is not understood (another protocol); its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_VERSION = "version", "versión", "wersja";
    /// bar chip, after the host's name: the SSH connection failed; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_UNREACHABLE = "unreachable", "inaccesible", "nieosiągalny";
    /// bar chip, after the host's name: it did not answer in time; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_TIMED_OUT = "timed out", "sin respuesta", "za długo";
    /// bar chip, after the host's name: any other trouble; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON)
    CHIP_NO_ANSWER = "no answer", "sin respuesta", "brak odpowiedzi";
}
