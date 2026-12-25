# Hoja de ruta

> This Spanish page is behind the English one and still describes things that are not built (an asleep state, waking a machine, the VPN's online check). The English page is the reference.

<p><a href="../README.es.md">← README</a> · <a href="design.es.md">Diseño</a> · <a href="concepts.es.md">Conceptos</a> · <a href="roadmap.es.md">Hoja de ruta</a> · <a href="comparison.es.md">Comparado con</a> · <a href="roadmap.md">English</a></p>

**Por dónde va** (diciembre de 2026): **R1a está construida** y pasa sus pruebas en el laboratorio y acaba de llegar a su primer escritorio real. De la fase **Panel** hay un panel con sus teclas y preajustes que abre los paneles del equipo en el que está. Las demás fases no han empezado. También está construido un tema claro (`theme.name = "light"`), para la barra y para lo que dibuja Daneel, y `daneel theme check` comprueba su contraste. [Qué funciona hoy](../README.es.md#estado-y-hoja-de-ruta).

Cada fase sale solo con sus pruebas en verde, una auditoría independiente hecha por IA trabajada (cada hallazgo comprobado en el código) y la aprobación del dueño.

| Fase | Qué | Hecha cuando |
|---|---|---|
| **R1a** — ver, solo lectura | recuentos de agentes y fichas de equipo en la barra, `daneel ls --json`, un panel de solo lectura en <kbd>prefijo</kbd> <kbd>g</kbd>; sondeo cada 2 s por un servicio cuya clave propia (`ssh.identity`) cada equipo limita a órdenes de solo lectura (sin ella entra con tus propias claves) | un cambio de estado aparece en la barra en 2,5 s o menos (percentil 95 sobre al menos 60 eventos); un equipo congelado no retrasa a los demás; la clave del sondeo no consigue un shell ni sudo |
| **R1b** — unirse | vistas: abrir una sesión remota como pestaña, píldoras espejo con el estado remoto, cerrar la vista, restaurar | tu terminal nunca cambia el tamaño de la ventana remota mientras su propio terminal esté conectado; cerrar una vista no lanza un guardado; las vistas nunca se guardan como sesiones |
| Panel | el panel completo, menús, teclas y preajustes, paleta, exportar, avisos, despertar, cola de atención | el panel funciona a 45 columnas; marcar visto en un cliente lo quita en todos |
| Mover y continuar | mover, continuar aquí, tarjeta de traspaso, quedársela y copias con nombre; un hub de sincronización integrado opcional | una sesión movida conserva su identificador aunque la sincronización vaya lenta; reiniciar cualquiera de los dos equipos nunca la reanuda en ambos |
| Equipos que respetan el sueño | un inhibidor para que un equipo nunca se suspenda con un agente trabajando o un cliente conectado; despertar programado donde el hardware lo permita | un equipo con horario de sueño nunca se suspende con un agente trabajando o un cliente conectado |
| Móvil | cliente fino por SSH, vista estrecha, avisos push, clave protegida con la huella | conectarse desde el móvil sin encoger un escritorio conectado; un aviso llega con la app cerrada |
| Plugins | el anfitrión de plugins y el enrutado, luego traducción, acciones de texto, vista previa de rutas, redactar y revisar, después voz, y al final el supervisor | un plugin aislado no llega al socket de tmux, a `~/.ssh` ni a la red |
| Windows y contenedor | el cliente fino por WSL y como imagen de contenedor con su propia clave y su propio nodo en la VPN | las fases principales funcionan desde Windows y desde el contenedor |
| Dispositivo dedicado | un cliente completo independiente en un dispositivo pequeño dedicado, con identidad y claves propias y un procedimiento para cuando se pierde | aloja una sesión que el sobremesa ve y al revés; el procedimiento revoca todo |

## Más adelante, aún sin fase

- **Memoria libre y carga de cada equipo**, en las fichas de equipo y en el panel: un verbo más de lectura del agente.
- **Qué ha cambiado**: una vista del árbol de trabajo de una sesión (`git diff --stat`). Lee archivos del proyecto, así que antes necesita su propio análisis de seguridad.
- **Sesiones nuevas en un worktree de git** del proyecto, para que dos agentes no editen la misma copia. Escribe en el repositorio, así que espera a la decisión del propietario.
