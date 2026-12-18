# dper-stack

CLI que instala las skills del repositorio privado `dper94/dper-stack` en cualquier proyecto, en las carpetas que leen Claude, Codex, Antigravity y OpenCode.

## Requisitos

- Linux x86_64
- [GitHub CLI](https://cli.github.com) con una sesión (`gh auth login`) que tenga acceso a `dper94/dper-stack` y `dper94/dper-stack-cli`

## Instalación

```sh
mkdir -p ~/.local/bin && gh release download --repo dper94/dper-stack-cli --pattern dper-stack-x86_64-linux --output ~/.local/bin/dper-stack --clobber && chmod +x ~/.local/bin/dper-stack
```

Comprueba que la terminal lo encuentra:

```sh
command -v dper-stack
```

- **Si no muestra nada,** `~/.local/bin` no está en tu `PATH`. Añade `export PATH="$HOME/.local/bin:$PATH"` a `~/.zshrc` o `~/.bashrc` y abre otra terminal.
- **Si muestra `~/.cargo/bin/dper-stack`,** tienes otra copia instalada con Cargo, y es la que se ejecuta. Quítala con `cargo uninstall dper-stack`.

## Actualización

Cuando hay una versión nueva, el menú ofrece «Actualizar», y `list` e `install` avisan al terminar. También puedes hacerlo tú:

```sh
dper-stack update
dper-stack --version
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

Hace falta Rust (probado con 1.99.1).

```sh
cargo install --path . --locked   # instala tu copia del código
cargo test                        # tests E2E con un gh simulado, sin red
cargo test -- --ignored           # recorridos con los repositorios reales
```

Los tests no deben ejecutarse como `root`. Los que suben etiquetas a GitHub solo se ejecutan si además defines `E2E_PUBLISH=1`. La evidencia queda en `.tmp/e2e-proof/`. Los specs, los diseños y las tareas están en `specs/`.

### Publicar una versión

1. Cambia `version` en `Cargo.toml`, ejecuta `cargo build` para actualizar `Cargo.lock` y fusiona el cambio en `main`.
2. Sube una etiqueta con esa misma versión:

   ```sh
   git switch main && git pull
   git tag v0.2.0 && git push origin v0.2.0
   ```

GitHub Actions ejecuta los tests, compila y publica. Si algo falla o la etiqueta no coincide con `Cargo.toml`, no publica nada. Puedes seguirlo con `gh run watch`.
