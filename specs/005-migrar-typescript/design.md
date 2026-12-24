# Diseño 005 — Migrar el CLI a TypeScript y Bun

- **Estado:** Aprobado
- **Fecha:** 2026-12-24
- **Spec:** [spec.md](./spec.md)
- **Depende de:** diseños [001](../001-instalar-skills/design.md), [002](../002-publicar-y-actualizar/design.md), [003](../003-gestionar-skills-instaladas/design.md) y [004](../004-distribucion-publica/design.md)

## Resumen de la propuesta

El código se traslada a TypeScript módulo a módulo, con la misma división que en Rust, y se compila con Bun 1.5 a un único binario sin dependencias de terceros. Cambian tres piezas: `fetch` sustituye a `curl`, dos componentes propios sustituyen a la librería que dibuja las listas, y una llamada a glibc mantiene el intercambio atómico de carpetas. La igualdad de comportamiento se demuestra antes de borrar Rust: su suite se ejecuta sobre el binario nuevo y se comparan las pantallas de ambos programas. La release añade una copia comprimida, que usan el instalador y las actualizaciones futuras.

## Contexto técnico

- **Stack y restricciones del spec:** TypeScript estricto, Bun 1.5, `--aot --trim`, Linux x86_64 con glibc, publicación desde el equipo del responsable, `install.sh` con `curl` y versión `0.8.0`.
- **Hallazgos del código existente:**
  - Las reglas (`project`, `instructions`, `cli`) están separadas de la terminal y de la red, y se trasladan casi línea a línea.
  - `src/install.rs` prepara todo en una carpeta temporal y coloca cada skill con `renameat2`, con las opciones `EXCHANGE` y `NOREPLACE`.
  - `src/ui.rs` usa `inquire` para las listas; `src/home.rs` dibuja la pantalla principal sin librerías de interfaz.
  - Los tests simulan GitHub con un `curl` falso en el `PATH`. El CLI nuevo no ejecuta `curl`, así que ese simulador no le sirve.
- **Comprobado el 2026-12-24 con Bun 1.5.0 y `--aot --trim`:**
  - Un programa con `fetch`, terminal y llamadas a glibc ocupa 51 MB, o 22 MB comprimido. Sin esas llamadas, 41 MB y 17 MB.
  - Desde el binario funcionan `renameat2` con intercambio, el modo directo del teclado, el cambio de tamaño de la ventana y `SIGINT`. El primer texto aparece a los 7 ms.
  - `fetch` respeta `HTTPS_PROXY` y acepta un certificado adicional con `NODE_EXTRA_CA_CERTS`. Sin él, rechaza el certificado de prueba.
  - Compilado para `bun-linux-x64-baseline`, arranca y descarga las skills con un procesador Nehalem emulado, sin AVX2.
  - `getconf GNU_LIBC_VERSION` responde en Debian estable (2.41) y en Ubuntu 20.04 (2.31), y falla en Alpine.
  - La compilación normal carga el `.env` de la carpeta actual; con `--aot --trim`, no.
  - Bun incluye comprobador de tipos (`bun check`), linter (`bun lint`) y formateador (`bun fmt`).

## Visión general

```mermaid
flowchart LR
    main --> cli
    main --> menu[terminal: menú y listas]
    main --> origin
    main --> update
    main --> project
    main --> install
    origin --> github[github: fetch]
    update --> github
    origin --> tar
    install --> rename[atomic-rename: glibc]
    main --> messages
```

## Decisiones de diseño

### D1 — Cómo se demuestra que nada cambia

- **Motiva:** RF-1, RF-2, RF-3, RF-17.
- **Opciones:** A) Ejecutar la suite de Rust sobre el binario nuevo y comparar además las pantallas de ambos programas. B) Confiar solo en los tests traducidos.
- **Elegida:** A, porque los tests actuales comprueban textos concretos, no la pantalla completa. La comparación detecta diferencias de posición o de color en las listas propias.
- **Consecuencias:** hace falta adaptar el harness de Rust, aunque después se borre. El comparador también es temporal.

