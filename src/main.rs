mod crypto;
mod db;
mod scanner;

use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path as AxPath, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chrono::{Duration, Utc};
use db::{Db, User, VaultItem};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(RustEmbed)]
#[folder = "ui/dist"]
struct Assets;

#[derive(Clone)]
struct AppState {
    db: Arc<Db>,
    api_cookie: Arc<String>,
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self { status, message: message.into() }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, msg)
}
fn unauthorized() -> ApiError {
    ApiError::new(StatusCode::UNAUTHORIZED, "Please sign in to continue")
}
fn forbidden(msg: &str) -> ApiError {
    ApiError::new(StatusCode::FORBIDDEN, msg)
}
fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Not found")
}
fn too_many(msg: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::TOO_MANY_REQUESTS, msg)
}
fn server_error(msg: impl std::fmt::Display) -> ApiError {
    eprintln!("internal error: {msg}");
    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn request_token(headers: &HeaderMap, query_token: Option<&str>) -> Option<String> {
    if let Some(v) = headers.get("x-auth-token").and_then(|v| v.to_str().ok()) {
        if !v.trim().is_empty() {
            return Some(v.trim().to_string());
        }
    }
    if let Some(v) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(rest) = v.strip_prefix("Bearer ") {
            if !rest.trim().is_empty() {
                return Some(rest.trim().to_string());
            }
        }
    }
    query_token.map(|s| s.to_string())
}

fn optional_user(state: &AppState, headers: &HeaderMap, query_token: Option<&str>) -> Option<User> {
    let token = request_token(headers, query_token)?;
    let hash = crypto::sha256_hex(token.as_bytes());
    state.db.user_by_session(&hash).ok().flatten()
}

fn require_user(state: &AppState, headers: &HeaderMap, query_token: Option<&str>) -> ApiResult<User> {
    optional_user(state, headers, query_token).ok_or_else(unauthorized)
}

fn require_admin(state: &AppState, headers: &HeaderMap) -> ApiResult<User> {
    let user = require_user(state, headers, None)?;
    if user.role != "admin" {
        return Err(forbidden("Administrator access is required"));
    }
    Ok(user)
}

fn create_session(db: &Db, user_id: i64) -> Result<String, String> {
    let token = crypto::b64(&crypto::random_bytes(32));
    let hash = crypto::sha256_hex(token.as_bytes());
    let expires = (Utc::now() + Duration::days(7)).to_rfc3339();
    db.create_session(user_id, &hash, &expires)?;
    Ok(token)
}

fn validate_username(value: &str) -> Result<String, String> {
    let v = value.trim();
    if !(3..=32).contains(&v.len())
        || !v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        return Err("Username must be 3–32 characters using letters, numbers, dot, dash or underscore".to_string());
    }
    Ok(v.to_string())
}

fn validate_password(value: &str) -> Result<(), String> {
    if !(8..=128).contains(&value.chars().count()) {
        return Err("Password must be between 8 and 128 characters".to_string());
    }
    Ok(())
}

fn clean_display_name(value: &str) -> Result<String, String> {
    let v = value.trim();
    if v.is_empty() || v.chars().count() > 60 || v.chars().any(|c| c.is_control()) {
        return Err("Please enter a valid display name (1–60 characters)".to_string());
    }
    Ok(v.to_string())
}

fn clean_filename(value: &str) -> Result<String, String> {
    let v = value.trim();
    if v.is_empty()
        || v.chars().count() > 255
        || v.contains('/')
        || v.contains('\\')
        || v.chars().any(|c| c.is_control())
        || v == "."
        || v == ".."
    {
        return Err("Invalid filename".to_string());
    }
    Ok(v.to_string())
}

fn verify_indexed_path(state: &AppState, path: &str) -> ApiResult<PathBuf> {
    let p = Path::new(path).canonicalize().map_err(|_| not_found())?;
    let roots = state.db.folder_roots().map_err(server_error)?;
    for root in roots {
        if let Ok(root) = Path::new(&root).canonicalize() {
            if p.starts_with(&root) && p.is_file() {
                return Ok(p);
            }
        }
    }
    Err(forbidden("File is outside the indexed folders"))
}

