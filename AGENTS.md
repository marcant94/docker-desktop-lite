# AGENTS.md

Instrucciones para agentes que trabajen en este repositorio.

## Comandos

- Arrancar la app: `./local-arrancar.sh` (equivale a `cargo run`).
- Limpiar artefactos superados de `target/`: `./local-limpiar.sh` (usa
  `cargo-prune-superseded`, que conserva el build más reciente de cada unidad y
  todo lo modificado en la ventana; por defecto 7 días).
- Tests: `cargo test`.
- Formato y lints (obligatorios antes de dar por terminado un cambio):
  `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings`.
- Build de release local, solo si hace falta: `cargo build --release`.
  GitHub Actions genera los binarios al hacer push a la rama `release`.

## Perfiles de compilación

`[profile.dev]` está configurado a propósito como perfil ligero:
`opt-level = 1`, `debug = false`, `incremental = false`, `strip = true`,
`lto = false`. Así `cargo run`, `cargo test` y `cargo clippy` dejan
`target/debug` en ~894 MB en vez de ~2,9 GB.

- No añadas un perfil alternativo tipo `dev-release`; el perfil `dev` ya cumple
  esa función.
- No cambies estos ajustes sin medir el tamaño de `target/`.
- Para recuperar espacio: `cargo clean --profile dev`.
- `target/` y `bin/` son artefactos: no los edites.

## Estructura

- `src/main.rs` — entrada eframe y fuentes.
- `src/ui.rs` — interfaz egui: vistas, tablas, diálogos y panel de ajustes.
- `src/docker.rs` — cliente Docker vía bollard.
- `src/i18n.rs` — cadenas ES/EN; todo texto visible usa `i18n::t("clave")`.
- `src/theme.rs` — temas claro/oscuro/HUD y acentos.
- `src/icons.rs` — iconos de la interfaz (códigos PUA de Phosphor); el texto
  visible va en `i18n`, pero los iconos de botones usan estas constantes.
- `src/settings.rs` — preferencias en `~/.config/docker-desktop-lite/settings.json`.
- `assets/fonts/` — fuentes embebidas: Orbitron y Share Tech Mono (tema HUD) y
  el subconjunto de Phosphor Icons (iconos). No sustituir sin revisar
  licencias; el subconjunto se regenera con `assets/fonts/regen-phosphor.sh`.

## Convenciones

- Los tests son módulos `#[cfg(test)]` dentro de cada archivo; no hay `tests/`.
- Al añadir una cadena de UI, añade su traducción ES y EN en `src/i18n.rs`.
- La app necesita el socket de Docker local para probarse manualmente.
- Responde y documenta en español, como el resto del repositorio.
- Los mensajes de commit deben ir en español.

## Release

- `./desplegar.sh` desde `main`: sube la versión, actualiza `Cargo.lock`,
  ejecuta fmt/clippy/`cargo check --release` en un target temporal, commitea,
  crea el tag local y hace push a `release`. El binario release lo compila
  GitHub Actions; no hace falta `cargo build --release` en local.
- `.github/workflows/release.yml` compila Linux y Windows, empaqueta `.deb` y
  `.AppImage` (`packaging/appimage/build.sh`), calcula checksums y publica el
  GitHub Release. Antes, audita las dependencias con `cargo audit`: una
  vulnerabilidad conocida (RustSec) bloquea el release; los avisos de crates
  sin mantenimiento no.
- No publiques a crates.io.
