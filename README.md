# dper-stack-cli

CLI que instala las skills del repositorio [`dper94/dper-stack`](https://github.com/dper94/dper-stack) en cualquier proyecto, en las carpetas que leen Claude, Codex, Antigravity y OpenCode.

## Instalación

Necesitas Linux x86_64 con glibc 2.17 o posterior, `gzip` y `curl` 7.63 o posterior. Sirven, por ejemplo, Debian, Ubuntu 20.04 o posterior, Fedora y Arch. No funciona en Alpine ni en otros sistemas con musl. No hace falta cuenta de GitHub ni `sudo`.

```sh
curl -fsSL https://raw.githubusercontent.com/dper94/dper-stack-cli/main/install.sh | sh
```

El instalador descarga la última versión, comprueba su suma SHA-256 y la deja en `~/.local/bin/dper-stack`. Si ya tenías una copia ahí, la reemplaza.

Si `~/.local/bin` no está en tu `PATH`, añade una línea al archivo de configuración de tu shell y te dice cuál ha cambiado. Después, abre otra terminal.

| Shell | Archivo                      |
| ----- | ---------------------------- |
| bash  | `~/.bashrc`                  |
| zsh   | `~/.zshrc`                   |
| fish  | `~/.config/fish/config.fish` |

Para que no toque esos archivos, usa `DPER_STACK_NO_MODIFY_PATH=1`:

```sh
curl -fsSL https://raw.githubusercontent.com/dper94/dper-stack-cli/main/install.sh | DPER_STACK_NO_MODIFY_PATH=1 sh
```

Si el instalador avisa de otra copia en `~/.cargo/bin/dper-stack`, quítala con `cargo uninstall dper-stack`.

## Actualización del programa

Cuando hay una versión nueva, el menú ofrece «Actualizar», y `list` e `install` avisan al terminar. También puedes hacerlo tú, con este comando o repitiendo el de instalación:

```sh
dper-stack update
dper-stack --version
```

La versión `0.6.0` y las anteriores necesitan [GitHub CLI](https://cli.github.com) (`gh`) con una sesión para actualizarse con `dper-stack update`. Si no lo tienes, repite el comando de instalación.

> **Si usas Alpine u otro sistema con musl, no actualices.** Una copia `0.7.0` o anterior funciona ahí, pero deja de arrancar si se actualiza a la `0.8.0` o posterior.

## Desinstalación

Borra el programa:

```sh
rm ~/.local/bin/dper-stack
```

Si el instalador añadió la línea del `PATH` y ningún otro programa usa `~/.local/bin`, quítala con el comando de tu shell:

```sh
sed -i --follow-symlinks '\|^export PATH="$HOME/.local/bin:$PATH"$|d' ~/.bashrc
sed -i --follow-symlinks '\|^export PATH="$HOME/.local/bin:$PATH"$|d' ~/.zshrc
sed -i --follow-symlinks '\|^set -gx PATH "$HOME/.local/bin" $PATH$|d' ~/.config/fish/config.fish
```

Las skills instaladas en tus proyectos no se borran. Para quitarlas, usa antes `dper-stack remove --all` en cada proyecto.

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

Hace falta [Bun](https://bun.sh) 1.5.

```sh
bun install          # instala las dependencias de desarrollo
bun run build        # compila el programa en dist/dper-stack
bun run check        # comprueba los tipos, el código y el formato
bun run test         # compila y ejecuta los tests E2E, sin red
bun run test menu    # solo los tests de tests/menu.test.ts
bun run test:real    # recorridos con los repositorios y la versión publicados
```

Para usar tu copia del código, ejecuta `dist/dper-stack` o instálala:

```sh
install -D dist/dper-stack ~/.local/bin/dper-stack
```

Los tests no deben ejecutarse como `root`. También usan `git`, `curl`, `openssl`, `dash`, `zsh`, `readelf` y `setsid`. Los recorridos reales necesitan además `gh` con una sesión y Docker en marcha. La evidencia queda en `.tmp/e2e-proof/`. Los specs, los diseños y las tareas están en `specs/`.

### Publicar una versión

1. Cambia `version` en `package.json` y fusiona el cambio en `main`.
2. Publica desde tu PC. Solo este paso necesita `gh`, con una sesión que pueda escribir en el repositorio:

   ```sh
   git switch main && git pull
   bun install --frozen-lockfile
   bun run release
   ```

El script comprueba el código, compila el binario, ejecuta los tests sobre él y crea la release y su etiqueta con tu sesión de `gh`. La release incluye el binario, su suma y una copia comprimida. No publica nada si algo falla, si tu copia no coincide con `main` en GitHub o si la versión ya existe.

## Licencia

[MIT](LICENSE)
