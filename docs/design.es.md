# Diseño

<p><a href="../README.es.md">← README</a> · <a href="design.es.md">Diseño</a> · <a href="concepts.es.md">Conceptos</a> · <a href="roadmap.es.md">Hoja de ruta</a> · <a href="comparison.es.md">Comparado con</a> · <a href="design.md">English</a></p>

Cómo se construye y se comprueba Daneel. Este es el diseño completo, del que existe una parte: [qué funciona hoy](../README.es.md#estado-y-hoja-de-ruta).

## Rust, solo la biblioteca estándar, y lo pesado como programas externos

Daneel es un único workspace de Rust **sin crates de terceros** en el binario publicado: solo `std`, más declaraciones `extern "C"` de unas pocas funciones de la libc, todas en un mismo crate (`daneel-sys`), el único sitio donde se permite `unsafe`. `nix flake check` falla si `Cargo.lock` gana un paquete del registro o de git. Las piezas pequeñas y estables se escriben dentro del proyecto: JSON, un parser TOML completo con un editor que no pierde nada, los argumentos de la línea de órdenes, el bucle de eventos, el dibujo de la interfaz de terminal y la lectura del teclado, y HTTP/1.1 sin TLS para servidores de modelos locales.

Todo lo pesado, lo delicado para la seguridad o lo ya resuelto corre como **programa externo** con su lista de argumentos (nunca una cadena de shell): `ssh` para toda conexión, `curl` para HTTPS (la URL, las cabeceras y las claves pasan por su entrada estándar, nunca por los argumentos), `tmux`, `rsync`, `git`, `tar`, `sha256sum`, `bubblewrap` para aislar los plugins, `pw-record` / `arecord` para el audio, y servidores de modelos locales como [whisper.cpp](https://github.com/ggml-org/whisper.cpp) y [llama.cpp](https://github.com/ggml-org/llama.cpp). Por qué:

- **Parches de seguridad sin recompilar Daneel** — SSH, TLS y la criptografía se quedan en programas que tu distribución audita y parchea; Daneel no los reescribe.
- **Las claves y su memoria se quedan fuera del proceso de Daneel** — `ssh` y `curl` guardan el material de las claves y Daneel nunca lo carga, así que un fallo de Daneel que filtre memoria no puede filtrarlas. Daneel corre con tu usuario Unix, así que esto no es un aislamiento: un fallo que permita ejecutar código como tú puede seguir leyendo tus ficheros.
- **Los fallos quedan aislados** — un servidor de modelos que se cae o una conexión colgada es un proceso hijo con plazo, no una caída de la barra.
- **Tamaño y arranque** — *medido* en una prueba en contenedor con la misma interfaz pequeña: 294 KB de binario, +0,12 ms de arranque y 1,9 MB de memoria en reposo solo con `std`, frente a 549 KB, +0,48 ms y 71 crates con una pila de crates de interfaz de terminal muy usada.

El mismo código da dos binarios: un **cliente fino** (para un contenedor, el entorno Linux de un móvil o cualquier equipo que no aloje agentes) y un **nodo completo** que además aloja sesiones y las sincroniza. Cuál corre lo decide la configuración, nunca el nombre del equipo.

## tmux: primero upstream, sin hacer un fork

tmux sigue siendo el motor y Daneel no va a hacer un fork de él. Cuando algo solo se puede arreglar dentro de tmux, el arreglo se propone **upstream**, un tema por parche, con un caso que reproduce el problema escrito al estilo de las pruebas `regress/` de tmux, el cambio en la página de manual, la entrada del registro de cambios y una frase sobre por qué es útil más allá de este proyecto.

Para ser claros sobre cómo se hace ese trabajo, con los mantenedores de tmux y con todo el mundo: buena parte del código de Daneel lo escribe un agente de programación con IA (Claude) bajo la dirección del dueño del proyecto, y así sería también cualquier parche de tmux. Después cada parche recibe dos revisiones independientes hechas por modelos de IA (uno Claude, otro DeepSeek), a los que se pide juzgarlo desde el punto de vista de los mantenedores de tmux; cada hallazgo se comprueba en el código; el parche se compila y se prueba contra la última versión de tmux y contra master; y se envía upstream solo después de que el dueño lo haya revisado y esté de acuerdo. Hecho con ayuda de IA, revisado por IA, aprobado por una persona.

Los parches viven en un directorio propio de este repositorio, `tmux-patches/`, bajo la licencia ISC del propio tmux en vez de la GPL, para poder enviarlos tal cual. Primero upstream: un parche se lleva como una lista corta de parches sobre la última versión de tmux solo hasta que upstream lo publica, y entonces sale de la lista.

Hoy casi nada necesita un parche: el diseño está pensado para funcionar con tmux 3.8a de serie. Los candidatos son un cambio de una línea en `wait-for` (solo si el empuje en vivo acaba usándolo, ver [Conceptos](concepts.es.md#tmux)) y una asociación opcional del movimiento del ratón que permitiría una vista previa real al pasar el ratón. Cada actualización de tmux reinicia el servidor tmux de cada equipo, así que las actualizaciones se planifican, no son automáticas.

## Desarrollo guiado por la verificación

El diseño pasó por varias auditorías independientes hechas por IA (cada hallazgo se comprobó en el plan y en el código antes de aplicarlo) antes de que existiera una sola línea de código del producto, y las pruebas se diseñan a la vez. Cada comprobación corre en la capa más barata que puede ver el fallo, y cada fallo encontrado más arriba deja una prueba de regresión en la capa más baja que lo reproduce:

| Capa | Qué corre |
|---|---|
| L0 estática | formato, lints, el grafo de crates (ningún crate del registro; los crates solo de host nunca en el cliente fino; `unsafe` en un solo crate) |
| L1 unidad y propiedades | pruebas unitarias, fotogramas de referencia, los corpus de TOML (toml-test) y JSON, pruebas de propiedades que guardan las semillas que fallan, pruebas con entradas al azar y un corpus para el redactor de secretos que guarda cada fuga que encontró una auditoría |
| L1r reproducción | entradas grabadas al núcleo puro con un reloj falso: esperas, reintentos y plazos de lease reproducidos de forma determinista |
| L2 tmux real | servidores tmux reales en sockets privados, con tmux 3.8a; fotogramas del panel capturados a través de un tmux exterior |
| L2.5 varios equipos en uno | un `sshd` sin privilegios por equipo falso en loopback más un servidor tmux privado por equipo; congelar un equipo es un `SIGSTOP`, una caída es matar la conexión: escenarios de varios equipos en segundos, sin un segundo equipo |
| L3 terminal y escritorio | un compositor anidado sin pantalla con un terminal real, tmux y Daneel: portapapeles, avisos, codificación real de las teclas |
| L4 máquinas virtuales | pruebas de VM de NixOS con dos o tres nodos: reinicios, pérdida de red, desfase de reloj, versiones mezcladas |
| L5 equipos reales | dos equipos reales por la red privada, en un espacio de pruebas aparte |
| L6, L7, L8 | móvil por adb, una VM de Windows y pasadas semanales de compatibilidad contra tmux master |

Lo que existe hoy, y dónde corre:

- L0, L1, L2 y L2.5 corren en `nix flake check`, con el único tmux soportado (3.8a), con un home propio del laboratorio y señuelos de lo que hay en la máquina de un desarrollador y ninguna prueba puede tocar: un servidor tmux en el socket por defecto, un agente instalado (`scripts/check-lab-hermetic`). El gate construye el commit, no el árbol de trabajo, y el hook de pre-push deja salir un commit con el registro de esa ejecución: nada se prueba dos veces. El siguiente tmux es un candidato cuyas comprobaciones se ejecutan a demanda, nunca en el gate (`docs/tmux-versions.md`).
- En L1 hay pruebas de propiedades con semillas guardadas para el panel, la paleta y el editor de nombres (`crates/daneel-tui/src/props.rs`), y pruebas de propiedades todavía sin ninguna para el parser de JSON; pruebas con entradas al azar para el parser de la entrada del terminal y para el redactor de secretos; y una tabla de nombres hostiles para cada camino por el que Daneel los pasa (`tests/hostile.rs`). Las pruebas de mutación cubren el redactor de secretos y el entrecomillado: `scripts/check-mutants` (una media hora en un portátil, así que en una ventana nocturna, no en un hook) falla cuando sobrevive un mutante que `nix/mutants-baseline.txt` no lista (24 hoy, cada uno juzgado equivalente, inalcanzable o sin valor para una prueba); el flake comprueba su comparación, con un superviviente nuevo como negativo.
- Existe una prueba de L4 (`nix build .#vm-test`, dos máquinas virtuales de NixOS) y se corre a mano: necesita KVM.
- L1r, L3 y de L5 a L8 todavía no existen.

Dos reglas pesan más que la tabla. Una prueba de L0–L2 que pasa al repetirla es un fallo de la prueba que se arregla en el mismo ciclo, no algo que se aparca. Y las pruebas nunca tocan un servidor tmux vivo: cada sonda usa un socket privado con ruta absoluta, y una comprobación de fugas hace fallar la pasada si queda algo en el directorio real de tmux. Por lo mismo, el desarrollo y el laboratorio de pruebas corren en un equipo aparte, no en el que se usa a diario. *Medido* durante el diseño: un servidor tmux privado arranca en 6,6–8,0 ms (mediana), así que cientos de pruebas con tmux real siguen siendo rápidas.

## Estructura del repositorio

Los crates del enrutador, los plugins, la voz, la sincronización, el lado del host, el hub y los proveedores siguen vacíos, e `integrations/`, `tmux-patches/` y `EXCEPTIONS.md` no existen todavía:

| Ruta | Qué |
|---|---|
| `crates/daneel-sys` | el único código `unsafe`: unas pocas llamadas a la libc con los tipos de C exactos |
| `crates/daneel-json`, `daneel-toml` | JSON y un parser TOML completo con un editor que no pierde nada |
| `crates/daneel-core` | modelo de estado, registro de acciones, árbol de configuración, catálogo de idiomas, códigos de error, el núcleo puro |
| `crates/daneel-proto`, `daneel-engine`, `daneel-transport` | protocolo y formatos de tmux, el adaptador de tmux más un motor falso, maestras SSH por rol |
| `crates/daneel-infra` | proveedores: inventario de equipos, vida, avisos, despertar, persistencia, cada uno con una opción `none` |
| `crates/daneel-term`, `daneel-tui`, `daneel-client` | entrada y salida del terminal, el panel, el servicio cliente |
| `crates/daneel-router`, `daneel-plugins`, `daneel-voice` | matriz de enrutado, anfitrión de plugins y aislamiento, voz |
| `crates/daneel-sync`, `daneel-host`, `daneel-hub-shell` | solo nodo completo: adaptador de sincronización, lado del host, la orden forzada del hub opcional |
| `crates/daneel-cli` | el binario `daneel` |
| `agent/daneel-agent` `save-filter` | el filtro del guardado de resurrect que deja las vistas fuera (en el agente, que tiene cada equipo) |
| `integrations/claude-code/` | previsto: el hook de Claude Code que escribe el estado del agente en su panel, y el paso de reanudar de la restauración |
| `integrations/opencode/` | previsto: el plugin de OpenCode que escribe el estado del agente en su panel |
| `tmux-patches/` | parches propuestos a tmux, bajo la licencia ISC de tmux |
| `nix/` | salidas del flake y el módulo de Home Manager, todas las opciones apagadas por defecto |
| `tests/` | pruebas de tmux en sockets privados, pruebas de varios equipos en loopback, pruebas de VM de NixOS |
| `EXCEPTIONS.md` | cada programa externo al que llama Daneel: por qué, versión mínima, cómo se pasan los secretos, qué pasa si falta |

Reglas de este repositorio:

- **Solo código.** Aquí no vive ninguna configuración de usuario: nombres de equipo, direcciones, claves y ajustes de cada equipo van en la configuración de quien lo use. El repositorio tiene que poder publicarse en cualquier commit.
- Nada secreto, nada personal, ninguna ruta de un equipo concreto en el código ni en las pruebas; las pruebas usan servidores tmux desechables en sockets privados.
- Los commits que tocan la persistencia (guardar y restaurar) o los hooks del estado de los agentes necesitan una prueba que corra en un servidor tmux privado.
- Los parches de tmux viven en `tmux-patches/` bajo la licencia ISC de tmux; el resto del repositorio es GPL-3.0.
