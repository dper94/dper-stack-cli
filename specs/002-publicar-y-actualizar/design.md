# Diseño 002 — Publicar y actualizar el CLI

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Spec:** [spec.md](./spec.md)
- **Depende de:** [diseño 001](../001-instalar-skills/design.md)

## Resumen de la propuesta

Un script, `scripts/publicar.sh`, convierte el código de `main` en una release `vX.Y.Z` con un binario estático y su suma SHA-256. En el CLI, un módulo nuevo, `update`, consulta la última release con `gh api`, compara versiones y reemplaza el programa con un cambio de nombre atómico. La consulta va en un hilo aparte: el menú muestra el resultado cuando llega, y los comandos lo esperan 1 s como máximo. La opción del menú y `dper-stack update` ejecutan el mismo recorrido.

## Contexto técnico

- **Stack y restricciones del spec:** Rust, Linux x86_64, sesión de `gh`, releases del repositorio privado `dper94/dper-stack-cli` y versión declarada solo en `Cargo.toml`.
- **Hallazgos del código existente:**
  - `src/origin.rs` ya llama a `gh api` y clasifica sus fallos (`explain_gh_failure`). Esa parte sirve también para las releases.
  - `src/home.rs` redibuja la pantalla principal cada 80 ms, salvo con `NO_COLOR`, donde espera la siguiente tecla sin límite. Sus opciones son fijas (`MainChoice::ALL`).
  - La pantalla principal ocupa 24 filas: 16 de cerebro, título, pregunta, tres opciones, ayuda y dos líneas en blanco alrededor del título.
  - El `gh` simulado de `tests/support/mod.rs` responde lo mismo a cualquier petición, y `t08_install_all` comprueba que no se llame a `gh` antes de elegir. Ambos deben cambiar.
- **Comprobado el 2026-12-18:**
  - Con `-C target-feature=+crt-static` y el target habitual, el binario ocupa 2,6 MB, no requiere librerías dinámicas y lista las skills reales. No hace falta instalar otro target.
  - `gh api repos/<repo>/releases/latest` responde `HTTP 404` tanto si no hay releases como si no hay acceso al repositorio.
  - `gh release download` responde `release not found` si falta la release, el acceso o la sesión, sin distinguirlos.
  - Un programa en ejecución puede reemplazarse a sí mismo con un cambio de nombre. Si se abre mediante un enlace, se reemplaza el archivo real y el enlace sigue funcionando.

## Visión general

```mermaid
flowchart LR
    script[scripts/publicar.sh] --> rel[(Release: binario y suma)]
    main --> update
    home[home: menú] -. aviso .-> update
    update --> github[github: gh api]
    origin --> github
    github --> rel
```

## Decisiones de diseño

### D1 — Cómo consultar y descargar la release

- **Motiva:** RF-6, RF-13, RF-18, RF-19, RF-21.
- **Opciones:** A) `gh api` para consultar la release y descargar sus archivos por identificador. B) `gh release view` y `gh release download`.
- **Elegida:** A, porque B mezcla en un mismo mensaje la falta de release, de acceso y de sesión, y RF-18 y RF-21 exigen distinguirlas.
- **Consecuencias:** se reutiliza la clasificación de errores actual. Ante un `HTTP 404`, `update` hace una segunda petición a `repos/<repo>` para saber si faltan releases o falta acceso.

### D2 — Compartir la llamada a `gh`

- **Motiva:** RF-18, RNF-5.
- **Opciones:** A) Extraer la llamada y la clasificación de errores de `origin` a un módulo `github`. B) Repetirlas en `update`.
- **Elegida:** A, porque las protecciones (sin preguntas, sin `GH_DEBUG`) y el significado de cada error deben ser iguales en ambos usos.
- **Consecuencias:** `origin` cambia por dentro sin cambiar su comportamiento; lo comprueban los tests del spec 001.

### D3 — Consulta sin bloquear

- **Motiva:** RF-6, RF-9, RF-11, RNF-1, RNF-2, RNF-5.
- **Opciones:** A) Un hilo que envía el resultado por un canal. B) Un proceso separado que guarda el resultado para la siguiente ejecución.
- **Elegida:** A, porque no guarda archivos y el aviso llega en la misma ejecución.
- **Consecuencias:** si el usuario termina antes de la respuesta, esa vez no hay aviso. En `list` e `install` la consulta empieza junto con la descarga, así que la espera extra suele ser nula y nunca supera 1 s. Si la salida de error no es una terminal, ni siquiera se consulta.

### D4 — Dónde mostrar el aviso en el menú

