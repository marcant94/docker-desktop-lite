use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use eframe::egui;

use crate::docker::{
    CacheRecord, Client, ContainerInfo, ContainerStats, ImageInfo, PruneReport, SpaceSummary,
    VolumeInfo,
};
use crate::i18n;
use crate::icons;
use crate::settings::{apply_font_settings, Settings};
use crate::theme::{self, Accent, Theme};

pub fn fmt_bytes(n: i64) -> String {
    if n < 0 {
        return "—".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 100.0 || i == 0 {
        format!("{:.0} {}", v, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}

/// Cursor de mano para widgets clicables.
///
/// `Visuals::interact_cursor` existe pero nadie lo lee, así que hay que avisar
/// al contexto a mano en cada widget interactivo.
trait HandCursor {
    fn hand(self, ui: &egui::Ui) -> Self;
}

impl HandCursor for egui::Response {
    fn hand(self, ui: &egui::Ui) -> Self {
        if self.hovered() && ui.is_enabled() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        self
    }
}

/// Badge de estado estilo Portainer/Podman: píldora de color según estado.
fn state_badge(ui: &mut egui::Ui, state: &str) {
    let (bg, fg) = theme::state_badge_colors(state);
    let (theme_now, _) = theme::current();
    if theme_now == Theme::Hud {
        hud_badge(ui, state, bg, fg);
        return;
    }
    let radius = 8;
    egui::Frame::new()
        .fill(bg)
        .corner_radius(egui::CornerRadius::same(radius))
        .stroke(egui::Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.set_min_size(egui::vec2(64.0, 18.0));
            ui.set_max_size(egui::vec2(64.0, 18.0));
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} {state}", icons::CIRCLE))
                        .size(11.0)
                        .color(fg),
                );
            });
        });
}

/// Badge HUD: rectángulo con la esquina inferior derecha cortada.
///
/// A 18 px de alto no admite chaflanes grandes; 5 px se lee bien y da el
/// aire "técnico" del HUD sin comer el texto.
fn hud_badge(ui: &mut egui::Ui, state: &str, bg: egui::Color32, fg: egui::Color32) {
    let text = format!("{} {state}", icons::CIRCLE);
    let font = egui::FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(text, font, fg);

    let pad = 8.0;
    let size = egui::vec2((galley.size().x + pad * 2.0).max(64.0), 18.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());

    let notch = 5.0;
    let pts = vec![
        rect.left_top(),
        rect.right_top(),
        egui::pos2(rect.right(), rect.bottom() - notch),
        egui::pos2(rect.right() - notch, rect.bottom()),
        rect.left_bottom(),
        rect.left_top(),
    ];
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(pts, bg, egui::Stroke::NONE));
    painter.add(egui::Shape::closed_line(
        vec![
            rect.left_top(),
            rect.right_top(),
            egui::pos2(rect.right(), rect.bottom() - notch),
            egui::pos2(rect.right() - notch, rect.bottom()),
            rect.left_bottom(),
        ],
        egui::Stroke::new(1.0, fg.gamma_multiply(0.55)),
    ));
    let pos = rect.center() - galley.size() * 0.5;
    painter.galley(pos, galley, fg);
}

/// Rejilla de fondo del tema HUD.
///
/// Se pinta con líneas directas (~76 segmentos a opacidad 4,5 %) en vez de
/// cachearla en textura: a pantalla completa son ~0,1 ms y evitamos ~3 MB de
/// VRAM más la lógica de invalidar la textura al redimensionar.
fn hud_grid(ui: &egui::Ui) {
    let (th, accent) = theme::current();
    if th != Theme::Hud {
        return;
    }
    let rect = ui.max_rect();
    let painter = ui.painter();
    let step = GRID_STEP;
    let stroke = egui::Stroke::new(1.0, accent.color().gamma_multiply(0.045));
    for x in grid_positions(rect.left(), rect.right(), step) {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            stroke,
        );
    }
    for y in grid_positions(rect.top(), rect.bottom(), step) {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            stroke,
        );
    }
}

/// Paso de la rejilla HUD, en puntos.
const GRID_STEP: f32 = 24.0;

/// Posiciones de las líneas de rejilla entre `min` y `max`.
///
/// Se alinean a múltiplos del paso (no a `min`), para que la rejilla no
/// "baile" al mover o redimensionar la ventana.
fn grid_positions(min: f32, max: f32, step: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut v = (min / step).floor() * step;
    while v <= max {
        if v >= min {
            out.push(v);
        }
        v += step;
    }
    out
}

/// Marco HUD de la tabla: corchetes en las esquinas y línea superior con glow.
///
/// epaint no tiene blur para formas, así que el glow se simula con tres trazos
/// superpuestos (ancho decreciente, alfa creciente). En fondo oscuro engaña
/// bien al ojo y cuesta tres segmentos.
fn hud_table_frame(ui: &egui::Ui, rect: egui::Rect) {
    let (th, accent) = theme::current();
    if th != Theme::Hud {
        return;
    }
    let acc = accent.color();
    let painter = ui.painter();
    let r = rect.expand(3.0);

    let y = r.top();
    let line = |w: f32, a: f32| {
        painter.line_segment(
            [egui::pos2(r.left(), y), egui::pos2(r.right(), y)],
            egui::Stroke::new(w, acc.gamma_multiply(a)),
        );
    };
    line(3.0, 0.10);
    line(1.5, 0.30);
    line(1.0, 0.90);

    let len = 16.0;
    for (corner, dx, dy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment(
            [corner, egui::pos2(corner.x + dx * len, corner.y)],
            egui::Stroke::new(2.0, acc),
        );
        painter.line_segment(
            [corner, egui::pos2(corner.x, corner.y + dy * len)],
            egui::Stroke::new(2.0, acc),
        );
    }
}

/// Barra proporcional 0-100 % del HUD, con etiqueta y porcentaje al lado.
///
/// Sustituye a las sparklines animadas: se redibuja solo cuando llegan stats
/// nuevas (cada ciclo de refresco), no a 60 fps.
fn mini_bar(ui: &mut egui::Ui, label: &str, pct: f64) {
    let (_, accent) = theme::current();
    let acc = accent.color();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.small(label);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(52.0, 6.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 0, egui::Color32::from_rgb(22, 30, 40));
        let frac = (pct.clamp(0.0, 100.0) / 100.0) as f32;
        if frac > 0.0 {
            let w = (rect.width() * frac).max(1.0);
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(w, rect.height())),
                0,
                acc,
            );
        }
        painter.rect_stroke(
            rect,
            0,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 52, 66)),
            egui::StrokeKind::Inside,
        );
        ui.small(format!("{pct:.0}%"));
    });
}

/// Título de sección. En HUD: mayúsculas con tracking y barra de acento.
fn section_title(ui: &mut egui::Ui, text: &str) {
    let (th, accent) = theme::current();
    if th != Theme::Hud {
        ui.heading(text);
        return;
    }
    let upper = text.to_uppercase();
    let font = egui::FontId::new(15.0, egui::FontFamily::Name(theme::FAMILY_DISPLAY.into()));
    let color = ui.visuals().strong_text_color();
    let galley = spaced_galley(ui, &upper, font, color);
    let bar = egui::vec2(44.0, 2.0);
    let size = egui::vec2(galley.size().x.max(bar.x), galley.size().y + 4.0 + bar.y);
    let (rect, _resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.galley(rect.min, galley, color);
    painter.rect_filled(
        egui::Rect::from_min_size(egui::pos2(rect.left(), rect.bottom() - bar.y), bar),
        0,
        accent.color(),
    );
    ui.add_space(2.0);
}

/// Texto con espaciado extra entre letras ("tracking").
///
/// egui no expone letter-spacing, así que se intercala un espacio fino
/// (U+2009) entre caracteres. Solo se usa en los títulos de sección: son
/// pocas cadenas cortas y no cuesta nada.
fn spaced_galley(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) -> std::sync::Arc<egui::Galley> {
    let spaced: String = text
        .chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\u{2009}");
    ui.painter().layout_no_wrap(spaced, font, color)
}

/// Botón cuadrado solo-icono con tooltip y cursor de mano.
///
/// Todos miden lo mismo (30×26) para que la columna de acciones quede
/// alineada aunque haya botones distintos por fila. El icono va a 13px
/// salvo que se pida otro tamaño (p. ej. pausar, que a 15px ensancha).
fn action_button(ui: &mut egui::Ui, icon: &str, tooltip: String) -> egui::Response {
    action_button_sized(ui, icon, tooltip, 13.0)
}

/// Botón de limpieza con tono semántico: verde si sólo borra lo que ya no se
/// usa (seguro, sin confirmación) y rojo si fuerza el borrado de algo que aún
/// puede usarse (destructivo, con confirmación).
fn tone_button(
    ui: &mut egui::Ui,
    enabled: bool,
    icon: &str,
    label: String,
    tooltip: String,
    tone: theme::ActionTone,
) -> egui::Response {
    let (fill, stroke, text) = theme::action_button_colors(tone);
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(format!("{icon} {label}")).color(text))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, stroke))
            .min_size(egui::vec2(0.0, 28.0)),
    )
    .on_hover_text(tooltip)
    .hand(ui)
}

