---
name: statechart
description: Ejecuta TLC o Lean sobre un modelo formal, audita errores, axiomas o código muerto y renderiza un diagrama Mermaid en lenguaje claro con Pele.
---

# Statechart

Ejecuta TLC (para `.tla`) o Lean (para `.lean`) sobre el archivo objetivo, revisa `sorry`, axiomas personalizados y errores, y renderiza con Pele un diagrama Mermaid en lenguaje claro a partir de la salida real de la ejecución. Guarda `statechart.mmd` y `statechart.svg` en el directorio de los artefactos formales.

## Reglas

- **Ejecuta primero la herramienta:** Ejecuta el comando real `tlc` o `lean` en la terminal antes de dibujar nada. Nunca adivines leyendo el archivo. Si la herramienta no está instalada o falla al compilar, detente y reporta el error exacto.
- Para TLA+, usa el archivo `.cfg` del mismo directorio cuando exista. Ejecuta TLC y renderiza el diagrama desde el directorio de artefactos para que `statechart.mmd` y `statechart.svg` queden junto al modelo o teorema.
- **Muestra la prueba en bruto:** Incluye un fragmento breve y textual de la salida real de la terminal (por ejemplo, el resumen de estados encontrados de TLC o la salida de `#print axioms` de Lean) para que el usuario pueda comprobar que la herramienta realmente se ejecutó.
- **Sin atajos silenciosos:** Marca en **rojo** dentro del diagrama cualquier fallo de invariante, deadlock, `sorry`, `native_decide` o axioma no estándar. Nunca edites el modelo para ocultar un fallo.
- **Verifica que no pase en falso:**
  - _Para TLA+:_ Confirma que hay más de un estado distinto y comprueba que cada acción nombrada se disparó realmente (sin acciones muertas).
  - _Para Lean 4:_ Ejecuta `#print axioms` sobre el teorema principal y confirma que solo se usan axiomas estándar (`propext`, `Classical.choice`, `Quot.sound`).
- **Lenguaje claro + chequeo de honestidad:** Etiqueta cajas y flechas con comportamiento humano (por ejemplo, `"Pago fallido"`). Mantén cada diagrama en torno a **15–20 nodos** agrupando estados repetitivos (por ejemplo, `"Reintentando (1..3)"`), o divídelo en dos diagramas enfocados si el sistema es grande, sin ocultar ninguna ruta de fallo. Termina con una lista de todo lo relevante que el modelo dejó fuera o simplificó.
- Para TLA+, dibuja las transiciones y estados que el modelo explora. Para Lean, dibuja la partición de casos y la propiedad demostrada; no inventes estados ni transiciones si el teorema no describe una máquina de estados.
- **Renderiza con Pele:** Guarda el bloque de código Mermaid en `statechart.mmd` y renderiza un SVG con el paquete oficial `pele` de Obsidian para que el usuario pueda abrirlo directamente:
  ```bash
  npx -y -p pele node -e 'const fs=require("fs"),{render}=require("pele");fs.writeFileSync("statechart.svg",render(fs.readFileSync("statechart.mmd","utf8")).svg)'
  ```
