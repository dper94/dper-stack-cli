# Diseño 003 — Gestionar las skills instaladas

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Spec:** [spec.md](./spec.md)
- **Depende de:** [diseño 001](../001-instalar-skills/design.md), [diseño 002](../002-publicar-y-actualizar/design.md)

## Resumen de la propuesta

`project` aprende a localizar las skills propias instaladas y a crear dos planes nuevos: actualizar y eliminar. `install::apply`, que ya reemplaza skills con una sola operación del sistema, también las retira de la misma forma: las mueve a su carpeta temporal y después borra esa carpeta. El menú compara las skills en segundo plano con el mismo mecanismo que busca versiones nuevas, que pasa a ser genérico. `list` compara con las skills que ya ha descargado, sin más peticiones.

## Contexto técnico

- **Stack y restricciones del spec:** Rust, sesión de `gh`, comparación de archivos sin registro y versión `0.3.0`.
- **Hallazgos del código existente:**
  - `src/project.rs` ya decide si una skill instalada es idéntica a la de origen (`is_identical`) y rechaza enlaces y archivos (`is_real_folder`).
  - `src/install.rs` prepara copias en una carpeta `.dper-stack-*` junto a `skills/`, en el mismo sistema de archivos, e informa de los temporales que no pudo borrar.
  - `src/update.rs` contiene `Check`, una consulta en un hilo que solo sirve para versiones.
  - `src/home.rs` mantiene la selección por opción, no por posición, y calcula si cabe el cerebro a partir del número de opciones.
  - `src/ui.rs` ya tiene listas para marcar, la validación de «al menos una» y la confirmación de conflictos.
- **Medido el 2026-12-18:** descargar las skills reales tarda entre 0,76 y 0,92 s y ocupa 25 KB.

## Visión general

```mermaid
flowchart LR
    home[home: menú] -. Check .-> origin
    home -. Check .-> update
    main --> home
    main --> origin[origin: catálogo]
    main --> project[project: instaladas y planes]
    project --> install[install: aplicar el plan]
```

## Decisiones de diseño

### D1 — Representar la actualización y la eliminación

- **Motiva:** RF-11, RF-12, RF-20, RF-29, RF-30, RF-31.
- **Opciones:** A) Ampliar `Plan` con una acción `Remove` y aplicar todo con `install::apply`. B) Un módulo aparte para eliminar.
- **Elegida:** A, porque la interrupción, los fallos parciales, los temporales y el resultado por carpeta son iguales en las tres operaciones.
- **Consecuencias:** `install` pasa a significar «aplicar un plan», no solo instalar. Se conserva el nombre para no mover código que no cambia.

### D2 — Borrar sin dejar skills a medias

- **Motiva:** RF-20, RF-29.
- **Opciones:** A) Mover la carpeta de la skill a la carpeta temporal y borrarla allí. B) `remove_dir_all` directamente en `skills/`.
- **Elegida:** A, porque mover es una sola operación: la skill está completa o no está. B deja una skill incompleta si se interrumpe.
- **Consecuencias:** un cierre forzoso puede dejar en `.claude` o `.agents` una carpeta `.dper-stack-*` con la skill retirada. Las herramientas no la leen y se puede borrar a mano.

### D3 — Localizar las skills antes de compararlas

- **Motiva:** RF-9, RF-18, RF-25, RF-28, RF-33.
- **Opciones:** A) Dos pasos: localizar por nombre y comparar solo las seleccionadas. B) Comparar todas de una vez y filtrar después.
- **Elegida:** A, porque un enlace o un archivo ilegible en una skill no elegida no debe impedir actuar sobre las demás.
- **Consecuencias:** un enlace con el nombre de una skill propia cuenta como instalado, y solo produce un error si se selecciona. Con `remove --all`, `update --skills` sin nombres o la opción de actualizar del menú se seleccionan o comparan todas, así que sí detiene la orden y muestra su ruta.

