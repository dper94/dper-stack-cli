# Spec 004 — Distribución pública sin `gh`

- **Estado:** Aprobado
- **Fecha:** 2026-12-24
- **Depende de:** 001, 002, 003

## Contexto y objetivo

Hoy `dper-stack` solo lo puede usar quien tenga GitHub CLI (`gh`) y una cuenta con acceso a dos repositorios privados. Esta feature hace públicos ambos repositorios, elimina `gh` como requisito de uso y añade un instalador de un solo comando. El resultado esperado es que cualquier persona con Linux x86_64 instale y use el CLI sin cuenta de GitHub, sin Rust y sin pasos manuales.

## Usuarios

- **Usuario del CLI:** cualquier persona con Linux x86_64 y conexión a internet. No necesita `gh`, cuenta de GitHub ni permisos de administrador.
- **Responsable del CLI:** dueño de ambos repositorios. Los hace públicos y publica las versiones desde su equipo, con su sesión de `gh`.

## Conceptos y datos clave

- **Repositorio de origen:** `dper94/dper-stack`, que contiene las skills.
- **Repositorio del CLI:** `dper94/dper-stack-cli`.
- **Instalador:** script `install.sh`, situado en la raíz del repositorio del CLI.
- **Carpeta de instalación:** `~/.local/bin`. El programa queda en `~/.local/bin/dper-stack`.
- **Última versión:** la definida en el spec 002.
- **Archivo de configuración de la shell:** archivo que lee la shell del usuario al abrir una terminal y en el que se puede ampliar el `PATH`.
- **Shell compatible:** bash, zsh o fish, según la variable `SHELL`.

## Historias de usuario

- H1: Como usuario quiero instalar el CLI con un solo comando para empezar a usarlo sin preparar nada antes.
- H2: Como usuario quiero usar todas las funciones del CLI sin `gh` ni sesión para no depender de una cuenta de GitHub.
- H3: Como responsable quiero hacer públicos ambos repositorios con comprobaciones previas para no exponer información sensible.
- H4: Como usuario quiero instrucciones en el README para instalar, actualizar y desinstalar el CLI.

## Requisitos funcionales (criterios de aceptación en EARS)

### Instalación con un comando (H1)

- RF-1: CUANDO el usuario ejecuta `curl -fsSL https://raw.githubusercontent.com/dper94/dper-stack-cli/main/install.sh | sh`, EL SISTEMA instala la última versión como programa ejecutable en `~/.local/bin/dper-stack` (código de salida 0).
- RF-2: SI la carpeta de instalación no existe, ENTONCES EL SISTEMA la crea.
- RF-3: SI la suma SHA-256 del binario descargado no coincide con la publicada, ENTONCES EL SISTEMA informa de que la descarga no es válida y no instala el binario (código de salida 1).
- RF-4: SI el sistema operativo no es Linux o la arquitectura no es x86_64, ENTONCES EL SISTEMA indica la plataforma detectada y la admitida, y termina sin modificar el equipo (código de salida 1).
- RF-5: SI falta una herramienta del sistema que el instalador necesita, ENTONCES EL SISTEMA la nombra y termina sin modificar el equipo (código de salida 1).
- RF-6: SI la descarga falla o la última versión no contiene el binario o su suma, ENTONCES EL SISTEMA informa del fallo y no instala el binario (código de salida 1).
- RF-7: SI no se puede escribir el programa en la carpeta de instalación, ENTONCES EL SISTEMA muestra la ruta y el motivo (código de salida 1).
- RF-8: SI la instalación falla o se interrumpe, ENTONCES EL SISTEMA deja en la ubicación del programa lo que había antes o el programa nuevo completo, nunca uno a medias.
- RF-9: SI el instalador llega incompleto por un corte de red, ENTONCES EL SISTEMA no modifica el equipo.
- RF-10: CUANDO se ejecuta el instalador y ya hay un programa en la ubicación de instalación, EL SISTEMA lo reemplaza por la última versión sin pedir confirmación.
- RF-11: CUANDO termina la instalación, EL SISTEMA muestra la versión instalada y la ruta del programa.
- RF-12: SI la carpeta de instalación no está en el `PATH` y la shell es compatible, ENTONCES EL SISTEMA la añade al archivo de configuración de esa shell.
- RF-13: CUANDO el instalador modifica un archivo de configuración, EL SISTEMA muestra su ruta e indica que se abra otra terminal.
- RF-14: SI el archivo de configuración ya contiene la línea que añade el instalador, ENTONCES EL SISTEMA no la añade de nuevo.
- RF-15: SI la carpeta de instalación no está en el `PATH` y la shell no es compatible, ENTONCES EL SISTEMA indica qué carpeta hay que añadir al `PATH`, sin modificar ningún archivo de configuración.
- RF-16: DONDE la variable de entorno `DPER_STACK_NO_MODIFY_PATH` tiene el valor `1`, EL SISTEMA no modifica ningún archivo de configuración y, si la carpeta de instalación no está en el `PATH`, indica cómo añadirla.
- RF-17: SI no se puede modificar el archivo de configuración, ENTONCES EL SISTEMA conserva el programa instalado e indica cómo añadir la carpeta al `PATH` (código de salida 0).
- RF-18: SI otra copia de `dper-stack` tiene prioridad en el `PATH`, ENTONCES EL SISTEMA muestra su ruta y advierte de que se ejecutará esa copia (código de salida 0).

