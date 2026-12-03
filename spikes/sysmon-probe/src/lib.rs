use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sysinfo::{Disks, System};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempSensor {
    pub source: String,
    pub label: String,
    pub celsius: f32,
    pub critical_celsius: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub name: String,
    pub capacity_percent: Option<u8>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerStatus {
    pub ac_online: Option<bool>,
    pub battery_percent: Option<u8>,
    pub battery_status: Option<String>,
    pub batteries: Vec<BatteryInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartDiskHealth {
    pub model: Option<String>,
    pub serial: Option<String>,
    pub protocol: Option<String>,
    pub temperature_celsius: Option<i64>,
    pub smart_passed: Option<bool>,
    pub power_on_hours: Option<u64>,
    pub reallocated_sectors: Option<u64>,
    pub wear_percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskSpaceInfo {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostSnapshot {
    pub hostname: String,
    pub os: String,
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub cpu_usage_percent: f32,
    pub total_memory_bytes: u64,
    pub used_memory_bytes: u64,
    pub total_swap_bytes: u64,
    pub used_swap_bytes: u64,
    pub disks: Vec<DiskSpaceInfo>,
    pub temperatures: Vec<TempSensor>,
    pub temperature_summary: String,
    pub power: Option<PowerStatus>,
    pub power_summary: String,
    pub smart_disks: Vec<SmartDiskHealth>,
    pub smart_summary: String,
}

/// Parse `/sys/class/hwmon` (or a mock directory) into temperature readings.
/// Returns an empty vector if the directory is missing or contains no valid sensors.
pub fn parse_hwmon_dir(path: &Path) -> Vec<TempSensor> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };

    let mut hwmon_dirs: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    hwmon_dirs.sort();

    let mut sensors = Vec::new();
    for dir in hwmon_dirs {
        let dir_name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("hwmon")
            .to_string();
        let source = read_trimmed(&dir.join("name")).unwrap_or(dir_name);

        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        let mut input_files: Vec<_> = files
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_str()?.to_string();
                let idx = name.strip_prefix("temp")?.strip_suffix("_input")?;
                if idx.chars().all(|c| c.is_ascii_digit()) {
                    Some((idx.to_string(), e.path()))
                } else {
                    None
                }
            })
            .collect();
        input_files.sort_by(|a, b| a.0.cmp(&b.0));

        for (idx, input_path) in input_files {
            let Some(milli_c) = read_trimmed(&input_path).and_then(|s| s.parse::<i64>().ok())
            else {
                continue;
            };
            let label = read_trimmed(&dir.join(format!("temp{idx}_label")))
                .unwrap_or_else(|| format!("temp{idx}"));
            let critical_celsius = read_trimmed(&dir.join(format!("temp{idx}_crit")))
                .and_then(|s| s.parse::<i64>().ok())
                .map(|v| v as f32 / 1000.0);

            sensors.push(TempSensor {
                source: source.clone(),
                label,
                celsius: milli_c as f32 / 1000.0,
                critical_celsius,
            });
        }
    }

    sensors
}

/// Parse `/sys/class/thermal` (or a mock directory) into temperature readings.
pub fn parse_thermal_dir(path: &Path) -> Vec<TempSensor> {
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

    let mut sensors = Vec::new();
    for zone in zones {
        let fallback_name = zone
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("thermal_zone")
            .to_string();
        let zone_type = read_trimmed(&zone.join("type")).unwrap_or(fallback_name);
        let Some(milli_c) = read_trimmed(&zone.join("temp")).and_then(|s| s.parse::<i64>().ok())
        else {
            continue;
        };
        sensors.push(TempSensor {
            source: "thermal_zone".to_string(),
            label: zone_type,
            celsius: milli_c as f32 / 1000.0,
            critical_celsius: None,
        });
    }

    sensors
}

