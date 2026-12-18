# Diseño 001 — Instalar skills en un proyecto

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Spec:** [spec.md](./spec.md)
- **Depende de:** ninguno

## Resumen de la propuesta

Un único binario en Rust descarga con `gh` una instantánea comprimida de la rama principal y la lee en memoria como un catálogo de skills. Compara ese catálogo con el proyecto y calcula un plan (crear, reemplazar, mantener u omitir) sin tocar nada. Si el plan se acepta, prepara todas las copias en una carpeta temporal del propio proyecto y las coloca una a una con un cambio de nombre atómico. El menú y los comandos solo difieren en cómo obtienen la selección; a partir de ahí comparten el mismo recorrido.

## Contexto técnico

- **Stack y restricciones del spec:** Rust, ejecutable `dper-stack`, solo Linux x86_64, acceso mediante la sesión de `gh`, archivos reales sin enlaces simbólicos y textos en español.
- **Proyecto nuevo:** no hay código que reutilizar. El equipo tiene Rust 1.99.1 y `gh` 2.108.0.
- **Comprobado el 2026-12-18 contra `dper94/dper-stack`:**
  - `gh api repos/dper94/dper-stack/tarball/HEAD` descarga la rama principal (24 KB, 0,9 s).
  - El archivo trae una entrada `pax_global_header` y una carpeta raíz `dper94-dper-stack-<commit>/`; ambas se descartan al leerlo.
  - Sin sesión, `gh` termina con código 4. Con un token inválido, con un repositorio inaccesible o sin red termina con código 1; los dos primeros se distinguen por `HTTP 401` y `HTTP 404` en la salida de error.
- **Comprobado con un prototipo desechable:** `inquire` permite textos en español, casillas marcadas por defecto y validación; un pseudoterminal de 80 × 24 permite probar el menú; el intercambio atómico de carpetas funciona en ext4; una descarga cortada se detecta al descomprimir.

## Visión general

```mermaid
flowchart LR
    cli[cli: argumentos] --> main[main: recorrido]
    ui[ui: menú y mensajes] <--> main
    main --> origin[origin: gh y catálogo]
    main --> project[project: raíz y plan]
    main --> install[install: copia atómica]
    origin -. Catalog .-> project
    project -. Plan .-> install
```

`origin` y `project` solo leen. `install` es el único módulo que modifica el proyecto.

## Decisiones de diseño

### D1 — Cómo obtener las skills

- **Motiva:** RF-27 a RF-31, RNF-3, RNF-4.
- **Opciones:** A) Descargar la instantánea con `gh api …/tarball/HEAD`. B) Clonar con `gh repo clone`. C) Pedir el token a `gh` y llamar a la API desde Rust.
- **Elegida:** A, porque una sola petición da una versión coherente de todas las skills y el token nunca entra en el proceso del CLI.
- **Consecuencias:** no hace falta `git` ni un cliente HTTP, y no queda ninguna copia en disco. A cambio, cada ejecución descarga el repositorio entero, algo irrelevante con 24 KB, y los fallos se distinguen por el código y la salida de error de `gh`.

### D2 — Catálogo en memoria

- **Motiva:** RF-14, RF-16, RF-31, RF-36.
- **Opciones:** A) Descomprimir y validar todo en memoria. B) Extraer a una carpeta temporal y comparar carpetas.
- **Elegida:** A, porque una descarga incompleta se descubre antes de mirar el proyecto y no hay archivos intermedios que limpiar.
- **Consecuencias:** el repositorio debe caber en memoria, lo que es razonable para archivos de texto.

### D3 — Cómo reemplazar sin dejar skills a medias

- **Motiva:** RF-14, RF-32, RF-33.
- **Opciones:** A) Borrar la skill y copiar encima. B) Renombrar la anterior a una copia de seguridad y después colocar la nueva. C) Preparar la nueva aparte e intercambiarlas con `renameat2` y `RENAME_EXCHANGE`.
- **Elegida:** C, porque el intercambio es una sola operación del sistema. Con A y B, una interrupción en el momento justo deja el proyecto sin la skill.
- **Consecuencias:** cada skill está siempre en su versión anterior o en la nueva, incluso si el proceso muere de golpe. Solo funciona en Linux y en sistemas de archivos que lo admitan; si uno no lo admite, la skill se informa como fallida y conserva su versión anterior. No hay un método alternativo menos seguro.

