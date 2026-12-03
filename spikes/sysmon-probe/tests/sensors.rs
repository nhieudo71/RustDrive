use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rustdrive_spike_sysmon::{
    collect_host_snapshot, parse_hwmon_dir, parse_power_supply_dir, parse_smartctl_json,
    parse_thermal_dir,
};

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "rustdrive_sysmon_{name}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn test_mock_i7_620m_hwmon_and_power_supply() {
    let root = TempRoot::new("i7_620m");
    let hwmon = root.0.join("hwmon");
    let hwmon0 = hwmon.join("hwmon0");
    fs::create_dir_all(&hwmon0).unwrap();
    fs::write(hwmon0.join("name"), "coretemp\n").unwrap();
    fs::write(hwmon0.join("temp1_label"), "Package id 0\n").unwrap();
    fs::write(hwmon0.join("temp1_input"), "54000\n").unwrap();
    fs::write(hwmon0.join("temp1_crit"), "105000\n").unwrap();
    fs::write(hwmon0.join("temp2_label"), "Core 0\n").unwrap();
    fs::write(hwmon0.join("temp2_input"), "52000\n").unwrap();
    fs::write(hwmon0.join("temp3_label"), "Core 2\n").unwrap();
    fs::write(hwmon0.join("temp3_input"), "51500\n").unwrap();

    let temps = parse_hwmon_dir(&hwmon);
    assert_eq!(temps.len(), 3);
    assert_eq!(temps[0].source, "coretemp");
    assert_eq!(temps[0].label, "Package id 0");
    assert!((temps[0].celsius - 54.0).abs() < 0.01);
    assert!((temps[0].critical_celsius.unwrap() - 105.0).abs() < 0.01);
    assert_eq!(temps[1].label, "Core 0");
    assert!((temps[1].celsius - 52.0).abs() < 0.01);
    assert_eq!(temps[2].label, "Core 2");
    assert!((temps[2].celsius - 51.5).abs() < 0.01);

    // Also verify thermal_zone fallback parser
    let thermal = root.0.join("thermal");
    let tz0 = thermal.join("thermal_zone0");
    fs::create_dir_all(&tz0).unwrap();
    fs::write(tz0.join("type"), "acpitz\n").unwrap();
    fs::write(tz0.join("temp"), "48000\n").unwrap();
    let tz_temps = parse_thermal_dir(&thermal);
    assert_eq!(tz_temps.len(), 1);
    assert_eq!(tz_temps[0].label, "acpitz");
    assert!((tz_temps[0].celsius - 48.0).abs() < 0.01);

    // Power supply: AC/online=1, BAT0/capacity=87, BAT0/status=Charging
    let power_dir = root.0.join("power_supply");
    let ac = power_dir.join("AC");
    let bat0 = power_dir.join("BAT0");
    fs::create_dir_all(&ac).unwrap();
    fs::create_dir_all(&bat0).unwrap();
    fs::write(ac.join("type"), "Mains\n").unwrap();
    fs::write(ac.join("online"), "1\n").unwrap();
    fs::write(bat0.join("type"), "Battery\n").unwrap();
    fs::write(bat0.join("capacity"), "87\n").unwrap();
    fs::write(bat0.join("status"), "Charging\n").unwrap();

    let power = parse_power_supply_dir(&power_dir).expect("expected PowerStatus");
    assert_eq!(power.ac_online, Some(true));
    assert_eq!(power.battery_percent, Some(87));
    assert_eq!(power.battery_status.as_deref(), Some("Charging"));
    assert_eq!(power.batteries.len(), 1);
}

