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
  $("lockButton").hidden = true;
  $("unlockPanel").hidden = false;
  $("vaultPanel").hidden = true;
  $("unlockHint").textContent =
    message || "输入 Keyseal 的主密码。密码只通过本机管道发送，不会联网。";
  if (message) showNotice(message);
  $("masterPassword").focus();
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
            message: chrome.runtime.lastError.message || "无法连接本地桥接",
          });
          return;
        }
        if (!response) {
          reject({ code: "native_unavailable", message: "本地桥接没有响应" });
          return;
        }
        if (response.ok) {
          resolve(response.result);
        } else {
          reject(response.error || { code: "native_error", message: "本地桥接返回错误" });
        }
      }
    );
  });
}

function nativeErrorText(error) {
  if (!error) return "操作失败";
  if (error.code === "native_unavailable") {
    return (
      (error.message || "本地桥接不可用") +
      "\n请先在项目目录运行 packaging\\windows\\install-native-host.ps1，然后重新加载扩展。"
    );
  }
  if (error.code === "vault_not_found") {
    return (error.message || "找不到保险库") + "\n请先打开 Keyseal 桌面端创建保险库。";
  }
  return error.message || "操作失败";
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

function renderItems() {
  const list = $("list");
  list.textContent = "";
  const empty = $("emptyState");
  $("countBadge").textContent = String(state.items.length);
  if (state.items.length === 0) {
    empty.hidden = false;
    $("emptyTitle").textContent = state.query
      ? "没有找到匹配的登录项"
      : state.host
        ? "当前网站没有匹配项"
        : "保险库里还没有可填充的密码";
    $("emptyHint").textContent = state.query
      ? "换一个关键词试试。"
      : "可以在上方搜索全部登录项，或在 Keyseal 中补充网站地址。";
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
    titleText.textContent = item.title || "未命名";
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
    sub.textContent = [item.username, item.url].filter(Boolean).join(" · ") || "无用户名";
    main.appendChild(sub);
    row.appendChild(main);

    const button = document.createElement("button");
    button.type = "button";
    button.className = "fill-button";
    button.textContent = "填充";
    button.addEventListener("click", () => fillItem(item.id, button));
    row.appendChild(button);

    list.appendChild(row);
  }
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
    setStatus(state.query.trim() ? "搜索整个保险库" : "保险库已解锁", "ok");
  } catch (error) {
    if (error.code === "locked") {
      showUnlock("保险库已锁定，请重新输入主密码。");
    } else {
      showNotice(nativeErrorText(error));
      setStatus("读取失败", "bad");
    }
  } finally {
    state.busy = false;
  }
}

async function fillItem(id, button) {
  if (state.busy || state.tabId === null) return;
  state.busy = true;
  button.disabled = true;
  button.textContent = "填充中…";
  showNotice("");
  let credential;
  try {
    credential = await sendNative("get", { id });
    await chrome.scripting.executeScript({
      target: { tabId: state.tabId },
      files: ["fill.js"],
    });
    const response = await chrome.tabs.sendMessage(state.tabId, {
      type: "keyseal.fill",
      username: credential.username,
      password: credential.password,
    });
    if (!response || !response.ok) {
      throw { code: "fill_failed", message: response?.reason || "页面没有可填充的密码输入框" };
    }
    setStatus("已填充到当前页面", "ok");
    button.textContent = "已填充";
    setTimeout(() => window.close(), 280);
  } catch (error) {
    if (error && error.code === "locked") {
      showUnlock("保险库已锁定，请重新输入主密码。");
    } else {
      showNotice(nativeErrorText(error));
      setStatus("填充失败", "bad");
      button.disabled = false;
      button.textContent = "填充";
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
    showNotice("请输入主密码");
    return;
  }
  $("unlockButton").disabled = true;
  $("unlockButton").textContent = "解锁中…";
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
    $("unlockButton").textContent = "解锁";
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
  $("searchInput").value = "";
  showUnlock();
  setStatus("已锁定", "");
}

async function init() {
  $("unlockForm").addEventListener("submit", unlock);
  $("lockButton").addEventListener("click", lockVault);
  $("toggleMaster").addEventListener("click", () => {
    const input = $("masterPassword");
    const reveal = input.type === "password";
    input.type = reveal ? "text" : "password";
    $("toggleMaster").textContent = reveal ? "隐藏" : "显示";
  });
  $("searchInput").addEventListener("input", (event) => {
    state.query = event.target.value;
    clearTimeout(state.searchTimer);
    state.searchTimer = setTimeout(refreshList, 180);
  });

  const tab = await activeTab();
  if (!tab) {
    showUnlock("无法获取当前标签页。");
    setStatus("无活动标签页", "bad");
    return;
  }
  state.tabId = tab.id;
  state.tabUrl = tab.url || "";
  state.host = hostOf(state.tabUrl);
  $("siteLabel").textContent = state.host || "非网页页面";

  try {
    const status = await sendNative("status", {});
    if (status.locked) {
      showUnlock();
      setStatus("已锁定", "");
    } else {
      showVault();
      await refreshList();
    }
  } catch (error) {
    showUnlock();
    showNotice(nativeErrorText(error));
    setStatus("本地桥接不可用", "bad");
  }
}

init();
