# Spec 003 — Gestionar las skills instaladas

- **Estado:** Aprobado
- **Fecha:** 2026-12-18
- **Depende de:** 001, 002

## Contexto y objetivo

`dper-stack` instala skills en un proyecto, pero después no dice si han cambiado en el repositorio de origen ni permite quitarlas. Esta feature avisa de las skills del proyecto que difieren de las de `dper94/dper-stack`, las actualiza y las elimina, todas o por selección. El resultado esperado es mantener las skills de cada proyecto al día sin revisar ni borrar carpetas a mano.

## Usuarios

- **Dueño de las skills:** las mantiene en `dper94/dper-stack` y las usa en varios proyectos, en Linux, con `gh` y una sesión con acceso a ese repositorio.

## Conceptos y datos clave

- **Repositorio de origen, carpeta de destino y raíz del proyecto:** los mismos que en el spec 001. Las carpetas de destino son `.claude/skills` y `.agents/skills`.
- **Skill propia instalada:** carpeta situada en una carpeta de destino cuyo nombre coincide con el de una skill del repositorio de origen.
- **Skill ajena:** cualquier otra carpeta de las carpetas de destino, incluidas las skills retiradas del repositorio de origen.
- **Skill distinta:** skill propia instalada cuyos archivos difieren de los del origen en al menos una carpeta de destino, ya sea por contenido, por archivos que faltan o por archivos que sobran. Puede deberse a un cambio en el origen o a una edición local: el CLI no los distingue.
- **Skill nueva:** skill del origen que no está en ninguna carpeta de destino de un proyecto que sí tiene alguna skill propia. Puede ser una recién publicada, una que no se quiso instalar o una que se eliminó: el CLI no las distingue.

## Historias de usuario

- H1: Como dueño de las skills quiero saber que las de un proyecto difieren de las de origen para no trabajar con versiones antiguas.
- H2: Como dueño de las skills quiero actualizar todas las nuevas y distintas o solo las que elija para ponerlas al día sin reinstalar el resto.
- H3: Como dueño de las skills quiero eliminar todas las propias o solo las que elija para quitar las que un proyecto no necesita.

## Requisitos funcionales (criterios de aceptación en EARS)

### Aviso de skills nuevas o distintas (H1)

- RF-1: CUANDO se abre el menú principal en un proyecto con alguna carpeta en sus carpetas de destino, EL SISTEMA compara las skills del proyecto con las del origen sin impedir el uso del menú mientras tanto.
- RF-2: CUANDO la comparación encuentra skills nuevas o distintas con el menú principal abierto, EL SISTEMA añade la opción «Actualizar skills (N)», donde N es el número de skills nuevas y distintas, y mantiene seleccionada la misma opción que antes.
- RF-3: CUANDO `dper-stack list` termina bien en una terminal y hay skills nuevas o distintas en el proyecto, EL SISTEMA muestra al final, en la salida de error, una línea con su número y el comando `dper-stack update --skills`.
- RF-4: SI la salida de error no es una terminal, ENTONCES EL SISTEMA no muestra en `list` el aviso de skills nuevas o distintas.
- RF-5: SI la comparación del menú o de `list` falla, ENTONCES EL SISTEMA continúa sin ese aviso, sin mensaje de error y sin cambiar el código de salida.
- RF-6: SI no hay skills nuevas ni distintas, ENTONCES EL SISTEMA no muestra el aviso ni la opción de actualizarlas.

### Actualización de skills (H2)

- RF-7: CUANDO el usuario elige «Actualizar skills (N)», EL SISTEMA muestra las skills nuevas, señaladas como tales, y las distintas, todas marcadas, y permite desmarcar las que no quiera.
- RF-8: CUANDO el usuario ejecuta `dper-stack update --skills` sin nombres, EL SISTEMA selecciona todas las skills nuevas y distintas.
- RF-9: CUANDO el usuario ejecuta `dper-stack update --skills` con uno o más nombres, EL SISTEMA selecciona solo las skills nuevas o distintas que tengan esos nombres.
- RF-10: CUANDO hay skills seleccionadas para actualizar y una terminal interactiva, EL SISTEMA lista cada una con sus carpetas de destino, advierte de que se perderán los cambios locales y pide una única confirmación antes de modificar ningún archivo.
- RF-11: CUANDO se confirma la actualización, EL SISTEMA deja cada skill distinta seleccionada idéntica a la del origen en las carpetas de destino donde ya estaba instalada.
- RF-12: EL SISTEMA no instala, durante una actualización, una skill distinta en carpetas de destino donde no estaba.
- RF-35: CUANDO se confirma la actualización, EL SISTEMA instala cada skill nueva seleccionada en las carpetas de destino que ya contienen alguna skill propia.
- RF-13: CUANDO se pide actualizar skills y todas las indicadas son idénticas al origen, EL SISTEMA informa de que están al día y no modifica el proyecto (código de salida 0).
- RF-14: CUANDO el usuario ejecuta `dper-stack update` sin `--skills`, EL SISTEMA actualiza solo el programa, como define el spec 002.

### Eliminación de skills (H3)

