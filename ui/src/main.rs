mod api;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use gloo_timers::callback::Timeout;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Event, HtmlInputElement, HtmlSelectElement, KeyboardEvent, SubmitEvent};
use yew::prelude::*;

#[derive(Clone, PartialEq, Deserialize, Serialize)]
struct User {
    id: i64,
    username: String,
    display_name: String,
    role: String,
    created_at: String,
}

#[derive(Clone, PartialEq, Deserialize)]
struct FileRec {
    id: i64,
    folder_id: i64,
    path: String,
    filename: String,
    extension: String,
    size: i64,
    modified: i64,
    indexed_at: String,
    category: String,
    is_image: bool,
    snippet: String,
}

#[derive(Clone, PartialEq, Deserialize)]
struct FolderInfo {
    id: i64,
    path: String,
    added_at: String,
    file_count: i64,
}

#[derive(Clone, PartialEq, Deserialize)]
struct VaultItem {
    id: i64,
    vault_uid: String,
    filename: String,
    mime: String,
    size: i64,
    created_at: String,
    has_share: bool,
}

#[derive(Clone, PartialEq, Deserialize)]
struct CategoryStat {
    category: String,
    count: i64,
    total_size: i64,
}

#[derive(Clone, PartialEq, Deserialize)]
struct StorageStats {
    total_files: i64,
    total_size: i64,
    categories: Vec<CategoryStat>,
    folders: i64,
}

#[derive(Clone, PartialEq, Deserialize)]
struct AuditEntry {
    id: i64,
    user_id: Option<i64>,
    username: String,
    action: String,
    target: String,
    detail: String,
    created_at: String,
}

#[derive(Clone, PartialEq, Deserialize)]
struct SavedSearch {
    id: i64,
    name: String,
    query: String,
}

#[derive(Clone, PartialEq, Deserialize)]
struct HistoryItem {
    id: i64,
    query: String,
}

fn win() -> Option<web_sys::Window> {
    web_sys::window()
}

fn storage_get(key: &str) -> Option<String> {
    win()?.local_storage().ok()??.get_item(key).ok()?
}

fn storage_set(key: &str, value: &str) {
    if let Some(storage) = win().and_then(|w| w.local_storage().ok()).flatten() {
        let _ = storage.set_item(key, value);
    }
}

fn storage_remove(key: &str) {
    if let Some(storage) = win().and_then(|w| w.local_storage().ok()).flatten() {
        let _ = storage.remove_item(key);
    }
}

fn human_size(n: i64) -> String {
    let mut size = n.max(0) as f64;
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut idx = 0usize;
    while size >= 1024.0 && idx < units.len() - 1 {
        size /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} B", size as i64)
    } else {
        format!("{:.1} {}", size, units[idx])
    }
}

fn short_date(value: &str) -> String {
    value.chars().take(10).collect()
}

fn date_from_unix(secs: i64) -> String {
    let d = js_sys::Date::new(&JsValue::from_f64((secs as f64) * 1000.0));
    d.to_iso_string().as_string().unwrap_or_default().chars().take(10).collect()
}

fn ext_label(ext: &str, filename: &str) -> String {
    if !ext.is_empty() {
        ext.to_uppercase().chars().take(5).collect()
    } else {
        filename.chars().next().unwrap_or('?').to_string().to_uppercase()
    }
}

fn copy_text(text: &str) {
    if let Some(win) = win() {
        let _ = win.navigator().clipboard().write_text(text);
    }
}

fn trigger_download(name: &str, mime: &str, bytes: &[u8]) {
    let Some(win) = win() else { return };
    let Some(doc) = win.document() else { return };
    let arr = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&arr);
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence_and_options(parts.as_ref(), &bag) else { return };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
    let Ok(el) = doc.create_element("a") else { return };
    if let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
        a.set_href(&url);
        a.set_download(name);
        if let Some(body) = doc.body() {
            let _ = body.append_child(&a);
            a.click();
            a.remove();
        }
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn icon(name: &str) -> Html {
    let inner = match name {
        "search" => r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>"#,
        "folder" => r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#,
        "image" => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="m21 15-5-5L5 20"/>"#,
        "vault" => r#"<rect x="4" y="10" width="16" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/><circle cx="12" cy="15" r="1"/>"#,
        "storage" => r#"<ellipse cx="12" cy="6" rx="8" ry="3"/><path d="M4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6"/><path d="M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6"/>"#,
        "activity" => r#"<path d="M3 12h4l2.5-7 4 14 2.5-7h5"/>"#,
        "settings" => r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#,
        "logout" => r#"<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><path d="m16 17 5-5-5-5"/><path d="M21 12H9"/>"#,
        "plus" => r#"<path d="M12 5v14M5 12h14"/>"#,
        "upload" => r#"<path d="M12 16V4m0 0L7 9m5-5 5 5"/><path d="M4 16v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3"/>"#,
        "copy" => r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/>"#,
        "trash" => r#"<path d="M3 6h18M8 6V4h8v2m-9 0 1 14h8l1-14"/>"#,
        "refresh" => r#"<path d="M20 11a8 8 0 0 0-14.9-3M4 4v4h4"/><path d="M4 13a8 8 0 0 0 14.9 3M20 20v-4h-4"/>"#,
        "open" => r#"<path d="M14 3h7v7M10 14 21 3"/><path d="M21 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5"/>"#,
        "shield" => r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/>"#,
        "file" => r#"<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/>"#,
        "check" => r#"<path d="m5 12 4 4L19 6"/>"#,
        "lock" => r#"<rect x="4" y="10" width="16" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>"#,
        "key" => r#"<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9m-3 3 3 3"/>"#,
        "close" => r#"<path d="M18 6 6 18M6 6l12 12"/>"#,
        "grid" => r#"<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>"#,
        "history" => r#"<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l3 2"/>"#,
        "download" => r#"<path d="M12 4v12m0 0 5-5m-5 5-5-5"/><path d="M4 18v1a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-1"/>"#,
        _ => r#"<circle cx="12" cy="12" r="9"/>"#,
    };
    html! {
        <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"
             stroke-linecap="round" stroke-linejoin="round">
            { Html::from_html_unchecked(AttrValue::from(inner)) }
        </svg>
    }
}

fn shell_splash() -> Html {
    html! {
        <div class="splash">
            <div class="brand-mark big">{ icon("shield") }</div>
            <div class="splash-title">{"IntelliFile"}</div>
            <div class="splash-sub">{"Private file intelligence · loading locally"}</div>
            <div class="spinner"></div>
        </div>
    }
}

#[function_component(App)]
pub fn app() -> Html {
    let token = use_state(|| storage_get("ifile_token"));
    let user = use_state(|| None::<User>);
    let privacy_required = use_state(|| false);
    let loading = use_state(|| true);

    {
        let token_set = token.clone();
        let user_set = user.clone();
        let privacy_set = privacy_required.clone();
        let loading_set = loading.clone();
        use_effect_with((*token).clone(), move |dep| {
            let current = dep.clone();
            if let Some(t) = current {
                loading_set.set(true);
                spawn_local(async move {
                    match api::get("/api/auth/me", Some(&t)).await {
                        Ok(v) => {
                            if let Ok(u) = serde_json::from_value::<User>(v["user"].clone()) {
                                let pr = v["privacy_required"].as_bool().unwrap_or(false);
                                user_set.set(Some(u));
                                privacy_set.set(pr);
                            } else {
                                storage_remove("ifile_token");
                                token_set.set(None);
                                user_set.set(None);
                            }
                        }
                        Err(_) => {
                            storage_remove("ifile_token");
                            token_set.set(None);
                            user_set.set(None);
                        }
                    }
                    loading_set.set(false);
                });
            } else {
                user_set.set(None);
                loading_set.set(false);
            }
            || ()
        });
    }

    if *loading {
        return shell_splash();
    }

    let on_auth = {
        let token_set = token.clone();
        let user_set = user.clone();
        let privacy_set = privacy_required.clone();
        Callback::from(move |(t, u, pr): (String, User, bool)| {
            storage_set("ifile_token", &t);
            token_set.set(Some(t));
            user_set.set(Some(u));
            privacy_set.set(pr);
        })
    };

    let Some(tok) = (*token).clone() else {
        return html! { <LoginPage on_auth={on_auth} /> };
    };
    let Some(current_user) = (*user).clone() else {
        return html! { <LoginPage on_auth={on_auth} /> };
    };

    if *privacy_required {
        let token_for_accept = tok.clone();
        let privacy_set = privacy_required.clone();
        let on_accepted = Callback::from(move |_| {
            let _ = token_for_accept;
            privacy_set.set(false);
        });
        return html! { <PrivacyPage token={tok} on_accepted={on_accepted} /> };
    }

    let on_logout = {
        let token_set = token.clone();
        let user_set = user.clone();
        let current = tok.clone();
        Callback::from(move |_| {
            let t = current.clone();
            spawn_local(async move {
                let _ = api::post("/api/auth/logout", Some(&t), json!({})).await;
            });
            storage_remove("ifile_token");
            token_set.set(None);
            user_set.set(None);
        })
    };

    let on_new_token = {
        let token_set = token.clone();
        Callback::from(move |t: String| {
            storage_set("ifile_token", &t);
            token_set.set(Some(t));
        })
    };

    html! {
        <Shell user={current_user} token={tok} on_logout={on_logout} on_new_token={on_new_token} />
    }
}

#[derive(Properties, PartialEq)]
struct LoginProps {
    on_auth: Callback<(String, User, bool)>,
}