### D4 — Comparar en segundo plano

- **Motiva:** RF-1, RF-5, RNF-1.
- **Opciones:** A) Convertir `update::Check` en un `Check<T>` genérico, en su propio módulo. B) Un segundo tipo igual para las skills.
- **Elegida:** A, porque el comportamiento es idéntico: un hilo, sin esperar, y un fallo equivale a «nada que avisar».
- **Consecuencias:** `update` deja de conocer los hilos y solo ofrece `find_newer()`.

### D5 — Volver a descargar tras elegir en el menú

- **Motiva:** RF-7, RF-16, RF-32.
- **Opciones:** A) Descargar otra vez las skills al elegir una opción. B) Reutilizar las descargadas para el aviso.
- **Elegida:** A, porque mantiene un único recorrido, con sus errores, tanto si la comparación terminó como si falló o sigue en curso. Es lo que ya hace la opción de actualizar el programa.
- **Consecuencias:** unos 0,8 s de espera que B ahorraría a veces. Si el origen cambia entre medias, se usa lo más reciente y el número puede diferir del mostrado.

### D6 — Opciones del menú

- **Motiva:** RF-2, RF-6, RF-15, RF-34, RNF-3.
- **Opciones:** A) Construir la lista de opciones a partir del estado en cada cambio. B) Insertar cada opción en su posición al llegar su respuesta.
- **Elegida:** A, porque hay dos respuestas que pueden llegar en cualquier orden y A siempre da el mismo resultado.
- **Consecuencias:** al aparecer «Actualizar skills (N)» las opciones siguientes bajan una fila. La opción seleccionada no cambia.

La altura máxima, con el cerebro de 14 filas, es siempre de 24 como mucho:

| Estado | Cerebro | Título, pregunta y ayuda | Aviso o líneas en blanco | Opciones | Total |
| --- | --- | --- | --- | --- | --- |
| Sin novedades ni skills | 14 | 3 | 2 | 3 | 22 |
| Skills al día | 14 | 3 | 2 | 4 | 23 |
| Skills distintas | 14 | 3 | 2 | 5 | 24 |
| Versión nueva y skills distintas | 14 | 3 | 1 | 6 | 24 |

### D7 — Incluir las skills nuevas en la actualización

- **Motiva:** RF-2, RF-3, RF-7 a RF-9, RF-35. Añadida el 2026-12-18, después de publicar la 0.4.
- **Opciones:** A) Tratarlas como copias que faltan en un mismo plan de actualización. B) Una opción y un comando aparte.
- **Elegida:** A, porque el plan ya sabe crear skills y el menú no tiene sitio para otra opción.
- **Consecuencias:** `InstalledSkill` pasa a llamarse `SkillTarget`, porque también describe dónde falta una skill, y `project::add_missing` añade las nuevas. Solo las usa la actualización; eliminar sigue viendo únicamente lo instalado.

## Componentes e interfaces

### `check` (nuevo)

- **Responsabilidad:** ejecutar una consulta en segundo plano.
- **Interfaz pública:**

  ```rust
  pub struct Check<T>;
  pub enum CheckStatus<T> { Pending, Finished(Option<T>) }

  impl<T: Send + 'static> Check<T> {
      pub fn start(work: impl FnOnce() -> Option<T> + Send + 'static) -> Self;
      pub fn poll(&mut self) -> CheckStatus<T>;
      pub fn wait(self, limit: Duration) -> Option<T>;
  }
  ```

- **Oculta:** el hilo y el canal.

### `update`

- **Cambio:** `Check` sale del módulo y queda `pub fn find_newer() -> Option<Version>`. Lo demás no cambia.

### `project`