### D4 — Preparar todo antes de colocar nada

- **Motiva:** RF-32, RF-33.
- **Opciones:** A) Preparar y colocar skill por skill. B) Preparar todas las copias y después colocarlas.
- **Elegida:** B, porque los fallos más probables (disco lleno, falta de permisos) aparecen al preparar, cuando aún no ha cambiado ninguna skill.
- **Consecuencias:** se usa temporalmente el espacio de todas las copias. La carpeta temporal va en `.claude/` o `.agents/`, fuera de `skills/`, para estar en el mismo sistema de archivos sin que las herramientas la lean.

### D5 — Librería para el menú

- **Motiva:** RF-1, RF-5, RF-6, RF-8, RF-9, RNF-5, RNF-6.
- **Opciones:** A) `inquire`. B) `dialoguer`. C) `ratatui`, con pantalla completa propia.
- **Elegida:** A, porque trae listas, casillas y validación, y el prototipo confirmó que sus textos visibles se pueden traducir. C obligaría a programar esos controles.
- **Consecuencias:** el menú avanza como una secuencia de preguntas debajo del cerebro, no como una aplicación a pantalla completa.

### D6 — Lectura de argumentos

- **Motiva:** RF-17 a RF-26, RNF-5.
- **Opciones:** A) `clap`. B) `lexopt`, con mensajes propios.
- **Elegida:** B, porque los errores de `clap` están en inglés y usan el código 2, mientras que el spec exige español y código 1. Son solo dos comandos y tres opciones.
- **Consecuencias:** el texto de uso se mantiene a mano en un solo lugar.

### D7 — Comparación con el proyecto

- **Motiva:** RF-13, RF-16, RF-23, RF-35.
- **Opciones:** A) Comparar los archivos byte a byte en cada ejecución. B) Guardar en el proyecto un registro con versiones o huellas.
- **Elegida:** A, porque detecta cualquier edición local y no añade archivos al proyecto.
- **Consecuencias:** no se distingue si la diferencia viene de una edición local o de una versión nueva del origen. El aviso dice que la skill «es distinta», sin atribuir la causa.

### D8 — Cómo animar la pantalla principal

- **Motiva:** RF-1, RF-38, RF-39, RF-40, RF-41, RNF-2, RNF-6.
- **Opciones:** A) Dibujar la pantalla principal con `crossterm` y mantener `inquire` para las demás preguntas. B) Mostrar una animación breve antes del menú de `inquire`. C) Animar desde otro hilo mientras `inquire` espera.
- **Elegida:** A, porque `inquire` no redibuja mientras espera una tecla. B retrasaría el menú y C mezclaría dos escrituras en la misma pantalla.
- **Consecuencias:** el cerebro se anima hasta que se elige una opción. La pantalla principal ocupa la pantalla alternativa de la terminal, así que desaparece al elegir y solo queda una línea con la opción. `crossterm` pasa a ser una dependencia directa, aunque `inquire` ya la incluía.

## Componentes e interfaces

### `main`

- **Responsabilidad:** encadenar el recorrido y convertir el resultado en código de salida.
- **Interfaz pública:** el ejecutable.

```text
dper-stack
dper-stack list
dper-stack install (--all | <skill>...) [--tools claude,codex,antigravity,opencode] [--yes]
dper-stack --help
```

- **Depende de:** todos los demás módulos y `signal-hook`.
- **Oculta:** el registro de las señales de interrupción en un indicador compartido. Termina devolviendo `ExitCode`, nunca con `process::exit`, para que se limpien los temporales.

### `cli`

- **Responsabilidad:** convertir los argumentos en una orden válida, sin acceder a la red ni al disco.
- **Interfaz pública:**

