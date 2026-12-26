// Tiny i18n helper for the Keyseal extension.
// Source strings are Simplified Chinese; English is used when the browser UI
// language is not Chinese. `{}` placeholders are filled in order.
(function () {
  const EN = {
    "本地密码、验证码与通行密钥": "Local passwords, codes & passkeys",
    "锁定": "Lock",
    "解锁保险库": "Unlock vault",
    "输入 Keyseal 的主密码。密码只通过本机管道发送，不会联网。":
      "Enter your Keyseal master password. It is only sent over the local pipe and never goes online.",
    "主密码": "Master password",
    "输入主密码": "Enter master password",
    "显示": "Show",
    "隐藏": "Hide",
    "解锁": "Unlock",
    "当前网站": "Current site",
    "搜索全部登录项（标题 / 用户名 / 网站）": "Search all logins (title / username / site)",
    "当前网站没有匹配项": "No matches for this site",
    "在上方搜索保险库，或确认条目中保存的网站地址。":
      "Search your vault above, or check the website saved in the entry.",
    "通行密钥（Passkey）：网页调用 WebAuthn 时，Keyseal 会自动弹出并完成注册或登录。":
      "Passkeys: when a page calls WebAuthn, Keyseal pops up to complete registration or sign-in.",
    "正在连接本地保险库…": "Connecting to the local vault…",
    "解锁中…": "Unlocking…",
    "已填充登录信息和验证码": "Filled login and verification code",
    "已填充到当前页面": "Filled into the current page",
    "已填充验证码": "Verification code filled",
    "已填充": "Filled",
    "页面没有可填充的验证码输入框": "No verification code field found on this page",
    "页面没有可填充的密码输入框": "No password field found on this page",
    "读取中…": "Loading…",
    "填充中…": "Filling…",
    "填充": "Fill",
    "验证码": "Code",
    "未命名": "Untitled",
    "无用户名": "No username",
    "没有找到匹配的登录项": "No matching logins",
    "保险库里还没有可填充的密码": "No fillable passwords in the vault yet",
    "换一个关键词试试。": "Try another keyword.",
    "可以在上方搜索全部登录项，或在 Keyseal 中补充网站地址。":
      "Search all logins above, or add website addresses in Keyseal.",
    "更新中…": "Refreshing…",
    "已锁定": "Locked",
    "搜索整个保险库": "Searching the whole vault",
    "保险库已解锁": "Vault unlocked",
    "保险库已锁定，请重新输入主密码。": "Vault locked. Enter your master password again.",
    "读取失败": "Failed to read",
    "无法在当前页面运行填充：": "Cannot run fill on this page: ",
    "请刷新页面后重试": "Refresh the page and try again",
    "填充失败": "Fill failed",
    "请输入主密码": "Enter your master password",
    "无法获取当前标签页。": "Could not get the current tab.",
    "无活动标签页": "No active tab",
    "非网页页面": "Not a web page",
    "本地桥接不可用": "Local bridge unavailable",
    "操作失败": "Operation failed",
    "本地桥接没有响应": "The local bridge did not respond",
    "本地桥接返回错误": "The local bridge returned an error",
    "无法连接本地桥接": "Cannot connect to the local bridge",
    "找不到保险库": "Vault not found",
    "\n请先安装 Keyseal 本地桥接（Windows 运行 packaging\\windows\\install-native-host.ps1；macOS 运行 packaging/macos/install-native-host.sh），然后重新加载扩展。":
      "\nInstall the Keyseal native host first (Windows: run packaging\\windows\\install-native-host.ps1; macOS: run packaging/macos/install-native-host.sh), then reload the extension.",
    "\n请先打开 Keyseal 桌面端创建保险库。":
      "\nOpen the Keyseal desktop app first to create a vault.",
    "当前页面没有找到验证码输入框": "No verification code field found on this page",
    "验证码为空": "Verification code is empty",
    "只能在顶层页面填充": "Filling is only supported in the top-level page",
    "当前页面没有找到密码输入框": "No password field found on this page",
    "没有可填充的内容": "Nothing to fill",
    "填充失败：": "Fill failed: ",
    "未知错误": "Unknown error",
    "扩展上下文不可用": "Extension context unavailable",
    "扩展上下文不可用，请刷新页面": "Extension context unavailable. Reload the page.",
    "填充验证码": "Fill code",
    "Keyseal 验证码": "Keyseal verification code",
    "正在计算验证码": "Generating code",
    "未找到验证码输入框": "No verification code field found",
    "请先解锁 Keyseal": "Unlock Keyseal first",
    "无法启动 Keyseal 本地桥接：": "Could not start the Keyseal native host: ",
    "Keyseal 本地桥接已断开": "Keyseal native host disconnected",
    "发送到本地桥接失败": "Failed to send to the native host",
    "来源不是 Keyseal 扩展": "Sender is not the Keyseal extension",
    "内容脚本不能调用该方法": "Content scripts cannot call this method",
    "通行密钥请求的网站与当前页面不匹配":
      "The passkey request's website does not match the current page",
    "当前页面不是网页": "The current page is not a web page",
    "Keyseal 操作失败": "Keyseal operation failed",
    "用户取消了通行密钥操作": "The user cancelled the passkey operation",
    "Keyseal 通行密钥": "Keyseal passkey",
    "通行密钥 · Passkey": "Passkey",
    "网站": "Website",
    "输入主密码以解锁 Keyseal 保险库": "Enter your master password to unlock the Keyseal vault",
    "选择通行密钥": "Choose a passkey",
    "使用系统通行密钥": "Use system passkey",
    "取消": "Cancel",
    "处理中…": "Working…",
    "继续": "Continue",
    "创建通行密钥": "Create passkey",
    "使用通行密钥": "Use passkey",
    "为 {} 验证身份后继续。": "Authenticate for {} to continue.",
    "通行密钥": "Passkey",
    "使用所选通行密钥": "Use selected passkey",
    "此账号": "this account",
    "为 {} 在 {} 创建并保存通行密钥。": "Create and save a passkey for {} on {}.",
    "选择要用于 {} 的通行密钥。": "Choose a passkey for {}.",
    "解锁失败": "Unlock failed",
    "请选择一个通行密钥": "Select a passkey",
    "当前页面不是安全上下文，无法计算 WebAuthn 摘要":
      "This page is not a secure context; cannot compute the WebAuthn digest",
    "保险库已锁定": "Vault is locked",
    "通行密钥操作失败": "Passkey operation failed",
    "无法显示 Keyseal 通行密钥对话框": "Could not show the Keyseal passkey dialog",
    "通行密钥请求参数无效": "Invalid passkey request parameters",
    "通行密钥的网站标识与当前页面不匹配":
      "The passkey's relying party ID does not match this page",
    "Keyseal 仅支持 ES256（-7）通行密钥": "Keyseal only supports ES256 (-7) passkeys",
  };

  const locale = String(navigator.language || "zh").toLowerCase();
  const useEnglish = !locale.startsWith("zh");

  function t(zh, ...args) {
    let out = useEnglish ? EN[zh] || zh : zh;
    let index = 0;
    return out.replace(/\{\}/g, () => (index < args.length ? String(args[index++]) : "{}"));
  }

  globalThis.KeysealI18n = { t, english: useEnglish };
})();