### Uso sin `gh` (H2)

- RF-19: CUANDO el CLI necesita las skills, EL SISTEMA las descarga de la rama principal del repositorio de origen sin ejecutar `gh` ni enviar credenciales.
- RF-20: CUANDO el CLI consulta o descarga la última versión, EL SISTEMA lo hace sin ejecutar `gh` ni enviar credenciales.
- RF-21: SI no hay conexión o GitHub no responde a tiempo, ENTONCES EL SISTEMA indica en `list`, `install`, `update` y `remove` que no se pudo conectar con GitHub y que se revise la conexión, sin modificar el proyecto ni el programa (código de salida 1).
- RF-22: SI GitHub responde con un error, ENTONCES EL SISTEMA muestra en `list`, `install`, `update` y `remove` el repositorio afectado y el código de la respuesta, sin modificar el proyecto ni el programa (código de salida 1).

### Publicación de los repositorios (H3)

- RF-23: CUANDO se prepara el cambio de visibilidad, EL SISTEMA analiza con Betterleaks los archivos y el historial completo de ambos repositorios, incluidas las referencias de los PR.
- RF-24: SI el análisis encuentra un secreto real, ENTONCES EL SISTEMA mantiene privados ambos repositorios hasta que el secreto se revoque y el responsable decida cómo retirarlo.
- RF-25: CUANDO el análisis termina sin secretos reales, EL SISTEMA pide confirmación expresa al responsable antes de cambiar la visibilidad.
- RF-26: CUANDO el responsable confirma, EL SISTEMA deja públicos `dper94/dper-stack` y `dper94/dper-stack-cli`, con sus nombres actuales.
- RF-27: EL SISTEMA incluye la licencia MIT en un archivo `LICENSE` en la raíz de ambos repositorios.
- RF-28: CUANDO los repositorios son públicos, EL SISTEMA activa en ambos la detección de secretos de GitHub y el bloqueo de los push que los contengan.
- RF-29: CUANDO los repositorios son públicos, EL SISTEMA exige en ambos un PR para cambiar `main`, también al responsable.
- RF-30: CUANDO los repositorios son públicos, EL SISTEMA bloquea en ambos el borrado de `main` y los push forzados a esa rama.

### Documentación (H4)

