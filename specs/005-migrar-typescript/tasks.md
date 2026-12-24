# Tareas 005 — Migrar el CLI a TypeScript y Bun

- **Estado:** Aprobado
- **Fecha:** 2026-12-24
- **Spec:** [spec.md](./spec.md)
- **Diseño:** [design.md](./design.md)

Las estimaciones son del tiempo de ejecución de Claude, con compilación, tests y evidencia incluidos. Suman unas 3 horas. No cuentan la revisión humana ni las esperas de permisos.

## Preparación E2E

- **Superficie y harness:** CLI, menú de terminal, `install.sh` y script de publicación. Hay dos harness:
  - **Permanente:** `bun test` sobre `dist/dper-stack`, con `Bun.Terminal` como terminal y `@xterm/headless` como emulador de pantalla. Se crea en T-01 y se amplía con la terminal en T-11.
  - **De referencia:** la suite actual en Rust, con `DPER_STACK_BINARY` apuntando al mismo binario. Se borra en T-21.
- **Arranque y readiness:** `bun run test` compila el binario y ejecuta los tests; no hay servicios que iniciar. En el menú, la señal de que está listo es ver las opciones y la ayuda de teclas.
- **Base de datos y servicios:** no hay base de datos. Cada test inicia su propio simulador HTTPS de GitHub en un puerto libre. El CLI llega a él por `HTTPS_PROXY` y acepta su certificado de prueba por `NODE_EXTRA_CA_CERTS`. En Rust, los tests del instalador siguen usando un `curl` falso; en TypeScript usan el real contra el simulador, para comprobar también sus opciones de seguridad.
- **Tests con GitHub real:** se ejecutan con `bun run test:real` y solo leen los repositorios. T-20 y T-22 usan además la sesión de `gh` del dueño.
- **Docker:** lo necesitan T-16, T-18, T-22 y el recorrido integrado. El 2026-12-24 está en marcha.
- **Herramientas del equipo:** Bun 1.5.0, `cargo`, `openssl`, `gzip`, `gh`, `dash`, `bash`, `zsh`, `git`, `readelf`, `curl` y `betterleaks`, todas presentes. `qemu-user` se instala dentro del contenedor de T-18, no en el equipo.
- **Aislamiento y limpieza:** cada test usa un `HOME` y un proyecto temporales, con el entorno vacío, y los borra al terminar. Los tests no deben ejecutarse como `root`. La evidencia queda en `.tmp/e2e-proof/005/`, ignorada por git.
- **Git:** el trabajo se hace en una rama propia. Antes de cada commit se ejecutan `betterleaks fs .` y `betterleaks git .`.

## Tareas

Hasta T-19, cada tarea se comprueba de dos formas: con su test permanente en TypeScript y con los tests de Rust que cita, ejecutados sobre el binario nuevo. El test permanente de una tarea es un archivo, con un caso por cada test de Rust que traduce. Los nombres citados siguen la forma `archivo::función`.

### Skills desde la línea de comandos

- [x] **T-01 — Listar las skills con el binario de TypeScript** (15 min)
  - **RF:** RF-1, RF-5, RF-18
  - **RNF:** RNF-9, RNF-10
  - **Depende de:** ninguna
  - **Hecho cuando:** `bun run build` genera `dist/dper-stack` con `--aot --trim`. `list` muestra los nombres ordenados y `--help` el uso, ambos con código 0. Cada orden mal escrita muestra su error actual con su código. `bun check` y `bun lint` terminan sin errores y sin usos de `any`. Pasan sobre ese binario `commands::t01_list` y `failures::t04_usage_errors`.
  - **Test E2E:** [`tests/list.test.ts`](../../tests/list.test.ts)

- [x] **T-02 — Instalar skills por argumentos** (12 min)
  - **RF:** RF-1, RF-3, RF-18
  - **Depende de:** T-01
  - **Hecho cuando:** `install --all`, por nombre y con `--tools` deja los mismos archivos, contenidos y permisos de ejecución que la versión en Rust. Repetirla no cambia nada, y las skills distintas se tratan igual con y sin `--yes`. Pasan `commands::t02_install_all`, `t03_selection` y `t06_reinstall`.
  - **Test E2E:** [`tests/install.test.ts`](../../tests/install.test.ts)

