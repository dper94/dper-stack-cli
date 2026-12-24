# Diseño 004 — Distribución pública sin `gh`

- **Estado:** Aprobado
- **Fecha:** 2026-12-24
- **Spec:** [spec.md](./spec.md)
- **Depende de:** diseños [001](../001-instalar-skills/design.md), [002](../002-publicar-y-actualizar/design.md) y [003](../003-gestionar-skills-instaladas/design.md)

## Resumen de la propuesta

El módulo `github` deja de ejecutar `gh api` y pasa a ejecutar `curl` contra las URL públicas de `github.com`, sin credenciales. El resto del CLI conserva su estructura: solo cambian las URL que piden `origin` y `update`, y los mensajes de error. Un script nuevo, `install.sh`, descarga la última release, comprueba su suma, la coloca con un cambio de nombre atómico y ajusta el `PATH`. El cambio de visibilidad es un procedimiento manual que se hace una sola vez, con un análisis previo y una confirmación expresa.

## Contexto técnico

- **Stack y restricciones del spec:** Rust, `install.sh` para `sh`, releases creadas con `scripts/publish.sh` y `gh`, versión `0.7.0`, mismos nombres de archivo en la release y ningún uso de `api.github.com`.
- **Hallazgos del código existente:**
  - `src/github.rs` es el único módulo que ejecuta `gh`. Lo usan `src/origin.rs` (skills) y `src/update.rs` (releases).
  - `src/ui.rs` traduce sus errores en `explain_github` y `explain_connection`.
  - `origin::read_catalog` ignora el nombre de la carpeta raíz del archivo comprimido y los archivos sueltos de la raíz, salvo `AGENTS.md`. Añadir `LICENSE` a `dper-stack` no afecta al catálogo.
  - `update::replace_program` ya descarga en memoria, comprueba la suma y reemplaza el programa de forma atómica.
  - `tests/support/mod.rs` simula `gh` con un script situado en el `PATH` del test, que registra cada llamada.
- **Comprobado el 2026-12-24:**
  - `https://github.com/<repo>/releases/latest` responde `302` hacia `/releases/tag/<etiqueta>`; sin releases, hacia `/releases`; si el repositorio no existe o es privado, `404`. Tarda unos 0,15 s.
  - `https://github.com/<repo>/archive/HEAD.tar.gz` redirige a la rama principal en `codeload.github.com`.
  - Con `--proto =https`, `curl` rechaza las URL `http` con código 1.
  - `dash` y `bash` no ejecutan nada de un script encerrado en `{ … }` si se corta en cualquier punto anterior a la llave final. Se probaron todos los cortes de un script de ejemplo.
  - `gh repo edit` permite cambiar la visibilidad y activar la detección de secretos y el bloqueo de push.

## Visión general

```mermaid
flowchart LR
    usuario -->|curl y sh| inst[install.sh]
    inst --> rel[(Releases públicas)]
    origin --> github[github: curl]
    update --> github
    github --> rel
    github --> skills[(dper94/dper-stack)]
    publish[publish.sh: gh] --> rel
```

## Decisiones de diseño

### D1 — Cómo descarga el CLI

- **Motiva:** RF-19, RF-20, RNF-3, RNF-5, RNF-8.
- **Opciones:** A) Ejecutar `curl`. B) Añadir una librería HTTP con TLS, como `ureq`.
- **Elegida:** A, por decisión del dueño. El comando de instalación ya exige `curl`, el binario no gana dependencias y el código se sustituirá por `fetch` al migrar a Bun. B añade una pila TLS y habría que comprobar que la resolución de nombres funciona desde un binario estático con glibc.
- **Consecuencias:** `curl` 7.63 o posterior pasa a ser un requisito de uso y aparece un error nuevo, «falta curl». Se respetan las variables de proxy del entorno, pero no `~/.curlrc`.

### D2 — Qué URL se usan

