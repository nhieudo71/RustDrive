//! Quick Tunnel URL file watcher (`/run/rustdrive/quick-tunnel-url`, Task 2.14).

use std::fs;
use std::path::PathBuf;

use chrono::{SecondsFormat, Utc};

/// Watches `/run/rustdrive/quick-tunnel-url` for Cloudflare Quick Tunnel URL updates.
#[derive(Debug, Clone)]
pub struct QuickTunnelWatcher {
    path: PathBuf,
    current_url: Option<String>,
    updated_at: Option<String>,
}

impl QuickTunnelWatcher {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let mut w = Self {
            path: path.into(),
            current_url: None,
            updated_at: None,
        };
        // Load initial value silently without treating startup read as a change event.
        if let Some(url) = w.read_valid_url() {
            w.current_url = Some(url);
            w.updated_at = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
        }
        w
    }

    pub fn current_url(&self) -> Option<&str> {
        self.current_url.as_deref()
    }

    pub fn updated_at(&self) -> Option<&str> {
        self.updated_at.as_deref()
    }

    /// Polls the file and returns `Some(new_url)` only when a valid new URL appears or changes.
    pub fn poll_changed(&mut self) -> Option<String> {
        let next = self.read_valid_url();
        match (&self.current_url, &next) {
            (cur, Some(new_u)) if cur.as_deref() != Some(new_u.as_str()) => {
                let cloned = new_u.clone();
                self.current_url = Some(cloned.clone());
                self.updated_at = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
                Some(cloned)
            }
            (Some(_), None) => {
                self.current_url = None;
                self.updated_at = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
                None
            }
            _ => None,
        }
    }

    fn read_valid_url(&self) -> Option<String> {
        let raw = fs::read_to_string(&self.path).ok()?;
        let trimmed = raw.trim();
        if trimmed.starts_with("https://") && !trimmed.contains(char::is_whitespace) {
            Some(trimmed.to_string())
        } else {
            None
        }
    }
}
