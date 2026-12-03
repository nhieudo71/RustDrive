//! System telemetry collector (`sysinfo`, Linux `hwmon`/`power_supply`/`/proc`, SMART).
//! Gracefully falls back to `None` / `"N/A"` on VMs, CI runners, and Windows without sensors.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::{SecondsFormat, Utc};
use sysinfo::{Disks, Networks, System};

use crate::models::{
    AppStats, CpuInfo, DiskInfo, DiskRole, MemoryInfo, NetworkInfo, PowerInfo, ServiceStatus,
    SmartInfo, SystemStats,
};
use crate::smart::read_smart_file;

/// Configurable paths for sysfs/procfs/SMART sensors (mockable in unit/integration tests).
#[derive(Debug, Clone)]
pub struct SensorPaths {
    pub hwmon_dir: PathBuf,
    pub thermal_dir: PathBuf,
    pub power_supply_dir: PathBuf,
    pub smart_json_path: PathBuf,
    pub ssd_mount: String,
    pub hdd_mount: String,
    pub service_names: Vec<String>,
}

impl Default for SensorPaths {
    fn default() -> Self {
        Self {
            hwmon_dir: PathBuf::from("/sys/class/hwmon"),
            thermal_dir: PathBuf::from("/sys/class/thermal"),
            power_supply_dir: PathBuf::from("/sys/class/power_supply"),
            smart_json_path: PathBuf::from("/run/rustdrive/smart.json"),
            ssd_mount: "/".to_string(),
            hdd_mount: "/mnt/data".to_string(),
            service_names: vec![
                "rustdrive".to_string(),
                "tailscaled".to_string(),
                "cloudflared".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone)]
pub struct TempReading {
    pub source: String,
    pub label: String,
    pub celsius: f64,
}

type DiskSectorSample = (Instant, HashMap<String, (u64, u64)>);

/// Stateful host collector maintaining `sysinfo` deltas across samples.
pub struct SystemCollector {
    paths: SensorPaths,
    sys: System,
    disks: Disks,
    networks: Networks,
    last_net: Option<(Instant, u64, u64)>,
    last_disk_sectors: Option<DiskSectorSample>,
}

impl SystemCollector {
    pub fn new(paths: SensorPaths) -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_all();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();

        Self {
            paths,
            sys,
            disks,
            networks,
            last_net: None,
            last_disk_sectors: None,
        }
    }

    pub fn collect(&mut self, app_stats: AppStats) -> SystemStats {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.disks.refresh(true);
        self.networks.refresh(true);

        let now = Instant::now();
        let collected_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
        let hostname = System::host_name().unwrap_or_else(|| "unknown".to_string());
        let os = format!(
            "{} {}",
            System::name().unwrap_or_else(|| "UnknownOS".to_string()),
            System::os_version().unwrap_or_default()
        )
        .trim()
        .to_string();
        let uptime_seconds = System::uptime() as i64;

        let cpu = self.collect_cpu();
        let memory = self.collect_memory();
        let smart_entries = read_smart_file(&self.paths.smart_json_path);
        let disks = self.collect_disks(now, &smart_entries);
        let network = self.collect_network(now);
        let power = parse_power_supply_dir(&self.paths.power_supply_dir);
        let services = collect_services(&self.paths.service_names);

        let mut app = app_stats;
        if app.rss_bytes == 0 {
            app.rss_bytes = read_process_rss_bytes().unwrap_or(0) as i64;
        }

        SystemStats {
            collected_at,
            hostname,
            os,
            uptime_seconds,
            cpu,
            memory,
            disks,
            network,
            power,
            services,
            app_stats: app,
        }
    }

    pub fn collect_disks_only(&mut self) -> Vec<DiskInfo> {
        self.disks.refresh(true);
        let smart_entries = read_smart_file(&self.paths.smart_json_path);
        self.collect_disks(Instant::now(), &smart_entries)
    }

    fn collect_cpu(&self) -> CpuInfo {
        let cpus = self.sys.cpus();
        let brand = cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown CPU".to_string());
        let per_core_pct: Vec<f64> = cpus.iter().map(|c| round2(c.cpu_usage() as f64)).collect();
        let freq_mhz = cpus.first().map(|c| c.frequency()).filter(|&f| f > 0);
        let load = System::load_average();

        let (temp_package_c, per_core_temp_c, temp_summary) =
            collect_temperatures(&self.paths.hwmon_dir, &self.paths.thermal_dir);

        CpuInfo {
            brand,
            cores_logical: cpus.len(),
            usage_pct: round2(self.sys.global_cpu_usage() as f64),
            per_core_pct,
            load_avg_1m: round2(load.one),
            load_avg_5m: round2(load.five),
            load_avg_15m: round2(load.fifteen),
            freq_mhz,
            temp_package_c,
            per_core_temp_c,
            temp_summary,
        }
    }

    fn collect_memory(&self) -> MemoryInfo {
        let total_bytes = self.sys.total_memory() as i64;
        let available_bytes = self.sys.available_memory() as i64;
        let used_bytes = self.sys.used_memory() as i64;
        let cached_bytes = read_linux_cached_bytes().unwrap_or(0) as i64;
        let swap_total_bytes = self.sys.total_swap() as i64;
        let swap_used_bytes = self.sys.used_swap() as i64;
        let used_pct = if total_bytes > 0 {
            round2((used_bytes as f64 / total_bytes as f64) * 100.0)
        } else {
            0.0
        };

        MemoryInfo {
            total_bytes,
            used_bytes,
            available_bytes,
            cached_bytes,
            swap_total_bytes,
            swap_used_bytes,
            used_pct,
        }
    }

    fn collect_disks(&mut self, now: Instant, smart_entries: &[SmartInfo]) -> Vec<DiskInfo> {
        let cur_sectors = read_linux_diskstats();
        let elapsed_secs = self
            .last_disk_sectors
            .as_ref()
            .map(|(t, _)| now.duration_since(*t).as_secs_f64())
            .filter(|&s| s > 0.0);

        let mut out = Vec::new();
        for d in self.disks.iter() {
            let mount_point = d.mount_point().to_string_lossy().to_string();
            let device_name = d.name().to_string_lossy().to_string();
            let fs_type = d.file_system().to_string_lossy().to_string();
            let total_bytes = d.total_space() as i64;
            let available_bytes = d.available_space() as i64;
            let used_bytes = (total_bytes - available_bytes).max(0);
            let used_pct = if total_bytes > 0 {
                round2((used_bytes as f64 / total_bytes as f64) * 100.0)
            } else {
                0.0
            };

            let role = if mount_point == self.paths.hdd_mount {
                DiskRole::Hdd
            } else if mount_point == self.paths.ssd_mount {
                DiskRole::Ssd
            } else {
                DiskRole::Other
            };

            let (inodes_total, inodes_used) = read_inodes(d.mount_point());

            let short_dev = device_name
                .strip_prefix("/dev/")
                .unwrap_or(&device_name)
                .to_string();
            let (read_bps, write_bps) = match (
                elapsed_secs,
                self.last_disk_sectors
                    .as_ref()
                    .and_then(|(_, m)| m.get(&short_dev)),
                cur_sectors.get(&short_dev),
            ) {
                (Some(dt), Some(&(pr, pw)), Some(&(cr, cw))) => (
                    ((cr.saturating_sub(pr) * 512) as f64 / dt) as i64,
                    ((cw.saturating_sub(pw) * 512) as f64 / dt) as i64,
                ),
                _ => (0, 0),
            };

            let smart = match_smart_for_device(&device_name, role, smart_entries);

            out.push(DiskInfo {
                mount_point,
                device_name,
                fs_type,
                role,
                total_bytes,
                used_bytes,
                available_bytes,
                used_pct,
                inodes_total,
                inodes_used,
                read_bytes_per_sec: read_bps,
                write_bytes_per_sec: write_bps,
                smart,
            });
        }

        if !cur_sectors.is_empty() {
            self.last_disk_sectors = Some((now, cur_sectors));
        }

        out
    }

    fn collect_network(&mut self, now: Instant) -> NetworkInfo {
        let mut total_rx: u64 = 0;
        let mut total_tx: u64 = 0;
        for (name, data) in self.networks.iter() {
            if name == "lo" || name.starts_with("Loopback") {
                continue;
            }
            total_rx = total_rx.saturating_add(data.total_received());
            total_tx = total_tx.saturating_add(data.total_transmitted());
        }

        let (rx_bps, tx_bps) = match self.last_net {
            Some((prev_t, prev_rx, prev_tx)) => {
                let dt = now.duration_since(prev_t).as_secs_f64();
                if dt > 0.0 {
                    (
                        (total_rx.saturating_sub(prev_rx) as f64 / dt) as i64,
                        (total_tx.saturating_sub(prev_tx) as f64 / dt) as i64,
                    )
                } else {
                    (0, 0)
                }
            }
            None => (0, 0),
        };
        self.last_net = Some((now, total_rx, total_tx));

        NetworkInfo {
            rx_bytes_per_sec: rx_bps,
            tx_bytes_per_sec: tx_bps,
            total_rx_bytes: total_rx as i64,
            total_tx_bytes: total_tx as i64,
        }
    }
}

fn match_smart_for_device(
    device_name: &str,
    role: DiskRole,
    smart_entries: &[SmartInfo],
) -> Option<SmartInfo> {
    if smart_entries.is_empty() {
        return None;
    }
    if let Some(exact) = smart_entries
        .iter()
        .find(|s| device_name == s.device || device_name.starts_with(&s.device))
    {
        return Some(exact.clone());
    }
    // Fallback heuristic if mount device uses UUID/mapper while smart.json lists /dev/sda / /dev/sdb
    match role {
        DiskRole::Ssd => smart_entries.first().cloned(),
        DiskRole::Hdd => smart_entries.get(1).cloned(),
        DiskRole::Other => None,
    }
}

/// Parses Linux `/sys/class/hwmon` (`coretemp` preferred) and `/sys/class/thermal`.
pub fn collect_temperatures(
    hwmon_dir: &Path,
    thermal_dir: &Path,
) -> (Option<f64>, Vec<f64>, String) {
    let mut readings = parse_hwmon_dir(hwmon_dir);
    if readings.is_empty() {
        readings = parse_thermal_dir(thermal_dir);
    }
    if readings.is_empty() {
        return (None, Vec::new(), "N/A".to_string());
    }

    let coretemp_readings: Vec<&TempReading> = readings
        .iter()
        .filter(|r| r.source.eq_ignore_ascii_case("coretemp"))
        .collect();
    let pool = if coretemp_readings.is_empty() {
        readings.iter().collect::<Vec<_>>()
    } else {
        coretemp_readings
    };

    let mut package_temp: Option<f64> = None;
    let mut core_temps: Vec<f64> = Vec::new();
    for r in &pool {
        if r.label.to_ascii_lowercase().contains("package") {
            package_temp = Some(round2(r.celsius));
        } else if r.label.to_ascii_lowercase().contains("core") {
            core_temps.push(round2(r.celsius));
        }
    }

    let max_temp = package_temp.or_else(|| pool.iter().map(|r| round2(r.celsius)).reduce(f64::max));
    if core_temps.is_empty() {
        core_temps = pool.iter().map(|r| round2(r.celsius)).collect();
    }

    let summary = match max_temp {
        Some(t) => format!("{t:.1}°C"),
        None => "N/A".to_string(),
    };
    (max_temp, core_temps, summary)
}

pub fn parse_hwmon_dir(path: &Path) -> Vec<TempReading> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    let mut dirs: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();