fn action_button_sized(
    ui: &mut egui::Ui,
    icon: &str,
    tooltip: String,
    size: f32,
) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(icon).size(size)).min_size(egui::vec2(30.0, 26.0)))
        .on_hover_text(tooltip)
        .hand(ui)
}

enum Job {
    RefreshAll,
    ContainerAction { id: String, action: String },
    RemoveImage { id: String },
    PruneImages { all: bool },
    RemoveVolume { name: String },
    PruneVolumes,
    PruneCache { all: bool },
    FetchLogs { id: String },
    FetchStats { id: String },
}

enum JobResult {
    Space(Result<SpaceSummary, String>),
    Containers(Result<Vec<ContainerInfo>, String>),
    Images(Result<Vec<ImageInfo>, String>),
    Volumes(Result<Vec<VolumeInfo>, String>),
    Cache(Result<Vec<CacheRecord>, String>),
    Done(Result<String, String>),
    /// La operación que puso la interfaz en estado ocupado terminó (incluye
    /// las recargas posteriores), así que se pueden volver a habilitar botones.
    Finished,
    Logs {
        id: String,
        lines: Result<Vec<String>, String>,
    },
    Stats {
        id: String,
        stats: Result<ContainerStats, String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Space,
    Containers,
    Images,
    Volumes,
    Cache,
}

struct PruneDialog {
    kind: PruneKind,
    scope_all: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PruneKind {
    Images,
    Volumes,
    Cache,
}

/// Etiqueta del botón que originó la limpieza, para el indicador de progreso.
fn prune_label(kind: PruneKind, all: bool) -> String {
    let key = match (kind, all) {
        (PruneKind::Images, false) => "prune_dangling",
        (PruneKind::Images, true) => "prune_all_unused",
        (PruneKind::Volumes, _) => "clean_volumes",
        (PruneKind::Cache, false) => "prune_cache_unused",
        (PruneKind::Cache, true) => "prune_cache_all",
    };
    i18n::t(key)
}

pub struct App {
    #[allow(dead_code)]
    rt: tokio::runtime::Runtime,
    client: Option<Client>,
    error: Option<String>,
    view: View,
    show_stopped: bool,
    space: Option<SpaceSummary>,
    containers: Vec<ContainerInfo>,
    images: Vec<ImageInfo>,
    volumes: Vec<VolumeInfo>,
    cache: Vec<CacheRecord>,
    logs_id: String,
    logs_text: String,
    stats: std::collections::HashMap<String, ContainerStats>,
    detail_id: Option<String>,
    tx: Sender<JobResult>,
    rx: Receiver<JobResult>,
    job_tx: Sender<Job>,
    prune_dialog: Option<PruneDialog>,
    notice: Option<String>,
    /// Etiqueta de la limpieza en curso; `None` cuando la UI está libre.
    busy: Option<String>,
    theme: Theme,
    accent: Accent,
    settings_open: bool,
    font_size: f32,
    refresh_secs: u64,
    last_refresh: std::time::Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        i18n::init();
        let settings = Settings::load();
        i18n::set(&settings.language);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        let client = rt.block_on(async { Client::new() });
        let (client, error) = match client {
            Ok(c) => {
                let ok = rt.block_on(c.ping()).is_ok();
                if ok {
                    (Some(c), None)
                } else {
                    (None, Some(i18n::t("docker_down")))
                }
            }
            Err(e) => (None, Some(format!("{}: {e}", i18n::t("docker_down")))),
        };
        let (tx, rx) = mpsc::channel();
        let (job_tx, job_rx) = mpsc::channel::<Job>();
        let theme = Theme::from_id(&settings.theme);
        let accent = Accent::from_id(&settings.accent);
        theme::apply(&cc.egui_ctx, theme, accent);
        apply_font_settings(&cc.egui_ctx, &settings, theme);
        let app = Self {
            rt,
            client,
            error,
            view: View::Space,
            show_stopped: true,
            space: None,
            containers: vec![],
            images: vec![],
            volumes: vec![],
            cache: vec![],
            logs_id: String::new(),
            logs_text: String::new(),
            stats: std::collections::HashMap::new(),
            detail_id: None,
            tx,
            rx,
            job_tx,
            prune_dialog: None,
            notice: None,
            busy: None,
            theme,
            accent,
            settings_open: false,
            font_size: settings.font_size,
            refresh_secs: settings.refresh_secs,
            last_refresh: std::time::Instant::now(),
        };
        app.spawn_worker(job_rx);
        app.request_refresh();
        app
    }

