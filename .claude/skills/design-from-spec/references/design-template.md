> **Instrucciones (borra este bloque en el diseño final):** reemplaza cada `<...>`, elimina las secciones marcadas como (opcional) si no aplican y no dejes secciones vacías. Las reglas de redacción están en `SKILL.md`.

# Diseño <NNN> — <Nombre de la feature>

- **Estado:** Borrador
- **Fecha:** <AAAA-MM-DD>
- **Spec:** [spec.md](./spec.md)
- **Depende de:** <diseños o specs previos, por ejemplo 001; o "ninguno">

## Resumen de la propuesta

<El enfoque elegido y por qué, en 3 a 5 frases. Debe poder leerse solo.>

## Contexto técnico

- **Stack y restricciones del spec:** <lo que el spec ya fija.>
- **Hallazgos del código existente (opcional):** <convenciones, componentes reutilizables y patrones a seguir, con rutas.>

## Visión general

<Qué componentes intervienen y cómo se relacionan. Un diagrama Mermaid pequeño si aclara.>

## Decisiones de diseño

### D1 — <Decisión>

- **Motiva:** <RF-n, RNF-n o restricción>.
- **Opciones:** A) <opción>. B) <opción>.
- **Elegida:** <A | B>, porque <motivo>.
- **Consecuencias:** <lo que se gana y lo que se cede>.

## Componentes e interfaces

### <Componente>

- **Responsabilidad:** <una frase>.
- **Interfaz pública:** <firmas, comandos o endpoints, con tipos>.
- **Depende de:** <otros componentes o librerías>.
- **Oculta:** <detalles que los demás componentes no deben conocer>.

## Modelo de datos (opcional)

<Entidades, campos, validaciones, dónde y cómo se persisten, formato.>

## Flujos clave (opcional)

<Secuencia de los flujos principales y de error, en pasos o con un diagrama.>

## Manejo de errores

| Condición | Comportamiento                   | Requisito |
| --------- | -------------------------------- | --------- |
| <fallo>   | <qué ocurre y qué ve el usuario> | RF-<n>    |

## Compatibilidad y migración (opcional)

<Cambios incompatibles, migración de datos y cómo se despliega sin romper lo existente.>

## Trazabilidad

| Requisito | Cubierto por           | Verificación E2E o medición |
| --------- | ---------------------- | --------------------------- |
| RF-1      | <componente o función> | <escenario E2E>              |
| RNF-1     | <componente o función> | <escenario E2E o medición>   |

## Estrategia de pruebas

- <Recorridos E2E automatizados y requisitos que cubre cada uno; harness y comando disponibles; arranque, migraciones, datos semilla, servicios de prueba, aislamiento y limpieza.>

## Archivos a crear o modificar

- `<ruta>` — <crear | modificar>: <propósito>.

## Riesgos y supuestos

- <Riesgo o supuesto> — <mitigación o cómo comprobarlo>.

## Preguntas abiertas

- <Duda no bloqueante> — <quién debe resolverla>. Si no hay ninguna, escribe: Ninguna.
