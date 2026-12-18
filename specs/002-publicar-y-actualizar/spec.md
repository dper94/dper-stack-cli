# Spec 002 — Publicar y actualizar el CLI

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Depende de:** 001

## Contexto y objetivo

Hoy `dper-stack` solo se puede instalar compilándolo con Rust, y nada avisa de que la copia instalada se ha quedado atrás. Esta feature publica cada versión como un binario listo para usar, avisa cuando hay una más nueva y permite actualizar desde el propio CLI. El resultado esperado es que publicar cueste ejecutar un comando, y actualizar, elegir una opción o ejecutar otro.

## Usuarios

- **Quien mantiene el CLI:** publica versiones desde el repositorio privado `dper94/dper-stack-cli`.
- **Quien usa el CLI:** la misma persona, en uno o varios equipos Linux x86_64, con GitHub CLI (`gh`) y una sesión que tiene acceso a ese repositorio. No necesita Rust.

## Conceptos y datos clave

- **Versión:** número `MAYOR.MENOR.PARCHE`, por ejemplo `0.2.0`. Se compara número a número: `0.10.0` es posterior a `0.9.0`.
- **Etiqueta de versión:** etiqueta de git con la forma `vMAYOR.MENOR.PARCHE`, por ejemplo `v0.2.0`.
- **Versión publicada:** publicación de GitHub (release) asociada a una etiqueta de versión. Contiene el binario y su suma de comprobación SHA-256.
- **Última versión:** la versión publicada más reciente según GitHub, sin contar borradores ni versiones preliminares.
- **Versión instalada:** la del programa que se está ejecutando.

## Historias de usuario

- H1: Como responsable del CLI quiero publicar una versión con un solo comando para no compilar ni subir archivos a mano.
- H2: Como usuario quiero saber que hay una versión nueva al usar el CLI para no quedarme con una antigua.
- H3: Como usuario quiero actualizar desde el menú o con un comando para tener la última versión sin pasos manuales.
- H4: Como usuario quiero instalar el CLI en otro equipo sin Rust para usarlo allí con mi sesión de `gh`.

## Requisitos funcionales (criterios de aceptación en EARS)

### Publicación (H1)

- RF-1: CUANDO el responsable ejecuta el comando de publicación en su equipo, EL SISTEMA ejecuta los tests que no necesitan red y compila el binario de la versión declarada en `Cargo.toml`.
- RF-2: CUANDO los tests y la compilación terminan bien, EL SISTEMA crea la etiqueta de versión y la versión publicada con el binario y su suma SHA-256.
- RF-3: SI los tests o la compilación fallan, ENTONCES EL SISTEMA no crea la versión publicada e indica qué paso falló (código de salida 1).
- RF-4: SI hay cambios sin guardar, el código no coincide con `main` en GitHub o el binario no responde con la versión de `Cargo.toml`, ENTONCES EL SISTEMA no crea la versión publicada e indica el motivo (código de salida 1).
- RF-5: SI la etiqueta de esa versión ya existe en GitHub, ENTONCES EL SISTEMA no publica nada, conserva lo que hay y lo indica (código de salida 1).

### Aviso de versión nueva (H2)

- RF-6: CUANDO se abre el menú principal, EL SISTEMA consulta la última versión sin impedir el uso del menú mientras espera la respuesta.
- RF-7: CUANDO la consulta encuentra una versión posterior a la instalada con el menú principal abierto, EL SISTEMA muestra en él un mensaje con la versión nueva y la instalada («Hay una versión nueva: 0.2.0 (tienes la 0.1.0)»).
- RF-8: CUANDO aparece el aviso en el menú, EL SISTEMA añade la opción «Actualizar a <versión>» y mantiene seleccionada la misma opción que antes.
- RF-9: CUANDO `dper-stack list` o `dper-stack install` terminan bien en una terminal y hay una versión posterior a la instalada, EL SISTEMA muestra al final, en la salida de error, una línea con ambas versiones y el comando `dper-stack update`.
- RF-10: SI la salida de error no es una terminal, ENTONCES EL SISTEMA no muestra el aviso en `list` ni en `install`.
- RF-11: SI la consulta falla o no responde a tiempo, ENTONCES EL SISTEMA continúa sin aviso, sin mensaje de error y sin cambiar el código de salida.
- RF-12: SI la versión instalada es igual o posterior a la última, ENTONCES EL SISTEMA no muestra ningún aviso.

