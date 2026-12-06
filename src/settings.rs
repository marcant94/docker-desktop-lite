use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use eframe::egui;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub font_size: f32,
    #[serde(default = "default_refresh")]
    pub refresh_secs: u64,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_language() -> String {
    crate::i18n::detect().to_string()
}

fn default_accent() -> String {
    "cyan".to_string()
}

fn default_refresh() -> u64 {
    5
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            refresh_secs: default_refresh(),
            theme: default_theme(),
            accent: default_accent(),
            language: default_language(),
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("dev", "docker-desktop-lite", "docker-desktop-lite")
            .map(|d| d.config_dir().join("settings.json"))
    }

    pub fn load() -> Self {
        let Some(p) = Self::path() else {
            return Self::default();
        };
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(p) = Self::path() else { return };
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }
}

/// Aplica el tamaño de letra y la tipografía del tema activo.
///
/// La familia la decide el tema: en HUD se usan las fuentes embebidas
/// (Orbitron para títulos y botones, Share Tech Mono para datos) y en
/// claro/oscuro la proporcional de egui. No hay selector de fuente porque
/// el usuario solo podía elegir familias del sistema que, o repetían la de
/// egui, o no tenían letras.
pub fn apply_font_settings(ctx: &egui::Context, settings: &Settings, theme: crate::theme::Theme) {
    let base = settings.font_size;

    if theme == crate::theme::Theme::Hud {
        let display = egui::FontFamily::Name(crate::theme::FAMILY_DISPLAY.into());
        let term = egui::FontFamily::Name(crate::theme::FAMILY_TERM.into());
        ctx.all_styles_mut(|style| {
            let sizes = [
                (egui::TextStyle::Small, base * 0.86, term.clone()),
                (egui::TextStyle::Body, base * 0.95, term.clone()),
                (egui::TextStyle::Monospace, base * 0.95, term.clone()),
                (egui::TextStyle::Button, base * 0.80, display.clone()),
                (egui::TextStyle::Heading, base * 1.10, display.clone()),
            ];
            for (text_style, size, family) in sizes {
                style
                    .text_styles
                    .insert(text_style, egui::FontId::new(size, family));
            }
        });
        return;
    }

    let family = egui::FontFamily::Proportional;
    ctx.all_styles_mut(|style| {
        let sizes = [
            (egui::TextStyle::Small, base * 0.85),
            (egui::TextStyle::Body, base),
            (egui::TextStyle::Monospace, base),
            (egui::TextStyle::Button, base),
            (egui::TextStyle::Heading, base * 1.4),
        ];
        for (text_style, size) in sizes {
            style
                .text_styles
                .insert(text_style, egui::FontId::new(size, family.clone()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    fn style_for(settings: &Settings, theme: Theme) -> std::sync::Arc<egui::Style> {
        let ctx = egui::Context::default();
        apply_font_settings(&ctx, settings, theme);
        ctx.style_of(egui::Theme::Dark)
    }

    fn heading(style: &egui::Style) -> egui::FontId {
        style.text_styles[&egui::TextStyle::Heading].clone()
    }

    fn body(style: &egui::Style) -> egui::FontId {
        style.text_styles[&egui::TextStyle::Body].clone()
    }

    #[test]
    fn hud_uses_display_for_headings_and_term_for_body() {
        let st = style_for(&Settings::default(), Theme::Hud);
        assert_eq!(
            heading(&st).family,
            egui::FontFamily::Name(crate::theme::FAMILY_DISPLAY.into())
        );
        assert_eq!(
            body(&st).family,
            egui::FontFamily::Name(crate::theme::FAMILY_TERM.into())
        );
    }

    #[test]
    fn light_and_dark_use_egui_proportional() {
        for theme in [Theme::Light, Theme::Dark] {
            let st = style_for(&Settings::default(), theme);
            assert_eq!(heading(&st).family, egui::FontFamily::Proportional);
            assert_eq!(body(&st).family, egui::FontFamily::Proportional);
        }
    }

    #[test]
    fn no_text_style_points_to_a_symbol_or_emoji_font() {
        // Regresión: si alguna familia primaria acaba siendo NotoSansSymbols2
        // o NotoColorEmoji, toda la interfaz se pinta en cuadraditos.
        for theme in [Theme::Light, Theme::Dark, Theme::Hud] {
            let st = style_for(&Settings::default(), theme);
            for (name, font) in st.text_styles.iter() {
                if let egui::FontFamily::Name(fam) = &font.family {
                    let fam = fam.to_string();
                    assert!(
                        !fam.contains("Symbols") && !fam.contains("Emoji"),
                        "{theme:?}/{name:?} usa la fuente de símbolos '{fam}'"
                    );
                }
            }
        }
    }

    #[test]
    fn old_settings_file_with_font_family_still_loads() {
        // Compatibilidad: settings.json antiguos traen "font_family" y no "language".
        let old = r#"{"font_size":15.0,"font_family":"Orbitron","refresh_secs":3,
                      "theme":"hud","accent":"amber"}"#;
        let parsed: Settings = serde_json::from_str(old).expect("debe ignorar la clave sobrante");
        assert_eq!(parsed.font_size, 15.0);
        assert_eq!(parsed.theme, "hud");
        assert_eq!(parsed.accent, "amber");
        assert_eq!(parsed.language, crate::i18n::detect());
    }

    #[test]
    fn language_round_trips_through_json() {
        let s = Settings {
            language: "es".to_string(),
            ..Settings::default()
        };
        let json = serde_json::to_string(&s).unwrap();
        let parsed: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.language, "es");
        assert_eq!(parsed.theme, s.theme);
        assert_eq!(parsed.accent, s.accent);
    }

    #[test]
    fn font_size_scales_every_text_style() {
        let small = Settings {
            font_size: 12.0,
            ..Settings::default()
        };
        let large = Settings {
            font_size: 20.0,
            ..Settings::default()
        };
        let a = style_for(&small, Theme::Hud);
        let b = style_for(&large, Theme::Hud);
        for ts in [
            egui::TextStyle::Small,
            egui::TextStyle::Body,
            egui::TextStyle::Monospace,
            egui::TextStyle::Button,
            egui::TextStyle::Heading,
        ] {
            assert!(
                a.text_styles[&ts].size < b.text_styles[&ts].size,
                "{ts:?} no escala con font_size"
            );
        }
    }
}
