---
name: idea-to-spec
description: "Convierte una idea (proyecto nuevo o feature nueva en un proyecto existente) en el spec de UNA feature: elige con el usuario por cuál empezar, haz un cuestionario de clarificación y, tras su confirmación, escribe `specs/NNN-nombre-feature/spec.md`. Úsala con /idea-to-spec antes de diseñar o escribir código."
disable-model-invocation: true
---

# Convertir una idea en un spec (SDD)

Esta skill convierte una idea en el spec de **una sola feature**. Nunca se especifica un proyecto entero: si la idea es grande, se divide en features y se especifica una por invocación. La skill termina en el spec: no escribe diseño, tareas ni código.

La idea llega como argumento de la invocación o en el mensaje siguiente. Si no hay ninguna, pídela.

## 1. Entiende el contexto antes de preguntar

Lee el repo y responde por observación lo que puedas; pregunta al usuario solo lo que no puedas observar.

- ¿Hay código? Sin código, o con uno trivial, es un **proyecto nuevo**. Con código, es una **feature sobre un proyecto existente**: respeta su stack, sus convenciones y su arquitectura.
- Revisa `README`, `AGENTS.md` o `CLAUDE.md`, el manifiesto de dependencias y la estructura de carpetas.
- Si existe `specs/`, lista sus subcarpetas: sirven para calcular el siguiente número, detectar dependencias entre features y no duplicar una feature ya especificada. Si la idea cambia una feature que ya tiene spec, dilo y pregunta si es una enmienda de ese spec o una feature nueva que dependa de él.

## 2. Elige la feature

Si la idea contiene una sola feature clara, pasa al paso 3.

Si es un proyecto nuevo o la idea abarca varias capacidades, no entres a detallar todo:

1. Descompón la idea en features candidatas. Cada una debe dar valor al usuario por sí sola y poder construirse y verificarse de forma independiente. Si una necesita más de unas 5 historias o mezcla capacidades distintas, divídela.
2. Presenta la lista con una línea por feature, sus dependencias y tu recomendación de cuál va primero. Criterios: lo que otras features necesitan va antes; lo que más reduce la incertidumbre (riesgo técnico o de producto) va pronto; la primera debería dejar algo ejecutable de punta a punta, aunque sea mínimo.
3. Deja que el usuario elija o reordene. Solo esa feature sigue adelante. Las demás quedan como pendientes: menciónalas en el cierre, sin crear archivos para ellas.

## 3. Cuestionario de clarificación

Pregunta todo lo que no entiendas de la feature elegida. Estos temas son una lista de comprobación, no un guion fijo; salta lo que ya sepas:

- **Problema y objetivo:** qué problema resuelve, para quién y cómo sabremos que funcionó.
- **Usuarios y contexto de uso.**
- **Alcance:** qué entra, qué queda fuera y cuál es lo mínimo útil.
- **Comportamiento:** flujos principales, entradas y salidas, reglas de negocio, estados, errores y casos límite.
- **Datos:** qué se guarda, dónde, en qué formato y qué es sensible.
- **Restricciones y tech stack:** en un proyecto nuevo, propón opciones con una recomendación y su motivo; en uno existente, confirma que se usa el stack actual. Plataformas, rendimiento, seguridad, idioma de la interfaz, accesibilidad.
- **Integración y dependencias:** con otras features, con el código existente, con servicios externos.
- **Riesgos y supuestos:** qué podría salir mal y qué estás dando por hecho.

Cómo preguntar:

- Rondas cortas, de hasta 4 preguntas numeradas, de lo más estructural a lo más fino. Si dispones de una herramienta de preguntas interactivas, úsala y envía como máximo 4 preguntas por llamada. Si no, pregunta en el chat.
- Acompaña cada pregunta con tu respuesta recomendada y su motivo, para que el usuario pueda aceptarla con un "ok".
- Integra las respuestas antes de la siguiente ronda: pueden abrir preguntas nuevas o contradecir algo anterior.
- Señala los riesgos y contradicciones que detectes, y propón recortar el alcance cuando la feature crezca.
- No preguntes por detalles de implementación que no cambian el comportamiento observable (nombres de funciones, estructura interna de carpetas): eso es del diseño.
- Si el usuario delega ("decide tú"), decide y regístralo como decisión.
- Termina cuando no quede ninguna duda que cambie el comportamiento o el alcance. Cierra preguntando si falta algo que no hayas preguntado.