- **Motiva:** RF-19, RF-20, RNF-2, RNF-6.
- **Opciones:** A) Las URL públicas de `github.com`. B) La API de GitHub sin sesión.
- **Elegida:** A, porque el spec descarta la API por su límite de peticiones por hora.
- **Consecuencias:** la última versión se lee de la redirección de `/releases/latest`, un comportamiento observable pero menos formal que la API. Los archivos se descargan por etiqueta, para que el binario y su suma sean siempre de la misma versión.

### D3 — Cómo se evita ejecutar un instalador cortado

- **Motiva:** RF-9.
- **Opciones:** A) Encerrar todo el script en un bloque `{ … }`. B) Definir funciones y llamar a `main` en la última línea.
- **Elegida:** A, porque un corte siempre produce un error de sintaxis. Con B, un corte en la última línea podría ejecutar otro comando cuyo nombre fuera un prefijo de `main`.
- **Consecuencias:** el script no empieza hasta que se ha recibido entero.

### D4 — Dónde se prepara el binario

- **Motiva:** RF-3, RF-7, RF-8.
- **Opciones:** A) Un temporal en `~/.local/bin`, renombrado al final. B) Un temporal en `/tmp`, movido al final.
- **Elegida:** A, porque dentro del mismo sistema de archivos el cambio de nombre es una sola operación. Entre sistemas distintos, `mv` copia y puede dejar un archivo a medias.
- **Consecuencias:** la carpeta puede quedar creada aunque falle la descarga. Un cierre forzoso puede dejar un temporal `.dper-stack-*`, igual que en `dper-stack update`.

### D5 — Cómo se amplía el `PATH`

- **Motiva:** RF-12 a RF-17, RNF-4.
- **Opciones:** A) Añadir una línea fija al archivo de cada shell y buscarla literalmente antes. B) Crear un archivo `env` propio y cargarlo desde la configuración.
- **Elegida:** A, porque modifica un solo archivo y se deshace borrando una línea.
- **Consecuencias:** si el usuario edita la línea, otra ejecución puede volver a añadirla mientras la carpeta no esté en el `PATH`. La línea se escribe al final y antepone la carpeta, de modo que esta copia tiene prioridad en las terminales nuevas.

### D6 — Cómo se hacen públicos los repositorios

- **Motiva:** RF-23 a RF-30.
- **Opciones:** A) Un procedimiento manual documentado aquí, con `gh`. B) Un script versionado.
- **Elegida:** A, porque ocurre una sola vez y exige una decisión humana en medio.
- **Consecuencias:** no hay código que mantener. La evidencia se guarda en `.tmp/e2e-proof/004/`, fuera de git.

### D7 — Cómo se protege `main`

- **Motiva:** RF-29, RF-30.
- **Opciones:** A) Un ruleset sin excepciones. B) La protección de rama clásica.
- **Elegida:** A, porque reúne las tres reglas en una petición y, sin una lista de excepciones, también obliga al dueño.
- **Consecuencias:** se exige un PR con 0 aprobaciones, para que una sola persona pueda fusionar. Las etiquetas quedan fuera de la regla y `publish.sh` sigue funcionando.

### D8 — Cómo se prueba sin red

- **Motiva:** criterios de finalización, RF-37.
- **Opciones:** A) Un `curl` simulado en el `PATH`, como el `gh` actual. B) Un servidor HTTPS local con su propio certificado.
- **Elegida:** A, porque conserva el harness y no añade dependencias ni una opción oculta para cambiar de servidor.
- **Consecuencias:** el `curl` simulado debe imitar los códigos de salida y el formato de estado del real. Los recorridos con GitHub real comprueban esa parte.

## Componentes e interfaces

### `github`

- **Responsabilidad:** pedir recursos públicos a GitHub por HTTPS y explicar por qué fallan.
- **Interfaz pública:**