### Actualización (H3)

- RF-13: CUANDO el usuario ejecuta `dper-stack update` o elige la opción del menú y hay una versión posterior, EL SISTEMA descarga el binario de la última versión y reemplaza con él el programa en ejecución, en su misma ubicación.
- RF-14: CUANDO termina la actualización, EL SISTEMA muestra la versión anterior y la nueva, indica que se vuelva a abrir `dper-stack` y termina (código de salida 0).
- RF-15: CUANDO el usuario ejecuta `dper-stack update` y ya tiene la última versión o una posterior, EL SISTEMA lo informa con la versión instalada y no modifica el programa (código de salida 0).
- RF-16: SI la suma SHA-256 del binario descargado no coincide con la publicada, ENTONCES EL SISTEMA informa de que la descarga no es válida y conserva el programa actual (código de salida 1).
- RF-17: SI no hay permiso para reemplazar el programa, ENTONCES EL SISTEMA muestra su ruta y el motivo, y conserva el programa actual (código de salida 1).
- RF-18: SI `gh` no está instalado, no tiene una sesión válida o no puede acceder al repositorio, ENTONCES EL SISTEMA indica en `dper-stack update` cómo resolver ese caso concreto y conserva el programa actual (código de salida 1).
- RF-19: SI la descarga falla o la última versión no contiene el binario o su suma, ENTONCES EL SISTEMA informa del fallo y conserva el programa actual (código de salida 1).
- RF-20: SI la actualización se interrumpe, ENTONCES EL SISTEMA deja en su ubicación el programa anterior completo o el nuevo completo, nunca uno a medias.
- RF-21: SI todavía no hay ninguna versión publicada, ENTONCES EL SISTEMA lo informa en `dper-stack update` y conserva el programa actual (código de salida 1).

### Instalación en otro equipo (H4)

- RF-22: EL SISTEMA documenta en el `README` un comando de una línea que, con `gh` y sin Rust, descarga el binario de la última versión y lo deja ejecutable en `~/.local/bin/dper-stack`.
- RF-23: EL SISTEMA documenta en el `README` cómo comprobar que `~/.local/bin` está en el `PATH` y cómo publicar una versión.

### Reglas transversales

- RF-24: CUANDO el usuario ejecuta `dper-stack --version`, EL SISTEMA muestra `dper-stack <versión>` en la salida estándar, sin usar la red (código de salida 0).
- RF-25: EL SISTEMA no actualiza el programa sin que el usuario lo pida.

## Requisitos no funcionales

- RNF-1: Rendimiento — con la consulta de versión en curso, el menú principal sigue apareciendo en menos de 500 ms.
- RNF-2: Rendimiento — la consulta de versión añade como máximo 1 s a la duración de `list` e `install`.
- RNF-3: Plataforma — el binario publicado arranca en Linux x86_64 con 0 librerías dinámicas requeridas.
- RNF-4: Accesibilidad — con el aviso y la opción de actualizar visibles, la pantalla principal cabe completa en 80 × 24, incluido el cerebro.
- RNF-5: Seguridad y privacidad — el token de GitHub aparece 0 veces en la salida y en los archivos que escribe el CLI, y la consulta de versión guarda 0 archivos en el equipo.
- RNF-6: Idioma — el 100 % de los textos propios nuevos están en español.

## Restricciones y decisiones técnicas

- Se mantiene el stack del spec 001: Rust y acceso a GitHub mediante la sesión de `gh`, sin pedir ni guardar tokens.
- La publicación se hace desde el equipo del responsable, con su sesión de `gh` y sin GitHub Actions. Las versiones se publican en las releases de `dper94/dper-stack-cli`, que sigue siendo privado.
- La versión del CLI se declara solo en `Cargo.toml`.
- Se publica un único binario, para Linux x86_64.

## Integración con lo existente

