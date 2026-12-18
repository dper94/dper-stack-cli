---
name: formal-verify
description: "Formaliza y comprueba, a pedido, una propiedad de un diseño, algoritmo o código usando el método solicitado o recomendando TLA+, Lean u otra herramienta adecuada. Guarda los artefactos reproducibles y usa `/statechart` para ejecutar y visualizar el resultado."
disable-model-invocation: true
---

# Verificación formal a pedido

Esta skill crea una verificación formal para un objetivo concreto que indique el usuario: un `design.md`, un protocolo, un flujo de estados, un algoritmo o una parte de código. El usuario puede elegir la herramienta; si no lo hace, recomienda la que mejor responda la pregunta y explica su alcance antes de formalizar. No crea tests E2E ni cambia código de producción.

## 1. Define el objetivo y la propiedad

El argumento puede incluir el spec, `design.md`, una ruta de código, un requisito o una pregunta de verificación. Si no queda claro qué propiedad quiere proteger, infiere una propuesta a partir de la documentación y el código y muéstrasela al usuario. Pregunta solo si una decisión cambia lo que se considera correcto.

- Determina si el objetivo es el **diseño** o la **implementación**. Para un diseño, usa sus flujos, decisiones y requisitos como fuente de la propiedad. Para código, identifica qué artefacto formal puede relacionarse con el código real.
- Define la propiedad en lenguaje claro, el daño que evitaría, los supuestos, el dominio y el alcance antes de escoger herramienta.
- Si la propiedad no se puede expresar de forma fiel o el objetivo es demasiado amplio, propone un recorte verificable. No llames proof a una comprobación que no responde la pregunta del usuario.

## 2. Elige el método

Respeta la herramienta solicitada si puede comprobar la propiedad. Si el usuario delega la elección, recomienda el método de menor costo que sí responda la pregunta:

- **TLA+ / TLC:** para diseños con estados, transiciones, orden de eventos, reintentos, duplicados, concurrencia o progreso. Modela el diseño como variables de estado y acciones, declara invariantes/propiedades temporales y fija el alcance de los estados explorados. TLC comprueba el modelo y sus cotas; no ejecuta código de producción.
- **Lean:** para demostrar teoremas sobre funciones, algoritmos e invariantes matemáticos para todo el dominio formalizado. Lean no enumera pruebas de entrada. Declara tipos, hipótesis y teorema, y verifica la demostración y sus axiomas.
- **Otro método pedido o recomendado:** úsalo solo si existe una relación clara entre la herramienta, la propiedad y el objetivo. Explica qué comprueba y qué queda fuera.

Si el código de producción está en un lenguaje distinto de Lean/TLA+, no presentes una formalización independiente como prueba de ese código. Para atribuir la propiedad a la implementación, establece y documenta una correspondencia o refinamiento revisable. Si no puedes hacerlo, informa que la verificación cubre el diseño/modelo/teorema, no la implementación.

## 3. Crea los artefactos formales

Usa la ubicación convencional del proyecto. En una feature SDD, guarda los artefactos en `specs/NNN-nombre-feature/formal/`; para un objetivo sin spec, usa el directorio de verificación formal existente o crea `verification/formal/<nombre-corto>/`.

Incluye solo lo necesario para reproducir y revisar la comprobación:

- modelo `.tla` y configuración TLC, fuente `.lean`, u otro artefacto solicitado;
- `README.md` breve con objetivo, propiedad, vínculo al spec/diseño/código, método, comando real, supuestos, cotas, alcance, limitaciones y el commit/estado del código con el que se revisó la correspondencia;
- diagrama `statechart.mmd` y `statechart.svg` generado por `/statechart`.

Deriva el modelo del diseño cuando ese sea el objetivo. Si TLC encuentra un contraejemplo permitido por el diseño, repórtalo como fallo de diseño; no cambies el modelo ni la propiedad para forzar un resultado positivo. No edites el spec, el diseño o el código de producto para ocultar un contraejemplo. Presenta una propuesta de corrección y espera instrucciones si se requiere cambiar la fuente de verdad.

## 4. Ejecuta y valida

Para TLA+ o Lean, sigue `/statechart` sobre el artefacto real desde el directorio formal. Deja que ejecute TLC o Lean, revise la salida real, audite invariantes/deadlocks o axiomas/`sorry`, y genere el diagrama. Para TLA+, usa la configuración declarada; para Lean, valida el teorema principal y sus axiomas. Si el usuario pidió otra herramienta, usa `/statechart` solo si puede representar fielmente su salida; no fuerces un statechart inaplicable. Si la herramienta no está disponible o falla, reporta el error real y no declares la prueba exitosa.

Guarda las salidas brutas de la corrida en `.tmp/formal-proof/<objetivo>/<run-id>/` y asegúrate de que esa ruta esté ignorada por Git. Los modelos, teoremas, README y diagramas son permanentes; logs y demás evidencia de ejecución son temporales y se conservan para que el usuario pueda revisarlos.

Antes de cerrar, valida que:

- la propiedad ejecutada coincide con la que se acordó;
- cualquier límite o supuesto importante queda visible;
- el diagrama representa la salida real, y no oculta fallos;
- no se afirma cobertura de código que la relación con la implementación no demuestre.

## 5. Informa el resultado

Resume qué se verificó, sobre qué fuente, con qué herramienta y alcance; indica si pasó, falló o quedó bloqueado; explica cualquier contraejemplo en pasos concretos; enlaza los artefactos permanentes y la evidencia temporal. Distingue explícitamente entre una propiedad comprobada del diseño/modelo y una propiedad demostrada del código.
