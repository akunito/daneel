# Daneel's interface in Polish: the list to review

Generated from crates/daneel-i18n (`DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n`); do not edit. Write corrections beside it, by id.

Three parts: A, the questions (3), each with its choices and what the tables use meanwhile; B, what you see every day, screen by screen in the order of the screen, each text where it is drawn: read these closely; C, everything else, an annex. A line is one English and one translation: the ids that share it stand together.

## A. Questions

1. A tmux pane and Daneel's panel were both "panel". Which pair?
   - choices: panel / tablica · okienko / panel
   - proposal: panel / tablica (used meanwhile; "okienko" is how other Polish software names a split of a window (not checked here), and "panel" is the plain word for a dashboard)
2. View only is "Tylko podgląd", while a view is "widok" and "podgląd" is also a preview ("podgląd ścieżki").
   - choices: Tylko podgląd · Tylko widok
   - proposal: Tylko podgląd (used meanwhile; "Tylko widok" would keep one word for a view everywhere)
3. tmux's prefix table says "kill pane" (zabij panel) where the pane menu says "Close pane" (zamknij panel) for the same pane gone.
   - choices: zamknij panel in both (kill stays for a tab: zabij kartę) · zabij panel and zamknij panel, as the English has them
   - proposal: zamknij panel in both (kill stays for a tab: zabij kartę) (both ask first when something would be lost: one action, one word; the English of the prefix table changes too (a change of the source, not only of the translation))

### One word per thing (glossary.rs): decided for every text

A word ending in * stands for any ending of it.

| thing | en | pl | what it is |
|---|---|---|---|
| PANE | pane, panes | panel* | a tmux pane |
| PANEL | panel, panels | tablic* | Daneel's panel (the command stays `daneel panel`) |
| STALE | stale | stare | a host silent for a while: what is shown of it is old |
| SNOOZE | snooz* | odłóż, odłoż* | to hide what waits for some minutes |
| UNSNOOZE | unsnooz* | przywróć, przywróc* | to end a snooze before its time |
| KILL | kill* | zabij* | to end a tab, or a pane, and what runs in it (tmux's kill-window, kill-pane; in a pill's menu it asks first when something would be lost, as the README says) |
| CLOSE_PANE | close pane, close panes | zamkn* panel* | the pane menu's Close pane (it asks first when something would be lost, as Kill does, the README says) |
| RESPAWN | respawn* | restartuj* | to start a dead pane's command again |
| PEEK | peek* | zerknij* | a pane shown live in a popup, no tab (a noun on the menus) |
| VIEW_ONLY | view only | tylko podgląd | another machine's pane in a tab that types nothing until i |
| VIEW | view, views | widok* | a tab showing another machine's pane (view only is a kind of it) |
| DOCTOR | doctor | diagnosty* | the check of every machine (the command stays `daneel doctor`) |
| HOST | host, hosts, machine, machines, machine's | komputer* | a computer Daneel reads, this one or another (a machine and a host are one word) |

## B. What you see every day

### the bar's host chips (the status line, a chip a host)

| id | en | pl | where |
|---|---|---|---|
| NOTHING_RUNNING | nothing running | nic nie pracuje | bar chip calm text: idle, panes exist |
| NOTHING_OPEN | nothing open | pusto | bar chip calm text: nothing at all |
| UNSEEN | unseen | niewidziane | bar chip, the counts' words: done but not yet seen |
| SINCE | since {0} | od {0} | bar chip: since when a host is down; {0}: the time (HH:MM) |
| STALE | stale | stare | bar chip: a host silent past stale.after (·) |
| STALE_SEEN | stale, seen {0}m ago | stare, sprzed {0}m | bar chip: a stale host, and how long ago it was seen; {0}: minutes |
| CHIP_AUTH | auth | logowanie | bar chip, after the host's name: its SSH login was refused; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_HOST_KEY | host key | klucz | bar chip, after the host's name: its SSH host key is unknown or changed; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_NO_TMUX | no tmux | brak tmux | bar chip, after the host's name: no tmux server runs there; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_NO_AGENT | no agent | brak agenta | bar chip, after the host's name: Daneel's agent is not installed there; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_VERSION | version | wersja | bar chip, after the host's name: its agent's answer is not understood (another protocol); its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_UNREACHABLE | unreachable | nieosiągalny | bar chip, after the host's name: the SSH connection failed; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_TIMED_OUT | timed out | za długo | bar chip, after the host's name: it did not answer in time; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_NO_ANSWER | no answer | brak odpowiedzi | bar chip, after the host's name: any other trouble; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |

### the toasts (one line over the bar, for a few seconds)

| id | en | pl | where |
|---|---|---|---|
| BACK_ONLINE | {0} back online | {0} znów online | toast (Host, ●): a host that was down is back; {0}: the host |
| LOST_RETRYING | {0} lost · retrying | {0} utracony · ponawianie | toast (Host, ◐): a host dropped and is retried; {0}: the host |
| STILL | {0} · still {1} · daneel doctor | {0} · nadal {1} · daneel doctor | toast (Failure, ⚠): a host still has the same trouble; {0}: the host, {1}: the trouble's word (a text) |
| NEEDS_PERSON | {0} · {1} · daneel doctor | {0} · {1} · daneel doctor | toast (Failure, ⚠): a host needs a person; {0}: the host, {1}: the trouble's word (a text) |
| PREFIX_A_GOES | {0} {1} {2} {3} · prefix a goes there | {0} {1} {2} {3} · prefix a tam trafia | toast (Host, !): an agent's news; {0}: the host label, {1}: window index, {2}: window name, {3}: its state's words (error or asks) |
| NO_ASK_SNOOZE | it does not ask now: only an ask can be snoozed | teraz o nic nie pyta: odłożyć można tylko pytanie | toast (Failure, ✗) on the hosts line: a snooze was asked for something that does not ask |
| TMUX_DOES_NOT_ANSWER | tmux does not answer | tmux nie odpowiada | toast, panel line |
| NO_TMUX_SERVER_HERE | there is no tmux server on this machine | na tym komputerze nie ma serwera tmux | toast |
| WINDOW_GONE | that window is gone | tego okna już nie ma | toast, panel line |
| TOO_SMALL_FOR_PEEK | too small for a peek: 40×10 at least | za mało miejsca na „Zerknij”: co najmniej 40×10 | toast |
| PLACE_GONE | that place is gone | tego miejsca już nie ma | a toast: where `back` would go is gone (its switch-client failed) |
| TMUX_DID_NOT_OPEN_MENU | tmux did not open the menu: {0} | tmux nie otworzył menu: {0} | toast; {0}: tmux's or the system's reason |

### desktop notifications

| id | en | pl | where |
|---|---|---|---|
| NEED_YOU | {0} need you / {0} need you | {0} potrzebuje cię / {0} potrzebują cię / {0} potrzebuje cię | a group's title; {0}: how many items need you (by the count: 1 / 2-4 / 5+) |
| ITEM_WHERE | {0} · tab {1}{2}{3} {4} | {0} · karta {1}{2}{3} {4} | one item's line: where it is; {0}: the host, {1}: the tab, {2}: the tab's name, {3}: the pane, {4}: what it says (asks, error, done) |
| OPEN | Open | Otwórz | a button of one item, and its body |
| GO_TO_NEXT | Go to the next | Przejdź do następnego | a button: the body of a group, the next item that needs you |
| OPEN_PANEL | Open the panel | Otwórz tablicę | a button of a group |
| SNOOZE_BUTTON, SNOOZE | Snooze {0} m | Odłóż na {0} min | a button of one item that asks; {0}: minutes · the row menu (panel: . or a right click on a row): {0}: minutes |
| IS_BACK | {0} is back | {0} wrócił | a host that comes back after it was stale: its one line; {0}: the host |
| HOSTS_BACK | {0} host is back / {0} hosts are back | {0} komputer wrócił / {0} komputery wróciły / {0} komputerów wróciło | a group's title when only hosts came back (two or more); {0}: how many (by the count: 1 / 2-4 / 5+) |

### the pane menu (a right click on a pane's title row) and its question

| id | en | pl | where |
|---|---|---|---|
| PANE_TITLE | pane {0} | panel {0} | the pane menu's title, before " · program · folder"; {0}: the pane's index |
| PANE_CLICKS_GO_TO_APP | Clicks go to the app | Kliki do aplikacji | pane menu item; a tick follows it when on |
| APP_TAKES_NO_CLICKS | The app takes no clicks | Aplikacja bez klików | pane menu, dim: the program does not ask for the mouse |
| PEEK | Peek | Zerknij | the item that shows the pane live in a popup, read-only (a noun) · the row menu (panel: . or a right click on a row) |
| WHY_ON_SCREEN | on the screen | na ekranie | pane menu, after "Peek · " (dim): why it cannot be done |
| PANE_SWAP_WITH | Swap with… | Zamień z… | pane menu item: the next choice is the pane to swap with |
| WHY_VIEW | a view | widok | pane menu, after a dim item and " · ": the tab shows another machine's pane |
| WHY_ONE_PANE | one pane | jeden panel | pane menu, after a dim item and " · ": the window has one pane |
| PANE_SPLIT | Split ▸ | Podziel ▸ | pane menu item that opens the submenu |
| BREAK_OUT_TO_TAB | Break out to a tab | Wydziel do karty | pane menu item: this pane goes to a tab of its own |
| BREAK_OUT | Break out | Wydziel | pane menu, dim, before " · why" |
| CLOSE_PANE | Close pane | Zamknij panel | pane menu item (asks first when something would be lost) |
| SPLIT_TITLE | split pane {0} | panel {0} na 2 | the Split submenu's title; {0}: the pane's index |
| SPLIT_RIGHT | Right | Po prawej | Split submenu: where the new pane goes |
| SPLIT_BELOW | Below | Poniżej | Split submenu: where the new pane goes |
| SPLIT_LEFT | Left | Po lewej | Split submenu: where the new pane goes |
| SPLIT_ABOVE | Above | Powyżej | Split submenu: where the new pane goes |
| CLOSE_PANE_Q | close pane {0}? | zamknąć panel {0}? | the question's title before a pane is closed; {0}: the pane's index |
| PANE_CLOSE | Close | Zamknij | the question's item that closes |
| KEEP_IT | Keep it | Zostaw | the question's item that does nothing |

### the panel: its title and filter (top line)

| id | en | pl | where |
|---|---|---|---|
| YOU_ARE_ON | you are on  | na  | the title, before this machine's name |
| NOTHING_NEEDS_YOU_TITLE | nothing needs you | nic nie czeka | the title when nothing waits |
| ASKING_TITLE | asking… | odpytywanie… | the title while the service has not said what waits |
| WHAT_WAITS_NOT_KNOWN | what waits is not known | nie wiadomo, co czeka | the title while it is not known what waits |
| NOT_KNOWN | not known | nieznane | the title of a narrow panel while it is not known what waits |
| ASKING_THE_HOSTS | asking the hosts… | pyta komputery… | the title when nothing is read because no host has answered yet |
| FILTER_PLACEHOLDER | filter by host, project or state | komputer, projekt lub stan | the filter field's placeholder |
| FILTER_COUNT, COUNT | {0} of {1} | {0} z {1} | the filter's count at the end of its field; {0}: shown, {1}: all · command palette |
| ALL_CHIP |  all  |  wszystkie  | the "all states" chip after the filter field |

### the panel: the list (headings and rows)

| id | en | pl | where |
|---|---|---|---|
| NEED_YOU_HEADING | NEED YOU | CZEKAJĄ | the heading of the queue's waiting rows |
| ORDER_ALL |  · asks, errors, done · oldest first in each · snoozed last |  · pyta, błędy, zrobione · najstarsze najpierw w każdej · odłożone na końcu | after the queue's heading, widest: the order, with the state names and where the snoozed ones go |
| ORDER_MID |  · asks, errors, done · oldest first |  · pyta, błędy, zrobione · najstarsze najpierw | after the queue's heading, middle width |
| ORDER_SHORT |  · oldest first |  · najstarsze | after the queue's heading, shortest |
| HERE_HEADING, HERE | here | tutaj | a healthy host's heading, when it is this machine · row menu (panel: . or right click on a row) |
| AGO_AFTER | {0} ago | {0} temu | a healthy host's heading; {0}: how long ago (age units) |
| NO_TMUX_SERVER | no tmux server | tmux wyłączony | a healthy host's heading without a tmux server |
| NOT_KNOWN_YET_HEADING | … not known yet | … brak danych | a host that has not answered yet, in its heading |
| RECONNECTING_MM_SS | reconnecting {0}:{1} | łączenie {0}:{1} | a host tried again, in its heading; {0}: minutes, {1}: seconds (padded) |
| RECONNECTING_SINCE | reconnecting since {0} | łączenie od {0} | a host that never answered, in its heading; {0}: the time it went down (HH:MM) |
| OFF_SEEN_AGO | off, seen {0} ago | wył., sprzed {0} | a failed host's heading, once it is off; {0}: how long ago (age units) |
| HIDDEN | hidden · | ukryty · | a hidden host's heading, after its name |
| SHELL | shell | shell | a pane whose command is a shell, its row's words |
| AGE_NOW, NOW | now | teraz | a row's age when its last output is under a minute · the settings popup (daneel settings) |
| STALE_SEEN_AGO | stale, seen {0} ago | stare, sprzed {0} | a row of a host that has not answered; {0}: how long ago (age units) |
| STALE_APPEND |  · stale |  · stare | appended to a stale host's row where the right edge did not say it |
| SNOOZED_LEFT | {0}{1} · snoozed {2} m, back at {3}:{4} · {5} | {0}{1} · odłożone {2} min, z powrotem o {3}:{4} · {5} | a snoozed row; {0}: the state's word, {1}: its why, {2}: minutes left, {3}: the hour, {4}: the minute, {5}: the title |
| SNOOZED_BACK | snoozed · back {0}:{1} | odłożone do {0}:{1} | a snoozed row under 80 columns; {0}: the hour, {1}: the minute (both padded) |

### the panel: when the list is empty

| id | en | pl | where |
|---|---|---|---|
| NO_MACHINES | no machines | brak komputerów | the list when no host is configured |
| NO_HOST_ANSWERS_BANNER | No host answers right now. The rows below are last snapshots. | Żaden komputer nie odpowiada teraz. Wiersze poniżej to ostatnie migawki. | the banner when no host answers |
| NOTHING_NEEDS_NO_AGENT | Nothing needs you, and no agent is running. | Nic cię nie potrzebuje i nie działa żaden agent. | the banner when nothing needs you and no agent runs |
| NO_OTHER_HOST_WATCHED | No other host is watched yet: the bar's menu adds one. | Żaden inny komputer nie jest jeszcze obserwowany: menu paska doda jeden. | the banner when this is the only machine watched |
| OWN_HERE | {0} is here: its own agents still count. | {0} to ten komputer: jego własne agenty nadal się liczą. | the banner when this machine is one of the hosts; {0}: its name as shown |
| NO_HOST_ANSWERED | no host has answered yet | żaden komputer jeszcze nie odpowiedział | where nothing waits only because no host has answered since the service started (palette, panel, menus) |
| NO_HOST_ANSWERS | no host answers | żaden komputer nie odpowiada | where nothing waits and every host has answered with an error (palette, panel, menus) |
| NO_SESSION_MATCHES | No session matches "{0}". | Żadna sesja nie pasuje do "{0}". | the filter matched nothing; {0}: the filter text |
| NO_HOST_ANSWERED_YET | No host has answered yet. | Żaden komputer jeszcze nie odpowiedział. | the filter matched nothing and no host has answered |
| ESC_CLEARS_FILTER | esc clears the filter · {0} edits it | esc czyści filtr · {0} edytuje go | the filter matched nothing, how to get out; {0}: the edit key (⌫ while typing, else the filter key) |
| NOTHING_ASKS | nothing asks | nic nie pyta | a state-only list that is empty: the asks' word |
| NO_ERROR | no error | brak błędów | a state-only list that is empty: the errors' word |
| NOTHING_DONE | nothing done | nic nie zrobiono | a state-only list that is empty: the done word |
| NOTHING_WORKING | nothing working | nic nie pracuje | a state-only list that is empty: the working word |

