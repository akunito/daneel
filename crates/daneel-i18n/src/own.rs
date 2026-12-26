//! What own.rs and menu.rs (daneel-client) answer when something cannot be done. This table is looked up by its English, so each English is the literal there, byte for byte, also where another surface has the same words. Spanish: Spain, tú; Polish: a draft until a speaker reviews it.

crate::texts! {
    OWN = "what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line";

    /// toast, panel line
    TMUX_DOES_NOT_ANSWER = "tmux does not answer", "tmux no responde", "tmux nie odpowiada";
    /// toast
    NO_TMUX_SERVER_HERE = "there is no tmux server on this machine", "en este equipo no hay ningún servidor tmux", "na tym komputerze nie ma serwera tmux";
    /// toast
    ONLY_FROM_CLIENT_HERE = "only from a tmux client of this machine", "solo desde un cliente tmux de este equipo", "tylko z klienta tmux na tym komputerze";
    /// toast
    DANEEL_CLIENT_NOT_SET = "DANEEL_CLIENT is not set: whose popup is this?", "DANEEL_CLIENT no está definido: ¿de quién es este popup?", "DANEEL_CLIENT nie jest ustawiony: czyje to okno?";
    /// toast
    TMUX_CLIENT_GONE = "that tmux client is gone", "ese cliente tmux ya no existe", "tego klienta tmux już nie ma";
    /// panel line
    PANE_OF_ANOTHER_SERVER = "that pane is of another tmux server", "ese panel es de otro servidor tmux", "ten panel należy do innego serwera tmux";
    /// panel line
    OWN_PANE_GONE = "that pane is gone", "ese panel ya no existe", "tego panelu już nie ma";
    /// panel line
    AGENT_SENT_SHOW_INSTALL = "its agent is sent along with every call: to show a pane it has to be installed there · install the agent on that host and set deliver = \"installed\"", "su agente va con cada llamada: para mostrar un panel tiene que estar instalado allí · instala el agente en ese equipo y pon deliver = \"installed\"", "agent jest wysyłany z każdym wywołaniem: by pokazać panel, musi być tam zainstalowany · zainstaluj agenta na tym komputerze i ustaw deliver = \"installed\"";
    /// panel line
    OWN_TYPING_VIEW_OPEN = "a view to type into is open for it: Enter goes to it", "ya tiene abierta una vista para escribir: Intro te lleva a ella", "ma otwarty widok do pisania: Enter tam przenosi";
    /// toast
    CANNOT_TELL_WHERE_DANEEL_IS = "cannot tell where daneel is", "no se puede saber dónde está daneel", "nie można ustalić, gdzie jest daneel";
    /// panel line
    TAB_CANNOT_BE_OPENED = "the tab cannot be opened", "no se puede abrir la pestaña", "nie można otworzyć karty";
    /// toast: Continue here opened the tab, but could not put it in the group its conversation's tab has on the other machine; {0}: the group
    CONTINUED_NOT_IN_GROUP = "the tab is open, but not in the group {0}", "la pestaña está abierta, pero no en el grupo {0}", "karta jest otwarta, ale nie w grupie {0}";
    /// panel line
    NO_FILE_TO_PASS_THROUGH = "no file to pass it through", "no hay archivo por el que pasarlo", "brak pliku, przez który można to przekazać";
    /// toast
    TMUX_DID_NOT_TAKE_IT = "tmux did not take it", "tmux no lo aceptó", "tmux tego nie przyjął";
    /// toast
    TOO_SMALL_FOR_PEEK = "too small for a peek: 40×10 at least", "demasiado pequeño para un vistazo: 40×10 como mínimo", "za mało miejsca na „Zerknij”: co najmniej 40×10";
    /// toast
    TMUX_DID_NOT_ANSWER = "tmux did not answer", "tmux no respondió", "tmux nie odpowiedział";
    /// panel line
    TAB_CHANGED_SINCE = "its tab has changed since: left as it is", "su pestaña ha cambiado desde entonces: se deja como está", "jego karta zmieniła się od tamtej pory: zostaje, jak jest";
    /// panel line
    IT_IS_NO_VIEW = "it is no view", "no es una vista", "to nie widok";
    /// panel line
    OWN_NOT_OPEN_HERE = "not open here", "no está abierto aquí", "nie jest tu otwarty";
    /// panel line
    TAB_GONE = "that tab is gone", "esa pestaña ya no existe", "tej karty już nie ma";
    /// panel line
    VIEW_IS_CLOSED = "the view is closed", "la vista está cerrada", "widok jest zamknięty";
    /// panel line
    VIEW_CLOSED_BY_HANGUP = "the view is closed by a hangup: a hook of yours may have run there", "la vista se ha cerrado colgando la conexión: puede que allí se haya ejecutado un hook tuyo", "widok zamknięto przez rozłączenie: mógł się tam uruchomić twój hook";
    /// panel line
    CHANGED_SINCE_LEFT = "it has changed since: left as it is", "ha cambiado desde entonces: se deja como está", "zmieniło się od tamtej pory: zostaje, jak jest";
    /// toast
    NO_TMUX_SERVER_THERE = "no tmux server answers there", "allí no responde ningún servidor tmux", "żaden serwer tmux tam nie odpowiada";
    /// toast
    WINDOW_IS_AT_NUMBER = "WINDOW is @ and its number", "WINDOW es @ y su número", "WINDOW to @ i jego numer";
    /// toast, panel line
    WINDOW_GONE = "that window is gone", "esa ventana ya no existe", "tego okna już nie ma";
    /// toast
    TAB_NOTHING_DONE = "that tab has nothing done to mark seen", "esa pestaña no tiene nada hecho que marcar como visto", "w tej karcie nie ma nic zrobionego do oznaczenia jako widziane";
    /// toast
    VIEW_DOES_NOT_SAY_PANE = "that view does not say which pane it shows", "esa vista no dice qué panel muestra", "ten widok nie mówi, który panel pokazuje";
    /// toast
    VIEW_MACHINE_NOT_ANOTHER = "that view's machine is not another one of this configuration", "el equipo de esa vista no es otro de los de esta configuración", "komputer tego widoku nie jest innym komputerem z tej konfiguracji";
    /// toast; {0}: why (the English message)
    OWN_NOT_MARKED_SEEN = "not marked seen: {0}", "no marcado como visto: {0}", "nie oznaczono jako widziane: {0}";
    /// toast, panel line
    MACHINE_NOT_IN_CONFIG = "that machine is not in this configuration", "ese equipo no está en esta configuración", "tego komputera nie ma w tej konfiguracji";
    /// toast
    WINDOW_DOES_NOT_SAY_PANE = "that window does not say which pane it is", "esa ventana no dice qué panel es", "to okno nie mówi, który to panel";
    /// toast
    MACHINE_HAS_NO_NAME = "this machine has no name in the configuration (self.name)", "este equipo no tiene nombre en la configuración (self.name)", "ten komputer nie ma nazwy w konfiguracji (self.name)";
    /// toast
    TAB_MACHINE_NOT_IN_CONFIG = "that tab's machine is not in this configuration", "el equipo de esa pestaña no está en esta configuración", "komputera tej karty nie ma w tej konfiguracji";
    /// toast
    BAR_HAS_NO_MENUS = "this bar has no Daneel menus: reload the tmux configuration", "esta barra no tiene los menús de Daneel: recarga la configuración de tmux", "ten pasek nie ma menu Daneela: przeładuj konfigurację tmux";
    /// toast
    CLIENT_GONE = "that client is gone", "ese cliente ya no existe", "tego klienta już nie ma";
    /// toast
    SERVICE_DOES_NOT_KNOW_HOST = "the service does not know that host", "el servicio no conoce ese equipo", "usługa nie zna tego komputera";
    /// toast; {0}: tmux's or the system's reason
    TMUX_DID_NOT_OPEN_DIALOG = "tmux did not open the dialog: {0}", "tmux no abrió el diálogo: {0}", "tmux nie otworzył okna dialogowego: {0}";
    /// toast
    HOME_IS_NOT_SET = "HOME is not set", "HOME no está definido", "HOME nie jest ustawiony";
    /// toast; {0}: tmux's or the system's reason
    TMUX_DID_NOT_OPEN_MENU = "tmux did not open the menu: {0}", "tmux no abrió el menú: {0}", "tmux nie otworzył menu: {0}";
    /// a toast: where `back` would go is gone (its switch-client failed)
    PLACE_GONE = "that place is gone", "ese lugar ya no existe", "tego miejsca już nie ma";
}