```rust
pub enum Command { Menu, Help, List, Install(InstallRequest) }

pub struct InstallRequest {
    pub skills: SkillSelection,
    pub tools: ToolSet,
    pub replace_without_asking: bool,
}

pub enum SkillSelection { All, Named(BTreeSet<String>) }

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, UsageError>;
```

- **Depende de:** `lexopt` y `project::ToolSet`.
- **Oculta:** la sintaxis y sus combinaciones inválidas. `Named` nunca está vacío. Los nombres y herramientas repetidos cuentan una vez. `--help` imprime el mismo texto de uso que acompaña a los errores de RF-24.

### `origin`

- **Responsabilidad:** obtener las skills actuales del repositorio de origen.
- **Interfaz pública:**

```rust
pub struct SkillName(String);   // un único componente de ruta, validado al crearlo

pub struct SkillFile { pub contents: Vec<u8>, pub executable: bool }

pub struct Skill { pub name: SkillName, pub files: BTreeMap<PathBuf, SkillFile> }

pub struct Catalog { /* skills por nombre; nunca vacío */ }

impl Catalog {
    pub fn names(&self) -> impl Iterator<Item = &SkillName>;
    pub fn select(&self, selection: &SkillSelection) -> Result<Vec<&Skill>, UnknownSkills>;
}

pub fn fetch_catalog() -> Result<Catalog, OriginError>;

pub enum OriginError {
    GhMissing, NotLoggedIn, NoAccess,
    DownloadFailed { detail: String },
    UnsupportedContent { path: PathBuf },
    NoSkills,
}
```

- **Depende de:** `gh` como proceso externo, `flate2` y `tar`.
- **Oculta:** el nombre del repositorio, la llamada a `gh`, la interpretación de sus errores y el formato del archivo. Fija `--hostname github.com`, desactiva las preguntas de `gh` y elimina `GH_DEBUG` del entorno para que no llegue información de depuración a los mensajes. Rechaza rutas absolutas o con `..`, enlaces y tipos de archivo especiales dentro de una skill.

### `project`

- **Responsabilidad:** localizar el proyecto y calcular qué cambiaría, sin modificarlo.
- **Interfaz pública:**

```rust
pub enum Tool { Claude, Codex, Antigravity, OpenCode }
pub struct ToolSet(BTreeSet<Tool>);          // nunca vacío

pub enum Destination { Claude, Agents }      // .claude/skills, .agents/skills
impl Tool { pub fn destination(self) -> Destination; }

pub struct ProjectRoot(PathBuf);             // ruta absoluta
impl ProjectRoot { pub fn discover(from: &Path) -> Self; }

pub enum Action { Create, Replace, KeepIdentical, SkipRejected }
pub struct Step<'a> { pub skill: &'a Skill, pub destination: Destination, pub action: Action }
pub struct Plan<'a> { /* un Step por skill y destino distinto */ }

impl<'a> Plan<'a> {
    pub fn build(root: &ProjectRoot, skills: &[&'a Skill], tools: &ToolSet)
        -> Result<Self, ProjectError>;
    pub fn conflicts(&self) -> impl Iterator<Item = &Step<'a>>;   // pasos Replace
    pub fn reject_conflicts(self) -> Self;                        // Replace -> SkipRejected
    pub fn steps(&self) -> &[Step<'a>];
}

pub enum ProjectError {
    UnsafePath { path: PathBuf },
    Unreadable { path: PathBuf, source: io::Error },
}
```

- **Depende de:** `origin::Skill` y la biblioteca estándar.
- **Oculta:** la búsqueda de `.git` (carpeta o archivo, para admitir worktrees) hacia arriba, la correspondencia entre herramientas y carpetas, y la comparación de archivos. Nunca sigue enlaces: uno dentro de una skill cuenta como diferencia; uno en `.claude`, `.agents`, `skills` o la propia skill es `UnsafePath`.

### `install`

- **Responsabilidad:** aplicar un plan dejando siempre skills completas.
- **Interfaz pública:**