    let mut out = Vec::new();
    for dir in dirs {
        let dir_name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("hwmon")
            .to_string();
        let source = read_trimmed(&dir.join("name")).unwrap_or(dir_name);

        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        let mut inputs: Vec<_> = files
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_str()?.to_string();
                let idx = name.strip_prefix("temp")?.strip_suffix("_input")?;
                if !idx.is_empty() && idx.chars().all(|c| c.is_ascii_digit()) {
                    Some((idx.to_string(), e.path()))
                } else {
                    None
                }
            })
            .collect();
        inputs.sort_by(|a, b| a.0.cmp(&b.0));

        for (idx, input_path) in inputs {
            let Some(milli_c) = read_trimmed(&input_path).and_then(|s| s.parse::<i64>().ok())
            else {
                continue;
            };
            let label = read_trimmed(&dir.join(format!("temp{idx}_label")))
                .unwrap_or_else(|| format!("temp{idx}"));
            out.push(TempReading {
                source: source.clone(),
                label,
                celsius: milli_c as f64 / 1000.0,
            });
        }
    }
    out
}

pub fn parse_thermal_dir(path: &Path) -> Vec<TempReading> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    let mut zones: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.starts_with("thermal_zone"))
        })
        .collect();
    zones.sort();

    let mut out = Vec::new();
    for zone in zones {
        let fallback = zone
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("thermal_zone")
            .to_string();
        let label = read_trimmed(&zone.join("type")).unwrap_or(fallback);
        let Some(milli_c) = read_trimmed(&zone.join("temp")).and_then(|s| s.parse::<i64>().ok())
        else {
            continue;
        };
        out.push(TempReading {
            source: "thermal_zone".to_string(),
            label,
            celsius: milli_c as f64 / 1000.0,
        });
    }
    out
}

