mod docker;
mod i18n;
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
    /// Las fuentes embebidas deben parsear: si el asset se corrompe o se
    /// sustituye por una fuente variable, egui fallaría al arrancar.
    #[test]
    fn embedded_fonts_parse_and_have_wildcard() {
        let cases: [(&str, &[u8]); 3] = [
            (
                "Orbitron-Regular",
                include_bytes!("../assets/fonts/Orbitron-Regular.ttf"),
            ),
            (
                "Orbitron-Bold",
                include_bytes!("../assets/fonts/Orbitron-Bold.ttf"),
            ),
            (
                "ShareTechMono",
                include_bytes!("../assets/fonts/ShareTechMono-Regular.ttf"),
            ),
        ];
        for (name, bytes) in cases {
            assert!(bytes.len() > 10_000, "{name}: sospechosamente pequeño");
            let face = ttf_parser::Face::parse(bytes, 0)
                .unwrap_or_else(|e| panic!("{name}: no parsea: {e:?}"));
            assert!(face.glyph_index('A').is_some(), "{name}: no tiene 'A'");
        }
    }

    /// Deben faltar los iconos a propósito: es lo que justifica la cadena de
    /// fallback. Si algún día las fuentes los traen, sobra complejidad.
    #[test]
    fn embedded_fonts_lack_icon_glyphs_so_fallback_is_required() {
        let bytes = include_bytes!("../assets/fonts/Orbitron-Bold.ttf");
        let face = ttf_parser::Face::parse(bytes, 0).unwrap();
        for ch in ['↓', '●', '■'] {
            assert!(
                face.glyph_index(ch).is_none(),
                "Orbitron ya incluye {ch}: revisar el fallback"
            );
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
}