```rust
pub enum Outcome { Created, Replaced, Unchanged, Skipped, Failed { reason: String }, NotAttempted }
pub struct StepResult { pub skill: SkillName, pub destination: Destination, pub outcome: Outcome }
pub struct Report { pub results: Vec<StepResult>, pub leftovers: Vec<PathBuf> }
impl Report { pub fn is_success(&self) -> bool; }

pub fn apply(root: &ProjectRoot, plan: &Plan<'_>, interrupted: &AtomicBool) -> Report;
```

- **Depende de:** `rustix` (cambio de nombre atómico) y `tempfile` (carpeta temporal con limpieza).
- **Oculta:** la preparación, los permisos, el intercambio y la limpieza. `leftovers` contiene las carpetas temporales que no se pudieron borrar, para avisar al usuario.

### `home`

- **Responsabilidad:** la pantalla principal, con el cerebro animado, el título y sus opciones.
- **Interfaz pública:**

```rust
pub enum MainChoice { InstallAll, ChooseSkills, Exit }
pub fn main_menu() -> Result<MainChoice, Stop>;
```

- **Depende de:** `crossterm` y `ui::Stop`.
- **Oculta:** el dibujo, el degradado, el efecto de escritura, la adaptación a 256 colores si `COLORTERM` no anuncia color real, el tamaño de la ventana y la restauración de la terminal al salir.

### `ui`

- **Responsabilidad:** las demás preguntas, los mensajes y los resultados.
- **Interfaz pública:**

```rust
pub enum Stop { Cancelled, Failed(AppError) }

pub fn is_interactive() -> bool;             // entrada y salida de error son terminales
pub fn choose_skills(catalog: &Catalog) -> Result<SkillSelection, Stop>;
pub fn choose_tools() -> Result<ToolSet, Stop>;
pub fn confirm_replacement(plan: &Plan<'_>) -> Result<bool, Stop>;
pub fn show_report(report: &Report);
pub fn show_error(error: &AppError);
```

- **Depende de:** `inquire`.
- **Oculta:** los textos en español y el manejo de teclas. El menú, las preguntas y los errores van a la salida de error; las listas y el resultado, a la salida estándar. La confirmación es una lista con «Reemplazar» y «Conservar las mías», no una pregunta `y/n`.

## Flujos clave

**Recorrido común de instalación**

1. Obtener la orden: el menú muestra la pantalla principal antes de usar la red; los comandos validan primero sus argumentos.
2. Descargar el catálogo y resolver los nombres de las skills. En el menú, esto ocurre después de elegir «Instalar todas» o «Elegir skills».
3. Obtener las herramientas, desde el menú o `--tools`.
4. Localizar la raíz del proyecto, mostrar su ruta absoluta y calcular el plan.
5. Si hay conflictos:
   - con `--yes`, se mantienen los reemplazos;
   - en una terminal, se pregunta una vez, y «Conservar las mías» convierte los reemplazos en omisiones;
   - en otro caso, se listan y se termina con error.
6. Aplicar el plan y mostrar el resultado.

**Aplicación del plan**

1. Por cada carpeta de destino con cambios, crear una carpeta temporal `.dper-stack-*` dentro de `.claude/` o `.agents/` y escribir en ella todas las skills pendientes.
2. Si falla la preparación o llega una interrupción, no se coloca nada: se limpian los temporales y se informa.
3. Colocar cada skill: una nueva se mueve a su sitio; una existente se intercambia con la preparada, de modo que la versión anterior pasa a la carpeta temporal.
4. Si falla una colocación, registrar el motivo y seguir con las demás. Si llega una interrupción, parar entre dos skills y marcar el resto como no intentadas.
5. Borrar las carpetas temporales.

**Cancelación**

- Esc o Ctrl+C en cualquier pregunta, y Ctrl+C durante la descarga, terminan sin cambios y con código 0.
- Ctrl+C una vez iniciada la copia termina con código 1 y muestra qué se instaló y qué no.

## Manejo de errores

Todos los casos terminan con código 1, salvo que se indique otro. «Detalle» es la primera línea del error de `gh`, sin traducir.

