---
name: design-to-tasks
description: "Descompone un diseño aprobado en tareas verticales de menos de una hora, ordenadas por dependencia y comprobables de extremo a extremo. Cada tarea queda trazada a sus RF y a un test E2E permanente. Escribe `specs/NNN-nombre-feature/tasks.md`. Úsala con /design-to-tasks después de aprobar el diseño y antes de implementar."
disable-model-invocation: true
---

# Desglosar un diseño en tareas (SDD)

Esta skill convierte el diseño técnico de una feature en un plan de porciones verticales, pequeñas y comprobables desde la interfaz real del usuario. Produce `specs/NNN-nombre-feature/tasks.md`. No añade requisitos ni implementa código.

## 1. Localiza y entiende los documentos

El argumento puede ser el número del spec (`001`), el nombre de la carpeta o una ruta. Sin argumento, busca en `specs/` los diseños que todavía no tengan `tasks.md`, aunque sigan en `Borrador`. Si hay uno, úsalo; si hay varios, pregunta cuál. Si no hay ninguno, indícalo y sugiere `/design-from-spec` si hay specs sin diseño.

- Lee el spec, el diseño y los documentos de los que dependen.
- Revisa el código y la configuración del proyecto para identificar la superficie real de uso (web, app móvil nativa, CLI, API, escritorio, etc.), el harness E2E existente y cómo se prepara la aplicación: compilación, arranque, readiness, DB, migraciones, datos semilla, autenticación, servicios externos y limpieza.
- Si `tasks.md` ya existe, pregunta si quiere revisarlo o regenerarlo. No lo sobrescribas sin permiso.
- Si el spec o el diseño no está `Aprobado`, pide aprobación antes de continuar. Al aprobarlo, cambia únicamente el campo `Estado` del documento correspondiente. Si no, detente.
- Si falta el spec o `design.md`, o se contradicen de forma que impide planificar, explica qué debe corregirse. No inventes una solución ni cambies esos documentos.

## 2. Forma tareas verticales

Deriva tareas de los flujos, componentes, errores y requisitos del diseño. Cada tarea incluye un recorrido E2E de una capacidad observable por una persona usuaria, como enviar un formulario, subir un archivo, ejecutar un comando o completar una operación de API desde su entrada pública.

- Una tarea debe tomar **menos de 60 minutos**, incluida su prueba E2E permanente y la evidencia que el harness pueda capturar. Si una tarea supera el límite, divídela en porciones verticales que sigan siendo comprobables desde la superficie real.
- No se crean tests unitarios ni tests de integración. Las únicas pruebas automatizadas son E2E sobre la aplicación en ejecución o el artefacto compilado, usando la entrada que usaría la persona usuaria.
- Evita tareas aisladas de infraestructura que no puedan probarse por el recorrido de usuario. Integra la preparación mínima necesaria en la primera tarea que la necesita; si la preparación de entorno es sustancial, documenta prerequisitos en «Preparación E2E».
- Usa el harness ya presente. Para web, considera Playwright CLI; para una app móvil nativa iOS/Android, considera `agent-device` y un archivo `.ad` permanente por tarea; para una web adaptable, Playwright con emulación móvil sigue siendo la superficie real. Identifica el test permanente que corresponde a cada tarea y el harness propuesto. La skill de implementación instala la skill de operación correspondiente si falta y crea/ejecuta los tests. No instales herramientas durante la planificación.
- Para un CLI, planifica comprobar la salida real del proceso y su código de salida. Si es una TUI, identifica un harness que pueda operar una terminal interactiva y comprobar el resultado visible.
- Cada tarea debe citar uno o más RF que ayuda a cumplir. Cada RF del spec debe aparecer en una o más tareas. Añade RNF cuando aplique; no asignes requisitos que la tarea no ayude a cumplir.
- Ordena las tareas por dependencias reales. Usa IDs consecutivos `T-01`, `T-02`, etc. Una tarea solo depende de otra si su resultado es necesario para implementarla o comprobarla. Las tareas independientes no necesitan dependencias.
- Cada tarea debe tener un `Hecho cuando:` observable que el test E2E pueda comprobar. Cubre también los errores y límites que el RF requiera.
- Añade al final un recorrido E2E integrado de la feature, pendiente hasta que todas las tareas estén implementadas.
- Si el arranque, el acceso a servicios, las credenciales, el estado de DB o el aislamiento no se pueden deducir del repo, pregunta por la información que falta. No supongas datos o accesos.

## 3. Comprueba cobertura y orden

Antes de escribir, verifica:

- cada tarea tiene checkbox, ID, estimación de 1 a 59 minutos, RF, dependencias explícitas, un `Hecho cuando:` E2E verificable y el campo para enlazar el test permanente;
- cada RF aparece en una o más tareas y los recorridos propuestos cubren sus criterios;
- el orden respeta las dependencias y no hay ciclos;
- el plan incluye prerequisitos reproducibles para iniciar la aplicación y preparar los datos de prueba;
- la prueba integrada cubre la feature completa y queda pendiente hasta terminar todas las tareas;
- nada reintroduce alcance excluido por el spec.

Si una duda impide definir un recorrido E2E fiable, detente y pregunta antes de escribir. No edites el spec o el diseño para resolverla.

## 4. Escribe el plan

1. **Ubicación:** `specs/NNN-nombre-feature/tasks.md`, junto a `spec.md` y `design.md`.
2. **Plantilla:** sigue [`references/tasks-template.md`](references/tasks-template.md). Sustituye instrucciones y marcadores. No dejes placeholders ni escribas secretos.
3. Registra estado `Borrador`, fecha de hoy y enlaces relativos a los documentos de origen.
4. Deja los checkboxes desmarcados. En los campos de test de cada tarea y del test integrado escribe `Pendiente de implementar`. El test integrado se crea y ejecuta al completar todas las tareas. `/implement-tasks` añadirá los enlaces a los tests permanentes al crearlos.

## 5. Cierra

Indica la ruta, el número de tareas, el harness E2E detectado o propuesto, los prerequisitos del entorno y cualquier supuesto. Resume el orden de dependencias y recuerda que el recorrido integrado se ejecuta al completar todas las tareas. Pide revisar el plan; no empieces a implementar.