### D2 — Cómo se conecta la suite de Rust con un CLI que no usa `curl`

- **Motiva:** RF-5, RF-17.
- **Opciones:** A) Un simulador HTTPS local, escrito en TypeScript, al que el CLI llega por `HTTPS_PROXY`. B) Una variable oculta en el CLI para cambiar de servidor.
- **Elegida:** A, porque el binario probado es exactamente el que se publica y no añade una vía para desviar las descargas.
- **Consecuencias:** el simulador genera un certificado de prueba con `openssl`, y el CLI lo acepta por `NODE_EXTRA_CA_CERTS`. Durante la fase de Rust, el simulador responde ejecutando los mismos guiones que hoy usa el `curl` falso, de modo que los tests apenas cambian. Después, las respuestas se definen en TypeScript.

### D3 — Intercambio atómico

- **Motiva:** RF-4.
- **Opciones:** A) Llamar a `renameat2` de glibc con `bun:ffi`. B) Dos cambios de nombre seguidos con `node:fs`.
- **Elegida:** A, porque con B un cierre forzoso entre ambos pasos dejaría el proyecto sin la skill, algo que RF-4 no permite.
- **Consecuencias:** el binario crece unos 10 MB, 5 MB comprimido. La llamada queda aislada en un módulo de una sola función. Se hace con la función `syscall` de glibc, porque `renameat2` no existe en ella hasta la 2.28 y el spec admite la 2.17.

### D4 — Listas del menú

- **Motiva:** RF-2.
- **Opciones:** A) Componentes propios. B) `@inquirer/prompts`.
- **Elegida:** A, por decisión del dueño, porque permite reproducir las pantallas actuales y deja el programa sin dependencias.
- **Consecuencias:** hay que mantener la lectura de teclas y el dibujo. Se comparten con la pantalla principal.

### D5 — Leer el archivo de skills

- **Motiva:** RF-1, RF-3.
- **Opciones:** A) Un lector de tar propio. B) `Bun.Archive`.
- **Elegida:** A, porque hay que rechazar los enlaces dentro de una skill y conservar el permiso de ejecución, y la documentación de `Bun.Archive.files()` no garantiza ambas cosas.
- **Consecuencias:** se admiten solo los tipos de entrada que genera GitHub: archivos, carpetas, enlaces y cabeceras pax. Cualquier otra se trata como contenido no admitido.

### D6 — Cómo se representan los errores

- **Motiva:** RF-1.
- **Opciones:** A) Una sola clase de excepción, `Failure`, que lleva una unión de variantes, capturada en `main`. B) Devolver un resultado en cada función.
- **Elegida:** A, porque es la forma habitual en TypeScript y mantiene los errores tipados: `messages` recorre la unión y el compilador avisa si falta una variante.
- **Consecuencias:** las firmas no muestran qué puede fallar. Las consultas automáticas capturan todo y equivalen a «sin aviso».

### D7 — Interrupciones con Ctrl+C

- **Motiva:** RF-4.
- **Opciones:** A) Un objeto `Interruption` que cancela las descargas y se consulta entre pasos. B) Terminar el proceso al recibir la señal.
- **Elegida:** A, porque hay que informar de lo completado y borrar los temporales.
- **Consecuencias:** JavaScript atiende las señales solo entre tareas. Al copiar, el programa cede el turno antes de cada archivo y de cada cambio de nombre.

### D8 — Descarga comprimida

- **Motiva:** RF-8, RF-9, RF-11, RF-12, RNF-1, RNF-4.
- **Opciones:** A) gzip. B) zstd.
- **Elegida:** A, porque `gzip` está en todas las distribuciones admitidas, mientras que `zstd` puede faltar al ejecutar el instalador.
- **Consecuencias:** la suma publicada sigue siendo la del binario sin comprimir y se comprueba después de descomprimir. Una sola suma sirve para los dos archivos.

### D9 — Qué binario se prueba y se publica

