//! Auth endpoints: `/api/v1/auth/{setup,login,logout,me}` (Task 2.2, HIGH-02, MEDIUM-04, LOW-02).

use std::net::IpAddr;
use std::sync::OnceLock;
use std::time::Duration;

use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use chrono::{Duration as ChronoDuration, SecondsFormat, Utc};
use rustdrive_core::auth::{
    generate_session_token, hash_password, validate_password, validate_username, verify_password,
};
use rustdrive_core::{
    AppError, AuthResponse, LoginRequest, LogoutAllRequest, LogoutAllResponse, SetupRequest, User,
    UserRole,
};
use rustdrive_db::{sessions, users};

use crate::error::ApiError;
use crate::middleware::{
    client_ip_key, is_trusted_proxy_ip, AuthUser, OptionalPeerIp, SESSION_COOKIE_NAME,
};
use crate::state::AppState;

static DUMMY_ARGON2_HASH: OnceLock<String> = OnceLock::new();

fn dummy_argon2_hash() -> &'static str {
    DUMMY_ARGON2_HASH
        .get_or_init(|| {
            hash_password("rustdrive-dummy-constant-time-check")
                .unwrap_or_else(|_| "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_string())
        })
        .as_str()
}

fn is_https_request(
    headers: &HeaderMap,
    peer_ip: Option<IpAddr>,
    trusted_proxies: &[IpAddr],
    static_secure: bool,
) -> bool {
    if static_secure {
        return true;
    }
    if !is_trusted_proxy_ip(peer_ip, trusted_proxies) {
        return false;
    }
    if headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(',')
                .next()
                .is_some_and(|p| p.trim().eq_ignore_ascii_case("https"))
        })
    {
        return true;
    }
    if headers
        .get("cf-visitor")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("\"https\""))
    {
        return true;
    }
    false
}

fn build_session_cookie(token: &str, max_age_secs: i64, secure: bool) -> String {
    let mut cookie = format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_secs}"
    );
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

pub async fn setup_admin(
    State(state): State<AppState>,
    OptionalPeerIp(peer_ip): OptionalPeerIp,
    headers: HeaderMap,
    Json(req): Json<SetupRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let count = users::count_users(&state.db).await?;
    if count > 0 {
        return Err(AppError::conflict(
            "SETUP_ALREADY_DONE",
            "Initial admin account already exists",
        )
        .into());
    }

    let username = validate_username(&req.username)?;
    validate_password(&req.password)?;
    let password_hash = hash_password(&req.password)?;

    let user = users::create_user(&state.db, &username, &password_hash, UserRole::Admin, 0).await?;

    let ttl_secs = state.config.session_ttl_hours.max(1) * 3600;
    let token = generate_session_token();
    let expires_at =
        (Utc::now() + ChronoDuration::seconds(ttl_secs)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let ip_hint = client_ip_key(&headers, peer_ip, &state.config.trusted_proxies);
    sessions::create_session_with_meta(
        &state.db,
        &token,
        user.id,
        &expires_at,
        user_agent,
        &ip_hint,
    )
    .await?;

    let secure = is_https_request(
        &headers,
        peer_ip,
        &state.config.trusted_proxies,
        state.config.cookie_secure,
    );
    let cookie_val = build_session_cookie(&token, ttl_secs, secure);
    let mut resp = (StatusCode::CREATED, Json(AuthResponse { user })).into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn login(
    State(state): State<AppState>,
    OptionalPeerIp(peer_ip): OptionalPeerIp,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let ip = client_ip_key(&headers, peer_ip, &state.config.trusted_proxies);
    state
        .rate_limiter
        .check_and_record("auth_login", &ip, 10, Duration::from_secs(60))?;

    let normalized_user = req.username.trim().to_ascii_lowercase();
    if !normalized_user.is_empty() {
        state.rate_limiter.check_and_record(
            "auth_login_user",
            &normalized_user,
            20,
            Duration::from_secs(15 * 60),
        )?;
    }

    let Some(record) = users::get_user_by_username(&state.db, req.username.trim()).await? else {
        // Constant-time Argon2id work to prevent username-enumeration timing side-channel (LOW-02).
        let _ = verify_password(&req.password, dummy_argon2_hash());
        return Err(
            AppError::unauthorized("INVALID_CREDENTIALS", "Invalid username or password").into(),
        );
    };

    // Verify password BEFORE checking disabled status (LOW-02).
    if !verify_password(&req.password, &record.password_hash)? {
        return Err(
            AppError::unauthorized("INVALID_CREDENTIALS", "Invalid username or password").into(),
        );
    }

    if record.user.disabled {
        return Err(AppError::forbidden("ACCOUNT_DISABLED", "Account is disabled").into());
    }

    state.rate_limiter.reset_key("auth_login", &ip);
    if !normalized_user.is_empty() {
        state
            .rate_limiter
            .reset_key("auth_login_user", &normalized_user);
    }

    let ttl_secs = state.config.session_ttl_hours.max(1) * 3600;
    let token = generate_session_token();
    let expires_at =
        (Utc::now() + ChronoDuration::seconds(ttl_secs)).to_rfc3339_opts(SecondsFormat::Secs, true);
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    sessions::create_session_with_meta(
        &state.db,
        &token,
        record.user.id,
        &expires_at,
        user_agent,
        &ip,
    )
    .await?;

    let secure = is_https_request(
        &headers,
        peer_ip,
        &state.config.trusted_proxies,
        state.config.cookie_secure,
    );
    let cookie_val = build_session_cookie(&token, ttl_secs, secure);
    let mut resp = (StatusCode::OK, Json(AuthResponse { user: record.user })).into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn logout(
    State(state): State<AppState>,
    OptionalPeerIp(peer_ip): OptionalPeerIp,
    headers: HeaderMap,
    auth: AuthUser,
) -> Result<impl IntoResponse, ApiError> {
    if let Some(ref token) = auth.session_token {
        sessions::delete_session(&state.db, token).await?;
    }
    let secure = is_https_request(
        &headers,
        peer_ip,
        &state.config.trusted_proxies,
        state.config.cookie_secure,
    );
    let clear_cookie = build_session_cookie("", 0, secure);
    let mut resp = StatusCode::NO_CONTENT.into_response();
    if let Ok(hv) = HeaderValue::from_str(&clear_cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn logout_all(
    State(state): State<AppState>,
    OptionalPeerIp(peer_ip): OptionalPeerIp,
    headers: HeaderMap,
    auth: AuthUser,
    req: Option<Json<LogoutAllRequest>>,
) -> Result<impl IntoResponse, ApiError> {
    let keep_current = req.and_then(|Json(r)| r.keep_current).unwrap_or(false);

    if keep_current {
        if let Some(ref keep_hash) = auth.raw_session_token_hash {
            let revoked_sessions =
                sessions::delete_other_user_sessions(&state.db, auth.user.id, keep_hash).await?;
            return Ok(
                (StatusCode::OK, Json(LogoutAllResponse { revoked_sessions })).into_response(),
            );
        }
    }

    let revoked_sessions = sessions::delete_user_sessions(&state.db, auth.user.id).await?;
    let secure = is_https_request(
        &headers,
        peer_ip,
        &state.config.trusted_proxies,
        state.config.cookie_secure,
    );
    let clear_cookie = build_session_cookie("", 0, secure);
    let mut resp = (StatusCode::OK, Json(LogoutAllResponse { revoked_sessions })).into_response();
    if let Ok(hv) = HeaderValue::from_str(&clear_cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn get_me(auth: AuthUser) -> Json<User> {
    Json(auth.user)
}
