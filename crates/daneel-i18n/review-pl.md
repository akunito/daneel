# Daneel's interface in Polish: the list to review

Generated from crates/daneel-i18n (`DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n`); do not edit. Write corrections beside it, by id.

| id | en | pl | where |
|---|---|---|---|
| OPEN_HERE | Open here | Otwórz tutaj | row menu (panel: . or right click on a row) |
| VIEW_ONLY | View only | Tylko podgląd | row menu (panel: . or right click on a row) |
| PEEK | Peek | Zerknij | row menu (panel: . or right click on a row): the item that shows the pane live in a popup, read-only (a noun: "Vistazo") |
| MOVE_TO | Move to ▸ | Przenieś do ▸ | row menu (panel: . or right click on a row) |
| FORK_HERE | Fork here… | Rozwidl tutaj… | row menu (panel: . or right click on a row) |
| CONTINUE_HERE | Continue here | Kontynuuj tutaj | row menu (panel: . or right click on a row) |
| RENAME | Rename… | Zmień nazwę… | row menu (panel: . or right click on a row) |
| MARK_SEEN | Mark seen | Oznacz widziane | row menu (panel: . or right click on a row) |
| UNSNOOZE | Unsnooze | Anuluj drzemkę | row menu (panel: . or right click on a row) |
| SNOOZE | Snooze {0} m | Drzemka {0} min | row menu (panel: . or right click on a row): {0}: minutes |
| EXPORT_AS | Export as ▸ | Eksportuj jako ▸ | row menu (panel: . or right click on a row) |
| EXPORT | Export | Eksport | row menu (panel: . or right click on a row): before ": why", when an export cannot start |
| COPY_TARGET_ID | Copy target id | Kopiuj id celu | row menu (panel: . or right click on a row) |
| HOST | Host {0} ▸ | Komputer {0} ▸ | row menu (panel: . or right click on a row): {0}: the host as shown |
| WAKE | Wake {0} | Obudź {0} | row menu (panel: . or right click on a row): {0}: the host as shown |
| CLOSE_VIEW | Close view | Zamknij widok | row menu (panel: . or right click on a row) |
| NOT_BUILT | not built yet | jeszcze niedostępne | row menu (panel: . or right click on a row): beside an item that does nothing yet, dim |
| SAVED_TO | saved to  | zapisywane w  | row menu (panel: . or right click on a row): the line under the export items, before the folder |
| NO_SERVER | no tmux server answers there | żaden serwer tmux tam nie odpowiada | row menu (panel: . or right click on a row): why an item is dim: the host answers but has no tmux server |
| IS_OFF | {0} is off | {0} jest wyłączony | row menu (panel: . or right click on a row): {0}: the host |
| IS_RECONNECTING | {0} is reconnecting | {0}: łączenie | row menu (panel: . or right click on a row): {0}: the host |
| MUST_FIX | {0}: a person must fix it | {0}: wymaga ręcznej interwencji | row menu (panel: . or right click on a row): {0}: the host |
| IS_ONLINE | {0} is online | {0} jest online | row menu (panel: . or right click on a row): {0}: the host |
| THIS_DOES_NOT_ANSWER | this machine does not answer | ten komputer nie odpowiada | row menu (panel: . or right click on a row) |
| ONLY_HERE_SO_FAR | so far only on this machine | na razie tylko na tym komputerze | row menu (panel: . or right click on a row) |
| RUNS_HERE | it runs here: Enter goes to it | działa tu: Enter tam przenosi | row menu (panel: . or right click on a row) |
| TYPING_VIEW_OPEN | a view to type into is open for it: Enter goes to it | ma otwarty widok do pisania: Enter tam przenosi | row menu (panel: . or right click on a row) |
| AGENT_SENT_SHOW | its agent is sent along with every call: to show a pane it has to be installed there | agent jest wysyłany z każdym wywołaniem: by pokazać panel, musi być tam zainstalowany | row menu (panel: . or right click on a row) |
| AGENT_SENT_CHANGE | its agent is sent along with every call: to change a pane there it has to be installed there | agent jest wysyłany z każdym wywołaniem: by zmienić tam panel, musi być tam zainstalowany | row menu (panel: . or right click on a row) |
| NOT_DONE | it is not done | nie skończył | row menu (panel: . or right click on a row): why Mark seen is dim: the agent has not finished |
| DOES_NOT_ASK | it does not ask | o nic nie pyta | row menu (panel: . or right click on a row): why Snooze is dim: the agent asks nothing |
| NO_VIEW_RUNS_HERE | it is no view: it runs here | to nie widok: działa tutaj | row menu (panel: . or right click on a row) |
| NOT_OPEN_HERE | not open here | nie jest tu otwarty | row menu (panel: . or right click on a row): why Close view is dim: no view of that pane is open on this machine |
| MACHINE_YOU_ARE_ON | it is the machine you are on | to komputer, na którym jesteś | row menu (panel: . or right click on a row) |
| NO_WAKE_ADDRESS | no wake address | brak adresu WoL | row menu (panel: . or right click on a row): WoL: Wake-on-LAN, as README.es.md names it; the long forms were cut at 45 columns |
| NOTHING_SELECTED | nothing is selected | nic nie jest zaznaczone | row menu (panel: . or right click on a row): said at the bottom when a key needs a row and none is selected |
| PANE_GONE | that pane is gone | tego panelu już nie ma | row menu (panel: . or right click on a row): said at the bottom when the selected pane has closed meanwhile |
| PLAIN_TEXT | Plain text · the pane | Zwykły tekst · panel | row menu (panel: . or right click on a row) |
| MARKDOWN_TRANSCRIPT | Markdown transcript | Zapis w Markdown | row menu (panel: . or right click on a row) |
| REBUILT_SCREEN | Rebuilt screen · its colours | Odtworzony ekran · z kolorami | row menu (panel: . or right click on a row) |
| VIEW_IN_TAB | View it in a tab | Pokaż w karcie | row menu (panel: . or right click on a row): as wide as the English: at 45 columns the label column is no wider (the export submenu) |
| COPY_MARKDOWN | Copy as Markdown | Kopiuj jako Markdown | row menu (panel: . or right click on a row) |
| PANEL_FOR | Panel for {0} | Panel dla {0} | row menu (panel: . or right click on a row): {0}: the host |
| NEW_SESSION_ON | New session on {0}… | Nowa sesja na {0}… | row menu (panel: . or right click on a row): {0}: the host |
| NOT_ONLINE | not online | nie jest online | row menu (panel: . or right click on a row): why New session is dim in the Host submenu |
| WHAT_TO_DO | What to do… | Co zrobić… | row menu (panel: . or right click on a row) |
| RETRY_NOW | Retry now | Ponów teraz | row menu (panel: . or right click on a row) |
| DOCTOR | Doctor | Diagnostyka | row menu (panel: . or right click on a row): the Host submenu's item that checks the connection to that host |
| RENAME_ALIAS | Rename (alias)… | Zmień nazwę (alias)… | row menu (panel: . or right click on a row) |
| SHOW_IN_BAR | Show in bar | Pokaż na pasku | row menu (panel: . or right click on a row) |
| HIDE_FROM_BAR | Hide from bar | Ukryj na pasku | row menu (panel: . or right click on a row) |
| SETTINGS_FOR | Settings for {0}… | Ustawienia: {0}… | row menu (panel: . or right click on a row): {0}: the host |
| EXPORT_TITLE |  export {0} · {1} as  |  eksport {0} · {1} jako  | row menu (panel: . or right click on a row): the export submenu's title: {0} the host, {1} the tab a tab's name makes it any width: cut at its end, it keeps what it exports and of which host |
| HERE | here | tutaj | row menu (panel: . or right click on a row): the Host submenu's title, after the host: its state (this machine) |
| ONLINE | online | online | row menu (panel: . or right click on a row): the Host submenu's title, after the host: its state |
| RECONNECTING | reconnecting | ponowne łączenie | row menu (panel: . or right click on a row): the Host submenu's and the row menu's title, after the host or pane: its state |
| PERSON_MUST_FIX | a person must fix it | wymaga ręcznej interwencji | row menu (panel: . or right click on a row): the Host submenu's and the row menu's title: its state (a login or key needs you) |
| OFF | off | wyłączony | row menu (panel: . or right click on a row): the Host submenu's and the row menu's title: its state (the host does not answer) |
| SNOOZED | snoozed | odłożony | row menu (panel: . or right click on a row): the row menu's title, after the pane: it is snoozed |
| ITEM_WHY | {0}: {1} | {0}: {1} | row menu (panel: . or right click on a row): "label: why", when an item cannot be done (both are texts of this table); one text, so that a language can order them its way |
| DO_IT | do it | wykonaj | row menu (panel: . or right click on a row): the footer while the menu is open: ⏎ … |
| CHOOSE | choose | wybierz | row menu (panel: . or right click on a row): the footer while the menu is open: ↑↓ … |
| BACK_TO_LIST | back to the list | wróć do listy | row menu (panel: . or right click on a row): the footer while the menu is open: esc … |
| BACK_TO_MENU | back to the menu | wróć do menu | row menu (panel: . or right click on a row): the footer while a submenu is open: esc … |
