use gloo_net::http::Request;
use serde_json::{json, Value};

async fn decode(resp: gloo_net::http::Response) -> Result<Value, String> {
    let status = resp.status();
    if !(200..300).contains(&status) {
        let value: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        let msg = value["error"].as_str().unwrap_or("Request failed").to_string();
        return Err(msg);
    }
    resp.json::<Value>().await.map_err(|_| "Unexpected server response".to_string())
}

pub async fn get(path: &str, token: Option<&str>) -> Result<Value, String> {
    let mut req = Request::get(path);
    if let Some(t) = token {
        req = req.header("X-Auth-Token", t);
    }
    let resp = req.send().await.map_err(|_| "Cannot reach the local IntelliFile service".to_string())?;
    decode(resp).await
}

pub async fn post(path: &str, token: Option<&str>, body: Value) -> Result<Value, String> {
    let mut req = Request::post(path);
    if let Some(t) = token {
        req = req.header("X-Auth-Token", t);
    }
    let req = req.json(&body).map_err(|_| "Could not prepare the request".to_string())?;
    let resp = req.send().await.map_err(|_| "Cannot reach the local IntelliFile service".to_string())?;
    decode(resp).await
}

pub async fn delete(path: &str, token: Option<&str>) -> Result<Value, String> {
    let mut req = Request::delete(path);
    if let Some(t) = token {
        req = req.header("X-Auth-Token", t);
    }
    let resp = req.send().await.map_err(|_| "Cannot reach the local IntelliFile service".to_string())?;
    decode(resp).await
}

pub async fn get_text(path: &str, token: Option<&str>) -> Result<String, String> {
    let mut req = Request::get(path);
    if let Some(t) = token {
        req = req.header("X-Auth-Token", t);
    }
    let resp = req.send().await.map_err(|_| "Cannot reach the local IntelliFile service".to_string())?;
    if !resp.ok() {
        return Err("Request failed".to_string());
    }
    resp.text().await.map_err(|_| "Unexpected response".to_string())
}
