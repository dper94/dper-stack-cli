#!/usr/bin/env bash
# Publica en GitHub la versión que declara Cargo.toml. No recibe argumentos.
# Solo crea la release si todas las comprobaciones anteriores terminan bien.
set -euo pipefail

readonly REPOSITORY="dper94/dper-stack-cli"
readonly TARGET="x86_64-unknown-linux-gnu"
readonly BINARY="dper-stack-x86_64-linux"

fail() {
  echo "Error: $1" >&2
  echo "No se ha publicado nada." >&2
  exit 1
}

cd "$(dirname "$0")/.."

package="$(cargo pkgid --locked)" || fail "no se pudo leer la versión de Cargo.toml."
readonly version="${package##*[#@]}"
readonly tag="v$version"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "la versión «$version» no es MAYOR.MENOR.PARCHE."

# Lo publicado debe ser exactamente lo que hay en main.
[[ -z "$(git status --porcelain)" ]] || fail "hay cambios sin guardar en git."
git fetch --quiet origin main || fail "no se pudo consultar main en GitHub."
commit="$(git rev-parse HEAD)"
readonly commit
[[ "$commit" == "$(git rev-parse FETCH_HEAD)" ]] ||
  fail "tu copia no coincide con main en GitHub. Ejecuta «git switch main && git pull»."
existing="$(git ls-remote --tags origin "refs/tags/$tag")" || fail "no se pudieron consultar las versiones publicadas."
[[ -z "$existing" ]] || fail "la versión $tag ya existe en GitHub. Cambia la versión en Cargo.toml."

folder="$(mktemp -d)"
readonly folder
trap 'rm -rf "$folder"' EXIT

echo "Ejecutando los tests..."
cargo test --locked || fail "los tests han fallado."

echo "Compilando dper-stack $version..."
# Con --target, RUSTFLAGS no afecta a lo que se ejecuta durante la compilación.
RUSTFLAGS="-C target-feature=+crt-static" \
  cargo build --release --locked --target "$TARGET" --target-dir "$folder/target" ||
  fail "la compilación ha fallado."
cp "$folder/target/$TARGET/release/dper-stack" "$folder/$BINARY"

dynamic="$(readelf --dynamic "$folder/$BINARY")" || fail "no se pudo examinar el binario."
[[ "$dynamic" != *NEEDED* ]] || fail "el binario requiere librerías del sistema."
answer="$("$folder/$BINARY" --version)" || fail "el binario no arranca."
[[ "$answer" == "dper-stack $version" ]] || fail "el binario responde «$answer», no la versión $version."
(cd "$folder" && sha256sum "$BINARY" > "$BINARY.sha256")

echo "Publicando $tag..."
# gh crea la etiqueta en ese commit y no hace visible la release hasta subir los archivos.
gh release create "$tag" "$folder/$BINARY" "$folder/$BINARY.sha256" \
  --repo "$REPOSITORY" --target "$commit" --title "$tag" --generate-notes || {
  echo "Error: gh no completó la publicación. Revisa https://github.com/$REPOSITORY/releases antes de reintentar." >&2
  exit 1
}