- RF-15: MIENTRAS el proyecto tiene alguna carpeta en sus carpetas de destino, EL SISTEMA muestra en el menú principal la opción «Eliminar skills».
- RF-16: CUANDO el usuario elige «Eliminar skills», EL SISTEMA muestra las skills propias instaladas, ninguna marcada, y permite marcar una, varias o todas.
- RF-17: CUANDO el usuario ejecuta `dper-stack remove --all`, EL SISTEMA selecciona todas las skills propias instaladas.
- RF-18: CUANDO el usuario ejecuta `dper-stack remove` con uno o más nombres, EL SISTEMA selecciona solo esas skills.
- RF-19: CUANDO hay skills seleccionadas para eliminar y una terminal interactiva, EL SISTEMA lista cada una con sus carpetas de destino, señala las distintas como posibles cambios locales que se perderán y pide una única confirmación antes de borrar ningún archivo.
- RF-20: CUANDO se confirma la eliminación, EL SISTEMA borra cada skill seleccionada de todas las carpetas de destino donde esté instalada.
- RF-21: CUANDO se pide eliminar con el menú o con `--all` y no hay ninguna skill propia instalada, EL SISTEMA lo informa y no modifica el proyecto (código de salida 0).
- RF-22: SI se ejecuta `dper-stack remove` sin nombres ni `--all`, o con ambos a la vez, ENTONCES EL SISTEMA explica el uso correcto y no modifica el proyecto (código de salida 1).

### Reglas transversales

- RF-23: CUANDO el usuario indica `--yes` en `update --skills` o en `remove`, EL SISTEMA omite la confirmación.
- RF-24: SI hay skills que actualizar o eliminar, no hay una terminal interactiva y falta `--yes`, ENTONCES EL SISTEMA lista las skills afectadas, indica el uso de `--yes` y no modifica el proyecto (código de salida 1).
- RF-25: SI algún nombre indicado no corresponde a una skill propia instalada ni, al actualizar, a una nueva, ENTONCES EL SISTEMA muestra esos nombres y los que se pueden elegir, y no modifica el proyecto (código de salida 1).
- RF-26: SI el usuario rechaza la confirmación o cancela la selección, ENTONCES EL SISTEMA termina sin modificar el proyecto (código de salida 0).
- RF-27: SI el usuario intenta continuar una selección del menú sin marcar ninguna skill, ENTONCES EL SISTEMA pide marcar al menos una y permanece en la lista.
- RF-28: EL SISTEMA no ofrece, modifica ni borra skills ajenas.
- RF-29: SI la actualización o la eliminación falla o se interrumpe, ENTONCES EL SISTEMA deja, en la ubicación de cada skill en cada carpeta de destino, la versión anterior completa, la nueva completa o ninguna si se estaba eliminando, nunca una a medias.
- RF-30: SI la actualización o la eliminación de alguna skill falla, ENTONCES EL SISTEMA muestra cuáles se completaron, cuáles no y el motivo (código de salida 1).
- RF-31: CUANDO termina una actualización o una eliminación sin fallos, EL SISTEMA muestra, por carpeta de destino, las skills afectadas (código de salida 0).
- RF-32: SI `gh` no está disponible, no tiene una sesión válida, no puede acceder al origen o la descarga falla, ENTONCES EL SISTEMA indica en `update --skills` y en la eliminación cómo resolver ese caso, y no modifica el proyecto (código de salida 1).
- RF-33: SI una carpeta de destino, su carpeta superior o la ubicación de una skill seleccionada es un enlace simbólico o un archivo, ENTONCES EL SISTEMA muestra la ruta afectada en `update --skills` y en la eliminación, y no modifica el proyecto (código de salida 1).
- RF-34: EL SISTEMA muestra en la pantalla principal el cerebro de 14 filas definido en «Dibujo del cerebro».

## Requisitos no funcionales

- RNF-1: Rendimiento — con la comparación de skills en curso, el menú principal sigue apareciendo en menos de 500 ms.
- RNF-2: Rendimiento — el aviso de skills nuevas o distintas en `list` añade 0 peticiones a GitHub a las que `list` ya hace.
- RNF-3: Accesibilidad — la pantalla principal cabe completa en 80 × 24, incluido el cerebro, con el aviso de versión nueva y las seis opciones visibles, y el 100 % de las acciones nuevas del menú se pueden realizar solo con el teclado.
- RNF-4: Seguridad y privacidad — el token de GitHub aparece 0 veces en la salida y en los archivos que escribe el CLI, y la feature añade 0 archivos de registro al proyecto.
- RNF-5: Idioma — el 100 % de los textos propios nuevos están en español.

## Restricciones y decisiones técnicas

- Se mantiene el stack de los specs 001 y 002: Rust y acceso a GitHub mediante la sesión de `gh`.
- Las diferencias se detectan comparando los archivos con el origen, sin guardar un registro de lo instalado.
- La feature se publica como versión `0.3.0`.

## Integración con lo existente