| Condición | Comportamiento | Requisito |
| --- | --- | --- |
| Cancelación antes de copiar | Termina sin cambios, código 0 | RF-2 |
| Menú sin terminal interactiva | Indica usar `dper-stack install` | RF-3 |
| Ninguna skill marcada | Mensaje en la lista, que sigue abierta | RF-6 |
| El origen no tiene skills | Informa de que no hay skills en el repositorio | RF-7 |
| Ninguna herramienta marcada | Mensaje en la lista, que sigue abierta | RF-9 |
| Reemplazo rechazado | Omite los conflictos e instala el resto, código 0 | RF-15 |
| Conflictos sin terminal ni `--yes` | Lista los conflictos e indica `--yes` | RF-23 |
| Falta la selección o se combina con `--all` | Muestra el uso correcto | RF-24 |
| Skill desconocida | Muestra los nombres desconocidos y los disponibles | RF-25 |
| `--tools` vacío o desconocido | Muestra los identificadores válidos | RF-26 |
| No se encuentra el ejecutable `gh` | Indica que hay que instalarlo | RF-28 |
| `gh` termina con código 4 o informa `HTTP 401` | Indica ejecutar `gh auth login` | RF-29 |
| `gh` informa `HTTP 403` o `HTTP 404` | Nombra el repositorio, indica revisar el acceso y añade el detalle | RF-30 |
| Otro fallo de `gh`, o archivo cortado o ilegible | Informa del fallo de descarga con el detalle | RF-31 |
| Una skill del origen contiene un enlace o una ruta no válida | Muestra la ruta y termina sin cambios | RF-31, RF-36 |
| Fallo al preparar las copias | No coloca ninguna skill; muestra el motivo | RF-32, RF-33 |
| Fallo al colocar una skill | Esa skill conserva su versión anterior; sigue con las demás | RF-32, RF-33 |
| Interrupción durante la copia | Para entre dos skills y muestra lo instalado y lo pendiente | RF-32 |
| Enlace o archivo en una ruta de destino | Muestra la ruta y termina sin cambios | RF-34 |
| No se puede leer una skill local | Muestra la ruta y el motivo, y termina sin cambios | RF-33 |
| No se puede borrar una carpeta temporal | Avisa con su ruta; no cambia el código de salida | RF-32 |

## Trazabilidad

Los escenarios E1 a E14 se describen en «Estrategia de pruebas».

| Requisito | Cubierto por | Verificación E2E o medición |
| --- | --- | --- |
| RF-1 | `home::main_menu` | E1 |
| RF-2 | `ui`, `main` | E2 |
| RF-3 | `ui::is_interactive`, `main` | E2 |
| RF-4 | `main`, `SkillSelection::All` | E1 |
| RF-5 | `ui::choose_skills` | E3 |
| RF-6 | `ui::choose_skills` | E3 |
| RF-7 | `OriginError::NoSkills` | E9 |
| RF-8 | `ui::choose_tools` | E1 |
| RF-9 | `ui::choose_tools` | E3 |
| RF-10 | `ProjectRoot::discover`, `main` | E4 |
| RF-11 | `Tool::destination`, `Plan::build` | E4 |
| RF-12 | `Plan::build` | E4 |
| RF-13 | `Plan::conflicts`, `ui::confirm_replacement` | E5 |
| RF-14 | `install::apply` | E5 |
| RF-15 | `Plan::reject_conflicts` | E5 |
| RF-16 | `Plan::build`, `Action::KeepIdentical` | E6 |
| RF-17 | `Catalog::names`, `main` | E7 |
| RF-18 | `cli::parse`, `main` | E4 |
| RF-19 | `cli::parse`, `Catalog::select` | E4 |
| RF-20 | `cli::parse` | E4 |
| RF-21 | `cli::parse` | E4 |
| RF-22 | `InstallRequest::replace_without_asking` | E6 |
| RF-23 | `main`, `Plan::conflicts` | E6 |
| RF-24 | `cli::parse` | E8 |
| RF-25 | `Catalog::select` | E8 |
| RF-26 | `cli::parse` | E8 |
| RF-27 | `origin::fetch_catalog` | E7 |
| RF-28 | `OriginError::GhMissing` | E9 |
| RF-29 | `OriginError::NotLoggedIn` | E9 |
| RF-30 | `OriginError::NoAccess` | E9 |
| RF-31 | `OriginError::DownloadFailed` | E9 |
| RF-32 | `install::apply` | E10 |
| RF-33 | `install::apply`, `ui::show_report` | E10 |
| RF-34 | `ProjectError::UnsafePath` | E11 |
| RF-35 | `Plan::build` | E6 |
| RF-36 | `origin`, `install::apply` | E4 |
| RF-37 | `ui::show_report` | E5, E6 |
| RF-38 | `home::main_menu` | E13 |
| RF-39 | `home::main_menu` | E13 |
| RF-40 | `home::main_menu` | E13 |
| RF-41 | `home::main_menu` | E14 |
| RNF-1 | Todo el crate | `cargo test` en Linux x86_64 |
| RNF-2 | `main`, `home::main_menu` | E1: tiempo hasta ver el menú, con un `gh` simulado que tarda 5 s |
| RNF-3 | `origin`, `install` | E12: tiempo total con el repositorio real |
| RNF-4 | `origin` | E9: buscar un token ficticio en la salida y en los archivos |
| RNF-5 | `ui`, `cli` | Textos esperados en E1 a E11 y revisión de todas las pantallas |
| RNF-6 | `home`, `ui` | E1 y E3: pantalla virtual de 80 × 24 manejada solo con teclas |