async fn local_guard(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let allowed_host = host == "127.0.0.1"
        || host.starts_with("127.0.0.1:")
        || host == "localhost"
        || host.starts_with("localhost:")
        || host == "[::1]"
        || host.starts_with("[::1]:");
    if !allowed_host {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Invalid Host header" }))).into_response();
    }
    if req.method() != Method::GET && req.method() != Method::HEAD {
        if let Some(origin) = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
            if !origin.eq_ignore_ascii_case(&format!("http://{host}")) {
                return ApiError::new(StatusCode::FORBIDDEN, "Cross-origin request blocked").into_response();
            }
        }
    }
    let path = req.uri().path();
    if path.starts_with("/api/") && path != "/api/health" {
        let ok = cookie_value(req.headers(), "ifile_session")
            .map(|c| c == *state.api_cookie)
            .unwrap_or(false);
        if !ok {
            return ApiError::new(
                StatusCode::FORBIDDEN,
                "Local API access is only available from the IntelliFile app",
            )
            .into_response();
        }
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    if !h.contains_key(header::CONTENT_SECURITY_POLICY) {
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; font-src 'self' data:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'; form-action 'self'",
            ),
        );
    }
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=(), usb=()"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn serve_index(state: &AppState) -> Response {
    match Assets::get("index.html") {
        Some(content) => {
            let cookie = format!("ifile_session={}; HttpOnly; SameSite=Strict; Path=/", state.api_cookie);
            let mut res = Html(String::from_utf8_lossy(&content.data).to_string()).into_response();
            if let Ok(v) = HeaderValue::from_str(&cookie) {
                res.headers_mut().insert(header::SET_COOKIE, v);
            }
            res
        }
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            Html("<h1>IntelliFile UI is not built</h1><p>Run trunk build --release in ui/ then rebuild the server.</p>"),
        )
            .into_response(),
    }
}

async fn serve_asset(path: &str) -> Response {
    if path.is_empty() || path.contains("..") {
        return not_found().into_response();
    }
    match Assets::get(path) {
        Some(content) => {
            let mime = if path.ends_with(".wasm") {
                "application/wasm".to_string()
            } else {
                mime_guess::from_path(path).first_or_octet_stream().to_string()
            };
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime)
                .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                .body(Body::from(content.data.into_owned()))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        None => not_found().into_response(),
    }
}

async fn spa(State(state): State<AppState>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") {
        return not_found().into_response();
    }
    if path.is_empty() {
        return serve_index(&state);
    }
    if Assets::get(path).is_some() {
        serve_asset(path).await
    } else if !path.contains('.') {
        serve_index(&state)
    } else {
        not_found().into_response()
    }
}

async fn root(State(state): State<AppState>) -> Response {
    serve_index(&state)
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "name": "IntelliFile",
        "version": env!("CARGO_PKG_VERSION"),
        "engine": "rust",
        "offline": true
    }))
}

#[derive(Deserialize)]
struct RegisterReq {
    username: String,
    display_name: Option<String>,
    password: String,
}

async fn register(State(state): State<AppState>, Json(req): Json<RegisterReq>) -> ApiResult<Json<Value>> {
    let username = validate_username(&req.username).map_err(bad)?;
    let password = req.password;
    validate_password(&password).map_err(bad)?;
    let display = clean_display_name(req.display_name.as_deref().unwrap_or(&username)).map_err(bad)?;
    let hash = crypto::hash_password(&password).map_err(server_error)?;
    let user = state.db.register(&username, &display, &hash).map_err(bad)?;
    let token = create_session(&state.db, user.id).map_err(server_error)?;
    state.db.audit(Some(user.id), "register", &user.username, &format!("role={}", user.role));
    let privacy_required = !state.db.has_accepted_policy(user.id, crypto::POLICY_VERSION).unwrap_or(true);
    Ok(Json(json!({ "token": token, "user": user, "privacy_required": privacy_required })))
}