- [x] **T-03 — Explicar los fallos sin dañar el proyecto** (8 min)
  - **RF:** RF-1, RF-4, RF-18
  - **RNF:** RNF-10
  - **Depende de:** T-02
  - **Hecho cuando:** sin red, con `404` y `500`, con un archivo cortado o con rutas y enlaces no permitidos, el CLI muestra el mensaje actual, termina con código 1 y no cambia el proyecto. Si falla la copia de una skill, esa y las pendientes quedan como estaban. Pasan `failures::t05_origin_errors`, `t07_unsafe_paths`, `t12_copy_errors` y `public_access::t03_github_failures`, este último sin el caso de falta de `curl`.
  - **Test E2E:** [`tests/failures.test.ts`](../../tests/failures.test.ts)

- [x] **T-04 — Actualizar y eliminar skills por argumentos** (10 min)
  - **RF:** RF-1, RF-3, RF-4, RF-18
  - **Depende de:** T-02
  - **Hecho cuando:** `update --skills` y `remove`, con nombres, `--all` y `--yes`, dejan el proyecto y muestran los textos de siempre. Las órdenes no válidas se rechazan sin cambios y un fallo parcial informa de cada skill. Pasan `manage::t01_update_skills`, `t02_remove_skills`, `t03_rejected_orders` y `t08_partial_failure`.
  - **Test E2E:** [`tests/manage.test.ts`](../../tests/manage.test.ts)

- [x] **T-05 — Instalar, actualizar y eliminar las instrucciones del proyecto** (8 min)
  - **RF:** RF-1, RF-3, RF-18
  - **Depende de:** T-04
  - **Hecho cuando:** `AGENTS.md` y `CLAUDE.md` se crean, actualizan y eliminan como hoy: se conserva la descripción del proyecto, un archivo ajeno no se toca al actualizar ni al eliminar, y no se siguen enlaces. Pasan los 7 tests de `instructions`.
  - **Test E2E:** [`tests/instructions.test.ts`](../../tests/instructions.test.ts)

- [x] **T-06 — Interrumpir una operación sin dejar skills a medias** (6 min)
  - **RF:** RF-4, RF-18
  - **Depende de:** T-04
  - **Hecho cuando:** con Ctrl+C durante la descarga, no cambia nada y el código es el actual. Con Ctrl+C o al matar el proceso en varios momentos de la copia, cada skill es la anterior o la nueva, completa. Con Ctrl+C tampoco quedan temporales. Pasan `failures::t13_interruption` y `manage::t09_interruption`.
  - **Test E2E:** [`tests/interruption.test.ts`](../../tests/interruption.test.ts)

- [x] **T-07 — Descargar solo de GitHub y de forma segura** (8 min)
  - **RF:** RF-1, RF-5, RF-6, RF-18
  - **RNF:** RNF-7, RNF-8
  - **Depende de:** T-04
  - **Hecho cuando:** `list`, `install`, `update --skills` y `remove` funcionan a través del proxy del entorno y no ejecutan los `curl` y `gh` falsos, que registran su uso. El simulador solo recibe peticiones a los dominios previstos, sin credenciales ni datos del proyecto. El CLI rechaza con código 1 un certificado no válido, también con `NODE_TLS_REJECT_UNAUTHORIZED=0`; una redirección sin HTTPS o a otro dominio; un proxy caído; y una descarga detenida, tras 30 s. Pasa `public_access::t01_skills_without_gh`, con las comprobaciones de `curl` trasladadas al simulador.
  - **Test E2E:** [`tests/network.test.ts`](../../tests/network.test.ts)

- [x] **T-08 — Ignorar la configuración del proyecto donde se ejecuta** (3 min)
  - **RF:** RF-7
  - **Depende de:** T-02
  - **Hecho cuando:** en una carpeta con `.env`, `bunfig.toml`, `package.json` y `tsconfig.json` que alterarían un programa de Bun, `list` e `install --all` dan el mismo resultado que en una carpeta sin ellos, y esos cuatro archivos no cambian.
  - **Test E2E:** [`tests/foreign_project.test.ts`](../../tests/foreign_project.test.ts)

### Versión del programa

