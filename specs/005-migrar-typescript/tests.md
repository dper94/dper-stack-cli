# Tests 005 — Correspondencia entre Rust y TypeScript

- **Fecha:** 2026-12-24
- **Tareas:** [tasks.md](./tasks.md)

Relaciona los 59 tests de la suite en Rust con los que comprueban los mismos casos en TypeScript. `%s` y `%p` son los valores con los que se repite un test. Antes de borrar Rust, 53 de ellos pasaron sobre el binario nuevo, compilado desde el commit `0aae271`; la evidencia está en `.tmp/e2e-proof/005/T-19/`, que git ignora.

## Correspondencia

### `commands.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t01_list` | [`list`](../../tests/list.test.ts) | `list muestra los nombres ordenados del repositorio` | — |
| `t02_install_all` | [`install`](../../tests/install.test.ts) | `install --all instala en el proyecto` | — |
| `t03_selection` | [`install`](../../tests/install.test.ts) | `instala solo las skills y herramientas elegidas` | — |
| `t06_reinstall` | [`install`](../../tests/install.test.ts) | `reinstalar respeta lo igual y pide --yes para lo distinto` | — |

### `failures.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t04_usage_errors` | [`list`](../../tests/list.test.ts) | `cada orden mal escrita explica su error sin cambiar nada` | — |
| `t05_origin_errors` | [`failures`](../../tests/failures.test.ts) | `cada fallo del repositorio se explica sin cambiar el proyecto` y `sin red lo indica` | Adaptado: sin el caso de falta de `curl`, que el CLI ya no usa |
| `t07_unsafe_paths` | [`failures`](../../tests/failures.test.ts) | `no atraviesa enlaces ni archivos en las carpetas de destino` | Las rutas no permitidas del archivo están en `cada fallo del repositorio…` |
| `t12_copy_errors` | [`failures`](../../tests/failures.test.ts) | `un fallo al copiar deja cada skill como estaba` | — |
| `t13_interruption` | [`interruption`](../../tests/interruption.test.ts) | `%s al instalar…` y `Ctrl+C durante la descarga cancela sin cambiar nada` | — |

### `install_script.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t04_install` | [`install_script`](../../tests/install_script.test.ts) | `instala y reinstala la última versión con %s` | Adaptado: `.gz` |
| `t05_rejected_install` | [`install_rejected`](../../tests/install_rejected.test.ts) | `explica qué sistema hace falta sin tocar nada con %s` y `rechaza una descarga no válida con %s` | Adaptado: `.gz`, `gzip` y glibc 2.17 |
| `t06_interruption` | [`install_script`](../../tests/install_script.test.ts) | `una interrupción conserva un programa completo con %s` y `un script cortado no hace nada con %s` | Adaptado: `.gz` |
| `t07_path_added` | [`install_script`](../../tests/install_script.test.ts) | `añade la carpeta al PATH una sola vez con %s` | — |
| `t08_path_untouched` | [`install_script`](../../tests/install_script.test.ts) | `respeta la configuración que no puede o no debe cambiar con %s` | — |
| `t09_readme` | [`repository`](../../tests/repository.test.ts) | `el README explica…` y `los comandos de desinstalación deshacen la instalación en %s` | Creado en T-21. Adaptado: desarrollo y publicación con Bun |
| `feature` | [`real/feature`](../../tests/real/feature.test.ts) | `un equipo limpio instala, usa, actualiza y desinstala el programa` | Creado en T-21; pendiente de pasar con la `0.8.0` publicada (T-22) |