- **Motiva:** RF-19, RNF-5, RNF-6.
- **Opciones:** A) Compilar una vez, probar ese archivo y publicarlo. B) Probar con `bun run` y compilar al publicar.
- **Elegida:** A, porque `--aot` y `--trim` son experimentales y pueden comportarse distinto que el código sin compilar.
- **Consecuencias:** cada ejecución de los tests compila antes. En las pruebas, compilar tardó menos de 1 s.

### D10 — Herramientas de calidad

- **Motiva:** RF-21, RNF-9.
- **Opciones:** A) `bun check`, `bun lint` y `bun fmt`. B) `typescript`, ESLint y Prettier.
- **Elegida:** A, porque vienen con Bun y no añaden dependencias.
- **Consecuencias:** la versión de Bun fija también la de estas herramientas. El script de publicación exige Bun 1.5.

## Componentes e interfaces

### `src/github.ts`

- **Responsabilidad:** pedir recursos públicos a GitHub por HTTPS y clasificar los fallos.
- **Interfaz pública:**

```ts
export type GithubProblem =
  | { kind: "unreachable"; detail: string }
  | { kind: "rejected"; status: number };

export function download(url: GithubUrl, signal: AbortSignal): Promise<Uint8Array>;
export function redirectTarget(url: GithubUrl, signal: AbortSignal): Promise<string | undefined>;
```

- **Depende de:** `fetch`.
- **Oculta:** las redirecciones, los límites de tiempo y el proxy.
- **Comportamiento:** sigue las redirecciones a mano, con un máximo de 5, y exige en cada una HTTPS y un dominio `github.com`, `*.github.com` o `*.githubusercontent.com`. Obliga a verificar el certificado aunque el entorno defina `NODE_TLS_REJECT_UNAUTHORIZED=0`. `download` corta tras 30 s sin recibir datos y `redirectTarget` a los 15 s, como hoy. No envía cookies ni cabeceras de autorización.

### `src/tar.ts`

- **Responsabilidad:** leer un `.tar.gz` no confiable.
- **Interfaz pública:**

```ts
export type TarEntry =
  | { kind: "file"; path: string; contents: Uint8Array; executable: boolean }
  | { kind: "other"; path: string };

export function readTarGz(archive: Uint8Array): TarEntry[];
```

- **Oculta:** cabeceras ustar y pax, sumas de cabecera y límite de tamaño al descomprimir. Un archivo cortado o dañado produce un fallo de descarga.

### `src/origin.ts`

- **Responsabilidad:** obtener el catálogo de skills.
- **Interfaz pública:**

```ts
export type SkillName = string & { readonly __brand: "SkillName" };
export type SkillFile = { contents: Uint8Array; executable: boolean };
export type Content =
  | { kind: "folder"; files: ReadonlyMap<string, SkillFile> }
  | { kind: "instructions"; text: string };
export type Skill = { name: SkillName; content: Content };
export type Catalog = readonly Skill[];

export function fetchCatalog(signal: AbortSignal): Promise<Catalog>;
export function selectSkills(catalog: Catalog, selection: SkillSelection): Skill[];
```

- **Depende de:** `github` y `tar`.
- **Oculta:** la URL y la validación de rutas: rechaza `..`, rutas absolutas y nombres con caracteres de control.

### `src/project.ts` y `src/instructions.ts`

- **Responsabilidad:** decidir qué cambia en el proyecto, sin modificarlo.
- **Interfaz pública:** la actual, con uniones en lugar de enumeraciones:

```ts
export type Destination = "claude" | "agents" | "agentsFile" | "claudeFile";
export type Action =
  | { kind: "create" }
  | { kind: "replace"; foreign: boolean }
  | { kind: "keep" }
  | { kind: "skip" }
  | { kind: "remove"; differs: boolean };
export type Step = { skill: Skill; destination: Destination; action: Action };
export type Plan = readonly Step[];

export function planInstall(root: ProjectRoot, skills: Skill[], tools: ToolSet): Plan;
export function planUpdate(root: ProjectRoot, installed: SkillTarget[]): Plan;
export function planRemove(root: ProjectRoot, installed: SkillTarget[]): Plan;
```

### `src/install.ts` y `src/atomic-rename.ts`

- **Responsabilidad:** aplicar un plan sin dejar skills a medias.
- **Interfaz pública:**

