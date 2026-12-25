# Diseño

<p><a href="../README.es.md">← README</a> · <a href="design.es.md">Diseño</a> · <a href="concepts.es.md">Conceptos</a> · <a href="roadmap.es.md">Hoja de ruta</a> · <a href="comparison.es.md">Comparado con</a> · <a href="design.md">English</a></p>

Cómo se construye y se comprueba Daneel. Este es el diseño completo, del que existe una parte: [qué funciona hoy](../README.es.md#estado-y-hoja-de-ruta).

## Rust, solo la biblioteca estándar, y lo pesado como programas externos

Daneel es un único workspace de Rust **sin crates de terceros** en el binario publicado: solo `std`, más declaraciones `extern "C"` de unas pocas funciones de la libc, todas en un mismo crate (`daneel-sys`), el único sitio donde se permite `unsafe`. `nix flake check` falla si `Cargo.lock` gana un paquete del registro o de git. Las piezas pequeñas y estables se escriben dentro del proyecto: JSON, un parser TOML completo con un editor que no pierde nada, los argumentos de la línea de órdenes, el bucle de eventos, el dibujo de la interfaz de terminal y la lectura del teclado, y HTTP/1.1 sin TLS para servidores de modelos locales.

Todo lo pesado, lo delicado para la seguridad o lo ya resuelto corre como **programa externo** con su lista de argumentos (nunca una cadena de shell): `ssh` para toda conexión, `curl` para HTTPS (la URL, las cabeceras y las claves pasan por su entrada estándar, nunca por los argumentos), `tmux`, `rsync`, `git`, `tar`, `sha256sum`, `bubblewrap` para aislar los plugins, `pw-record` / `arecord` para el audio, y servidores de modelos locales como [whisper.cpp](https://github.com/ggml-org/whisper.cpp) y [llama.cpp](https://github.com/ggml-org/llama.cpp). Por qué:

- **Parches de seguridad sin recompilar Daneel** — SSH, TLS y la criptografía se quedan en programas que tu distribución audita y parchea; Daneel no los reescribe.
- **Las claves y su memoria se quedan fuera del proceso de Daneel** — `ssh` y `curl` guardan el material de las claves y Daneel nunca lo carga, así que un fallo de Daneel que filtre memoria no puede filtrarlas. Daneel corre con tu usuario Unix, así que esto no es un aislamiento: un fallo que permita ejecutar código como tú puede seguir leyendo tus ficheros.
- **Los fallos quedan aislados** — un servidor de modelos que se cae o una conexión colgada es un proceso hijo con plazo, no una caída de la barra.
- **Tamaño** — el binario `daneel` ocupa unos 4,6 MB (4 569 368 bytes, sin símbolos, LTO completo, x86_64 Linux, `nix build .#full`, medido el 2026-12-25 en un árbol unos commits más antiguo que esta frase; cambia un poco con cada cambio), y el binario fino era 16 bytes más pequeño, porque las partes que deja fuera siguen casi vacías. Las cifras de un pequeño programa de prueba en un contenedor, tomadas durante el diseño, no se guardan en este repositorio y no se repiten aquí.

El mismo código da dos binarios: un **cliente fino** (para un contenedor, el entorno Linux de un móvil o cualquier equipo que no aloje agentes) y un **nodo completo** que además aloja sesiones y las sincroniza. Cuál corre lo decide la configuración, nunca el nombre del equipo.

## tmux: primero upstream, sin hacer un fork

tmux sigue siendo el motor y Daneel no va a hacer un fork de él. Cuando algo solo se puede arreglar dentro de tmux, el arreglo se escribe como un parche pequeño, un tema por parche, que se podría proponer **upstream**; no se ha enviado ninguno. Una propuesta iría con un caso que reproduce el problema escrito al estilo de las pruebas `regress/` de tmux, el cambio en la página de manual, la entrada del registro de cambios y una frase sobre por qué es útil más allá de este proyecto.

Para ser claros sobre cómo se hace ese trabajo, con los mantenedores de tmux y con todo el mundo: buena parte del código de Daneel lo escribe un agente de programación con IA (Claude) bajo la dirección del dueño del proyecto, y así también los parches de tmux. Antes de enviar uno upstream recibe dos revisiones independientes hechas por modelos de IA (uno Claude, otro DeepSeek), a los que se pide juzgarlo desde el punto de vista de los mantenedores de tmux; cada hallazgo se comprueba en el código; el parche se compila y se prueba contra la última versión de tmux y contra master; y se envía solo después de que el dueño lo haya revisado y esté de acuerdo. Hecho con ayuda de IA, revisado por IA, aprobado por una persona.

Los parches viven en un directorio propio de este repositorio, [`nix/tmux-patches/`](../nix/tmux-patches/README.md), bajo la licencia ISC del propio tmux en vez de la GPL, para poder enviarlos tal cual. El flake los aplica a la única versión de tmux que soporta (3.8a); si upstream llega a publicar alguno, sale de la lista.

Hoy hay seis parches: cinco nuestros (hasta 13 líneas de estado, movimientos del ratón sobre la línea de estado que se pueden asociar, una imagen bajo la línea de estado y dos más que acompañan a esa imagen) y uno del propio tmux, una corrección de su próxima versión que llevamos hasta que salga (reiniciar una ventana de varios paneles terminaba el servidor). Daneel funciona con un tmux 3.8a de serie, sin ellos: prueba lo que añade un parche y prescinde de ello si tmux lo rechaza (un tmux de serie se queda en 5 líneas de estado, no puede asociar movimientos del ratón y no dibuja ninguna imagen). Un cambio de una línea en `wait-for` sigue siendo solo un candidato, necesario únicamente si el empuje en vivo acaba usándolo (ver [Conceptos](concepts.es.md#tmux)). Cada actualización de tmux reinicia el servidor tmux de cada equipo, así que las actualizaciones se planifican, no son automáticas.

## Desarrollo guiado por la verificación

Cada cambio llega con sus pruebas, y una fase solo sale cuando están en verde y se ha trabajado una auditoría independiente hecha por IA (cada hallazgo comprobado en el código). Cada comprobación corre en la capa más barata que puede ver el fallo, y cada fallo encontrado más arriba deja una prueba de regresión en la capa más baja que lo reproduce:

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
- En L1 hay pruebas de propiedades con semillas guardadas para el panel, la paleta y el editor de nombres (`crates/daneel-tui/src/props.rs`), y pruebas de propiedades todavía sin ninguna para el parser de JSON; pruebas con entradas al azar para el parser de la entrada del terminal y para el redactor de secretos; y una tabla de nombres hostiles para cada camino por el que Daneel los pasa (`tests/hostile.rs`). Las pruebas de mutación cubren el redactor de secretos y el entrecomillado: `scripts/check-mutants` (una media hora en un portátil, así que en una ventana nocturna, no en un hook) falla cuando sobrevive un mutante que `nix/mutants-baseline.txt` no lista (cada uno juzgado equivalente, inalcanzable o sin valor para una prueba); el flake comprueba su comparación, con un superviviente nuevo como negativo.
- Existe una prueba de L4 (`nix build .#vm-test`, dos máquinas virtuales de NixOS) y se corre a mano: necesita KVM.
- L1r, L3 y de L5 a L8 todavía no existen.

Dos reglas pesan más que la tabla. Una prueba de L0–L2 que pasa al repetirla es un fallo de la prueba que se arregla en el mismo ciclo, no algo que se aparca. Y las pruebas nunca tocan un servidor tmux vivo: cada sonda usa un socket privado con ruta absoluta, y una comprobación de fugas hace fallar la pasada si queda algo en el directorio real de tmux. Por lo mismo, el desarrollo y el laboratorio de pruebas corren en un equipo aparte, no en el que se usa a diario. *Medido* durante el diseño: un servidor tmux privado arranca en 6,6–8,0 ms (mediana), así que cientos de pruebas con tmux real siguen siendo rápidas.

## Estructura del repositorio

Los crates del enrutador, los plugins, la voz, la sincronización, el lado del host y el hub siguen vacíos. `integrations/` (los hooks previstos de Claude Code y OpenCode) y `EXCEPTIONS.md` (cada programa externo al que llama Daneel) todavía no existen.

| Ruta | Qué |
|---|---|
| `agent/` | `daneel-agent`, el programa en sh POSIX que otros equipos ejecutan por SSH; su `save-filter` deja las vistas fuera de los guardados de resurrect |
| `crates/daneel-sys` | el único código `unsafe`: unas pocas llamadas a la libc con los tipos de C exactos |
| `crates/daneel-json`, `daneel-toml` | JSON y un parser TOML completo con un editor que no pierde nada |
| `crates/daneel-core`, `daneel-i18n` | modelo de estado, registro de acciones, árbol de configuración, códigos de error, el núcleo puro; las palabras que dibuja Daneel |
| `crates/daneel-proto`, `daneel-engine`, `daneel-transport` | el protocolo del agente, el adaptador de tmux más un motor falso, conexiones SSH por rol |
| `crates/daneel-infra` | avisos (`notify.rs`); los proveedores de inventario de equipos, vida y persistencia están previstos ahí, cada uno con una opción `none` |
| `crates/daneel-term`, `daneel-tui`, `daneel-client`, `daneel-picture` | entrada y salida del terminal, el panel, el servicio cliente, la imagen de la barra |
| `crates/daneel-router`, `daneel-plugins`, `daneel-voice` | matriz de enrutado, anfitrión de plugins y aislamiento, voz (vacíos) |
| `crates/daneel-sync`, `daneel-host`, `daneel-hub-shell` | solo nodo completo: adaptador de sincronización, lado del host, la orden forzada del hub opcional (vacíos) |
| `crates/daneel-cli` | el binario `daneel` |
| `crates/daneel-lab` | solo pruebas: servidores tmux privados y raíces de laboratorio |
| `docs/` | diseño, conceptos, configuración, hoja de ruta y los demás documentos, con sus diagramas e imágenes |
| `lab/` | ayudas de shell para servidores tmux privados, y la comprobación de que no se han tocado los vivos |
| `nix/` | el módulo de Home Manager, las líneas tmux de la barra (`nix/tmux/`), los parches de tmux (`nix/tmux-patches/`), las versiones fijadas y la prueba de VM |
| `scripts/` | las comprobaciones, los scripts del gate y de entrega, el paso a otro tmux |
| `tests/` | pruebas de integración en sockets tmux privados, entre ellas varios equipos en loopback |
| `.githooks/`, `.github/` | los hooks de commit y push; el workflow de macOS bajo demanda |

Reglas de este repositorio:

- **Solo código.** Aquí no vive ninguna configuración de usuario: nombres de equipo, direcciones, claves y ajustes de cada equipo van en la configuración de quien lo use. El repositorio tiene que poder publicarse en cualquier commit.
- Nada secreto, nada personal, ninguna ruta de un equipo concreto en el código ni en las pruebas; las pruebas usan servidores tmux desechables en sockets privados.
- Los commits que tocan la persistencia (guardar y restaurar) o los hooks del estado de los agentes necesitan una prueba que corra en un servidor tmux privado.
- Los parches de tmux viven en `nix/tmux-patches/` bajo la licencia ISC de tmux; el resto del repositorio es GPL-3.0.
