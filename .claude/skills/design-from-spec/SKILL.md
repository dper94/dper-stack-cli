---
name: design-from-spec
description: "Crea `design.md` junto a un spec: una propuesta técnica para implementarlo, con decisiones razonadas, componentes, interfaces, manejo de errores, estrategia E2E y trazabilidad con cada requisito. Úsala después de /idea-to-spec y antes de escribir código."
disable-model-invocation: true
---

# Diseñar la implementación de un spec (SDD)

El spec dice **qué** debe hacer la feature; el diseño propone **cómo** implementarla. Esta skill produce `specs/NNN-nombre-feature/design.md` para un spec existente. Termina en el diseño: no desglosa tareas ni escribe código de producción.

## 1. Localiza el spec

El spec llega como argumento (número `001`, nombre de carpeta o ruta). Sin argumento, busca en `specs/` los specs que no tengan `design.md`: si hay uno, úsalo; si hay varios, pregunta cuál; si no hay ninguno, dilo y sugiere `/idea-to-spec` si falta el spec.

- Si ya existe `design.md`, pregunta si se revisa o se rehace. No lo sobrescribas sin permiso.
- Si el spec está en `Borrador`, pregunta si lo da por aprobado. Si responde que sí, cambia su `Estado` a `Aprobado` (único cambio permitido en el spec). Si responde que no, detente: diseñar sobre un spec que puede cambiar desperdicia trabajo.

## 2. Entiende el terreno

Lee antes de proponer:

- El spec completo: requisitos funcionales, requisitos no funcionales, restricciones técnicas, integración, casos límite y lo que queda fuera de alcance.
- Los specs y diseños de los que depende (`Depende de`), para respetar sus interfaces y decisiones.
- El código existente relacionado: estructura, convenciones, patrones, componentes reutilizables, tests, herramientas (linter, CI) y dependencias ya presentes. En un proyecto nuevo, parte del stack que fija el spec.
- La documentación vigente de cualquier librería o API externa que vayas a usar, en lugar de recordar su uso de memoria.

## 3. Resuelve las decisiones

Identifica las decisiones de diseño con peso: estructura de módulos, interfaces, modelo de datos, persistencia, manejo de errores, dependencias nuevas y estrategia de pruebas. Para cada una:

- Explora al menos dos alternativas y compáralas (Design It Twice).
- Elige la más simple que cumpla el spec, y reutiliza lo existente antes de crear algo nuevo.
- Decide tú lo que se pueda decidir con el spec y el código: propón, no interrogues.
- Pregunta al usuario solo cuando la decisión tenga consecuencias grandes o dependa de sus preferencias: una dependencia nueva, un cambio incompatible, una migración de datos, un coste de rendimiento o de complejidad que el spec no zanja. Hasta 3 preguntas por ronda, cada una con tu recomendación y su motivo.
- Diseña primero las interfaces y después la implementación interna. Si el proyecto tiene skills de principios de diseño (por ejemplo `software-design-principles`), aplícalas.
- No diseñes para features pendientes ni añadas nada que ningún requisito pida.

Si encuentras un problema en el spec (una ambigüedad, una contradicción, un requisito inviable o algo necesario que falta), avísale al usuario en cuanto lo detectes: cita el requisito o la sección afectada, explica el problema y propón una salida. No lo corrijas en el spec por tu cuenta ni lo ignores.

- Si bloquea el diseño, detente y pregunta cómo seguir: enmendar el spec con `/idea-to-spec` o resolverlo ahí mismo con una decisión del usuario.
- Si no bloquea, dile qué supuesto vas a asumir para continuar y regístralo en «Preguntas abiertas» del diseño.

## 4. Escribe el diseño

1. **Ubicación.** `specs/NNN-nombre-feature/design.md`, junto al spec.
2. **Plantilla.** Sigue [`references/design-template.md`](references/design-template.md). Reemplaza cada `<...>`, borra el bloque de instrucciones del inicio y elimina las secciones opcionales que no apliquen. No dejes secciones vacías ni placeholders. Estado `Borrador` y la fecha de hoy.

Reglas de redacción:

- **Trazable en ambos sentidos.** Cada requisito funcional (`RF-n`) y no funcional (`RNF-n`) aparece en la tabla de trazabilidad con el elemento que lo cubre y la prueba que lo verifica. Cada elemento del diseño responde a algún requisito.
- **Respeta el spec.** Mantén su stack y sus restricciones, y deja fuera lo que declara fuera de alcance.
- **Decisiones con alternativas.** Documenta solo las significativas, cada una con los requisitos que la motivan, las opciones, la elegida y sus consecuencias. No documentes lo obvio.
- **Concreto.** Usa nombres, rutas y convenciones reales de este repo. Las interfaces llevan firmas con tipos. Incluye código solo para interfaces, tipos o algoritmos no triviales; no escribas la implementación completa.
- **Completo en errores.** Cada condición de fallo del spec tiene su comportamiento en «Manejo de errores».
- **Verificable de extremo a extremo.** La estrategia identifica el recorrido real de usuario que cubre cada requisito, el harness disponible y cómo preparar el sistema para ejecutarlo (arranque, base de datos, migraciones y datos semilla). Las verificaciones automatizadas son E2E; no propongas tests unitarios ni de integración.
- **Honesto con la incertidumbre.** Lo que no sepas va como riesgo o supuesto. Si hace falta un prototipo para decidir, dilo.
- **Sin tareas.** No incluyas una lista de tareas ni un orden de implementación. «Archivos a crear o modificar» solo dice qué se toca.
- **Diagramas Mermaid** solo si aclaran, y pequeños.

## 5. Valida y cierra

Comprueba el diseño contra esta lista:

- cada RF y cada RNF está en la trazabilidad, con su prueba;
- cada decisión tiene alternativas, motivo y consecuencias;
- las interfaces, los componentes y los archivos son coherentes entre sí;
- nada contradice lo «fuera de alcance» ni las restricciones del spec;
- no hay placeholders ni secciones vacías.

Luego dile al usuario la ruta del diseño, un resumen de 3 a 5 líneas de la propuesta, las decisiones y riesgos que más merecen su revisión y los problemas del spec que sigan sin resolver, si los hubo. Pídele que lo revise y no empieces a implementar.
