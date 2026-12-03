//! Hardware monitoring hourly rollup & alert rules/state repository (Tasks 2.12, 2.15).

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

use crate::DbError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricsHourlyRow {
    pub ts: String,
    pub cpu_temp_max: Option<f64>,
    pub cpu_pct_avg: f64,
    pub ram_used_pct: f64,
    pub disk_ssd_used_pct: f64,
    pub disk_hdd_used_pct: Option<f64>,
    pub battery_pct_min: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertRuleRecord {
    pub id: i64,
    pub metric: String,
    pub threshold: f64,
    pub duration_sec: i64,
    pub enabled: bool,
    pub ntfy_topic: Option<String>,
    pub cooldown_sec: i64,
    pub active: bool,
    pub last_triggered_at: Option<String>,
    pub last_value: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AlertRulePatch {
    pub metric: String,
    pub threshold: Option<f64>,
    pub duration_sec: Option<i64>,
    pub enabled: Option<bool>,
    pub cooldown_sec: Option<i64>,
}

pub async fn upsert_hourly_metric(
    pool: &SqlitePool,
    row: &MetricsHourlyRow,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO metrics_hourly \
         (ts, cpu_temp_max, cpu_pct_avg, ram_used_pct, disk_ssd_used_pct, disk_hdd_used_pct, battery_pct_min) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT(ts) DO UPDATE SET \
           cpu_temp_max = excluded.cpu_temp_max, \
           cpu_pct_avg = excluded.cpu_pct_avg, \
           ram_used_pct = excluded.ram_used_pct, \
           disk_ssd_used_pct = excluded.disk_ssd_used_pct, \
           disk_hdd_used_pct = excluded.disk_hdd_used_pct, \
           battery_pct_min = excluded.battery_pct_min",
    )
    .bind(&row.ts)
    .bind(row.cpu_temp_max)
    .bind(row.cpu_pct_avg)
    .bind(row.ram_used_pct)
    .bind(row.disk_ssd_used_pct)
    .bind(row.disk_hdd_used_pct)
    .bind(row.battery_pct_min)
    .execute(pool)
    .await?;

    // Retain 30 days of hourly metrics.
    let cutoff = (now - Duration::days(30)).to_rfc3339_opts(SecondsFormat::Secs, true);
    sqlx::query("DELETE FROM metrics_hourly WHERE ts < ?1")
        .bind(cutoff)
        .execute(pool)
        .await?;

    Ok(())
}

pub async fn query_hourly_metrics(
    pool: &SqlitePool,
    since_iso: &str,
) -> Result<Vec<MetricsHourlyRow>, DbError> {
    let rows = sqlx::query(
        "SELECT ts, cpu_temp_max, cpu_pct_avg, ram_used_pct, \
                disk_ssd_used_pct, disk_hdd_used_pct, battery_pct_min \
         FROM metrics_hourly WHERE ts >= ?1 ORDER BY ts ASC",
    )
    .bind(since_iso)
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|r| {
            Ok(MetricsHourlyRow {
                ts: r.try_get("ts")?,
                cpu_temp_max: r.try_get("cpu_temp_max")?,
                cpu_pct_avg: r.try_get("cpu_pct_avg")?,
                ram_used_pct: r.try_get("ram_used_pct")?,
                disk_ssd_used_pct: r.try_get("disk_ssd_used_pct")?,
                disk_hdd_used_pct: r.try_get("disk_hdd_used_pct")?,
                battery_pct_min: r.try_get("battery_pct_min")?,
            })
        })
        .collect()
}

pub async fn list_alert_rules(pool: &SqlitePool) -> Result<Vec<AlertRuleRecord>, DbError> {
    let rows = sqlx::query(
        "SELECT r.id, r.metric, r.threshold, r.duration_sec, r.enabled, r.ntfy_topic, r.cooldown_sec, \
                COALESCE(s.active, 0) AS active, \
                COALESCE(s.last_notified_at, s.first_triggered_at) AS last_triggered_at, \
                s.last_value \
         FROM alert_rules r \
         LEFT JOIN alert_state s ON s.metric = r.metric \
         ORDER BY r.id ASC",
    )
    .fetch_all(pool)
    .await?;

    rows.iter()
        .map(|r| {
            let enabled_i: i64 = r.try_get("enabled")?;
            let active_i: i64 = r.try_get("active")?;
            Ok(AlertRuleRecord {
                id: r.try_get("id")?,
                metric: r.try_get("metric")?,
                threshold: r.try_get("threshold")?,
                duration_sec: r.try_get("duration_sec")?,
                enabled: enabled_i != 0,
                ntfy_topic: r.try_get("ntfy_topic")?,
                cooldown_sec: r.try_get("cooldown_sec")?,
                active: active_i != 0,
                last_triggered_at: r.try_get("last_triggered_at")?,
                last_value: r.try_get("last_value")?,
            })
        })
        .collect()
}

pub async fn update_alert_rules(
    pool: &SqlitePool,
    ntfy_topic: Option<&str>,
    patches: &[AlertRulePatch],
) -> Result<Vec<AlertRuleRecord>, DbError> {
    let mut tx = pool.begin().await?;

    if let Some(topic) = ntfy_topic {
        let trimmed = topic.trim();
        let val = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        sqlx::query("UPDATE alert_rules SET ntfy_topic = ?1")
            .bind(val)
            .execute(&mut *tx)
            .await?;
    }

    for p in patches {
        if let Some(d) = p.duration_sec {
            if d < 0 {
                return Err(DbError::InvalidInput(
                    "duration_sec must be >= 0".to_string(),
                ));
            }
        }
        if let Some(c) = p.cooldown_sec {
            if c < 0 {
                return Err(DbError::InvalidInput(
                    "cooldown_sec must be >= 0".to_string(),
                ));
            }
        }
        let enabled_int = p.enabled.map(|b| if b { 1_i64 } else { 0_i64 });
        sqlx::query(
            "UPDATE alert_rules SET \
               threshold = COALESCE(?1, threshold), \
               duration_sec = COALESCE(?2, duration_sec), \
               enabled = COALESCE(?3, enabled), \
               cooldown_sec = COALESCE(?4, cooldown_sec) \
             WHERE metric = ?5",
        )
        .bind(p.threshold)
        .bind(p.duration_sec)
        .bind(enabled_int)
        .bind(p.cooldown_sec)
        .bind(&p.metric)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    list_alert_rules(pool).await
}

pub async fn upsert_alert_state(
    pool: &SqlitePool,
    metric: &str,
    active: bool,
    first_triggered_at: Option<&str>,
    last_notified_at: Option<&str>,
    last_value: Option<f64>,
) -> Result<(), DbError> {
    let active_int: i64 = if active { 1 } else { 0 };
    sqlx::query(
        "INSERT INTO alert_state (metric, active, first_triggered_at, last_notified_at, last_value) \
         VALUES (?1, ?2, ?3, ?4, ?5) \
         ON CONFLICT(metric) DO UPDATE SET \
           active = excluded.active, \
           first_triggered_at = excluded.first_triggered_at, \
           last_notified_at = excluded.last_notified_at, \
           last_value = excluded.last_value",
    )
    .bind(metric)
    .bind(active_int)
    .bind(first_triggered_at)
    .bind(last_notified_at)
    .bind(last_value)
    .execute(pool)
    .await?;
    Ok(())
}