- **Responsabilidad:** saber qué hay instalado y calcular qué cambiaría, sin modificarlo.
- **Interfaz pública nueva:**

  ```rust
  impl ProjectRoot {
      /// Si alguna carpeta de destino contiene alguna carpeta. No usa la red.
      pub fn has_skill_folders(&self) -> bool;
  }

  /// Skill del origen presente en el proyecto.
  pub struct SkillTarget<'a> {
      pub skill: &'a Skill,
      destinations: Vec<Destination>, // nunca vacío
  }

  pub fn find_installed<'a>(
      root: &ProjectRoot, catalog: &'a Catalog,
  ) -> Result<Vec<SkillTarget<'a>>, ProjectError>;

  pub struct NotInstalled { pub names: Vec<String>, pub installed: Vec<SkillName> }

  pub fn select_installed<'a>(
      installed: Vec<SkillTarget<'a>>, selection: &SkillSelection,
  ) -> Result<Vec<SkillTarget<'a>>, NotInstalled>;

  pub enum Action { Create, Replace, KeepIdentical, SkipRejected, Remove { differs: bool } }

  impl<'a> Plan<'a> {
      /// Un reemplazo por cada copia distinta. Vacío si todas están al día.
      pub fn update(root: &ProjectRoot, installed: &[SkillTarget<'a>]) -> Result<Self, ProjectError>;
      pub fn remove(root: &ProjectRoot, installed: &[SkillTarget<'a>]) -> Result<Self, ProjectError>;
      pub fn is_empty(&self) -> bool;
      /// Skills del plan, sin repetir.
      pub fn skills(&self) -> BTreeSet<&'a SkillName>;
      /// Conserva solo los pasos de esas skills.
      pub fn keep_only(self, names: &BTreeSet<SkillName>) -> Self;
  }
  ```

- **Oculta:** cómo se comparan los archivos y cómo se detectan los enlaces.

### `install`

- **Cambio:** `apply` acepta `Action::Remove` y `Outcome` gana `Removed`. Retirar una skill es un `renameat2` desde `skills/` a la carpeta temporal, sin sobrescribir.

### `cli`

- **Interfaz pública nueva:**

  ```rust
  pub enum Command { /* ... */ UpdateSkills(SkillsRequest), Remove(SkillsRequest) }
  pub struct SkillsRequest { pub skills: SkillSelection, pub without_asking: bool }
  ```

- **Reglas:** `update --skills` sin nombres equivale a todas. `update` con nombres o con `--yes`, pero sin `--skills`, es un error que sugiere añadirla (`UsageError::MissingSkillsOption`). `remove` reutiliza `MissingSelection` y `NamesWithAll`, con un texto que sirva también para `install`.

### `home`

- **Interfaz pública:**

  ```rust
  pub struct Checks {
      pub newer: Check<Version>,
      /// `None` si el proyecto no tiene ninguna carpeta de skill: tampoco se ofrece eliminar.
      pub different: Option<Check<NonZeroUsize>>,
  }
  pub fn main_menu(checks: Checks) -> Result<MainChoice, Stop>;
  pub enum MainChoice { Update(Version), UpdateSkills(NonZeroUsize), InstallAll, ChooseSkills, RemoveSkills, Exit }
  ```

- **Cambio:** las opciones se calculan con una función a partir del estado (D6), y `assets/brain.txt` pasa a ser el dibujo del spec.

### `ui`

- **Interfaz pública nueva:**

  ```rust
  pub enum Operation { Install, Update, Remove }

  pub fn choose_to_update(plan: &Plan<'_>) -> Result<BTreeSet<SkillName>, Stop>;
  pub fn choose_to_remove(installed: &[SkillTarget<'_>]) -> Result<SkillSelection, Stop>;
  pub fn show_affected(plan: &Plan<'_>, operation: Operation);
  pub fn confirm(operation: Operation) -> Result<(), Stop>;
  pub fn show_different_notice(count: NonZeroUsize);
  pub fn show_skills_up_to_date();
  pub fn show_nothing_installed();
  pub fn show_report(report: &Report, operation: Operation);
  ```

