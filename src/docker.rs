use std::collections::HashMap;

use bollard::query_parameters::{
    ListContainersOptionsBuilder, ListImagesOptionsBuilder, LogsOptionsBuilder,
    PruneBuildOptionsBuilder, PruneImagesOptionsBuilder, RemoveContainerOptionsBuilder,
    RemoveImageOptionsBuilder, RemoveVolumeOptionsBuilder, RestartContainerOptionsBuilder,
    StopContainerOptionsBuilder,
};
use bollard::Docker;
use futures_util::StreamExt;

#[derive(Debug, Clone, Default)]
pub struct SpaceSummary {
    pub images_total: i64,
    pub images_count: usize,
    pub images_reclaim: i64,
    pub containers_total: i64,
    pub containers_count: usize,
    pub stopped_count: usize,
    pub volumes_total: i64,
    pub volumes_count: usize,
    pub build_total: i64,
    pub build_count: usize,
    pub build_reclaim: i64,
    pub reclaimable: i64,
}

#[derive(Debug, Clone, Default)]
pub struct PortMapping {
    pub private: u16,
    pub public: Option<u16>,
    pub proto: String,
}

impl PortMapping {
    pub fn label(&self) -> String {
        match self.public {
            Some(pub_) => format!("{}:{}{}", pub_, self.private, proto_suffix(&self.proto)),
            None => format!("{}{}", self.private, proto_suffix(&self.proto)),
        }
    }

    pub fn url(&self) -> Option<String> {
        self.public.map(|p| format!("http://localhost:{p}"))
    }
}

fn proto_suffix(proto: &str) -> String {
    if proto.eq_ignore_ascii_case("udp") {
        "/udp".to_string()
    } else {
        String::new()
    }
}

/// El daemon puede devolver el mismo mapeo duplicado (una entrada por
/// interfaz/red). Se deduplica por (privado, público, proto).
fn dedup_ports(mut ports: Vec<PortMapping>) -> Vec<PortMapping> {
    ports.sort_by_key(|p| (p.private, p.public, p.proto.clone()));
    ports.dedup_by_key(|p| (p.private, p.public, p.proto.clone()));
    ports
}

#[derive(Debug, Clone, Default)]
pub struct ContainerInfo {
    pub id: String,
    pub names: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub size_rw: i64,
    pub created: i64,
    pub command: String,
    pub ports: Vec<PortMapping>,
}

#[derive(Debug, Clone, Default)]
pub struct ContainerStats {
    pub cpu_pct: f64,
    pub mem_usage: u64,
    pub mem_limit: u64,
    pub mem_pct: f64,
    pub net_rx: u64,
    pub net_tx: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ImageInfo {
    pub id: String,
    pub tags: Vec<String>,
    pub size: i64,
    pub containers: i64,
    pub dangling: bool,
    pub created: i64,
}

#[derive(Debug, Clone, Default)]
pub struct VolumeInfo {
    pub name: String,
    pub driver: String,
    pub size: i64,
    pub in_use: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CacheRecord {
    pub id: String,
    pub description: String,
    pub in_use: bool,
    pub size: i64,
    /// Unix epoch en segundos; 0 si Docker no lo informa.
    pub last_used: i64,
}

#[derive(Debug, Clone, Default)]
pub struct PruneReport {
    pub deleted: Vec<String>,
    pub reclaimed: i64,
}

fn parse_timestamp(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.timestamp())
}

pub struct Client {
    docker: Docker,
}

impl Client {
    pub fn new() -> Result<Self, bollard::errors::Error> {
        let docker = Docker::connect_with_socket_defaults()?;
        Ok(Self { docker })
    }

    pub async fn ping(&self) -> Result<(), bollard::errors::Error> {
        self.docker.ping().await.map(|_| ())
    }

    pub async fn space(&self) -> Result<SpaceSummary, bollard::errors::Error> {
        let du = self.docker.df(None).await?;
        let mut s = SpaceSummary::default();
        if let Some(img) = du.image_usage {
            s.images_total = img.total_size.unwrap_or(0);
            s.images_count = img.total_count.unwrap_or(0) as usize;
            s.images_reclaim = img.reclaimable.unwrap_or(0);
        }
        if let Some(ct) = du.container_usage {
            s.containers_total = ct.total_size.unwrap_or(0);
            s.containers_count = ct.total_count.unwrap_or(0) as usize;
            let active = ct.active_count.unwrap_or(0) as usize;
            s.stopped_count = s.containers_count.saturating_sub(active);
        }
        if let Some(v) = du.volume_usage {
            s.volumes_total = v.total_size.unwrap_or(0);
            s.volumes_count = v.total_count.unwrap_or(0) as usize;
        }
        if let Some(b) = du.build_cache_usage {
            s.build_total = b.total_size.unwrap_or(0);
            s.build_count = b.total_count.unwrap_or(0) as usize;
            s.build_reclaim = b.reclaimable.unwrap_or(0);
        }
        s.reclaimable = s.images_reclaim + s.build_reclaim;
        Ok(s)
    }

