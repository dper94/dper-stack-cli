# Tareas 004 — Distribución pública sin `gh`

- **Estado:** Aprobado
- **Fecha:** 2026-12-24
- **Spec:** [spec.md](./spec.md)
- **Diseño:** [design.md](./design.md)

Las estimaciones son del tiempo de ejecución de Claude, con compilación, test E2E y evidencia incluidos. No cuentan la revisión humana ni las esperas de permisos.

## Preparación E2E

- **Superficie y harness:** CLI, menú de terminal e `install.sh`, con el harness de `tests/support/`. `cargo test` ejecuta el binario compilado, `portable-pty` y `vt100` simulan la terminal, y los tests del instalador ejecutan el script real con `dash` y con `bash`.
- **Arranque y readiness:** `cargo test` compila el binario; no hay servicios que iniciar. En el menú, la señal de que está listo es ver las opciones y la ayuda de teclas.
- **Base de datos y servicios:** no hay base de datos. Un `curl` simulado en el `PATH` del test sustituye al `gh` simulado: responde según la URL, usa los códigos de salida reales de `curl` y registra cada llamada.
- **Tests con GitHub real:** están marcados con `#[ignore]` y se ejecutan con `cargo test -- --ignored`. Solo leen los repositorios. Necesitan red, ambos repositorios públicos y la `0.7.0` publicada. T-11 y T-12 usan además la sesión de `gh`, que ya tiene el permiso `repo`.
- **Docker:** el recorrido integrado necesita el servicio de Docker en marcha. El 2026-12-24 estaba parado; lo arranca el dueño antes de ese paso. El resto de tareas no lo usa.
- **Herramientas del equipo:** `dash`, `bash`, `zsh`, `git`, `readelf`, `bwrap`, `curl` y `betterleaks`, todas presentes. `fish` no está instalado: solo se comprueba el contenido de su archivo.
- **Aislamiento y limpieza:** cada test usa un `HOME` y un proyecto temporales que se borran al terminar, y nunca modifica los archivos de configuración reales. Los tests no deben ejecutarse como `root`. La evidencia queda en `.tmp/e2e-proof/004/`, ignorada por git.

## Tareas

Cada tarea tiene un único test, que puede recorrer varios casos. Los nombres siguen la forma `archivo::función`.

### Uso sin `gh`

- [x] **T-01 — Listar, instalar y eliminar skills sin `gh`** (6 min)
  - **RF:** RF-19, RF-37
  - **RNF:** RNF-2, RNF-3, RNF-5, RNF-6
  - **Depende de:** ninguna
  - **Hecho cuando:** con un `gh` que falla si se ejecuta, `list`, `install --all`, `update --skills --yes` y `remove --all --yes` terminan con código 0 y el resultado de siempre. El registro muestra que las skills se piden a `github.com/dper94/dper-stack/archive/HEAD.tar.gz`, que cada llamada obliga a usar HTTPS también al redirigir y que no hay peticiones a `api.github.com` ni credenciales. Un token ficticio del entorno no aparece en las llamadas, la salida ni los archivos. Las suites existentes de skills y menú pasan con el `curl` simulado.
  - **Test E2E:** [`tests/public_access.rs::t01_skills_without_gh`](../../tests/public_access.rs)

- [x] **T-02 — Avisar de una versión nueva y actualizar el programa sin `gh`** (5 min)
  - **RF:** RF-20, RF-37
  - **RNF:** RNF-2, RNF-3, RNF-5, RNF-6
  - **Depende de:** T-01
  - **Hecho cuando:** sin `gh`, `dper-stack update` lee la versión de la redirección de `/releases/latest`, descarga el binario y la suma de esa misma etiqueta y reemplaza el programa con código 0. El aviso aparece en el menú, en `list` y en `install`. Sin releases, con una etiqueta no reconocida o con un archivo ausente, muestra el mensaje actual de cada caso con código 1 y conserva el programa. Las llamadas cumplen las mismas condiciones que en T-01, y las suites de actualización existentes pasan, incluidos sus límites de tiempo.
  - **Test E2E:** [`tests/public_access.rs::t02_update_without_gh`](../../tests/public_access.rs)

- [x] **T-03 — Explicar los fallos al conectar con GitHub** (4 min)
  - **RF:** RF-21, RF-22, RF-37
  - **RNF:** RNF-9
  - **Depende de:** T-01, T-02
  - **Hecho cuando:** `list`, `install`, `update` y `remove` terminan con código 1 y sin cambiar el proyecto ni el programa en estos casos: sin red y con el tiempo agotado, indican que no se pudo conectar con GitHub y que se revise la conexión; con `404` y `500`, muestran el repositorio y el código; sin `curl`, indican que hace falta. Ningún mensaje menciona `gh`. En los avisos automáticos, los mismos fallos no muestran error ni cambian el código.
  - **Test E2E:** [`tests/public_access.rs::t03_github_failures`](../../tests/public_access.rs)

### Instalador

