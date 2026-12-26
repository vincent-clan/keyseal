// Isolated-world content script: fills login forms and OTP inputs on request
// from the popup, and shows a small "fill verification code" chip on pages
// that have a matching TOTP entry in the unlocked Keyseal vault.

(() => {
  if (globalThis.__keysealContentInstalled) return;
  globalThis.__keysealContentInstalled = true;

  const T = (zh, ...args) => globalThis.KeysealI18n.t(zh, ...args);

  const USERNAME_RE = /(user|email|e-mail|login|account|phone|mobile|账号|用户名|邮箱|手机)/i;
  const OTP_RE =
    /(one[-_ ]?time|otp|totp|2fa|mfa|two[-_ ]?factor|verification[-_ ]?code|verify[-_ ]?code|auth[-_ ]?code|security[-_ ]?code|短信验证码|验证码|动态码|安全码|校验码|认证码)/i;
  const NOT_OTP_RE = /(zip|postal|postcode|phone|mobile|telephone|年龄|邮编|电话|手机)/i;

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
      el.getAttribute("data-testid") || "",
    ].join(" ");
  }

  function isOtpCandidate(el) {
    if (!isVisible(el) || el.type === "password") return false;
    const autocomplete = (el.getAttribute("autocomplete") || "").toLowerCase();
    if (autocomplete.includes("one-time-code")) return true;
    const text = describe(el);
    if (OTP_RE.test(text)) return true;
    if (NOT_OTP_RE.test(text)) return false;
    const mode = (el.getAttribute("inputmode") || "").toLowerCase();
    const max = el.maxLength;
    const numericLike =
      mode === "numeric" || mode === "tel" || el.type === "tel" || el.type === "number";
    if (numericLike && max >= 4 && max <= 8) return true;
    return false;
  }

  function splitOtpGroup(all) {
    const singles = all.filter((el) => {
      if (el.type === "password" || el.disabled || el.readOnly) return false;
      if (el.maxLength !== 1 && el.getAttribute("maxlength") !== "1") return false;
      const mode = (el.getAttribute("inputmode") || "").toLowerCase();
      const numericLike =
        mode === "numeric" || mode === "tel" || el.type === "tel" || el.type === "number";
      if (!numericLike) return false;
      const style = window.getComputedStyle(el);
      if (style.display === "none" || style.visibility === "hidden") return false;
      const rect = el.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0;
    });
    if (singles.length < 4) return [];
    const groups = new Map();
    for (const el of singles) {
      const key = el.form || el.parentElement || document.body;
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(el);
    }
    for (const group of groups.values()) {
      if (group.length >= 4 && group.length <= 8) return group;
    }
    return [];
  }

  function findOtpFields(root = document) {
    const all = Array.from(root.querySelectorAll("input"));
    const visible = all.filter(isVisible);

    const split = splitOtpGroup(visible);
    const explicit = visible
      .filter(isOtpCandidate)
      .map((el) => {
        const autocomplete = (el.getAttribute("autocomplete") || "").toLowerCase();
        let score = 1;
        if (autocomplete.includes("one-time-code")) score = 3;
        else if (OTP_RE.test(describe(el))) score = 2;
        return { el, score };
      });

    // A normal single OTP field wins over split boxes (some pages keep hidden
    // or duplicate markup). Otherwise a row of 4-8 one-character inputs is
    // filled digit by digit.
    const strong = explicit.filter((entry) => entry.score >= 2);
    const singleField = strong.filter((entry) => entry.el.maxLength !== 1);
    if (singleField.length > 0) {
      singleField.sort((a, b) => b.score - a.score);
      return [singleField[0].el];
    }
    if (split.length > 0) return split;
    if (strong.length > 0) {
      strong.sort((a, b) => b.score - a.score);
      return [strong[0].el];
    }
    // Last resort: a single numeric-looking 4-8 character field with no
    // descriptive attributes. Only use it when it is unambiguous on the page.
    const weakSingle = explicit.filter(
      (entry) => entry.score === 1 && entry.el.maxLength !== 1
    );
    if (weakSingle.length === 1) return [weakSingle[0].el];
    return [];
  }

  function findPasswordFields(root) {
    return Array.from(root.querySelectorAll('input[type="password"]')).filter(isVisible);
  }

  function pickUsernameField(passwordField, root) {
    const scope = passwordField.form || root;
    const candidates = Array.from(
      scope.querySelectorAll(
        'input:not([type="hidden"]):not([type="password"]):not([type="submit"]):not([type="button"]):not([type="checkbox"]):not([type="radio"])'
      )
    )
      .filter(isVisible)
      .filter((el) => !isOtpCandidate(el));
    const near = candidates
      .filter((el) => {
        if (typeof passwordField.compareDocumentPosition !== "function") return true;
        return Boolean(
          passwordField.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_PRECEDING
        );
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

  function fillOtp(code) {
    const fields = findOtpFields(document);
    if (fields.length === 0) return { ok: false, reason: T("当前页面没有找到验证码输入框") };
    const digits = String(code || "").replace(/\s+/g, "");
    if (!digits) return { ok: false, reason: T("验证码为空") };
    if (fields.length === 1) {
      setValue(fields[0], digits);
      fields[0].focus();
      return { ok: true, fieldCount: 1 };
    }
    fields.forEach((el, index) => {
      setValue(el, digits[index] || "");
    });
    fields[fields.length - 1].focus();
    return { ok: true, fieldCount: fields.length };
  }

  function fillLoginForm(message) {
    const username = String(message.username || "");
    const password = String(message.password || "");
    const totpCode = String(message.totpCode || "");
    if (message.otpOnly) {
      return fillOtp(message.otpCode || totpCode);
    }
    if (window.top !== window) return { ok: false, reason: T("只能在顶层页面填充") };

    const fields = findPasswordFields(document);
    if (fields.length === 0) {
      if (totpCode || message.otpCode) {
        return fillOtp(message.otpCode || totpCode);
      }
      return { ok: false, reason: T("当前页面没有找到密码输入框") };
    }
    const passwordField = fields[0];
    const usernameField = pickUsernameField(passwordField, document);
    let filledUsername = false;
    let filledPassword = false;
    if (usernameField && username) {
      setValue(usernameField, username);
      filledUsername = true;
    }
    if (password) {
      setValue(passwordField, password);
      filledPassword = true;
    }
    passwordField.focus();

    let filledOtp = false;
    let otpFieldCount = 0;
    if (totpCode) {
      const otpResult = fillOtp(totpCode);
      filledOtp = Boolean(otpResult.ok);
      otpFieldCount = otpResult.fieldCount || 0;
    }
    return {
      ok: filledPassword || filledUsername || filledOtp,
      reason: filledPassword || filledUsername || filledOtp ? undefined : T("没有可填充的内容"),
      filledUsername,
      filledPassword,
      filledOtp,
      fieldCount: fields.length,
      otpFieldCount,
    };
  }

  chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
    if (!message || message.type !== "keyseal.fill") return false;
    try {
      sendResponse(fillLoginForm(message));
    } catch (err) {
      sendResponse({
        ok: false,
        reason: T("填充失败：") + (err && err.message ? err.message : T("未知错误")),
      });
    }
    return false;
  });

  // ---------------------------------------------------------------------
  // Passive TOTP helper chip
  // ---------------------------------------------------------------------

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
          message: err && err.message ? err.message : T("扩展上下文不可用"),
        });
      }
    });
  }

  let chipHost = null;
  let chipRoot = null;
  let chipButton = null;
  let chipSub = null;
  let chipBusy = false;
  let checking = false;
  let checkTimer = 0;
  let suppressUntil = 0;
  let lastChipText = "";

  function removeChip() {
    if (chipHost) {
      chipHost.remove();
      chipHost = null;
      chipRoot = null;
      chipButton = null;
      chipSub = null;
    }
  }

  function setChipState(label, sub, disabled) {
    if (!chipButton) return;
    chipButton.textContent = label;
    chipButton.disabled = Boolean(disabled);
    if (chipSub) chipSub.textContent = sub || "";
    if (lastChipText === label + "|" + (sub || "")) return;
    lastChipText = label + "|" + (sub || "");
  }

  function ensureChip() {
    if (chipHost) return;
    chipHost = document.createElement("div");
    chipHost.id = "keyseal-otp-chip";
    chipHost.setAttribute(
      "style",
      "all: initial; position: fixed; right: 18px; bottom: 18px; z-index: 2147483646;"
    );
    chipRoot = chipHost.attachShadow({ mode: "open" });
    chipRoot.innerHTML = `
      <style>
        :host { all: initial; }
        .wrap {
          display: flex; align-items: center; gap: 9px;
          padding: 7px 9px 7px 8px; border-radius: 999px;
          background: #ffffff; border: 1px solid #d9dfeb;
          box-shadow: 0 10px 28px rgba(10, 20, 50, 0.22);
          font: 12px/1.35 -apple-system, BlinkMacSystemFont, "Segoe UI", "Microsoft YaHei", sans-serif;
          color: #121826;
        }
        .mark {
          width: 24px; height: 24px; border-radius: 7px; background: #0a84ff; color: #fff;
          display: grid; place-items: center; font-weight: 800; font-size: 12px;
        }
        .text { display: flex; flex-direction: column; max-width: 190px; }
        .sub { color: #6b7487; font-size: 10px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
        button {
          font: inherit; font-weight: 600; cursor: pointer; border: 0; border-radius: 999px;
          padding: 6px 11px; background: #0a84ff; color: #fff;
        }
        button:hover:not(:disabled) { background: #0070e0; }
        button:disabled { opacity: .6; cursor: default; }
        @media (prefers-color-scheme: dark) {
          .wrap { background: #1c1f26; border-color: #343a47; color: #f3f5f9; }
          .sub { color: #9aa3b5; }
        }
      </style>
      <div class="wrap">
        <div class="mark">K</div>
        <div class="text">
          <span id="title">${T("Keyseal 验证码")}</span>
          <span id="sub" class="sub"></span>
        </div>
        <button id="fill" type="button">${T("填充验证码")}</button>
      </div>
    `;
    const fill = chipRoot.getElementById("fill");
    const sub = chipRoot.getElementById("sub");
    fill.addEventListener("click", () => void fillCurrentOtp());
    document.documentElement.appendChild(chipHost);
    chipButton = fill;
    chipSub = sub;
    lastChipText = "";
  }

  function showChip(title) {
    ensureChip();
    if (!chipBusy) {
      setChipState(T("填充验证码"), title || T("当前网站"), false);
    }
  }

  async function fillCurrentOtp() {
    if (chipBusy) return;
    chipBusy = true;
    setChipState(T("读取中…"), T("正在计算验证码"), true);
    try {
      const result = await sendNative("totp_for_url", { url: location.href });
      const filled = fillOtp(result.code);
      if (!filled.ok) {
        setChipState(T("填充失败"), filled.reason || T("未找到验证码输入框"), false);
        setTimeout(() => {
          chipBusy = false;
          void refreshChip();
        }, 1800);
        return;
      }
      setChipState(T("已填充验证码"), result.pretty || "", true);
      suppressUntil = Date.now() + 2500;
      chipBusy = false;
      setTimeout(() => {
        removeChip();
      }, 2200);
    } catch (err) {
      chipBusy = false;
      setChipState(T("填充失败"), (err && err.message) || T("请先解锁 Keyseal"), false);
      setTimeout(() => void refreshChip(), 2200);
    }
  }

  async function refreshChip() {
    if (checking || Date.now() < suppressUntil) return;
    if (window.top !== window) return;
    const otpFields = findOtpFields(document);
    if (otpFields.length === 0) {
      removeChip();
      return;
    }
    checking = true;
    try {
      const result = await sendNative("otp_available", { url: location.href });
      if (result && result.available) {
        showChip(result.title || result.issuer || T("当前网站"));
      } else {
        removeChip();
      }
    } catch {
      removeChip();
    } finally {
      checking = false;
    }
  }

  function scheduleCheck(delay) {
    clearTimeout(checkTimer);
    checkTimer = setTimeout(() => void refreshChip(), delay);
  }

  window.addEventListener("focusin", (event) => {
    const target = event.target;
    if (target && target.tagName === "INPUT" && isOtpCandidate(target)) {
      scheduleCheck(120);
    }
  });

  window.addEventListener("pageshow", () => scheduleCheck(700));
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) scheduleCheck(300);
  });

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => scheduleCheck(700), { once: true });
  } else {
    scheduleCheck(700);
  }

  // Slow reconciliation catches SPA navigation and unlock state changes
  // without hammering the native host on animation-heavy pages.
  setInterval(() => {
    if (document.hasFocus()) scheduleCheck(0);
  }, 4000);
})();