#[derive(Deserialize)]
struct LoginReq {
    username: String,
    password: String,
}

async fn login(State(state): State<AppState>, Json(req): Json<LoginReq>) -> ApiResult<Json<Value>> {
    let username = req.username.trim();
    if username.is_empty() || req.password.is_empty() {
        return Err(bad("Enter your username and password"));
    }
    let account = state
        .db
        .auth_account(username)
        .map_err(server_error)?
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Invalid username or password"))?;
    let (user, hash, failed, locked_until) = account;
    if let Some(until) = locked_until {
        if let Ok(t) = chrono::DateTime::parse_from_rfc3339(&until) {
            if t.with_timezone(&Utc) > Utc::now() {
                let secs = (t.with_timezone(&Utc) - Utc::now()).num_seconds().max(1);
                return Err(too_many(format!("Too many attempts. Try again in {secs} seconds.")));
            }
        }
    }
    if !crypto::verify_password(&req.password, &hash) {
        if failed + 1 >= 5 {
            let unlock = (Utc::now() + Duration::seconds(60)).to_rfc3339();
            let _ = state.db.record_login_failure(user.id, 0, Some(&unlock));
            state.db.audit(Some(user.id), "login_locked", &user.username, "5 failed attempts");
            return Err(too_many("Too many failed attempts. Sign-in is locked for 60 seconds."));
        }
        let _ = state.db.record_login_failure(user.id, failed + 1, None);
        state.db.audit(Some(user.id), "login_failed", &user.username, "");
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "Invalid username or password"));
    }
    let _ = state.db.clear_login_failure(user.id);
    let token = create_session(&state.db, user.id).map_err(server_error)?;
    state.db.audit(Some(user.id), "login", &user.username, "");
    let privacy_required = !state.db.has_accepted_policy(user.id, crypto::POLICY_VERSION).unwrap_or(true);
    Ok(Json(json!({ "token": token, "user": user, "privacy_required": privacy_required })))
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    if let Some(token) = request_token(&headers, None) {
        if let Ok(Some(user)) = state.db.user_by_session(&crypto::sha256_hex(token.as_bytes())) {
            state.db.audit(Some(user.id), "logout", &user.username, "");
        }
        state.db.delete_session(&crypto::sha256_hex(token.as_bytes()));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let privacy_required = !state.db.has_accepted_policy(user.id, crypto::POLICY_VERSION).map_err(server_error)?;
    Ok(Json(json!({ "user": user, "privacy_required": privacy_required, "policy_version": crypto::POLICY_VERSION })))
}

#[derive(Deserialize)]
struct ChangePasswordReq {
    current_password: String,
    new_password: String,
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordReq>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    validate_password(&req.new_password).map_err(bad)?;
    let account = state.db.auth_account(&user.username).map_err(server_error)?.ok_or_else(not_found)?;
    if !crypto::verify_password(&req.current_password, &account.1) {
        return Err(bad("Current password is incorrect"));
    }
    let hash = crypto::hash_password(&req.new_password).map_err(server_error)?;
    state.db.update_password(user.id, &hash).map_err(server_error)?;
    state.db.delete_user_sessions(user.id);
    let token = create_session(&state.db, user.id).map_err(server_error)?;
    state.db.audit(Some(user.id), "password_changed", &user.username, "all sessions revoked");
    Ok(Json(json!({ "ok": true, "token": token })))
}

