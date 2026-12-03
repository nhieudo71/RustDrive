//! 24-hour RAM ring buffer (1,440 samples ≈ 50 KB) + hourly SQLite rollup helper (Task 2.12).

use std::collections::VecDeque;

use chrono::{DateTime, SecondsFormat, TimeZone, Utc};

use crate::models::{DiskRole, MetricsHistoryPoint, SystemStats};

/// Maximum 1-minute samples retained in RAM (24 hours).
pub const RING_CAPACITY_24H: usize = 1440;

/// Compact fixed-size metric point (~36 bytes per sample -> ~51 KB for 1,440 samples).
#[derive(Debug, Clone, Copy)]
pub struct CompactMetricSample {
    pub ts_unix: i64,
    pub cpu_temp_max: Option<f32>,
    pub cpu_pct: f32,
    pub ram_used_pct: f32,
    pub disk_ssd_used_pct: f32,
    pub disk_hdd_used_pct: Option<f32>,
    pub battery_pct: Option<f32>,
}

/// Fixed-capacity 24h in-memory ring buffer.
#[derive(Debug)]
pub struct RingHistory {
    samples: VecDeque<CompactMetricSample>,
    last_recorded_minute: Option<i64>,
    last_rollup_hour: Option<i64>,
}

impl Default for RingHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl RingHistory {
    pub fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(RING_CAPACITY_24H),
            last_recorded_minute: None,
            last_rollup_hour: None,
        }
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Records a 1-minute sample into the 24h ring buffer (at most once per 60s),
    /// returning `Some(hourly_rollup)` when an hour boundary is crossed and prior samples exist.
    pub fn record_sample(
        &mut self,
        stats: &SystemStats,
        now: DateTime<Utc>,
    ) -> Option<MetricsHistoryPoint> {
        let ts_unix = now.timestamp();
        let minute_bucket = ts_unix / 60;
        let hour_bucket = ts_unix / 3600;

        let mut rollup_out = None;
        if let Some(prev_hour) = self.last_rollup_hour {
            if hour_bucket > prev_hour {
                rollup_out = self.aggregate_hour(prev_hour);
                self.last_rollup_hour = Some(hour_bucket);
            }
        } else {
            self.last_rollup_hour = Some(hour_bucket);
        }

        if self.last_recorded_minute == Some(minute_bucket) {
            return rollup_out;
        }
        self.last_recorded_minute = Some(minute_bucket);

        let ssd_pct = stats
            .disks
            .iter()
            .find(|d| d.role == DiskRole::Ssd)
            .or_else(|| stats.disks.first())
            .map(|d| d.used_pct as f32)
            .unwrap_or(0.0);
        let hdd_pct = stats
            .disks
            .iter()
            .find(|d| d.role == DiskRole::Hdd)
            .map(|d| d.used_pct as f32);

        let sample = CompactMetricSample {
            ts_unix,
            cpu_temp_max: stats.cpu.temp_package_c.map(|v| v as f32),
            cpu_pct: stats.cpu.usage_pct as f32,
            ram_used_pct: stats.memory.used_pct as f32,
            disk_ssd_used_pct: ssd_pct,
            disk_hdd_used_pct: hdd_pct,
            battery_pct: stats.power.battery_pct.map(|v| v as f32),
        };

        if self.samples.len() >= RING_CAPACITY_24H {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);

        rollup_out
    }

    pub fn points_24h(&self) -> Vec<MetricsHistoryPoint> {
        self.samples
            .iter()
            .map(|s| MetricsHistoryPoint {
                ts: Utc
                    .timestamp_opt(s.ts_unix, 0)
                    .single()
                    .unwrap_or_else(Utc::now)
                    .to_rfc3339_opts(SecondsFormat::Secs, true),
                cpu_temp_max: s.cpu_temp_max.map(f64::from),
                cpu_pct_avg: s.cpu_pct as f64,
                ram_used_pct: s.ram_used_pct as f64,
                disk_ssd_used_pct: s.disk_ssd_used_pct as f64,
                disk_hdd_used_pct: s.disk_hdd_used_pct.map(f64::from),
                battery_pct_min: s.battery_pct.map(f64::from),
            })
            .collect()
    }

    /// Aggregates all samples belonging to `hour_bucket` (`unix / 3600`) for `metrics_hourly`.
    pub fn aggregate_hour(&self, hour_bucket: i64) -> Option<MetricsHistoryPoint> {
        let start = hour_bucket * 3600;
        let end = start + 3600;
        let matching: Vec<&CompactMetricSample> = self
            .samples
            .iter()
            .filter(|s| s.ts_unix >= start && s.ts_unix < end)
            .collect();
        if matching.is_empty() {
            return None;
        }

        let count = matching.len() as f64;
        let cpu_temp_max = matching
            .iter()
            .filter_map(|s| s.cpu_temp_max.map(f64::from))
            .reduce(f64::max);
        let cpu_pct_avg = matching.iter().map(|s| s.cpu_pct as f64).sum::<f64>() / count;
        let ram_used_pct = matching.iter().map(|s| s.ram_used_pct as f64).sum::<f64>() / count;
        let disk_ssd_used_pct = matching
            .iter()
            .map(|s| s.disk_ssd_used_pct as f64)
            .sum::<f64>()
            / count;
        let hdd_vals: Vec<f64> = matching
            .iter()
            .filter_map(|s| s.disk_hdd_used_pct.map(f64::from))
            .collect();
        let disk_hdd_used_pct = if hdd_vals.is_empty() {
            None
        } else {
            Some(hdd_vals.iter().sum::<f64>() / hdd_vals.len() as f64)
        };
        let battery_pct_min = matching
            .iter()
            .filter_map(|s| s.battery_pct.map(f64::from))
            .reduce(f64::min);

        let ts = Utc
            .timestamp_opt(start, 0)
            .single()
            .unwrap_or_else(Utc::now)
            .to_rfc3339_opts(SecondsFormat::Secs, true);

        Some(MetricsHistoryPoint {
            ts,
            cpu_temp_max,
            cpu_pct_avg: (cpu_pct_avg * 100.0).round() / 100.0,
            ram_used_pct: (ram_used_pct * 100.0).round() / 100.0,
            disk_ssd_used_pct: (disk_ssd_used_pct * 100.0).round() / 100.0,
            disk_hdd_used_pct: disk_hdd_used_pct.map(|v| (v * 100.0).round() / 100.0),
            battery_pct_min,
        })
    }
}
