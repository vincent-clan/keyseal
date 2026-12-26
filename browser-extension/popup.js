const T = (zh, ...args) => globalThis.KeysealI18n.t(zh, ...args);

const $ = (id) => document.getElementById(id);

const state = {
  tabId: null,
  tabUrl: "",
  host: "",
  unlocked: false,
  items: [],
  query: "",
  busy: false,
  searchTimer: null,
  totp: new Map(),
  totpInflight: new Set(),
  ticker: null,
};

function showNotice(message) {
  const el = $("notice");
  if (!message) {
    el.hidden = true;
    el.textContent = "";
    return;
  }
  el.textContent = message;
  el.hidden = false;
}

function setStatus(text, kind) {
  $("statusText").textContent = text;
  const dot = $("statusDot");
  dot.className = "dot" + (kind ? " " + kind : "");
}

function showUnlock(message) {
  state.unlocked = false;
  state.totp.clear();
  $("lockButton").hidden = true;
  $("unlockPanel").hidden = false;
  $("vaultPanel").hidden = true;
  $("unlockHint").textContent =
    message || T("输入 Keyseal 的主密码。密码只通过本机管道发送，不会联网。");
  if (message) showNotice(message);
  $("masterPassword").focus();
}

function localizeStaticHtml() {
  if (!globalThis.KeysealI18n) return;
  document.documentElement.lang = KeysealI18n.english ? "en" : "zh-CN";
  const setText = (selector, text) => {
    const el = document.querySelector(selector);
    if (el) el.textContent = text;
  };
  setText(".brand span", T("本地密码、验证码与通行密钥"));
  setText("#lockButton", T("锁定"));
  setText("#unlockPanel h1", T("解锁保险库"));
  setText("#unlockHint", T("输入 Keyseal 的主密码。密码只通过本机管道发送，不会联网。"));
  setText('label[for="masterPassword"]', T("主密码"));
  $("masterPassword").placeholder = T("输入主密码");
  setText("#toggleMaster", T("显示"));
  setText("#unlockButton", T("解锁"));
  setText(".site-row .eyebrow", T("当前网站"));
  $("searchInput").placeholder = T("搜索全部登录项（标题 / 用户名 / 网站）");
  setText("#emptyTitle", T("当前网站没有匹配项"));
  setText("#emptyHint", T("在上方搜索保险库，或确认条目中保存的网站地址。"));
  setText(
    ".passkey-hint",
    T("通行密钥（Passkey）：网页调用 WebAuthn 时，Keyseal 会自动弹出并完成注册或登录。")
  );
  setText("#statusText", T("正在连接本地保险库…"));
}

function showVault() {
  state.unlocked = true;
  $("lockButton").hidden = false;
  $("unlockPanel").hidden = true;
  $("vaultPanel").hidden = false;
  showNotice("");
}

function sendNative(method, params) {
  return new Promise((resolve, reject) => {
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
        if (response.ok) {
          resolve(response.result);
        } else {
          reject(response.error || { code: "native_error", message: T("本地桥接返回错误") });
        }
      }
    );
  });
}

function nativeErrorText(error) {
  if (!error) return T("操作失败");
  const message = error.message ? T(error.message) : "";
  if (error.code === "native_unavailable") {
    return (
      (message || T("本地桥接不可用")) +
      T("\n请先安装 Keyseal 本地桥接（Windows 运行 packaging\\windows\\install-native-host.ps1；macOS 运行 packaging/macos/install-native-host.sh），然后重新加载扩展。")
    );
  }
  if (error.code === "vault_not_found") {
    return (message || T("找不到保险库")) + T("\n请先打开 Keyseal 桌面端创建保险库。");
  }
  return message || T("操作失败");
}

async function activeTab() {
  const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
  const tab = tabs[0];
  if (!tab || typeof tab.id !== "number") return null;
  return tab;
}

