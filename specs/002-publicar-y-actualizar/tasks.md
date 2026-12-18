# Tareas 002 — Publicar y actualizar el CLI

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Spec:** [spec.md](./spec.md)
- **Diseño:** [design.md](./design.md)

Las estimaciones son del tiempo de ejecución de Claude, con compilación, test E2E y evidencia incluidos. No cuentan la revisión humana, las esperas de permisos ni lo que tarde GitHub Actions, que aún no se ha medido con este proyecto.

## Preparación E2E

- **Superficie y harness:** CLI y menú de terminal, con el harness de `tests/support/` del spec 001: `cargo test` ejecuta el binario compilado, y `portable-pty` y `vt100` simulan una terminal de 80 × 24. Para la publicación, la superficie es el repositorio real en GitHub, mediante `git` y `gh`.
- **Arranque y readiness:** `cargo test` compila el binario; no hay servicios que iniciar. En el menú, la señal de que está listo es ver las opciones. En GitHub, lo es que la ejecución del workflow haya terminado.
- **Base de datos y servicios:** no hay base de datos. El `gh` simulado pasa a responder según la ruta pedida: skills, última release, archivos de la release o datos del repositorio. Por defecto no ofrece una versión nueva. T-08, T-09, T-10 y el recorrido integrado usan el `gh` real, con red y una sesión que tenga los permisos `repo` y `workflow`; la sesión actual los tiene.
- **Tests con GitHub real:** están en `tests/release.rs`, marcados con `#[ignore]`. Los que suben etiquetas o relanzan ejecuciones exigen además la variable `E2E_PUBLISH=1`, para que `cargo test -- --ignored` nunca modifique el repositorio por accidente.
- **Aislamiento y limpieza:** los tests que actualizan usan una copia del programa en una carpeta temporal, nunca el binario compilado ni el instalado. Las ramas y etiquetas temporales se borran al terminar, también si el test falla. La evidencia queda en `.tmp/e2e-proof/002/`, ignorada por git.

## Tareas

Cada tarea tiene un único test, que puede recorrer varios casos. Los nombres siguen la forma `archivo::función`.

### Actualizar con un comando

- [x] **T-01 — Mostrar la versión instalada** (2 min)
  - **RF:** RF-24
  - **RNF:** RNF-6
  - **Depende de:** ninguna
  - **Hecho cuando:** `dper-stack --version` y `dper-stack -V` escriben `dper-stack 0.2.0` en la salida estándar, terminan con código 0 y no llaman a `gh`. El texto de uso incluye la opción.
  - **Test E2E:** [`tests/update.rs::t01_version`](../../tests/update.rs)

- [x] **T-02 — Actualizar con `dper-stack update`** (5 min)
  - **RF:** RF-13, RF-14, RF-15
  - **RNF:** RNF-5, RNF-6
  - **Depende de:** T-01
  - **Hecho cuando:** con una versión posterior publicada, `dper-stack update` reemplaza el programa en su ubicación, conserva sus permisos, muestra ambas versiones, pide volver a abrirlo y termina con código 0. Funciona también a través de un enlace, que se conserva. Si la versión es igual o anterior a la instalada, lo informa con código 0 y no toca el programa. `v0.10.0` cuenta como posterior a `0.2.0`. No quedan temporales ni aparece el token. Los tests del spec 001 siguen en verde.
  - **Test E2E:** [`tests/update.rs::t02_update`](../../tests/update.rs)

- [x] **T-03 — Explicar los fallos al actualizar** (4 min)
  - **RF:** RF-16, RF-17, RF-18, RF-19, RF-21
  - **RNF:** RNF-5, RNF-6
  - **Depende de:** T-02
  - **Hecho cuando:** `dper-stack update` distingue estos casos: suma incorrecta, carpeta sin permiso de escritura, sin `gh`, sin sesión, sin acceso al repositorio, fallo de red al consultar y al descargar, release sin binario o sin suma, etiqueta no reconocida y repositorio sin releases. En todos explica qué ocurre o qué hacer, termina con código 1 y deja el programa idéntico.
  - **Test E2E:** [`tests/update.rs::t03_update_errors`](../../tests/update.rs)

- [x] **T-04 — Interrumpir la actualización sin romper el programa** (4 min)
  - **RF:** RF-20
  - **Depende de:** T-02
  - **Hecho cuando:** al pulsar Ctrl+C o matar el proceso en varios momentos, el programa es siempre el anterior o el nuevo, completo y ejecutable. Ctrl+C durante la descarga termina con código 0, informa de que no ha cambiado nada y no deja temporales.
  - **Test E2E:** [`tests/update.rs::t04_interruption`](../../tests/update.rs)

### Avisar de una versión nueva

- [x] **T-05 — Avisar al terminar `list` e `install`** (4 min)
  - **RF:** RF-9, RF-10, RF-11, RF-12, RF-25
  - **RNF:** RNF-2, RNF-5, RNF-6
  - **Depende de:** T-02
  - **Hecho cuando:** en una terminal, ambos comandos terminan con una línea en la salida de error que indica las dos versiones y `dper-stack update`, sin cambiar la salida estándar ni el programa. Sin terminal no hay aviso ni consulta. Si la consulta falla, o la versión es igual o anterior, no aparece nada y el código no cambia. Una consulta que no responde añade 1 s como máximo.
  - **Test E2E:** [`tests/update.rs::t05_command_notice`](../../tests/update.rs)