- [x] **T-04 — Instalar con el comando del `README`** (5 min)
  - **RF:** RF-1, RF-2, RF-10, RF-11, RF-31
  - **RNF:** RNF-3, RNF-4, RNF-5, RNF-6, RNF-7, RNF-9
  - **Depende de:** ninguna
  - **Hecho cuando:** el comando extraído del `README`, con `~/.local/bin` ya en el `PATH`, crea la carpeta si falta, deja el binario publicado como ejecutable, muestra la versión y la ruta, y termina con código 0. Al repetirlo sobre otra versión, la reemplaza sin preguntar. Al comparar el `HOME` antes y después, solo aparece el programa. Las llamadas a `curl` cumplen las condiciones de T-01 y el script no usa `sudo`. Funciona con `dash` y con `bash`.
  - **Test E2E:** [`tests/install_script.rs::t04_install`](../../tests/install_script.rs)

- [x] **T-05 — Rechazar una instalación que no puede completarse** (4 min)
  - **RF:** RF-3, RF-4, RF-5, RF-6, RF-7, RF-8
  - **RNF:** RNF-7, RNF-9
  - **Depende de:** T-04
  - **Hecho cuando:** el instalador explica el problema, termina con código 1, conserva intacta la copia anterior y no deja temporales en estos casos: suma incorrecta; macOS y ARM; cada herramienta ausente; sin red; sin releases; binario o suma ausentes; carpeta sin permiso; y destino ocupado por una carpeta. Con otra plataforma o una herramienta ausente, el `HOME` queda idéntico. Se comprueba con `dash` y con `bash`.
  - **Test E2E:** [`tests/install_script.rs::t05_rejected_install`](../../tests/install_script.rs)

- [x] **T-06 — Interrumpir la instalación sin dejar nada a medias** (4 min)
  - **RF:** RF-8, RF-9
  - **RNF:** RNF-7
  - **Depende de:** T-04
  - **Hecho cuando:** con Ctrl+C durante la descarga, el instalador termina con código 130, conserva la copia anterior y no deja temporales. Al matarlo en varios momentos, el programa es siempre el anterior o el nuevo, completo y ejecutable. El script cortado en cada byte anterior a su llave final no cambia el `HOME` ni llama a `curl`. Se comprueba con `dash` y con `bash`.
  - **Test E2E:** [`tests/install_script.rs::t06_interruption`](../../tests/install_script.rs)

- [x] **T-07 — Añadir la carpeta al `PATH`** (4 min)
  - **RF:** RF-12, RF-13, RF-14
  - **RNF:** RNF-4, RNF-7, RNF-9
  - **Depende de:** T-04
  - **Hecho cuando:** sin la carpeta en el `PATH`, el instalador añade la línea al archivo de bash, zsh o fish, muestra su ruta e indica que se abra otra terminal. Funciona con el archivo ausente, con contenido previo y sin salto final, y respeta `ZDOTDIR` y `XDG_CONFIG_HOME`. El contenido previo no cambia y una segunda ejecución no repite la línea. Una shell nueva de bash y otra de zsh encuentran `dper-stack`. Fuera del programa y de ese archivo no se crea nada, salvo las carpetas que los contienen.
  - **Test E2E:** [`tests/install_script.rs::t07_path_added`](../../tests/install_script.rs)

- [x] **T-08 — Avisar cuando el `PATH` queda en manos del usuario** (3 min)
  - **RF:** RF-15, RF-16, RF-17, RF-18
  - **RNF:** RNF-7, RNF-9
  - **Depende de:** T-07
  - **Hecho cuando:** con una shell no compatible, con `DPER_STACK_NO_MODIFY_PATH=1` o con el archivo de configuración de solo lectura, el programa queda instalado, el archivo no cambia, se indica qué añadir y el código es 0. Con otra copia de `dper-stack` que tiene prioridad, se muestra su ruta y se advierte de que se ejecutará esa, también con código 0.
  - **Test E2E:** [`tests/install_script.rs::t08_path_untouched`](../../tests/install_script.rs)

### Documentación y publicación

- [x] **T-09 — Actualizar y desinstalar siguiendo el `README`** (3 min)
  - **RF:** RF-31, RF-32, RF-33, RF-34, RF-35, RF-36
  - **Depende de:** T-04, T-07, T-08
  - **Hecho cuando:** los comandos de desinstalación extraídos del `README`, ejecutados tras una instalación en un `HOME` temporal, quitan el programa y la línea del `PATH` sin tocar el resto del archivo. El `README` explica la plataforma, las dos formas de actualizar, los archivos que modifica el instalador, `DPER_STACK_NO_MODIFY_PATH`, el caso de la `0.6.0` y que `gh` solo hace falta para publicar. Ni el `README` ni `AGENTS.md` llaman privado a `dper94/dper-stack`.
  - **Test E2E:** [`tests/install_script.rs::t09_readme`](../../tests/install_script.rs)

