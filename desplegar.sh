#!/usr/bin/env bash
# Despliega a la rama `release`: pregunta la versión (patch por defecto),
# actualiza Cargo.toml/Cargo.lock, commitea, taggea y pushea main -> release.
set -euo pipefail

cd "$(dirname "$0")"

BRANCH=$(git branch --show-current)
if [ "$BRANCH" != "main" ] && [ "$BRANCH" != "master" ]; then
  echo "Estás en '$BRANCH'. Cambia a main/master antes de desplegar." >&2
  exit 1
fi

CURRENT=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
IFS='.' read -r MA MI PA <<< "$CURRENT"
MA=${MA:-0}; MI=${MI:-0}; PA=${PA:-0}

NEXT_PATCH="$MA.$MI.$((PA + 1))"
NEXT_MINOR="$MA.$((MI + 1)).0"
NEXT_MAJOR="$((MA + 1)).0.0"

echo "Versión actual (Cargo.toml): $CURRENT"
echo "¿A qué versión subimos?"
echo "  1) patch $NEXT_PATCH  [por defecto]"
echo "  2) minor $NEXT_MINOR"
echo "  3) major $NEXT_MAJOR"
read -rp "Elige [1/2/3]: " CHOICE
case "${CHOICE:-1}" in
  2) NEW=$NEXT_MINOR ;;
  3) NEW=$NEXT_MAJOR ;;
  *) NEW=$NEXT_PATCH ;;
esac

echo "Versión elegida: $NEW"
read -rp "¿Seguir? [S/n]: " GO
case "${GO:-S}" in
  [nN]*) echo "Cancelado."; exit 0 ;;
esac

# 1. Actualizar versión en Cargo.toml y Cargo.lock
sed -i -E "0,/^version = \".*\"/s//version = \"$NEW\"/" Cargo.toml
cargo update -p docker-desktop-lite --precise "$NEW"

# 2. Verificar que compila y pasa lints.
# El binario release lo compila GitHub Actions; validamos el perfil release
# en un target temporal para no dejar cientos de MB en target/release.
cargo fmt --check
cargo clippy --all-targets -- -D warnings
CHECK_TARGET=$(mktemp -d)
trap 'rm -rf "$CHECK_TARGET"' EXIT
CARGO_TARGET_DIR="$CHECK_TARGET" cargo check --release --locked

# 3. Commit + tag
git add Cargo.toml Cargo.lock
git commit -m "chore: bump version to $NEW" --allow-empty
git tag "v$NEW"

# 4. Push main:release (el workflow solo escucha la rama release)
git push origin "$BRANCH:release"

echo "Desplegado v$NEW en rama release. El workflow creará el Release en GitHub."
