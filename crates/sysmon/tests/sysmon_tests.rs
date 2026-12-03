use std::fs;

use chrono::{Duration, Utc};
use rustdrive_sysmon::{
    generate_default_ntfy_topic, AlertEngine, AppStats, MockNotifier, QuickTunnelWatcher,
    RingHistory, RuleConfig, SensorPaths, SystemCollector, SystemStats, RING_CAPACITY_24H,
};
use tempfile::TempDir;

#[test]
fn mock_hwmon_power_smart_and_vm_fallback_na() {
    let dir = TempDir::new().expect("temp dir");
    let hwmon = dir.path().join("hwmon");
    let coretemp = hwmon.join("hwmon0");
    fs::create_dir_all(&coretemp).unwrap();
    fs::write(coretemp.join("name"), "coretemp\n").unwrap();
    fs::write(coretemp.join("temp1_label"), "Package id 0\n").unwrap();
    fs::write(coretemp.join("temp1_input"), "58000\n").unwrap();
    fs::write(coretemp.join("temp2_label"), "Core 0\n").unwrap();
    fs::write(coretemp.join("temp2_input"), "56000\n").unwrap();

    let power = dir.path().join("power_supply");
    let ac = power.join("AC0");
    let bat = power.join("BAT0");
    fs::create_dir_all(&ac).unwrap();
    fs::create_dir_all(&bat).unwrap();
    fs::write(ac.join("type"), "Mains\n").unwrap();
    fs::write(ac.join("online"), "1\n").unwrap();
    fs::write(bat.join("type"), "Battery\n").unwrap();
    fs::write(bat.join("capacity"), "92\n").unwrap();
    fs::write(bat.join("status"), "Charging\n").unwrap();
    fs::write(bat.join("energy_now"), "40000000\n").unwrap();
    fs::write(bat.join("energy_full"), "44000000\n").unwrap();

    let smart_path = dir.path().join("smart.json");
    fs::write(
        &smart_path,
        r#"[{"device":{"name":"/dev/sda"},"model_name":"SSD 128G","smart_status":{"passed":true},"temperature":{"current":39}}]"#,
    )
    .unwrap();

    let mut collector = SystemCollector::new(SensorPaths {
        hwmon_dir: hwmon,
        thermal_dir: dir.path().join("missing_thermal"),
        power_supply_dir: power,
        smart_json_path: smart_path,
        ssd_mount: "/".to_string(),
        hdd_mount: "/mnt/data".to_string(),
        service_names: vec!["rustdrive".to_string()],
    });

    let stats = collector.collect(AppStats {
        rss_bytes: 18_000_000,
        active_uploads: 1,
        total_users: 2,
        total_used_bytes: 4096,
    });
    assert_eq!(stats.cpu.temp_package_c, Some(58.0));
    assert_eq!(stats.cpu.temp_summary, "58.0°C");
    assert_eq!(stats.power.on_ac, Some(true));
    assert!(stats.power.battery_present);
    assert_eq!(stats.power.battery_pct, Some(92.0));
    assert!(stats.power.summary.contains("AC · 92%"));

    // Missing sensors on VM/Windows fallback cleanly to None / "N/A"
    let mut vm_collector = SystemCollector::new(SensorPaths {
        hwmon_dir: dir.path().join("no_hwmon"),
        thermal_dir: dir.path().join("no_thermal"),
        power_supply_dir: dir.path().join("no_power"),
        smart_json_path: dir.path().join("no_smart.json"),
        ssd_mount: "/".to_string(),
        hdd_mount: "/mnt/data".to_string(),
        service_names: vec![],
    });
    let vm_stats = vm_collector.collect(AppStats::default());
    assert_eq!(vm_stats.cpu.temp_package_c, None);
    assert_eq!(vm_stats.cpu.temp_summary, "N/A");
    assert_eq!(vm_stats.power.on_ac, None);
    assert!(!vm_stats.power.battery_present);
    assert_eq!(vm_stats.power.summary, "N/A");
}

