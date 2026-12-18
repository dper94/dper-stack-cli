# Tareas 001 — Instalar skills en un proyecto

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Spec:** [spec.md](./spec.md)
- **Diseño:** [design.md](./design.md)

Las estimaciones son del tiempo de ejecución de Claude, con compilación, test E2E y evidencia incluidos. No cuentan la revisión humana ni las esperas de permisos.

## Preparación E2E

- **Superficie y harness:** CLI y menú de terminal. Los tests de `cargo test` ejecutan el binario compilado; `portable-pty` abre una terminal de 80 × 24 y `vt100` reconstruye su pantalla. T-01 crea el harness de comandos en `tests/support/` y T-08 le añade la terminal. No hace falta instalar ninguna skill de operación.
- **Arranque y readiness:** `cargo test` compila el binario y lo expone a los tests; no hay ningún servicio que iniciar. En el menú, la señal de que está listo es ver las opciones en pantalla. Las esperas dependen del contenido visible y tienen un límite de tiempo.
- **Base de datos y servicios:** no hay base de datos. GitHub se sustituye por un `gh` simulado que se antepone en el `PATH`, entrega un archivo con la misma forma que el real o reproduce sus fallos. Solo el recorrido integrado usa el `gh` real: necesita red y una sesión con acceso a `dper94/dper-stack`.
- **Aislamiento y limpieza:** cada test usa un proyecto y un `PATH` temporales propios, que se borran al terminar. La evidencia se guarda en `.tmp/e2e-proof/001/`, ignorada por git, y se conserva. Los tests no se ejecutan como `root`, porque T-12 depende de los permisos de escritura.

## Tareas

Cada tarea tiene un único test, que puede recorrer varios casos. Los nombres siguen la forma `archivo::función`.

### Comandos

- [x] **T-01 — Listar las skills disponibles** (5 min)
  - **RF:** RF-17, RF-27
  - **RNF:** RNF-1
  - **Depende de:** ninguna
  - **Hecho cuando:** `dper-stack list` escribe en la salida estándar solo los nombres de las skills del origen, uno por línea y en orden alfabético, y termina con código 0. Si el origen cambia entre dos ejecuciones, la segunda muestra el contenido nuevo. Las carpetas sin `SKILL.md` no aparecen. Incluye la creación del crate, `.gitignore` y `README.md`.
  - **Test E2E:** [`tests/commands.rs::t01_list`](../../tests/commands.rs)

- [x] **T-02 — Instalar todas las skills en un proyecto nuevo** (5 min)
  - **RF:** RF-10, RF-11, RF-18, RF-21, RF-36, RF-37
  - **Depende de:** T-01
  - **Hecho cuando:** `dper-stack install --all` muestra la ruta absoluta del proyecto, deja en `.claude/skills/` y `.agents/skills/` copias idénticas byte a byte, conserva el permiso de ejecución, informa de las skills nuevas por carpeta y termina con código 0. Desde una subcarpeta de un repositorio git instala en su raíz; sin repositorio, en la carpeta actual. No quedan carpetas temporales.
  - **Test E2E:** [`tests/commands.rs::t02_install_all`](../../tests/commands.rs)

- [x] **T-03 — Instalar skills y herramientas concretas** (2 min)
  - **RF:** RF-11, RF-12, RF-19, RF-20
  - **Depende de:** T-02
  - **Hecho cuando:** `dper-stack install <skill>...` instala solo las skills nombradas. Con `--tools opencode` crea `.agents/skills/` y no crea `.claude/`; con `--tools claude` ocurre lo contrario; con `--tools codex,antigravity,opencode` hay una sola copia en `.agents/skills/`.
  - **Test E2E:** [`tests/commands.rs::t03_selection`](../../tests/commands.rs)

- [x] **T-04 — Explicar el uso incorrecto** (2 min)
  - **RF:** RF-24, RF-25, RF-26
  - **RNF:** RNF-5
  - **Depende de:** T-03
  - **Hecho cuando:** `install` sin selección, con nombres y `--all` a la vez, con una skill desconocida, con `--tools` vacío o con una herramienta desconocida explica el problema en español, muestra el uso o los valores válidos, termina con código 1 y deja el proyecto igual. `--help` muestra el uso y termina con código 0.
  - **Test E2E:** [`tests/failures.rs::t04_usage_errors`](../../tests/failures.rs)

