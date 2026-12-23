// Injected on demand into the active tab after the user clicks "填充".
// Runs in the extension's isolated world; page scripts cannot read the
// message payload directly.

(() => {
  if (globalThis.__keysealFillInstalled) return;
  globalThis.__keysealFillInstalled = true;

  const USERNAME_RE = /(user|email|e-mail|login|account|phone|mobile|账号|用户名|邮箱|手机)/i;

  function isVisible(el) {
    if (!el || el.disabled || el.readOnly) return false;
    const style = window.getComputedStyle(el);
    if (style.display === "none" || style.visibility === "hidden" || style.opacity === "0") {
      return false;
    }
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  }

  function describe(el) {
    return [
      el.getAttribute("autocomplete") || "",
      el.getAttribute("name") || "",
      el.getAttribute("id") || "",
      el.getAttribute("placeholder") || "",
      el.getAttribute("aria-label") || "",
    ].join(" ");
  }

  function findPasswordFields(root) {
    const all = Array.from(root.querySelectorAll('input[type="password"]')).filter(isVisible);
    return all;
  }

  function pickUsernameField(passwordField, root) {
    const scope = passwordField.form || root;
    const candidates = Array.from(
      scope.querySelectorAll('input:not([type="hidden"]):not([type="password"]):not([type="submit"]):not([type="button"]):not([type="checkbox"]):not([type="radio"])')
    ).filter(isVisible);
    const near = candidates
      .filter((el) => {
        if (typeof passwordField.compareDocumentPosition !== "function") return true;
        return Boolean(passwordField.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_PRECEDING);
      })
      .sort((a, b) => {
        const aScore = USERNAME_RE.test(describe(a)) || a.type === "email" ? 1 : 0;
        const bScore = USERNAME_RE.test(describe(b)) || b.type === "email" ? 1 : 0;
        return bScore - aScore;
      });
    if (near.length > 0) return near[0];
    if (candidates.length > 0) return candidates[candidates.length - 1];
    return null;
  }

  function setValue(el, value) {
    el.focus();
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value"
    )?.set;
    if (setter) {
      setter.call(el, value);
    } else {
      el.value = value;
    }
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function fillLoginForm(username, password) {
    if (window.top !== window) return { ok: false, reason: "只能在顶层页面填充" };
    const fields = findPasswordFields(document);
    if (fields.length === 0) return { ok: false, reason: "当前页面没有找到密码输入框" };
    const passwordField = fields[0];
    const usernameField = pickUsernameField(passwordField, document);
    if (usernameField && username) setValue(usernameField, username);
    setValue(passwordField, password);
    passwordField.focus();
    return {
      ok: true,
      filledUsername: Boolean(usernameField && username),
      fieldCount: fields.length,
    };
  }

  chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
    if (!message || message.type !== "keyseal.fill") return false;
    try {
      sendResponse(fillLoginForm(String(message.username || ""), String(message.password || "")));
    } catch (err) {
      sendResponse({ ok: false, reason: "填充失败：" + (err && err.message ? err.message : "未知错误") });
    }
    return false;
  });
})();