### `instructions.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `is_listed_and_installed_by_name` | [`instructions`](../../tests/instructions.test.ts) | `se lista y se instala por su nombre` | — |
| `claude_file_is_only_created_when_needed` | [`instructions`](../../tests/instructions.test.ts) | `CLAUDE.md solo se crea cuando hace falta` | — |
| `missing_file_is_offered_as_an_update` | [`menu_manage`](../../tests/menu_manage.test.ts) | `ofrece las instrucciones que faltan como actualización` | Sin menú: `si falta, update --skills lo añade`, en `instructions` |
| `update_keeps_the_project_description` | [`instructions`](../../tests/instructions.test.ts) | `actualizar conserva la descripción del proyecto` | — |
| `foreign_file_is_never_updated_nor_removed` | [`instructions`](../../tests/instructions.test.ts) | `un archivo ajeno no se actualiza ni se elimina` | — |
| `links_are_never_followed` | [`instructions`](../../tests/instructions.test.ts) | `no sigue enlaces` | — |
| `remove_deletes_only_what_was_installed` | [`instructions`](../../tests/instructions.test.ts) | `eliminar borra solo lo que se instaló` | — |

### `manage.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t01_update_skills` | [`manage`](../../tests/manage.test.ts) | `update --skills --yes actualiza lo distinto y añade lo nuevo` y `update --skills con nombres toca solo esas y las herramientas en uso` | — |
| `t02_remove_skills` | [`manage`](../../tests/manage.test.ts) | `remove elimina las skills indicadas o todas, y nada más` | — |
| `t03_rejected_orders` | [`manage`](../../tests/manage.test.ts) | `rechaza las órdenes no válidas sin cambiar el proyecto` y `sin skills de dper-stack no hay nada que actualizar ni eliminar` | — |
| `t04_list_notice` | [`notices`](../../tests/notices.test.ts) | `list avisa de las skills nuevas o distintas` | — |
| `t05_menu_options` | [`menu_manage`](../../tests/menu_manage.test.ts) | `las opciones aparecen sin mover la elegida (…)` y `sin novedades o sin red el menú no cambia` | — |
| `t06_update_from_menu` | [`menu_manage`](../../tests/menu_manage.test.ts) | `actualiza las skills marcadas` y `cancelar la actualización no cambia nada` | — |
| `t07_remove_from_menu` | [`menu_manage`](../../tests/menu_manage.test.ts) | `elimina las skills marcadas` y `cancelar la eliminación no cambia nada` | — |
| `t08_partial_failure` | [`manage`](../../tests/manage.test.ts) | `un fallo parcial informa de cada skill` y `no sigue enlaces, pero opera con las demás skills` | — |
| `t09_interruption` | [`interruption`](../../tests/interruption.test.ts) | `%s al actualizar…` y `%s al eliminar…` | — |

### `menu.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t08_install_all` | [`menu`](../../tests/menu.test.ts) | `instala todas las skills` | — |
| `t09_choose_skills` | [`menu`](../../tests/menu.test.ts) | `instala solo lo marcado y avisa de una lista vacía` | — |
| `t10_cancel` | [`menu`](../../tests/menu.test.ts) | `%s cancela en cada paso sin cambios` y `Ctrl+C durante la descarga cancela desde el menú y desde la orden` | — |
| `t11_conflicts` | [`menu`](../../tests/menu.test.ts) | `resuelve los conflictos (desde el menú: %p)` | — |
| `t14_animated_brain` | [`home`](../../tests/home.test.ts) | `aparece en menos de 500 ms con las consultas en curso` y `el cerebro cambia de color sin moverse` | — |
| `t15_typed_title` | [`home`](../../tests/home.test.ts) | `el título se escribe poco a poco y su cursor parpadea` | — |
| `t16_small_terminal` | [`home`](../../tests/home.test.ts) | `cabe en terminales pequeñas y se desplaza` | — |
| `t17_small_brain` | [`home`](../../tests/home.test.ts) | `en terminales bajas muestra el cerebro pequeño junto al menú` y `se adapta al cambiar el tamaño de la terminal` | — |
| `t18_stable_letters` | [`home`](../../tests/home.test.ts) | `ninguna letra del cerebro comparte color con la siguiente` | — |