- **Comportamiento:** `confirm` devuelve `Stop::Cancelled` si se rechaza, de modo que se muestra «Cancelado. No se ha cambiado nada.». Al eliminar, la opción seleccionada de entrada es «Cancelar». `show_report` usa la operación para el texto final y para nombrar lo no intentado.

## Flujos clave

**Actualizar o eliminar.** Ambos recorridos comparten los pasos 1, 2, 5, 6 y 7.

1. Descargar el catálogo y descubrir la raíz del proyecto, que se muestra.
2. `find_installed`. Si no hay ninguna skill propia y no se indicaron nombres, informar y terminar con código 0.
3. Elegir las skills:
   - *Comando:* `select_installed` con los nombres o con todas.
   - *Menú, eliminar:* `choose_to_remove`, sin ninguna marcada.
   - *Menú, actualizar:* todas; la elección se hace en el paso 4.
4. Crear el plan, `Plan::update` o `Plan::remove`. Si el de actualizar está vacío, informar de que están al día, con código 0. En el menú, `choose_to_update` muestra las nuevas y las distintas, todas marcadas, y `keep_only` descarta las demás.
5. Salvo con `--yes`: listar lo afectado y, si hay terminal, confirmar. Si no la hay, error que indica `--yes`.
6. `install::apply`.
7. Mostrar el resultado por carpeta.

**Aviso en el menú.** Si `has_skill_folders` es cierto, se inicia un `Check` que descarga el catálogo, localiza, compara con `Plan::update` y devuelve el número de skills nuevas y distintas, o nada si algo falla o no hay ninguna.

**Aviso en `list`.** Tras escribir los nombres, y solo si la salida de error es una terminal, hace la misma cuenta con el catálogo ya descargado. Después puede aparecer el aviso de versión nueva.

## Manejo de errores

Salvo que se indique otra cosa, se muestran en la salida de error, terminan con código 1 y no modifican el proyecto.

| Condición | Comportamiento | Requisito |
| --- | --- | --- |
| Falla la comparación del menú o de `list` | Sin aviso, sin error y sin cambio de código | RF-5 |
| Ninguna skill distinta entre las pedidas | Informa de que están al día, código 0 | RF-13 |
| Ninguna skill propia instalada, sin nombres | Lo informa, código 0 | RF-13, RF-21 |
| `remove` sin selección o con nombres y `--all` | Explica el uso | RF-22 |
| `update` con nombres o `--yes`, sin `--skills` | Explica que falta `--skills` | RF-14 |
| Falta `--yes` sin terminal interactiva | Lista las skills afectadas e indica `--yes` | RF-24 |
| Nombre desconocido, ajeno o no instalado (al actualizar se admiten las nuevas) | Muestra esos nombres y los que se pueden elegir | RF-25 |
| Confirmación rechazada, Esc o Ctrl+C antes de aplicar | «Cancelado. No se ha cambiado nada.», código 0 | RF-26 |
| Continuar una lista sin marcar nada | Pide marcar al menos una y sigue en la lista | RF-27 |
| Interrupción al aplicar | Cada skill queda completa o retirada; informa de las no intentadas | RF-29, RF-30 |
| Falla el reemplazo o la retirada de una skill | Esa skill queda como estaba; se muestra el motivo y el resto del resultado | RF-30 |
| No se puede borrar la carpeta temporal | Aviso con su ruta; la skill ya está retirada y el código no cambia | RF-29 |
| Fallo de `gh`, de sesión, de acceso o de descarga | Los mismos mensajes que al instalar | RF-32 |
| Enlace o archivo en una ubicación afectada | Muestra la ruta | RF-33 |

## Compatibilidad y migración

- `dper-stack update` sin opciones, `install` y la salida estándar de `list` no cambian.
- No hay datos que migrar: las skills ya instaladas se reconocen por su nombre.
- Los tests que comprueban el cerebro leen el dibujo de `assets/brain.txt`, así que siguen al nuevo.