/// Parses `/sys/class/power_supply` (`AC*`/`ADP*` and `BAT*`).
/// Returns `summary: "N/A"` when no power_supply sensors exist (e.g. VM/CI/Windows).
pub fn parse_power_supply_dir(path: &Path) -> PowerInfo {
    let Ok(entries) = fs::read_dir(path) else {
        return PowerInfo {
            on_ac: None,
            battery_present: false,
            battery_pct: None,
            status: None,
            energy_now_wh: None,
            energy_full_wh: None,
            summary: "N/A".to_string(),
        };
    };

    let mut dirs: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();

    let mut on_ac: Option<bool> = None;
    let mut battery_present = false;
    let mut battery_pct: Option<f64> = None;
    let mut status: Option<String> = None;
    let mut energy_now_wh: Option<f64> = None;
    let mut energy_full_wh: Option<f64> = None;

    for dir in dirs {
        let name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let supply_type = read_trimmed(&dir.join("type"));
        let is_mains = supply_type.as_deref() == Some("Mains")
            || name.starts_with("AC")
            || name.starts_with("ADP");
        let is_battery = supply_type.as_deref() == Some("Battery") || name.starts_with("BAT");

        if is_mains {
            if let Some(online_str) = read_trimmed(&dir.join("online")) {
                match online_str.as_str() {
                    "1" => on_ac = Some(true),
                    "0" => on_ac = Some(false),
                    _ => {}
                }
            }
        } else if is_battery && !battery_present {
            let cap = read_trimmed(&dir.join("capacity")).and_then(|s| s.parse::<f64>().ok());
            let st = read_trimmed(&dir.join("status"));
            if cap.is_some() || st.is_some() {
                battery_present = true;
                battery_pct = cap;
                status = st;
                energy_now_wh = read_trimmed(&dir.join("energy_now"))
                    .and_then(|s| s.parse::<f64>().ok())
                    .map(|uwh| round2(uwh / 1_000_000.0));
                energy_full_wh = read_trimmed(&dir.join("energy_full"))
                    .and_then(|s| s.parse::<f64>().ok())
                    .map(|uwh| round2(uwh / 1_000_000.0));
            }
        }
    }

    let summary = if on_ac.is_none() && !battery_present {
        "N/A".to_string()
    } else {
        let ac_label = match on_ac {
            Some(true) => "AC",
            Some(false) => "Battery",
            None => "Power",
        };
        match (battery_pct, &status) {
            (Some(pct), Some(st)) => format!("{ac_label} · {pct:.0}% ({st})"),
            (Some(pct), None) => format!("{ac_label} · {pct:.0}%"),
            _ => ac_label.to_string(),
        }
    };

    PowerInfo {
        on_ac,
        battery_present,
        battery_pct,
        status,
        energy_now_wh,
        energy_full_wh,
        summary,
    }
}

