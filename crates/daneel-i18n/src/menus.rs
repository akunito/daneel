//! The bar's tmux menus (daneel menu) and the words own.rs draws in them: the toasts `prefix a` and `prefix b` say on the hosts line, and
//! Peek's popup title. Spanish: Spain, tú, the words of README.es.md; Polish: a draft, chosen only by ui.lang = "pl" until a speaker reviews it.

crate::texts! {
    MENUS = "the bar's tmux menus (daneel menu) and the words own.rs draws in them";

    /// the toast `prefix a` says on the hosts line when its chain has been at every pane that waits
    NOTHING_ELSE_WAITS = "nothing else waits for you", "nada más te espera", "nic innego na ciebie nie czeka";
    /// the toast `prefix b` says on the hosts line when no chain began
    NOWHERE = "no place to go back to · the chain starts at the next jump", "no hay adónde volver · la cadena empieza en el siguiente salto", "nie ma dokąd wrócić · łańcuch zaczyna się od następnego skoku";
    /// Peek's popup title, before the window's name: {0} the host as shown
    PEEK_TITLE = "peek {0} ", "vistazo {0} ", "zerknij {0} ";
    /// Send a file's popup title, before the window's name: {0} the host as shown
    SEND_TITLE = "send a file to {0} ", "enviar un archivo a {0} ", "wyślij plik do {0} ";

    /// the counts menu's title, before its counts
    COUNTS_HEAD = "needs you", "te necesita", "potrzebuje cię";
    /// why Next that needs you is greyed: nothing waits
    NOTHING_WAITS = "nothing waits", "nada espera", "nic nie czeka";
    /// why Mark all done seen is greyed: no pane is done
    NONE_IS_DONE = "none is done", "ninguno está hecho", "żaden nie jest zrobiony";
    /// why Snooze all asks is greyed: no pane asks
    NONE_ASKS = "none asks", "ninguno pregunta", "żaden nie pyta";
    /// the counts menu's first item: Daneel's panel
    PANEL = "Panel", "Tablero", "Tablica";
    /// the counts menu's second item: the panel, only the panes that ask
    ONLY_ASKS = "Only what asks", "Solo lo que pregunta", "Tylko to, co pyta";
    /// the counts menu's Back item
    BACK_ITEM = "Back", "Volver", "Wstecz";
    /// the counts menu's item: mark every done pane seen
    MARK_ALL_DONE_SEEN = "Mark all done seen", "Marcar todo lo hecho como visto", "Oznacz wszystko zrobione jako widziane";
    /// the counts menu's item with its count: {0} how many are done
    MARK_ALL_DONE_SEEN_COUNT = "Mark all done seen ({0})", "Marcar todo lo hecho como visto ({0})", "Oznacz wszystko zrobione jako widziane ({0})";
    /// the counts menu's item: snooze every pane that asks
    SNOOZE_ALL_ASKS = "Snooze all asks", "Posponer todas las preguntas", "Odłóż wszystkie pytania";
    /// the counts menu's item with its count: {0} how many ask
    SNOOZE_ALL_ASKS_COUNT = "Snooze all asks ({0})", "Posponer todas las preguntas ({0})", "Odłóż wszystkie pytania ({0})";
    /// the counts menu's item with its count: {0} how many are snoozed
    UNSNOOZE_ALL_COUNT = "Unsnooze all ({0})", "Reactivar todas ({0})", "Przywróć wszystkie ({0})";
    /// the counts menu's item: the missed notifications
    NOTIFICATIONS = "Notifications…", "Avisos…", "Powiadomienia…";
    /// the counts menu's item with its count: {0} how many were missed
    NOTIFICATIONS_COUNT = "Notifications… ({0})", "Avisos… ({0})", "Powiadomienia… ({0})";
    /// the fix popup's title (lower case)
    WHAT_TO_DO_TITLE = "what to do", "qué hacer", "co zrobić";
    /// Peek's popup title, its key words for a pane of this machine (⏎ and esc stay as typed)
    PEEK_KEYS_OPEN = " · ⏎ open · esc", " · ⏎ abrir · esc", " · ⏎ otwórz · esc";
    /// Peek's popup title, its key words for another machine's pane (v, ⏎ and esc stay as typed)
    PEEK_KEYS_VIEW = " · ⏎ open · v view only · esc", " · ⏎ abrir · v solo ver · esc", " · ⏎ otwórz · v tylko podgląd · esc";
    /// Peek's popup title: the pane is shown live, read-only
    PEEK_LIVE = " · live, read-only", " · en vivo, solo lectura", " · na żywo, tylko do odczytu";
    /// the setup popup's title
    SETUP_TITLE = "setup", "configuración", "konfiguracja";
    /// the new-session dialog's title (lower case)
    NEW_SESSION_TITLE = "new session", "nueva sesión", "nowa sesja";
    /// the Role ▸ menu's title: {0} the machine of the tab's pane
    ROLE_MENU_TITLE = "role · {0}";
    /// the Role ▸ menu's line when the configuration has no roles.<name>
    ROLE_MENU_NONE = "No roles · set roles.<name> in the configuration";
    /// the Role ▸ menu's line after a role of one holder whose holder is not confirmed yet
    ROLE_NOT_CONFIRMED = "not confirmed";
    /// the Export as ▸ menu's title: {0} the host, {1} the tab
    EXPORT_MENU_TITLE = "export {0} · {1} as", "exportar {0} · {1} como", "eksport {0} · {1} jako";
    /// the bar menu's item: the command palette
    COMMAND_PALETTE_ITEM = "Command palette", "Paleta de órdenes", "Paleta poleceń";
    /// the bar menu's item: the help screen
    KEYS_AND_HELP = "Keys and help", "Teclas y ayuda", "Klawisze i pomoc";
    /// the bar menu's item: the setup, at its hosts
    ADD_A_HOST = "Add a host…", "Añadir un equipo…", "Dodaj komputer…";
    /// the suffix of a greyed bar-menu item when the configuration does not load
    CONFIG_DOES_NOT_LOAD = " · the configuration does not load", " · la configuración no carga", " · konfiguracja się nie wczytuje";
    /// the bar menu's title with no configuration to read
    CONFIG_DOES_NOT_LOAD_TITLE = "daneel · the configuration does not load", "daneel · la configuración no carga", "daneel · konfiguracja się nie wczytuje";
    /// tmux's prompt for Rename (alias)…: {0} the host's name
    ALIAS_PROMPT = "alias of {0} (empty: the name):", "alias de {0} (vacío: el nombre):", "alias {0} (pusty: nazwa):";
    /// a host chip menu's title: {0} the host as shown, {1} its state (both are texts of this table); one text, so that a language can order them its way
    HOST_TITLE [same] = "{0} — {1}", "{0} — {1}", "{0} — {1}";
    /// the right-click menu on tabs: a new group of them, named in tmux's prompt
    NEW_GROUP_THESE = "New group from these…";
    /// the same for one tab
    NEW_GROUP_THIS = "New group from this…";
    /// the item that opens the groups there are
    PUT_IN_GROUP = "Put in group ▸";
    /// that submenu's title; {0}: what is added, as the first menu's title says it
    PUT_TITLE = "put {0} in";
    /// the item that takes tabs out of their groups
    TAKE_OUT = "Take out of the group";
    /// the item that ends the selection
    END_SELECTION = "End the selection";
    /// after an item that holds for some of them only: {0} how many, {1} of how many
    SOME_OF = "{0} of {1}";
    /// the menu's title on a group's name: {0} the group, {1} its tab count piece
    GROUP_TITLE = "{0} group · {1}";
    /// tmux's prompt for a new group's name; {0}: how many tabs join it (no name goes into the prompt's command)
    NEW_GROUP_PROMPT = "new group with {0} ›";
    /// a group's menu: choose its tabs
    SELECT_TABS = "Select its tabs";
    /// a group's menu
    FOLD = "Fold";
    /// a group's menu
    UNFOLD = "Unfold";
    /// a group's menu: a new name in tmux's prompt
    RENAME_GROUP = "Rename…";
    /// tmux's prompt for it, on a client under 24 columns
    RENAME_PROMPT = "rename the group to ›";
    /// what the line that renames a group names, after "rename" and before "›"; {0}: the group
    RENAME_GROUP_WHAT = "{0} group";
    /// a group's menu: the item that opens the colours
    GROUP_COLOUR = "Colour ▸";
    /// that submenu's title; {0}: the group
    COLOUR_TITLE = "colour of {0}";
    /// that submenu's last item: the group takes a colour by itself
    COLOUR_AUTOMATIC = "Automatic";
    /// two tabs: each takes the other's place
    SWAP_TWO = "Swap the two";
    /// the same, greyed, for two tabs of different groups
    SWAP_NOT_ONE_GROUP = "Swap the two · not in one group";
    /// two whole groups or more: all their tabs into one group, named in tmux's prompt
    JOIN_GROUPS = "Join the groups into one…";
    /// tmux's prompt for it; {0}: how many groups
    JOIN_PROMPT = "join {0} groups into ›";
    /// two whole groups or more
    FOLD_GROUPS = "Fold the groups";
    /// two to four tabs of this machine: their panes joined into the first one's tab, tiled
    SIDE_BY_SIDE = "Show side by side in one tab";
    /// why it is greyed, after it and " · ": fewer than two of the tabs are this machine's own (views and other machines' sessions are not joined)
    SIDE_HERE_ONLY = "this machine's tabs only";
    /// why it is greyed: more than four tabs; {0}: how many
    SIDE_TOO_MANY_TABS = "{0} tabs, at most 4";
    /// why it is greyed: their panes together are more than four; {0}: how many
    SIDE_TOO_MANY_PANES = "{0} panes, at most 4";
    /// what is said when they are joined; {0}: how many tabs, as a menu's title counts them, {1}: the tab that holds them now
    SIDE_DONE = "{0} side by side in {1}";
    /// why it is greyed: of this machine's tabs, fewer than two are not held by another session too (their window would close there)
    SIDE_LINKED = "in another session too";
    /// what is said when the join stopped on its way; {0}: how many tabs are in the tab now, {1}: how many were to be, {2}: that tab, {3}: each other one and why, `bravo: it ended meanwhile`
    SIDE_PARTLY = "{0} of {1} side by side in {2}; {3}";
    /// why a tab was not joined after all: its pane went between the menu and the act
    SIDE_ENDED = "it ended meanwhile";
    /// why a tab was not joined after all: tmux had no room for its pane in the tab
    SIDE_NO_ROOM = "no room for it";
    /// why a tab was not wholly joined: some of its panes are in the tab, the others still in its own; {0}: how many in, {1}: how many it had
    SIDE_PART = "{0} of {1} panes";
    /// Mark seen over several, some of which failed; {0}: how many were marked, {1}: how many not, {2}: why the first of those
    SEEN_SOME = "Marked seen {0} · {1} not: {2}";
    /// the same for Fold the groups
    FOLD_SOME = "Folded {0} · {1} not: {2}";
    /// the menus' item over several tabs: the ones that ask, off the queue for a while; {0}: snooze.minutes
    SNOOZE_TABS = "Snooze {0} m";
    /// Snooze over several, some of which failed; {0}: how many were snoozed, {1}: how many not, {2}: why the first of those
    SNOOZED_SOME = "Snoozed {0} · {1} not: {2}";
    /// what is said when they are snoozed; {0}: how many, {1}: the minutes
    SNOOZED_TABS = "{0} snoozed {1} m · off the queue, still shown";
    /// the Export as ▸ submenu's title over several tabs; {0}: what is exported, as the first menu's title says it
    EXPORT_TABS_TITLE = "export {0} as";
    /// Export over several, some of which failed
    EXPORTED_SOME = "Exported {0} · {1} not: {2}";
    /// what is said when they are exported, a file each; {0}: how many, {1}: the folder
    EXPORTED_TABS = "{0} exported · {1}";
    /// after EXPORTED_TABS when privacy.redact_export is on: a redaction finds what looks like a secret, no more
    EXPORTED_READ = " · redacted at best: read before sharing";

    /// the item that asks, then closes the tabs
    CLOSE_TABS = "Close…";
    /// the item that asks, then restarts them
    RESTART_TABS = "Restart…";
    /// that question's title; {0}: how many tabs
    CLOSE_ASK = "close {0}?";
    /// the same from a group's menu; {0}: how many tabs, {1}: the group
    CLOSE_GROUP_ASK = "close {0} of {1}?";
    /// the question's title for Restart
    RESTART_ASK = "restart {0}?";
    /// the same from a group's menu
    RESTART_GROUP_ASK = "restart {0} of {1}?";
    /// the same where neither
    NONE_BUSY = "none working or asking";
    /// the question's line where its tabs are all that the session has
    SESSION_ENDS = "the session ends with them";
    /// the Close question's line for another machine's session that holds nothing but the tab; {0}: the machine, {1}: the session
    FAR_SESSION_ENDS = "on {0} the session {1} ends with it";
    /// the same for a view's session there, which only the second yes ends; {0}: the machine, {1}: the session
    FAR_SESSION_ENDS_THERE_TOO = "with the second yes, on {0} the session {1} ends too";
    /// the Close question's line for another machine whose tabs it leaves out; {0}: the machine, {1}: how many tabs, {2}: why
    FAR_LEFT_OUT_WHY = "{0}: {1} left out: {2}";
    /// the Close question where its yes would not fit tmux's one command list
    TOO_MANY_TO_ASK = "too many tabs for one question: choose fewer";
    /// the Close question's second yes, where it counts view tabs: it ends their sessions on the other machine too; {0}: what, {1}: machines
    CLOSE_AND_THERE = "Close {0}, and the sessions the views show on {1}";
    /// the long Close question's line where it counts view tabs: its one yes ends the views here; how to end their sessions there
    THERE_BY_PILLS = "to end their sessions there too: their pills' Close…, or fewer tabs in one question";
    /// the title of a question that a command opened (`daneel group close|restart`); {0}: the question
    ASKED_BY_COMMAND = "asked by a command: {0}";
    /// that question's first answer; {0}: Keep them or Keep it
    DOOR_KEEP = "⏎ or esc: {0}";
    /// that question's yes: the word to type, then Enter; {0}: the word, {1}: Close 3 tabs or Restart 3 tabs
    DOOR_YES = "type {0} ⏎: {1}";
    /// why a yes to a group's question did nothing: its tabs are not those it listed any more
    GROUP_CHANGED = "the group changed since the question: nothing was done";
    /// the question's first item, the one Enter may take
    KEEP_THEM = "Keep them";
    /// the same where the question is of one tab
    KEEP_ONE = "Keep it";
    /// the question's last item over one tab
    CLOSE_ONE = "Close";
    /// the same for Restart
    RESTART_ONE = "Restart";
    /// a line of a question over one tab, for a pane that a Restart starts again; {0}: what runs in it
    PANE_STAYS = "stays · {0}";
    /// the same for a pane that goes
    PANE_CLOSES = "closes · {0}";
    /// after a pane's program: its agent's state
    PANE_ASKS = "asks";
    /// the same
    PANE_WORKS = "works";
    /// the same
    PANE_DONE = "done";
    /// the same
    PANE_ERROR = "error";
    /// the same
    PANE_IDLE = "idle";
    /// a question's line for one tab, after its machine, session, number and name: it asks
    TAB_ASKING = "asking";
    /// the same: it works
    TAB_WORKING = "working";
    /// the same: it is done
    TAB_DONE = "done";
    /// the question's line for the tabs that work; {0}: how many, {1}: their names
    WORKING_TABS = "{0} working: {1}";
    /// the same for those that ask
    ASKING_TABS = "{0} asking: {1}";
    /// the question's last item; {0}: how many tabs
    CLOSE_YES = "Close {0}";
    /// the same for Restart
    RESTART_YES = "Restart {0}";
    /// a Close that skipped some; {0}: how many closed, {1}: how many not, {2}: why the first of those
    CLOSED_SOME = "Closed {0} · {1} not: {2}";
    /// the same for Restart
    RESTARTED_SOME = "Restarted {0} · {1} not: {2}";
    /// why a tab was skipped
    HAD_CLOSED = "it had closed";
    /// why a tab was skipped: the question did not name what runs in that pane
    PANE_CAME = "a pane came into it";
    /// why a tab was skipped: it is in a session that the question did not know of
    LINKED_SINCE = "it is in one more session now";
    /// why a tab was skipped: a Restart does not start a view of another machine again
    VIEW_CAME = "it shows another machine";
    /// why a tab was skipped: it was not as checked when it came to be acted on
    CHANGED = "it changed meanwhile";
    /// why none was done: the answer is to a question of a tmux server that is not running any more
    SERVER_ANEW = "the tmux server restarted since the question";
    /// a remote pill's menu (another machine's session on the bar), its title: {0} the machine as shown, {1} `SESSION:WINDOW NAME` there
    REMOTE_TITLE [same] = "{0} · {1}";
    /// a remote pill's menu: its view opened in this session
    REMOTE_OPEN = "Open";
    /// the same where a view of it is open here: that tab is gone to
    REMOTE_GO_TO_VIEW = "Go to its view";
    /// a remote pill's menu: that machine's chip, views and pills off this client's bar, not saved; {0} the machine as shown
    REMOTE_HIDE = "Hide {0} from this bar";
    /// a remote pill's menu: the submenu of bar.remote.show and bar.remote.hosts
    REMOTE_ON_BAR = "Remote sessions on the bar ▸";
    /// that submenu's title
    REMOTE_ON_BAR_TITLE = "remote sessions on the bar";
    /// that submenu: every other machine's sessions (bar.remote.show = "all")
    REMOTE_ALL = "All machines";
    /// that submenu: those shown now but this machine's; {0} the machine as shown
    REMOTE_WITHOUT = "Without {0}";
    /// that submenu: none (bar.remote.show = "off")
    REMOTE_NONE = "None";
    /// after the item of the setting in force in that submenu, which is dim
    REMOTE_NOW = "as now";
    /// why an item over another machine's session is dim: it ends or moves processes there, which only that machine's own bar does; {0} the
    /// machine as shown
    ONLY_THERE = "on {0}: only on its own machine";
    /// the same where they are of several machines
    ONLY_EACH = "only on each tab's own machine";
    /// the same for Send a message…, which is not built for any tab yet
    FAR_SEND_UNBUILT = "Send a message… · sending is not built yet";
    /// the selection's menu, under its items, where other machines' sessions are chosen: what leaves them out
    FAR_LEFT_OUT = "Export, Restart and side by side: only on each tab's own machine";
    /// Put in group ▸'s line where some chosen sessions cannot be grouped from here; {0} how many can, {1} of how many, {2} why the first
    /// that cannot
    SOME_OF_WHY = "{0} of {1}: {2}";
    /// Put in group ▸'s line for a remote session whose window holds more panes, which a group takes along; {0} the session as listed, {1}
    /// how many more
    ALONG = "{0}: {1} more panes of its window go along";
    /// the toast after Put in group over other machines' sessions; {0} the group's name
    FAR_PUT = "Into {0}";
    /// the same after Take out
    FAR_OUT = "Out of their groups";
    /// the same after Mark seen
    FAR_SEEN = "Marked seen";
    /// the same after the panel's Snooze over other machines' rows; {0} for how many minutes
    FAR_SNOOZED = "Snoozed {0} m";
    /// the same after a group's Rename… on every machine that has it; {0} the old name, {1} the new
    FAR_RENAMED = "Renamed {0} to {1}";
    /// the same after a group's Take out on every machine that has it; {0} its name
    FAR_GROUP_OUT = "Out of {0}";
    /// after a group's Rename…, first among the reasons: the machines it did not reach keep the old name; {0} those machines, {1} the old name
    AGAIN_RENAME = "still {1} on {0}: rename {1} again to apply it there";
    /// the same after a group's Take out; {0} those machines, {1} the group's name
    AGAIN_OUT = "still in {1} on {0}: take {1} out again to apply it there";
    /// AGAIN_RENAME for the machines that gave no answer in time or could not confirm: it may or may not be done there
    MAYBE_RENAME = "may still be {1} on {0}: rename {1} again to apply it there";
    /// the same after a group's Take out
    MAYBE_OUT = "may still be in {1} on {0}: take {1} out again to apply it there";
    /// a group's Rename… or Take out refused: other machines have machines that may have it, and the service, which lists their tabs, does not
    /// answer; {0} the group's name
    GROUP_UNCHECKED = "nothing done: the service does not answer, so {0}'s tabs on other machines cannot be checked";
    /// such a toast where all were done; {0} what was done, {1} how many tabs
    FAR_ALL = "{0}: {1}";
    /// where some were not; {0} what was done, {1} how many were, {2} of how many, {3} why not, machine by machine
    FAR_SOME = "{0}: {1} of {2} · {3}";
    /// why a tab of another machine was not done, each with {0} the machine as shown: the pane is gone there, or the snapshot does not show
    /// it
    WHY_GONE = "on {0}: that tab is gone";
    /// its agent does not have the verb
    WHY_TOO_OLD = "{0}'s agent is older: update it there";
    /// the service on this machine is older than the bar and does not say whether that machine's agent can check a group first
    WHY_SERVICE_OLD = "not on {0}: the service here is older, start it again";
    /// its agent comes along with every call (hosts.<n>.deliver = "streamed")
    WHY_STREAMED = "{0} is streamed: only on its own machine";
    /// no tmux server answers there: nothing changed
    WHY_NO_TMUX = "on {0}: no tmux server answers there, nothing changed";
    /// its agent refused for another reason
    WHY_AGENT = "on {0}: its agent refused, nothing changed";
    /// the name breaks the group name rule there
    WHY_BAD_NAME = "on {0}: that name is not a group's";
    /// the machine left the configuration
    WHY_UNCONFIGURED = "{0} is not in the configuration any more";
    /// its agent refused, with an id of its own; {1} that id
    WHY_REFUSED = "on {0}: refused ({1})";
    /// its tmux server started again since the bar read it
    WHY_CHANGED = "on {0}: its tmux started again, nothing changed";
    /// ssh could not connect or log in there
    WHY_NOT_REACHED = "{0} not reached: nothing was asked";
    /// no answer in time, or the connection lost once the command went
    WHY_UNKNOWN = "on {0}: no answer in time, it may or may not be done: look at its pill";
    /// the agent could not confirm it
    WHY_UNCONFIRMED = "on {0}: not confirmed, look at its pill";
    /// a rename or take-out on every machine: that tab left the group there since the bar looked, so it was left as it is
    WHY_MOVED = "on {0}: that tab is in another group now, left as it is";
    /// another error, as said; {1} what
    WHY_SAID = "on {0}: {1}";
    /// Mark seen over another machine's tab that is not done any more there
    NOTHING_TO_SEE = "nothing done to mark there";
    /// a tab of this machine that was not done; {0} why
    WHY_HERE = "here: {0}";
    /// a remote pill dropped anywhere but on a group's name
    FAR_ORDER = "remote tabs keep their machine's order";

    @plural SIDE_VIEWS_END "after side by side: joined tabs that another machine was viewing, whose view ended with their window; {0}: their names" = ["the view of {0} from another machine ends", "the views of {0} from other machines end"];
    @plural VIEWS_HERE_ONLY "the Close question's line where it counts view tabs: its first yes ends the views here only; {0}: how many" = ["{0} view: Close ends it here, its session there stays", "{0} views: Close ends them here, their sessions there stay"];
    @plural VIEWS_STAY "the Restart question's line for tabs that show another machine; {0}: how many" = ["{0} view of another machine is not restarted", "{0} views of other machines are not restarted"];
    @plural PANES_BESIDE "the Restart question's line: panes that go with a restart, beside each tab's first; {0}: how many" = ["{0} pane beside them closes: {1}", "{0} panes beside them close: {1}"];
    @plural AGENT_NOT_FIRST "the Restart question's line: tabs whose agent is in a pane that a restart does not keep; {0}: how many" = ["{1}: {0} agent is not in its first pane, it ends", "{1}: {0} agents are not in their first panes, they end"];
    @plural LINKED "the question's line for tabs that another session has too; {0}: how many" = ["{1} is in another session too", "{1} are in another session too"];
    @plural BAR_TITLE "the bar menu's title: {0} this machine's own name with its leading dot, or empty; {1} the host count; {2} how many are online" = ["daneel{0} · {1} host, {2} online", "daneel{0} · {1} hosts, {2} online"], ["daneel{0} · {1} equipo, {2} en línea", "daneel{0} · {1} equipos, {2} en línea"], ["daneel{0} · {1} komputer, {2} online", "daneel{0} · {1} komputery, {2} online", "daneel{0} · {1} komputerów, {2} online"];
    @plural WORKING_PIECE "the toast's piece after \"nothing needs you\": panes that are working; {0}: how many" = [" · {0} working", " · {0} working"], [" · {0} en curso", " · {0} en curso"], [" · {0} pracuje", " · {0} pracują", " · {0} pracuje"];
    @plural SNOOZED_PIECE "after a host's line in a menu: its snoozed panes; {0}: how many" = [" · {0} snoozed", " · {0} snoozed"], [" · {0} pospuesto", " · {0} pospuestos"], [" · {0} odłożony", " · {0} odłożone", " · {0} odłożonych"];
    @plural TABS_PIECE "a menu's title: how many tabs it acts on; {0}: how many" = ["{0} tab", "{0} tabs"];
    @plural WHOLE_GROUPS "after it: groups with every tab in the menu's set; {0}: how many" = [" · {0} whole group", " · {0} whole groups"];
    @plural MACHINES "after it, when there is more than one: the machines of those tabs; {0}: how many" = [" · {0} machine", " · {0} machines"];
    @plural COUNTS_ASKS "the counts menu's title, after its head: panes that ask" = ["{0} asks", "{0} asks"], ["{0} pregunta", "{0} preguntas"], ["{0} pyta", "{0} pytają", "{0} pyta"];
    @plural COUNTS_ERRORS [same] "the counts menu's title: panes with an error" = ["{0} error", "{0} error"], ["{0} error", "{0} errores"], ["{0} błąd", "{0} błędy", "{0} błędów"];
    @plural COUNTS_DONE "the counts menu's title: panes that are done" = ["{0} done", "{0} done"], ["{0} hecho", "{0} hechos"], ["{0} zrobiony", "{0} zrobione", "{0} zrobionych"];
}