    pub async fn list_containers(
        &self,
        all: bool,
    ) -> Result<Vec<ContainerInfo>, bollard::errors::Error> {
        let opts = ListContainersOptionsBuilder::default()
            .all(all)
            .size(true)
            .build();
        let list = self.docker.list_containers(Some(opts)).await?;
        Ok(list
            .into_iter()
            .map(|c| {
                let name = c
                    .names
                    .as_deref()
                    .unwrap_or_default()
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .trim_start_matches('/')
                    .to_string();
                ContainerInfo {
                    id: c.id.unwrap_or_default().chars().take(12).collect(),
                    names: name,
                    image: c.image.unwrap_or_default(),
                    state: c
                        .state
                        .map(|s| format!("{s:?}").to_lowercase())
                        .unwrap_or_default(),
                    status: c.status.unwrap_or_default(),
                    size_rw: c.size_rw.unwrap_or(0),
                    created: c.created.unwrap_or(0),
                    command: c.command.unwrap_or_default(),
                    ports: dedup_ports(
                        c.ports
                            .unwrap_or_default()
                            .into_iter()
                            .map(|p| PortMapping {
                                private: p.private_port,
                                public: p.public_port,
                                proto: p
                                    .typ
                                    .map(|t| format!("{t:?}").to_lowercase())
                                    .unwrap_or_default(),
                            })
                            .collect(),
                    ),
                }
            })
            .collect())
    }

