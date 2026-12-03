//! Trash retention and expiration logic (Task 2.7: 30-day automatic purge).

use chrono::{DateTime, Duration, SecondsFormat, Utc};

/// Items in Trash older than 30 days are permanently purged by background GC.
pub const TRASH_RETENTION_DAYS: i64 = 30;

/// Returns the UTC RFC3339 cutoff timestamp (`now - 30 days`).
pub fn trash_cutoff_timestamp(now: DateTime<Utc>) -> String {
    (now - Duration::days(TRASH_RETENTION_DAYS)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Checks whether a `trashed_at` timestamp has passed the 30-day retention window.
pub fn is_expired_in_trash(trashed_at: &str, now: DateTime<Utc>) -> bool {
    let Ok(dt) = DateTime::parse_from_rfc3339(trashed_at) else {
        return false;
    };
    let cutoff = now - Duration::days(TRASH_RETENTION_DAYS);
    dt.with_timezone(&Utc) <= cutoff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_30_day_trash_expiry() {
        let now = DateTime::parse_from_rfc3339("2026-12-03T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let old = "2026-11-01T12:00:00Z";
        let recent = "2026-11-20T12:00:00Z";
        assert!(is_expired_in_trash(old, now));
        assert!(!is_expired_in_trash(recent, now));
        assert_eq!(trash_cutoff_timestamp(now), "2026-11-03T12:00:00Z");
    }
}
