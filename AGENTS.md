## Descripción del proyecto

CLI que instala las skills del repositorio privado `dper94/dper-stack` en cualquier proyecto, en las carpetas que leen Claude, Codex, Antigravity y OpenCode.

## 1. Comprensión del proyecto

Antes de realizar cambios:

- Lee los archivos de configuración raíz (`package.json`, `go.mod`, `Cargo.toml` o equivalentes) para conocer dependencias, scripts, comandos y herramientas disponibles.
- Inspecciona la estructura y arquitectura existente.
- Sigue las convenciones y patrones establecidos en el proyecto.
- Evita agregar dependencias innecesarias.

## 2. Estándares del lenguaje

Utiliza siempre las configuraciones más estrictas y prácticas disponibles:

- **TypeScript:** `strict: true`. Evita `any` y conversiones de tipos inseguras.
- **Go:** utiliza `go vet` y herramientas de análisis estático y linting.
- **Rust:** utiliza Clippy y trata las advertencias como errores (`-D warnings`) cuando sea práctico.
- **Otros lenguajes:** aplica mecanismos equivalentes de tipado estricto y análisis estático.

Nunca debilites las comprobaciones existentes para evitar errores.

## 3. Diseño y calidad del código

- Considera siempre la skill `software-design-principles`.
- Organiza el código por features. Crea una carpeta independiente cuando una feature requiera múltiples archivos; si puede implementarse adecuadamente en un solo archivo, evita crear una carpeta innecesaria.
- Prioriza simplicidad, legibilidad, consistencia y bajo acoplamiento.
- Evita dependencias innecesarias.
- Encapsula servicios externos e infraestructura mediante funciones propias cuando corresponda.
- Utiliza nombres precisos y tipos explícitos.
- No introduzcas funcionalidades ni modificaciones ajenas a la tarea.

## 4. Comentarios y convenciones

- Nunca escribas comentarios en el código fuente, sin excepciones.
- Todo el código, identificadores, archivos y directorios deben estar en inglés.
- La comunicación con el usuario, los commits y los archivos Markdown deben estar en español, salvo indicación contraria.
- El código debe ser suficientemente claro mediante su estructura y nomenclatura, sin depender de comentarios.

## 5. Seguridad

Considera la seguridad durante todo el desarrollo:

- **Autenticación y autorización:** protege las rutas privadas en el servidor, verifica permisos y propiedad de recursos en cada operación y aplica el principio de mínimo privilegio.
- **Entradas y datos:** considera no confiables todas las entradas externas, incluidos los valores extraídos de la base de datos. Valida tipos, formatos, tamaños y restricciones; aplica sanitización o codificación contextual antes de utilizar los datos.
- **Inyecciones:** previene SQL/NoSQL Injection, XSS, Command Injection, Path Traversal y SSRF. Utiliza consultas parametrizadas y evita la ejecución de código o comandos construidos con datos no confiables.
- **Sesiones y navegador:** protege las cookies con `HttpOnly`, `Secure` y `SameSite`; implementa protección CSRF, CSP y restricciones CORS apropiadas.
- **Secretos y comunicaciones:** nunca expongas credenciales, tokens o claves API. Utiliza sistemas seguros de almacenamiento de secretos y HTTPS.
- **Infraestructura:** aplica rate limiting, restricciones en archivos cargados, manejo seguro de errores y registros que no expongan información sensible.
- Mantén las dependencias actualizadas y revisa vulnerabilidades conocidas.

## 6. Verificación

Antes de finalizar:

- Ejecuta formateadores, comprobaciones de tipos, compilación y herramientas de análisis disponibles.
- Ejecuta las pruebas relevantes, especialmente las de extremo a extremo.
- Revisa los cambios en busca de errores, vulnerabilidades y efectos secundarios.
- Nunca afirmes que una prueba o comprobación fue exitosa si no la ejecutaste.

## 7. Principios generales

- Comprende antes de modificar.
- Prioriza soluciones correctas y sencillas.
- No ignores errores silenciosamente.
- No realices cambios especulativos.
- Si existen ambigüedades importantes o decisiones arquitectónicas relevantes, solicita aclaraciones antes de asumir.
