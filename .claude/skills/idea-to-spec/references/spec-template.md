> **Instrucciones (borra este bloque en el spec final):** reemplaza cada `<...>`, elimina las secciones marcadas como (opcional) si no aplican y no dejes secciones vacías. Las reglas de redacción y los patrones EARS están en `SKILL.md`.

# Spec <NNN> — <Nombre de la feature>

- **Estado:** Borrador
- **Fecha:** <AAAA-MM-DD>
- **Depende de:** <números de specs previos, por ejemplo 001; o "ninguno">

## Contexto y objetivo

<Qué problema resuelve esta feature, para quién y qué resultado se espera. De 2 a 4 frases.>

## Usuarios

<Quién la usa y en qué contexto. Incluye las condiciones relevantes: un solo usuario por máquina, sin cuentas, etc.>

## Conceptos y datos clave (opcional)

- **<Término o entidad>:** <definición precisa y atributos principales>.

## Historias de usuario

- H1: Como <usuario> quiero <acción> para <beneficio>.
- H2: Como <usuario> quiero <acción> para <beneficio>.

## Requisitos funcionales (criterios de aceptación en EARS)

### <Nombre del bloque> (H1)

- RF-1: CUANDO <evento>, EL SISTEMA <respuesta observable> (<salida o estado>).
- RF-2: SI <condición no deseada>, ENTONCES EL SISTEMA <respuesta observable> (<salida o estado>).

### <Nombre del bloque> (H2)

- RF-3: CUANDO <evento>, EL SISTEMA <respuesta observable> (<salida o estado>).

### Reglas transversales

- RF-4: EL SISTEMA <regla que aplica a toda la feature>.

## Requisitos no funcionales

- RNF-1: <Categoría: rendimiento, plataformas, idioma de los mensajes, seguridad y privacidad, accesibilidad> — <requisito con umbral medible>.

## Restricciones y decisiones técnicas

- <Stack, librerías, formato de datos y convenciones heredadas del proyecto. Solo lo decidido con el usuario o impuesto por el código existente. No diseñes la solución aquí.>

## Integración con lo existente (opcional)

- <Módulos o comportamientos actuales que se tocan, compatibilidad hacia atrás, migraciones de datos.>

## Casos límite ya cubiertos

- <Caso límite> → RF-<n>.

## Fuera de alcance

- <Elemento> — <se pospone a una feature futura | descartado>.

## Criterios de finalización

- Todos los RF cubiertos por escenarios E2E automatizados y `<comando E2E>` en verde.
- Cada RNF comprobado mediante un escenario E2E o una medición observable.
- <El flujo principal se completa de extremo a extremo sin errores.>

## Decisiones de la clarificación

- <Pregunta o duda> → <decisión> (<motivo breve>).

## Dudas abiertas

- <Duda no bloqueante> — <quién debe resolverla>. Si no hay ninguna, escribe: Ninguna.
