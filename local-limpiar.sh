#!/usr/bin/env bash
# Limpia artefactos de compilación superados en target/ (conserva siempre el
# build más reciente de cada unidad, más todo lo modificado dentro de la ventana).
# Usa `cargo-prune-superseded` (MIT): cargo install --locked cargo-prune-superseded
#
# Uso: ./local-limpiar.sh [ventana] [opciones]
#   ./local-limpiar.sh               # conserva lo de los últimos 7 días
#   ./local-limpiar.sh 30d --dry-run # simula: borraría lo de más de 30 días
set -euo pipefail

cd "$(dirname "$0")"

WINDOW="${1:-7d}"
shift || true

if ! [[ "$WINDOW" =~ ^[0-9]+[smhd]$ ]]; then
  echo "Uso: $0 [ventana] [opciones]   (ventana: p. ej. 7d, 36h, 30m)" >&2
  exit 1
fi

if ! cargo prune-superseded --version >/dev/null 2>&1; then
  echo "cargo-prune-superseded no está instalado." >&2
  echo "Instálalo con: cargo install --locked cargo-prune-superseded" >&2
  exit 1
fi

exec cargo prune-superseded --keep-within "$WINDOW" "$@" target