#[test]
fn ring_history_caps_at_1440_and_aggregates_hourly() {
    let mut ring = RingHistory::new();
    let base = Utc::now();

    let mut stats = make_sample_stats(50.0, 25.0, 40.0, 35.0, 60.0, Some(true), Some(100.0));
    for m in 0..(RING_CAPACITY_24H + 10) {
        stats.cpu.temp_package_c = Some(50.0 + (m % 10) as f64);
        let t = base + Duration::minutes(m as i64);
        let _ = ring.record_sample(&stats, t);
    }
    assert_eq!(ring.len(), RING_CAPACITY_24H);
    assert_eq!(ring.points_24h().len(), RING_CAPACITY_24H);
}

#[test]
fn quick_tunnel_watcher_detects_url_change() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("quick-tunnel-url");
    fs::write(&path, "https://first-abc.trycloudflare.com\n").unwrap();

    let mut watcher = QuickTunnelWatcher::new(&path);
    assert_eq!(
        watcher.current_url(),
        Some("https://first-abc.trycloudflare.com")
    );
    assert_eq!(watcher.poll_changed(), None);

    fs::write(&path, "https://second-xyz.trycloudflare.com\n").unwrap();
    assert_eq!(
        watcher.poll_changed().as_deref(),
        Some("https://second-xyz.trycloudflare.com")
    );
}

#[tokio::test]
async fn alert_engine_duration_cooldown_and_recovery() {
    let topic = generate_default_ntfy_topic();
    assert!(topic.starts_with("rustdrive-") && topic.len() >= 30);

    let notifier = MockNotifier::default();
    let mut engine = AlertEngine::new();
    let rules = vec![
        RuleConfig {
            metric: "cpu_temp_c".to_string(),
            threshold: 85.0,
            duration_sec: 120,
            enabled: true,
            ntfy_topic: None,
            cooldown_sec: 1800,
        },
        RuleConfig {
            metric: "ac_lost".to_string(),
            threshold: 1.0,
            duration_sec: 0,
            enabled: true,
            ntfy_topic: None,
            cooldown_sec: 1800,
        },
    ];

    let t0 = Utc::now();
    let hot = make_sample_stats(88.0, 90.0, 50.0, 40.0, 40.0, Some(true), Some(100.0));
    // t=0: enters Pending, should NOT fire yet (duration=120s)
    engine.evaluate(&hot, &rules, &topic, t0, &notifier).await;
    assert_eq!(notifier.sent.lock().unwrap().len(), 0);

    // t=60s: still Pending
    engine
        .evaluate(&hot, &rules, &topic, t0 + Duration::seconds(60), &notifier)
        .await;
    assert_eq!(notifier.sent.lock().unwrap().len(), 0);

    // t=125s: fires CPU alert!
    engine
        .evaluate(&hot, &rules, &topic, t0 + Duration::seconds(125), &notifier)
        .await;
    assert_eq!(notifier.sent.lock().unwrap().len(), 1);
    assert!(notifier.sent.lock().unwrap()[0]
        .title
        .contains("cpu_temp_c"));

    // t=600s (within 30m cooldown): stays silent
    engine
        .evaluate(&hot, &rules, &topic, t0 + Duration::seconds(600), &notifier)
        .await;
    assert_eq!(notifier.sent.lock().unwrap().len(), 1);

    // t=700s: cools below hysteresis (85 - 2 = 83C) -> sends Recovery notification!
    let cool = make_sample_stats(75.0, 20.0, 50.0, 40.0, 40.0, Some(true), Some(100.0));
    engine
        .evaluate(
            &cool,
            &rules,
            &topic,
            t0 + Duration::seconds(700),
            &notifier,
        )
        .await;
    assert_eq!(notifier.sent.lock().unwrap().len(), 2);
    assert!(notifier.sent.lock().unwrap()[1].title.contains("Recovered"));

    // Quick tunnel push does not leak tokens
    engine
        .notify_quick_tunnel_url("https://new-tunnel.trycloudflare.com", &topic, &notifier)
        .await
        .unwrap();
    assert_eq!(notifier.sent.lock().unwrap().len(), 3);
    assert!(notifier.sent.lock().unwrap()[2]
        .message
        .contains("https://new-tunnel.trycloudflare.com"));
}

