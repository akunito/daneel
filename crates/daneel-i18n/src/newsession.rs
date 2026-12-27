//! The new session dialog: its fields, the hosts' and programs' reasons, its keys and what it says while it creates. Spanish: Spain, tú,
//! the glossary's words (equipo, pestaña de vista); Polish: a draft until a speaker reviews it. Commands, paths, program names and keys stay.

crate::texts! {
    NEW_SESSION = "the new session dialog (from the bar, the palette or the panel)";

    NEW_TITLE = "new session", "nueva sesión", "nowa sesja";
    /// the field labels, in a 9-column gutter
    LABEL_HOST = "host", "equipo", "komputer";
    LABEL_FOLDER = "folder", "carpeta", "katalog";
    LABEL_PROGRAM [same] = "program", "programa", "program";
    LABEL_NAME = "name", "nombre", "nazwa";
    LABEL_THEN = "then", "después", "potem";

    /// {0}: the host
    NEW_HOST_AUTH = "{0} needs you to fix its connection", "{0}: arregla su conexión", "{0}: trzeba naprawić połączenie";
    /// {0}: the host asked for (a-z, 0-9 and -: the quotes are the text's)
    NO_HOST_NAMED = "no host \"{0}\" in the configuration", "\"{0}\": equipo no configurado", "\"{0}\": komputer nieskonfigurowany";
    /// beside a host that cannot take a session now
    NOT_NOW = "not now", "aún no", "później";
    /// {0}: the host
    TAB_COMPLETES = "tab completes, on {0}", "tab completa, en {0}", "tab uzupełnia, na {0}";
    /// the folder note: {0}: the host
    RECENT_FIRST = "recent on {0} first", "recientes de {0}", "ostatnie na {0}";
    /// after RECENT_FIRST; {0}: the host, {1}: the folder typed
    THEN_DIR = ", then {0}'s {1}", ", luego {1} de {0}", ", potem {1} na {0}";
    /// after RECENT_FIRST, for another host
    OVER_SSH = "; read over your ssh", "; se lee por tu ssh", "; przez twoje ssh";
    /// under the folder, when an agent of that host that is not idle stands in it (a note: the start goes on); {0}: its window name, or
    /// several, by commas
    WORKS_HERE = "an agent already works here: {0}";
    /// {0}: the host
    NOT_ON_PATH = "not on {0}'s PATH", "no en el PATH de {0}", "brak w PATH na {0}";
    /// before NAME_TAKEN when no name is typed
    FOLDERS_NAME = "the folder's name; ", "nombre de carpeta; ", "nazwa katalogu; ";
    /// {0}: the name, {1}: the host
    NEW_NAME_TAKEN = "\"{0}\" is taken on {1}", "\"{0}\" ya está en {1}", "\"{0}\" zajęta na {1}";
    GO_TO_IT = "go to it", "ir allí", "idź tam";
    OPEN_AS_VIEW = "open it here as a view tab", "abrirla aquí como vista", "otwórz tutaj jako widok";
    LEAVE_RUNNING = "leave it running there", "dejarla en marcha allí", "zostaw tam działającą";
    WORKTREE = "[ ] in a new git worktree · later: it writes to the repository", "[ ] en un git worktree nuevo · más tarde: escribe en el repo", "[ ] w nowym git worktree · później: zapisuje do repozytorium";
    NO_HOST_CONFIGURED = "no host is configured · daneel init --detect", "no hay equipos · daneel init --detect", "brak komputerów · daneel init --detect";
    /// the footer: a key, then what it does
    NEW_KEYS = "⏎ create  tab next field  ↑↓ pick  ←→ host, program  esc cancel", "⏎ crear  tab campo  ↑↓ elegir  ←→ equipo, programa  esc salir", "⏎ utwórz  tab pole  ↑↓ wybór  ←→ komputer, program  esc wyjdź";

    /// {0}: the host
    ASKING = "asking {0}…", "leyendo {0}…", "odczyt z {0}…";
    MORE_FOLDERS = "more folders there than are listed", "hay más carpetas que las listadas", "tam jest więcej katalogów";
    /// {0}: the host
    CREATING_ON = "creating on {0}", "creando en {0}", "tworzenie na {0}";
    /// {0}: the host
    CREATING_BUSY = "creating on {0}… (it is not stopped by esc)", "creando en {0}… (esc no lo detiene)", "tworzenie na {0}… (esc tego nie zatrzyma)";
    /// after ✓; {0}: the window's index, {1}: its name, {2}: the folder
    WINDOW_MADE = "tmux window {0} \"{1}\" in {2}", "ventana {0} \"{1}\" en {2}", "okno tmux {0} \"{1}\" w {2}";
    /// after ✓; {0}: the program
    STARTED = "{0} started", "{0} arrancado", "{0} działa";
    /// the toast; {0}: what was made, {1}: the host
    CREATED_ON = "{0} · created on {1}", "{0} · creada en {1}", "{0} · gotowe na {1}";
    GOING_THERE = "going there…", "yendo allí…", "przechodzenie…";
    OPENING_VIEW = "opening the view tab…", "abriendo la vista…", "otwieranie widoku…";
    NO_SERVER_ID = "its tmux said no server id", "su tmux no dio ningún id de servidor", "jego tmux nie podał id serwera";
    /// after CREATED_ON; {0}: why
    NOT_OPENED_HERE = " · not opened here: {0}", " · no se abrió aquí: {0}", " · nie otwarto tutaj: {0}";
    /// after what was said and " · "
    ESC_CLOSES = "esc closes", "esc cierra", "esc zamyka";
}
