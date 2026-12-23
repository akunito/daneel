//! The words of the tmux menus built in Nix (nix/tmux): each is published to the server as one option (daneel-client's texts.rs), and its
//! English here is what Nix draws with nothing published. Spanish and Polish: drafts. The pane menu is narrow (texts.rs PLACES: 23 columns,
//! its Split submenu 9 and a 13 title), so some are short forms: "Cambiar con…" where the panel says "intercambiar", "es vista" where a
//! bare "vista" would not say why, and "panel {0} en 2" / "panel {0} na 2" for the Split submenu's title, where the verb does not fit.

crate::texts! {
    TMUX = "the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs";

    /// the pane menu's title, before " · program · folder"; {0}: the pane's index
    PANE_TITLE = "pane {0}", "panel {0}", "panel {0}";
    /// pane menu item; a tick follows it when on
    PANE_CLICKS_GO_TO_APP = "Clicks go to the app", "Clics a la app", "Kliki do aplikacji";
    /// pane menu, dim: the program does not ask for the mouse
    APP_TAKES_NO_CLICKS = "The app takes no clicks", "La app no admite clics", "Aplikacja bez klików";
    /// pane menu, after "Peek · " (dim): why it cannot be done
    WHY_ON_SCREEN = "on the screen", "en pantalla", "na ekranie";
    /// pane menu item: the next choice is the pane to swap with
    PANE_SWAP_WITH = "Swap with…", "Cambiar con…", "Zamień z…";
    /// pane menu, after a dim item and " · ": the tab shows another machine's pane
    WHY_VIEW = "a view", "es vista", "widok";
    /// pane menu, after a dim item and " · ": the window has one pane
    WHY_ONE_PANE = "one pane", "un panel", "jeden panel";
    /// pane menu item that opens the submenu
    PANE_SPLIT = "Split ▸", "Dividir ▸", "Podziel ▸";
    /// pane menu item: this pane goes to a tab of its own
    BREAK_OUT_TO_TAB = "Break out to a tab", "Sacar a una pestaña", "Wydziel do karty";
    /// pane menu, dim, before " · why"
    BREAK_OUT = "Break out", "Sacar", "Wydziel";
    /// pane menu item (asks first when something would be lost)
    CLOSE_PANE = "Close pane", "Cerrar panel", "Zamknij panel";
    /// the Split submenu's title; {0}: the pane's index
    SPLIT_TITLE = "split pane {0}", "panel {0} en 2", "panel {0} na 2";
    /// Split submenu: where the new pane goes
    SPLIT_RIGHT = "Right", "Derecha", "Po prawej";
    /// Split submenu: where the new pane goes
    SPLIT_BELOW = "Below", "Abajo", "Poniżej";
    /// Split submenu: where the new pane goes
    SPLIT_LEFT = "Left", "Izquierda", "Po lewej";
    /// Split submenu: where the new pane goes
    SPLIT_ABOVE = "Above", "Arriba", "Powyżej";
    /// the question's title before a pane is closed; {0}: the pane's index
    CLOSE_PANE_Q = "close pane {0}?", "¿cerrar panel {0}?", "zamknąć panel {0}?";
    /// the question's item that closes
    PANE_CLOSE = "Close", "Cerrar", "Zamknij";
    /// the question's item that does nothing
    KEEP_IT = "Keep it", "Dejarlo", "Zostaw";
}