- **Motiva:** RF-7, RF-8, RNF-4.
- **Opciones:** A) Insertar «Actualizar a X» como primera opción y quitar las dos líneas en blanco. B) Insertarla antes de «Salir».
- **Elegida:** A, porque las opciones existentes conservan su fila en pantalla: el título y la pregunta suben una línea, y la opción nueva ocupa el hueco.
- **Consecuencias:** la pantalla sigue ocupando 24 filas. La selección se guarda como opción, no como posición, para que no salte al aparecer otra encima.

### D5 — Cómo reemplazar el programa

- **Motiva:** RF-13, RF-16, RF-17, RF-20.
- **Opciones:** A) Descargar y comprobar en memoria, escribir un temporal en la misma carpeta y renombrarlo sobre el programa. B) Escribir directamente sobre el programa. C) Ejecutar `cargo install`.
- **Elegida:** A, porque el cambio de nombre es una sola operación: siempre hay un programa completo en su sitio. B deja archivos a medias y C exige Rust.
- **Consecuencias:** hace falta permiso de escritura en la carpeta, no solo en el archivo. `cargo` seguirá creyendo que está instalada la versión anterior, lo que no afecta al uso.

### D6 — Binario sin dependencias

- **Motiva:** RF-2, RNF-3.
- **Opciones:** A) Target actual con `crt-static`. B) Target `x86_64-unknown-linux-musl`.
- **Elegida:** A, porque está probado con este código, no añade otro target y usa la misma biblioteca de C con la que se ejecutan los tests.
- **Consecuencias:** la opción se activa solo en el script de publicación; `cargo build` y `cargo install` no cambian.

### D7 — Comprobar la suma SHA-256

- **Motiva:** RF-16.
- **Opciones:** A) Añadir la dependencia `sha2`. B) Ejecutar `sha256sum`.
- **Elegida:** A, porque no depende de otra herramienta del equipo y compara los bytes en memoria antes de escribir nada.
- **Consecuencias:** una dependencia directa más, de uso muy extendido.

### D8 — Dónde se publica

- **Motiva:** RF-1 a RF-5.
- **Opciones:** A) Un script en el equipo del responsable. B) GitHub Actions al subir una etiqueta. C) `cargo install --git` en cada equipo, sin binarios.
- **Elegida:** A, por decisión del dueño el 2026-12-18. B se intentó antes: GitHub no lanzó ninguna ejecución y la cuenta muestra Actions bloqueado; no se llegó a confirmar la causa. C exige Rust en cada equipo y tener acceso de git al repositorio.
- **Consecuencias:** no depende de la facturación. El binario sale del equipo del responsable, no de uno limpio; a cambio, el script exige que el código sea el de `main` y compila en una carpeta nueva.

## Componentes e interfaces

### `scripts/publicar.sh`

- **Responsabilidad:** publicar la versión que declara `Cargo.toml`.
- **Interfaz pública:** se ejecuta sin argumentos y termina con código 0 solo si ha publicado. Publica dos archivos: `dper-stack-x86_64-linux` y `dper-stack-x86_64-linux.sha256`, este con el formato de `sha256sum`.
- **Pasos, en orden; el primero que falla detiene el resto:**
  1. Leer la versión de `Cargo.toml`.
  2. Comprobar que no hay cambios sin guardar, que el commit es el de `main` en GitHub y que la etiqueta no existe.
  3. Ejecutar `cargo test --locked`.
  4. Compilar en modo estático, con `--locked` y en una carpeta temporal.
  5. Comprobar que el binario no requiere librerías y que `--version` responde con la versión esperada.
  6. Calcular la suma y crear la release y su etiqueta en ese commit, con `gh release create --target`.
- **Depende de:** `cargo`, `git`, `readelf`, `sha256sum` y la sesión de `gh`.
- **Oculta:** las opciones de compilación y los nombres de los archivos.

### `github`

- **Responsabilidad:** hacer peticiones a GitHub con la sesión de `gh` y explicar por qué fallan.
- **Interfaz pública:**

```rust
pub enum GhError {
    Missing,                        // no se encuentra `gh`
    NotLoggedIn,                    // código 4 o HTTP 401
    Forbidden { detail: String },   // HTTP 403
    NotFound { detail: String },    // HTTP 404
    Failed { detail: String },      // red y demás fallos
}

pub fn api(path: &str, options: &[&str]) -> Result<Vec<u8>, GhError>;
```

- **Depende de:** `gh` como proceso externo.
- **Oculta:** el entorno con el que se ejecuta `gh` y la interpretación de su código y su salida de error.

### `update`

