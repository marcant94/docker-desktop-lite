//! Iconos de la interfaz.
//!
//! Salen de `assets/fonts/Phosphor-Subset.ttf` (Phosphor Icons, licencia MIT),
//! un subconjunto de ~6 KB con sólo los glifos que usa la app. Los puntos de
//! código son privados (PUA, U+E000..), así que no chocan con texto normal:
//! el fallback del sistema los resuelve en esta fuente sumada al final de la
//! cadena de las familias proporcional y monoespaciada.
//!
//! Antes se usaban glifos sueltos de DejaVu/NotoSansSymbols (`■ ⏻ ‖ …`) que
//! tenían grosores y cajas distintos entre sí. Si añades un icono: agrégalo
//! también en `assets/fonts/regen-phosphor.sh` y regenera el subconjunto.

/// Engranaje (Configuración).
pub const GEAR: &str = "\u{e270}";
/// Sol (tema claro).
pub const SUN: &str = "\u{e472}";
/// Luna (tema oscuro).
pub const MOON: &str = "\u{e330}";
/// Destello (tema HUD).
pub const SPARKLE: &str = "\u{e6a2}";
/// Cerrar.
pub const CLOSE: &str = "\u{e4f6}";
/// Detener.
pub const STOP: &str = "\u{e46c}";
/// Iniciar / reanudar.
pub const PLAY: &str = "\u{e3d0}";
/// Pausar.
pub const PAUSE: &str = "\u{e39e}";
/// Reiniciar.
pub const RESTART: &str = "\u{e1a0}";
/// Matar.
pub const POWER: &str = "\u{e3da}";
/// Eliminar / papelera.
pub const TRASH: &str = "\u{e4a6}";
/// Logs (lista).
pub const LOGS: &str = "\u{e2f0}";
/// Información / detalles.
pub const INFO: &str = "\u{e2ce}";
/// Limpiar (escoba).
pub const BROOM: &str = "\u{ec54}";
/// Punto de estado.
pub const CIRCLE: &str = "\u{e18a}";
/// Descarga / entrada.
pub const ARROW_DOWN: &str = "\u{e03e}";
/// Subida / salida.
pub const ARROW_UP: &str = "\u{e08e}";

/// Todos los iconos con su nombre, para los tests.
#[cfg(test)]
pub const ALL: &[(&str, &str)] = &[
    ("GEAR", GEAR),
    ("SUN", SUN),
    ("MOON", MOON),
    ("SPARKLE", SPARKLE),
    ("CLOSE", CLOSE),
    ("STOP", STOP),
    ("PLAY", PLAY),
    ("PAUSE", PAUSE),
    ("RESTART", RESTART),
    ("POWER", POWER),
    ("TRASH", TRASH),
    ("LOGS", LOGS),
    ("INFO", INFO),
    ("BROOM", BROOM),
    ("CIRCLE", CIRCLE),
    ("ARROW_DOWN", ARROW_DOWN),
    ("ARROW_UP", ARROW_UP),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_single_private_use_chars() {
        let mut seen = std::collections::HashSet::new();
        for (name, ch) in ALL {
            assert_eq!(ch.chars().count(), 1, "{name} no es un único carácter");
            let c = ch.chars().next().unwrap();
            assert!(
                ('\u{e000}'..='\u{f8ff}').contains(&c),
                "{name} no está en el área de uso privado: U+{:04X}",
                c as u32
            );
            assert!(seen.insert(c), "{name} repite U+{:04X}", c as u32);
        }
    }
}