- El menú principal pasa de tres opciones fijas a un máximo de seis, en este orden: «Actualizar a <versión>», «Actualizar skills (N)», «Instalar todas», «Elegir skills», «Eliminar skills» y «Salir».
- El aviso y la opción de versión nueva (002/RF-7, 002/RF-8) no cambian.
- El cerebro pasa de 16 a 14 filas y conserva el ancho, los colores, la animación y el comportamiento con `NO_COLOR` (001/RF-38, 001/RF-39). Si no cabe, se sigue ocultando (001/RF-40).
- `list` conserva su salida estándar (001/RF-17). Si también hay una versión nueva del CLI, muestra ambos avisos.
- Para decidir si una skill es distinta se usa la misma comparación que para los conflictos de instalación.

### Dibujo del cerebro

```text
                _,,~~~^^^"^^^~~_  _~~^^^"^^^~~~,,_
          _=~^"`  _,~    _=     ||     =_    ~,_  '"^~=_
      _=^"  ,~    "=_    \_     ||     _/    _="    ~,  "^=_
    _/`    '\_     __)    _/>   ||   <\_    (__     _/`    '\_
   /` _/     _/- =(_    <"`     ||     '">    _)= -\_     \_ '\
  /   (_  <_`      "\.   "^,    ||    ,^"   ./"      '_>  _)   \
 '_    `   '"\    ,<"    _="    ||    "=_    ">,    /"`   '    _`
  "_ -,_   _,~^"^^~=,~~""`"^~   ||   ~^"'""~~,=~^^"^~,_   _,- _"
   '^,_ ```_,,,-~~=,,__,,~~^    ||    ^~~,,__,,=~~-,,,_''' _,^`
      `"=~,,__      ___,,,=~~^^"`'"^^~~=,,,___      __,,~="'
              ''___,,=~~^"\  /=~~~~=\  /"^~~=,,___``
            _^"`,=~~~^^"` ) (=~~~~~~=) ( '"^^~~~=,'"^_
             ",__~-^^""__,/  \=~~~~=/  \,__""^^-~__,"
                `""^^^^""'    \____/    `""^^^^""'
```

## Casos límite ya cubiertos

- Una skill editada a mano se muestra como distinta → RF-2, RF-10.
- Una skill está instalada en las dos carpetas y solo difiere en una → RF-2 la cuenta una vez; RF-11 la deja idéntica en ambas.
- Una skill está solo en `.claude/skills` → RF-12.
- Una skill se retiró del repositorio de origen → RF-28, por ser ajena.
- El proyecto solo tiene skills ajenas → RF-21; tampoco se ofrecen las nuevas, por definición.
- Se indica el nombre de una skill ajena o no instalada → RF-25.
- Se indica una skill que ya está al día junto con otra distinta → RF-9.
- El usuario elige una opción antes de que termine la comparación → RF-1.
- No hay red al abrir el menú → RF-5.
- Se pulsa Ctrl+C a mitad de un borrado → RF-29.

## Fuera de alcance

- Actualizar skills sin confirmación ni `--yes` — descartado.
- Distinguir un cambio del origen de una edición local — descartado por ahora; exigiría guardar un registro.
- Mostrar las diferencias línea a línea — descartado por ahora.
- Deshacer un borrado o guardar copias de seguridad — descartado por ahora.
- Gestionar skills ajenas, de varios proyectos a la vez o instaladas para el usuario — descartado por ahora.
- Elegir la carpeta de destino al actualizar o eliminar — descartado por ahora.

## Criterios de finalización

- Todos los RF cubiertos por escenarios E2E automatizados y `cargo test` en verde.
- Cada RNF comprobado mediante un escenario E2E o una medición observable.
- Con el repositorio de origen real, en un proyecto temporal: instalar, modificar una skill, ver el aviso, actualizarla y eliminarlas todas sin tocar una skill ajena.
- La versión `0.3.0` está publicada y una copia `0.2.0` se actualiza a ella.

## Decisiones de la clarificación

- ¿Cómo se detecta una skill desactualizada? → Comparándola con GitHub (no añade archivos al proyecto y sirve para las ya instaladas).
- ¿Cómo se nombra el aviso? → «nuevas o distintas», no «desactualizadas» (sin registro no se sabe si el cambio es del origen o local).
- ¿Se avisa de las skills nuevas? → Sí, junto a las distintas (cambio pedido por el dueño el 2026-12-18, tras usar la versión 0.4). Las que no se quisieron instalar, o se eliminaron, también se ofrecen siempre, porque no hay un registro.
- ¿Dónde se avisa? → En el menú y en `list` (igual que con la versión del CLI).
- ¿Con qué comando se actualizan? → `dper-stack update --skills` (un solo verbo para actualizar; sin la opción, el comando no cambia).
- ¿Qué borra «todas»? → Solo las propias (las ajenas no se podrían recuperar desde el origen).
- ¿Hace falta confirmar? → Siempre, una sola vez, salvo con `--yes` (las ediciones locales no se pueden recuperar).
- ¿Cómo cabe el menú en 24 filas? → Con un cerebro de 14 filas (mantiene la disposición actual y evita ocultarlo).
- ¿Cuándo aparece «Eliminar skills»? → Desde el principio si hay alguna carpeta de skill, aunque solo después se sepa si es propia (no exige esperar a la red).

## Dudas abiertas

Ninguna.