### the panel: the preview (right side)

| id | en | pl | where |
|---|---|---|---|
| PREVIEW | preview | podgląd | the preview header when there is no pane to show |
| PREVIEW_HOST | preview · {0}  | podgląd · {0}  | the preview header; {0}: the host |
| LOOKING | looking… | sprawdzanie… | the preview of another machine's pane, while it is fetched |
| NOT_SHOWN | not shown: {0} | nie pokazano: {0} | the preview's error; {0}: why (a row menu's text) |
| LAST_OUTPUT_NOW | last output now | wyjście teraz | the detail line, when the last output is under a minute |
| LAST_OUTPUT_AGO | last output {0} ago | ostatnie wyjście {0} temu | the detail line; {0}: how long ago (age units) |

### the panel: the footer (bottom line)

| id | en | pl | where |
|---|---|---|---|
| KEYS_LABEL | keys | pomoc | the footer's keys hint label |
| OPEN_LABEL | open | otwórz | the footer's open hint label |
| SEEN_LABEL | seen | widziane | the footer's seen hint label |
| SNOOZE_LABEL | snooze | odłóż | the footer's snooze hint label |
| FILTER_LABEL | filter | filtr | the footer's filter hint label |
| STATE_LABEL | state | stan | the footer's state hint label |
| HOSTS_LABEL, KIND_HOSTS, SEC_HOSTS_W | hosts | komputery | the footer's hosts hint label, its last: dropped whole where a translation leaves no room for it (the Spanish footer is 10 columns longer than the English, the Polish 13; its words cut that much would be words no more) · command palette · the settings popup (daneel settings) |
| MENU_LABEL | menu | menu | the narrow footer's menu hint label |
| CLOSE_LABEL, CLOSE | close | zamknij | the footer's close hint label · command palette |
| NEW_SESSION_HINT | new session on a host… | sesja na komputerze | a calm panel's footer, after the new-session key |
| PREVIEW_HIDDEN | preview hidden | bez podglądu | the footer's note that the preview is not drawn at this width |
| MISSED_FOOTER | missed {0} | nieodebrane {0} | the footer's missed hint; {0}: how many |
| NO_SERVICE_UNIT | no service: systemctl --user start daneel | brak usługi: systemctl --user start daneel | panel footer (45 columns, whole) and settings: no service, with the user unit's command |
| NO_SERVICE_RUN | no service is running: daneel client run | usługa nie działa: daneel client run | panel footer (45 columns, whole) and settings: no service, with the command that runs one |

### the panel: what it says after a key (the footer line)

| id | en | pl | where |
|---|---|---|---|
| SNOOZED_FOR | snoozed for {0} minutes: off the queue, still shown | odłożone na {0} min: poza kolejką, nadal widoczne | the footer line after Snooze; {0}: minutes; English says "minutes" for one as well |
| BACK_IN_QUEUE | back in the queue | z powrotem w kolejce | the footer line after Unsnooze: the pane waits again |
| SEEN_NO_LONGER_WAITS | seen: it no longer waits | widziane: już nie czeka | the footer line after Mark seen |
| NOT_DONE_ANY_MORE | it is not done any more | już nie jest zrobione | marking seen changed nothing: the pane had left done meanwhile |
| RENAMED | renamed | zmieniono nazwę | the footer line after a tab's rename |
| UNDONE_BACK_IN_QUEUE | undone: back in the queue | cofnięto: znów w kolejce | the footer line after u undid a snooze |
| SNOOZED_AGAIN | snoozed again, {0} min | znów odłożone, {0} min | the footer line after u undid an Unsnooze; {0}: minutes |
| UNDONE_DONE_AGAIN | undone: done again | cofnięto: zrobione | the footer line after u undid a Mark seen |
| UNDONE_NAMED | undone: {0} again | cofnięto: {0} | the footer line after u undid a rename; {0}: the tab's name before the rename |
| UNDONE_TMUX_NAMES | undone: tmux names it again | cofnięto: nazwa od tmux | a rename undone: the tab has no name of its own again, tmux's |
| NOTHING_TO_UNDO | nothing to undo: a snooze, seen or rename is, for 30 s | nic do cofnięcia (odłożenie, widziane, nazwa: 30 s) | u with nothing to undo: what can be undone, and for how long |
| COPIED_ID, COPIED | copied: {0} | skopiowano: {0} | the footer line after Copy target id; {0}: the target id copied · the settings popup (daneel settings) |
| COPIED_MARKDOWN | copied as Markdown ({0}) | Markdown w schowku ({0}) | the footer line after Copy as Markdown; {0}: what was copied (lines, size) |
| NOTHING_SELECTED | nothing is selected | nic nie jest zaznaczone | said at the bottom when a key needs a row and none is selected |
| PANE_GONE, OWN_PANE_GONE | that pane is gone | tego panelu już nie ma | said at the bottom when the selected pane has closed meanwhile · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| SLID | what was selected left the list: press again for this one | zaznaczone zniknęło z listy: naciśnij ponownie, by wybrać to | a brief message: the selected row moved between the key and what it does, so nothing was done |

### the row menu (panel: . or a right click on a row)

| id | en | pl | where |
|---|---|---|---|
| OFF, LEGEND_OFF | off | wyłączony | the Host submenu's and the row menu's title: its state (the host does not answer) · help (panel: ?) |
| RECONNECTING | reconnecting | ponowne łączenie | the Host submenu's and the row menu's title, after the host or pane: its state |
| PERSON_MUST_FIX | a person must fix it | wymaga ręcznej interwencji | the Host submenu's and the row menu's title: its state (a login or key needs you) |
| SNOOZED, LEGEND_SNOOZED | snoozed | odłożony | the row menu's title, after the pane: it is snoozed · help (panel: ?) |
| OPEN_HERE | Open here | Otwórz tutaj | item: goes to the pane, in this terminal |
| VIEW_ONLY | View only | Tylko podgląd | item: shows another machine's pane in a tab, read-only |
| MOVE_TO | Move to ▸ | Przenieś do ▸ | item, dim beside "not built yet": would move the session to another machine |
| FORK_HERE | Fork here… | Rozwidl tutaj… | item, dim beside "not built yet": would start a copy of the agent's conversation on this machine |
| CONTINUE_HERE | Continue here | Kontynuuj tutaj | item, dim beside "not built yet": the agent's conversation would go on on this machine |
| RENAME | Rename… | Zmień nazwę… | item: renames the pane's tab |
| MARK_SEEN | Mark seen | Oznacz widziane | item: a done pane leaves the queue |
| UNSNOOZE | Unsnooze | Przywróć | item: a snoozed pane is back in the queue |
| EXPORT_AS | Export as ▸ | Eksportuj jako ▸ | item: opens the submenu of export formats |
| COPY_TARGET_ID | Copy target id | Kopiuj id celu | item: copies the pane's id (HOST/PID-START/PANE) |
| HOST | Host {0} ▸ | Komputer {0} ▸ | item: opens the Host submenu of the row's machine; {0}: the host as shown |
| WAKE | Wake {0} | Obudź {0} | item: wakes the row's machine (Wake-on-LAN); {0}: the host as shown |
| CLOSE_VIEW | Close view | Zamknij widok | item: ends the view of that pane open on this machine |
| ITEM_WHY | {0}: {1} | {0}: {1} | "label: why", when an item cannot be done (both are texts of this table); one text, so that a language can order them its way |
| NOT_BUILT, NOT_BUILT_YET | not built yet | jeszcze niedostępne | beside an item that does nothing yet, dim · help (panel: ?) |
| NOT_DONE | it is not done | nie skończył | why Mark seen is dim: the agent has not finished |
| DOES_NOT_ASK | it does not ask | o nic nie pyta | why Snooze is dim: the agent asks nothing |
| NOT_OPEN_HERE, OWN_NOT_OPEN_HERE | not open here | nie jest tu otwarty | why Close view is dim: no view of that pane is open on this machine · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| NO_SERVER, NO_TMUX_SERVER_THERE | no tmux server answers there | żaden serwer tmux tam nie odpowiada | why an item is dim: the host answers but has no tmux server · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| DO_IT | do it | wykonaj | the footer while the menu is open: ⏎ … |
| CHOOSE, CHOOSE_HINT | choose | wybierz | the footer while the menu is open: ↑↓ … · the panel's own words (title, search, list, headings, footer, preview) |
| BACK_TO_LIST | back to the list | wróć do listy | the footer while the menu is open: esc … |

### the commonest errors (settings, the panel's footer line, a peek)

| id | en | pl | where |
|---|---|---|---|
| REFUSED_LOGIN | {0} refused your login: not asked again in this panel | {0} odrzucił twoje logowanie: ta tablica nie zapyta ponownie | panel, a peek; {0}: the host |
| NOT_IN_CONFIG, MACHINE_NOT_IN_CONFIG | that machine is not in this configuration | tego komputera nie ma w tej konfiguracji | panel: a row's machine left the configuration · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| HOST_AUTH | the host refused the SSH login | komputer odrzucił logowanie SSH | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| HOST_UNREACHABLE | the SSH connection failed | połączenie SSH nie powiodło się | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| HOST_TIMEOUT | the host did not answer in time | komputer nie odpowiedział na czas | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| HOST_KEY_CHANGED | the host's SSH key is not the known one | klucz SSH komputera nie jest znanym kluczem | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| TMUX_DOWN | no tmux server is running on the host | na komputerze nie działa żaden serwer tmux | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |

## C. The rest (an annex: the surface is where it is)

