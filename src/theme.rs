//! Paletas de la interfaz: claro, oscuro y HUD sci-fi con acento elegible.
//!
//! El tema se guarda en `Settings` y se aplica con `apply()`. El acento solo
//! afecta al tema HUD; claro y oscuro usan los `Visuals` estándar de egui.

use std::sync::RwLock;

use eframe::egui::{self, Color32, CornerRadius, Stroke};

/// Familias tipográficas del tema HUD. Se registran en `main::setup_fonts`.
pub const FAMILY_DISPLAY: &str = "HudDisplay";
pub const FAMILY_TERM: &str = "HudTerm";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    Light,
    #[default]
    Dark,
    Hud,
}

impl Theme {
    pub fn id(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::Hud => "hud",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s {
            "light" => Theme::Light,
            "hud" => Theme::Hud,
            _ => Theme::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Accent {
    #[default]
    Cyan,
    Amber,
    Green,
    Red,
}

impl Accent {
    pub fn id(self) -> &'static str {
        match self {
            Accent::Cyan => "cyan",
            Accent::Amber => "amber",
            Accent::Green => "green",
            Accent::Red => "red",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s {
            "amber" => Accent::Amber,
            "green" => Accent::Green,
            "red" => Accent::Red,
            _ => Accent::Cyan,
        }
    }

    /// Color principal del acento.
    pub fn color(self) -> Color32 {
        match self {
            Accent::Cyan => Color32::from_rgb(34, 211, 238),
            Accent::Amber => Color32::from_rgb(251, 191, 36),
            Accent::Green => Color32::from_rgb(74, 222, 128),
            Accent::Red => Color32::from_rgb(248, 113, 113),
        }
    }

    /// Variante apagada para bordes en reposo.
    pub fn dim(self) -> Color32 {
        match self {
            Accent::Cyan => Color32::from_rgb(18, 110, 125),
            Accent::Amber => Color32::from_rgb(146, 96, 12),
            Accent::Green => Color32::from_rgb(30, 122, 68),
            Accent::Red => Color32::from_rgb(140, 48, 48),
        }
    }
}

static CURRENT: RwLock<(Theme, Accent)> = RwLock::new((Theme::Dark, Accent::Cyan));

pub fn current() -> (Theme, Accent) {
    *CURRENT.read().unwrap()
}

/// Fija el tema activo (lo leen `current()` y los badges).
fn set_current(theme: Theme, accent: Accent) {
    *CURRENT.write().unwrap() = (theme, accent);
}

/// Aplica tema + acento (visuals y espaciado) a los estilos claro y oscuro.
pub fn apply(ctx: &egui::Context, theme: Theme, accent: Accent) {
    set_current(theme, accent);
    let visuals = visuals(theme, accent);
    ctx.all_styles_mut(|style| {
        style.visuals = visuals.clone();
        style.spacing = spacing(theme);
    });
}

/// Ajustes de densidad: el HUD es más compacto y con esquinas "técnicas".
fn spacing(theme: Theme) -> egui::Spacing {
    let mut sp = egui::Spacing::default();
    match theme {
        Theme::Hud => {
            sp.item_spacing = egui::vec2(8.0, 6.0);
            sp.button_padding = egui::vec2(10.0, 5.0);
            sp.scroll.bar_width = 4.0;
            sp.scroll.floating = true;
            sp.scroll.floating_width = 4.0;
            sp.scroll.content_margin = egui::Margin::symmetric(0, 0);
            sp.interact_size.y = 24.0;
        }
        _ => {
            sp.item_spacing = egui::vec2(8.0, 4.0);
        }
    }
    sp
}

fn visuals(theme: Theme, accent: Accent) -> egui::Visuals {
    match theme {
        Theme::Light => egui::Visuals::light(),
        Theme::Dark => egui::Visuals::dark(),
        Theme::Hud => hud(accent),
    }
}

/// Tema HUD: fondo azul-noche, bordes de acento al pasar el ratón,
/// esquinas de 4 px y glow tenue en ventanas.
fn hud(accent: Accent) -> egui::Visuals {
    const BG: Color32 = Color32::from_rgb(11, 15, 20);
    const PANEL: Color32 = Color32::from_rgb(16, 22, 30);
    const ZEBRA: Color32 = Color32::from_rgb(13, 18, 25);
    const LINE: Color32 = Color32::from_rgb(30, 42, 54);
    const TEXT: Color32 = Color32::from_rgb(200, 212, 224);
    const DIM: Color32 = Color32::from_rgb(107, 124, 140);

    let acc = accent.color();
    let acc_dim = accent.dim();
    let radius = CornerRadius::same(4);

    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(8, 11, 16);
    v.faint_bg_color = ZEBRA;
    v.override_text_color = Some(TEXT);
    v.weak_text_color = Some(DIM);
    v.hyperlink_color = acc;
    v.warn_fg_color = Color32::from_rgb(253, 230, 138);
    v.error_fg_color = Color32::from_rgb(248, 113, 113);
    v.striped = true;
    v.slider_trailing_fill = true;

    v.selection.bg_fill = acc.gamma_multiply(0.30);
    v.selection.stroke = Stroke::new(1.0, acc);

    v.window_corner_radius = radius;
    v.menu_corner_radius = radius;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 16,
        spread: 0,
        color: acc.gamma_multiply(0.18),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 2],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(160),
    };

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, DIM);
    w.noninteractive.corner_radius = radius;