## Estrategia de pruebas

Todas las pruebas ejecutan el binario compilado en un proyecto temporal y observan la pantalla, la salida, el código y los archivos. `cargo test` no necesita red ni sesión.

**Harness (`tests/support/`)**

- **`gh` simulado:** un script que se antepone en el `PATH`. Registra sus argumentos y entrega un archivo `.tar.gz` de prueba o reproduce un fallo con los códigos y mensajes reales observados. El CLI no contiene ningún modo especial para pruebas.
- **Origen de prueba:** genera archivos con la misma forma que los de GitHub, incluidas la cabecera global y la carpeta raíz con el commit.
- **Terminal:** `portable-pty` abre un pseudoterminal de 80 × 24 y `vt100` reconstruye la pantalla. Las esperas se basan en el contenido visible, con un límite de tiempo, no en pausas fijas.
- **Aislamiento:** cada prueba usa su propia carpeta temporal, que se borra al terminar.

**Escenarios**

- **E1 — Menú, instalar todas:** muestra el cerebro y las tres opciones completas, instala todo y mide el arranque.
- **E2 — Salir y cancelar:** «Salir», Esc y Ctrl+C en cada paso y durante la descarga; también el menú sin terminal.
- **E3 — Elegir skills:** orden alfabético, intento sin marcar skills ni herramientas, e instalación de una y de varias.
- **E4 — Comandos y destinos:** desde una subcarpeta de un repositorio git y sin repositorio; `--all`, nombres y cada combinación relevante de `--tools`, incluido OpenCode sin Claude. Compara los archivos byte a byte.
- **E5 — Conflictos en terminal:** aceptar elimina los archivos sobrantes; conservar respeta los conflictos e instala el resto; hay una sola pregunta.
- **E6 — Conflictos en scripts:** falla sin `--yes`, reemplaza con él, no reescribe las skills idénticas y respeta las ajenas.
- **E7 — Listado y actualidad:** `list` ordenado; dos ejecuciones con orígenes distintos muestran cada una el contenido vigente.
- **E8 — Uso incorrecto:** argumentos inválidos, skills desconocidas y herramientas desconocidas o vacías, sin cambios en el proyecto.
- **E9 — Fallos del origen:** sin `gh`, sin sesión, token inválido, sin acceso, sin red, archivo cortado, origen vacío y enlace dentro de una skill.
- **E10 — Fallos de copia:** carpeta `skills/` sin permiso de escritura en un solo destino para provocar un fallo parcial; interrupción y cierre forzoso en varios momentos con skills de muchos archivos. Cada skill debe quedar igual a la anterior o a la nueva.
- **E11 — Rutas inseguras:** enlaces y archivos en cada nivel del destino.
- **E12 — Repositorio real:** marcada como `#[ignore]` y ejecutada con `cargo test -- --ignored`. Requiere red y sesión de `gh`; instala desde el menú todas las skills de `dper94/dper-stack` y mide el tiempo.
- **E13 — Cerebro animado:** los tres colores están presentes y cambian con el dibujo quieto; paleta de 256 colores, `NO_COLOR`, ventana pequeña y cambio de tamaño.
- **E14 — Título escrito:** crece letra a letra con los colores del cerebro, el cursor parpadea al terminar y con `NO_COLOR` aparece completo.