```rust
pub enum GithubError {
    CurlMissing,
    Unreachable { detail: String },
    Rejected { status: u16 },
}

pub fn download(url: &str) -> Result<Vec<u8>, GithubError>;
pub fn redirect_target(url: &str) -> Result<Option<String>, GithubError>;
```

- **Depende de:** `curl` como proceso externo.
- **Oculta:** las opciones de `curl`, sus códigos de salida y la lectura del estado HTTP.
- **Comportamiento:**
  - Opciones comunes: `--disable` en primer lugar, `--silent`, `--show-error`, `--proto =https`, `--proto-redir =https` y `--connect-timeout 10`. La URL va siempre al final, tras `--url`.
  - `download` sigue redirecciones y corta si no recibe datos durante 30 s (`--speed-limit 1 --speed-time 30`). El cuerpo sale por la salida estándar y el estado por la de error, con `--write-out '%{stderr}%{http_code}'`.
  - `redirect_target` no sigue la redirección y tarda 15 s como máximo (`--max-time 15`). Devuelve `Some` con el destino de una respuesta `3xx` y `None` con una `2xx`.
  - Un código de salida distinto de 0 es `Unreachable`, con la primera línea de error de `curl`. Un estado `4xx` o `5xx` es `Rejected`.

### `origin`

- **Cambio:** `download_snapshot` pide `https://github.com/dper94/dper-stack/archive/HEAD.tar.gz` con `github::download`. `fetch_catalog` y `OriginError` conservan su forma, con `Github(GithubError)`.

### `update`

- **Cambio:** `latest_release` lee la etiqueta de `redirect_target` y ya no necesita identificadores de archivos:

```rust
pub struct Release {
    pub version: Version,
}
```

- **Respuesta de `/releases/latest`:**
  - Destino `…/releases/tag/<etiqueta>`: versión publicada; si la etiqueta no es `vX.Y.Z`, `UnreadableRelease`.
  - Destino `…/releases`: `NoReleases`.
  - Cualquier otro destino, o ninguno: `UnreadableRelease`.
- **Descarga:** `https://github.com/dper94/dper-stack-cli/releases/download/v<versión>/<archivo>`. Un `404` en cualquiera de los dos archivos es `IncompleteRelease`.
- **Sin cambios:** `find_newer`, `replace_program` y la comprobación de la suma.

### `ui`

- **Cambio:** `explain_github` cubre las tres variantes de `GithubError`:

| Variante | Mensaje |
| --- | --- |
| `CurlMissing` | «hace falta curl. Instálalo con el gestor de paquetes de tu sistema y vuelve a intentarlo.» |
| `Unreachable` | «no se pudo conectar con GitHub. Revisa tu conexión y vuelve a intentarlo.», con el detalle de `curl` |
| `Rejected` | «GitHub respondió con el código `<estado>` al consultar `<repositorio>`.» |

- Se mantienen delante los textos actuales que dicen qué se intentaba: «no se pudieron descargar» y «no se pudo obtener la última versión».

### `install.sh`

- **Responsabilidad:** dejar la última versión lista para ejecutarse.
- **Interfaz pública:** se ejecuta sin argumentos, desde una tubería o como archivo. Lee `HOME`, `PATH`, `SHELL`, `ZDOTDIR`, `XDG_CONFIG_HOME` y `DPER_STACK_NO_MODIFY_PATH`. Los resultados van a la salida estándar, y los avisos y errores a la de error.
- **Depende de:** `curl`, `sha256sum`, `mktemp`, `mkdir`, `chmod`, `mv`, `rm`, `grep`, `tail` y `uname`.
- **Oculta:** las URL, los nombres de los archivos de la release y la línea que añade a cada shell.
- **Restricciones:** sin comentarios, como pide `AGENTS.md`, y con las mismas opciones de seguridad de `curl` que `github`.
- **Configuración por shell:**