    fn spawn_worker(&self, job_rx: mpsc::Receiver<Job>) {
        // Worker runs on a std thread, driving async ops via block_on.
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("worker runtime");
            let client = Client::new().ok();
            let client = match client {
                Some(c) => c,
                None => {
                    let _ = tx.send(JobResult::Finished);
                    return;
                }
            };
            while let Ok(job) = job_rx.recv() {
                match job {
                    Job::RefreshAll => {
                        let r = rt.block_on(client.space());
                        let _ = tx.send(JobResult::Space(r.map_err(|e| e.to_string())));
                        let r = rt.block_on(client.list_containers(true));
                        let _ = tx.send(JobResult::Containers(r.map_err(|e| e.to_string())));
                        let r = rt.block_on(client.list_images());
                        let _ = tx.send(JobResult::Images(r.map_err(|e| e.to_string())));
                        let r = rt.block_on(client.list_volumes());
                        let _ = tx.send(JobResult::Volumes(r.map_err(|e| e.to_string())));
                        let r = rt.block_on(client.list_build_cache());
                        let _ = tx.send(JobResult::Cache(r.map_err(|e| e.to_string())));
                    }
                    Job::ContainerAction { id, action } => {
                        let r = rt.block_on(client.container_action(&id, &action));
                        let _ = tx.send(JobResult::Done(
                            r.map(|_| String::new()).map_err(|e| e.to_string()),
                        ));
                        let r = rt.block_on(client.list_containers(true));
                        let _ = tx.send(JobResult::Containers(r.map_err(|e| e.to_string())));
                    }
                    Job::RemoveImage { id } => {
                        let r = rt.block_on(client.remove_image(&id));
                        let _ = tx.send(JobResult::Done(
                            r.map(|_| String::new()).map_err(|e| e.to_string()),
                        ));
                        let r = rt.block_on(client.list_images());
                        let _ = tx.send(JobResult::Images(r.map_err(|e| e.to_string())));
                    }
                    Job::PruneImages { all } => {
                        let msg: Result<String, String> = rt
                            .block_on(client.prune_images(all))
                            .map(|rep: PruneReport| {
                                format!(
                                    "{} {} ({}: {})",
                                    i18n::t("done"),
                                    fmt_bytes(rep.reclaimed),
                                    rep.deleted.len(),
                                    rep.deleted
                                        .iter()
                                        .take(3)
                                        .cloned()
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            })
                            .map_err(|e| e.to_string());
                        let r = rt.block_on(client.list_images());
                        let _ = tx.send(JobResult::Images(r.map_err(|e| e.to_string())));
                        let r = rt.block_on(client.space());
                        let _ = tx.send(JobResult::Space(r.map_err(|e| e.to_string())));
                        let _ = tx.send(JobResult::Done(msg));
                        let _ = tx.send(JobResult::Finished);
                    }
                    Job::RemoveVolume { name } => {
                        let r = rt.block_on(client.remove_volume(&name));
                        let _ = tx.send(JobResult::Done(
                            r.map(|_| String::new()).map_err(|e| e.to_string()),
                        ));
                        let r = rt.block_on(client.list_volumes());
                        let _ = tx.send(JobResult::Volumes(r.map_err(|e| e.to_string())));
                    }
                    Job::PruneVolumes => {
                        let msg: Result<String, String> = rt
                            .block_on(client.prune_volumes())
                            .map(|rep: PruneReport| {
                                format!(
                                    "{} {} ({}: {})",
                                    i18n::t("done"),
                                    fmt_bytes(rep.reclaimed),
                                    rep.deleted.len(),
                                    rep.deleted
                                        .iter()
                                        .take(3)
                                        .cloned()
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            })
                            .map_err(|e| e.to_string());
                        let r = rt.block_on(client.list_volumes());
                        let _ = tx.send(JobResult::Volumes(r.map_err(|e| e.to_string())));
                        let r = rt.block_on(client.space());
                        let _ = tx.send(JobResult::Space(r.map_err(|e| e.to_string())));
                        let _ = tx.send(JobResult::Done(msg));
                        let _ = tx.send(JobResult::Finished);
                    }
                    Job::PruneCache { all } => {
                        let msg: Result<String, String> = rt
                            .block_on(client.prune_build_cache(all))
                            .map(|rep: PruneReport| {
                                format!(
                                    "{} {} ({}: {})",
                                    i18n::t("done"),
                                    fmt_bytes(rep.reclaimed),
                                    rep.deleted.len(),
                                    rep.deleted
                                        .iter()
                                        .take(3)
                                        .cloned()
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            })
                            .map_err(|e| e.to_string());
                        let r = rt.block_on(client.list_build_cache());
                        let _ = tx.send(JobResult::Cache(r.map_err(|e| e.to_string())));
                        let r = rt.block_on(client.space());
                        let _ = tx.send(JobResult::Space(r.map_err(|e| e.to_string())));
                        let _ = tx.send(JobResult::Done(msg));
                        let _ = tx.send(JobResult::Finished);
                    }
                    Job::FetchLogs { id } => {
                        let r = rt.block_on(client.fetch_logs(&id, "200"));
                        let _ = tx.send(JobResult::Logs {
                            id,
                            lines: r.map_err(|e| e.to_string()),
                        });
                    }
                    Job::FetchStats { id } => {
                        let r = rt.block_on(client.fetch_stats(&id));
                        let _ = tx.send(JobResult::Stats {
                            id,
                            stats: r.map_err(|e| e.to_string()),
                        });
                    }
                }
            }
        });
    }

    fn request_refresh(&self) {
        let _ = self.job_tx.send(Job::RefreshAll);
    }

    fn poll(&mut self) {
        while let Ok(res) = self.rx.try_recv() {
            match res {
                JobResult::Space(r) => match r {
                    Ok(s) => self.space = Some(s),
                    Err(e) => self.error = Some(e),
                },
                JobResult::Containers(r) => match r {
                    Ok(v) => self.containers = v,
                    Err(e) => self.error = Some(e),
                },
                JobResult::Images(r) => match r {
                    Ok(v) => self.images = v,
                    Err(e) => self.error = Some(e),
                },
                JobResult::Volumes(r) => match r {
                    Ok(v) => self.volumes = v,
                    Err(e) => self.error = Some(e),
                },
                JobResult::Cache(r) => match r {
                    Ok(v) => self.cache = v,
                    Err(e) => self.error = Some(e),
                },
                JobResult::Done(r) => match r {
                    Ok(msg) => {
                        if !msg.is_empty() {
                            self.notice = Some(msg);
                        }
                    }
                    Err(e) => self.error = Some(e),
                },
                JobResult::Finished => self.busy = None,
                JobResult::Logs { id, lines } => {
                    if id == self.logs_id {
                        match lines {
                            Ok(v) => self.logs_text = v.join("\n"),
                            Err(e) => self.logs_text = e,
                        }
                    }
                }
                JobResult::Stats { id, stats } => match stats {
                    Ok(s) => {
                        self.stats.insert(id, s);
                    }
                    Err(e) => self.error = Some(e),
                },
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll();

        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(i18n::t("app_title"));
                ui.separator();
                for (v, key) in [
                    (View::Space, "nav_space"),
                    (View::Containers, "nav_containers"),
                    (View::Images, "nav_images"),
                    (View::Volumes, "nav_volumes"),
                    (View::Cache, "nav_cache"),
                ] {
                    if ui
                        .selectable_label(self.view == v, i18n::t(key))
                        .hand(ui)
                        .clicked()
                    {
                        self.view = v;
                        self.notice = None;
                        // Refrescar al cambiar de pestaña.
                        self.last_refresh = std::time::Instant::now();
                        self.request_refresh();
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // El engranaje actúa como conmutador: se marca mientras
                    // el panel está abierto, igual que las pestañas activas.
                    if ui
                        .selectable_label(self.settings_open, icons::GEAR)
                        .on_hover_text(i18n::t("settings_title"))
                        .hand(ui)
                        .clicked()
                    {
                        self.settings_open = !self.settings_open;
                    }
                    let mut th = self.theme;
                    let th_label = match th {
                        Theme::Light => format!("{} {}", icons::SUN, i18n::t("theme_light")),
                        Theme::Dark => format!("{} {}", icons::MOON, i18n::t("theme_dark")),
                        Theme::Hud => format!("{} {}", icons::SPARKLE, i18n::t("theme_hud")),
                    };
                    let combo = egui::ComboBox::from_id_salt("theme")
                        .selected_text(th_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut th,
                                Theme::Light,
                                format!("{} {}", icons::SUN, i18n::t("theme_light")),
                            )
                            .hand(ui);
                            ui.selectable_value(
                                &mut th,
                                Theme::Dark,
                                format!("{} {}", icons::MOON, i18n::t("theme_dark")),
                            )
                            .hand(ui);
                            ui.selectable_value(
                                &mut th,
                                Theme::Hud,
                                format!("{} {}", icons::SPARKLE, i18n::t("theme_hud")),
                            )
                            .hand(ui);
                        });
                    combo.response.hand(ui);
                    if th != self.theme {
                        self.theme = th;
                        theme::apply(&ctx, self.theme, self.accent);
                        self.save_settings();
                        // El tema HUD cambia las familias tipográficas.
                        apply_font_settings(&ctx, &self.current_settings(), self.theme);
                    }
                    let mut lang = i18n::get().to_string();
                    let lang_name = if lang == "es" { "Español" } else { "English" };
                    let combo = egui::ComboBox::from_id_salt("lang")
                        .selected_text(lang_name)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut lang, "es".to_string(), "Español")
                                .hand(ui);
                            ui.selectable_value(&mut lang, "en".to_string(), "English")
                                .hand(ui);
                        });
                    combo.response.hand(ui);
                    if lang.as_str() != i18n::get() {
                        i18n::set(&lang);
                        self.save_settings();
                    }
                });
            });
        });

        if let Some(label) = self.busy.clone() {
            egui::Panel::bottom("busy").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("{}…", label));
                });
            });
        }
        if let Some(err) = self.error.clone() {
            egui::Panel::bottom("err").show(ui, |ui| {
                ui.colored_label(egui::Color32::RED, err);
            });
        }
        if let Some(note) = self.notice.clone() {
            egui::Panel::bottom("notice").show(ui, |ui| {
                ui.label(note);
            });
        }

        // Paneles laterales fijos (se declaran antes del central para
        // reservar sitio): configuración a la izquierda, detalle a la derecha.
        self.show_settings_panel(ui);
        self.show_detail_panel(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            // Rejilla HUD al fondo: se pinta antes que el contenido.
            hud_grid(ui);
            if self.client.is_none() {
                ui.label(i18n::t("docker_down"));
                return;
            }
            match self.view {
                View::Space => view_space(ui, &self.space),
                View::Containers => {
                    // Stats frescos en cada ciclo de refresco.
                    for c in &self.containers {
                        if c.state == "running" {
                            let _ = self.job_tx.send(Job::FetchStats { id: c.id.clone() });
                        }
                    }
                    view_containers(
                        ui,
                        ContainersView {
                            containers: &self.containers,
                            show_stopped: self.show_stopped,
                            show_stopped_mut: &mut self.show_stopped,
                            job_tx: &self.job_tx,
                            logs_id: &mut self.logs_id,
                            logs_text: &mut self.logs_text,
                            stats: &self.stats,
                            detail_id: &mut self.detail_id,
                        },
                    );
                }
                View::Images => view_images(
                    ui,
                    &self.images,
                    &self.job_tx,
                    &mut self.prune_dialog,
                    &mut self.busy,
                ),
                View::Volumes => {
                    view_volumes(
                        ui,
                        &self.volumes,
                        &self.job_tx,
                        &mut self.prune_dialog,
                        &mut self.busy,
                    );
                }
                View::Cache => view_cache(
                    ui,
                    &self.cache,
                    &self.job_tx,
                    &mut self.prune_dialog,
                    &mut self.busy,
                ),
            }
        });

        self.show_prune_dialog(&ctx);

        // Auto-refresco cada N segundos (configurable).
        if self.last_refresh.elapsed().as_secs() >= self.refresh_secs {
            self.last_refresh = std::time::Instant::now();
            self.request_refresh();
        }

        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl App {
    fn show_detail_panel(&mut self, ui: &mut egui::Ui) {
        let id = match &self.detail_id {
            Some(id) => id.clone(),
            None => return,
        };
        let c = match self.containers.iter().find(|c| c.id == id) {
            Some(c) => c.clone(),
            None => {
                self.detail_id = None;
                return;
            }
        };
        egui::Panel::right("detail-panel")
            .default_size(300.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(&c.names);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(icons::CLOSE).hand(ui).clicked() {
                            self.detail_id = None;
                        }
                    });
                });
                ui.monospace(&c.id);
                ui.separator();
                egui::Grid::new("detail-grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.strong(i18n::t("state"));
                        state_badge(ui, &c.state);
                        ui.end_row();
                        ui.strong(i18n::t("status"));
                        ui.label(localize_status(&c.status));
                        ui.end_row();
                        ui.strong(i18n::t("image"));
                        ui.monospace(&c.image);
                        ui.end_row();
                        ui.strong(i18n::t("created"));
                        ui.label(
                            chrono::DateTime::from_timestamp(c.created, 0)
                                .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                                .unwrap_or_default(),
                        );
                        ui.end_row();
                        ui.strong("Command");
                        ui.monospace(&c.command);
                        ui.end_row();
                        ui.strong(i18n::t("size"));
                        ui.label(fmt_bytes(c.size_rw));
                        ui.end_row();
                        if let Some(s) = self.stats.get(&c.id) {
                            ui.strong("CPU");
                            ui.label(format!("{:.1}%", s.cpu_pct));
                            ui.end_row();
                            ui.strong("MEM");
                            ui.label(format!(
                                "{} / {} ({:.1}%)",
                                fmt_bytes(s.mem_usage as i64),
                                fmt_bytes(s.mem_limit as i64),
                                s.mem_pct
                            ));
                            ui.end_row();
                            ui.strong("NET");
                            ui.label(format!(
                                "{} {} / {} {}",
                                icons::ARROW_DOWN,
                                fmt_bytes(s.net_rx as i64),
                                icons::ARROW_UP,
                                fmt_bytes(s.net_tx as i64)
                            ));
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
                ui.strong(i18n::t("ports"));
                if c.ports.is_empty() {
                    ui.label(i18n::t("no_data"));
                } else {
                    for p in &c.ports {
                        ui.horizontal(|ui| {
                            ui.monospace(p.label());
                            if let Some(url) = p.url() {
                                if ui.link(&url).hand(ui).clicked() {
                                    let _ = open::that(&url);
                                }
                            }
                        });
                    }
                }
            });
    }

    fn current_settings(&self) -> Settings {
        Settings {
            font_size: self.font_size,
            refresh_secs: self.refresh_secs,
            theme: self.theme.id().to_string(),
            accent: self.accent.id().to_string(),
            language: i18n::get().to_string(),
        }
    }

    fn save_settings(&self) {
        self.current_settings().save();
    }

    /// Panel de configuración, a la izquierda y fijo, con el mismo lenguaje
    /// que el panel de detalles (cabecera con ✕ y cuerpo desplazable).
    fn show_settings_panel(&mut self, ui: &mut egui::Ui) {
        if !self.settings_open {
            return;
        }
        let ctx = ui.ctx().clone();
        let mut close = false;
        let mut changed = false;

        egui::Panel::left("settings-panel")
            .default_size(280.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(i18n::t("settings_title"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(icons::CLOSE).hand(ui).clicked() {
                            close = true;
                        }
                    });
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("settings-body")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(format!(
                            "{}: {:.0}px",
                            i18n::t("settings_font_size"),
                            self.font_size
                        ));
                        if ui
                            .add(
                                egui::Slider::new(&mut self.font_size, 12.0..=22.0)
                                    .show_value(false),
                            )
                            .hand(ui)
                            .changed()
                        {
                            changed = true;
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.label(i18n::t("settings_accent"));
                        let mut ac = self.accent;
                        let ac_label = match ac {
                            Accent::Cyan => i18n::t("accent_cyan"),
                            Accent::Amber => i18n::t("accent_amber"),
                            Accent::Green => i18n::t("accent_green"),
                            Accent::Red => i18n::t("accent_red"),
                        };
                        egui::ComboBox::from_id_salt("accent")
                            .width(ui.available_width() - 8.0)
                            .selected_text(ac_label)
                            .show_ui(ui, |ui| {
                                for (a, key) in [
                                    (Accent::Cyan, "accent_cyan"),
                                    (Accent::Amber, "accent_amber"),
                                    (Accent::Green, "accent_green"),
                                    (Accent::Red, "accent_red"),
                                ] {
                                    ui.selectable_value(&mut ac, a, i18n::t(key)).hand(ui);
                                }
                            });
                        if ac != self.accent {
                            self.accent = ac;
                            theme::apply(&ctx, self.theme, self.accent);
                            changed = true;
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.label(i18n::t("settings_refresh"));
                        let mut secs = self.refresh_secs;
                        egui::ComboBox::from_id_salt("refresh-secs")
                            .width(ui.available_width() - 8.0)
                            .selected_text(format!("{secs} s"))
                            .show_ui(ui, |ui| {
                                for opt in [1u64, 3, 5, 10] {
                                    ui.selectable_value(&mut secs, opt, format!("{opt} s"))
                                        .hand(ui);
                                }
                            });
                        if secs != self.refresh_secs {
                            self.refresh_secs = secs;
                            changed = true;
                        }
                    });
            });

        if changed {
            let s = self.current_settings();
            s.save();
            crate::settings::apply_font_settings(&ctx, &s, self.theme);
        }
        if close {
            self.settings_open = false;
        }
    }

    fn show_prune_dialog(&mut self, ctx: &egui::Context) {
        let dlg = match &mut self.prune_dialog {
            Some(d) => d,
            None => return,
        };
        let (title, body) = match dlg.kind {
            PruneKind::Images => (i18n::t("prune_images_title"), i18n::t("prune_images_body")),
            PruneKind::Volumes => (
                i18n::t("prune_volumes_title"),
                i18n::t("prune_volumes_body"),
            ),
            PruneKind::Cache => (i18n::t("prune_cache_title"), i18n::t("prune_cache_body")),
        };
        let mut close = false;
        let mut run = false;
        let busy = self.busy.is_some();
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(body);
                ui.horizontal(|ui| {
                    if ui.button(i18n::t("cancel")).hand(ui).clicked() {
                        close = true;
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new(i18n::t("confirm")))
                        .hand(ui)
                        .clicked()
                    {
                        run = true;
                    }
                });
            });
        if run {
            let job_tx = self.job_tx.clone();
            self.busy = Some(prune_label(dlg.kind, dlg.scope_all));
            match dlg.kind {
                PruneKind::Images => {
                    let _ = job_tx.send(Job::PruneImages { all: dlg.scope_all });
                }
                PruneKind::Volumes => {
                    let _ = job_tx.send(Job::PruneVolumes);
                }
                PruneKind::Cache => {
                    let _ = job_tx.send(Job::PruneCache { all: dlg.scope_all });
                }
            }
            close = true;
        }
        if close {
            self.prune_dialog = None;
        }
    }
}