- [x] **T-09 — Actualizar el programa con la descarga comprimida** (10 min)
  - **RF:** RF-1, RF-4, RF-11, RF-12, RF-13, RF-18
  - **Depende de:** T-01
  - **Hecho cuando:** `--version` muestra la versión de `package.json`. `update` pide el `.gz` y la suma de la última versión, reemplaza el programa con sus mismos permisos y termina con código 0. Con el `.gz` dañado, cortado o con otra suma, informa de que la descarga no es válida; si falta el `.gz` o la suma, de que la versión está incompleta. En ambos casos conserva el programa, con código 1. Una interrupción deja el programa anterior o el nuevo. Pasan `update::t01_version`, `t02_update`, `t03_update_errors`, `t04_interruption` y `public_access::t02_update_without_gh`, con el `.gz` añadido a sus releases simuladas.
  - **Test E2E:** [`tests/update.test.ts`](../../tests/update.test.ts)

- [x] **T-10 — Avisar de novedades en los comandos** (5 min)
  - **RF:** RF-1, RF-18
  - **RNF:** RNF-3
  - **Depende de:** T-04, T-09
  - **Hecho cuando:** `list` e `install` muestran los avisos actuales de versión nueva y de skills distintas, solo en una terminal. Si la consulta falla o tarda, no hay aviso ni error, y la espera respeta el límite actual. Pasan `update::t05_command_notice` y `manage::t04_list_notice`.
  - **Test E2E:** [`tests/notices.test.ts`](../../tests/notices.test.ts)

### Menú

- [x] **T-11 — Abrir la pantalla principal** (12 min)
  - **RF:** RF-2, RF-18
  - **RNF:** RNF-2, RNF-10
  - **Depende de:** T-01
  - **Hecho cuando:** el menú aparece en menos de 500 ms, también con las consultas en curso, con el cerebro, el título, los colores y las animaciones actuales. Se adapta a terminales pequeñas y a los cambios de tamaño, respeta `NO_COLOR` y restaura la terminal al salir. Pasan `menu::t14_animated_brain`, `t15_typed_title`, `t16_small_terminal`, `t17_small_brain` y `t18_stable_letters`.
  - **Test E2E:** [`tests/home.test.ts`](../../tests/home.test.ts)

- [x] **T-12 — Instalar skills desde el menú** (12 min)
  - **RF:** RF-2, RF-3, RF-18
  - **Depende de:** T-02, T-11
  - **Hecho cuando:** se pueden instalar todas las skills o las elegidas, marcar herramientas con las teclas actuales y resolver conflictos. Una lista sin marcar muestra su aviso, y Esc y Ctrl+C cancelan en cada paso sin cambios. Pasan `menu::t08_install_all`, `t09_choose_skills`, `t10_cancel` y `t11_conflicts`.
  - **Test E2E:** [`tests/menu.test.ts`](../../tests/menu.test.ts)

- [x] **T-13 — Actualizar y eliminar desde el menú** (8 min)
  - **RF:** RF-2, RF-3, RF-18
  - **Depende de:** T-10, T-12
  - **Hecho cuando:** las opciones de actualizar el programa, actualizar skills y eliminar skills aparecen solo cuando corresponde, sin mover la opción elegida, y producen el resultado de siempre. Pasan `manage::t05_menu_options`, `t06_update_from_menu`, `t07_remove_from_menu`, `update::t06_menu_notice` y `t07_update_from_menu`.
  - **Test E2E:** [`tests/menu_manage.test.ts`](../../tests/menu_manage.test.ts)

- [x] **T-14 — Ver las mismas pantallas que en la `0.7.0`** (8 min)
  - **RF:** RF-2
  - **Depende de:** T-13
  - **Hecho cuando:** con las mismas teclas y skills, el binario publicado de la `0.7.0` y el nuevo muestran las mismas letras, los mismos colores y el cursor en la misma posición en el menú, las listas, las confirmaciones y los avisos de lista vacía. Se comprueba con y sin `NO_COLOR` y en terminales de 80 × 24, 80 × 10 y 40 × 8. En la pantalla animada se comparan solo las letras, y se excluye el número de versión. La evidencia incluye ambas pantallas.
  - **Test E2E:** `tests/parity.test.ts` (eliminado en T-21, porque depende de la versión en Rust; está en el commit `0aae271`)

### Instalador