| id | en | pl | where |
|---|---|---|---|
| EXPORT | Export | Eksport | row menu (panel: . or right click on a row) |
| SAVED_TO | saved to  | zapisywane w  | row menu (panel: . or right click on a row) |
| IS_OFF | {0} is off | {0} jest wyłączony | row menu (panel: . or right click on a row) |
| IS_RECONNECTING | {0} is reconnecting | {0}: łączenie | row menu (panel: . or right click on a row) |
| MUST_FIX | {0}: a person must fix it | {0}: wymaga ręcznej interwencji | row menu (panel: . or right click on a row) |
| IS_ONLINE | {0} is online | {0} jest online | row menu (panel: . or right click on a row) |
| THIS_DOES_NOT_ANSWER | this machine does not answer | ten komputer nie odpowiada | row menu (panel: . or right click on a row) |
| ONLY_HERE_SO_FAR | so far only on this machine | na razie tylko na tym komputerze | row menu (panel: . or right click on a row) |
| RUNS_HERE | it runs here: Enter goes to it | działa tu: Enter tam przenosi | row menu (panel: . or right click on a row) |
| TYPING_VIEW_OPEN, OWN_TYPING_VIEW_OPEN | a view to type into is open for it: Enter goes to it | ma otwarty widok do pisania: Enter tam przenosi | row menu (panel: . or right click on a row) · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| AGENT_SENT_SHOW | its agent is sent along with every call: to show a pane it has to be installed there | agent jest wysyłany z każdym wywołaniem: by pokazać panel, musi być tam zainstalowany | row menu (panel: . or right click on a row) |
| AGENT_SENT_CHANGE | its agent is sent along with every call: to change a pane there it has to be installed there | agent jest wysyłany z każdym wywołaniem: by zmienić tam panel, musi być tam zainstalowany | row menu (panel: . or right click on a row) |
| NO_VIEW_RUNS_HERE | it is no view: it runs here | to nie widok: działa tutaj | row menu (panel: . or right click on a row) |
| MACHINE_YOU_ARE_ON | it is the machine you are on | to komputer, na którym jesteś | row menu (panel: . or right click on a row) |
| NO_WAKE_ADDRESS | no wake address | brak adresu WoL | row menu (panel: . or right click on a row) |
| PLAIN_TEXT | Plain text · the pane | Zwykły tekst · panel | row menu (panel: . or right click on a row) |
| MARKDOWN_TRANSCRIPT | Markdown transcript | Zapis w Markdown | row menu (panel: . or right click on a row) |
| REBUILT_SCREEN | Rebuilt screen · its colours | Odtworzony ekran · z kolorami | row menu (panel: . or right click on a row) |
| VIEW_IN_TAB | View it in a tab | Pokaż w karcie | row menu (panel: . or right click on a row) |
| COPY_MARKDOWN | Copy as Markdown | Kopiuj jako Markdown | row menu (panel: . or right click on a row) |
| PANEL_FOR | Panel for {0} | Tablica dla {0} | row menu (panel: . or right click on a row) |
| NEW_SESSION_ON | New session on {0}… | Nowa sesja na {0}… | row menu (panel: . or right click on a row) |
| NOT_ONLINE | not online | nie jest online | row menu (panel: . or right click on a row) |
| WHAT_TO_DO | What to do… | Co zrobić… | row menu (panel: . or right click on a row) |
| RETRY_NOW, RETRY_NOW_HELP | Retry now | Ponów teraz | row menu (panel: . or right click on a row) · help (panel: ?) |
| DOCTOR | Doctor | Diagnostyka | row menu (panel: . or right click on a row) |
| RENAME_ALIAS | Rename (alias)… | Zmień nazwę (alias)… | row menu (panel: . or right click on a row) |
| SHOW_IN_BAR | Show in bar | Pokaż na pasku | row menu (panel: . or right click on a row) |
| HIDE_FROM_BAR | Hide from bar | Ukryj na pasku | row menu (panel: . or right click on a row) |
| SETTINGS_FOR | Settings for {0}… | Ustawienia: {0}… | row menu (panel: . or right click on a row) |
| EXPORT_TITLE |  export {0} · {1} as  |  eksport {0} · {1} jako  | row menu (panel: . or right click on a row) |
| ONLINE, LEGEND_ONLINE | online | online | row menu (panel: . or right click on a row) · help (panel: ?) |
| BACK_TO_MENU | back to the menu | wróć do menu | row menu (panel: . or right click on a row) |
| EVERY_LIST | every list and menu | wszystkie listy i menu | help (panel: ?) |
| FIND, FOOT_FIND | find | szukaj | help (panel: ?) |
| A_SESSION | a session | sesja | help (panel: ?) |
| A_HOST | a host · daneel | komputer · daneel | help (panel: ?) |
| COPY_MODE_TITLE | copy mode · on a selection | tryb kopiowania · na zaznaczeniu | help (panel: ?) |
| A_VIEWER | a viewer | podglądarka | help (panel: ?) |
| PREFIX_KEY | prefix {0} · anywhere | prefiks {0} · wszędzie | help (panel: ?) |
| PREFIX_ANYWHERE | prefix · anywhere | prefiks · wszędzie | help (panel: ?) |
| YOURS | yours and your plugins, shown so nothing collides | twoje i twoich wtyczek, by nic nie kolidowało | help (panel: ?) |
| MOVE | move | przesuń | help (panel: ?) |
| FIRST_LAST | first · last | pierwszy · ostatni | help (panel: ?) |
| OTHER_HOST | other host | inny komputer | help (panel: ?) |
| DO_IT_OPEN_HERE | do it · open here | wykonaj · otwórz tutaj | help (panel: ?) |
| CLOSE_BACK | close, back · C-c | zamknij, wstecz · C-c | help (panel: ?) |
| CLOSE_BACK_ESC | close, back · {0}, C-c | zamknij, wstecz · {0}, C-c | help (panel: ?) |
| FILTER | filter | filtruj | help (panel: ?) |
| MENU_OF_THIS_ROW | menu of this row | menu tego wiersza | help (panel: ?) |
| COMMAND_PALETTE | command palette | paleta poleceń | help (panel: ?) |
| PICK_A_HOST | pick a host, pane, link… | wskaż komputer, panel… | help (panel: ?) |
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
| RENAME_KEY, RENAME_CMD | rename | zmień nazwę | help (panel: ?) |
| MARK_SEEN_KEY | mark seen | oznacz widziane | help (panel: ?) |
| SNOOZE_M | snooze {0} m · unsnooze | odłóż na {0} min · przywróć | help (panel: ?) |
| EXPORT_AS_HELP | export as ▸ | eksportuj jako ▸ | help (panel: ?) |
| COPY_KEY, COPY_MODE | copy | kopiuj | help (panel: ?) |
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
| RAW_LINES_WRAP | raw · lines · wrap · follow | surowy · linie · zawijanie · śledź | help (panel: ?) |
| DANEEL_PANEL | daneel panel | tablica daneela | help (panel: ?) |
| NEXT_NEEDS | next that needs you | następny do zrobienia | help (panel: ?) |
| BACK | back | wstecz | help (panel: ?) |
| MENU_OF_THIS_TAB | menu of this tab | menu tej karty | help (panel: ?) |
| PREFIX_NOT_BOUND | {0} · not bound | {0} · nieprzypisany | help (panel: ?) |
| PREFIX_TAKEN | {0} · taken | {0} · zajęty | help (panel: ?) |
| SPLIT | split | podziel | help (panel: ?) |
| NEW_TAB | new tab | nowa karta | help (panel: ?) |
| NEXT | next | następna | help (panel: ?) |
| PREVIOUS | previous | poprzednia | help (panel: ?) |
| LAST_TAB | last tab | ostatnia karta | help (panel: ?) |
| A_TAB | a tab | karta | help (panel: ?) |
| KILL_TAB | kill tab | zabij kartę | help (panel: ?) |
| KILL_PANE | kill pane | zabij panel | help (panel: ?) |
| PANES | panes | panele | help (panel: ?) |
| RESIZE | resize | zmień rozmiar | help (panel: ?) |
| SWAP | swap | zamień | help (panel: ?) |
| PASTE | paste | wklej | help (panel: ?) |
| YOUR_MENU | your menu | twoje menu | help (panel: ?) |
| TMUX_LIST_KEYS | tmux list-keys | tmux list-keys | help (panel: ?) |
| RELOAD | reload | przeładuj | help (panel: ?) |
| SESSIONS, KIND_SESSIONS | sessions | sesje | help (panel: ?) · command palette |
| DETACH | detach | odłącz | help (panel: ?) |
| PROMPT | prompt | wiersz poleceń | help (panel: ?) |
| BREAK_PANE | break pane | wydziel panel | help (panel: ?) |
| JOIN_PANE | join pane | dołącz panel | help (panel: ?) |
| PANE_BACK_IN_SIGHT | the selected pane is back in sight: do it there | wybrany panel znów jest widoczny: zrób to tam | help (panel: ?) |
| BACK_TO_QUEUE | back to the queue first | najpierw wróć do kolejki | help (panel: ?) |
| NOTHING_FOUND | nothing found | nic nie znaleziono | help (panel: ?) |
| KEY_TO_PRESS | a key to press, not a thing to do from here | klawisz do naciśnięcia, nie coś do zrobienia stąd | help (panel: ?) |
| MOUSE | mouse  | mysz  | help (panel: ?) |
| MOUSE_HINT | click: counts → panel by state · chip → panel by host · pill → go · drag a pill → move · right-click → the menu of what is under it | klik: liczniki → tablica według stanu · czip → tablica według komputera · pigułka → idź · przeciągnij pigułkę → przenieś · prawy klik → menu tego, co jest pod spodem | help (panel: ?) |
| LEGEND | legend  | legenda  | help (panel: ?) |
| LEGEND_ASKS, THEME_TOKENS_ASKS | asks | pyta | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_ERROR, THEME_TOKENS_ERROR | error | błąd | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_DONE, THEME_TOKENS_DONE | done | zrobione | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_WORKING, THEME_TOKENS_WORKING | working | pracuje | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_RECONNECTING | reconnecting | łączenie | help (panel: ?) |
| LEGEND_PERSON_MUST_FIX | a person must fix it | napraw ręcznie | help (panel: ?) |
| FIND_PROMPT | find a key or what it does | znajdź klawisz lub to, co robi | help (panel: ?) |
| FOOT_BACK, BACK_HINT | back | wróć | help (panel: ?) · the panel's own words (title, search, list, headings, footer, preview) |
| FOOT_DO_IT | on a found row: do it | wykonaj znalezione | help (panel: ?) |
| FOOT_FOUND | the found ones | znalezione | help (panel: ?) |
| FOOT_CLEAR | clear | wyczyść | help (panel: ?) |
| FOOT_ONE_MEANING | one meaning per key on every surface | każdy klawisz znaczy to samo wszędzie | help (panel: ?) |
| HELP_TITLE | keys · preset {0} · keys check: {1} | klawisze · preset {0} · {1} | help (panel: ?) |
| HELP_TITLE_TAKEN | keys · preset {0} · keys check: {1}, {2} | klawisze · preset {0} · {1}, {2} | help (panel: ?) |
| CONFLICTS | {0} conflict / {0} conflicts | {0} konflikt / {0} konflikty / {0} konfliktów | help (panel: ?) (by the count: 1 / 2-4 / 5+) |
| TAKEN | {0} taken / {0} taken | {0} zajęty / {0} zajęte / {0} zajętych | help (panel: ?) (by the count: 1 / 2-4 / 5+) |
| NEXT_THAT_NEEDS_YOU | Next that needs you | Następny, który cię potrzebuje | command palette |
| BACK_TO_PREVIOUS | Back to the previous place | Wróć do poprzedniego miejsca | command palette |
| DANEEL_PANEL_ACTION | Daneel panel | Tablica daneela | command palette |
| NEW_SESSION | New session… | Nowa sesja… | command palette |
| SETTINGS | Settings… | Ustawienia… | command palette |
| PANEL_ASKS | Panel: only what asks | Tablica: tylko to, co pyta | command palette |
| PANEL_FAILED | Panel: only what failed | Tablica: tylko to, co się nie udało | command palette |
| PANEL_DONE | Panel: only what is done | Tablica: tylko to, co zrobione | command palette |
| PANEL_WORKING | Panel: only what works | Tablica: tylko to, co pracuje | command palette |
| KIND_ACTION | action | akcja | command palette |
| KIND_SESSION | session | sesja | command palette |
| KIND_HOST, LABEL_HOST | host | komputer | command palette · the new session dialog (from the bar, the palette or the panel) |
| KIND_ACTIONS | actions | akcje | command palette |
| ALSO_SESSION |  · session  |  · sesja  | command palette |
| ALSO_FOLDER |  · folder  |  · katalog  | command palette |
| SERVICE_NOT_ANSWERED | the service has not answered yet | usługa jeszcze nie odpowiedziała | command palette |
| NOTHING_NEEDS_YOU | nothing needs you | nic cię nie potrzebuje | command palette |
| NOTHING_TO_RUN | nothing to run | nic do uruchomienia | command palette |
| PALETTE_TITLE | palette | paleta | command palette |
| NARROW | narrow with a first character: | zawęź pierwszym znakiem: | command palette |
| RUN | run | uruchom | command palette |
| SELECT | select | wybierz | command palette |
| COMPLETE | complete | uzupełnij | command palette |
| RANKED | ranked by match, then by how often and how lately you used it | według dopasowania, potem częstotliwości i świeżości | command palette |
| NOTHING_MATCHES, NOTHING_MATCHES_HERE | nothing matches | nic nie pasuje | command palette · the panel's own words (title, search, list, headings, footer, preview) |
| NOTHING_MATCHES_OPEN | Nothing matches " | Nic nie pasuje do „ | command palette |
| NOTHING_MATCHES_CLOSE | ". | ”. | command palette |
| CLOSEST | closest  | najbliższy  | command palette |
| KIND_WHY | {0} · {1} | {0} · {1} | command palette |
| SELECTS_CLOSEST | selects the closest ·  | wybiera najbliższy ·  | command palette |
| CLOSES | closes | zamyka | command palette |
| NO_OTHER_HOST | no other host is configured · daneel init --detect | nie skonfigurowano innego komputera · daneel init --detect | command palette |
| TABS_FROM_SERVICE | tabs come from the service · {0} | karty pochodzą z usługi · {0} | command palette |
| RECENT | recent | ostatnio | command palette |
| NOT_HEARD | not heard from yet | jeszcze nic od niego nie słychać | command palette |
| NEW_AT | {0} › new | {0} › nowa | command palette |
| NEW_SESSION_ON_HOST | New session on {0} | Nowa sesja na {0} | command palette |
| HOSTS_NOT_READ | {0} host not read yet / {0} hosts not read yet | {0} komputer jeszcze nieodczytany / {0} komputery jeszcze nieodczytane / {0} komputerów jeszcze nieodczytanych | command palette (by the count: 1 / 2-4 / 5+) |
| HEALTH_OK | answers · {0} pane / answers · {0} panes | odpowiada · {0} panel / odpowiada · {0} panele / odpowiada · {0} paneli | command palette (by the count: 1 / 2-4 / 5+) |
| NOTHING_YET | nothing yet · {0} host not read / nothing yet · {0} hosts not read | jeszcze nic · {0} komputer nieodczytany / jeszcze nic · {0} komputery nieodczytane / jeszcze nic · {0} komputerów nieodczytanych | shared (panel, menus, palette, settings) (by the count: 1 / 2-4 / 5+) |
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
| AGENT_MISSING | daneel-agent is not installed on the host | daneel-agent nie jest zainstalowany na komputerze | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_PROTOCOL | the agent's answer is not understood | odpowiedź agenta jest niezrozumiała | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_ERROR | the agent reported an error | agent zgłosił błąd | error lines (panel, settings, setup, new session, tabs: what went wrong) |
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
| INSTALL_AGENT_SET_DELIVER | install the agent on that host and set deliver = "installed" | zainstaluj agenta na tym komputerze i ustaw deliver = "installed" | error lines: what to do (after what went wrong) |
| INSTALL_AGENT_OR_STREAM | install daneel-agent there (same version as here); or set hosts.{0}.deliver = "streamed" where you log in with your own key, not ssh.identity's (streamed, a key must be allowed to run anything) | zainstaluj tam daneel-agent (tę samą wersję co tutaj); albo ustaw hosts.{0}.deliver = "streamed" tam, gdzie logujesz się własnym kluczem, nie kluczem z ssh.identity (przy streamed klucz musi móc uruchamiać wszystko) | error lines: what to do (after what went wrong) |
| UPDATE_AGENT_ON | update daneel-agent on {0} to {1}, the version of daneel here | zaktualizuj daneel-agent na {0} do {1}, wersji daneel tutaj | error lines: what to do (after what went wrong) |
| UPDATE_DANEEL_HERE | update daneel here to the version of {0}'s daneel-agent: it speaks protocol {1} | zaktualizuj daneel tutaj do wersji daneel-agent z {0}: używa protokołu {1} | error lines: what to do (after what went wrong) |
| INSTALL_AGENT_BESIDE | install daneel-agent beside daneel, of the same version | zainstaluj daneel-agent obok daneel, w tej samej wersji | error lines: what to do (after what went wrong) |
| KEY_CHANGED | find out why the key changed before trusting it, then replace it in known_hosts | ustal, dlaczego klucz się zmienił, zanim mu zaufasz, a potem zastąp go w known_hosts | error lines: what to do (after what went wrong) |
| KEY_REVOKED | do not use the host until you know why its key was revoked | nie używaj komputera, dopóki nie wiesz, dlaczego jego klucz unieważniono | error lines: what to do (after what went wrong) |
| KEY_UNKNOWN | check the key's fingerprint and add it to known_hosts | sprawdź odcisk klucza i dodaj go do known_hosts | error lines: what to do (after what went wrong) |
| AUTHORISE_KEY | authorise this machine's SSH key on the host | autoryzuj klucz SSH tego komputera na drugim komputerze | error lines: what to do (after what went wrong) |
| START_TMUX_ON | start tmux on {0} | uruchom tmux na {0} | error lines: what to do (after what went wrong) |
| INSTALL_TMUX_ON | install tmux on {0} | zainstaluj tmux na {0} | error lines: what to do (after what went wrong) |
| MACHINE_KEYS_FIRST | apply the machine keys before taking the name out, or set them in local.toml (E) | zastosuj ustawienia komputera przed usunięciem nazwy albo ustaw je w local.toml (E) | error lines: what to do (after what went wrong) |
| NAME_THIS_MACHINE | give this machine a name (General, self.name), or override it here in local.toml (E) | nadaj temu komputerowi nazwę (General, self.name) albo nadpisz to tutaj w local.toml (E) | error lines: what to do (after what went wrong) |
| SET_NAME_OR_SCOPE | set self.name in local.toml, or use --scope shared or local | ustaw self.name w local.toml albo użyj --scope shared lub local | error lines: what to do (after what went wrong) |
| MOVE_INTO_LOCAL | move what it says into local.toml | przenieś jego zawartość do local.toml | error lines: what to do (after what went wrong) |
| SET_IN_HOME_MANAGER | set it in Home Manager (programs.daneel.settings; y copies the line), or override it here in local.toml (E) | ustaw to w Home Manager (programs.daneel.settings; y kopiuje wiersz) albo nadpisz to tutaj w local.toml (E) | error lines: what to do (after what went wrong) |
| CHANGE_THERE_OR_LOCAL | change it there, or override it here in local.toml (E) | zmień to tam albo nadpisz to tutaj w local.toml (E) | error lines: what to do (after what went wrong) |
| CHANGE_THERE_OR_SCOPE | change it there, or use --scope local | zmień to tam albo użyj --scope local | error lines: what to do (after what went wrong) |
| CHANGE_THERE | change it there | zmień to tam | error lines: what to do (after what went wrong) |
| NIX_LINE | {0} | {0} | error lines: what to do (after what went wrong) |
| MAKE_PRIVATE | make it one: chmod 700 {0} | zrób to: chmod 700 {0} | error lines: what to do (after what went wrong) |
| MOVE_SOME_AWAY | move some of them away | przenieś część z nich gdzie indziej | error lines: what to do (after what went wrong) |
| ANOTHER_NAME | choose another name, or move that file away | wybierz inną nazwę albo przenieś ten plik gdzie indziej | error lines: what to do (after what went wrong) |
| NOT_FOUND_AGAIN | {0} · no one pane there is that one by its agent's session or its window's name · r looks again | {0} · żaden panel tam nie jest tym ani po sesji agenta, ani po nazwie okna · r szuka ponownie | error lines: what to do (after what went wrong) |
| NOT_STARTED_AS_VIEW | this pane was not started as that view (a `daneel view` typed in a shell, say), so it is not started again as another one · open that pane from the panel | ten panel nie został uruchomiony jako ten widok (np. `daneel view` wpisany w powłoce), więc nie zostanie uruchomiony ponownie jako inny · otwórz ten panel z tablicy | error lines: what to do (after what went wrong) |
| TRY_AGAIN_OR_CLOSE | r tries again · Enter closes this | r próbuje ponownie · Enter zamyka to | error lines: what to do (after what went wrong) |
| LINES_SHOWN | the lines to add were shown: put them there, then daneel doctor | pokazano wiersze do dodania: wstaw je tam, a potem daneel doctor | error lines: what to do (after what went wrong) |
| FOR_YOU_TO_DO | for you to do: {0} | do zrobienia: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| FIX_LEAD | fix: | naprawa: | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| WRITTEN_THEN_RELOAD | written, then: {0} · R reloads the service | zapisano, potem: {0} · R przeładowuje usługę | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| WRITTEN_THEN | written, then: {0} | zapisano, potem: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOTHING_WRITTEN | nothing written: {0} | nic nie zapisano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_WRITTEN_AT | {0}: not written: {1} | {0}: nie zapisano: {1} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| THERE_ALREADY | {0} is there already: nothing written | {0} już istnieje: nic nie zapisano | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_COPIED_WHY | not copied ({0}): {1} | nie skopiowano ({0}): {1} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_DOCTOR | no doctor: {0} | brak diagnostyki: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_DOCTOR_THREAD | no doctor, no thread for it: {0} | brak diagnostyki, brak dla niej wątku: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_RELOADED | not reloaded: {0} | nie przeładowano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| SERVICE_NOT_RELOADED | the service was not reloaded: {0} | usługi nie przeładowano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_NAME_LOCKED | this machine has no name: set self.name (General) first, or E overrides in local.toml | ten komputer nie ma nazwy: najpierw ustaw self.name (General) albo E nadpisze to w local.toml | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| TO_DO_CODE | {0} · for you to do: {1} ({2}, {3}) | {0} · do zrobienia: {1} ({2}, {3}) | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_FOLDERS_LISTED | no folders listed: {0} | nie wylistowano folderów: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOTHING_WAS_WRITTEN | nothing was written: {0} | nic nie zostało zapisane: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| WRITTEN_THEN_LOOK | {0} written, then: {1} · look at it before going on | zapisano {0}, potem: {1} · sprawdź to, zanim przejdziesz dalej | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_CHECKED_THREAD | not checked, no thread for it: {0} | nie sprawdzono, brak dla tego wątku: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| CHANGED_MEANWHILE | a file changed meanwhile: nothing was written · ⏎ shows the change again | plik zmienił się w międzyczasie: nic nie zapisano · ⏎ pokazuje zmianę ponownie | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_ASKED_AGAIN | {0} · not asked again in this panel | {0} · ta tablica nie zapyta ponownie | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_UNDONE | not undone: {0} | nie cofnięto: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_MARKED_SEEN, OWN_NOT_MARKED_SEEN | not marked seen: {0} | nie oznaczono jako widziane: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| NOT_RENAMED | not renamed: {0} | nie zmieniono nazwy: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| EXPORT_FAILED | export failed: {0} | eksport nie powiódł się: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_COPIED | not copied: {0} | nie skopiowano: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_SNOOZED_NOW | it is not snoozed any more | nie jest już odłożony | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_LONGER_ASKS | it no longer asks | już o nic nie pyta | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| RESTART_FOR_SNOOZE | restart the service: it does not know snooze | uruchom usługę ponownie: nie zna polecenia „odłóż” | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| SNOOZE_NOT_TAKEN | the service did not take it | usługa tego nie przyjęła | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| SELF_NAME | this machine's name; its machine.<name> table goes before everything but local | nazwa tego komputera; jego tabela machine.<name> ma pierwszeństwo przed wszystkim oprócz local | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_SSH | what ssh connects to: an alias of the ssh configuration or user@host | z czym łączy się ssh: alias z konfiguracji ssh lub user@host | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_SSH_UNSET, HOSTS_NAME_ALIAS_UNSET | the name | nazwa | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_AGENT | the program that answers on that host | program, który odpowiada na tym komputerze | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_DELIVER | streamed: the agent is sent along with every call | streamed: agent jest wysyłany z każdym wywołaniem | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_ENABLED | false: listed in the configuration, not asked | false: widnieje w konfiguracji, nie jest pytany | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_ALIAS | what the bar, the panel and the menus show for it; the name stays what commands use | co pokazują pasek, tablica i menu; nazwa pozostaje tym, czego używają polecenia | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_NEW_ROOTS | folders besides the login's home where New session may start one (their real paths, links followed) | foldery oprócz katalogu domowego loginu, gdzie Nowa sesja może rozpocząć jedną (ich prawdziwe ścieżki, podążając za linkami) | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_NEW_ROOTS_UNSET | the login's home only | tylko katalog domowy loginu | configuration keys (settings: a key's description line; the CLI prints the English) |
| TMUX_PUSH | the service keeps the bar's lines in the local tmux server | usługa przechowuje linie paska na lokalnym serwerze tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| TMUX_SOCKET | the local tmux server's socket | socket lokalnego serwera tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| TMUX_SOCKET_UNSET | found as tmux would | znajdowane tak, jak zrobiłby to tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_PRESET | the panel's keys: default or vim | klawisze tablicy: default lub vim | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_SIZE | the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%) | okno podręczne tablicy, szerokość x wysokość klienta, w kliencie o 140 kolumnach lub więcej (węższy: 96%x90%) | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_PREVIEW_LINES | lines of the selected pane under the panel's list; 0: none | linie wybranego panelu pod listą tablicy; 0: żadna | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_SHOW_SHELLS | the panel lists panes with no agent in them too; off, it lists agents only | tablica pokazuje też panele bez agenta; off, pokazuje tylko agentów | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_KEY | a key of the panel, or a list of them | klawisz tablicy lub ich lista | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_KEYS_OPEN_UNSET, PANEL_KEYS_DOWN_UNSET, PANEL_KEYS_UP_UNSET, PANEL_KEYS_PAGE_DOWN_UNSET, PANEL_KEYS_PAGE_UP_UNSET, PANEL_KEYS_FIRST_UNSET, PANEL_KEYS_LAST_UNSET, PANEL_KEYS_NEXT_GROUP_UNSET, PANEL_KEYS_PREV_GROUP_UNSET, PANEL_KEYS_FILTER_UNSET, PANEL_KEYS_STATE_UNSET, PANEL_KEYS_SEEN_UNSET, PANEL_KEYS_SNOOZE_UNSET, PANEL_KEYS_HELP_UNSET, PANEL_KEYS_CLOSE_UNSET, PANEL_KEYS_MENU_UNSET, PANEL_KEYS_RENAME_UNSET, PANEL_KEYS_EXPORT_UNSET, PANEL_KEYS_COPY_ID_UNSET, PANEL_KEYS_HOST_UNSET, PANEL_KEYS_CLOSE_VIEW_UNSET, PANEL_KEYS_MISSED_UNSET, PANEL_KEYS_NEW_UNSET, PANEL_KEYS_UNDO_UNSET, PANEL_KEYS_VIEW_UNSET, PANEL_KEYS_PEEK_UNSET | the preset's | z presetu | configuration keys (settings: a key's description line; the CLI prints the English) |
| POLL_INTERVAL_MS | how often the hosts are asked | jak często komputery są pytane | configuration keys (settings: a key's description line; the CLI prints the English) |
| POLL_TIMEOUT_MS | how long an answer may take | jak długo może trwać odpowiedź | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_PROGRAM | the ssh client | klient ssh | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_CONFIG | ssh -F: another ssh configuration | ssh -F: inna konfiguracja ssh | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_CONFIG_UNSET | the user's own | własny użytkownika | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_IDENTITY | the key the service logs in with (absolute, no " or %) | klucz, którym loguje się usługa (bezwzględna ścieżka, bez " ani %) | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_IDENTITY_UNSET | the user's keys | klucze użytkownika | configuration keys (settings: a key's description line; the CLI prints the English) |
| LOG_LEVEL | how much the service logs | jak dużo loguje usługa | configuration keys (settings: a key's description line; the CLI prints the English) |
| STALE_AFTER_S | a host silent this long is off (·); until then what it said holds (◐) | komputer milczący tak długo jest wyłączony (·); do tego czasu obowiązuje to, co powiedział (◐) | configuration keys (settings: a key's description line; the CLI prints the English) |
| COUNTS_STALE_HOSTS | what a stale host last said is in the counts | liczniki mają ostatnie dane komputera, nawet gdy są stare | configuration keys (settings: a key's description line; the CLI prints the English) |
| SNOOZE_MINUTES | how long snooze takes an ask off the queue (the panel's z, the tab menu) | jak długo odłożenie zdejmuje prośbę z kolejki (z tablicy, menu karty) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NEXT_CHAIN_S | how long after the last next (prefix a) another one goes on with its chain, and back returns to where it began | jak długo po ostatniej następnej (prefiks a) kolejna idzie dalej w swoim łańcuchu, a wróć wraca do początku | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_MIN_S | a host that does not answer is tried again after this, then twice as long each time | komputer, który nie odpowiada, jest ponawiany po tym czasie, potem za każdym razem dwa razy dłużej | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_MAX_S | the longest wait before a host that does not answer is tried again | najdłuższe oczekiwanie, zanim komputer, który nie odpowiada, zostanie ponowiony | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_STABLE_S | answering this long starts the waits over from reconnect.min_s | odpowiadanie przez taki czas zaczyna oczekiwania od nowa, od reconnect.min_s | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_PARKED_RECHECK_S | a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files | komputer wymagający ręcznej interwencji (⚠) nie jest odpytywany; mimo to jest ponawiany tak często, a natychmiast po Połącz teraz (C), diagnostyce, która do niego dotrze, wznowieniu lub zmianie plików ssh | configuration keys (settings: a key's description line; the CLI prints the English) |
| PRIVACY_REDACT_EXPORT | an export hides what looks like a secret; --no-redact does not, once | eksport ukrywa to, co wygląda na sekret; --no-redact nie, jednorazowo | configuration keys (settings: a key's description line; the CLI prints the English) |
| PRIVACY_PALETTE_HISTORY | the palette keeps what was used, how often and how lately; false: nothing read or written | paleta zapamiętuje, co było używane, jak często i jak niedawno; false: nic nie jest odczytywane ani zapisywane | configuration keys (settings: a key's description line; the CLI prints the English) |
| EXPORT_FORMAT | what an export is written as; --format once | w jakim formacie zapisywany jest eksport; --format jednorazowo | configuration keys (settings: a key's description line; the CLI prints the English) |
| EXPORT_DIR | where exports go: an absolute path or one under ~/, made only yours | dokąd trafiają eksporty: ścieżka bezwzględna albo pod ~/, dostępna tylko dla ciebie | configuration keys (settings: a key's description line; the CLI prints the English) |
| EXPORT_DIR_UNSET | daneel in the downloads folder | daneel w folderze Pobrane | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_ROWS_MAX | how many lines of tabs the bar may take; the last of them scrolls | ile linii kart może zająć pasek; ostatnia się przewija | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_COUNTS_FIXED | the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way) | liczniki zawsze zajmują swoje 15 kolumn, by nic za nimi się nie przesuwało; false: tak szerokie jak ich tekst (linie i tak są rozplanowane na 15) | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_KEY_STRIP | while prefix is held the first line of the bar says what comes next | gdy prefiks jest przytrzymany, pierwsza linia paska pokazuje, co będzie dalej | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_CLOCK | the hosts line ends with this machine's name and the time | linia komputerów kończy się nazwą tego komputera i godziną | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_CTX_SHOW | the current tab shows how much context its agent has used | bieżąca karta pokazuje, ile kontekstu użył jej agent | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_CTX_WARN_PCT | from this many percent the context is shown in yellow | od tego procentu kontekst jest pokazywany na żółto | configuration keys (settings: a key's description line; the CLI prints the English) |
| AWAY_SHOW_S | how long the line of what happened while you were away stays | jak długo pozostaje linia tego, co się działo, gdy cię nie było | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_COUNTS_CLICK | a click on a count opens the panel with only those; off: nothing | klik na licznik otwiera tablicę tylko z nimi; off: nic | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_RIGHT_CLICK_MENU | a right click on a tab opens Daneel's tab menu; false: tmux's own | prawy klik na kartę otwiera menu karty Daneela; false: własne tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DOUBLE_CLICK | a double click on a tab renames it; off: nothing | podwójny klik na kartę zmienia jej nazwę; off: nic | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_ENABLED | a tab can be dragged; false: a press on it does what tmux does | kartę można przeciągać; false: naciśnięcie robi to, co robi tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| AWAY_ENABLED | the line of what happened while you were away | linia tego, co się działo, gdy cię nie było | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_THRESHOLD_CELLS | how many cells a press on a tab moves before it is a drag | o ile komórek przesunie się naciśnięcie na karcie, zanim stanie się przeciąganiem | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_EDGE_PCT | the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps | zewnętrzna część panelu, w procentach, gdzie upuszczenie dzieli go przy tej krawędzi; środek zamienia | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_DWELL_MS | how long a dragged tab rests on another before a drop is for that one | jak długo przeciągana karta spoczywa na innej, zanim upuszczenie będzie dla tej | configuration keys (settings: a key's description line; the CLI prints the English) |
| UI_MOTION | every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame | wszystkie efekty; reduced: nic się nie porusza; off: bez dekoracji czasowej. Każdy kończy się tą samą statyczną klatką | configuration keys (settings: a key's description line; the CLI prints the English) |
| UI_LANG | the language of the panel, menus and messages; auto: from the locale (LANG); Polish only by this setting while it is a draft | język tablicy, menu i komunikatów; auto: z ustawień regionalnych (LANG); polski tylko przez to ustawienie, dopóki jest szkicem | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_NAME | the colour set; each token below replaces one of its colours | zestaw kolorów; każdy token poniżej zastępuje jeden z jego kolorów | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_NO_COLOR | on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws | on: bez kolorów, tylko waga i znaki, we własnym rysowaniu daneela; pasek i menu należą do tmux: do modułu Nix. auto: gdy NO_COLOR jest ustawione w środowisku procesu, który rysuje | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_GLYPHS | ascii: plain characters for the marks | ascii: zwykłe znaki dla oznaczeń | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_CONTRAST | what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing | co robi token poniżej 4.5 na swoim tle: warn ostrzega w diagnostyce i w `theme check`; refuse odrzuca konfigurację; off: nic | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_GROUND | terminal ground | tło terminala | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_GROUND_UNSET, THEME_TOKENS_STATUS_UNSET, THEME_TOKENS_TEXT_UNSET, THEME_TOKENS_DIM_UNSET, THEME_TOKENS_ACTIVE_UNSET, THEME_TOKENS_UI_UNSET, THEME_TOKENS_HOST_UNSET, THEME_TOKENS_ASKS_UNSET, THEME_TOKENS_ERROR_UNSET, THEME_TOKENS_DONE_UNSET, THEME_TOKENS_WORKING_UNSET, THEME_TOKENS_PILL_UNSET, THEME_TOKENS_COUNTS_UNSET, THEME_TOKENS_HOST_CHIP_UNSET, THEME_TOKENS_HOST_TAG_UNSET, THEME_TOKENS_TITLE_UNSET, THEME_TOKENS_PANEL_UNSET, THEME_TOKENS_SELECTED_UNSET, THEME_TOKENS_PREVIEW_UNSET, THEME_TOKENS_LINE_UNSET | the theme's | z motywu | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_STATUS | the bar | pasek | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_TEXT | text | tekst | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_DIM | secondary text | tekst drugorzędny | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_ACTIVE | selected, this tab | wybrana, ta karta | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_UI | daneel's own | własne daneela | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_HOST | host names | nazwy komputerów | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_PILL | a pill | pigułka | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_COUNTS | the counts pill | pigułka liczników | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_HOST_CHIP | hosts-line chip | czip linii komputerów | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_HOST_TAG | host tag in a pill | znacznik komputera w pigułce | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_TITLE | popup title | tytuł okna podręcznego | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_PANEL | popup ground | tło okna podręcznego | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_SELECTED | selected row | wybrany wiersz | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_PREVIEW | preview pane | panel podglądu | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_LINE | rules; not contrast-checked, it is no ground for text | linie; bez sprawdzania kontrastu, to nie tło dla tekstu | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_PROVIDERS | where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither | gdzie mówi się to, co na ciebie czeka: komunikat na linii komputerów, powiadomienie pulpitu (notify-send); none: żadne | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_ON | what is said outside tmux; done only when no client shows that window | co jest mówione poza tmux; done tylko wtedy, gdy żaden klient nie pokazuje tego okna | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_DELAY_S | how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll) | jak długo coś czeka, zanim zostanie powiedziane, i jest wtedy ponownie odczytane: odpowiedź w tym czasie, nic nie jest wysyłane (sprawdzane przy każdym odpycie) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_AWAY_S | a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long | pulpit komputera jest powiadamiany, gdy jeden z jego klientów jest podłączony i jego terminal stracił fokus, albo był używany w ciągu tego czasu | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_GROUP_S | how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new) | jak długo powiadomienie przyjmuje nowe elementy, zastępując siebie: po tym czasie nowy element jest pokazywany jako nowe powiadomienie (0: zawsze nowe) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_QUIET_HOURS | HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end | HH:MM-HH:MM czasu tego komputera, gdy pulpit milczy (komunikat i tablica nie); to, co nadal czeka, zostaje powiedziane, gdy się kończą | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_QUIET_ALLOW | what is said through quiet hours anyway | co jest mówione mimo godzin ciszy | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_FAILURE_S | how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠) | jak długo komunikat jest pokazywany na linii komputerów: twoja akcja się nie powiodła albo komputer potrzebuje człowieka (✗ ⚠) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_HOST_S | how long a toast is shown on the hosts line: a host drops or comes back (◐ ●) | jak długo komunikat jest pokazywany na linii komputerów: komputer odpada lub wraca (◐ ●) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_RESULT_S | how long a toast is shown on the hosts line: what you just did (◆) | jak długo komunikat jest pokazywany na linii komputerów: to, co właśnie zostało zrobione (◆) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_HINT_S | how long a toast is shown on the hosts line: a hint (?) | jak długo komunikat jest pokazywany na linii komputerów: podpowiedź (?) | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOTION_DROP_FLASH_MS | how long a dropped tab stays in the drag's colour; 0: not at all | jak długo upuszczona karta pozostaje w kolorze przeciągania; 0: wcale | configuration keys (settings: a key's description line; the CLI prints the English) |
| SEC_GENERAL | General | Ogólne | the settings popup (daneel settings) |
| SEC_HOSTS | Hosts | Komputery | the settings popup (daneel settings) |
| SEC_BAR | Bar | Pasek | the settings popup (daneel settings) |
| SEC_MOUSE | Mouse & drag | Mysz i przeciąganie | the settings popup (daneel settings) |
| SEC_KEYS | Keys | Klawisze | the settings popup (daneel settings) |
| SEC_THEME | Theme | Motyw | the settings popup (daneel settings) |
| SEC_MOTION | Motion | Ruch | the settings popup (daneel settings) |
| SEC_NOTIFICATIONS | Notifications | Powiadomienia | the settings popup (daneel settings) |
| SEC_PRIVACY | Privacy & export | Prywatność i eksport | the settings popup (daneel settings) |
| SEC_PLUGINS | Plugins | Wtyczki | the settings popup (daneel settings) |
| SEC_ADVANCED | Advanced | Zaawansowane | the settings popup (daneel settings) |
| SEC_GENERAL_W | general | ogólne | the settings popup (daneel settings) |
| SEC_BAR_W | bar | pasek | the settings popup (daneel settings) |
| SEC_MOUSE_W | mouse | mysz | the settings popup (daneel settings) |
| SEC_KEYS_W | keys | klawisze | the settings popup (daneel settings) |
| SEC_THEME_W | theme | motyw | the settings popup (daneel settings) |
| SEC_MOTION_W | motion | ruch | the settings popup (daneel settings) |
| SEC_NOTIFICATIONS_W | notifications | powiadomienia | the settings popup (daneel settings) |
| SEC_PRIVACY_W | privacy | prywatność | the settings popup (daneel settings) |
| SEC_PLUGINS_W | plugins | wtyczki | the settings popup (daneel settings) |
| SEC_ADVANCED_W | advanced | zaawansowane | the settings popup (daneel settings) |
| MACHINE_TABLE | machine table | tabela komputera | the settings popup (daneel settings) |
| SCOPE_LOCAL | local | lokalny | the settings popup (daneel settings) |
| SCOPE_SHARED | shared | współdzielony | the settings popup (daneel settings) |
| SCOPE_MACHINE | machine | komputer | the settings popup (daneel settings) |
| APPLY_OPEN | open | przy otwarciu | the settings popup (daneel settings) |
| APPLY_RESTART | restart | po restarcie | the settings popup (daneel settings) |
| NONE | none | brak | the settings popup (daneel settings) |
| ON | on | włączony | the settings popup (daneel settings) |
| BUILT_IN | built in | wbudowany | the settings popup (daneel settings) |
| THIS_MACHINE_NO_SSH | this machine · no ssh | ten komputer · brak ssh | the settings popup (daneel settings) |
| NIX_TAG |  · nix |  · nix | the settings popup (daneel settings) |
| READ_ONLY | read-only | tylko do odczytu | the settings popup (daneel settings) |
| NIX_SCOPE | nix | nix | the settings popup (daneel settings) |
| DEFAULT | default | domyślne | the settings popup (daneel settings) |
| ADDING | adding | dodawanie | the settings popup (daneel settings) |
| ADDING_DOCTOR | adding · doctor | dodawanie · diagnostyka | the settings popup (daneel settings) |
| HEADER_TITLE | daneel settings › {0} | ustawienia daneel › {0} | the settings popup (daneel settings) |
| ESC | esc | esc | the settings popup (daneel settings) |
| UNDER | {0}{1} under {2} | {0}{1} poniżej {2} | the settings popup (daneel settings) |
| HOME_MANAGER_INSTALL | Home Manager install | instalacja Home Manager | the settings popup (daneel settings) |
| FILES | files | pliki | the settings popup (daneel settings) |
| HOSTS_SUBLINE | {0} · order, alias, on, ssh, deliver, wake, colour{1} | {0} · kolejność, alias, włączony, ssh, deliver, obudź, kolor{1} | the settings popup (daneel settings) |
| EVERY_HOST | every host | każdy komputer | the settings popup (daneel settings) |
| EVERY_ONE_SHARED |  · every one shared |  · wszystkie współdzielone | the settings popup (daneel settings) |
| HOSTS_FROM | hosts from {0} | komputery z {0} | the settings popup (daneel settings) |
| MORE | ↓ {0} more | ↓ {0} więcej | the settings popup (daneel settings) |
| THEME_SUBLINE | {0} · {1} tokens, no colour, glyphs, the contrast rule | {0} · {1} tokens, bez kolorów, glify, zasada kontrastu | the settings popup (daneel settings) |
| PANEL_KEYS_SUFFIX |  · panel keys |  · klawisze tablicy | the settings popup (daneel settings) |
| NO_KEY_MATCHES | no key matches: / again to change the search | żaden klucz nie pasuje: / ponownie, by zmienić wyszukiwanie | the settings popup (daneel settings) |
| NO_PLUGINS_YET | no plugins yet | nie ma jeszcze wtyczek | the settings popup (daneel settings) |
| NO_KEY_OF_SECTION | no key of this section is known | żaden klucz tej sekcji nie jest znany | the settings popup (daneel settings) |
| NO_MATCH | no match | brak trafień | the settings popup (daneel settings) |
| NOTHING_HERE_YET | nothing here yet | jeszcze nic tu nie ma | the settings popup (daneel settings) |
| KEY_HEAD | key | klucz | the settings popup (daneel settings) |
| VALUE_HEAD | value | wartość | the settings popup (daneel settings) |
| SOURCE_HEAD | source | źródło | the settings popup (daneel settings) |
| SCOPE_HEAD | scope | zakres | the settings popup (daneel settings) |
| PREFIX_NOTE | prefix keys · set in the Nix module | klawisze prefiksu · ustawiane w module Nix | the settings popup (daneel settings) |
| ROW_NOTE | {0} · default {1} · apply: {2} | {0} · domyślnie {1} · zastosuj: {2} | the settings popup (daneel settings) |
| CAPTURING | {0}  {1}█  capturing · press the new key | {0}  {1}█  przechwytywanie · naciśnij nowy klawisz | the settings popup (daneel settings) |
| ALREADY_ITS_KEY | {0} already its key | {0} jest już jej klawiszem | the settings popup (daneel settings) |
| TAKES_IT_FROM | {0} takes it from {1} | {0} zabiera ją z {1} | the settings popup (daneel settings) |
| NO_OTHER_PANEL | {0} no other panel action has {1} | {0} żadna inna akcja tablicy nie ma {1} | the settings popup (daneel settings) |
| APPLY_WAITS_UNTIL | {0} {1} · Apply waits until it is | {0} {1} · Zastosowanie czeka, aż będzie poprawne | the settings popup (daneel settings) |
| SET_IN_NIX_WRITE | set in Nix · ⏎ or E writes local.toml · y copy as Nix | ustawione w Nix · ⏎ lub E zapisuje local.toml · y kopiuj jako Nix | the settings popup (daneel settings) |
| SET_IN_NIX_READONLY | set in Nix · read-only here · y copy as Nix | ustawione w Nix · tylko do odczytu tutaj · y kopiuj jako Nix | the settings popup (daneel settings) |
| READONLY_WRITE | read-only here · ⏎ or E writes local.toml | tylko do odczytu tutaj · ⏎ lub E zapisuje local.toml | the settings popup (daneel settings) |
| READ_ONLY_HERE | read-only here | tylko do odczytu tutaj | the settings popup (daneel settings) |
| SET_IN_NIX_READONLY_HERE | set in Nix · read-only here | ustawione w Nix · tylko do odczytu tutaj | the settings popup (daneel settings) |
| CELL_NOTE | {0} · {1} · default {2} · apply: {3} | {0} · {1} · domyślnie {2} · zastosuj: {3} | the settings popup (daneel settings) |
| PANEL_WORD | panel | tablica | the settings popup (daneel settings) |
| PANEL_KEYS_FULL | apply: open · dim = not built yet · vim keys in grey | zastosuj: otwórz · przygaszone = jeszcze niedostępne · klawisze vim na szaro | the settings popup (daneel settings) |
| PANEL_KEYS_DIM | dim = not built yet | przygaszone = jeszcze niedostępne | the settings popup (daneel settings) |
| TOKEN_HEAD | token | token | the settings popup (daneel settings) |
| DARK | dark | dark | the settings popup (daneel settings) |
| LIGHT | light | light | the settings popup (daneel settings) |
| USED_FOR | used for | służy do | the settings popup (daneel settings) |
| CONTRAST_WIDE | contrast dark · light | kontrast dark · light | the settings popup (daneel settings) |
| CONTRAST | contrast | kontrast | the settings popup (daneel settings) |
| YOURS_WITH | ↳ {0} {1}  — {2} yours {3} {4} | ↳ {0} {1}  — {2} twoje {3} {4} | the settings popup (daneel settings) |
| YOURS_PLAIN | ↳ {0} {1}  — {2} yours {3} | ↳ {0} {1}  — {2} twoje {3} | the settings popup (daneel settings) |
| ON_IT | on it {0} · {1} | na nim {0} · {1} | the settings popup (daneel settings) |
| GROUND | ground | tło | the settings popup (daneel settings) |
| HOSTS_HINT | ⏎ edit a cell · tab cell · + add host · D doctor · X remove | ⏎ edytuj komórkę · tab komórka · + dodaj komputer · D diagnostyka · X usuń | the settings popup (daneel settings) |
| ADD_STEPS_START | add host  1 name  | dodaj komputer  1 nazwa  | the settings popup (daneel settings) |
| STEP_2_SSH |  › 2 ssh  |  › 2 ssh  | the settings popup (daneel settings) |
| STEP_3_DELIVER |  › 3 deliver  |  › 3 deliver  | the settings popup (daneel settings) |
| STEP_4_DOCTOR |  › 4 doctor |  › 4 diagnostyka | the settings popup (daneel settings) |
| STEP_1_NAME | 1 name  | 1 nazwa  | the settings popup (daneel settings) |
| STEP_2_SSH_CUT | 2 ssh  | 2 ssh  | the settings popup (daneel settings) |
| STEP_3_DELIVER_CUT | 3 deliver  | 3 deliver  | the settings popup (daneel settings) |
| STEP_FROM_CONFIG |    ssh from ~/.ssh/config |    ssh z ~/.ssh/config | the settings popup (daneel settings) |
| STEP_4_LINE | 4 doctor: A apply, then D · on stays off until you turn it on | 4 diagnostyka: A zastosuj, potem D · pozostaje wyłączony, dopóki go nie włączysz | the settings popup (daneel settings) |
| NO_OTHER_NAME | no other name in ~/.ssh/config: type one | brak innej nazwy w ~/.ssh/config: wpisz jedną | the settings popup (daneel settings) |
| OFFERS | offers | propozycje | the settings popup (daneel settings) |
| KEYS_CHECK_LIVE | keys check  live · daneel keys check | sprawdzenie klawiszy  na żywo · daneel keys check | the settings popup (daneel settings) |
| PENDING | pending | oczekujący | the settings popup (daneel settings) |
| PENDING_COL_HEAD | pending · {0} | oczekujące · {0} | the settings popup (daneel settings) |
| NOTHING_PENDING | nothing pending | nic oczekującego | the settings popup (daneel settings) |
| IS_HOME_MANAGERS | {0} is Home Manager's | {0} należy do Home Manager | the settings popup (daneel settings) |
| PENDING_FOOT | A apply  U revert all | A zastosuj  U cofnij wszystko | the settings popup (daneel settings) |
| APPLY_RELOADS | apply reloads · snoozes end | zastosowanie przeładowuje · odłożenia się kończą | the settings popup (daneel settings) |
| RELOAD_NOW | R reload the service now | R przeładuj usługę teraz | the settings popup (daneel settings) |
| WRITES_ATOMIC | writes are atomic, comments kept; a linked file is never written (exit 3) | zapisy są atomowe, komentarze zachowane; plik podlinkowany nigdy nie jest zapisywany (exit 3) | the settings popup (daneel settings) |
| EXPORT_IMPORT_BLOCK | e export… P import…<br>export: the keys section, as TOML, to a file you name<br>import: a file's keys become pending changes, as a diff; checked like keys you press | e eksportuj… P importuj…<br>eksport: sekcja klawiszy, jako TOML, do pliku, który nazwiesz<br>import: klawisze pliku stają się oczekującymi zmianami, jako diff; sprawdzane jak klawisze, które naciskasz | the settings popup (daneel settings) |
| ALIAS | alias | alias | the settings popup (daneel settings) |
| ALIAS_BLOCK | The alias is what a chip and a pill's host tag say (at most 12 columns). | Alias to, co mówią czip i znacznik komputera pigułki (co najwyżej 12 kolumn). | the settings popup (daneel settings) |
| ON_SSH_DELIVER_TITLE | on, ssh, deliver | włączony, ssh, deliver | the settings popup (daneel settings) |
| ON_SSH_DELIVER_BLOCK | Off: never asked, kept in the file; set in a machine's own table, it hides a host from that machine only. Streamed needs nothing installed but its panes cannot open in a tab, and its key may run anything. | Off: nigdy nie pytany, zachowany w pliku; ustawiony w tabeli komputera, ukrywa komputer tylko dla tego komputera. Streamed nie wymaga niczego zainstalowanego, ale jego panele nie mogą otwierać się w karcie, a jego klawisz może uruchomić cokolwiek. | the settings popup (daneel settings) |
| ADD_HOST_TITLE | add host | dodaj komputer | the settings popup (daneel settings) |
| ADD_HOST_BLOCK | Name, then ssh (offered from ~/.ssh/config, as init --detect), then deliver, then the doctor live. Nothing that grants access is automated: a key line is printed for a person to add. | Nazwa, potem ssh (proponowane z ~/.ssh/config, jak init --detect), potem deliver, potem diagnostyka na żywo. Nic, co przyznaje dostęp, nie jest automatyzowane: drukowana jest linia klucza, aby dodała ją osoba. | the settings popup (daneel settings) |
| HOME_MANAGER_TITLE | home manager | home manager | the settings popup (daneel settings) |
| HOME_MANAGER_BLOCK | With hosts declared in Nix, an edit here writes the same key to local.toml (override locally) or is copied as Nix. | Gdy komputery są zadeklarowane w Nix, edycja tutaj zapisuje ten sam klucz do local.toml (nadpisz lokalnie) lub jest kopiowana jako Nix. | the settings popup (daneel settings) |
| NAME, LABEL_NAME | name | nazwa | the settings popup (daneel settings) · the new session dialog (from the bar, the palette or the panel) |
| SSH | ssh | ssh | the settings popup (daneel settings) |
| DELIVER | deliver | deliver | the settings popup (daneel settings) |
| COLOUR | colour | kolor | the settings popup (daneel settings) |
| LAYERS_LAST_WINS | layers, last wins | warstwy, ostatnia wygrywa | the settings popup (daneel settings) |
| REMOVED | (removed) | (usunięty) | the settings popup (daneel settings) |
| DEFAULT_PAREN | (default) | (domyślne) | the settings popup (daneel settings) |
| BEING_ADDED |  + {0} being added |  + {0} dodawanych | the settings popup (daneel settings) |
| EXPORT_PROMPT | export keys to (a file that is not there yet; ~/ is home):  | eksportuj klawisze do (pliku, którego jeszcze nie ma; ~/ to home):  | the settings popup (daneel settings) |
| IMPORT_PROMPT | import keys from (a file; ~/ is home):  | importuj klawisze z (pliku; ~/ to home):  | the settings popup (daneel settings) |
| HINT_FIELD | ↑↓ field | ↑↓ pole | the settings popup (daneel settings) |
| HINT_SECTION | ←→ section | ←→ sekcja | the settings popup (daneel settings) |
| HINT_EDIT | ⏎ edit | ⏎ edytuj | the settings popup (daneel settings) |
| HINT_TOGGLE | space toggle | space przełącz | the settings popup (daneel settings) |
| HINT_SEARCH | / search all keys | / szukaj we wszystkich kluczach | the settings popup (daneel settings) |
| HINT_WAKE_COLOUR | wake, colour: not built yet | obudź, kolor: jeszcze niedostępne | the settings popup (daneel settings) |
| FOOT_ESC_CLOSE | esc close | esc zamknij | the settings popup (daneel settings) |
| FOOT_GO | ⏎ go · esc cancels | ⏎ idź · esc anuluje | the settings popup (daneel settings) |
| FOOT_NEXT | ⏎ next · esc cancel | ⏎ dalej · esc anuluj | the settings popup (daneel settings) |
| FOOT_SSH_NAMES | ↑↓ ssh names from ~/.ssh/config · ⏎ next · esc cancel | ↑↓ nazwy ssh z ~/.ssh/config · ⏎ dalej · esc anuluj | the settings popup (daneel settings) |
| FOOT_DELIVER | space or ↑↓ deliver · ⏎ add, off for now · joins off until the doctor passes · esc cancel | space lub ↑↓ deliver · ⏎ dodaj, wyłączony na razie · dołącza wyłączony, dopóki diagnostyka nie przejdzie · esc anuluj | the settings popup (daneel settings) |
| FOOT_DOCTOR_AGAIN | A apply · D doctor again · joins off until the doctor passes · esc cancel | A zastosuj · D diagnostyka ponownie · dołącza wyłączony, dopóki diagnostyka nie przejdzie · esc anuluj | the settings popup (daneel settings) |
| FOOT_TAKE_IT | ⏎ take it  tab another  ⌫ none  esc keep | ⏎ weź  tab inna  ⌫ brak  esc zachowaj | the settings popup (daneel settings) |
| FOOT_ANY_KEY | any key is taken, esc and ⏎ too · ctrl-c cancels | przechwytywany jest każdy klawisz, też esc i ⏎ · ctrl-c anuluje | the settings popup (daneel settings) |
| FOOT_KEYS_RELOAD | K keys check  e export  P import · R reload · A apply · U revert all · Z default · esc close | K sprawdź klawisze  e eksportuj  P importuj · R przeładuj · A zastosuj · U cofnij wszystko · Z domyślne · esc zamknij | the settings popup (daneel settings) |
| FOOT_KEYS | K keys check  e export  P import · A apply · U revert all · u revert · Z default · esc close | K sprawdź klawisze  e eksportuj  P importuj · A zastosuj · U cofnij wszystko · u cofnij · Z domyślne · esc zamknij | the settings popup (daneel settings) |
| FOOT_COLOUR | type a colour, #rrggbb · ⏎ take it · esc cancels | wpisz kolor, #rrggbb · ⏎ weź · esc anuluje | the settings popup (daneel settings) |
| FOOT_THEME | A apply · u revert · Z default · y copy as Nix · I explain | A zastosuj · u cofnij · Z domyślne · y kopiuj jako Nix · I wyjaśnij | the settings popup (daneel settings) |
| FOOT_HOSTS | A apply · u revert field · + add host · D doctor · E override locally · esc back · close | A zastosuj · u cofnij pole · + dodaj komputer · D diagnostyka · E nadpisz lokalnie · esc wstecz · zamknij | the settings popup (daneel settings) |
| FOOT_HOSTS_RELOAD | R reload · A apply · u revert field · + add host · D doctor · E override locally · esc back · close | R przeładuj · A zastosuj · u cofnij pole · + dodaj komputer · D diagnostyka · E nadpisz lokalnie · esc wstecz · zamknij | the settings popup (daneel settings) |
| FOOT_FIELDS_RELOAD | R reload the service now · A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · esc close | R przeładuj usługę teraz · A zastosuj · U cofnij wszystko · u cofnij pole · Z domyślne · E nadpisz lokalnie · y kopiuj jako Nix · esc zamknij | the settings popup (daneel settings) |
| FOOT_FIELDS | A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · I explain · esc close | A zastosuj · U cofnij wszystko · u cofnij pole · Z domyślne · E nadpisz lokalnie · y kopiuj jako Nix · I wyjaśnij · esc zamknij | the settings popup (daneel settings) |
| SEARCH_LABEL | search: {0} | szukaj: {0} | the settings popup (daneel settings) |
| BROKEN_TITLE | daneel settings · the configuration does not load | ustawienia daneel · konfiguracja się nie wczytuje | the settings popup (daneel settings) |
| BROKEN_NOTE | … (daneel config validate shows all of it) | … (daneel config validate pokazuje to wszystko) | the settings popup (daneel settings) |
| BROKEN_FOOT | fix the file, then R reads it again · esc close | napraw plik, potem R przeczyta go ponownie · esc zamknij | the settings popup (daneel settings) |
| HIDDEN_SETS_AFTER | {0} sets it after config.toml: change it there, or E overrides it here | {0} ustawia to po config.toml: zmień to tam albo E nadpisze to tutaj | the settings popup (daneel settings) |
| HOST_IN_MANY_FILES | {0} is set in more than one file: remove it in each with daneel config unset | {0} jest ustawiony w więcej niż jednym pliku: usuń go w każdym przez daneel config unset | the settings popup (daneel settings) |
| HOST_IN_CONFIG_D | {0} is set in config.d: change it there with daneel config set | {0} jest ustawiony w config.d: zmień to tam przez daneel config set | the settings popup (daneel settings) |
| OWN_MACHINE | {0} is this machine: on, ssh and deliver are built in; only the alias changes | {0} to ten komputer: włączony, ssh i deliver są wbudowane; zmienia się tylko alias | the settings popup (daneel settings) |
| MARKED_REMOVAL | {0} is marked for removal: u reverts it | {0} jest oznaczony do usunięcia: u to cofa | the settings popup (daneel settings) |
| NOT_A_KEY | {0} is not a key: the hosts table changes it | {0} nie jest kluczem: zmienia go tabela komputerów | the settings popup (daneel settings) |
| READ_ONLY_HERE_WHY | {0} is read-only here: {1} | {0} jest tutaj tylko do odczytu: {1} | the settings popup (daneel settings) |
| CAPTURE_REFUSED | {0}: tried {1} · {2} {3} · refused, {4} kept | {0}: spróbowano {1} · {2} {3} · odrzucono, {4} zostaje | the settings popup (daneel settings) |
| ALSO_KEY_OF | {0} is also the key of {1} | {0} jest też klawiszem {1} | the settings popup (daneel settings) |
| NOT_WRITTEN_APPLY | {0} is not written yet: A apply, then D | {0} nie jest jeszcze zapisany: A zastosuj, potem D | the settings popup (daneel settings) |
| DOCTOR_RUNNING | a doctor is running: esc drops it | diagnostyka działa: esc ją przerywa | the settings popup (daneel settings) |
| DOCTOR_OF | doctor of {0}… | diagnostyka {0}… | the settings popup (daneel settings) |
| EVERY_CHANGE_REVERTED | every change reverted | wszystkie zmiany cofnięte | the settings popup (daneel settings) |
| DEFAULT_ALREADY | {0} is the default already | {0} jest już domyślne | the settings popup (daneel settings) |
| NOT_SET_IN | {0} is not set in {1}; {2} sets it | {0} nie jest ustawiony w {1}; {2} to ustawia | the settings popup (daneel settings) |
| NO_VALUE_TO_COPY | {0} has no value to copy: {1} | {0} nie ma wartości do skopiowania: {1} | the settings popup (daneel settings) |
| TYPES_ONE | ⏎ types one | ⏎ wpisuje jeden | the settings popup (daneel settings) |
| SET_NOWHERE_DEFAULT | {0}: set nowhere, the default | {0}: nieustawione nigdzie, wartość domyślna | the settings popup (daneel settings) |
| OVER |  over  |  nad  | the settings popup (daneel settings) |
| NOTHING_TO_APPLY | nothing to apply | nic do zastosowania | the settings popup (daneel settings) |
| HOST_NEEDS_NAME | a host needs a name | komputer potrzebuje nazwy | the settings popup (daneel settings) |
| NAME_STARTS_LT | a name cannot start with < | nazwa nie może zaczynać się od < | the settings popup (daneel settings) |
| NAME_32_CHARS | a name has at most 32 characters | nazwa ma co najwyżej 32 znaki | the settings popup (daneel settings) |
| NAME_RULE | a name is lower-case letters, digits and -, starting with a letter or a digit | nazwa to małe litery, cyfry i -, zaczynająca się literą lub cyfrą | the settings popup (daneel settings) |
| HOST_ALREADY | {0} is a host already | {0} jest już komputerem | the settings popup (daneel settings) |
| HM_WRITES | Home Manager writes {0}: add the host there, programs.daneel.settings.hosts.NAME.ssh = "ALIAS"; | Home Manager zapisuje {0}: dodaj tam komputer, programs.daneel.settings.hosts.NAME.ssh = "ALIAS"; | the settings popup (daneel settings) |
| HOSTS_GO_INTO | hosts go into {0}, and that is not Daneel's to write here: add the host by hand | komputery trafiają do {0}, a tego Daneel tu nie zapisuje: dodaj komputer ręcznie | the settings popup (daneel settings) |
| ADDING_CANCELLED | adding {0} cancelled | dodawanie {0} anulowane | the settings popup (daneel settings) |
| SSH_NEEDS_NAME | ssh needs a name: an alias of ~/.ssh/config or user@host | ssh potrzebuje nazwy: alias z ~/.ssh/config lub user@host | the settings popup (daneel settings) |
| NOT_WRITTEN_DROPPED | {0} was not written: its pending changes are dropped | {0} nie został zapisany: jego oczekujące zmiany są odrzucane | the settings popup (daneel settings) |
| MARKED_REMOVAL_ALREADY | {0} is marked for removal already: u reverts it | {0} jest już oznaczony do usunięcia: u to cofa | the settings popup (daneel settings) |
| REMOVE_SELF | {0} is this machine: removes its table hosts.{0} from {1} (its alias and the rest it sets there); the machine stays{2} | {0} to ten komputer: usuwa swoją tabelę hosts.{0} z {1} (jego alias i reszta, którą tam ustawia); komputer zostaje{2} | the settings popup (daneel settings) |
| LOSE_HOST_SHARED |  here, and other machines that share that file lose this host |  tutaj, a inne komputery współdzielące ten plik tracą ten komputer | the settings popup (daneel settings) |
| KEYS_WRITTEN_TO | keys written to {0}{1} | klawisze zapisane do {0}{1} | the settings popup (daneel settings) |
| PENDING_NOT_IN |  (pending changes are not in it: A applies them) |  (oczekujące zmiany nie są w nim: A je stosuje) | the settings popup (daneel settings) |
| APPLIED_SHOWN | applied {0}: shown the next time a popup opens | zastosowano {0}: pokaże się przy następnym otwarciu okna | the settings popup (daneel settings) |
| APPLIED_RELOAD | applied {0} · R reloads the service now (about 2 s) | zastosowano {0} · R przeładowuje usługę teraz (ok. 2 s) | the settings popup (daneel settings) |
| APPLIED | applied | zastosowano | the settings popup (daneel settings) |
| WAITING_FOR_DOCTOR | waiting for the doctor of {0} to close its connection… | oczekiwanie na diagnostykę {0}, aby zamknęła połączenie… | the settings popup (daneel settings) |
| SERVICE_READS_AFTER | the service reads it after the reload that runs | usługa przeczyta to po trwającym przeładowaniu | the settings popup (daneel settings) |
| RELOADING | reloading the service… (about 2 s) | przeładowywanie usługi… (ok. 2 s) | the settings popup (daneel settings) |
| SERVICE_READ_AGAIN | the service read the configuration again | usługa ponownie przeczytała konfigurację | the settings popup (daneel settings) |
| WAITING_FOR_SERVICE | waiting for the service to read the configuration · esc leaves without it | oczekiwanie, aż usługa przeczyta konfigurację · esc wychodzi bez tego | the settings popup (daneel settings) |
| LEFT_BEFORE_RELOAD | left before the service was reloaded: daneel client reload if it keeps its old settings | zamknięto przed przeładowaniem usługi: daneel client reload, jeśli zachowa stare ustawienia | the settings popup (daneel settings) |
| DANEEL_NOT_FOUND | this daneel cannot be found; run daneel client reload | nie znaleziono tego daneel; uruchom daneel client reload | the settings popup (daneel settings) |
| IT_FAILED | it failed | nie powiodło się | the settings popup (daneel settings) |
| NO_ANSWER_IN | no answer in {0} s | brak odpowiedzi po {0} s | the settings popup (daneel settings) |
| DOCTOR_OK | {0} ok | {0} ok | the settings popup (daneel settings) |
| HOSTS | {0} host / {0} hosts | {0} komputer / {0} komputery / {0} komputerów | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| SEARCH_ACT | {0} match · ⏎ or ↓ to act on them / {0} matches · ⏎ or ↓ to act on them | {0} trafienie · ⏎ lub ↓, by na nich działać / {0} trafienia · ⏎ lub ↓, by na nich działać / {0} trafień · ⏎ lub ↓, by na nich działać | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| SEARCH_END | {0} match · esc ends the search here / {0} matches · esc ends the search here | {0} trafienie · esc kończy tu wyszukiwanie / {0} trafienia · esc kończy tu wyszukiwanie / {0} trafień · esc kończy tu wyszukiwanie | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| INCLUDED_NOT_READ | {0} included file not read / {0} included files not read | {0} dołączony plik nieodczytany / {0} dołączone pliki nieodczytane / {0} dołączonych plików nieodczytanych | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| APPLY_WAITS_WRONG | apply waits: {0} field is wrong / apply waits: {0} fields are wrong | zastosowanie czeka: {0} pole jest błędne / zastosowanie czeka: {0} pola są błędne / zastosowanie czeka: {0} pól jest błędnych | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| CAPTURE_LEFT |   {0} is left with no key /   {0} are left with no key |   {0} zostaje bez klawisza /   {0} zostają bez klawisza /   {0} zostaje bez klawisza | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| REMOVAL_DROPPED | {0} pending change of {1} dropped: the removal replaces it / {0} pending changes of {1} dropped: the removal replaces them | {0} oczekująca zmiana {1} odrzucona: usunięcie ją zastępuje / {0} oczekujące zmiany {1} odrzucone: usunięcie je zastępuje / {0} oczekujących zmian {1} odrzuconych: usunięcie je zastępuje | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| IMPORTED | imported {0} key / imported {0} keys | zaimportowano {0} klawisz / zaimportowano {0} klawisze / zaimportowano {0} klawiszy | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| OTHER_ACTION_LOSE |  · {0} other action loses a key /  · {0} other actions lose a key |  · {0} inna akcja traci klawisz /  · {0} inne akcje tracą klawisz /  · {0} innych akcji traci klawisz | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| OTHER_SETTING_LEFT |  · {0} other setting left out (config import takes those) /  · {0} other settings left out (config import takes those) |  · {0} inne ustawienie pominięte (config import je bierze) /  · {0} inne ustawienia pominięte (config import je bierze) /  · {0} innych ustawień pominiętych (config import je bierze) | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| WRONG | {0}{1} wrong / {0}{1} wrong | {0}{1} błędne / {0}{1} błędne / {0}{1} błędnych | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| HEADER_PENDING | ●{0} pending / ●{0} pending | ●{0} oczekująca / ●{0} oczekujące / ●{0} oczekujących | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| HOSTS_ABOVE | ↑ {0} host above / ↑ {0} hosts above | ↑ {0} komputer wyżej / ↑ {0} komputery wyżej / ↑ {0} komputerów wyżej | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| MORE_HOSTS | ↓ {0} more host / ↓ {0} more hosts | ↓ {0} komputer więcej / ↓ {0} komputery więcej / ↓ {0} komputerów więcej | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| N_FIELDS | {0} field / {0} fields | {0} pole / {0} pola / {0} pól | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| PENDING_NOT_APPLIED | {0} pending, not applied: esc again leaves it, A applies it / {0} pending, not applied: esc again leaves them, A applies | {0} oczekująca, niezastosowana: esc ponownie ją zostawia, A ją stosuje / {0} oczekujące, niezastosowane: esc ponownie je zostawia, A stosuje / {0} oczekujących, niezastosowanych: esc ponownie je zostawia, A stosuje | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| DOCTOR_OPTIONAL | {0} optional / {0} optional | {0} opcjonalne / {0} opcjonalne / {0} opcjonalnych | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| DOCTOR_CHECKS | {0} check / {0} checks | {0} sprawdzenie / {0} sprawdzenia / {0} sprawdzeń | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| DOCTOR_NEED | {0} needs a person / {0} need a person | {0} wymaga człowieka / {0} wymagają człowieka / {0} wymaga człowieka | the settings popup (daneel settings) (by the count: 1 / 2-4 / 5+) |
| ACTION_LIST | list the actions | wypisz akcje | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CLIENT_BACK | back to where next came from | wróć na miejsce sprzed skoku | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CLIENT_NEXT | the next pane that waits for somebody, on any host | następny czekający panel, na dowolnym komputerze | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CLIENT_RELOAD | the service reads the configuration again (a restart of the user service) | usługa ponownie wczytuje konfigurację (restart usługi użytkownika) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_DIFF | what is configured against what the running service runs | to, co skonfigurowane, wobec tego, co uruchamia działająca usługa | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_EXPLAIN | say what is configured, and where | powiedz, co jest skonfigurowane i gdzie | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_EXPORT | what the configuration sets, as TOML to carry to another machine | to, co ustawia konfiguracja, jako TOML do przeniesienia na inny komputer | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_GET | one key: its value, default, file, scope and what applies it | jeden klucz: jego wartość, wartość domyślna, plik, zakres i to, co go stosuje | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_IMPORT | every key of a file, in one checked change | każdy klucz pliku, w jednej sprawdzonej zmianie | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_LIST | every key with its value and where it comes from | każdy klucz z wartością i tym, skąd pochodzi | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_SET | set a key in local.toml | ustaw klucz w local.toml | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_UNSET | take a key out of local.toml | usuń klucz z local.toml | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_VALIDATE | check the configuration | sprawdź konfigurację | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| DOCTOR_RUN | check the configuration and every host | sprawdź konfigurację i każdy komputer | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| ERROR_LIST | list the error codes | wypisz kody błędów | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| INIT_DETECT | propose a configuration | zaproponuj konfigurację | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PALETTE_SHOW | find any action, agent pane or host by a few letters, and run it | znajdź dowolną akcję, panel agenta lub komputer po kilku literach i uruchom go | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_CLOSE | close the panel | zamknij tablicę | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_CLOSE_VIEW | close the tab that shows the pane here (a view of another machine's) | zamknij kartę pokazującą tutaj panel (widok panelu z innego komputera) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_CONTINUE | continue the pane's session here (not built yet) | kontynuuj tutaj sesję panelu (jeszcze niedostępne) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_COPY_ID | copy the pane's target id (host/server/pane) | kopiuj id celu panelu (komputer/serwer/panel) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_DOWN | the next pane | następny panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_EXPORT | export the pane | eksportuj panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_FILTER | only show what contains a text | pokaż tylko to, co zawiera tekst | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_FIRST | the first pane | pierwszy panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_FORK | fork the pane's session here (not built yet) | rozwidl tutaj sesję panelu (jeszcze niedostępne) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_HELP | show the keys | pokaż klawisze | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_HOST | the menu of the pane's host | menu komputera panelu | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_LAST | the last pane | ostatni panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_MENU | the menu of the selected pane | menu wybranego panelu | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_MISSED | the notifications that were missed, in place of the queue | nieodebrane powiadomienia zamiast kolejki | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_MOVE | move the pane to another machine (not built yet) | przenieś panel na inny komputer (jeszcze niedostępne) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_NEW | a new session on the selected row's host, in its folder | nowa sesja na komputerze z wybranego wiersza, w jego katalogu | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_NEXT_GROUP | the first pane of the next machine | pierwszy panel następnego komputera | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_OPEN | open the pane | otwórz panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PAGE_DOWN | a page down | strona w dół | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PAGE_UP | a page up | strona w górę | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PEEK | a glance at the pane, read-only, no tab | zerknij na panel, tylko do odczytu, bez karty | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PREV_GROUP | the first pane of the machine before | pierwszy panel poprzedniego komputera | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_RENAME | rename the pane's tab (this machine's) | zmień nazwę karty panelu (karty na tym komputerze) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_SEEN | a pane that is done no longer waits | skończony panel już nie czeka | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_SHOW | show every machine's panes and pick one | panele każdego komputera, do wyboru | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_SNOOZE | an ask off the queue for 15 minutes, or back on it | odłóż pytanie na 15 minut lub przywróć je | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_STATE | only show what asks, failed, is done or works | tylko: pyta, błąd, zrobione lub pracuje | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_UNDO | the last snooze, seen or rename done in the panel, for 30 s | cofnij ostatnie odłożenie, oznaczenie jako widziane lub zmianę nazwy w tablicy, w ciągu 30 s | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_UP | the pane before | poprzedni panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_VIEW | a view of the pane whose keys reach nothing there (i types into it) | widok panelu: klawisze do niego nie docierają (klawisz i: pisanie w nim) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_WAKE | wake the pane's host (not built yet) | obudź komputer panelu (jeszcze niedostępne) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SESSION_LIST | list the tmux panes of every host | wypisz panele tmux każdego komputera | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SESSION_NEW | a tmux window in a folder of a host, with an agent or a shell | okno tmux w katalogu komputera, z agentem lub shellem | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SETTINGS_SHOW | every key, where it comes from, pending changes and Apply | każdy klucz, skąd pochodzi, oczekujące zmiany i Apply | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| NOTHING_ELSE_WAITS | nothing else waits for you | nic innego na ciebie nie czeka | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOWHERE | no place to go back to · the chain starts at the next jump | nie ma dokąd wrócić · łańcuch zaczyna się od następnego skoku | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_TITLE | peek {0}  | zerknij {0}  | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| COUNTS_HEAD | needs you | potrzebuje cię | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOTHING_WAITS | nothing waits | nic nie czeka | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NONE_IS_DONE | none is done | żaden nie jest zrobiony | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NONE_ASKS | none asks | żaden nie pyta | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PANEL | Panel | Tablica | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| ONLY_ASKS | Only what asks | Tylko to, co pyta | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| BACK_ITEM | Back | Wstecz | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| MARK_ALL_DONE_SEEN | Mark all done seen | Oznacz wszystko zrobione jako widziane | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| MARK_ALL_DONE_SEEN_COUNT | Mark all done seen ({0}) | Oznacz wszystko zrobione jako widziane ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| SNOOZE_ALL_ASKS | Snooze all asks | Odłóż wszystkie pytania | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| SNOOZE_ALL_ASKS_COUNT | Snooze all asks ({0}) | Odłóż wszystkie pytania ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| UNSNOOZE_ALL_COUNT | Unsnooze all ({0}) | Przywróć wszystkie ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOTIFICATIONS | Notifications… | Powiadomienia… | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOTIFICATIONS_COUNT | Notifications… ({0}) | Powiadomienia… ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| WHAT_TO_DO_TITLE | what to do | co zrobić | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_KEYS_OPEN |  · ⏎ open · esc |  · ⏎ otwórz · esc | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_KEYS_VIEW |  · ⏎ open · v view only · esc |  · ⏎ otwórz · v tylko podgląd · esc | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_LIVE |  · live, read-only |  · na żywo, tylko do odczytu | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| SETUP_TITLE | setup | konfiguracja | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NEW_SESSION_TITLE, NEW_TITLE | new session | nowa sesja | the bar's tmux menus (daneel menu) and the words own.rs draws in them · the new session dialog (from the bar, the palette or the panel) |
| EXPORT_MENU_TITLE | export {0} · {1} as | eksport {0} · {1} jako | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| COMMAND_PALETTE_ITEM | Command palette | Paleta poleceń | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| KEYS_AND_HELP | Keys and help | Klawisze i pomoc | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| ADD_A_HOST | Add a host… | Dodaj komputer… | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| CONFIG_DOES_NOT_LOAD |  · the configuration does not load |  · konfiguracja się nie wczytuje | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| CONFIG_DOES_NOT_LOAD_TITLE | daneel · the configuration does not load | daneel · konfiguracja się nie wczytuje | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| ALIAS_PROMPT | alias of {0} (empty: the name): | alias {0} (pusty: nazwa): | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| HOST_TITLE | {0} — {1} | {0} — {1} | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| BAR_TITLE | daneel{0} · {1} host, {2} online / daneel{0} · {1} hosts, {2} online | daneel{0} · {1} komputer, {2} online / daneel{0} · {1} komputery, {2} online / daneel{0} · {1} komputerów, {2} online | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / 2-4 / 5+) |
| WORKING_PIECE |  · {0} working /  · {0} working |  · {0} pracuje /  · {0} pracują /  · {0} pracuje | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / 2-4 / 5+) |
| SNOOZED_PIECE |  · {0} snoozed /  · {0} snoozed |  · {0} odłożony /  · {0} odłożone /  · {0} odłożonych | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / 2-4 / 5+) |
| COUNTS_ASKS, BACK_ASKS | {0} asks / {0} asks | {0} pyta / {0} pytają / {0} pyta | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / 2-4 / 5+) · desktop notifications (by the count: 1 / 2-4 / 5+) |
| COUNTS_ERRORS, BACK_ERRORS | {0} error / {0} error | {0} błąd / {0} błędy / {0} błędów | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / 2-4 / 5+) · desktop notifications (by the count: 1 / 2-4 / 5+) |
| COUNTS_DONE, BACK_DONE | {0} done / {0} done | {0} zrobiony / {0} zrobione / {0} zrobionych | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / 2-4 / 5+) · desktop notifications (by the count: 1 / 2-4 / 5+) |
| ONLY_FROM_CLIENT_HERE | only from a tmux client of this machine | tylko z klienta tmux na tym komputerze | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| DANEEL_CLIENT_NOT_SET | DANEEL_CLIENT is not set: whose popup is this? | DANEEL_CLIENT nie jest ustawiony: czyje to okno? | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_CLIENT_GONE | that tmux client is gone | tego klienta tmux już nie ma | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| PANE_OF_ANOTHER_SERVER | that pane is of another tmux server | ten panel należy do innego serwera tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| AGENT_SENT_SHOW_INSTALL | its agent is sent along with every call: to show a pane it has to be installed there · install the agent on that host and set deliver = "installed" | agent jest wysyłany z każdym wywołaniem: by pokazać panel, musi być tam zainstalowany · zainstaluj agenta na tym komputerze i ustaw deliver = "installed" | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| CANNOT_TELL_WHERE_DANEEL_IS | cannot tell where daneel is | nie można ustalić, gdzie jest daneel | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_CANNOT_BE_OPENED | the tab cannot be opened | nie można otworzyć karty | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| NO_FILE_TO_PASS_THROUGH | no file to pass it through | brak pliku, przez który można to przekazać | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_DID_NOT_TAKE_IT | tmux did not take it | tmux tego nie przyjął | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_DID_NOT_ANSWER | tmux did not answer | tmux nie odpowiedział | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_CHANGED_SINCE | its tab has changed since: left as it is | jego karta zmieniła się od tamtej pory: zostaje, jak jest | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| IT_IS_NO_VIEW | it is no view | to nie widok | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_GONE | that tab is gone | tej karty już nie ma | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_IS_CLOSED | the view is closed | widok jest zamknięty | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_CLOSED_BY_HANGUP | the view is closed by a hangup: a hook of yours may have run there | widok zamknięto przez rozłączenie: mógł się tam uruchomić twój hook | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| CHANGED_SINCE_LEFT | it has changed since: left as it is | zmieniło się od tamtej pory: zostaje, jak jest | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| WINDOW_IS_AT_NUMBER | WINDOW is @ and its number | WINDOW to @ i jego numer | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_NOTHING_DONE | that tab has nothing done to mark seen | w tej karcie nie ma nic zrobionego do oznaczenia jako widziane | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_DOES_NOT_SAY_PANE | that view does not say which pane it shows | ten widok nie mówi, który panel pokazuje | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_MACHINE_NOT_ANOTHER | that view's machine is not another one of this configuration | komputer tego widoku nie jest innym komputerem z tej konfiguracji | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| WINDOW_DOES_NOT_SAY_PANE | that window does not say which pane it is | to okno nie mówi, który to panel | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| MACHINE_HAS_NO_NAME | this machine has no name in the configuration (self.name) | ten komputer nie ma nazwy w konfiguracji (self.name) | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_MACHINE_NOT_IN_CONFIG | that tab's machine is not in this configuration | komputera tej karty nie ma w tej konfiguracji | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| BAR_HAS_NO_MENUS | this bar has no Daneel menus: reload the tmux configuration | ten pasek nie ma menu Daneela: przeładuj konfigurację tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| CLIENT_GONE | that client is gone | tego klienta już nie ma | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| SERVICE_DOES_NOT_KNOW_HOST | the service does not know that host | usługa nie zna tego komputera | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_DID_NOT_OPEN_DIALOG | tmux did not open the dialog: {0} | tmux nie otworzył okna dialogowego: {0} | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| HOME_IS_NOT_SET | HOME is not set | HOME nie jest ustawiony | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| FIRST_RUN_TITLE | first run · step {0} of 5 | pierwszy raz · krok {0}/5 | first-run setup (daneel init, or the panel's first start) |
| FIRST_RUN_TITLE_ON | first run on {0} · step {1} of 5 | pierwszy raz na {0} · krok {1}/5 | first-run setup (daneel init, or the panel's first start) |
| STEP_MACHINE | this machine | ten komputer | first-run setup (daneel init, or the panel's first start) |
| STEP_HOSTS | hosts to watch | komputery | first-run setup (daneel init, or the panel's first start) |
| STEP_CHECK | check them | sprawdzenie | first-run setup (daneel init, or the panel's first start) |
| STEP_PRESET | keys preset | preset | first-run setup (daneel init, or the panel's first start) |
| STEP_WRITE | write | zapis | first-run setup (daneel init, or the panel's first start) |
| R_CHANGES_IT | r changes it | r zmienia | first-run setup (daneel init, or the panel's first start) |
| LINE_HOSTS | from ~/.ssh/config · each one on is polled every {0} s | z ~/.ssh/config · włączone są odpytywane co {0} s | first-run setup (daneel init, or the panel's first start) |
| LINE_CHECK | daneel doctor on what you ticked | daneel doctor zaznaczonych | first-run setup (daneel init, or the panel's first start) |
| LINE_WRITE | config.toml (shared) + local.toml (this machine) | config.toml (wspólny) + local.toml (komputer) | first-run setup (daneel init, or the panel's first start) |
| AS_CONFIGURED | as configured | z pliku | first-run setup (daneel init, or the panel's first start) |
| FROM_HOSTNAME | from the hostname | z nazwy hosta | first-run setup (daneel init, or the panel's first start) |
| GIVES_ONE | r gives it one | r nadaje nazwę | first-run setup (daneel init, or the panel's first start) |
| TYPED | typed | nowa | first-run setup (daneel init, or the panel's first start) |
| NAME_PROMPT | name: {0}█ | nazwa: {0}█ | first-run setup (daneel init, or the panel's first start) |
| NAME_CHARS | a name is 1 to 32 of a-z, 0-9 and -, starting with a letter or digit | nazwa: od 1 do 32 znaków a-z, 0-9 i -, na początku litera lub cyfra | first-run setup (daneel init, or the panel's first start) |
| NO_SSH_HOST | no host in ~/.ssh/config: add one later with daneel config set hosts.NAME.ssh ALIAS | brak komputerów w ~/.ssh/config: dodaj przez daneel config set hosts.NAME.ssh ALIAS | first-run setup (daneel init, or the panel's first start) |
| LEFT_OUT | left out | pomijany | first-run setup (daneel init, or the panel's first start) |
| WHY_THIS_MACHINE_BY_NAME | this machine, by name | ten komputer (nazwa) | first-run setup (daneel init, or the panel's first start) |
| WHY_GIT | not a host name here | tu to nie komputer | first-run setup (daneel init, or the panel's first start) |
| NOT_READ_FILES | {0} included, not read | nie wczytano: {0} | first-run setup (daneel init, or the panel's first start) |
| ADD_ITS | add its hosts by hand | dodaj komputery ręcznie | first-run setup (daneel init, or the panel's first start) |
| ADD_THEIR | add their hosts by hand | dodaj komputery ręcznie | first-run setup (daneel init, or the panel's first start) |
| NOTHING_TICKED | nothing ticked: only this machine is watched | nic nie zaznaczono: tylko ten komputer | first-run setup (daneel init, or the panel's first start) |
| CHECK_OK | {0} agent {1} · tmux {2} | {0} agent {1} · tmux {2} | first-run setup (daneel init, or the panel's first start) |
| AFTER_A_FAILURE | C checks again · ⏎ goes on: a host that failed stays on and shows ⚠ in the bar | C sprawdź znów · ⏎ dalej: komputer z błędem zostaje włączony, z ⚠ na pasku | first-run setup (daneel init, or the panel's first start) |
| WOULD_BECOME | {0} would become: | {0} po zmianie: | first-run setup (daneel init, or the panel's first start) |
| ADD_THERE | {0}: what to add there instead | {0}: co dodać tam zamiast tego | first-run setup (daneel init, or the panel's first start) |
| NIX_ADD | add to programs.daneel.settings, then home-manager switch: | do programs.daneel.settings, potem home-manager switch: | first-run setup (daneel init, or the panel's first start) |
| KEYS_1 | ⏎ next step  r changes the name  esc leave · nothing is written | ⏎ dalej  r zmień nazwę  esc wyjdź · bez zapisu | first-run setup (daneel init, or the panel's first start) |
| KEYS_2 | space tick  ↑↓ move  ⏎ next step  ← back  esc leave · nothing is written | space zaznacz  ↑↓ ruch  ⏎ dalej  ← wróć  esc wyjdź · bez zapisu | first-run setup (daneel init, or the panel's first start) |
| KEYS_3 | C checks again  ⏎ next step  ← back  esc leave · nothing is written | C sprawdź znów  ⏎ dalej  ← wróć  esc wyjdź · bez zapisu | first-run setup (daneel init, or the panel's first start) |
| KEYS_4 | ↑↓ pick  ⏎ next step  ← back  esc leave · nothing is written | ↑↓ wybór  ⏎ dalej  ← wróć  esc wyjdź · bez zapisu | first-run setup (daneel init, or the panel's first start) |
| KEYS_5 | ⏎ write it  ← back  esc leave · nothing is written | ⏎ zapisz  ← wróć  esc wyjdź · bez zapisu | first-run setup (daneel init, or the panel's first start) |
| CHECKING | checking… (esc leaves; nothing is written) | sprawdzam… (esc: wyjście, bez zapisu) | first-run setup (daneel init, or the panel's first start) |
| HM_CLOSES | ⏎ closes: the hosts go where the lines above say | ⏎ zamknij: komputery idą według wierszy wyżej | first-run setup (daneel init, or the panel's first start) |
| HM_WRITES_LOCAL | ⏎ writes local.toml and closes: the hosts go where the lines above say | ⏎ zapisz local.toml i zamknij: komputery idą według wierszy wyżej | first-run setup (daneel init, or the panel's first start) |
| STILL_OFF |  · still off where another file says so: {0} |  · wyłączone przez inny plik: {0} | first-run setup (daneel init, or the panel's first start) |
| NOT_READ | {0} included file not read / {0} included files not read | {0} plik nieodczytany / {0} pliki nieodczytane / {0} plików nieodczytanych | first-run setup (daneel init, or the panel's first start) (by the count: 1 / 2-4 / 5+) |
| WRITTEN | configuration written · {0} host on · {1} / configuration written · {0} hosts on · {1} | konfiguracja zapisana · {0} komputer włączony · {1} / konfiguracja zapisana · {0} komputery włączone · {1} / konfiguracja zapisana · {0} komputerów włączonych · {1} | first-run setup (daneel init, or the panel's first start) (by the count: 1 / 2-4 / 5+) |
| LABEL_FOLDER | folder | katalog | the new session dialog (from the bar, the palette or the panel) |
| LABEL_PROGRAM | program | program | the new session dialog (from the bar, the palette or the panel) |
| LABEL_THEN | then | potem | the new session dialog (from the bar, the palette or the panel) |
| NEW_HOST_AUTH | {0} needs you to fix its connection | {0}: trzeba naprawić połączenie | the new session dialog (from the bar, the palette or the panel) |
| NO_HOST_NAMED | no host "{0}" in the configuration | "{0}": komputer nieskonfigurowany | the new session dialog (from the bar, the palette or the panel) |
| NOT_NOW | not now | później | the new session dialog (from the bar, the palette or the panel) |
| TAB_COMPLETES | tab completes, on {0} | tab uzupełnia, na {0} | the new session dialog (from the bar, the palette or the panel) |
| RECENT_FIRST | recent on {0} first | ostatnie na {0} | the new session dialog (from the bar, the palette or the panel) |
| THEN_DIR | , then {0}'s {1} | , potem {1} na {0} | the new session dialog (from the bar, the palette or the panel) |
| OVER_SSH | ; read over your ssh | ; przez twoje ssh | the new session dialog (from the bar, the palette or the panel) |
| NOT_ON_PATH | not on {0}'s PATH | brak w PATH na {0} | the new session dialog (from the bar, the palette or the panel) |
| FOLDERS_NAME | the folder's name;  | nazwa katalogu;  | the new session dialog (from the bar, the palette or the panel) |
| NEW_NAME_TAKEN | "{0}" is taken on {1} | "{0}" zajęta na {1} | the new session dialog (from the bar, the palette or the panel) |
| GO_TO_IT | go to it | idź tam | the new session dialog (from the bar, the palette or the panel) |
| OPEN_AS_VIEW | open it here as a view tab | otwórz tutaj jako widok | the new session dialog (from the bar, the palette or the panel) |
| LEAVE_RUNNING | leave it running there | zostaw tam działającą | the new session dialog (from the bar, the palette or the panel) |
| WORKTREE | [ ] in a new git worktree · later: it writes to the repository | [ ] w nowym git worktree · później: zapisuje do repozytorium | the new session dialog (from the bar, the palette or the panel) |
| NO_HOST_CONFIGURED | no host is configured · daneel init --detect | brak komputerów · daneel init --detect | the new session dialog (from the bar, the palette or the panel) |
| NEW_KEYS | ⏎ create  tab next field  ↑↓ pick  ←→ host, program  esc cancel | ⏎ utwórz  tab pole  ↑↓ wybór  ←→ komputer, program  esc wyjdź | the new session dialog (from the bar, the palette or the panel) |
| ASKING | asking {0}… | odczyt z {0}… | the new session dialog (from the bar, the palette or the panel) |
| MORE_FOLDERS | more folders there than are listed | tam jest więcej katalogów | the new session dialog (from the bar, the palette or the panel) |
| CREATING_ON | creating on {0} | tworzenie na {0} | the new session dialog (from the bar, the palette or the panel) |
| CREATING_BUSY | creating on {0}… (it is not stopped by esc) | tworzenie na {0}… (esc tego nie zatrzyma) | the new session dialog (from the bar, the palette or the panel) |
| WINDOW_MADE | tmux window {0} "{1}" in {2} | okno tmux {0} "{1}" w {2} | the new session dialog (from the bar, the palette or the panel) |
| STARTED | {0} started | {0} działa | the new session dialog (from the bar, the palette or the panel) |
| CREATED_ON | {0} · created on {1} | {0} · gotowe na {1} | the new session dialog (from the bar, the palette or the panel) |
| GOING_THERE | going there… | przechodzenie… | the new session dialog (from the bar, the palette or the panel) |
| OPENING_VIEW | opening the view tab… | otwieranie widoku… | the new session dialog (from the bar, the palette or the panel) |
| NO_SERVER_ID | its tmux said no server id | jego tmux nie podał id serwera | the new session dialog (from the bar, the palette or the panel) |
| NOT_OPENED_HERE |  · not opened here: {0} |  · nie otwarto tutaj: {0} | the new session dialog (from the bar, the palette or the panel) |
| ESC_CLOSES | esc closes | esc zamyka | the new session dialog (from the bar, the palette or the panel) |
| MARKING_SEEN_ON | marking seen on {0}… | oznaczanie w {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| RENAMING_ON | renaming on {0}… | zmiana nazwy w {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNDOING_ON | undoing on {0}… | cofanie w {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| NOT_UNDONE_CHANGED | not undone: it has changed since: left as it is | nie cofnięto: zmieniło się, zostaje bez zmian | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| NOT_UNDONE_TAB_CHANGED | not undone: its tab has changed since: left as it is | nie cofnięto: karta się zmieniła, zostaje bez zmian | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| EXPORTING | exporting… | eksportowanie… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| COPYING | copying… | kopiowanie… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| BUFFER_ONLY | in a tmux buffer only, no client to copy it to ({0}) | tylko w buforze tmux, bez klienta ({0}) | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| TRYING_NOW | trying {0} now | próba z {0} teraz | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| HIDDEN_FROM_BAR | hidden from this bar | ukryte na tym pasku | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| SHOWN_IN_BAR | shown in this bar | widoczne na tym pasku | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_PANEL | daneel panel · the configuration does not load | tablica daneela · nie wczytuje konfiguracji | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_PALETTE | daneel palette · the configuration does not load | paleta daneela · konfiguracja się nie wczytuje | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_KEYS | R read it again · S settings · esc close | R wczytaj · S ustawienia · esc zamknij | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_KEYS_BARE | R read it again · esc close | R wczytaj · esc zamknij | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| MISSED | missed | nieodebrane | the panel's own words (title, search, list, headings, footer, preview) |
| MISSED_COUNT | missed · {0} | nieodebrane · {0} | the panel's own words (title, search, list, headings, footer, preview) |
| NOTHING_MISSED | nothing missed | nic nieodebranego | the panel's own words (title, search, list, headings, footer, preview) |
| GONE_AFTER | {0} · gone | {0} · nie ma | the panel's own words (title, search, list, headings, footer, preview) |
| NOW_AFTER | {0} · now {1} | {0} · już {1} | the panel's own words (title, search, list, headings, footer, preview) |
| WHY_RECONNECTING | is reconnecting | łączy się | the panel's own words (title, search, list, headings, footer, preview) |
| WHY_NEEDS_A_PERSON | needs a person | wymaga człowieka | the panel's own words (title, search, list, headings, footer, preview) |
| WHY_NOT_KNOWN_YET | is not known yet | jeszcze nieznany | the panel's own words (title, search, list, headings, footer, preview) |
| HOST_WHY_SEARCHED | {0} {1}: its last snapshot was searched. | {0} {1}: przeszukano jego ostatnią migawkę. | the panel's own words (title, search, list, headings, footer, preview) |
| ANYWHERE | anywhere | gdziekolwiek | the panel's own words (title, search, list, headings, footer, preview) |
| ON_HOST | on {0} | na {0} | the panel's own words (title, search, list, headings, footer, preview) |
| ONLY_NONE_OF_ALL | only · 0 of {0} · {1} {2} · all shows every state | tylko · 0 z {0} · {1} {2} · wszystko pokazuje każdy stan | the panel's own words (title, search, list, headings, footer, preview) |
| KEYS_WORK_ON_LIST | keys work on the list too | te klawisze też na liście | the panel's own words (title, search, list, headings, footer, preview) |
| TOO_SMALL | too small: {0}×{1} · daneel needs {2}×{3} · esc closes | za mały: {0}×{1} · daneel potrzebuje {2}×{3} · esc zamyka | the panel's own words (title, search, list, headings, footer, preview) |
| NOT_READ_HOSTS | {0} host not read / {0} hosts not read | {0} komputer milczy / {0} komputery milczą / {0} komputerów milczy | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
| NEED_YOU_COUNT | {0} needs you / {0} need you | {0} czeka / {0} czekają / {0} czeka | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
| HOSTS_ONLY |  · {0} host /  · {0} hosts |  · {0} komputer /  · {0} komputery /  · {0} komputerów | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
| HOSTS_AND_ONLINE |  · {0} host · {1} online /  · {0} hosts · {1} online |  · {0} komputer · {1} online /  · {0} komputery · {1} online /  · {1} z {0} online | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
| SEARCHED_ON | Searched host, tab, folder, program, state and title on {0} host. / Searched host, tab, folder, program, state and title on {0} hosts. | Przeszukano {0} komputer: komputer, kartę, folder, program, stan i tytuł. / Przeszukano {0} komputery: komputer, kartę, folder, program, stan i tytuł. / Przeszukano {0} komputerów: komputer, kartę, folder, program, stan i tytuł. | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
| TABS_NO_AGENT | {0} tab · no agent in it / {0} tabs · no agent in them | {0} karta · bez agenta / {0} karty · bez agenta / {0} kart · bez agenta | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
| LAST_LINES |  · last {0} lines /  · last {0} lines |  · ostatnia {0} linia /  · ostatnie {0} linie /  · ostatnich {0} linii | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
| LAST_LINES_CHOSEN |  · last {0} lines, as it was when chosen /  · last {0} lines, as it was when chosen |  · ostatnia {0} linia, taka, jaka była przy wyborze /  · ostatnie {0} linie, takie, jakie były przy wyborze /  · ostatnich {0} linii, takich, jakie były przy wyborze | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / 2-4 / 5+) |
