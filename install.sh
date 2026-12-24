#!/bin/sh
{
set -eu

repository="dper94/dper-stack-cli"
releases="https://github.com/$repository/releases"
binary="dper-stack-x86_64-linux"
temporary=
compressed=

fail() {
  printf 'Error: %s\n' "$1" >&2
  exit 1
}

warn() {
  printf '%s\n' "$1" >&2
}

remove_temporary() {
  for leftover in "$temporary" "$compressed"; do
    if [ -n "$leftover" ]; then
      rm -f "$leftover"
    fi
  done
}

cancel() {
  warn "Instalación cancelada."
  exit "$1"
}

require() {
  for tool in "$@"; do
    command -v "$tool" >/dev/null 2>&1 ||
      fail "hace falta «$tool». Instálalo y vuelve a intentarlo. No se ha cambiado nada."
  done
}

has_supported_glibc() {
  libc="$(getconf GNU_LIBC_VERSION 2>/dev/null)" || return 1
  number="${libc#glibc }"
  major="${number%%.*}"
  minor="${number#*.}"
  minor="${minor%%.*}"
  case "$libc" in "glibc "*.*) ;; *) return 1 ;; esac
  case "$major" in "" | *[!0-9]*) return 1 ;; esac
  case "$minor" in "" | *[!0-9]*) return 1 ;; esac
  [ "$major" -gt 2 ] || { [ "$major" -eq 2 ] && [ "$minor" -ge 17 ]; }
}

make_temporary() {
  if ! created="$(mktemp "$folder/.dper-stack-XXXXXX" 2>&1)"; then
    fail "no se puede escribir en $folder: $created"
  fi
}

fetch() {
  code=0
  curl --disable --silent --show-error --fail --proto '=https' --proto-redir '=https' \
    --connect-timeout 10 --speed-limit 1 --speed-time 30 "$@" || code=$?
  case "$code" in
    0) ;;
    22) fail "GitHub no tiene disponible lo necesario para instalar dper-stack. Revisa $releases" ;;
    *) fail "no se pudo descargar dper-stack. Revisa tu conexión y vuelve a intentarlo." ;;
  esac
}

in_path() {
  case ":$PATH:" in
    *":$folder:"* | *":$folder/:"*) return 0 ;;
    *) return 1 ;;
  esac
}

warn_other_copy() {
  found="$(command -v dper-stack || true)"
  case "$found" in
    "" | "$program" | "$folder//dper-stack") ;;
    *) warn "Aviso: tienes otra copia en $found. Al escribir dper-stack se ejecutará esa, no la que acabas de instalar." ;;
  esac
}

explain_path() {
  warn "Para usar dper-stack, añade $folder al PATH de tu terminal."
  if [ -n "$line" ]; then
    warn "Puedes hacerlo con esta línea en $file:"
    warn "  $line"
  fi
}

contains_line() {
  [ -f "$file" ] && grep -qxF -e "$line" "$file" 2>/dev/null
}

append_line() {
  separator=
  if [ -s "$file" ] && [ -n "$(tail -c 1 "$file")" ]; then
    separator='
'
  fi
  mkdir -p "${file%/*}" && printf '%s%s\n' "$separator" "$line" >> "$file"
}

set_up_path() {
  if in_path; then
    warn_other_copy
    return
  fi

  file=
  line=
  shell="${SHELL:-}"
  case "${shell##*/}" in
    bash)
      file="$HOME/.bashrc"
      line='export PATH="$HOME/.local/bin:$PATH"'
      ;;
    zsh)
      file="${ZDOTDIR:-$HOME}/.zshrc"
      line='export PATH="$HOME/.local/bin:$PATH"'
      ;;
    fish)
      file="${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish"
      line='set -gx PATH "$HOME/.local/bin" $PATH'
      ;;
  esac

  if [ -z "$line" ] || [ "${DPER_STACK_NO_MODIFY_PATH:-}" = 1 ]; then
    explain_path
    warn_other_copy
  elif contains_line; then
    printf '%s ya añade %s al PATH. Abre otra terminal para usar dper-stack.\n' "$file" "$folder"
  elif (append_line) 2>/dev/null; then
    printf 'Se ha añadido %s al PATH en %s. Abre otra terminal para usar dper-stack.\n' "$folder" "$file"
  else
    warn "No se ha podido modificar $file."
    explain_path
    warn_other_copy
  fi
}

require uname
system="$(uname -s)"
machine="$(uname -m)"
[ "$system $machine" = "Linux x86_64" ] ||
  fail "dper-stack solo funciona en Linux x86_64, y este equipo es $system $machine. No se ha cambiado nada."
has_supported_glibc ||
  fail "dper-stack necesita glibc 2.17 o posterior, y este sistema no la tiene. No se ha cambiado nada."
require curl gzip sha256sum mktemp mkdir chmod mv rm grep tail
[ -n "${HOME:-}" ] || fail "la variable HOME no está definida. No se ha cambiado nada."

folder="$HOME/.local/bin"
program="$folder/dper-stack"

trap remove_temporary EXIT
trap 'cancel 129' HUP
trap 'cancel 130' INT
trap 'cancel 143' TERM

echo "Buscando la última versión de dper-stack..."
answer="$(fetch --max-time 15 --output /dev/null --write-out '%{http_code} %{redirect_url}' --url "$releases/latest")"
case "$answer" in
  "302 $releases/tag/"*) tag="${answer#"302 $releases/tag/"}" ;;
  "302 $releases") fail "todavía no hay ninguna versión publicada en $releases" ;;
  *) fail "no se pudo reconocer la última versión publicada en $releases" ;;
esac
printf '%s\n' "$tag" | grep -qxE 'v[0-9]+\.[0-9]+\.[0-9]+' ||
  fail "no se pudo reconocer la última versión publicada en $releases"
version="${tag#v}"

if [ -d "$program" ]; then
  fail "no se puede instalar en $program: es una carpeta."
fi
reason="$(mkdir -p "$folder" 2>&1)" || fail "no se puede escribir en $folder: $reason"
make_temporary
temporary="$created"
make_temporary
compressed="$created"

echo "Descargando dper-stack $version..."
expected="$(fetch --location --url "$releases/download/$tag/$binary.sha256")"
fetch --location --output "$compressed" --url "$releases/download/$tag/$binary.gz"
reason="$(gzip -dc < "$compressed" 2>&1 > "$temporary")" ||
  fail "la descarga no es válida: no se ha podido descomprimir ($reason). Vuelve a intentarlo."
actual="$(sha256sum < "$temporary")"
[ -n "$expected" ] && [ "${actual%% *}" = "${expected%% *}" ] ||
  fail "la descarga no es válida: no coincide con su suma de comprobación. Vuelve a intentarlo."

reason="$( (chmod 755 "$temporary" && mv -f "$temporary" "$program") 2>&1)" ||
  fail "no se puede escribir $program: $reason"
temporary=

echo "dper-stack $version instalado en $program"
set_up_path
exit 0
}
