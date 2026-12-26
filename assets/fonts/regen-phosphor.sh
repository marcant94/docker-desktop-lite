#!/usr/bin/env bash
# Regenera assets/fonts/Phosphor-Subset.ttf con SOLO los iconos que usa la app.
#
# La fuente completa (Phosphor regular) pesa ~477 KB; el subconjunto, ~6 KB.
# Los códigos son privados (PUA) y se usan desde `src/icons.rs`: si añades un
# icono, añade aquí su nombre en ICONS y en `src/icons.rs` su constante.
#
# Requisitos: curl y fontTools (`pip install fonttools`).
set -euo pipefail

cd "$(dirname "$0")"

BASE="https://raw.githubusercontent.com/phosphor-icons/web/master/src/regular"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Nombres de icono en Phosphor. Deben coincidir con los de src/icons.rs.
ICONS=(
  play pause stop clock-counter-clockwise
  power trash list info sparkle
  sun moon circle arrow-down arrow-up
  x gear broom
)

curl -fsSL -o "$TMP/Phosphor.ttf" "https://github.com/phosphor-icons/web/raw/master/src/regular/Phosphor.ttf"
curl -fsSL -o "$TMP/style.css"   "$BASE/style.css"
curl -fsSL -o LICENSE-Phosphor.txt "$BASE/../../LICENSE"

# Traduce nombres a códigos Unicode del CSS (sólo los que estén en ICONS).
UNICODES=$(python3 - "$TMP/style.css" "${ICONS[@]}" <<'PY'
import re, sys
css = open(sys.argv[1]).read()
code = dict(re.findall(r'\.ph\.ph-([a-z0-9-]+):before\s*\{\s*content:\s*"\\([0-9a-fA-F]+)"', css))
out = []
for name in sys.argv[2:]:
    if name not in code:
        sys.exit(f"icono desconocido en Phosphor: {name}")
    out.append("U+" + code[name].upper())
print(",".join(out))
PY
)

python3 -m fontTools.subset "$TMP/Phosphor.ttf" \
  --unicodes="$UNICODES" \
  --output-file=Phosphor-Subset.ttf

ls -l Phosphor-Subset.ttf