E10 no se puede ejecutar como `root`, porque este ignora los permisos de escritura.

## Archivos a crear o modificar

- `Cargo.toml` y `Cargo.lock` — crear: paquete `dper-stack` (edición 2024, `publish = false`). Dependencias: `inquire`, `crossterm`, `lexopt`, `flate2`, `tar`, `tempfile`, `rustix` y `signal-hook`. Solo para pruebas: `portable-pty` y `vt100`.
- `.gitignore` — crear: excluye `target/` y `.tmp/`.
- `README.md` — crear: requisitos, instalación con `cargo install --path .` y uso.
- `assets/brain.txt` — crear: cerebro en ASCII, incluido en el binario al compilar.
- `src/main.rs` — crear: recorrido, señales y códigos de salida.
- `src/cli.rs` — crear: argumentos y texto de uso.
- `src/origin.rs` — crear: descarga y catálogo.
- `src/project.rs` — crear: raíz, herramientas, destinos y plan.
- `src/install.rs` — crear: copia atómica.
- `src/home.rs` — crear: pantalla principal animada.
- `src/ui.rs` — crear: preguntas, mensajes y resultado.
- `tests/support/mod.rs` — crear: harness.
- `tests/menu.rs`, `tests/commands.rs`, `tests/failures.rs`, `tests/real_origin.rs` — crear: escenarios E1 a E14.

## Riesgos y supuestos

- **Codex y Antigravity pueden activar solas las seis skills manuales.** Su documentación no menciona `disable-model-invocation`. Codex ofrece un equivalente: `allow_implicit_invocation: false` en `agents/openai.yaml`, dentro de cada skill. Para Antigravity no encontré ninguno. La solución para Codex es añadir ese archivo en `dper-stack`; este CLI lo copiará sin cambios.
- **Los mensajes de `gh` pueden cambiar.** Si dejan de incluir el código HTTP, el error se mostraría como fallo de descarga con su detalle, sin dañar el proyecto. E12 no cubre los fallos reales; conviene revisarlos al actualizar `gh`.
- **El intercambio atómico solo se probó en ext4.** En otro sistema de archivos podría no estar disponible; la skill conservaría su versión anterior y se informaría del fallo.
- **Un cierre forzoso puede dejar una carpeta `.dper-stack-*`** en `.claude/` o `.agents/`. No afecta a las skills y se puede borrar a mano. No se limpia de forma automática, porque podría pertenecer a otra ejecución en curso.
- **GitHub puede omitir archivos de la instantánea** si `dper-stack` usa `export-ignore` en `.gitattributes`. Hoy el repositorio no tiene ese archivo.

## Preguntas abiertas

Ninguna. El dueño del proyecto confirmó el 2026-12-18 estos supuestos, asumidos donde el spec no es explícito:

- RF-2 habla solo del menú. Se asume que cancelar `dper-stack install` antes de copiar también termina con código 0.
- RF-15 y RF-2 pueden confundirse en la confirmación. Se asume que «Conservar las mías» instala el resto, mientras que Esc o Ctrl+C cancelan todo.
- El spec no fija el código de salida de una copia interrumpida. Se asume 1.
- La definición de conflicto no menciona los permisos. Se asume que un cambio que solo afecte al permiso de ejecución no cuenta como diferencia, aunque el permiso sí se copia al crear o reemplazar.
