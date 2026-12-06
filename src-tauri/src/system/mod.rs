//! Surveillance CPU, mémoire, réseau, disques et processus (lecture seule).
use std::time::Instant;

use serde::Serialize;
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub available: u64,
    pub file_system: String,
    pub removable: bool,
    pub is_system: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory: u64,
    pub cpu: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub cpu_usage: f32,
    pub cpu_cores: Vec<f32>,
    pub cpu_brand: String,
    pub cpu_frequency: u64,
    pub memory_total: u64,
    pub memory_used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub net_rx_per_sec: u64,
    pub net_tx_per_sec: u64,
    pub uptime: u64,
    pub os_name: String,
    pub os_version: String,
    pub host_name: String,
    pub processes: Vec<ProcessInfo>,
}

pub struct Monitor {
    sys: System,
    nets: Networks,
    last_net: Instant,
}

impl Monitor {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self { sys, nets: Networks::new_with_refreshed_list(), last_net: Instant::now() }
    }

    pub fn snapshot(&mut self, with_processes: bool) -> SystemSnapshot {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.nets.refresh(true);
        let secs = self.last_net.elapsed().as_secs_f64().max(0.2);
        self.last_net = Instant::now();
        let (rx, tx) = self
            .nets
            .iter()
            .fold((0u64, 0u64), |(r, t), (_, d)| (r + d.received(), t + d.transmitted()));

        let mut processes = Vec::new();
        if with_processes {
            self.sys.refresh_processes(ProcessesToUpdate::All, true);
            let mut all: Vec<ProcessInfo> = self
                .sys
                .processes()
                .values()
                .map(|p| ProcessInfo {
                    pid: p.pid().as_u32(),
                    name: p.name().to_string_lossy().to_string(),
                    memory: p.memory(),
                    cpu: p.cpu_usage() / self.sys.cpus().len().max(1) as f32,
                })
                .collect();
            all.sort_by(|a, b| b.memory.cmp(&a.memory));
            all.truncate(8);
            processes = all;
        }

        let cpus = self.sys.cpus();
        SystemSnapshot {
            cpu_usage: self.sys.global_cpu_usage(),
            cpu_cores: cpus.iter().map(|c| c.cpu_usage()).collect(),
            cpu_brand: cpus.first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
            cpu_frequency: cpus.first().map(|c| c.frequency()).unwrap_or(0),
            memory_total: self.sys.total_memory(),
            memory_used: self.sys.used_memory(),
            swap_total: self.sys.total_swap(),
            swap_used: self.sys.used_swap(),
            net_rx_per_sec: (rx as f64 / secs) as u64,
            net_tx_per_sec: (tx as f64 / secs) as u64,
            uptime: System::uptime(),
            os_name: System::long_os_version().or_else(System::name).unwrap_or_default(),
            os_version: System::os_version().unwrap_or_default(),
            host_name: System::host_name().unwrap_or_default(),
            processes,
        }
    }
}

pub fn drives() -> Vec<DiskInfo> {
    let disks = Disks::new_with_refreshed_list();
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
    let mut out: Vec<DiskInfo> = disks
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| {
            let mount = d.mount_point().display().to_string();
            DiskInfo {
                name: d.name().to_string_lossy().to_string(),
                is_system: if cfg!(windows) { mount.to_uppercase().starts_with(&sys_drive) } else { mount == "/" },
                mount,
                total: d.total_space(),
                available: d.available_space(),
                file_system: d.file_system().to_string_lossy().to_string(),
                removable: d.is_removable(),
            }
        })
        .collect();
    out.sort_by(|a, b| b.is_system.cmp(&a.is_system).then(a.mount.cmp(&b.mount)));
    out.dedup_by(|a, b| a.mount == b.mount);
    out
}