- **Responsabilidad:** saber si hay una versión nueva e instalarla.
- **Interfaz pública:**

```rust
pub const REPOSITORY: &str = "dper94/dper-stack-cli";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version { major: u64, minor: u64, patch: u64 }
impl Version {
    pub fn installed() -> Self;                 // versión de Cargo.toml al compilar
    fn from_tag(tag: &str) -> Option<Self>;     // exige la forma vX.Y.Z
}

/// Consulta en segundo plano. Un fallo equivale a que no haya versión nueva.
pub struct Check { /* receptor del hilo */ }
pub enum CheckStatus { Pending, Finished(Option<Version>) }
impl Check {
    pub fn start() -> Self;
    pub fn poll(&mut self) -> CheckStatus;
    pub fn wait(self, limit: Duration) -> Option<Version>;
}

pub struct Release { pub version: Version, /* identificadores de los archivos */ }
pub fn latest_release() -> Result<Release, UpdateError>;
pub fn replace_program(release: &Release, interrupted: &AtomicBool)
    -> Result<Replacement, UpdateError>;

pub enum Replacement { Done, Interrupted }

pub enum UpdateError {
    Github(GhError),
    NoReleases,
    IncompleteRelease { version: Version },
    UnreadableRelease { detail: String },
    CorruptDownload,
    CannotReplace { path: PathBuf, source: io::Error },
}
```

- **Depende de:** `github`, `sha2` y `tempfile`.
- **Oculta:** la forma de la respuesta de GitHub, los nombres de los archivos, la comprobación de la suma, la ubicación del programa y la copia de sus permisos. `gh api --jq` reduce la respuesta a líneas de texto, así que no hace falta una librería de JSON.

### Cambios en componentes existentes

- **`cli`:** `Command` gana `Update` y `Version` (`--version` y `-V`). `update` no admite argumentos. El texto de uso incluye ambos.
- **`home`:** `main_menu(check: Check) -> Result<MainChoice, Stop>`. `MainChoice` gana `Update(Version)`. Mientras la consulta está pendiente, el bucle usa siempre la espera de 80 ms, también con `NO_COLOR`; al terminar, vuelve a su comportamiento actual.
- **`origin`:** usa `github::api`. `OriginError` sustituye sus variantes de `gh` por `Github(GhError)`.
- **`ui`:** un solo texto por cada `GhError`, con el repositorio como parámetro. Añade `show_version`, `show_update_notice`, `show_updated` y `show_up_to_date`.
- **`main`:** lanza la consulta en el menú, y en `list` e `install` si la salida de error es una terminal. `run_update` atiende tanto el comando como la opción del menú.

## Flujos clave

**Menú**

1. `main` inicia la consulta y abre la pantalla principal sin esperar.
2. Cuando la consulta termina con una versión nueva, aparecen «Hay una versión nueva: 0.2.0 (tienes la 0.1.0)» y la opción «Actualizar a 0.2.0». La opción seleccionada no cambia.
3. Si se elige actualizar, se sigue el recorrido de `dper-stack update`.

**`list` e `install`**

1. La consulta empieza a la vez que la descarga de skills.
2. El comando hace su trabajo y muestra su resultado.
3. Si terminó bien, espera la consulta 1 s como máximo y, si procede, escribe el aviso en la salida de error.

**`dper-stack update`**

1. Consultar la última release. Si no es posterior a la instalada, informar y terminar con código 0.
2. Descargar en memoria la suma y el binario, y comprobar que coinciden.
3. Escribir el binario en un temporal `.dper-stack-*` junto al programa, con sus mismos permisos.
4. Si se pulsó Ctrl+C, borrar el temporal y terminar sin cambios. Si no, renombrarlo sobre el programa.
5. Mostrar la versión anterior y la nueva, y pedir que se vuelva a abrir.

## Manejo de errores

En el CLI, los casos de `dper-stack update` terminan con código 1 y conservan el programa actual, salvo que se indique otro código. En la consulta en segundo plano, todos ellos equivalen a «sin aviso» (RF-11).

