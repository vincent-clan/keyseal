// Isolated-world bridge for WebAuthn requests coming from page.js. It shows
// the Keyseal approval/unlock dialog in a closed shadow root, forwards the
// approved request to the native host, and returns base64url response fields.

(() => {
  if (globalThis.__keysealBridgeInstalled) return;
  globalThis.__keysealBridgeInstalled = true;

  const T = (zh, ...args) => globalThis.KeysealI18n.t(zh, ...args);

  const CHANNEL = "keyseal.webauthn";
  const queue = [];
  let active = null;

  function sendNative(method, params) {
    return new Promise((resolve, reject) => {
      try {
        chrome.runtime.sendMessage(
          { type: "keyseal.native", method, params: params || {} },
          (response) => {
            if (chrome.runtime.lastError) {
              reject({
                code: "native_unavailable",
                message: chrome.runtime.lastError.message || T("无法连接本地桥接"),
              });
              return;
            }
            if (!response) {
              reject({ code: "native_unavailable", message: T("本地桥接没有响应") });
              return;
            }
            if (response.ok) resolve(response.result);
            else reject(response.error || { code: "native_error", message: T("本地桥接返回错误") });
          }
        );
      } catch (err) {
        reject({
          code: "native_unavailable",
          message: err && err.message ? err.message : T("扩展上下文不可用，请刷新页面"),
        });
      }
    });
  }

  function bytesToBase64Url(bytes) {
    let binary = "";
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      binary += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
    }
    return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
  }

  function mapNativeError(err) {
    const code = err && err.code;
    const message = (err && err.message) || T("Keyseal 操作失败");
    if (code === "credential_exists") return { name: "InvalidStateError", message };
    if (code === "invalid_params" || code === "passkey_failed") return { name: "NotSupportedError", message };
    if (code === "forbidden") return { name: "SecurityError", message };
    return { name: "NotAllowedError", message };
  }

  function toPage(id, payload) {
    window.postMessage({ channel: CHANNEL, direction: "to-page", id, ...payload }, "*");
  }

  function normalizeCredList(list) {
    if (!Array.isArray(list)) return [];
    return list
      .slice(0, 64)
      .map((entry) => ({
        type: typeof (entry && entry.type) === "string" ? entry.type.slice(0, 32) : "public-key",
        id_b64: typeof (entry && entry.id_b64) === "string" ? entry.id_b64.slice(0, 2048) : "",
        transports: Array.isArray(entry && entry.transports)
          ? entry.transports.slice(0, 8).map((value) => String(value).slice(0, 32))
          : [],
      }))
      .filter((entry) => entry.id_b64);
  }

  function normalizeOptions(raw) {
    if (!raw || typeof raw !== "object") return null;
    const text = (value, max) => (typeof value === "string" ? value.slice(0, max) : "");
    return {
      rp_id: text(raw.rp_id, 253).trim().toLowerCase(),
      rp_name: text(raw.rp_name, 256),
      user_id_b64: text(raw.user_id_b64, 512),
      user_name: text(raw.user_name, 256),
      user_display_name: text(raw.user_display_name, 256),
      challenge_b64: text(raw.challenge_b64, 512),
      pub_key_cred_params: Array.isArray(raw.pub_key_cred_params)
        ? raw.pub_key_cred_params.slice(0, 32).map((param) => ({
            type: text(param && param.type, 32),
            alg: Number(param && param.alg) || 0,
          }))
        : [],
      exclude_credentials: normalizeCredList(raw.exclude_credentials),
      allow_credentials: normalizeCredList(raw.allow_credentials),
    };
  }

  function rpAllowed(rpId) {
    const host = (location.hostname || "").toLowerCase().replace(/\.$/, "");
    const rp = String(rpId || "").toLowerCase().replace(/\.$/, "");
    if (!host || !rp || rp.includes(":") || rp.includes("/") || rp.startsWith(".")) return false;
    if (host === rp) return true;
    if (host.includes(":") || /^[0-9.]+$/.test(host)) return false;
    return host.endsWith("." + rp);
  }

  function sameActive(req) {
    return active === req;
  }

  function closeOverlay(req) {
    if (req && req.ui && req.ui.host) {
      req.ui.host.remove();
      req.ui = null;
    }
    if (active === req) active = null;
    pumpQueue();
  }

  function finishWith(req, payload) {
    if (!sameActive(req)) return;
    toPage(req.id, payload);
    closeOverlay(req);
  }

  function finishSuccess(req, result) {
    finishWith(req, { result });
  }

  function finishError(req, error) {
    finishWith(req, { error });
  }

  function finishFallback(req) {
    finishWith(req, { fallback: true });
  }

  function finishNativeError(req, err) {
    const mapped = mapNativeError(err);
    if (err && err.code === "locked") {
      showUnlock(req, mapped.message);
      return;
    }
    finishError(req, mapped);
  }

  function cancelActive() {
    if (!active) return;
    finishError(active, { name: "NotAllowedError", message: T("用户取消了通行密钥操作") });
  }

  const overlayTemplate = `
    <style>
      :host { all: initial; }
      * { box-sizing: border-box; }
      .backdrop {
        position: fixed; inset: 0; z-index: 2147483647;
        display: flex; align-items: center; justify-content: center;
        padding: 20px; background: rgba(6, 10, 22, 0.52);
        backdrop-filter: blur(6px);
        font: 14px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", "Microsoft YaHei", sans-serif;
        color: #121826;
      }
      .card {
        width: min(420px, calc(100vw - 32px));
        background: #ffffff; border: 1px solid #e2e6ef; border-radius: 16px;
        box-shadow: 0 24px 70px rgba(4, 10, 30, 0.38);
        overflow: hidden;
      }
      .head {
        display: flex; align-items: center; gap: 10px;
        padding: 16px 18px 12px; border-bottom: 1px solid #eef1f6;
      }
      .logo {
        width: 32px; height: 32px; border-radius: 9px; background: #0a84ff; color: #fff;
        display: grid; place-items: center; font-weight: 800; font-size: 16px;
      }
      .brand-name { font-weight: 700; font-size: 15px; line-height: 1.2; }
      .brand-sub { font-size: 11px; color: #6b7487; }
      .body { padding: 16px 18px 8px; }
      h2 { margin: 0 0 4px; font-size: 17px; line-height: 1.3; }
      .desc { margin: 0 0 10px; color: #5b6476; font-size: 12.5px; white-space: pre-wrap; }
      .meta {
        display: flex; align-items: center; gap: 8px; margin: 0 0 12px;
        padding: 8px 10px; border-radius: 9px; background: #f4f6fb;
        color: #3a4459; font-size: 12px;
      }
      .meta strong { color: #121826; }
      .section { margin-top: 4px; }
      label { display: block; margin-bottom: 6px; color: #5b6476; font-size: 11.5px; font-weight: 600; }
      input[type="password"] {
        width: 100%; padding: 9px 11px; border: 1px solid #d5dbe8; border-radius: 8px;
        background: #f6f8fc; color: #121826; font: inherit; outline: none;
      }
      input[type="password"]:focus { border-color: #0a84ff; box-shadow: 0 0 0 3px rgba(10,132,255,.18); }
      .list { display: flex; flex-direction: column; gap: 8px; max-height: 210px; overflow-y: auto; }
      .row {
        display: flex; align-items: center; gap: 9px; margin: 0;
        padding: 9px 10px; border: 1px solid #e2e6ef; border-radius: 9px;
        background: #f8faff; cursor: pointer; font-weight: 400; color: #121826;
      }
      .row:has(input:checked) { border-color: #0a84ff; background: #edf5ff; }
      .row input { accent-color: #0a84ff; margin: 0; }
      .row-text { min-width: 0; }
      .row-title { font-size: 12.5px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
      .row-sub { font-size: 11px; color: #6b7487; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
      .error {
        margin-top: 10px; padding: 8px 10px; border-radius: 8px;
        background: #fff0ef; border: 1px solid #ffc9c5; color: #a3251c; font-size: 12px;
      }
      .foot {
        display: flex; align-items: center; justify-content: space-between; gap: 10px;
        padding: 12px 18px 16px; border-top: 1px solid #eef1f6; margin-top: 10px;
      }
      button { font: inherit; cursor: pointer; border: 0; border-radius: 8px; padding: 8px 13px; }
      button:disabled { opacity: .5; cursor: default; }
      .link { padding: 6px 0; background: transparent; color: #0a84ff; font-size: 12px; }
      .link:hover { text-decoration: underline; }
      .actions { display: flex; gap: 8px; }
      .ghost { background: #f2f4f8; color: #3a4459; }
      .ghost:hover { background: #e8ebf2; }
      .primary { background: #0a84ff; color: #fff; font-weight: 600; }
      .primary:hover:not(:disabled) { background: #0070e0; }
      @media (prefers-color-scheme: dark) {
        .backdrop { color: #f3f5f9; }
        .card { background: #1c1f26; border-color: #2e3340; }
        .head, .foot { border-color: #2b303b; }
        .brand-sub, .desc, label { color: #9aa3b5; }
        .meta { background: #252a34; color: #c6cedc; }
        .meta strong { color: #f3f5f9; }
        input[type="password"] { background: #14171d; border-color: #323846; color: #f3f5f9; }
        .row { background: #20242d; border-color: #323846; color: #f3f5f9; }
        .row:has(input:checked) { background: #16263c; border-color: #0a84ff; }
        .row-sub { color: #9aa3b5; }
        .error { background: #3a1d1c; border-color: #6b2a27; color: #ffb4ad; }
        .ghost { background: #2a2f3a; color: #d7deeb; }
        .ghost:hover { background: #353c4a; }
      }
    </style>
    <div class="backdrop">
      <div class="card" role="dialog" aria-modal="true" aria-label="${T("Keyseal 通行密钥")}">
        <div class="head">
          <div class="logo">K</div>
          <div>
            <div class="brand-name">Keyseal</div>
            <div class="brand-sub">${T("通行密钥 · Passkey")}</div>
          </div>
        </div>
        <div class="body">
          <h2 id="title"></h2>
          <p id="desc" class="desc"></p>
          <div class="meta"><span>${T("网站")}</span><strong id="site"></strong></div>
          <div id="unlockSection" class="section" hidden>
            <label for="masterPassword">${T("输入主密码以解锁 Keyseal 保险库")}</label>
            <input id="masterPassword" type="password" autocomplete="off" placeholder="${T("主密码")}" />
            <div style="margin-top:10px">
              <button id="unlockButton" class="primary" type="button">${T("解锁")}</button>
            </div>
          </div>
          <div id="chooseSection" class="section" hidden>
            <label>${T("选择通行密钥")}</label>
            <div id="passkeyList" class="list"></div>
          </div>
          <div id="errorBox" class="error" hidden></div>
        </div>
        <div class="foot">
          <button id="fallbackButton" class="link" type="button">${T("使用系统通行密钥")}</button>
          <div class="actions">
            <button id="cancelButton" class="ghost" type="button">${T("取消")}</button>
            <button id="confirmButton" class="primary" type="button" hidden>${T("继续")}</button>
          </div>
        </div>
      </div>
    </div>
  `;

  function showError(req, message) {
    if (!req.ui) return;
    req.ui.error.textContent = message || "";
    req.ui.error.hidden = !message;
  }

  function setBusy(req, busy) {
    if (!req.ui) return;
    req.busy = busy;
    const ui = req.ui;
    ui.unlockButton.disabled = busy;
    ui.confirmButton.disabled = busy || !req.canConfirm;
    ui.cancelButton.disabled = busy;
    ui.fallbackButton.disabled = busy;
    ui.password.disabled = busy;
    ui.confirmButton.textContent = busy ? T("处理中…") : req.confirmLabel || T("继续");
  }

  function createOverlay(req) {
    const host = document.createElement("div");
    host.id = "keyseal-passkey-overlay";
    host.setAttribute(
      "style",
      "all: initial; position: fixed; inset: 0; z-index: 2147483647; display: block;"
    );
    const root = host.attachShadow({ mode: "closed" });
    root.innerHTML = overlayTemplate;
    (document.documentElement || document.body).appendChild(host);
    const ui = {
      host,
      title: root.getElementById("title"),
      desc: root.getElementById("desc"),
      site: root.getElementById("site"),
      unlockSection: root.getElementById("unlockSection"),
      chooseSection: root.getElementById("chooseSection"),
      list: root.getElementById("passkeyList"),
      password: root.getElementById("masterPassword"),
      unlockButton: root.getElementById("unlockButton"),
      error: root.getElementById("errorBox"),
      fallbackButton: root.getElementById("fallbackButton"),
      cancelButton: root.getElementById("cancelButton"),
      confirmButton: root.getElementById("confirmButton"),
    };
    ui.cancelButton.addEventListener("click", cancelActive);
    ui.fallbackButton.addEventListener("click", () => {
      if (active) finishFallback(active);
    });
    ui.unlockButton.addEventListener("click", () => {
      if (active) void handleUnlock(active);
    });
    ui.password.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        if (active) void handleUnlock(active);
      }
    });
    ui.confirmButton.addEventListener("click", () => {
      if (active) void handleConfirm(active);
    });
    return ui;
  }

  function showUnlock(req, message) {
    if (!req.ui) return;
    const ui = req.ui;
    ui.title.textContent = req.kind === "create" ? T("创建通行密钥") : T("使用通行密钥");
    ui.desc.textContent = T("为 {} 验证身份后继续。", req.options.rp_id);
    ui.unlockSection.hidden = false;
    ui.chooseSection.hidden = true;
    ui.confirmButton.hidden = true;
    req.canConfirm = false;
    showError(req, message || "");
    setBusy(req, false);
    ui.password.focus();
  }

  function renderPasskeyList(req, items) {
    const ui = req.ui;
    ui.list.textContent = "";
    req.selected = null;
    req.canConfirm = false;
    items.forEach((item, index) => {
      const label = document.createElement("label");
      label.className = "row";
      const radio = document.createElement("input");
      radio.type = "radio";
      radio.name = "keyseal-passkey";
      radio.value = item.credential_id_b64;
      radio.checked = index === 0;
      radio.addEventListener("change", () => {
        req.selected = item;
        req.canConfirm = true;
        setBusy(req, false);
      });
      label.appendChild(radio);
      const text = document.createElement("div");
      text.className = "row-text";
      const title = document.createElement("div");
      title.className = "row-title";
      title.textContent = item.title || item.rp_name || item.rp_id || T("通行密钥");
      const sub = document.createElement("div");
      sub.className = "row-sub";
      sub.textContent =
        [item.user_display_name, item.user_name].filter(Boolean).join(" · ") || item.rp_id;
      text.appendChild(title);
      text.appendChild(sub);
      label.appendChild(text);
      ui.list.appendChild(label);
      if (index === 0) req.selected = item;
    });
    req.canConfirm = items.length > 0;
    ui.chooseSection.hidden = items.length === 0;
    ui.confirmButton.hidden = false;
    ui.confirmLabel = T("使用所选通行密钥");
    setBusy(req, false);
    ui.confirmButton.focus();
  }

  async function prepareUnlocked(req, message) {
    if (!sameActive(req)) return;
    const ui = req.ui;
    ui.unlockSection.hidden = true;
    ui.confirmButton.hidden = false;
    req.unlocked = true;
    if (req.kind === "create") {
      ui.title.textContent = T("创建通行密钥");
      const account =
        req.options.user_display_name || req.options.user_name || T("此账号");
      ui.desc.textContent = T("为 {} 在 {} 创建并保存通行密钥。", account, req.options.rp_id);
      ui.chooseSection.hidden = true;
      req.canConfirm = true;
      req.confirmLabel = T("创建通行密钥");
      showError(req, message || "");
      setBusy(req, false);
      ui.confirmButton.focus();
      return;
    }

    ui.title.textContent = T("使用通行密钥");
    ui.desc.textContent = T("选择要用于 {} 的通行密钥。", req.options.rp_id);
    req.confirmLabel = T("使用所选通行密钥");
    req.canConfirm = false;
    setBusy(req, false);
    let list;
    try {
      list = await sendNative("passkey_list", { rp_id: req.options.rp_id });
    } catch (err) {
      if (!sameActive(req)) return;
      finishNativeError(req, err);
      return;
    }
    if (!sameActive(req)) return;
    const allow = new Set(req.options.allow_credentials.map((entry) => entry.id_b64));
    const items = (Array.isArray(list.items) ? list.items : []).filter(
      (item) => allow.size === 0 || allow.has(item.credential_id_b64)
    );
    if (items.length === 0) {
      finishFallback(req);
      return;
    }
    showError(req, message || "");
    renderPasskeyList(req, items);
  }

  async function handleUnlock(req) {
    if (!sameActive(req) || req.busy) return;
    const password = req.ui.password.value;
    if (!password) {
      showError(req, T("请输入主密码"));
      return;
    }
    setBusy(req, true);
    showError(req, "");
    try {
      await sendNative("unlock", { master_password: password });
      if (!sameActive(req)) return;
      req.ui.password.value = "";
      setBusy(req, false);
      await prepareUnlocked(req);
    } catch (err) {
      if (!sameActive(req)) return;
      setBusy(req, false);
      showError(req, (err && err.message) || T("解锁失败"));
      req.ui.password.focus();
      req.ui.password.select();
    }
  }

  async function handleConfirm(req) {
    if (!sameActive(req) || req.busy || !req.canConfirm) return;
    const options = req.options;
    let clientDataJSON;
    let clientDataBytes;
    try {
      if (req.kind === "create") {
        clientDataJSON = JSON.stringify({
          type: "webauthn.create",
          challenge: options.challenge_b64,
          origin: location.origin,
          crossOrigin: false,
        });
        setBusy(req, true);
        showError(req, "");
        const result = await sendNative("passkey_create", {
          rp_id: options.rp_id,
          rp_name: options.rp_name || options.rp_id,
          user_name: options.user_name || "passkey",
          user_display_name: options.user_display_name || options.user_name || "",
          user_handle_b64: options.user_id_b64,
          excluded_credential_ids: options.exclude_credentials.map((entry) => entry.id_b64),
        });
        if (!sameActive(req)) return;
        clientDataBytes = new TextEncoder().encode(clientDataJSON);
        finishSuccess(req, {
          credentialIdB64: result.credential_id_b64,
          clientDataJSONB64: bytesToBase64Url(clientDataBytes),
          attestationObjectB64: result.attestation_object_b64,
          authenticatorDataB64: result.auth_data_b64,
          publicKeySpkiB64: result.public_key_spki_b64 || "",
        });
        return;
      }

      if (!req.selected) {
        showError(req, T("请选择一个通行密钥"));
        return;
      }
      clientDataJSON = JSON.stringify({
        type: "webauthn.get",
        challenge: options.challenge_b64,
        origin: location.origin,
        crossOrigin: false,
      });
      clientDataBytes = new TextEncoder().encode(clientDataJSON);
      if (!globalThis.crypto || !crypto.subtle) {
        finishError(req, {
          name: "NotAllowedError",
          message: T("当前页面不是安全上下文，无法计算 WebAuthn 摘要"),
        });
        return;
      }
      const digest = await crypto.subtle.digest("SHA-256", clientDataBytes);
      const clientDataHashB64 = bytesToBase64Url(new Uint8Array(digest));
      setBusy(req, true);
      showError(req, "");
      const result = await sendNative("passkey_assert", {
        rp_id: options.rp_id,
        credential_id: req.selected.credential_id_b64,
        client_data_hash: clientDataHashB64,
        user_verified: true,
      });
      if (!sameActive(req)) return;
      finishSuccess(req, {
        credentialIdB64: result.credential_id_b64,
        clientDataJSONB64: bytesToBase64Url(clientDataBytes),
        authenticatorDataB64: result.authenticator_data_b64,
        signatureB64: result.signature_b64,
        userHandleB64: result.user_handle_b64 || "",
      });
    } catch (err) {
      if (!sameActive(req)) return;
      setBusy(req, false);
      if (err && err.code === "locked") {
        showUnlock(req, err.message || T("保险库已锁定"));
      } else {
        showError(req, (err && err.message) || T("通行密钥操作失败"));
      }
    }
  }

  async function initialize(req) {
    try {
      const status = await sendNative("status", {});
      if (!sameActive(req)) return;
      if (status.locked) {
        showUnlock(req);
      } else {
        await prepareUnlocked(req);
      }
    } catch (err) {
      if (!sameActive(req)) return;
      finishNativeError(req, err);
    }
  }

  function startRequest(req) {
    req.busy = false;
    req.canConfirm = false;
    req.unlocked = false;
    req.selected = null;
    req.confirmLabel = T("继续");
    active = req;
    try {
      req.ui = createOverlay(req);
    } catch (err) {
      finishError(req, {
        name: "NotAllowedError",
        message: (err && err.message) || T("无法显示 Keyseal 通行密钥对话框"),
      });
      return;
    }
    req.ui.site.textContent = req.options.rp_id;
    void initialize(req);
  }

  function requestError(req, name, message) {
    toPage(req.id, { error: { name, message } });
  }

  function pumpQueue() {
    while (!active && queue.length > 0) {
      const req = queue.shift();
      if (!req.options) {
        requestError(req, "NotSupportedError", T("通行密钥请求参数无效"));
        continue;
      }
      if (!rpAllowed(req.options.rp_id)) {
        requestError(req, "SecurityError", T("通行密钥的网站标识与当前页面不匹配"));
        continue;
      }
      if (req.kind === "create") {
        const supportsEs256 = req.options.pub_key_cred_params.some(
          (param) => param.type === "public-key" && param.alg === -7
        );
        if (!supportsEs256) {
          requestError(req, "NotSupportedError", T("Keyseal 仅支持 ES256（-7）通行密钥"));
          continue;
        }
      }
      if (req.kind === "get" && req.options.allow_credentials.length > 0) {
        const hasPublicKey = req.options.allow_credentials.some(
          (entry) => entry.type === "public-key"
        );
        if (!hasPublicKey) {
          toPage(req.id, { fallback: true });
          continue;
        }
      }
      startRequest(req);
    }
  }

  function removeQueued(id) {
    const index = queue.findIndex((req) => req.id === id);
    if (index >= 0) queue.splice(index, 1);
  }

  window.addEventListener("message", (event) => {
    if (event.source !== window) return;
    const data = event.data;
    if (!data || data.channel !== CHANNEL || data.direction !== "to-bridge") return;
    if (typeof data.id !== "number") return;
    if (data.type === "abort") {
      if (active && active.id === data.id) {
        closeOverlay(active);
      } else {
        removeQueued(data.id);
      }
      return;
    }
    if (data.kind !== "create" && data.kind !== "get") return;
    const options = normalizeOptions(data.options);
    queue.push({ id: data.id, kind: data.kind, options });
    pumpQueue();
  });

  window.addEventListener(
    "keydown",
    (event) => {
      if (!active) return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        cancelActive();
      }
    },
    true
  );
})();
