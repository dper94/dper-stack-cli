# Spec 005 — Migrar el CLI a TypeScript y Bun

- **Estado:** Aprobado
- **Fecha:** 2026-12-24
- **Depende de:** 001, 002, 003, 004

## Contexto y objetivo

El CLI, sus tests y su publicación dependen de Rust. El responsable quiere mantenerlo en TypeScript, compilado a un binario con Bun 1.5. Esta feature sustituye la implementación sin cambiar lo que ve el usuario: mismos comandos, menú, textos y resultados. El resultado esperado es que las copias instaladas pasen a la versión nueva con una actualización normal y que el repositorio quede sin Rust.

## Usuarios

- **Usuario del CLI:** cualquier persona con Linux x86_64 y glibc. No necesita Bun, Rust ni cuenta de GitHub.
- **Responsable del CLI:** desarrolla, prueba y publica desde su equipo, con Bun y su sesión de `gh`.

## Conceptos y datos clave

- **Versión en Rust:** la `0.7.0`, última publicada antes de esta feature.
- **Versión nueva:** la `0.8.0`, primera publicada desde TypeScript.
- **Suite de referencia:** los tests E2E en Rust que existen al empezar: 51 sin red y 8 con GitHub real.
- **Binario comprimido:** el mismo programa de la release en formato gzip, para reducir la descarga.
- **Sistema compatible:** Linux x86_64 con glibc 2.17 o posterior. Alpine y otros sistemas con musl no lo son.

## Historias de usuario

- H1: Como usuario quiero que la versión nueva se comporte igual que la anterior para no tener que aprender ni ajustar nada.
- H2: Como usuario quiero pasar a la versión nueva con `dper-stack update` para no reinstalar a mano.
- H3: Como usuario quiero instalarla con el mismo comando, y saber si mi sistema no es compatible, para no quedarme con un programa que no arranca.
- H4: Como responsable quiero desarrollar, probar y publicar el CLI solo con Bun para mantener un único lenguaje.

## Requisitos funcionales (criterios de aceptación en EARS)

### Mismo comportamiento (H1)

- RF-1: EL SISTEMA conserva los comandos, las opciones, los textos, las salidas y los códigos de salida definidos en los specs 001 a 004, salvo lo indicado en «Integración con lo existente».
- RF-2: EL SISTEMA conserva las pantallas, las teclas, los colores y las animaciones del menú definidos en los specs 001 a 003.
- RF-3: CUANDO se instala, reemplaza o elimina una skill, EL SISTEMA deja en el proyecto los mismos archivos, contenidos y permisos de ejecución que la versión en Rust.
- RF-4: SI una operación se interrumpe o falla, ENTONCES EL SISTEMA deja cada skill y el programa en su estado anterior completo o en el nuevo completo, como exigen 001/RF-32, 002/RF-20 y 003/RF-29.
- RF-5: CUANDO el CLI necesita las skills o una versión nueva, EL SISTEMA las descarga sin ejecutar `curl` ni ningún otro programa externo.
- RF-6: DONDE el entorno define un proxy en `HTTPS_PROXY`, EL SISTEMA lo usa en las descargas del CLI.
- RF-7: EL SISTEMA ignora los archivos `.env`, `bunfig.toml`, `package.json` y `tsconfig.json` de la carpeta donde se ejecuta.

### Actualización (H2)

- RF-8: EL SISTEMA publica en cada release el binario sin comprimir y su suma, con los nombres de archivo de la versión `0.7.0`.
- RF-9: EL SISTEMA publica en cada release el binario comprimido.
- RF-10: CUANDO se ejecuta `dper-stack update` en una copia `0.7.0`, o en una copia `0.6.0` con `gh` y sesión, EL SISTEMA la reemplaza por la versión nueva (código de salida 0).
- RF-11: CUANDO la versión nueva se actualiza a una posterior, EL SISTEMA descarga el binario comprimido.
- RF-12: SI el programa descargado no se puede descomprimir o no coincide con la suma publicada, ENTONCES EL SISTEMA informa de que la descarga no es válida y conserva el programa actual (código de salida 1).
- RF-13: SI la última versión no contiene el binario comprimido o la suma, ENTONCES EL SISTEMA informa de que la versión está incompleta y conserva el programa actual (código de salida 1).

