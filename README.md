# dper-stack-cli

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

## Actualización del programa

Cuando hay una versión nueva, el menú ofrece «Actualizar», y `list` e `install` avisan al terminar. También puedes hacerlo tú:

```sh
dper-stack update
dper-stack --version
```

## Uso

Ejecútalo dentro del proyecto donde quieras las skills. Si la carpeta pertenece a un repositorio git, se instalan en su raíz.

```sh
dper-stack                                   # abre el menú
dper-stack list                              # muestra las skills disponibles y AGENTS.md
dper-stack install --all                     # instala todas
dper-stack install idea-to-spec statechart   # instala solo estas
dper-stack install --all --tools claude      # solo para Claude
dper-stack install --all --yes               # reemplaza sin preguntar
```

El cerebro de la pantalla principal está animado. Para verlo quieto y sin color, usa `NO_COLOR=1 dper-stack`.

| Herramienta                        | Carpeta           |
| ---------------------------------- | ----------------- |
| `claude`                           | `.claude/skills/` |
| `codex`, `antigravity`, `opencode` | `.agents/skills/` |

Si al instalar alguna skill del proyecto es distinta a la del repositorio, el CLI pregunta antes de reemplazarla. Sin una terminal interactiva hace falta `--yes`.

### `AGENTS.md`

El `AGENTS.md` de la raíz de `dper-stack` aparece junto a las skills y se elige igual que ellas, también por su nombre: `dper-stack install AGENTS.md`. Se instala en la raíz del proyecto.

- **La sección «Descripción del proyecto» es tuya.** No cuenta al buscar diferencias y se conserva al actualizar. Termina en el siguiente título `#` o `##`; el resto del archivo se reemplaza.
- **Para Claude se crea un `CLAUDE.md` con la línea `@AGENTS.md`,** solo si el proyecto no tiene ya uno. Si lo tiene, no se toca: añade tú esa línea.
- **Un `AGENTS.md` que no venga de `dper-stack` no se actualiza ni se elimina.** Se reconoce porque no empieza por `## Descripción del proyecto`. `install` sí puede reemplazarlo, después de preguntar o con `--yes`.

### Mantener las skills de un proyecto

Cuando hay skills nuevas en `dper-stack`, o alguna del proyecto es distinta, el menú ofrece «Actualizar skills» y `list` avisa al terminar. También puedes usar comandos:

```sh
dper-stack update --skills                   # añade las nuevas y actualiza las distintas
dper-stack update --skills idea-to-spec      # solo esta
dper-stack remove --all                      # elimina todas las de dper-stack
dper-stack remove idea-to-spec statechart    # elimina solo estas
```

- **Piden confirmación** antes de cambiar nada. Con `--yes` no preguntan.
- **Una skill que hayas editado también aparece como distinta.** Al actualizarla o eliminarla pierdes tus cambios.
- **Las skills que no quieras en un proyecto se seguirán ofreciendo como nuevas,** también las que elimines. Desmárcalas, o indica por su nombre las que quieras.
- **Solo actúan sobre las skills que existen en `dper-stack`,** reconocidas por su nombre. Las demás no se tocan.

## Desarrollo

Hace falta Rust (probado con 1.99.1).

```sh
cargo install --path . --locked   # instala tu copia del código
cargo test                        # tests E2E con un gh simulado, sin red
cargo test -- --ignored           # recorridos con los repositorios reales
```

Los tests no deben ejecutarse como `root`. También usan `git`, `readelf` y `bwrap`. La evidencia queda en `.tmp/e2e-proof/`. Los specs, los diseños y las tareas están en `specs/`.

### Publicar una versión

1. Cambia `version` en `Cargo.toml`, ejecuta `cargo build` para actualizar `Cargo.lock` y fusiona el cambio en `main`.
2. Publica desde tu PC:

   ```sh
   git switch main && git pull
   ./scripts/publicar.sh
   ```

El script ejecuta los tests, compila el binario y crea la release y su etiqueta con tu sesión de `gh`. No publica nada si algo falla, si tu copia no coincide con `main` en GitHub o si la versión ya existe.