fn view_space(ui: &mut egui::Ui, space: &Option<SpaceSummary>) {
    section_title(ui, &i18n::t("space_title"));
    ui.label(i18n::t("space_subtitle"));
    ui.add_space(8.0);
    let s = match space {
        Some(s) => s.clone(),
        None => {
            ui.label(i18n::t("loading"));
            return;
        }
    };
    ui.horizontal_wrapped(|ui| {
        space_card(
            ui,
            &i18n::t("containers"),
            fmt_bytes(s.containers_total),
            format!(
                "{} · {} {}",
                s.containers_count,
                s.stopped_count,
                i18n::t("stopped")
            ),
        );
        space_card(
            ui,
            &i18n::t("images"),
            fmt_bytes(s.images_total),
            format!(
                "{} · {} {}",
                s.images_count,
                fmt_bytes(s.images_reclaim),
                i18n::t("reclaimed")
            ),
        );
        space_card(
            ui,
            &i18n::t("volumes"),
            fmt_bytes(s.volumes_total),
            format!("{}", s.volumes_count),
        );
        space_card(
            ui,
            &i18n::t("build_cache"),
            fmt_bytes(s.build_total),
            format!(
                "{} · {} {}",
                s.build_count,
                fmt_bytes(s.build_reclaim),
                i18n::t("reclaimed")
            ),
        );
    });
}