| Shell | Archivo | Línea |
| --- | --- | --- |
| bash | `~/.bashrc` | `export PATH="$HOME/.local/bin:$PATH"` |
| zsh | `${ZDOTDIR:-$HOME}/.zshrc` | `export PATH="$HOME/.local/bin:$PATH"` |
| fish | `${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish` | `set -gx PATH "$HOME/.local/bin" $PATH` |

### `README.md`

- **Cambio:** «Instalación» con el comando de una línea y la plataforma, qué archivos se modifican y cómo evitarlo; «Actualización», «Desinstalación» y nota para la `0.6.0`. En «Requisitos», `curl` sustituye a `gh`. «Desarrollo» aclara que `gh` solo hace falta para publicar.

## Flujos clave

**Instalación**

1. Comprobar la plataforma y después las herramientas. Nada se escribe antes de este punto.
2. Leer la etiqueta de la última versión y validar que tenga la forma `vX.Y.Z`.
3. Crear `~/.local/bin` si falta y, dentro, un temporal que se borra al salir, también con Ctrl+C.
4. Descargar la suma y el binario de esa etiqueta, y compararlos.
5. Dar permiso de ejecución al temporal y renombrarlo sobre `~/.local/bin/dper-stack`. Si ahí hay una carpeta, terminar con error.
6. Mostrar la versión y la ruta.
7. Ajustar el `PATH` según el flujo siguiente.

**`PATH`**

1. Si la carpeta ya está en el `PATH`, comprobar qué copia encuentra `command -v dper-stack` y avisar si es otra. Fin.
2. Si `DPER_STACK_NO_MODIFY_PATH` es `1` o la shell no es compatible, mostrar qué hay que añadir y avisar si se ejecutaría otra copia. Fin.
3. Si el archivo ya contiene la línea exacta, indicar que se abra otra terminal. Fin.
4. Añadir la línea al final, precedida de un salto si el archivo no termina en uno. Mostrar el archivo e indicar que se abra otra terminal.
5. Si no se pudo escribir, mostrar qué hay que añadir y terminar con código 0.

**Cambio de visibilidad**

1. Fusionar los PR de ambos repositorios, con `LICENSE` incluido.
2. Clonar cada repositorio con `--mirror`, que incluye las referencias de los PR, y ejecutar `betterleaks git .`. En una copia normal, ejecutar `betterleaks fs .`. Revisar también los textos de los PR y de las releases.
3. Guardar la evidencia y mostrar el resultado al responsable. Con un secreto real, detenerse.
4. Pedir confirmación expresa. Sin ella, no se sigue.
5. En cada repositorio, ejecutar `gh repo edit --visibility public --accept-visibility-change-consequences`.
6. Activar la detección de secretos y después el bloqueo de push con `gh repo edit`.
7. Crear el ruleset de `main` con `gh api repos/<repo>/rulesets`: reglas `pull_request` (0 aprobaciones), `deletion` y `non_fast_forward`, sobre `~DEFAULT_BRANCH`, activo y sin excepciones.
8. Leer el estado final de ambos repositorios y guardarlo como evidencia.
9. Publicar la `0.7.0` con `scripts/publish.sh` y ejecutar los recorridos con GitHub real.

## Manejo de errores

Salvo que se indique otra cosa, el código de salida es 1 y el proyecto y el programa quedan como estaban.

