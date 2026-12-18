---
name: type-system-discipline
description: "Úsala al diseñar tipos, revisar la firma de una función o escribir código en un lenguaje de tipado estático. Evita estados inválidos, da un tipo propio a los valores con significado, valida los datos externos al entrar, cubre todas las variantes y deriva los tipos del esquema original."
---

# Tipos que protegen

Haz que el compilador detecte los errores antes de ejecutar el código.

- **Que los estados inválidos no se puedan escribir.** Modela los datos para que un estado imposible no tenga forma de existir. Por ejemplo, usa una unión de variantes en vez de varios campos opcionales que se contradicen.
- **Un tipo propio por cada significado.** Si dos argumentos son del mismo tipo básico pero significan cosas distintas (`userId` y `orderId`, ambos `string`), dale a cada uno su propio tipo. En TypeScript, por ejemplo: `type OrderId = string & { readonly __brand: "orderId" }`. Valida una sola vez, al crearlo.
- **Parsea lo que viene de afuera.** JSON, payloads, argumentos de CLI, configuración, variables de entorno y filas de base de datos no tienen tipo hasta que los parseas. Pásalos por una función de parseo en la frontera que devuelva el modelo tipado.
- **Cubre todas las variantes.** Al manejar una unión o un enum, haz que el compilador avise si falta un caso. No uses un `default` que lo esconda.
- **Un solo origen para cada forma.** Si un esquema ya define la forma de los datos, deriva el tipo de él. No escribas a mano uno paralelo.

Para la sintaxis de TypeScript, consulta la skill **typescript-best-practices**.