async fn privacy_policy(State(state): State<AppState>, headers: HeaderMap) -> Json<Value> {
    let user = optional_user(&state, &headers, None);
    let acceptances = user
        .as_ref()
        .and_then(|u| state.db.privacy_acceptances(u.id).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|(version, at)| json!({ "version": version, "accepted_at": at }))
        .collect::<Vec<_>>();
    Json(json!({
        "version": crypto::POLICY_VERSION,
        "title": "IntelliFile Local Privacy Promise",
        "summary": "IntelliFile is a fully offline file intelligence tool. Your files, search index, account, vault and audit history never leave this computer.",
        "sections": [
            { "title": "Offline by design", "body": "There are no telemetry calls, cloud sync, remote map tiles, analytics or crash reporting. The application listens only on 127.0.0.1." },
            { "title": "Your files stay yours", "body": "Indexing reads filenames, metadata and extracted text only from folders you explicitly add. File contents are stored in your local SQLite index to power instant search." },
            { "title": "Accounts and sessions", "body": "Passwords are hashed with Argon2id. Sessions use random 256-bit tokens stored only as SHA-256 hashes and expire after 7 days. Five failed attempts trigger a 60-second lockout." },
            { "title": "Vault encryption", "body": "Vault items use AES-256-GCM with a random file key. The file key is wrapped with PBKDF2-HMAC-SHA256 (600,000 iterations) using your vault password. Share exports decrypt locally in your browser." },
            { "title": "Audit and control", "body": "Security-relevant actions are recorded in a local audit log. You can remove folders, delete vault items and reset the local index at any time." }
        ],
        "acceptances": acceptances
    }))
}

#[derive(Deserialize)]
struct PrivacyAcceptReq {
    version: String,
}

async fn privacy_accept(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PrivacyAcceptReq>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    if req.version != crypto::POLICY_VERSION {
        return Err(bad("Unknown privacy policy version"));
    }
    state.db.accept_policy(user.id, &req.version).map_err(server_error)?;
    Ok(Json(json!({ "ok": true, "version": req.version })))
}

