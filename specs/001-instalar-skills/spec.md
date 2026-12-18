# Spec 001 — Instalar skills en un proyecto

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Depende de:** ninguno

## Contexto y objetivo

Las skills personales viven en el repositorio privado `dper94/dper-stack` y hoy hay que copiarlas a mano en cada proyecto. Esta feature crea un CLI que las instala o reinstala en el proyecto actual, en las carpetas que leen Claude, Codex, Antigravity y OpenCode. El resultado esperado es dejar un proyecto con las skills elegidas, al día y completas, con una sola ejecución.

## Usuarios

El dueño de las skills, en su propia máquina Linux y con acceso al repositorio privado mediante GitHub CLI (`gh`). Usa el CLI de dos formas: con el menú, al preparar un proyecto, o con comandos, desde la terminal o un script.

## Conceptos y datos clave

- **Repositorio de origen:** `dper94/dper-stack`, siempre en la última versión de su rama principal.
- **Skill:** carpeta situada en la raíz del repositorio de origen que contiene un archivo `SKILL.md`. Incluye todos sus archivos y subcarpetas. Su nombre es el de la carpeta.
- **Herramienta:** agente que usará las skills. Sus identificadores son `claude`, `codex`, `antigravity` y `opencode`.
- **Carpeta de destino:** carpeta del proyecto donde se copian las skills. `claude` usa `.claude/skills/`; `codex`, `antigravity` y `opencode` comparten `.agents/skills/`.
- **Raíz del proyecto:** raíz del repositorio git que contiene la carpeta actual o, si no hay repositorio git, la carpeta actual.
- **Conflicto:** skill que ya existe en una carpeta de destino elegida y cuyos archivos difieren de los del origen, ya sea por contenido, por archivos que faltan o por archivos que sobran.

## Historias de usuario

- H1: Como dueño de las skills quiero abrir un menú con identidad visual propia para instalar sin recordar comandos.
- H2: Como dueño de las skills quiero instalar todas o solo las que marque para que cada proyecto tenga las que necesita.
- H3: Como dueño de las skills quiero elegir las herramientas para crear solo las carpetas que hacen falta.
- H4: Como dueño de las skills quiero reinstalar con un aviso previo para actualizar sin perder cambios locales por accidente.
- H5: Como dueño de las skills quiero instalar con comandos para automatizarlo en scripts.

## Requisitos funcionales (criterios de aceptación en EARS)

### Menú principal (H1)

- RF-1: CUANDO el usuario ejecuta `dper-stack` sin argumentos en una terminal interactiva, EL SISTEMA muestra una pantalla principal con un cerebro en ASCII art y las opciones «Instalar todas», «Elegir skills» y «Salir».
- RF-2: CUANDO el usuario elige «Salir» o cancela cualquier paso del menú antes de que empiece la copia, EL SISTEMA termina sin modificar el proyecto (código de salida 0).
- RF-3: SI se ejecuta `dper-stack` sin argumentos y no hay una terminal interactiva, ENTONCES EL SISTEMA indica que se use `dper-stack install` y termina con error (código de salida 1).
- RF-38: MIENTRAS la pantalla principal está abierta y el color está activo, EL SISTEMA anima el cerebro con un degradado de magenta, violeta y pink que cambia al menos 3 veces por segundo.
- RF-39: DONDE la variable de entorno `NO_COLOR` tiene un valor, EL SISTEMA muestra el mismo cerebro y el título completo, quietos y sin color.
- RF-40: SI el cerebro no cabe encima del menú, ENTONCES EL SISTEMA muestra a la izquierda del menú una versión pequeña, con el mismo degradado; si tampoco cabe, la oculta y mantiene accesibles las opciones.
- RF-41: CUANDO se abre la pantalla principal con el color activo, EL SISTEMA escribe letra a letra el título «DPER STACK», con un cursor y el mismo degradado que el cerebro, y lo completa en menos de 2 s.

### Selección de skills (H2)

