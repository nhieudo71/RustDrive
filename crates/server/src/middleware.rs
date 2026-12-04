//! Authentication extractors (`cookieAuth` & `bearerDeviceAuth`),
//! admin RBAC guard (`403 Forbidden`), trusted-proxy IP extraction (`HIGH-02`),
//! and brute-force rate limiter (`429 Too Many Requests`).

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap};
use chrono::{SecondsFormat, Utc};
use rustdrive_core::auth::hash_token;
use rustdrive_core::{AppError, User, UserRole};
use rustdrive_db::{devices, sessions};

use crate::error::ApiError;
use crate::state::AppState;

pub const SESSION_COOKIE_NAME: &str = "rustdrive_session";

/// Extracts the TCP peer IP when `ConnectInfo<SocketAddr>` is present (always true when served
/// via `into_make_service_with_connect_info`, `None` in direct `oneshot` unit tests).
#[derive(Debug, Clone, Copy)]
pub struct OptionalPeerIp(pub Option<IpAddr>);

impl<S> FromRequestParts<S> for OptionalPeerIp
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| addr.ip());
        Ok(Self(ip))
    }
}

/// Returns true only when the TCP peer is loopback or explicitly listed in `trusted_proxies`.
pub fn is_trusted_proxy_ip(peer_ip: Option<IpAddr>, trusted_proxies: &[IpAddr]) -> bool {
    match peer_ip {
        Some(ip) => ip.is_loopback() || trusted_proxies.contains(&ip),
        // In-process test calls (`oneshot` without ConnectInfo) act as local harness.
        None => true,
    }
}

/// Extracts a rate-limiting client IP key.
/// Only trusts `CF-Connecting-IP` / `X-Forwarded-For` when `peer_ip` is loopback or in `trusted_proxies`.
/// Otherwise uses `peer_ip` directly so attackers on LAN cannot spoof rate-limit headers (`HIGH-02`).
pub fn client_ip_key(
    headers: &HeaderMap,
    peer_ip: Option<IpAddr>,
    trusted_proxies: &[IpAddr],
) -> String {
    if is_trusted_proxy_ip(peer_ip, trusted_proxies) {
        if let Some(ip) = headers
            .get("cf-connecting-ip")
            .or_else(|| headers.get("x-forwarded-for"))
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(str::trim)
            .and_then(|s| s.parse::<IpAddr>().ok())
        {
            return ip.to_string();
        }
    }
    peer_ip
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "local".to_string())
}

/// Authenticated caller extracted from either `Authorization: Bearer <device_token>`
/// or the `rustdrive_session` HttpOnly cookie.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user: User,
    pub device_id: Option<i64>,
    pub session_token: Option<String>,
    pub current_session_id: Option<String>,
    pub raw_session_token_hash: Option<String>,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // 1. Check Bearer device token first.
        if let Some(auth_val) = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
        {
            if let Some(token) = auth_val.strip_prefix("Bearer ").map(str::trim) {
                if token.is_empty() {
                    return Err(
                        AppError::unauthorized("INVALID_TOKEN", "Empty bearer token").into(),
                    );
                }
                let token_hash = hash_token(token);
                let Some((dev, user)) =
                    devices::authenticate_device_token(&state.db, &token_hash).await?
                else {
                    return Err(AppError::unauthorized(
                        "INVALID_DEVICE_TOKEN",
                        "Invalid or revoked device token",
                    )
                    .into());
                };
                return Ok(Self {
                    user,
                    device_id: Some(dev.id),
                    session_token: None,
                    current_session_id: None,
                    raw_session_token_hash: None,
                });
            }
        }

        // 2. Fallback to session cookie `rustdrive_session`.
        if let Some(cookie_token) = extract_cookie(&parts.headers, SESSION_COOKIE_NAME) {
            let now_iso = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            if let Some((user, session_id, token_hash)) =
                sessions::get_session_with_id(&state.db, &cookie_token, &now_iso).await?
            {
                return Ok(Self {
                    user,
                    device_id: None,
                    session_token: Some(cookie_token),
                    current_session_id: Some(session_id),
                    raw_session_token_hash: Some(token_hash),
                });
            }
        }

        Err(AppError::unauthorized("UNAUTHORIZED", "Authentication required").into())
    }
}

/// Admin-only extractor enforcing `UserRole::Admin` (`403 Forbidden` for regular users).
#[derive(Debug, Clone)]
pub struct AdminUser(pub AuthUser);

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = AuthUser::from_request_parts(parts, state).await?;
        if auth.user.role != UserRole::Admin {
            return Err(AppError::forbidden(
                "ADMIN_REQUIRED",
                "Administrator privileges are required",
            )
            .into());
        }
        Ok(Self(auth))
    }
}

fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for val in headers.get_all(header::COOKIE) {
        let Ok(raw) = val.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            let trimmed = pair.trim();
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim() == name && !v.trim().is_empty() {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

type RateLimitBuckets = HashMap<(String, String), VecDeque<Instant>>;

/// Bounded in-memory sliding-window rate limiter for auth & public share endpoints.
#[derive(Debug, Clone, Default)]
pub struct RateLimiter {
    buckets: Arc<Mutex<RateLimitBuckets>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks whether `(scope, key)` has exceeded `max_attempts` within `window`.
    /// Records the attempt and returns `Ok(())`, or returns `429 TooManyRequests`.
    pub fn check_and_record(
        &self,
        scope: &str,
        key: &str,
        max_attempts: usize,
        window: Duration,
    ) -> Result<(), AppError> {
        let now = Instant::now();
        let mut map = self.buckets.lock().unwrap();

        if map.len() > 4096 {
            map.retain(|_, q| {
                q.front()
                    .is_some_and(|&t| now.saturating_duration_since(t) < window)
            });
        }

        let entry = map.entry((scope.to_string(), key.to_string())).or_default();
        while let Some(&oldest) = entry.front() {
            if now.saturating_duration_since(oldest) >= window {
                entry.pop_front();
            } else {
                break;
            }
        }

        if entry.len() >= max_attempts {
            let retry_after = entry
                .front()
                .map(|&oldest| {
                    window
                        .saturating_sub(now.saturating_duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(60);
            return Err(AppError::too_many_requests(
                "RATE_LIMITED",
                "Too many attempts; please try again later",
                retry_after,
            ));
        }

        entry.push_back(now);
        Ok(())
    }

    pub fn reset_key(&self, scope: &str, key: &str) {
        let mut map = self.buckets.lock().unwrap();
        map.remove(&(scope.to_string(), key.to_string()));
    }
}