async fn privacy_acceptances(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let list = state.db.privacy_acceptances(user.id).map_err(server_error)?;
    Ok(Json(json!({
        "acceptances": list.into_iter().map(|(v, a)| json!({ "version": v, "accepted_at": a })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
struct VaultEncryptReq {
    filename: String,
    password: String,
    data_base64: String,
}

async fn vault_encrypt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<VaultEncryptReq>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let filename = clean_filename(&req.filename).map_err(bad)?;
    validate_password(&req.password).map_err(bad)?;
    let bytes = crypto::b64_decode(&req.data_base64).map_err(bad)?;
    if bytes.len() > 512 * 1024 * 1024 {
        return Err(ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "Vault items are limited to 512 MB"));
    }
    let (blob, key) = crypto::vault_encrypt(&bytes, &req.password).map_err(server_error)?;
    let uid = uuid::Uuid::new_v4().to_string();
    let share = crypto::vault_share_html(&filename, &uid, &blob);
    let mime = mime_guess::from_path(&filename).first_or_octet_stream().to_string();
    state
        .db
        .vault_insert(&uid, user.id, &filename, &mime, bytes.len() as i64, &blob, &share)
        .map_err(server_error)?;
    state.db.audit(Some(user.id), "vault_encrypt", &filename, &format!("bytes={}", bytes.len()));
    let item = VaultItem {
        id: 0,
        vault_uid: uid,
        filename,
        mime,
        size: bytes.len() as i64,
        created_at: db::now_iso(),
        has_share: true,
    };
    Ok(Json(json!({ "item": item, "decryption_key": key })))
}

async fn vault_list(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let items = state.db.vault_list(user.id).map_err(server_error)?;
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
struct VaultDecryptReq {
    vault_uid: String,
    password: String,
    decryption_key: String,
}

async fn vault_decrypt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<VaultDecryptReq>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let item = state
        .db
        .vault_get(user.id, &req.vault_uid)
        .map_err(server_error)?
        .ok_or_else(not_found)?;
    let plain = crypto::vault_decrypt(&item.2, &req.password, &req.decryption_key).map_err(bad)?;
    state.db.audit(Some(user.id), "vault_decrypt", &item.0, &format!("bytes={}", plain.len()));
    Ok(Json(json!({
        "filename": item.0,
        "mime": item.1,
        "data_base64": B64.encode(&plain)
    })))
}

async fn vault_share(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(uid): AxPath<String>,
) -> ApiResult<Response> {
    let user = require_user(&state, &headers, None)?;
    let item = state
        .db
        .vault_get(user.id, &uid)
        .map_err(server_error)?
        .ok_or_else(not_found)?;
    let share = item.3.ok_or_else(not_found)?;
    state.db.audit(Some(user.id), "vault_share_export", &uid, "");
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'",
        )
        .body(Body::from(share))
        .map_err(server_error)?)
}

async fn vault_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(uid): AxPath<String>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let deleted = state.db.vault_delete(user.id, &uid).map_err(server_error)?;
    if !deleted {
        return Err(not_found());
    }
    state.db.audit(Some(user.id), "vault_delete", &uid, "");
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct FolderReq {
    path: String,
}

async fn folders_list(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let _user = require_user(&state, &headers, None)?;
    let folders = state.db.list_folders().map_err(server_error)?;
    Ok(Json(json!({ "folders": folders })))
}

async fn history_add_folder(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<FolderReq>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let raw = req.path.trim();
    if raw.is_empty() || raw.len() > 4096 {
        return Err(bad("Enter a folder path"));
    }
    let canon = Path::new(raw).canonicalize().map_err(|_| bad("That folder does not exist"))?;
    if !canon.is_dir() {
        return Err(bad("That path is not a folder"));
    }
    let path_string = canon.to_string_lossy().to_string();
    let folder = state.db.add_folder(&path_string).map_err(server_error)?;
    let fid = folder.id;
    let db = state.db.clone();
    let root_path = canon.clone();
    let uid = user.id;
    let scan = tokio::task::spawn_blocking(move || scanner::scan_folder(&db, fid, &root_path, uid))
        .await
        .map_err(server_error)?
        .map_err(bad)?;
    let folder = state
        .db
        .list_folders()
        .map_err(server_error)?
        .into_iter()
        .find(|f| f.id == fid)
        .unwrap_or(folder);
    Ok(Json(json!({ "folder": folder, "scan": scan })))
}

async fn folder_rescan(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let (_fid, root) = state.db.folder_by_id(id).map_err(server_error)?.ok_or_else(not_found)?;
    let db = state.db.clone();
    let uid = user.id;
    let root_path = PathBuf::from(&root);
    let scan = tokio::task::spawn_blocking(move || scanner::scan_folder(&db, id, &root_path, uid))
        .await
        .map_err(server_error)?
        .map_err(bad)?;
    Ok(Json(json!({ "scan": scan })))
}

async fn folder_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let removed = state.db.remove_folder(id).map_err(server_error)?;
    if !removed {
        return Err(not_found());
    }
    state.db.audit(Some(user.id), "folder_remove", &id.to_string(), "records only; files on disk untouched");
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    category: Option<String>,
    sort: Option<String>,
    limit: Option<i64>,
}

async fn files_search(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let q = query.q.unwrap_or_default();
    if q.chars().count() > 300 {
        return Err(bad("Search query is too long"));
    }
    let category = query.category.unwrap_or_else(|| "ALL".to_string()).to_uppercase();
    if !matches!(category.as_str(), "ALL" | "DOCUMENT" | "IMAGE" | "VIDEO" | "AUDIO" | "CODE" | "ARCHIVE" | "OTHER") {
        return Err(bad("Unknown file category"));
    }
    let sort = query.sort.unwrap_or_else(|| "relevance".to_string());
    if !matches!(sort.as_str(), "relevance" | "date_desc" | "date_asc" | "size_desc" | "size_asc" | "name_asc") {
        return Err(bad("Unknown sort order"));
    }
    let limit = query.limit.unwrap_or(80);
    let files = state.db.search_files(user.id, &q, &category, &sort, limit).map_err(server_error)?;
    Ok(Json(json!({ "files": files, "query": q, "category": category })))
}

async fn file_preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let _user = require_user(&state, &headers, query.get("token").map(|s| s.as_str()))?;
    let file = state.db.file_by_id(id).map_err(server_error)?.ok_or_else(not_found)?;
    if !file.is_image {
        return Err(bad("Only image previews are available"));
    }
    let ext = file.extension.to_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "avif" | "tif" | "tiff") {
        return Err(bad("Unsupported preview format"));
    }
    let path = verify_indexed_path(&state, &file.path)?;
    let meta = std::fs::metadata(&path).map_err(|_| not_found())?;
    if meta.len() > 32 * 1024 * 1024 {
        return Err(ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "Image is too large to preview"));
    }
    let bytes = std::fs::read(&path).map_err(|_| not_found())?;
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        _ => "image/tiff",
    };
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_DISPOSITION, "inline")
        .header(header::CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox")
        .header(header::CACHE_CONTROL, "private, max-age=60")
        .body(Body::from(bytes))
        .map_err(server_error)?)
}

