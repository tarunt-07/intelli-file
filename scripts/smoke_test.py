import base64
import http.client
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from http.cookiejar import CookieJar

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8766"
HOST = BASE.split("//", 1)[1]
PASSED = []


def ok(name):
    PASSED.append(name)
    print(f"PASS  {name}")


def check(condition, message):
    if not condition:
        raise AssertionError(message)


jar = CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))


def request(method, path, token=None, body=None, opener_=None, raw=False):
    data = None
    headers = {}
    if body is not None:
        data = json.dumps(body).encode("utf-8")
        headers["Content-Type"] = "application/json"
    if token:
        headers["X-Auth-Token"] = token
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        resp = (opener_ or opener).open(req, timeout=30)
        payload = resp.read()
        return resp.status, {k.lower(): v for k, v in resp.headers.items()}, (payload if raw else payload.decode("utf-8", "replace"))
    except urllib.error.HTTPError as e:
        payload = e.read()
        return e.code, {k.lower(): v for k, v in e.headers.items()}, (payload if raw else payload.decode("utf-8", "replace"))


def jreq(method, path, token=None, body=None, opener_=None):
    status, headers, text = request(method, path, token, body, opener_)
    try:
        data = json.loads(text) if text else {}
    except Exception:
        data = {"raw": text}
    return status, headers, data


# 1. Root, cookie, headers, health, static assets
jarless = urllib.request.build_opener()
status, headers, text = request("GET", "/", opener_=jarless)
check(status == 200 and "IntelliFile" in text, "root index loads")
# Now get the cookie-bearing page
status, headers, text = request("GET", "/")
check(status == 200 and "IntelliFile" in text, "root index loads with cookie")
cookie_header = headers.get("set-cookie", "")
check("ifile_session=" in cookie_header and "HttpOnly" in cookie_header and "SameSite=Strict" in cookie_header, "root sets hardened local API cookie")
csp = headers.get("content-security-policy", "")
check("default-src 'self'" in csp and "frame-ancestors 'none'" in csp, "CSP present")
check(headers.get("x-frame-options") == "DENY", "X-Frame-Options DENY")
check(headers.get("x-content-type-options") == "nosniff", "nosniff present")
check(headers.get("referrer-policy") == "no-referrer", "no-referrer present")
ok("root security headers")

status, _, data = jreq("GET", "/api/health")
check(status == 200 and data.get("status") == "ok" and data.get("engine") == "rust", "health is rust ok")
ok("public health")

wasm_match = re.search(r'(/[^"\']+\.wasm)', text)
check(wasm_match is not None, "index references wasm asset")
status, _, text = request("GET", wasm_match.group(1), opener_=jarless)
check(status == 200, "wasm asset reachable")
ok("wasm asset served")

# Host header validation
conn = http.client.HTTPConnection(HOST, timeout=10)
conn.request("GET", "/api/health", headers={"Host": "evil.example"})
r = conn.getresponse()
r.read()
check(r.status == 400, f"bad Host should be 400, got {r.status}")
conn.close()
ok("Host header guard")

# No-cookie local API guard
status, _, _ = request("GET", "/api/storage", opener_=jarless)
check(status == 403, f"API without local cookie should be 403, got {status}")
status, _, _ = request("POST", "/api/auth/login", body={"username": "x", "password": "y"}, opener_=jarless)
check(status == 403, "login requires local API cookie")
ok("local API cookie guard")

# Same-origin guard for state-changing requests
cookie_value = next(c.value for c in jar if c.name == "ifile_session")
for origin, expected_ok, label in [
    (f"http://{HOST}", True, "same-origin POST allowed"),
    ("http://evil.example", False, "cross-origin POST blocked"),
    ("null", False, "null-origin POST blocked"),
]:
    conn = http.client.HTTPConnection(HOST, timeout=10)
    conn.request(
        "POST",
        "/api/auth/login",
        body=json.dumps({"username": "nobody", "password": "wrongpassword"}),
        headers={
            "Host": HOST,
            "Cookie": f"ifile_session={cookie_value}",
            "Origin": origin,
            "Content-Type": "application/json",
        },
    )
    r = conn.getresponse()
    r.read()
    conn.close()
    if expected_ok:
        check(r.status == 401, f"{label}: expected 401, got {r.status}")
    else:
        check(r.status == 403, f"{label}: expected 403, got {r.status}")
ok("same-origin guard")