- RF-4: CUANDO el usuario elige «Instalar todas», EL SISTEMA selecciona todas las skills del repositorio de origen y pasa a la elección de herramientas.
- RF-5: CUANDO el usuario elige «Elegir skills», EL SISTEMA muestra la lista de skills por nombre, en orden alfabético, y permite marcar una o varias.
- RF-6: SI el usuario intenta continuar sin marcar ninguna skill, ENTONCES EL SISTEMA pide marcar al menos una y permanece en la lista.
- RF-7: SI el repositorio de origen no contiene ninguna skill, ENTONCES EL SISTEMA lo informa y termina sin modificar el proyecto (código de salida 1).

### Elección de herramientas y destino (H3)

- RF-8: CUANDO el usuario termina de seleccionar skills en el menú, EL SISTEMA muestra las cuatro herramientas, ninguna marcada, junto a la carpeta de destino de cada una.
- RF-9: SI el usuario intenta continuar sin marcar ninguna herramienta, ENTONCES EL SISTEMA pide marcar al menos una y permanece en la elección.
- RF-10: CUANDO hay skills y herramientas seleccionadas, EL SISTEMA muestra la ruta absoluta de la raíz del proyecto antes de copiar ningún archivo.
- RF-11: CUANDO se instala una skill, EL SISTEMA la copia una sola vez en cada carpeta de destino distinta que corresponda a las herramientas elegidas, y crea esa carpeta si no existe.
- RF-12: EL SISTEMA no crea ni modifica las carpetas de destino que no correspondan a ninguna herramienta elegida.

### Reinstalación y conflictos (H4)

- RF-13: CUANDO la selección incluye uno o más conflictos y hay una terminal interactiva, EL SISTEMA lista cada skill afectada con su carpeta de destino y pide una única confirmación antes de copiar ningún archivo.
- RF-14: CUANDO el usuario confirma el reemplazo, EL SISTEMA deja cada skill afectada idéntica a la del origen y elimina los archivos que no existan en él.
- RF-15: SI el usuario rechaza el reemplazo, ENTONCES EL SISTEMA conserva intactas las skills en conflicto en las carpetas donde lo están e instala el resto de la selección (código de salida 0).
- RF-16: CUANDO una skill seleccionada ya es idéntica a la del origen en una carpeta de destino, EL SISTEMA no reescribe sus archivos y la informa como «sin cambios».

### Uso con comandos (H5)

- RF-17: CUANDO el usuario ejecuta `dper-stack list`, EL SISTEMA escribe en la salida estándar los nombres de las skills disponibles, uno por línea y en orden alfabético.
- RF-18: CUANDO el usuario ejecuta `dper-stack install --all`, EL SISTEMA instala todas las skills del origen sin mostrar el menú.
- RF-19: CUANDO el usuario ejecuta `dper-stack install` con uno o más nombres de skills, EL SISTEMA instala solo esas skills sin mostrar el menú.
- RF-20: CUANDO el usuario indica `--tools` con una lista de identificadores separados por comas, EL SISTEMA instala solo para esas herramientas.
- RF-21: CUANDO el usuario ejecuta `dper-stack install` sin `--tools`, EL SISTEMA instala para las cuatro herramientas.
- RF-22: CUANDO el usuario indica `--yes`, EL SISTEMA reemplaza las skills en conflicto sin pedir confirmación.
- RF-23: SI hay conflictos, no hay una terminal interactiva y falta `--yes`, ENTONCES EL SISTEMA lista los conflictos, indica el uso de `--yes` y termina sin modificar el proyecto (código de salida 1).
- RF-24: SI se ejecuta `dper-stack install` sin nombres ni `--all`, o con ambos a la vez, ENTONCES EL SISTEMA explica el uso correcto y termina sin modificar el proyecto (código de salida 1).
- RF-25: SI algún nombre de skill no existe en el origen, ENTONCES EL SISTEMA muestra los nombres desconocidos y los disponibles, y termina sin modificar el proyecto (código de salida 1).
- RF-26: SI `--tools` está vacío o contiene un identificador desconocido, ENTONCES EL SISTEMA muestra los identificadores válidos y termina sin modificar el proyecto (código de salida 1).

### Reglas transversales

