## Descripción del proyecto

CLI que instala las skills del repositorio `dper94/dper-stack` en cualquier proyecto, en las carpetas que leen Claude, Codex, Antigravity y OpenCode.

## 1. Estándares del lenguaje

- **TypeScript:** `strict: true`. Evita `any` y conversiones de tipos inseguras.
- **Kotlin:** activa `allWarningsAsErrors` y, en bibliotecas, `explicitApi()`. Evita `!!`, `Any` y los casts `as` inseguros; usa `sealed` con `when` exhaustivo. Utiliza detekt y ktlint.
- **Swift:** usa el modo de lenguaje Swift 6, con comprobación completa de concurrencia, y trata las advertencias como errores. Evita `!`, `try!`, `as!` y `Any`; usa `enum` con `switch` exhaustivo. Utiliza SwiftLint y un formateador como `swift-format`.
- **Otros lenguajes:** aplica mecanismos equivalentes de tipado estricto, linting y formateo.

Nunca debilites las comprobaciones existentes para evitar errores.

## 2. Diseño y calidad del código

- Usa las skills `software-design-principles` y `type-system-discipline` al diseñar, refactorizar o revisar código.
- Organiza el código por features. Crea una carpeta independiente cuando una feature requiera múltiples archivos; si puede implementarse adecuadamente en un solo archivo, evita crear una carpeta innecesaria.

## 3. Comentarios y convenciones

- Nunca escribas comentarios en el código fuente, sin excepciones.
- Todo el código, identificadores, archivos y directorios deben estar en inglés, salvo los directorios de specs, esos deben estar en español.
- La comunicación con el usuario, los commits y los archivos Markdown deben estar en español, salvo indicación contraria.

## 4. Seguridad

Considera la seguridad durante todo el desarrollo:

- **Autenticación y autorización:** protege las rutas privadas en el servidor, verifica permisos y propiedad de recursos en cada operación y aplica el principio de mínimo privilegio.
- **Entradas y datos:** considera no confiables todas las entradas externas, incluidos los valores extraídos de la base de datos. Valida tipos, formatos, tamaños y restricciones; aplica sanitización o codificación contextual antes de utilizar los datos.
- **Inyecciones:** previene SQL/NoSQL Injection, XSS, Command Injection, Path Traversal y SSRF. Utiliza consultas parametrizadas y evita la ejecución de código o comandos construidos con datos no confiables.
- **Sesiones y navegador:** protege las cookies con `HttpOnly`, `Secure` y `SameSite`; implementa protección CSRF, CSP y restricciones CORS apropiadas.
- **Secretos y comunicaciones:** nunca expongas credenciales, tokens o claves API. Utiliza sistemas seguros de almacenamiento de secretos y HTTPS.
- **Infraestructura:** aplica rate limiting, restricciones en archivos cargados, manejo seguro de errores y registros que no expongan información sensible.
- Mantén las dependencias actualizadas y revisa vulnerabilidades conocidas.
- Antes de cada commit, utiliza **Betterleaks** para detectar filtraciones de API keys, tokens, credenciales y otros secretos. Ejecuta ambos escaneos:
  - `betterleaks fs .`
  - `betterleaks git .`

## 5. Verificación

Antes de finalizar:

- Ejecuta formateadores, comprobaciones de tipos, compilación y herramientas de análisis disponibles.
- Ejecuta las pruebas relevantes, especialmente las de extremo a extremo.
- Nunca afirmes que una prueba o comprobación fue exitosa si no la ejecutaste.

## 6. Principios generales

- Nunca realices commits directamente en la rama principal (`main` o `master`). Todos los cambios deben realizarse en una rama independiente y entregarse mediante un Pull Request (PR) hacia la rama principal.
- No ignores errores silenciosamente.
- Si existen ambigüedades importantes o decisiones arquitectónicas relevantes, solicita aclaraciones antes de asumir.