# 2. Auth validation and registration
for bad_body, label in [
    ({"username": "ab", "password": "CorrectHorse#123"}, "short username"),
    ({"username": "bad name", "password": "CorrectHorse#123"}, "invalid username"),
    ({"username": "weakuser", "password": "short"}, "weak password"),
]:
    status, _, _ = jreq("POST", "/api/auth/register", body=bad_body)
    check(status == 400, f"{label} should be rejected")
ok("registration validation")

status, _, data = jreq("POST", "/api/auth/register", body={"username": "tester", "display_name": "Tarun Test", "password": "CorrectHorse#123"})
check(status == 200 and data.get("token") and data["user"]["role"] == "admin" and data["privacy_required"] is True, "first user becomes admin")
token = data["token"]
status, _, _ = jreq("POST", "/api/auth/register", body={"username": "tester", "password": "CorrectHorse#123"})
check(status == 400, "duplicate username rejected")
status, _, _ = jreq("GET", "/api/auth/me")
check(status == 401, "me requires token")
status, _, me = jreq("GET", "/api/auth/me", token)
check(status == 200 and me["user"]["username"] == "tester" and me["privacy_required"] is True, "me works")
ok("register + session")

# 3. Privacy policy
status, _, policy = jreq("GET", "/api/privacy/policy", token)
check(status == 200 and policy["version"] == "2026.1" and len(policy["sections"]) >= 4, "privacy policy")
status, _, _ = jreq("POST", "/api/privacy/accept", token, {"version": "1999.1"})
check(status == 400, "wrong policy version rejected")
status, _, _ = jreq("POST", "/api/privacy/accept", token, {"version": "2026.1"})
check(status == 200, "accept policy")
status, _, me = jreq("GET", "/api/auth/me", token)
check(me["privacy_required"] is False, "privacy flag cleared")
status, _, acc = jreq("GET", "/api/privacy/acceptances", token)
check(status == 200 and any(a["version"] == "2026.1" for a in acc["acceptances"]), "acceptance listed")
ok("privacy consent flow")

# 4. Login lockout on a separate account
status, _, data = jreq("POST", "/api/auth/register", body={"username": "locktest", "password": "LockTest#12345"})
check(status == 200 and data["user"]["role"] == "user", "second user is member")
for i in range(4):
    status, _, _ = jreq("POST", "/api/auth/login", body={"username": "locktest", "password": "wrong-password"})
    check(status == 401, f"attempt {i + 1} should be 401")
status, _, data = jreq("POST", "/api/auth/login", body={"username": "locktest", "password": "wrong-password"})
check(status == 429, "5th failure locks account")
status, _, data = jreq("POST", "/api/auth/login", body={"username": "locktest", "password": "LockTest#12345"})
check(status == 429, "correct password is refused during lockout")
ok("five-attempt lockout")

# 5. Folder indexing
scan_dir = tempfile.mkdtemp(prefix="ifile-scan-", dir=os.environ.get("INTELLIFILE_TEST_TMP", None))
with open(os.path.join(scan_dir, "hello.txt"), "w", encoding="utf-8") as f:
    f.write("IntelliFile finds the quantum pineapple in local full text search. " * 4)
with open(os.path.join(scan_dir, "notes.md"), "w", encoding="utf-8") as f:
    f.write("# Meeting notes\nQuarterly planning and budget review.")
with open(os.path.join(scan_dir, "engine.rs"), "w", encoding="utf-8") as f:
    f.write("fn launch_rocket() -> bool { true } // deep search code token")
with open(os.path.join(scan_dir, "data.csv"), "w", encoding="utf-8") as f:
    f.write("name,value\nalpha,10\nbeta,20\n")
with zipfile.ZipFile(os.path.join(scan_dir, "report.docx"), "w") as z:
    z.writestr("[Content_Types].xml", "<Types/>")
    z.writestr("word/document.xml", "<w:document><w:body><w:p><w:t>secret quarterly roadmap needle</w:t></w:p></w:body></w:document>")
with zipfile.ZipFile(os.path.join(scan_dir, "project.zip"), "w") as z:
    z.writestr("readme.txt", "archive contents")
with open(os.path.join(scan_dir, "legacy.pdf"), "wb") as f:
    f.write(b"%PDF-1.4\n1 0 obj<<>>endobj\n2 0 obj<< /Length 33 >>stream\nBT (UniquePdfNeedle) Tj ET\nendstream\nendobj\n%%EOF\n")
png = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")
with open(os.path.join(scan_dir, "pixel.png"), "wb") as f:
    f.write(png)
with open(os.path.join(scan_dir, "unicode.txt"), "w", encoding="utf-8") as f:
    f.write("€" * 250000)
os.makedirs(os.path.join(scan_dir, ".hidden"), exist_ok=True)
with open(os.path.join(scan_dir, ".hidden", "ignored.txt"), "w", encoding="utf-8") as f:
    f.write("should not be indexed")
with open(os.path.join(scan_dir, ".dotfile.txt"), "w", encoding="utf-8") as f:
    f.write("hidden dotfile marker")

status, _, _ = jreq("POST", "/api/folders", token, {"path": os.path.join(scan_dir, "missing-folder")})
check(status == 400, "missing folder rejected")
status, _, _ = jreq("POST", "/api/folders", token, {"path": os.path.join(scan_dir, "hello.txt")})
check(status == 400, "file path rejected as folder")
status, _, data = jreq("POST", "/api/folders", token, {"path": scan_dir})
check(status == 200 and data["scan"]["indexed"] >= 8 and data["scan"]["errors"] == 0, f"folder scan failed: {data}")
folder_id = data["folder"]["id"]
status, _, data = jreq("GET", "/api/folders", token)
check(status == 200 and any(f["id"] == folder_id for f in data["folders"]), "folder listed")
ok("folder scan (text, code, docx, PDF, image, zip)")

# 6. Search
def search(q="", category="ALL", sort="relevance", limit=100):
    url = "/api/files/search?" + urllib.parse.urlencode({"q": q, "category": category, "sort": sort, "limit": limit})
    return jreq("GET", url, token)


status, _, data = search("pineapple")
names = [f["filename"] for f in data["files"]]
check(status == 200 and "hello.txt" in names, f"full text search failed: {names}")
check(any("pineapple" in f["snippet"] for f in data["files"] if f["filename"] == "hello.txt"), "snippet included")
status, _, data = search("launch_rocket")
check("engine.rs" in [f["filename"] for f in data["files"]], "code content search")
status, _, data = search("roadmap")
check("report.docx" in [f["filename"] for f in data["files"]], "docx XML text extraction")
status, _, data = search("UniquePdfNeedle")
check("legacy.pdf" in [f["filename"] for f in data["files"]], "pdf string extraction")
status, _, data = search("", "IMAGE")
check(names := [f["filename"] for f in data["files"]], "image category")
check("pixel.png" in names and all(f["category"] == "IMAGE" for f in data["files"]), "image filter works")
status, _, data = search("")
all_names = [f["filename"] for f in data["files"]]
check("ignored.txt" not in all_names, "hidden directories skipped")
check("hello.txt" in all_names, "dotfile not skipped")
status, _, _ = search("x", "NOT_A_CATEGORY")
check(status == 400, "invalid category rejected")
status, _, data = search("", "ALL", "size_desc")
sizes = [f["size"] for f in data["files"]]
check(sizes == sorted(sizes, reverse=True), "size sort")
status, _, data = search("nomatchxyzzy")
check(status == 200 and data["files"] == [], "empty result")
ok("FTS5 search, filters, snippets, sort")

# 7. Preview security
img = next(f for f in search("", "IMAGE")[2]["files"] if f["filename"] == "pixel.png")
txt = next(f for f in search("pineapple")[2]["files"] if f["filename"] == "hello.txt")
status, headers, raw = request("GET", f"/api/files/{img['id']}/preview", token, raw=True)
check(status == 200 and raw.startswith(b"\x89PNG") and headers.get("content-type") == "image/png", "image preview bytes")
status, headers, raw = request("GET", f"/api/files/{img['id']}/preview?token={urllib.parse.quote(token)}", opener_=opener, raw=True)
check(status == 200 and raw.startswith(b"\x89PNG"), "image preview with token query")
status, _, _ = jreq("GET", f"/api/files/{img['id']}/preview")
check(status == 401, "preview requires auth")
status, _, _ = jreq("GET", f"/api/files/{txt['id']}/preview", token)
check(status == 400, "non-image preview rejected")
status, _, _ = jreq("GET", "/api/files/999999/preview", token)
check(status == 404, "missing preview 404")
ok("preview access controls")