## 4. Confirma antes de escribir

Cuando termine el cuestionario, **no crees ningún archivo todavía**. Resume y pide confirmación explícita:

- la feature y la carpeta que se creará (`specs/NNN-nombre-feature/`);
- el alcance: qué entra y qué queda fuera;
- las historias de usuario, en una línea cada una;
- las decisiones clave y los supuestos;
- las features pendientes, si hubo descomposición.

Cierra con una pregunta directa: ¿creo el spec? Si el usuario corrige algo, ajusta el resumen y vuelve a confirmar. Escribe solo después de un sí claro.

## 5. Escribe el spec

1. **Ubicación.** `specs/NNN-nombre-feature/spec.md`. `NNN` es el mayor número existente más uno, con tres cifras (`001` si `specs/` no existe); no reutilices números. El nombre va en kebab-case, en minúsculas, sin tildes ni espacios, de 2 a 4 palabras.
2. **Plantilla.** Sigue [`references/spec-template.md`](references/spec-template.md). Reemplaza cada `<...>`, borra el bloque de instrucciones del inicio y elimina las secciones opcionales que no apliquen. No dejes secciones vacías ni placeholders.
3. **Estado y fecha.** Estado `Borrador` y la fecha de hoy.

Reglas de redacción:

- Describe **qué** debe hacer el sistema y **para qué**, no **cómo**. Lo técnico va solo en «Restricciones y decisiones técnicas», y solo si se acordó con el usuario o lo impone el código existente.
- Cada requisito funcional tiene un ID único (`RF-n`) y cada requisito no funcional también (`RNF-n`). Cada requisito expresa una sola obligación, y los RF usan un patrón EARS. Para referirte a un requisito de otro spec, escribe `NNN/RF-n` o `NNN/RNF-n`.
- Cada requisito es comprobable desde fuera: define la salida, el mensaje o el estado resultante. Evita palabras vagas («rápido», «fácil», «adecuado») y pon un umbral medible, que es obligatorio en los RNF.
- Especifica también los fallos y los casos límite, no solo el camino feliz.
- Cada historia tiene al menos un RF, y cada RF cita su historia o queda en «Reglas transversales».
- Cada caso límite apunta al RF que lo cubre. Si ninguno lo cubre, crea el RF.
- «Dudas abiertas» admite solo dudas que no bloquean la feature. Si queda una que bloquea, no crees el spec: vuelve al cuestionario.
- Registra las decisiones del cuestionario en «Decisiones de la clarificación», con su motivo breve, para que el spec se entienda sin haber visto la conversación.

Patrones EARS:

| Patrón     | Forma                                                       |
| ---------- | ----------------------------------------------------------- |
| Ubicuo     | EL SISTEMA `<respuesta>`                                    |
| Evento     | CUANDO `<evento>`, EL SISTEMA `<respuesta>`                 |
| Estado     | MIENTRAS `<estado>`, EL SISTEMA `<respuesta>`               |
| No deseado | SI `<condición>`, ENTONCES EL SISTEMA `<respuesta>`         |
| Opcional   | DONDE `<característica incluida>`, EL SISTEMA `<respuesta>` |

## 6. Valida y cierra

Comprueba el spec contra esta lista:

- cada historia tiene RF y cada RF es comprobable;
- cada RNF tiene un umbral medible;
- cada caso límite apunta a un RF;
- lo que está «fuera de alcance» no reaparece en ningún RF;
- no hay placeholders ni secciones vacías.

Luego dile al usuario la ruta del spec, un resumen breve, las decisiones y supuestos que más merecen su revisión y las features pendientes. Pídele que lo revise y no empieces a diseñar ni a implementar.