### Instalación (H3)

- RF-14: CUANDO el usuario ejecuta el comando de instalación de 004/RF-1 en un sistema compatible, EL SISTEMA instala la última versión a partir del binario comprimido (código de salida 0).
- RF-15: SI el sistema no tiene glibc 2.17 o posterior, ENTONCES EL SISTEMA indica que hace falta y termina sin modificar el equipo (código de salida 1).
- RF-16: SI el programa descargado por el instalador no se puede descomprimir o no coincide con la suma publicada, ENTONCES EL SISTEMA informa de que la descarga no es válida y conserva la copia anterior (código de salida 1).

### Desarrollo y publicación (H4)

- RF-17: EL SISTEMA supera la suite de referencia, ejecutada sobre el binario compilado desde TypeScript, antes de que se elimine el código en Rust. Solo se adaptan los casos que cambian en «Integración con lo existente».
- RF-18: EL SISTEMA incluye, para cada test de la suite de referencia, un test E2E en TypeScript que comprueba los mismos casos.
- RF-19: CUANDO el responsable ejecuta el comando de publicación, EL SISTEMA aplica las comprobaciones de 002/RF-1 a 002/RF-5 al código en TypeScript y crea la release con sus tres archivos.
- RF-20: SI el binario comprimido no reproduce exactamente el binario publicado, ENTONCES EL SISTEMA no crea la release e indica el motivo (código de salida 1).
- RF-21: EL SISTEMA no conserva en el repositorio código, configuración ni instrucciones de desarrollo de Rust.

### Documentación (H3, H4)

- RF-22: EL SISTEMA documenta en el `README` los sistemas compatibles.
- RF-23: EL SISTEMA advierte en el `README` de que una copia `0.7.0` o anterior deja de arrancar si se actualiza en un sistema con musl.
- RF-24: EL SISTEMA documenta en el `README` cómo desarrollar, probar y publicar el CLI con Bun.

## Requisitos no funcionales

- RNF-1: Rendimiento — el instalador termina en menos de 30 s con una conexión de 10 Mbps.
- RNF-2: Rendimiento — la pantalla principal aparece en menos de 500 ms, también con las consultas automáticas en curso.
- RNF-3: Rendimiento — se mantienen los umbrales de 001/RNF-3 y 002/RNF-2.
- RNF-4: Tamaño — el binario comprimido ocupa como máximo 30 MB.
- RNF-5: Plataforma — el binario arranca y lista las skills en Debian estable y en Ubuntu 20.04, sin instalar paquetes adicionales.
- RNF-6: Plataforma — el binario ejecuta 0 instrucciones que exijan AVX2.
- RNF-7: Seguridad — el 100 % de las descargas del CLI usa HTTPS con verificación de certificados, también en las redirecciones.
- RNF-8: Privacidad — el CLI envía 0 credenciales, 0 datos del proyecto y 0 peticiones a dominios distintos de los que sirven los repositorios y las releases de `dper94` en GitHub.
- RNF-9: Calidad — la comprobación de tipos con `strict: true` termina con 0 errores, y el código contiene 0 usos de `any`.
- RNF-10: Idioma — el 100 % de los textos propios del CLI están en español.

## Restricciones y decisiones técnicas

- El CLI y sus tests se escriben en TypeScript y se ejecutan y compilan con Bun 1.5.
- El binario se compila con `--aot` y `--trim` si todos los tests pasan sobre él. Si no pasan, se recurre a la compilación normal, previa consulta al dueño, porque su tamaño incumpliría RNF-1 y RNF-4.
- `install.sh` sigue siendo un script para `sh` y usa `curl`.
- La publicación se hace desde el equipo del responsable, con su sesión de `gh`.
- La feature se publica como versión `0.8.0`.
- Se mantienen el repositorio, su nombre, su historial y sus releases. Los cambios se entregan mediante PR.

## Integración con lo existente

