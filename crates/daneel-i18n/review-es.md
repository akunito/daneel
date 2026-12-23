# Daneel's interface in Spanish: the list to review

Generated from crates/daneel-i18n (`DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n`); do not edit. Write corrections beside it, by id.

Three parts: A, the questions (4), each with its choices and what the tables use meanwhile; B, what you see every day, screen by screen in the order of the screen, each text where it is drawn: read these closely; C, everything else, an annex. A line is one English and one translation: the ids that share it stand together.

## A. Questions

1. A tmux pane and Daneel's panel: README.es.md calls both "panel" (about 25 lines). Which word for Daneel's panel?
   - choices: tablero · panel (both)
   - proposal: tablero (a pane stays "panel", as the docs call it; with one word for both, "cerrar panel" could close either)
2. Two verbs that README.es.md uses for something else: unsnooze and respawn.
   - choices: reactivar / relanzar · reanudar / reiniciar (README.es.md)
   - proposal: reactivar / relanzar ("reanudar" there resumes a session on another machine and "reiniciar" is a reboot: one word may not name two things)
3. tmux's prefix table says "kill pane" where the pane menu says "Close pane", for the same pane gone.
   - choices: cerrar panel in both (kill stays for a tab: matar pestaña) · matar panel and cerrar panel, as the English has them
   - proposal: cerrar panel in both (kill stays for a tab: matar pestaña) (both ask first when something would be lost (README.es.md): one action, one word; the English of the prefix table changes too (a change of the source, not only of the translation))
4. Peek: the menus say "Vistazo" (a noun), README.es.md and docs/concepts.es.md say "ojear".
   - choices: Vistazo (the docs follow) · Ojear (the menus follow)
   - proposal: Vistazo (the docs follow) (the menus say it since the first draft; the other items are verbs (Abrir aquí, Renombrar…), so Ojear would match them: your ear decides)

### One word per thing (glossary.rs): decided for every text

A word ending in * stands for any ending of it.

| thing | en | es | what it is |
|---|---|---|---|
| PANE | pane, panes | panel* | a tmux pane |
| PANEL | panel, panels | tablero* | Daneel's panel (the command stays `daneel panel`) |
| STALE | stale | obsolet* | a host silent for a while: what is shown of it is old |
| SNOOZE | snooz* | pospon*, pospón, pospuest* | to hide what waits for some minutes |
| UNSNOOZE | unsnooz* | reactiv* | to end a snooze before its time |
| KILL | kill* | mata* | to end a tab, or a pane, and what runs in it (tmux's kill-window, kill-pane; in a pill's menu it asks first when something would be lost, as the README says) |
| CLOSE_PANE | close pane, close panes | cerrar panel* | the pane menu's Close pane (it asks first when something would be lost, as Kill does, the README says) |
| RESPAWN | respawn* | relanz* | to start a dead pane's command again |
| PEEK | peek* | vistazo* | a pane shown live in a popup, no tab (a noun on the menus) |
| VIEW_ONLY | view only | solo ver | another machine's pane in a tab that types nothing until i |
| VIEW | view, views | vista* | a tab showing another machine's pane (view only is a kind of it) |
| DOCTOR | doctor | diagnóstic* | the check of every machine (the command stays `daneel doctor`) |
| HOST | host, hosts, machine, machines, machine's | equipo* | a computer Daneel reads, this one or another (a machine and a host are one word) |

## B. What you see every day

### the bar's host chips (the status line, a chip a host)

| id | en | es | where |
|---|---|---|---|
| NOTHING_RUNNING | nothing running | nada en curso | bar chip calm text: idle, panes exist |
| NOTHING_OPEN | nothing open | nada abierto | bar chip calm text: nothing at all |
| UNSEEN | unseen | sin ver | bar chip, the counts' words: done but not yet seen |
| SINCE | since {0} | desde {0} | bar chip: since when a host is down; {0}: the time (HH:MM) |
| STALE | stale | obsoleto | bar chip: a host silent past stale.after (·) |
| STALE_SEEN | stale, seen {0}m ago | obsoleto, visto hace {0}m | bar chip: a stale host, and how long ago it was seen; {0}: minutes |
| CHIP_AUTH | auth | acceso | bar chip, after the host's name: its SSH login was refused; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_HOST_KEY | host key | clave | bar chip, after the host's name: its SSH host key is unknown or changed; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_NO_TMUX | no tmux | sin tmux | bar chip, after the host's name: no tmux server runs there; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_NO_AGENT | no agent | sin agente | bar chip, after the host's name: Daneel's agent is not installed there; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_VERSION | version | versión | bar chip, after the host's name: its agent's answer is not understood (another protocol); its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_UNREACHABLE | unreachable | inaccesible | bar chip, after the host's name: the SSH connection failed; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_TIMED_OUT | timed out | sin respuesta | bar chip, after the host's name: it did not answer in time; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |
| CHIP_NO_ANSWER | no answer | sin respuesta | bar chip, after the host's name: any other trouble; its word also ends the toasts of a host's trouble (STILL, NEEDS_PERSON) |

### the toasts (one line over the bar, for a few seconds)

| id | en | es | where |
|---|---|---|---|
| BACK_ONLINE | {0} back online | {0} vuelve a estar en línea | toast (Host, ●): a host that was down is back; {0}: the host |
| LOST_RETRYING | {0} lost · retrying | {0} perdido · reintentando | toast (Host, ◐): a host dropped and is retried; {0}: the host |
| STILL | {0} · still {1} · daneel doctor | {0} · sigue {1} · daneel doctor | toast (Failure, ⚠): a host still has the same trouble; {0}: the host, {1}: the trouble's word (a text) |
| NEEDS_PERSON | {0} · {1} · daneel doctor | {0} · {1} · daneel doctor | toast (Failure, ⚠): a host needs a person; {0}: the host, {1}: the trouble's word (a text) |
| PREFIX_A_GOES | {0} {1} {2} {3} · prefix a goes there | {0} {1} {2} {3} · prefix a va allí | toast (Host, !): an agent's news; {0}: the host label, {1}: window index, {2}: window name, {3}: its state's words (error or asks) |
| NO_ASK_SNOOZE | it does not ask now: only an ask can be snoozed | ahora no pregunta nada: solo se puede posponer una pregunta | toast (Failure, ✗) on the hosts line: a snooze was asked for something that does not ask |
| TMUX_DOES_NOT_ANSWER | tmux does not answer | tmux no responde | toast, panel line |
| NO_TMUX_SERVER_HERE | there is no tmux server on this machine | en este equipo no hay ningún servidor tmux | toast |
| WINDOW_GONE | that window is gone | esa ventana ya no existe | toast, panel line |
| TOO_SMALL_FOR_PEEK | too small for a peek: 40×10 at least | demasiado pequeño para un vistazo: 40×10 como mínimo | toast |
| PLACE_GONE | that place is gone | ese lugar ya no existe | a toast: where `back` would go is gone (its switch-client failed) |
| TMUX_DID_NOT_OPEN_MENU | tmux did not open the menu: {0} | tmux no abrió el menú: {0} | toast; {0}: tmux's or the system's reason |

### desktop notifications

| id | en | es | where |
|---|---|---|---|
| NEED_YOU | {0} need you / {0} need you | {0} te necesita / {0} te necesitan | a group's title; {0}: how many items need you (by the count: 1 / other) |
| ITEM_WHERE | {0} · tab {1}{2}{3} {4} | {0} · pestaña {1}{2}{3} {4} | one item's line: where it is; {0}: the host, {1}: the tab, {2}: the tab's name, {3}: the pane, {4}: what it says (asks, error, done) |
| OPEN | Open | Abrir | a button of one item, and its body |
| GO_TO_NEXT | Go to the next | Ir al siguiente | a button: the body of a group, the next item that needs you |
| OPEN_PANEL | Open the panel | Abrir el tablero | a button of a group |
| SNOOZE_BUTTON, SNOOZE | Snooze {0} m | Posponer {0} min | a button of one item that asks; {0}: minutes · the row menu (panel: . or a right click on a row): {0}: minutes |
| IS_BACK | {0} is back | {0} ha vuelto | a host that comes back after it was stale: its one line; {0}: the host |
| HOSTS_BACK | {0} host is back / {0} hosts are back | {0} equipo ha vuelto / {0} equipos han vuelto | a group's title when only hosts came back (two or more); {0}: how many (by the count: 1 / other) |

### the pane menu (a right click on a pane's title row) and its question

| id | en | es | where |
|---|---|---|---|
| PANE_TITLE | pane {0} | panel {0} | the pane menu's title, before " · program · folder"; {0}: the pane's index |
| PANE_CLICKS_GO_TO_APP | Clicks go to the app | Clics a la app | pane menu item; a tick follows it when on |
| APP_TAKES_NO_CLICKS | The app takes no clicks | La app no admite clics | pane menu, dim: the program does not ask for the mouse |
| PEEK | Peek | Vistazo | the item that shows the pane live in a popup, read-only (a noun) · the row menu (panel: . or a right click on a row) |
| WHY_ON_SCREEN | on the screen | en pantalla | pane menu, after "Peek · " (dim): why it cannot be done |
| PANE_SWAP_WITH | Swap with… | Intercambiar | pane menu item: the next choice is the pane to swap with |
| WHY_VIEW | a view | vista | pane menu, after a dim item and " · ": the tab shows another machine's pane |
| WHY_ONE_PANE | one pane | un panel | pane menu, after a dim item and " · ": the window has one pane |
| PANE_SPLIT | Split ▸ | Dividir ▸ | pane menu item that opens the submenu |
| BREAK_OUT_TO_TAB | Break out to a tab | Separar a una pestaña | pane menu item: this pane goes to a tab of its own |
| BREAK_OUT | Break out | Separar | pane menu, dim, before " · why" |
| CLOSE_PANE | Close pane | Cerrar panel | pane menu item (asks first when something would be lost) |
| SPLIT_TITLE | split pane {0} | panel {0} en 2 | the Split submenu's title; {0}: the pane's index |
| SPLIT_RIGHT | Right | Derecha | Split submenu: where the new pane goes |
| SPLIT_BELOW | Below | Abajo | Split submenu: where the new pane goes |
| SPLIT_LEFT | Left | Izquierda | Split submenu: where the new pane goes |
| SPLIT_ABOVE | Above | Arriba | Split submenu: where the new pane goes |
| CLOSE_PANE_Q | close pane {0}? | ¿cerrar panel {0}? | the question's title before a pane is closed; {0}: the pane's index |
| PANE_CLOSE | Close | Cerrar | the question's item that closes |
| KEEP_IT | Keep it | Dejarlo | the question's item that does nothing |

### the panel: its title and filter (top line)

| id | en | es | where |
|---|---|---|---|
| YOU_ARE_ON | you are on  | en  | the title, before this machine's name |
| NOTHING_NEEDS_YOU_TITLE, NOTHING_NEEDS_YOU | nothing needs you | nada te necesita | the title when nothing waits · command palette |
| ASKING_TITLE | asking… | preguntando… | the title while the service has not said what waits |
| WHAT_WAITS_NOT_KNOWN | what waits is not known | no se sabe qué espera | the title while it is not known what waits |
| NOT_KNOWN | not known | desconocido | the title of a narrow panel while it is not known what waits |
| ASKING_THE_HOSTS | asking the hosts… | leyendo equipos… | the title when nothing is read because no host has answered yet |
| FILTER_PLACEHOLDER | filter by host, project or state | por equipo, proyecto o estado | the filter field's placeholder |
| FILTER_COUNT, COUNT | {0} of {1} | {0} de {1} | the filter's count at the end of its field; {0}: shown, {1}: all · command palette |
| ALL_CHIP |  all  |  todo  | the "all states" chip after the filter field |

### the panel: the list (headings and rows)

| id | en | es | where |
|---|---|---|---|
| NEED_YOU_HEADING | NEED YOU | TE NECESITAN | the heading of the queue's waiting rows |
| ORDER_ALL |  · asks, errors, done · oldest first in each · snoozed last |  · pregunta, errores, hecho · el más antiguo primero en cada · pospuesto al final | after the queue's heading, widest: the order, with the state names and where the snoozed ones go |
| ORDER_MID |  · asks, errors, done · oldest first |  · pregunta, errores, hecho · antiguos primero | after the queue's heading, middle width |
| ORDER_SHORT |  · oldest first |  · por edad | after the queue's heading, shortest |
| HERE_HEADING, HERE | here | aquí | a healthy host's heading, when it is this machine · row menu (panel: . or right click on a row) |
| AGO_AFTER | {0} ago | hace {0} | a healthy host's heading; {0}: how long ago (age units) |
| NO_TMUX_SERVER | no tmux server | tmux apagado | a healthy host's heading without a tmux server |
| NOT_KNOWN_YET_HEADING | … not known yet | … sin datos aún | a host that has not answered yet, in its heading |
| RECONNECTING_MM_SS | reconnecting {0}:{1} | reconectando {0}:{1} | a host tried again, in its heading; {0}: minutes, {1}: seconds (padded) |
| RECONNECTING_SINCE | reconnecting since {0} | reconectando desde {0} | a host that never answered, in its heading; {0}: the time it went down (HH:MM) |
| OFF_SEEN_AGO | off, seen {0} ago | apagado, hace {0} | a failed host's heading, once it is off; {0}: how long ago (age units) |
| HIDDEN | hidden · | oculto · | a hidden host's heading, after its name |
| SHELL | shell | shell | a pane whose command is a shell, its row's words |
| AGE_NOW, NOW | now | ahora | a row's age when its last output is under a minute · the settings popup (daneel settings) |
| STALE_SEEN_AGO | stale, seen {0} ago | obsoleto, hace {0} | a row of a host that has not answered; {0}: how long ago (age units) |
| STALE_APPEND |  · stale |  · obsoleto | appended to a stale host's row where the right edge did not say it |
| SNOOZED_LEFT | {0}{1} · snoozed {2} m, back at {3}:{4} · {5} | {0}{1} · pospuesto {2} min, vuelve a las {3}:{4} · {5} | a snoozed row; {0}: the state's word, {1}: its why, {2}: minutes left, {3}: the hour, {4}: the minute, {5}: the title |
| SNOOZED_BACK | snoozed · back {0}:{1} | pospuesto · {0}:{1} | a snoozed row under 80 columns; {0}: the hour, {1}: the minute (both padded) |

### the panel: when the list is empty

| id | en | es | where |
|---|---|---|---|
| NO_MACHINES | no machines | sin equipos | the list when no host is configured |
| NO_HOST_ANSWERS_BANNER | No host answers right now. The rows below are last snapshots. | Ningún equipo responde ahora. Las filas de abajo son las últimas capturas. | the banner when no host answers |
| NOTHING_NEEDS_NO_AGENT | Nothing needs you, and no agent is running. | Nada te necesita y no hay ningún agente en marcha. | the banner when nothing needs you and no agent runs |
| NO_OTHER_HOST_WATCHED | No other host is watched yet: the bar's menu adds one. | Aún no se vigila ningún otro equipo: el menú de la barra añade uno. | the banner when this is the only machine watched |
| OWN_HERE | {0} is here: its own agents still count. | {0} es este equipo: sus propios agentes siguen contando. | the banner when this machine is one of the hosts; {0}: its name as shown |
| NO_HOST_ANSWERED | no host has answered yet | aún no ha respondido ningún equipo | where nothing waits only because no host has answered since the service started (palette, panel, menus) |
| NO_HOST_ANSWERS | no host answers | ningún equipo responde | where nothing waits and every host has answered with an error (palette, panel, menus) |
| NO_SESSION_MATCHES | No session matches "{0}". | Ninguna sesión coincide con "{0}". | the filter matched nothing; {0}: the filter text |
| NO_HOST_ANSWERED_YET | No host has answered yet. | Ningún equipo ha respondido todavía. | the filter matched nothing and no host has answered |
| ESC_CLEARS_FILTER | esc clears the filter · {0} edits it | esc borra el filtro · {0} lo edita | the filter matched nothing, how to get out; {0}: the edit key (⌫ while typing, else the filter key) |
| NOTHING_ASKS | nothing asks | nada pregunta | a state-only list that is empty: the asks' word |
| NO_ERROR | no error | ningún error | a state-only list that is empty: the errors' word |
| NOTHING_DONE | nothing done | nada hecho | a state-only list that is empty: the done word |
| NOTHING_WORKING | nothing working | nada en curso | a state-only list that is empty: the working word |