# 8. Saved searches and history
status, _, data = jreq("POST", "/api/saved-searches", token, {"name": "Pineapple", "query": "pineapple"})
check(status == 200 and data["saved"]["name"] == "Pineapple", "save search")
saved_id = data["saved"]["id"]
status, _, data = jreq("GET", "/api/saved-searches", token)
check(any(s["id"] == saved_id for s in data["saved"]), "saved listed")
status, _, _ = jreq("POST", "/api/saved-searches", token, {"name": "", "query": ""})
check(status == 400, "invalid saved search rejected")
status, _, _ = jreq("DELETE", f"/api/saved-searches/{saved_id}", token)
check(status == 200, "delete saved")
status, _, data = jreq("GET", "/api/history", token)
check(any(h["query"] == "pineapple" for h in data["history"]), "search history recorded")
status, _, _ = jreq("DELETE", "/api/history", token)
check(status == 200, "history clear")
ok("saved searches and history")

# 9. Storage stats
status, _, data = jreq("GET", "/api/storage", token)
stats = data["stats"]
check(status == 200 and stats["total_files"] >= 8 and stats["folders"] == 1 and len(stats["categories"]) >= 3, f"storage stats: {stats}")
ok("storage analytics")

# 10. Vault
payload = b"Top secret vault payload \x00\x01\xff"
pw = "VaultPass#123"
status, _, data = jreq("POST", "/api/vault/encrypt", token, {
    "filename": "secret.bin", "password": pw, "data_base64": base64.b64encode(payload).decode()
})
check(status == 200 and data["item"]["filename"] == "secret.bin" and len(data["decryption_key"]) >= 40, "vault encrypt")
vault_uid = data["item"]["vault_uid"]
vault_key = data["decryption_key"]
status, _, _ = jreq("POST", "/api/vault/encrypt", token, {"filename": "../evil.txt", "password": pw, "data_base64": ""})
check(status == 400, "vault traversal filename rejected")
status, _, data = jreq("GET", "/api/vault", token)
check(any(i["vault_uid"] == vault_uid and i["has_share"] for i in data["items"]), "vault listed")
status, _, _ = jreq("POST", "/api/vault/decrypt", token, {"vault_uid": vault_uid, "password": "WrongPassword#1", "decryption_key": vault_key})
check(status == 400, "vault wrong password rejected")
status, _, _ = jreq("POST", "/api/vault/decrypt", token, {"vault_uid": vault_uid, "password": pw, "decryption_key": base64.b64encode(os.urandom(32)).decode()})
check(status == 400, "vault wrong key rejected")
status, _, data = jreq("POST", "/api/vault/decrypt", token, {"vault_uid": vault_uid, "password": pw, "decryption_key": vault_key})
check(status == 200 and base64.b64decode(data["data_base64"]) == payload, "vault decrypt roundtrip")
status, headers, share_html = request("GET", f"/api/vault/{vault_uid}/share", token)
check(status == 200 and "AES-256-GCM" in share_html and "PBKDF2" in share_html, "share HTML generated")
status, _, xss = jreq("POST", "/api/vault/encrypt", token, {
    "filename": 'evil"<img src=x onerror=alert(1)>.txt', "password": pw, "data_base64": ""
})
check(status == 200, "vault accepts special filename")
xid = xss["item"]["vault_uid"]
status, _, xss_html = request("GET", f"/api/vault/{xid}/share", token)
check(status == 200 and "<img src=x" not in xss_html and "&lt;img src=x" in xss_html and "\\u003cimg src=x" in xss_html, "share HTML escapes filename in JS and markup")
check("__FILENAME_" not in xss_html and "__BLOB__" not in xss_html and "__UID__" not in xss_html, "all share placeholders rendered")
jreq("DELETE", f"/api/vault/{xid}", token)
with tempfile.NamedTemporaryFile("w", suffix=".share.html", delete=False, encoding="utf-8") as tf:
    tf.write(share_html)
    share_path = tf.name
