use std::sync::RwLock;

static LANG: RwLock<&'static str> = RwLock::new("en");

pub fn detect() -> &'static str {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(v) = std::env::var(key) {
            let v = v.to_lowercase();
            if v.starts_with("es") {
                return "es";
            }
            if v.starts_with("en") {
                return "en";
            }
        }
    }
    "en"
}

pub fn init() {
    let lang = detect();
    *LANG.write().unwrap() = lang;
}

/// Normaliza cualquier valor guardado a un idioma soportado.
fn normalize(lang: &str) -> &'static str {
    if lang == "es" {
        "es"
    } else {
        "en"
    }
}

pub fn set(lang: &str) {
    *LANG.write().unwrap() = normalize(lang);
}

pub fn get() -> &'static str {
    *LANG.read().unwrap()
}

pub fn t(key: &str) -> String {
    let lang = get();
    let s = match (lang, key) {
        ("es", "app_title") => "Docker Desktop Lite",
        (_, "app_title") => "Docker Desktop Lite",
        ("es", "nav_space") => "Espacio",
        (_, "nav_space") => "Space",
        ("es", "nav_containers") => "Contenedores",
        (_, "nav_containers") => "Containers",
        ("es", "nav_images") => "Imágenes",
        (_, "nav_images") => "Images",
        ("es", "nav_volumes") => "Volúmenes",
        (_, "nav_volumes") => "Volumes",
        ("es", "nav_cache") => "Caché",
        (_, "nav_cache") => "Build cache",
        ("es", "refresh") => "Actualizar",
        (_, "refresh") => "Refresh",
        ("es", "close") => "Cerrar",
        (_, "close") => "Close",
        ("es", "cancel") => "Cancelar",
        (_, "cancel") => "Cancel",
        ("es", "confirm") => "Confirmar",
        (_, "confirm") => "Confirm",
        ("es", "delete") => "Borrar",
        (_, "delete") => "Delete",
        ("es", "start") => "Iniciar",
        (_, "start") => "Start",
        ("es", "stop") => "Detener",
        (_, "stop") => "Stop",
        ("es", "restart") => "Reiniciar",
        (_, "restart") => "Restart",
        ("es", "remove") => "Eliminar",
        (_, "remove") => "Remove",
        ("es", "logs") => "Logs",
        (_, "logs") => "Logs",
        ("es", "loading") => "Cargando…",
        (_, "loading") => "Loading…",
        ("es", "no_data") => "Sin datos",
        (_, "no_data") => "No data",
        ("es", "reclaimed") => "recuperable",
        (_, "reclaimed") => "reclaimable",
        ("es", "show_stopped") => "Mostrar detenidos",
        (_, "show_stopped") => "Show stopped",
        ("es", "size") => "Tamaño",
        (_, "size") => "Size",
        ("es", "name") => "Nombre",
        (_, "name") => "Name",
        ("es", "state") => "Estado",
        (_, "state") => "State",
        ("es", "image") => "Imagen",
        (_, "image") => "Image",
        ("es", "status") => "Estado",
        (_, "status") => "Status",
        ("es", "actions") => "Acciones",
        (_, "actions") => "Actions",
        ("es", "in_use") => "En uso",
        (_, "in_use") => "In use",
        ("es", "yes") => "Sí",
        (_, "yes") => "Yes",
        ("es", "no") => "No",
        (_, "no") => "No",
        ("es", "space_title") => "Espacio en disco",
        (_, "space_title") => "Disk space",
        ("es", "space_subtitle") => "Lo que Docker ocupa y cuánto puedes recuperar",
        (_, "space_subtitle") => "What Docker uses and how much you can reclaim",
        ("es", "images") => "Imágenes",
        (_, "images") => "Images",
        ("es", "containers") => "Contenedores",
        (_, "containers") => "Containers",
        ("es", "volumes") => "Volúmenes",
        (_, "volumes") => "Volumes",
        ("es", "build_cache") => "Caché de builds",
        (_, "build_cache") => "Build cache",
        ("es", "clean_images") => "Limpiar imágenes sin usar",
        (_, "clean_images") => "Clean unused images",
        ("es", "clean_cache") => "Limpiar caché",
        (_, "clean_cache") => "Clean cache",
        ("es", "clean_volumes") => "Limpiar volúmenes",
        (_, "clean_volumes") => "Clean volumes",
        ("es", "prune_images_title") => "Limpiar imágenes",
        (_, "prune_images_title") => "Prune images",
        ("es", "prune_images_body") => {
            "Se borrarán TODAS las imágenes no usadas por ningún contenedor."
        }
        (_, "prune_images_body") => "ALL images not used by any container will be deleted.",
        ("es", "prune_dangling") => "Limpiar huérfanas",
        (_, "prune_dangling") => "Prune dangling",
        ("es", "prune_all_unused") => "Limpiar todas las no usadas",
        (_, "prune_all_unused") => "Prune all unused",
        ("es", "prune_cache_unused") => "Limpiar caché sin usar",
        (_, "prune_cache_unused") => "Prune unused cache",
        ("es", "prune_cache_all") => "Limpiar toda la caché",
        (_, "prune_cache_all") => "Prune all cache",
        ("es", "scope_dangling") => "Solo huérfanas (sin etiqueta)",
        (_, "scope_dangling") => "Only dangling (untagged)",
        ("es", "scope_all_unused") => "Todas las no usadas",
        (_, "scope_all_unused") => "All unused",
        ("es", "prune_volumes_title") => "Limpiar volúmenes",
        (_, "prune_volumes_title") => "Prune volumes",
        ("es", "prune_volumes_body") => {
            "Se borrarán los volúmenes no usados por ningún contenedor."
        }
        (_, "prune_volumes_body") => "Volumes not used by any container will be deleted.",
        ("es", "prune_cache_title") => "Limpiar caché de builds",
        (_, "prune_cache_title") => "Prune build cache",
        ("es", "prune_cache_body") => {
            "Se borrará TODA la caché de construcción, incluida la que aún puede reutilizarse."
        }
        (_, "prune_cache_body") => {
            "ALL build cache will be deleted, including cache that could still be reused."
        }
        ("es", "scope_cache_unused") => "Solo caché sin usar",
        (_, "scope_cache_unused") => "Only unused cache",
        ("es", "scope_cache_all") => "Toda la caché",
        (_, "scope_cache_all") => "All cache",
        ("es", "will_free") => "Se liberarán aprox.",
        (_, "will_free") => "About to free",
        ("es", "done") => "Limpieza completada. Espacio recuperado:",
        (_, "done") => "Cleanup done. Space reclaimed:",
        ("es", "docker_down") => "No se puede conectar con Docker. ¿Está el demonio en ejecución?",
        (_, "docker_down") => "Cannot connect to Docker. Is the daemon running?",
        ("es", "dangling") => "Huérfana",
        (_, "dangling") => "Untagged",
        ("es", "created") => "Creada",
        (_, "created") => "Created",
        ("es", "description") => "Descripción",
        (_, "description") => "Description",
        ("es", "last_used") => "Último uso",
        (_, "last_used") => "Last used",
        ("es", "cache_entries") => "entradas",
        (_, "cache_entries") => "entries",
        ("es", "settings_title") => "Configuración",
        (_, "settings_title") => "Settings",
        ("es", "settings_font_size") => "Tamaño de letra",
        (_, "settings_font_size") => "Font size",
        ("es", "pause") => "Pausar",
        (_, "pause") => "Pause",
        ("es", "resume") => "Reanudar",
        (_, "resume") => "Resume",
        ("es", "kill") => "Matar",
        (_, "kill") => "Kill",
        ("es", "details") => "Detalles",
        (_, "details") => "Details",
        ("es", "ports") => "Puertos publicados",
        (_, "ports") => "Published ports",
        ("es", "stats") => "Estadísticas",
        (_, "stats") => "Stats",
        ("es", "dates") => "Fechas",
        (_, "dates") => "Dates",
        ("es", "settings_refresh") => "Actualizar cada",
        (_, "settings_refresh") => "Refresh every",
        ("es", "theme_light") => "Claro",
        (_, "theme_light") => "Light",
        ("es", "theme_dark") => "Oscuro",
        (_, "theme_dark") => "Dark",
        ("es", "theme_hud") => "Sci-fi",
        (_, "theme_hud") => "Sci-fi",
        ("es", "settings_accent") => "Color de acento (tema Sci-fi)",
        (_, "settings_accent") => "Accent color (Sci-fi theme)",
        ("es", "accent_cyan") => "Cian",
        (_, "accent_cyan") => "Cyan",
        ("es", "accent_amber") => "Ámbar",
        (_, "accent_amber") => "Amber",
        ("es", "accent_green") => "Verde",
        (_, "accent_green") => "Green",
        ("es", "accent_red") => "Rojo",
        (_, "accent_red") => "Red",
        ("es", "stopped") => "detenidos",
        (_, "stopped") => "stopped",
        ("es", "status_running") => "En ejecución",
        (_, "status_running") => "Running",
        ("es", "status_paused") => "En pausa",
        (_, "status_paused") => "Paused",
        ("es", "status_exited") => "Detenido",
        (_, "status_exited") => "Exited",
        ("es", "status_created") => "Creado",
        (_, "status_created") => "Created",
        ("es", "status_restarting") => "Reiniciando",
        (_, "status_restarting") => "Restarting",
        ("es", "status_removing") => "Eliminando",
        (_, "status_removing") => "Removing",
        ("es", "status_dead") => "Muerto",
        (_, "status_dead") => "Dead",
        ("es", "exit_code") => "Código",
        (_, "exit_code") => "Exit",
        ("es", "exit_code_help") => "Código de salida del contenedor",
        (_, "exit_code_help") => "Container exit code",
        ("es", "less_than_second") => "menos de 1 s",
        (_, "less_than_second") => "less than 1s",
        _ => key,
    };
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_falls_back_to_english() {
        assert_eq!(normalize("es"), "es");
        assert_eq!(normalize("en"), "en");
        assert_eq!(normalize("fr"), "en");
        assert_eq!(normalize(""), "en");
    }
}