- [x] **T-05 — Explicar los fallos de acceso y descarga** (3 min)
  - **RF:** RF-7, RF-28, RF-29, RF-30, RF-31
  - **RNF:** RNF-4, RNF-5
  - **Depende de:** T-02
  - **Hecho cuando:** `install --all` distingue estos casos: sin `gh`, sin sesión, token inválido, sin acceso, sin red, descarga cortada, origen sin skills y enlace dentro de una skill. En todos muestra qué ocurrió o qué hacer, termina con código 1 y deja el proyecto igual. Un token ficticio del entorno no aparece en la salida ni en los archivos.
  - **Test E2E:** [`tests/failures.rs::t05_origin_errors`](../../tests/failures.rs)

- [x] **T-06 — Reinstalar desde un script** (4 min)
  - **RF:** RF-14, RF-16, RF-22, RF-23, RF-35, RF-37
  - **Depende de:** T-02
  - **Hecho cuando:** sin terminal y con skills modificadas, `install --all` lista los conflictos, indica `--yes`, termina con código 1 y no cambia nada. Con `--yes` las deja idénticas al origen, sin archivos sobrantes, y las informa como reemplazadas. Las idénticas no se reescriben y figuran «sin cambios»; las ajenas al origen quedan intactas.
  - **Test E2E:** [`tests/commands.rs::t06_reinstall`](../../tests/commands.rs)

- [x] **T-07 — Rechazar destinos inseguros** (2 min)
  - **RF:** RF-34
  - **Depende de:** T-02
  - **Hecho cuando:** si `.claude`, `.claude/skills` o una skill seleccionada es un enlace o un archivo, y lo mismo en `.agents`, `install --all --yes` muestra la ruta, termina con código 1 y no cambia el proyecto ni el destino del enlace.
  - **Test E2E:** [`tests/failures.rs::t07_unsafe_paths`](../../tests/failures.rs)

### Menú

- [x] **T-08 — Instalar todas desde el menú** (5 min)
  - **RF:** RF-1, RF-2, RF-3, RF-4, RF-8, RF-10
  - **RNF:** RNF-2, RNF-5, RNF-6
  - **Depende de:** T-03
  - **Hecho cuando:** `dper-stack` muestra completos en 80 × 24 el cerebro y las opciones «Instalar todas» y «Salir», en menos de 500 ms aunque `gh` tarde 5 s. «Instalar todas» ofrece las cuatro herramientas, ninguna marcada, con su carpeta, muestra la ruta del proyecto e instala solo con el teclado. «Salir» termina con código 0 sin cambios. Sin terminal, indica usar `dper-stack install` y termina con código 1.
  - **Test E2E:** [`tests/menu.rs::t08_install_all`](../../tests/menu.rs)

- [x] **T-09 — Elegir skills y herramientas en el menú** (3 min)
  - **RF:** RF-1, RF-5, RF-6, RF-8, RF-9
  - **RNF:** RNF-5, RNF-6
  - **Depende de:** T-08
  - **Hecho cuando:** la pantalla principal muestra completas las tres opciones del spec. «Elegir skills» presenta la lista en orden alfabético, no permite continuar sin marcar ninguna skill o herramienta y explica por qué. Instala una skill o varias, solo en las carpetas de las herramientas marcadas.
  - **Test E2E:** [`tests/menu.rs::t09_choose_skills`](../../tests/menu.rs)

- [x] **T-10 — Cancelar sin cambios** (3 min)
  - **RF:** RF-2
  - **Depende de:** T-09
  - **Hecho cuando:** Esc y Ctrl+C en el menú principal, la lista de skills y la de herramientas, y Ctrl+C durante la descarga, terminan con código 0, dejan el proyecto igual y devuelven la terminal a su estado normal.
  - **Test E2E:** [`tests/menu.rs::t10_cancel`](../../tests/menu.rs)

- [x] **T-11 — Decidir sobre los conflictos en la terminal** (4 min)
  - **RF:** RF-2, RF-13, RF-14, RF-15, RF-37
  - **RNF:** RNF-5
  - **Depende de:** T-06, T-08
  - **Hecho cuando:** con varios conflictos, el menú e `install --all` listan cada skill con su carpeta y preguntan una sola vez antes de copiar. «Reemplazar» las deja idénticas al origen. «Conservar las mías» las deja intactas, instala el resto, las informa como omitidas y termina con código 0. Esc y Ctrl+C no cambian nada y terminan con código 0.
  - **Test E2E:** [`tests/menu.rs::t11_conflicts`](../../tests/menu.rs)

- [x] **T-14 — Animar el cerebro** (5 min)
  - **RF:** RF-1, RF-38, RF-39, RF-40
  - **RNF:** RNF-2, RNF-6
  - **Depende de:** T-09
  - **Hecho cuando:** el cerebro detallado muestra a la vez magenta, violeta y pink, los colores se mueven sin que se mueva el dibujo y el menú responde a las teclas. Con `NO_COLOR` aparece quieto y sin color. Si no cabe, se oculta, y vuelve al agrandar la ventana. Al salir, la terminal queda como estaba.
  - **Test E2E:** [`tests/menu.rs::t14_animated_brain`](../../tests/menu.rs)