    w.inactive.bg_fill = ZEBRA;
    w.inactive.weak_bg_fill = ZEBRA;
    w.inactive.bg_stroke = Stroke::new(1.0, LINE);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = radius;

    w.hovered.bg_fill = Color32::from_rgb(18, 26, 36);
    w.hovered.weak_bg_fill = Color32::from_rgb(18, 26, 36);
    w.hovered.bg_stroke = Stroke::new(1.0, acc_dim);
    w.hovered.fg_stroke = Stroke::new(1.0, Color32::from_rgb(232, 244, 250));
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 1.0;

    w.active.bg_fill = Color32::from_rgb(22, 32, 44);
    w.active.weak_bg_fill = Color32::from_rgb(22, 32, 44);
    w.active.bg_stroke = Stroke::new(1.0, acc);
    w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.active.corner_radius = radius;

    w.open.bg_fill = Color32::from_rgb(22, 32, 44);
    w.open.weak_bg_fill = Color32::from_rgb(22, 32, 44);
    w.open.bg_stroke = Stroke::new(1.0, acc_dim);
    w.open.fg_stroke = Stroke::new(1.0, TEXT);
    w.open.corner_radius = radius;

    v
}

/// Colores del badge de estado según el tema activo.
///
/// En el HUD, "running" usa el acento elegido para que el conjunto sea
/// coherente; en claro/oscuro se mantienen los colores semánticos.
pub fn state_badge_colors(state: &str) -> (Color32, Color32) {
    let (theme, accent) = current();
    let hud = theme == Theme::Hud;
    match state {
        "running" if hud => (accent.dim().gamma_multiply(0.55), accent.color()),
        "running" => (
            Color32::from_rgb(27, 94, 32),
            Color32::from_rgb(200, 230, 201),
        ),
        "exited" | "stopped" | "dead" => (
            Color32::from_rgb(120, 60, 10),
            Color32::from_rgb(255, 224, 178),
        ),
        "paused" => (
            Color32::from_rgb(13, 71, 161),
            Color32::from_rgb(187, 222, 251),
        ),
        _ => (
            Color32::from_rgb(66, 66, 66),
            Color32::from_rgb(224, 224, 224),
        ),
    }
}

/// Tono semántico de una acción de limpieza.
///
/// `Safe` borra sólo lo que ya no se usa nunca (huérfanas, caché sin usar);
/// `Destructive` fuerza el borrado de cosas que aún pueden reutilizarse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionTone {
    Safe,
    Destructive,
}