    pub async fn container_action(
        &self,
        id: &str,
        action: &str,
    ) -> Result<(), bollard::errors::Error> {
        match action {
            "start" => self.docker.start_container(id, None).await,
            "stop" => {
                let opts = StopContainerOptionsBuilder::default().t(10i32).build();
                self.docker.stop_container(id, Some(opts)).await
            }
            "restart" => {
                let opts = RestartContainerOptionsBuilder::default().t(10i32).build();
                self.docker.restart_container(id, Some(opts)).await
            }
            "remove" => {
                let opts = RemoveContainerOptionsBuilder::default().force(true).build();
                self.docker.remove_container(id, Some(opts)).await
            }
            "kill" => self.docker.kill_container(id, None).await,
            "pause" => self.docker.pause_container(id).await,
            "resume" => self.docker.unpause_container(id).await,
            _ => Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 400,
                message: format!("unknown action: {action}"),
            }),
        }
    }

    pub async fn list_images(&self) -> Result<Vec<ImageInfo>, bollard::errors::Error> {
        let opts = ListImagesOptionsBuilder::default().all(false).build();
        let list = self.docker.list_images(Some(opts)).await?;
        let mut out: Vec<ImageInfo> = list
            .into_iter()
            .map(|im| {
                let dangling = im.repo_tags.is_empty() && im.repo_digests.is_empty();
                let short = im.id.trim_start_matches("sha256:");
                ImageInfo {
                    id: short.chars().take(12).collect(),
                    tags: im.repo_tags.clone(),
                    size: im.size,
                    containers: im.containers,
                    dangling,
                    created: im.created,
                }
            })
            .collect();
        out.sort_by_key(|a: &ImageInfo| std::cmp::Reverse(a.size));
        Ok(out)
    }

    pub async fn remove_image(&self, id: &str) -> Result<(), bollard::errors::Error> {
        let opts = RemoveImageOptionsBuilder::default()
            .force(false)
            .noprune(false)
            .build();
        self.docker.remove_image(id, Some(opts), None).await?;
        Ok(())
    }

    pub async fn prune_images(
        &self,
        all_unused: bool,
    ) -> Result<PruneReport, bollard::errors::Error> {
        let mut filters = HashMap::new();
        if !all_unused {
            filters.insert("dangling", vec!["true"]);
        }
        let opts = PruneImagesOptionsBuilder::default()
            .filters(&filters)
            .build();
        let rep = self.docker.prune_images(Some(opts)).await?;
        let deleted = rep
            .images_deleted
            .unwrap_or_default()
            .into_iter()
            .filter_map(|d| d.deleted)
            .collect();
        Ok(PruneReport {
            deleted,
            reclaimed: rep.space_reclaimed.unwrap_or(0),
        })
    }

    pub async fn list_volumes(&self) -> Result<Vec<VolumeInfo>, bollard::errors::Error> {
        let list = self
            .docker
            .list_volumes(None::<bollard::query_parameters::ListVolumesOptions>)
            .await?;
        let mut out: Vec<VolumeInfo> = list
            .volumes
            .unwrap_or_default()
            .into_iter()
            .map(|v| {
                let (size, in_use) = match v.usage_data {
                    Some(u) => (u.size, u.ref_count > 0),
                    None => (-1, false),
                };
                VolumeInfo {
                    name: v.name,
                    driver: v.driver,
                    size,
                    in_use,
                }
            })
            .collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.size));
        Ok(out)
    }

    pub async fn remove_volume(&self, name: &str) -> Result<(), bollard::errors::Error> {
        let opts = RemoveVolumeOptionsBuilder::default().force(true).build();
        self.docker.remove_volume(name, Some(opts)).await
    }

    pub async fn prune_volumes(&self) -> Result<PruneReport, bollard::errors::Error> {
        let rep = self
            .docker
            .prune_volumes(None::<bollard::query_parameters::PruneVolumesOptions>)
            .await?;
        Ok(PruneReport {
            deleted: rep.volumes_deleted.unwrap_or_default(),
            reclaimed: rep.space_reclaimed.unwrap_or(0),
        })
    }

    pub async fn list_build_cache(&self) -> Result<Vec<CacheRecord>, bollard::errors::Error> {
        let du = self.docker.df(None).await?;
        let mut out: Vec<CacheRecord> = Vec::new();
        if let Some(usage) = du.build_cache_usage {
            for item in usage.items.unwrap_or_default() {
                let id = item
                    .get("ID")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(12)
                    .collect::<String>();
                let description = item
                    .get("Description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let in_use = item.get("InUse").and_then(|v| v.as_bool()).unwrap_or(false);
                let size = item.get("Size").and_then(|v| v.as_i64()).unwrap_or(0);
                let last_used = item
                    .get("LastUsedAt")
                    .and_then(|v| v.as_str())
                    .and_then(parse_timestamp)
                    .unwrap_or(0);
                out.push(CacheRecord {
                    id,
                    description,
                    in_use,
                    size,
                    last_used,
                });
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.size));
        Ok(out)
    }

    pub async fn prune_build_cache(
        &self,
        all: bool,
    ) -> Result<PruneReport, bollard::errors::Error> {
        let opts = PruneBuildOptionsBuilder::default().all(all).build();
        let rep = self.docker.prune_build(Some(opts)).await?;
        Ok(PruneReport {
            deleted: rep.caches_deleted.unwrap_or_default(),
            reclaimed: rep.space_reclaimed.unwrap_or(0),
        })
    }

    pub async fn fetch_stats(&self, id: &str) -> Result<ContainerStats, bollard::errors::Error> {
        use bollard::query_parameters::StatsOptionsBuilder;
        let opts = StatsOptionsBuilder::default()
            .stream(false)
            .one_shot(true)
            .build();
        let mut stream = self.docker.stats(id, Some(opts));
        let sample = match stream.next().await {
            Some(Ok(s)) => s,
            Some(Err(e)) => return Err(e),
            None => return Ok(ContainerStats::default()),
        };
        let mut out = ContainerStats::default();
        if let (Some(cpu), Some(pre)) = (sample.cpu_stats, sample.precpu_stats) {
            let cpu_delta = cpu
                .cpu_usage
                .as_ref()
                .and_then(|u| u.total_usage)
                .unwrap_or(0)
                .saturating_sub(
                    pre.cpu_usage
                        .as_ref()
                        .and_then(|u| u.total_usage)
                        .unwrap_or(0),
                ) as f64;
            let sys_delta =
                cpu.system_cpu_usage
                    .unwrap_or(0)
                    .saturating_sub(pre.system_cpu_usage.unwrap_or(0)) as f64;
            let cpus = cpu.online_cpus.unwrap_or(1).max(1) as f64;
            if sys_delta > 0.0 {
                out.cpu_pct = cpu_delta / sys_delta * cpus * 100.0;
            }
        }
        if let Some(mem) = sample.memory_stats {
            out.mem_usage = mem.usage.unwrap_or(0);
            out.mem_limit = mem.limit.unwrap_or(0);
            if out.mem_limit > 0 {
                out.mem_pct = out.mem_usage as f64 / out.mem_limit as f64 * 100.0;
            }
        }
        if let Some(nets) = sample.networks {
            for n in nets.values() {
                out.net_rx += n.rx_bytes.unwrap_or(0);
                out.net_tx += n.tx_bytes.unwrap_or(0);
            }
        }
        Ok(out)
    }

    pub async fn fetch_logs(
        &self,
        id: &str,
        tail: &str,
    ) -> Result<Vec<String>, bollard::errors::Error> {
        let opts = LogsOptionsBuilder::default()
            .stdout(true)
            .stderr(true)
            .tail(tail)
            .build();
        let mut stream = self.docker.logs(id, Some(opts));
        let mut out = Vec::new();
        while let Some(item) = stream.next().await {
            match item {
                Ok(log) => out.push(log.to_string()),
                Err(e) => return Err(e),
            }
            if out.len() >= 500 {
                break;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_timestamp_accepts_rfc3339_and_rejects_garbage() {
        assert_eq!(
            parse_timestamp("2026-10-28T08:13:53.772467226Z"),
            chrono::DateTime::parse_from_rfc3339("2026-10-28T08:13:53Z")
                .ok()
                .map(|d| d.timestamp())
        );
        assert!(parse_timestamp("0001-01-01T00:00:00Z").unwrap() < 0);
        assert_eq!(parse_timestamp(""), None);
        assert_eq!(parse_timestamp("not a date"), None);
    }
}