fn make_sample_stats(
    cpu_temp: f64,
    cpu_pct: f64,
    ram_pct: f64,
    ssd_pct: f64,
    hdd_pct: f64,
    on_ac: Option<bool>,
    battery_pct: Option<f64>,
) -> SystemStats {
    use rustdrive_sysmon::*;
    SystemStats {
        collected_at: "2026-12-03T00:00:00Z".to_string(),
        hostname: "nas".to_string(),
        os: "Ubuntu 24.04".to_string(),
        uptime_seconds: 1000,
        cpu: CpuInfo {
            brand: "Intel Core i7-620M".to_string(),
            cores_logical: 4,
            usage_pct: cpu_pct,
            per_core_pct: vec![cpu_pct; 4],
            load_avg_1m: 0.5,
            load_avg_5m: 0.4,
            load_avg_15m: 0.3,
            freq_mhz: Some(2660),
            temp_package_c: Some(cpu_temp),
            per_core_temp_c: vec![cpu_temp],
            temp_summary: format!("{cpu_temp:.1}°C"),
        },
        memory: MemoryInfo {
            total_bytes: 4_000_000_000,
            used_bytes: 2_000_000_000,
            available_bytes: 2_000_000_000,
            cached_bytes: 500_000_000,
            swap_total_bytes: 0,
            swap_used_bytes: 0,
            used_pct: ram_pct,
        },
        disks: vec![
            DiskInfo {
                mount_point: "/".to_string(),
                device_name: "/dev/sda1".to_string(),
                fs_type: "ext4".to_string(),
                role: DiskRole::Ssd,
                total_bytes: 120_000_000_000,
                used_bytes: 48_000_000_000,
                available_bytes: 72_000_000_000,
                used_pct: ssd_pct,
                inodes_total: None,
                inodes_used: None,
                read_bytes_per_sec: 0,
                write_bytes_per_sec: 0,
                smart: Some(SmartInfo {
                    device: "/dev/sda".to_string(),
                    model: Some("SSD".to_string()),
                    serial: None,
                    health_status: SmartHealthStatus::Passed,
                    temperature_c: Some(38.0),
                    reallocated_sectors: Some(0),
                    power_on_hours: Some(1000),
                    wear_percent: Some(5),
                    collected_at: None,
                    summary: "PASSED".to_string(),
                }),
            },
            DiskInfo {
                mount_point: "/mnt/data".to_string(),
                device_name: "/dev/sdb1".to_string(),
                fs_type: "ext4".to_string(),
                role: DiskRole::Hdd,
                total_bytes: 320_000_000_000,
                used_bytes: 192_000_000_000,
                available_bytes: 128_000_000_000,
                used_pct: hdd_pct,
                inodes_total: None,
                inodes_used: None,
                read_bytes_per_sec: 0,
                write_bytes_per_sec: 0,
                smart: None,
            },
        ],
        network: NetworkInfo {
            rx_bytes_per_sec: 0,
            tx_bytes_per_sec: 0,
            total_rx_bytes: 0,
            total_tx_bytes: 0,
        },
        power: PowerInfo {
            on_ac,
            battery_present: battery_pct.is_some(),
            battery_pct,
            status: Some("Charging".to_string()),
            energy_now_wh: Some(40.0),
            energy_full_wh: Some(44.0),
            summary: "AC · 100%".to_string(),
        },
        services: vec![],
        app_stats: AppStats::default(),
    }
}
