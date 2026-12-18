> **Instrucciones (borra este bloque en el plan final):** reemplaza cada `<...>`, elimina las secciones opcionales si no aplican y no dejes secciones vacías.

# Tareas <NNN> — <Nombre de la feature>

- **Estado:** Borrador
- **Fecha:** <AAAA-MM-DD>
- **Spec:** [spec.md](./spec.md)
- **Diseño:** [design.md](./design.md)

## Preparación E2E

- **Superficie y harness:** <web, app móvil nativa, CLI/API/etc.; herramienta E2E y skill de operación existente o por instalar>
- **Arranque y readiness:** <comando para compilar o iniciar y señal observable de que está listo>
- **Base de datos y servicios:** <migraciones, datos semilla, servicios locales/de prueba y nombres de variables necesarias; nunca escribas valores secretos>
- **Aislamiento y limpieza:** <cómo evitar colisiones y qué cerrar o borrar al terminar, sin borrar evidencia>

## Tareas

### <Bloque o resultado>

- [ ] **T-01 — <porción vertical observable>** (<N min; menos de 60>)
  - **RF:** RF-<n>[, RF-<n>]
  - **RNF (opcional):** RNF-<n>[, RNF-<n>]
  - **Depende de:** <IDs previos; o ninguna>
  - **Hecho cuando:** <acción en la superficie real y estado/resultado observable>
  - **Test E2E:** Pendiente de implementar <archivo permanente, por ejemplo Playwright Test `.spec.ts` o `agent-device` `.ad`>

## E2E integrado de la feature

- **Recorrido:** <flujo que atraviesa las tareas implementadas y demuestra la feature completa>
- **Test permanente:** Pendiente de implementar (se crea y ejecuta al completar todas las tareas)

## Trazabilidad de RF

| Requisito | Tareas |
| --------- | ------ |
| RF-1      | T-01   |

## Supuestos o incertidumbres (opcional)

- <Supuesto no bloqueante. Si no hay ninguno, elimina esta sección.>
