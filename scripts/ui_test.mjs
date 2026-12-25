const CDP_PORT = process.env.UI_CDP_PORT || "9225";
const BASE = process.env.UI_BASE || "http://127.0.0.1:8768";
const SCAN_DIR = process.env.UI_SCAN_DIR || "D:\\Dev\\Temp\\ui-scan-files";
const PASSED = [];
const errors = [];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function check(cond, message) {
  if (!cond) throw new Error(message);
}
function ok(name) {
  PASSED.push(name);
  console.log(`PASS  ${name}`);
}

async function main() {
  let pages;
  for (let i = 0; i < 60; i++) {
    try {
      pages = await (await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`)).json();
      if (pages.some((p) => p.type === "page")) break;
    } catch {}
    await sleep(250);
  }
  const page = (pages || []).find((p) => p.type === "page");
  check(page, "no Chrome page target found");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", reject, { once: true });
  });
  let id = 0;
  const pending = new Map();
  ws.addEventListener("message", (event) => {
    const msg = JSON.parse(event.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(`${msg.error.message}`));
      else resolve(msg.result);
      return;
    }
    if (msg.method === "Runtime.exceptionThrown") {
      const d = msg.params.exceptionDetails;
      errors.push(`exception: ${d.exception?.description || d.text}`);
    } else if (msg.method === "Runtime.consoleAPICalled" && msg.params.type === "error") {
      errors.push(`console.error: ${msg.params.args.map((a) => a.value ?? a.description ?? "").join(" ")}`);
    } else if (msg.method === "Log.entryAdded" && (msg.params.entry.level === "error" || (msg.params.entry.level === "warning" && !msg.params.entry.text.includes("subresource integrity") && !msg.params.entry.text.includes("integrity")))) {
      errors.push(`log.${msg.params.entry.level}: ${msg.params.entry.text}`);
    } else if (msg.method === "Network.responseReceived" && msg.params.response.status >= 400) {
      errors.push(`http ${msg.params.response.status}: ${msg.params.response.url}`);
    } else if (msg.method === "Network.loadingFailed" && !msg.params.canceled) {
      errors.push(`network failed: ${msg.params.errorText} ${msg.params.requestId}`);
    }
  });
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const n = ++id;
      pending.set(n, { resolve, reject });
      ws.send(JSON.stringify({ id: n, method, params }));
    });

  async function evaluate(expression) {
    const r = await send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
      userGesture: true,
    });
    if (r.exceptionDetails) {
      throw new Error(`evaluate failed: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text}`);
    }
    return r.result.value;
  }

  async function waitFor(expression, label, timeout = 20000) {
    const start = Date.now();
    while (Date.now() - start < timeout) {
      try {
        if (await evaluate(`Boolean(${expression})`)) return;
      } catch {}
      await sleep(120);
    }
    const text = await evaluate(`document.body ? document.body.innerText.slice(0, 800) : ''`).catch(() => "");
    throw new Error(`Timed out waiting for ${label}. Body: ${text}`);
  }

  await send("Runtime.enable");
  await send("Page.enable");
  await send("Log.enable");
  await send("Network.enable");
  await send("Emulation.setDeviceMetricsOverride", {
    width: 1440,
    height: 950,
    deviceScaleFactor: 1,
    mobile: false,
  });

  await send("Page.navigate", { url: BASE + "/" });
  await waitFor(`document.body && document.body.innerText.includes('Unlock IntelliFile')`, "login page");
  check((await evaluate("document.title")).includes("IntelliFile"), "page title");
  const initial = (await evaluate("document.body.innerText")).toLowerCase();
  check(initial.includes("find anything.") && initial.includes("100% offline"), "auth hero content");
  ok("login page renders via WASM");

  await evaluate(`(() => {
    const b = [...document.querySelectorAll('button')].find(x => x.textContent.trim() === 'Create one');
    if (!b) throw new Error('create button not found');
    b.click();
  })()`);
  await waitFor(`document.querySelectorAll('.auth-card input').length === 4`, "register form");

  await evaluate(`(() => {
    const set = (el, v) => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
      setter.call(el, v);
      el.dispatchEvent(new Event('input', { bubbles: true }));
    };
    const inputs = [...document.querySelectorAll('.auth-card input')];
    set(inputs[0], 'ui_tester');
    set(inputs[1], 'UI Tester');
    set(inputs[2], 'UiPass#12345');
    set(inputs[3], 'UiPass#12345');
  })()`);
  await sleep(150);
  await evaluate(`(() => {
    const b = [...document.querySelectorAll('button')].find(x => x.textContent.includes('Create local account'));
    if (!b) throw new Error('register submit not found');
    b.click();
  })()`);
  await waitFor(`document.querySelector('.privacy-page')`, "privacy page");
  await waitFor(`document.querySelectorAll('.policy-item').length >= 5`, "privacy sections");
  const policy = (await evaluate("document.body.innerText")).toLowerCase();
  check(policy.includes("600,000 iterations"), "privacy policy shows 600k PBKDF2");
  ok("registration and privacy gate render");

  await evaluate(`document.querySelector('.consent input').click()`);
  await waitFor(`!document.querySelector('.privacy-card .btn.primary').disabled`, "consent enabled");
  await evaluate(`document.querySelector('.privacy-card .btn.primary').click()`);
  await waitFor(`document.querySelector('.app-shell') && document.querySelector('.sidebar')`, "app shell");
  check((await evaluate("localStorage.getItem('ifile_token') || ''")).length > 20, "session token stored");
  check((await evaluate("document.cookie")) === "", "HttpOnly local API cookie hidden from JS");
  ok("privacy consent unlocks workspace shell");

  const nav = async (label, marker) => {
    await evaluate(`(() => {
      const b = [...document.querySelectorAll('.sidebar button.nav-item')].find(x => x.textContent.trim() === ${JSON.stringify(label)});
      if (!b) throw new Error('nav button missing: ' + ${JSON.stringify(label)});
      b.click();
    })()`);
    await waitFor(marker, label + " view");
  };

  await nav("Folders", `document.body.innerText.includes('Add a folder to index')`);
  await evaluate(`(() => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    const el = document.querySelector('.add-folder-panel input.grow');
    setter.call(el, ${JSON.stringify(SCAN_DIR)});
    el.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await sleep(100);
  await evaluate(`(() => {
    const b = [...document.querySelectorAll('.add-folder-panel button')].find(x => x.textContent.includes('Add & index'));
    b.click();
  })()`);
  await waitFor(`document.querySelector('.scan-result') && document.body.innerText.includes('Indexed')`, "folder scan result", 30000);
  await waitFor(`document.querySelector('.folder-card') && document.body.innerText.includes('ui-note.txt') === false`, "folder card");
  const folderText = await evaluate("document.body.innerText");
  check(folderText.includes(SCAN_DIR) && /indexed files/.test(folderText), "folder card lists path and indexed count");
  ok("folders UI adds and indexes real folder");

  await evaluate(`(() => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    const el = document.querySelector('.topbar .top-search input');
    setter.call(el, 'UIUNIQUEWORD');
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.closest('form').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  })()`);
  await waitFor(`document.querySelector('.topbar .top-search input').value === 'UIUNIQUEWORD'`, "search box bound");
  await nav("Search files", `document.querySelector('.files-table, .file-list, .result, .page')`);
  await waitFor(`document.body.innerText.includes('ui-note.txt')`, "search result file", 15000);
  const results = await evaluate(`(() => {
    const row = [...document.querySelectorAll('*')].find(el => el.children.length === 0 && el.textContent.trim() === 'ui-note.txt');
    if (!row) return '';
    return (row.closest('tr') || row.closest('.file-row') || row.parentElement.parentElement).innerText;
  })()`);
  check(results.includes("UIUNIQUEWORD"), "search snippet shows matching content");
  ok("full-text search UI shows matching file and snippet");

  await nav("Gallery", `document.body.innerText.includes('Gallery') && document.querySelector('.page')`);
  await waitFor(`document.querySelectorAll('.gallery-grid img, .gallery-grid .gallery-item, img.preview-img').length >= 1`, "gallery image", 10000);
  ok("gallery renders indexed image");

  await nav("Secure vault", `document.body.innerText.includes('Add to vault')`);
  const vaultText = await evaluate("document.body.innerText");
  check(vaultText.includes("PBKDF2 600k"), "vault UI shows 600k");
  await evaluate(`(() => {
    const dt = new DataTransfer();
    dt.items.add(new File(['ui secret payload 123'], 'ui-secret.txt', { type: 'text/plain' }));
    const inp = document.querySelector('.vault-form-panel input[type=file]');
    inp.files = dt.files;
    inp.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor(`document.querySelector('.file-picker-name') && document.querySelector('.file-picker-name').textContent.includes('ui-secret.txt')`, "vault file selected");
  await evaluate(`(() => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    const el = document.querySelector('.vault-form-panel input.input[type=password]');
    setter.call(el, 'VaultUiPass#123');
    el.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await waitFor(`!document.querySelector('.vault-form-panel button[type=submit]').disabled`, "vault encrypt enabled");
  await evaluate(`document.querySelector('.vault-form-panel button[type=submit]').click()`);
  await waitFor(`document.querySelector('.key-box') && document.querySelector('.vault-item')`, "vault item created", 20000);
  const vaultKey = await evaluate(`document.querySelector('.key-box code').textContent.trim()`);
  check(vaultKey.length > 20, "decryption key displayed");
  const itemText = await evaluate(`document.querySelector('.vault-item').innerText`);
  check(itemText.includes("ui-secret.txt") && itemText.includes("ui secret payload 123") === false, "vault item metadata shown");
  ok("vault UI encrypts uploaded file and displays key");

  await evaluate(`(() => {
    const b = [...document.querySelectorAll('.vault-item button')].find(x => x.textContent.includes('Decrypt'));
    if (!b) throw new Error('decrypt button missing');
    b.click();
  })()`);
  await waitFor(`document.querySelector('.decrypt-form')`, "decrypt form");
  await evaluate(`(() => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    const inputs = [...document.querySelectorAll('.decrypt-form input')];
    setter.call(inputs[0], 'VaultUiPass#123');
    inputs[0].dispatchEvent(new Event('input', { bubbles: true }));
    setter.call(inputs[1], ${JSON.stringify(vaultKey)});
    inputs[1].dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await sleep(100);
  await evaluate(`document.querySelector('.decrypt-form button[type=submit]').click()`);
  await waitFor(`document.body.innerText.includes('Decrypted locally and downloaded')`, "vault decrypt toast", 15000);
  ok("vault UI decrypts with password and key");

  await nav("Storage", `document.body.innerText.includes('Breakdown by category')`);
  await waitFor(`document.querySelectorAll('.stat-card').length === 4`, "storage stats");
  const storageText = await evaluate("document.body.innerText");
  check(storageText.includes("Indexed files") && storageText.includes("DOCUMENT"), "storage categories rendered");
  ok("storage analytics UI");

  await nav("Activity", `document.body.innerText.includes('LOCAL AUDIT TRAIL') || document.body.innerText.includes('Audit')`);
  await waitFor(`document.body.innerText.toLowerCase().includes('folder scan') && document.body.innerText.toLowerCase().includes('vault encrypt')`, "audit entries", 10000);
  ok("activity/audit UI");

  await nav("Settings", `document.body.innerText.includes('Local database health')`);
  await waitFor(`document.body.innerText.includes('rust-2026.1') && document.body.innerText.includes('Local accounts')`, "settings health + users", 10000);
  const settingsText = await evaluate("document.body.innerText");
  check(settingsText.includes("Argon2id") && settingsText.includes("PBKDF2-SHA256 600k") && settingsText.includes("ui_tester"), "settings security and accounts");
  await evaluate(`(() => {
    const b = [...document.querySelectorAll('button')].find(x => x.textContent.includes('Optimize, analyze'));
    if (!b) throw new Error('maintenance button missing');
    b.click();
  })()`);
  await waitFor(`document.body.innerText.includes('Database optimized, analyzed and vacuumed')`, "maintenance toast", 15000);
  ok("settings UI shows DB health, users, maintenance");

  await evaluate(`document.querySelector('button[title="Sign out"]').click()`);
  await waitFor(`document.body.innerText.includes('Unlock IntelliFile')`, "logout returns to login");
  check((await evaluate("localStorage.getItem('ifile_token')")) === null, "token cleared on logout");
  ok("logout UI");

  check(errors.length === 0, `browser errors: ${errors.join(" | ")}`);
  ok("zero browser console/network/HTTP errors");

  console.log(`\nALL ${PASSED.length} UI GROUPS PASSED`);
  ws.close();
}

main().catch((e) => {
  console.error("UI TEST FAILED:", e.message);
  if (errors.length) console.error("Recorded errors:", errors.join("\n"));
  process.exit(1);
});
