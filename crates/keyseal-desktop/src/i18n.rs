//! Minimal two-language (Simplified Chinese / English) translation layer.
//!
//! The source language is Simplified Chinese; every user-facing literal is
//! wrapped with [`tr`] and looked up in the English table when the UI language
//! is set to English. Dynamic strings use [`tf`] with `{}` placeholders that
//! are filled from the supplied arguments in order.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LanguagePref {
    #[default]
    Zh,
    En,
}

impl LanguagePref {
    pub fn label(self) -> &'static str {
        match self {
            Self::Zh => "简体中文",
            Self::En => "English",
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(lang: LanguagePref) {
    CURRENT.store(
        match lang {
            LanguagePref::Zh => 0,
            LanguagePref::En => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn is_en() -> bool {
    CURRENT.load(Ordering::Relaxed) == 1
}

/// Translate a static user-facing string.
pub fn tr(zh: &'static str) -> &'static str {
    if !is_en() {
        return zh;
    }
    lookup_en(zh).unwrap_or(zh)
}

/// Translate a template that may contain `{}` placeholders.
///
/// Placeholders are substituted in order with `args`; extra placeholders are
/// left as-is, so callers can safely pass only the values they have.
pub fn tf(zh: &'static str, args: &[String]) -> String {
    let template = if is_en() {
        lookup_en(zh).unwrap_or(zh)
    } else {
        zh
    };
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut iter = args.iter();
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        match iter.next() {
            Some(value) => out.push_str(value),
            None => out.push_str("{}"),
        }
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

/// Translate an owned runtime string (typically an error or core message).
/// Falls back to the original text when no entry exists.
pub fn tr_owned(text: String) -> String {
    if !is_en() {
        return text;
    }
    if let Some(hit) = lookup_en(&text) {
        return hit.to_string();
    }
    for (zh, en) in ERROR_PREFIXES {
        if let Some(rest) = text.strip_prefix(zh) {
            return format!("{en}{rest}");
        }
    }
    text
}

fn lookup_en(zh: &str) -> Option<&'static str> {
    EXACT.get(zh).copied()
}

const ERROR_PREFIXES: &[(&str, &str)] = &[
    ("保险库已存在：", "Vault already exists: "),
    ("未找到保险库文件：", "Vault file not found: "),
    (
        "保险库格式版本不受支持：",
        "Unsupported vault format version: ",
    ),
    ("保险库文件损坏：", "Corrupt vault file: "),
    (
        "二维码内容不是有效的 TOTP 绑定信息：",
        "QR content is not a valid TOTP enrollment: ",
    ),
    ("密钥材料无效：", "Invalid key material: "),
    ("文件读写失败：", "File I/O error: "),
    ("数据序列化失败：", "Serialization failed: "),
];

static EXACT: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        ("1 分钟", "1 minute"),
        ("1 小时", "1 hour"),
        ("120 秒", "120 seconds"),
        ("15 分钟", "15 minutes"),
        ("15 秒", "15 seconds"),
        ("30 分钟", "30 minutes"),
        ("30 秒", "30 seconds"),
        ("30 秒（标准）", "30 seconds (standard)"),
        ("5 分钟", "5 minutes"),
        ("60 秒", "60 seconds"),
        (
            "Argon2id + XChaCha20-Poly1305 · 仅本地存储 · 不联网",
            "Argon2id + XChaCha20-Poly1305 · Local storage only · Offline",
        ),
        (
            "Keyseal {} · Rust + egui · 跨平台桌面客户端",
            "Keyseal {} · Rust + egui · Cross-platform desktop client",
        ),
        ("Keyseal 保险库", "Keyseal vault"),
        ("Passkey 导出文件", "Passkey export"),
        ("TOTP 密钥", "TOTP secret"),
        (
            "{} · 每 {} 秒刷新 · 剩余 {} 秒",
            "{} · refreshes every {} seconds · {} seconds remaining",
        ),
        ("一般", "Fair"),
        ("不会自动锁定", "Auto-lock disabled"),
        ("不可发现", "Non-discoverable"),
        ("不备份", "Not backed up"),
        ("两次输入的主密码不一致", "Master passwords do not match"),
        ("两次输入的新主密码不一致", "New master passwords do not match"),
        ("主密码", "Master password"),
        ("主密码已更新", "Master password updated"),
        (
            "主密码已更新，保险库已使用新密钥重新加密。",
            "Master password updated. The vault was re-encrypted with the new key.",
        ),
        (
            "主密码用于加密整个保险库，只保存在你的记忆中，无法找回。",
            "Your master password encrypts the entire vault. It is never stored anywhere and cannot be recovered.",
        ),
        ("主密码（至少 8 个字符）", "Master password (at least 8 characters)"),
        ("也可以直接粘贴网站提供的恢复码", "You can also paste recovery codes from the website"),
        ("仅自己可见的备注", "Private notes only visible to you"),
        ("从不", "Never"),
        ("从剪贴板识别", "Scan clipboard"),
        (
            "从左侧列表选择项目以查看、复制或编辑详情。",
            "Select an item from the list to view, copy or edit its details.",
        ),
        ("位数", "Digits"),
        (
            "你的密码、通行密钥与验证码，只属于这台设备",
            "Your passwords, passkeys and verification codes stay on this device",
        ),
        (
            "你的密码、通行密钥和验证码会加密保存在这台设备上。",
            "Your passwords, passkeys and verification codes are encrypted and stored on this device.",
        ),
        ("使用默认位置", "Use default location"),
        ("例如 Alice", "e.g. Alice"),
        ("例如 GitHub", "e.g. GitHub"),
        ("例如 GitHub 通行密钥", "e.g. GitHub passkey"),
        ("例如 GitHub、公司邮箱", "e.g. GitHub, work email"),
        ("例如 github.com", "e.g. github.com"),
        ("例如 恢复码、软件许可证", "e.g. Recovery codes, software licenses"),
        ("保存", "Save"),
        (
            "保存网站或 App 的用户名、密码与双重验证",
            "Save a username, password and 2FA for a website or app",
        ),
        ("保存设置", "Save settings"),
        ("保险库", "Vault"),
        ("保险库为空", "Your vault is empty"),
        ("保险库尚未解锁", "The vault is locked"),
        (
            "保险库已创建，开始添加你的第一个项目吧",
            "Vault created. Add your first item to get started.",
        ),
        (
            "保险库已导入，请输入原主密码解锁",
            "Vault imported. Enter the original master password to unlock it.",
        ),
        ("保险库已解锁", "Vault unlocked"),
        ("保险库已锁定", "Vault is locked"),
        ("保险库文件", "Vault file"),
        ("允许云备份（Backup Eligible）", "Allow cloud backup (Backup Eligible)"),
        ("允许备份", "Backup eligible"),
        ("全部", "All"),
        ("全部恢复码", "All recovery codes"),
        ("全部项目", "All items"),
        ("公钥", "Public key"),
        ("公钥 COSE", "COSE Public Key"),
        (
            "共 {} 个项目 · Argon2id（{} MiB / {} 轮）· XChaCha20-Poly1305",
            "{} items · Argon2id ({} MiB / {} iterations) · XChaCha20-Poly1305",
        ),
        ("关于", "About"),
        ("关闭", "Close"),
        ("内容", "Content"),
        ("再次输入主密码", "Re-enter master password"),
        ("再次输入新主密码", "Re-enter new master password"),
        ("凭据 ID", "Credential ID"),
        (
            "凭据 ID 与用户信息保存在密钥本身，可免用户名登录",
            "The credential ID and user info are stored in the key itself for usernameless sign-in",
        ),
        ("凭据属性", "Credential flags"),
        ("创建主密码", "Create a master password"),
        ("创建保险库", "Create vault"),
        ("删除", "Delete"),
        (
            "删除后无法恢复。如果这是唯一保存该密码、验证码或通行密钥的地方，请先确认已有备份。",
            "This cannot be undone. If this is the only copy of the password, code or passkey, make sure you have a backup first.",
        ),
        ("删除这个项目？", "Delete this item?"),
        ("刷新周期", "Period"),
        ("剪贴板自动清除", "Clear clipboard after"),
        (
            "剪贴板里没有图片。请先截图包含二维码的区域，再点击“从剪贴板识别”。",
            "No image found in the clipboard. Take a screenshot that contains the QR code, then click \"Scan clipboard\".",
        ),
        (
            "加密保存恢复代码、许可证或其他私密文本",
            "Store recovery codes, licenses or other private text encrypted",
        ),
        ("单条恢复码过长", "Recovery code is too long"),
        ("双重验证 · 验证码", "Two-factor authentication · Verification code"),
        ("取消", "Cancel"),
        ("取消收藏", "Remove from favorites"),
        ("只有密码条目可以保存验证码", "Only login items can store verification codes"),
        ("可发现凭据", "Discoverable"),
        ("可发现凭据（Discoverable）", "Discoverable credential"),
        ("名称", "Title"),
        ("名称（可选）", "Title (optional)"),
        ("哈希算法", "Hash algorithm"),
        ("图片", "Images"),
        ("备注", "Notes"),
        ("复制", "Copy"),
        ("复制 otpauth 链接", "Copy otpauth link"),
        ("复制全部", "Copy all"),
        ("复制内容", "Copy content"),
        ("复制密码", "Copy password"),
        (
            "复制密码、验证码或恢复码后，若剪贴板内容未被替换，将在到期后清空。",
            "After copying a password, code or recovery code, the clipboard is cleared once expired unless you copied something else.",
        ),
        ("复制密钥", "Copy secret"),
        ("复制此恢复码", "Copy this recovery code"),
        ("复制用户名", "Copy username"),
        ("复制网站", "Copy website"),
        ("复制验证码", "Copy code"),
        ("外观", "Appearance"),
        ("大写字母 A-Z", "Uppercase A-Z"),
        ("太短", "Too short"),
        ("安全", "Security"),
        ("安全笔记", "Secure note"),
        ("密码", "Password"),
        ("密码生成器", "Password generator"),
        ("密钥", "Secret"),
        ("密钥（Base32）", "Secret (Base32)"),
        ("导入 Keyseal 保险库", "Import Keyseal vault"),
        ("导入保险库…", "Import vault…"),
        ("导入保险库？", "Import vault?"),
        ("导入通行密钥文件", "Import passkey file"),
        ("导入通行密钥文件…", "Import passkey file…"),
        ("导出保险库文件", "Export vault file"),
        ("导出保险库文件…", "Export vault file…"),
        (
            "导出的 .passkey.json 文件包含未加密的 P-256 私钥。任何拿到该文件的人都可以冒充此通行密钥。请只保存到安全位置，用完及时删除。",
            "The exported .passkey.json contains an unencrypted P-256 private key. Anyone with this file can impersonate the passkey. Store it in a safe place and delete it when done.",
        ),
        (
            "导出的文件仍由当前主密码加密，可在另一台电脑的解锁界面通过「导入保险库…」使用相同主密码解锁。",
            "The exported file stays encrypted with your current master password. On another computer use \"Import vault…\" on the unlock screen and enter the same master password.",
        ),
        ("导出通行密钥", "Export passkey"),
        ("导出通行密钥？", "Export passkey?"),
        ("小写字母 a-z", "Lowercase a-z"),
        ("尚未使用", "Never used"),
        ("工具", "Tools"),
        ("已保存安全笔记", "Secure note saved"),
        ("已保存密码", "Password saved"),
        ("已保存更改", "Changes saved"),
        ("已保存通行密钥更改", "Passkey changes saved"),
        ("已保存验证码设置", "Verification code settings saved"),
        ("已删除项目", "Item deleted"),
        ("已因闲置自动锁定", "Locked automatically after inactivity"),
        ("已备份标记", "Backed up flag"),
        ("已导入通行密钥", "Passkey imported"),
        (
            "已导出保险库文件，可在其他电脑导入并用相同主密码解锁",
            "Vault file exported. Import it on another computer and unlock with the same master password.",
        ),
        ("已导出通行密钥文件", "Passkey file exported"),
        ("已收藏", "Favorite"),
        ("已添加验证码", "Verification code added"),
        ("已生成 10 个备用恢复码", "Generated 10 backup recovery codes"),
        ("已生成并保存通行密钥", "Passkey generated and saved"),
        ("已解析 otpauth 链接", "otpauth link parsed"),
        ("已解锁", "Unlocked"),
        ("已识别二维码图片", "QR code image recognized"),
        ("已识别剪贴板图片中的二维码", "QR code recognized from clipboard image"),
        ("开始使用 Keyseal", "Get started with Keyseal"),
        ("强", "Strong"),
        ("当前主密码", "Current master password"),
        (
            "当前保险库位置已存在文件，导入会覆盖它。原保险库不会被自动备份，请先确认已经导出过备份。",
            "A vault already exists at the destination and will be overwritten. The original vault is not backed up automatically; make sure you have exported a backup first.",
        ),
        ("很强", "Very strong"),
        ("恢复码", "Recovery code"),
        ("恢复码数量不能超过 100 条", "At most 100 recovery codes are allowed"),
        ("恢复码（可选，每行一个）", "Recovery codes (optional, one per line)"),
        (
            "所有数据仅保存在本机；应用不包含网络同步功能。",
            "All data stays on this device; the app does not include network sync.",
        ),
        ("所选文件", "Selected file"),
        ("所选项目不是安全笔记", "The selected item is not a secure note"),
        ("所选项目不是密码条目", "The selected item is not a login"),
        ("所选项目不是通行密钥", "The selected item is not a passkey"),
        ("打开 Keyseal 保险库", "Open Keyseal vault"),
        ("打开其他保险库…", "Open another vault…"),
        ("打开密码生成器", "Open password generator"),
        ("扫描 / 导入二维码", "Scan / import QR code"),
        ("扫描二维码", "Scan QR code"),
        (
            "扫描二维码绑定，自动生成 6 位验证码并保存恢复码",
            "Scan a QR code to enroll, generate 6-digit codes automatically and save recovery codes",
        ),
        (
            "扫描网站提供的二维码，保存恢复码，并每 30/60 秒自动生成 6 位验证码。",
            "Scan the QR code from the website, save recovery codes and generate 6-digit codes every 30/60 seconds.",
        ),
        ("扫描验证码", "Scan verification code"),
        ("找不到要导出的通行密钥", "No passkey to export was found"),
        ("找不到要编辑的项目", "The item to edit was not found"),
        ("搜索", "Search"),
        ("收藏", "Favorites"),
        ("收起", "Collapse"),
        ("数字 0-9", "Digits 0-9"),
        ("新主密码", "New master password"),
        ("新主密码至少需要 8 个字符", "The new master password must be at least 8 characters"),
        ("新主密码（至少 8 个字符）", "New master password (at least 8 characters)"),
        ("新建安全笔记", "New secure note"),
        ("新建密码", "New password"),
        ("新建通行密钥", "New passkey"),
        ("新建项目", "New item"),
        ("无法写入保险库文件", "Could not write the vault file"),
        ("无法访问系统剪贴板", "Could not access the system clipboard"),
        ("显示", "Show"),
        ("显示二维码", "Show QR code"),
        ("显示名称", "Display name"),
        ("显示名称（可选）", "Display name (optional)"),
        ("显示密码", "Show password"),
        ("显示密钥", "Show secret"),
        ("显示新密码", "Show new password"),
        ("更改主密码", "Change master password"),
        ("更改保存位置…", "Change location…"),
        ("更新主密码", "Update master password"),
        ("最近使用", "Last used"),
        ("未命名", "Untitled"),
        ("未命名项目", "Untitled item"),
        ("未命名验证码", "Untitled code"),
        ("未填写", "Not set"),
        ("未填写账号", "No account"),
        ("未备份标记", "Not backed up flag"),
        ("未知时间", "Unknown time"),
        ("未设置密码", "No password set"),
        ("未输入", "Not entered"),
        ("本地加密保险库", "Local encrypted vault"),
        ("查看密钥", "View secret"),
        (
            "标记为可同步到用户的密码管理器（是否同步由系统决定）",
            "Mark as eligible for syncing to the user's password manager (actual sync is decided by the system)",
        ),
        ("欢迎回来", "Welcome back"),
        (
            "每行一个恢复码，例如 ABCD-EFGH\n生成会替换当前文本",
            "One recovery code per line, e.g. ABCD-EFGH\nGenerating replaces the current text",
        ),
        ("没有找到匹配的项目", "No matching items"),
        ("浅色", "Light"),
        ("测试版", "Beta"),
        ("深色", "Dark"),
        ("添加双重验证（TOTP）", "Add two-factor authentication (TOTP)"),
        ("添加验证码", "Add verification code"),
        ("清除搜索", "Clear search"),
        ("点击左上角“新建项目”开始", "Click \"New item\" in the top-left to get started"),
        ("生成", "Generate"),
        ("生成 10 个备用码", "Generate 10 backup codes"),
        ("生成并保存", "Generate and save"),
        ("生成并填入", "Generate and fill"),
        (
            "生成真实的 ES256 WebAuthn 凭据并加密保存",
            "Generate a real ES256 WebAuthn credential and store it encrypted",
        ),
        ("用户名", "Username"),
        (
            "用手机验证器扫码，即可在另一台设备上生成相同的验证码。",
            "Scan with a phone authenticator to generate the same codes on another device.",
        ),
        ("登录信息", "Login details"),
        ("确认新主密码", "Confirm new master password"),
        (
            "私钥以加密形式保存在本地保险库中；导出的 .passkey.json 会包含明文私钥。当前版本提供密钥的生成、存储、签名与导入导出；系统密码管理器 / 浏览器自动填充接入需要平台原生适配器。",
            "The private key is stored encrypted in the local vault; exported .passkey.json files contain the private key in plain text. This version supports key generation, storage, signing and import/export; system password manager / browser autofill integration uses a platform-native adapter.",
        ),
        ("稳定版", "Stable"),
        ("立即锁定", "Lock now"),
        ("笔记内容", "Note content"),
        ("笔记内容会随保险库一起加密", "Note content is encrypted with the vault"),
        ("符号 !@#", "Symbols !@#"),
        ("签发方", "Issuer"),
        ("签名计数器", "Signature counter"),
        ("算法", "Algorithm"),
        ("继续导出", "Continue export"),
        ("编辑", "Edit"),
        ("编辑安全笔记", "Edit secure note"),
        ("编辑密码", "Edit password"),
        ("编辑并添加", "Edit and add"),
        ("编辑通行密钥", "Edit passkey"),
        ("编辑验证码", "Edit verification code"),
        ("网站", "Website"),
        ("网站名称", "Website name"),
        ("网站地址", "Website address"),
        ("网站显示名称", "Website display name"),
        ("网站标识", "Relying Party ID"),
        ("网站标识（Relying Party ID）", "Relying Party ID"),
        (
            "网站标识（Relying Party ID，创建后不可更改）",
            "Relying Party ID (cannot be changed after creation)",
        ),
        ("自动锁定", "Auto-lock"),
        ("覆盖并导入", "Overwrite and import"),
        ("解析链接", "Parse link"),
        ("解锁", "Unlock"),
        ("设置", "Settings"),
        ("显示主窗口", "Show Keyseal"),
        ("锁定保险库", "Lock vault"),
        ("退出 Keyseal", "Quit Keyseal"),
        ("Keyseal — 已锁定", "Keyseal — Locked"),
        ("Keyseal — 已解锁", "Keyseal — Unlocked"),
        ("设置密码", "Set password"),
        ("设置已保存", "Settings saved"),
        ("试试其他关键词，或清除搜索", "Try another keyword or clear the search"),
        (
            "该文件已经是当前保险库，请直接输入主密码解锁",
            "This file is already the current vault. Enter the master password to unlock it.",
        ),
        ("该通行密钥已存在于保险库中", "This passkey already exists in the vault"),
        ("请至少填写签发方或账号", "Enter at least an issuer or an account"),
        ("请输入主密码", "Enter your master password"),
        ("请输入名称", "Enter a title"),
        ("请输入用户名", "Enter a username"),
        ("账号", "Account"),
        ("账号名称或邮箱", "Account name or email"),
        ("资料库", "Library"),
        ("跟随系统", "System"),
        ("较弱", "Weak"),
        ("输入主密码以解锁本地加密保险库。", "Enter your master password to unlock the local encrypted vault."),
        (
            "还没有保存恢复码。建议把网站提供的恢复码保存在这里，或生成一组离线备用码。",
            "No recovery codes saved yet. Store the codes from the website here, or generate an offline backup set.",
        ),
        ("还没有安全笔记", "No secure notes yet"),
        ("还没有密码", "No passwords yet"),
        ("还没有收藏项目", "No favorites yet"),
        ("还没有通行密钥", "No passkeys yet"),
        ("还没有验证码", "No verification codes yet"),
        (
            "这条安全笔记还没有内容。点击“编辑”开始记录。",
            "This secure note is empty. Click \"Edit\" to start writing.",
        ),
        ("选择 TOTP 二维码图片", "Choose TOTP QR image"),
        ("选择一个项目", "Select an item"),
        ("选择二维码图片…", "Choose QR image…"),
        ("选择保险库保存位置", "Choose vault location"),
        (
            "选择网站保存的二维码图片，或先截图再点“从剪贴板识别”。也可以直接粘贴 otpauth:// 链接。",
            "Choose the QR image saved from the website, or take a screenshot and click \"Scan clipboard\". You can also paste an otpauth:// link.",
        ),
        ("通行密钥", "Passkeys"),
        ("通行密钥详情", "Passkey details"),
        ("通行密钥（Passkey）", "Passkey"),
        ("邮箱或用户名", "Email or username"),
        ("重新生成", "Regenerate"),
        ("长度", "Length"),
        ("闲置 1 小时后锁定", "Locks after 1 hour idle"),
        (
            "闲置超过设定时间后自动锁定保险库并清除内存中的密钥。",
            "Locks the vault and clears keys from memory after the configured idle time.",
        ),
        ("隐藏", "Hide"),
        ("隐藏密码", "Hide password"),
        ("隐藏密钥", "Hide secret"),
        ("验证码", "Verification codes"),
        ("验证码二维码", "Verification code QR"),
        ("验证码绑定链接", "Verification enrollment link"),
        ("验证码（TOTP）", "Verification code (TOTP)"),
        ("默认使用签发方与账号", "Defaults to issuer and account"),
        ("文件图标", "File icon"),
        ("已注册 .keyseal 文件图标", ".keyseal file icon registered"),
        ("未注册 .keyseal 文件图标", ".keyseal file icon not registered"),
        (
            "保险库文件会显示 Keyseal 图标；Windows 与 Linux 还支持双击打开。",
            "Vault files show the Keyseal icon; double-click to open is supported on Windows and Linux.",
        ),
        ("保险库文件使用系统默认图标。", "Vault files use the system default icon."),
        ("取消注册图标", "Unregister icon"),
        ("重新注册图标", "Register icon"),
        (
            "已取消注册 .keyseal 文件图标",
            "Unregistered the .keyseal file icon",
        ),
        (
            "已重新注册 .keyseal 文件图标",
            "Registered the .keyseal file icon",
        ),
        // Core error messages (exact matches)
        ("主密码错误，或保险库文件已损坏", "Invalid master password or corrupt vault file"),
        ("主密码错误", "Invalid master password"),
        ("未识别到二维码", "No QR code recognized"),
        ("主密码至少需要 8 个字符", "Master password must be at least 8 characters"),
        ("两次输入的主密码不一致", "Master passwords do not match"),
        // Dynamic templates
        ("{} · 点击在浏览器中打开", "{} · Click to open in browser"),
        ("{} 位", "{} digits"),
        ("{} 分钟", "{} minutes"),
        ("{} 秒", "{} seconds"),
        ("{} 项", "{} items"),
        ("保存失败：{}", "Save failed: {}"),
        ("写入文件失败：{}", "Failed to write file: {}"),
        ("创建于 {}", "Created {}"),
        ("导入失败：{}", "Import failed: {}"),
        ("导出失败：{}", "Export failed: {}"),
        ("已复制{}", "Copied {}"),
        (
            "已复制{}，{} 秒后自动清除剪贴板",
            "Copied {}. Clipboard will clear in {} seconds.",
        ),
        ("恢复码（{}）", "Recovery codes ({})"),
        ("文件位置：{}", "File location: {}"),
        ("无法保存界面偏好：{}", "Could not save UI preferences: {}"),
        ("无法导入：{}", "Cannot import: {}"),
        ("无法生成验证码：{}", "Could not generate code: {}"),
        ("无法读取文件：{}", "Could not read file: {}"),
        ("最近更新 {}", "Updated {}"),
        ("来源：{}", "Source: {}"),
        ("生成二维码失败：{}", "Could not generate QR code: {}"),
        ("目标：{}", "Destination: {}"),
        ("闲置 {} 分钟后锁定", "Locks after {} minutes idle"),
        ("当前版本：{}", "Current version: {}"),
        ("更新通道", "Update channel"),
        (
            "稳定版仅接收正式版本；测试版还会接收 alpha、beta 等预发布版本。",
            "Stable receives release versions only; Beta also receives alpha, beta and other pre-release versions.",
        ),
        ("正在检查更新…", "Checking for updates…"),
        ("检查更新", "Check for updates"),
        ("已是最新版本", "You are on the latest version"),
        ("发现新版本 {}", "New version available: {}"),
        ("预发布版本", "Pre-release"),
        ("发布时间：{}", "Published: {}"),
        ("打开 GitHub Release 页面", "Open the GitHub Release page"),
        ("语言", "Language"),
        ("软件更新", "Software update"),
        (
            "所有数据仅保存在本机；应用不包含云同步。",
            "All data stays on this device; the app does not include cloud sync.",
        ),
        (
            "GitHub 认证失败（HTTP 401）。请检查环境变量 KEYSEAL_GITHUB_TOKEN 是否有效。",
            "GitHub authentication failed (HTTP 401). Check that the KEYSEAL_GITHUB_TOKEN environment variable is valid.",
        ),
        (
            "无法访问发布信息（HTTP 404）。私有仓库需设置环境变量 KEYSEAL_GITHUB_TOKEN（具备 Contents: Read 权限）后重试。",
            "Cannot access release information (HTTP 404). For a private repository, set the KEYSEAL_GITHUB_TOKEN environment variable with Contents: Read permission and retry.",
        ),
        ("检查更新失败：HTTP {}", "Update check failed: HTTP {}"),
        ("检查更新失败：{}", "Update check failed: {}"),
        ("无法解析发布信息：{}", "Could not parse release information: {}"),
        ("缺少 GitHub Token", "Missing GitHub token"),
        ("检查更新线程意外退出", "Update check worker exited unexpectedly"),
    ])
});