## Trazabilidad

Los escenarios E1 a E9 y las comprobaciones P1 y P2 se describen en «Estrategia de pruebas».

| Requisito | Cubierto por | Verificación E2E o medición |
| --- | --- | --- |
| RF-1 | `check::Check`, `home` | E2 |
| RF-2 | `home`, `MainChoice::UpdateSkills` | E2 |
| RF-3 | `main`, `ui::show_different_notice` | E1 |
| RF-4 | `main`, `ui::can_notify` | E1 |
| RF-5 | `check::Check`, `main` | E1, E2 |
| RF-6 | `main`, `home` | E1, E2 |
| RF-7 | `ui::choose_to_update` | E4 |
| RF-8 | `cli`, `Plan::update` | E3 |
| RF-9 | `project::select_installed`, `Plan::update` | E3 |
| RF-10 | `ui::show_affected`, `ui::confirm` | E4 |
| RF-11 | `install::apply` | E3 |
| RF-12 | `Plan::update` | E3 |
| RF-13 | `ui::show_skills_up_to_date` | E3 |
| RF-14 | `cli` | E3, y los tests del spec 002 |
| RF-15 | `ProjectRoot::has_skill_folders`, `home` | E2 |
| RF-16 | `ui::choose_to_remove` | E6 |
| RF-17 | `cli`, `project::select_installed` | E5 |
| RF-18 | `cli`, `project::select_installed` | E5 |
| RF-19 | `ui::show_affected`, `ui::confirm` | E6 |
| RF-20 | `install::apply` | E5 |
| RF-21 | `ui::show_nothing_installed` | E5, E6 |
| RF-22 | `cli` | E7 |
| RF-23 | `cli`, `main` | E3, E5 |
| RF-24 | `main` | E7 |
| RF-25 | `project::NotInstalled` | E7 |
| RF-26 | `ui::confirm` | E4, E6 |
| RF-27 | `ui::choose_to_update`, `ui::choose_to_remove` | E4, E6 |
| RF-28 | `project::find_installed` | E3, E5, E6 |
| RF-29 | `install::apply` | E9 |
| RF-30 | `install::Report`, `ui::show_report` | E8 |
| RF-31 | `ui::show_report` | E3, E5 |
| RF-32 | `origin`, `ui` | E7 |
| RF-33 | `project` | E7 |
| RF-34 | `assets/brain.txt` | E2 |
| RF-35 | `project::add_missing`, `install::apply` | E3, E4 |
| RNF-1 | `check::Check`, `home` | E2: tiempo hasta ver el menú con una descarga bloqueada |
| RNF-2 | `main` | E1: peticiones registradas por el `gh` simulado |
| RNF-3 | `home`, `ui` | E2: pantalla virtual de 80 × 24 con las seis opciones; E4 y E6 solo usan el teclado |
| RNF-4 | `github`, `install` | E3, E5: token ficticio y archivos del proyecto al terminar |
| RNF-5 | `ui`, `home`, `cli` | Textos esperados en E1 a E9 |

## Estrategia de pruebas

**Automatizadas, con `cargo test`**

Se mantiene el harness de `tests/support/`: proyecto temporal, `gh` simulado y terminal virtual. No hay servicios que arrancar ni base de datos. Cada escenario instala primero con el propio CLI y después cambia el origen simulado o edita archivos para crear diferencias. Todos los proyectos incluyen una skill ajena, que debe quedar intacta.

