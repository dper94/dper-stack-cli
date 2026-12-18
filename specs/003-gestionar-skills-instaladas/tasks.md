# Tareas 003 — Gestionar las skills instaladas

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Spec:** [spec.md](./spec.md)
- **Diseño:** [design.md](./design.md)

Las estimaciones son del tiempo de ejecución de Claude, con compilación, test E2E y evidencia incluidos. No cuentan la revisión humana ni las esperas de permisos.

## Preparación E2E

- **Superficie y harness:** CLI y menú de terminal, con el harness de `tests/support/`: `cargo test` ejecuta el binario compilado, y `portable-pty` y `vt100` simulan una terminal de 80 × 24.
- **Arranque y readiness:** `cargo test` compila el binario; no hay servicios que iniciar. En el menú, la señal de que está listo es ver las opciones y la ayuda de teclas.
- **Base de datos y servicios:** no hay base de datos. El `gh` simulado entrega las skills de prueba y, por defecto, ninguna versión nueva. Cada test instala primero con el propio CLI y después cambia el origen simulado o edita archivos para crear diferencias. T-10 y el recorrido integrado usan el `gh` real, con red y una sesión con el permiso `repo`; la sesión actual lo tiene.
- **Skill ajena:** todos los proyectos de prueba incluyen una skill que no existe en el origen. Cada test comprueba al final que sigue intacta.
- **Tests con GitHub real:** están marcados con `#[ignore]`, se ejecutan con `cargo test -- --ignored` y solo leen los repositorios.
- **Aislamiento y limpieza:** cada test usa un proyecto temporal que se borra al terminar. Los tests no deben ejecutarse como `root`, porque algunos comprueban carpetas sin permiso. La evidencia queda en `.tmp/e2e-proof/003/`, ignorada por git.

## Tareas

Cada tarea tiene un único test, que puede recorrer varios casos. Los nombres siguen la forma `archivo::función`.

### Comandos

- [x] **T-01 — Actualizar skills con `update --skills`** (3 min)
  - **RF:** RF-8, RF-9, RF-11, RF-12, RF-13, RF-14, RF-23, RF-28, RF-31
  - **RNF:** RNF-4, RNF-5
  - **Depende de:** ninguna
  - **Hecho cuando:** `dper-stack update --skills --yes` deja idénticas al origen todas las skills distintas, también si solo difieren en una carpeta, y con nombres solo las indicadas. Una skill instalada en una sola carpeta no aparece en la otra, y una skill nueva del origen se instala en las carpetas en uso. Muestra el resultado por carpeta y termina con código 0. Si todas están al día, o no hay ninguna propia, lo informa con código 0 y no cambia nada. `update` sin `--skills` no toca las skills. No quedan temporales, registros ni el token.
  - **Test E2E:** [`tests/manage.rs::t01_update_skills`](../../tests/manage.rs)

- [x] **T-02 — Eliminar skills con `remove`** (2 min)
  - **RF:** RF-17, RF-18, RF-20, RF-21, RF-23, RF-28, RF-31
  - **RNF:** RNF-4, RNF-5
  - **Depende de:** T-01
  - **Hecho cuando:** `dper-stack remove --all --yes` borra todas las skills propias de ambas carpetas, y con nombres solo las indicadas, estén en una carpeta o en dos. Muestra el resultado por carpeta y termina con código 0. Las carpetas de destino se conservan aunque queden vacías. Si no hay ninguna propia, `--all` lo informa con código 0. No quedan temporales.
  - **Test E2E:** [`tests/manage.rs::t02_remove_skills`](../../tests/manage.rs)

- [x] **T-03 — Rechazar órdenes incorrectas sin tocar el proyecto** (3 min)
  - **RF:** RF-14, RF-22, RF-24, RF-25, RF-32, RF-33
  - **RNF:** RNF-5
  - **Depende de:** T-01, T-02
  - **Hecho cuando:** ambos comandos explican el problema, terminan con código 1 y dejan el proyecto idéntico en estos casos: falta `--yes` sin terminal; nombre desconocido, ajeno o no instalado; sin `gh`, sin sesión, sin acceso y descarga fallida o cortada; carpeta de destino, su carpeta superior o skill seleccionada sustituida por un enlace o un archivo. También `remove` sin selección o con nombres y `--all`, y `update` con nombres o `--yes` pero sin `--skills`. Un enlace en una skill no seleccionada no impide actuar sobre las demás.
  - **Test E2E:** [`tests/manage.rs::t03_rejected_orders`](../../tests/manage.rs)

