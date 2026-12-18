---
name: artifact-sync
description: "Audita si specs, diseños, tareas, código, tests E2E y verificaciones formales siguen sincronizados. Primero entrega un informe sin editar; solo sincroniza los artefactos cuando el usuario lo pide."
disable-model-invocation: true
---

# Auditar sincronía de verificaciones

Esta skill busca divergencias entre las fuentes de verdad de una feature y sus implementaciones/verificaciones. No mantiene un feature map separado: descubre las relaciones desde `specs/`, los enlaces de `tasks.md`, los tests y los artefactos formales existentes.

Por defecto, la auditoría es de solo lectura: analiza y reporta; no edita documentos, tests, modelos o código, no marca tareas y no ejecuta procesos que modifiquen estado. Si encuentra divergencias, termina con cambios propuestos. Cuando el usuario diga que sincronice, actualiza únicamente los artefactos afectados y ejecuta las comprobaciones correspondientes.

## 1. Descubre el alcance

El argumento puede ser un número/nombre de spec, una ruta de código o `todo`. Si no se indica alcance, audita el proyecto completo a partir de `specs/`, rutas enlazadas desde `tasks.md`, directorios E2E y carpetas formales. Si el repo no tiene specs, identifica los tests y artefactos de verificación por las convenciones existentes.

Lee el estado de Git para encontrar cambios locales y commits recientes. Úsalos como pistas de archivos que pueden haberse desincronizado, no como prueba por sí solos. Si no hay control de versiones, compara directamente el contenido actual y anota esa limitación.

## 2. Construye un mapa de relaciones temporal

Para cada feature dentro del alcance, sigue las referencias que realmente existan:

1. RF y RNF del spec → decisiones, flujos e interfaces del diseño.
2. Diseño → archivos y comportamiento del código.
3. RF → tareas, criterios `Hecho cuando:` y enlace al test E2E permanente de cada tarea.
4. Tareas/feature → tests E2E y su cobertura observable.
5. Propiedades de diseño/código → modelo TLA+, teorema Lean u otro artefacto formal, su configuración, README y diagrama `statechart`.

No inventes enlaces ausentes. Señala los elementos sin pareja y sigue la evidencia del código para ver qué fuente parece haberse quedado atrás.

## 3. Busca divergencias concretas

Comprueba, como mínimo:

- RF/RNF sin cobertura en el diseño, o decisiones de diseño que contradicen el spec;
- rutas, componentes o flujos del diseño que no existen o se comportan distinto en el código;
- tareas cuyo `Hecho cuando:` no está cubierto por el test enlazado, links rotos, pruebas que ya no ejercitan la entrada real o test integrado que no atraviesa la feature;
- cambios de comportamiento observables en código que no aparecen en spec/diseño/tasks o en el test E2E;
- propiedades, estados, acciones, hipótesis o cotas del modelo formal que ya no corresponden con el diseño o código referenciado;
- teoremas Lean cuyas funciones, tipos, hipótesis o contrato dejaron de coincidir con el código que dicen cubrir;
- `statechart.mmd`/`.svg` que no corresponde al modelo/teorema actual o a la última salida de ejecución disponible;
- pruebas o artefactos que no pudieron ejecutarse o cuya relación no se puede demostrar.

Una prueba que pasa no demuestra por sí sola que siga cubriendo la feature; compara sus acciones y aserciones con el comportamiento requerido. Una modificación de código no implica automáticamente deriva si el comportamiento cubierto permanece igual. Distingue deriva documental, posible bug, cobertura insuficiente y falta de evidencia.

No cambies el spec para hacer que encaje con el código sin evidencia de que el comportamiento aceptado cambió. Si no puedes determinar cuál lado es la fuente correcta, informa la contradicción y formula la pregunta concreta que la resuelve.

## 4. Entrega el informe sin sincronizar

Clasifica cada área como **sincronizada**, **desincronizada**, **sin evidencia suficiente** o **bloqueada**. Para cada hallazgo incluye:

- feature, RF/RNF o tarea afectada;
- artefactos y rutas involucradas;
- evidencia exacta de la diferencia (símbolo, escenario, propiedad o sección);
- qué fuente parece vigente y por qué, o qué decisión falta;
- cambio concreto propuesto y verificación que debe correr después.

Termina preguntando si quiere que sincronices los hallazgos identificados. No apliques cambios en esta fase.

## 5. Sincroniza solo tras la instrucción del usuario

Cuando el usuario pida sincronizar, utiliza el informe como alcance y modifica solo el artefacto desactualizado:

- Si cambió el comportamiento aceptado, pide al usuario que ejecute `/idea-to-spec` para enmendar el spec cuando corresponda y `/design-from-spec` para actualizar el diseño. Espera su confirmación antes de continuar. No cambies tests para encubrir regresiones.
- Si spec/diseño siguen vigentes y el código los viola, informa el bug y pide autorización para cambiar producto si esa autorización no está en la petición.
- Si cambió el diseño, pide al usuario que ejecute `/formal-verify` sobre el diseño actualizado para revisar el modelo formal. Cuando termine, revisa el resultado de `/statechart` y actualiza los vínculos y el README. Si el diagrama falta o quedó desactualizado, ejecuta `/statechart` sobre el artefacto formal correspondiente.
- Si cambió el código y una E2E quedó obsoleta, actualiza la prueba para el comportamiento aceptado, ejecútala y guarda evidencia bajo `.tmp/e2e-proof/`.
- Si cambió el código cubierto por Lean/TLA, revisa la correspondencia; actualiza artefactos formales solo si la propiedad sigue siendo la intención aceptada. No debilites propiedades ni cotas para ocultar fallos.
- Si el artefacto ya coincide con sus fuentes, no lo reescribas.

Después de sincronizar, vuelve a auditar los enlaces afectados, ejecuta solo las pruebas E2E y verificaciones formales relacionadas y reporta qué quedó alineado, qué falló y qué sigue bloqueado. No crees tests unitarios ni de integración.