- **E1 — Aviso en `list`:** con skills nuevas o distintas, aparece en una terminal y la salida estándar no cambia. No aparece sin terminal, sin diferencias ni cuando la comparación falla por un enlace. Solo hay una descarga de skills.
- **E2 — Menú:** aparece en menos de 500 ms con la descarga bloqueada; la opción de actualizar llega sin pulsar nada y no cambia la selección; las seis opciones, el aviso y el cerebro caben en 80 × 24, lleguen las respuestas en un orden o en otro. Sin skills no se ofrece eliminar, y con la comparación fallida no hay aviso. Incluye `NO_COLOR`.
- **E3 — Actualizar con comandos:** todas y por nombre; una skill distinta en una sola carpeta; una instalada en una sola carpeta, que no aparece en la otra; todas al día; `update` sin `--skills`.
- **E4 — Actualizar desde el menú:** todas marcadas, desmarcar una, intentar continuar sin ninguna, rechazar y confirmar.
- **E5 — Eliminar con comandos:** todas y por nombre, con una skill en una o en dos carpetas, y sin ninguna propia.
- **E6 — Eliminar desde el menú:** ninguna marcada, intentar continuar sin marcar, señal de posibles cambios locales, rechazar y confirmar, y proyecto con solo skills ajenas.
- **E7 — Órdenes rechazadas:** todos los errores de la tabla que no modifican el proyecto.
- **E8 — Fallo parcial:** una de las dos carpetas sin permiso de escritura, al actualizar y al eliminar.
- **E9 — Interrupción:** Ctrl+C y cierre forzoso en varios momentos, al actualizar y al eliminar; cada skill está completa o no está.

**Con el GitHub real**

- **P1 — Recorrido integrado:** en un proyecto temporal, instalar, editar una skill, ver el aviso, actualizarla y eliminarlas todas sin tocar una ajena. Solo lee el repositorio.
- **P2 — Versión 0.3.0:** con el permiso del dueño, publicarla con `scripts/publicar.sh`, descargar el binario de la `v0.2.0` y comprobar que se actualiza a ella.

## Archivos a crear o modificar

- `src/check.rs` — crear: consulta en segundo plano, extraída de `update`.
- `src/update.rs` — modificar: `find_newer` en lugar de `Check`.
- `src/project.rs` — modificar: skills instaladas y planes nuevos.
- `src/install.rs` — modificar: retirar skills.
- `src/cli.rs` — modificar: `update --skills` y `remove`.
- `src/home.rs` — modificar: opciones según el estado.
- `src/ui.rs` — modificar: selecciones, confirmaciones, avisos y resultados.
- `src/main.rs` — modificar: recorridos nuevos.
- `assets/brain.txt` — modificar: dibujo de 14 filas.
- `Cargo.toml` y `Cargo.lock` — modificar: versión `0.3.0`.
- `tests/manage.rs` — crear: escenarios E1 a E9.
- `tests/real_origin.rs` y `tests/release.rs` — modificar: P1 y P2.
- `tests/menu.rs` y `tests/update.rs` — modificar, solo si dependen del número de opciones o de filas.
- `README.md` — modificar: actualizar y eliminar skills.

## Riesgos y supuestos

- **Una carpeta ajena con el mismo nombre que una skill del origen se trata como propia.** Sin registro no se puede distinguir. La confirmación la muestra como distinta antes de reemplazarla o borrarla; con `--yes` no hay ese aviso.
- **Cada apertura del menú en un proyecto con skills hace dos consultas a GitHub en vez de una.** Van en paralelo y no bloquean el menú.
- **El proyecto puede cambiar entre la confirmación y la copia.** Se asume, igual que al instalar: una edición hecha en ese intervalo se pierde.
- **El cerebro y el menú ocupan 24 filas justas.** Una opción más en el futuro ocultaría el cerebro en terminales de esa altura.

## Preguntas abiertas

- RF-1 y RF-15 hablan de «alguna carpeta» en las carpetas de destino. Se asume que basta con cualquier carpeta, aunque sea ajena, porque saber si es propia exige la red — confirmar al revisar el diseño.
- El spec no dice qué ocurre con `.claude/skills` o `.agents/skills` si quedan vacías tras eliminar. Se asume que se conservan — confirmar al revisar el diseño.