async fn file_open(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let file = state.db.file_by_id(id).map_err(server_error)?.ok_or_else(not_found)?;
    let path = verify_indexed_path(&state, &file.path)?;
    open::that(&path).map_err(|e| bad(format!("Could not open file: {e}")))?;
    state.db.audit(Some(user.id), "file_open", &file.path, "");
    Ok(Json(json!({ "ok": true })))
}

async fn file_reveal(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let file = state.db.file_by_id(id).map_err(server_error)?.ok_or_else(not_found)?;
    let path = verify_indexed_path(&state, &file.path)?;
    let parent = path.parent().ok_or_else(not_found)?;
    open::that(parent).map_err(|e| bad(format!("Could not open folder: {e}")))?;
    state.db.audit(Some(user.id), "file_reveal", &file.path, "");
    Ok(Json(json!({ "ok": true })))
}

async fn file_delete_record(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let removed = state.db.delete_file_record(id).map_err(server_error)?;
    if !removed {
        return Err(not_found());
    }
    state.db.audit(Some(user.id), "file_unindex", &id.to_string(), "file on disk untouched");
    Ok(Json(json!({ "ok": true })))
}

async fn storage_stats(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let _user = require_user(&state, &headers, None)?;
    let stats = state.db.storage_stats().map_err(server_error)?;
    Ok(Json(json!({ "stats": stats })))
}

async fn search_history(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let history = state.db.search_history(user.id).map_err(server_error)?;
    Ok(Json(json!({ "history": history })))
}

async fn search_history_clear(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    state.db.clear_search_history(user.id).map_err(server_error)?;
    state.db.audit(Some(user.id), "search_history_clear", "", "");
    Ok(Json(json!({ "ok": true })))
}

async fn saved_search_list(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let items = state.db.list_saved_searches(user.id).map_err(server_error)?;
    Ok(Json(json!({ "saved": items })))
}

#[derive(Deserialize)]
struct SavedSearchReq {
    name: String,
    query: String,
}

async fn saved_search_add(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SavedSearchReq>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let name = req.name.trim();
    let query = req.query.trim();
    if name.is_empty() || name.chars().count() > 60 || query.is_empty() || query.chars().count() > 300 {
        return Err(bad("Saved search needs a name and query (max 60/300 characters)"));
    }
    let saved = state.db.add_saved_search(user.id, name, query).map_err(bad)?;
    state.db.audit(Some(user.id), "saved_search_add", name, query);
    Ok(Json(json!({ "saved": saved })))
}