fn space_card(ui: &mut egui::Ui, title: &str, big: String, sub: String) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_size(egui::vec2(200.0, 90.0));
        ui.vertical(|ui| {
            ui.strong(title);
            ui.heading(big);
            ui.small(sub);
        });
    });
}

struct ContainersView<'a> {
    containers: &'a [ContainerInfo],
    show_stopped: bool,
    show_stopped_mut: &'a mut bool,
    job_tx: &'a Sender<Job>,
    logs_id: &'a mut String,
    logs_text: &'a mut String,
    stats: &'a std::collections::HashMap<String, ContainerStats>,
    detail_id: &'a mut Option<String>,
}

fn view_containers(ui: &mut egui::Ui, v: ContainersView<'_>) {
    let ContainersView {
        containers,
        show_stopped,
        show_stopped_mut,
        job_tx,
        logs_id,
        logs_text,
        stats,
        detail_id,
    } = v;
    ui.horizontal(|ui| {
        section_title(ui, &i18n::t("nav_containers"));
        ui.checkbox(show_stopped_mut, i18n::t("show_stopped"))
            .hand(ui);
    });
    // Altura de fila según el tamaño de letra: en HUD la celda de stats mete
    // 4 líneas y con fuentes grandes 72 px se quedaban cortas.
    let line_h = ui.text_style_height(&egui::TextStyle::Small);
    let row_h = 72.0_f32.max(line_h * 4.2 + 8.0);
    // Altura acotada al contenido: cabecera + N filas. Sin esto, las
    // líneas de redimensionado de columnas (p0=table_top, p1=bottom del
    // panel) atraviesan la zona de logs. Con scroll solo si hay +8 filas.
    let n_rows = containers
        .iter()
        .filter(|c| show_stopped || c.state == "running")
        .count();
    let table_h = (20.0 + n_rows as f32 * row_h + 8.0).min(20.0 + 8.0 * row_h);
    let table_out = egui::ScrollArea::vertical()
        .id_salt("containers-table")
        .max_height(table_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui_extras::TableBuilder::new(ui)
                .striped(true)
                .vscroll(false)
                .auto_shrink([false, true])
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(
                    egui_extras::Column::initial(240.0)
                        .clip(true)
                        .resizable(true),
                )
                .column(
                    egui_extras::Column::initial(200.0)
                        .clip(true)
                        .resizable(true),
                )
                .column(
                    egui_extras::Column::initial(170.0)
                        .clip(true)
                        .resizable(true),
                )
                .column(egui_extras::Column::auto())
                .column(egui_extras::Column::auto())
                .column(egui_extras::Column::remainder().clip(true))
                .header(20.0, |mut header| {
                    for h in [
                        &i18n::t("name"),
                        &i18n::t("stats"),
                        &i18n::t("dates"),
                        &i18n::t("state"),
                        &i18n::t("size"),
                        &i18n::t("actions"),
                    ] {
                        header.col(|ui| {
                            if theme::current().0 == Theme::Hud {
                                ui.label(
                                    egui::RichText::new(h.to_uppercase())
                                        .small()
                                        .color(ui.visuals().weak_text_color()),
                                );
                            } else {
                                ui.strong(h);
                            }
                        });
                    }
                })
                .body(|mut body| {
                    let mut first = true;
                    for c in containers
                        .iter()
                        .filter(|c| show_stopped || c.state == "running")
                    {
                        // Una sola fila por contenedor (72px): dos niveles dentro de
                        // cada celda. Así el pijama cubre todo y no hay filas sueltas.
                        // Línea fina gris entre filas, estilo Portainer.
                        body.row(row_h, |mut row| {
                            if !first {
                                row.set_overline(true);
                            }
                            first = false;
                            // Nombre (grande, negrita) + imagen (tenue, truncada).
                            row.col(|ui| {
                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&c.names).strong().size(15.0),
                                        )
                                        .truncate(),
                                    );
                                    ui.small({
                                        let img = c.image.clone();
                                        if img.is_empty() {
                                            "—".to_string()
                                        } else {
                                            img
                                        }
                                    });
                                });
                            });
                            // Stats: en HUD barras CPU/MEM, en claro/oscuro texto.
                            row.col(|ui| {
                                let hud = theme::current().0 == Theme::Hud;
                                ui.vertical(|ui| {
                                    // HUD mete 4 líneas en la fila de 72 px.
                                    if hud {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                    }
                                    match stats.get(&c.id) {
                                        Some(s) if c.state == "running" => {
                                            if hud {
                                                mini_bar(ui, "CPU", s.cpu_pct);
                                                mini_bar(ui, "MEM", s.mem_pct);
                                                ui.small(format!(
                                                    "{} {}{} {}{}",
                                                    fmt_bytes(s.mem_usage as i64),
                                                    icons::ARROW_DOWN,
                                                    fmt_bytes(s.net_rx as i64),
                                                    icons::ARROW_UP,
                                                    fmt_bytes(s.net_tx as i64),
                                                ));
                                            } else {
                                                ui.small(format!(
                                                    "CPU {:.0}% · MEM {} ({:.0}%)",
                                                    s.cpu_pct,
                                                    fmt_bytes(s.mem_usage as i64),
                                                    s.mem_pct
                                                ));
                                                ui.small(format!(
                                                    "NET {}{} {}{}",
                                                    icons::ARROW_DOWN,
                                                    fmt_bytes(s.net_rx as i64),
                                                    icons::ARROW_UP,
                                                    fmt_bytes(s.net_tx as i64),
                                                ));
                                            }
                                        }
                                        _ => {
                                            ui.small("—");
                                        }
                                    }
                                    ui.small({
                                        let pl = ports_line(&c.ports);
                                        if pl.is_empty() {
                                            "—".to_string()
                                        } else {
                                            pl
                                        }
                                    });
                                });
                            });
                            // Fechas: creado y estado con su tiempo.
                            row.col(|ui| {
                                ui.vertical(|ui| {
                                    ui.small(format!(
                                        "{} {}",
                                        i18n::t("created"),
                                        rel_time(c.created)
                                    ));
                                    ui.small(short_status(&c.status));
                                });
                            });
                            row.col(|ui| {
                                state_badge(ui, &c.state);
                            });
                            row.col(|ui| {
                                ui.label(fmt_bytes(c.size_rw));
                            });
                            row.col(|ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    // Botones fijos por posición: no se reubican al
                                    // cambiar de estado, solo cambian icono/accion.
                                    // 1) Arrancar/Parar (toggle según estado).
                                    let (icon1, tip1, act1) =
                                        if c.state == "running" || c.state == "paused" {
                                            (icons::STOP, i18n::t("stop"), "stop")
                                        } else {
                                            (icons::PLAY, i18n::t("start"), "start")
                                        };
                                    // 2) Pausar/Reanudar (toggle; deshabilitado si no aplica).
                                    let (icon2, tip2, act2) = if c.state == "paused" {
                                        (icons::PLAY, i18n::t("resume"), "resume")
                                    } else {
                                        (icons::PAUSE, i18n::t("pause"), "pause")
                                    };
                                    let pause_enabled = c.state == "running" || c.state == "paused";
                                    // 3) Reiniciar (running y paused, como en Portainer).
                                    // 4) Matar (running y paused).
                                    // 5) Eliminar (deshabilitado si running/paused: Docker
                                    //    no deja borrar en caliente sin force).
                                    // 6) Logs (siempre). 7) Detalles (siempre).
                                    let can_remove = c.state != "running" && c.state != "paused";
                                    let acts: Vec<(&str, String, &str, bool)> = vec![
                                        (icon1, tip1, act1, true),
                                        (icon2, tip2, act2, pause_enabled),
                                        (
                                            icons::RESTART,
                                            i18n::t("restart"),
                                            "restart",
                                            pause_enabled,
                                        ),
                                        (icons::POWER, i18n::t("kill"), "kill", pause_enabled),
                                        (icons::TRASH, i18n::t("remove"), "remove", can_remove),
                                        (icons::LOGS, i18n::t("logs"), "logs", true),
                                        (icons::INFO, i18n::t("details"), "details", true),
                                    ];
                                    for (icon, tip, action, enabled) in acts {
                                        let resp = ui.add_enabled(
                                            enabled,
                                            egui::Button::new(egui::RichText::new(icon).size(13.0))
                                                .min_size(egui::vec2(30.0, 26.0)),
                                        );
                                        let resp = resp.on_hover_text(tip).hand(ui);
                                        if enabled && resp.clicked() {
                                            match action {
                                                "logs" => {
                                                    *logs_id = c.id.clone();
                                                    *logs_text = i18n::t("loading");
                                                    let _ = job_tx
                                                        .send(Job::FetchLogs { id: c.id.clone() });
                                                }
                                                "details" => {
                                                    *detail_id = Some(c.id.clone());
                                                }
                                                _ => {
                                                    let _ = job_tx.send(Job::ContainerAction {
                                                        id: c.id.clone(),
                                                        action: action.to_string(),
                                                    });
                                                }
                                            }
                                        }
                                    }
                                });
                            });
                        });
                    }
                });
        });
    // Marco HUD alrededor de la tabla (solo tema HUD).
    hud_table_frame(ui, table_out.inner_rect);
    if containers.is_empty() {
        ui.label(i18n::t("no_data"));
    }
    ui.separator();
    // Cabecera con el contenedor elegido: que no se olvide cuál se pulsó.
    let logs_title = if logs_id.is_empty() {
        i18n::t("logs")
    } else {
        let name = containers
            .iter()
            .find(|c| c.id == *logs_id)
            .map(|c| {
                if c.names.is_empty() {
                    c.id.clone()
                } else {
                    format!("{} ({})", c.names, c.id)
                }
            })
            .unwrap_or_else(|| logs_id.clone());
        format!("{} — {name}", i18n::t("logs"))
    };
    ui.horizontal(|ui| {
        ui.heading(logs_title);
        if !logs_id.is_empty() && action_button(ui, icons::CLOSE, i18n::t("close")).clicked() {
            logs_id.clear();
            logs_text.clear();
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("container-logs")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            ui.monospace(logs_text.as_str());
        });
}