- [x] **T-04 — Avisar de skills distintas en `list`** (2 min)
  - **RF:** RF-3, RF-4, RF-5, RF-6
  - **RNF:** RNF-2, RNF-5
  - **Depende de:** T-01
  - **Hecho cuando:** en una terminal, `list` termina con una línea en la salida de error con el número de skills distintas y `dper-stack update --skills`, sin cambiar la salida estándar. Una skill distinta en ambas carpetas cuenta una vez. No hay aviso sin terminal, sin diferencias, sin skills instaladas ni cuando la comparación falla por un enlace, y el código sigue siendo 0. Si además hay una versión nueva, aparecen ambos avisos. `list` descarga las skills una sola vez.
  - **Test E2E:** [`tests/manage.rs::t04_list_notice`](../../tests/manage.rs)

### Menú

- [x] **T-05 — Mostrar las opciones nuevas en el menú** (4 min)
  - **RF:** RF-1, RF-2, RF-5, RF-6, RF-15, RF-34
  - **RNF:** RNF-1, RNF-3, RNF-5
  - **Depende de:** T-01, T-02
  - **Hecho cuando:** con la descarga bloqueada, el menú aparece en menos de 500 ms y se puede usar. Al terminar la comparación aparece «Actualizar skills (N)» sin pulsar nada y sin cambiar la opción seleccionada, también con `NO_COLOR`. Las seis opciones, el aviso de versión y el cerebro de 14 filas del spec caben en 80 × 24, llegue antes una respuesta o la otra. «Eliminar skills» aparece desde el principio si hay alguna carpeta de skill, y no aparece si no hay ninguna. Sin diferencias o con la comparación fallida no hay aviso ni error.
  - **Test E2E:** [`tests/manage.rs::t05_menu_options`](../../tests/manage.rs)

- [x] **T-06 — Elegir y confirmar qué skills actualizar** (3 min)
  - **RF:** RF-7, RF-10, RF-26, RF-27
  - **RNF:** RNF-3, RNF-5
  - **Depende de:** T-05
  - **Hecho cuando:** «Actualizar skills (N)» muestra solo las nuevas y las distintas, todas marcadas; sin ninguna marcada pide marcar al menos una y sigue en la lista. Después lista las elegidas con sus carpetas, advierte de que se perderán los cambios locales y pregunta una sola vez. Al confirmar, actualiza solo las elegidas. Al rechazar, o al cancelar en la lista o en la pregunta, no cambia nada y termina con código 0. `update --skills` en una terminal hace la misma pregunta.
  - **Test E2E:** [`tests/manage.rs::t06_update_from_menu`](../../tests/manage.rs)

- [x] **T-07 — Elegir y confirmar qué skills eliminar** (3 min)
  - **RF:** RF-16, RF-19, RF-21, RF-26, RF-27, RF-28
  - **RNF:** RNF-3, RNF-5
  - **Depende de:** T-05
  - **Hecho cuando:** «Eliminar skills» muestra solo las propias, ninguna marcada, y permite marcarlas todas con una tecla; sin ninguna marcada pide marcar al menos una y sigue en la lista. Después lista las elegidas con sus carpetas, señala las distintas como posibles cambios locales y pregunta una sola vez, con «Cancelar» seleccionado de entrada. Al confirmar, borra solo las elegidas. Al rechazar o cancelar no cambia nada y termina con código 0. Si el proyecto solo tiene skills ajenas, lo informa con código 0. `remove` en una terminal hace la misma pregunta.
  - **Test E2E:** [`tests/manage.rs::t07_remove_from_menu`](../../tests/manage.rs)

### Fallos e interrupciones

- [x] **T-08 — Informar de un fallo parcial** (2 min)
  - **RF:** RF-30
  - **RNF:** RNF-5
  - **Depende de:** T-01, T-02
  - **Hecho cuando:** con una de las dos carpetas sin permiso de escritura, `update --skills` y `remove` muestran qué skills se completaron, cuáles no y el motivo, y terminan con código 1. Cada skill no completada queda como estaba y no quedan temporales.
  - **Test E2E:** [`tests/manage.rs::t08_partial_failure`](../../tests/manage.rs)