| Condición | Comportamiento | Requisito |
| --- | --- | --- |
| Fallan los tests o la compilación | El script indica el paso y termina antes de llamar a `gh` | RF-3 |
| Hay cambios sin guardar, el commit no es el de `main` o el binario responde otra versión | El script indica el motivo y no publica | RF-4 |
| Ya existe la etiqueta | El script lo indica y no publica | RF-5 |
| La consulta falla o tarda más de lo permitido | No hay aviso, error ni cambio de código | RF-11 |
| Ya está la última versión o una posterior | Lo informa con la versión instalada, código 0 | RF-15 |
| La suma no coincide o no es válida | Informa de que la descarga no es válida | RF-16 |
| Sin permiso para escribir en la carpeta del programa | Muestra la ruta del programa y el motivo | RF-17 |
| No se encuentra `gh` | Indica que hay que instalarlo | RF-18 |
| `gh` sin sesión válida | Indica ejecutar `gh auth login` | RF-18 |
| `HTTP 403`, o `HTTP 404` también al consultar el repositorio | Nombra el repositorio e indica revisar el acceso | RF-18 |
| Falla la red durante la consulta o la descarga | Informa del fallo con el detalle de `gh` | RF-19 |
| La release no tiene el binario o la suma | Indica que la versión está incompleta | RF-19 |
| La etiqueta de la última release no tiene la forma esperada | Informa de que no se reconoce la versión | RF-19 |
| Ctrl+C antes de reemplazar | Borra el temporal y termina sin cambios, código 0 | RF-20 |
| `HTTP 404` en la release, con acceso al repositorio | Informa de que aún no hay versiones publicadas | RF-21 |
| Argumentos de más en `update` | Muestra el uso correcto | RF-13 |

## Compatibilidad y migración

- La versión de `Cargo.toml` pasa de `0.1.0` a `0.2.0`. Quien tenga la 0.1.0 debe instalar la 0.2.0 a mano una vez, con el comando del `README` o con `cargo install`.
- `list` mantiene intacta su salida estándar.
- Si conviven `~/.cargo/bin/dper-stack` y `~/.local/bin/dper-stack`, se ejecuta y se actualiza el primero del `PATH`. El `README` indica cómo comprobar cuál es y cómo quitar el otro.

## Trazabilidad

Los escenarios E1 a E10 y las comprobaciones P1 y P2 se describen en «Estrategia de pruebas».

| Requisito | Cubierto por | Verificación E2E o medición |
| --- | --- | --- |
| RF-1 | `publicar.sh` | E9 |
| RF-2 | `publicar.sh` | E9, P1 |
| RF-3 | `publicar.sh` | E10 |
| RF-4 | `publicar.sh` | E10 |
| RF-5 | `publicar.sh` | E10 |
| RF-6 | `update::Check`, `home` | E2 |
| RF-7 | `home` | E2 |
| RF-8 | `home`, `MainChoice::Update` | E2 |
| RF-9 | `main`, `ui::show_update_notice` | E3 |
| RF-10 | `main` | E3 |
| RF-11 | `update::Check` | E4 |
| RF-12 | `Version`, `update::Check` | E4 |
| RF-13 | `update::replace_program` | E5 |
| RF-14 | `ui::show_updated` | E5 |
| RF-15 | `main`, `ui::show_up_to_date` | E6 |
| RF-16 | `update::replace_program` | E7 |
| RF-17 | `UpdateError::CannotReplace` | E7 |
| RF-18 | `GhError`, `update::latest_release` | E7 |
| RF-19 | `UpdateError` | E7 |
| RF-20 | `update::replace_program` | E8 |
| RF-21 | `UpdateError::NoReleases` | E7 |
| RF-22 | `README.md` | P2 |
| RF-23 | `README.md` | P2 |
| RF-24 | `cli`, `ui::show_version` | E1 |
| RF-25 | `main` | E2, E3: el programa no cambia tras mostrar el aviso |
| RNF-1 | `update::Check`, `home` | E2: tiempo hasta ver el menú, con una consulta que tarda 5 s |
| RNF-2 | `update::Check::wait` | E3: duración con una consulta que no responde |
| RNF-3 | `publicar.sh` | E9, P1: librerías requeridas y arranque en un sistema sin ellas |
| RNF-4 | `home` | E2: pantalla virtual de 80 × 24 |
| RNF-5 | `github`, `update` | E3, E7: token ficticio y archivos creados |
| RNF-6 | `ui`, `home`, `cli` | Textos esperados en E1 a E8 |

## Estrategia de pruebas

**Automatizadas, con `cargo test`**

Se mantiene el harness del spec 001. El `gh` simulado pasa a responder según la ruta que se le pide: skills, última release, archivos de la release o datos del repositorio. Por defecto no hay una versión nueva, para que los tests actuales no cambien de resultado. Cada test que actualiza copia el binario a su carpeta temporal y ejecuta esa copia, de modo que nunca se reemplaza el compilado. El binario «nuevo» es un script que imprime su versión.