/// Parse `/sys/class/power_supply` (or a mock directory).
/// Returns `None` on VMs/desktops without AC or battery sysfs entries.
pub fn parse_power_supply_dir(path: &Path) -> Option<PowerStatus> {
    let entries = fs::read_dir(path).ok()?;
    let mut dirs: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();

    let mut ac_online: Option<bool> = None;
    let mut batteries: Vec<BatteryInfo> = Vec::new();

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
        let is_battery =
            supply_type.as_deref() == Some("Battery") || name.starts_with("BAT");

        if is_mains {
            if let Some(online_str) = read_trimmed(&dir.join("online")) {
                match online_str.as_str() {
                    "1" => ac_online = Some(true),
                    "0" => ac_online = Some(false),
                    _ => {}
                }
            }
        } else if is_battery {
            let capacity_percent =
                read_trimmed(&dir.join("capacity")).and_then(|s| s.parse::<u8>().ok());
            let status = read_trimmed(&dir.join("status"));
            if capacity_percent.is_some() || status.is_some() {
                batteries.push(BatteryInfo {
                    name,
                    capacity_percent,
                    status,
                });
            }
        }
    }

    if ac_online.is_none() && batteries.is_empty() {
        return None;
    }

    let first_bat = batteries.first();
    Some(PowerStatus {
        ac_online,
        battery_percent: first_bat.and_then(|b| b.capacity_percent),
        battery_status: first_bat.and_then(|b| b.status.clone()),
        batteries,
    })
}

