mod docker;
mod i18n;
mod icons;
mod settings;
mod theme;
mod ui;

pub use settings::{apply_font_settings, Settings};
use theme::{FAMILY_DISPLAY, FAMILY_TERM};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Docker Desktop Lite",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(ui::App::new(cc)))
        }),
    )
}

/// Fuentes del sistema como fallback de las embebidas de egui.
///
/// egui trae solo un subconjunto (Ubuntu-Light + NotoEmoji parcial), por lo que
/// sin esto los iconos/emoji de los botones salen como cuadraditos.
fn setup_fonts(ctx: &eframe::egui::Context) {
    use eframe::egui::{FontData, FontDefinitions, FontFamily};

    let mut fonts = FontDefinitions::default();

    // Fuentes del sistema SOLO como último recurso de glifos: nunca como
    // familia principal. NotoSansSymbols2 y NotoColorEmoji no tienen letras,
    // así que ofrecerlas como fuente de la interfaz la dejaba en cuadraditos.
    // NotoColorEmoji además es CBDT (color) y epaint no lo rasteriza, así que
    // tampoco sirve como fallback: se omite a propósito.
    let candidates: &[(&str, &[&str])] = &[
        (
            "NotoSans",
            &[
                "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            ],
        ),
        (
            "DejaVuSans",
            &[
                "/usr/share/fonts/TTF/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ],
        ),
        (
            "NotoSansSymbols2",
            &["/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf"],
        ),
    ];

    for (name, paths) in candidates {
        for path in *paths {
            if let Ok(data) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert(name.to_string(), FontData::from_owned(data).into());
                if let Some(proportional) = fonts.families.get_mut(&FontFamily::Proportional) {
                    proportional.push(name.to_string());
                }
                if let Some(monospace) = fonts.families.get_mut(&FontFamily::Monospace) {
                    monospace.push(name.to_string());
                }
                break;
            }
        }
    }

    // --- Fuentes embebidas del tema HUD (OFL, ver assets/fonts/OFL-*.txt) ---
    // Orbitron y Share Tech Mono no cubren casi ningún icono (↓ ↑ ● ■ …),
    // así que cada familia se registra CON la cadena de fallback del sistema:
    // si falta un glifo, se busca en las fuentes de arriba.
    const EMBEDDED: [(&str, &[u8]); 3] = [
        (
            "OrbitronRegular",
            include_bytes!("../assets/fonts/Orbitron-Regular.ttf"),
        ),
        (
            "OrbitronBold",
            include_bytes!("../assets/fonts/Orbitron-Bold.ttf"),
        ),
        (
            "ShareTechMono",
            include_bytes!("../assets/fonts/ShareTechMono-Regular.ttf"),
        ),
    ];
    for (name, data) in EMBEDDED {
        fonts
            .font_data
            .insert(name.to_string(), FontData::from_static(data).into());
    }
    // Iconos: subconjunto de Phosphor (MIT, ~6 KB). Los códigos PUA no
    // existen en ninguna otra fuente, así que van al final como último
    // recurso de las familias base (y, por copia, también de las del HUD).
    fonts.font_data.insert(
        "PhosphorIcons".to_string(),
        FontData::from_static(include_bytes!("../assets/fonts/Phosphor-Subset.ttf")).into(),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("PhosphorIcons".to_string());
    }

    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (family, primary) in [
        (FAMILY_DISPLAY, "OrbitronBold"),
        (FAMILY_TERM, "ShareTechMono"),
    ] {
        let mut chain = vec![primary.to_string()];
        chain.extend(fallback.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name(family.into()), chain);
    }

    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod font_tests {
    use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

    const EMBEDDED: [(&str, &[u8]); 3] = [
        (
            "OrbitronRegular",
            include_bytes!("../assets/fonts/Orbitron-Regular.ttf"),
        ),
        (
            "OrbitronBold",
            include_bytes!("../assets/fonts/Orbitron-Bold.ttf"),
        ),
        (
            "ShareTechMono",
            include_bytes!("../assets/fonts/ShareTechMono-Regular.ttf"),
        ),
    ];

    /// Carga cada fuente embebida como ÚNICA familia (sin fallback) y comprueba
    /// qué glifos resuelve. Sirve de doble verificación: si el asset se
    /// corrompe, egui no resolvería ni la 'A'.
    fn glyphs_of(name: &str, bytes: &'static [u8], chars: &str) -> Vec<(char, bool)> {
        let ctx = egui::Context::default();
        let mut fonts = FontDefinitions::default();
        fonts
            .font_data
            .insert(name.to_string(), FontData::from_static(bytes).into());
        fonts
            .families
            .insert(FontFamily::Name("Solo".into()), vec![name.to_string()]);
        ctx.set_fonts(fonts);
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();

        let font = egui::FontId::new(14.0, FontFamily::Name("Solo".into()));
        chars
            .chars()
            .map(|c| (c, ctx.fonts_mut(|f| f.has_glyph(&font, c))))
            .collect()
    }

    #[test]
    fn embedded_fonts_parse_and_have_latin_glyphs() {
        for (name, bytes) in EMBEDDED {
            assert!(bytes.len() > 10_000, "{name}: sospechosamente pequeño");
            for (ch, ok) in glyphs_of(name, bytes, "AaÁ1") {
                assert!(ok, "{name}: no resuelve '{ch}'");
            }
        }
    }

    /// Deben faltar los iconos a propósito: es lo que justifica la cadena de
    /// fallback. Si algún día las fuentes los traen, sobra complejidad.
    #[test]
    fn embedded_fonts_lack_icon_glyphs_so_fallback_is_required() {
        let (name, bytes) = EMBEDDED[1]; // Orbitron Bold
        for (ch, ok) in glyphs_of(name, bytes, "↓●■") {
            assert!(!ok, "Orbitron ya incluye {ch}: revisar el fallback");
        }
    }
}

#[cfg(test)]
mod hud_font_tests {
    use crate::theme;

    /// Regresión: las familias del HUD deben resolver texto latino Y los
    /// iconos (vía cadena de fallback). Si alguna cadena se rompe, la UI
    /// sale entera de cuadraditos.
    #[test]
    fn hud_families_resolve_real_glyphs() {
        let ctx = eframe::egui::Context::default();
        super::setup_fonts(&ctx);
        // Los fonts solo existen tras un frame; las texturas hay que vaciarlas
        // o epaint protesta al soltar el output.
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();

        let mut missing = Vec::new();
        for fam in [theme::FAMILY_TERM, theme::FAMILY_DISPLAY] {
            let font = eframe::egui::FontId::new(14.0, eframe::egui::FontFamily::Name(fam.into()));
            ctx.fonts_mut(|f| {
                for ch in "Hola 123 ñ ↓ ● ■".chars() {
                    if ch == ' ' {
                        continue;
                    }
                    if !f.has_glyph(&font, ch) {
                        missing.push(format!("{fam}: '{ch}'"));
                    }
                }
            });
        }
        assert!(missing.is_empty(), "glifos sin resolver: {missing:?}");
    }

    /// Cada constante de `icons` debe existir en el subconjunto de Phosphor:
    /// si se edita el código de un icono o se olvida regenerar el TTF, falla.
    #[test]
    fn every_icon_exists_in_the_phosphor_subset() {
        use crate::icons;
        let ctx = eframe::egui::Context::default();
        let mut fonts = eframe::egui::FontDefinitions::default();
        fonts.font_data.insert(
            "PhosphorOnly".to_string(),
            eframe::egui::FontData::from_static(include_bytes!(
                "../assets/fonts/Phosphor-Subset.ttf"
            ))
            .into(),
        );
        fonts.families.insert(
            eframe::egui::FontFamily::Name("PhosphorOnly".into()),
            vec!["PhosphorOnly".to_string()],
        );
        ctx.set_fonts(fonts);
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();

        let font =
            eframe::egui::FontId::new(14.0, eframe::egui::FontFamily::Name("PhosphorOnly".into()));
        for (name, ch) in icons::ALL {
            let c = ch.chars().next().unwrap();
            assert!(
                ctx.fonts_mut(|f| f.has_glyph(&font, c)),
                "el icono {name} (U+{:04X}) no está en Phosphor-Subset.ttf; \
                 añádelo a assets/fonts/regen-phosphor.sh y regenéralo",
                c as u32
            );
        }
    }

    /// Tras `setup_fonts`, los iconos deben resolverse en TODAS las familias
    /// que usa la interfaz (proporcional, monoespaciada y las dos del HUD).
    #[test]
    fn every_icon_resolves_in_all_ui_families() {
        use crate::icons;
        let ctx = eframe::egui::Context::default();
        super::setup_fonts(&ctx);
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();

        let families = [
            eframe::egui::FontFamily::Proportional,
            eframe::egui::FontFamily::Monospace,
            eframe::egui::FontFamily::Name(theme::FAMILY_DISPLAY.into()),
            eframe::egui::FontFamily::Name(theme::FAMILY_TERM.into()),
        ];
        for fam in families {
            let font = eframe::egui::FontId::new(14.0, fam.clone());
            for (name, ch) in icons::ALL {
                let c = ch.chars().next().unwrap();
                assert!(
                    ctx.fonts_mut(|f| f.has_glyph(&font, c)),
                    "el icono {name} no resuelve en {fam:?}"
                );
            }
        }
    }
}
