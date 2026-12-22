# Daneel's interface in Spanish: the list to review

Generated from crates/daneel-i18n (`DANEEL_I18N_WRITE=1 cargo test -p daneel-i18n`); do not edit. Write corrections beside it, by id.

| id | en | es | where |
|---|---|---|---|
| OPEN_HERE | Open here | Abrir aquí | row menu (panel: . or right click on a row) |
| VIEW_ONLY | View only | Solo ver | row menu (panel: . or right click on a row) |
| PEEK | Peek | Vistazo | row menu (panel: . or right click on a row): the item that shows the pane live in a popup, read-only (a noun: "Vistazo") |
| MOVE_TO | Move to ▸ | Mover a ▸ | row menu (panel: . or right click on a row) |
| FORK_HERE | Fork here… | Bifurcar aquí… | row menu (panel: . or right click on a row) |
| CONTINUE_HERE | Continue here | Continuar aquí | row menu (panel: . or right click on a row) |
| RENAME | Rename… | Renombrar… | row menu (panel: . or right click on a row) |
| MARK_SEEN | Mark seen | Marcar visto | row menu (panel: . or right click on a row) |
| UNSNOOZE | Unsnooze | Dejar de posponer | row menu (panel: . or right click on a row) |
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
| PANEL_FOR | Panel for {0} | Panel de {0} | row menu (panel: . or right click on a row): {0}: the host |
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
| DO_IT | do it | hacerlo | row menu (panel: . or right click on a row): the footer while the menu is open: ⏎ … |
| CHOOSE | choose | elegir | row menu (panel: . or right click on a row): the footer while the menu is open: ↑↓ … |
| BACK_TO_LIST | back to the list | a la lista | row menu (panel: . or right click on a row): the footer while the menu is open: esc … |
| BACK_TO_MENU | back to the menu | al menú | row menu (panel: . or right click on a row): the footer while a submenu is open: esc … |