/// Parse `smartctl -j` JSON output for SATA SSD/HDD and NVMe drives.
pub fn parse_smartctl_json(json_str: &str) -> Result<SmartDiskHealth, serde_json::Error> {
    let v: Value = serde_json::from_str(json_str)?;

    let model = v
        .get("model_name")
        .or_else(|| v.get("scsi_model_name"))
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    let serial = v
        .get("serial_number")
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    let protocol = v
        .pointer("/device/protocol")
        .or_else(|| v.pointer("/device/type"))
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    let smart_passed = v.pointer("/smart_status/passed").and_then(Value::as_bool);

    let mut temperature_celsius = v.pointer("/temperature/current").and_then(Value::as_i64);
    let mut power_on_hours = v.pointer("/power_on_time/hours").and_then(Value::as_u64);
    let mut reallocated_sectors: Option<u64> = None;
    let mut wear_percent: Option<u8> = v
        .pointer("/nvme_smart_health_information_log/percentage_used")
        .and_then(Value::as_u64)
        .map(|p| p.min(100) as u8);

    if let Some(table) = v
        .pointer("/ata_smart_attributes/table")
        .and_then(Value::as_array)
    {
        for attr in table {
            let Some(id) = attr.get("id").and_then(Value::as_u64) else {
                continue;
            };
            let raw_val = attr.pointer("/raw/value").and_then(Value::as_u64);
            let norm_val = attr.get("value").and_then(Value::as_u64);
            let attr_name = attr
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();

            match id {
                5 => {
                    reallocated_sectors = raw_val;
                }
                9 => {
                    if power_on_hours.is_none() {
                        power_on_hours = raw_val;
                    }
                }
                190 | 194 => {
                    if temperature_celsius.is_none() {
                        temperature_celsius = raw_val.map(|r| (r & 0xff) as i64);
                    }
                }
                177 | 202 | 231 | 233 => {
                    if wear_percent.is_none() {
                        if let Some(val) = norm_val {
                            let clamped = val.min(100) as u8;
                            let computed = if attr_name.contains("used") {
                                clamped
                            } else {
                                100u8.saturating_sub(clamped)
                            };
                            wear_percent = Some(computed);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(SmartDiskHealth {
        model,
        serial,
        protocol,
        temperature_celsius,
        smart_passed,
        power_on_hours,
        reallocated_sectors,
        wear_percent,
    })
}

/// Collect a complete host snapshot using `sysinfo` plus optional sysfs/smartctl sources.
/// Never panics when sensors are missing; formats absent sensors as `None` / `"N/A"`.
pub fn collect_host_snapshot(
    hwmon_path: Option<&Path>,
    thermal_path: Option<&Path>,
    power_path: Option<&Path>,
    smart_jsons: &[&str],
) -> HostSnapshot {
    let mut sys = System::new_all();
    sys.refresh_all();

    let disks_list = Disks::new_with_refreshed_list();
    let disks = disks_list
        .iter()
        .map(|d| DiskSpaceInfo {
            name: d.name().to_string_lossy().to_string(),
            mount_point: d.mount_point().to_string_lossy().to_string(),
            file_system: d.file_system().to_string_lossy().to_string(),
            total_bytes: d.total_space(),
            available_bytes: d.available_space(),
        })
        .collect();

    let hostname = System::host_name().unwrap_or_else(|| "unknown".to_string());
    let os = format!(
        "{} {}",
        System::name().unwrap_or_else(|| "UnknownOS".to_string()),
        System::os_version().unwrap_or_default()
    )
    .trim()
    .to_string();
    let cpus = sys.cpus();
    let cpu_brand = cpus
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let mut temperatures = hwmon_path.map(parse_hwmon_dir).unwrap_or_default();
    if let Some(tp) = thermal_path {
        temperatures.extend(parse_thermal_dir(tp));
    }

    let temperature_summary = if temperatures.is_empty() {
        "N/A".to_string()
    } else {
        temperatures
            .iter()
            .map(|t| format!("{} ({}): {:.1}°C", t.source, t.label, t.celsius))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let power = power_path.and_then(parse_power_supply_dir);
    let power_summary = match &power {
        None => "N/A".to_string(),
        Some(p) => {
            let ac = match p.ac_online {
                Some(true) => "AC: Online",
                Some(false) => "AC: Offline",
                None => "AC: N/A",
            };
            match (p.battery_percent, &p.battery_status) {
                (Some(pct), Some(st)) => format!("{ac}, BAT: {pct}% ({st})"),
                (Some(pct), None) => format!("{ac}, BAT: {pct}%"),
                _ => ac.to_string(),
            }
        }
    };

    let smart_disks: Vec<SmartDiskHealth> = smart_jsons
        .iter()
        .filter_map(|raw| parse_smartctl_json(raw).ok())
        .collect();
    let smart_summary = if smart_disks.is_empty() {
        "N/A".to_string()
    } else {
        smart_disks
            .iter()
            .map(|d| {
                let name = d.model.as_deref().unwrap_or("UnknownDisk");
                let status = match d.smart_passed {
                    Some(true) => "PASSED",
                    Some(false) => "FAILED",
                    None => "N/A",
                };
                let temp = d
                    .temperature_celsius
                    .map(|t| format!("{t}°C"))
                    .unwrap_or_else(|| "N/A".to_string());
                format!("{name}: {status} ({temp})")
            })
            .collect::<Vec<_>>()
            .join(", ")
    };

    HostSnapshot {
        hostname,
        os,
        cpu_brand,
        cpu_cores: cpus.len(),
        cpu_usage_percent: sys.global_cpu_usage(),
        total_memory_bytes: sys.total_memory(),
        used_memory_bytes: sys.used_memory(),
        total_swap_bytes: sys.total_swap(),
        used_swap_bytes: sys.used_swap(),
        disks,
        temperatures,
        temperature_summary,
        power,
        power_summary,
        smart_disks,
        smart_summary,
    }
}

/// Collect snapshot from live host paths (gracefully returns `"N/A"` / `None` on VMs or Windows).
pub fn collect_live_snapshot() -> HostSnapshot {
    collect_host_snapshot(
        Some(Path::new("/sys/class/hwmon")),
        Some(Path::new("/sys/class/thermal")),
        Some(Path::new("/sys/class/power_supply")),
        &[],
    )
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
