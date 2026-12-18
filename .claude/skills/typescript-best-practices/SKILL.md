---
name: typescript-best-practices
description: Buenas prácticas de TypeScript. Úsala al leer o editar cualquier archivo .ts o .tsx.
paths: ["**/*.ts", "**/*.tsx"]
---

# Buenas prácticas de TypeScript

Aplica primero la skill de principios **type-system-discipline**.

| Regla                          | Resumen                                                                                                                                                                                                                                         |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Uniones discriminadas          | Modela las variantes con un discriminante literal `kind` para que los estados imposibles no puedan representarse. Nada de bolsas de campos opcionales.                                                                                          |
| Tipos de marca (branded types) | Marca los primitivos con `& { readonly __brand: "X" }` para que no se puedan confundir. Valida una sola vez en la frontera. La marca proviene de un type guard que verifica (`input is AgentId`), nunca de `as`.                                |
| Modelado constructivo          | Construye la forma de modo que el valor ilegal no se pueda construir. `[T, ...T[]]` para no vacío, `[T, T][]` para longitud par, `start` más `duration` para un rango. No un guard en tiempo de ejecución, ni esperar a tener refinement types. |
| El tipo total más simple       | Mantén `T[]` mientras toda operación sobre él siga siendo total. Refuérzalo a `NonEmpty<T>` solo donde el tipo laxo te obligue a usar `!`, un cast o un throw de "esto nunca debería pasar".                                                    |
| `unknown` en vez de `any`      | Los datos externos son `unknown`.                                                                                                                                                                                                               |
| Esquemas antes que guards      | Antes de escribir a mano un type guard propiedad por propiedad, usa la librería de esquemas en tiempo de ejecución del repositorio e infiere el tipo del esquema, por ejemplo con `z.infer`.                                                    |
| Sin casts con `as`             | Cada `as` es un crash en tiempo de ejecución esperando ocurrir. Haz cast solo después de validar.                                                                                                                                               |
| Jerarquía de narrowing         | Switch sobre discriminante > operador `in` > `typeof`/`instanceof` > type guard definido por el usuario > `as`.                                                                                                                                 |
| Type guards                    | Deben verificar lo que afirman. Un guard que miente es peor que `as`, porque el bug se esconde tras un nombre que dice ser seguro. Nómbralos `isX` o `hasX`.                                                                                    |
| Exhaustividad                  | Escribe en línea `const _exhaustive: never = x;` en las ramas `default` para que el compilador falle cuando se agregue una variante nueva.                                                                                                      |
| `satisfies` en vez de `as`     | Valida el valor sin ensanchar (widening) los tipos literales.                                                                                                                                                                                   |
| Validación en la frontera      | Parsea donde los datos entran, hacia un tipo de dominio con nombre. `Record<string, unknown>` (como sea que se escriba) se detiene en ese parseo. Confía en los tipos dentro del sistema.                                                       |
| Tipos derivados de esquemas    | Usa `Pick`/`Omit`/`Parameters`/`ReturnType`/`Awaited`/`typeof` antes de declarar una interfaz nueva.                                                                                                                                            |
| Argumentos como objeto         | Pasa objetos, no argumentos posicionales, para que el orden de los argumentos se explique solo. Omítelo en rutas calientes (render por frame, tokenizers, parsers).                                                                             |
| Tests reales                   | No hagas mock de lo que puedes ejecutar. Prefiere las primitivas de test reales del framework con chequeos de leaks/disposables, y verifica la UI en un build en ejecución. Haz mock solo de lo que no puedes ejecutar localmente.              |
| Telemetría estructurada        | Prefiere diagnósticos del logger estructurado con suficiente contexto para depurar a partir de un id. Nada de `console.log` en código que se publica.                                                                                           |

Ejemplos: `references/patterns.md`.