fn ports_line(ports: &[crate::docker::PortMapping]) -> String {
    if ports.is_empty() {
        return String::new();
    }
    ports
        .iter()
        .map(|p| p.label())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Tiempo relativo estilo `docker ps` ("hace 3 días", "hace 2 horas").
/// `ts` es Unix epoch en segundos; 0 = desconocido.
fn rel_time(ts: i64) -> String {
    if ts <= 0 {
        return "—".to_string();
    }
    let now = chrono::Utc::now().timestamp();
    let d = (now - ts).max(0);
    let (n, unit) = if d < 60 {
        (d, "s")
    } else if d < 3600 {
        (d / 60, "min")
    } else if d < 86400 {
        (d / 3600, "h")
    } else if d < 86400 * 30 {
        (d / 86400, "d")
    } else if d < 86400 * 365 {
        (d / (86400 * 30), "mes")
    } else {
        (d / (86400 * 365), "año")
    };
    if crate::i18n::get() == "es" {
        let u = match unit {
            "s" => "s",
            "min" => "min",
            "h" => "h",
            "d" => "d",
            "mes" => "meses",
            _ => "años",
        };
        let u = if n == 1 && (unit == "mes" || unit == "año") {
            &u[..u.len() - 2]
        } else {
            u
        };
        format!("hace {n} {u}")
    } else {
        let u = match unit {
            "s" => "s",
            "min" => "min",
            "h" => "h",
            "d" => "d",
            "mes" => "mo",
            _ => "y",
        };
        format!("{n}{u} ago")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    Running,
    Paused,
    Exited,
    Created,
    Restarting,
    Removing,
    Dead,
    Unknown,
}

/// Convierte el status de Docker ("Exited (137) 43 hours ago") en estado,
/// código de salida y duración en segundos.
fn parse_status(status: &str) -> (StatusKind, Option<i64>, Option<i64>) {
    let s = status.trim();
    if let Some(rest) = s.strip_prefix("Up ") {
        let paused = rest.ends_with("(Paused)");
        let rest = if paused {
            rest.trim_end_matches("(Paused)").trim()
        } else {
            rest
        };
        let kind = if paused {
            StatusKind::Paused
        } else {
            StatusKind::Running
        };
        return (kind, None, parse_docker_duration(rest));
    }
    for (prefix, kind) in [
        ("Exited ", StatusKind::Exited),
        ("Restarting ", StatusKind::Restarting),
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let (code, secs) = parse_code_and_duration(rest);
            return (kind, code, secs);
        }
    }
    let kind = match s {
        "Created" => StatusKind::Created,
        "Removing" => StatusKind::Removing,
        "Dead" => StatusKind::Dead,
        "Paused" => StatusKind::Paused,
        _ => StatusKind::Unknown,
    };
    (kind, None, None)
}

/// Separa "(137) 43 hours ago" en código de salida y duración.
fn parse_code_and_duration(s: &str) -> (Option<i64>, Option<i64>) {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix('(') {
        if let Some(end) = rest.find(')') {
            let code = rest[..end].trim().parse().ok();
            return (code, parse_docker_duration(&rest[end + 1..]));
        }
    }
    (None, parse_docker_duration(s))
}

/// "43 hours ago", "About an hour", "Less than a second" -> segundos.
fn parse_docker_duration(s: &str) -> Option<i64> {
    let s = s.trim();
    let s = s.strip_suffix(" ago").unwrap_or(s).trim();
    match s.to_ascii_lowercase().as_str() {
        "less than a second" => return Some(0),
        "about a minute" => return Some(60),
        "about an hour" => return Some(3600),
        _ => {}
    }
    let mut parts = s.split_whitespace();
    let n: i64 = parts.next()?.parse().ok()?;
    let unit = parts.next()?.trim_end_matches('s').to_ascii_lowercase();
    let mult = match unit.as_str() {
        "second" => 1,
        "minute" => 60,
        "hour" => 3600,
        "day" => 86400,
        "week" => 604800,
        "month" => 2_592_000,
        "year" => 31_536_000,
        _ => return None,
    };
    Some(n * mult)
}

fn status_label(kind: StatusKind) -> String {
    match kind {
        StatusKind::Running => i18n::t("status_running"),
        StatusKind::Paused => i18n::t("status_paused"),
        StatusKind::Exited => i18n::t("status_exited"),
        StatusKind::Created => i18n::t("status_created"),
        StatusKind::Restarting => i18n::t("status_restarting"),
        StatusKind::Removing => i18n::t("status_removing"),
        StatusKind::Dead => i18n::t("status_dead"),
        StatusKind::Unknown => "—".to_string(),
    }
}

fn rel_secs(secs: i64) -> String {
    if secs <= 0 {
        return i18n::t("less_than_second");
    }
    rel_time(chrono::Utc::now().timestamp() - secs)
}

/// Estado y tiempo en una sola línea, sin código de salida.
fn short_status(status: &str) -> String {
    let (kind, _code, secs) = parse_status(status);
    let label = if kind == StatusKind::Unknown && !status.trim().is_empty() {
        status.trim().to_string()
    } else {
        status_label(kind)
    };
    match secs {
        Some(secs) => format!("{label} · {}", rel_secs(secs)),
        None => label,
    }
}

/// Estado principal y detalle (código de salida y tiempo) en dos líneas.
fn status_lines(status: &str) -> (String, Option<String>) {
    let (kind, code, secs) = parse_status(status);
    let label = if kind == StatusKind::Unknown && !status.trim().is_empty() {
        status.trim().to_string()
    } else {
        status_label(kind)
    };
    let mut parts = Vec::new();
    if let Some(code) = code {
        parts.push(format!("{} {code}", i18n::t("exit_code")));
    }
    if let Some(secs) = secs {
        parts.push(rel_secs(secs));
    }
    let detail = (!parts.is_empty()).then(|| parts.join(" · "));
    (label, detail)
}

/// Versión de una sola línea para el panel de detalles.
fn localize_status(status: &str) -> String {
    let (state, detail) = status_lines(status);
    match detail {
        Some(detail) => format!("{state} · {detail}"),
        None => state,
    }
}

fn view_images(
    ui: &mut egui::Ui,
    images: &[ImageInfo],
    job_tx: &Sender<Job>,
    prune_dialog: &mut Option<PruneDialog>,
    busy: &mut Option<String>,
) {
    ui.horizontal(|ui| {
        section_title(ui, &i18n::t("nav_images"));
        // Huérfanas: seguro, sin confirmación.
        if tone_button(
            ui,
            busy.is_none(),
            icons::BROOM,
            i18n::t("prune_dangling"),
            i18n::t("scope_dangling"),
            theme::ActionTone::Safe,
        )
        .clicked()
        {
            *busy = Some(prune_label(PruneKind::Images, false));
            let _ = job_tx.send(Job::PruneImages { all: false });
        }
        // Todas las no usadas: destructivo, pide confirmación.
        if tone_button(
            ui,
            busy.is_none(),
            icons::BROOM,
            i18n::t("prune_all_unused"),
            i18n::t("scope_all_unused"),
            theme::ActionTone::Destructive,
        )
        .clicked()
        {
            *prune_dialog = Some(PruneDialog {
                kind: PruneKind::Images,
                scope_all: true,
            });
        }
    });
    egui_extras::TableBuilder::new(ui)
        .striped(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::initial(280.0).clip(true))
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::auto())
        .header(20.0, |mut header| {
            for h in [
                "ID",
                "Tags",
                &i18n::t("size"),
                &i18n::t("in_use"),
                &i18n::t("dangling"),
                &i18n::t("created"),
                &i18n::t("actions"),
            ] {
                header.col(|ui| {
                    if theme::current().0 == Theme::Hud {
                        ui.label(
                            egui::RichText::new(h.to_uppercase())
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                    } else {
                        ui.strong(h);
                    }
                });
            }
        })
        .body(|mut body| {
            for im in images {
                body.row(26.0, |mut row| {
                    row.col(|ui| {
                        ui.monospace(&im.id);
                    });
                    row.col(|ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(im.tags.join(", ")).monospace())
                                .truncate(),
                        );
                    });
                    row.col(|ui| {
                        ui.label(fmt_bytes(im.size));
                    });
                    row.col(|ui| {
                        if im.containers > 0 {
                            state_badge(ui, "running");
                            ui.small(format!("({})", im.containers));
                        } else {
                            state_badge(ui, "exited");
                        }
                    });
                    row.col(|ui| {
                        state_badge(ui, if im.dangling { "paused" } else { "created" });
                    });
                    row.col(|ui| {
                        ui.monospace(
                            chrono::DateTime::from_timestamp(im.created, 0)
                                .map(|d| d.format("%Y-%m-%d").to_string())
                                .unwrap_or_default(),
                        );
                    });
                    row.col(|ui| {
                        if action_button(ui, icons::TRASH, i18n::t("delete")).clicked() {
                            let _ = job_tx.send(Job::RemoveImage { id: im.id.clone() });
                        }
                    });
                });
            }
        });
    if images.is_empty() {
        ui.label(i18n::t("no_data"));
    }
}