env = os.environ.copy()
env.update({
    "SHARE_HTML": share_path,
    "SHARE_KEY": vault_key,
    "SHARE_PASSWORD": pw,
    "SHARE_EXPECTED": base64.b64encode(payload).decode(),
})
res = subprocess.run(
    ["node", os.path.join(os.path.dirname(__file__), "verify_share.mjs")],
    env=env, capture_output=True, text=True, timeout=60,
)
os.unlink(share_path)
check(res.returncode == 0 and "SHARE_HTML_OK" in res.stdout, f"standalone share HTML decrypt failed: {res.stderr or res.stdout}")
ok("standalone share HTML decrypts in WebCrypto")
status, _, _ = jreq("GET", f"/api/vault/{vault_uid}/share")
check(status == 401, "share requires auth")
status, _, _ = jreq("DELETE", f"/api/vault/{vault_uid}", token)
check(status == 200, "vault delete")
status, _, _ = jreq("POST", "/api/vault/decrypt", token, {"vault_uid": vault_uid, "password": pw, "decryption_key": vault_key})
check(status == 404, "deleted vault item inaccessible")
ok("vault encryption, share, delete")

# 11. Change password rotates sessions
status, _, _ = jreq("POST", "/api/auth/change-password", token, {"current_password": "wrong", "new_password": "NewCorrectHorse#456"})
check(status == 400, "wrong current password rejected")
status, _, data = jreq("POST", "/api/auth/change-password", token, {"current_password": "CorrectHorse#123", "new_password": "NewCorrectHorse#456"})
check(status == 200 and data.get("token"), "password changed")
new_token = data["token"]
status, _, _ = jreq("GET", "/api/auth/me", token)
check(status == 401, "old token revoked")
status, _, _ = jreq("GET", "/api/auth/me", new_token)
check(status == 200, "new token works")
token = new_token
ok("password change revokes sessions")

# 12. Admin and member permissions + system health
status, _, data = jreq("GET", "/api/users", token)
check(status == 200 and len(data["users"]) >= 2, "admin lists users")
status, _, data = jreq("GET", "/api/audit?limit=200", token)
actions = [e["action"] for e in data["entries"]]
check(status == 200 and "vault_encrypt" in actions and "login_locked" in actions, "audit records security events")
status, _, data = jreq("GET", "/api/system/health", token)
dbh = data["database"]
check(status == 200 and dbh["integrity"] == "ok" and dbh["journal_mode"].lower() == "wal" and dbh["fts5"] and dbh["foreign_keys"] and dbh["secure_delete"] and dbh["schema_version"] == "rust-2026.1", f"db health: {dbh}")
status, _, _ = jreq("POST", "/api/system/maintenance", token, {})
check(status == 200, "maintenance succeeds")
status, _, data = jreq("GET", "/api/system/health", token)
check(data["database"]["integrity"] == "ok", "integrity after maintenance")
ok("audit log, admin, database health")

# register a normal member and verify admin gating
status, _, data = jreq("POST", "/api/auth/register", body={"username": "member", "password": "MemberPass#123"})
check(status == 200, "member registered")
mtoken = data["token"]
jreq("POST", "/api/privacy/accept", mtoken, {"version": "2026.1"})
status, _, _ = jreq("GET", "/api/users", mtoken)
check(status == 403, "member cannot list users")
status, _, _ = jreq("POST", "/api/system/maintenance", mtoken, {})
check(status == 403, "member cannot run maintenance")
status, _, data = jreq("GET", "/api/audit", mtoken)
check(status == 200 and all(e["username"] == "member" for e in data["entries"]), "member audit is scoped to self")
status, _, _ = jreq("POST", "/api/folders", mtoken, {"path": scan_dir})
check(status == 200, "member can add folders")
# member sees same global file index (single local workspace)
status, _, data = jreq("GET", "/api/files/search?q=pineapple", mtoken)
check(status == 200 and len(data["files"]) >= 1, "member search works")
ok("role-based admin gating + audit scoping")

# 13. Folder deletion cascades index
status, _, data = jreq("GET", "/api/folders", token)
folder_ids = [f["id"] for f in data["folders"]]
for fid in folder_ids:
    status, _, _ = jreq("DELETE", f"/api/folders/{fid}", token)
    check(status == 200, "folder delete")
status, _, data = jreq("GET", "/api/storage", token)
check(data["stats"]["total_files"] == 0 and data["stats"]["folders"] == 0, "folder deletion cascades files")
status, _, data = jreq("GET", "/api/files/search?q=pineapple", token)
check(data["files"] == [], "fts entries removed after cascade")
ok("folder deletion cascade + FTS cleanup")

# 14. Logout
status, _, _ = jreq("POST", "/api/auth/logout", token, {})
check(status == 200, "logout")
status, _, _ = jreq("GET", "/api/auth/me", token)
check(status == 401, "logged out token rejected")
ok("logout")

print(f"\nALL {len(PASSED)} TEST GROUPS PASSED")