- [x] **T-09 — Interrumpir sin dejar skills a medias** (3 min)
  - **RF:** RF-29, RF-30
  - **Depende de:** T-01, T-02
  - **Hecho cuando:** al pulsar Ctrl+C o matar el proceso en varios momentos de una actualización o una eliminación de muchas skills, cada una queda como la anterior completa, la nueva completa o, al eliminar, ausente. El test comprueba que alguna interrupción llegó con el trabajo a medias. Con Ctrl+C, informa de las no intentadas y no deja temporales.
  - **Test E2E:** [`tests/manage.rs::t09_interruption`](../../tests/manage.rs)

### Publicar

- [x] **T-10 — Publicar la 0.3.0 y actualizar desde la 0.2.0** (2 min)
  - **RF:** RF-14
  - **Depende de:** T-01, T-02, T-03, T-04, T-05, T-06, T-07, T-08, T-09
  - **Hecho cuando:** con los cambios ya fusionados en `main` y el permiso del dueño, `scripts/publicar.sh` publica la `v0.3.0`. Con el binario real de la `v0.2.0` en una carpeta temporal, `dper-stack update` lo reemplaza por el publicado sin tocar las skills del proyecto, y el programa nuevo responde `dper-stack 0.3.0`. Los tests de publicación del spec 002 siguen pasando.
  - **Test E2E:** [`tests/release.rs::t10_update_previous_release`](../../tests/release.rs)

## E2E integrado de la feature

- **Recorrido:** con el repositorio de skills real, en un proyecto temporal con una skill ajena: instalar todas; editar una; ver el aviso en `list` y la opción en el menú; actualizarla desde el menú y comprobar que coincide con el origen, descargado sin pasar por el CLI; eliminar una por nombre y el resto con `--all`; comprobar que solo queda la ajena, intacta. No modifica ningún repositorio.
- **Test permanente:** [`tests/real_origin.rs::manage_feature`](../../tests/real_origin.rs)

## Trazabilidad de RF

| Requisito | Tareas |
| --------- | ------ |
| RF-1 | T-05 |
| RF-2 | T-05 |
| RF-3 | T-04 |
| RF-4 | T-04 |
| RF-5 | T-04, T-05 |
| RF-6 | T-04, T-05 |
| RF-7 | T-06 |
| RF-8 | T-01 |
| RF-9 | T-01 |
| RF-10 | T-06 |
| RF-11 | T-01 |
| RF-12 | T-01 |
| RF-13 | T-01 |
| RF-14 | T-01, T-03, T-10 |
| RF-15 | T-05 |
| RF-16 | T-07 |
| RF-17 | T-02 |
| RF-18 | T-02 |
| RF-19 | T-07 |
| RF-20 | T-02 |
| RF-21 | T-02, T-07 |
| RF-22 | T-03 |
| RF-23 | T-01, T-02 |
| RF-24 | T-03 |
| RF-25 | T-03 |
| RF-26 | T-06, T-07 |
| RF-27 | T-06, T-07 |
| RF-28 | T-01, T-02, T-07 |
| RF-29 | T-09 |
| RF-30 | T-08, T-09 |
| RF-31 | T-01, T-02 |
| RF-32 | T-03 |
| RF-33 | T-03 |
| RF-34 | T-05 |
| RF-35 | T-01, T-06 |

## Supuestos o incertidumbres

- **Hay una pausa obligatoria antes de T-10:** el script solo publica el código de `main`. T-01 a T-09, el `README`, la versión `0.3.0` y los tests de T-10 y del recorrido integrado van en un mismo PR, que debe fusionar el dueño. Marcar las últimas casillas requerirá otro PR pequeño.
- **T-10 publica en el repositorio real** y necesita permiso explícito en su momento.
- **Entre el cambio de versión y su publicación fallarán los tests de GitHub real del spec 002,** porque comparan la última versión publicada con la de `Cargo.toml`. Los de `cargo test` sin red no se ven afectados.
- **T-05 puede exigir ajustes en `tests/menu.rs` y `tests/update.rs`,** si dependen del número de filas del cerebro. Solo se cambiará lo que el spec 003 modifica.
- Los nombres `T-01` a `T-10` se repiten en los specs anteriores; la evidencia se separa por spec en `.tmp/e2e-proof/`.