/// Colores `(fondo, borde, texto)` para un botón de acción con tono semántico.
///
/// Verde para lo seguro y rojo para lo destructivo, adaptados al tema activo
/// para que el texto contraste en claro, oscuro y HUD.
pub fn action_button_colors(tone: ActionTone) -> (Color32, Color32, Color32) {
    let theme = current().0;
    match (theme, tone) {
        (Theme::Light, ActionTone::Safe) => (
            Color32::from_rgb(226, 244, 232),
            Color32::from_rgb(96, 160, 112),
            Color32::from_rgb(22, 90, 42),
        ),
        (Theme::Light, ActionTone::Destructive) => (
            Color32::from_rgb(253, 235, 233),
            Color32::from_rgb(214, 116, 110),
            Color32::from_rgb(145, 30, 24),
        ),
        (Theme::Hud, ActionTone::Safe) => (
            Color32::from_rgb(12, 34, 24),
            Color32::from_rgb(42, 112, 70),
            Color32::from_rgb(134, 239, 172),
        ),
        (Theme::Hud, ActionTone::Destructive) => (
            Color32::from_rgb(40, 16, 18),
            Color32::from_rgb(132, 44, 44),
            Color32::from_rgb(254, 202, 202),
        ),
        (_, ActionTone::Safe) => (
            Color32::from_rgb(20, 44, 30),
            Color32::from_rgb(52, 130, 80),
            Color32::from_rgb(170, 235, 190),
        ),
        (_, ActionTone::Destructive) => (
            Color32::from_rgb(56, 22, 22),
            Color32::from_rgb(160, 56, 56),
            Color32::from_rgb(255, 200, 195),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for t in [Theme::Light, Theme::Dark, Theme::Hud] {
            assert_eq!(Theme::from_id(t.id()), t, "tema {}", t.id());
        }
        for a in [Accent::Cyan, Accent::Amber, Accent::Green, Accent::Red] {
            assert_eq!(Accent::from_id(a.id()), a, "acento {}", a.id());
        }
    }

    #[test]
    fn unknown_ids_fall_back_to_defaults() {
        assert_eq!(Theme::from_id("nope"), Theme::Dark);
        assert_eq!(Accent::from_id("nope"), Accent::Cyan);
    }

    #[test]
    fn hud_uses_accent_borders_and_sharp_corners() {
        let v = visuals(Theme::Hud, Accent::Amber);
        assert_eq!(v.panel_fill, Color32::from_rgb(11, 15, 20));
        assert_eq!(v.widgets.hovered.bg_stroke.color, Accent::Amber.dim());
        assert_eq!(v.widgets.hovered.corner_radius, CornerRadius::same(4));
        assert_eq!(v.widgets.active.bg_stroke.color, Accent::Amber.color());
        assert!(v.striped, "el pijama debe seguir activo en HUD");
        assert_ne!(
            v.window_shadow.color,
            Color32::TRANSPARENT,
            "el HUD debe tener glow de acento en ventanas"
        );
    }

    #[test]
    fn hud_is_not_plain_dark() {
        let hud = visuals(Theme::Hud, Accent::Cyan);
        let dark = visuals(Theme::Dark, Accent::Cyan);
        assert_ne!(hud.panel_fill, dark.panel_fill);
        assert_ne!(
            hud.widgets.hovered.bg_stroke,
            dark.widgets.hovered.bg_stroke
        );
    }

    #[test]
    fn each_accent_has_distinct_color() {
        let colors: Vec<Color32> = [Accent::Cyan, Accent::Amber, Accent::Green, Accent::Red]
            .iter()
            .map(|a| a.color())
            .collect();
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert_ne!(colors[i], colors[j], "dos acentos comparten color");
            }
        }
    }

    #[test]
    fn badge_running_follows_accent_only_in_hud() {
        set_current(Theme::Hud, Accent::Green);
        assert_eq!(state_badge_colors("running").1, Accent::Green.color());

        set_current(Theme::Dark, Accent::Green);
        assert_ne!(
            state_badge_colors("running").1,
            Accent::Green.color(),
            "en oscuro el verde de running es semántico, no el acento"
        );

        // Detenido no cambia con el acento.
        set_current(Theme::Hud, Accent::Red);
        assert_eq!(
            state_badge_colors("exited").1,
            state_badge_colors("exited").1
        );
        assert_ne!(state_badge_colors("exited").1, Accent::Red.color());

        set_current(Theme::Dark, Accent::Cyan);
    }

    #[test]
    fn action_tones_are_green_vs_red_and_theme_aware() {
        for theme in [Theme::Light, Theme::Dark, Theme::Hud] {
            set_current(theme, Accent::Cyan);
            let (fill_s, stroke_s, text_s) = action_button_colors(ActionTone::Safe);
            let (fill_d, stroke_d, text_d) = action_button_colors(ActionTone::Destructive);

            assert_ne!(fill_s, fill_d, "{theme:?}: mismo fondo");
            assert_ne!(text_s, text_d, "{theme:?}: mismo texto");
            // Verde dominante en el tono seguro; rojo dominante en el destructivo.
            let safe = text_s;
            let destr = text_d;
            assert!(
                safe.g() > safe.r() && safe.g() > safe.b(),
                "{theme:?}: el tono seguro no es verdoso: {safe:?}"
            );
            assert!(
                destr.r() > destr.g() && destr.r() > destr.b(),
                "{theme:?}: el tono destructivo no es rojizo: {destr:?}"
            );
            assert_ne!(stroke_s, fill_s, "{theme:?}: borde y fondo seguro iguales");
            assert_ne!(
                stroke_d, fill_d,
                "{theme:?}: borde y fondo destructivo iguales"
            );
        }
        // El tono seguro debe cambiar entre claro y oscuro (adaptado al tema).
        set_current(Theme::Light, Accent::Cyan);
        let light_safe = action_button_colors(ActionTone::Safe);
        set_current(Theme::Dark, Accent::Cyan);
        let dark_safe = action_button_colors(ActionTone::Safe);
        assert_ne!(light_safe, dark_safe, "el tono no se adapta al tema");
        set_current(Theme::Dark, Accent::Cyan);
    }
}
