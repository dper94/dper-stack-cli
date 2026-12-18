# dper-stack

CLI que instala las skills del repositorio privado `dper94/dper-stack` en cualquier proyecto, en las carpetas que leen Claude, Codex, Antigravity y OpenCode.

## Requisitos

- Linux x86_64
- Rust, para compilarlo (probado con 1.99.1)
- [GitHub CLI](https://cli.github.com) con una sesión que tenga acceso a `dper94/dper-stack` (`gh auth login`)

## Instalación

Desde la carpeta de este repositorio:

```sh
cargo install --path . --locked
```

## Uso

Ejecútalo dentro del proyecto donde quieras las skills. Si la carpeta pertenece a un repositorio git, se instalan en su raíz.

```sh
dper-stack                                   # abre el menú
dper-stack list                              # muestra las skills disponibles
dper-stack install --all                     # instala todas
dper-stack install idea-to-spec statechart   # instala solo estas
dper-stack install --all --tools claude      # solo para Claude
dper-stack install --all --yes               # reemplaza sin preguntar
```

El cerebro de la pantalla principal está animado. Para verlo quieto y sin color, usa `NO_COLOR=1 dper-stack`.

| Herramienta | Carpeta |
| --- | --- |
| `claude` | `.claude/skills/` |
| `codex`, `antigravity`, `opencode` | `.agents/skills/` |

Para actualizar un proyecto, vuelve a instalar. Si alguna skill es distinta a la del repositorio, el CLI pregunta antes de reemplazarla. Sin una terminal interactiva hace falta `--yes`.

## Desarrollo

```sh
cargo test                # tests E2E con un gh simulado, sin red
cargo test -- --ignored   # recorrido con el repositorio real
```

Los tests no deben ejecutarse como `root`. La evidencia queda en `.tmp/e2e-proof/`. El spec, el diseño y las tareas están en `specs/`.