- [x] **T-15 — Escribir el título letra a letra** (3 min)
  - **RF:** RF-1, RF-39, RF-41
  - **RNF:** RNF-6
  - **Depende de:** T-14
  - **Hecho cuando:** «DPER STACK» aparece letra a letra en menos de 2 s, con los colores del cerebro y un cursor que después parpadea. El menú responde mientras se escribe. Con `NO_COLOR` aparece completo.
  - **Test E2E:** [`tests/menu.rs::t15_typed_title`](../../tests/menu.rs)

### Copia segura

- [x] **T-12 — Informar de una copia fallida** (4 min)
  - **RF:** RF-32, RF-33
  - **Depende de:** T-06
  - **Hecho cuando:** si `.claude/skills/` no permite escribir, `install --all --yes` instala en `.agents/skills/`, conserva completas las versiones anteriores de `.claude/skills/`, muestra qué se instaló, qué no y el motivo, y termina con código 1. Si `.claude/` no permite preparar las copias, no cambia ninguna skill en ninguna carpeta.
  - **Test E2E:** [`tests/failures.rs::t12_copy_errors`](../../tests/failures.rs)

- [x] **T-13 — Interrumpir la copia sin dejar skills a medias** (5 min)
  - **RF:** RF-32
  - **Depende de:** T-12
  - **Hecho cuando:** al interrumpir con Ctrl+C o matar el proceso en varios momentos de una reinstalación con muchos archivos, cada skill de cada carpeta coincide por completo con la versión anterior o con la nueva. Ctrl+C con la copia iniciada termina con código 1, muestra lo instalado y lo pendiente, y no deja carpetas temporales.
  - **Test E2E:** [`tests/failures.rs::t13_interruption`](../../tests/failures.rs)

## E2E integrado de la feature

- **Recorrido:** con el `gh` y el repositorio reales, instalar todas las skills desde el menú en un proyecto vacío y comprobar ambas carpetas; modificar una skill y borrar otra; reinstalar desde el menú con «Conservar las mías» y comprobar que solo vuelve la borrada; ejecutar `dper-stack install --all --yes` y comprobar que todo coincide con el origen; repetirlo y comprobar que todo queda «sin cambios». En otro proyecto vacío, medir que `dper-stack install --all` tarda menos de 15 s (RNF-3). Se ejecuta con `cargo test -- --ignored`.
- **Test permanente:** [`tests/real_origin.rs::feature`](../../tests/real_origin.rs)

## Trazabilidad de RF

| Requisito | Tareas |
| --------- | ------ |
| RF-1 | T-08, T-09, T-14, T-15 |
| RF-2 | T-08, T-10, T-11 |
| RF-3 | T-08 |
| RF-4 | T-08 |
| RF-5 | T-09 |
| RF-6 | T-09 |
| RF-7 | T-05 |
| RF-8 | T-08, T-09 |
| RF-9 | T-09 |
| RF-10 | T-02, T-08 |
| RF-11 | T-02, T-03 |
| RF-12 | T-03 |
| RF-13 | T-11 |
| RF-14 | T-06, T-11 |
| RF-15 | T-11 |
| RF-16 | T-06 |
| RF-17 | T-01 |
| RF-18 | T-02 |
| RF-19 | T-03 |
| RF-20 | T-03 |
| RF-21 | T-02 |
| RF-22 | T-06 |
| RF-23 | T-06 |
| RF-24 | T-04 |
| RF-25 | T-04 |
| RF-26 | T-04 |
| RF-27 | T-01 |
| RF-28 | T-05 |
| RF-29 | T-05 |
| RF-30 | T-05 |
| RF-31 | T-05 |
| RF-32 | T-12, T-13 |
| RF-33 | T-12 |
| RF-34 | T-07 |
| RF-35 | T-06 |
| RF-36 | T-02 |
| RF-37 | T-02, T-06, T-11 |
| RF-38 | T-14 |
| RF-39 | T-14, T-15 |
| RF-40 | T-14 |
| RF-41 | T-15 |

## Supuestos o incertidumbres

- El menú muestra dos opciones al terminar T-08 y las tres del spec al terminar T-09, para no enseñar una opción que aún no funciona.
- T-13 depende de acertar el momento de la interrupción. El test espera a ver la carpeta temporal antes de actuar y repite con distintos retrasos; si resulta inestable, se aumentará el tamaño de las skills de prueba.
- Los tests con `gh` simulado no detectan cambios futuros en los mensajes del `gh` real; el recorrido integrado solo comprueba el caso correcto.