fn view_volumes(
    ui: &mut egui::Ui,
    volumes: &[VolumeInfo],
    job_tx: &Sender<Job>,
    prune_dialog: &mut Option<PruneDialog>,
    busy: &mut Option<String>,
) {
    ui.horizontal(|ui| {
        section_title(ui, &i18n::t("nav_volumes"));
        // La poda de volúmenes sólo borra los no usados: acción segura.
        if tone_button(
            ui,
            busy.is_none(),
            icons::BROOM,
            i18n::t("clean_volumes"),
            i18n::t("prune_volumes_body"),
            theme::ActionTone::Safe,
        )
        .clicked()
        {
            *prune_dialog = Some(PruneDialog {
                kind: PruneKind::Volumes,
                scope_all: false,
            });
        }
    });
    egui_extras::TableBuilder::new(ui)
        .striped(true)
        .column(egui_extras::Column::remainder())
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::auto())
        .column(egui_extras::Column::auto())
        .header(20.0, |mut header| {
            for h in [
                &i18n::t("name"),
                "Driver",
                &i18n::t("size"),
                &i18n::t("in_use"),
                &i18n::t("actions"),
            ] {
                header.col(|ui| {
                    if theme::current().0 == Theme::Hud {
                        ui.label(
                            egui::RichText::new(h.to_uppercase())
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                    } else {
                        ui.strong(h);
                    }
                });
            }
        })
        .body(|mut body| {
            for v in volumes {
                body.row(26.0, |mut row| {
                    row.col(|ui| {
                        ui.monospace(&v.name);
                    });
                    row.col(|ui| {
                        ui.label(&v.driver);
                    });
                    row.col(|ui| {
                        ui.label(fmt_bytes(v.size));
                    });
                    row.col(|ui| {
                        state_badge(ui, if v.in_use { "running" } else { "exited" });
                    });
                    row.col(|ui| {
                        if !v.in_use && action_button(ui, icons::TRASH, i18n::t("delete")).clicked()
                        {
                            let _ = job_tx.send(Job::RemoveVolume {
                                name: v.name.clone(),
                            });
                        }
                    });
                });
            }
        });
    if volumes.is_empty() {
        ui.label(i18n::t("no_data"));
    }
}