### the panel: the preview (right side)

| id | en | es | where |
|---|---|---|---|
| PREVIEW | preview | vista previa | the preview header when there is no pane to show |
| PREVIEW_HOST | preview · {0}  | vista previa · {0}  | the preview header; {0}: the host |
| LOOKING | looking… | consultando… | the preview of another machine's pane, while it is fetched |
| NOT_SHOWN | not shown: {0} | no se muestra: {0} | the preview's error; {0}: why (a row menu's text) |
| LAST_OUTPUT_NOW | last output now | salida: ahora | the detail line, when the last output is under a minute |
| LAST_OUTPUT_AGO | last output {0} ago | última salida hace {0} | the detail line; {0}: how long ago (age units) |

### the panel: the footer (bottom line)

| id | en | es | where |
|---|---|---|---|
| KEYS_LABEL | keys | ayuda | the footer's keys hint label |
| OPEN_LABEL | open | abrir | the footer's open hint label |
| SEEN_LABEL | seen | visto | the footer's seen hint label |
| SNOOZE_LABEL | snooze | posponer | the footer's snooze hint label |
| FILTER_LABEL | filter | filtro | the footer's filter hint label |
| STATE_LABEL | state | estado | the footer's state hint label |
| HOSTS_LABEL, KIND_HOSTS, SEC_HOSTS_W | hosts | equipos | the footer's hosts hint label, its last: dropped whole where a translation leaves no room for it (the Spanish footer is 10 columns longer than the English, the Polish 13; its words cut that much would be words no more) · command palette · the settings popup (daneel settings) |
| MENU_LABEL | menu | menú | the narrow footer's menu hint label |
| CLOSE_LABEL, CLOSE | close | cerrar | the footer's close hint label · command palette |
| NEW_SESSION_HINT | new session on a host… | sesión en un equipo… | a calm panel's footer, after the new-session key |
| PREVIEW_HIDDEN | preview hidden | sin previa | the footer's note that the preview is not drawn at this width |
| MISSED_FOOTER | missed {0} | perdidos {0} | the footer's missed hint; {0}: how many |
| NO_SERVICE_UNIT | no service: systemctl --user start daneel | sin servicio: systemctl --user start daneel | panel footer (45 columns, whole) and settings: no service, with the user unit's command |
| NO_SERVICE_RUN | no service is running: daneel client run | ningún servicio en marcha: daneel client run | panel footer (45 columns, whole) and settings: no service, with the command that runs one |

### the panel: what it says after a key (the footer line)

| id | en | es | where |
|---|---|---|---|
| SNOOZED_FOR | snoozed for {0} minutes: off the queue, still shown | pospuesto {0} min: fuera de la cola, a la vista | the footer line after Snooze; {0}: minutes; English says "minutes" for one as well |
| BACK_IN_QUEUE | back in the queue | de vuelta en la cola | the footer line after Unsnooze: the pane waits again |
| SEEN_NO_LONGER_WAITS | seen: it no longer waits | visto: ya no espera | the footer line after Mark seen |
| NOT_DONE_ANY_MORE | it is not done any more | ya no está hecho | marking seen changed nothing: the pane had left done meanwhile |
| RENAMED | renamed | renombrado | the footer line after a tab's rename |
| UNDONE_BACK_IN_QUEUE | undone: back in the queue | deshecho: en la cola | the footer line after u undid a snooze |
| SNOOZED_AGAIN | snoozed again, {0} min | pospuesto: {0} min | the footer line after u undid an Unsnooze; {0}: minutes |
| UNDONE_DONE_AGAIN | undone: done again | deshecho: ya hecho | the footer line after u undid a Mark seen |
| UNDONE_NAMED | undone: {0} again | deshecho: {0} | the footer line after u undid a rename; {0}: the tab's name before the rename |
| UNDONE_TMUX_NAMES | undone: tmux names it again | deshecho: nombre de tmux | a rename undone: the tab has no name of its own again, tmux's |
| NOTHING_TO_UNDO | nothing to undo: a snooze, seen or rename is, for 30 s | nada que deshacer (posponer, visto o renombrar: 30 s) | u with nothing to undo: what can be undone, and for how long |
| COPIED_ID, COPIED | copied: {0} | copiado: {0} | the footer line after Copy target id; {0}: the target id copied · the settings popup (daneel settings) |
| COPIED_MARKDOWN | copied as Markdown ({0}) | Markdown copiado ({0}) | the footer line after Copy as Markdown; {0}: what was copied (lines, size) |
| NOTHING_SELECTED | nothing is selected | no hay nada seleccionado | said at the bottom when a key needs a row and none is selected |
| PANE_GONE, OWN_PANE_GONE | that pane is gone | ese panel ya no existe | said at the bottom when the selected pane has closed meanwhile · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| SLID | what was selected left the list: press again for this one | lo elegido ha salido de la lista: vuelve a pulsar para este | a brief message: the selected row moved between the key and what it does, so nothing was done |

### the row menu (panel: . or a right click on a row)

| id | en | es | where |
|---|---|---|---|
| OFF, LEGEND_OFF | off | apagado | the Host submenu's and the row menu's title: its state (the host does not answer) · help (panel: ?) |
| RECONNECTING, LEGEND_RECONNECTING | reconnecting | reconectando | the Host submenu's and the row menu's title, after the host or pane: its state · help (panel: ?) |
| PERSON_MUST_FIX | a person must fix it | necesita que intervengas | the Host submenu's and the row menu's title: its state (a login or key needs you) |
| SNOOZED, LEGEND_SNOOZED | snoozed | pospuesto | the row menu's title, after the pane: it is snoozed · help (panel: ?) |
| OPEN_HERE | Open here | Abrir aquí | item: goes to the pane, in this terminal |
| VIEW_ONLY | View only | Solo ver | item: shows another machine's pane in a tab, read-only |
| MOVE_TO | Move to ▸ | Mover a ▸ | item, dim beside "not built yet": would move the session to another machine |
| FORK_HERE | Fork here… | Bifurcar aquí… | item, dim beside "not built yet": would start a copy of the agent's conversation on this machine |
| CONTINUE_HERE | Continue here | Continuar aquí | item, dim beside "not built yet": the agent's conversation would go on on this machine |
| RENAME | Rename… | Renombrar… | item: renames the pane's tab |
| MARK_SEEN | Mark seen | Marcar visto | item: a done pane leaves the queue |
| UNSNOOZE | Unsnooze | Reactivar | item: a snoozed pane is back in the queue |
| EXPORT_AS | Export as ▸ | Exportar como ▸ | item: opens the submenu of export formats |
| COPY_TARGET_ID | Copy target id | Copiar id de destino | item: copies the pane's id (HOST/PID-START/PANE) |
| HOST | Host {0} ▸ | Equipo {0} ▸ | item: opens the Host submenu of the row's machine; {0}: the host as shown |
| WAKE | Wake {0} | Despertar {0} | item: wakes the row's machine (Wake-on-LAN); {0}: the host as shown |
| CLOSE_VIEW | Close view | Cerrar vista | item: ends the view of that pane open on this machine |
| ITEM_WHY | {0}: {1} | {0}: {1} | "label: why", when an item cannot be done (both are texts of this table); one text, so that a language can order them its way |
| NOT_BUILT, NOT_BUILT_YET | not built yet | aún no disponible | beside an item that does nothing yet, dim · help (panel: ?) |
| NOT_DONE | it is not done | no ha terminado | why Mark seen is dim: the agent has not finished |
| DOES_NOT_ASK | it does not ask | no pregunta nada | why Snooze is dim: the agent asks nothing |
| NOT_OPEN_HERE, OWN_NOT_OPEN_HERE | not open here | no está abierto aquí | why Close view is dim: no view of that pane is open on this machine · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| NO_SERVER, NO_TMUX_SERVER_THERE | no tmux server answers there | allí no responde ningún servidor tmux | why an item is dim: the host answers but has no tmux server · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| DO_IT | do it | ejecutar | the footer while the menu is open: ⏎ … |
| CHOOSE, CHOOSE_HINT | choose | elegir | the footer while the menu is open: ↑↓ … · the panel's own words (title, search, list, headings, footer, preview) |
| BACK_TO_LIST | back to the list | a la lista | the footer while the menu is open: esc … |

### the commonest errors (settings, the panel's footer line, a peek)

| id | en | es | where |
|---|---|---|---|
| REFUSED_LOGIN | {0} refused your login: not asked again in this panel | {0} rechazó tu inicio de sesión: no se vuelve a preguntar en este tablero | panel, a peek; {0}: the host |
| NOT_IN_CONFIG, MACHINE_NOT_IN_CONFIG | that machine is not in this configuration | ese equipo no está en esta configuración | panel: a row's machine left the configuration · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| HOST_AUTH | the host refused the SSH login | el equipo rechazó el inicio de sesión SSH | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| HOST_UNREACHABLE | the SSH connection failed | falló la conexión SSH | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| HOST_TIMEOUT | the host did not answer in time | el equipo no respondió a tiempo | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| HOST_KEY_CHANGED | the host's SSH key is not the known one | la clave SSH del equipo no es la conocida | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |
| TMUX_DOWN | no tmux server is running on the host | no hay ningún servidor tmux en marcha en el equipo | what went wrong with a host: settings (FAIL host: …), the panel's footer line after an action on it, a peek's preview |

## C. The rest (an annex: the surface is where it is)