- RF-27: CUANDO el usuario lista o instala skills, EL SISTEMA usa el contenido más reciente de la rama principal del repositorio de origen.
- RF-28: SI `gh` no está instalado, ENTONCES EL SISTEMA indica que es necesario instalarlo y termina sin modificar el proyecto (código de salida 1).
- RF-29: SI `gh` no tiene una sesión válida, ENTONCES EL SISTEMA indica que se ejecute `gh auth login` y termina sin modificar el proyecto (código de salida 1).
- RF-30: SI la cuenta de `gh` no puede acceder al repositorio de origen, ENTONCES EL SISTEMA nombra el repositorio, indica que se revise el acceso de la cuenta y termina sin modificar el proyecto (código de salida 1).
- RF-31: SI la descarga del origen falla o queda incompleta, ENTONCES EL SISTEMA informa del fallo de descarga y termina sin modificar el proyecto (código de salida 1).
- RF-32: SI la copia falla o el usuario la interrumpe, ENTONCES EL SISTEMA deja cada skill en cada carpeta de destino en su versión anterior completa o en la nueva completa, nunca a medias.
- RF-33: SI la copia de alguna skill falla, ENTONCES EL SISTEMA muestra qué skills se instalaron, cuáles no y el motivo (código de salida 1).
- RF-34: SI una carpeta de destino, su carpeta superior o la ubicación de una skill seleccionada es un enlace simbólico o un archivo, ENTONCES EL SISTEMA muestra la ruta afectada y termina sin modificar el proyecto (código de salida 1).
- RF-35: EL SISTEMA conserva intactas las skills del proyecto que no estén seleccionadas, incluidas las que no existen en el origen.
- RF-36: EL SISTEMA copia los archivos de cada skill sin alterar su contenido.
- RF-37: CUANDO termina una instalación sin fallos, EL SISTEMA muestra, por carpeta de destino, qué skills son nuevas, cuáles se reemplazaron, cuáles quedaron sin cambios y cuáles se omitieron por rechazar su reemplazo (código de salida 0).

## Requisitos no funcionales

- RNF-1: Plataforma — el CLI compila y pasa todos sus tests E2E en Linux x86_64.
- RNF-2: Rendimiento — la pantalla principal aparece en menos de 500 ms, sin esperar a la red.
- RNF-3: Rendimiento — instalar 10 skills que sumen como máximo 1 MB en un proyecto sin skills tarda menos de 15 s con una conexión de 10 Mbps o más.
- RNF-4: Seguridad y privacidad — el token de GitHub aparece 0 veces en la salida del CLI y en los archivos que este escribe.
- RNF-5: Idioma — el 100 % de los textos propios del CLI están en español.
- RNF-6: Accesibilidad — la pantalla principal cabe completa en una terminal de 80 × 24, y el 100 % de las acciones del menú se pueden realizar solo con el teclado.

## Restricciones y decisiones técnicas