- **E1 — Versión:** `--version` responde sin llamar a `gh`.
- **E2 — Aviso en el menú:** llega tarde, mantiene la opción seleccionada y las filas de las demás, cabe en 80 × 24 con el cerebro y también aparece con `NO_COLOR`. Elegir otra opción funciona antes y después del aviso, y elegir «Actualizar» reemplaza el programa.
- **E3 — Aviso en comandos:** aparece en una terminal, no altera la salida estándar, no aparece ni se consulta sin terminal, y una consulta bloqueada añade 1 s como máximo.
- **E4 — Sin aviso:** consulta fallida, versión igual y versión anterior. Comprueba también que `v0.10.0` se considera posterior a `0.2.0`.
- **E5 — Actualizar:** reemplaza el programa en su ubicación y conserva sus permisos, también al abrirlo mediante un enlace.
- **E6 — Ya actualizado:** versión igual o posterior, sin tocar el programa.
- **E7 — Fallos al actualizar:** todos los de la tabla de errores, con el programa intacto.
- **E8 — Interrupción:** Ctrl+C y cierre forzoso en varios momentos; el programa siempre es el anterior o el nuevo, completo y ejecutable.

`t08_install_all` deja de exigir que no se llame a `gh` antes de elegir y pasa a exigir que no se descarguen las skills.

- **E9 — Publicación:** el script real publica un proyecto mínimo, con un `main` remoto en una carpeta y un `gh` que guarda los archivos. Comprueba el commit, la suma y que el binario arranca en un sistema sin librerías (`bwrap`).
- **E10 — Publicación rechazada:** cambios sin guardar, commit que no está en `main`, versión incorrecta, test que falla, compilación que falla y versión repetida. En ninguno se llama a `gh`.

**Con el GitHub real**

Solo leen el repositorio. La publicación de cada versión la lanza el dueño o la autoriza.

- **P1 — Versión publicada:** descargar la última release y comprobar sus dos archivos, la suma, la versión y que arranca sin librerías.
- **P2 — Recorrido real:** instalar la 0.2.0 con el comando del `README`. Después, compilar en una carpeta temporal este mismo código con la versión `0.1.9`, ver el aviso y actualizarlo a la 0.2.0 real.

## Archivos a crear o modificar

- `scripts/publicar.sh` — crear: publicación.
- `src/github.rs` — crear: llamadas a `gh` y sus errores.
- `src/update.rs` — crear: consulta, versiones y reemplazo.
- `src/origin.rs` — modificar: usar `github`.
- `src/cli.rs` — modificar: `update` y `--version`.
- `src/home.rs` — modificar: aviso y opción de actualizar.
- `src/ui.rs` — modificar: mensajes nuevos y errores de `gh` compartidos.
- `src/main.rs` — modificar: consulta en segundo plano y recorrido de actualización.
- `Cargo.toml` y `Cargo.lock` — modificar: versión `0.2.0` y dependencia `sha2`.
- `tests/support/mod.rs` — modificar: `gh` simulado por rutas y copia del programa.
- `tests/update.rs` — crear: escenarios E1 a E8.
- `tests/release.rs` — crear: E9, E10 y las comprobaciones con GitHub.
- `tests/menu.rs` — modificar: comprobación de `t08_install_all`.
- `README.md` — modificar: instalación con `gh`, `PATH`, actualización y publicación.

## Riesgos y supuestos

- **Los tests miden tiempos,** como los 500 ms del menú. Si el equipo está muy cargado, pueden impedir una publicación; basta con repetirla.
- **La creación de la release no es atómica.** `gh` crea un borrador, sube los archivos y después lo publica. Si se corta a medias queda un borrador, que nadie recibe como última versión pero que hay que borrar a mano antes de reintentar.
- **Un cierre forzoso durante la actualización** puede dejar un temporal `.dper-stack-*` junto al programa. No afecta al uso y se puede borrar.
- **La consulta puede seguir unos instantes tras cerrar el menú,** porque `gh` es otro proceso. Termina solo y no escribe nada.
- **La suma no protege frente a una cuenta comprometida,** como ya indica el spec.

## Preguntas abiertas

Ninguna. El dueño del proyecto confirmó el 2026-12-18 estos supuestos, donde el spec no es explícito:

- El spec no fija el código de salida al interrumpir una actualización. Se asume 0 con el mensaje «No se ha cambiado nada», como al cancelar en el spec 001.
- RF-9 habla de los comandos. Se asume que, al instalar desde el menú, el aviso no se repite al final.
- La opción del menú vuelve a consultar la última versión al elegirla. Si entre tanto se publicó otra, se instala la más reciente, aunque el texto mostrara la anterior.