- [x] **T-10 — Preparar la versión `0.7.0`** (3 min)
  - **RF:** RF-38
  - **RNF:** RNF-8
  - **Depende de:** T-01, T-02, T-03, T-04, T-05, T-06, T-07, T-08, T-09
  - **Hecho cuando:** `dper-stack --version` responde `0.7.0`. El test actual del script de publicación, ampliado para comprobar los dos nombres de archivo exactos, pasa con un binario sin librerías dinámicas. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` y ambos análisis de Betterleaks terminan bien.
  - **Test E2E:** [`tests/release.rs::t08_publish_script`](../../tests/release.rs)

- [ ] **T-11 — Hacer públicos y proteger ambos repositorios** (5 min)
  - **RF:** RF-23, RF-24, RF-25, RF-26, RF-27, RF-28, RF-29, RF-30
  - **Depende de:** T-10
  - **Hecho cuando:** con los PR ya fusionados, el análisis de archivos, historial, referencias y textos de los PR y de las releases queda guardado como evidencia, sin secretos reales. Después de la confirmación expresa del dueño, y no antes, ambos repositorios responden sin sesión y conservan su nombre. GitHub muestra en ambos la licencia MIT, la detección de secretos y el bloqueo de push activos, y en `main` las reglas de PR obligatorio, sin borrado ni push forzado y sin excepciones. Si aparece un secreto real, ambos siguen privados y la tarea se detiene.
  - **Test E2E:** Pendiente de implementar (`tests/release.rs::t11_public_repositories`, con GitHub real y de solo lectura)

- [ ] **T-12 — Publicar la `0.7.0` y actualizar desde la `0.6.0`** (5 min)
  - **RF:** RF-20, RF-35, RF-37, RF-38
  - **RNF:** RNF-2, RNF-8
  - **Depende de:** T-11
  - **Hecho cuando:** con el permiso del dueño, `scripts/publish.sh` publica la `v0.7.0` con los dos archivos de siempre. El binario real de la `0.6.0`, en una carpeta temporal y con `gh`, se actualiza a la `0.7.0`; la copia nueva lista las skills reales y responde a `update` sin `gh` en el `PATH`. Los recorridos reales de los specs 001, 002 y 003 pasan con descargas de referencia hechas con `curl`.
  - **Test E2E:** Pendiente de implementar (`tests/release.rs::t12_update_from_0_6_0`, con GitHub real)

## E2E integrado de la feature

- **Recorrido:** en un contenedor de Debian con `curl` y certificados, sin `gh`, Rust ni sesión, y con un usuario sin privilegios: ejecutar el comando del `README` en menos de 15 s; abrir una shell nueva y encontrar `dper-stack` 0.7.0; ejecutar `list`, `install --all`, `update` y `remove --all --yes` con las skills reales; repetir el instalador sin que se duplique la línea del `PATH`; y desinstalar con los pasos del `README` sin dejar restos. No modifica ningún repositorio.
- **Test permanente:** Pendiente de implementar (`tests/install_script.rs::feature`, con GitHub real y Docker; se crea y ejecuta al completar todas las tareas)

## Trazabilidad de RF

| Requisito | Tareas |
| --------- | ------ |
| RF-1 | T-04 |
| RF-2 | T-04 |
| RF-3 | T-05 |
| RF-4 | T-05 |
| RF-5 | T-05 |
| RF-6 | T-05 |
| RF-7 | T-05 |
| RF-8 | T-05, T-06 |
| RF-9 | T-06 |
| RF-10 | T-04 |
| RF-11 | T-04 |
| RF-12 | T-07 |
| RF-13 | T-07 |
| RF-14 | T-07 |
| RF-15 | T-08 |
| RF-16 | T-08 |
| RF-17 | T-08 |
| RF-18 | T-08 |
| RF-19 | T-01 |
| RF-20 | T-02, T-12 |
| RF-21 | T-03 |
| RF-22 | T-03 |
| RF-23 | T-11 |
| RF-24 | T-11 |
| RF-25 | T-11 |
| RF-26 | T-11 |
| RF-27 | T-11 |
| RF-28 | T-11 |
| RF-29 | T-11 |
| RF-30 | T-11 |
| RF-31 | T-04, T-09 |
| RF-32 | T-09 |
| RF-33 | T-09 |
| RF-34 | T-09 |
| RF-35 | T-09, T-12 |
| RF-36 | T-09 |
| RF-37 | T-01, T-02, T-03, T-12 |
| RF-38 | T-10, T-12 |

RNF-1 se mide en el recorrido integrado.

## Supuestos o incertidumbres

- **Hay tres pausas que dependen del dueño:** fusionar los PR antes de T-11, confirmar el cambio de visibilidad durante T-11 y autorizar la publicación en T-12.
- **Un PR reúne T-01 a T-10,** junto con `LICENSE` y los tests con GitHub real de T-11, T-12 y el recorrido integrado. El `LICENSE` de `dper94/dper-stack` va en un PR de ese repositorio.
- **T-11 y T-12 se hacen seguidas,** porque entre ambas el instalador ofrecería la `0.6.0`, que aún necesita `gh`.
- **Marcar las últimas casillas exige otro PR,** ya con `main` protegida.
- **La detección de secretos y las reglas de rama se suponen disponibles** para repositorios públicos en la cuenta actual. Si alguna no lo está, T-11 queda sin marcar y se informa al dueño.
- Los nombres `T-01` a `T-12` se repiten en los specs anteriores; la evidencia se separa por spec en `.tmp/e2e-proof/`.