async fn saved_search_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let removed = state.db.delete_saved_search(user.id, id).map_err(server_error)?;
    if !removed {
        return Err(not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

async fn users_list(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let _admin = require_admin(&state, &headers)?;
    let users = state.db.list_users().map_err(server_error)?;
    Ok(Json(json!({ "users": users })))
}

#[derive(Deserialize)]
struct AuditQuery {
    limit: Option<i64>,
}

async fn audit_list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuditQuery>,
) -> ApiResult<Json<Value>> {
    let user = require_user(&state, &headers, None)?;
    let filter = if user.role == "admin" { None } else { Some(user.id) };
    let entries = state.db.audit_list(filter, query.limit.unwrap_or(100)).map_err(server_error)?;
    Ok(Json(json!({ "entries": entries })))
}

async fn system_health(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let _user = require_user(&state, &headers, None)?;
    let dbh = state.db.db_health().map_err(server_error)?;
    Ok(Json(json!({
        "app": { "name": "IntelliFile", "version": env!("CARGO_PKG_VERSION"), "engine": "rust" },
        "database": dbh,
        "security": {
            "csp": true, "host_guard": true, "local_api_cookie": true,
            "password_hashing": "Argon2id", "session_tokens": "SHA-256 hashed, 7 day expiry",
            "login_rate_limit": "5 failures / 60s lockout", "vault": "AES-256-GCM + PBKDF2-SHA256 600k"
        }
    })))
}

async fn system_maintenance(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let admin = require_admin(&state, &headers)?;
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.maintenance()).await.map_err(server_error)?.map_err(server_error)?;
    state.db.audit(Some(admin.id), "database_maintenance", "", "PRAGMA optimize; ANALYZE; VACUUM");
    Ok(Json(json!({ "ok": true })))
}

#[tokio::main]
async fn main() {
    let db = match Db::open() {
        Ok(db) => Arc::new(db),
        Err(e) => {
            eprintln!("Failed to open database: {e}");
            std::process::exit(1);
        }
    };
    let port: u16 = std::env::var("INTELLIFILE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8765);
    let state = AppState {
        db,
        api_cookie: Arc::new(hex::encode(crypto::random_bytes(24))),
    };
    let ui_routes = Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/me", get(me))
        .route("/api/auth/change-password", post(change_password))
        .route("/api/privacy/policy", get(privacy_policy))
        .route("/api/privacy/accept", post(privacy_accept))
        .route("/api/privacy/acceptances", get(privacy_acceptances))
        .route("/api/vault", get(vault_list))
        .route("/api/vault/encrypt", post(vault_encrypt))
        .route("/api/vault/decrypt", post(vault_decrypt))
        .route("/api/vault/{uid}", delete(vault_delete))
        .route("/api/vault/{uid}/share", get(vault_share))
        .route("/api/folders", get(folders_list).post(history_add_folder))
        .route("/api/folders/{id}", delete(folder_delete))
        .route("/api/folders/{id}/rescan", post(folder_rescan))
        .route("/api/files/search", get(files_search))
        .route("/api/files/{id}", delete(file_delete_record))
        .route("/api/files/{id}/preview", get(file_preview))
        .route("/api/files/{id}/open", post(file_open))
        .route("/api/files/{id}/reveal", post(file_reveal))
        .route("/api/storage", get(storage_stats))
        .route("/api/history", get(search_history).delete(search_history_clear))
        .route("/api/saved-searches", get(saved_search_list).post(saved_search_add))
        .route("/api/saved-searches/{id}", delete(saved_search_delete))
        .route("/api/users", get(users_list))
        .route("/api/audit", get(audit_list))
        .route("/api/system/health", get(system_health))
        .route("/api/system/maintenance", post(system_maintenance))
        .fallback(spa);
    let app = Router::new()
        .route("/", get(root))
        .merge(ui_routes)
        .layer(DefaultBodyLimit::max(760 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(state.clone(), local_guard))
        .with_state(state.clone());

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Could not start IntelliFile on http://127.0.0.1:{port}: {e}");
            std::process::exit(1);
        }
    };
    let url = format!("http://127.0.0.1:{port}");
    println!("IntelliFile {} (Rust engine) is running at {url}", env!("CARGO_PKG_VERSION"));
    println!("Data folder: {}", state.db.data_dir.display());
    if std::env::var("INTELLIFILE_NO_BROWSER").is_err() {
        let url_clone = url.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(350));
            let _ = open::that(&url_clone);
        });
    }
    if let Err(e) = axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await {
        eprintln!("Server error: {e}");
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