```ts
export function applyPlan(root: ProjectRoot, plan: Plan, interruption: Interruption): Promise<Report>;

export function renameAtomically(from: string, to: string, mode: "exchange" | "noReplace"): void;
```

- **Depende de:** `node:fs` y, en `atomic-rename`, `bun:ffi` con `libc.so.6`.
- **Oculta:** la carpeta temporal, el orden de los cambios de nombre, la limpieza y la traducción de los códigos de error de glibc.

### `src/update.ts`

- **Responsabilidad:** buscar una versión nueva e instalarla.
- **Interfaz pública:**

```ts
export type Version = { major: number; minor: number; patch: number };
export const installedVersion: Version;
export function findNewer(signal: AbortSignal): Promise<Version | undefined>;
export function latestVersion(signal: AbortSignal): Promise<Version>;
export function replaceProgram(version: Version, interruption: Interruption): Promise<void>;
```

- **Depende de:** `github`, `node:zlib` y `node:crypto`.
- **Oculta:** los nombres de los archivos, la descompresión con límite de tamaño, la suma, la ruta real del programa y su reemplazo con un cambio de nombre. La versión se lee de `package.json` al compilar.

### `src/interruption.ts`

```ts
export type Interruption = { signal: AbortSignal; checkpoint(): Promise<void> };
export function listenForInterruption(): Interruption;
```

- **Comportamiento:** `checkpoint` cede el turno y lanza la cancelación si se pulsó Ctrl+C.

### `src/terminal/`

- **Responsabilidad:** todo lo que se dibuja y se lee de una terminal interactiva.
- **Archivos:** `screen.ts` (modo directo, pantalla alternativa, colores y restauración al salir), `keys.ts` (bytes a teclas), `lists.ts` (listas) y `home.ts` (pantalla principal).
- **Interfaz pública:**

```ts
export type ListOption<T> = { value: T; label: string };
export function chooseOne<T>(question: string, options: ListOption<T>[]): Promise<T>;
export function chooseMany<T>(
  question: string,
  options: ListOption<T>[],
  settings: { marked: boolean; emptyMessage: string; summary?: (values: T[]) => string },
): Promise<T[]>;
export function mainMenu(checks: Checks): Promise<MainChoice>;
```

- **Oculta:** el desplazamiento, el recorte al ancho, los cambios de tamaño y las secuencias de escape. La terminal se restaura siempre al salir, también si algo falla.

### `src/cli.ts`, `src/messages.ts`, `src/failure.ts` y `src/main.ts`

- **`cli`:** `parse(args: string[]): Command`, con las mismas reglas y errores de uso.
- **`messages`:** todos los textos en español y la explicación de cada `Problem`.
- **`failure`:** la clase `Failure`, la unión `Problem` y `Cancelled`.
- **`main`:** une las piezas y fija el código de salida.

### `install.sh`

- **Cambios:**
  - Después de comprobar la plataforma, lee `getconf GNU_LIBC_VERSION` y exige glibc 2.17 o posterior. Si `getconf` falta o falla, lo trata como sistema no compatible.
  - Añade `gzip` y `getconf` a las herramientas necesarias.
  - Descarga `dper-stack-x86_64-linux.gz` en un temporal, lo descomprime en otro y comprueba la suma del resultado. Ambos temporales se borran al salir.
- **Sin cambios:** el comando de instalación, el `PATH`, el cambio de nombre final y las opciones de `curl`.

### `scripts/build.ts` y `scripts/publish.ts`

- **`build`:** `bun run build` genera `dist/dper-stack` para `bun-linux-x64-baseline` con `--aot --trim`, y desactiva de forma explícita la carga de `.env`, `bunfig.toml`, `tsconfig.json` y `package.json`.
- **`publish`:** `bun run release` conserva los pasos y los mensajes de `publish.sh`:
  1. Leer la versión de `package.json` y comprobar que Bun es 1.5.
  2. Exigir que no haya cambios sin guardar, que el commit sea el de `main` y que la etiqueta no exista.
  3. Ejecutar `bun check`, `bun lint` y la compilación.
  4. Ejecutar los tests sin red sobre ese binario.
  5. Comprobar la versión que responde y que solo requiere librerías de glibc.
  6. Comprimirlo, descomprimirlo y comparar el resultado byte a byte.
  7. Crear la release con los tres archivos.

