---
name: implement-tasks
description: "Implementa tareas de `specs/NNN-nombre-feature/tasks.md` con un test E2E permanente por tarea, guarda evidencia de cada ejecución en `.tmp/e2e-proof/` y respeta dependencias. Si no se te indica el alcance, pregunta si implementar todas las pendientes o una específica."
disable-model-invocation: true
---

# Implementar tareas de un plan (SDD)

Implementa las tareas seleccionadas siguiendo el spec, el diseño y las convenciones del proyecto. El resultado automatizado de cada tarea es un test E2E permanente que recorre la aplicación desde una entrada real de usuario. Guarda la evidencia de ejecución en `.tmp/e2e-proof/`. No crees tests unitarios ni tests de integración.

## 1. Localiza y entiende el plan

El argumento puede incluir el número del spec (`001`), la ruta de `tasks.md` o un ID de tarea (`T-03`). Busca el plan correspondiente en `specs/`. Si no se especifica un spec y hay varios planes con tareas pendientes, pregunta cuál usar; si no existe ningún `tasks.md`, indícalo y sugiere `/design-to-tasks`.

Lee el spec, el diseño y `tasks.md` completos. Revisa las dependencias, los archivos relevantes, las convenciones, el harness E2E disponible y cómo arrancar/preparar la aplicación. Examina `git status` y los cambios locales para no pisar trabajo del usuario.

- Si el plan está `Borrador` o no indica estado, pregunta si lo aprueba para implementación. Si confirma, cambia solo el campo `Estado` a `Aprobado`; si no, detente.
- Si falta un documento de origen, una tarea contradice el spec/diseño o una decisión bloqueante no está resuelta, explica el bloqueo y no implementes esa tarea.
- Usa las preparaciones y decisiones documentadas en `tasks.md`. Pregunta al usuario solo por secretos, accesos, datos o decisiones de producto que no puedas inferir de forma segura del proyecto.

## 2. Elige el alcance

Si el usuario indicó las tareas, respeta ese alcance. Si no lo indicó, pregunta antes de tocar código:

> ¿Quieres que implemente todas las tareas pendientes o una tarea específica? Si es una tarea específica, dime su ID (por ejemplo, `T-03`).

Espera la respuesta; no interpretes que no haya un ID como permiso para implementar todo.

- **Todas las pendientes:** implementa las desmarcadas en el orden del plan. Si una se bloquea, deja bloqueados sus dependientes y continúa con ramas independientes cuando sea seguro. Al completar todas, implementa y ejecuta también el test E2E integrado de la feature.
- **Una específica:** implementa solo esa tarea. Si tiene dependencias pendientes, indica sus IDs y pregunta si quiere incluir los prerrequisitos. Si después de completarla no quedan tareas pendientes, implementa y ejecuta el E2E integrado de la feature.
- Si una tarea ya está marcada como completada, no la repitas sin que el usuario lo solicite.

## 3. Prepara el entorno y el harness E2E

Descubre cómo probar la aplicación tal como la usa una persona. Prefiere el harness y las herramientas ya presentes en el repo y sigue sus convenciones. Elige según la superficie:

- **Web:** usa Playwright CLI para explorar la UI y generar/depurar el recorrido. Si falta su skill, instálala para el agente actual y léela antes de operar: en Codex usa `playwright-cli install --skills=agents` (instala en `.agents/skills`); `playwright-cli install --skills` usa `.claude/skills` por defecto. Si Playwright ya está instalado localmente en una versión que incluye la CLI, puedes usar `npx playwright cli install --skills=agents`. El test permanente debe ser un archivo ejecutable del runner E2E del proyecto (por ejemplo, Playwright Test `.spec.ts`); pasa allí el código generado por CLI y añade aserciones de resultado.
- **App móvil nativa iOS/Android:** usa `agent-device`, no Playwright. Si falta su skill, instala las instrucciones con `npx skills add callstack/agent-device` y léelas. Ese comando instala la skill, no el CLI. Comprueba que un `agent-device` confiable ya esté disponible; si falta, informa al usuario y espera a que instale o exponga una versión confiable. No instales `agent-device@latest` por tu cuenta.
- **CLI/TUI:** compila o instala lo necesario según el repo y ejecuta el binario/comando real en una sesión aislada. En un CLI, captura directamente `stdout` y `stderr` y conserva el código de salida. Puedes redirigir con `> stdout.txt 2> stderr.txt` dentro de la carpeta temporal de la corrida. Registra el comando con sus argumentos y el directorio de trabajo. Si el test envía datos por `stdin`, conserva la entrada enviada desde el test o su archivo de origen. Para una TUI, usa un harness con terminal interactiva (PTY) y captura la pantalla o la salida de la sesión cuando sea posible. Registra los eventos de entrada si el harness los permite. La terminal no captura `stdin` automáticamente en todos los casos.
- **API/servidor:** inicia el servicio real y ejercita sus endpoints públicos mediante el cliente E2E del repo o HTTP (`curl` si basta).
- **Escritorio u otra superficie:** usa la herramienta de automatización existente que opere la app real.