- RF-31: EL SISTEMA documenta en el `README` el comando de instalación de RF-1 y la plataforma admitida.
- RF-32: EL SISTEMA documenta en el `README` cómo actualizar el programa, con `dper-stack update` o repitiendo el comando de instalación.
- RF-33: EL SISTEMA documenta en el `README` cómo desinstalar el programa y quitar la línea del `PATH`.
- RF-34: EL SISTEMA documenta en el `README` qué archivos puede modificar el instalador y el uso de `DPER_STACK_NO_MODIFY_PATH`.
- RF-35: EL SISTEMA documenta en el `README` que una copia `0.6.0` o anterior necesita `gh` para actualizarse con `dper-stack update`, o volver a instalarse con el instalador.
- RF-36: EL SISTEMA describe `dper94/dper-stack` en `README.md` y `AGENTS.md` del repositorio del CLI sin llamarlo privado ni pedir `gh` para usar el CLI.

### Reglas transversales

- RF-37: EL SISTEMA conserva los comandos, las opciones, los avisos y los resultados definidos en los specs 001, 002 y 003, salvo lo indicado en «Integración con lo existente».
- RF-38: EL SISTEMA publica el binario y su suma con los mismos nombres de archivo que la versión `0.6.0`.

## Requisitos no funcionales

- RNF-1: Rendimiento — el instalador termina en menos de 15 s con una conexión de 10 Mbps o más.
- RNF-2: Rendimiento — se mantienen los umbrales de 001/RNF-2, 001/RNF-3, 002/RNF-1 y 002/RNF-2.
- RNF-3: Seguridad — el 100 % de las descargas del instalador y del CLI usa HTTPS con verificación de certificados, también en las redirecciones.
- RNF-4: Seguridad — el instalador usa `sudo` 0 veces y escribe 0 archivos permanentes fuera de la carpeta de instalación y del archivo de configuración de la shell.
- RNF-5: Privacidad — el instalador y el CLI envían 0 credenciales y 0 datos del usuario o del proyecto en sus peticiones.
- RNF-6: Disponibilidad — el instalador y el CLI hacen 0 peticiones a `api.github.com`, cuyo uso sin sesión está limitado por hora.
- RNF-7: Plataforma — el instalador pasa el 100 % de sus escenarios E2E con `dash` y con `bash` como intérprete.
- RNF-8: Plataforma — el binario mantiene 0 librerías dinámicas requeridas (002/RNF-3).
- RNF-9: Idioma — el 100 % de los textos propios del instalador y de los mensajes nuevos del CLI están en español.

## Restricciones y decisiones técnicas

- El CLI sigue en Rust en esta feature. La migración a TypeScript y Bun es una feature posterior.
- El instalador es un script para `sh`, sin extensiones propias de bash.
- `scripts/publish.sh` sigue usando la sesión de `gh` del responsable para crear las releases.
- La feature se publica como versión `0.7.0`.
- El historial de ambos repositorios no se reescribe.
- Los cambios se entregan mediante PR en cada repositorio.

## Integración con lo existente

- RF-21 y RF-22 sustituyen a 001/RF-28, 001/RF-29, 001/RF-30, 002/RF-18 y 003/RF-32 en lo relativo a `gh`, la sesión y el acceso de la cuenta.
- RF-1 y RF-31 sustituyen a 002/RF-22, que documentaba la instalación con `gh`.
- Quedan sin efecto las restricciones de 001 y 002 que exigen usar la sesión de `gh` en el CLI y mantener privado su repositorio.
- Las consultas automáticas que fallan siguen sin mostrar errores: 002/RF-11 y 003/RF-5 no cambian.
- Las copias `0.6.0` y anteriores buscan los nombres de archivo actuales en la release. RF-38 permite que se actualicen a la `0.7.0`.
- Mientras la última versión publicada sea la `0.6.0`, el instalador instalaría un programa que aún necesita `gh`. La `0.7.0` se publica antes de anunciar el comando de instalación.

## Casos límite ya cubiertos

