# Docker Desktop Lite

Gestor de Docker de escritorio, ligero, en español e inglés, con tres temas
(claro, oscuro y HUD sci-fi con acento cian/ámbar/verde/rojo)
y enfocado en **liberar espacio**: imágenes, volúmenes y caché de builds.

- **Rust + egui/eframe**: nativo, sin web ni WebKit, sin dependencias pesadas.
- Sin servidor HTTP permanente: habla con el demonio Docker local vía socket
  (`/var/run/docker.sock` en Linux, named pipe en Windows) solo mientras la app está abierta.
- Terminal integrada: aparcada para fase 2 (ver `src/ui.rs`).

## Requisitos

- Rust estable (1.80+) vía [rustup](https://rustup.rs/)
- Docker en ejecución (socket local)
- Linux: cabeceras X11/GL del sistema (normalmente ya instaladas en un escritorio):
  `libx11-dev libgl1-mesa-dev` o equivalentes. Sin WebKit.

## Compilar y ejecutar

```sh
cargo run --release
```

Binario en `target/release/docker-desktop-lite` (~9 MB, sin dependencias web).

Para desarrollo local, `./local-arrancar.sh` basta: usa `cargo run` con el
perfil `dev`, configurado sin debuginfo ni incrementales (~894 MB de
artefactos en vez de ~2,9 GB). Lo mismo aplica a `cargo test` y
`cargo clippy`. Para retirar artefactos superados de `target/` sin borrar la
caché actual: `./local-limpiar.sh` (requiere
`cargo install --locked cargo-prune-superseded`; por defecto conserva lo
modificado en los últimos 7 días). Los binarios de release los genera GitHub Actions desde
un tag `v*`; `desplegar.sh` solo valida el perfil release con `cargo check`.

## Estructura

- `src/main.rs` — punto de entrada eframe
- `src/docker.rs` — cliente Docker vía bollard (df, contenedores, imágenes, volúmenes, build-cache, logs)
- `src/ui.rs` — UI egui: dashboard de espacio, tablas, diálogos de prune
- `src/i18n.rs` — cadenas ES/EN con detección del idioma del SO
- `src/theme.rs` — temas (claro/oscuro/HUD) y paletas de acento
- `src/icons.rs` — constantes de iconos (códigos PUA de Phosphor)
- `assets/fonts/` — fuentes embebidas: Orbitron y Share Tech Mono para el tema
  HUD (SIL OFL, ver `OFL-*.txt`) y un subconjunto de Phosphor Icons para los
  iconos (MIT, ver `LICENSE-Phosphor.txt`). Para regenerar el subconjunto:
  `./assets/fonts/regen-phosphor.sh`
- `src/settings.rs` — preferencias persistentes en `~/.config/docker-desktop-lite/settings.json`

## Releases

Cada tag `v*` dispara `.github/workflows/release.yml`: compila en Linux y Windows,
genera binarios, `.deb` (cargo-deb) y `.AppImage` (`packaging/appimage/build.sh`) y
los publica en GitHub Releases.
Ver `packaging/` para AUR (`docker-desktop-lite` y `docker-desktop-lite-bin`) y COPR (spec).

Para generar un AppImage en local, tras `cargo build --release`:

```sh
./packaging/appimage/build.sh
```