### `public_access.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t01_skills_without_gh` | [`network`](../../tests/network.test.ts) | `descarga por el proxy, sin programas externos ni datos privados` | Adaptado: las comprobaciones sobre `curl` pasan al simulador HTTPS |
| `t02_update_without_gh` | [`update`](../../tests/update.test.ts) | `update pasa a la %s con el .gz (…)` | Adaptado: `.gz` y simulador HTTPS |
| `t03_github_failures` | [`failures`](../../tests/failures.test.ts) | `cada fallo del repositorio se explica sin cambiar el proyecto` | Adaptado: sin el caso de falta de `curl`. Los fallos de `update` están en `update` |

### `real_origin.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `feature` | [`real/origin`](../../tests/real/origin.test.ts) | `instala, conserva y reemplaza las skills publicadas` | — |
| `manage_feature` | [`real/origin`](../../tests/real/origin.test.ts) | `avisa, actualiza y elimina las skills publicadas` | — |

### `release.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t08_publish_script` | [`publish`](../../tests/publish.test.ts) | `rechaza publicar…`, `rechaza un código…` y `publica el binario, la suma y el archivo comprimido` | Adaptado: `scripts/publish.ts`, con tres archivos |
| `t09_published_release` | [`real/release`](../../tests/real/release.test.ts) | `la release contiene el binario, su suma y la copia comprimida` | Pendiente de pasar con la `0.8.0` publicada (T-22) |
| `t10_update_previous_release` | [`real/release`](../../tests/real/release.test.ts) | `la %s se actualiza y lista las skills` | Adaptado: desde la `0.7.0`. Pendiente (T-22) |
| `feature` | [`real/release`](../../tests/real/release.test.ts) | `una copia antigua avisa y se actualiza desde el menú` | Pendiente (T-22) |
| `t11_public_repositories` | [`real/origin`](../../tests/real/origin.test.ts) | `%s es público y está protegido` | — |
| `t12_update_from_0_6_0` | [`real/release`](../../tests/real/release.test.ts) | `la %s se actualiza y lista las skills` | Pendiente (T-22) |

### `update.rs`

| Test de Rust | Archivo en TypeScript | Test | Cambios |
| --- | --- | --- | --- |
| `t01_version` | [`list`](../../tests/list.test.ts) | `la ayuda y la versión no necesitan red` | — |
| `t02_update` | [`update`](../../tests/update.test.ts) | `update pasa a la %s con el .gz (…)` y `sin una versión más nueva no descarga nada` | Adaptado: `.gz` |
| `t03_update_errors` | [`update`](../../tests/update.test.ts) | `cada fallo se explica y conserva el programa` | Adaptado: `.gz` dañado, cortado o ausente |
| `t04_interruption` | [`update`](../../tests/update.test.ts) | `%s al reemplazar deja un programa completo` y `Ctrl+C durante la consulta o las descargas no cambia nada` | — |
| `t05_command_notice` | [`notices`](../../tests/notices.test.ts) | `%p avisa de una versión nueva` y `una orden fallida no avisa ni espera` | — |
| `t06_menu_notice` | [`menu_manage`](../../tests/menu_manage.test.ts) | `las opciones aparecen…` y `se puede salir o instalar con las consultas pendientes` | — |
| `t07_update_from_menu` | [`menu_manage`](../../tests/menu_manage.test.ts) | `actualiza el programa sin tocar el proyecto` | — |

## Tests nuevos

| Archivo | Qué comprueba |
| --- | --- |
| [`network`](../../tests/network.test.ts) | Certificados no válidos, redirecciones, proxy caído y tiempo agotado |
| [`foreign_project`](../../tests/foreign_project.test.ts) | La configuración del proyecto donde se ejecuta no influye |
| [`install`](../../tests/install.test.ts) | El informe sale completo aunque la salida se lea despacio |
| [`repository`](../../tests/repository.test.ts) | Git no contiene restos de Rust |
| [`real/platforms`](../../tests/real/platforms.test.ts) | Debian estable, Ubuntu 20.04, procesador sin AVX2 y Alpine |
| [`real/release`](../../tests/real/release.test.ts) | Instalación en menos de 30 s a 10 Mbps. Pendiente (T-22) |
