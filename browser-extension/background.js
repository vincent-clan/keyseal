// Persistent bridge between the popup and the Keyseal native messaging host.
// The native host owns the unlocked vault session and never writes secrets to
// disk. When the browser closes, the port closes and the session is dropped.

const HOST_NAME = "com.keyseal.native";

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
      message: "无法启动 Keyseal 本地桥接：" + (err && err.message ? err.message : "未知错误"),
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
      waiter.reject(message.error ?? { code: "native_error", message: "本地桥接返回错误" });
    }
  });
  port.onDisconnect.addListener(() => {
    const lastError = chrome.runtime.lastError;
    port = null;
    rejectAll(
      "native_unavailable",
      "Keyseal 本地桥接已断开" + (lastError && lastError.message ? "：" + lastError.message : "")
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
      reject({ code: "native_unavailable", message: "发送到本地桥接失败" });
    }
  });
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (sender.id !== chrome.runtime.id) return false;
  if (!message || message.type !== "keyseal.native") return false;
  sendNative(message.method, message.params).then(
    (result) => sendResponse({ ok: true, result }),
    (error) => sendResponse({ ok: false, error })
  );
  return true;
});