## Flujos clave

**`dper-stack update` desde la `0.8.0`**

1. Leer la última versión y compararla con la instalada.
2. Descargar la suma y el archivo `.gz` de esa etiqueta.
3. Descomprimir en memoria, con un máximo de 512 MB, y comprobar la suma.
4. Escribir un temporal junto al programa, con sus mismos permisos, y renombrarlo sobre él.

**Paso de Rust a TypeScript**

1. El código en TypeScript convive con el de Rust en la misma rama.
2. Se ejecutan 53 tests de Rust sobre `dist/dper-stack` y se comparan las pantallas con el binario publicado de la `0.7.0`. La evidencia se guarda en `.tmp/e2e-proof/005/`.
3. Se traducen los 59 tests. La tabla de correspondencia queda en `specs/005-migrar-typescript/tests.md`.
4. Se borran el código de Rust, su harness y el comparador.

## Manejo de errores

Salvo que se indique otra cosa, los textos y los códigos de salida son los actuales.

| Condición | Comportamiento | Requisito |
| --- | --- | --- |
| Falla de red, tiempo agotado o certificado no válido | «no se pudo conectar con GitHub», con el detalle de `fetch` en español cuando se reconoce el código; código 1 | RF-1, RF-5 |
| Redirección a otro dominio o sin HTTPS | Se trata como fallo de conexión; código 1 | RF-1 |
| El proxy no responde | Fallo de conexión; código 1 | RF-6 |
| El `.gz` está dañado, supera el límite o no coincide con la suma | «la descarga no es válida»; conserva el programa; código 1 | RF-12 |
| La release no tiene el `.gz` o la suma | «la versión X está incompleta»; código 1 | RF-13 |
| Ctrl+C durante una descarga | La cancela; «No se ha cambiado nada»; código 0 | RF-4 |
| Ctrl+C o cierre forzoso durante una copia | Cada skill queda como la anterior o la nueva | RF-4 |
| Falla `renameat2` | La skill queda como estaba y se informa del motivo | RF-4 |
| Error inesperado del programa | Restaura la terminal y muestra un mensaje en español con el detalle; código 1 | RF-1 |
| Sistema sin glibc 2.17 en el instalador | Lo explica; no escribe nada; código 1 | RF-15 |
| `.gz` no válido en el instalador | Borra los temporales y conserva la copia anterior; código 1 | RF-16 |
| El comprimido no reproduce el binario al publicar | No llama a `gh`; código 1 | RF-20 |
| Fallan los tipos, el lint, la compilación o los tests al publicar | Indica el paso; no llama a `gh`; código 1 | RF-19 |

## Compatibilidad y migración

- La release conserva `dper-stack-x86_64-linux` y `dper-stack-x86_64-linux.sha256`, y añade `dper-stack-x86_64-linux.gz`.
- Las copias `0.7.0` y anteriores descargan el binario sin comprimir con su propio código. La primera actualización baja unos 50 MB; las siguientes, unos 22 MB.
- Entre la fusión del PR y la publicación de la `0.8.0`, el `install.sh` nuevo no encontraría el `.gz` en la `0.7.0`. Ambos pasos se hacen seguidos.
- `Cargo.toml` pasa a `0.8.0` mientras conviven ambos códigos, para que la suite de Rust espere la versión correcta.

## Trazabilidad