| id | en | es | where |
|---|---|---|---|
| EXPORT | Export | Exportar | row menu (panel: . or right click on a row) |
| SAVED_TO | saved to  | se guarda en  | row menu (panel: . or right click on a row) |
| IS_OFF | {0} is off | {0} está apagado | row menu (panel: . or right click on a row) |
| IS_RECONNECTING | {0} is reconnecting | {0}: reconectando | row menu (panel: . or right click on a row) |
| MUST_FIX | {0}: a person must fix it | {0}: necesita que intervengas | row menu (panel: . or right click on a row) |
| IS_ONLINE | {0} is online | {0} está en línea | row menu (panel: . or right click on a row) |
| THIS_DOES_NOT_ANSWER | this machine does not answer | este equipo no responde | row menu (panel: . or right click on a row) |
| ONLY_HERE_SO_FAR | so far only on this machine | de momento solo en este equipo | row menu (panel: . or right click on a row) |
| RUNS_HERE | it runs here: Enter goes to it | se ejecuta aquí: Intro va a él | row menu (panel: . or right click on a row) |
| TYPING_VIEW_OPEN, OWN_TYPING_VIEW_OPEN | a view to type into is open for it: Enter goes to it | ya tiene abierta una vista para escribir: Intro te lleva a ella | row menu (panel: . or right click on a row) · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| AGENT_SENT_SHOW | its agent is sent along with every call: to show a pane it has to be installed there | su agente va con cada llamada: para mostrar un panel tiene que estar instalado allí | row menu (panel: . or right click on a row) |
| AGENT_SENT_CHANGE | its agent is sent along with every call: to change a pane there it has to be installed there | su agente va con cada llamada: para cambiar un panel allí tiene que estar instalado allí | row menu (panel: . or right click on a row) |
| NO_VIEW_RUNS_HERE | it is no view: it runs here | no es una vista: se ejecuta aquí | row menu (panel: . or right click on a row) |
| MACHINE_YOU_ARE_ON | it is the machine you are on | es el equipo en el que estás | row menu (panel: . or right click on a row) |
| NO_WAKE_ADDRESS | no wake address | sin dirección WoL | row menu (panel: . or right click on a row) |
| PLAIN_TEXT | Plain text · the pane | Texto plano · el panel | row menu (panel: . or right click on a row) |
| MARKDOWN_TRANSCRIPT | Markdown transcript | Transcripción en Markdown | row menu (panel: . or right click on a row) |
| REBUILT_SCREEN | Rebuilt screen · its colours | Pantalla reconstruida · sus colores | row menu (panel: . or right click on a row) |
| VIEW_IN_TAB | View it in a tab | Verlo en pestaña | row menu (panel: . or right click on a row) |
| COPY_MARKDOWN | Copy as Markdown | Copiar como Markdown | row menu (panel: . or right click on a row) |
| PANEL_FOR | Panel for {0} | Tablero de {0} | row menu (panel: . or right click on a row) |
| NEW_SESSION_ON | New session on {0}… | Nueva sesión en {0}… | row menu (panel: . or right click on a row) |
| NOT_ONLINE | not online | no está en línea | row menu (panel: . or right click on a row) |
| WHAT_TO_DO | What to do… | Qué hacer… | row menu (panel: . or right click on a row) |
| RETRY_NOW, RETRY_NOW_HELP | Retry now | Reintentar ahora | row menu (panel: . or right click on a row) · help (panel: ?) |
| DOCTOR | Doctor | Diagnóstico | row menu (panel: . or right click on a row) |
| RENAME_ALIAS | Rename (alias)… | Renombrar (alias)… | row menu (panel: . or right click on a row) |
| SHOW_IN_BAR | Show in bar | Mostrar en la barra | row menu (panel: . or right click on a row) |
| HIDE_FROM_BAR | Hide from bar | Ocultar de la barra | row menu (panel: . or right click on a row) |
| SETTINGS_FOR | Settings for {0}… | Ajustes de {0}… | row menu (panel: . or right click on a row) |
| EXPORT_TITLE |  export {0} · {1} as  |  exportar {0} · {1} como  | row menu (panel: . or right click on a row) |
| ONLINE, LEGEND_ONLINE | online | en línea | row menu (panel: . or right click on a row) · help (panel: ?) |
| BACK_TO_MENU | back to the menu | al menú | row menu (panel: . or right click on a row) |
| EVERY_LIST | every list and menu | todas las listas y menús | help (panel: ?) |
| FIND, FOOT_FIND | find | buscar | help (panel: ?) |
| A_SESSION | a session | una sesión | help (panel: ?) |
| A_HOST | a host · daneel | un equipo · daneel | help (panel: ?) |
| COPY_MODE_TITLE | copy mode · on a selection | modo copia · sobre una selección | help (panel: ?) |
| A_VIEWER | a viewer | un visor | help (panel: ?) |
| PREFIX_KEY | prefix {0} · anywhere | prefijo {0} · en cualquier parte | help (panel: ?) |
| PREFIX_ANYWHERE | prefix · anywhere | prefijo · en cualquier parte | help (panel: ?) |
| YOURS | yours and your plugins, shown so nothing collides | tus teclas y las de tus plugins, para que no choquen | help (panel: ?) |
| MOVE | move | mover | help (panel: ?) |
| FIRST_LAST | first · last | primero · último | help (panel: ?) |
| OTHER_HOST | other host | otro equipo | help (panel: ?) |
| DO_IT_OPEN_HERE | do it · open here | ejecutar · abrir aquí | help (panel: ?) |
| CLOSE_BACK | close, back · C-c | cerrar, atrás · C-c | help (panel: ?) |
| CLOSE_BACK_ESC | close, back · {0}, C-c | cerrar, atrás · {0}, C-c | help (panel: ?) |
| FILTER | filter | filtrar | help (panel: ?) |
| MENU_OF_THIS_ROW | menu of this row | menú de esta fila | help (panel: ?) |
| COMMAND_PALETTE | command palette | paleta de órdenes | help (panel: ?) |
| PICK_A_HOST | pick a host, pane, link… | elegir equipo, panel… | help (panel: ?) |
| THIS_SCREEN | this screen | esta pantalla | help (panel: ?) |
| STATES_ORDER | asks → errors → done → working → all | pregunta → errores → hecho → en curso → todo | help (panel: ?) |
| NEXT_NEEDS_PREFIX | next that needs you (prefix a) | siguiente pendiente (prefijo a) | help (panel: ?) |
| BACK_WHERE_BEGAN | back where it began (prefix b) | volver atrás (prefijo b) | help (panel: ?) |
| MISSED_NOTIFICATIONS | missed notifications | avisos perdidos | help (panel: ?) |
| UNDO_LAST | undo the last snooze, seen, rename | deshacer lo último: posponer, visto, renombrar | help (panel: ?) |
| VIEW_ONLY_I_TYPES | view only · i types into it | solo ver · i escribe en él | help (panel: ?) |
| PEEK_NO_TAB | peek, no tab | vistazo, sin pestaña | help (panel: ?) |
| MOVE_TO_HELP | move to ▸ | mover a ▸ | help (panel: ?) |
| FORK_HERE_HELP | fork here | bifurcar aquí | help (panel: ?) |
| CONTINUE_HERE_HELP | continue here | continuar aquí | help (panel: ?) |
| TAKE_IT_OVER | take it over here | tomar el control aquí | help (panel: ?) |
| RENAME_KEY, RENAME_CMD | rename | renombrar | help (panel: ?) |
| MARK_SEEN_KEY | mark seen | marcar visto | help (panel: ?) |
| SNOOZE_M | snooze {0} m · unsnooze | posponer {0} min · reactivar | help (panel: ?) |
| EXPORT_AS_HELP | export as ▸ | exportar como ▸ | help (panel: ?) |
| COPY_KEY, COPY_MODE | copy | copiar | help (panel: ?) |
| COPY_ITS_ID | copy its id | copiar su id | help (panel: ?) |
| SWAP_WITH | swap with… | intercambiar con… | help (panel: ?) |
| SWAP_LEFT_RIGHT | swap left · right (tab menu) | intercambiar izquierda · derecha (menú de pestaña) | help (panel: ?) |
| NEW_TAB_TAB_MENU | new tab (tab menu) | pestaña nueva, en su menú | help (panel: ?) |
| SPLIT_BESIDE | split beside · below | dividir al lado · debajo | help (panel: ?) |
| CLICKS_GO_TO_APP | clicks go to the app | clics a la aplicación | help (panel: ?) |
| RESPAWN_TAB_MENU | respawn (tab menu) | relanzar (menú de pestaña) | help (panel: ?) |
| CLOSE_VIEW_KILL | close view · kill · close pane | cerrar vista · matar · cerrar panel | help (panel: ?) |
| HOST_HELP | host ▸ | equipo ▸ | help (panel: ?) |
| NEW_SESSION_ON_HELP | new session on… | nueva sesión en… | help (panel: ?) |
| WAKE_HELP | wake | despertar | help (panel: ?) |
| DOCTOR_HELP | doctor | diagnóstico | help (panel: ?) |
| HIDE_FROM_BAR_SHOW | hide from bar · show | ocultar en barra · mostrar | help (panel: ?) |
| SETTINGS_KEY | settings | ajustes | help (panel: ?) |
| COPY_AS_MARKDOWN_HELP | copy as Markdown | copiar como Markdown | help (panel: ?) |
| TRANSLATE_IMPROVE | translate · improve | traducir · mejorar | help (panel: ?) |
| SEND_TO_SESSION | send to a session… | enviar a una sesión… | help (panel: ?) |
| PREVIEW_THE_PATH | preview the path | previsualizar la ruta | help (panel: ?) |
| TOP_TMUX_G | top · tmux's g | arriba · la g de tmux | help (panel: ?) |
| OPEN_OUTSIDE | open outside · via tunnel | abrir fuera · por túnel | help (panel: ?) |
| EDIT_IN_EDITOR | edit in $EDITOR | editar en $EDITOR | help (panel: ?) |
| RAW_LINES_WRAP | raw · lines · wrap · follow | crudo · líneas · ajuste · seguir | help (panel: ?) |
| DANEEL_PANEL | daneel panel | tablero de daneel | help (panel: ?) |
| NEXT_NEEDS | next that needs you | siguiente que te necesita | help (panel: ?) |
| BACK | back | volver | help (panel: ?) |
| MENU_OF_THIS_TAB | menu of this tab | menú de esta pestaña | help (panel: ?) |
| PREFIX_NOT_BOUND | {0} · not bound | {0} · sin asignar | help (panel: ?) |
| PREFIX_TAKEN | {0} · taken | {0} · en uso | help (panel: ?) |
| SPLIT | split | dividir | help (panel: ?) |
| NEW_TAB | new tab | pestaña nueva | help (panel: ?) |
| NEXT | next | siguiente | help (panel: ?) |
| PREVIOUS | previous | anterior | help (panel: ?) |
| LAST_TAB | last tab | última pestaña | help (panel: ?) |
| A_TAB | a tab | una pestaña | help (panel: ?) |
| KILL_TAB | kill tab | matar pestaña | help (panel: ?) |
| KILL_PANE | kill pane | matar panel | help (panel: ?) |
| PANES | panes | paneles | help (panel: ?) |
| RESIZE | resize | redimensionar | help (panel: ?) |
| SWAP | swap | intercambiar | help (panel: ?) |
| PASTE | paste | pegar | help (panel: ?) |
| YOUR_MENU | your menu | tu menú | help (panel: ?) |
| TMUX_LIST_KEYS | tmux list-keys | tmux list-keys | help (panel: ?) |
| RELOAD | reload | recargar | help (panel: ?) |
| SESSIONS, KIND_SESSIONS | sessions | sesiones | help (panel: ?) · command palette |
| DETACH | detach | desconectar | help (panel: ?) |
| PROMPT | prompt | línea de órdenes | help (panel: ?) |
| BREAK_PANE | break pane | separar panel | help (panel: ?) |
| JOIN_PANE | join pane | unir panel | help (panel: ?) |
| PANE_BACK_IN_SIGHT | the selected pane is back in sight: do it there | el panel seleccionado vuelve a estar a la vista: hazlo allí | help (panel: ?) |
| BACK_TO_QUEUE | back to the queue first | primero vuelve a la cola | help (panel: ?) |
| NOTHING_FOUND | nothing found | no se ha encontrado nada | help (panel: ?) |
| KEY_TO_PRESS | a key to press, not a thing to do from here | una tecla que pulsar, no algo que hacer desde aquí | help (panel: ?) |
| MOUSE | mouse  | ratón  | help (panel: ?) |
| MOUSE_HINT | click: counts → panel by state · chip → panel by host · pill → go · drag a pill → move · right-click → the menu of what is under it | clic: recuentos → tablero por estado · ficha → tablero por equipo · píldora → ir · arrastra una píldora → mover · clic derecho → el menú de lo que hay debajo | help (panel: ?) |
| LEGEND | legend  | leyenda  | help (panel: ?) |
| LEGEND_ASKS, THEME_TOKENS_ASKS | asks | pregunta | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_ERROR, THEME_TOKENS_ERROR | error | error | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_DONE, THEME_TOKENS_DONE | done | hecho | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_WORKING, THEME_TOKENS_WORKING | working | en curso | help (panel: ?) · configuration keys (settings: a key's description line; the CLI prints the English) |
| LEGEND_PERSON_MUST_FIX | a person must fix it | arréglalo tú | help (panel: ?) |
| FIND_PROMPT | find a key or what it does | busca una tecla o lo que hace | help (panel: ?) |
| FOOT_BACK, BACK_HINT | back | atrás | help (panel: ?) · the panel's own words (title, search, list, headings, footer, preview) |
| FOOT_DO_IT | on a found row: do it | ejecutar resultado | help (panel: ?) |
| FOOT_FOUND | the found ones | resultados | help (panel: ?) |
| FOOT_CLEAR | clear | borrar | help (panel: ?) |
| FOOT_ONE_MEANING | one meaning per key on every surface | cada tecla hace lo mismo en todas partes | help (panel: ?) |
| HELP_TITLE | keys · preset {0} · keys check: {1} | teclas · preajuste {0} · {1} | help (panel: ?) |
| HELP_TITLE_TAKEN | keys · preset {0} · keys check: {1}, {2} | teclas · preajuste {0} · {1}, {2} | help (panel: ?) |
| CONFLICTS | {0} conflict / {0} conflicts | {0} conflicto / {0} conflictos | help (panel: ?) (by the count: 1 / other) |
| TAKEN | {0} taken / {0} taken | {0} en uso / {0} en uso | help (panel: ?) (by the count: 1 / other) |
| NEXT_THAT_NEEDS_YOU | Next that needs you | Siguiente que te necesita | command palette |
| BACK_TO_PREVIOUS | Back to the previous place | Volver al sitio anterior | command palette |
| DANEEL_PANEL_ACTION | Daneel panel | Tablero de daneel | command palette |
| NEW_SESSION | New session… | Nueva sesión… | command palette |
| SETTINGS | Settings… | Ajustes… | command palette |
| PANEL_ASKS | Panel: only what asks | Tablero: solo lo que pregunta | command palette |
| PANEL_FAILED | Panel: only what failed | Tablero: solo lo que ha fallado | command palette |
| PANEL_DONE | Panel: only what is done | Tablero: solo lo hecho | command palette |
| PANEL_WORKING | Panel: only what works | Tablero: solo lo que está en curso | command palette |
| KIND_ACTION | action | acción | command palette |
| KIND_SESSION | session | sesión | command palette |
| KIND_HOST, LABEL_HOST | host | equipo | command palette · the new session dialog (from the bar, the palette or the panel) |
| KIND_ACTIONS | actions | acciones | command palette |
| ALSO_SESSION |  · session  |  · sesión  | command palette |
| ALSO_FOLDER |  · folder  |  · carpeta  | command palette |
| SERVICE_NOT_ANSWERED | the service has not answered yet | el servicio aún no ha respondido | command palette |
| NOTHING_TO_RUN | nothing to run | nada que ejecutar | command palette |
| PALETTE_TITLE | palette | paleta | command palette |
| NARROW | narrow with a first character: | primer carácter: | command palette |
| RUN | run | ejecutar | command palette |
| SELECT | select | elegir | command palette |
| COMPLETE | complete | completar | command palette |
| RANKED | ranked by match, then by how often and how lately you used it | por coincidencia, luego por uso frecuente y reciente | command palette |
| NOTHING_MATCHES | nothing matches | no hay coincidencias | command palette |
| NOTHING_MATCHES_OPEN | Nothing matches " | Nada coincide con " | command palette |
| NOTHING_MATCHES_CLOSE | ". | ". | command palette |
| CLOSEST | closest  | lo más parecido  | command palette |
| KIND_WHY | {0} · {1} | {0} · {1} | command palette |
| SELECTS_CLOSEST | selects the closest ·  | elige lo más parecido ·  | command palette |
| CLOSES | closes | cierra | command palette |
| NO_OTHER_HOST | no other host is configured · daneel init --detect | no hay otro equipo configurado · daneel init --detect | command palette |
| TABS_FROM_SERVICE | tabs come from the service · {0} | las pestañas vienen del servicio · {0} | command palette |
| RECENT | recent | reciente | command palette |
| NOT_HEARD | not heard from yet | aún no se sabe nada de él | command palette |
| NEW_AT | {0} › new | {0} › nueva | command palette |
| NEW_SESSION_ON_HOST | New session on {0} | Nueva sesión en {0} | command palette |
| HOSTS_NOT_READ | {0} host not read yet / {0} hosts not read yet | {0} equipo aún sin leer / {0} equipos aún sin leer | command palette (by the count: 1 / other) |
| HEALTH_OK | answers · {0} pane / answers · {0} panes | responde · {0} panel / responde · {0} paneles | command palette (by the count: 1 / other) |
| NOTHING_YET | nothing yet · {0} host not read / nothing yet · {0} hosts not read | nada aún · {0} equipo sin leer / nada aún · {0} equipos sin leer | shared (panel, menus, palette, settings) (by the count: 1 / other) |
| UNKNOWN_COMMAND | no such command | no existe esa orden | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| USAGE | wrong arguments | argumentos incorrectos | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_MISSING | no configuration file | no hay archivo de configuración | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_READ | a configuration file cannot be read | no se puede leer un archivo de configuración | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_SYNTAX | a configuration file cannot be parsed | no se puede interpretar un archivo de configuración | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_INVALID | a configuration value is wrong | un valor de la configuración no es válido | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CONFIG_WRITE | the configuration cannot be written | no se puede escribir la configuración | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| MANAGED_FILE | the configuration file is somebody else's to write | el archivo de configuración lo escribe otro programa | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_HOSTS | the configuration has no enabled hosts | la configuración no tiene equipos activos | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| SPAWN | an external program could not be started | no se pudo iniciar un programa externo | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_KEY_UNKNOWN | the host's SSH key is not in known_hosts | la clave SSH del equipo no está en known_hosts | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_MISSING | daneel-agent is not installed on the host | daneel-agent no está instalado en el equipo | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_PROTOCOL | the agent's answer is not understood | no se entiende la respuesta del agente | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_ERROR | the agent reported an error | el agente informó de un error | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_RUNTIME_DIR | XDG_RUNTIME_DIR is not set | XDG_RUNTIME_DIR no está definido | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| ALREADY_RUNNING | the client service is already running | el servicio cliente ya está en marcha | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| UNKNOWN | the client service does not know | el servicio cliente no lo sabe | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_SERVICE | no client service is running, or it does not answer | no hay servicio cliente en marcha, o no responde | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NO_TERMINAL | there is no terminal to draw in | no hay terminal donde dibujar | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| OUTPUT | the output could not be written | no se pudo escribir la salida | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| CODE_PANE_GONE | the pane, or its tmux server, is gone | el panel, o su servidor tmux, ya no está | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| TOO_LARGE | more than can be taken at once | más de lo que cabe de una vez | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FILE_EXISTS | the file is already there, and nothing is overwritten | el archivo ya existe, y no se sobrescribe nada | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FILE_WRITE | a file cannot be written | no se puede escribir un archivo | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FOLDER_NOT_PRIVATE | the folder is not one that only you can use | la carpeta no es solo tuya | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| NAME_TAKEN | a window of that name is already there | ya hay una ventana con ese nombre | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| FOLDER_MISSING | the folder does not exist there, and daneel never creates one | la carpeta no existe allí, y daneel nunca crea ninguna | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| OUTSIDE_HOME | the folder is not in the home of that host's login, where daneel starts sessions | la carpeta no está en el home del usuario de ese equipo, donde daneel inicia las sesiones | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| PROGRAM_MISSING | the program is not on that host's PATH | el programa no está en el PATH de ese equipo | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| INSTALL_AGENT_SET_DELIVER | install the agent on that host and set deliver = "installed" | instala el agente en ese equipo y pon deliver = "installed" | error lines: what to do (after what went wrong) |
| INSTALL_AGENT_OR_STREAM | install daneel-agent there (same version as here); or set hosts.{0}.deliver = "streamed" where you log in with your own key, not ssh.identity's (streamed, a key must be allowed to run anything) | instala daneel-agent allí (la misma versión que aquí); o pon hosts.{0}.deliver = "streamed" donde entres con tu propia clave, no con la de ssh.identity (con streamed, una clave tiene que poder ejecutar cualquier cosa) | error lines: what to do (after what went wrong) |
| UPDATE_AGENT_ON | update daneel-agent on {0} to {1}, the version of daneel here | actualiza daneel-agent en {0} a la {1}, la versión de daneel de aquí | error lines: what to do (after what went wrong) |
| UPDATE_DANEEL_HERE | update daneel here to the version of {0}'s daneel-agent: it speaks protocol {1} | actualiza daneel aquí a la versión del daneel-agent de {0}: habla el protocolo {1} | error lines: what to do (after what went wrong) |
| INSTALL_AGENT_BESIDE | install daneel-agent beside daneel, of the same version | instala daneel-agent junto a daneel, de la misma versión | error lines: what to do (after what went wrong) |
| KEY_CHANGED | find out why the key changed before trusting it, then replace it in known_hosts | averigua por qué cambió la clave antes de confiar en ella, y después sustitúyela en known_hosts | error lines: what to do (after what went wrong) |
| KEY_REVOKED | do not use the host until you know why its key was revoked | no uses el equipo hasta saber por qué se revocó su clave | error lines: what to do (after what went wrong) |
| KEY_UNKNOWN | check the key's fingerprint and add it to known_hosts | comprueba la huella de la clave y añádela a known_hosts | error lines: what to do (after what went wrong) |
| AUTHORISE_KEY | authorise this machine's SSH key on the host | autoriza la clave SSH de este equipo en el otro equipo | error lines: what to do (after what went wrong) |
| START_TMUX_ON | start tmux on {0} | inicia tmux en {0} | error lines: what to do (after what went wrong) |
| INSTALL_TMUX_ON | install tmux on {0} | instala tmux en {0} | error lines: what to do (after what went wrong) |
| MACHINE_KEYS_FIRST | apply the machine keys before taking the name out, or set them in local.toml (E) | aplica los ajustes del equipo antes de quitar el nombre, o ponlos en local.toml (E) | error lines: what to do (after what went wrong) |
| NAME_THIS_MACHINE | give this machine a name (General, self.name), or override it here in local.toml (E) | dale un nombre a este equipo (General, self.name), o sobrescríbelo aquí en local.toml (E) | error lines: what to do (after what went wrong) |
| SET_NAME_OR_SCOPE | set self.name in local.toml, or use --scope shared or local | define self.name en local.toml, o usa --scope shared o local | error lines: what to do (after what went wrong) |
| MOVE_INTO_LOCAL | move what it says into local.toml | pasa su contenido a local.toml | error lines: what to do (after what went wrong) |
| SET_IN_HOME_MANAGER | set it in Home Manager (programs.daneel.settings; y copies the line), or override it here in local.toml (E) | ponlo en Home Manager (programs.daneel.settings; y copia la línea), o sobrescríbelo aquí en local.toml (E) | error lines: what to do (after what went wrong) |
| CHANGE_THERE_OR_LOCAL | change it there, or override it here in local.toml (E) | cámbialo allí, o sobrescríbelo aquí en local.toml (E) | error lines: what to do (after what went wrong) |
| CHANGE_THERE_OR_SCOPE | change it there, or use --scope local | cámbialo allí, o usa --scope local | error lines: what to do (after what went wrong) |
| CHANGE_THERE | change it there | cámbialo allí | error lines: what to do (after what went wrong) |
| NIX_LINE | {0} | {0} | error lines: what to do (after what went wrong) |
| MAKE_PRIVATE | make it one: chmod 700 {0} | hazla así: chmod 700 {0} | error lines: what to do (after what went wrong) |
| MOVE_SOME_AWAY | move some of them away | mueve algunos a otro sitio | error lines: what to do (after what went wrong) |
| ANOTHER_NAME | choose another name, or move that file away | elige otro nombre, o mueve ese archivo a otro sitio | error lines: what to do (after what went wrong) |
| NOT_FOUND_AGAIN | {0} · no one pane there is that one by its agent's session or its window's name · r looks again | {0} · allí ningún panel es ese, ni por la sesión de su agente ni por el nombre de su ventana · r vuelve a buscar | error lines: what to do (after what went wrong) |
| NOT_STARTED_AS_VIEW | this pane was not started as that view (a `daneel view` typed in a shell, say), so it is not started again as another one · open that pane from the panel | este panel no se inició como esa vista (un `daneel view` escrito en una shell, por ejemplo), así que no se reinicia como otra · abre ese panel desde el tablero | error lines: what to do (after what went wrong) |
| TRY_AGAIN_OR_CLOSE | r tries again · Enter closes this | r lo intenta de nuevo · Enter cierra esto | error lines: what to do (after what went wrong) |
| LINES_SHOWN | the lines to add were shown: put them there, then daneel doctor | ya se mostraron las líneas que añadir: ponlas allí y después daneel doctor | error lines: what to do (after what went wrong) |
| FOR_YOU_TO_DO | for you to do: {0} | lo que te toca: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| FIX_LEAD | fix: | arreglo: | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| WRITTEN_THEN_RELOAD | written, then: {0} · R reloads the service | escrito, y después: {0} · R recarga el servicio | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| WRITTEN_THEN | written, then: {0} | escrito, y después: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOTHING_WRITTEN | nothing written: {0} | no se escribió nada: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_WRITTEN_AT | {0}: not written: {1} | {0}: no se escribió: {1} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| THERE_ALREADY | {0} is there already: nothing written | {0} ya existe: no se escribió nada | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_COPIED_WHY | not copied ({0}): {1} | no copiado ({0}): {1} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_DOCTOR | no doctor: {0} | no hay diagnóstico: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_DOCTOR_THREAD | no doctor, no thread for it: {0} | no hay diagnóstico, ni hilo para él: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_RELOADED | not reloaded: {0} | no recargado: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| SERVICE_NOT_RELOADED | the service was not reloaded: {0} | el servicio no se recargó: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_NAME_LOCKED | this machine has no name: set self.name (General) first, or E overrides in local.toml | este equipo no tiene nombre: define antes self.name (General), o E lo sobrescribe en local.toml | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| TO_DO_CODE | {0} · for you to do: {1} ({2}, {3}) | {0} · lo que te toca: {1} ({2}, {3}) | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_FOLDERS_LISTED | no folders listed: {0} | no se listaron carpetas: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOTHING_WAS_WRITTEN | nothing was written: {0} | no se escribió nada: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| WRITTEN_THEN_LOOK | {0} written, then: {1} · look at it before going on | {0} escrito, y después: {1} · revísalo antes de seguir | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_CHECKED_THREAD | not checked, no thread for it: {0} | sin comprobar, no hay hilo para ello: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| CHANGED_MEANWHILE | a file changed meanwhile: nothing was written · ⏎ shows the change again | un archivo cambió mientras tanto: no se escribió nada · ⏎ vuelve a mostrar el cambio | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_ASKED_AGAIN | {0} · not asked again in this panel | {0} · no se vuelve a preguntar en este tablero | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_UNDONE | not undone: {0} | no deshecho: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_MARKED_SEEN, OWN_NOT_MARKED_SEEN | not marked seen: {0} | no marcado como visto: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) · what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| NOT_RENAMED | not renamed: {0} | no renombrado: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| EXPORT_FAILED | export failed: {0} | falló la exportación: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_COPIED | not copied: {0} | no copiado: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NOT_SNOOZED_NOW | it is not snoozed any more | ya no está pospuesto | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| NO_LONGER_ASKS | it no longer asks | ya no pregunta nada | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| RESTART_FOR_SNOOZE | restart the service: it does not know snooze | reinicia el servicio: no sabe posponer | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| SNOOZE_NOT_TAKEN | the service did not take it | el servicio no lo aceptó | error lines: each surface's own words around an error (panel, settings, setup, new session) |
| SELF_NAME | this machine's name; its machine.<name> table goes before everything but local | el nombre de este equipo; su tabla machine.<name> va antes que todo salvo lo local | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_SSH | what ssh connects to: an alias of the ssh configuration or user@host | a qué se conecta ssh: un alias de la configuración de ssh o user@host | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_SSH_UNSET, HOSTS_NAME_ALIAS_UNSET | the name | el nombre | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_AGENT | the program that answers on that host | el programa que responde en ese equipo | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_DELIVER | streamed: the agent is sent along with every call | streamed: el agente va con cada llamada | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_ENABLED | false: listed in the configuration, not asked | false: aparece en la configuración, no se le pregunta | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_ALIAS | what the bar, the panel and the menus show for it; the name stays what commands use | lo que muestran la barra, el tablero y los menús; el nombre sigue siendo lo que usan las órdenes | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_NEW_ROOTS | folders besides the login's home where New session may start one (their real paths, links followed) | carpetas además del home del usuario donde Nueva sesión puede iniciar una (sus rutas reales, siguiendo los enlaces) | configuration keys (settings: a key's description line; the CLI prints the English) |
| HOSTS_NAME_NEW_ROOTS_UNSET | the login's home only | solo el home del usuario | configuration keys (settings: a key's description line; the CLI prints the English) |
| TMUX_PUSH | the service keeps the bar's lines in the local tmux server | el servicio guarda las líneas de la barra en el servidor tmux local | configuration keys (settings: a key's description line; the CLI prints the English) |
| TMUX_SOCKET | the local tmux server's socket | el socket del servidor tmux local | configuration keys (settings: a key's description line; the CLI prints the English) |
| TMUX_SOCKET_UNSET | found as tmux would | se encuentra como lo haría tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_PRESET | the panel's keys: default or vim | las teclas del tablero: default o vim | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_SIZE | the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%) | el popup del tablero, ancho x alto del cliente, en un cliente de 140 columnas o más (más estrecho: 96%x90%) | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_PREVIEW_LINES | lines of the selected pane under the panel's list; 0: none | líneas del panel seleccionado bajo la lista del tablero; 0: ninguna | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_SHOW_SHELLS | the panel lists panes with no agent in them too; off, it lists agents only | el tablero lista también paneles sin agente; off, lista solo agentes | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_KEY | a key of the panel, or a list of them | una tecla del tablero, o una lista de ellas | configuration keys (settings: a key's description line; the CLI prints the English) |
| PANEL_KEYS_OPEN_UNSET, PANEL_KEYS_DOWN_UNSET, PANEL_KEYS_UP_UNSET, PANEL_KEYS_PAGE_DOWN_UNSET, PANEL_KEYS_PAGE_UP_UNSET, PANEL_KEYS_FIRST_UNSET, PANEL_KEYS_LAST_UNSET, PANEL_KEYS_NEXT_GROUP_UNSET, PANEL_KEYS_PREV_GROUP_UNSET, PANEL_KEYS_FILTER_UNSET, PANEL_KEYS_STATE_UNSET, PANEL_KEYS_SEEN_UNSET, PANEL_KEYS_SNOOZE_UNSET, PANEL_KEYS_HELP_UNSET, PANEL_KEYS_CLOSE_UNSET, PANEL_KEYS_MENU_UNSET, PANEL_KEYS_RENAME_UNSET, PANEL_KEYS_EXPORT_UNSET, PANEL_KEYS_COPY_ID_UNSET, PANEL_KEYS_HOST_UNSET, PANEL_KEYS_CLOSE_VIEW_UNSET, PANEL_KEYS_MISSED_UNSET, PANEL_KEYS_NEW_UNSET, PANEL_KEYS_UNDO_UNSET, PANEL_KEYS_VIEW_UNSET, PANEL_KEYS_PEEK_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English) |
| POLL_INTERVAL_MS | how often the hosts are asked | cada cuánto se pregunta a los equipos | configuration keys (settings: a key's description line; the CLI prints the English) |
| POLL_TIMEOUT_MS | how long an answer may take | cuánto puede tardar una respuesta | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_PROGRAM | the ssh client | el cliente ssh | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_CONFIG | ssh -F: another ssh configuration | ssh -F: otra configuración de ssh | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_CONFIG_UNSET | the user's own | el propio del usuario | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_IDENTITY | the key the service logs in with (absolute, no " or %) | la clave con la que inicia sesión el servicio (absoluta, sin " ni %) | configuration keys (settings: a key's description line; the CLI prints the English) |
| SSH_IDENTITY_UNSET | the user's keys | las claves del usuario | configuration keys (settings: a key's description line; the CLI prints the English) |
| LOG_LEVEL | how much the service logs | cuánto registra el servicio | configuration keys (settings: a key's description line; the CLI prints the English) |
| STALE_AFTER_S | a host silent this long is off (·); until then what it said holds (◐) | un equipo en silencio tanto tiempo está apagado (·); hasta entonces vale lo que dijo (◐) | configuration keys (settings: a key's description line; the CLI prints the English) |
| COUNTS_STALE_HOSTS | what a stale host last said is in the counts | lo último que dijo un equipo obsoleto está en los recuentos | configuration keys (settings: a key's description line; the CLI prints the English) |
| SNOOZE_MINUTES | how long snooze takes an ask off the queue (the panel's z, the tab menu) | cuánto tiempo posponer quita una petición de la cola (la z del tablero, el menú de la pestaña) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NEXT_CHAIN_S | how long after the last next (prefix a) another one goes on with its chain, and back returns to where it began | cuánto tiempo después de la última siguiente (prefijo a) sigue otra con su cadena, y volver vuelve a donde empezó | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_MIN_S | a host that does not answer is tried again after this, then twice as long each time | un equipo que no responde se reintenta pasado este tiempo, y luego el doble de tiempo cada vez | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_MAX_S | the longest wait before a host that does not answer is tried again | la espera más larga antes de reintentar un equipo que no responde | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_STABLE_S | answering this long starts the waits over from reconnect.min_s | responder durante este tiempo reinicia las esperas desde reconnect.min_s | configuration keys (settings: a key's description line; the CLI prints the English) |
| RECONNECT_PARKED_RECHECK_S | a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files | un equipo que necesita que intervengas (⚠) no se consulta; aun así se reintenta con esta frecuencia, y al momento tras Conectar ahora (C), un diagnóstico que lo alcance, una reanudación o un cambio de los archivos de ssh | configuration keys (settings: a key's description line; the CLI prints the English) |
| PRIVACY_REDACT_EXPORT | an export hides what looks like a secret; --no-redact does not, once | una exportación oculta lo que parece un secreto; --no-redact no, una vez | configuration keys (settings: a key's description line; the CLI prints the English) |
| PRIVACY_PALETTE_HISTORY | the palette keeps what was used, how often and how lately; false: nothing read or written | la paleta guarda lo usado, cuántas veces y cuándo fue la última; false: no se lee ni escribe nada | configuration keys (settings: a key's description line; the CLI prints the English) |
| EXPORT_FORMAT | what an export is written as; --format once | en qué formato se escribe una exportación; --format una vez | configuration keys (settings: a key's description line; the CLI prints the English) |
| EXPORT_DIR | where exports go: an absolute path or one under ~/, made only yours | adónde van las exportaciones: una ruta absoluta o una bajo ~/, hecha solo tuya | configuration keys (settings: a key's description line; the CLI prints the English) |
| EXPORT_DIR_UNSET | daneel in the downloads folder | daneel en la carpeta de descargas | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_ROWS_MAX | how many lines of tabs the bar may take; the last of them scrolls | cuántas líneas de pestañas puede ocupar la barra; la última se desplaza | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_COUNTS_FIXED | the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way) | los recuentos ocupan siempre sus 15 columnas, para que nada detrás se mueva; false: tan anchos como su texto (las líneas se maquetan para 15 de todas formas) | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_KEY_STRIP | while prefix is held the first line of the bar says what comes next | mientras se mantiene el prefijo, la primera línea de la barra dice qué viene después | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_CLOCK | the hosts line ends with this machine's name and the time | la línea de equipos termina con el nombre de este equipo y la hora | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_CTX_SHOW | the current tab shows how much context its agent has used | la pestaña actual muestra cuánto contexto ha usado su agente | configuration keys (settings: a key's description line; the CLI prints the English) |
| BAR_CTX_WARN_PCT | from this many percent the context is shown in yellow | a partir de este porcentaje el contexto se muestra en amarillo | configuration keys (settings: a key's description line; the CLI prints the English) |
| AWAY_SHOW_S | how long the line of what happened while you were away stays | cuánto tiempo se queda la línea de lo ocurrido mientras estabas fuera | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_COUNTS_CLICK | a click on a count opens the panel with only those; off: nothing | un clic en un recuento abre el tablero solo con esos; off: nada | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_RIGHT_CLICK_MENU | a right click on a tab opens Daneel's tab menu; false: tmux's own | un clic derecho en una pestaña abre el menú de pestaña de Daneel; false: el propio de tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DOUBLE_CLICK | a double click on a tab renames it; off: nothing | un doble clic en una pestaña la renombra; off: nada | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_ENABLED | a tab can be dragged; false: a press on it does what tmux does | una pestaña se puede arrastrar; false: pulsarla hace lo que hace tmux | configuration keys (settings: a key's description line; the CLI prints the English) |
| AWAY_ENABLED | the line of what happened while you were away | la línea de lo ocurrido mientras estabas fuera | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_THRESHOLD_CELLS | how many cells a press on a tab moves before it is a drag | cuántas celdas se mueve una pulsación en una pestaña antes de ser un arrastre | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_EDGE_PCT | the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps | la parte exterior de un panel, en porcentaje, donde soltar lo divide por ese borde; el centro intercambia | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOUSE_DRAG_DWELL_MS | how long a dragged tab rests on another before a drop is for that one | cuánto descansa una pestaña arrastrada sobre otra antes de que soltar sea para esa | configuration keys (settings: a key's description line; the CLI prints the English) |
| UI_MOTION | every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame | todos los efectos; reduced: nada se mueve; off: sin decoración temporizada. Cada uno termina en el mismo fotograma estático | configuration keys (settings: a key's description line; the CLI prints the English) |
| UI_LANG | the language of the panel, menus and messages; auto: from the locale (LANG); Polish only by this setting while it is a draft | el idioma del tablero, los menús y los mensajes; auto: de la configuración regional (LANG); polaco solo con este ajuste mientras sea un borrador | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_NAME | the colour set; each token below replaces one of its colours | el conjunto de colores; cada token de abajo reemplaza uno de sus colores | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_NO_COLOR | on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws | on: sin color, solo peso y marcas, en el dibujo propio de daneel; la barra y los menús son de tmux: del módulo de Nix. auto: cuando NO_COLOR está definido en el entorno del proceso que dibuja | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_GLYPHS | ascii: plain characters for the marks | ascii: caracteres simples para las marcas | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_CONTRAST | what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing | qué hace un token por debajo de 4.5 sobre su fondo: warn avisa en el diagnóstico y en `theme check`; refuse rechaza la configuración; off: nada | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_GROUND | terminal ground | fondo del terminal | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_GROUND_UNSET, THEME_TOKENS_STATUS_UNSET, THEME_TOKENS_TEXT_UNSET, THEME_TOKENS_DIM_UNSET, THEME_TOKENS_ACTIVE_UNSET, THEME_TOKENS_UI_UNSET, THEME_TOKENS_HOST_UNSET, THEME_TOKENS_ASKS_UNSET, THEME_TOKENS_ERROR_UNSET, THEME_TOKENS_DONE_UNSET, THEME_TOKENS_WORKING_UNSET, THEME_TOKENS_PILL_UNSET, THEME_TOKENS_COUNTS_UNSET, THEME_TOKENS_HOST_CHIP_UNSET, THEME_TOKENS_HOST_TAG_UNSET, THEME_TOKENS_TITLE_UNSET, THEME_TOKENS_PANEL_UNSET, THEME_TOKENS_SELECTED_UNSET, THEME_TOKENS_PREVIEW_UNSET, THEME_TOKENS_LINE_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_STATUS | the bar | la barra | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_TEXT | text | texto | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_DIM | secondary text | texto secundario | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_ACTIVE | selected, this tab | seleccionado, esta pestaña | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_UI | daneel's own | lo propio de daneel | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_HOST | host names | nombres de equipos | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_PILL | a pill | una píldora | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_COUNTS | the counts pill | la píldora de recuentos | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_HOST_CHIP | hosts-line chip | ficha de la línea de equipos | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_HOST_TAG | host tag in a pill | etiqueta de equipo en una píldora | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_TITLE | popup title | título del popup | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_PANEL | popup ground | fondo del popup | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_SELECTED | selected row | fila seleccionada | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_PREVIEW | preview pane | panel de vista previa | configuration keys (settings: a key's description line; the CLI prints the English) |
| THEME_TOKENS_LINE | rules; not contrast-checked, it is no ground for text | líneas; sin comprobación de contraste, no es fondo para texto | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_PROVIDERS | where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither | dónde se dice lo que te espera: el aviso en la línea de equipos, la notificación del escritorio (notify-send); none: ninguno | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_ON | what is said outside tmux; done only when no client shows that window | qué se dice fuera de tmux; done solo cuando ningún cliente muestra esa ventana | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_DELAY_S | how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll) | cuánto espera algo antes de decirse, y se vuelve a leer entonces: si se responde dentro, no se envía nada (se comprueba en cada consulta) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_AWAY_S | a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long | se avisa al escritorio de un equipo mientras uno de sus clientes está conectado y su terminal perdió el foco, o se usó dentro de este tiempo | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_GROUP_S | how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new) | cuánto tiempo una notificación admite nuevos elementos reemplazándose: después, un elemento nuevo se muestra como notificación nueva (0: siempre nueva) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_QUIET_HOURS | HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end | HH:MM-HH:MM de la hora de este equipo en que el escritorio permanece en silencio (el aviso y el tablero no); lo que siga esperando se dice al terminar | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_QUIET_ALLOW | what is said through quiet hours anyway | qué se dice durante las horas de silencio de todas formas | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_FAILURE_S | how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠) | cuánto tiempo se muestra un aviso en la línea de equipos: tu acción falló, o un equipo necesita a una persona (✗ ⚠) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_HOST_S | how long a toast is shown on the hosts line: a host drops or comes back (◐ ●) | cuánto tiempo se muestra un aviso en la línea de equipos: un equipo se cae o vuelve (◐ ●) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_RESULT_S | how long a toast is shown on the hosts line: what you just did (◆) | cuánto tiempo se muestra un aviso en la línea de equipos: lo que acabas de hacer (◆) | configuration keys (settings: a key's description line; the CLI prints the English) |
| NOTIFY_TOAST_HINT_S | how long a toast is shown on the hosts line: a hint (?) | cuánto tiempo se muestra un aviso en la línea de equipos: una pista (?) | configuration keys (settings: a key's description line; the CLI prints the English) |
| MOTION_DROP_FLASH_MS | how long a dropped tab stays in the drag's colour; 0: not at all | cuánto tiempo una pestaña soltada se queda en el color del arrastre; 0: nada | configuration keys (settings: a key's description line; the CLI prints the English) |
| SEC_GENERAL | General | General | the settings popup (daneel settings) |
| SEC_HOSTS | Hosts | Equipos | the settings popup (daneel settings) |
| SEC_BAR | Bar | Barra | the settings popup (daneel settings) |
| SEC_MOUSE | Mouse & drag | Ratón y arrastre | the settings popup (daneel settings) |
| SEC_KEYS | Keys | Teclas | the settings popup (daneel settings) |
| SEC_THEME | Theme | Tema | the settings popup (daneel settings) |
| SEC_MOTION | Motion | Movimiento | the settings popup (daneel settings) |
| SEC_NOTIFICATIONS | Notifications | Notificaciones | the settings popup (daneel settings) |
| SEC_PRIVACY | Privacy & export | Privacidad y exportación | the settings popup (daneel settings) |
| SEC_PLUGINS | Plugins | Complementos | the settings popup (daneel settings) |
| SEC_ADVANCED | Advanced | Avanzado | the settings popup (daneel settings) |
| SEC_GENERAL_W | general | general | the settings popup (daneel settings) |
| SEC_BAR_W | bar | barra | the settings popup (daneel settings) |
| SEC_MOUSE_W | mouse | ratón | the settings popup (daneel settings) |
| SEC_KEYS_W | keys | teclas | the settings popup (daneel settings) |
| SEC_THEME_W | theme | tema | the settings popup (daneel settings) |
| SEC_MOTION_W | motion | movimiento | the settings popup (daneel settings) |
| SEC_NOTIFICATIONS_W | notifications | notificaciones | the settings popup (daneel settings) |
| SEC_PRIVACY_W | privacy | privacidad | the settings popup (daneel settings) |
| SEC_PLUGINS_W | plugins | complementos | the settings popup (daneel settings) |
| SEC_ADVANCED_W | advanced | avanzado | the settings popup (daneel settings) |
| MACHINE_TABLE | machine table | tabla de equipo | the settings popup (daneel settings) |
| SCOPE_LOCAL | local | local | the settings popup (daneel settings) |
| SCOPE_SHARED | shared | compartido | the settings popup (daneel settings) |
| SCOPE_MACHINE | machine | equipo | the settings popup (daneel settings) |
| APPLY_OPEN | open | al abrir | the settings popup (daneel settings) |
| APPLY_RESTART | restart | al reiniciar | the settings popup (daneel settings) |
| NONE | none | ninguna | the settings popup (daneel settings) |
| ON | on | activado | the settings popup (daneel settings) |
| BUILT_IN | built in | integrado | the settings popup (daneel settings) |
| THIS_MACHINE_NO_SSH | this machine · no ssh | este equipo · sin ssh | the settings popup (daneel settings) |
| NIX_TAG |  · nix |  · nix | the settings popup (daneel settings) |
| READ_ONLY | read-only | solo lectura | the settings popup (daneel settings) |
| NIX_SCOPE | nix | nix | the settings popup (daneel settings) |
| DEFAULT | default | por defecto | the settings popup (daneel settings) |
| ADDING | adding | añadiendo | the settings popup (daneel settings) |
| ADDING_DOCTOR | adding · doctor | añadiendo · diagnóstico | the settings popup (daneel settings) |
| HEADER_TITLE | daneel settings › {0} | ajustes de daneel › {0} | the settings popup (daneel settings) |
| ESC | esc | esc | the settings popup (daneel settings) |
| UNDER | {0}{1} under {2} | {0}{1} bajo {2} | the settings popup (daneel settings) |
| HOME_MANAGER_INSTALL | Home Manager install | instalación de Home Manager | the settings popup (daneel settings) |
| FILES | files | archivos | the settings popup (daneel settings) |
| HOSTS_SUBLINE | {0} · order, alias, on, ssh, deliver, wake, colour{1} | {0} · orden, alias, activado, ssh, deliver, despertar, color{1} | the settings popup (daneel settings) |
| EVERY_HOST | every host | cada equipo | the settings popup (daneel settings) |
| EVERY_ONE_SHARED |  · every one shared |  · todos compartidos | the settings popup (daneel settings) |
| HOSTS_FROM | hosts from {0} | equipos de {0} | the settings popup (daneel settings) |
| MORE | ↓ {0} more | ↓ {0} más | the settings popup (daneel settings) |
| THEME_SUBLINE | {0} · {1} tokens, no colour, glyphs, the contrast rule | {0} · {1} tokens, sin color, glifos, la regla de contraste | the settings popup (daneel settings) |
| PANEL_KEYS_SUFFIX |  · panel keys |  · teclas del tablero | the settings popup (daneel settings) |
| NO_KEY_MATCHES | no key matches: / again to change the search | ninguna clave coincide: / de nuevo para cambiar la búsqueda | the settings popup (daneel settings) |
| NO_PLUGINS_YET | no plugins yet | aún no hay complementos | the settings popup (daneel settings) |
| NO_KEY_OF_SECTION | no key of this section is known | no se conoce ninguna clave de esta sección | the settings popup (daneel settings) |
| NO_MATCH | no match | sin coincidencia | the settings popup (daneel settings) |
| NOTHING_HERE_YET | nothing here yet | aún no hay nada aquí | the settings popup (daneel settings) |
| KEY_HEAD | key | clave | the settings popup (daneel settings) |
| VALUE_HEAD | value | valor | the settings popup (daneel settings) |
| SOURCE_HEAD | source | fuente | the settings popup (daneel settings) |
| SCOPE_HEAD | scope | ámbito | the settings popup (daneel settings) |
| PREFIX_NOTE | prefix keys · set in the Nix module | teclas de prefijo · se definen en el módulo de Nix | the settings popup (daneel settings) |
| ROW_NOTE | {0} · default {1} · apply: {2} | {0} · por defecto {1} · aplicar: {2} | the settings popup (daneel settings) |
| CAPTURING | {0}  {1}█  capturing · press the new key | {0}  {1}█  capturando · pulsa la nueva tecla | the settings popup (daneel settings) |
| ALREADY_ITS_KEY | {0} already its key | {0} ya es su tecla | the settings popup (daneel settings) |
| TAKES_IT_FROM | {0} takes it from {1} | {0} se la quita a {1} | the settings popup (daneel settings) |
| NO_OTHER_PANEL | {0} no other panel action has {1} | {0} ninguna otra acción del tablero tiene {1} | the settings popup (daneel settings) |
| APPLY_WAITS_UNTIL | {0} {1} · Apply waits until it is | {0} {1} · Aplicar espera a que esté bien | the settings popup (daneel settings) |
| SET_IN_NIX_WRITE | set in Nix · ⏎ or E writes local.toml · y copy as Nix | definido en Nix · ⏎ o E escribe local.toml · y copiar como Nix | the settings popup (daneel settings) |
| SET_IN_NIX_READONLY | set in Nix · read-only here · y copy as Nix | definido en Nix · solo lectura aquí · y copiar como Nix | the settings popup (daneel settings) |
| READONLY_WRITE | read-only here · ⏎ or E writes local.toml | solo lectura aquí · ⏎ o E escribe local.toml | the settings popup (daneel settings) |
| READ_ONLY_HERE | read-only here | solo lectura aquí | the settings popup (daneel settings) |
| SET_IN_NIX_READONLY_HERE | set in Nix · read-only here | definido en Nix · solo lectura aquí | the settings popup (daneel settings) |
| CELL_NOTE | {0} · {1} · default {2} · apply: {3} | {0} · {1} · por defecto {2} · aplicar: {3} | the settings popup (daneel settings) |
| PANEL_WORD | panel | tablero | the settings popup (daneel settings) |
| PANEL_KEYS_FULL | apply: open · dim = not built yet · vim keys in grey | aplicar: abrir · atenuado = aún no disponible · teclas vim en gris | the settings popup (daneel settings) |
| PANEL_KEYS_DIM | dim = not built yet | atenuado = aún no disponible | the settings popup (daneel settings) |
| TOKEN_HEAD | token | token | the settings popup (daneel settings) |
| DARK | dark | dark | the settings popup (daneel settings) |
| LIGHT | light | light | the settings popup (daneel settings) |
| USED_FOR | used for | se usa para | the settings popup (daneel settings) |
| CONTRAST_WIDE | contrast dark · light | contraste dark · light | the settings popup (daneel settings) |
| CONTRAST | contrast | contraste | the settings popup (daneel settings) |
| YOURS_WITH | ↳ {0} {1}  — {2} yours {3} {4} | ↳ {0} {1}  — {2} tuyo {3} {4} | the settings popup (daneel settings) |
| YOURS_PLAIN | ↳ {0} {1}  — {2} yours {3} | ↳ {0} {1}  — {2} tuyo {3} | the settings popup (daneel settings) |
| ON_IT | on it {0} · {1} | sobre él {0} · {1} | the settings popup (daneel settings) |
| GROUND | ground | fondo | the settings popup (daneel settings) |
| HOSTS_HINT | ⏎ edit a cell · tab cell · + add host · D doctor · X remove | ⏎ editar una celda · tab celda · + añadir equipo · D diagnóstico · X eliminar | the settings popup (daneel settings) |
| ADD_STEPS_START | add host  1 name  | añadir equipo  1 nombre  | the settings popup (daneel settings) |
| STEP_2_SSH |  › 2 ssh  |  › 2 ssh  | the settings popup (daneel settings) |
| STEP_3_DELIVER |  › 3 deliver  |  › 3 deliver  | the settings popup (daneel settings) |
| STEP_4_DOCTOR |  › 4 doctor |  › 4 diagnóstico | the settings popup (daneel settings) |
| STEP_1_NAME | 1 name  | 1 nombre  | the settings popup (daneel settings) |
| STEP_2_SSH_CUT | 2 ssh  | 2 ssh  | the settings popup (daneel settings) |
| STEP_3_DELIVER_CUT | 3 deliver  | 3 deliver  | the settings popup (daneel settings) |
| STEP_FROM_CONFIG |    ssh from ~/.ssh/config |    ssh desde ~/.ssh/config | the settings popup (daneel settings) |
| STEP_4_LINE | 4 doctor: A apply, then D · on stays off until you turn it on | 4 diagnóstico: A aplicar, luego D · queda apagado hasta que lo actives | the settings popup (daneel settings) |
| NO_OTHER_NAME | no other name in ~/.ssh/config: type one | no hay otro nombre en ~/.ssh/config: escribe uno | the settings popup (daneel settings) |
| OFFERS | offers | sugerencias | the settings popup (daneel settings) |
| KEYS_CHECK_LIVE | keys check  live · daneel keys check | revisión de teclas  en vivo · daneel keys check | the settings popup (daneel settings) |
| PENDING | pending | pendiente | the settings popup (daneel settings) |
| PENDING_COL_HEAD | pending · {0} | pendiente · {0} | the settings popup (daneel settings) |
| NOTHING_PENDING | nothing pending | nada pendiente | the settings popup (daneel settings) |
| IS_HOME_MANAGERS | {0} is Home Manager's | {0} es de Home Manager | the settings popup (daneel settings) |
| PENDING_FOOT | A apply  U revert all | A aplicar  U revertir todo | the settings popup (daneel settings) |
| APPLY_RELOADS | apply reloads · snoozes end | aplicar recarga · lo pospuesto termina | the settings popup (daneel settings) |
| RELOAD_NOW | R reload the service now | R recargar el servicio ahora | the settings popup (daneel settings) |
| WRITES_ATOMIC | writes are atomic, comments kept; a linked file is never written (exit 3) | las escrituras son atómicas, los comentarios se conservan; un archivo enlazado nunca se escribe (exit 3) | the settings popup (daneel settings) |
| EXPORT_IMPORT_BLOCK | e export… P import…<br>export: the keys section, as TOML, to a file you name<br>import: a file's keys become pending changes, as a diff; checked like keys you press | e exportar… P importar…<br>exportar: la sección de teclas, como TOML, a un archivo que nombras<br>importar: las teclas de un archivo se convierten en cambios pendientes, como un diff; se comprueban como teclas que pulsas | the settings popup (daneel settings) |
| ALIAS | alias | alias | the settings popup (daneel settings) |
| ALIAS_BLOCK | The alias is what a chip and a pill's host tag say (at most 12 columns). | El alias es lo que dicen una ficha y la etiqueta de equipo de una píldora (como máximo 12 columnas). | the settings popup (daneel settings) |
| ON_SSH_DELIVER_TITLE | on, ssh, deliver | activado, ssh, deliver | the settings popup (daneel settings) |
| ON_SSH_DELIVER_BLOCK | Off: never asked, kept in the file; set in a machine's own table, it hides a host from that machine only. Streamed needs nothing installed but its panes cannot open in a tab, and its key may run anything. | Off: nunca se pregunta, se conserva en el archivo; definido en la tabla de un equipo, oculta un equipo solo para ese equipo. Streamed no necesita nada instalado, pero sus paneles no pueden abrirse en una pestaña, y su tecla puede ejecutar cualquier cosa. | the settings popup (daneel settings) |
| ADD_HOST_TITLE | add host | añadir equipo | the settings popup (daneel settings) |
| ADD_HOST_BLOCK | Name, then ssh (offered from ~/.ssh/config, as init --detect), then deliver, then the doctor live. Nothing that grants access is automated: a key line is printed for a person to add. | Nombre, luego ssh (ofrecido desde ~/.ssh/config, como init --detect), luego deliver, luego el diagnóstico en vivo. Nada que conceda acceso se automatiza: se imprime una línea de clave para que la añada una persona. | the settings popup (daneel settings) |
| HOME_MANAGER_TITLE | home manager | home manager | the settings popup (daneel settings) |
| HOME_MANAGER_BLOCK | With hosts declared in Nix, an edit here writes the same key to local.toml (override locally) or is copied as Nix. | Con los equipos declarados en Nix, editar aquí escribe la misma clave en local.toml (sobrescribir en local) o se copia como Nix. | the settings popup (daneel settings) |
| NAME, LABEL_NAME | name | nombre | the settings popup (daneel settings) · the new session dialog (from the bar, the palette or the panel) |
| SSH | ssh | ssh | the settings popup (daneel settings) |
| DELIVER | deliver | deliver | the settings popup (daneel settings) |
| COLOUR | colour | color | the settings popup (daneel settings) |
| LAYERS_LAST_WINS | layers, last wins | capas, la última gana | the settings popup (daneel settings) |
| REMOVED | (removed) | (eliminado) | the settings popup (daneel settings) |
| DEFAULT_PAREN | (default) | (por defecto) | the settings popup (daneel settings) |
| BEING_ADDED |  + {0} being added |  + {0} añadiéndose | the settings popup (daneel settings) |
| EXPORT_PROMPT | export keys to (a file that is not there yet; ~/ is home):  | exportar teclas a (un archivo que aún no existe; ~/ es el home):  | the settings popup (daneel settings) |
| IMPORT_PROMPT | import keys from (a file; ~/ is home):  | importar teclas de (un archivo; ~/ es el home):  | the settings popup (daneel settings) |
| HINT_FIELD | ↑↓ field | ↑↓ campo | the settings popup (daneel settings) |
| HINT_SECTION | ←→ section | ←→ sección | the settings popup (daneel settings) |
| HINT_EDIT | ⏎ edit | ⏎ editar | the settings popup (daneel settings) |
| HINT_TOGGLE | space toggle | space alternar | the settings popup (daneel settings) |
| HINT_SEARCH | / search all keys | / buscar en todas las claves | the settings popup (daneel settings) |
| HINT_WAKE_COLOUR | wake, colour: not built yet | despertar, color: aún no disponible | the settings popup (daneel settings) |
| FOOT_ESC_CLOSE | esc close | esc cerrar | the settings popup (daneel settings) |
| FOOT_GO | ⏎ go · esc cancels | ⏎ ir · esc cancela | the settings popup (daneel settings) |
| FOOT_NEXT | ⏎ next · esc cancel | ⏎ siguiente · esc cancelar | the settings popup (daneel settings) |
| FOOT_SSH_NAMES | ↑↓ ssh names from ~/.ssh/config · ⏎ next · esc cancel | ↑↓ nombres ssh de ~/.ssh/config · ⏎ siguiente · esc cancelar | the settings popup (daneel settings) |
| FOOT_DELIVER | space or ↑↓ deliver · ⏎ add, off for now · joins off until the doctor passes · esc cancel | space o ↑↓ deliver · ⏎ añadir, apagado por ahora · se une apagado hasta que pase el diagnóstico · esc cancelar | the settings popup (daneel settings) |
| FOOT_DOCTOR_AGAIN | A apply · D doctor again · joins off until the doctor passes · esc cancel | A aplicar · D diagnóstico otra vez · se une apagado hasta que pase el diagnóstico · esc cancelar | the settings popup (daneel settings) |
| FOOT_TAKE_IT | ⏎ take it  tab another  ⌫ none  esc keep | ⏎ tomarla  tab otra  ⌫ ninguna  esc conservar | the settings popup (daneel settings) |
| FOOT_ANY_KEY | any key is taken, esc and ⏎ too · ctrl-c cancels | se captura cualquier tecla, también esc y ⏎ · ctrl-c cancela | the settings popup (daneel settings) |
| FOOT_KEYS_RELOAD | K keys check  e export  P import · R reload · A apply · U revert all · Z default · esc close | K revisar teclas  e exportar  P importar · R recargar · A aplicar · U revertir todo · Z por defecto · esc cerrar | the settings popup (daneel settings) |
| FOOT_KEYS | K keys check  e export  P import · A apply · U revert all · u revert · Z default · esc close | K revisar teclas  e exportar  P importar · A aplicar · U revertir todo · u revertir · Z por defecto · esc cerrar | the settings popup (daneel settings) |
| FOOT_COLOUR | type a colour, #rrggbb · ⏎ take it · esc cancels | escribe un color, #rrggbb · ⏎ tómalo · esc cancela | the settings popup (daneel settings) |
| FOOT_THEME | A apply · u revert · Z default · y copy as Nix · I explain | A aplicar · u revertir · Z por defecto · y copiar como Nix · I explicar | the settings popup (daneel settings) |
| FOOT_HOSTS | A apply · u revert field · + add host · D doctor · E override locally · esc back · close | A aplicar · u revertir campo · + añadir equipo · D diagnóstico · E sobrescribir en local · esc volver · cerrar | the settings popup (daneel settings) |
| FOOT_HOSTS_RELOAD | R reload · A apply · u revert field · + add host · D doctor · E override locally · esc back · close | R recargar · A aplicar · u revertir campo · + añadir equipo · D diagnóstico · E sobrescribir en local · esc volver · cerrar | the settings popup (daneel settings) |
| FOOT_FIELDS_RELOAD | R reload the service now · A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · esc close | R recargar el servicio ahora · A aplicar · U revertir todo · u revertir campo · Z por defecto · E sobrescribir en local · y copiar como Nix · esc cerrar | the settings popup (daneel settings) |
| FOOT_FIELDS | A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · I explain · esc close | A aplicar · U revertir todo · u revertir campo · Z por defecto · E sobrescribir en local · y copiar como Nix · I explicar · esc cerrar | the settings popup (daneel settings) |
| SEARCH_LABEL | search: {0} | buscar: {0} | the settings popup (daneel settings) |
| BROKEN_TITLE | daneel settings · the configuration does not load | ajustes de daneel · la configuración no carga | the settings popup (daneel settings) |
| BROKEN_NOTE | … (daneel config validate shows all of it) | … (daneel config validate lo muestra todo) | the settings popup (daneel settings) |
| BROKEN_FOOT | fix the file, then R reads it again · esc close | arregla el archivo, luego R lo vuelve a leer · esc cerrar | the settings popup (daneel settings) |
| HIDDEN_SETS_AFTER | {0} sets it after config.toml: change it there, or E overrides it here | {0} lo define después de config.toml: cámbialo allí, o E lo sobrescribe aquí | the settings popup (daneel settings) |
| HOST_IN_MANY_FILES | {0} is set in more than one file: remove it in each with daneel config unset | {0} está definido en más de un archivo: quítalo de cada uno con daneel config unset | the settings popup (daneel settings) |
| HOST_IN_CONFIG_D | {0} is set in config.d: change it there with daneel config set | {0} está definido en config.d: cámbialo allí con daneel config set | the settings popup (daneel settings) |
| OWN_MACHINE | {0} is this machine: on, ssh and deliver are built in; only the alias changes | {0} es este equipo: activado, ssh y deliver están integrados; solo cambia el alias | the settings popup (daneel settings) |
| MARKED_REMOVAL | {0} is marked for removal: u reverts it | {0} está marcado para eliminar: u lo revierte | the settings popup (daneel settings) |
| NOT_A_KEY | {0} is not a key: the hosts table changes it | {0} no es una clave: la tabla de equipos la cambia | the settings popup (daneel settings) |
| READ_ONLY_HERE_WHY | {0} is read-only here: {1} | {0} es de solo lectura aquí: {1} | the settings popup (daneel settings) |
| CAPTURE_REFUSED | {0}: tried {1} · {2} {3} · refused, {4} kept | {0}: se probó {1} · {2} {3} · rechazado, {4} se mantiene | the settings popup (daneel settings) |
| ALSO_KEY_OF | {0} is also the key of {1} | {0} es también la tecla de {1} | the settings popup (daneel settings) |
| NOT_WRITTEN_APPLY | {0} is not written yet: A apply, then D | {0} aún no está escrito: A aplica y luego D | the settings popup (daneel settings) |
| DOCTOR_RUNNING | a doctor is running: esc drops it | hay un diagnóstico en curso: esc lo descarta | the settings popup (daneel settings) |
| DOCTOR_OF | doctor of {0}… | diagnóstico de {0}… | the settings popup (daneel settings) |
| EVERY_CHANGE_REVERTED | every change reverted | todos los cambios revertidos | the settings popup (daneel settings) |
| DEFAULT_ALREADY | {0} is the default already | {0} ya es el valor por defecto | the settings popup (daneel settings) |
| NOT_SET_IN | {0} is not set in {1}; {2} sets it | {0} no está definido en {1}; {2} lo define | the settings popup (daneel settings) |
| NO_VALUE_TO_COPY | {0} has no value to copy: {1} | {0} no tiene valor que copiar: {1} | the settings popup (daneel settings) |
| TYPES_ONE | ⏎ types one | ⏎ escribe uno | the settings popup (daneel settings) |
| SET_NOWHERE_DEFAULT | {0}: set nowhere, the default | {0}: no definido en ningún sitio, el valor por defecto | the settings popup (daneel settings) |
| OVER |  over  |  sobre  | the settings popup (daneel settings) |
| NOTHING_TO_APPLY | nothing to apply | nada que aplicar | the settings popup (daneel settings) |
| HOST_NEEDS_NAME | a host needs a name | un equipo necesita un nombre | the settings popup (daneel settings) |
| NAME_STARTS_LT | a name cannot start with < | un nombre no puede empezar por < | the settings popup (daneel settings) |
| NAME_32_CHARS | a name has at most 32 characters | un nombre tiene como máximo 32 caracteres | the settings popup (daneel settings) |
| NAME_RULE | a name is lower-case letters, digits and -, starting with a letter or a digit | un nombre son letras minúsculas, dígitos y -, empezando por una letra o un dígito | the settings popup (daneel settings) |
| HOST_ALREADY | {0} is a host already | {0} ya es un equipo | the settings popup (daneel settings) |
| HM_WRITES | Home Manager writes {0}: add the host there, programs.daneel.settings.hosts.NAME.ssh = "ALIAS"; | Home Manager escribe {0}: añade allí el equipo, programs.daneel.settings.hosts.NAME.ssh = "ALIAS"; | the settings popup (daneel settings) |
| HOSTS_GO_INTO | hosts go into {0}, and that is not Daneel's to write here: add the host by hand | los equipos van en {0}, y eso no lo escribe Daneel aquí: añade el equipo a mano | the settings popup (daneel settings) |
| ADDING_CANCELLED | adding {0} cancelled | añadir {0} cancelado | the settings popup (daneel settings) |
| SSH_NEEDS_NAME | ssh needs a name: an alias of ~/.ssh/config or user@host | ssh necesita un nombre: un alias de ~/.ssh/config o user@host | the settings popup (daneel settings) |
| NOT_WRITTEN_DROPPED | {0} was not written: its pending changes are dropped | {0} no se escribió: sus cambios pendientes se descartan | the settings popup (daneel settings) |
| MARKED_REMOVAL_ALREADY | {0} is marked for removal already: u reverts it | {0} ya está marcado para eliminar: u lo revierte | the settings popup (daneel settings) |
| REMOVE_SELF | {0} is this machine: removes its table hosts.{0} from {1} (its alias and the rest it sets there); the machine stays{2} | {0} es este equipo: quita su tabla hosts.{0} de {1} (su alias y lo demás que define allí); el equipo se queda{2} | the settings popup (daneel settings) |
| LOSE_HOST_SHARED |  here, and other machines that share that file lose this host |  aquí, y otros equipos que comparten ese archivo pierden este equipo | the settings popup (daneel settings) |
| KEYS_WRITTEN_TO | keys written to {0}{1} | teclas escritas en {0}{1} | the settings popup (daneel settings) |
| PENDING_NOT_IN |  (pending changes are not in it: A applies them) |  (los cambios pendientes no están en él: A los aplica) | the settings popup (daneel settings) |
| APPLIED_SHOWN | applied {0}: shown the next time a popup opens | aplicado {0}: se mostrará la próxima vez que se abra un popup | the settings popup (daneel settings) |
| APPLIED_RELOAD | applied {0} · R reloads the service now (about 2 s) | aplicado {0} · R recarga el servicio ahora (unos 2 s) | the settings popup (daneel settings) |
| APPLIED | applied | aplicado | the settings popup (daneel settings) |
| WAITING_FOR_DOCTOR | waiting for the doctor of {0} to close its connection… | esperando al diagnóstico de {0} para cerrar su conexión… | the settings popup (daneel settings) |
| SERVICE_READS_AFTER | the service reads it after the reload that runs | el servicio lo leerá tras la recarga en curso | the settings popup (daneel settings) |
| RELOADING | reloading the service… (about 2 s) | recargando el servicio… (unos 2 s) | the settings popup (daneel settings) |
| SERVICE_READ_AGAIN | the service read the configuration again | el servicio volvió a leer la configuración | the settings popup (daneel settings) |
| WAITING_FOR_SERVICE | waiting for the service to read the configuration · esc leaves without it | esperando a que el servicio lea la configuración · esc sale sin ella | the settings popup (daneel settings) |
| LEFT_BEFORE_RELOAD | left before the service was reloaded: daneel client reload if it keeps its old settings | saliste antes de recargar el servicio: daneel client reload si conserva sus ajustes antiguos | the settings popup (daneel settings) |
| DANEEL_NOT_FOUND | this daneel cannot be found; run daneel client reload | no se encuentra este daneel; ejecuta daneel client reload | the settings popup (daneel settings) |
| IT_FAILED | it failed | falló | the settings popup (daneel settings) |
| NO_ANSWER_IN | no answer in {0} s | sin respuesta en {0} s | the settings popup (daneel settings) |
| DOCTOR_OK | {0} ok | {0} ok | the settings popup (daneel settings) |
| HOSTS | {0} host / {0} hosts | {0} equipo / {0} equipos | the settings popup (daneel settings) (by the count: 1 / other) |
| SEARCH_ACT | {0} match · ⏎ or ↓ to act on them / {0} matches · ⏎ or ↓ to act on them | {0} coincidencia · ⏎ o ↓ para actuar sobre ellas / {0} coincidencias · ⏎ o ↓ para actuar sobre ellas | the settings popup (daneel settings) (by the count: 1 / other) |
| SEARCH_END | {0} match · esc ends the search here / {0} matches · esc ends the search here | {0} coincidencia · esc termina la búsqueda aquí / {0} coincidencias · esc termina la búsqueda aquí | the settings popup (daneel settings) (by the count: 1 / other) |
| INCLUDED_NOT_READ | {0} included file not read / {0} included files not read | {0} archivo incluido sin leer / {0} archivos incluidos sin leer | the settings popup (daneel settings) (by the count: 1 / other) |
| APPLY_WAITS_WRONG | apply waits: {0} field is wrong / apply waits: {0} fields are wrong | aplicar espera: {0} campo incorrecto / aplicar espera: {0} campos incorrectos | the settings popup (daneel settings) (by the count: 1 / other) |
| CAPTURE_LEFT |   {0} is left with no key /   {0} are left with no key |   {0} se queda sin tecla /   {0} se quedan sin tecla | the settings popup (daneel settings) (by the count: 1 / other) |
| REMOVAL_DROPPED | {0} pending change of {1} dropped: the removal replaces it / {0} pending changes of {1} dropped: the removal replaces them | {0} cambio pendiente de {1} descartado: la eliminación lo reemplaza / {0} cambios pendientes de {1} descartados: la eliminación los reemplaza | the settings popup (daneel settings) (by the count: 1 / other) |
| IMPORTED | imported {0} key / imported {0} keys | importada {0} tecla / importadas {0} teclas | the settings popup (daneel settings) (by the count: 1 / other) |
| OTHER_ACTION_LOSE |  · {0} other action loses a key /  · {0} other actions lose a key |  · {0} otra acción pierde una tecla /  · {0} otras acciones pierden una tecla | the settings popup (daneel settings) (by the count: 1 / other) |
| OTHER_SETTING_LEFT |  · {0} other setting left out (config import takes those) /  · {0} other settings left out (config import takes those) |  · {0} otro ajuste omitido (config import los toma) /  · {0} otros ajustes omitidos (config import los toma) | the settings popup (daneel settings) (by the count: 1 / other) |
| WRONG | {0}{1} wrong / {0}{1} wrong | {0}{1} incorrecto / {0}{1} incorrectos | the settings popup (daneel settings) (by the count: 1 / other) |
| HEADER_PENDING | ●{0} pending / ●{0} pending | ●{0} pendiente / ●{0} pendientes | the settings popup (daneel settings) (by the count: 1 / other) |
| HOSTS_ABOVE | ↑ {0} host above / ↑ {0} hosts above | ↑ {0} equipo arriba / ↑ {0} equipos arriba | the settings popup (daneel settings) (by the count: 1 / other) |
| MORE_HOSTS | ↓ {0} more host / ↓ {0} more hosts | ↓ {0} equipo más / ↓ {0} equipos más | the settings popup (daneel settings) (by the count: 1 / other) |
| N_FIELDS | {0} field / {0} fields | {0} campo / {0} campos | the settings popup (daneel settings) (by the count: 1 / other) |
| PENDING_NOT_APPLIED | {0} pending, not applied: esc again leaves it, A applies it / {0} pending, not applied: esc again leaves them, A applies | {0} pendiente, sin aplicar: esc otra vez lo deja, A lo aplica / {0} pendientes, sin aplicar: esc otra vez los deja, A aplica | the settings popup (daneel settings) (by the count: 1 / other) |
| DOCTOR_OPTIONAL | {0} optional / {0} optional | {0} opcional / {0} opcionales | the settings popup (daneel settings) (by the count: 1 / other) |
| DOCTOR_CHECKS | {0} check / {0} checks | {0} comprobación / {0} comprobaciones | the settings popup (daneel settings) (by the count: 1 / other) |
| DOCTOR_NEED | {0} needs a person / {0} need a person | {0} necesita a una persona / {0} necesitan a una persona | the settings popup (daneel settings) (by the count: 1 / other) |
| ACTION_LIST | list the actions | listar las acciones | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CLIENT_BACK | back to where next came from | volver a donde estabas | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CLIENT_NEXT | the next pane that waits for somebody, on any host | el siguiente panel que espera, en cualquier equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CLIENT_RELOAD | the service reads the configuration again (a restart of the user service) | el servicio vuelve a leer la configuración (un reinicio del servicio de usuario) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_DIFF | what is configured against what the running service runs | lo configurado frente a lo que ejecuta el servicio en marcha | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_EXPLAIN | say what is configured, and where | decir qué está configurado y dónde | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_EXPORT | what the configuration sets, as TOML to carry to another machine | lo que fija la configuración, como TOML para llevarlo a otro equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_GET | one key: its value, default, file, scope and what applies it | una clave: su valor, el valor por defecto, el fichero, el ámbito y qué la aplica | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_IMPORT | every key of a file, in one checked change | cada clave de un fichero, en un solo cambio comprobado | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_LIST | every key with its value and where it comes from | cada clave con su valor y de dónde viene | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_SET | set a key in local.toml | fijar una clave en local.toml | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_UNSET | take a key out of local.toml | quitar una clave de local.toml | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_VALIDATE | check the configuration | comprobar la configuración | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| DOCTOR_RUN | check the configuration and every host | comprobar la configuración y cada equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| ERROR_LIST | list the error codes | listar los códigos de error | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| INIT_DETECT | propose a configuration | proponer una configuración | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PALETTE_SHOW | find any action, agent pane or host by a few letters, and run it | encontrar cualquier acción, panel de agente o equipo con unas pocas letras y ejecutarlo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_CLOSE | close the panel | cerrar el tablero | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_CLOSE_VIEW | close the tab that shows the pane here (a view of another machine's) | cerrar la pestaña que muestra aquí el panel (una vista del panel de otro equipo) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_CONTINUE | continue the pane's session here (not built yet) | continuar aquí la sesión del panel (aún no disponible) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_COPY_ID | copy the pane's target id (host/server/pane) | copiar el id de destino del panel (equipo/servidor/panel) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_DOWN | the next pane | el siguiente panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_EXPORT | export the pane | exportar el panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_FILTER | only show what contains a text | mostrar solo lo que contiene un texto | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_FIRST | the first pane | el primer panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_FORK | fork the pane's session here (not built yet) | bifurcar aquí la sesión del panel (aún no disponible) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_HELP | show the keys | mostrar las teclas | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_HOST | the menu of the pane's host | el menú del equipo del panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_LAST | the last pane | el último panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_MENU | the menu of the selected pane | el menú del panel seleccionado | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_MISSED | the notifications that were missed, in place of the queue | los avisos perdidos, en lugar de la cola | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_MOVE | move the pane to another machine (not built yet) | mover el panel a otro equipo (aún no disponible) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_NEW | a new session on the selected row's host, in its folder | una sesión nueva en el equipo de la fila seleccionada, en su carpeta | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_NEXT_GROUP | the first pane of the next machine | el primer panel del siguiente equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_OPEN | open the pane | abrir el panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PAGE_DOWN | a page down | una página abajo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PAGE_UP | a page up | una página arriba | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PEEK | a glance at the pane, read-only, no tab | un vistazo al panel, solo lectura, sin pestaña | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PREV_GROUP | the first pane of the machine before | el primer panel del equipo anterior | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_RENAME | rename the pane's tab (this machine's) | renombrar la pestaña del panel (la de este equipo) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_SEEN | a pane that is done no longer waits | un panel terminado ya no espera | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_SHOW | show every machine's panes and pick one | los paneles de cada equipo, para elegir uno | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_SNOOZE | an ask off the queue for 15 minutes, or back on it | posponer una pregunta durante 15 minutos o reactivarla | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_STATE | only show what asks, failed, is done or works | solo: pregunta, error, hecho o en curso | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_UNDO | the last snooze, seen or rename done in the panel, for 30 s | deshacer lo último pospuesto, visto o renombrado en el tablero, en los 30 s siguientes | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_UP | the pane before | el panel anterior | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_VIEW | a view of the pane whose keys reach nothing there (i types into it) | una vista del panel donde tus teclas no llegan (con i escribes en él) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_WAKE | wake the pane's host (not built yet) | despertar el equipo del panel (aún no disponible) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SESSION_LIST | list the tmux panes of every host | listar los paneles de tmux de cada equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SESSION_NEW | a tmux window in a folder of a host, with an agent or a shell | ventana tmux en una carpeta de un equipo: agente o shell | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SETTINGS_SHOW | every key, where it comes from, pending changes and Apply | cada clave, de dónde viene, los cambios pendientes y Apply | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| NOTHING_ELSE_WAITS | nothing else waits for you | nada más te espera | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOWHERE | no place to go back to · the chain starts at the next jump | no hay adónde volver · la cadena empieza en el siguiente salto | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_TITLE | peek {0}  | vistazo {0}  | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| COUNTS_HEAD | needs you | te necesita | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOTHING_WAITS | nothing waits | nada espera | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NONE_IS_DONE | none is done | ninguno está hecho | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NONE_ASKS | none asks | ninguno pregunta | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PANEL | Panel | Tablero | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| ONLY_ASKS | Only what asks | Solo lo que pregunta | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| BACK_ITEM | Back | Volver | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| MARK_ALL_DONE_SEEN | Mark all done seen | Marcar todo lo hecho como visto | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| MARK_ALL_DONE_SEEN_COUNT | Mark all done seen ({0}) | Marcar todo lo hecho como visto ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| SNOOZE_ALL_ASKS | Snooze all asks | Posponer todas las preguntas | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| SNOOZE_ALL_ASKS_COUNT | Snooze all asks ({0}) | Posponer todas las preguntas ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| UNSNOOZE_ALL_COUNT | Unsnooze all ({0}) | Reactivar todas ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOTIFICATIONS | Notifications… | Avisos… | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NOTIFICATIONS_COUNT | Notifications… ({0}) | Avisos… ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| WHAT_TO_DO_TITLE | what to do | qué hacer | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_KEYS_OPEN |  · ⏎ open · esc |  · ⏎ abrir · esc | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_KEYS_VIEW |  · ⏎ open · v view only · esc |  · ⏎ abrir · v solo ver · esc | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| PEEK_LIVE |  · live, read-only |  · en vivo, solo lectura | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| SETUP_TITLE | setup | configuración | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| NEW_SESSION_TITLE, NEW_TITLE | new session | nueva sesión | the bar's tmux menus (daneel menu) and the words own.rs draws in them · the new session dialog (from the bar, the palette or the panel) |
| EXPORT_MENU_TITLE | export {0} · {1} as | exportar {0} · {1} como | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| COMMAND_PALETTE_ITEM | Command palette | Paleta de órdenes | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| KEYS_AND_HELP | Keys and help | Teclas y ayuda | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| ADD_A_HOST | Add a host… | Añadir un equipo… | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| CONFIG_DOES_NOT_LOAD |  · the configuration does not load |  · la configuración no carga | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| CONFIG_DOES_NOT_LOAD_TITLE | daneel · the configuration does not load | daneel · la configuración no carga | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| ALIAS_PROMPT | alias of {0} (empty: the name): | alias de {0} (vacío: el nombre): | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| HOST_TITLE | {0} — {1} | {0} — {1} | the bar's tmux menus (daneel menu) and the words own.rs draws in them |
| BAR_TITLE | daneel{0} · {1} host, {2} online / daneel{0} · {1} hosts, {2} online | daneel{0} · {1} equipo, {2} en línea / daneel{0} · {1} equipos, {2} en línea | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / other) |
| WORKING_PIECE |  · {0} working /  · {0} working |  · {0} en curso /  · {0} en curso | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / other) |
| SNOOZED_PIECE |  · {0} snoozed /  · {0} snoozed |  · {0} pospuesto /  · {0} pospuestos | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / other) |
| COUNTS_ASKS, BACK_ASKS | {0} asks / {0} asks | {0} pregunta / {0} preguntas | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / other) · desktop notifications (by the count: 1 / other) |
| COUNTS_ERRORS, BACK_ERRORS | {0} error / {0} error | {0} error / {0} errores | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / other) · desktop notifications (by the count: 1 / other) |
| COUNTS_DONE, BACK_DONE | {0} done / {0} done | {0} hecho / {0} hechos | the bar's tmux menus (daneel menu) and the words own.rs draws in them (by the count: 1 / other) · desktop notifications (by the count: 1 / other) |
| ONLY_FROM_CLIENT_HERE | only from a tmux client of this machine | solo desde un cliente tmux de este equipo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| DANEEL_CLIENT_NOT_SET | DANEEL_CLIENT is not set: whose popup is this? | DANEEL_CLIENT no está definido: ¿de quién es este popup? | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_CLIENT_GONE | that tmux client is gone | ese cliente tmux ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| PANE_OF_ANOTHER_SERVER | that pane is of another tmux server | ese panel es de otro servidor tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| AGENT_SENT_SHOW_INSTALL | its agent is sent along with every call: to show a pane it has to be installed there · install the agent on that host and set deliver = "installed" | su agente va con cada llamada: para mostrar un panel tiene que estar instalado allí · instala el agente en ese equipo y pon deliver = "installed" | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| CANNOT_TELL_WHERE_DANEEL_IS | cannot tell where daneel is | no se puede saber dónde está daneel | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_CANNOT_BE_OPENED | the tab cannot be opened | no se puede abrir la pestaña | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| NO_FILE_TO_PASS_THROUGH | no file to pass it through | no hay archivo por el que pasarlo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_DID_NOT_TAKE_IT | tmux did not take it | tmux no lo aceptó | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_DID_NOT_ANSWER | tmux did not answer | tmux no respondió | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_CHANGED_SINCE | its tab has changed since: left as it is | su pestaña ha cambiado desde entonces: se deja como está | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| IT_IS_NO_VIEW | it is no view | no es una vista | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_GONE | that tab is gone | esa pestaña ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_IS_CLOSED | the view is closed | la vista está cerrada | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_CLOSED_BY_HANGUP | the view is closed by a hangup: a hook of yours may have run there | la vista se ha cerrado colgando la conexión: puede que allí se haya ejecutado un hook tuyo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| CHANGED_SINCE_LEFT | it has changed since: left as it is | ha cambiado desde entonces: se deja como está | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| WINDOW_IS_AT_NUMBER | WINDOW is @ and its number | WINDOW es @ y su número | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_NOTHING_DONE | that tab has nothing done to mark seen | esa pestaña no tiene nada hecho que marcar como visto | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_DOES_NOT_SAY_PANE | that view does not say which pane it shows | esa vista no dice qué panel muestra | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| VIEW_MACHINE_NOT_ANOTHER | that view's machine is not another one of this configuration | el equipo de esa vista no es otro de los de esta configuración | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| WINDOW_DOES_NOT_SAY_PANE | that window does not say which pane it is | esa ventana no dice qué panel es | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| MACHINE_HAS_NO_NAME | this machine has no name in the configuration (self.name) | este equipo no tiene nombre en la configuración (self.name) | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TAB_MACHINE_NOT_IN_CONFIG | that tab's machine is not in this configuration | el equipo de esa pestaña no está en esta configuración | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| BAR_HAS_NO_MENUS | this bar has no Daneel menus: reload the tmux configuration | esta barra no tiene los menús de Daneel: recarga la configuración de tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| CLIENT_GONE | that client is gone | ese cliente ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| SERVICE_DOES_NOT_KNOW_HOST | the service does not know that host | el servicio no conoce ese equipo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| TMUX_DID_NOT_OPEN_DIALOG | tmux did not open the dialog: {0} | tmux no abrió el diálogo: {0} | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| HOME_IS_NOT_SET | HOME is not set | HOME no está definido | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line |
| FIRST_RUN_TITLE | first run · step {0} of 5 | primer uso · paso {0}/5 | first-run setup (daneel init, or the panel's first start) |
| FIRST_RUN_TITLE_ON | first run on {0} · step {1} of 5 | primer uso en {0} · paso {1}/5 | first-run setup (daneel init, or the panel's first start) |
| STEP_MACHINE | this machine | este equipo | first-run setup (daneel init, or the panel's first start) |
| STEP_HOSTS | hosts to watch | equipos | first-run setup (daneel init, or the panel's first start) |
| STEP_CHECK | check them | comprobar | first-run setup (daneel init, or the panel's first start) |
| STEP_PRESET | keys preset | preajuste | first-run setup (daneel init, or the panel's first start) |
| STEP_WRITE | write | guardar | first-run setup (daneel init, or the panel's first start) |
| R_CHANGES_IT | r changes it | r lo cambia | first-run setup (daneel init, or the panel's first start) |
| LINE_HOSTS | from ~/.ssh/config · each one on is polled every {0} s | de ~/.ssh/config · se consultan cada {0} s | first-run setup (daneel init, or the panel's first start) |
| LINE_CHECK | daneel doctor on what you ticked | daneel doctor sobre lo marcado | first-run setup (daneel init, or the panel's first start) |
| LINE_WRITE | config.toml (shared) + local.toml (this machine) | config.toml (común) + local.toml (este equipo) | first-run setup (daneel init, or the panel's first start) |
| AS_CONFIGURED | as configured | del archivo | first-run setup (daneel init, or the panel's first start) |
| FROM_HOSTNAME | from the hostname | del nombre de host | first-run setup (daneel init, or the panel's first start) |
| GIVES_ONE | r gives it one | r le pone uno | first-run setup (daneel init, or the panel's first start) |
| TYPED | typed | a mano | first-run setup (daneel init, or the panel's first start) |
| NAME_PROMPT | name: {0}█ | nombre: {0}█ | first-run setup (daneel init, or the panel's first start) |
| NAME_CHARS | a name is 1 to 32 of a-z, 0-9 and -, starting with a letter or digit | un nombre: de 1 a 32 de a-z, 0-9 y -, empieza por letra o cifra | first-run setup (daneel init, or the panel's first start) |
| NO_SSH_HOST | no host in ~/.ssh/config: add one later with daneel config set hosts.NAME.ssh ALIAS | sin equipos en ~/.ssh/config: añade uno con daneel config set hosts.NAME.ssh ALIAS | first-run setup (daneel init, or the panel's first start) |
| LEFT_OUT | left out | excluido | first-run setup (daneel init, or the panel's first start) |
| WHY_THIS_MACHINE_BY_NAME | this machine, by name | este equipo (nombre) | first-run setup (daneel init, or the panel's first start) |
| WHY_GIT | not a host name here | aquí no es un equipo | first-run setup (daneel init, or the panel's first start) |
| NOT_READ_FILES | {0} included, not read | sin leer: {0} | first-run setup (daneel init, or the panel's first start) |
| ADD_ITS | add its hosts by hand | equipos: a mano | first-run setup (daneel init, or the panel's first start) |
| ADD_THEIR | add their hosts by hand | equipos: a mano | first-run setup (daneel init, or the panel's first start) |
| NOTHING_TICKED | nothing ticked: only this machine is watched | nada marcado: solo se vigila este equipo | first-run setup (daneel init, or the panel's first start) |
| CHECK_OK | {0} agent {1} · tmux {2} | {0} agente {1}, tmux {2} | first-run setup (daneel init, or the panel's first start) |
| AFTER_A_FAILURE | C checks again · ⏎ goes on: a host that failed stays on and shows ⚠ in the bar | C comprobar · ⏎ seguir: un equipo que falla sigue activo, con ⚠ en la barra | first-run setup (daneel init, or the panel's first start) |
| WOULD_BECOME | {0} would become: | {0} quedaría así: | first-run setup (daneel init, or the panel's first start) |
| ADD_THERE | {0}: what to add there instead | {0}: qué añadir allí | first-run setup (daneel init, or the panel's first start) |
| NIX_ADD | add to programs.daneel.settings, then home-manager switch: | añade a programs.daneel.settings y home-manager switch: | first-run setup (daneel init, or the panel's first start) |
| KEYS_1 | ⏎ next step  r changes the name  esc leave · nothing is written | ⏎ seguir  r cambiar nombre  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| KEYS_2 | space tick  ↑↓ move  ⏎ next step  ← back  esc leave · nothing is written | space marcar  ↑↓ mover  ⏎ seguir  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| KEYS_3 | C checks again  ⏎ next step  ← back  esc leave · nothing is written | C comprobar  ⏎ seguir  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| KEYS_4 | ↑↓ pick  ⏎ next step  ← back  esc leave · nothing is written | ↑↓ elegir  ⏎ seguir  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| KEYS_5 | ⏎ write it  ← back  esc leave · nothing is written | ⏎ guardar  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| CHECKING | checking… (esc leaves; nothing is written) | comprobando… (esc: salir, sin guardar) | first-run setup (daneel init, or the panel's first start) |
| HM_CLOSES | ⏎ closes: the hosts go where the lines above say | ⏎ cerrar: equipos según las líneas de arriba | first-run setup (daneel init, or the panel's first start) |
| HM_WRITES_LOCAL | ⏎ writes local.toml and closes: the hosts go where the lines above say | ⏎ guardar local.toml y cerrar: equipos según las líneas de arriba | first-run setup (daneel init, or the panel's first start) |
| STILL_OFF |  · still off where another file says so: {0} |  · otro archivo deja apagado: {0} | first-run setup (daneel init, or the panel's first start) |
| NOT_READ | {0} included file not read / {0} included files not read | {0} archivo sin leer / {0} archivos sin leer | first-run setup (daneel init, or the panel's first start) (by the count: 1 / other) |
| WRITTEN | configuration written · {0} host on · {1} / configuration written · {0} hosts on · {1} | configuración guardada · {0} equipo activo · {1} / configuración guardada · {0} equipos activos · {1} | first-run setup (daneel init, or the panel's first start) (by the count: 1 / other) |
| LABEL_FOLDER | folder | carpeta | the new session dialog (from the bar, the palette or the panel) |
| LABEL_PROGRAM | program | programa | the new session dialog (from the bar, the palette or the panel) |
| LABEL_THEN | then | después | the new session dialog (from the bar, the palette or the panel) |
| NEW_HOST_AUTH | {0} needs you to fix its connection | {0}: arregla su conexión | the new session dialog (from the bar, the palette or the panel) |
| NO_HOST_NAMED | no host "{0}" in the configuration | "{0}": equipo no configurado | the new session dialog (from the bar, the palette or the panel) |
| NOT_NOW | not now | aún no | the new session dialog (from the bar, the palette or the panel) |
| TAB_COMPLETES | tab completes, on {0} | tab completa, en {0} | the new session dialog (from the bar, the palette or the panel) |
| RECENT_FIRST | recent on {0} first | recientes de {0} | the new session dialog (from the bar, the palette or the panel) |
| THEN_DIR | , then {0}'s {1} | , luego {1} de {0} | the new session dialog (from the bar, the palette or the panel) |
| OVER_SSH | ; read over your ssh | ; se lee por tu ssh | the new session dialog (from the bar, the palette or the panel) |
| NOT_ON_PATH | not on {0}'s PATH | no en el PATH de {0} | the new session dialog (from the bar, the palette or the panel) |
| FOLDERS_NAME | the folder's name;  | nombre de carpeta;  | the new session dialog (from the bar, the palette or the panel) |
| NEW_NAME_TAKEN | "{0}" is taken on {1} | "{0}" ya está en {1} | the new session dialog (from the bar, the palette or the panel) |
| GO_TO_IT | go to it | ir allí | the new session dialog (from the bar, the palette or the panel) |
| OPEN_AS_VIEW | open it here as a view tab | abrirla aquí como vista | the new session dialog (from the bar, the palette or the panel) |
| LEAVE_RUNNING | leave it running there | dejarla en marcha allí | the new session dialog (from the bar, the palette or the panel) |
| WORKTREE | [ ] in a new git worktree · later: it writes to the repository | [ ] en un git worktree nuevo · más tarde: escribe en el repo | the new session dialog (from the bar, the palette or the panel) |
| NO_HOST_CONFIGURED | no host is configured · daneel init --detect | no hay equipos · daneel init --detect | the new session dialog (from the bar, the palette or the panel) |
| NEW_KEYS | ⏎ create  tab next field  ↑↓ pick  ←→ host, program  esc cancel | ⏎ crear  tab campo  ↑↓ elegir  ←→ equipo, programa  esc salir | the new session dialog (from the bar, the palette or the panel) |
| ASKING | asking {0}… | leyendo {0}… | the new session dialog (from the bar, the palette or the panel) |
| MORE_FOLDERS | more folders there than are listed | hay más carpetas que las listadas | the new session dialog (from the bar, the palette or the panel) |
| CREATING_ON | creating on {0} | creando en {0} | the new session dialog (from the bar, the palette or the panel) |
| CREATING_BUSY | creating on {0}… (it is not stopped by esc) | creando en {0}… (esc no lo detiene) | the new session dialog (from the bar, the palette or the panel) |
| WINDOW_MADE | tmux window {0} "{1}" in {2} | ventana {0} "{1}" en {2} | the new session dialog (from the bar, the palette or the panel) |
| STARTED | {0} started | {0} arrancado | the new session dialog (from the bar, the palette or the panel) |
| CREATED_ON | {0} · created on {1} | {0} · creada en {1} | the new session dialog (from the bar, the palette or the panel) |
| GOING_THERE | going there… | yendo allí… | the new session dialog (from the bar, the palette or the panel) |
| OPENING_VIEW | opening the view tab… | abriendo la vista… | the new session dialog (from the bar, the palette or the panel) |
| NO_SERVER_ID | its tmux said no server id | su tmux no dio ningún id de servidor | the new session dialog (from the bar, the palette or the panel) |
| NOT_OPENED_HERE |  · not opened here: {0} |  · no se abrió aquí: {0} | the new session dialog (from the bar, the palette or the panel) |
| ESC_CLOSES | esc closes | esc cierra | the new session dialog (from the bar, the palette or the panel) |
| MARKING_SEEN_ON | marking seen on {0}… | marcando en {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| RENAMING_ON | renaming on {0}… | renombrando en {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNDOING_ON | undoing on {0}… | deshaciendo en {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| NOT_UNDONE_CHANGED | not undone: it has changed since: left as it is | no deshecho: ha cambiado, se queda así | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| NOT_UNDONE_TAB_CHANGED | not undone: its tab has changed since: left as it is | no deshecho: su pestaña ha cambiado, se queda así | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| EXPORTING | exporting… | exportando… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| COPYING | copying… | copiando… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| BUFFER_ONLY | in a tmux buffer only, no client to copy it to ({0}) | solo en un búfer tmux, sin cliente ({0}) | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| TRYING_NOW | trying {0} now | probando {0} ahora | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| HIDDEN_FROM_BAR | hidden from this bar | oculto en esta barra | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| SHOWN_IN_BAR | shown in this bar | visible en esta barra | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_PANEL | daneel panel · the configuration does not load | tablero de daneel · la configuración no carga | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_PALETTE | daneel palette · the configuration does not load | paleta de daneel · la configuración no carga | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_KEYS | R read it again · S settings · esc close | R releer · S ajustes · esc cerrar | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNLOADED_KEYS_BARE | R read it again · esc close | R releer · esc cerrar | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| MISSED | missed | perdidos | the panel's own words (title, search, list, headings, footer, preview) |
| MISSED_COUNT | missed · {0} | perdidos · {0} | the panel's own words (title, search, list, headings, footer, preview) |
| NOTHING_MISSED | nothing missed | nada perdido | the panel's own words (title, search, list, headings, footer, preview) |
| GONE_AFTER | {0} · gone | {0} · fuera | the panel's own words (title, search, list, headings, footer, preview) |
| NOW_AFTER | {0} · now {1} | {0} · ya {1} | the panel's own words (title, search, list, headings, footer, preview) |
| WHY_RECONNECTING | is reconnecting | se reconecta | the panel's own words (title, search, list, headings, footer, preview) |
| WHY_NEEDS_A_PERSON | needs a person | necesita a una persona | the panel's own words (title, search, list, headings, footer, preview) |
| WHY_NOT_KNOWN_YET | is not known yet | aún no se conoce | the panel's own words (title, search, list, headings, footer, preview) |
| HOST_WHY_SEARCHED | {0} {1}: its last snapshot was searched. | {0} {1}: se buscó en su última captura. | the panel's own words (title, search, list, headings, footer, preview) |
| ANYWHERE | anywhere | en cualquier parte | the panel's own words (title, search, list, headings, footer, preview) |
| ON_HOST | on {0} | en {0} | the panel's own words (title, search, list, headings, footer, preview) |
| ONLY_NONE_OF_ALL | only · 0 of {0} · {1} {2} · all shows every state | solo · 0 de {0} · {1} {2} · todo muestra todos los estados | the panel's own words (title, search, list, headings, footer, preview) |
| NOTHING_MATCHES_HERE | nothing matches | nada coincide | the panel's own words (title, search, list, headings, footer, preview) |
| KEYS_WORK_ON_LIST | keys work on the list too | teclas válidas en la lista | the panel's own words (title, search, list, headings, footer, preview) |
| TOO_SMALL | too small: {0}×{1} · daneel needs {2}×{3} · esc closes | demasiado pequeño: {0}×{1} · daneel necesita {2}×{3} · esc cierra | the panel's own words (title, search, list, headings, footer, preview) |
| NOT_READ_HOSTS | {0} host not read / {0} hosts not read | {0} equipo sin leer / {0} equipos sin leer | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
| NEED_YOU_COUNT | {0} needs you / {0} need you | {0} te necesita / {0} te necesitan | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
| HOSTS_ONLY |  · {0} host /  · {0} hosts |  · {0} equipo /  · {0} equipos | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
| HOSTS_AND_ONLINE |  · {0} host · {1} online /  · {0} hosts · {1} online |  · {0} equipo · {1} en línea /  · {0} equipos · {1} en línea | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
| SEARCHED_ON | Searched host, tab, folder, program, state and title on {0} host. / Searched host, tab, folder, program, state and title on {0} hosts. | Se buscó equipo, pestaña, carpeta, programa, estado y título en {0} equipo. / Se buscó equipo, pestaña, carpeta, programa, estado y título en {0} equipos. | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
| TABS_NO_AGENT | {0} tab · no agent in it / {0} tabs · no agent in them | {0} pestaña · sin agente / {0} pestañas · sin agente | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
| LAST_LINES |  · last {0} lines /  · last {0} lines |  · última {0} línea /  · últimas {0} líneas | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
| LAST_LINES_CHOSEN |  · last {0} lines, as it was when chosen /  · last {0} lines, as it was when chosen |  · última {0} línea, como estaba al elegirla /  · últimas {0} líneas, como estaban al elegirlas | the panel's own words (title, search, list, headings, footer, preview) (by the count: 1 / other) |
