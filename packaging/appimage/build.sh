#!/usr/bin/env bash
# Empaqueta el binario Linux como AppImage.
#
# Uso: packaging/appimage/build.sh [binario] [directorio-salida]
# Por defecto toma target/release/docker-desktop-lite y escribe en dist/.
#
# No empaqueta libGL ni libX11/wayland a propósito: son librerías del
# sistema (los drivers de GPU no se pueden distribuir) y el binario las
# carga en tiempo de ejecución. El AppImage aporta el ejecutable, su
# .desktop, el icono y el runtime de AppImage en un solo fichero.
set -euo pipefail

cd "$(dirname "$0")/../.."

BIN="${1:-target/release/docker-desktop-lite}"
OUT_DIR="${2:-dist}"
APPIMAGE_NAME="docker-desktop-lite-linux-x86_64.AppImage"

if [ ! -f "$BIN" ]; then
  echo "No existe el binario '$BIN'. Compila antes con: cargo build --release" >&2
  exit 1
fi

APPDIR=$(mktemp -d)
trap 'rm -rf "$APPDIR"' EXIT
chmod 755 "$APPDIR" # appimagetool exige 0755 en la raíz del AppDir

mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps"

install -Dm755 "$BIN" "$APPDIR/usr/bin/docker-desktop-lite"
install -Dm644 packaging/appimage/docker-desktop-lite.desktop \
  "$APPDIR/usr/share/applications/docker-desktop-lite.desktop"
install -Dm644 packaging/appimage/docker-desktop-lite.png \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps/docker-desktop-lite.png"

# Copias en la raíz del AppDir que exige el formato AppImage.
cp packaging/appimage/docker-desktop-lite.desktop "$APPDIR/docker-desktop-lite.desktop"
cp packaging/appimage/docker-desktop-lite.png "$APPDIR/docker-desktop-lite.png"
ln -s usr/bin/docker-desktop-lite "$APPDIR/AppRun"
# Los directorios deben ser legibles por cualquier usuario dentro del AppImage.
chmod -R a+rX "$APPDIR"

# appimagetool: se reutiliza de la caché si ya está descargado.
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/appimagetool"
mkdir -p "$CACHE_DIR"
TOOL="$CACHE_DIR/appimagetool-x86_64.AppImage"
if [ ! -x "$TOOL" ]; then
  echo "Descargando appimagetool..."
  curl -fsSL -o "$TOOL" \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$TOOL"
fi

mkdir -p "$OUT_DIR"
# Sin FUSE (CI o contenedores): el propio AppImage se extrae y se ejecuta.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" "$APPDIR" "$OUT_DIR/$APPIMAGE_NAME"

echo "AppImage generado: $OUT_DIR/$APPIMAGE_NAME"
