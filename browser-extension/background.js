// Persistent bridge between extension pages / content scripts and the Keyseal
// native messaging host. The native host owns the unlocked vault session and
// never writes secrets to disk. When the browser closes, the port closes and
// the session is dropped.

importScripts("i18n.js");
const T = (zh, ...args) => globalThis.KeysealI18n.t(zh, ...args);

const HOST_NAME = "com.keyseal.native";

// Content scripts may only reach the methods needed for page-level autofill.
// Vault search and credential retrieval stay restricted to extension pages.
const CONTENT_METHODS = new Set([
  "status",
  "unlock",
  "passkey_list",
  "passkey_create",
  "passkey_assert",
  "otp_available",
  "totp_for_url",
]);

let port = null;
let nextId = 1;
const pending = new Map();

function rejectAll(code, message) {
  for (const { reject } of pending.values()) {
    reject({ code, message });
  }
  pending.clear();
}

function ensurePort() {
  if (port) return port;
  try {
    port = chrome.runtime.connectNative(HOST_NAME);
  } catch (err) {
    port = null;
    throw {
      code: "native_unavailable",
      message: T("无法启动 Keyseal 本地桥接：") + (err && err.message ? err.message : T("未知错误")),
    };
  }
  port.onMessage.addListener((message) => {
    if (!message || typeof message.id !== "number") return;
    const waiter = pending.get(message.id);
    if (!waiter) return;
    pending.delete(message.id);
    if (message.ok) {
      waiter.resolve(message.result ?? null);
    } else {
      waiter.reject(message.error ?? { code: "native_error", message: T("本地桥接返回错误") });
    }
  });
  port.onDisconnect.addListener(() => {
    const lastError = chrome.runtime.lastError;
    port = null;
    rejectAll(
      "native_unavailable",
      T("Keyseal 本地桥接已断开") + (lastError && lastError.message ? "：" + lastError.message : "")
    );
  });
  return port;
}

function sendNative(method, params) {
  return new Promise((resolve, reject) => {
    let activePort;
    try {
      activePort = ensurePort();
    } catch (err) {
      reject(err);
      return;
    }
    const id = nextId++;
    pending.set(id, { resolve, reject });
    try {
      activePort.postMessage({ id, method, params: params ?? {} });
    } catch (err) {
      pending.delete(id);
      reject({ code: "native_unavailable", message: T("发送到本地桥接失败") });
    }
  });
}

function pageHost(rawUrl) {
  try {
    const parsed = new URL(rawUrl);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return "";
    return parsed.hostname.toLowerCase().replace(/\.$/, "");
  } catch {
    return "";
  }
}

function rpAllowedForUrl(rawUrl, rpId) {
  const host = pageHost(rawUrl);
  if (!host || typeof rpId !== "string") return false;
  const rp = rpId.trim().toLowerCase().replace(/\.$/, "");
  if (!rp || rp.includes(":") || rp.includes("/") || rp.startsWith(".")) return false;
  if (host === rp) return true;
  if (host.includes(":") || /^[0-9.]+$/.test(host)) return false;
  return host.endsWith("." + rp);
}

function guardSender(method, params, sender) {
  if (!sender || sender.id !== chrome.runtime.id) {
    return { code: "forbidden", message: T("来源不是 Keyseal 扩展") };
  }
  if (!sender.tab) return null;
  const extensionOrigin = chrome.runtime.getURL("");
  if (typeof sender.url === "string" && sender.url.startsWith(extensionOrigin)) {
    return null;
  }
  if (!CONTENT_METHODS.has(method)) {
    return { code: "forbidden", message: T("内容脚本不能调用该方法") };
  }
  const pageUrl = sender.url || (sender.tab && sender.tab.url) || "";
  if (
    method === "passkey_list" ||
    method === "passkey_create" ||
    method === "passkey_assert"
  ) {
    if (!rpAllowedForUrl(pageUrl, params && params.rp_id)) {
      return { code: "forbidden", message: T("通行密钥请求的网站与当前页面不匹配") };
    }
  }
  if (method === "otp_available" || method === "totp_for_url") {
    if (!pageHost(pageUrl)) {
      return { code: "forbidden", message: T("当前页面不是网页") };
    }
    params = { ...(params || {}), url: pageUrl };
  }
  return { params };
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (sender.id !== chrome.runtime.id) return false;
  if (!message || message.type !== "keyseal.native") return false;
  const guard = guardSender(message.method, message.params || {}, sender);
  if (guard && guard.code) {
    sendResponse({ ok: false, error: guard });
    return false;
  }
  const params = guard && guard.params ? guard.params : message.params || {};
  sendNative(message.method, params).then(
    (result) => sendResponse({ ok: true, result }),
    (error) => sendResponse({ ok: false, error })
  );
  return true;
});
