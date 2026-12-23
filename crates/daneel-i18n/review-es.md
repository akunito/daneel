# Daneel's interface in Spanish: the list to review

Generated from crates/daneel-i18n (`DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n`); do not edit. Write corrections beside it, by id.

## Questions for the reviewer

1. "pane" (a tmux pane) and "panel" (Daneel's panel) were both "panel", and README.es.md uses "panel" for both: for a pane ("el panel activo de esa ventana", "los paneles de tmux") and for Daneel's panel ("Panel — prefijo g", "El panel (`daneel panel`)", about 25 lines). Proposal, used meanwhile: a pane stays "panel"; Daneel's panel becomes "tablero", so that no text names both with one word. It costs those README lines; the command stays `daneel panel`.
2. One action, one word in every surface: the glossary below, held by a test (a text whose English names the thing uses its word). Two words changed so that none names two things: unsnooze is "reactivar" (README.es.md uses "reanudar" for resuming a session on another machine), respawn is "relanzar" ("reiniciar" is a reboot there).
3. kill and close pane: tmux's prefix table says "kill pane" (matar panel) where the pane menu says "Close pane" (cerrar panel) for the same pane gone (Kill in a pill's menu and Close pane both ask first when something would be lost: README.es.md). Proposal: the prefix table's English becomes "close pane" too, so both read "cerrar panel"; kill stays for a tab ("matar pestaña").
4. Peek: the menus say "Vistazo" (a noun), README.es.md and docs/concepts.es.md say "ojear". Proposal: Vistazo, and the docs follow.

## One word per thing (glossary.rs)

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

## The texts