fn collect_services(names: &[String]) -> Vec<ServiceStatus> {
    names
        .iter()
        .map(|name| query_systemd_service(name))
        .collect()
}

fn query_systemd_service(name: &str) -> ServiceStatus {
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("systemctl")
            .args(["is-active", name])
            .output()
        {
            let state = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let active = out.status.success() && state == "active";
            let state = if state.is_empty() {
                "unknown".to_string()
            } else {
                state
            };
            return ServiceStatus {
                name: name.to_string(),
                active,
                state,
            };
        }
    }
    ServiceStatus {
        name: name.to_string(),
        active: false,
        state: "N/A".to_string(),
    }
}

pub fn read_process_rss_bytes() -> Option<u64> {
    let content = fs::read_to_string("/proc/self/status").ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return Some(kb * 1024);
        }
    }
    None
}

fn read_linux_cached_bytes() -> Option<u64> {
    let content = fs::read_to_string("/proc/meminfo").ok()?;
    let mut cached_kb = 0_u64;
    let mut buffers_kb = 0_u64;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("Cached:") {
            cached_kb = rest.split_whitespace().next()?.parse::<u64>().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("Buffers:") {
            buffers_kb = rest.split_whitespace().next()?.parse::<u64>().unwrap_or(0);
        }
    }
    Some((cached_kb + buffers_kb) * 1024)
}

fn read_linux_diskstats() -> HashMap<String, (u64, u64)> {
    let mut map = HashMap::new();
    let Ok(content) = fs::read_to_string("/proc/diskstats") else {
        return map;
    };
    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 10 {
            let dev = parts[2].to_string();
            let read_sectors = parts[5].parse::<u64>().unwrap_or(0);
            let write_sectors = parts[9].parse::<u64>().unwrap_or(0);
            map.insert(dev, (read_sectors, write_sectors));
        }
    }
    map
}

#[cfg(unix)]
fn read_inodes(mount: &Path) -> (Option<i64>, Option<i64>) {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(c_path) = CString::new(mount.as_os_str().as_bytes()) else {
        return (None, None);
    };
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc == 0 && stat.f_files > 0 {
        let total = stat.f_files as i64;
        let free = stat.f_ffree as i64;
        (Some(total), Some((total - free).max(0)))
    } else {
        (None, None)
    }
}

#[cfg(not(unix))]
fn read_inodes(_mount: &Path) -> (Option<i64>, Option<i64>) {
    (None, None)
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
