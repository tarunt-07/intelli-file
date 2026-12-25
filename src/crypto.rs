use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Key, Nonce,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::{Digest, Sha256};

pub const POLICY_VERSION: &str = "2026.1";

pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut buf);
    buf
}

pub fn b64(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

pub fn b64_decode(value: &str) -> Result<Vec<u8>, String> {
    B64.decode(value.trim())
        .map_err(|_| "Invalid base64 data".to_string())
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| "Password hashing failed".to_string())
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

fn derive_wrap_key(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, 600_000, &mut key);
    key
}

pub fn vault_encrypt(plaintext: &[u8], password: &str) -> Result<(Vec<u8>, String), String> {
    let salt = random_bytes(16);
    let wrap_nonce = random_bytes(12);
    let data_nonce = random_bytes(12);
    let mut file_key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut file_key);
    let wrap_key = derive_wrap_key(password, &salt);

    let wrapped_key = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&wrap_key))
        .encrypt(
            Nonce::from_slice(&wrap_nonce),
            Payload { msg: &file_key, aad: b"intellifile-v1-wrap" },
        )
        .map_err(|_| "Key wrapping failed".to_string())?;

    let ciphertext = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&file_key))
        .encrypt(
            Nonce::from_slice(&data_nonce),
            Payload { msg: plaintext, aad: b"intellifile-v1-data" },
        )
        .map_err(|_| "Encryption failed".to_string())?;

    let mut blob = Vec::with_capacity(100 + ciphertext.len());
    blob.extend_from_slice(&salt);
    blob.extend_from_slice(&wrap_nonce);
    blob.extend_from_slice(&wrapped_key);
    blob.extend_from_slice(&data_nonce);
    blob.extend_from_slice(&ciphertext);
    Ok((blob, b64(&file_key)))
}

pub fn vault_decrypt(blob: &[u8], password: &str, provided_key: &str) -> Result<Vec<u8>, String> {
    if blob.len() < 104 {
        return Err("Vault container is damaged".to_string());
    }
    let salt = &blob[..16];
    let wrap_nonce = &blob[16..28];
    let wrapped_key = &blob[28..76];
    let data_nonce = &blob[76..88];
    let ciphertext = &blob[88..];
    let wrap_key = derive_wrap_key(password, salt);

    let file_key = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&wrap_key))
        .decrypt(
            Nonce::from_slice(wrap_nonce),
            Payload { msg: wrapped_key, aad: b"intellifile-v1-wrap" },
        )
        .map_err(|_| "Incorrect password or damaged vault item".to_string())?;
    if file_key.len() != 32 {
        return Err("Invalid wrapped key".to_string());
    }

    let provided = b64_decode(provided_key)?;
    if provided.len() != 32 || !constant_time_eq(&file_key, &provided) {
        return Err("Incorrect decryption key".to_string());
    }

    Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&file_key))
        .decrypt(
            Nonce::from_slice(data_nonce),
            Payload { msg: ciphertext, aad: b"intellifile-v1-data" },
        )
        .map_err(|_| "Vault data could not be decrypted".to_string())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn js_string(value: &str) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "\"\"".to_string())
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

pub fn vault_share_html(filename: &str, uid: &str, blob: &[u8]) -> String {
    let template = r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>IntelliFile Secure Share — __FILENAME_HTML__</title>
<style>
:root{color-scheme:dark}*{box-sizing:border-box}
body{margin:0;min-height:100vh;display:grid;place-items:center;background:radial-gradient(900px 600px at 15% 10%,#1f3b33,#0b0d10 60%);color:#eef2ef;font-family:ui-sans-serif,system-ui,'Segoe UI',sans-serif;padding:24px}
.card{width:min(560px,100%);background:rgba(20,23,27,.88);border:1px solid rgba(255,255,255,.12);border-radius:20px;padding:28px;box-shadow:0 24px 80px rgba(0,0,0,.5)}
.badge{display:inline-flex;gap:8px;font-size:12px;letter-spacing:.12em;text-transform:uppercase;color:#8df596;margin-bottom:14px}
h1{font-size:24px;margin:0 0 6px}p{color:#a7b0aa;margin:0 0 20px;line-height:1.55}
label{display:block;font-size:13px;color:#c7d0ca;margin:14px 0 6px}
input{width:100%;padding:12px 14px;border-radius:10px;border:1px solid rgba(255,255,255,.16);background:#101316;color:#fff;font:inherit;outline:none}
input:focus{border-color:#16b45e;box-shadow:0 0 0 3px rgba(22,180,94,.18)}
button{margin-top:18px;width:100%;padding:12px 16px;border:0;border-radius:10px;background:#16b45e;color:#04180d;font-weight:700;font-size:15px;cursor:pointer}
.msg{margin-top:14px;font-size:13px;min-height:18px;color:#ffb4b4}.note{margin-top:16px;font-size:12px;color:#7c8781}
</style></head><body>
<div class="card">
<div class="badge">IntelliFile · AES-256-GCM secure share</div>
<h1>__FILENAME_HTML__</h1>
<p>This file is encrypted end-to-end. Enter the decryption key and password to unlock it locally. Nothing is uploaded.</p>
<label for="key">Decryption key</label><input id="key" autocomplete="off" placeholder="Base64 key">
<label for="pw">Password</label><input id="pw" type="password" autocomplete="off" placeholder="Vault password">
<button id="go">Decrypt &amp; download</button><div class="msg" id="msg"></div>
<div class="note">Share ID: __UID__</div></div>
<script>
const BLOB="__BLOB__",FILE_NAME=__FILENAME_JS__,$=id=>document.getElementById(id);
const b64ToBytes=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
$('go').onclick=async()=>{
 $('msg').textContent='';
 try{
  const keyBytes=b64ToBytes($('key').value.trim());
  if(keyBytes.length!==32) throw new Error('bad key');
  const blob=b64ToBytes(BLOB),salt=blob.slice(0,16),wrapNonce=blob.slice(16,28),wrapped=blob.slice(28,76),dataNonce=blob.slice(76,88),cipher=blob.slice(88),enc=new TextEncoder();
  const base=await crypto.subtle.importKey('raw',enc.encode($('pw').value),'PBKDF2',false,['deriveKey']);
  const wrapKey=await crypto.subtle.deriveKey({name:'PBKDF2',salt,iterations:600000,hash:'SHA-256'},base,{name:'AES-GCM',length:256},false,['decrypt']);
  const rawFileKey=await crypto.subtle.decrypt({name:'AES-GCM',iv:wrapNonce,additionalData:enc.encode('intellifile-v1-wrap'),tagLength:128},wrapKey,wrapped);
  const fileKey=await crypto.subtle.importKey('raw',keyBytes,'AES-GCM',false,['decrypt']);
  const plain=await crypto.subtle.decrypt({name:'AES-GCM',iv:dataNonce,additionalData:enc.encode('intellifile-v1-data'),tagLength:128},fileKey,cipher);
  const url=URL.createObjectURL(new Blob([plain])),a=document.createElement('a');
  a.href=url;a.download=FILE_NAME;document.body.appendChild(a);a.click();a.remove();
  setTimeout(()=>URL.revokeObjectURL(url),5000);
  $('msg').style.color='#8df596';$('msg').textContent='Decrypted successfully.';
 }catch(e){$('msg').textContent='Unable to decrypt: wrong password/key or damaged file.';}
};
</script></body></html>"##;
    template
        .replace("__BLOB__", &b64(blob))
        .replace("__UID__", &html_escape(uid))
        .replace("__FILENAME_HTML__", &html_escape(filename))
        .replace("__FILENAME_JS__", &js_string(filename))
}
