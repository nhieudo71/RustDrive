//! Parser for `/run/rustdrive/smart.json` (`smartctl -j` outputs for SSD & HDD, Task 2.13).

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::models::{SmartHealthStatus, SmartInfo};

/// Reads and parses `/run/rustdrive/smart.json`.
/// Supports JSON arrays, maps `{ "/dev/sda": { ... } }`, `{ "devices": [...] }`, or single objects.
/// Never crashes if missing or malformed; returns an empty vector safely.
pub fn read_smart_file(path: &Path) -> Vec<SmartInfo> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_smart_payload(&content)
}

/// Parses a `smart.json` payload string into zero or more `SmartInfo` entries.
pub fn parse_smart_payload(raw: &str) -> Vec<SmartInfo> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return Vec::new();
    };

    match val {
        Value::Array(arr) => arr
            .iter()
            .filter_map(|item| parse_single_smart_value(item, None))
            .collect(),
        Value::Object(ref map) => {
            if let Some(Value::Array(devices)) = map.get("devices") {
                return devices
                    .iter()
                    .filter_map(|item| parse_single_smart_value(item, None))
                    .collect();
            }
            // Single smartctl -j object has "smart_status" or "device" or "model_name".
            if map.contains_key("smart_status")
                || map.contains_key("device")
                || map.contains_key("model_name")
                || map.contains_key("ata_smart_attributes")
            {
                return parse_single_smart_value(&val, None).into_iter().collect();
            }
            // Otherwise treat as map { "/dev/sda": { ... }, "/dev/sdb": { ... } }.
            let mut out = Vec::new();
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for k in keys {
                if let Some(item) = map.get(k) {
                    if let Some(parsed) = parse_single_smart_value(item, Some(k.as_str())) {
                        out.push(parsed);
                    }
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

fn parse_single_smart_value(v: &Value, fallback_device: Option<&str>) -> Option<SmartInfo> {
    if !v.is_object() {
        return None;
    }

    let device = v
        .pointer("/device/name")
        .and_then(Value::as_str)
        .or(fallback_device)
        .unwrap_or("unknown")
        .to_string();

    let model = v
        .get("model_name")
        .or_else(|| v.get("scsi_model_name"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let serial = v
        .get("serial_number")
        .and_then(Value::as_str)
        .map(str::to_string);

    let health_status = match v.pointer("/smart_status/passed").and_then(Value::as_bool) {
        Some(true) => SmartHealthStatus::Passed,
        Some(false) => SmartHealthStatus::Failed,
        None => SmartHealthStatus::Unknown,
    };

    let mut temperature_c = v.pointer("/temperature/current").and_then(Value::as_f64);
    let mut power_on_hours = v.pointer("/power_on_time/hours").and_then(Value::as_i64);
    let mut reallocated_sectors: Option<i64> = None;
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
            let raw_val = attr.pointer("/raw/value").and_then(Value::as_i64);
            let norm_val = attr.get("value").and_then(Value::as_u64);
            let attr_name = attr
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();

            match id {
                5 => reallocated_sectors = raw_val,
                9 => {
                    if power_on_hours.is_none() {
                        power_on_hours = raw_val;
                    }
                }
                190 | 194 => {
                    if temperature_c.is_none() {
                        temperature_c = raw_val.map(|r| (r & 0xff) as f64);
                    }
                }
                177 | 202 | 231 | 233 if wear_percent.is_none() => {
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
                _ => {}
            }
        }
    }

    let collected_at = v
        .pointer("/local_time/asctime")
        .or_else(|| v.get("collected_at"))
        .and_then(Value::as_str)
        .map(str::to_string);

    let summary = match health_status {
        SmartHealthStatus::Passed => "PASSED".to_string(),
        SmartHealthStatus::Failed => "FAILED".to_string(),
        SmartHealthStatus::Unknown => "N/A".to_string(),
    };

    Some(SmartInfo {
        device,
        model,
        serial,
        health_status,
        temperature_c,
        reallocated_sectors,
        power_on_hours,
        wear_percent,
        collected_at,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_smart_array_and_map_and_handles_missing_gracefully() {
        assert!(read_smart_file(Path::new("/nonexistent/smart.json")).is_empty());
        assert!(parse_smart_payload("not json").is_empty());

        let map_json = r#"{
            "/dev/sda": {
                "model_name": "Samsung SSD 860 EVO 128GB",
                "serial_number": "S123",
                "smart_status": { "passed": true },
                "temperature": { "current": 38 },
                "power_on_time": { "hours": 4200 },
                "ata_smart_attributes": {
                    "table": [
                        { "id": 177, "name": "Wear_Leveling_Count", "value": 95, "raw": { "value": 5 } }
                    ]
                }
            },
            "/dev/sdb": {
                "model_name": "HGST HTS725032A7E630",
                "smart_status": { "passed": false },
                "temperature": { "current": 51 },
                "ata_smart_attributes": {
                    "table": [
                        { "id": 5, "name": "Reallocated_Sector_Ct", "value": 90, "raw": { "value": 12 } }
                    ]
                }
            }
        }"#;

        let parsed = parse_smart_payload(map_json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].device, "/dev/sda");
        assert_eq!(parsed[0].health_status, SmartHealthStatus::Passed);
        assert_eq!(parsed[0].wear_percent, Some(5));
        assert_eq!(parsed[1].device, "/dev/sdb");
        assert_eq!(parsed[1].health_status, SmartHealthStatus::Failed);
        assert_eq!(parsed[1].reallocated_sectors, Some(12));
    }
}