- El CLI se escribe en Rust y su ejecutable se llama `dper-stack`.
- El acceso al repositorio de origen usa la sesión existente de `gh`; el CLI no pide, guarda ni administra tokens.
- El repositorio del CLI en GitHub debe ser privado.
- Las skills se copian como archivos reales, sin enlaces simbólicos.
- Las carpetas de destino siguen la documentación de [Codex](https://developers.openai.com/codex/skills), [Antigravity](https://antigravity.google/docs/skills.md) y [OpenCode](https://opencode.ai/docs/skills), consultada el 2026-12-18.

## Casos límite ya cubiertos

- Se ejecuta desde una subcarpeta de un repositorio git → RF-10.
- Se eligen varias herramientas que comparten `.agents/skills/` → RF-11.
- La skill local tiene archivos que ya no existen en el origen → RF-14.
- La skill ya está al día → RF-16.
- El proyecto tiene skills propias ajenas al origen → RF-35.
- Se rechaza el reemplazo y hay skills sin conflicto en la selección → RF-15.
- Se elige OpenCode sin Claude → RF-12.
- Se ejecuta desde un script y hay cambios locales → RF-23.
- Se escribe mal el nombre de una skill → RF-25.
- Se corta la red durante la descarga → RF-31.
- Se pulsa Ctrl+C o se llena el disco durante la copia → RF-32.
- `.claude/skills/` es un enlace a otra carpeta → RF-34.
- El origen está vacío → RF-7.
- La ventana es pequeña o cambia de tamaño con el menú abierto → RF-40.

## Fuera de alcance

- Ver qué skills están desactualizadas y desinstalarlas — se pospone a una feature futura.
- Binarios en releases privadas y autoactualización del CLI — se pospone a una feature futura.
- Instalación global para el usuario — descartado por ahora.
- Otros repositorios de origen y elección de versión, rama o etiqueta — descartado por ahora.
- Adaptar el contenido de las skills a cada herramienta — descartado por ahora.
- macOS y Windows — descartado por ahora.

## Criterios de finalización

- Todos los RF cubiertos por escenarios E2E automatizados y `cargo test` en verde.
- Cada RNF comprobado mediante un escenario E2E o una medición observable.
- Desde un proyecto vacío, el menú instala todas las skills reales de `dper94/dper-stack` en `.claude/skills/` y `.agents/skills/` sin errores.

## Decisiones de la clarificación

- ¿Qué feature va primero? → Instalar desde el menú (es la base de las demás y funciona de punta a punta).
- ¿Cómo se accede al repositorio privado? → Con la sesión de `gh` (el CLI no tiene que proteger ningún token).
- ¿En qué carpetas se instala? → El usuario elige herramientas y se crean solo las carpetas necesarias (evita carpetas sin uso).
- ¿Qué herramientas vienen marcadas? → Ninguna: el usuario elige, igual que en el resto de preguntas.
- ¿Qué pasa con las skills modificadas en el proyecto? → Se listan y se pide una sola confirmación (evita perder cambios sin avisar).
- ¿Qué pasa si se rechaza el reemplazo? → Se omiten solo las skills en conflicto y se instala el resto (las que no tienen conflicto no ponen en riesgo cambios locales).
- ¿Qué carpeta usa OpenCode? → Solo `.agents/skills/`; elegir OpenCode nunca crea `.claude/skills/` (evita skills repetidas).
- ¿Qué pasa si se eligen Claude y OpenCode a la vez? → Se crean ambas carpetas, porque Claude necesita `.claude/skills/`. OpenCode también la lee, pero según su documentación las skills con el mismo ID se sustituyen por orden de precedencia, no se acumulan.
- ¿Se puede elegir una o varias skills? → Una o varias (evita repetir el flujo).
- ¿De dónde salen las skills? → Siempre de la rama principal de `dper94/dper-stack` (no hay configuración que mantener).
- ¿Hay uso sin menú? → Sí, con `list` e `install` (permite automatizar).
- ¿Dónde se instala si se ejecuta desde una subcarpeta? → En la raíz del repositorio git (es donde las herramientas esperan las skills del proyecto).
- ¿Qué plataformas se soportan? → Solo Linux (es el equipo actual y se puede verificar de punta a punta).
- ¿Qué pasa si el destino es un enlace simbólico? → Se detiene sin cambios (evita escribir fuera del proyecto; decidido al redactar el spec).
- ¿Cómo es el cerebro? → Visto por detrás, con sus dos hemisferios separados, surcos, cerebelo y el tronco encefálico en el centro, y animado en magenta, violeta y pink (peticiones del usuario tras la primera versión, el 2026-12-18).
- ¿Cómo es el título? → «DPER STACK» en mayúsculas, con los colores del cerebro y efecto de escritura (petición del usuario). Se escribe una vez y después solo parpadea el cursor, para no distraer.
- ¿Se puede desactivar la animación? → Sí, con `NO_COLOR` (es una convención extendida y evita el movimiento a quien le moleste).

## Dudas abiertas

- Seis de las diez skills usan `disable-model-invocation` para que solo las invoque el usuario. OpenCode lo respeta según su documentación; falta comprobar si Codex y Antigravity también, porque si no, podrían activarlas por su cuenta. No bloquea la instalación — debe resolverla quien haga el diseño, revisando la documentación de cada herramienta.