- [x] **T-15 — Instalar a partir del archivo comprimido** (8 min)
  - **RF:** RF-14, RF-18
  - **Depende de:** ninguna
  - **Hecho cuando:** `install.sh` descarga el `.gz` y la suma, deja el programa ejecutable y termina con código 0. El `PATH`, las reinstalaciones y las interrupciones funcionan como hoy, sin dejar temporales. Se comprueba con `dash` y con `bash`. Pasan `install_script::t04_install`, `t06_interruption`, `t07_path_added` y `t08_path_untouched`, adaptados al `.gz`.
  - **Test E2E:** [`tests/install_script.test.ts`](../../tests/install_script.test.ts)

- [x] **T-16 — Rechazar un sistema no compatible o una descarga no válida** (6 min)
  - **RF:** RF-15, RF-16, RF-18
  - **RNF:** RNF-10
  - **Depende de:** T-15
  - **Hecho cuando:** sin `getconf`, con musl o con glibc 2.16, el instalador explica que hace falta glibc 2.17, termina con código 1 y deja el `HOME` idéntico; con glibc 2.17 continúa. Lo mismo ocurre en un contenedor real de Alpine. Con un `.gz` dañado, cortado o de otra suma, termina con código 1 y conserva la copia anterior, sin temporales. Pasa `install_script::t05_rejected_install`, adaptado al `.gz`.
  - **Test E2E:** [`tests/install_rejected.test.ts`](../../tests/install_rejected.test.ts) y, para Alpine, [`tests/real/platforms.test.ts`](../../tests/real/platforms.test.ts)

### Publicación

- [x] **T-17 — Publicar una release con sus tres archivos** (10 min)
  - **RF:** RF-8, RF-9, RF-18, RF-19, RF-20
  - **RNF:** RNF-4, RNF-9
  - **Depende de:** T-01
  - **Hecho cuando:** sobre un proyecto mínimo, con un remoto local y un `gh` falso, `bun run release` crea la release con el binario, la suma y el `.gz`, que reproduce el binario y no supera 30 MB. Termina con código 1, indica el motivo y no llama a `gh` para crearla en estos casos: otra versión de Bun, cambios sin guardar, commit distinto de `main`, etiqueta existente, fallo de tipos, de lint, de compilación o de tests, versión incorrecta y `.gz` que no reproduce el binario. Cubre los casos de `release::t08_publish_script`.
  - **Test E2E:** [`tests/publish.test.ts`](../../tests/publish.test.ts)

- [x] **T-18 — Arrancar en los sistemas compatibles** (5 min)
  - **RF:** RF-1, RF-5
  - **RNF:** RNF-5, RNF-6
  - **Depende de:** T-01
  - **Hecho cuando:** en contenedores de Debian estable y de Ubuntu 20.04 sin paquetes añadidos, `dist/dper-stack list` muestra las skills reales con código 0. Con un procesador Nehalem emulado, sin AVX2, el resultado es el mismo.
  - **Test E2E:** [`tests/real/platforms.test.ts`](../../tests/real/platforms.test.ts)

### Retirada de Rust

- [x] **T-19 — Superar la suite de referencia completa** (8 min)
  - **RF:** RF-17
  - **Depende de:** T-03, T-05, T-06, T-07, T-08, T-14, T-16, T-17
  - **Hecho cuando:** sobre un mismo `dist/dper-stack` pasan 53 tests de Rust en una sola corrida: los 50 sin red que no prueban la publicación, los 2 de `real_origin` y `release::t11_public_repositories`. La evidencia incluye la suma del binario, el commit y la salida completa, y se guarda antes de borrar nada.
  - **Test E2E:** `tests/*.rs`, la propia suite (eliminada en T-21; está en el commit `0aae271`)

- [x] **T-20 — Comprobar los mismos casos en TypeScript** (8 min)
  - **RF:** RF-18
  - **Depende de:** T-18, T-19
  - **Hecho cuando:** `specs/005-migrar-typescript/tests.md` relaciona cada uno de los 59 tests de Rust con su test en TypeScript y señala los casos adaptados. Los que necesitan la `0.8.0` y el del `README` figuran con la tarea que los crea. Pasan `bun run test` y las traducciones de `real_origin` y `release::t11_public_repositories` con GitHub real.
  - **Test E2E:** [`tests/real/origin.test.ts`](../../tests/real/origin.test.ts)