| Requisito | Cubierto por | Verificación E2E o medición |
| --- | --- | --- |
| RF-1 | Todo el CLI | E1, E3 |
| RF-2 | `terminal/` | E1, E2, E3 |
| RF-3 | `install`, `tar`, `project` | E1, E3 |
| RF-4 | `install`, `atomic-rename`, `interruption` | E1, E3 |
| RF-5 | `github` | E4 |
| RF-6 | `github` | E4 |
| RF-7 | `scripts/build.ts` | E5 |
| RF-8 | `scripts/publish.ts` | E8, R1 |
| RF-9 | `scripts/publish.ts` | E8, R1 |
| RF-10 | Release con los nombres actuales | R2 |
| RF-11 | `update` | E6 |
| RF-12 | `update` | E6 |
| RF-13 | `update` | E6 |
| RF-14 | `install.sh` | E7, R3 |
| RF-15 | `install.sh` | E7, M2 |
| RF-16 | `install.sh` | E7 |
| RF-17 | Fase de convivencia | E1 |
| RF-18 | `tests/` | E3, con la tabla de correspondencia |
| RF-19 | `scripts/publish.ts` | E8 |
| RF-20 | `scripts/publish.ts` | E8 |
| RF-21 | Eliminación de Rust | E9 |
| RF-22 | `README.md` | E9 |
| RF-23 | `README.md` | E9 |
| RF-24 | `README.md` | E9 |
| RNF-1 | `install.sh` | R3: duración con la descarga limitada a 10 Mbps |
| RNF-2 | `terminal/home.ts` | E3: tiempo hasta ver el menú |
| RNF-3 | `github`, `main` | E3, R1 |
| RNF-4 | `scripts/publish.ts` | E8, R1: tamaño del `.gz` |
| RNF-5 | `scripts/build.ts` | M1 |
| RNF-6 | `scripts/build.ts` | M3 |
| RNF-7 | `github` | E4: certificado no válido y redirección sin HTTPS |
| RNF-8 | `github` | E4: dominios y cabeceras recibidos por el simulador |
| RNF-9 | `tsconfig.json`, configuración de lint | `bun check` y `bun lint` dentro de E8 |
| RNF-10 | `messages`, `terminal/` | Textos esperados en E1 a E7 |

## Estrategia de pruebas

**Antes de borrar Rust**

- **E1 — Suite de referencia:** `cargo test` con la variable `DPER_STACK_BINARY` apuntando a `dist/dper-stack`. Se ejecutan 53 tests: 50 sin red, 2 con las skills reales y 1 que comprueba los repositorios. Se cambian el simulador, los casos de falta de `curl` y los del instalador que afectan al `.gz`.
- **E2 — Pantallas:** un guion envía las mismas teclas a la `0.7.0` y al binario nuevo, y compara cada celda: letra, color y posición del cursor. Recorre el menú, las tres listas, las confirmaciones, los mensajes de lista vacía, `NO_COLOR` y terminales de 80 × 24, 80 × 10 y 40 × 8. En la pantalla animada compara solo las letras, porque el color depende del instante.

**Permanentes, con `bun run test`**

El comando compila y ejecuta `bun test` sobre `dist/dper-stack`, con varios archivos en paralelo. Cada test usa carpetas temporales, entorno vacío y su propio simulador HTTPS en un puerto libre. `Bun.Terminal` crea la terminal y `@xterm/headless` interpreta la pantalla. No hay base de datos. La evidencia queda en `.tmp/e2e-proof/005/`.

- **E3 — Comportamiento:** la traducción de las suites actuales, archivo por archivo.
- **E4 — Red:** ningún programa externo se ejecuta, con `curl` y `gh` falsos que registran su uso; proxy del entorno; certificado no válido, también con `NODE_TLS_REJECT_UNAUTHORIZED=0`; redirección sin HTTPS o a otro dominio; dominios y cabeceras recibidos; y tiempo agotado real, en paralelo para no alargar la suite.
- **E5 — Proyecto ajeno:** ejecuta el CLI en una carpeta con `.env`, `bunfig.toml`, `package.json` y `tsconfig.json` que alterarían un programa de Bun, y comprueba que el resultado no cambia.
- **E6 — Actualización:** usa el `.gz`, y rechaza el dañado, el cortado, el que no coincide con la suma y las releases incompletas.
- **E7 — Instalador:** los tests actuales con `dash` y `bash`, con el `curl` falso, más el `.gz` no válido y `getconf` ausente, con musl y con glibc 2.16.
- **E8 — Publicación:** el script real sobre un proyecto mínimo, con un `main` remoto en una carpeta y un `gh` falso. Incluye todos los rechazos.
- **E9 — Repositorio:** el `README` explica lo exigido y git no contiene archivos `.rs`, `Cargo.*` ni instrucciones de desarrollo con Cargo.