#[function_component(LoginPage)]
fn login_page(props: &LoginProps) -> Html {
    let create = use_state(|| false);
    let username = use_state(String::new);
    let display_name = use_state(String::new);
    let password = use_state(String::new);
    let confirm = use_state(String::new);
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);

    let toggle = {
        let create = create.clone();
        let error = error.clone();
        Callback::from(move |_| {
            create.set(!*create);
            error.set(None);
        })
    };

    let on_submit = {
        let create = create.clone();
        let username = username.clone();
        let display_name = display_name.clone();
        let password = password.clone();
        let confirm = confirm.clone();
        let busy = busy.clone();
        let error = error.clone();
        let on_auth = props.on_auth.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            if *busy {
                return;
            }
            let uname = (*username).trim().to_string();
            let pw = (*password).clone();
            if uname.is_empty() || pw.is_empty() {
                error.set(Some("Enter your username and password.".to_string()));
                return;
            }
            if *create {
                if pw.chars().count() < 8 {
                    error.set(Some("Password must be at least 8 characters.".to_string()));
                    return;
                }
                if pw != *confirm {
                    error.set(Some("Passwords do not match.".to_string()));
                    return;
                }
            }
            let is_create = *create;
            let display = (*display_name).trim().to_string();
            let busy = busy.clone();
            let error = error.clone();
            let on_auth = on_auth.clone();
            busy.set(true);
            error.set(None);
            spawn_local(async move {
                let path = if is_create { "/api/auth/register" } else { "/api/auth/login" };
                let body = if is_create {
                    let mut b = json!({ "username": uname, "password": pw });
                    if !display.is_empty() {
                        b["display_name"] = json!(display);
                    }
                    b
                } else {
                    json!({ "username": uname, "password": pw })
                };
                match api::post(path, None, body).await {
                    Ok(v) => {
                        let token = v["token"].as_str().unwrap_or_default().to_string();
                        let user: Result<User, _> = serde_json::from_value(v["user"].clone());
                        match user {
                            Ok(u) => {
                                let pr = v["privacy_required"].as_bool().unwrap_or(false);
                                on_auth.emit((token, u, pr));
                            }
                            Err(_) => error.set(Some("Unexpected response from local server.".to_string())),
                        }
                    }
                    Err(msg) => error.set(Some(msg)),
                }
                busy.set(false);
            });
        })
    };

    html! {
        <div class="auth-page">
            <div class="auth-hero">
                <div class="hero-glow"></div>
                <div class="brand-row">
                    <div class="brand-mark">{ icon("shield") }</div>
                    <span class="brand-name">{"IntelliFile"}</span>
                    <span class="pill light">{"100% offline"}</span>
                </div>
                <h1>{ "Find anything." }<br />{ "Nothing leaves your PC." }</h1>
                <p class="hero-copy">
                    {"A private, lightning-fast file intelligence workspace. Index your folders, search inside documents, protect secrets in an encrypted vault, and keep every byte on this computer."}
                </p>
                <div class="hero-points">
                    <div class="hero-point">{ icon("search") }<div><strong>{"Full-text search"}</strong><span>{"Filenames, paths and document contents."}</span></div></div>
                    <div class="hero-point">{ icon("vault") }<div><strong>{"Encrypted vault"}</strong><span>{"AES-256-GCM with local-only share files."}</span></div></div>
                    <div class="hero-point">{ icon("shield") }<div><strong>{"Hardened local API"}</strong><span>{"Host guard, session cookie, audit log, CSP."}</span></div></div>
                </div>
                <div class="hero-foot">{"No cloud · No telemetry · No account servers"}</div>
            </div>
            <div class="auth-panel">
                <div class="auth-card">
                    <div class="eyebrow">{ if *create { "Create your local workspace" } else { "Welcome back" } }</div>
                    <h2>{ if *create { "Create account" } else { "Sign in" } }</h2>
                    <p class="muted">{ if *create { "The first account becomes the local administrator." } else { "This account exists only on this computer." } }</p>
                    <form onsubmit={on_submit}>
                        <label>{"Username"}</label>
                        <input class="input" autocomplete="username" placeholder="e.g. tarun"
                            value={(*username).clone()}
                            oninput={let s=username.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                        { if *create { html!{
                            <>
                                <label>{"Display name"}</label>
                                <input class="input" placeholder="How should we greet you?"
                                    value={(*display_name).clone()}
                                    oninput={let s=display_name.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                            </>
                        } } else { Html::default() } }
                        <label>{"Password"}</label>
                        <input class="input" type="password" autocomplete={if *create { "new-password" } else { "current-password" }}
                            placeholder={if *create { "At least 8 characters" } else { "Your password" }}
                            value={(*password).clone()}
                            oninput={let s=password.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                        { if *create { html!{
                            <>
                                <label>{"Confirm password"}</label>
                                <input class="input" type="password" autocomplete="new-password" placeholder="Repeat password"
                                    value={(*confirm).clone()}
                                    oninput={let s=confirm.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                            </>
                        } } else { Html::default() } }
                        { if let Some(err) = (*error).clone() { html!{ <div class="form-error">{ err }</div> } } else { Html::default() } }
                        <button class="btn primary full" type="submit" disabled={*busy}>
                            { if *busy { "Please wait…" } else if *create { "Create local account" } else { "Unlock IntelliFile" } }
                        </button>
                    </form>
                    <div class="auth-switch">
                        { if *create { "Already have a local account?" } else { "New to IntelliFile?" } }
                        <button type="button" class="link-btn" onclick={toggle}>{ if *create { "Sign in" } else { "Create one" } }</button>
                    </div>
                    <div class="secure-note">{ icon("lock") }<span>{"Argon2id password hashing · 7-day sessions · 5-attempt lockout"}</span></div>
                </div>
            </div>
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct PrivacyProps {
    token: String,
    on_accepted: Callback<()>,
}

#[function_component(PrivacyPage)]
fn privacy_page(props: &PrivacyProps) -> Html {
    let policy = use_state(|| None::<Value>);
    let checked = use_state(|| false);
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);

    {
        let token = props.token.clone();
        let policy = policy.clone();
        let error = error.clone();
        use_effect_with(token.clone(), move |_| {
            spawn_local(async move {
                match api::get("/api/privacy/policy", Some(&token)).await {
                    Ok(v) => policy.set(Some(v)),
                    Err(e) => error.set(Some(e)),
                }
            });
            || ()
        });
    }

    let version = (*policy)
        .as_ref()
        .and_then(|p| p["version"].as_str())
        .unwrap_or("2026.1")
        .to_string();
    let accept = {
        let token = props.token.clone();
        let checked = checked.clone();
        let busy = busy.clone();
        let error = error.clone();
        let on_accepted = props.on_accepted.clone();
        let version = version.clone();
        Callback::from(move |_| {
            if !*checked || *busy {
                return;
            }
            let token = token.clone();
            let busy = busy.clone();
            let error = error.clone();
            let on_accepted = on_accepted.clone();
            let version = version.clone();
            busy.set(true);
            spawn_local(async move {
                match api::post("/api/privacy/accept", Some(&token), json!({ "version": version })).await {
                    Ok(_) => on_accepted.emit(()),
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        })
    };

    let sections: Vec<(String, String)> = (*policy)
        .as_ref()
        .and_then(|p| p["sections"].as_array())
        .map(|arr| {
            arr.iter()
                .map(|s| {
                    (
                        s["title"].as_str().unwrap_or_default().to_string(),
                        s["body"].as_str().unwrap_or_default().to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    html! {
        <div class="privacy-page">
            <div class="privacy-card">
                <div class="brand-row dark">
                    <div class="brand-mark">{ icon("shield") }</div>
                    <span class="brand-name">{"IntelliFile"}</span>
                    <span class="pill">{"Policy "}{ version.clone() }</span>
                </div>
                <div class="eyebrow">{"Before we begin"}</div>
                <h1>{"Your files. Your computer. Your rules."}</h1>
                <p class="muted">
                    {"Please review how IntelliFile handles your data. Everything runs locally and no information is ever sent to a server."}
                </p>
                <div class="policy-list">
                    { for sections.iter().map(|(title, body)| html! {
                        <div class="policy-item">
                            <div class="policy-check">{ icon("check") }</div>
                            <div><strong>{ title }</strong><p>{ body }</p></div>
                        </div>
                    }) }
                </div>
                <label class="consent">
                    <input type="checkbox" checked={*checked}
                        onchange={let c=checked.clone(); Callback::from(move |e: Event| c.set(e.target_unchecked_into::<HtmlInputElement>().checked()))} />
                    <span>{"I understand and accept the local privacy policy for this workspace."}</span>
                </label>
                { if let Some(err) = (*error).clone() { html!{ <div class="form-error">{ err }</div> } } else { Html::default() } }
                <button class="btn primary full" disabled={!*checked || *busy} onclick={accept}>
                    { if *busy { "Saving…" } else { "Continue to IntelliFile" } }
                </button>
            </div>
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct ShellProps {
    user: User,
    token: String,
    on_logout: Callback<()>,
    on_new_token: Callback<String>,
}

#[function_component(Shell)]
fn shell(props: &ShellProps) -> Html {
    let view = use_state(|| "files".to_string());
    let query = use_state(String::new);
    let palette = use_state(|| false);
    let mobile = use_state(|| false);
    let toast = use_state(|| None::<(String, bool)>);

    let notify = {
        let toast = toast.clone();
        Callback::from(move |(msg, is_error): (String, bool)| {
            toast.set(Some((msg, is_error)));
            let t = toast.clone();
            let _ = Timeout::new(2600, move || t.set(None));
        })
    };

    let go = {
        let view = view.clone();
        let palette = palette.clone();
        let mobile = mobile.clone();
        Callback::from(move |key: &'static str| {
            view.set(key.to_string());
            palette.set(false);
            mobile.set(false);
        })
    };

    {
        let palette = palette.clone();
        let mobile = mobile.clone();
        use_effect_with((), move |_| {
            let cb = Closure::<dyn FnMut(KeyboardEvent)>::wrap(Box::new(move |e: KeyboardEvent| {
                if (e.ctrl_key() || e.meta_key()) && e.key().to_lowercase() == "k" {
                    e.prevent_default();
                    palette.set(!*palette);
                } else if e.key() == "Escape" {
                    palette.set(false);
                    mobile.set(false);
                }
            }));
            if let Some(w) = win() {
                let _ = w.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
            }
            move || {
                if let Some(w) = win() {
                    let _ = w.remove_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
                }
            }
        });
    }

    let search_submit = {
        let query = query.clone();
        let view = view.clone();
        let mobile = mobile.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            view.set("files".to_string());
            mobile.set(false);
            let _ = &query;
        })
    };

    let nav_item = |key: &'static str, label: &'static str, ico: &'static str| -> Html {
        let active = view.as_str() == key;
        let go = go.clone();
        html! {
            <button class={classes!("nav-item", active.then_some("active"))} onclick={Callback::from(move |_| go.emit(key))}>
                { icon(ico) }<span>{ label }</span>
            </button>
        }
    };

    let set_view = |key: &'static str| {
        let go = go.clone();
        Callback::from(move |_| go.emit(key))
    };

    let preview_content = match view.as_str() {
        "files" => html! {
            <FilesView token={props.token.clone()} query={(*query).clone()} on_query={let q=query.clone(); Callback::from(move |v: String| q.set(v))} on_toast={notify.clone()} />
        },
        "gallery" => html! { <GalleryView token={props.token.clone()} on_toast={notify.clone()} /> },
        "folders" => html! { <FoldersView token={props.token.clone()} on_toast={notify.clone()} /> },
        "vault" => html! { <VaultView token={props.token.clone()} on_toast={notify.clone()} /> },
        "storage" => html! { <StorageView token={props.token.clone()} on_toast={notify.clone()} /> },
        "activity" => html! { <ActivityView token={props.token.clone()} on_toast={notify.clone()} /> },
        "settings" => html! { <SettingsView token={props.token.clone()} user={props.user.clone()} on_token={props.on_new_token.clone()} on_toast={notify.clone()} /> },
        _ => html! { <FilesView token={props.token.clone()} query={(*query).clone()} on_query={let q=query.clone(); Callback::from(move |v: String| q.set(v))} on_toast={notify.clone()} /> },
    };

    let toast_html = match (*toast).clone() {
        Some((msg, err)) => html! { <div class={classes!("toast", err.then_some("error"))}>{ icon(if err { "close" } else { "check" }) }<span>{ msg }</span></div> },
        None => Html::default(),
    };

    html! {
        <div class="app-shell">
            <aside class={classes!("sidebar", mobile.then_some("open"))}>
                <div class="side-brand">
                    <div class="brand-mark">{ icon("shield") }</div>
                    <div><div class="brand-name dark-text">{"IntelliFile"}</div><div class="brand-sub">{"Rust engine · v1.0"}</div></div>
                </div>
                <div class="side-section-label">{"Workspace"}</div>
                { nav_item("files", "Search files", "search") }
                { nav_item("gallery", "Gallery", "image") }
                { nav_item("folders", "Folders", "folder") }
                { nav_item("vault", "Secure vault", "vault") }
                <div class="side-section-label">{"Insights"}</div>
                { nav_item("storage", "Storage", "storage") }
                { nav_item("activity", "Activity", "activity") }
                { nav_item("settings", "Settings", "settings") }
                <div class="side-spacer"></div>
                <div class="side-privacy">
                    { icon("lock") }
                    <div><strong>{"Local only"}</strong><span>{"No cloud, no tracking. Everything stays here."}</span></div>
                </div>
                <div class="side-user">
                    <div class="avatar">{ props.user.display_name.chars().next().unwrap_or('U').to_string().to_uppercase() }</div>
                    <div class="side-user-meta">
                        <strong>{ props.user.display_name.clone() }</strong>
                        <span>{ format!("@{} · {}", props.user.username, props.user.role) }</span>
                    </div>
                    <button class="icon-btn" title="Sign out" onclick={let cb=props.on_logout.clone(); Callback::from(move |_| cb.emit(()))}>{ icon("logout") }</button>
                </div>
            </aside>
            { if *mobile { html!{ <div class="side-scrim" onclick={let m=mobile.clone(); Callback::from(move |_| m.set(false))}></div> } } else { Html::default() } }
            <div class="main-wrap">
                <header class="topbar">
                    <button class="icon-btn menu-btn" onclick={let m=mobile.clone(); Callback::from(move |_| m.set(!*m))}>{ icon("grid") }</button>
                    <form class="top-search" onsubmit={search_submit}>
                        { icon("search") }
                        <input placeholder="Search files, contents, paths…" value={(*query).clone()}
                            oninput={let q=query.clone(); Callback::from(move |e: InputEvent| q.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                        <kbd>{"Ctrl K"}</kbd>
                    </form>
                    <button class="palette-btn" onclick={let p=palette.clone(); Callback::from(move |_| p.set(true))}>{"Commands"}</button>
                    <div class="top-user">{ props.user.display_name.clone() }</div>
                </header>
                <main class="content">{ preview_content }</main>
            </div>
            { toast_html }
            { if *palette { html!{
                <div class="modal-backdrop" onclick={let p=palette.clone(); Callback::from(move |_| p.set(false))}>
                    <div class="palette-card" onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}>
                        <div class="palette-head">{ icon("search") }<span>{"Jump to"}</span><kbd>{"Esc"}</kbd></div>
                        <div class="palette-list">
                            <button class="palette-item" onclick={set_view("files")}>{ icon("search") }<span>{"Search files"}</span></button>
                            <button class="palette-item" onclick={set_view("gallery")}>{ icon("image") }<span>{"Gallery"}</span></button>
                            <button class="palette-item" onclick={set_view("folders")}>{ icon("folder") }<span>{"Folders"}</span></button>
                            <button class="palette-item" onclick={set_view("vault")}>{ icon("vault") }<span>{"Secure vault"}</span></button>
                            <button class="palette-item" onclick={set_view("storage")}>{ icon("storage") }<span>{"Storage analytics"}</span></button>
                            <button class="palette-item" onclick={set_view("activity")}>{ icon("activity") }<span>{"Activity & audit log"}</span></button>
                            <button class="palette-item" onclick={set_view("settings")}>{ icon("settings") }<span>{"Settings & security"}</span></button>
                            <button class="palette-item danger" onclick={let cb=props.on_logout.clone(); let p=palette.clone(); Callback::from(move |_| { p.set(false); cb.emit(()); })}>{ icon("logout") }<span>{"Sign out"}</span></button>
                        </div>
                    </div>
                </div>
            } } else { Html::default() } }
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct FilesProps {
    token: String,
    query: String,
    on_query: Callback<String>,
    on_toast: Callback<(String, bool)>,
}

#[function_component(FilesView)]
fn files_view(props: &FilesProps) -> Html {
    let category = use_state(|| "ALL".to_string());
    let sort = use_state(|| "relevance".to_string());
    let files = use_state(Vec::<FileRec>::new);
    let loading = use_state(|| true);
    let error = use_state(|| None::<String>);
    let preview = use_state(|| None::<FileRec>);
    let reload = use_state(|| 0u32);
    let saved = use_state(Vec::<SavedSearch>::new);
    let history = use_state(Vec::<HistoryItem>::new);

    {
        let token = props.token.clone();
        let query = props.query.clone();
        let category = (*category).clone();
        let sort = (*sort).clone();
        let files = files.clone();
        let loading = loading.clone();
        let error = error.clone();
        let token_f = token.clone();
        use_effect_with((token.clone(), query.clone(), category.clone(), sort.clone(), *reload), move |_| {
            loading.set(true);
            error.set(None);
            let files = files.clone();
            let loading = loading.clone();
            let error = error.clone();
            spawn_local(async move {
                let effective_sort = if query.trim().is_empty() && sort == "relevance" { "date_desc" } else { sort.as_str() };
                let path = format!(
                    "/api/files/search?q={}&category={}&sort={}&limit=100",
                    urlencoding::encode(query.trim()),
                    category,
                    effective_sort
                );
                match api::get(&path, Some(&token)).await {
                    Ok(v) => match serde_json::from_value::<Vec<FileRec>>(v["files"].clone()) {
                        Ok(list) => files.set(list),
                        Err(_) => error.set(Some("Could not read search results.".to_string())),
                    },
                    Err(e) => {
                        files.set(Vec::new());
                        error.set(Some(e));
                    }
                }
                loading.set(false);
            });
            || ()
        });
        let _ = token_f;
    }

    {
        let token = props.token.clone();
        let saved = saved.clone();
        let history = history.clone();
        use_effect_with((token.clone(), *reload), move |_| {
            spawn_local(async move {
                if let Ok(v) = api::get("/api/saved-searches", Some(&token)).await {
                    if let Ok(list) = serde_json::from_value::<Vec<SavedSearch>>(v["saved"].clone()) {
                        saved.set(list);
                    }
                }
                if let Ok(v) = api::get("/api/history", Some(&token)).await {
                    if let Ok(list) = serde_json::from_value::<Vec<HistoryItem>>(v["history"].clone()) {
                        history.set(list);
                    }
                }
            });
            || ()
        });
    }

    let open_file = {
        let token = props.token.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |id: i64| {
            let token = token.clone();
            let notify = notify.clone();
            spawn_local(async move {
                match api::post(&format!("/api/files/{id}/open"), Some(&token), json!({})).await {
                    Ok(_) => notify.emit(("Opened with your default application".to_string(), false)),
                    Err(e) => notify.emit((e, true)),
                }
            });
        })
    };
    let reveal_file = {
        let token = props.token.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |id: i64| {
            let token = token.clone();
            let notify = notify.clone();
            spawn_local(async move {
                match api::post(&format!("/api/files/{id}/reveal"), Some(&token), json!({})).await {
                    Ok(_) => notify.emit(("Opened containing folder".to_string(), false)),
                    Err(e) => notify.emit((e, true)),
                }
            });
        })
    };
    let unindex_file = {
        let token = props.token.clone();
        let notify = props.on_toast.clone();
        let reload = reload.clone();
        Callback::from(move |id: i64| {
            let confirmed = win()
                .and_then(|w| w.confirm_with_message("Remove this file from the index? The file on disk is not deleted.").ok())
                .unwrap_or(false);
            if !confirmed {
                return;
            }
            let token = token.clone();
            let notify = notify.clone();
            let reload = reload.clone();
            spawn_local(async move {
                match api::delete(&format!("/api/files/{id}"), Some(&token)).await {
                    Ok(_) => {
                        notify.emit(("File removed from the index".to_string(), false));
                        reload.set(*reload + 1);
                    }
                    Err(e) => notify.emit((e, true)),
                }
            });
        })
    };
    let show_preview = {
        let preview = preview.clone();
        Callback::from(move |f: FileRec| preview.set(Some(f)))
    };

    let save_current = {
        let query = props.query.clone();
        let token = props.token.clone();
        let notify = props.on_toast.clone();
        let reload = reload.clone();
        Callback::from(move |_| {
            let q = query.trim().to_string();
            if q.is_empty() {
                notify.emit(("Type a search first, then save it.".to_string(), true));
                return;
            }
            let name = win()
                .and_then(|w| w.prompt_with_message("Name this saved search").ok())
                .flatten()
                .unwrap_or_default()
                .trim()
                .to_string();
            if name.is_empty() {
                return;
            }
            let token = token.clone();
            let notify = notify.clone();
            let reload = reload.clone();
            spawn_local(async move {
                match api::post("/api/saved-searches", Some(&token), json!({ "name": name, "query": q })).await {
                    Ok(_) => {
                        notify.emit(("Search saved".to_string(), false));
                        reload.set(*reload + 1);
                    }
                    Err(e) => notify.emit((e, true)),
                }
            });
        })
    };

    let categories = ["ALL", "DOCUMENT", "IMAGE", "VIDEO", "AUDIO", "CODE", "ARCHIVE", "OTHER"];
    let has_query = !props.query.trim().is_empty();
    let preview_html = match (*preview).clone() {
        Some(f) => html! {
            <div class="modal-backdrop" onclick={let p=preview.clone(); Callback::from(move |_| p.set(None))}>
                <div class="preview-card" onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}>
                    <div class="preview-head">
                        <div><strong>{ f.filename.clone() }</strong><span>{ f.path.clone() }</span></div>
                        <button class="icon-btn" onclick={let p=preview.clone(); Callback::from(move |_| p.set(None))}>{ icon("close") }</button>
                    </div>
                    <img class="preview-img" src={format!("/api/files/{}/preview?token={}", f.id, urlencoding::encode(&props.token))} alt={f.filename.clone()} />
                    <div class="preview-foot">
                        <span>{ human_size(f.size) }</span><span>{ date_from_unix(f.modified) }</span>
                        <button class="btn primary small" onclick={let cb=open_file.clone(); let id=f.id; Callback::from(move |_| cb.emit(id))}>{ icon("open") }{"Open file"}</button>
                    </div>
                </div>
            </div>
        },
        None => Html::default(),
    };

    html! {
        <div class="page">
            <section class="hero-card">
                <div class="hero-card-copy">
                    <div class="eyebrow">{ if has_query { "Search results" } else { "Local index · private by default" } }</div>
                    <h1>{ if has_query { format!("Results for “{}”", props.query.trim()) } else { "Everything, instantly findable.".to_string() } }</h1>
                    <p>{ if has_query { "Matching filenames, paths and extracted document contents from your indexed folders." } else { "Search inside documents, code and metadata across every folder you trust — completely offline." } }</p>
                </div>
                <div class="hero-search">
                    { icon("search") }
                    <input placeholder="Try: invoice, budget, .rs, meeting notes…" value={props.query.clone()}
                        oninput={let cb=props.on_query.clone(); Callback::from(move |e: InputEvent| cb.emit(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                    <button class="btn ghost small" onclick={save_current}>{ "Save search" }</button>
                </div>
                <div class="filter-row">
                    <div class="chips">
                        { for categories.iter().map(|c| {
                            let c = *c;
                            let active = category.as_str() == c;
                            let category_set = category.clone();
                            html! {
                                <button class={classes!("chip", active.then_some("active"))}
                                    onclick={Callback::from(move |_| category_set.set(c.to_string()))}>
                                    { match c { "ALL" => "All files", "DOCUMENT" => "Documents", "IMAGE" => "Images", "VIDEO" => "Video", "AUDIO" => "Audio", "CODE" => "Code", "ARCHIVE" => "Archives", _ => "Other" } }
                                </button>
                            }
                        }) }
                    </div>
                    <select class="select" value={(*sort).clone()}
                        onchange={let s=sort.clone(); Callback::from(move |e: Event| s.set(e.target_unchecked_into::<HtmlSelectElement>().value()))}>
                        <option value="relevance">{"Best match"}</option>
                        <option value="date_desc">{"Newest first"}</option>
                        <option value="date_asc">{"Oldest first"}</option>
                        <option value="size_desc">{"Largest first"}</option>
                        <option value="size_asc">{"Smallest first"}</option>
                        <option value="name_asc">{"Name A–Z"}</option>
                    </select>
                </div>
                { if !history.is_empty() || !saved.is_empty() { html!{
                    <div class="quick-row">
                        { if !saved.is_empty() { html!{ <>
                            <span class="quick-label">{"Saved"}</span>
                            { for saved.iter().map(|s| {
                                let q = s.query.clone();
                                let cb = props.on_query.clone();
                                let cat = category.clone();
                                let id = s.id;
                                let token = props.token.clone();
                                let reload = reload.clone();
                                let notify = props.on_toast.clone();
                                html!{
                                    <span class="quick-pill">
                                        <button class="quick-link" onclick={Callback::from(move |_| { cat.set("ALL".to_string()); cb.emit(q.clone()); })}>{ s.name.clone() }</button>
                                        <button class="quick-x" title="Delete saved search" onclick={Callback::from(move |_| {
                                            let token=token.clone(); let notify=notify.clone(); let reload=reload.clone();
                                            spawn_local(async move {
                                                match api::delete(&format!("/api/saved-searches/{id}"), Some(&token)).await {
                                                    Ok(_) => reload.set(*reload + 1),
                                                    Err(e) => notify.emit((e, true)),
                                                }
                                            });
                                        })}>{ "×" }</button>
                                    </span>
                                }
                            }) }
                        </> } } else { Html::default() } }
                        { if !history.is_empty() { html!{ <>
                            <span class="quick-label">{"Recent"}</span>
                            { for history.iter().take(6).map(|h| {
                                let q = h.query.clone();
                                let cb = props.on_query.clone();
                                html!{ <button class="quick-pill link" onclick={Callback::from(move |_| cb.emit(q.clone()))}>{ h.query.clone() }</button> }
                            }) }
                        </> } } else { Html::default() } }
                    </div>
                } } else { Html::default() } }
            </section>

            <section class="results-head">
                <div><strong>{ format!("{} files", files.len()) }</strong><span class="muted">{ if has_query { " matching your search" } else { " in your local index" } }</span></div>
                { if !*loading { html!{ <span class="muted small">{ format!("Category: {}", (*category).clone()) }</span> } } else { Html::default() } }
            </section>

            { if *loading { html!{ <div class="skeleton-list">{ for (0..4).map(|_| html!{ <div class="skeleton-row"></div> }) }</div> } }
              else if let Some(err) = (*error).clone() { html!{ <div class="empty-state"><div class="empty-icon">{ icon("close") }</div><h3>{"Something went wrong"}</h3><p>{ err }</p></div> } }
              else if files.is_empty() { html!{
                  <div class="empty-state">
                      <div class="empty-icon">{ icon(if has_query { "search" } else { "folder" }) }</div>
                      <h3>{ if has_query { "No files matched that search" } else { "Your index is empty" } }</h3>
                      <p>{ if has_query { "Try fewer keywords, a different spelling, or switch the category filter." } else { "Add a folder to index. IntelliFile only reads folders you choose." } }</p>
                      <button class="btn primary" onclick={let go=props.on_query.clone(); Callback::from(move |_| { let _ = &go; if let Some(w)=win() { let _=w.location().set_href("/?view=folders"); } })}>{ "Go to Folders" }</button>
                  </div>
              } }
              else { html!{
                  <div class="file-list">
                      { for files.iter().map(|f| {
                          let f = f.clone();
                          let th = f.clone();
                          let open_cb = open_file.clone(); let open_id = f.id;
                          let reveal_cb = reveal_file.clone(); let reveal_id = f.id;
                          let del_cb = unindex_file.clone(); let del_id = f.id;
                          let prev_cb = show_preview.clone(); let prev_file = th.clone();
                          html!{
                              <div class="file-row">
                                  { if f.is_image { html!{
                                      <button class="file-thumb image" title="Preview" onclick={Callback::from(move |_| prev_cb.emit(prev_file.clone()))}>
                                          <img src={format!("/api/files/{}/preview?token={}", f.id, urlencoding::encode(&props.token))} loading="lazy" alt="" />
                                      </button>
                                  } } else { html!{ <div class="file-thumb">{ ext_label(&f.extension, &f.filename) }</div> } } }
                                  <div class="file-main">
                                      <div class="file-title-row">
                                          <strong class="file-name">{ f.filename.clone() }</strong>
                                          <span class="cat-pill">{ f.category.clone() }</span>
                                      </div>
                                      <div class="file-path">{ f.path.clone() }</div>
                                      { if !f.snippet.is_empty() && has_query { html!{ <div class="file-snippet">{ f.snippet.clone() }</div> } } else { Html::default() } }
                                      <div class="file-meta">
                                          <span>{ human_size(f.size) }</span><span>{ date_from_unix(f.modified) }</span>
                                          { if !f.extension.is_empty() { html!{ <span>{ format!(".{}", f.extension.to_lowercase()) }</span> } } else { Html::default() } }
                                      </div>
                                  </div>
                                  <div class="file-actions">
                                      { if f.is_image { html!{ <button class="icon-btn" title="Preview" onclick={let cb=show_preview.clone(); let file=th.clone(); Callback::from(move |_| cb.emit(file.clone()))}>{ icon("image") }</button> } } else { Html::default() } }
                                      <button class="icon-btn" title="Open file" onclick={Callback::from(move |_| open_cb.emit(open_id))}>{ icon("open") }</button>
                                      <button class="icon-btn" title="Show in folder" onclick={Callback::from(move |_| reveal_cb.emit(reveal_id))}>{ icon("folder") }</button>
                                      <button class="icon-btn danger" title="Remove from index" onclick={Callback::from(move |_| del_cb.emit(del_id))}>{ icon("trash") }</button>
                                  </div>
                              </div>
                          }
                      }) }
                  </div>
              } } }
            <p class="footnote">{ "IntelliFile never uploads or syncs files. Actions like Open use your operating system’s default apps." }</p>
            { preview_html }
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct TokenProps {
    token: String,
    on_toast: Callback<(String, bool)>,
}

#[function_component(GalleryView)]
fn gallery_view(props: &TokenProps) -> Html {
    let files = use_state(Vec::<FileRec>::new);
    let loading = use_state(|| true);
    let preview = use_state(|| None::<FileRec>);
    let reload = use_state(|| 0u32);
    {
        let token = props.token.clone();
        let files = files.clone();
        let loading = loading.clone();
        use_effect_with((token.clone(), *reload), move |_| {
            loading.set(true);
            spawn_local(async move {
                let path = "/api/files/search?q=&category=IMAGE&sort=date_desc&limit=120";
                if let Ok(v) = api::get(path, Some(&token)).await {
                    if let Ok(list) = serde_json::from_value::<Vec<FileRec>>(v["files"].clone()) {
                        files.set(list);
                    }
                }
                loading.set(false);
            });
            || ()
        });
    }
    let preview_html = match (*preview).clone() {
        Some(f) => html! {
            <div class="modal-backdrop" onclick={let p=preview.clone(); Callback::from(move |_| p.set(None))}>
                <div class="preview-card" onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}>
                    <div class="preview-head"><div><strong>{ f.filename.clone() }</strong><span>{ f.path.clone() }</span></div>
                    <button class="icon-btn" onclick={let p=preview.clone(); Callback::from(move |_| p.set(None))}>{ icon("close") }</button></div>
                    <img class="preview-img" src={format!("/api/files/{}/preview?token={}", f.id, urlencoding::encode(&props.token))} alt={f.filename.clone()} />
                    <div class="preview-foot"><span>{ human_size(f.size) }</span><span>{ date_from_unix(f.modified) }</span></div>
                </div>
            </div>
        },
        None => Html::default(),
    };
    html! {
        <div class="page">
            <section class="page-head">
                <div><div class="eyebrow">{"Visual library"}</div><h1>{"Gallery"}</h1><p class="muted">{"Every indexed image, streamed directly from your disk — nothing uploaded."}</p></div>
                <button class="btn ghost" onclick={let r=reload.clone(); Callback::from(move |_| r.set(*r + 1))}>{ icon("refresh") }{"Refresh"}</button>
            </section>
            { if *loading { html!{ <div class="gallery-grid">{ for (0..8).map(|_| html!{ <div class="gallery-skeleton"></div> }) }</div> } }
              else if files.is_empty() { html!{
                  <div class="empty-state"><div class="empty-icon">{ icon("image") }</div><h3>{"No images indexed yet"}</h3><p>{"Add a folder containing photos, screenshots or designs to see them here."}</p></div>
              } }
              else { html!{
                  <div class="gallery-grid">
                      { for files.iter().map(|f| {
                        let f = f.clone(); let prev = preview.clone(); let click_file = f.clone();
                        html!{
                            <button class="gallery-item" onclick={Callback::from(move |_| prev.set(Some(click_file.clone())))}>
                                  <img src={format!("/api/files/{}/preview?token={}", f.id, urlencoding::encode(&props.token))} loading="lazy" alt={f.filename.clone()} />
                                  <div class="gallery-cap"><strong>{ f.filename.clone() }</strong><span>{ human_size(f.size) }</span></div>
                              </button>
                          }
                      }) }
                  </div>
              } } }
            { preview_html }
        </div>
    }
}

#[function_component(FoldersView)]
fn folders_view(props: &TokenProps) -> Html {
    let folders = use_state(Vec::<FolderInfo>::new);
    let path = use_state(String::new);
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);
    let reload = use_state(|| 0u32);
    let last_scan = use_state(|| None::<String>);

    {
        let token = props.token.clone();
        let folders = folders.clone();
        use_effect_with((token.clone(), *reload), move |_| {
            spawn_local(async move {
                if let Ok(v) = api::get("/api/folders", Some(&token)).await {
                    if let Ok(list) = serde_json::from_value::<Vec<FolderInfo>>(v["folders"].clone()) {
                        folders.set(list);
                    }
                }
            });
            || ()
        });
    }

    let add_folder = {
        let token = props.token.clone();
        let path = path.clone();
        let busy = busy.clone();
        let error = error.clone();
        let reload = reload.clone();
        let notify = props.on_toast.clone();
        let last_scan = last_scan.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            let raw = path.trim().to_string();
            if raw.is_empty() || *busy {
                if raw.is_empty() {
                    error.set(Some("Enter the full path of a folder on this computer.".to_string()));
                }
                return;
            }
            busy.set(true);
            error.set(None);
            let token = token.clone(); let busy = busy.clone(); let error = error.clone();
            let reload = reload.clone(); let notify = notify.clone(); let last_scan = last_scan.clone();
            let path = path.clone();
            spawn_local(async move {
                match api::post("/api/folders", Some(&token), json!({ "path": raw })).await {
                    Ok(v) => {
                        let indexed = v["scan"]["indexed"].as_i64().unwrap_or(0);
                        let skipped = v["scan"]["skipped"].as_i64().unwrap_or(0);
                        let errors = v["scan"]["errors"].as_i64().unwrap_or(0);
                        last_scan.set(Some(format!("Indexed {indexed} files · skipped {skipped} · errors {errors}")));
                        path.set(String::new());
                        notify.emit((format!("Folder indexed: {indexed} files"), false));
                        reload.set(*reload + 1);
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        })
    };

    html! {
        <div class="page">
            <section class="page-head">
                <div><div class="eyebrow">{"Sources"}</div><h1>{"Folders"}</h1><p class="muted">{"Choose which folders IntelliFile may index. Symlinks are ignored and files are never modified."}</p></div>
            </section>
            <section class="panel add-folder-panel">
                <div class="panel-title">{ icon("plus") }<h3>{"Add a folder to index"}</h3></div>
                <form class="inline-form" onsubmit={add_folder}>
                    <input class="input grow" placeholder={r"Full path, e.g. C:\Users\You\Documents"} value={(*path).clone()}
                        oninput={let p=path.clone(); Callback::from(move |e: InputEvent| p.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                    <button class="btn primary" type="submit" disabled={*busy}>{ if *busy { "Indexing…" } else { "Add & index" } }</button>
                </form>
                { if let Some(err) = (*error).clone() { html!{ <div class="form-error">{ err }</div> } } else { Html::default() } }
                { if let Some(s) = (*last_scan).clone() { html!{ <div class="scan-result">{ icon("check") }{ s }</div> } } else { Html::default() } }
                <p class="hint">{ "Tip: paste a folder path from File Explorer’s address bar. Supported: documents, PDFs, Office files, code, images, archives and more." }</p>
            </section>
            <section class="folder-list">
                { if folders.is_empty() { html!{
                    <div class="empty-state"><div class="empty-icon">{ icon("folder") }</div><h3>{"No folders indexed yet"}</h3><p>{"Add your first folder above to start searching in seconds."}</p></div>
                } } else { html!{ <>
                    { for folders.iter().map(|f| {
                        let id = f.id;
                    let token_r = props.token.clone(); let reload_r = reload.clone(); let notify_r = props.on_toast.clone(); let busy_r = busy.clone();
                    let token_d = props.token.clone(); let reload_d = reload.clone(); let notify_d = props.on_toast.clone();
                    html!{
                        <div class="folder-card">
                            <div class="folder-icon">{ icon("folder") }</div>
                            <div class="folder-main">
                                <strong>{ f.path.clone() }</strong>
                                <span>{ format!("{} indexed files · added {}", f.file_count, short_date(&f.added_at)) }</span>
                            </div>
                            <div class="folder-actions">
                                <button class="btn ghost small" disabled={*busy} onclick={Callback::from(move |_| {
                                    let token=token_r.clone(); let reload=reload_r.clone(); let notify=notify_r.clone(); let busy=busy_r.clone();
                                    busy.set(true);
                                    spawn_local(async move {
                                        match api::post(&format!("/api/folders/{id}/rescan"), Some(&token), json!({})).await {
                                            Ok(v) => {
                                                let n = v["scan"]["indexed"].as_i64().unwrap_or(0);
                                                notify.emit((format!("Rescan complete: {n} files"), false));
                                                reload.set(*reload + 1);
                                            }
                                            Err(e) => notify.emit((e, true)),
                                        }
                                        busy.set(false);
                                    });
                                })}>{ icon("refresh") }{"Rescan"}</button>
                                <button class="icon-btn danger" title="Remove folder from index" onclick={Callback::from(move |_| {
                                    let confirmed = win().and_then(|w| w.confirm_with_message("Remove this folder from the index? Files on disk stay untouched.").ok()).unwrap_or(false);
                                    if !confirmed { return; }
                                    let token=token_d.clone(); let reload=reload_d.clone(); let notify=notify_d.clone();
                                    spawn_local(async move {
                                        match api::delete(&format!("/api/folders/{id}"), Some(&token)).await {
                                            Ok(_) => { notify.emit(("Folder removed from index".to_string(), false)); reload.set(*reload + 1); }
                                            Err(e) => notify.emit((e, true)),
                                        }
                                    });
                                })}>{ icon("trash") }</button>
                            </div>
                        </div>
                    }
                }) } </> } } }
            </section>
        </div>
    }
}

#[function_component(VaultView)]
fn vault_view(props: &TokenProps) -> Html {
    let items = use_state(Vec::<VaultItem>::new);
    let reload = use_state(|| 0u32);
    let selected = use_state(|| None::<(String, Vec<u8>)>);
    let password = use_state(String::new);
    let busy = use_state(|| false);
    let error = use_state(|| None::<String>);
    let last_key = use_state(|| None::<String>);
    let decrypt_uid = use_state(|| None::<String>);
    let decrypt_pw = use_state(String::new);
    let decrypt_key = use_state(String::new);
    let decrypt_busy = use_state(|| false);
    let decrypt_error = use_state(|| None::<String>);

    {
        let token = props.token.clone();
        let items = items.clone();
        use_effect_with((token.clone(), *reload), move |_| {
            spawn_local(async move {
                if let Ok(v) = api::get("/api/vault", Some(&token)).await {
                    if let Ok(list) = serde_json::from_value::<Vec<VaultItem>>(v["items"].clone()) {
                        items.set(list);
                    }
                }
            });
            || ()
        });
    }

    let on_file = {
        let selected = selected.clone();
        let error = error.clone();
        Callback::from(move |e: Event| {
            let input: HtmlInputElement = e.target_unchecked_into();
            let file = input.files().and_then(|l| l.get(0));
            let Some(file) = file else { return };
            let name = file.name();
            let selected = selected.clone();
            let error = error.clone();
            spawn_local(async move {
                match JsFuture::from(file.array_buffer()).await {
                    Ok(buf) => {
                        let bytes = js_sys::Uint8Array::new(&buf).to_vec();
                        selected.set(Some((name, bytes)));
                        error.set(None);
                    }
                    Err(_) => error.set(Some("Could not read the selected file.".to_string())),
                }
            });
        })
    };

    let encrypt = {
        let token = props.token.clone();
        let selected = selected.clone();
        let password = password.clone();
        let busy = busy.clone();
        let error = error.clone();
        let last_key = last_key.clone();
        let reload = reload.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            if *busy {
                return;
            }
            let Some((name, bytes)) = (*selected).clone() else {
                error.set(Some("Choose a file to protect first.".to_string()));
                return;
            };
            let pw = (*password).clone();
            if pw.chars().count() < 8 {
                error.set(Some("Vault password must be at least 8 characters.".to_string()));
                return;
            }
            let token = token.clone(); let selected = selected.clone(); let password = password.clone();
            let busy = busy.clone(); let error = error.clone(); let last_key = last_key.clone();
            let reload = reload.clone(); let notify = notify.clone();
            busy.set(true);
            error.set(None);
            spawn_local(async move {
                let data = B64.encode(&bytes);
                match api::post("/api/vault/encrypt", Some(&token), json!({ "filename": name, "password": pw, "data_base64": data })).await {
                    Ok(v) => {
                        let key = v["decryption_key"].as_str().unwrap_or_default().to_string();
                        last_key.set(Some(key));
                        selected.set(None);
                        password.set(String::new());
                        reload.set(*reload + 1);
                        notify.emit(("File encrypted and stored in your local vault".to_string(), false));
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        })
    };

    let share_item = {
        let token = props.token.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |(uid, filename): (String, String)| {
            let token = token.clone();
            let notify = notify.clone();
            spawn_local(async move {
                match api::get_text(&format!("/api/vault/{uid}/share"), Some(&token)).await {
                    Ok(html) => {
                        trigger_download(&format!("{filename}.share.html"), "text/html", html.as_bytes());
                        notify.emit(("Standalone encrypted share file downloaded".to_string(), false));
                    }
                    Err(e) => notify.emit((e, true)),
                }
            });
        })
    };

    let delete_item = {
        let token = props.token.clone();
        let notify = props.on_toast.clone();
        let reload = reload.clone();
        Callback::from(move |uid: String| {
            let confirmed = win().and_then(|w| w.confirm_with_message("Permanently delete this encrypted vault item?").ok()).unwrap_or(false);
            if !confirmed {
                return;
            }
            let token = token.clone(); let notify = notify.clone(); let reload = reload.clone();
            spawn_local(async move {
                match api::delete(&format!("/api/vault/{uid}"), Some(&token)).await {
                    Ok(_) => {
                        notify.emit(("Vault item deleted".to_string(), false));
                        reload.set(*reload + 1);
                    }
                    Err(e) => notify.emit((e, true)),
                }
            });
        })
    };

    let decrypt_item = {
        let token = props.token.clone();
        let decrypt_uid = decrypt_uid.clone();
        let decrypt_pw = decrypt_pw.clone();
        let decrypt_key = decrypt_key.clone();
        let decrypt_busy = decrypt_busy.clone();
        let decrypt_error = decrypt_error.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            if *decrypt_busy {
                return;
            }
            let Some(uid) = (*decrypt_uid).clone() else { return };
            let pw = (*decrypt_pw).clone();
            let key = (*decrypt_key).clone();
            if pw.is_empty() || key.trim().is_empty() {
                decrypt_error.set(Some("Enter both the vault password and the decryption key.".to_string()));
                return;
            }
            let token = token.clone(); let decrypt_busy = decrypt_busy.clone(); let decrypt_error = decrypt_error.clone();
            let notify = notify.clone(); let decrypt_uid = decrypt_uid.clone(); let decrypt_pw = decrypt_pw.clone(); let decrypt_key = decrypt_key.clone();
            decrypt_busy.set(true);
            decrypt_error.set(None);
            spawn_local(async move {
                match api::post("/api/vault/decrypt", Some(&token), json!({ "vault_uid": uid, "password": pw, "decryption_key": key })).await {
                    Ok(v) => {
                        let filename = v["filename"].as_str().unwrap_or("decrypted.bin").to_string();
                        let mime = v["mime"].as_str().unwrap_or("application/octet-stream").to_string();
                        let data = v["data_base64"].as_str().unwrap_or_default();
                        match B64.decode(data) {
                            Ok(bytes) => {
                                trigger_download(&filename, &mime, &bytes);
                                notify.emit(("Decrypted locally and downloaded".to_string(), false));
                                decrypt_uid.set(None);
                                decrypt_pw.set(String::new());
                                decrypt_key.set(String::new());
                            }
                            Err(_) => decrypt_error.set(Some("Server returned invalid data.".to_string())),
                        }
                    }
                    Err(e) => decrypt_error.set(Some(e)),
                }
                decrypt_busy.set(false);
            });
        })
    };

    html! {
        <div class="page">
            <section class="page-head">
                <div><div class="eyebrow">{"Zero-knowledge style local storage"}</div><h1>{"Secure vault"}</h1><p class="muted">{"Encrypt sensitive files with AES-256-GCM. The decryption key is shown once — only you can unlock it."}</p></div>
                <span class="secure-pill">{ icon("lock") }{"AES-256-GCM · PBKDF2 600k"}</span>
            </section>

            <section class="vault-grid">
                <div class="panel vault-form-panel">
                    <div class="panel-title">{ icon("upload") }<h3>{"Add to vault"}</h3></div>
                    <form onsubmit={encrypt}>
                        <label>{"File"}</label>
                        <label class="file-picker">
                            <input type="file" onchange={on_file} />
                            <span class="file-picker-btn">{ icon("upload") }{"Choose file"}</span>
                            <span class="file-picker-name">{ match &*selected { Some((name, bytes)) => format!("{name} · {}", human_size(bytes.len() as i64)), None => "No file selected".to_string() } }</span>
                        </label>
                        <label>{"Vault password (min 8 characters)"}</label>
                        <input class="input" type="password" autocomplete="new-password" placeholder="Used to wrap the file key"
                            value={(*password).clone()}
                            oninput={let p=password.clone(); Callback::from(move |e: InputEvent| p.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                        { if let Some(err) = (*error).clone() { html!{ <div class="form-error">{ err }</div> } } else { Html::default() } }
                        <button class="btn primary full" type="submit" disabled={*busy || selected.is_none()}>{ if *busy { "Encrypting…" } else { "Encrypt & store locally" } }</button>
                    </form>
                    { if let Some(key) = (*last_key).clone() { html!{
                        <div class="key-box">
                            <div class="key-box-head">{ icon("key") }<strong>{"Save this decryption key now" }</strong></div>
                            <p>{"This key is never stored by IntelliFile. You need it together with your password to decrypt the file."}</p>
                            <code>{ key.clone() }</code>
                            <button class="btn ghost small" onclick={let k=key.clone(); Callback::from(move |_| copy_text(&k))}>{ icon("copy") }{"Copy key"}</button>
                        </div>
                    } } else { Html::default() } }
                </div>
                <div class="vault-info">
                    <div class="info-card">{ icon("shield") }<div><strong>{"Two secrets to unlock"}</strong><p>{"Your password derives a wrapping key; a random 256-bit file key encrypts the file. Both are required."}</p></div></div>
                    <div class="info-card">{ icon("lock") }<div><strong>{"Share files safely"}</strong><p>{"Export a standalone HTML file that decrypts entirely in the browser with WebCrypto. Nothing is uploaded."}</p></div></div>
                    <div class="info-card">{ icon("key") }<div><strong>{"No key recovery"}</strong><p>{"If you lose both the password and decryption key, the item cannot be recovered — by design."}</p></div></div>
                </div>
            </section>

            <section class="section-head"><h2>{"Encrypted items"}</h2><span class="muted">{ format!("{} item(s)", items.len()) }</span></section>
            { if items.is_empty() { html!{
                <div class="empty-state"><div class="empty-icon">{ icon("vault") }</div><h3>{"Your vault is empty"}</h3><p>{"Encrypt a passport scan, recovery codes, contracts or anything private above."}</p></div>
            } } else { html!{
                <div class="vault-list">
                    { for items.iter().map(|it| {
                        let uid_del = it.vault_uid.clone();
                        let filename = it.filename.clone();
                        let share_cb = share_item.clone(); let share_uid = it.vault_uid.clone(); let share_fn = it.filename.clone();
                        let del_cb = delete_item.clone();
                        let uid_toggle = it.vault_uid.clone();
                        let is_open = decrypt_uid.as_deref() == Some(it.vault_uid.as_str());
                        html!{
                            <div class="vault-item">
                                <div class="vault-item-row">
                                    <div class="vault-icon">{ icon("lock") }</div>
                                    <div class="vault-main">
                                        <strong>{ filename.clone() }</strong>
                                        <span>{ format!("{} · {} · stored {}", human_size(it.size), it.mime, short_date(&it.created_at)) }</span>
                                    </div>
                                    <div class="vault-actions">
                                        <button class="btn ghost small" onclick={let d=decrypt_uid.clone(); let u=uid_toggle.clone(); let pe=decrypt_error.clone(); Callback::from(move |_| { pe.set(None); if d.as_deref()==Some(u.as_str()) { d.set(None); } else { d.set(Some(u.clone())); } })}>{ icon("key") }{ if is_open { "Close" } else { "Decrypt" } }</button>
                                        <button class="btn ghost small" onclick={Callback::from(move |_| share_cb.emit((share_uid.clone(), share_fn.clone())))}>{ icon("download") }{ "Share HTML" }</button>
                                        <button class="icon-btn danger" title="Delete vault item" onclick={Callback::from(move |_| del_cb.emit(uid_del.clone()))}>{ icon("trash") }</button>
                                    </div>
                                </div>
                                { if is_open { html!{
                                    <form class="decrypt-form" onsubmit={decrypt_item.clone()}>
                                        <input class="input" type="password" placeholder="Vault password"
                                            value={(*decrypt_pw).clone()}
                                            oninput={let p=decrypt_pw.clone(); Callback::from(move |e: InputEvent| p.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                                        <input class="input grow" placeholder="Decryption key (base64)"
                                            value={(*decrypt_key).clone()}
                                            oninput={let k=decrypt_key.clone(); Callback::from(move |e: InputEvent| k.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                                        <button class="btn primary" type="submit" disabled={*decrypt_busy}>{ if *decrypt_busy { "Decrypting…" } else { "Decrypt & download" } }</button>
                                        { if let Some(err) = (*decrypt_error).clone() { html!{ <div class="form-error full-row">{ err }</div> } } else { Html::default() } }
                                    </form>
                                } } else { Html::default() } }
                            </div>
                        }
                    }) }
                </div>
            } } }
            <p class="footnote">{ "Vault blobs are stored in your local SQLite database with secure_delete enabled. Deleting an item removes its blob from the database." }</p>
        </div>
    }
}

#[function_component(StorageView)]
fn storage_view(props: &TokenProps) -> Html {
    let stats = use_state(|| None::<StorageStats>);
    let loading = use_state(|| true);
    {
        let token = props.token.clone();
        let stats = stats.clone();
        let loading = loading.clone();
        use_effect_with(token.clone(), move |_| {
            spawn_local(async move {
                if let Ok(v) = api::get("/api/storage", Some(&token)).await {
                    if let Ok(s) = serde_json::from_value::<StorageStats>(v["stats"].clone()) {
                        stats.set(Some(s));
                    }
                }
                loading.set(false);
            });
            || ()
        });
    }
    let colors = ["#16a35e", "#3b82f6", "#f59e0b", "#ec4899", "#8b5cf6", "#14b8a6", "#ef4444", "#64748b"];
    html! {
        <div class="page">
            <section class="page-head">
                <div><div class="eyebrow">{"Index analytics"}</div><h1>{"Storage"}</h1><p class="muted">{"See what IntelliFile has indexed at a glance. Calculations come from local metadata only."}</p></div>
            </section>
            { if *loading { html!{ <div class="skeleton-list">{ for (0..3).map(|_| html!{ <div class="skeleton-row"></div> }) }</div> } }
              else if let Some(s) = (*stats).clone() { html!{
                <>
                    <div class="stat-grid">
                        <div class="stat-card"><div class="stat-icon green">{ icon("file") }</div><div><span>{"Indexed files"}</span><strong>{ s.total_files }</strong></div></div>
                        <div class="stat-card"><div class="stat-icon blue">{ icon("storage") }</div><div><span>{"Total size"}</span><strong>{ human_size(s.total_size) }</strong></div></div>
                        <div class="stat-card"><div class="stat-icon amber">{ icon("folder") }</div><div><span>{"Watched folders"}</span><strong>{ s.folders }</strong></div></div>
                        <div class="stat-card"><div class="stat-icon violet">{ icon("activity") }</div><div><span>{"Categories"}</span><strong>{ s.categories.len() }</strong></div></div>
                    </div>
                    <section class="panel">
                        <div class="panel-title">{ icon("storage") }<h3>{"Breakdown by category"}</h3></div>
                        <div class="bar-list">
                            { for s.categories.iter().enumerate().map(|(i, c)| {
                                let pct = if s.total_size > 0 { (c.total_size as f64 / s.total_size as f64 * 100.0).max(1.5) } else { 0.0 };
                                let color = colors[i % colors.len()];
                                html!{
                                    <div class="bar-row">
                                        <div class="bar-label"><span class="dot" style={format!("background:{color}")}></span><strong>{ c.category.clone() }</strong><span class="muted">{ format!("{} files", c.count) }</span></div>
                                        <div class="bar-track"><div class="bar-fill" style={format!("width:{:.1}%;background:{color}", pct)}></div></div>
                                        <div class="bar-value">{ human_size(c.total_size) }</div>
                                    </div>
                                }
                            }) }
                            { if s.categories.is_empty() { html!{ <div class="empty-inline">{"No indexed files yet. Add a folder to unlock analytics."}</div> } } else { Html::default() } }
                        </div>
                    </section>
                    <section class="panel soft">
                        <div class="panel-title">{ icon("shield") }<h3>{"Database posture"}</h3></div>
                        <div class="pill-row"><span class="pill">{"SQLite WAL"}</span><span class="pill">{"FTS5 full-text index"}</span><span class="pill">{"secure_delete ON"}</span><span class="pill">{"foreign keys ON"}</span><span class="pill">{"optimized indexes"}</span></div>
                        <p class="hint">{"The local index stores extracted text and metadata. Remove a folder or unindex a file to clean it up. VACUUM and ANALYZE are available in Settings."}</p>
                    </section>
                </>
              } } else { html!{ <div class="empty-state"><h3>{"Could not load storage stats"}</h3></div> } } }
        </div>
    }
}

#[function_component(ActivityView)]
fn activity_view(props: &TokenProps) -> Html {
    let entries = use_state(Vec::<AuditEntry>::new);
    let loading = use_state(|| true);
    let reload = use_state(|| 0u32);
    {
        let token = props.token.clone();
        let entries = entries.clone();
        let loading = loading.clone();
        use_effect_with((token.clone(), *reload), move |_| {
            loading.set(true);
            spawn_local(async move {
                if let Ok(v) = api::get("/api/audit?limit=200", Some(&token)).await {
                    if let Ok(list) = serde_json::from_value::<Vec<AuditEntry>>(v["entries"].clone()) {
                        entries.set(list);
                    }
                }
                loading.set(false);
            });
            || ()
        });
    }
    html! {
        <div class="page">
            <section class="page-head">
                <div><div class="eyebrow">{"Local audit trail"}</div><h1>{"Activity"}</h1><p class="muted">{"Security-relevant actions recorded on this computer. Administrators see everyone; members see their own activity."}</p></div>
                <button class="btn ghost" onclick={let r=reload.clone(); Callback::from(move |_| r.set(*r + 1))}>{ icon("refresh") }{"Refresh"}</button>
            </section>
            <section class="panel">
                { if *loading { html!{ <div class="skeleton-list">{ for (0..5).map(|_| html!{ <div class="skeleton-row"></div> }) }</div> } }
                  else if entries.is_empty() { html!{ <div class="empty-inline">{"No activity recorded yet."}</div> } }
                  else { html!{
                      <div class="audit-list">
                          { for entries.iter().map(|e| {
                              let danger = e.action.contains("failed") || e.action.contains("locked") || e.action.contains("delete") || e.action.contains("remove") || e.action.contains("unindex");
                              html!{
                                  <div class="audit-row">
                                      <div class={classes!("audit-dot", danger.then_some("warn"))}></div>
                                      <div class="audit-main">
                                          <div class="audit-title"><strong>{ e.action.replace('_', " ") }</strong>{ if !e.target.is_empty() { html!{ <span class="audit-target">{ e.target.clone() }</span> } } else { Html::default() } }</div>
                                          { if !e.detail.is_empty() { html!{ <span class="audit-detail">{ e.detail.clone() }</span> } } else { Html::default() } }
                                      </div>
                                      <div class="audit-meta"><span>{ e.username.clone() }</span><span>{ short_date(&e.created_at) }</span></div>
                                  </div>
                              }
                          }) }
                      </div>
                  } } }
            </section>
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct SettingsProps {
    token: String,
    user: User,
    on_token: Callback<String>,
    on_toast: Callback<(String, bool)>,
}

#[function_component(SettingsView)]
fn settings_view(props: &SettingsProps) -> Html {
    let current = use_state(String::new);
    let new_pw = use_state(String::new);
    let confirm = use_state(String::new);
    let pw_busy = use_state(|| false);
    let pw_error = use_state(|| None::<String>);
    let health = use_state(|| None::<Value>);
    let users = use_state(Vec::<User>::new);
    let acceptances = use_state(Vec::<(String, String)>::new);
    let policy_version = use_state(|| "2026.1".to_string());
    let reload = use_state(|| 0u32);
    let maint_busy = use_state(|| false);

    {
        let token = props.token.clone();
        let health = health.clone();
        let acceptances = acceptances.clone();
        let policy_version = policy_version.clone();
        let is_admin = props.user.role == "admin";
        let users = users.clone();
        use_effect_with((token.clone(), *reload), move |_| {
            spawn_local(async move {
                if let Ok(v) = api::get("/api/system/health", Some(&token)).await {
                    health.set(Some(v));
                }
                if let Ok(v) = api::get("/api/privacy/policy", Some(&token)).await {
                    if let Some(ver) = v["version"].as_str() {
                        policy_version.set(ver.to_string());
                    }
                    if let Some(arr) = v["acceptances"].as_array() {
                        let list: Vec<(String, String)> = arr.iter().map(|a| (
                            a["version"].as_str().unwrap_or_default().to_string(),
                            a["accepted_at"].as_str().unwrap_or_default().to_string(),
                        )).collect();
                        acceptances.set(list);
                    }
                }
                if is_admin {
                    if let Ok(v) = api::get("/api/users", Some(&token)).await {
                        if let Ok(list) = serde_json::from_value::<Vec<User>>(v["users"].clone()) {
                            users.set(list);
                        }
                    }
                }
            });
            || ()
        });
    }

    let change_pw = {
        let token = props.token.clone();
        let current = current.clone();
        let new_pw = new_pw.clone();
        let confirm = confirm.clone();
        let pw_busy = pw_busy.clone();
        let pw_error = pw_error.clone();
        let on_token = props.on_token.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            if *pw_busy {
                return;
            }
            let cur = (*current).clone();
            let np = (*new_pw).clone();
            if cur.is_empty() || np.chars().count() < 8 {
                pw_error.set(Some("Enter your current password and a new password of at least 8 characters.".to_string()));
                return;
            }
            if np != *confirm {
                pw_error.set(Some("New passwords do not match.".to_string()));
                return;
            }
            let token = token.clone(); let current = current.clone(); let new_pw = new_pw.clone(); let confirm = confirm.clone();
            let pw_busy = pw_busy.clone(); let pw_error = pw_error.clone(); let on_token = on_token.clone(); let notify = notify.clone();
            pw_busy.set(true);
            pw_error.set(None);
            spawn_local(async move {
                match api::post("/api/auth/change-password", Some(&token), json!({ "current_password": cur, "new_password": np })).await {
                    Ok(v) => {
                        if let Some(t) = v["token"].as_str() {
                            on_token.emit(t.to_string());
                        }
                        current.set(String::new());
                        new_pw.set(String::new());
                        confirm.set(String::new());
                        notify.emit(("Password changed. Other sessions were signed out.".to_string(), false));
                    }
                    Err(e) => pw_error.set(Some(e)),
                }
                pw_busy.set(false);
            });
        })
    };

    let accept_policy = {
        let token = props.token.clone();
        let version = (*policy_version).clone();
        let reload = reload.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |_| {
            let token = token.clone(); let version = version.clone(); let reload = reload.clone(); let notify = notify.clone();
            spawn_local(async move {
                match api::post("/api/privacy/accept", Some(&token), json!({ "version": version })).await {
                    Ok(_) => {
                        notify.emit(("Local privacy policy acceptance recorded".to_string(), false));
                        reload.set(*reload + 1);
                    }
                    Err(e) => notify.emit((e, true)),
                }
            });
        })
    };

    let maintenance = {
        let token = props.token.clone();
        let maint_busy = maint_busy.clone();
        let reload = reload.clone();
        let notify = props.on_toast.clone();
        Callback::from(move |_| {
            let token = token.clone(); let maint_busy = maint_busy.clone(); let reload = reload.clone(); let notify = notify.clone();
            maint_busy.set(true);
            spawn_local(async move {
                match api::post("/api/system/maintenance", Some(&token), json!({})).await {
                    Ok(_) => {
                        notify.emit(("Database optimized, analyzed and vacuumed".to_string(), false));
                        reload.set(*reload + 1);
                    }
                    Err(e) => notify.emit((e, true)),
                }
                maint_busy.set(false);
            });
        })
    };

    let dbh = (*health).as_ref().map(|h| h["database"].clone()).unwrap_or(Value::Null);
    let health_str = |key: &str| dbh[key].as_str().unwrap_or("—").to_string();
    let health_num = |key: &str| dbh[key].as_i64().map(|n| n.to_string()).unwrap_or_else(|| "—".to_string());
    let health_bool = |key: &str| dbh[key].as_bool().map(|b| if b { "ON" } else { "OFF" }).unwrap_or("—").to_string();
    let is_admin = props.user.role == "admin";

    html! {
        <div class="page">
            <section class="page-head">
                <div><div class="eyebrow">{"Account, privacy & database"}</div><h1>{"Settings"}</h1><p class="muted">{"Manage your local account, review privacy acceptances and inspect the hardened local database."}</p></div>
            </section>
            <div class="settings-grid">
                <section class="panel">
                    <div class="profile-row">
                        <div class="avatar large">{ props.user.display_name.chars().next().unwrap_or('U').to_string().to_uppercase() }</div>
                        <div><h3>{ props.user.display_name.clone() }</h3><span class="muted">{ format!("@{} · {} · joined {}", props.user.username, props.user.role, short_date(&props.user.created_at)) }</span></div>
                    </div>
                    <div class="divider"></div>
                    <div class="panel-title">{ icon("lock") }<h3>{"Change password"}</h3></div>
                    <form onsubmit={change_pw}>
                        <label>{"Current password"}</label>
                        <input class="input" type="password" autocomplete="current-password" value={(*current).clone()}
                            oninput={let s=current.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                        <label>{"New password"}</label>
                        <input class="input" type="password" autocomplete="new-password" value={(*new_pw).clone()}
                            oninput={let s=new_pw.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                        <label>{"Confirm new password"}</label>
                        <input class="input" type="password" autocomplete="new-password" value={(*confirm).clone()}
                            oninput={let s=confirm.clone(); Callback::from(move |e: InputEvent| s.set(e.target_unchecked_into::<HtmlInputElement>().value()))} />
                        { if let Some(err) = (*pw_error).clone() { html!{ <div class="form-error">{ err }</div> } } else { Html::default() } }
                        <button class="btn primary" type="submit" disabled={*pw_busy}>{ if *pw_busy { "Updating…" } else { "Update password" } }</button>
                    </form>
                </section>

                <section class="panel">
                    <div class="panel-title">{ icon("shield") }<h3>{"Privacy & consent"}</h3></div>
                    <div class="kv"><span>{"Current policy"}</span><strong>{ format!("v{}", *policy_version) }</strong></div>
                    { if acceptances.is_empty() { html!{ <p class="muted">{"No policy acceptance recorded yet."}</p> } } else { html!{
                        <div class="acceptance-list">
                            { for acceptances.iter().map(|(v, at)| html!{
                                <div class="kv"><span>{ format!("Accepted v{v}") }</span><strong>{ short_date(at) }</strong></div>
                            }) }
                        </div>
                    } } }
                    <button class="btn ghost" onclick={accept_policy}>{ icon("check") }{"Record acceptance for current policy"}</button>
                    <div class="divider"></div>
                    <div class="panel-title">{ icon("shield") }<h3>{"Security posture"}</h3></div>
                    <ul class="check-list">
                        <li>{ icon("check") }{"Argon2id password hashing"}</li>
                        <li>{ icon("check") }{"Random 256-bit session tokens, hashed at rest"}</li>
                        <li>{ icon("check") }{"5 failed logins trigger 60-second lockout"}</li>
                        <li>{ icon("check") }{"Host header validation + local session cookie"}</li>
                        <li>{ icon("check") }{"Strict CSP, frame denial, nosniff, no-referrer"}</li>
                        <li>{ icon("check") }{"Vault: AES-256-GCM + PBKDF2-SHA256 600k"}</li>
                        <li>{ icon("check") }{"Indexed file access restricted to indexed roots"}</li>
                        <li>{ icon("check") }{"Bind address restricted to 127.0.0.1"}</li>
                    </ul>
                </section>

                <section class="panel">
                    <div class="panel-title">{ icon("storage") }<h3>{"Local database health"}</h3></div>
                    <div class="db-grid">
                        <div class="db-cell"><span>{"Engine"}</span><strong>{"SQLite · bundled"}</strong></div>
                        <div class="db-cell"><span>{"Schema"}</span><strong>{ health_str("schema_version") }</strong></div>
                        <div class="db-cell"><span>{"Journal"}</span><strong>{ health_str("journal_mode") }</strong></div>
                        <div class="db-cell"><span>{"Integrity"}</span><strong>{ health_str("integrity") }</strong></div>
                        <div class="db-cell"><span>{"FTS5"}</span><strong>{ health_bool("fts5") }</strong></div>
                        <div class="db-cell"><span>{"Foreign keys"}</span><strong>{ health_bool("foreign_keys") }</strong></div>
                        <div class="db-cell"><span>{"Secure delete"}</span><strong>{ health_bool("secure_delete") }</strong></div>
                        <div class="db-cell"><span>{"Indexed files"}</span><strong>{ health_num("file_count") }</strong></div>
                        <div class="db-cell"><span>{"Pages"}</span><strong>{ health_num("page_count") }</strong></div>
                        <div class="db-cell"><span>{"Free pages"}</span><strong>{ health_num("freelist_count") }</strong></div>
                    </div>
                    { if is_admin { html!{
                        <button class="btn ghost" disabled={*maint_busy} onclick={maintenance}>{ icon("refresh") }{ if *maint_busy { "Optimizing…" } else { "Optimize, analyze & VACUUM" } }</button>
                    } } else { html!{ <p class="hint">{"Only administrators can run database maintenance."}</p> } } }
                </section>

                { if is_admin { html!{
                    <section class="panel">
                        <div class="panel-title">{ icon("shield") }<h3>{"Local accounts"}</h3></div>
                        <div class="user-list">
                            { for users.iter().map(|u| html!{
                                <div class="user-row">
                                    <div class="avatar small">{ u.display_name.chars().next().unwrap_or('U').to_string().to_uppercase() }</div>
                                    <div class="user-main"><strong>{ u.display_name.clone() }</strong><span>{ format!("@{} · joined {}", u.username, short_date(&u.created_at)) }</span></div>
                                    <span class="pill">{ u.role.clone() }</span>
                                </div>
                            }) }
                        </div>
                    </section>
                } } else { Html::default() } }
            </div>
        </div>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}