Antes de cada ejecución, prepara las dependencias necesarias: base de datos aislada, migraciones, datos semilla, servicios locales o sandbox, variables de entorno disponibles y proceso de arranque. Espera una señal de readiness que indique que la aplicación es usable, no solo que el proceso o la DB responde. Si un requisito imprescindible (por ejemplo, una credencial) no puede inferirse, pregunta.

No pruebes funciones internas invocándolas directamente, no añadas tests unitarios/de integración y no sustituyas el flujo E2E por mocks de la propia aplicación. Un sandbox o fake solo puede sustituir un sistema externo cuando la frontera real de producción permita esa sustitución y el test siga atravesando la aplicación.

## 4. Implementa y comprueba cada tarea

Cada tarea debe durar **menos de una hora**, incluida la prueba E2E. Para cada tarea elegida:

1. Confirma que sus dependencias están completadas (`[x]`).
2. Implementa solo el resultado descrito por la tarea, `Hecho cuando:` y los requisitos citados. No agregues refactors o funciones fuera de alcance.
3. Crea exactamente un test E2E permanente para esa tarea, usando la entrada real de la aplicación. En web, usa el formato y runner existente. En app móvil nativa, crea un `.ad` repetible en el directorio E2E convencional del proyecto y enlázalo desde la tarea. Para grabar una primera versión, `agent-device open <app> --save-script <ruta/T-xx.ad>` captura el recorrido y `agent-device close` lo guarda; revisa el script, conserva selectores estables y comprueba que incluya verificaciones del resultado. Ejecútalo con `agent-device test <ruta/T-xx.ad> --artifacts-dir <ruta-temporal> --record-video` para guardar evidencia. Sigue la skill instalada y la ayuda de la versión local para la sintaxis vigente.
4. Ejecuta el test y captura la prueba del resultado que el entorno permita obtener. Escoge evidencia útil para la superficie: video, captura, trace, salida de terminal, log, petición/respuesta HTTP o contenido pertinente de la DB. Para CLI/TUI, comprueba el resultado observado y el código de salida cuando aplique. Guarda el comando, el directorio de trabajo, el código de salida y la entrada y salida disponibles en la carpeta temporal de la corrida. No redactes una `transcripcion.txt` ni reconstruyas la salida. Usa datos de prueba aislados y evita guardar secretos o datos personales, también en argumentos y entradas.
5. Guarda los artefactos de esa corrida bajo `.tmp/e2e-proof/<NNN>/<run-id>/T-<nn>/`. Si el directorio de proofs no está ignorado por Git, añade la regla específica necesaria a `.gitignore`. La limpieza del entorno no elimina las pruebas; deja los artefactos disponibles al terminar y no los enlaces desde `tasks.md`.
6. Si el test E2E y `Hecho cuando:` pasan, actualiza el checkbox a `[x]` y reemplaza `Test E2E: Pendiente de implementar` con un enlace relativo al test permanente. Si falla, deja `[ ]` y registra el motivo en el informe; no afirmes que quedó verificado.

No borres cambios del usuario. Si el criterio exige una decisión no documentada o una desviación del diseño, detente en esa tarea y espera instrucciones.

## 5. Prueba integrada de la feature

Cuando todas las tareas estén completadas, crea un escenario E2E permanente que atraviese el flujo integrado de la feature y cubra los resultados principales descritos por el spec. Para una app móvil nativa, ese escenario también es un `.ad` repetible. Ejecútalo con el entorno preparado, captura evidencia en `.tmp/e2e-proof/<NNN>/<run-id>/feature/` y enlaza el test en «E2E integrado de la feature» de `tasks.md`.

Si el recorrido integrado falla, conserva evidencia, explica qué paso falló y no declares la feature completamente verificada. No marques tareas individuales como incompletas cuando sus propios E2E siguen pasando.

## 6. Cierra el trabajo

Resume las tareas y tests E2E completados, los tests integrados ejecutados, los bloqueos y las rutas a la evidencia temporal. Enlaza desde `tasks.md` los tests permanentes. El estado de cada checkbox debe corresponder a una tarea implementada cuyo E2E pasó.