- [x] **T-21 — Dejar el repositorio y el `README` solo con Bun** (8 min)
  - **RF:** RF-18, RF-21, RF-22, RF-23, RF-24
  - **Depende de:** T-20
  - **Hecho cuando:** git no contiene archivos `.rs`, `Cargo.*`, `publish.sh`, el comparador de pantallas ni instrucciones de desarrollo de Rust. El `README` indica los sistemas compatibles, advierte de que una copia `0.7.0` o anterior deja de arrancar si se actualiza con musl y explica cómo desarrollar, probar y publicar con Bun. Conserva el comando de instalación y la nota de `cargo uninstall`, y no menciona los certificados corporativos. El test cubre los casos de `install_script::t09_readme`, y `bun run test` pasa completo.
  - **Test E2E:** [`tests/repository.test.ts`](../../tests/repository.test.ts)

### Versión publicada

Antes de T-22, el dueño autoriza el PR, su fusión y la publicación de la `0.8.0`. La publicación se hace justo después de fusionar, porque entre ambos pasos el instalador nuevo no encuentra el `.gz`.

- [x] **T-22 — Pasar a la `0.8.0` desde una versión anterior** (10 min)
  - **RF:** RF-8, RF-9, RF-10, RF-14, RF-18
  - **RNF:** RNF-1, RNF-3, RNF-4
  - **Depende de:** T-21
  - **Hecho cuando:** la release `0.8.0` contiene los tres archivos, la suma coincide con ambos binarios y el `.gz` no supera 30 MB. Los binarios reales de la `0.7.0`, y de la `0.6.0` con `gh`, se actualizan a ella con código 0 y después listan las skills. El instalador termina en menos de 30 s con la descarga limitada a 10 Mbps. El test cubre los casos de `release::t09_published_release`, `t10_update_previous_release`, `feature` y `t12_update_from_0_6_0`, y se completa la tabla de `tests.md`.
  - **Test E2E:** [`tests/real/release.test.ts`](../../tests/real/release.test.ts)

## E2E integrado de la feature

- **Recorrido:** en un contenedor limpio de Debian, el comando del `README` instala la `0.8.0` a partir del `.gz`. Una terminal nueva encuentra `dper-stack`, que lista, instala, actualiza y elimina las skills reales por comandos y desde el menú. Después, una copia `0.7.0` se actualiza a la `0.8.0` en el mismo contenedor. Cubre los casos de `install_script::feature`.
- **Test permanente:** [`tests/real/feature.test.ts`](../../tests/real/feature.test.ts). Pasó con la `0.8.0` publicada el 2026-12-24

## Trazabilidad de RF

| Requisito | Tareas |
| --- | --- |
| RF-1 | T-01, T-02, T-03, T-04, T-05, T-07, T-09, T-10, T-18 |
| RF-2 | T-11, T-12, T-13, T-14 |
| RF-3 | T-02, T-04, T-05, T-12, T-13 |
| RF-4 | T-03, T-04, T-06, T-09 |
| RF-5 | T-01, T-07, T-18 |
| RF-6 | T-07 |
| RF-7 | T-08 |
| RF-8 | T-17, T-22 |
| RF-9 | T-17, T-22 |
| RF-10 | T-22 |
| RF-11 | T-09 |
| RF-12 | T-09 |
| RF-13 | T-09 |
| RF-14 | T-15, T-22 |
| RF-15 | T-16 |
| RF-16 | T-16 |
| RF-17 | T-19 |
| RF-18 | T-01 a T-07, T-09 a T-13, T-15 a T-17, T-20, T-21, T-22 |
| RF-19 | T-17 |
| RF-20 | T-17 |
| RF-21 | T-21 |
| RF-22 | T-21 |
| RF-23 | T-21 |
| RF-24 | T-21 |

## Supuestos o incertidumbres

- **Opciones experimentales:** si un test falla por `--aot` o `--trim`, la tarea se detiene y se consulta al dueño antes de cambiar de compilación.
- **Diferencias de pantalla:** si T-14 encuentra una diferencia, se corrige el código nuevo; no se relaja la comparación.
- **Regla de Rust en `AGENTS.md`:** el archivo incluye una línea genérica sobre Clippy que viene de la plantilla de `dper-stack`. T-21 la quitó, pero reaparecía al actualizar el archivo. El dueño decidió el 2026-12-24 conservarla: no es una instrucción de desarrollo de este CLI, así que no incumple RF-21.
- **Comandos de publicación:** T-17 no publica nada real. La única publicación es la que autoriza el dueño antes de T-22.