- [x] **T-06 — Avisar en el menú** (5 min)
  - **RF:** RF-6, RF-7, RF-8, RF-11, RF-12, RF-25
  - **RNF:** RNF-1, RNF-4, RNF-6
  - **Depende de:** T-05
  - **Hecho cuando:** el menú aparece en menos de 500 ms y se puede usar con la consulta en curso. Al llegar una versión nueva muestra el mensaje y la opción «Actualizar a <versión>», mantiene la opción seleccionada y las filas de las demás, y cabe completo en 80 × 24 con el cerebro. También funciona con `NO_COLOR` sin pulsar ninguna tecla. Si la consulta falla o no hay versión nueva, el menú no cambia.
  - **Test E2E:** [`tests/update.rs::t06_menu_notice`](../../tests/update.rs)

- [x] **T-07 — Actualizar desde el menú** (2 min)
  - **RF:** RF-13, RF-14
  - **RNF:** RNF-4
  - **Depende de:** T-06
  - **Hecho cuando:** elegir «Actualizar a <versión>» cierra la pantalla principal, reemplaza el programa, muestra ambas versiones y termina con código 0 y la terminal en su estado normal. Al volver a abrirlo se ejecuta la versión nueva.
  - **Test E2E:** [`tests/update.rs::t07_update_from_menu`](../../tests/update.rs)

### Publicar

- [ ] **T-08 — Rechazar una publicación incorrecta** (4 min)
  - **RF:** RF-3, RF-4
  - **Depende de:** T-01
  - **Hecho cuando:** con el permiso del dueño, subir desde una rama temporal una etiqueta que no coincide con `Cargo.toml`, y otra que sí coincide pero con un test que falla, produce dos ejecuciones fallidas y ninguna release. La primera muestra ambas versiones en su registro. Las ramas y etiquetas temporales quedan borradas.
  - **Test E2E:** Pendiente de implementar (`tests/release.rs::t08_rejected_release`)

- [ ] **T-09 — Publicar la versión 0.2.0** (3 min)
  - **RF:** RF-1, RF-2, RF-5
  - **RNF:** RNF-3
  - **Depende de:** T-03, T-04, T-07, T-08
  - **Hecho cuando:** con los cambios ya fusionados en `main` y el permiso del dueño, subir `v0.2.0` pasa los tests, compila y publica sin más intervención. La release contiene el binario y su suma, ambos coinciden, el binario no requiere librerías y arranca en Alpine dentro del workflow. Relanzar la publicación falla y no cambia la release.
  - **Test E2E:** Pendiente de implementar (`tests/release.rs::t09_published_release`)

- [ ] **T-10 — Instalar en otro equipo con el README** (2 min)
  - **RF:** RF-22, RF-23
  - **Depende de:** T-09
  - **Hecho cuando:** el comando de instalación, leído del propio `README` y ejecutado con un `HOME` vacío y sin Rust en el `PATH`, deja en `~/.local/bin/dper-stack` un programa que responde `dper-stack 0.2.0`. El `README` explica también cómo comprobar el `PATH`, cómo quitar una copia duplicada y cómo publicar una versión.
  - **Test E2E:** Pendiente de implementar (`tests/release.rs::t10_readme_install`)

## E2E integrado de la feature

- **Recorrido:** con GitHub real, compilar en una carpeta temporal este mismo código con la versión `0.1.9`; ejecutar `list` en una terminal y ver el aviso; abrir el menú, ver el mensaje, elegir «Actualizar» y comprobar que el programa coincide byte a byte con el binario publicado; ejecutar `dper-stack update` y ver que ya está al día. No modifica el repositorio. Se ejecuta con `cargo test -- --ignored`.
- **Test permanente:** Pendiente hasta que todas las tareas estén implementadas (`tests/release.rs::feature`)

## Trazabilidad de RF

| Requisito | Tareas |
| --------- | ------ |
| RF-1 | T-09 |
| RF-2 | T-09 |
| RF-3 | T-08 |
| RF-4 | T-08 |
| RF-5 | T-09 |
| RF-6 | T-06 |
| RF-7 | T-06 |
| RF-8 | T-06 |
| RF-9 | T-05 |
| RF-10 | T-05 |
| RF-11 | T-05, T-06 |
| RF-12 | T-05, T-06 |
| RF-13 | T-02, T-07 |
| RF-14 | T-02, T-07 |
| RF-15 | T-02 |
| RF-16 | T-03 |
| RF-17 | T-03 |
| RF-18 | T-03 |
| RF-19 | T-03 |
| RF-20 | T-04 |
| RF-21 | T-03 |
| RF-22 | T-10 |
| RF-23 | T-10 |
| RF-24 | T-01 |
| RF-25 | T-05, T-06 |

## Supuestos o incertidumbres

- **Hay una pausa obligatoria antes de T-09:** la etiqueta `v0.2.0` debe apuntar a `main`, así que antes hay que abrir un PR con T-01 a T-08 y que el dueño lo fusione. El texto del `README` y los tests de T-09 y T-10 se escriben en ese mismo PR. Marcar las últimas tareas como hechas requerirá otro PR pequeño.
- **T-08 y T-09 actúan sobre el repositorio real:** suben etiquetas, consumen minutos de Actions y dejan ejecuciones fallidas en el historial. Cada una necesita permiso explícito en su momento.
- **Los tests pueden ser más lentos en GitHub Actions que en el equipo de desarrollo.** Si alguno falla solo por tiempo, se ajustará la forma de medir, no los umbrales del spec.
- Los nombres `T-01` a `T-10` se repiten en el spec 001; la evidencia se separa en `.tmp/e2e-proof/001/` y `.tmp/e2e-proof/002/`.