- La pantalla principal (001/RF-1) pasa a tener una cuarta opción solo cuando hay una versión nueva. Sin versión nueva, no cambia.
- El cerebro ocupa hoy las 24 filas disponibles junto con el menú. El aviso y la opción nueva usarán las dos líneas en blanco que rodean el título.
- `list` conserva su salida estándar (001/RF-17): el aviso va siempre a la salida de error.
- Los mensajes de fallo de `gh` siguen el criterio de 001/RF-28 a 001/RF-30, pero nombran el repositorio del CLI.
- Las copias ya instaladas con `cargo install` se actualizan en su ubicación actual, `~/.cargo/bin`.

## Casos límite ya cubiertos

- El usuario elige una opción antes de que llegue la respuesta de la consulta → RF-6.
- El aviso llega mientras el usuario se mueve por el menú → RF-8.
- No hay red, no hay `gh` o la cuenta no ve el repositorio del CLI al abrir el menú → RF-11.
- Una copia de desarrollo es más nueva que la última versión publicada → RF-12, RF-15.
- Se pasa de `0.9.0` a `0.10.0` → RF-7, según la definición de «Versión».
- La salida de `list` se usa en un script → RF-9, RF-10.
- El programa está en una carpeta del sistema sin permiso de escritura → RF-17.
- Se corta la red o se pulsa Ctrl+C durante la actualización → RF-19, RF-20.
- Se intenta publicar código que no está en `main` → RF-4.
- Se vuelve a publicar una versión existente, por ejemplo por no cambiar `Cargo.toml` → RF-5.

## Fuera de alcance

- macOS, Windows y Linux ARM — descartado por ahora.
- Actualización automática sin confirmación — descartado.
- Volver a una versión anterior y versiones preliminares — descartado por ahora.
- Firma criptográfica del binario — descartado por ahora; la suma SHA-256 detecta descargas dañadas, no una cuenta de GitHub comprometida.
- Mostrar las novedades de cada versión en el CLI — descartado por ahora.
- Avisar de skills desactualizadas y desinstalarlas — se pospone a una feature futura.

## Criterios de finalización

- Todos los RF cubiertos por escenarios E2E automatizados y `cargo test` en verde, salvo RF-22 y RF-23, que se comprueban siguiendo el `README`.
- Cada RNF comprobado mediante un escenario E2E o una medición observable.
- La versión `0.2.0` está publicada con el comando de publicación y se instala con el comando del `README`.
- Un programa con una versión anterior a la última publicada que ya incluya esta feature muestra el aviso y se actualiza con `gh` y el repositorio reales.

## Decisiones de la clarificación

- ¿Cómo se publica? → Con un script en el equipo del responsable. Al principio se eligió GitHub Actions; el 2026-12-18 se cambió porque GitHub no lanzó ninguna ejecución al probarlo y la cuenta muestra Actions bloqueado (no depende de la facturación ni gasta minutos, a cambio de publicar siempre desde un equipo con Rust).
- ¿Dónde se avisa? → En el menú y en `list` e `install` (también se entera quien solo usa comandos).
- ¿Cómo se actualiza? → Con una opción del menú y con `dper-stack update` (cómodo en ambos usos, sin cambiar el programa sin permiso).
- ¿Cómo se instala en otro equipo? → Con una línea que usa `gh` (no hay un script que mantener).
- ¿Cuándo se consulta la versión? → En cada uso y sin guardar nada (la consulta tardó entre 0,6 y 0,9 s y no bloquea el menú).
- ¿Qué pasa si la consulta falla? → Nada visible (no debe estorbar a quien solo quiere instalar skills).
- ¿Qué ocurre al terminar de actualizar? → El CLI termina y pide volver a abrirlo (evita seguir con la versión antigua en ejecución).
- ¿Qué binario se publica? → Uno sin dependencias del sistema (uno compilado en un Ubuntu reciente podría no arrancar en un Linux más antiguo).
- ¿Cómo llega el aviso a la versión 0.1.0 ya instalada? → No llega: hay que instalar a mano la 0.2.0, la primera que sabe buscar actualizaciones.