- Se ejecuta el instalador en macOS o en ARM → RF-4.
- La conexión se corta mientras `sh` recibe el instalador → RF-9.
- La conexión se corta mientras se descarga el binario → RF-6, RF-8.
- Se ejecuta el instalador dos veces → RF-10, RF-14.
- Hay una copia anterior instalada con Cargo en `~/.cargo/bin` → RF-18.
- El usuario usa una shell distinta de bash, zsh y fish → RF-15.
- El archivo de configuración de la shell es de solo lectura → RF-17.
- `~/.local/bin` no admite escritura → RF-7.
- `gh` está instalado y tiene sesión → RF-19, RF-20.
- Muchos usuarios comparten la misma IP → RNF-6.
- No hay red al abrir el menú → 002/RF-11 y 003/RF-5, sin cambios.
- Se detecta como secreto el token ficticio de los tests → RF-24 solo se aplica a secretos reales.

## Fuera de alcance

- Migrar el CLI a TypeScript y compilarlo con Bun — se pospone a la siguiente feature.
- macOS, Windows y Linux ARM — descartado por ahora.
- Repositorios de origen privados o distintos de `dper94/dper-stack` — descartado.
- Firma criptográfica del binario — descartado por ahora; la suma SHA-256 detecta descargas dañadas, no una cuenta de GitHub comprometida.
- Comando para desinstalar el programa — descartado por ahora; se documenta en el `README`.
- Elegir la versión o la carpeta de instalación — descartado por ahora.
- Publicar versiones sin `gh` — descartado por ahora; solo afecta al responsable.
- Ocultar el correo del responsable en el historial — descartado.

## Criterios de finalización

- RF-1 a RF-22 y RF-38 cubiertos por escenarios E2E automatizados, y `cargo test` en verde.
- RF-23 a RF-30 comprobados consultando el estado real de ambos repositorios en GitHub, con el resultado del análisis guardado como evidencia.
- RF-31 a RF-36 comprobados siguiendo el `README`.
- RF-37 comprobado con los tests E2E existentes, adaptados solo donde este spec cambia el comportamiento.
- Cada RNF comprobado mediante un escenario E2E o una medición observable.
- La versión `0.7.0` está publicada y, en un entorno Linux x86_64 limpio, sin `gh` ni Rust, el comando de RF-1 la instala y `dper-stack install --all` instala las skills reales.
- Una copia `0.6.0` con `gh` y sesión se actualiza a la `0.7.0` con `dper-stack update`.

## Decisiones de la clarificación

- ¿Qué feature va primero? → La distribución pública, antes que la migración a TypeScript (elección del usuario; llega antes al público, aunque parte del trabajo se rehaga al migrar).
- ¿Se conserva el repositorio del CLI? → Sí, con el mismo nombre, historial y releases (permite que las copias instaladas se actualicen).
- ¿Hay algo inseguro en los repositorios? → No se encontraron secretos en el historial de ninguno el 2026-12-24. El análisis se repite antes del cambio de visibilidad, porque habrá commits nuevos.
- ¿Qué se hace con el correo personal de los commits? → Se deja como está (ya es público en otros repositorios del responsable).
- ¿Qué licencia se usa? → MIT en ambos repositorios (es corta, conocida y permite reutilizar el contenido).
- ¿Qué pasa si `~/.local/bin` no está en el `PATH`? → El instalador lo añade una sola vez y lo informa (evita un paso manual; se puede desactivar).
- ¿Qué plataformas se admiten? → Solo Linux x86_64 (es lo que se publica y se puede probar hoy).
- ¿Qué protecciones se activan? → Detección de secretos y `main` protegida (complementan a Betterleaks y aplican la regla de PR de `AGENTS.md`).
- ¿Se elimina `gh` por completo? → Solo para quien usa el CLI (el responsable ya lo tiene, y simplifica crear releases).
- ¿Quién autoriza el cambio de visibilidad? → El responsable, con una confirmación en ese momento (lo que alguien copie mientras sea público no se puede retirar).
- ¿Qué se decidió ya para la migración posterior? → Se hará en este mismo repositorio, mediante PR, con Bun 1.5 y las opciones `--aot --trim` si pasan todos los tests E2E, o la compilación normal si no (reducen un programa mínimo de 161 MB a unos 44 MB). Habrá que revisar RNF-8, porque los binarios de Bun probados requieren la glibc del sistema.

## Dudas abiertas

Ninguna.