function hostOf(url) {
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return "";
    return parsed.hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

function initialOf(title) {
  const ch = Array.from((title || "?").trim())[0] || "?";
  return ch.toUpperCase();
}

function cacheTotp(id, result) {
  const entry = {
    pretty: result.pretty || result.code || "",
    code: result.code || "",
    expiresAt: Date.now() + Math.max(1, Number(result.remaining) || 1) * 1000,
    period: Number(result.period) || 30,
    digits: Number(result.digits) || 6,
  };
  state.totp.set(id, entry);
  return entry;
}

async function fetchTotp(id, force) {
  const existing = state.totp.get(id);
  if (!force && existing && existing.expiresAt > Date.now() + 150) return existing;
  if (state.totpInflight.has(id)) return existing || null;
  state.totpInflight.add(id);
  try {
    const result = await sendNative("totp", { id });
    const entry = cacheTotp(id, result);
    updateTotpDisplays();
    return entry;
  } catch (error) {
    const codeEl = document.querySelector(`[data-totp-code="${id}"]`);
    if (codeEl) codeEl.textContent = error.code === "locked" ? T("已锁定") : "—";
    throw error;
  } finally {
    state.totpInflight.delete(id);
  }
}

function updateTotpDisplays() {
  if (!state.unlocked) return;
  for (const codeEl of document.querySelectorAll("[data-totp-code]")) {
    const id = codeEl.getAttribute("data-totp-code");
    const remainEl = document.querySelector(`[data-totp-remaining="${id}"]`);
    const entry = state.totp.get(id);
    if (!entry) {
      if (!state.totpInflight.has(id)) void fetchTotp(id).catch(() => {});
      continue;
    }
    const remaining = Math.max(0, Math.ceil((entry.expiresAt - Date.now()) / 1000));
    if (remaining <= 0) {
      codeEl.textContent = T("更新中…");
      if (remainEl) remainEl.textContent = "";
      if (!state.totpInflight.has(id)) void fetchTotp(id, true).catch(() => {});
      continue;
    }
    codeEl.textContent = entry.pretty;
    if (remainEl) remainEl.textContent = `${remaining}s`;
  }
}

function ensureTotpForItems() {
  for (const item of state.items) {
    if (!item.has_totp) continue;
    if (!state.totp.has(item.id) && !state.totpInflight.has(item.id)) {
      void fetchTotp(item.id).catch(() => {});
    }
  }
  updateTotpDisplays();
}

function renderItems() {
  const list = $("list");
  list.textContent = "";
  const empty = $("emptyState");
  $("countBadge").textContent = String(state.items.length);
  if (state.items.length === 0) {
    empty.hidden = false;
    $("emptyTitle").textContent = state.query
      ? T("没有找到匹配的登录项")
      : state.host
        ? T("当前网站没有匹配项")
        : T("保险库里还没有可填充的密码");
    $("emptyHint").textContent = state.query
      ? T("换一个关键词试试。")
      : T("可以在上方搜索全部登录项，或在 Keyseal 中补充网站地址。");
    return;
  }
  empty.hidden = true;
  for (const item of state.items) {
    const row = document.createElement("div");
    row.className = "item";

    const avatar = document.createElement("div");
    avatar.className = "avatar";
    avatar.textContent = initialOf(item.title);
    row.appendChild(avatar);

    const main = document.createElement("div");
    main.className = "item-main";

    const title = document.createElement("div");
    title.className = "item-title";
    const titleText = document.createElement("span");
    titleText.textContent = item.title || T("未命名");
    title.appendChild(titleText);
    if (item.has_totp) {
      const pill = document.createElement("span");
      pill.className = "pill";
      pill.textContent = "TOTP";
      title.appendChild(pill);
    }
    main.appendChild(title);

    const sub = document.createElement("div");
    sub.className = "item-sub";
    sub.textContent = [item.username, item.url].filter(Boolean).join(" · ") || T("无用户名");
    main.appendChild(sub);

    if (item.has_totp) {
      const totpLine = document.createElement("div");
      totpLine.className = "totp-line";
      const code = document.createElement("span");
      code.className = "totp-code";
      code.setAttribute("data-totp-code", item.id);
      code.textContent = T("读取中…");
      const remaining = document.createElement("span");
      remaining.className = "totp-remaining";
      remaining.setAttribute("data-totp-remaining", item.id);
      totpLine.appendChild(code);
      totpLine.appendChild(remaining);
      main.appendChild(totpLine);
    }
    row.appendChild(main);

    const actions = document.createElement("div");
    actions.className = "item-actions";

    if (item.has_password !== false) {
      const fillButton = document.createElement("button");
      fillButton.type = "button";
      fillButton.className = "fill-button button-small";
      fillButton.textContent = T("填充");
      fillButton.addEventListener("click", () => fillItem(item.id, fillButton, "login"));
      actions.appendChild(fillButton);
    }
    if (item.has_totp) {
      const otpButton = document.createElement("button");
      otpButton.type = "button";
      otpButton.className = "fill-button otp-button button-small";
      otpButton.textContent = T("验证码");
      otpButton.addEventListener("click", () => fillItem(item.id, otpButton, "totp"));
      actions.appendChild(otpButton);
    }
    row.appendChild(actions);

    list.appendChild(row);
  }
  ensureTotpForItems();
}

async function refreshList() {
  if (!state.unlocked || state.busy) return;
  state.busy = true;
  try {
    const result = await sendNative("find", {
      url: state.tabUrl || "",
      query: state.query.trim(),
    });
    state.items = Array.isArray(result.items) ? result.items : [];
    renderItems();
    setStatus(state.query.trim() ? T("搜索整个保险库") : T("保险库已解锁"), "ok");
  } catch (error) {
    if (error.code === "locked") {
      showUnlock(T("保险库已锁定，请重新输入主密码。"));
    } else {
      showNotice(nativeErrorText(error));
      setStatus(T("读取失败"), "bad");
    }
  } finally {
    state.busy = false;
  }
}

async function sendToTab(message) {
  try {
    return await chrome.tabs.sendMessage(state.tabId, message);
  } catch {
    try {
      await chrome.scripting.executeScript({
        target: { tabId: state.tabId },
        files: ["content.js"],
      });
    } catch (err) {
      throw {
        code: "fill_failed",
        message:
          T("无法在当前页面运行填充：") +
          (err && err.message ? err.message : T("请刷新页面后重试")),
      };
    }
    return chrome.tabs.sendMessage(state.tabId, message);
  }
}

async function fillItem(id, button, mode) {
  if (state.busy || state.tabId === null) return;
  state.busy = true;
  const originalText = button.textContent;
  button.disabled = true;
  button.textContent = mode === "totp" ? T("读取中…") : T("填充中…");
  showNotice("");
  let credential = null;
  try {
    if (mode === "totp") {
      const totp = await sendNative("totp", { id });
      cacheTotp(id, totp);
      const response = await sendToTab({
        type: "keyseal.fill",
        otpOnly: true,
        otpCode: totp.code,
      });
      if (!response || !response.ok) {
        throw {
          code: "fill_failed",
          message: (response && response.reason) || T("页面没有可填充的验证码输入框"),
        };
      }
      setStatus(T("已填充验证码"), "ok");
      button.textContent = T("已填充");
      setTimeout(() => window.close(), 280);
      return;
    }

    credential = await sendNative("get", { id });
    let totpCode = "";
    if (credential.has_totp) {
      try {
        const totp = await sendNative("totp", { id });
        cacheTotp(id, totp);
        totpCode = totp.code;
      } catch {
        totpCode = "";
      }
    }
    const response = await sendToTab({
      type: "keyseal.fill",
      username: credential.username,
      password: credential.password,
      totpCode,
    });
    if (!response || !response.ok) {
      throw {
        code: "fill_failed",
        message: (response && response.reason) || T("页面没有可填充的密码输入框"),
      };
    }
    setStatus(response.filledOtp ? T("已填充登录信息和验证码") : T("已填充到当前页面"), "ok");
    button.textContent = T("已填充");
    setTimeout(() => window.close(), 280);
  } catch (error) {
    if (error && error.code === "locked") {
      showUnlock(T("保险库已锁定，请重新输入主密码。"));
    } else {
      showNotice(nativeErrorText(error));
      setStatus(T("填充失败"), "bad");
      button.disabled = false;
      button.textContent = originalText;
    }
  } finally {
    credential = null;
    state.busy = false;
  }
}

async function unlock(event) {
  event.preventDefault();
  const input = $("masterPassword");
  const password = input.value;
  if (!password) {
    showNotice(T("请输入主密码"));
    return;
  }
  $("unlockButton").disabled = true;
  $("unlockButton").textContent = T("解锁中…");
  showNotice("");
  try {
    await sendNative("unlock", { master_password: password });
    input.value = "";
    showVault();
    await refreshList();
  } catch (error) {
    showNotice(nativeErrorText(error));
    input.select();
  } finally {
    $("unlockButton").disabled = false;
    $("unlockButton").textContent = T("解锁");
  }
}

async function lockVault() {
  try {
    await sendNative("lock", {});
  } catch {
    // Even if the host is gone, the UI should lock.
  }
  state.items = [];
  state.query = "";
  state.totp.clear();
  $("searchInput").value = "";
  showUnlock();
  setStatus(T("已锁定"), "");
}

async function init() {
  localizeStaticHtml();
  $("unlockForm").addEventListener("submit", unlock);
  $("lockButton").addEventListener("click", lockVault);
  $("toggleMaster").addEventListener("click", () => {
    const input = $("masterPassword");
    const reveal = input.type === "password";
    input.type = reveal ? "text" : "password";
    $("toggleMaster").textContent = reveal ? T("隐藏") : T("显示");
  });
  $("searchInput").addEventListener("input", (event) => {
    state.query = event.target.value;
    clearTimeout(state.searchTimer);
    state.searchTimer = setTimeout(refreshList, 180);
  });
  state.ticker = setInterval(updateTotpDisplays, 500);

  const tab = await activeTab();
  if (!tab) {
    showUnlock(T("无法获取当前标签页。"));
    setStatus(T("无活动标签页"), "bad");
    return;
  }
  state.tabId = tab.id;
  state.tabUrl = tab.url || "";
  state.host = hostOf(state.tabUrl);
  $("siteLabel").textContent = state.host || T("非网页页面");

  try {
    const status = await sendNative("status", {});
    if (status.locked) {
      showUnlock();
      setStatus(T("已锁定"), "");
    } else {
      showVault();
      await refreshList();
    }
  } catch (error) {
    showUnlock();
    showNotice(nativeErrorText(error));
    setStatus(T("本地桥接不可用"), "bad");
  }
}

init();