- RNF-1 sustituye a 004/RNF-1: el límite de instalación pasa de 15 s a 30 s.
- RNF-5 y RF-15 sustituyen a 002/RNF-3 y 004/RNF-8: el binario deja de tener 0 librerías dinámicas y requiere glibc.
- Desaparece el error por falta de `curl` al usar el CLI, asumido en el diseño 004. El instalador lo conserva.
- El detalle técnico que acompaña a los errores de conexión puede cambiar, porque ya no procede de `curl`. El resto del mensaje no cambia.
- Quedan sin efecto las restricciones de los specs 001 a 004 que fijan Rust, `Cargo.toml` y `cargo test`.
- El `README` conserva la indicación de quitar una copia instalada con Cargo, porque afecta a usuarios de versiones anteriores.

## Casos límite ya cubiertos

- El proyecto donde se ejecuta tiene un `.env` o un `bunfig.toml` → RF-7.
- Se instala en Alpine → RF-15.
- Una copia `0.7.0` se actualiza en Alpine → RF-23.
- El equipo tiene un procesador sin AVX2 → RNF-6.
- El equipo no tiene certificados del sistema instalados → RNF-5.
- La descarga comprimida llega cortada → RF-12, RF-16.
- Se pulsa Ctrl+C o se mata el proceso durante una copia → RF-4.
- La release se publica sin el binario comprimido → RF-13.
- Un test pasa en Rust, pero su traducción no comprueba lo mismo → RF-17, RF-18.

## Fuera de alcance

- Funciones, comandos o textos nuevos — se pospone a features futuras.
- Linux ARM64, macOS, Windows y sistemas con musl — descartado por ahora.
- Firma criptográfica del binario — descartado por ahora.
- Publicar el CLI en npm — descartado.
- Reescribir `install.sh` en TypeScript — descartado; debe funcionar antes de tener el programa.
- Publicar con GitHub Actions — descartado por ahora.

## Criterios de finalización

- La suite de referencia pasa sobre el binario nuevo, con la evidencia guardada antes de eliminar el código en Rust.
- Todos los RF cubiertos por escenarios E2E automatizados y `bun test` en verde, salvo RF-17 y RF-21, que se comprueban con la evidencia guardada y el contenido del repositorio.
- Cada RNF comprobado mediante un escenario E2E o una medición observable.
- La versión `0.8.0` está publicada, y una copia `0.7.0` y otra `0.6.0` se actualizan a ella.
- En un Debian limpio, el comando del `README` la instala y el recorrido integrado del spec 004 se completa sin errores.

## Decisiones de la clarificación

- ¿Cómo se resuelve el tamaño del binario? → Se añade una versión comprimida y el límite de instalación sube a 30 s (los programas de prueba ocuparon entre 41 y 51 MB, y entre 17 y 22 MB comprimidos).
- ¿Por qué se mantiene el binario sin comprimir? → Las copias `0.7.0` y anteriores solo saben descargar ese archivo.
- ¿Qué pasa con los sistemas sin glibc? → El instalador lo explica y no instala nada (un segundo binario para musl duplicaría la compilación y las pruebas).
- ¿Qué se hace con los tests en Rust? → Se ejecutan primero sobre el binario nuevo y después se traducen a TypeScript (demuestra que el comportamiento no cambió y deja un solo lenguaje).
- ¿Se aprovecha para añadir algo? → No (así cualquier diferencia es un fallo de la migración).
- ¿Cómo se compila? → Con `--aot --trim` si pasan todos los tests (reducen el binario de 161 MB a unos 41–51 MB, pero son opciones experimentales).
- ¿Se conserva el repositorio? → Sí, con el mismo nombre y mediante PR (mantiene el historial, las releases y las actualizaciones).
- ¿Por qué ignorar los `.env` del proyecto? → En una prueba, la compilación normal de Bun cargó un `.env` ajeno, y el CLI se ejecuta dentro de proyectos de terceros.
- ¿Es viable? → Sí, según las pruebas del 2026-12-24: el binario arrancó en Debian estable y en Ubuntu 20.04, descargó las skills reales e intercambió dos carpetas de forma atómica.

## Dudas abiertas

Ninguna.
