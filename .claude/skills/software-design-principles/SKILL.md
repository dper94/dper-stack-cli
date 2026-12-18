---
name: software-design-principles
description: "Principios para diseñar, implementar, refactorizar y revisar código: funciones fáciles de usar, nombres, reglas de negocio, validación en fronteras, módulos, dependencias externas y errores."
---

# Principios de diseño de software

Aplica los principios que ayuden al problema presente; son criterios para reducir complejidad, no una lista que haya que imponer completa.

1. **Funciones fáciles de usar para quien las llama.** Diseña primero qué funciones ofrece cada módulo: con nombres, parámetros y resultados claros, simples y con toda la información que quien las llama necesita. Oculta los detalles internos de la implementación y usa defaults razonables.
2. **Nombres precisos.** Elige nombres claros, sin ambigüedades, que describan el comportamiento o dato. Usa el mismo término con el mismo significado; resuelve problemas similares de forma consistente.
3. **Reglas de negocio puras; IO en los bordes** Mantén las reglas de negocio en funciones deterministas cuando sea natural. Deja IO, frameworks y servicios externos en una capa externa delgada que reúne entradas, llama la lógica y aplica sus efectos.
4. **Valida en las fronteras y confía dentro.** Valida y convierte datos no confiables al entrar o cruzar una frontera; pasa tipos de dominio válidos al interior y evita repetir las mismas comprobaciones. Revalida solo si los datos pueden cambiar o vuelven a cruzar una frontera.
5. **Cada módulo debe justificar su existencia.** Créalo si encapsula conocimiento relacionado, ofrece una responsabilidad clara o simplifica el uso de otros módulos. Si solo reenvía llamadas o divide una responsabilidad sin reducir complejidad, amplía un módulo existente o replantea la división.
6. **Maneja los errores en los puntos adecuados.** Reduce los lugares donde se gestionan errores cuando convenga. Deja que cada módulo resuelva los errores que puede manejar; propaga al caller la información que necesita para actuar. Evita silenciar fallos reales y exponer detalles internos al usuario.
7. **Encapsula dependencias externas importantes.** Servicios como Clerk, Stripe o similares, y el acceso a bases de datos mediante herramientas como Prisma u otros ORM, suelen merecer un módulo con funciones propias que expresen lo que la aplicación necesita y contengan la API, los tipos y los errores del proveedor. Así concentras su uso y facilitas sustituirlo. No envuelvas cada llamada mecánicamente: el módulo debe reducir el acoplamiento y ofrecer funciones útiles.