| id | en | es | where |
|---|---|---|---|
| OPEN_HERE | Open here | Abrir aquí | row menu (panel: . or right click on a row) |
| VIEW_ONLY | View only | Solo ver | row menu (panel: . or right click on a row) |
| PEEK | Peek | Vistazo | row menu (panel: . or right click on a row): the item that shows the pane live in a popup, read-only (a noun) |
| MOVE_TO | Move to ▸ | Mover a ▸ | row menu (panel: . or right click on a row) |
| FORK_HERE | Fork here… | Bifurcar aquí… | row menu (panel: . or right click on a row) |
| CONTINUE_HERE | Continue here | Continuar aquí | row menu (panel: . or right click on a row) |
| RENAME | Rename… | Renombrar… | row menu (panel: . or right click on a row) |
| MARK_SEEN | Mark seen | Marcar visto | row menu (panel: . or right click on a row) |
| UNSNOOZE | Unsnooze | Reactivar | row menu (panel: . or right click on a row) |
| SNOOZE | Snooze {0} m | Posponer {0} min | row menu (panel: . or right click on a row): {0}: minutes |
| EXPORT_AS | Export as ▸ | Exportar como ▸ | row menu (panel: . or right click on a row) |
| EXPORT | Export | Exportar | row menu (panel: . or right click on a row): before ": why", when an export cannot start |
| COPY_TARGET_ID | Copy target id | Copiar id de destino | row menu (panel: . or right click on a row) |
| HOST | Host {0} ▸ | Equipo {0} ▸ | row menu (panel: . or right click on a row): {0}: the host as shown |
| WAKE | Wake {0} | Despertar {0} | row menu (panel: . or right click on a row): {0}: the host as shown |
| CLOSE_VIEW | Close view | Cerrar vista | row menu (panel: . or right click on a row) |
| NOT_BUILT | not built yet | aún no disponible | row menu (panel: . or right click on a row): beside an item that does nothing yet, dim |
| SAVED_TO | saved to  | se guarda en  | row menu (panel: . or right click on a row): the line under the export items, before the folder |
| NO_SERVER | no tmux server answers there | allí no responde ningún servidor tmux | row menu (panel: . or right click on a row): why an item is dim: the host answers but has no tmux server |
| IS_OFF | {0} is off | {0} está apagado | row menu (panel: . or right click on a row): {0}: the host |
| IS_RECONNECTING | {0} is reconnecting | {0}: reconectando | row menu (panel: . or right click on a row): {0}: the host |
| MUST_FIX | {0}: a person must fix it | {0}: necesita que intervengas | row menu (panel: . or right click on a row): {0}: the host |
| IS_ONLINE | {0} is online | {0} está en línea | row menu (panel: . or right click on a row): {0}: the host |
| THIS_DOES_NOT_ANSWER | this machine does not answer | este equipo no responde | row menu (panel: . or right click on a row) |
| ONLY_HERE_SO_FAR | so far only on this machine | de momento solo en este equipo | row menu (panel: . or right click on a row) |
| RUNS_HERE | it runs here: Enter goes to it | se ejecuta aquí: Intro va a él | row menu (panel: . or right click on a row) |
| TYPING_VIEW_OPEN | a view to type into is open for it: Enter goes to it | ya tiene abierta una vista para escribir: Intro te lleva a ella | row menu (panel: . or right click on a row) |
| AGENT_SENT_SHOW | its agent is sent along with every call: to show a pane it has to be installed there | su agente va con cada llamada: para mostrar un panel tiene que estar instalado allí | row menu (panel: . or right click on a row) |
| AGENT_SENT_CHANGE | its agent is sent along with every call: to change a pane there it has to be installed there | su agente va con cada llamada: para cambiar un panel allí tiene que estar instalado allí | row menu (panel: . or right click on a row) |
| NOT_DONE | it is not done | no ha terminado | row menu (panel: . or right click on a row): why Mark seen is dim: the agent has not finished |
| DOES_NOT_ASK | it does not ask | no pregunta nada | row menu (panel: . or right click on a row): why Snooze is dim: the agent asks nothing |
| NO_VIEW_RUNS_HERE | it is no view: it runs here | no es una vista: se ejecuta aquí | row menu (panel: . or right click on a row) |
| NOT_OPEN_HERE | not open here | no está abierto aquí | row menu (panel: . or right click on a row): why Close view is dim: no view of that pane is open on this machine |
| MACHINE_YOU_ARE_ON | it is the machine you are on | es el equipo en el que estás | row menu (panel: . or right click on a row) |
| NO_WAKE_ADDRESS | no wake address | sin dirección WoL | row menu (panel: . or right click on a row): WoL: Wake-on-LAN, as README.es.md names it; the long forms were cut at 45 columns |
| NOTHING_SELECTED | nothing is selected | no hay nada seleccionado | row menu (panel: . or right click on a row): said at the bottom when a key needs a row and none is selected |
| PANE_GONE | that pane is gone | ese panel ya no existe | row menu (panel: . or right click on a row): said at the bottom when the selected pane has closed meanwhile |
| PLAIN_TEXT | Plain text · the pane | Texto plano · el panel | row menu (panel: . or right click on a row) |
| MARKDOWN_TRANSCRIPT | Markdown transcript | Transcripción en Markdown | row menu (panel: . or right click on a row) |
| REBUILT_SCREEN | Rebuilt screen · its colours | Pantalla reconstruida · sus colores | row menu (panel: . or right click on a row) |
| VIEW_IN_TAB | View it in a tab | Verlo en pestaña | row menu (panel: . or right click on a row): as wide as the English: at 45 columns the label column is no wider (the export submenu) |
| COPY_MARKDOWN | Copy as Markdown | Copiar como Markdown | row menu (panel: . or right click on a row) |
| PANEL_FOR | Panel for {0} | Tablero de {0} | row menu (panel: . or right click on a row): {0}: the host |
| NEW_SESSION_ON | New session on {0}… | Nueva sesión en {0}… | row menu (panel: . or right click on a row): {0}: the host |
| NOT_ONLINE | not online | no está en línea | row menu (panel: . or right click on a row): why New session is dim in the Host submenu |
| WHAT_TO_DO | What to do… | Qué hacer… | row menu (panel: . or right click on a row) |
| RETRY_NOW | Retry now | Reintentar ahora | row menu (panel: . or right click on a row) |
| DOCTOR | Doctor | Diagnóstico | row menu (panel: . or right click on a row): the Host submenu's item that checks the connection to that host |
| RENAME_ALIAS | Rename (alias)… | Renombrar (alias)… | row menu (panel: . or right click on a row) |
| SHOW_IN_BAR | Show in bar | Mostrar en la barra | row menu (panel: . or right click on a row) |
| HIDE_FROM_BAR | Hide from bar | Ocultar de la barra | row menu (panel: . or right click on a row) |
| SETTINGS_FOR | Settings for {0}… | Ajustes de {0}… | row menu (panel: . or right click on a row): {0}: the host |
| EXPORT_TITLE |  export {0} · {1} as  |  exportar {0} · {1} como  | row menu (panel: . or right click on a row): the export submenu's title: {0} the host, {1} the tab a tab's name makes it any width: cut at its end, it keeps what it exports and of which host |
| HERE | here | aquí | row menu (panel: . or right click on a row): the Host submenu's title, after the host: its state (this machine) |
| ONLINE | online | en línea | row menu (panel: . or right click on a row): the Host submenu's title, after the host: its state |
| RECONNECTING | reconnecting | reconectando | row menu (panel: . or right click on a row): the Host submenu's and the row menu's title, after the host or pane: its state |
| PERSON_MUST_FIX | a person must fix it | necesita que intervengas | row menu (panel: . or right click on a row): the Host submenu's and the row menu's title: its state (a login or key needs you) |
| OFF | off | apagado | row menu (panel: . or right click on a row): the Host submenu's and the row menu's title: its state (the host does not answer) |
| SNOOZED | snoozed | pospuesto | row menu (panel: . or right click on a row): the row menu's title, after the pane: it is snoozed |
| ITEM_WHY | {0}: {1} | {0}: {1} | row menu (panel: . or right click on a row): "label: why", when an item cannot be done (both are texts of this table); one text, so that a language can order them its way |
| DO_IT | do it | ejecutar | row menu (panel: . or right click on a row): the footer while the menu is open: ⏎ … |
| CHOOSE | choose | elegir | row menu (panel: . or right click on a row): the footer while the menu is open: ↑↓ … |
| BACK_TO_LIST | back to the list | a la lista | row menu (panel: . or right click on a row): the footer while the menu is open: esc … |
| BACK_TO_MENU | back to the menu | al menú | row menu (panel: . or right click on a row): the footer while a submenu is open: esc … |
| EVERY_LIST | every list and menu | todas las listas y menús | help (panel: ?) |
| FIND | find | buscar | help (panel: ?) |
| A_SESSION | a session | una sesión | help (panel: ?) |
| A_HOST | a host · daneel | un equipo · daneel | help (panel: ?) |
| COPY_MODE_TITLE | copy mode · on a selection | modo copia · sobre una selección | help (panel: ?) |
| A_VIEWER | a viewer | un visor | help (panel: ?) |
| PREFIX_KEY | prefix {0} · anywhere | prefijo {0} · en cualquier parte | help (panel: ?): {0}: the prefix key, as tmux reports it |
| PREFIX_ANYWHERE | prefix · anywhere | prefijo · en cualquier parte | help (panel: ?) |
| YOURS | yours and your plugins, shown so nothing collides | tus teclas y las de tus plugins, para que no choquen | help (panel: ?) |
| MOVE | move | mover | help (panel: ?) |
| FIRST_LAST | first · last | primero · último | help (panel: ?) |
| OTHER_HOST | other host | otro equipo | help (panel: ?) |
| DO_IT_OPEN_HERE | do it · open here | ejecutar · abrir aquí | help (panel: ?) |
| CLOSE_BACK | close, back · C-c | cerrar, atrás · C-c | help (panel: ?) |
| CLOSE_BACK_ESC | close, back · {0}, C-c | cerrar, atrás · {0}, C-c | help (panel: ?): {0}: the other close keys, joined with ", " (esc is written first) |
| FILTER | filter | filtrar | help (panel: ?) |
| MENU_OF_THIS_ROW | menu of this row | menú de esta fila | help (panel: ?) |
| COMMAND_PALETTE | command palette | paleta de órdenes | help (panel: ?) |
| PICK_A_HOST | pick a host, pane, link… | elegir equipo, panel… | help (panel: ?): the help's words column is 27 cells at its narrowest (three columns of 38, a key column of 10): written for it |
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
| RENAME_KEY | rename | renombrar | help (panel: ?) |
| MARK_SEEN_KEY | mark seen | marcar visto | help (panel: ?) |
| SNOOZE_M | snooze {0} m · unsnooze | posponer {0} min · reactivar | help (panel: ?): {0}: minutes |
| EXPORT_AS_HELP | export as ▸ | exportar como ▸ | help (panel: ?) |
| COPY_KEY | copy | copiar | help (panel: ?) |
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
| RETRY_NOW_HELP | Retry now | Reintentar ahora | help (panel: ?) |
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
| RAW_LINES_WRAP | raw · lines · wrap · follow | crudo · líneas · ajuste · seguir | help (panel: ?): a viewer not built yet, drawn dim: cut at its edge, its first words stay |
| DANEEL_PANEL | daneel panel | tablero de daneel | help (panel: ?) |
| NEXT_NEEDS | next that needs you | siguiente que te necesita | help (panel: ?) |
| BACK | back | volver | help (panel: ?) |
| MENU_OF_THIS_TAB | menu of this tab | menú de esta pestaña | help (panel: ?) |
| PREFIX_NOT_BOUND | {0} · not bound | {0} · sin asignar | help (panel: ?): {0}: the word of the prefix key |
| PREFIX_TAKEN | {0} · taken | {0} · en uso | help (panel: ?): {0}: the word of the prefix key |
| SPLIT | split | dividir | help (panel: ?): what split-window / splitw is called here, in the prefix table |
| NEW_TAB | new tab | pestaña nueva | help (panel: ?) |
| NEXT | next | siguiente | help (panel: ?) |
| PREVIOUS | previous | anterior | help (panel: ?) |
| LAST_TAB | last tab | última pestaña | help (panel: ?) |
| A_TAB | a tab | una pestaña | help (panel: ?) |
| RENAME_CMD | rename | renombrar | help (panel: ?) |
| KILL_TAB | kill tab | matar pestaña | help (panel: ?) |
| KILL_PANE | kill pane | matar panel | help (panel: ?) |
| PANES | panes | paneles | help (panel: ?) |
| RESIZE | resize | redimensionar | help (panel: ?) |
| SWAP | swap | intercambiar | help (panel: ?) |
| COPY_MODE | copy | copiar | help (panel: ?) |
| PASTE | paste | pegar | help (panel: ?) |
| YOUR_MENU | your menu | tu menú | help (panel: ?) |
| TMUX_LIST_KEYS | tmux list-keys | tmux list-keys | help (panel: ?): tmux's own list-keys command, as a word |
| RELOAD | reload | recargar | help (panel: ?) |
| SESSIONS | sessions | sesiones | help (panel: ?) |
| DETACH | detach | desconectar | help (panel: ?) |
| PROMPT | prompt | línea de órdenes | help (panel: ?) |
| BREAK_PANE | break pane | separar panel | help (panel: ?) |
| JOIN_PANE | join pane | unir panel | help (panel: ?) |
| PANE_BACK_IN_SIGHT | the selected pane is back in sight: do it there | el panel seleccionado vuelve a estar a la vista: hazlo allí | help (panel: ?) |
| BACK_TO_QUEUE | back to the queue first | primero vuelve a la cola | help (panel: ?) |
| NOTHING_FOUND | nothing found | no se ha encontrado nada | help (panel: ?) |
| NOT_BUILT_YET | not built yet | aún no disponible | help (panel: ?) |
| KEY_TO_PRESS | a key to press, not a thing to do from here | una tecla que pulsar, no algo que hacer desde aquí | help (panel: ?) |
| MOUSE | mouse  | ratón  | help (panel: ?): the label before the mouse hints, with its space |
| MOUSE_HINT | click: counts → panel by state · chip → panel by host · pill → go · drag a pill → move · right-click → the menu of what is under it | clic: recuentos → tablero por estado · ficha → tablero por equipo · píldora → ir · arrastra una píldora → mover · clic derecho → el menú de lo que hay debajo | help (panel: ?): the hints, in one sentence: · pieces, dropped whole from the right; "chip" and "pill" are the host chip and the pane pill |
| LEGEND | legend  | leyenda  | help (panel: ?): the label before the legend, with its space |
| LEGEND_ASKS | asks | pregunta | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_ERROR | error | error | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_DONE | done | hecho | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_WORKING | working | en curso | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_SNOOZED | snoozed | pospuesto | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_ONLINE | online | en línea | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_RECONNECTING | reconnecting | reconectando | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_OFF | off | apagado | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| LEGEND_PERSON_MUST_FIX | a person must fix it | arréglalo tú | help (panel: ?): the legend: cut at its edge only where the English line is cut too (at 45 columns) |
| FIND_PROMPT | find a key or what it does | busca una tecla o lo que hace | help (panel: ?): the find field's placeholder, under the help's title |
| FOOT_BACK | back | atrás | help (panel: ?): the help's footer, after esc |
| FOOT_FIND | find | buscar | help (panel: ?): the help's footer, after / |
| FOOT_DO_IT | on a found row: do it | ejecutar resultado | help (panel: ?): the help's footer, after ⏎: Enter on a row the find found does what that key does |
| FOOT_FOUND | the found ones | resultados | help (panel: ?): the help's footer while finding, after ↑↓ |
| FOOT_CLEAR | clear | borrar | help (panel: ?): the help's footer while finding, after esc: empties the find |
| FOOT_ONE_MEANING | one meaning per key on every surface | cada tecla hace lo mismo en todas partes | help (panel: ?): the help's footer, at its right when there is room for all of it |
| HELP_TITLE | keys · preset {0} · keys check: {1} | teclas · preajuste {0} · {1} | help (panel: ?): the help's title: {0} the keys preset, {1} CONFLICTS (its count and word) |
| HELP_TITLE_TAKEN | keys · preset {0} · keys check: {1}, {2} | teclas · preajuste {0} · {1}, {2} | help (panel: ?): the help's title: {0} the keys preset, {1} CONFLICTS, {2} TAKEN (each its count and word) |
| CONFLICTS | {0} conflict / {0} conflicts | {0} conflicto / {0} conflictos | help (panel: ?): the help's title: how many keys collide (by the count: 1 / other) |
| TAKEN | {0} taken / {0} taken | {0} en uso / {0} en uso | help (panel: ?): the help's title: how many of Daneel's prefix keys another binding took (by the count: 1 / other) |
| NEXT_THAT_NEEDS_YOU | Next that needs you | Siguiente que te necesita | command palette |
| BACK_TO_PREVIOUS | Back to the previous place | Volver al sitio anterior | command palette |
| DANEEL_PANEL_ACTION | Daneel panel | Tablero de daneel | command palette |
| NEW_SESSION | New session… | Nueva sesión… | command palette |
| SETTINGS | Settings… | Ajustes… | command palette |
| PANEL_ASKS | Panel: only what asks | Tablero: solo lo que pregunta | command palette |
| PANEL_FAILED | Panel: only what failed | Tablero: solo lo que ha fallado | command palette |
| PANEL_DONE | Panel: only what is done | Tablero: solo lo hecho | command palette |
| PANEL_WORKING | Panel: only what works | Tablero: solo lo que está en curso | command palette |
| KIND_ACTION | action | acción | command palette: a kind's name, in the row's right tail and the closest line |
| KIND_SESSION | session | sesión | command palette |
| KIND_HOST | host | equipo | command palette |
| KIND_ACTIONS | actions | acciones | command palette |
| KIND_HOSTS | hosts | equipos | command palette |
| KIND_SESSIONS | sessions | sesiones | command palette |
| ALSO_SESSION |  · session  |  · sesión  | command palette: before the session's name, as the row says why it is there |
| ALSO_FOLDER |  · folder  |  · carpeta  | command palette: before the folder's name, as the row says why it is there |
| SERVICE_NOT_ANSWERED | the service has not answered yet | el servicio aún no ha respondido | command palette |
| NOTHING_NEEDS_YOU | nothing needs you | nada te necesita | command palette |
| NOTHING_TO_RUN | nothing to run | nada que ejecutar | command palette |
| COUNT | {0} of {1} | {0} de {1} | command palette: {0}: how many are shown, {1}: how many there are |
| PALETTE_TITLE | palette | paleta | command palette: the popup's title |
| NARROW | narrow with a first character: | primer carácter: | command palette: before "> actions @ hosts # sessions": what the first character typed narrows to |
| RUN | run | ejecutar | command palette |
| SELECT | select | elegir | command palette |
| COMPLETE | complete | completar | command palette |
| CLOSE | close | cerrar | command palette: the footer's last hint: dropped whole where a translation leaves no room for it (esc closes, as everywhere) |
| RANKED | ranked by match, then by how often and how lately you used it | por coincidencia, luego por uso frecuente y reciente | command palette |
| NOTHING_MATCHES | nothing matches | no hay coincidencias | command palette |
| NOTHING_MATCHES_OPEN | Nothing matches " | Nada coincide con " | command palette: before the typed text, with its opening quote |
| NOTHING_MATCHES_CLOSE | ". | ". | command palette: after the typed text: its closing quote and the full stop |
| CLOSEST | closest  | lo más parecido  | command palette: the label before the closest match, with its space |
| KIND_WHY | {0} · {1} | {0} · {1} | command palette: "kind · why", when the closest cannot be run (both are texts of this table) |
| SELECTS_CLOSEST | selects the closest ·  | elige lo más parecido ·  | command palette: the line under the closest match, with its separator |
| CLOSES | closes | cierra | command palette |
| NO_OTHER_HOST | no other host is configured · daneel init --detect | no hay otro equipo configurado · daneel init --detect | command palette: the command is a name: daneel init --detect |
| TABS_FROM_SERVICE | tabs come from the service · {0} | las pestañas vienen del servicio · {0} | command palette: {0}: why the service has no tabs |
| RECENT | recent | reciente | command palette |
| NOT_HEARD | not heard from yet | aún no se sabe nada de él | command palette |
| NEW_AT | {0} › new | {0} › nueva | command palette: {0}: the host |
| NEW_SESSION_ON_HOST | New session on {0} | Nueva sesión en {0} | command palette: {0}: the host |
| HOSTS_NOT_READ | {0} host not read yet / {0} hosts not read yet | {0} equipo aún sin leer / {0} equipos aún sin leer | command palette: under 'nothing matches': {0} hosts the service has not read yet, where a session may be (by the count: 1 / other) |
| HEALTH_OK | answers · {0} pane / answers · {0} panes | responde · {0} panel / responde · {0} paneles | command palette: a host's row, at its right: it answers, with {0} panes (by the count: 1 / other) |
| SLID | what was selected left the list: press again for this one | lo elegido ha salido de la lista: vuelve a pulsar para este | shared (panel, menus, palette, settings): a brief message: the selected row moved between the key and what it does, so nothing was done |
| NO_HOST_ANSWERED | no host has answered yet | aún no ha respondido ningún equipo | shared (panel, menus, palette, settings): where nothing waits only because no host has answered since the service started (palette, panel, menus) |
| NO_HOST_ANSWERS | no host answers | ningún equipo responde | shared (panel, menus, palette, settings): where nothing waits and every host has answered with an error (palette, panel, menus) |
| NOTHING_YET | nothing yet · {0} host not read / nothing yet · {0} hosts not read | nada aún · {0} equipo sin leer / nada aún · {0} equipos sin leer | shared (panel, menus, palette, settings): where nothing waits yet because {0} hosts have not answered since the service started (palette, panel, menus) (by the count: 1 / other) |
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
| HOST_KEY_CHANGED | the host's SSH key is not the known one | la clave SSH del equipo no es la conocida | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_AUTH | the host refused the SSH login | el equipo rechazó el inicio de sesión SSH | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_UNREACHABLE | the SSH connection failed | falló la conexión SSH | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| HOST_TIMEOUT | the host did not answer in time | el equipo no respondió a tiempo | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_MISSING | daneel-agent is not installed on the host | daneel-agent no está instalado en el equipo | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_PROTOCOL | the agent's answer is not understood | no se entiende la respuesta del agente | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| AGENT_ERROR | the agent reported an error | el agente informó de un error | error lines (panel, settings, setup, new session, tabs: what went wrong) |
| TMUX_DOWN | no tmux server is running on the host | no hay ningún servidor tmux en marcha en el equipo | error lines (panel, settings, setup, new session, tabs: what went wrong) |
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
| INSTALL_AGENT_SET_DELIVER | install the agent on that host and set deliver = "installed" | instala el agente en ese equipo y pon deliver = "installed" | error lines: what to do (after what went wrong): configuration words (deliver = "installed") stay as they are typed |
| INSTALL_AGENT_OR_STREAM | install daneel-agent there (same version as here); or set hosts.{0}.deliver = "streamed" where you log in with your own key, not ssh.identity's (streamed, a key must be allowed to run anything) | instala daneel-agent allí (la misma versión que aquí); o pon hosts.{0}.deliver = "streamed" donde entres con tu propia clave, no con la de ssh.identity (con streamed, una clave tiene que poder ejecutar cualquier cosa) | error lines: what to do (after what went wrong): {0}: the host |
| UPDATE_AGENT_ON | update daneel-agent on {0} to {1}, the version of daneel here | actualiza daneel-agent en {0} a la {1}, la versión de daneel de aquí | error lines: what to do (after what went wrong): {0}: the host, {1}: this daneel's version |
| UPDATE_DANEEL_HERE | update daneel here to the version of {0}'s daneel-agent: it speaks protocol {1} | actualiza daneel aquí a la versión del daneel-agent de {0}: habla el protocolo {1} | error lines: what to do (after what went wrong): {0}: the host, {1}: the protocol its agent speaks |
| INSTALL_AGENT_BESIDE | install daneel-agent beside daneel, of the same version | instala daneel-agent junto a daneel, de la misma versión | error lines: what to do (after what went wrong) |
| KEY_CHANGED | find out why the key changed before trusting it, then replace it in known_hosts | averigua por qué cambió la clave antes de confiar en ella, y después sustitúyela en known_hosts | error lines: what to do (after what went wrong) |
| KEY_REVOKED | do not use the host until you know why its key was revoked | no uses el equipo hasta saber por qué se revocó su clave | error lines: what to do (after what went wrong) |
| KEY_UNKNOWN | check the key's fingerprint and add it to known_hosts | comprueba la huella de la clave y añádela a known_hosts | error lines: what to do (after what went wrong) |
| AUTHORISE_KEY | authorise this machine's SSH key on the host | autoriza la clave SSH de este equipo en el otro equipo | error lines: what to do (after what went wrong) |
| START_TMUX_ON | start tmux on {0} | inicia tmux en {0} | error lines: what to do (after what went wrong): {0}: the host |
| INSTALL_TMUX_ON | install tmux on {0} | instala tmux en {0} | error lines: what to do (after what went wrong): {0}: the host |
| MACHINE_KEYS_FIRST | apply the machine keys before taking the name out, or set them in local.toml (E) | aplica los ajustes del equipo antes de quitar el nombre, o ponlos en local.toml (E) | error lines: what to do (after what went wrong): settings: an Apply that sets machine keys and unsets self.name; "(E)" is the key that overrides |
| NAME_THIS_MACHINE | give this machine a name (General, self.name), or override it here in local.toml (E) | dale un nombre a este equipo (General, self.name), o sobrescríbelo aquí en local.toml (E) | error lines: what to do (after what went wrong): settings: a machine key while self.name is not set ("General" is the settings section) |
| SET_NAME_OR_SCOPE | set self.name in local.toml, or use --scope shared or local | define self.name en local.toml, o usa --scope shared o local | error lines: what to do (after what went wrong): the command line's (config set, config import), and the setup popup's import: the options stay as they are typed |
| MOVE_INTO_LOCAL | move what it says into local.toml | pasa su contenido a local.toml | error lines: what to do (after what went wrong): a local.json beside local.toml |
| SET_IN_HOME_MANAGER | set it in Home Manager (programs.daneel.settings; y copies the line), or override it here in local.toml (E) | ponlo en Home Manager (programs.daneel.settings; y copia la línea), o sobrescríbelo aquí en local.toml (E) | error lines: what to do (after what went wrong): settings: a file Home Manager links; y is the key that copies the line |
| CHANGE_THERE_OR_LOCAL | change it there, or override it here in local.toml (E) | cámbialo allí, o sobrescríbelo aquí en local.toml (E) | error lines: what to do (after what went wrong): settings: a config.json beside config.toml, written by somebody else |
| CHANGE_THERE_OR_SCOPE | change it there, or use --scope local | cámbialo allí, o usa --scope local | error lines: what to do (after what went wrong): the command line's and the setup popup's: a config.json beside config.toml |
| CHANGE_THERE | change it there | cámbialo allí | error lines: what to do (after what went wrong): a file that is a link something else writes |
| NIX_LINE | {0} | {0} | error lines: what to do (after what went wrong): {0}: the line Home Manager would need and the command for this machine alone, made by the command line (configuration words) |
| MAKE_PRIVATE | make it one: chmod 700 {0} | hazla así: chmod 700 {0} | error lines: what to do (after what went wrong): export: the folder exports go to is not private; {0}: the folder |
| MOVE_SOME_AWAY | move some of them away | mueve algunos a otro sitio | error lines: what to do (after what went wrong): export: 99 files of that name are there |
| ANOTHER_NAME | choose another name, or move that file away | elige otro nombre, o mueve ese archivo a otro sitio | error lines: what to do (after what went wrong): export: the file is there already |
| NOT_FOUND_AGAIN | {0} · no one pane there is that one by its agent's session or its window's name · r looks again | {0} · allí ningún panel es ese, ni por la sesión de su agente ni por el nombre de su ventana · r vuelve a buscar | error lines: what to do (after what went wrong): a view's tab: its pane was not found again; {0}: why the view ended (the English message) |
| NOT_STARTED_AS_VIEW | this pane was not started as that view (a `daneel view` typed in a shell, say), so it is not started again as another one · open that pane from the panel | este panel no se inició como esa vista (un `daneel view` escrito en una shell, por ejemplo), así que no se reinicia como otra · abre ese panel desde el tablero | error lines: what to do (after what went wrong): a view's tab: found again, but the tab cannot start it |
| TRY_AGAIN_OR_CLOSE | r tries again · Enter closes this | r lo intenta de nuevo · Enter cierra esto | error lines: what to do (after what went wrong): a view's tab: its tmux does not say whether it is View only; r and Enter are keys |
| LINES_SHOWN | the lines to add were shown: put them there, then daneel doctor | ya se mostraron las líneas que añadir: ponlas allí y después daneel doctor | error lines: what to do (after what went wrong): setup: Home Manager writes the configuration, and the lines for it were shown |
| FOR_YOU_TO_DO | for you to do: {0} | lo que te toca: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): before what a person has to do (setup, settings, a configuration that does not load); {0}: what to do |
| FIX_LEAD | fix: | arreglo: | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, doctor: the lead of what to do, its lines indented under it |
| WRITTEN_THEN_RELOAD | written, then: {0} · R reloads the service | escrito, y después: {0} · R recarga el servicio | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, after Apply; {0}: what went wrong; R is the key |
| WRITTEN_THEN | written, then: {0} | escrito, y después: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, after Apply; {0}: what went wrong |
| NOTHING_WRITTEN | nothing written: {0} | no se escribió nada: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, after Apply; {0}: what went wrong |
| NOT_WRITTEN_AT | {0}: not written: {1} | {0}: no se escribió: {1} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, export of the keys; {0}: the file, {1}: the system's reason |
| THERE_ALREADY | {0} is there already: nothing written | {0} ya existe: no se escribió nada | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, export of the keys; {0}: the file |
| NOT_COPIED_WHY | not copied ({0}): {1} | no copiado ({0}): {1} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings, y: {0}: why, {1}: the line |
| NO_DOCTOR | no doctor: {0} | no hay diagnóstico: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings: the doctor of a host could not start; {0}: the system's reason |
| NO_DOCTOR_THREAD | no doctor, no thread for it: {0} | no hay diagnóstico, ni hilo para él: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings; {0}: the system's reason |
| NOT_RELOADED | not reloaded: {0} | no recargado: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): settings: the service did not read the configuration again; {0}: why |
| SERVICE_NOT_RELOADED | the service was not reloaded: {0} | el servicio no se recargó: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): told after the settings popup closed; {0}: why |
| NO_NAME_LOCKED | this machine has no name: set self.name (General) first, or E overrides in local.toml | este equipo no tiene nombre: define antes self.name (General), o E lo sobrescribe en local.toml | error lines: each surface's own words around an error (panel, settings, setup, new session): settings: why the machine fields are read-only; "General" is the section, E the key |
| TO_DO_CODE | {0} · for you to do: {1} ({2}, {3}) | {0} · lo que te toca: {1} ({2}, {3}) | error lines: each surface's own words around an error (panel, settings, setup, new session): new session: {0}: what went wrong, {1}: what to do, {2}: the error code, {3}: its exit number |
| NO_FOLDERS_LISTED | no folders listed: {0} | no se listaron carpetas: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): new session: the folders of the host could not be listed; {0}: why |
| NOTHING_WAS_WRITTEN | nothing was written: {0} | no se escribió nada: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): setup, writing; {0}: what went wrong |
| WRITTEN_THEN_LOOK | {0} written, then: {1} · look at it before going on | {0} escrito, y después: {1} · revísalo antes de seguir | error lines: each surface's own words around an error (panel, settings, setup, new session): setup, writing; {0}: the files written, {1}: what went wrong |
| NOT_CHECKED_THREAD | not checked, no thread for it: {0} | sin comprobar, no hay hilo para ello: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): setup; {0}: the system's reason |
| CHANGED_MEANWHILE | a file changed meanwhile: nothing was written · ⏎ shows the change again | un archivo cambió mientras tanto: no se escribió nada · ⏎ vuelve a mostrar el cambio | error lines: each surface's own words around an error (panel, settings, setup, new session): setup: a file changed between the plan and the write; ⏎ is the key |
| NOT_ASKED_AGAIN | {0} · not asked again in this panel | {0} · no se vuelve a preguntar en este tablero | error lines: each surface's own words around an error (panel, settings, setup, new session): panel, a peek at another machine's pane; {0}: what went wrong (a refused login or key) |
| REFUSED_LOGIN | {0} refused your login: not asked again in this panel | {0} rechazó tu inicio de sesión: no se vuelve a preguntar en este tablero | error lines: each surface's own words around an error (panel, settings, setup, new session): panel, a peek; {0}: the host |
| NOT_IN_CONFIG | that machine is not in this configuration | ese equipo no está en esta configuración | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: a row's machine left the configuration |
| NOT_UNDONE | not undone: {0} | no deshecho: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel, u; {0}: why |
| NOT_MARKED_SEEN | not marked seen: {0} | no marcado como visto: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| NOT_RENAMED | not renamed: {0} | no renombrado: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| EXPORT_FAILED | export failed: {0} | falló la exportación: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| NOT_COPIED | not copied: {0} | no copiado: {0} | error lines: each surface's own words around an error (panel, settings, setup, new session): panel; {0}: why |
| NOT_SNOOZED_NOW | it is not snoozed any more | ya no está pospuesto | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: Unsnooze of a pane that is not snoozed now |
| NO_LONGER_ASKS | it no longer asks | ya no pregunta nada | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: Snooze of a pane that asks nothing now |
| RESTART_FOR_SNOOZE | restart the service: it does not know snooze | reinicia el servicio: no sabe posponer | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: a service of before, which has no snooze |
| SNOOZE_NOT_TAKEN | the service did not take it | el servicio no lo aceptó | error lines: each surface's own words around an error (panel, settings, setup, new session): panel: the service refused the snooze |
| NO_SERVICE_UNIT | no service: systemctl --user start daneel | sin servicio: systemctl --user start daneel | error lines: each surface's own words around an error (panel, settings, setup, new session): panel footer (45 columns, whole) and settings: no service, with the user unit's command |
| NO_SERVICE_RUN | no service is running: daneel client run | ningún servicio en marcha: daneel client run | error lines: each surface's own words around an error (panel, settings, setup, new session): panel footer (45 columns, whole) and settings: no service, with the command that runs one |
| CHIP_AUTH | auth | acceso | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_HOST_KEY | host key | clave | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_NO_TMUX | no tmux | sin tmux | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_NO_AGENT | no agent | sin agente | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_VERSION | version | versión | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_UNREACHABLE | unreachable | inaccesible | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_TIMED_OUT | timed out | sin respuesta | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| CHIP_NO_ANSWER | no answer | sin respuesta | bar: a host chip's word for its error (board Legend), short: twenty hosts share one line |
| SELF_NAME | this machine's name; its machine.<name> table goes before everything but local | el nombre de este equipo; su tabla machine.<name> va antes que todo salvo lo local | configuration keys (settings: a key's description line; the CLI prints the English): settings, self: this machine's name; its machine.<name> table goes before everything but local |
| HOSTS_NAME_SSH | what ssh connects to: an alias of the ssh configuration or user@host | a qué se conecta ssh: un alias de la configuración de ssh o user@host | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: what ssh connects to: an alias of the ssh configuration or user@host |
| HOSTS_NAME_SSH_UNSET | the name | el nombre | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset hosts.<name>.ssh amounts to |
| HOSTS_NAME_AGENT | the program that answers on that host | el programa que responde en ese equipo | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: the program that answers on that host |
| HOSTS_NAME_DELIVER | streamed: the agent is sent along with every call | streamed: el agente va con cada llamada | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: streamed: the agent is sent along with every call |
| HOSTS_NAME_ENABLED | false: listed in the configuration, not asked | false: aparece en la configuración, no se le pregunta | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: false: listed in the configuration, not asked |
| HOSTS_NAME_ALIAS | what the bar, the panel and the menus show for it; the name stays what commands use | lo que muestran la barra, el tablero y los menús; el nombre sigue siendo lo que usan las órdenes | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: what the bar, the panel and the menus show for it; the name stays what commands use |
| HOSTS_NAME_ALIAS_UNSET | the name | el nombre | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset hosts.<name>.alias amounts to |
| HOSTS_NAME_NEW_ROOTS | folders besides the login's home where New session may start one (their real paths, links followed) | carpetas además del home del usuario donde Nueva sesión puede iniciar una (sus rutas reales, siguiendo los enlaces) | configuration keys (settings: a key's description line; the CLI prints the English): settings, hosts: folders besides the login's home where New session may start one (their real paths, links followed) |
| HOSTS_NAME_NEW_ROOTS_UNSET | the login's home only | solo el home del usuario | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset hosts.<name>.new_roots amounts to |
| TMUX_PUSH | the service keeps the bar's lines in the local tmux server | el servicio guarda las líneas de la barra en el servidor tmux local | configuration keys (settings: a key's description line; the CLI prints the English): settings, tmux: the service keeps the bar's lines in the local tmux server |
| TMUX_SOCKET | the local tmux server's socket | el socket del servidor tmux local | configuration keys (settings: a key's description line; the CLI prints the English): settings, tmux: the local tmux server's socket |
| TMUX_SOCKET_UNSET | found as tmux would | se encuentra como lo haría tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset tmux.socket amounts to |
| PANEL_PRESET | the panel's keys: default or vim | las teclas del tablero: default o vim | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: the panel's keys: default or vim |
| PANEL_SIZE | the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%) | el popup del tablero, ancho x alto del cliente, en un cliente de 140 columnas o más (más estrecho: 96%x90%) | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: the panel's popup, width x height of the client, in a client of 140 columns or more (narrower: 96%x90%) |
| PANEL_PREVIEW_LINES | lines of the selected pane under the panel's list; 0: none | líneas del panel seleccionado bajo la lista del tablero; 0: ninguna | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: lines of the selected pane under the panel's list; 0: none |
| PANEL_SHOW_SHELLS | the panel lists panes with no agent in them too; off, it lists agents only | el tablero lista también paneles sin agente; off, lista solo agentes | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: the panel lists panes with no agent in them too; off, it lists agents only |
| PANEL_KEY | a key of the panel, or a list of them | una tecla del tablero, o una lista de ellas | configuration keys (settings: a key's description line; the CLI prints the English): settings, panel: a key of the panel, or a list of them |
| PANEL_KEYS_OPEN_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.open amounts to |
| PANEL_KEYS_DOWN_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.down amounts to |
| PANEL_KEYS_UP_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.up amounts to |
| PANEL_KEYS_PAGE_DOWN_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.page_down amounts to |
| PANEL_KEYS_PAGE_UP_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.page_up amounts to |
| PANEL_KEYS_FIRST_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.first amounts to |
| PANEL_KEYS_LAST_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.last amounts to |
| PANEL_KEYS_NEXT_GROUP_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.next_group amounts to |
| PANEL_KEYS_PREV_GROUP_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.prev_group amounts to |
| PANEL_KEYS_FILTER_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.filter amounts to |
| PANEL_KEYS_STATE_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.state amounts to |
| PANEL_KEYS_SEEN_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.seen amounts to |
| PANEL_KEYS_SNOOZE_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.snooze amounts to |
| PANEL_KEYS_HELP_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.help amounts to |
| PANEL_KEYS_CLOSE_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.close amounts to |
| PANEL_KEYS_MENU_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.menu amounts to |
| PANEL_KEYS_RENAME_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.rename amounts to |
| PANEL_KEYS_EXPORT_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.export amounts to |
| PANEL_KEYS_COPY_ID_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.copy_id amounts to |
| PANEL_KEYS_HOST_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.host amounts to |
| PANEL_KEYS_CLOSE_VIEW_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.close_view amounts to |
| PANEL_KEYS_MISSED_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.missed amounts to |
| PANEL_KEYS_NEW_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.new amounts to |
| PANEL_KEYS_UNDO_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.undo amounts to |
| PANEL_KEYS_VIEW_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.view amounts to |
| PANEL_KEYS_PEEK_UNSET | the preset's | las del preajuste | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset panel.keys.peek amounts to |
| POLL_INTERVAL_MS | how often the hosts are asked | cada cuánto se pregunta a los equipos | configuration keys (settings: a key's description line; the CLI prints the English): settings, poll: how often the hosts are asked |
| POLL_TIMEOUT_MS | how long an answer may take | cuánto puede tardar una respuesta | configuration keys (settings: a key's description line; the CLI prints the English): settings, poll: how long an answer may take |
| SSH_PROGRAM | the ssh client | el cliente ssh | configuration keys (settings: a key's description line; the CLI prints the English): settings, ssh: the ssh client |
| SSH_CONFIG | ssh -F: another ssh configuration | ssh -F: otra configuración de ssh | configuration keys (settings: a key's description line; the CLI prints the English): settings, ssh: ssh -F: another ssh configuration |
| SSH_CONFIG_UNSET | the user's own | el propio del usuario | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset ssh.config amounts to |
| SSH_IDENTITY | the key the service logs in with (absolute, no " or %) | la clave con la que inicia sesión el servicio (absoluta, sin " ni %) | configuration keys (settings: a key's description line; the CLI prints the English): settings, ssh: the key the service logs in with (absolute, no " or %) |
| SSH_IDENTITY_UNSET | the user's keys | las claves del usuario | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset ssh.identity amounts to |
| LOG_LEVEL | how much the service logs | cuánto registra el servicio | configuration keys (settings: a key's description line; the CLI prints the English): settings, log: how much the service logs |
| STALE_AFTER_S | a host silent this long is off (·); until then what it said holds (◐) | un equipo en silencio tanto tiempo está apagado (·); hasta entonces vale lo que dijo (◐) | configuration keys (settings: a key's description line; the CLI prints the English): settings, stale: a host silent this long is off (·); until then what it said holds (◐) |
| COUNTS_STALE_HOSTS | what a stale host last said is in the counts | lo último que dijo un equipo obsoleto está en los recuentos | configuration keys (settings: a key's description line; the CLI prints the English): settings, counts: what a stale host last said is in the counts |
| SNOOZE_MINUTES | how long snooze takes an ask off the queue (the panel's z, the tab menu) | cuánto tiempo posponer quita una petición de la cola (la z del tablero, el menú de la pestaña) | configuration keys (settings: a key's description line; the CLI prints the English): settings, snooze: how long snooze takes an ask off the queue (the panel's z, the tab menu) |
| NEXT_CHAIN_S | how long after the last next (prefix a) another one goes on with its chain, and back returns to where it began | cuánto tiempo después de la última siguiente (prefijo a) sigue otra con su cadena, y volver vuelve a donde empezó | configuration keys (settings: a key's description line; the CLI prints the English): settings, next: how long after the last next (prefix a) another one goes on with its chain, and back returns to where it began |
| RECONNECT_MIN_S | a host that does not answer is tried again after this, then twice as long each time | un equipo que no responde se reintenta pasado este tiempo, y luego el doble de tiempo cada vez | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: a host that does not answer is tried again after this, then twice as long each time |
| RECONNECT_MAX_S | the longest wait before a host that does not answer is tried again | la espera más larga antes de reintentar un equipo que no responde | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: the longest wait before a host that does not answer is tried again |
| RECONNECT_STABLE_S | answering this long starts the waits over from reconnect.min_s | responder durante este tiempo reinicia las esperas desde reconnect.min_s | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: answering this long starts the waits over from reconnect.min_s |
| RECONNECT_PARKED_RECHECK_S | a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files | un equipo que necesita que intervengas (⚠) no se consulta; aun así se reintenta con esta frecuencia, y al momento tras Conectar ahora (C), un diagnóstico que lo alcance, una reanudación o un cambio de los archivos de ssh | configuration keys (settings: a key's description line; the CLI prints the English): settings, reconnect: a host a person must fix (⚠) is not polled; it is still tried this often, and at once after Connect now (C), a doctor run that reaches it, a resume or a change of the ssh files |
| PRIVACY_REDACT_EXPORT | an export hides what looks like a secret; --no-redact does not, once | una exportación oculta lo que parece un secreto; --no-redact no, una vez | configuration keys (settings: a key's description line; the CLI prints the English): settings, privacy: an export hides what looks like a secret; --no-redact does not, once |
| PRIVACY_PALETTE_HISTORY | the palette keeps what was used, how often and how lately; false: nothing read or written | la paleta guarda lo usado, cuántas veces y cuándo fue la última; false: no se lee ni escribe nada | configuration keys (settings: a key's description line; the CLI prints the English): settings, privacy: the palette keeps what was used, how often and how lately; false: nothing read or written |
| EXPORT_FORMAT | what an export is written as; --format once | en qué formato se escribe una exportación; --format una vez | configuration keys (settings: a key's description line; the CLI prints the English): settings, export: what an export is written as; --format once |
| EXPORT_DIR | where exports go: an absolute path or one under ~/, made only yours | adónde van las exportaciones: una ruta absoluta o una bajo ~/, hecha solo tuya | configuration keys (settings: a key's description line; the CLI prints the English): settings, export: where exports go: an absolute path or one under ~/, made only yours |
| EXPORT_DIR_UNSET | daneel in the downloads folder | daneel en la carpeta de descargas | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset export.dir amounts to |
| BAR_ROWS_MAX | how many lines of tabs the bar may take; the last of them scrolls | cuántas líneas de pestañas puede ocupar la barra; la última se desplaza | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: how many lines of tabs the bar may take; the last of them scrolls |
| BAR_COUNTS_FIXED | the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way) | los recuentos ocupan siempre sus 15 columnas, para que nada detrás se mueva; false: tan anchos como su texto (las líneas se maquetan para 15 de todas formas) | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: the counts take their 15 columns always, so nothing after them moves; false: as wide as their text (the lines are laid out for 15 either way) |
| BAR_KEY_STRIP | while prefix is held the first line of the bar says what comes next | mientras se mantiene el prefijo, la primera línea de la barra dice qué viene después | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: while prefix is held the first line of the bar says what comes next |
| BAR_CLOCK | the hosts line ends with this machine's name and the time | la línea de equipos termina con el nombre de este equipo y la hora | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: the hosts line ends with this machine's name and the time |
| BAR_CTX_SHOW | the current tab shows how much context its agent has used | la pestaña actual muestra cuánto contexto ha usado su agente | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: the current tab shows how much context its agent has used |
| BAR_CTX_WARN_PCT | from this many percent the context is shown in yellow | a partir de este porcentaje el contexto se muestra en amarillo | configuration keys (settings: a key's description line; the CLI prints the English): settings, bar: from this many percent the context is shown in yellow |
| AWAY_SHOW_S | how long the line of what happened while you were away stays | cuánto tiempo se queda la línea de lo ocurrido mientras estabas fuera | configuration keys (settings: a key's description line; the CLI prints the English): settings, away: how long the line of what happened while you were away stays |
| MOUSE_COUNTS_CLICK | a click on a count opens the panel with only those; off: nothing | un clic en un recuento abre el tablero solo con esos; off: nada | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a click on a count opens the panel with only those; off: nothing |
| MOUSE_RIGHT_CLICK_MENU | a right click on a tab opens Daneel's tab menu; false: tmux's own | un clic derecho en una pestaña abre el menú de pestaña de Daneel; false: el propio de tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a right click on a tab opens Daneel's tab menu; false: tmux's own |
| MOUSE_DOUBLE_CLICK | a double click on a tab renames it; off: nothing | un doble clic en una pestaña la renombra; off: nada | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a double click on a tab renames it; off: nothing |
| MOUSE_DRAG_ENABLED | a tab can be dragged; false: a press on it does what tmux does | una pestaña se puede arrastrar; false: pulsarla hace lo que hace tmux | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: a tab can be dragged; false: a press on it does what tmux does |
| AWAY_ENABLED | the line of what happened while you were away | la línea de lo ocurrido mientras estabas fuera | configuration keys (settings: a key's description line; the CLI prints the English): settings, away: the line of what happened while you were away |
| MOUSE_DRAG_THRESHOLD_CELLS | how many cells a press on a tab moves before it is a drag | cuántas celdas se mueve una pulsación en una pestaña antes de ser un arrastre | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: how many cells a press on a tab moves before it is a drag |
| MOUSE_DRAG_EDGE_PCT | the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps | la parte exterior de un panel, en porcentaje, donde soltar lo divide por ese borde; el centro intercambia | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: the outer share of a pane, in percent, where a drop splits it at that edge; the middle swaps |
| MOUSE_DRAG_DWELL_MS | how long a dragged tab rests on another before a drop is for that one | cuánto descansa una pestaña arrastrada sobre otra antes de que soltar sea para esa | configuration keys (settings: a key's description line; the CLI prints the English): settings, mouse: how long a dragged tab rests on another before a drop is for that one |
| UI_MOTION | every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame | todos los efectos; reduced: nada se mueve; off: sin decoración temporizada. Cada uno termina en el mismo fotograma estático | configuration keys (settings: a key's description line; the CLI prints the English): settings, ui: every effect; reduced: nothing moves; off: no timed decoration. Each ends in the same static frame |
| UI_LANG | the language of the panel, menus and messages; auto: from the locale (LANG); Polish only by this setting while it is a draft | el idioma del tablero, los menús y los mensajes; auto: de la configuración regional (LANG); polaco solo con este ajuste mientras sea un borrador | configuration keys (settings: a key's description line; the CLI prints the English): settings, ui: the language of the panel, menus and messages; auto: from the locale (LANG); Polish only by this setting while it is a draft |
| THEME_NAME | the colour set; each token below replaces one of its colours | el conjunto de colores; cada token de abajo reemplaza uno de sus colores | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: the colour set; each token below replaces one of its colours |
| THEME_NO_COLOR | on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws | on: sin color, solo peso y marcas, en el dibujo propio de daneel; la barra y los menús son de tmux: del módulo de Nix. auto: cuando NO_COLOR está definido en el entorno del proceso que dibuja | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: on: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. auto: when NO_COLOR is set in the environment of the process that draws |
| THEME_GLYPHS | ascii: plain characters for the marks | ascii: caracteres simples para las marcas | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: ascii: plain characters for the marks |
| THEME_CONTRAST | what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing | qué hace un token por debajo de 4.5 sobre su fondo: warn avisa en el diagnóstico y en `theme check`; refuse rechaza la configuración; off: nada | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: what a token under 4.5 on its grounds does: warn in doctor and `theme check`; refuse the configuration; off: nothing |
| THEME_TOKENS_GROUND | terminal ground | fondo del terminal | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: terminal ground |
| THEME_TOKENS_GROUND_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.ground amounts to |
| THEME_TOKENS_STATUS | the bar | la barra | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: the bar |
| THEME_TOKENS_STATUS_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.status amounts to |
| THEME_TOKENS_TEXT | text | texto | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: text |
| THEME_TOKENS_TEXT_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.text amounts to |
| THEME_TOKENS_DIM | secondary text | texto secundario | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: secondary text |
| THEME_TOKENS_DIM_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.dim amounts to |
| THEME_TOKENS_ACTIVE | selected, this tab | seleccionado, esta pestaña | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: selected, this tab |
| THEME_TOKENS_ACTIVE_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.active amounts to |
| THEME_TOKENS_UI | daneel's own | lo propio de daneel | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: daneel's own |
| THEME_TOKENS_UI_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.ui amounts to |
| THEME_TOKENS_HOST | host names | nombres de equipos | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: host names |
| THEME_TOKENS_HOST_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.host amounts to |
| THEME_TOKENS_ASKS | asks | pregunta | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: asks |
| THEME_TOKENS_ASKS_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.asks amounts to |
| THEME_TOKENS_ERROR | error | error | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: error |
| THEME_TOKENS_ERROR_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.error amounts to |
| THEME_TOKENS_DONE | done | hecho | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: done |
| THEME_TOKENS_DONE_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.done amounts to |
| THEME_TOKENS_WORKING | working | en curso | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: working |
| THEME_TOKENS_WORKING_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.working amounts to |
| THEME_TOKENS_PILL | a pill | una píldora | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: a pill |
| THEME_TOKENS_PILL_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.pill amounts to |
| THEME_TOKENS_COUNTS | the counts pill | la píldora de recuentos | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: the counts pill |
| THEME_TOKENS_COUNTS_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.counts amounts to |
| THEME_TOKENS_HOST_CHIP | hosts-line chip | ficha de la línea de equipos | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: hosts-line chip |
| THEME_TOKENS_HOST_CHIP_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.host_chip amounts to |
| THEME_TOKENS_HOST_TAG | host tag in a pill | etiqueta de equipo en una píldora | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: host tag in a pill |
| THEME_TOKENS_HOST_TAG_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.host_tag amounts to |
| THEME_TOKENS_TITLE | popup title | título del popup | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: popup title |
| THEME_TOKENS_TITLE_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.title amounts to |
| THEME_TOKENS_PANEL | popup ground | fondo del popup | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: popup ground |
| THEME_TOKENS_PANEL_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.panel amounts to |
| THEME_TOKENS_SELECTED | selected row | fila seleccionada | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: selected row |
| THEME_TOKENS_SELECTED_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.selected amounts to |
| THEME_TOKENS_PREVIEW | preview pane | panel de vista previa | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: preview pane |
| THEME_TOKENS_PREVIEW_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.preview amounts to |
| THEME_TOKENS_LINE | rules; not contrast-checked, it is no ground for text | líneas; sin comprobación de contraste, no es fondo para texto | configuration keys (settings: a key's description line; the CLI prints the English): settings, theme: rules; not contrast-checked, it is no ground for text |
| THEME_TOKENS_LINE_UNSET | the theme's | el del tema | configuration keys (settings: a key's description line; the CLI prints the English): settings: what an unset theme.tokens.line amounts to |
| NOTIFY_PROVIDERS | where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither | dónde se dice lo que te espera: el aviso en la línea de equipos, la notificación del escritorio (notify-send); none: ninguno | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: where what waits for you is said: the toast on the hosts line, the desktop's notification (notify-send); none: neither |
| NOTIFY_ON | what is said outside tmux; done only when no client shows that window | qué se dice fuera de tmux; done solo cuando ningún cliente muestra esa ventana | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: what is said outside tmux; done only when no client shows that window |
| NOTIFY_DELAY_S | how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll) | cuánto espera algo antes de decirse, y se vuelve a leer entonces: si se responde dentro, no se envía nada (se comprueba en cada consulta) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long something waits before it is said, read again then: answered inside it, nothing is sent (checked at each poll) |
| NOTIFY_AWAY_S | a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long | se avisa al escritorio de un equipo mientras uno de sus clientes está conectado y su terminal perdió el foco, o se usó dentro de este tiempo | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: a machine's desktop is told while one of its clients is attached and its terminal lost focus, or was used within this long |
| NOTIFY_GROUP_S | how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new) | cuánto tiempo una notificación admite nuevos elementos reemplazándose: después, un elemento nuevo se muestra como notificación nueva (0: siempre nueva) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a notification takes in new items by replacing itself: after it, a new item is shown as a new notification (0: always new) |
| NOTIFY_QUIET_HOURS | HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end | HH:MM-HH:MM de la hora de este equipo en que el escritorio permanece en silencio (el aviso y el tablero no); lo que siga esperando se dice al terminar | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: HH:MM-HH:MM of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end |
| NOTIFY_QUIET_ALLOW | what is said through quiet hours anyway | qué se dice durante las horas de silencio de todas formas | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: what is said through quiet hours anyway |
| NOTIFY_TOAST_FAILURE_S | how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠) | cuánto tiempo se muestra un aviso en la línea de equipos: tu acción falló, o un equipo necesita a una persona (✗ ⚠) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: your action failed, or a host needs a person (✗ ⚠) |
| NOTIFY_TOAST_HOST_S | how long a toast is shown on the hosts line: a host drops or comes back (◐ ●) | cuánto tiempo se muestra un aviso en la línea de equipos: un equipo se cae o vuelve (◐ ●) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: a host drops or comes back (◐ ●) |
| NOTIFY_TOAST_RESULT_S | how long a toast is shown on the hosts line: what you just did (◆) | cuánto tiempo se muestra un aviso en la línea de equipos: lo que acabas de hacer (◆) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: what you just did (◆) |
| NOTIFY_TOAST_HINT_S | how long a toast is shown on the hosts line: a hint (?) | cuánto tiempo se muestra un aviso en la línea de equipos: una pista (?) | configuration keys (settings: a key's description line; the CLI prints the English): settings, notify: how long a toast is shown on the hosts line: a hint (?) |
| MOTION_DROP_FLASH_MS | how long a dropped tab stays in the drag's colour; 0: not at all | cuánto tiempo una pestaña soltada se queda en el color del arrastre; 0: nada | configuration keys (settings: a key's description line; the CLI prints the English): settings, motion: how long a dropped tab stays in the drag's colour; 0: not at all |
| SEC_GENERAL | General | General | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_HOSTS | Hosts | Equipos | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_BAR | Bar | Barra | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_MOUSE | Mouse & drag | Ratón y arrastre | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_KEYS | Keys | Teclas | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_THEME | Theme | Tema | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_MOTION | Motion | Movimiento | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_NOTIFICATIONS | Notifications | Notificaciones | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_PRIVACY | Privacy & export | Privacidad y exportación | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_PLUGINS | Plugins | Complementos | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_ADVANCED | Advanced | Avanzado | the settings popup (daneel settings): section title, in the left rail and the narrow header |
| SEC_GENERAL_W | general | general | the settings popup (daneel settings): the section's word as the header and the main head draw it (`daneel settings › bar`) |
| SEC_HOSTS_W | hosts | equipos | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_BAR_W | bar | barra | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_MOUSE_W | mouse | ratón | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_KEYS_W | keys | teclas | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_THEME_W | theme | tema | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_MOTION_W | motion | movimiento | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_NOTIFICATIONS_W | notifications | notificaciones | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_PRIVACY_W | privacy | privacidad | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_PLUGINS_W | plugins | complementos | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| SEC_ADVANCED_W | advanced | avanzado | the settings popup (daneel settings): the section's word as the header and the main head draw it |
| MACHINE_TABLE | machine table | tabla de equipo | the settings popup (daneel settings): source cell and the layers rail: a key set in this machine's own table |
| SCOPE_LOCAL | local | local | the settings popup (daneel settings): scope column: a key set in local.toml |
| SCOPE_SHARED | shared | compartido | the settings popup (daneel settings): scope column: a key set in config.toml |
| SCOPE_MACHINE | machine | equipo | the settings popup (daneel settings): scope column: a key set in this machine's table |
| APPLY_OPEN | open | al abrir | the settings popup (daneel settings): apply word (apply: open): a popup reads the change, no reload |
| APPLY_RESTART | restart | al reiniciar | the settings popup (daneel settings): apply word (apply: restart): the service restarts |
| NONE | none | ninguna | the settings popup (daneel settings): value cell: no key of the preset, or none assigned |
| ON | on | activado | the settings popup (daneel settings): hosts "on" cell: the host is asked |
| BUILT_IN | built in | integrado | the settings popup (daneel settings): this machine's deliver cell: nothing to stream |
| THIS_MACHINE_NO_SSH | this machine · no ssh | este equipo · sin ssh | the settings popup (daneel settings): this machine's ssh cell |
| NIX_TAG |  · nix |  · nix | the settings popup (daneel settings): source cell suffix: the file is Home Manager's (linked) |
| READ_ONLY | read-only | solo lectura | the settings popup (daneel settings): scope column (locked): another program writes that file |
| NIX_SCOPE | nix | nix | the settings popup (daneel settings): scope column (linked): Home Manager writes that file |
| DEFAULT | default | por defecto | the settings popup (daneel settings): source cell and layers rail: set nowhere, the built-in value |
| ADDING | adding | añadiendo | the settings popup (daneel settings): last cell of a host being added |
| ADDING_DOCTOR | adding · doctor | añadiendo · diagnóstico | the settings popup (daneel settings): last cell of an added host, where both words fit |
| HEADER_TITLE | daneel settings › {0} | ajustes de daneel › {0} | the settings popup (daneel settings): header title; {0}: the section's word |
| ESC | esc | esc | the settings popup (daneel settings): header right hint, and the broken frame's |
| UNDER | {0}{1} under {2} | {0}{1} bajo {2} | the settings popup (daneel settings): header "N under 4.5"; {0}: the ✗ mark, {1}: how many, {2}: the floor |
| HOME_MANAGER_INSTALL | Home Manager install | instalación de Home Manager | the settings popup (daneel settings): header install text: Home Manager writes the configuration |
| FILES | files | archivos | the settings popup (daneel settings): header install text: a configuration of plain files |
| HOSTS_SUBLINE | {0} · order, alias, on, ssh, deliver, wake, colour{1} | {0} · orden, alias, on, ssh, deliver, wake, colour{1} | the settings popup (daneel settings): hosts table sub-line; {0}: the hosts count as "N host(s)", {1}: " · every one shared" or nothing |
| EVERY_HOST | every host | cada equipo | the settings popup (daneel settings): shared-keys label under the hosts table |
| EVERY_ONE_SHARED |  · every one shared |  · todos compartidos | the settings popup (daneel settings): hosts sub-line suffix: every key of the table is shared |
| HOSTS_FROM | hosts from {0} | equipos de {0} | the settings popup (daneel settings): hosts source line; {0}: the file they all come from |
| MORE | ↓ {0} more | ↓ {0} más | the settings popup (daneel settings): a cut pending column's count line, the first keys left after it; {0}: how many |
| THEME_SUBLINE | {0} fields · {1} tokens, no colour, glyphs, the contrast rule | {0} campos · {1} tokens, sin color, glifos, la regla de contraste | the settings popup (daneel settings): theme sub-line; {0}: fields count, {1}: tokens count |
| PANEL_KEYS_SUFFIX |  · panel keys |  · teclas del tablero | the settings popup (daneel settings): "N fields · panel keys" suffix |
| NO_KEY_MATCHES | no key matches: / again to change the search | ninguna clave coincide: / de nuevo para cambiar la búsqueda | the settings popup (daneel settings): empty-search why (the / key empties the search) |
| NO_PLUGINS_YET | no plugins yet | aún no hay complementos | the settings popup (daneel settings): empty plugins why |
| NO_KEY_OF_SECTION | no key of this section is known | no se conoce ninguna clave de esta sección | the settings popup (daneel settings): empty section why |
| NO_MATCH | no match | sin coincidencia | the settings popup (daneel settings): empty result line (a search) |
| NOTHING_HERE_YET | nothing here yet | aún no hay nada aquí | the settings popup (daneel settings): empty result line (a section with nothing) |
| KEY_HEAD | key | clave | the settings popup (daneel settings): column head |
| VALUE_HEAD | value | valor | the settings popup (daneel settings): column head |
| SOURCE_HEAD | source | fuente | the settings popup (daneel settings): column head |
| SCOPE_HEAD | scope | ámbito | the settings popup (daneel settings): column head |
| PREFIX_NOTE | prefix keys · set in the Nix module | teclas de prefijo · se definen en el módulo de Nix | the settings popup (daneel settings): prefix note line (Nix writes the panel's keys) |
| ROW_NOTE | {0} · default {1} · apply: {2} | {0} · por defecto {1} · aplicar: {2} | the settings popup (daneel settings): note under a row; {0}: the key's doc, {1}: the default, {2}: the apply word |
| CAPTURING | {0}  {1}█  capturing · press the new key | {0}  {1}█  capturando · pulsa la nueva tecla | the settings popup (daneel settings): capture note; {0}: the action's name, {1}: the keys kept |
| ALREADY_ITS_KEY | {0} already its key | {0} ya es su tecla | the settings popup (daneel settings): capture note (already its key); {0}: the ✓ mark |
| TAKES_IT_FROM | {0} takes it from {1} | {0} se la quita a {1} | the settings popup (daneel settings): capture note (takes it); {0}: the ⚠ mark, {1}: the other action |
| NO_OTHER_PANEL | {0} no other panel action has {1} | {0} ninguna otra acción del tablero tiene {1} | the settings popup (daneel settings): capture note (free); {0}: the ✓ mark, {1}: the key |
| APPLY_WAITS_UNTIL | {0} {1} · Apply waits until it is | {0} {1} · Aplicar espera a que esté bien | the settings popup (daneel settings): note under a wrong row; {0}: the ✗ mark, {1}: what is wrong |
| SET_IN_NIX_WRITE | set in Nix · ⏎ or E writes local.toml · y copy as Nix | definido en Nix · ⏎ o E escribe local.toml · y copiar como Nix | the settings popup (daneel settings): locked-row note (a Nix file, local.toml free) |
| SET_IN_NIX_READONLY | set in Nix · read-only here · y copy as Nix | definido en Nix · solo lectura aquí · y copiar como Nix | the settings popup (daneel settings): locked-row note (a Nix file, local.toml locked too) |
| READONLY_WRITE | read-only here · ⏎ or E writes local.toml | solo lectura aquí · ⏎ o E escribe local.toml | the settings popup (daneel settings): locked-row note (no Nix file, local.toml free) |
| READ_ONLY_HERE | read-only here | solo lectura aquí | the settings popup (daneel settings): locked-row note and cell line |
| SET_IN_NIX_READONLY_HERE | set in Nix · read-only here | definido en Nix · solo lectura aquí | the settings popup (daneel settings): cell note of a Nix-linked host's key |
| CELL_NOTE | {0} · {1} · default {2} · apply: {3} | {0} · {1} · por defecto {2} · aplicar: {3} | the settings popup (daneel settings): cell note (hosts table); {0}: the key, {1}: the doc, {2}: the default, {3}: the apply word |
| PANEL_WORD | panel | tablero | the settings popup (daneel settings): the panel group header's first word, and its narrow form |
| PANEL_KEYS_FULL | apply: open · dim = not built yet · vim keys in grey | aplicar: abrir · atenuado = aún no disponible · teclas vim en gris | the settings popup (daneel settings): after "panel · panel.keys.*  ": the full panel group line |
| PANEL_KEYS_DIM | dim = not built yet | atenuado = aún no disponible | the settings popup (daneel settings): after "panel · panel.keys.*  ": the shorter panel group line |
| TOKEN_HEAD | token | token | the settings popup (daneel settings): token table head |
| DARK | dark | dark | the settings popup (daneel settings): token table head (the dark preset's name) |
| LIGHT | light | light | the settings popup (daneel settings): token table head (the light preset's name) |
| USED_FOR | used for | se usa para | the settings popup (daneel settings): token table head: what the token is for |
| CONTRAST_WIDE | contrast dark · light | contraste dark · light | the settings popup (daneel settings): token table head (wide): the contrast of both presets |
| CONTRAST | contrast | contraste | the settings popup (daneel settings): token table head (narrow) |
| YOURS_WITH | ↳ {0} {1}  — {2} yours {3} {4} | ↳ {0} {1}  — {2} tuyo {3} {4} | the settings popup (daneel settings): own-token line; {0}: the token, {1}: the value, {2}: the file, {3}: the ratio, {4}: the mark |
| YOURS_PLAIN | ↳ {0} {1}  — {2} yours {3} | ↳ {0} {1}  — {2} tuyo {3} | the settings popup (daneel settings): own-token line without a ratio; {0}: the token, {1}: the value, {2}: the file, {3}: the mark |
| ON_IT | on it {0} · {1} | sobre él {0} · {1} | the settings popup (daneel settings): token contrast figure; {0}, {1}: the two ratios |
| GROUND | ground | fondo | the settings popup (daneel settings): token contrast (a single ground): measured on the ground only |
| HOSTS_HINT | ⏎ edit a cell · tab cell · + add host · D doctor · X remove | ⏎ editar una celda · tab celda · + añadir equipo · D diagnóstico · X eliminar | the settings popup (daneel settings): hosts table hint line (⏎, tab, +, D, X are keys) |
| ADD_STEPS_START | add host  1 name  | añadir equipo  1 nombre  | the settings popup (daneel settings): add-flow steps line's prefix |
| STEP_2_SSH |  › 2 ssh  |  › 2 ssh  | the settings popup (daneel settings): add-flow steps line (step 2) |
| STEP_3_DELIVER |  › 3 deliver  |  › 3 deliver  | the settings popup (daneel settings): add-flow steps line (step 3) |
| STEP_4_DOCTOR |  › 4 doctor |  › 4 diagnóstico | the settings popup (daneel settings): add-flow steps line (step 4) |
| STEP_1_NAME | 1 name  | 1 nombre  | the settings popup (daneel settings): steps line when cut (step 1) |
| STEP_2_SSH_CUT | 2 ssh  | 2 ssh  | the settings popup (daneel settings): steps line when cut (step 2) |
| STEP_3_DELIVER_CUT | 3 deliver  | 3 deliver  | the settings popup (daneel settings): steps line when cut (step 3) |
| STEP_FROM_CONFIG |    ssh from ~/.ssh/config |    ssh desde ~/.ssh/config | the settings popup (daneel settings): steps line suffix (step 2): the ssh names offered |
| STEP_4_LINE | 4 doctor: A apply, then D · on stays off until you turn it on | 4 diagnóstico: A aplicar, luego D · queda apagado hasta que lo actives | the settings popup (daneel settings): add step 4 line (A applies, then D) |
| NO_OTHER_NAME | no other name in ~/.ssh/config: type one | no hay otro nombre en ~/.ssh/config: escribe uno | the settings popup (daneel settings): add step 2, no offers |
| OFFERS | offers | sugerencias | the settings popup (daneel settings): add step 2 label (the ssh names on offer) |
| KEYS_CHECK_LIVE | keys check  live · daneel keys check | revisión de teclas  en vivo · daneel keys check | the settings popup (daneel settings): keys-check block title (daneel keys check is the command) |
| PENDING | pending | pendiente | the settings popup (daneel settings): own-token source (the file word of a change not applied yet) |
| PENDING_COL_HEAD | pending · {0} | pendiente · {0} | the settings popup (daneel settings): pending column head; {0}: how many |
| NOTHING_PENDING | nothing pending | nada pendiente | the settings popup (daneel settings): pending column: nothing waits |
| IS_HOME_MANAGERS | {0} is Home Manager's | {0} es de Home Manager | the settings popup (daneel settings): pending column note; {0}: the shared file |
| PENDING_FOOT | A apply  U revert all | A aplicar  U revertir todo | the settings popup (daneel settings): pending column footer (A and U are keys) |
| APPLY_RELOADS | apply reloads · snoozes end | aplicar recarga · lo pospuesto termina | the settings popup (daneel settings): pending column: a reload or restart key is among the changes |
| RELOAD_NOW | R reload the service now | R recargar el servicio ahora | the settings popup (daneel settings): pending column (a reload waits) |
| WRITES_ATOMIC | writes are atomic, comments kept; a linked file is never written (exit 3) | las escrituras son atómicas, los comentarios se conservan; un archivo enlazado nunca se escribe (exit 3) | the settings popup (daneel settings): pending column block: what a write is |
| EXPORT_IMPORT_BLOCK | e export… P import…
export: the keys section, as TOML, to a file you name
import: a file's keys become pending changes, as a diff; checked like keys you press | e exportar… P importar…
exportar: la sección de teclas, como TOML, a un archivo que nombras
importar: las teclas de un archivo se convierten en cambios pendientes, como un diff; se comprueban como teclas que pulsas | the settings popup (daneel settings): pending column block (the keys section's export and import) |
| ALIAS | alias | alias | the settings popup (daneel settings): pending column block title (the hosts' alias) |
| ALIAS_BLOCK | The alias is what a chip and a pill's host tag say (at most 12 columns). | El alias es lo que dicen una ficha y la etiqueta de equipo de una píldora (como máximo 12 columnas). | the settings popup (daneel settings): pending column block: what the alias is |
| ON_SSH_DELIVER_TITLE | on, ssh, deliver | activado, ssh, deliver | the settings popup (daneel settings): pending column block title (the hosts' on, ssh and deliver columns) |
| ON_SSH_DELIVER_BLOCK | Off: never asked, kept in the file; set in a machine's own table, it hides a host from that machine only. Streamed needs nothing installed but its panes cannot open in a tab, and its key may run anything. | Off: nunca se pregunta, se conserva en el archivo; definido en la tabla de un equipo, oculta un equipo solo para ese equipo. Streamed no necesita nada instalado, pero sus paneles no pueden abrirse en una pestaña, y su tecla puede ejecutar cualquier cosa. | the settings popup (daneel settings): pending column block: off and streamed (the enabled and deliver values, kept as typed) |
| ADD_HOST_TITLE | add host | añadir equipo | the settings popup (daneel settings): pending column block title (+ is the key) |
| ADD_HOST_BLOCK | Name, then ssh (offered from ~/.ssh/config, as init --detect), then deliver, then the doctor live. Nothing that grants access is automated: a key line is printed for a person to add. | Nombre, luego ssh (ofrecido desde ~/.ssh/config, como init --detect), luego deliver, luego el diagnóstico en vivo. Nada que conceda acceso se automatiza: se imprime una línea de clave para que la añada una persona. | the settings popup (daneel settings): pending column block: the add flow, step by step |
| HOME_MANAGER_TITLE | home manager | home manager | the settings popup (daneel settings): pending column block title (Home Manager writes the file) |
| HOME_MANAGER_BLOCK | With hosts declared in Nix, an edit here writes the same key to local.toml (override locally) or is copied as Nix. | Con los equipos declarados en Nix, editar aquí escribe la misma clave en local.toml (sobrescribir en local) o se copia como Nix. | the settings popup (daneel settings): pending column block: an edit of a host declared in Nix |
| NAME | name | nombre | the settings popup (daneel settings): hosts table column heads: the name, the alias, whether it is on, the ssh, the deliver, the wake, the colour, what it is now |
| SSH | ssh | ssh | the settings popup (daneel settings): hosts table column head: the ssh it connects to |
| DELIVER | deliver | deliver | the settings popup (daneel settings): hosts table column head: how the agent is delivered |
| COLOUR | colour | color | the settings popup (daneel settings): hosts table column head: the colour chip |
| NOW | now | ahora | the settings popup (daneel settings): hosts table column head: what it is now (adding) |
| LAYERS_LAST_WINS | layers, last wins | capas, la última gana | the settings popup (daneel settings): layers rail heading |
| REMOVED | (removed) | (eliminado) | the settings popup (daneel settings): a host's table is pending removal: the value cell says so |
| DEFAULT_PAREN | (default) | (por defecto) | the settings popup (daneel settings): a key pending unset: the value cell says so |
| BEING_ADDED |  + {0} being added |  + {0} añadiéndose | the settings popup (daneel settings): header, after the host count; {0}: how many are being added |
| EXPORT_PROMPT | export keys to (a file that is not there yet; ~/ is home):  | exportar teclas a (un archivo que aún no existe; ~/ es el home):  | the settings popup (daneel settings): the text-edit prompt line (e) |
| IMPORT_PROMPT | import keys from (a file; ~/ is home):  | importar teclas de (un archivo; ~/ es el home):  | the settings popup (daneel settings): the text-edit prompt line (P) |
| HINT_FIELD | ↑↓ field | ↑↓ campo | the settings popup (daneel settings): footer hint (↑↓ moves between fields) |
| HINT_SECTION | ←→ section | ←→ sección | the settings popup (daneel settings): footer hint (←→ moves between sections) |
| HINT_EDIT | ⏎ edit | ⏎ editar | the settings popup (daneel settings): footer hint (⏎ edits) |
| HINT_TOGGLE | space toggle | space alternar | the settings popup (daneel settings): footer hint (space toggles) |
| HINT_SEARCH | / search all keys | / buscar en todas las claves | the settings popup (daneel settings): footer hint (/ searches every key) |
| HINT_WAKE_COLOUR | wake, colour: not built yet | despertar, color: aún no disponible | the settings popup (daneel settings): footer hint (hosts table: wake and colour are not built) |
| FOOT_ESC_CLOSE | esc close | esc cerrar | the settings popup (daneel settings): footer (esc closes) |
| FOOT_GO | ⏎ go · esc cancels | ⏎ ir · esc cancela | the settings popup (daneel settings): footer (⏎ goes, esc cancels) |
| FOOT_NEXT | ⏎ next · esc cancel | ⏎ siguiente · esc cancelar | the settings popup (daneel settings): footer (add step 1) |
| FOOT_SSH_NAMES | ↑↓ ssh names from ~/.ssh/config · ⏎ next · esc cancel | ↑↓ nombres ssh de ~/.ssh/config · ⏎ siguiente · esc cancelar | the settings popup (daneel settings): footer (add step 2) |
| FOOT_DELIVER | space or ↑↓ deliver · ⏎ add, off for now · joins off until the doctor passes · esc cancel | space o ↑↓ deliver · ⏎ añadir, apagado por ahora · se une apagado hasta que pase el diagnóstico · esc cancelar | the settings popup (daneel settings): footer (add step 3) |
| FOOT_DOCTOR_AGAIN | A apply · D doctor again · joins off until the doctor passes · esc cancel | A aplicar · D diagnóstico otra vez · se une apagado hasta que pase el diagnóstico · esc cancelar | the settings popup (daneel settings): footer (add step 4) |
| FOOT_TAKE_IT | ⏎ take it  tab another  ⌫ none  esc keep | ⏎ tomarla  tab otra  ⌫ ninguna  esc conservar | the settings popup (daneel settings): footer (capture, a key was pressed) |
| FOOT_ANY_KEY | any key is taken, esc and ⏎ too · ctrl-c cancels | se captura cualquier tecla, también esc y ⏎ · ctrl-c cancela | the settings popup (daneel settings): footer (capture, nothing pressed yet) |
| FOOT_KEYS_RELOAD | K keys check  e export  P import · R reload · A apply · U revert all · Z default · esc close | K revisar teclas  e exportar  P importar · R recargar · A aplicar · U revertir todo · Z por defecto · esc cerrar | the settings popup (daneel settings): footer (keys + a reload waits) |
| FOOT_KEYS | K keys check  e export  P import · A apply · U revert all · u revert · Z default · esc close | K revisar teclas  e exportar  P importar · A aplicar · U revertir todo · u revertir · Z por defecto · esc cerrar | the settings popup (daneel settings): footer (keys) |
| FOOT_COLOUR | type a colour, #rrggbb · ⏎ take it · esc cancels | escribe un color, #rrggbb · ⏎ tómalo · esc cancela | the settings popup (daneel settings): footer (a token is being edited) |
| FOOT_THEME | A apply · u revert · Z default · y copy as Nix · I explain | A aplicar · u revertir · Z por defecto · y copiar como Nix · I explicar | the settings popup (daneel settings): footer (theme table) |
| FOOT_HOSTS | A apply · u revert field · + add host · D doctor · E override locally · esc back · close | A aplicar · u revertir campo · + añadir equipo · D diagnóstico · E sobrescribir en local · esc volver · cerrar | the settings popup (daneel settings): footer (hosts) |
| FOOT_HOSTS_RELOAD | R reload · A apply · u revert field · + add host · D doctor · E override locally · esc back · close | R recargar · A aplicar · u revertir campo · + añadir equipo · D diagnóstico · E sobrescribir en local · esc volver · cerrar | the settings popup (daneel settings): footer (hosts + a reload waits) |
| FOOT_FIELDS_RELOAD | R reload the service now · A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · esc close | R recargar el servicio ahora · A aplicar · U revertir todo · u revertir campo · Z por defecto · E sobrescribir en local · y copiar como Nix · esc cerrar | the settings popup (daneel settings): footer (fields + a reload waits) |
| FOOT_FIELDS | A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · I explain · esc close | A aplicar · U revertir todo · u revertir campo · Z por defecto · E sobrescribir en local · y copiar como Nix · I explicar · esc cerrar | the settings popup (daneel settings): footer (fields) |
| SEARCH_LABEL | search: {0} | buscar: {0} | the settings popup (daneel settings): search line label; {0}: what is typed and the cursor |
| BROKEN_TITLE | daneel settings · the configuration does not load | ajustes de daneel · la configuración no carga | the settings popup (daneel settings): broken-frame title |
| BROKEN_NOTE | … (daneel config validate shows all of it) | … (daneel config validate lo muestra todo) | the settings popup (daneel settings): broken-frame note (daneel config validate is the command) |
| BROKEN_FOOT | fix the file, then R reads it again · esc close | arregla el archivo, luego R lo vuelve a leer · esc cerrar | the settings popup (daneel settings): broken-frame footer (R reads the files again) |
| HIDDEN_SETS_AFTER | {0} sets it after config.toml: change it there, or E overrides it here | {0} lo define después de config.toml: cámbialo allí, o E lo sobrescribe aquí | the settings popup (daneel settings): said: the winning layer, after config.toml; {0}: the source |
| HOST_IN_MANY_FILES | {0} is set in more than one file: remove it in each with daneel config unset | {0} está definido en más de un archivo: quítalo de cada uno con daneel config unset | the settings popup (daneel settings): said (add, a host in several files); {0}: the host |
| HOST_IN_CONFIG_D | {0} is set in config.d: change it there with daneel config set | {0} está definido en config.d: cámbialo allí con daneel config set | the settings popup (daneel settings): said (add, a host in config.d); {0}: the host |
| OWN_MACHINE | {0} is this machine: on, ssh and deliver are built in; only the alias changes | {0} es este equipo: activado, ssh y deliver están integrados; solo cambia el alias | the settings popup (daneel settings): said: this machine's own row; {0}: its name |
| MARKED_REMOVAL | {0} is marked for removal: u reverts it | {0} está marcado para eliminar: u lo revierte | the settings popup (daneel settings): said (remove); {0}: the host |
| NOT_A_KEY | {0} is not a key: the hosts table changes it | {0} no es una clave: la tabla de equipos la cambia | the settings popup (daneel settings): said: a row that is no key; {0}: the key |
| READ_ONLY_HERE_WHY | {0} is read-only here: {1} | {0} es de solo lectura aquí: {1} | the settings popup (daneel settings): said: the change's file is read-only; {0}: the key or host, {1}: why |
| CAPTURE_REFUSED | {0}: tried {1} · {2} {3} · refused, {4} kept | {0}: se probó {1} · {2} {3} · rechazado, {4} se mantiene | the settings popup (daneel settings): said (a refused capture); {0}: the name, {1}: what was tried, {2}: the ✗ mark, {3}: why, {4}: what it keeps |
| ALSO_KEY_OF | {0} is also the key of {1} | {0} es también la tecla de {1} | the settings popup (daneel settings): said (a taken key); {0}: the key, {1}: the other action |
| NOT_WRITTEN_APPLY | {0} is not written yet: A apply, then D | {0} aún no está escrito: A aplica y luego D | the settings popup (daneel settings): said (D on a host not written yet); {0}: the host |
| DOCTOR_RUNNING | a doctor is running: esc drops it | hay un diagnóstico en curso: esc lo descarta | the settings popup (daneel settings): said: a doctor is already running |
| DOCTOR_OF | doctor of {0}… | diagnóstico de {0}… | the settings popup (daneel settings): said, while the doctor runs; {0}: the host |
| EVERY_CHANGE_REVERTED | every change reverted | todos los cambios revertidos | the settings popup (daneel settings): said (U reverted everything) |
| DEFAULT_ALREADY | {0} is the default already | {0} ya es el valor por defecto | the settings popup (daneel settings): said (Z on the default); {0}: the key |
| NOT_SET_IN | {0} is not set in {1}; {2} sets it | {0} no está definido en {1}; {2} lo define | the settings popup (daneel settings): said (Z on a key set elsewhere); {0}: the key, {1}: the file, {2}: the source |
| NO_VALUE_TO_COPY | {0} has no value to copy: {1} | {0} no tiene valor que copiar: {1} | the settings popup (daneel settings): said (y on a value that is empty); {0}: the key, {1}: "⏎ types one" |
| TYPES_ONE | ⏎ types one | ⏎ escribe uno | the settings popup (daneel settings): said (inside NO_VALUE_TO_COPY): ⏎ types the value |
| SET_NOWHERE_DEFAULT | {0}: set nowhere, the default | {0}: no definido en ningún sitio, el valor por defecto | the settings popup (daneel settings): said (I on a key set nowhere); {0}: the key |
| OVER |  over  |  sobre  | the settings popup (daneel settings): said (I): the word that joins the layers, winner first |
| NOTHING_TO_APPLY | nothing to apply | nada que aplicar | the settings popup (daneel settings): said (A with nothing pending) |
| HOST_NEEDS_NAME | a host needs a name | un equipo necesita un nombre | the settings popup (daneel settings): said (add step 1) |
| NAME_STARTS_LT | a name cannot start with < | un nombre no puede empezar por < | the settings popup (daneel settings): said (add step 1) |
| NAME_32_CHARS | a name has at most 32 characters | un nombre tiene como máximo 32 caracteres | the settings popup (daneel settings): said (add step 1) |
| NAME_RULE | a name is lower-case letters, digits and -, starting with a letter or a digit | un nombre son letras minúsculas, dígitos y -, empezando por una letra o un dígito | the settings popup (daneel settings): said (add step 1) |
| HOST_ALREADY | {0} is a host already | {0} ya es un equipo | the settings popup (daneel settings): said (add step 1); {0}: the name |
| HM_WRITES | Home Manager writes {0}: add the host there, programs.daneel.settings.hosts.NAME.ssh = "ALIAS"; | Home Manager escribe {0}: añade allí el equipo, programs.daneel.settings.hosts.NAME.ssh = "ALIAS"; | the settings popup (daneel settings): said (add, locked shared); {0}: the file Home Manager writes |
| HOSTS_GO_INTO | hosts go into {0}, and that is not Daneel's to write here: add the host by hand | los equipos van en {0}, y eso no lo escribe Daneel aquí: añade el equipo a mano | the settings popup (daneel settings): said (add, locked shared); {0}: the file the hosts go into |
| ADDING_CANCELLED | adding {0} cancelled | añadir {0} cancelado | the settings popup (daneel settings): said (add cancelled); {0}: the name |
| SSH_NEEDS_NAME | ssh needs a name: an alias of ~/.ssh/config or user@host | ssh necesita un nombre: un alias de ~/.ssh/config o user@host | the settings popup (daneel settings): said (add step 2, empty ssh) |
| NOT_WRITTEN_DROPPED | {0} was not written: its pending changes are dropped | {0} no se escribió: sus cambios pendientes se descartan | the settings popup (daneel settings): said (remove of a host never written); {0}: the host |
| MARKED_REMOVAL_ALREADY | {0} is marked for removal already: u reverts it | {0} ya está marcado para eliminar: u lo revierte | the settings popup (daneel settings): said (remove, already marked); {0}: the host |
| REMOVE_SELF | {0} is this machine: removes its table hosts.{0} from {1} (its alias and the rest it sets there); the machine stays{2} | {0} es este equipo: quita su tabla hosts.{0} de {1} (su alias y lo demás que define allí); el equipo se queda{2} | the settings popup (daneel settings): said (remove of this machine); {0}: the name, {1}: the file, {2}: the shared-file tail |
| LOSE_HOST_SHARED |  here, and other machines that share that file lose this host |  aquí, y otros equipos que comparten ese archivo pierden este equipo | the settings popup (daneel settings): said (remove of this machine, shared file): the tail after REMOVE_SELF |
| KEYS_WRITTEN_TO | keys written to {0}{1} | teclas escritas en {0}{1} | the settings popup (daneel settings): said (export); {0}: the path, {1}: the pending tail |
| PENDING_NOT_IN |  (pending changes are not in it: A applies them) |  (los cambios pendientes no están en él: A los aplica) | the settings popup (daneel settings): said (export, with pending changes); the leading space is kept |
| APPLIED_SHOWN | applied {0}: shown the next time a popup opens | aplicado {0}: se mostrará la próxima vez que se abra un popup | the settings popup (daneel settings): said (apply); {0}: how many |
| APPLIED_RELOAD | applied {0} · R reloads the service now (about 2 s) | aplicado {0} · R recarga el servicio ahora (unos 2 s) | the settings popup (daneel settings): said (apply + a reload waits); {0}: how many |
| APPLIED | applied | aplicado | the settings popup (daneel settings): the reload message's fallback word |
| COPIED | copied: {0} | copiado: {0} | the settings popup (daneel settings): said (copy as Nix); {0}: the line |
| WAITING_FOR_DOCTOR | waiting for the doctor of {0} to close its connection… | esperando al diagnóstico de {0} para cerrar su conexión… | the settings popup (daneel settings): said (leaving, a doctor still runs); {0}: the hosts, joined |
| SERVICE_READS_AFTER | the service reads it after the reload that runs | el servicio lo leerá tras la recarga en curso | the settings popup (daneel settings): said (a reload was asked while one runs) |
| RELOADING | reloading the service… (about 2 s) | recargando el servicio… (unos 2 s) | the settings popup (daneel settings): said (a reload begins) |
| SERVICE_READ_AGAIN | the service read the configuration again | el servicio volvió a leer la configuración | the settings popup (daneel settings): said (the reload finished) |
| WAITING_FOR_SERVICE | waiting for the service to read the configuration · esc leaves without it | esperando a que el servicio lea la configuración · esc sale sin ella | the settings popup (daneel settings): said (closing, waiting for the service) |
| LEFT_BEFORE_RELOAD | left before the service was reloaded: daneel client reload if it keeps its old settings | saliste antes de recargar el servicio: daneel client reload si conserva sus ajustes antiguos | the settings popup (daneel settings): toast on the way out (daneel client reload is the command) |
| DANEEL_NOT_FOUND | this daneel cannot be found; run daneel client reload | no se encuentra este daneel; ejecuta daneel client reload | the settings popup (daneel settings): reload error reason (daneel client reload is the command) |
| IT_FAILED | it failed | falló | the settings popup (daneel settings): reload error reason (nothing else was said) |
| NO_ANSWER_IN | no answer in {0} s | sin respuesta en {0} s | the settings popup (daneel settings): reload error reason; {0}: the seconds waited |
| DOCTOR_OK | {0} ok | {0} ok | the settings popup (daneel settings): the doctor's summary, second part; {0}: how many are ok |
| HOSTS | {0} host / {0} hosts | {0} equipo / {0} equipos | the settings popup (daneel settings): settings: the hosts count, in the hosts table sub-lines (by the count: 1 / other) |
| SEARCH_ACT | {0} match · ⏎ or ↓ to act on them / {0} matches · ⏎ or ↓ to act on them | {0} coincidencia · ⏎ o ↓ para actuar sobre ellas / {0} coincidencias · ⏎ o ↓ para actuar sobre ellas | the settings popup (daneel settings): settings: the search line while typing, by the match count (by the count: 1 / other) |
| SEARCH_END | {0} match · esc ends the search here / {0} matches · esc ends the search here | {0} coincidencia · esc termina la búsqueda aquí / {0} coincidencias · esc termina la búsqueda aquí | the settings popup (daneel settings): settings: the search line once ⏎ or ↓ ended the typing, by the match count (by the count: 1 / other) |
| INCLUDED_NOT_READ | {0} included file not read / {0} included files not read | {0} archivo incluido sin leer / {0} archivos incluidos sin leer | the settings popup (daneel settings): settings, add step 2: ssh Include files not read, by the count (by the count: 1 / other) |
| APPLY_WAITS_WRONG | apply waits: {0} field is wrong / apply waits: {0} fields are wrong | aplicar espera: {0} campo incorrecto / aplicar espera: {0} campos incorrectos | the settings popup (daneel settings): settings: Apply waits while fields are wrong, by the count (by the count: 1 / other) |
| CAPTURE_LEFT |   {0} is left with no key /   {0} are left with no key |   {0} se queda sin tecla /   {0} se quedan sin tecla | the settings popup (daneel settings): settings, capture: actions left with no key, by the count of the names (by the count: 1 / other) |
| REMOVAL_DROPPED | {0} pending change of {1} dropped: the removal replaces it / {0} pending changes of {1} dropped: the removal replaces them | {0} cambio pendiente de {1} descartado: la eliminación lo reemplaza / {0} cambios pendientes de {1} descartados: la eliminación los reemplaza | the settings popup (daneel settings): settings, remove: pending changes dropped, by the count (by the count: 1 / other) |
| IMPORTED | imported {0} key / imported {0} keys | importada {0} tecla / importadas {0} teclas | the settings popup (daneel settings): settings, import: keys imported, by the count (by the count: 1 / other) |
| OTHER_ACTION_LOSE |  · {0} other action loses a key /  · {0} other actions lose a key |  · {0} otra acción pierde una tecla /  · {0} otras acciones pierden una tecla | the settings popup (daneel settings): settings, import: other actions that lose a key, by the count (by the count: 1 / other) |
| OTHER_SETTING_LEFT |  · {0} other setting left out (config import takes those) /  · {0} other settings left out (config import takes those) |  · {0} otro ajuste omitido (config import los toma) /  · {0} otros ajustes omitidos (config import los toma) | the settings popup (daneel settings): settings, import: other settings left out, by the count (by the count: 1 / other) |
| WRONG | {0}{1} wrong / {0}{1} wrong | {0}{1} incorrecto / {0}{1} incorrectos | the settings popup (daneel settings): settings, the header: fields that are wrong; {0}: a glyph, {1}: how many (by the count: 1 / other) |
| HEADER_PENDING | ●{0} pending / ●{0} pending | ●{0} pendiente / ●{0} pendientes | the settings popup (daneel settings): settings, the header: pending changes; {0}: how many (by the count: 1 / other) |
| HOSTS_ABOVE | ↑ {0} host above / ↑ {0} hosts above | ↑ {0} equipo arriba / ↑ {0} equipos arriba | the settings popup (daneel settings): settings, the hosts table cut: hosts above what is shown, by the count (by the count: 1 / other) |
| MORE_HOSTS | ↓ {0} more host / ↓ {0} more hosts | ↓ {0} equipo más / ↓ {0} equipos más | the settings popup (daneel settings): settings, the hosts table cut: hosts below what is shown, by the count (by the count: 1 / other) |
| N_FIELDS | {0} field / {0} fields | {0} campo / {0} campos | the settings popup (daneel settings): settings, after a section's name: its fields, by the count (by the count: 1 / other) |
| PENDING_NOT_APPLIED | {0} pending, not applied: esc again leaves it, A applies it / {0} pending, not applied: esc again leaves them, A applies | {0} pendiente, sin aplicar: esc otra vez lo deja, A lo aplica / {0} pendientes, sin aplicar: esc otra vez los deja, A aplica | the settings popup (daneel settings): settings, esc with pending changes, by the count (by the count: 1 / other) |
| DOCTOR_OPTIONAL | {0} optional / {0} optional | {0} opcional / {0} opcionales | the settings popup (daneel settings): settings, the doctor's summary, last part: optional checks (a check: sprawdzenie, neuter) (by the count: 1 / other) |
| DOCTOR_CHECKS | {0} check / {0} checks | {0} comprobación / {0} comprobaciones | the settings popup (daneel settings): settings, the doctor's summary, first part: checks run (by the count: 1 / other) |
| DOCTOR_NEED | {0} needs a person / {0} need a person | {0} necesita a una persona / {0} necesitan a una persona | the settings popup (daneel settings): settings, the doctor's summary, third part: checks that need a person (by the count: 1 / other) |
| ACTION_LIST | list the actions | listar las acciones | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CLIENT_BACK | back to where next came from | volver a donde estabas | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): the back of the next-that-needs-you jump drawn: under the palette's list, when this action is selected |
| CLIENT_NEXT | the next pane that waits for somebody, on any host | el siguiente panel que espera, en cualquier equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): drawn: under the palette's list, when this action is selected |
| CLIENT_RELOAD | the service reads the configuration again (a restart of the user service) | el servicio vuelve a leer la configuración (un reinicio del servicio de usuario) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_DIFF | what is configured against what the running service runs | lo configurado frente a lo que ejecuta el servicio en marcha | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): configured values against what the running service runs |
| CONFIG_EXPLAIN | say what is configured, and where | decir qué está configurado y dónde | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_EXPORT | what the configuration sets, as TOML to carry to another machine | lo que fija la configuración, como TOML para llevarlo a otro equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| CONFIG_GET | one key: its value, default, file, scope and what applies it | una clave: su valor, el valor por defecto, el fichero, el ámbito y qué la aplica | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): one configuration key |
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
| PANEL_CLOSE_VIEW | close the tab that shows the pane here (a view of another machine's) | cerrar la pestaña que muestra aquí el panel (una vista del panel de otro equipo) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): the tab is a view: the pane's home is another machine |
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
| PANEL_MISSED | the notifications that were missed, in place of the queue | los avisos perdidos, en lugar de la cola | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): the missed notifications, shown where the queue is |
| PANEL_MOVE | move the pane to another machine (not built yet) | mover el panel a otro equipo (aún no disponible) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_NEW | a new session on the selected row's host, in its folder | una sesión nueva en el equipo de la fila seleccionada, en su carpeta | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_NEXT_GROUP | the first pane of the next machine | el primer panel del siguiente equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_OPEN | open the pane | abrir el panel | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PAGE_DOWN | a page down | una página abajo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PAGE_UP | a page up | una página arriba | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_PEEK | a glance at the pane, read-only, no tab | un vistazo al panel, solo lectura, sin pestaña | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): peek: read-only, no tab |
| PANEL_PREV_GROUP | the first pane of the machine before | el primer panel del equipo anterior | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_RENAME | rename the pane's tab (this machine's) | renombrar la pestaña del panel (la de este equipo) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): the tab is this machine's: the pane may be another's |
| PANEL_SEEN | a pane that is done no longer waits | un panel terminado ya no espera | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_SHOW | show every machine's panes and pick one | los paneles de cada equipo, para elegir uno | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): drawn: under the palette's list, when this action is selected |
| PANEL_SNOOZE | an ask off the queue for 15 minutes, or back on it | posponer una pregunta durante 15 minutos o reactivarla | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): snooze/unsnooze: a question off the queue for 15 minutes, or back on it |
| PANEL_STATE | only show what asks, failed, is done or works | solo: pregunta, error, hecho o en curso | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): drawn: under the palette's list, when this action is selected |
| PANEL_UNDO | the last snooze, seen or rename done in the panel, for 30 s | deshacer lo último pospuesto, visto o renombrado en el tablero, en los 30 s siguientes | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): undo, for 30 s: the last snooze, seen or rename in the panel |
| PANEL_UP | the pane before | el panel anterior | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| PANEL_VIEW | a view of the pane whose keys reach nothing there (i types into it) | una vista del panel donde tus teclas no llegan (con i escribes en él) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): view only: i types into it |
| PANEL_WAKE | wake the pane's host (not built yet) | despertar el equipo del panel (aún no disponible) | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SESSION_LIST | list the tmux panes of every host | listar los paneles de tmux de cada equipo | action summaries (the palette draws those marked drawn; `daneel actions` prints the English) |
| SESSION_NEW | a tmux window in a folder of a host, with an agent or a shell | ventana tmux en una carpeta de un equipo: agente o shell | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): the New session dialog drawn: under the palette's list, when this action is selected |
| SETTINGS_SHOW | every key, where it comes from, pending changes and Apply | cada clave, de dónde viene, los cambios pendientes y Apply | action summaries (the palette draws those marked drawn; `daneel actions` prints the English): the Settings popup; Apply is its button, English until Settings is translated (change both together) drawn: under the palette's list, when this action is selected |
| NO_ASK_SNOOZE | it does not ask now: only an ask can be snoozed | ahora no pregunta nada: solo se puede posponer una pregunta | the bar's chips and the service's toasts (drawn by tmux from the client service): toast (Failure, ✗) on the hosts line: a snooze was asked for something that does not ask |
| BACK_ONLINE | {0} back online | {0} vuelve a estar en línea | the bar's chips and the service's toasts (drawn by tmux from the client service): toast (Host, ●): a host that was down is back; {0}: the host |
| STILL | {0} · still {1} · daneel doctor | {0} · sigue {1} · daneel doctor | the bar's chips and the service's toasts (drawn by tmux from the client service): toast (Failure, ⚠): a host still has the same trouble; {0}: the host, {1}: the trouble's word (a text) |
| NEEDS_PERSON | {0} · {1} · daneel doctor | {0} · {1} · daneel doctor | the bar's chips and the service's toasts (drawn by tmux from the client service): toast (Failure, ⚠): a host needs a person; {0}: the host, {1}: the trouble's word (a text) |
| LOST_RETRYING | {0} lost · retrying | {0} perdido · reintentando | the bar's chips and the service's toasts (drawn by tmux from the client service): toast (Host, ◐): a host dropped and is retried; {0}: the host |
| PREFIX_A_GOES | {0} {1} {2} {3} · prefix a goes there | {0} {1} {2} {3} · prefix a va allí | the bar's chips and the service's toasts (drawn by tmux from the client service): toast (Host, !): an agent's news; {0}: the host label, {1}: window index, {2}: window name, {3}: its state's words (error or asks) |
| UNSEEN | unseen | sin ver | the bar's chips and the service's toasts (drawn by tmux from the client service): bar chip, the counts' words: done but not yet seen |
| SINCE | since {0} | desde {0} | the bar's chips and the service's toasts (drawn by tmux from the client service): bar chip: since when a host is down; {0}: the time (HH:MM) |
| STALE | stale | obsoleto | the bar's chips and the service's toasts (drawn by tmux from the client service): bar chip: a host silent past stale.after (·) |
| STALE_SEEN | stale, seen {0}m ago | obsoleto, visto hace {0}m | the bar's chips and the service's toasts (drawn by tmux from the client service): bar chip: a stale host, and how long ago it was seen; {0}: minutes |
| NOTHING_RUNNING | nothing running | nada en curso | the bar's chips and the service's toasts (drawn by tmux from the client service): bar chip calm text: idle, panes exist |
| NOTHING_OPEN | nothing open | nada abierto | the bar's chips and the service's toasts (drawn by tmux from the client service): bar chip calm text: nothing at all |
| NOTHING_ELSE_WAITS | nothing else waits for you | nada más te espera | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the toast `prefix a` says on the hosts line when its chain has been at every pane that waits |
| WORKING_PIECE |  · {0} working |  · {0} en curso | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the toast's piece after "nothing needs you": {0} how many panes are working |
| NOWHERE | no place to go back to · the chain starts at the next jump | no hay adónde volver · la cadena empieza en el siguiente salto | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the toast `prefix b` says on the hosts line when no chain began |
| PEEK_TITLE | peek {0}  | vistazo {0}  | the bar's tmux menus (daneel menu) and the words own.rs draws in them: Peek's popup title, before the window's name: {0} the host as shown |
| COUNTS_HEAD | needs you | te necesita | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's title, before its counts |
| NOTHING_WAITS | nothing waits | nada espera | the bar's tmux menus (daneel menu) and the words own.rs draws in them: why Next that needs you is greyed: nothing waits |
| NONE_IS_DONE | none is done | ninguno está hecho | the bar's tmux menus (daneel menu) and the words own.rs draws in them: why Mark all done seen is greyed: no pane is done |
| NONE_ASKS | none asks | ninguno pregunta | the bar's tmux menus (daneel menu) and the words own.rs draws in them: why Snooze all asks is greyed: no pane asks |
| PANEL | Panel | Tablero | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's first item: Daneel's panel |
| ONLY_ASKS | Only what asks | Solo lo que pregunta | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's second item: the panel, only the panes that ask |
| BACK_ITEM | Back | Volver | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's Back item |
| MARK_ALL_DONE_SEEN | Mark all done seen | Marcar todo lo hecho como visto | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's item: mark every done pane seen |
| MARK_ALL_DONE_SEEN_COUNT | Mark all done seen ({0}) | Marcar todo lo hecho como visto ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's item with its count: {0} how many are done |
| SNOOZE_ALL_ASKS | Snooze all asks | Posponer todas las preguntas | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's item: snooze every pane that asks |
| SNOOZE_ALL_ASKS_COUNT | Snooze all asks ({0}) | Posponer todas las preguntas ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's item with its count: {0} how many ask |
| UNSNOOZE_ALL_COUNT | Unsnooze all ({0}) | Reactivar todas ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's item with its count: {0} how many are snoozed |
| NOTIFICATIONS | Notifications… | Avisos… | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's item: the missed notifications |
| NOTIFICATIONS_COUNT | Notifications… ({0}) | Avisos… ({0}) | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's item with its count: {0} how many were missed |
| WHAT_TO_DO_TITLE | what to do | qué hacer | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the fix popup's title (lower case) |
| PEEK_KEYS_OPEN |  · ⏎ open · esc |  · ⏎ abrir · esc | the bar's tmux menus (daneel menu) and the words own.rs draws in them: Peek's popup title, its key words for a pane of this machine (⏎ and esc stay as typed) |
| PEEK_KEYS_VIEW |  · ⏎ open · v view only · esc |  · ⏎ abrir · v solo ver · esc | the bar's tmux menus (daneel menu) and the words own.rs draws in them: Peek's popup title, its key words for another machine's pane (v, ⏎ and esc stay as typed) |
| PEEK_LIVE |  · live, read-only |  · en vivo, solo lectura | the bar's tmux menus (daneel menu) and the words own.rs draws in them: Peek's popup title: the pane is shown live, read-only |
| SETUP_TITLE | setup | configuración | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the setup popup's title |
| NEW_SESSION_TITLE | new session | nueva sesión | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the new-session dialog's title (lower case) |
| EXPORT_MENU_TITLE | export {0} · {1} as | exportar {0} · {1} como | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the Export as ▸ menu's title: {0} the host, {1} the tab |
| COMMAND_PALETTE_ITEM | Command palette | Paleta de órdenes | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the bar menu's item: the command palette |
| KEYS_AND_HELP | Keys and help | Teclas y ayuda | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the bar menu's item: the help screen |
| ADD_A_HOST | Add a host… | Añadir un equipo… | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the bar menu's item: the setup, at its hosts |
| CONFIG_DOES_NOT_LOAD |  · the configuration does not load |  · la configuración no carga | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the suffix of a greyed bar-menu item when the configuration does not load |
| CONFIG_DOES_NOT_LOAD_TITLE | daneel · the configuration does not load | daneel · la configuración no carga | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the bar menu's title with no configuration to read |
| ALIAS_PROMPT | alias of {0} (empty: the name): | alias de {0} (vacío: el nombre): | the bar's tmux menus (daneel menu) and the words own.rs draws in them: tmux's prompt for Rename (alias)…: {0} the host's name |
| HOST_TITLE | {0} — {1} | {0} — {1} | the bar's tmux menus (daneel menu) and the words own.rs draws in them: a host chip menu's title: {0} the host as shown, {1} its state (both are texts of this table); one text, so that a language can order them its way |
| BAR_TITLE | daneel{0} · {1} host, {2} online / daneel{0} · {1} hosts, {2} online | daneel{0} · {1} equipo, {2} en línea / daneel{0} · {1} equipos, {2} en línea | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the bar menu's title: {0} this machine's own name with its leading dot, or empty; {1} the host count; {2} how many are online (by the count: 1 / other) |
| SNOOZED_PIECE |  · {0} snoozed /  · {0} snoozed |  · {0} pospuesto /  · {0} pospuestos | the bar's tmux menus (daneel menu) and the words own.rs draws in them: after a host's line in a menu: its snoozed panes; {0}: how many (by the count: 1 / other) |
| COUNTS_ASKS | {0} asks / {0} asks | {0} pregunta / {0} preguntas | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's title, after its head: panes that ask (by the count: 1 / other) |
| COUNTS_ERRORS | {0} error / {0} error | {0} error / {0} errores | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's title: panes with an error (by the count: 1 / other) |
| COUNTS_DONE | {0} done / {0} done | {0} hecho / {0} hechos | the bar's tmux menus (daneel menu) and the words own.rs draws in them: the counts menu's title: panes that are done (by the count: 1 / other) |
| IS_BACK | {0} is back | {0} ha vuelto | desktop notifications: a host that comes back after it was stale: its one line; {0}: the host |
| ITEM_WHERE | {0} · tab {1}{2}{3} {4} | {0} · pestaña {1}{2}{3} {4} | desktop notifications: one item's line: where it is; {0}: the host, {1}: the tab, {2}: the tab's name, {3}: the pane, {4}: what it says (asks, error, done) |
| GO_TO_NEXT | Go to the next | Ir al siguiente | desktop notifications: a button: the body of a group, the next item that needs you |
| OPEN_PANEL | Open the panel | Abrir el tablero | desktop notifications: a button of a group |
| OPEN | Open | Abrir | desktop notifications: a button of one item, and its body |
| SNOOZE_BUTTON | Snooze {0} m | Posponer {0} min | desktop notifications: a button of one item that asks; {0}: minutes |
| HOSTS_BACK | {0} host is back / {0} hosts are back | {0} equipo ha vuelto / {0} equipos han vuelto | desktop notifications: a group's title when only hosts came back (two or more); {0}: how many (by the count: 1 / other) |
| NEED_YOU | {0} need you / {0} need you | {0} te necesita / {0} te necesitan | desktop notifications: a group's title; {0}: how many items need you (by the count: 1 / other) |
| BACK_ASKS | {0} asks / {0} asks | {0} pregunta / {0} preguntas | desktop notifications: the line of a host that is back: its items that ask, by the count (by the count: 1 / other) |
| BACK_ERRORS | {0} error / {0} error | {0} error / {0} errores | desktop notifications: the line of a host that is back: its items with an error (by the count: 1 / other) |
| BACK_DONE | {0} done / {0} done | {0} hecho / {0} hechos | desktop notifications: the line of a host that is back: its items that are done (by the count: 1 / other) |
| TMUX_DOES_NOT_ANSWER | tmux does not answer | tmux no responde | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast, panel line |
| NO_TMUX_SERVER_HERE | there is no tmux server on this machine | en este equipo no hay ningún servidor tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| ONLY_FROM_CLIENT_HERE | only from a tmux client of this machine | solo desde un cliente tmux de este equipo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| DANEEL_CLIENT_NOT_SET | DANEEL_CLIENT is not set: whose popup is this? | DANEEL_CLIENT no está definido: ¿de quién es este popup? | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TMUX_CLIENT_GONE | that tmux client is gone | ese cliente tmux ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| PANE_OF_ANOTHER_SERVER | that pane is of another tmux server | ese panel es de otro servidor tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| OWN_PANE_GONE | that pane is gone | ese panel ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| AGENT_SENT_SHOW_INSTALL | its agent is sent along with every call: to show a pane it has to be installed there · install the agent on that host and set deliver = "installed" | su agente va con cada llamada: para mostrar un panel tiene que estar instalado allí · instala el agente en ese equipo y pon deliver = "installed" | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| OWN_TYPING_VIEW_OPEN | a view to type into is open for it: Enter goes to it | ya tiene abierta una vista para escribir: Intro te lleva a ella | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| CANNOT_TELL_WHERE_DANEEL_IS | cannot tell where daneel is | no se puede saber dónde está daneel | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TAB_CANNOT_BE_OPENED | the tab cannot be opened | no se puede abrir la pestaña | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| NO_FILE_TO_PASS_THROUGH | no file to pass it through | no hay archivo por el que pasarlo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| TMUX_DID_NOT_TAKE_IT | tmux did not take it | tmux no lo aceptó | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TOO_SMALL_FOR_PEEK | too small for a peek: 40×10 at least | demasiado pequeño para un vistazo: 40×10 como mínimo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TMUX_DID_NOT_ANSWER | tmux did not answer | tmux no respondió | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TAB_CHANGED_SINCE | its tab has changed since: left as it is | su pestaña ha cambiado desde entonces: se deja como está | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| IT_IS_NO_VIEW | it is no view | no es una vista | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| OWN_NOT_OPEN_HERE | not open here | no está abierto aquí | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| TAB_GONE | that tab is gone | esa pestaña ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| VIEW_IS_CLOSED | the view is closed | la vista está cerrada | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| VIEW_CLOSED_BY_HANGUP | the view is closed by a hangup: a hook of yours may have run there | la vista se ha cerrado colgando la conexión: puede que allí se haya ejecutado un hook tuyo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| CHANGED_SINCE_LEFT | it has changed since: left as it is | ha cambiado desde entonces: se deja como está | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: panel line |
| NO_TMUX_SERVER_THERE | no tmux server answers there | allí no responde ningún servidor tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| WINDOW_IS_AT_NUMBER | WINDOW is @ and its number | WINDOW es @ y su número | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| WINDOW_GONE | that window is gone | esa ventana ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast, panel line |
| TAB_NOTHING_DONE | that tab has nothing done to mark seen | esa pestaña no tiene nada hecho que marcar como visto | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| VIEW_DOES_NOT_SAY_PANE | that view does not say which pane it shows | esa vista no dice qué panel muestra | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| VIEW_MACHINE_NOT_ANOTHER | that view's machine is not another one of this configuration | el equipo de esa vista no es otro de los de esta configuración | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| OWN_NOT_MARKED_SEEN | not marked seen: {0} | no marcado como visto: {0} | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast; {0}: why (the English message) |
| MACHINE_NOT_IN_CONFIG | that machine is not in this configuration | ese equipo no está en esta configuración | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast, panel line |
| WINDOW_DOES_NOT_SAY_PANE | that window does not say which pane it is | esa ventana no dice qué panel es | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| MACHINE_HAS_NO_NAME | this machine has no name in the configuration (self.name) | este equipo no tiene nombre en la configuración (self.name) | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TAB_MACHINE_NOT_IN_CONFIG | that tab's machine is not in this configuration | el equipo de esa pestaña no está en esta configuración | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| BAR_HAS_NO_MENUS | this bar has no Daneel menus: reload the tmux configuration | esta barra no tiene los menús de Daneel: recarga la configuración de tmux | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| CLIENT_GONE | that client is gone | ese cliente ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| SERVICE_DOES_NOT_KNOW_HOST | the service does not know that host | el servicio no conoce ese equipo | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TMUX_DID_NOT_OPEN_DIALOG | tmux did not open the dialog: {0} | tmux no abrió el diálogo: {0} | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast; {0}: tmux's or the system's reason |
| HOME_IS_NOT_SET | HOME is not set | HOME no está definido | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast |
| TMUX_DID_NOT_OPEN_MENU | tmux did not open the menu: {0} | tmux no abrió el menú: {0} | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: toast; {0}: tmux's or the system's reason |
| PLACE_GONE | that place is gone | ese lugar ya no existe | what own.rs and menu.rs answer: printed in English by the CLI, drawn in the toast or the panel line: a toast: where `back` would go is gone (its switch-client failed) |
| FIRST_RUN_TITLE | first run · step {0} of 5 | primer uso · paso {0}/5 | first-run setup (daneel init, or the panel's first start): {0}: the step, of five |
| FIRST_RUN_TITLE_ON | first run on {0} · step {1} of 5 | primer uso en {0} · paso {1}/5 | first-run setup (daneel init, or the panel's first start): {0}: this machine's name; {1}: the step, of five |
| STEP_MACHINE | this machine | este equipo | first-run setup (daneel init, or the panel's first start): the step titles, as the rail lists them |
| STEP_HOSTS | hosts to watch | equipos | first-run setup (daneel init, or the panel's first start) |
| STEP_CHECK | check them | comprobar | first-run setup (daneel init, or the panel's first start) |
| STEP_PRESET | keys preset | preajuste | first-run setup (daneel init, or the panel's first start) |
| STEP_WRITE | write | guardar | first-run setup (daneel init, or the panel's first start) |
| R_CHANGES_IT | r changes it | r lo cambia | first-run setup (daneel init, or the panel's first start): step 1's line, after the title, the name and where it comes from |
| LINE_HOSTS | from ~/.ssh/config · each one on is polled every {0} s | de ~/.ssh/config · se consultan cada {0} s | first-run setup (daneel init, or the panel's first start): step 2's line, after its title; {0}: seconds |
| LINE_CHECK | daneel doctor on what you ticked | daneel doctor sobre lo marcado | first-run setup (daneel init, or the panel's first start): step 3's line, after its title (the command as typed) |
| LINE_WRITE | config.toml (shared) + local.toml (this machine) | config.toml (común) + local.toml (este equipo) | first-run setup (daneel init, or the panel's first start): step 5's line, after its title |
| AS_CONFIGURED | as configured | del archivo | first-run setup (daneel init, or the panel's first start): where the name comes from |
| FROM_HOSTNAME | from the hostname | del nombre de host | first-run setup (daneel init, or the panel's first start) |
| GIVES_ONE | r gives it one | r le pone uno | first-run setup (daneel init, or the panel's first start) |
| TYPED | typed | a mano | first-run setup (daneel init, or the panel's first start): a name typed by the person (Polish: a new name, nazwa, feminine; five letters at most: "ręcznie" and "własna" are cut at 33 where "typed" is whole) |
| NAME_PROMPT | name: {0}█ | nombre: {0}█ | first-run setup (daneel init, or the panel's first start): {0}: the name typed so far, before the cursor |
| NAME_CHARS | a name is 1 to 32 of a-z, 0-9 and -, starting with a letter or digit | un nombre: de 1 a 32 de a-z, 0-9 y -, empieza por letra o cifra | first-run setup (daneel init, or the panel's first start) |
| NO_SSH_HOST | no host in ~/.ssh/config: add one later with daneel config set hosts.NAME.ssh ALIAS | sin equipos en ~/.ssh/config: añade uno con daneel config set hosts.NAME.ssh ALIAS | first-run setup (daneel init, or the panel's first start) |
| LEFT_OUT | left out | excluido | first-run setup (daneel init, or the panel's first start): after a name left out and why |
| WHY_THIS_MACHINE_BY_NAME | this machine, by name | este equipo (nombre) | first-run setup (daneel init, or the panel's first start): the reasons a name is left out (WHY_GIT also for a name that is no host name) (daneel init --detect prints them in English); "this machine" is STEP_MACHINE |
| WHY_GIT | not a host name here | aquí no es un equipo | first-run setup (daneel init, or the panel's first start) |
| NOT_READ_FILES | {0} included, not read | sin leer: {0} | first-run setup (daneel init, or the panel's first start): {0}: the files, by name |
| ADD_ITS | add its hosts by hand | equipos: a mano | first-run setup (daneel init, or the panel's first start): after what was not read: one file |
| ADD_THEIR | add their hosts by hand | equipos: a mano | first-run setup (daneel init, or the panel's first start): after what was not read: several files |
| NOTHING_TICKED | nothing ticked: only this machine is watched | nada marcado: solo se vigila este equipo | first-run setup (daneel init, or the panel's first start) |
| CHECK_OK | {0} agent {1} · tmux {2} | {0} agente {1}, tmux {2} | first-run setup (daneel init, or the panel's first start): a host that answered; {0}: the host, {1}: the agent's version, {2}: tmux's |
| AFTER_A_FAILURE | C checks again · ⏎ goes on: a host that failed stays on and shows ⚠ in the bar | C comprobar · ⏎ seguir: un equipo que falla sigue activo, con ⚠ en la barra | first-run setup (daneel init, or the panel's first start) |
| WOULD_BECOME | {0} would become: | {0} quedaría así: | first-run setup (daneel init, or the panel's first start): {0}: the file, as shown |
| ADD_THERE | {0}: what to add there instead | {0}: qué añadir allí | first-run setup (daneel init, or the panel's first start): {0}: why the file cannot be written (Home Manager writes it), as the error says it |
| NIX_ADD | add to programs.daneel.settings, then home-manager switch: | añade a programs.daneel.settings y home-manager switch: | first-run setup (daneel init, or the panel's first start) |
| KEYS_1 | ⏎ next step  r changes the name  esc leave · nothing is written | ⏎ seguir  r cambiar nombre  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start): the footer of each step: a key, then what it does; the last part stays when the line is narrow |
| KEYS_2 | space tick  ↑↓ move  ⏎ next step  ← back  esc leave · nothing is written | space marcar  ↑↓ mover  ⏎ seguir  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| KEYS_3 | C checks again  ⏎ next step  ← back  esc leave · nothing is written | C comprobar  ⏎ seguir  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| KEYS_4 | ↑↓ pick  ⏎ next step  ← back  esc leave · nothing is written | ↑↓ elegir  ⏎ seguir  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| KEYS_5 | ⏎ write it  ← back  esc leave · nothing is written | ⏎ guardar  ← atrás  esc salir · sin guardar nada | first-run setup (daneel init, or the panel's first start) |
| CHECKING | checking… (esc leaves; nothing is written) | comprobando… (esc: salir, sin guardar) | first-run setup (daneel init, or the panel's first start) |
| HM_CLOSES | ⏎ closes: the hosts go where the lines above say | ⏎ cerrar: equipos según las líneas de arriba | first-run setup (daneel init, or the panel's first start): Home Manager writes the configuration: nothing else to write |
| HM_WRITES_LOCAL | ⏎ writes local.toml and closes: the hosts go where the lines above say | ⏎ guardar local.toml y cerrar: equipos según las líneas de arriba | first-run setup (daneel init, or the panel's first start) |
| STILL_OFF |  · still off where another file says so: {0} |  · otro archivo deja apagado: {0} | first-run setup (daneel init, or the panel's first start): after "configuration written · N hosts on", the hosts another file keeps off; {0}: their names |
| NOT_READ | {0} included file not read / {0} included files not read | {0} archivo sin leer / {0} archivos sin leer | first-run setup (daneel init, or the panel's first start): step 2: included files of ~/.ssh/config not read, by count (by the count: 1 / other) |
| WRITTEN | configuration written · {0} host on · {1} / configuration written · {0} hosts on · {1} | configuración guardada · {0} equipo activo · {1} / configuración guardada · {0} equipos activos · {1} | first-run setup (daneel init, or the panel's first start): the toast after writing; {0}: hosts on, {1}: what to run next (by the count: 1 / other) |
| NEW_TITLE | new session | nueva sesión | the new session dialog (from the bar, the palette or the panel) |
| LABEL_HOST | host | equipo | the new session dialog (from the bar, the palette or the panel): the field labels, in a 9-column gutter |
| LABEL_FOLDER | folder | carpeta | the new session dialog (from the bar, the palette or the panel) |
| LABEL_PROGRAM | program | programa | the new session dialog (from the bar, the palette or the panel) |
| LABEL_NAME | name | nombre | the new session dialog (from the bar, the palette or the panel) |
| LABEL_THEN | then | después | the new session dialog (from the bar, the palette or the panel) |
| NEW_HOST_AUTH | {0} needs you to fix its connection | {0}: arregla su conexión | the new session dialog (from the bar, the palette or the panel): {0}: the host |
| NO_HOST_NAMED | no host "{0}" in the configuration | "{0}": equipo no configurado | the new session dialog (from the bar, the palette or the panel): {0}: the host asked for (a-z, 0-9 and -: the quotes are the text's) |
| NOT_NOW | not now | aún no | the new session dialog (from the bar, the palette or the panel): beside a host that cannot take a session now |
| TAB_COMPLETES | tab completes, on {0} | tab completa, en {0} | the new session dialog (from the bar, the palette or the panel): {0}: the host |
| RECENT_FIRST | recent on {0} first | recientes de {0} | the new session dialog (from the bar, the palette or the panel): the folder note: {0}: the host |
| THEN_DIR | , then {0}'s {1} | , luego {1} de {0} | the new session dialog (from the bar, the palette or the panel): after RECENT_FIRST; {0}: the host, {1}: the folder typed |
| OVER_SSH | ; read over your ssh | ; se lee por tu ssh | the new session dialog (from the bar, the palette or the panel): after RECENT_FIRST, for another host |
| NOT_ON_PATH | not on {0}'s PATH | no en el PATH de {0} | the new session dialog (from the bar, the palette or the panel): {0}: the host |
| FOLDERS_NAME | the folder's name;  | nombre de carpeta;  | the new session dialog (from the bar, the palette or the panel): before NAME_TAKEN when no name is typed |
| NEW_NAME_TAKEN | "{0}" is taken on {1} | "{0}" ya está en {1} | the new session dialog (from the bar, the palette or the panel): {0}: the name, {1}: the host |
| GO_TO_IT | go to it | ir allí | the new session dialog (from the bar, the palette or the panel) |
| OPEN_AS_VIEW | open it here as a view tab | abrirla aquí como vista | the new session dialog (from the bar, the palette or the panel) |
| LEAVE_RUNNING | leave it running there | dejarla en marcha allí | the new session dialog (from the bar, the palette or the panel) |
| WORKTREE | [ ] in a new git worktree · later: it writes to the repository | [ ] en un git worktree nuevo · más tarde: escribe en el repo | the new session dialog (from the bar, the palette or the panel) |
| NO_HOST_CONFIGURED | no host is configured · daneel init --detect | no hay equipos · daneel init --detect | the new session dialog (from the bar, the palette or the panel) |
| NEW_KEYS | ⏎ create  tab next field  ↑↓ pick  ←→ host, program  esc cancel | ⏎ crear  tab campo  ↑↓ elegir  ←→ equipo, programa  esc salir | the new session dialog (from the bar, the palette or the panel): the footer: a key, then what it does |
| ASKING | asking {0}… | leyendo {0}… | the new session dialog (from the bar, the palette or the panel): {0}: the host |
| MORE_FOLDERS | more folders there than are listed | hay más carpetas que las listadas | the new session dialog (from the bar, the palette or the panel) |
| CREATING_ON | creating on {0} | creando en {0} | the new session dialog (from the bar, the palette or the panel): {0}: the host |
| CREATING_BUSY | creating on {0}… (it is not stopped by esc) | creando en {0}… (esc no lo detiene) | the new session dialog (from the bar, the palette or the panel): {0}: the host |
| WINDOW_MADE | tmux window {0} "{1}" in {2} | ventana {0} "{1}" en {2} | the new session dialog (from the bar, the palette or the panel): after ✓; {0}: the window's index, {1}: its name, {2}: the folder |
| STARTED | {0} started | {0} arrancado | the new session dialog (from the bar, the palette or the panel): after ✓; {0}: the program |
| CREATED_ON | {0} · created on {1} | {0} · creada en {1} | the new session dialog (from the bar, the palette or the panel): the toast; {0}: what was made, {1}: the host |
| GOING_THERE | going there… | yendo allí… | the new session dialog (from the bar, the palette or the panel) |
| OPENING_VIEW | opening the view tab… | abriendo la vista… | the new session dialog (from the bar, the palette or the panel) |
| NO_SERVER_ID | its tmux said no server id | su tmux no dio ningún id de servidor | the new session dialog (from the bar, the palette or the panel) |
| NOT_OPENED_HERE |  · not opened here: {0} |  · no se abrió aquí: {0} | the new session dialog (from the bar, the palette or the panel): after CREATED_ON; {0}: why |
| ESC_CLOSES | esc closes | esc cierra | the new session dialog (from the bar, the palette or the panel): after what was said and " · " |
| PANE_TITLE | pane {0} | panel {0} | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: the pane menu's title, before " · program · folder"; {0}: the pane's index |
| PANE_CLICKS_GO_TO_APP | Clicks go to the app | Clics a la app | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu item; a tick follows it when on |
| APP_TAKES_NO_CLICKS | The app takes no clicks | La app no admite clics | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu, dim: the program does not ask for the mouse |
| WHY_ON_SCREEN | on the screen | en pantalla | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu, after "Peek · " (dim): why it cannot be done |
| PANE_SWAP_WITH | Swap with… | Intercambiar | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu item: the next choice is the pane to swap with |
| WHY_VIEW | a view | vista | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu, after a dim item and " · ": the tab shows another machine's pane |
| WHY_ONE_PANE | one pane | un panel | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu, after a dim item and " · ": the window has one pane |
| PANE_SPLIT | Split ▸ | Dividir ▸ | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu item that opens the submenu |
| BREAK_OUT_TO_TAB | Break out to a tab | Separar a una pestaña | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu item: this pane goes to a tab of its own |
| BREAK_OUT | Break out | Separar | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu, dim, before " · why" |
| CLOSE_PANE | Close pane | Cerrar panel | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: pane menu item (asks first when something would be lost) |
| SPLIT_TITLE | split pane {0} | panel {0} en 2 | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: the Split submenu's title; {0}: the pane's index |
| SPLIT_RIGHT | Right | Derecha | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: Split submenu: where the new pane goes |
| SPLIT_BELOW | Below | Abajo | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: Split submenu: where the new pane goes |
| SPLIT_LEFT | Left | Izquierda | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: Split submenu: where the new pane goes |
| SPLIT_ABOVE | Above | Arriba | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: Split submenu: where the new pane goes |
| CLOSE_PANE_Q | close pane {0}? | ¿cerrar panel {0}? | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: the question's title before a pane is closed; {0}: the pane's index |
| PANE_CLOSE | Close | Cerrar | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: the question's item that closes |
| KEEP_IT | Keep it | Dejarlo | the tmux menus, title rows, drags and view headers built in Nix (nix/tmux) and bar.rs: the question's item that does nothing |
| SNOOZED_FOR | snoozed for {0} minutes: off the queue, still shown | pospuesto {0} min: fuera de la cola, a la vista | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: minutes; English says "minutes" for one as well |
| BACK_IN_QUEUE | back in the queue | de vuelta en la cola | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| SEEN_NO_LONGER_WAITS | seen: it no longer waits | visto: ya no espera | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| NOT_DONE_ANY_MORE | it is not done any more | ya no está hecho | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): marking seen changed nothing: the pane had left done meanwhile |
| RENAMED | renamed | renombrado | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNDONE_BACK_IN_QUEUE | undone: back in the queue | deshecho: en la cola | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| SNOOZED_AGAIN | snoozed again, {0} min | pospuesto: {0} min | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: minutes |
| UNDONE_DONE_AGAIN | undone: done again | deshecho: ya hecho | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| UNDONE_TMUX_NAMES | undone: tmux names it again | deshecho: nombre de tmux | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): a rename undone: the tab has no name of its own again, tmux's |
| UNDONE_NAMED | undone: {0} again | deshecho: {0} | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: the tab's name before the rename |
| MARKING_SEEN_ON | marking seen on {0}… | marcando en {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: the host as shown |
| RENAMING_ON | renaming on {0}… | renombrando en {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: the host as shown |
| UNDOING_ON | undoing on {0}… | deshaciendo en {0}… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: the host as shown |
| NOT_UNDONE_CHANGED | not undone: it has changed since: left as it is | no deshecho: ha cambiado, se queda así | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| NOT_UNDONE_TAB_CHANGED | not undone: its tab has changed since: left as it is | no deshecho: su pestaña ha cambiado, se queda así | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| COPIED_ID | copied: {0} | copiado: {0} | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: the target id copied |
| EXPORTING | exporting… | exportando… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| COPYING | copying… | copiando… | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| COPIED_MARKDOWN | copied as Markdown ({0}) | Markdown copiado ({0}) | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: what was copied (lines, size) |
| BUFFER_ONLY | in a tmux buffer only, no client to copy it to ({0}) | solo en un búfer tmux, sin cliente ({0}) | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: what was copied (lines, size) |
| TRYING_NOW | trying {0} now | probando {0} ahora | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): {0}: the host's name |
| HIDDEN_FROM_BAR | hidden from this bar | oculto en esta barra | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| SHOWN_IN_BAR | shown in this bar | visible en esta barra | panel messages (the footer line after an action, the banner, the screen when the configuration does not load) |
| NOTHING_TO_UNDO | nothing to undo: a snooze, seen or rename is, for 30 s | nada que deshacer (posponer, visto o renombrar: 30 s) | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): u with nothing to undo: what can be undone, and for how long |
| OWN_HERE | {0} is here: its own agents still count. | {0} es este equipo: sus propios agentes siguen contando. | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): the banner when this machine is one of the hosts; {0}: its name as shown |
| UNLOADED_PANEL | daneel panel · the configuration does not load | tablero de daneel · la configuración no carga | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): the title of the panel's screen when its configuration does not load |
| UNLOADED_PALETTE | daneel palette · the configuration does not load | paleta de daneel · la configuración no carga | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): the title of the palette's screen when its configuration does not load |
| UNLOADED_KEYS | R read it again · S settings · esc close | R releer · S ajustes · esc cerrar | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): its keys, with S for the settings popup; the key first in each part, as drawn |
| UNLOADED_KEYS_BARE | R read it again · esc close | R releer · esc cerrar | panel messages (the footer line after an action, the banner, the screen when the configuration does not load): its keys, without settings (--config) |
| MISSED | missed | perdidos | the panel's own words (title, search, list, headings, footer, preview): the title while the missed list is open, when nothing is missed but a state is not known |
| MISSED_COUNT | missed · {0} | perdidos · {0} | the panel's own words (title, search, list, headings, footer, preview): the title while the missed list is open; {0}: how many |
| ASKING_TITLE | asking… | preguntando… | the panel's own words (title, search, list, headings, footer, preview): the title while the service has not said what waits |
| NOT_KNOWN | not known | desconocido | the panel's own words (title, search, list, headings, footer, preview): the title of a narrow panel while it is not known what waits |
| WHAT_WAITS_NOT_KNOWN | what waits is not known | no se sabe qué espera | the panel's own words (title, search, list, headings, footer, preview): the title while it is not known what waits |
| ASKING_THE_HOSTS | asking the hosts… | leyendo equipos… | the panel's own words (title, search, list, headings, footer, preview): the title when nothing is read because no host has answered yet |
| NOTHING_NEEDS_YOU_TITLE | nothing needs you | nada te necesita | the panel's own words (title, search, list, headings, footer, preview): the title when nothing waits |
| YOU_ARE_ON | you are on  | en  | the panel's own words (title, search, list, headings, footer, preview): the title, before this machine's name |
| FILTER_COUNT | {0} of {1} | {0} de {1} | the panel's own words (title, search, list, headings, footer, preview): the filter's count at the end of its field; {0}: shown, {1}: all |
| FILTER_PLACEHOLDER | filter by host, project or state | por equipo, proyecto o estado | the panel's own words (title, search, list, headings, footer, preview): the filter field's placeholder |
| ALL_CHIP |  all  |  todo  | the panel's own words (title, search, list, headings, footer, preview): the "all states" chip after the filter field |
| NO_MACHINES | no machines | sin equipos | the panel's own words (title, search, list, headings, footer, preview): the list when no host is configured |
| NEED_YOU_HEADING | NEED YOU | TE NECESITAN | the panel's own words (title, search, list, headings, footer, preview): the heading of the queue's waiting rows |
| ORDER_ALL |  · asks, errors, done · oldest first in each · snoozed last |  · pregunta, errores, hecho · el más antiguo primero en cada · pospuesto al final | the panel's own words (title, search, list, headings, footer, preview): after the queue's heading, widest: the order, with the state names and where the snoozed ones go |
| ORDER_MID |  · asks, errors, done · oldest first |  · pregunta, errores, hecho · antiguos primero | the panel's own words (title, search, list, headings, footer, preview): after the queue's heading, middle width |
| ORDER_SHORT |  · oldest first |  · por edad | the panel's own words (title, search, list, headings, footer, preview): after the queue's heading, shortest |
| NOTHING_MISSED | nothing missed | nada perdido | the panel's own words (title, search, list, headings, footer, preview): the missed list when nothing was missed |
| GONE_AFTER | {0} · gone | {0} · fuera | the panel's own words (title, search, list, headings, footer, preview): a missed entry whose pane is gone; {0}: its kind (asks, error, done) |
| NOW_AFTER | {0} · now {1} | {0} · ya {1} | the panel's own words (title, search, list, headings, footer, preview): a missed entry whose state changed since; {0}: its kind, {1}: its state now |
| NO_HOST_ANSWERS_BANNER | No host answers right now. The rows below are last snapshots. | Ningún equipo responde ahora. Las filas de abajo son las últimas capturas. | the panel's own words (title, search, list, headings, footer, preview): the banner when no host answers |
| NOTHING_NEEDS_NO_AGENT | Nothing needs you, and no agent is running. | Nada te necesita y no hay ningún agente en marcha. | the panel's own words (title, search, list, headings, footer, preview): the banner when nothing needs you and no agent runs |
| NO_OTHER_HOST_WATCHED | No other host is watched yet: the bar's menu adds one. | Aún no se vigila ningún otro equipo: el menú de la barra añade uno. | the panel's own words (title, search, list, headings, footer, preview): the banner when this is the only machine watched |
| NO_SESSION_MATCHES | No session matches "{0}". | Ninguna sesión coincide con "{0}". | the panel's own words (title, search, list, headings, footer, preview): the filter matched nothing; {0}: the filter text |
| NO_HOST_ANSWERED_YET | No host has answered yet. | Ningún equipo ha respondido todavía. | the panel's own words (title, search, list, headings, footer, preview): the filter matched nothing and no host has answered |
| WHY_RECONNECTING | is reconnecting | se reconecta | the panel's own words (title, search, list, headings, footer, preview): why only a host's last snapshot was searched: it is tried again |
| WHY_NEEDS_A_PERSON | needs a person | necesita a una persona | the panel's own words (title, search, list, headings, footer, preview): why only a host's last snapshot was searched: a login or key needs a person |
| WHY_NOT_KNOWN_YET | is not known yet | aún no se conoce | the panel's own words (title, search, list, headings, footer, preview): why only a host's last snapshot was searched: it has not answered yet |
| HOST_WHY_SEARCHED | {0} {1}: its last snapshot was searched. | {0} {1}: se buscó en su última captura. | the panel's own words (title, search, list, headings, footer, preview): the filter matched nothing, per host; {0}: the host, {1}: why (WHY_*) |
| ESC_CLEARS_FILTER | esc clears the filter · {0} edits it | esc borra el filtro · {0} lo edita | the panel's own words (title, search, list, headings, footer, preview): the filter matched nothing, how to get out; {0}: the edit key (⌫ while typing, else the filter key) |
| NOTHING_ASKS | nothing asks | nada pregunta | the panel's own words (title, search, list, headings, footer, preview): a state-only list that is empty: the asks' word |
| NO_ERROR | no error | ningún error | the panel's own words (title, search, list, headings, footer, preview): a state-only list that is empty: the errors' word |
| NOTHING_DONE | nothing done | nada hecho | the panel's own words (title, search, list, headings, footer, preview): a state-only list that is empty: the done word |
| NOTHING_WORKING | nothing working | nada en curso | the panel's own words (title, search, list, headings, footer, preview): a state-only list that is empty: the working word |
| ANYWHERE | anywhere | en cualquier parte | the panel's own words (title, search, list, headings, footer, preview): a state-only list narrowed to every host |
| ON_HOST | on {0} | en {0} | the panel's own words (title, search, list, headings, footer, preview): a state-only list narrowed to one host; {0}: the host |
| ONLY_NONE_OF_ALL | only · 0 of {0} · {1} {2} · all shows every state | solo · 0 de {0} · {1} {2} · todo muestra todos los estados | the panel's own words (title, search, list, headings, footer, preview): a state-only list that is empty; {0}: all, {1}: the state's empty word (NOTHING_*), {2}: where (ON_HOST or ANYWHERE) |
| NOTHING_MATCHES_HERE | nothing matches | nada coincide | the panel's own words (title, search, list, headings, footer, preview): a list narrowed to a host that matches nothing |
| STALE_SEEN_AGO | stale, seen {0} ago | obsoleto, hace {0} | the panel's own words (title, search, list, headings, footer, preview): a row of a host that has not answered; {0}: how long ago (age units) |
| STALE_APPEND |  · stale |  · obsoleto | the panel's own words (title, search, list, headings, footer, preview): appended to a stale host's row where the right edge did not say it |
| AGE_NOW | now | ahora | the panel's own words (title, search, list, headings, footer, preview): a row's age when its last output is under a minute |
| LAST_OUTPUT_NOW | last output now | salida: ahora | the panel's own words (title, search, list, headings, footer, preview): the detail line, when the last output is under a minute |
| LAST_OUTPUT_AGO | last output {0} ago | última salida hace {0} | the panel's own words (title, search, list, headings, footer, preview): the detail line; {0}: how long ago (age units) |
| HIDDEN | hidden · | oculto · | the panel's own words (title, search, list, headings, footer, preview): a hidden host's heading, after its name |
| NOT_KNOWN_YET_HEADING | … not known yet | … sin datos aún | the panel's own words (title, search, list, headings, footer, preview): a host that has not answered yet, in its heading |
| OFF_SEEN_AGO | off, seen {0} ago | apagado, hace {0} | the panel's own words (title, search, list, headings, footer, preview): a failed host's heading, once it is off; {0}: how long ago (age units) |
| RECONNECTING_MM_SS | reconnecting {0}:{1} | reconectando {0}:{1} | the panel's own words (title, search, list, headings, footer, preview): a host tried again, in its heading; {0}: minutes, {1}: seconds (padded) |
| RECONNECTING_SINCE | reconnecting since {0} | reconectando desde {0} | the panel's own words (title, search, list, headings, footer, preview): a host that never answered, in its heading; {0}: the time it went down (HH:MM) |
| HERE_HEADING | here | aquí | the panel's own words (title, search, list, headings, footer, preview): a healthy host's heading, when it is this machine |
| AGO_AFTER | {0} ago | hace {0} | the panel's own words (title, search, list, headings, footer, preview): a healthy host's heading; {0}: how long ago (age units) |
| NO_TMUX_SERVER | no tmux server | tmux apagado | the panel's own words (title, search, list, headings, footer, preview): a healthy host's heading without a tmux server |
| PREVIEW | preview | vista previa | the panel's own words (title, search, list, headings, footer, preview): the preview header when there is no pane to show |
| PREVIEW_HOST | preview · {0}  | vista previa · {0}  | the panel's own words (title, search, list, headings, footer, preview): the preview header; {0}: the host |
| NOT_SHOWN | not shown: {0} | no se muestra: {0} | the panel's own words (title, search, list, headings, footer, preview): the preview's error; {0}: why (a row menu's text) |
| LOOKING | looking… | consultando… | the panel's own words (title, search, list, headings, footer, preview): the preview of another machine's pane, while it is fetched |
| KEYS_WORK_ON_LIST | keys work on the list too | teclas válidas en la lista | the panel's own words (title, search, list, headings, footer, preview): the row menu's footer, when its keys work on the list too |
| CHOOSE_HINT | choose | elegir | the panel's own words (title, search, list, headings, footer, preview): the missed list's footer, after the arrows |
| BACK_HINT | back | atrás | the panel's own words (title, search, list, headings, footer, preview): the missed list's footer, after the back key |
| NEW_SESSION_HINT | new session on a host… | sesión en un equipo… | the panel's own words (title, search, list, headings, footer, preview): a calm panel's footer, after the new-session key |
| KEYS_LABEL | keys | ayuda | the panel's own words (title, search, list, headings, footer, preview): the footer's keys hint label |
| CLOSE_LABEL | close | cerrar | the panel's own words (title, search, list, headings, footer, preview): the footer's close hint label |
| OPEN_LABEL | open | abrir | the panel's own words (title, search, list, headings, footer, preview): the footer's open hint label |
| SEEN_LABEL | seen | visto | the panel's own words (title, search, list, headings, footer, preview): the footer's seen hint label |
| SNOOZE_LABEL | snooze | posponer | the panel's own words (title, search, list, headings, footer, preview): the footer's snooze hint label |
| FILTER_LABEL | filter | filtro | the panel's own words (title, search, list, headings, footer, preview): the footer's filter hint label |
| STATE_LABEL | state | estado | the panel's own words (title, search, list, headings, footer, preview): the footer's state hint label |
| HOSTS_LABEL | hosts | equipos | the panel's own words (title, search, list, headings, footer, preview): the footer's hosts hint label, its last: dropped whole where a translation leaves no room for it (the Spanish footer is 10 columns longer than the English, the Polish 13; its words cut that much would be words no more) |
| MENU_LABEL | menu | menú | the panel's own words (title, search, list, headings, footer, preview): the narrow footer's menu hint label |
| PREVIEW_HIDDEN | preview hidden | sin previa | the panel's own words (title, search, list, headings, footer, preview): the footer's note that the preview is not drawn at this width |
| MISSED_FOOTER | missed {0} | perdidos {0} | the panel's own words (title, search, list, headings, footer, preview): the footer's missed hint; {0}: how many |
| SHELL | shell | shell | the panel's own words (title, search, list, headings, footer, preview): a pane whose command is a shell, its row's words |
| SNOOZED_BACK | snoozed · back {0}:{1} | pospuesto · {0}:{1} | the panel's own words (title, search, list, headings, footer, preview): a snoozed row under 80 columns; {0}: the hour, {1}: the minute (both padded) |
| SNOOZED_LEFT | {0}{1} · snoozed {2} m, back at {3}:{4} · {5} | {0}{1} · pospuesto {2} min, vuelve a las {3}:{4} · {5} | the panel's own words (title, search, list, headings, footer, preview): a snoozed row; {0}: the state's word, {1}: its why, {2}: minutes left, {3}: the hour, {4}: the minute, {5}: the title |
| TOO_SMALL | too small: {0}×{1} · daneel needs {2}×{3} · esc closes | demasiado pequeño: {0}×{1} · daneel necesita {2}×{3} · esc cierra | the panel's own words (title, search, list, headings, footer, preview): under the minimum size; {0}: width, {1}: height, {2}: MIN width, {3}: MIN height |
| NOT_READ_HOSTS | {0} host not read / {0} hosts not read | {0} equipo sin leer / {0} equipos sin leer | the panel's own words (title, search, list, headings, footer, preview): the title when some hosts have not answered; {0}: how many (by the count: 1 / other) |
| NEED_YOU_COUNT | {0} needs you / {0} need you | {0} te necesita / {0} te necesitan | the panel's own words (title, search, list, headings, footer, preview): the title; {0}: how many panes wait (by the count: 1 / other) |
| HOSTS_ONLY |  · {0} host /  · {0} hosts |  · {0} equipo /  · {0} equipos | the panel's own words (title, search, list, headings, footer, preview): the title, when every host is online; {0}: how many hosts (by the count: 1 / other) |
| HOSTS_AND_ONLINE |  · {0} host · {1} online /  · {0} hosts · {1} online |  · {0} equipo · {1} en línea /  · {0} equipos · {1} en línea | the panel's own words (title, search, list, headings, footer, preview): the title's counts; {0}: how many hosts, {1}: how many online (by the count: 1 / other) |
| SEARCHED_ON | Searched host, tab, folder, program, state and title on {0} host. / Searched host, tab, folder, program, state and title on {0} hosts. | Se buscó equipo, pestaña, carpeta, programa, estado y título en {0} equipo. / Se buscó equipo, pestaña, carpeta, programa, estado y título en {0} equipos. | the panel's own words (title, search, list, headings, footer, preview): the filter matched nothing, what was searched; {0}: how many hosts (by the count: 1 / other) |
| TABS_NO_AGENT | {0} tab · no agent in it / {0} tabs · no agent in them | {0} pestaña · sin agente / {0} pestañas · sin agente | the panel's own words (title, search, list, headings, footer, preview): a calm host's heading; {0}: how many tabs (by the count: 1 / other) |
| LAST_LINES |  · last {0} lines /  · last {0} lines |  · última {0} línea /  · últimas {0} líneas | the panel's own words (title, search, list, headings, footer, preview): the preview header; {0}: how many lines (by the count: 1 / other) |
| LAST_LINES_CHOSEN |  · last {0} lines, as it was when chosen /  · last {0} lines, as it was when chosen |  · última {0} línea, como estaba al elegirla /  · últimas {0} líneas, como estaban al elegirlas | the panel's own words (title, search, list, headings, footer, preview): the preview header of another machine's pane; {0}: how many lines (by the count: 1 / other) |