| Condición | Comportamiento | Requisito |
| --- | --- | --- |
| Suma incorrecta en el instalador | Informa de que la descarga no es válida y borra el temporal | RF-3 |
| Sistema o arquitectura no admitidos | Muestra lo detectado y «Linux x86_64»; no escribe nada | RF-4 |
| Falta una herramienta del instalador | La nombra; no escribe nada | RF-5 |
| Falla la descarga o falta un archivo en la release | Informa del fallo y borra el temporal | RF-6 |
| No se puede escribir en `~/.local/bin`, o el destino es una carpeta | Muestra la ruta y el motivo | RF-7 |
| Ctrl+C durante la instalación | Borra el temporal y conserva lo anterior; código 130 | RF-8 |
| Instalador cortado | Error de sintaxis de `sh`; no ejecuta nada | RF-9 |
| Shell no compatible | Muestra la carpeta que hay que añadir; código 0 | RF-15 |
| No se puede escribir el archivo de configuración | Conserva el programa y muestra la línea; código 0 | RF-17 |
| Otra copia tiene prioridad | Muestra su ruta y advierte; código 0 | RF-18 |
| Sin conexión, tiempo agotado o certificado no válido en el CLI | Mensaje de `Unreachable` | RF-21 |
| GitHub responde `4xx` o `5xx` al CLI | Mensaje de `Rejected` | RF-22 |
| Falta `curl` al usar el CLI | Mensaje de `CurlMissing` | RF-19, RF-20 |
| `404` en un archivo de la release | «La versión X está incompleta», como hoy | RF-37 |
| Falla una consulta automática | Sin aviso, error ni cambio de código | RF-37 |
| El análisis encuentra un secreto real | Ambos repositorios siguen privados | RF-24 |

## Compatibilidad y migración

- La versión pasa a `0.7.0`, con los archivos `dper-stack-x86_64-linux` y `dper-stack-x86_64-linux.sha256`.
- Una copia `0.6.0` se actualiza con su propio código, que usa `gh` y busca esos nombres. Después ya no necesita `gh`.
- Si `~/.local/bin/dper-stack` es un enlace, el instalador reemplaza el enlace, no su destino. `dper-stack update` sigue actualizando el destino.
- El `README` nuevo se fusiona antes del cambio de visibilidad. Entre ese cambio y la publicación de la `0.7.0`, el instalador ofrecería la `0.6.0`; ambos pasos se hacen seguidos.

## Trazabilidad

Los escenarios E1 a E10, R1 a R3 y V1 se describen en «Estrategia de pruebas».

| Requisito | Cubierto por | Verificación E2E o medición |
| --- | --- | --- |
| RF-1 | `install.sh` | E1, R1 |
| RF-2 | `install.sh` | E1 |
| RF-3 | `install.sh` | E2 |
| RF-4 | `install.sh` | E2 |
| RF-5 | `install.sh` | E2 |
| RF-6 | `install.sh` | E2 |
| RF-7 | `install.sh` | E2 |
| RF-8 | `install.sh` | E3 |
| RF-9 | `install.sh` | E3 |
| RF-10 | `install.sh` | E1 |
| RF-11 | `install.sh` | E1 |
| RF-12 | `install.sh` | E4 |
| RF-13 | `install.sh` | E4 |
| RF-14 | `install.sh` | E4 |
| RF-15 | `install.sh` | E5 |
| RF-16 | `install.sh` | E5 |
| RF-17 | `install.sh` | E5 |
| RF-18 | `install.sh` | E5 |
| RF-19 | `origin`, `github` | E6, R2 |
| RF-20 | `update`, `github` | E6, R2 |
| RF-21 | `GithubError::Unreachable`, `ui` | E7 |
| RF-22 | `GithubError::Rejected`, `ui` | E7 |
| RF-23 | Cambio de visibilidad, paso 2 | V1 |
| RF-24 | Cambio de visibilidad, paso 3 | V1 |
| RF-25 | Cambio de visibilidad, paso 4 | V1 |
| RF-26 | Cambio de visibilidad, paso 5 | V1 |
| RF-27 | `LICENSE` en ambos repositorios | V1 |
| RF-28 | Cambio de visibilidad, paso 6 | V1 |
| RF-29 | Cambio de visibilidad, paso 7 | V1 |
| RF-30 | Cambio de visibilidad, paso 7 | V1 |
| RF-31 | `README.md` | E9, R1 |
| RF-32 | `README.md` | E9 |
| RF-33 | `README.md` | E9 |
| RF-34 | `README.md` | E9 |
| RF-35 | `README.md` | E9 |
| RF-36 | `README.md`, `AGENTS.md` | E9 |
| RF-37 | Todo el CLI | E8 |
| RF-38 | `scripts/publish.sh` | E10, R3 |
| RNF-1 | `install.sh` | R1: duración |
| RNF-2 | `github`, `update::Check` | E8: límites de tiempo actuales; R2: instalación en menos de 15 s |
| RNF-3 | `github`, `install.sh` | E6: opciones de cada llamada registrada |
| RNF-4 | `install.sh` | E1, E4: comparación de `HOME` antes y después; sin `sudo` en el script |
| RNF-5 | `github`, `install.sh` | E6: argumentos registrados y token ficticio |
| RNF-6 | `github`, `install.sh` | E6: URL registradas |
| RNF-7 | `install.sh` | E1 a E5 con `dash` y con `bash` |
| RNF-8 | `scripts/publish.sh` | E10, R3: librerías requeridas |
| RNF-9 | `install.sh`, `ui` | Textos esperados en E1 a E7 |