/// La descripción de Docker es un comando completo ("mount / from exec /bin/sh -c …").
/// Mostramos solo la parte legible y dejamos el comando original en el tooltip.
fn cache_label(c: &CacheRecord) -> &str {
    let d = c.description.trim();
    if d.is_empty() {
        return &c.id;
    }
    let head = d.split(" from exec ").next().unwrap_or(d).trim();
    match head.char_indices().nth(72) {
        Some((i, _)) => &head[..i],
        None => head,
    }
}

fn view_cache(
    ui: &mut egui::Ui,
    cache: &[CacheRecord],
    job_tx: &Sender<Job>,
    prune_dialog: &mut Option<PruneDialog>,
    busy: &mut Option<String>,
) {
    ui.horizontal(|ui| {
        section_title(ui, &i18n::t("nav_cache"));
        ui.add_space(12.0);
        // Caché sin usar: seguro, sin confirmación.
        if tone_button(
            ui,
            busy.is_none(),
            icons::BROOM,
            i18n::t("prune_cache_unused"),
            i18n::t("scope_cache_unused"),
            theme::ActionTone::Safe,
        )
        .clicked()
        {
            *busy = Some(prune_label(PruneKind::Cache, false));
            let _ = job_tx.send(Job::PruneCache { all: false });
        }
        // Toda la caché: destructivo, pide confirmación.
        if tone_button(
            ui,
            busy.is_none(),
            icons::BROOM,
            i18n::t("prune_cache_all"),
            i18n::t("scope_cache_all"),
            theme::ActionTone::Destructive,
        )
        .clicked()
        {
            *prune_dialog = Some(PruneDialog {
                kind: PruneKind::Cache,
                scope_all: true,
            });
        }
    });
    let total: i64 = cache.iter().map(|c| c.size).sum();
    ui.small(format!(
        "{} {} · {}",
        cache.len(),
        i18n::t("cache_entries"),
        fmt_bytes(total)
    ));
    ui.add_space(4.0);
    egui_extras::TableBuilder::new(ui)
        .striped(true)
        .column(egui_extras::Column::auto().at_least(96.0))
        .column(egui_extras::Column::remainder().clip(true))
        .column(egui_extras::Column::auto().at_least(72.0))
        .column(egui_extras::Column::auto().at_least(64.0))
        .column(egui_extras::Column::auto().at_least(88.0))
        .header(20.0, |mut header| {
            for h in [
                "ID",
                &i18n::t("description"),
                &i18n::t("size"),
                &i18n::t("in_use"),
                &i18n::t("last_used"),
            ] {
                header.col(|ui| {
                    if theme::current().0 == Theme::Hud {
                        ui.label(
                            egui::RichText::new(h.to_uppercase())
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                    } else {
                        ui.strong(h);
                    }
                });
            }
        })
        .body(|mut body| {
            for c in cache {
                body.row(26.0, |mut row| {
                    row.col(|ui| {
                        ui.monospace(&c.id);
                    });
                    row.col(|ui| {
                        let resp = ui.add(egui::Label::new(cache_label(c)).truncate());
                        if !c.description.is_empty() {
                            resp.on_hover_text(&c.description);
                        }
                    });
                    row.col(|ui| {
                        ui.label(fmt_bytes(c.size));
                    });
                    row.col(|ui| {
                        let (text, color) = if c.in_use {
                            (i18n::t("yes"), theme::current().1.color())
                        } else {
                            (i18n::t("no"), ui.visuals().weak_text_color())
                        };
                        ui.label(egui::RichText::new(text).color(color));
                    });
                    row.col(|ui| {
                        ui.monospace(rel_time(c.last_used));
                    });
                });
            }
        });
    if cache.is_empty() {
        ui.label(i18n::t("no_data"));
    }
    let _ = job_tx;
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn cache_label_strips_docker_exec_command() {
        let c = CacheRecord {
            id: "abc123".into(),
            description: "cached mount /src/target from exec /bin/sh -c cargo build".into(),
            ..Default::default()
        };
        assert_eq!(cache_label(&c), "cached mount /src/target");
    }

    #[test]
    fn cache_label_falls_back_to_id_and_caps_long_text() {
        let mut c = CacheRecord {
            id: "abc123".into(),
            ..Default::default()
        };
        assert_eq!(cache_label(&c), "abc123");
        c.description = "x".repeat(100);
        assert_eq!(cache_label(&c).chars().count(), 72);
    }

    #[test]
    fn prune_labels_use_existing_translation_keys() {
        for (kind, all, key) in [
            (PruneKind::Images, false, "prune_dangling"),
            (PruneKind::Images, true, "prune_all_unused"),
            (PruneKind::Volumes, false, "clean_volumes"),
            (PruneKind::Cache, false, "prune_cache_unused"),
            (PruneKind::Cache, true, "prune_cache_all"),
        ] {
            assert_ne!(prune_label(kind, all), key, "clave sin traducir: {key}");
        }
    }
}

#[cfg(test)]
mod status_tests {
    use super::*;

    #[test]
    fn parses_common_docker_statuses() {
        assert_eq!(
            parse_status("Exited (137) 43 hours ago"),
            (StatusKind::Exited, Some(137), Some(43 * 3600))
        );
        assert_eq!(
            parse_status("Up 28 minutes (Paused)"),
            (StatusKind::Paused, None, Some(28 * 60))
        );
        assert_eq!(
            parse_status("Up About an hour"),
            (StatusKind::Running, None, Some(3600))
        );
        assert_eq!(
            parse_status("Restarting (1) 2 seconds ago"),
            (StatusKind::Restarting, Some(1), Some(2))
        );
        assert_eq!(
            parse_status("Exited (0) Less than a second ago"),
            (StatusKind::Exited, Some(0), Some(0))
        );
        assert_eq!(parse_status("Created"), (StatusKind::Created, None, None));
        assert_eq!(parse_status("algo raro"), (StatusKind::Unknown, None, None));
    }

    #[test]
    fn status_lines_explain_exit_code_and_time() {
        i18n::set("es");
        let (state, detail) = status_lines("Exited (137) 43 hours ago");
        assert_eq!(state, "Detenido");
        let detail = detail.expect("debe haber detalle");
        assert!(detail.starts_with("Código 137"), "detalle: {detail}");
        assert!(detail.contains("hace 1 d"), "detalle: {detail}");
    }

    #[test]
    fn short_status_omits_exit_code() {
        i18n::set("es");
        assert_eq!(
            short_status("Exited (137) 43 hours ago"),
            "Detenido · hace 1 d"
        );
    }
}

#[cfg(test)]
mod hud_grid_tests {
    use super::*;

    #[test]
    fn grid_lines_sit_on_multiples_of_the_step() {
        for pos in grid_positions(13.0, 1000.0, 24.0) {
            assert_eq!(pos % 24.0, 0.0, "línea fuera de la rejilla en {pos}");
        }
    }

    #[test]
    fn grid_does_not_dance_when_the_window_moves() {
        // Desplazar el origen 7 px no debe cambiar la fase de la rejilla.
        let a = grid_positions(0.0, 240.0, 24.0);
        let b = grid_positions(7.0, 247.0, 24.0);
        for p in &a {
            if *p >= 24.0 && *p <= 240.0 {
                assert!(b.contains(p), "la línea {p} desapareció al mover");
            }
        }
    }

    #[test]
    fn grid_is_bounded_and_covers_the_range() {
        let lines = grid_positions(0.0, 1200.0, 24.0);
        assert!(lines.len() >= 50 && lines.len() <= 52, "{}", lines.len());
        assert_eq!(lines.first(), Some(&0.0));
        assert!(lines.last().unwrap() <= &1200.0);
        assert!(lines.last().unwrap() > &(1200.0 - 24.0));
    }

    #[test]
    fn grid_with_zero_range_draws_nothing() {
        assert!(grid_positions(100.0, 100.0, 24.0).is_empty());
    }
}