**Con GitHub real, con `bun run test:real`**

Se ejecutan tras publicar la `0.8.0`, salvo los que solo leen las skills.

- **R1 — Release:** los tres archivos, la suma, los tamaños y los recorridos de los specs 001 a 003.
- **R2 — Actualizar:** los binarios reales de la `0.7.0`, y de la `0.6.0` con `gh`, pasan a la `0.8.0`.
- **R3 — Equipo limpio:** el recorrido del spec 004 en Debian, con Docker, y una instalación con la descarga limitada a 10 Mbps.

**Mediciones con Docker, antes de publicar**

- **M1 — Distribuciones:** el binario lista las skills en Debian estable y en Ubuntu 20.04, sin instalar paquetes.
- **M2 — Alpine:** el instalador explica que el sistema no es compatible y no escribe nada.
- **M3 — Sin AVX2:** el binario lista las skills con `qemu-x86_64 -cpu Nehalem`.

## Archivos a crear o modificar

- `package.json`, `bun.lock`, `tsconfig.json` y `bunfig.toml` — crear: versión, scripts, tipos estrictos y lint. Dependencias solo de desarrollo: `@types/bun` y `@xterm/headless`.
- `src/*.ts` y `src/terminal/*.ts` — crear: los módulos descritos.
- `scripts/build.ts` y `scripts/publish.ts` — crear.
- `scripts/publish.sh` — eliminar.
- `install.sh` — modificar: glibc y `.gz`.
- `tests/*.test.ts` y `tests/support/*.ts` — crear: suites, simulador, terminal y sandbox.
- `tests/support/mod.rs`, `tests/public_access.rs` y `tests/install_script.rs` — modificar para E1 y eliminar después.
- `src/*.rs`, `tests/*.rs`, `Cargo.toml` y `Cargo.lock` — eliminar.
- `specs/005-migrar-typescript/tests.md` — crear: correspondencia entre tests.
- `README.md` y `AGENTS.md` — modificar: sistemas compatibles, desarrollo y publicación.
- `.gitignore` — modificar: `node_modules/` y `dist/`; se conserva `target/` para no exponer copias locales.

## Riesgos y supuestos

- **`--aot` y `--trim` son experimentales.** Los tests se ejecutan siempre sobre el binario compilado. Si alguno falla por esas opciones, se consulta al dueño antes de cambiar de compilación.
- **Una versión futura de Bun puede compilar distinto.** La publicación exige Bun 1.5, y actualizarlo será un cambio aparte.
- **`renameat2` depende del sistema de archivos.** Donde no se admite, el CLI ya informa hoy de que no se puede reemplazar con seguridad; se conserva ese mensaje.
- **El certificado del sistema puede no usarse.** Bun incluye sus propias autoridades. Una red con un certificado corporativo necesitará `NODE_EXTRA_CA_CERTS`, mientras que `curl` usaba las del sistema.
- **Los colores de las listas dependen de la terminal.** E2 compara lo que interpreta el emulador, no el aspecto en cada programa de terminal.
- **Los tests miden tiempos.** Ejecutar demasiados archivos a la vez puede alterar los límites; el número de procesos se fija tras medirlo.
- **M1, M2, M3 y R3 necesitan Docker en marcha.**

## Preguntas abiertas

Ninguna bloquea el diseño. Supuestos sobre puntos que el spec no concreta:

- **RF-17 no puede cumplirse con los 59 tests.** Cinco necesitan la release publicada y uno prueba el script de publicación con un proyecto en Rust. El dueño aceptó el 2026-12-24 ejecutar los otros 53 antes de borrar Rust y comprobar esos seis ya traducidos.
- **Certificados corporativos.** El spec no los menciona. Basta con `NODE_EXTRA_CA_CERTS`; el dueño decidió el 2026-12-24 no mencionarlo en el `README`.