## Estrategia de pruebas

**Automatizadas, con `cargo test`**

Se mantiene el harness de `tests/support/mod.rs`: carpeta temporal por test, entorno vacío, terminal virtual y evidencia en `.tmp/e2e-proof/004/`. El `gh` simulado se sustituye por un `curl` simulado que registra sus argumentos y responde según la URL: `install.sh`, última versión, archivos de la release o skills. Las variantes de fallo usan los códigos de salida reales de `curl`: 6 sin red, 18 descarga cortada y 28 tiempo agotado. No hay base de datos ni servicios que arrancar.

- **E1 — Instalar:** ejecuta el comando extraído del `README`, en un `HOME` vacío y sobre una copia anterior. Comprueba el contenido, los permisos, el mensaje final y que no queden temporales.
- **E2 — Fallos al instalar:** suma incorrecta, `uname` simulado de macOS y de ARM, cada herramienta ausente, descarga fallida, archivo ausente, carpeta sin permiso y destino ocupado por una carpeta. La copia anterior queda intacta.
- **E3 — Cortes:** interrumpe la descarga con Ctrl+C y con un cierre forzoso, y ejecuta el script cortado en cada uno de sus bytes anteriores a la llave final. Los cortes se reparten en varios hilos para no alargar la suite. En ninguno cambia el `HOME`.
- **E4 — `PATH`:** bash, zsh y fish; archivo ausente, con contenido y sin salto final; segunda ejecución sin línea repetida. Con bash y zsh, abre una shell nueva y comprueba que encuentra el programa.
- **E5 — `PATH` sin cambios:** shell no compatible, `DPER_STACK_NO_MODIFY_PATH=1`, archivo de solo lectura y otra copia con prioridad.
- **E6 — Descargas:** con un `gh` que falla si se ejecuta, `list`, `install`, `update` y `remove` terminan bien. Revisa en el registro las opciones de HTTPS, los dominios y la ausencia de credenciales.
- **E7 — Fallos de GitHub:** sin red, tiempo agotado, `404`, `500` y sin `curl`, en los cuatro comandos.
- **E8 — Comportamiento conservado:** las suites actuales. Solo cambian el simulador y los casos de sesión o acceso de `gh`, que E7 sustituye.
- **E9 — Documentación:** el `README` contiene cada instrucción exigida, y ni él ni `AGENTS.md` llaman privado al repositorio de origen. Aplica en un `HOME` temporal los pasos de desinstalación y comprueba que no queda nada.
- **E10 — Publicación:** el test actual de `publish.sh`, sin cambios en los nombres de archivo ni en las comprobaciones del binario.

**Con el GitHub real, marcados con `#[ignore]`**

Se ejecutan con `cargo test -- --ignored`, tras hacer públicos los repositorios y publicar la `0.7.0`.

