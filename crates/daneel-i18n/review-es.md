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
| SNOOZE | snooz* | pospon*, pospón, pospuest* | to hide what waits for some minutes |
| UNSNOOZE | unsnooz* | reactiv* | to end a snooze before its time |
| KILL | kill* | mata* | to end a tab, or a pane, and what runs in it (tmux's kill-window, kill-pane; in a pill's menu it asks first when something would be lost, as the README says) |
| CLOSE_PANE | close pane, close panes | cerrar panel* | the pane menu's Close pane (it asks first when something would be lost, as Kill does, the README says) |
| RESPAWN | respawn* | relanz* | to start a dead pane's command again |
| PEEK | peek* | vistazo* | a pane shown live in a popup, no tab (a noun on the menus) |
| VIEW_ONLY | view only | solo ver | another machine's pane in a tab that types nothing until i |
| VIEW | view, views | vista* | a tab showing another machine's pane (view only is a kind of it) |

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
