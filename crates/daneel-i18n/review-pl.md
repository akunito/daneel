# Daneel's interface in Polish: the list to review

Generated from crates/daneel-i18n (`DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n`); do not edit. Write corrections beside it, by id.

## Questions for the reviewer

1. "pane" (a tmux pane) and "panel" (Daneel's panel) were both "panel". Used meanwhile: a pane is "panel", Daneel's panel is "tablica". The alternative to weigh: a pane is "okienko" (as other Polish software names a split of a window; not checked here) and Daneel's panel keeps "panel", the plain Polish word for a dashboard.
2. One action, one word in every surface: the glossary below, held by a test. View only is "Tylko podgląd", while a view is "widok" and "podgląd" is also a preview ("podgląd ścieżki"): should view only be "Tylko widok"?
3. kill and close pane: tmux's prefix table says "kill pane" (zabij panel) where the pane menu says "Close pane" (zamknij panel) for the same pane gone. Proposal: the prefix table's English becomes "close pane" too; kill stays for a tab ("zabij kartę").

## One word per thing (glossary.rs)

A word ending in * stands for any ending of it.

| thing | en | pl | what it is |
|---|---|---|---|
| PANE | pane, panes | panel* | a tmux pane |
| PANEL | panel, panels | tablic* | Daneel's panel (the command stays `daneel panel`) |
| SNOOZE | snooz* | odłóż, odłoż* | to hide what waits for some minutes |
| UNSNOOZE | unsnooz* | przywróć, przywróc* | to end a snooze before its time |
| KILL | kill* | zabij* | to end a tab, or a pane, and what runs in it (tmux's kill-window, kill-pane; in a pill's menu it asks first when something would be lost, as the README says) |
| CLOSE_PANE | close pane, close panes | zamknij panel* | the pane menu's Close pane (it asks first when something would be lost, as Kill does, the README says) |
| RESPAWN | respawn* | restartuj* | to start a dead pane's command again |
| PEEK | peek* | zerknij* | a pane shown live in a popup, no tab (a noun on the menus) |
| VIEW_ONLY | view only | tylko podgląd | another machine's pane in a tab that types nothing until i |
| VIEW | view, views | widok* | a tab showing another machine's pane (view only is a kind of it) |
| DOCTOR | doctor | diagnosty* | the check of every machine (the command stays `daneel doctor`) |

## The texts

| id | en | pl | where |
|---|---|---|---|
| OPEN_HERE | Open here | Otwórz tutaj | row menu (panel: . or right click on a row) |
| VIEW_ONLY | View only | Tylko podgląd | row menu (panel: . or right click on a row) |
| PEEK | Peek | Zerknij | row menu (panel: . or right click on a row): the item that shows the pane live in a popup, read-only (a noun) |
| MOVE_TO | Move to ▸ | Przenieś do ▸ | row menu (panel: . or right click on a row) |
| FORK_HERE | Fork here… | Rozwidl tutaj… | row menu (panel: . or right click on a row) |
| CONTINUE_HERE | Continue here | Kontynuuj tutaj | row menu (panel: . or right click on a row) |
| RENAME | Rename… | Zmień nazwę… | row menu (panel: . or right click on a row) |
| MARK_SEEN | Mark seen | Oznacz widziane | row menu (panel: . or right click on a row) |
| UNSNOOZE | Unsnooze | Przywróć | row menu (panel: . or right click on a row) |
| SNOOZE | Snooze {0} m | Odłóż na {0} min | row menu (panel: . or right click on a row): {0}: minutes |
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
| PANEL_FOR | Panel for {0} | Tablica dla {0} | row menu (panel: . or right click on a row): {0}: the host |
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
| EVERY_LIST | every list and menu | wszystkie listy i menu | help (panel: ?) |
| FIND | find | szukaj | help (panel: ?) |
| A_SESSION | a session | sesja | help (panel: ?) |
| A_HOST | a host · daneel | komputer · daneel | help (panel: ?) |
| COPY_MODE_TITLE | copy mode · on a selection | tryb kopiowania · na zaznaczeniu | help (panel: ?) |
| A_VIEWER | a viewer | podglądarka | help (panel: ?) |
| PREFIX_KEY | prefix {0} · anywhere | prefiks {0} · wszędzie | help (panel: ?): {0}: the prefix key, as tmux reports it |
| PREFIX_ANYWHERE | prefix · anywhere | prefiks · wszędzie | help (panel: ?) |
| YOURS | yours and your plugins, shown so nothing collides | twoje i twoich wtyczek, by nic nie kolidowało | help (panel: ?) |
| MOVE | move | przesuń | help (panel: ?) |
| FIRST_LAST | first · last | pierwszy · ostatni | help (panel: ?) |
| OTHER_HOST | other host | inny komputer | help (panel: ?) |
| DO_IT_OPEN_HERE | do it · open here | wykonaj · otwórz tutaj | help (panel: ?) |
| CLOSE_BACK | close, back · C-c | zamknij, wstecz · C-c | help (panel: ?) |
| CLOSE_BACK_ESC | close, back · {0}, C-c | zamknij, wstecz · {0}, C-c | help (panel: ?): {0}: the other close keys, joined with ", " (esc is written first) |
| FILTER | filter | filtruj | help (panel: ?) |
| MENU_OF_THIS_ROW | menu of this row | menu tego wiersza | help (panel: ?) |
| COMMAND_PALETTE | command palette | paleta poleceń | help (panel: ?) |
| PICK_A_HOST | pick a host, pane, link… | wskaż komputer, panel… | help (panel: ?): the help's words column is 27 cells at its narrowest (three columns of 38, a key column of 10): written for it |
| THIS_SCREEN | this screen | ten ekran | help (panel: ?) |
| STATES_ORDER | asks → errors → done → working → all | pyta → błędy → zrobione → pracuje → wszystkie | help (panel: ?) |
| NEXT_NEEDS_PREFIX | next that needs you (prefix a) | następny do zrobienia (prefiks a) | help (panel: ?) |
| BACK_WHERE_BEGAN | back where it began (prefix b) | wróć na start (prefiks b) | help (panel: ?) |
| MISSED_NOTIFICATIONS | missed notifications | nieodebrane powiadomienia | help (panel: ?) |
| UNDO_LAST | undo the last snooze, seen, rename | cofnij ostatnie: odłożenie, widziane, zmianę nazwy | help (panel: ?) |
| VIEW_ONLY_I_TYPES | view only · i types into it | tylko podgląd · i pisze | help (panel: ?) |
| PEEK_NO_TAB | peek, no tab | zerknij, bez karty | help (panel: ?) |
| MOVE_TO_HELP | move to ▸ | przenieś do ▸ | help (panel: ?) |
| FORK_HERE_HELP | fork here | rozwidl tutaj | help (panel: ?) |
| CONTINUE_HERE_HELP | continue here | kontynuuj tutaj | help (panel: ?) |
| TAKE_IT_OVER | take it over here | przejmij tutaj | help (panel: ?) |
| RENAME_KEY | rename | zmień nazwę | help (panel: ?) |
| MARK_SEEN_KEY | mark seen | oznacz widziane | help (panel: ?) |
| SNOOZE_M | snooze {0} m · unsnooze | odłóż na {0} min · przywróć | help (panel: ?): {0}: minutes |
| EXPORT_AS_HELP | export as ▸ | eksportuj jako ▸ | help (panel: ?) |
| COPY_KEY | copy | kopiuj | help (panel: ?) |
| COPY_ITS_ID | copy its id | kopiuj jego id | help (panel: ?) |
| SWAP_WITH | swap with… | zamień z… | help (panel: ?) |
| SWAP_LEFT_RIGHT | swap left · right (tab menu) | zamień lewo · prawo (menu karty) | help (panel: ?) |
| NEW_TAB_TAB_MENU | new tab (tab menu) | nowa karta (menu karty) | help (panel: ?) |
| SPLIT_BESIDE | split beside · below | podziel obok · poniżej | help (panel: ?) |
| CLICKS_GO_TO_APP | clicks go to the app | kliknięcia do aplikacji | help (panel: ?) |
| RESPAWN_TAB_MENU | respawn (tab menu) | restartuj (menu karty) | help (panel: ?) |
| CLOSE_VIEW_KILL | close view · kill · close pane | zamknij widok · zabij · zamknij panel | help (panel: ?) |
| HOST_HELP | host ▸ | komputer ▸ | help (panel: ?) |
| NEW_SESSION_ON_HELP | new session on… | nowa sesja na… | help (panel: ?) |
| WAKE_HELP | wake | obudź | help (panel: ?) |
| RETRY_NOW_HELP | Retry now | Ponów teraz | help (panel: ?) |
| DOCTOR_HELP | doctor | diagnostyka | help (panel: ?) |
| HIDE_FROM_BAR_SHOW | hide from bar · show | ukryj na pasku · pokaż | help (panel: ?) |
| SETTINGS_KEY | settings | ustawienia | help (panel: ?) |
| COPY_AS_MARKDOWN_HELP | copy as Markdown | kopiuj jako Markdown | help (panel: ?) |
| TRANSLATE_IMPROVE | translate · improve | tłumacz · popraw | help (panel: ?) |
| SEND_TO_SESSION | send to a session… | wyślij do sesji… | help (panel: ?) |
| PREVIEW_THE_PATH | preview the path | podgląd ścieżki | help (panel: ?) |
| TOP_TMUX_G | top · tmux's g | początek · g tmux | help (panel: ?) |
| OPEN_OUTSIDE | open outside · via tunnel | otwórz osobno · tunelem | help (panel: ?) |
| EDIT_IN_EDITOR | edit in $EDITOR | edytuj w $EDITOR | help (panel: ?) |
| RAW_LINES_WRAP | raw · lines · wrap · follow | surowy · linie · zawijanie · śledź | help (panel: ?): a viewer not built yet, drawn dim: cut at its edge, its first words stay |
| DANEEL_PANEL | daneel panel | tablica daneela | help (panel: ?) |
| NEXT_NEEDS | next that needs you | następny do zrobienia | help (panel: ?) |
| BACK | back | wstecz | help (panel: ?) |
| MENU_OF_THIS_TAB | menu of this tab | menu tej karty | help (panel: ?) |
| PREFIX_NOT_BOUND | {0} · not bound | {0} · nieprzypisany | help (panel: ?): {0}: the word of the prefix key |
| PREFIX_TAKEN | {0} · taken | {0} · zajęty | help (panel: ?): {0}: the word of the prefix key |
| SPLIT | split | podziel | help (panel: ?): what split-window / splitw is called here, in the prefix table |
| NEW_TAB | new tab | nowa karta | help (panel: ?) |
| NEXT | next | następna | help (panel: ?) |
| PREVIOUS | previous | poprzednia | help (panel: ?) |
| LAST_TAB | last tab | ostatnia karta | help (panel: ?) |
| A_TAB | a tab | karta | help (panel: ?) |
| RENAME_CMD | rename | zmień nazwę | help (panel: ?) |
| KILL_TAB | kill tab | zabij kartę | help (panel: ?) |
| KILL_PANE | kill pane | zabij panel | help (panel: ?) |
| PANES | panes | panele | help (panel: ?) |
| RESIZE | resize | zmień rozmiar | help (panel: ?) |
| SWAP | swap | zamień | help (panel: ?) |
| COPY_MODE | copy | kopiuj | help (panel: ?) |
| PASTE | paste | wklej | help (panel: ?) |
| YOUR_MENU | your menu | twoje menu | help (panel: ?) |
| TMUX_LIST_KEYS | tmux list-keys | tmux list-keys | help (panel: ?): tmux's own list-keys command, as a word |
| RELOAD | reload | przeładuj | help (panel: ?) |
| SESSIONS | sessions | sesje | help (panel: ?) |
| DETACH | detach | odłącz | help (panel: ?) |
| PROMPT | prompt | wiersz poleceń | help (panel: ?) |
| BREAK_PANE | break pane | wydziel panel | help (panel: ?) |
| JOIN_PANE | join pane | dołącz panel | help (panel: ?) |
| PANE_BACK_IN_SIGHT | the selected pane is back in sight: do it there | wybrany panel znów jest widoczny: zrób to tam | help (panel: ?) |
| BACK_TO_QUEUE | back to the queue first | najpierw wróć do kolejki | help (panel: ?) |
| NOTHING_FOUND | nothing found | nic nie znaleziono | help (panel: ?) |
| NOT_BUILT_YET | not built yet | jeszcze niedostępne | help (panel: ?) |
| KEY_TO_PRESS | a key to press, not a thing to do from here | klawisz do naciśnięcia, nie coś do zrobienia stąd | help (panel: ?) |
| MOUSE | mouse  | mysz  | help (panel: ?): the label before the mouse hints, with its space |
| MOUSE_HINT | click: counts → panel by state · chip → panel by host · pill → go · drag a pill → move · right-click → the menu of what is under it | klik: liczniki → tablica według stanu · czip → tablica według komputera · pigułka → idź · przeciągnij pigułkę → przenieś · prawy klik → menu tego, co jest pod spodem | help (panel: ?): the hints, in one sentence: · pieces, dropped whole from the right; "chip" and "pill" are the host chip and the pane pill |
| LEGEND | legend  | legenda  | help (panel: ?): the label before the legend, with its space |
| LEGEND_ASKS | asks | pyta | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_ERROR | error | błąd | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_DONE | done | zrobione | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_WORKING | working | pracuje | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_SNOOZED | snoozed | odłożony | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_ONLINE | online | online | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_RECONNECTING | reconnecting | łączenie | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_OFF | off | wyłączony | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_PERSON_MUST_FIX | a person must fix it | napraw ręcznie | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| FIND_PROMPT | find a key or what it does | znajdź klawisz lub to, co robi | help (panel: ?): the find field's placeholder, under the help's title |
| FOOT_BACK | back | wróć | help (panel: ?): the help's footer, after esc |
| FOOT_FIND | find | szukaj | help (panel: ?): the help's footer, after / |
| FOOT_DO_IT | on a found row: do it | wykonaj znalezione | help (panel: ?): the help's footer, after ⏎: Enter on a row the find found does what that key does |
| FOOT_FOUND | the found ones | znalezione | help (panel: ?): the help's footer while finding, after ↑↓ |
| FOOT_CLEAR | clear | wyczyść | help (panel: ?): the help's footer while finding, after esc: empties the find |
| FOOT_ONE_MEANING | one meaning per key on every surface | każdy klawisz znaczy to samo wszędzie | help (panel: ?): the help's footer, at its right when there is room for all of it |
| HELP_TITLE | keys · preset {0} · keys check: {1} | klawisze · preset {0} · {1} | help (panel: ?): the help's title: {0} the keys preset, {1} CONFLICTS (its count and word) |
| HELP_TITLE_TAKEN | keys · preset {0} · keys check: {1}, {2} | klawisze · preset {0} · {1}, {2} | help (panel: ?): the help's title: {0} the keys preset, {1} CONFLICTS, {2} TAKEN (each its count and word) |
| CONFLICTS | {0} conflict / {0} conflicts | {0} konflikt / {0} konflikty / {0} konfliktów | help (panel: ?): the help's title: how many keys collide (by the count: 1 / 2-4 / 5+) |
| TAKEN | {0} taken / {0} taken | {0} zajęty / {0} zajęte / {0} zajętych | help (panel: ?): the help's title: how many of Daneel's prefix keys another binding took (by the count: 1 / 2-4 / 5+) |
| NEXT_THAT_NEEDS_YOU | Next that needs you | Następny, który cię potrzebuje | command palette |
| BACK_TO_PREVIOUS | Back to the previous place | Wróć do poprzedniego miejsca | command palette |
| DANEEL_PANEL_ACTION | Daneel panel | Tablica daneela | command palette |
| NEW_SESSION | New session… | Nowa sesja… | command palette |
| SETTINGS | Settings… | Ustawienia… | command palette |
| PANEL_ASKS | Panel: only what asks | Tablica: tylko to, co pyta | command palette |
| PANEL_FAILED | Panel: only what failed | Tablica: tylko to, co się nie udało | command palette |
| PANEL_DONE | Panel: only what is done | Tablica: tylko to, co zrobione | command palette |
| PANEL_WORKING | Panel: only what works | Tablica: tylko to, co pracuje | command palette |
| KIND_ACTION | action | akcja | command palette: a kind's name, in the row's right tail and the closest line |
| KIND_SESSION | session | sesja | command palette |
| KIND_HOST | host | komputer | command palette |
| KIND_ACTIONS | actions | akcje | command palette |
| KIND_HOSTS | hosts | komputery | command palette |
| KIND_SESSIONS | sessions | sesje | command palette |
| ALSO_SESSION |  · session  |  · sesja  | command palette: before the session's name, as the row says why it is there |
| ALSO_FOLDER |  · folder  |  · katalog  | command palette: before the folder's name, as the row says why it is there |
| SERVICE_NOT_ANSWERED | the service has not answered yet | usługa jeszcze nie odpowiedziała | command palette |
| NOTHING_NEEDS_YOU | nothing needs you | nic cię nie potrzebuje | command palette |
| NOTHING_TO_RUN | nothing to run | nic do uruchomienia | command palette |
| COUNT | {0} of {1} | {0} z {1} | command palette: {0}: how many are shown, {1}: how many there are |
| PALETTE_TITLE | palette | paleta | command palette: the popup's title |
| NARROW | narrow with a first character: | zawęź pierwszym znakiem: | command palette: before "> actions @ hosts # sessions": what the first character typed narrows to |
| RUN | run | uruchom | command palette |
| SELECT | select | wybierz | command palette |
| COMPLETE | complete | uzupełnij | command palette |
| CLOSE | close | zamknij | command palette: the footer's last hint: dropped whole where a translation leaves no room for it (esc closes, as everywhere) |
| RANKED | ranked by match, then by how often and how lately you used it | według dopasowania, potem częstotliwości i świeżości | command palette |
| NOTHING_MATCHES | nothing matches | nic nie pasuje | command palette |
| NOTHING_MATCHES_OPEN | Nothing matches " | Nic nie pasuje do „ | command palette: before the typed text, with its opening quote |
| NOTHING_MATCHES_CLOSE | ". | ”. | command palette: after the typed text: its closing quote and the full stop |
| CLOSEST | closest  | najbliższy  | command palette: the label before the closest match, with its space |
| KIND_WHY | {0} · {1} | {0} · {1} | command palette: "kind · why", when the closest cannot be run (both are texts of this table) |
| SELECTS_CLOSEST | selects the closest ·  | wybiera najbliższy ·  | command palette: the line under the closest match, with its separator |
| CLOSES | closes | zamyka | command palette |
| NO_OTHER_HOST | no other host is configured · daneel init --detect | nie skonfigurowano innego komputera · daneel init --detect | command palette: the command is a name: daneel init --detect |
| TABS_FROM_SERVICE | tabs come from the service · {0} | karty pochodzą z usługi · {0} | command palette: {0}: why the service has no tabs |
| RECENT | recent | ostatnio | command palette |
| NOT_HEARD | not heard from yet | jeszcze nic od niego nie słychać | command palette |
| NEW_AT | {0} › new | {0} › nowa | command palette: {0}: the host |
| NEW_SESSION_ON_HOST | New session on {0} | Nowa sesja na {0} | command palette: {0}: the host |
| HOSTS_NOT_READ | {0} host not read yet / {0} hosts not read yet | {0} komputer jeszcze nieodczytany / {0} komputery jeszcze nieodczytane / {0} komputerów jeszcze nieodczytanych | command palette: under 'nothing matches': {0} hosts the service has not read yet, where a session may be (by the count: 1 / 2-4 / 5+) |
| HEALTH_OK | answers · {0} pane / answers · {0} panes | odpowiada · {0} panel / odpowiada · {0} panele / odpowiada · {0} paneli | command palette: a host's row, at its right: it answers, with {0} panes (by the count: 1 / 2-4 / 5+) |
| SLID | what was selected left the list: press again for this one | zaznaczone zniknęło z listy: naciśnij ponownie, by wybrać to | shared (panel, menus, palette, settings): a brief message: the selected row moved between the key and what it does, so nothing was done |
| NO_HOST_ANSWERED | no host has answered yet | żaden komputer jeszcze nie odpowiedział | shared (panel, menus, palette, settings): where nothing waits only because no host has answered since the service started (palette, panel, menus) |
| NO_HOST_ANSWERS | no host answers | żaden komputer nie odpowiada | shared (panel, menus, palette, settings): where nothing waits and every host has answered with an error (palette, panel, menus) |
| NOTHING_YET | nothing yet · {0} host not read / nothing yet · {0} hosts not read | jeszcze nic · {0} komputer nieodczytany / jeszcze nic · {0} komputery nieodczytane / jeszcze nic · {0} komputerów nieodczytanych | shared (panel, menus, palette, settings): where nothing waits yet because {0} hosts have not answered since the service started (palette, panel, menus) (by the count: 1 / 2-4 / 5+) |
| UNKNOWN_COMMAND | no such command | nie ma takiego polecenia | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| USAGE | wrong arguments | nieprawidłowe argumenty | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_MISSING | no configuration file | brak pliku konfiguracji | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_READ | a configuration file cannot be read | nie można odczytać pliku konfiguracji | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_SYNTAX | a configuration file cannot be parsed | nie można przetworzyć pliku konfiguracji | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_INVALID | a configuration value is wrong | wartość w konfiguracji jest nieprawidłowa | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_WRITE | the configuration cannot be written | nie można zapisać konfiguracji | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| MANAGED_FILE | the configuration file is somebody else's to write | plik konfiguracji zapisuje inny program | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_HOSTS | the configuration has no enabled hosts | konfiguracja nie ma włączonych komputerów | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| SPAWN | an external program could not be started | nie udało się uruchomić zewnętrznego programu | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_KEY_UNKNOWN | the host's SSH key is not in known_hosts | klucza SSH komputera nie ma w known_hosts | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_KEY_CHANGED | the host's SSH key is not the known one | klucz SSH komputera nie jest znanym kluczem | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_AUTH | the host refused the SSH login | komputer odrzucił logowanie SSH | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_UNREACHABLE | the SSH connection failed | połączenie SSH nie powiodło się | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_TIMEOUT | the host did not answer in time | komputer nie odpowiedział na czas | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_MISSING | daneel-agent is not installed on the host | daneel-agent nie jest zainstalowany na komputerze | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_PROTOCOL | the agent's answer is not understood | odpowiedź agenta jest niezrozumiała | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_ERROR | the agent reported an error | agent zgłosił błąd | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| TMUX_DOWN | no tmux server is running on the host | na komputerze nie działa żaden serwer tmux | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_RUNTIME_DIR | XDG_RUNTIME_DIR is not set | XDG_RUNTIME_DIR nie jest ustawiony | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| ALREADY_RUNNING | the client service is already running | usługa klienta już działa | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| UNKNOWN | the client service does not know | usługa klienta tego nie wie | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_SERVICE | no client service is running, or it does not answer | usługa klienta nie działa lub nie odpowiada | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_TERMINAL | there is no terminal to draw in | nie ma terminala do rysowania | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| OUTPUT | the output could not be written | nie udało się zapisać wyjścia | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CODE_PANE_GONE | the pane, or its tmux server, is gone | panelu lub jego serwera tmux już nie ma | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| TOO_LARGE | more than can be taken at once | więcej, niż można przyjąć naraz | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FILE_EXISTS | the file is already there, and nothing is overwritten | plik już istnieje i nic nie zostaje nadpisane | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FILE_WRITE | a file cannot be written | nie można zapisać pliku | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FOLDER_NOT_PRIVATE | the folder is not one that only you can use | folder nie jest dostępny tylko dla ciebie | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NAME_TAKEN | a window of that name is already there | okno o tej nazwie już istnieje | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FOLDER_MISSING | the folder does not exist there, and daneel never creates one | folder tam nie istnieje, a daneel nigdy go nie tworzy | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| OUTSIDE_HOME | the folder is not in the home of that host's login, where daneel starts sessions | folder nie leży w katalogu domowym loginu na tym komputerze, gdzie daneel uruchamia sesje | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| PROGRAM_MISSING | the program is not on that host's PATH | programu nie ma w PATH tego komputera | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| INSTALL_AGENT_SET_DELIVER | install the agent on that host and set deliver = "installed" | zainstaluj agenta na tym komputerze i ustaw deliver = "installed" | error lines: what to do (after what went wrong): configuration words (deliver = "installed") stay as they are typed |
| INSTALL_AGENT_OR_STREAM | install daneel-agent there (same version as here); or set hosts.{0}.deliver = "streamed" where you log in with your own key, not ssh.identity's (streamed, a key must be allowed to run anything) | zainstaluj tam daneel-agent (tę samą wersję co tutaj); albo ustaw hosts.{0}.deliver = "streamed" tam, gdzie logujesz się własnym kluczem, nie kluczem z ssh.identity (przy streamed klucz musi móc uruchamiać wszystko) | error lines: what to do (after what went wrong): {0}: the host |
| UPDATE_AGENT_ON | update daneel-agent on {0} to {1}, the version of daneel here | zaktualizuj daneel-agent na {0} do {1}, wersji daneel tutaj | error lines: what to do (after what went wrong): {0}: the host, {1}: this daneel's version |
| UPDATE_DANEEL_HERE | update daneel here to the version of {0}'s daneel-agent: it speaks protocol {1} | zaktualizuj daneel tutaj do wersji daneel-agent z {0}: używa protokołu {1} | error lines: what to do (after what went wrong): {0}: the host, {1}: the protocol its agent speaks |
| INSTALL_AGENT_BESIDE | install daneel-agent beside daneel, of the same version | zainstaluj daneel-agent obok daneel, w tej samej wersji | error lines: what to do (after what went wrong) |
| KEY_CHANGED | find out why the key changed before trusting it, then replace it in known_hosts | ustal, dlaczego klucz się zmienił, zanim mu zaufasz, a potem zastąp go w known_hosts | error lines: what to do (after what went wrong) |
| KEY_REVOKED | do not use the host until you know why its key was revoked | nie używaj komputera, dopóki nie wiesz, dlaczego jego klucz unieważniono | error lines: what to do (after what went wrong) |
| KEY_UNKNOWN | check the key's fingerprint and add it to known_hosts | sprawdź odcisk klucza i dodaj go do known_hosts | error lines: what to do (after what went wrong) |
| AUTHORISE_KEY | authorise this machine's SSH key on the host | autoryzuj klucz SSH tej maszyny na komputerze | error lines: what to do (after what went wrong) |
| START_TMUX_ON | start tmux on {0} | uruchom tmux na {0} | error lines: what to do (after what went wrong): {0}: the host |
| INSTALL_TMUX_ON | install tmux on {0} | zainstaluj tmux na {0} | error lines: what to do (after what went wrong): {0}: the host |
| MACHINE_KEYS_FIRST | apply the machine keys before taking the name out, or set them in local.toml (E) | zastosuj ustawienia maszyny przed usunięciem nazwy albo ustaw je w local.toml (E) | error lines: what to do (after what went wrong): settings: an Apply that sets machine keys and unsets self.name; "(E)" is the key that overrides |
| NAME_THIS_MACHINE | give this machine a name (General, self.name), or override it here in local.toml (E) | nadaj tej maszynie nazwę (General, self.name) albo nadpisz to tutaj w local.toml (E) | error lines: what to do (after what went wrong): settings: a machine key while self.name is not set ("General" is the settings section) |
| SET_NAME_OR_SCOPE | set self.name in local.toml, or use --scope shared or local | ustaw self.name w local.toml albo użyj --scope shared lub local | error lines: what to do (after what went wrong): the command line's (config set, config import), and the setup popup's import: the options stay as they are typed |
| MOVE_INTO_LOCAL | move what it says into local.toml | przenieś jego zawartość do local.toml | error lines: what to do (after what went wrong): a local.json beside local.toml |
| SET_IN_HOME_MANAGER | set it in Home Manager (programs.daneel.settings; y copies the line), or override it here in local.toml (E) | ustaw to w Home Manager (programs.daneel.settings; y kopiuje wiersz) albo nadpisz to tutaj w local.toml (E) | error lines: what to do (after what went wrong): settings: a file Home Manager links; y is the key that copies the line |
| CHANGE_THERE_OR_LOCAL | change it there, or override it here in local.toml (E) | zmień to tam albo nadpisz to tutaj w local.toml (E) | error lines: what to do (after what went wrong): settings: a config.json beside config.toml, written by somebody else |
| CHANGE_THERE_OR_SCOPE | change it there, or use --scope local | zmień to tam albo użyj --scope local | error lines: what to do (after what went wrong): the command line's and the setup popup's: a config.json beside config.toml |
| CHANGE_THERE | change it there | zmień to tam | error lines: what to do (after what went wrong): a file that is a link something else writes |
| NIX_LINE | {0} | {0} | error lines: what to do (after what went wrong): {0}: the line Home Manager would need and the command for this machine alone, made by the command line (configuration words) |
| MAKE_PRIVATE | make it one: chmod 700 {0} | zrób to: chmod 700 {0} | error lines: what to do (after what went wrong): export: the folder exports go to is not private; {0}: the folder |
| MOVE_SOME_AWAY | move some of them away | przenieś część z nich gdzie indziej | error lines: what to do (after what went wrong): export: 99 files of that name are there |
| ANOTHER_NAME | choose another name, or move that file away | wybierz inną nazwę albo przenieś ten plik gdzie indziej | error lines: what to do (after what went wrong): export: the file is there already |
| NOT_FOUND_AGAIN | {0} · no one pane there is that one by its agent's session or its window's name · r looks again | {0} · żaden panel tam nie jest tym ani po sesji agenta, ani po nazwie okna · r szuka ponownie | error lines: what to do (after what went wrong): a view's tab: its pane was not found again; {0}: why the view ended (the English message) |
| NOT_STARTED_AS_VIEW | this pane was not started as that view (a `daneel view` typed in a shell, say), so it is not started again as another one · open that pane from the panel | ten panel nie został uruchomiony jako ten widok (np. `daneel view` wpisany w powłoce), więc nie zostanie uruchomiony ponownie jako inny · otwórz ten panel z tablicy | error lines: what to do (after what went wrong): a view's tab: found again, but the tab cannot start it |
| TRY_AGAIN_OR_CLOSE | r tries again · Enter closes this | r próbuje ponownie · Enter zamyka to | error lines: what to do (after what went wrong): a view's tab: its tmux does not say whether it is View only; r and Enter are keys |
| LINES_SHOWN | the lines to add were shown: put them there, then daneel doctor | pokazano wiersze do dodania: wstaw je tam, a potem daneel doctor | error lines: what to do (after what went wrong): setup: Home Manager writes the configuration, and the lines for it were shown |
| FOR_YOU_TO_DO | for you to do: {0} | do zrobienia: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): before what a person has to do (setup, settings, a configuration that does not load); {0}: what to do |
| FIX_LEAD | fix: | naprawa: | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, doctor: the lead of what to do, its lines indented under it |
| WRITTEN_THEN_RELOAD | written, then: {0} · R reloads the service | zapisano, potem: {0} · R przeładowuje usługę | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, after Apply; {0}: what went wrong; R is the key |
| WRITTEN_THEN | written, then: {0} | zapisano, potem: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, after Apply; {0}: what went wrong |
| NOTHING_WRITTEN | nothing written: {0} | nic nie zapisano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, after Apply; {0}: what went wrong |
| NOT_WRITTEN_AT | {0}: not written: {1} | {0}: nie zapisano: {1} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, export of the keys; {0}: the file, {1}: the system's reason |
| THERE_ALREADY | {0} is there already: nothing written | {0} już istnieje: nic nie zapisano | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, export of the keys; {0}: the file |
| NOT_COPIED_WHY | not copied ({0}): {1} | nie skopiowano ({0}): {1} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, y: {0}: why, {1}: the line |
| NO_DOCTOR | no doctor: {0} | brak diagnostyki: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings: the doctor of a host could not start; {0}: the system's reason |
| NO_DOCTOR_THREAD | no doctor, no thread for it: {0} | brak diagnostyki, brak dla niej wątku: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings; {0}: the system's reason |
| NOT_RELOADED | not reloaded: {0} | nie przeładowano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings: the service did not read the configuration again; {0}: why |
| SERVICE_NOT_RELOADED | the service was not reloaded: {0} | usługi nie przeładowano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): told after the settings popup closed; {0}: why |
| NO_NAME_LOCKED | this machine has no name: set self.name (General) first, or E overrides in local.toml | ta maszyna nie ma nazwy: najpierw ustaw self.name (General) albo E nadpisze to w local.toml | error lines: each surface's own words around an error (panel, settings, setup, new session): settings: why the machine fields are read-only; "General" is the section, E the key |
| TO_DO_CODE | {0} · for you to do: {1} ({2}, {3}) | {0} · do zrobienia: {1} ({2}, {3}) | error lines: each surface's own words around an error (panel, settings, setup, new session): new session: {0}: what went wrong, {1}: what to do, {2}: the error code, {3}: its exit number |
| NO_FOLDERS_LISTED | no folders listed: {0} | nie wylistowano folderów: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): new session: the folders of the host could not be listed; {0}: why |
| NOTHING_WAS_WRITTEN | nothing was written: {0} | nic nie zostało zapisane: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): setup, writing; {0}: what went wrong |
| WRITTEN_THEN_LOOK | {0} written, then: {1} · look at it before going on | zapisano {0}, potem: {1} · sprawdź to, zanim przejdziesz dalej | error lines: each surface's own words around an error (panel, settings, setup, new session): setup, writing; {0}: the files written, {1}: what went wrong |
| NOT_CHECKED_THREAD | not checked, no thread for it: {0} | nie sprawdzono, brak dla tego wątku: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): setup; {0}: the system's reason |
| CHANGED_MEANWHILE | a file changed meanwhile: nothing was written · ⏎ shows the change again | plik zmienił się w międzyczasie: nic nie zapisano · ⏎ pokazuje zmianę ponownie | error lines: each surface's own words around an error (panel, settings, setup, new session): setup: a file changed between the plan and the write; ⏎ is the key |
| NOT_ASKED_AGAIN | {0} · not asked again in this panel | {0} · ta tablica nie zapyta ponownie | error lines: each surface's own words around an error (panel, settings, setup, new session): panel, a peek at another machine's pane; {0}: what went wrong (a refused login or key) |
| REFUSED_LOGIN | {0} refused your login: not asked again in this panel | {0} odrzucił twoje logowanie: ta tablica nie zapyta ponownie | error lines: each surface's own words around an error (panel, settings, setup, new session): panel, a peek; {0}: the host |
| NOT_IN_CONFIG | that machine is not in this configuration | tej maszyny nie ma w tej konfiguracji | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: a row's machine left the configuration |
| NOT_UNDONE | not undone: {0} | nie cofnięto: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel, u; {0}: why |
| NOT_MARKED_SEEN | not marked seen: {0} | nie oznaczono jako widziane: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| NOT_RENAMED | not renamed: {0} | nie zmieniono nazwy: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| EXPORT_FAILED | export failed: {0} | eksport nie powiódł się: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| NOT_COPIED | not copied: {0} | nie skopiowano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| NOT_SNOOZED_NOW | it is not snoozed any more | nie jest już odłożony | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: Unsnooze of a pane that is not snoozed now |
| NO_LONGER_ASKS | it no longer asks | już o nic nie pyta | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: Snooze of a pane that asks nothing now |
| RESTART_FOR_SNOOZE | restart the service: it does not know snooze | uruchom usługę ponownie: nie zna polecenia „odłóż” | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: a service of before, which has no snooze |
| SNOOZE_NOT_TAKEN | the service did not take it | usługa tego nie przyjęła | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: the service refused the snooze |
| NO_SERVICE_UNIT | no service: systemctl --user start daneel | brak usługi: systemctl --user start daneel | error lines: each surface's own words around an error (panel, settings, setup, new session): panel footer (45 columns, whole) and settings: no service, with the user unit's command |
| NO_SERVICE_RUN | no service is running: daneel client run | usługa nie działa: daneel client run | error lines: each surface's own words around an error (panel, settings, setup, new session): panel footer (45 columns, whole) and settings: no service, with the command that runs one |
| CHIP_AUTH | auth | logowanie | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_HOST_KEY | host key | klucz | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_NO_TMUX | no tmux | brak tmux | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_NO_AGENT | no agent | brak agenta | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_VERSION | version | wersja | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_UNREACHABLE | unreachable | nieosiągalny | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_TIMED_OUT | timed out | za długo | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_NO_ANSWER | no answer | brak odpowiedzi | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| SELF_NAME | this machine's name; its machine.<name> table goes before everything but local | nazwa tej maszyny; jej tabela machine.<name> ma pierwszeństwo przed wszystkim oprócz local | configuration keys (settings: a key's description line; the CLI prints the English): settings, self: this machine's name; its machine.<name> table goes before everything but local |
| HOSTS_NAME_SSH | what ssh connects to: an alias of the ssh configuration or user@host | z czym łączy się ssh: alias z konfiguracji ssh lub user@host | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: what ssh connects to: an alias of the ssh configuration or user@host |
| HOSTS_NAME_SSH_UNSET | the name | nazwa | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset hosts.<name>.ssh amounts to |
| HOSTS_NAME_AGENT | the program that answers on that host | program, który odpowiada na tym komputerze | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: the program that answers on that host |
| HOSTS_NAME_DELIVER | streamed: the agent is sent along with every call | streamed: agent jest wysyłany z każdym wywołaniem | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: streamed: the agent is sent along with every call |
| HOSTS_NAME_ENABLED | false: listed in the configuration, not asked | false: widnieje w konfiguracji, nie jest pytany | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: false: listed in the configuration, not asked |
| HOSTS_NAME_ALIAS | what the bar, the panel and the menus show for it; the name stays what commands use | co pokazują pasek, tablica i menu; nazwa pozostaje tym, czego używają polecenia | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: what the bar, the panel and the menus show for it; the name stays what commands use |
| HOSTS_NAME_ALIAS_UNSET | the name | nazwa | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset hosts.<name>.alias amounts to |
| HOSTS_NAME_NEW_ROOTS | folders besides the login's home where New session may start one (their real paths, links followed) | foldery oprócz katalogu domowego loginu, gdzie Nowa sesja może rozpocząć jedną (ich prawdziwe ścieżki, podążając za linkami) | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: folders besides the login's home where New session may start one (their real paths, links followed) |
| HOSTS_NAME_NEW_ROOTS_UNSET | the login's home only | tylko katalog domowy loginu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset hosts.<name>.new_roots amounts to |
| TMUX_PUSH | the service keeps the bar's lines in the local tmux server | usługa przechowuje linie paska na lokalnym serwerze tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings, tmux: the service keeps the bar's lines in the local tmux server |
| TMUX_SOCKET | the local tmux server's socket | socket lokalnego serwera tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings, tmux: the local tmux server's socket |
| TMUX_SOCKET_UNSET | found as tmux would | znajdowane tak, jak zrobiłby to tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset tmux.socket amounts to |
| PANEL_PRESET | the panel's keys: default or vim | klawisze tablicy: default lub vim | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: the panel's keys: default or vim |
| PANEL_SIZE | the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%) | okno podręczne tablicy, szerokość x wysokość klienta, w kliencie o 140 kolumnach lub więcej (węższy: 96%x90%) | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%) |
| PANEL_PREVIEW_LINES | lines of the selected pane under the panel's list; 0: none | linie wybranego panelu pod listą tablicy; 0: żadna | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: lines of the selected pane under the panel's list; 0: none |
| PANEL_SHOW_SHELLS | the panel lists panes with no agent in them too; off, it lists agents only | tablica pokazuje też panele bez agenta; off, pokazuje tylko agentów | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: the panel lists panes with no agent in them too; off, it lists agents only |
| PANEL_KEY | a key of the panel, or a list of them | klawisz tablicy lub ich lista | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: a key of the panel, or a list of them |
| PANEL_KEYS_OPEN_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.open amounts to |
| PANEL_KEYS_DOWN_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.down amounts to |
| PANEL_KEYS_UP_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.up amounts to |
| PANEL_KEYS_PAGE_DOWN_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.page_down amounts to |
| PANEL_KEYS_PAGE_UP_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.page_up amounts to |
| PANEL_KEYS_FIRST_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.first amounts to |
| PANEL_KEYS_LAST_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.last amounts to |
| PANEL_KEYS_NEXT_GROUP_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.next_group amounts to |
| PANEL_KEYS_PREV_GROUP_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.prev_group amounts to |
| PANEL_KEYS_FILTER_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.filter amounts to |
| PANEL_KEYS_STATE_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.state amounts to |
| PANEL_KEYS_SEEN_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.seen amounts to |
| PANEL_KEYS_SNOOZE_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.snooze amounts to |
| PANEL_KEYS_HELP_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.help amounts to |
| PANEL_KEYS_CLOSE_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.close amounts to |
| PANEL_KEYS_MENU_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.menu amounts to |
| PANEL_KEYS_RENAME_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.rename amounts to |
| PANEL_KEYS_EXPORT_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.export amounts to |
| PANEL_KEYS_COPY_ID_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.copy_id amounts to |
| PANEL_KEYS_HOST_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.host amounts to |
| PANEL_KEYS_CLOSE_VIEW_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.close_view amounts to |
| PANEL_KEYS_MISSED_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.missed amounts to |
| PANEL_KEYS_NEW_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.new amounts to |
| PANEL_KEYS_UNDO_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.undo amounts to |
| PANEL_KEYS_VIEW_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.view amounts to |
| PANEL_KEYS_PEEK_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.peek amounts to |
| POLL_INTERVAL_MS | how often the hosts are asked | jak często komputery są pytane | configuration keys (settings: a key's description line; the CLI prints the English): settings, poll: how often the hosts are asked |
| POLL_TIMEOUT_MS | how long an answer may take | jak długo może trwać odpowiedź | configuration keys (settings: a key's description line; the CLI prints the English): settings, poll: how long an answer may take |
| SSH_PROGRAM | the ssh client | klient ssh | configuration keys (settings: a key's description line; the CLI prints the English): settings, ssh: the ssh client |
| SSH_CONFIG | ssh -F: another ssh configuration | ssh -F: inna konfiguracja ssh | configuration keys (settings: a key's description line; the CLI prints the English): settings, ssh: ssh -F: another ssh configuration |
| SSH_CONFIG_UNSET | the user's own | własny użytkownika | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset ssh.config amounts to |
| SSH_IDENTITY | the key the service logs in with (absolute, no " or %) | klucz, którym loguje się usługa (bezwzględna ścieżka, bez " ani %) | configuration keys (settings: a key's description line; the CLI prints the English): settings, ssh: the key the service logs in with (absolute, no " or %) |
| SSH_IDENTITY_UNSET | the user's keys | klucze użytkownika | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset ssh.identity amounts to |
| LOG_LEVEL | how much the service logs | jak dużo loguje usługa | configuration keys (settings: a key's description line; the CLI prints the English): settings, log: how much the service logs |
| STALE_AFTER_S | a host silent this long is off (·); until then what it said holds (◐) | komputer milczący tak długo jest wyłączony (·); do tego czasu obowiązuje to, co powiedział (◐) | configuration keys (settings: a key's description line; the CLI prints the English): settings, stale: a host silent this long is off (·); until then what it said holds (◐) |
| COUNTS_STALE_HOSTS | what a stale host last said is in the counts | to, co nieaktualny komputer powiedział ostatnio, jest w licznikach | configuration keys (settings: a key's description line; the CLI prints the English): settings, counts: what a stale host last said is in the counts |
| SNOOZE_MINUTES | how long snooze takes an ask off the queue (the panel's z, the tab menu) | jak długo odłożenie zdejmuje prośbę z kolejki (z tablicy, menu karty) | configuration keys (settings: a key's description line; the CLI prints the English): settings, snooze: how long snooze takes an ask off the queue (the panel's z, the tab menu) |
| NEXT_CHAIN_S | how long after the last next (prefix a) another one goes on with its chain, and back returns to where it began | jak długo po ostatniej następnej (prefiks a) kolejna idzie dalej w swoim łańcuchu, a wróć wraca do początku | configuration keys (settings: a key's description line; the CLI prints the English): settings, next: how long after the last next (prefix a) another one goes on with its chain, and back returns to where it began |
| RECONNECT_MIN_S | a host that does not answer is tried again after this, then twice as long each time | komputer, który nie odpowiada, jest ponawiany po tym czasie, potem za każdym razem dwa razy dłużej | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: a host that does not answer is tried again after this, then twice as long each time |
| RECONNECT_MAX_S | the longest wait before a host that does not answer is tried again | najdłuższe oczekiwanie, zanim komputer, który nie odpowiada, zostanie ponowiony | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: the longest wait before a host that does not answer is tried again |
| RECONNECT_STABLE_S | answering this long starts the waits over from reconnect.min_s | odpowiadanie przez taki czas zaczyna oczekiwania od nowa, od reconnect.min_s | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: answering this long starts the waits over from reconnect.min_s |
| RECONNECT_PARKED_RECHECK_S | a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files | komputer wymagający ręcznej interwencji (⚠) nie jest odpytywany; mimo to jest ponawiany tak często, a natychmiast po Połącz teraz (C), diagnostyce, która do niego dotrze, wznowieniu lub zmianie plików ssh | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files |
| PRIVACY_REDACT_EXPORT | an export hides what looks like a secret; --no-redact does not, once | eksport ukrywa to, co wygląda na sekret; --no-redact nie, jednorazowo | configuration keys (settings: a key's description line; the CLI prints the English): settings, privacy: an export hides what looks like a secret; --no-redact does not, once |
| PRIVACY_PALETTE_HISTORY | the palette keeps what was used, how often and how lately; false: nothing read or written | paleta zapamiętuje, co było używane, jak często i jak niedawno; false: nic nie jest odczytywane ani zapisywane | configuration keys (settings: a key's description line; the CLI prints the English): settings, privacy: the palette keeps what was used, how often and how lately; false: nothing read or written |
| EXPORT_FORMAT | what an export is written as; --format once | w jakim formacie zapisywany jest eksport; --format jednorazowo | configuration keys (settings: a key's description line; the CLI prints the English): settings, export: what an export is written as; --format once |
| EXPORT_DIR | where exports go: an absolute path or one under ~/, made only yours | dokąd trafiają eksporty: ścieżka bezwzględna albo pod ~/, dostępna tylko dla ciebie | configuration keys (settings: a key's description line; the CLI prints the English): settings, export: where exports go: an absolute path or one under ~/, made only yours |
| EXPORT_DIR_UNSET | daneel in the downloads folder | daneel w folderze Pobrane | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset export.dir amounts to |
| BAR_ROWS_MAX | how many lines of tabs the bar may take; the last of them scrolls | ile linii kart może zająć pasek; ostatnia się przewija | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: how many lines of tabs the bar may take; the last of them scrolls |
| BAR_COUNTS_FIXED | the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way) | liczniki zawsze zajmują swoje 15 kolumn, by nic za nimi się nie przesuwało; false: tak szerokie jak ich tekst (linie i tak są rozplanowane na 15) | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way) |
| BAR_KEY_STRIP | while prefix is held the first line of the bar says what comes next | gdy prefiks jest przytrzymany, pierwsza linia paska pokazuje, co będzie dalej | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: while prefix is held the first line of the bar says what comes next |
| BAR_CLOCK | the hosts line ends with this machine's name and the time | linia komputerów kończy się nazwą tej maszyny i godziną | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: the hosts line ends with this machine's name and the time |
| BAR_CTX_SHOW | the current tab shows how much context its agent has used | bieżąca karta pokazuje, ile kontekstu użył jej agent | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: the current tab shows how much context its agent has used |
| BAR_CTX_WARN_PCT | from this many percent the context is shown in yellow | od tego procentu kontekst jest pokazywany na żółto | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: from this many percent the context is shown in yellow |
| AWAY_SHOW_S | how long the line of what happened while you were away stays | jak długo pozostaje linia tego, co się działo, gdy cię nie było | configuration keys (settings: a key's description line; the CLI prints the English): settings, away: how long the line of what happened while you were away stays |
| MOUSE_COUNTS_CLICK | a click on a count opens the panel with only those; off: nothing | klik na licznik otwiera tablicę tylko z nimi; off: nic | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a click on a count opens the panel with only those; off: nothing |
| MOUSE_RIGHT_CLICK_MENU | a right click on a tab opens Daneel's tab menu; false: tmux's own | prawy klik na kartę otwiera menu karty Daneela; false: własne tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a right click on a tab opens Daneel's tab menu; false: tmux's own |
| MOUSE_DOUBLE_CLICK | a double click on a tab renames it; off: nothing | podwójny klik na kartę zmienia jej nazwę; off: nic | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a double click on a tab renames it; off: nothing |
| MOUSE_DRAG_ENABLED | a tab can be dragged; false: a press on it does what tmux does | kartę można przeciągać; false: naciśnięcie robi to, co robi tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a tab can be dragged; false: a press on it does what tmux does |
| AWAY_ENABLED | the line of what happened while you were away | linia tego, co się działo, gdy cię nie było | configuration keys (settings: a key's description line; the CLI prints the English): settings, away: the line of what happened while you were away |
| MOUSE_DRAG_THRESHOLD_CELLS | how many cells a press on a tab moves before it is a drag | o ile komórek przesunie się naciśnięcie na karcie, zanim stanie się przeciąganiem | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: how many cells a press on a tab moves before it is a drag |
| MOUSE_DRAG_EDGE_PCT | the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps | zewnętrzna część panelu, w procentach, gdzie upuszczenie dzieli go przy tej krawędzi; środek zamienia | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps |
| MOUSE_DRAG_DWELL_MS | how long a dragged tab rests on another before a drop is for that one | jak długo przeciągana karta spoczywa na innej, zanim upuszczenie będzie dla tej | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: how long a dragged tab rests on another before a drop is for that one |
| UI_MOTION | every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame | wszystkie efekty; reduced: nic się nie porusza; off: bez dekoracji czasowej. Każdy kończy się tą samą statyczną klatką | configuration keys (settings: a key's description line; the CLI prints the English): settings, ui: every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame |
| UI_LANG | the language of the panel, menus and messages; auto: from the locale (LANG); Polish only by this setting while it is a draft | język tablicy, menu i komunikatów; auto: z ustawień regionalnych (LANG); polski tylko przez to ustawienie, dopóki jest szkicem | configuration keys (settings: a key's description line; the CLI prints the English): settings, ui: the language of the panel, menus and messages; auto: from the locale (LANG); Polish only by this setting while it is a draft |
| THEME_NAME | the colour set; each token below replaces one of its colours | zestaw kolorów; każdy token poniżej zastępuje jeden z jego kolorów | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: the colour set; each token below replaces one of its colours |
| THEME_NO_COLOR | on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws | on: bez kolorów, tylko waga i znaki, we własnym rysowaniu daneela; pasek i menu należą do tmux: do modułu Nix. auto: gdy NO_COLOR jest ustawione w środowisku procesu, który rysuje | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws |
| THEME_GLYPHS | ascii: plain characters for the marks | ascii: zwykłe znaki dla oznaczeń | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: ascii: plain characters for the marks |
| THEME_CONTRAST | what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing | co robi token poniżej 4.5 na swoim tle: warn ostrzega w diagnostyce i w `theme check`; refuse odrzuca konfigurację; off: nic | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing |
| THEME_TOKENS_GROUND | terminal ground | tło terminala | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: terminal ground |
| THEME_TOKENS_GROUND_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.ground amounts to |
| THEME_TOKENS_STATUS | the bar | pasek | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: the bar |
| THEME_TOKENS_STATUS_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.status amounts to |
| THEME_TOKENS_TEXT | text | tekst | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: text |
| THEME_TOKENS_TEXT_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.text amounts to |
| THEME_TOKENS_DIM | secondary text | tekst drugorzędny | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: secondary text |
| THEME_TOKENS_DIM_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.dim amounts to |
| THEME_TOKENS_ACTIVE | selected, this tab | wybrana, ta karta | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: selected, this tab |
| THEME_TOKENS_ACTIVE_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.active amounts to |
| THEME_TOKENS_UI | daneel's own | własne daneela | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: daneel's own |
| THEME_TOKENS_UI_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.ui amounts to |
| THEME_TOKENS_HOST | host names | nazwy komputerów | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: host names |
| THEME_TOKENS_HOST_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.host amounts to |
| THEME_TOKENS_ASKS | asks | pyta | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: asks |
| THEME_TOKENS_ASKS_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.asks amounts to |
| THEME_TOKENS_ERROR | error | błąd | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: error |
| THEME_TOKENS_ERROR_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.error amounts to |
| THEME_TOKENS_DONE | done | zrobione | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: done |
| THEME_TOKENS_DONE_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.done amounts to |
| THEME_TOKENS_WORKING | working | pracuje | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: working |
| THEME_TOKENS_WORKING_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.working amounts to |
| THEME_TOKENS_PILL | a pill | pigułka | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: a pill |
| THEME_TOKENS_PILL_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.pill amounts to |
| THEME_TOKENS_COUNTS | the counts pill | pigułka liczników | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: the counts pill |
| THEME_TOKENS_COUNTS_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.counts amounts to |
| THEME_TOKENS_HOST_CHIP | hosts-line chip | czip linii komputerów | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: hosts-line chip |
| THEME_TOKENS_HOST_CHIP_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.host_chip amounts to |
| THEME_TOKENS_HOST_TAG | host tag in a pill | znacznik komputera w pigułce | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: host tag in a pill |
| THEME_TOKENS_HOST_TAG_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.host_tag amounts to |
| THEME_TOKENS_TITLE | popup title | tytuł okna podręcznego | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: popup title |
| THEME_TOKENS_TITLE_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.title amounts to |
| THEME_TOKENS_PANEL | popup ground | tło okna podręcznego | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: popup ground |
| THEME_TOKENS_PANEL_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.panel amounts to |
| THEME_TOKENS_SELECTED | selected row | wybrany wiersz | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: selected row |
| THEME_TOKENS_SELECTED_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.selected amounts to |
| THEME_TOKENS_PREVIEW | preview pane | panel podglądu | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: preview pane |
| THEME_TOKENS_PREVIEW_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.preview amounts to |
| THEME_TOKENS_LINE | rules; not contrast-checked, it is no ground for text | linie; bez sprawdzania kontrastu, to nie tło dla tekstu | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: rules; not contrast-checked, it is no ground for text |
| THEME_TOKENS_LINE_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.line amounts to |
| NOTIFY_PROVIDERS | where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither | gdzie mówi się to, co na ciebie czeka: komunikat na linii komputerów, powiadomienie pulpitu (notify-send); none: żadne | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither |
| NOTIFY_ON | what is said outside tmux; done only when no client shows that window | co jest mówione poza tmux; done tylko wtedy, gdy żaden klient nie pokazuje tego okna | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: what is said outside tmux; done only when no client shows that window |
| NOTIFY_DELAY_S | how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll) | jak długo coś czeka, zanim zostanie powiedziane, i jest wtedy ponownie odczytane: odpowiedź w tym czasie, nic nie jest wysyłane (sprawdzane przy każdym odpycie) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll) |
| NOTIFY_AWAY_S | a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long | pulpit maszyny jest powiadamiany, gdy jeden z jej klientów jest podłączony i jego terminal stracił fokus, albo był używany w ciągu tego czasu | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long |
| NOTIFY_GROUP_S | how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new) | jak długo powiadomienie przyjmuje nowe elementy, zastępując siebie: po tym czasie nowy element jest pokazywany jako nowe powiadomienie (0: zawsze nowe) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new) |
| NOTIFY_QUIET_HOURS | HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end | HH:MM-HH:MM czasu tej maszyny, gdy pulpit milczy (komunikat i tablica nie); to, co nadal czeka, zostaje powiedziane, gdy się kończą | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end |
| NOTIFY_QUIET_ALLOW | what is said through quiet hours anyway | co jest mówione mimo godzin ciszy | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: what is said through quiet hours anyway |
| NOTIFY_TOAST_FAILURE_S | how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠) (board 23) | jak długo komunikat jest pokazywany na linii komputerów: twoja akcja się nie powiodła albo komputer potrzebuje człowieka (✗ ⚠) (board 23) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠) (board 23) |
| NOTIFY_TOAST_HOST_S | how long a toast is shown on the hosts line: a host drops or comes back (◐ ●) (board 23) | jak długo komunikat jest pokazywany na linii komputerów: komputer odpada lub wraca (◐ ●) (board 23) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: a host drops or comes back (◐ ●) (board 23) |
| NOTIFY_TOAST_RESULT_S | how long a toast is shown on the hosts line: what you just did (◆) (board 23) | jak długo komunikat jest pokazywany na linii komputerów: to, co właśnie zostało zrobione (◆) (board 23) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: what you just did (◆) (board 23) |
| NOTIFY_TOAST_HINT_S | how long a toast is shown on the hosts line: a hint (?) (board 23) | jak długo komunikat jest pokazywany na linii komputerów: podpowiedź (?) (board 23) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: a hint (?) (board 23) |
| MOTION_DROP_FLASH_MS | how long a dropped tab stays in the drag's colour; 0: not at all | jak długo upuszczona karta pozostaje w kolorze przeciągania; 0: wcale | configuration keys (settings: a key's description line; the CLI prints the English): settings, motion: how long a dropped tab stays in the drag's colour; 0: not at all |