- **R1 — Equipo limpio:** en un contenedor de Debian con `curl` y certificados, sin `gh` ni Rust, ejecuta el comando del `README`, mide su duración y termina con `dper-stack install --all`.
- **R2 — Recorridos existentes:** los de `tests/real_origin.rs` y `tests/release.rs`, con las descargas de referencia hechas con `curl`.
- **R3 — Actualizar desde la `0.6.0`:** descarga esa versión y la actualiza con `gh` y sesión. Después comprueba que la copia nueva funciona sin `gh`.

**Comprobación del estado real**

- **V1 — Repositorios:** guarda el resultado del análisis, la confirmación, la visibilidad, la licencia, la detección de secretos y el ruleset leídos con `gh`. No intenta un push directo a `main`: comprueba las reglas activas de la rama.

## Archivos a crear o modificar

- `install.sh` — crear: instalador.
- `LICENSE` — crear: licencia MIT.
- `LICENSE` en `dper94/dper-stack` — crear, con un PR en ese repositorio.
- `src/github.rs` — modificar: `curl` en lugar de `gh`.
- `src/origin.rs` — modificar: URL pública de las skills.
- `src/update.rs` — modificar: última versión por redirección y descarga por etiqueta.
- `src/ui.rs` — modificar: mensajes de error.
- `Cargo.toml` y `Cargo.lock` — modificar: versión `0.7.0`.
- `tests/support/mod.rs` — modificar: `curl` simulado.
- `tests/install_script.rs` — crear: escenarios E1 a E5 y E9.
- `tests/public_access.rs` — crear: escenarios E6 y E7.
- `tests/commands.rs`, `tests/failures.rs`, `tests/manage.rs`, `tests/menu.rs` y `tests/update.rs` — modificar: simulador y errores de acceso.
- `tests/real_origin.rs` y `tests/release.rs` — modificar: descargas sin `gh` y recorridos R1 a R3.
- `README.md` — modificar: instalación, actualización, desinstalación y desarrollo.
- `AGENTS.md` — modificar: descripción del proyecto.

## Riesgos y supuestos

- **Hacer público un repositorio no se puede deshacer del todo.** Lo copiado mientras fue visible queda fuera de control. Lo mitigan el análisis y la confirmación.
- **GitHub puede cambiar la redirección de `/releases/latest`.** El CLI mostraría que no reconoce la versión y las skills seguirían funcionando. R2 lo detectaría.
- **`raw.githubusercontent.com` guarda copias durante unos minutos.** Un cambio en `install.sh` puede tardar en llegar.
- **Quien controle `main` controla el instalador.** La protección de rama reduce los errores, pero no protege frente a una cuenta comprometida, igual que en el spec 002.
- **Se supone que la detección de secretos y los rulesets están disponibles** para repositorios públicos en la cuenta actual. Se comprueba al aplicarlos; si alguno falla, se informa y RF-28, RF-29 o RF-30 quedan sin cumplir.
- **R1 necesita Docker en el equipo del responsable.** Está instalado, pero no se ha comprobado que funcione.
- **fish no está instalado en este equipo.** E4 comprueba el contenido de su archivo, pero no lo ejecuta.
- **El titular de la licencia será «Diego Perdomo», con el año 2026,** según el nombre que ya figura en los commits.

## Preguntas abiertas

Ninguna bloquea el diseño. Son supuestos sobre puntos que el spec no concreta; los confirma el dueño al revisar este documento:

- **Falta `curl` al usar el CLI.** El spec no lo contempla. Se asume un mensaje que lo nombra y código de salida 1, como hacía 001/RF-28 con `gh`.
- **Interrumpir el instalador.** El spec no fija el código de salida. Se asume 130, el habitual para Ctrl+C.
- **Fallo del primer `curl`.** Si no se puede descargar `install.sh`, la tubería entrega un script vacío a `sh`, que termina con código 0 aunque `curl` muestre su error. Es propio del comando de RF-1 y no contradice RF-9, porque no se modifica nada.