#[test]
fn test_mock_smartctl_sata_ssd_hdd_and_nvme() {
    let ssd_128_json = r#"{
      "model_name": "KINGSTON SA400S37120G",
      "serial_number": "50026B7782012345",
      "device": { "type": "sat", "protocol": "ATA" },
      "smart_status": { "passed": true },
      "power_on_time": { "hours": 4210 },
      "temperature": { "current": 36 },
      "ata_smart_attributes": {
        "table": [
          { "id": 5, "name": "Reallocated_Sector_Ct", "value": 100, "raw": { "value": 0 } },
          { "id": 9, "name": "Power_On_Hours", "value": 96, "raw": { "value": 4210 } },
          { "id": 194, "name": "Temperature_Celsius", "value": 64, "raw": { "value": 36 } },
          { "id": 231, "name": "SSD_Life_Left", "value": 94, "raw": { "value": 94 } }
        ]
      }
    }"#;

    let ssd = parse_smartctl_json(ssd_128_json).unwrap();
    assert_eq!(ssd.model.as_deref(), Some("KINGSTON SA400S37120G"));
    assert_eq!(ssd.protocol.as_deref(), Some("ATA"));
    assert_eq!(ssd.smart_passed, Some(true));
    assert_eq!(ssd.temperature_celsius, Some(36));
    assert_eq!(ssd.power_on_hours, Some(4210));
    assert_eq!(ssd.reallocated_sectors, Some(0));
    assert_eq!(ssd.wear_percent, Some(6));

    let hdd_320_json = r#"{
      "model_name": "WDC WD3200BEVT-75A23T0",
      "serial_number": "WD-WX51A1234567",
      "device": { "type": "sat", "protocol": "ATA" },
      "smart_status": { "passed": true },
      "power_on_time": { "hours": 18500 },
      "temperature": { "current": 41 },
      "ata_smart_attributes": {
        "table": [
          { "id": 5, "name": "Reallocated_Sector_Ct", "value": 200, "raw": { "value": 2 } },
          { "id": 9, "name": "Power_On_Hours", "value": 75, "raw": { "value": 18500 } },
          { "id": 194, "name": "Temperature_Celsius", "value": 106, "raw": { "value": 41 } }
        ]
      }
    }"#;

    let hdd = parse_smartctl_json(hdd_320_json).unwrap();
    assert_eq!(hdd.model.as_deref(), Some("WDC WD3200BEVT-75A23T0"));
    assert_eq!(hdd.smart_passed, Some(true));
    assert_eq!(hdd.temperature_celsius, Some(41));
    assert_eq!(hdd.power_on_hours, Some(18500));
    assert_eq!(hdd.reallocated_sectors, Some(2));
    assert_eq!(hdd.wear_percent, None);

    let nvme_json = r#"{
      "model_name": "Samsung SSD 980 500GB",
      "serial_number": "S64DNX0R123456",
      "device": { "type": "nvme", "protocol": "NVMe" },
      "smart_status": { "passed": true },
      "temperature": { "current": 44 },
      "power_on_time": { "hours": 920 },
      "nvme_smart_health_information_log": {
        "percentage_used": 3
      }
    }"#;

    let nvme = parse_smartctl_json(nvme_json).unwrap();
    assert_eq!(nvme.protocol.as_deref(), Some("NVMe"));
    assert_eq!(nvme.temperature_celsius, Some(44));
    assert_eq!(nvme.power_on_hours, Some(920));
    assert_eq!(nvme.wear_percent, Some(3));
}

#[test]
fn test_vm_fallback_missing_and_empty_dirs_serialize_cleanly() {
    let root = TempRoot::new("vm_empty");
    let empty_hwmon = root.0.join("empty_hwmon");
    let empty_power = root.0.join("empty_power");
    fs::create_dir_all(&empty_hwmon).unwrap();
    fs::create_dir_all(&empty_power).unwrap();

    let missing = root.0.join("does_not_exist");

    assert!(parse_hwmon_dir(&missing).is_empty());
    assert!(parse_hwmon_dir(&empty_hwmon).is_empty());
    assert!(parse_thermal_dir(&missing).is_empty());
    assert_eq!(parse_power_supply_dir(&missing), None);
    assert_eq!(parse_power_supply_dir(&empty_power), None);

    let snap = collect_host_snapshot(
        Some(&missing),
        Some(&missing),
        Some(&empty_power),
        &[],
    );
    assert!(snap.temperatures.is_empty());
    assert_eq!(snap.temperature_summary, "N/A");
    assert_eq!(snap.power, None);
    assert_eq!(snap.power_summary, "N/A");
    assert!(snap.smart_disks.is_empty());
    assert_eq!(snap.smart_summary, "N/A");
    assert!(snap.total_memory_bytes > 0);

    let json = serde_json::to_string_pretty(&snap).expect("snapshot should serialize cleanly");
    assert!(json.contains("\"temperature_summary\": \"N/A\""));
    assert!(json.contains("\"power_summary\": \"N/A\""));
}
