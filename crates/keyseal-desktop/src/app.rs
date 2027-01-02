use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CentralPanel, Color32, Context, FontId, Frame, Key, Layout, Margin, Order,
    Panel, RichText, ScrollArea, Sense, Stroke, Ui, Vec2,
};
use keyseal_core::model::now_unix;
use keyseal_core::qr::encode_qr;
use keyseal_core::storage;
use keyseal_core::{
    generate_recovery_codes, import_vault_file, validate_master_password, validate_vault_file,
    Item, ItemKind, TotpConfig, VaultSession,
};
use uuid::Uuid;
use zeroize::Zeroize;

use crate::modals::{
    add_menu_ui, confirm_delete_ui, confirm_export_ui, confirm_import_vault_ui, kind_label,
    login_editor_ui, note_editor_ui, passkey_editor_ui, password_generator_ui, settings_ui,
    strength_meter, totp_editor_ui, totp_qr_ui, LoginForm, Modal, ModalOutcome, NoteForm,
    PasskeyForm, PasswordGeneratorForm, SettingsForm, TotpForm,
};
use crate::theme::{self, AppPrefs, Palette, UpdateChannel};
use crate::tray::{TrayAction, TrayController};
use crate::update::{check_for_update, current, ReleaseInfo, UpdateError};
use crate::widgets::{
    button, button_full, button_with, card_frame, display_font, divider, error_banner, icon_button,
    icon_button_tinted, info_banner, link_button, list_row_shell, modal_frame, paint_badge,
    paint_brand_mark, paint_glow, paint_icon, paint_ring, paint_text, paint_text_right,
    search_field, section_label, sidebar_row, text_field_width, ButtonKind, Icon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Favorites,
    Logins,
    Passkeys,
    Totp,
    Notes,
}

impl Filter {
    pub fn title(self) -> &'static str {
        match self {
            Self::All => crate::i18n::tr("全部项目"),
            Self::Favorites => crate::i18n::tr("收藏"),
            Self::Logins => crate::i18n::tr("密码"),
            Self::Passkeys => crate::i18n::tr("通行密钥"),
            Self::Totp => crate::i18n::tr("验证码"),
            Self::Notes => crate::i18n::tr("安全笔记"),
        }
    }

    pub fn matches(self, item: &Item) -> bool {
        match self {
            Self::All => true,
            Self::Favorites => item.favorite,
            Self::Logins => item.kind() == ItemKind::Login,
            Self::Passkeys => item.kind() == ItemKind::Passkey,
            Self::Totp => item.has_totp(),
            Self::Notes => item.kind() == ItemKind::SecureNote,
        }
    }

    fn empty_title(self) -> &'static str {
        match self {
            Self::All => crate::i18n::tr("保险库为空"),
            Self::Favorites => crate::i18n::tr("还没有收藏项目"),
            Self::Logins => crate::i18n::tr("还没有密码"),
            Self::Passkeys => crate::i18n::tr("还没有通行密钥"),
            Self::Totp => crate::i18n::tr("还没有验证码"),
            Self::Notes => crate::i18n::tr("还没有安全笔记"),
        }
    }
}

#[derive(Default)]
pub struct DetailState {
    pub reveal_password: bool,
    pub reveal_recovery: bool,
    pub show_totp_secret: bool,
}

#[derive(Default)]
pub struct AuthForm {
    pub master: String,
    pub confirm: String,
    pub show: bool,
    pub error: Option<String>,
    pub creating: bool,
}

impl AuthForm {
    pub fn clear(&mut self) {
        self.master.zeroize();
        self.confirm.zeroize();
        self.show = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub expires_at: Instant,
}

struct ClipboardGuard {
    text: String,
    clear_at: Instant,
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        self.text.zeroize();
    }
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Failed(UpdateError),
}

pub struct KeysealApp {
    pub prefs: AppPrefs,
    pub vault_path: PathBuf,
    pub session: Option<VaultSession>,
    pub auth: AuthForm,
    pub filter: Filter,
    pub search: String,
    pub selected: Option<Uuid>,
    pub modal: Option<Modal>,
    pub detail: DetailState,
    pub toast: Option<Toast>,
    pub update_state: UpdateState,
    update_rx: Option<std::sync::mpsc::Receiver<Result<Option<ReleaseInfo>, UpdateError>>>,
    clipboard_guard: Option<ClipboardGuard>,
    last_activity: Instant,
    tray: Option<TrayController>,
    tray_actions: Arc<Mutex<VecDeque<TrayAction>>>,
    window_visible: bool,
    quitting: bool,
    #[cfg(target_os = "windows")]
    hwnd: Option<isize>,
}

impl KeysealApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut prefs = AppPrefs::load();
        crate::i18n::set_language(prefs.language);
        theme::install(&cc.egui_ctx, &prefs);
        if prefs.register_file_icon {
            crate::file_assoc::register();
        }
        // Opening a `.keyseal` file from Explorer / Finder / a desktop entry
        // passes the vault path as the first argument.
        let cli_vault = std::env::args_os().skip(1).map(PathBuf::from).find(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map_or(false, |ext| ext.eq_ignore_ascii_case("keyseal"))
        });
        let vault_path = if let Some(path) = cli_vault {
            prefs.last_vault_path = Some(path.clone());
            let _ = prefs.save();
            path
        } else {
            prefs
                .last_vault_path
                .clone()
                .filter(|path| path.is_file())
                .unwrap_or_else(storage::default_vault_path)
        };
        if prefs.register_file_icon {
            crate::file_assoc::decorate_vault(&vault_path);
        }
        let creating = !vault_path.is_file();
        let tray_actions = Arc::new(Mutex::new(VecDeque::new()));
        let tray = match TrayController::new(&cc.egui_ctx, tray_actions.clone(), prefs.language) {
            Ok(tray) => Some(tray),
            Err(err) => {
                log::warn!("system tray unavailable: {err}");
                None
            }
        };
        Self {
            prefs,
            vault_path,
            session: None,
            auth: AuthForm {
                creating,
                ..Default::default()
            },
            filter: Filter::All,
            search: String::new(),
            selected: None,
            modal: None,
            detail: DetailState::default(),
            toast: None,
            update_state: UpdateState::Idle,
            update_rx: None,
            clipboard_guard: None,
            last_activity: Instant::now(),
            tray,
            tray_actions,
            window_visible: true,
            quitting: false,
            #[cfg(target_os = "windows")]
            hwnd: None,
        }
    }

    pub fn start_update_check(&mut self, channel: UpdateChannel) {
        if matches!(self.update_state, UpdateState::Checking) {
            return;
        }
        self.update_state = UpdateState::Checking;
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        let token = std::env::var("KEYSEAL_GITHUB_TOKEN").ok();
        std::thread::spawn(move || {
            let result = check_for_update(channel, &current(), token.as_deref());
            let _ = tx.send(result);
        });
    }

    fn poll_update(&mut self, ctx: &Context) {
        let Some(rx) = self.update_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.update_rx = None;
                self.update_state = match result {
                    Ok(Some(release)) => UpdateState::Available(release),
                    Ok(None) => UpdateState::UpToDate,
                    Err(err) => UpdateState::Failed(err),
                };
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.update_rx = None;
                self.update_state = UpdateState::Failed(UpdateError::Network(
                    crate::i18n::tr("检查更新线程意外退出").into(),
                ));
                ctx.request_repaint();
            }
        }
    }

    pub fn save_session(&mut self) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        match session.save() {
            Ok(()) => true,
            Err(err) => {
                self.toast_error(crate::i18n::tf(
                    "保存失败：{}",
                    &[crate::i18n::tr_owned(err.to_string())],
                ));
                false
            }
        }
    }

    pub fn toast_success(&mut self, message: impl Into<String>) {
        self.toast = Some(Toast {
            message: crate::i18n::tr_owned(message.into()),
            kind: ToastKind::Success,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    pub fn toast_error(&mut self, message: impl Into<String>) {
        self.toast = Some(Toast {
            message: crate::i18n::tr_owned(message.into()),
            kind: ToastKind::Error,
            expires_at: Instant::now() + Duration::from_secs(5),
        });
    }

    pub fn toast_info(&mut self, message: impl Into<String>) {
        self.toast = Some(Toast {
            message: crate::i18n::tr_owned(message.into()),
            kind: ToastKind::Info,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    pub fn copy_to_clipboard(&mut self, ctx: &Context, text: &str, label: &str) {
        let clear_seconds = self
            .session
            .as_ref()
            .map(|session| session.vault().settings.clipboard_clear_seconds)
            .unwrap_or(0);
        let mut copied = false;
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            if clipboard.set_text(text.to_string()).is_ok() {
                copied = true;
            }
        }
        if !copied {
            ctx.copy_text(text.to_string());
        }
        if clear_seconds > 0 {
            self.clipboard_guard = Some(ClipboardGuard {
                text: text.to_string(),
                clear_at: Instant::now() + Duration::from_secs(u64::from(clear_seconds)),
            });
            self.toast_success(crate::i18n::tf(
                "已复制{}，{} 秒后自动清除剪贴板",
                &[label.to_string(), clear_seconds.to_string()],
            ));
        } else {
            self.clipboard_guard = None;
            self.toast_success(crate::i18n::tf("已复制{}", &[label.to_string()]));
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn clear_clipboard_if_ours(&mut self) {
        let Some(guard) = self.clipboard_guard.take() else {
            return;
        };
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            if let Ok(current) = clipboard.get_text() {
                if current == guard.text {
                    let _ = clipboard.set_text(String::new());
                }
            }
        }
    }

    fn tick(&mut self, ctx: &Context) {
        let now = Instant::now();
        self.poll_update(ctx);
        // While hidden the raw input is stale; only visible interaction counts as activity.
        let had_events = self.window_visible && ctx.input(|input| !input.events.is_empty());
        if had_events {
            self.last_activity = now;
        }

        if self.session.is_some() {
            let auto_lock = self
                .session
                .as_ref()
                .map(|session| session.vault().settings.auto_lock_minutes)
                .unwrap_or(0);
            if auto_lock > 0
                && self.last_activity.elapsed() >= Duration::from_secs(u64::from(auto_lock) * 60)
            {
                self.lock_vault(ctx, Some(crate::i18n::tr("已因闲置自动锁定")));
            }
        }

        let clipboard_due = self
            .clipboard_guard
            .as_ref()
            .is_some_and(|guard| now >= guard.clear_at);
        if clipboard_due {
            self.clear_clipboard_if_ours();
        }

        if self
            .toast
            .as_ref()
            .is_some_and(|toast| now >= toast.expires_at)
        {
            self.toast = None;
        }

        if let Some(tray) = self.tray.as_mut() {
            tray.sync(self.prefs.language, self.session.is_none());
        }

        if !self.window_visible {
            // Backgrounded to the tray: only wake for real deadlines instead of
            // polling at UI refresh rates.
            let mut delay: Option<Duration> = None;
            let mut wake = |at: Instant| {
                let wait = at.saturating_duration_since(now);
                delay = Some(delay.map_or(wait, |current: Duration| current.min(wait)));
            };
            if self.update_rx.is_some() {
                wake(now + Duration::from_millis(200));
            }
            if let Some(guard) = &self.clipboard_guard {
                wake(guard.clear_at);
            }
            if let Some(session) = &self.session {
                let auto_lock = session.vault().settings.auto_lock_minutes;
                if auto_lock > 0 {
                    wake(self.last_activity + Duration::from_secs(u64::from(auto_lock) * 60));
                }
            }
            if let Some(delay) = delay {
                ctx.request_repaint_after(delay);
            }
            return;
        }

        if matches!(self.update_state, UpdateState::Checking) {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else if self.session.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if self.toast.is_some() || self.clipboard_guard.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn handle_tray_actions(&mut self, ctx: &Context) {
        let actions: Vec<TrayAction> = match self.tray_actions.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(poisoned) => poisoned.into_inner().drain(..).collect(),
        };
        for action in actions {
            match action {
                TrayAction::Show => self.show_window(ctx),
                #[cfg(target_os = "macos")]
                TrayAction::DockActivate => {
                    if !self.window_visible {
                        self.show_window(ctx);
                    }
                }
                TrayAction::Lock => {
                    if self.session.is_some() {
                        self.lock_vault(ctx, None);
                    }
                }
                TrayAction::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// Wayland does not let clients hide their own windows, so "close" exits
    /// instead of trapping the user with an invisible window there.
    fn can_hide_to_tray() -> bool {
        #[cfg(target_os = "linux")]
        {
            let x11_backend = std::env::var("WINIT_UNIX_BACKEND")
                .map(|value| value == "x11")
                .unwrap_or(false);
            x11_backend || std::env::var_os("WAYLAND_DISPLAY").is_none()
        }
        #[cfg(not(target_os = "linux"))]
        {
            true
        }
    }

    pub fn show_window(&mut self, ctx: &Context) {
        self.window_visible = true;
        #[cfg(target_os = "windows")]
        if let Some(hwnd) = self.hwnd {
            // Toggle visibility with the Win32 API directly: winit's
            // `ViewportCommand::Visible` re-applies window styles and turns an
            // undecorated window into a natively decorated one.
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
            };
            unsafe {
                let hwnd = hwnd as _;
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                SetForegroundWindow(hwnd);
            }
            ctx.request_repaint();
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn hide_to_tray(&mut self, ctx: &Context) {
        if self.tray.is_some() && Self::can_hide_to_tray() {
            self.window_visible = false;
            #[cfg(target_os = "windows")]
            if let Some(hwnd) = self.hwnd {
                use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                unsafe {
                    ShowWindow(hwnd as _, SW_HIDE);
                }
                ctx.request_repaint();
                return;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint();
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub fn lock_vault(&mut self, ctx: &Context, reason: Option<&str>) {
        self.clear_clipboard_if_ours();
        if let Some(mut modal) = self.modal.take() {
            modal.wipe();
        }
        self.toast = None;
        self.session = None;
        self.selected = None;
        self.detail = DetailState::default();
        self.search.clear();
        self.auth.clear();
        self.auth.error = None;
        self.auth.creating = !self.vault_path.is_file();
        self.last_activity = Instant::now();
        if let Some(reason) = reason {
            self.toast_info(reason);
        }
        ctx.request_repaint();
    }

    fn after_unlocked(&mut self, session: VaultSession, ctx: &Context, created: bool) {
        self.session = Some(session);
        if self.prefs.register_file_icon {
            crate::file_assoc::decorate_vault(&self.vault_path);
        }
        self.filter = Filter::All;
        self.search.clear();
        self.detail = DetailState::default();
        let first = self.session.as_ref().and_then(|session| {
            let mut items: Vec<&Item> = session.vault().items.iter().collect();
            items.sort_by(|a, b| {
                b.favorite
                    .cmp(&a.favorite)
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
            items.first().map(|item| item.id)
        });
        self.selected = first;
        self.last_activity = Instant::now();
        self.auth.clear();
        self.auth.error = None;
        self.auth.creating = false;
        self.modal = None;
        self.prefs.last_vault_path = Some(self.vault_path.clone());
        let _ = self.prefs.save();
        self.toast_success(if created {
            crate::i18n::tr("保险库已创建，开始添加你的第一个项目吧")
        } else {
            crate::i18n::tr("保险库已解锁")
        });
        ctx.request_repaint();
    }

    fn attempt_auth(&mut self, ctx: &Context) {
        if self.session.is_some() {
            return;
        }
        if self.auth.creating {
            if let Err(err) = validate_master_password(&self.auth.master) {
                self.auth.error = Some(crate::i18n::tr_owned(err.to_string()));
                return;
            }
            if self.auth.master != self.auth.confirm {
                self.auth.error = Some(crate::i18n::tr("两次输入的主密码不一致").into());
                return;
            }
            match VaultSession::create(&self.vault_path, &self.auth.master) {
                Ok(session) => self.after_unlocked(session, ctx, true),
                Err(err) => self.auth.error = Some(crate::i18n::tr_owned(err.to_string())),
            }
        } else {
            if self.auth.master.is_empty() {
                self.auth.error = Some(crate::i18n::tr("请输入主密码").into());
                return;
            }
            match VaultSession::open(&self.vault_path, &self.auth.master) {
                Ok(session) => self.after_unlocked(session, ctx, false),
                Err(err) => self.auth.error = Some(crate::i18n::tr_owned(err.to_string())),
            }
        }
    }

    fn import_vault_dialog(&mut self) {
        let Some(source) = rfd::FileDialog::new()
            .set_title(crate::i18n::tr("导入 Keyseal 保险库"))
            .add_filter(crate::i18n::tr("Keyseal 保险库"), &["keyseal"])
            .pick_file()
        else {
            return;
        };
        if let Err(err) = validate_vault_file(&source) {
            self.toast_error(crate::i18n::tf(
                "无法导入：{}",
                &[crate::i18n::tr_owned(err.to_string())],
            ));
            return;
        }
        let destination = self.vault_path.clone();
        if paths_same(&source, &destination) {
            self.auth.clear();
            self.auth.error = None;
            self.auth.creating = false;
            self.toast_info(crate::i18n::tr(
                "该文件已经是当前保险库，请直接输入主密码解锁",
            ));
            return;
        }
        if destination.exists() {
            self.modal = Some(Modal::ConfirmImportVault {
                source,
                destination,
            });
        } else {
            self.import_vault_now(source, destination);
        }
    }

    fn import_vault_now(&mut self, source: PathBuf, destination: PathBuf) {
        match import_vault_file(&source, &destination) {
            Ok(()) => {
                self.finish_import(destination);
                self.toast_success(crate::i18n::tr("保险库已导入，请输入原主密码解锁"));
            }
            Err(err) => {
                let msg =
                    crate::i18n::tf("导入失败：{}", &[crate::i18n::tr_owned(err.to_string())]);
                self.toast_error(msg)
            }
        }
    }

    pub fn finish_import(&mut self, destination: PathBuf) {
        let default_path = storage::default_vault_path();
        self.vault_path = destination;
        if self.prefs.register_file_icon {
            crate::file_assoc::decorate_vault(&self.vault_path);
        }
        self.prefs.last_vault_path = if self.vault_path == default_path {
            None
        } else {
            Some(self.vault_path.clone())
        };
        let _ = self.prefs.save();
        self.session = None;
        self.selected = None;
        self.detail = DetailState::default();
        self.search.clear();
        self.auth.clear();
        self.auth.error = None;
        self.auth.creating = false;
        self.last_activity = Instant::now();
    }

    fn open_other_vault(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(crate::i18n::tr("打开 Keyseal 保险库"))
            .add_filter(crate::i18n::tr("Keyseal 保险库"), &["keyseal"])
            .pick_file()
        else {
            return;
        };
        self.vault_path = path;
        self.prefs.last_vault_path = Some(self.vault_path.clone());
        let _ = self.prefs.save();
        self.auth.clear();
        self.auth.error = None;
        self.auth.creating = !self.vault_path.is_file();
    }

    fn choose_create_location(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(crate::i18n::tr("选择保险库保存位置"))
            .set_file_name("vault.keyseal")
            .add_filter(crate::i18n::tr("Keyseal 保险库"), &["keyseal"])
            .save_file()
        else {
            return;
        };
        let path = with_vault_extension(path);
        self.vault_path = path;
        self.prefs.last_vault_path = Some(self.vault_path.clone());
        let _ = self.prefs.save();
        self.auth.clear();
        self.auth.error = None;
        self.auth.creating = !self.vault_path.is_file();
    }

    fn use_default_location(&mut self) {
        self.vault_path = storage::default_vault_path();
        self.prefs.last_vault_path = None;
        let _ = self.prefs.save();
        self.auth.clear();
        self.auth.error = None;
        self.auth.creating = !self.vault_path.is_file();
    }

    fn filtered_ids(&self) -> Vec<Uuid> {
        let Some(session) = self.session.as_ref() else {
            return Vec::new();
        };
        let mut items: Vec<&Item> = session
            .vault()
            .items
            .iter()
            .filter(|item| self.filter.matches(item) && item.matches_query(&self.search))
            .collect();
        items.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        items.into_iter().map(|item| item.id).collect()
    }

    fn lock_screen(&mut self, ui: &mut Ui, p: &Palette) {
        CentralPanel::default()
            .frame(Frame::new().fill(p.bg))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                paint_glow(
                    ui.painter(),
                    egui::pos2(
                        rect.left() + rect.width() * 0.2,
                        rect.top() + rect.height() * 0.16,
                    ),
                    420.0,
                    p.accent,
                    0.30,
                );
                paint_glow(
                    ui.painter(),
                    egui::pos2(
                        rect.right() - rect.width() * 0.12,
                        rect.bottom() - rect.height() * 0.06,
                    ),
                    460.0,
                    p.purple,
                    0.20,
                );
                paint_glow(
                    ui.painter(),
                    egui::pos2(rect.center().x, rect.top() + rect.height() * 0.42),
                    300.0,
                    p.warning,
                    if p.dark { 0.08 } else { 0.05 },
                );
                // Seal motif watermark behind the lock card.
                let seal_center = egui::pos2(rect.center().x, rect.top() + 150.0);
                ui.painter().circle_stroke(
                    seal_center,
                    164.0,
                    Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(
                            p.accent.r(),
                            p.accent.g(),
                            p.accent.b(),
                            34,
                        ),
                    ),
                );
                ui.painter().circle_stroke(
                    seal_center,
                    236.0,
                    Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(
                            p.accent.r(),
                            p.accent.g(),
                            p.accent.b(),
                            18,
                        ),
                    ),
                );

                let top = ((ui.available_height() - 620.0) * 0.32).clamp(14.0, 100.0);
                ui.add_space(top);
                let card_w = 448.0;
                let creating = self.auth.creating;

                ui.vertical_centered(|ui| {
                    let (badge, _) = ui.allocate_exact_size(Vec2::splat(74.0), Sense::hover());
                    paint_brand_mark(ui.painter(), badge);
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Keyseal")
                            .font(display_font(34.0))
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(crate::i18n::tr("你的密码、通行密钥与验证码，只属于这台设备"))
                            .size(13.0)
                            .color(p.text_secondary),
                    );
                    ui.add_space(22.0);

                    let mut submit = false;
                    Frame::new()
                        .fill(if p.dark {
                            Color32::from_rgba_unmultiplied(p.card.r(), p.card.g(), p.card.b(), 235)
                        } else {
                            p.card
                        })
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(20.0)
                        .inner_margin(Margin::same(26))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 16],
                            blur: 44,
                            spread: 0,
                            color: p.shadow,
                        })
                        .show(ui, |ui| {
                            ui.set_width(card_w - 52.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 9.0;
                                ui.label(
                                    RichText::new(if creating {
                                        crate::i18n::tr("创建主密码")
                                    } else {
                                        crate::i18n::tr("欢迎回来")
                                    })
                                    .font(display_font(20.0))
                                    .color(p.text),
                                );
                                ui.label(
                                    RichText::new(if creating {
                                        crate::i18n::tr("主密码用于加密整个保险库，只保存在你的记忆中，无法找回。")
                                    } else {
                                        crate::i18n::tr("输入主密码以解锁本地加密保险库。")
                                    })
                                    .size(12.5)
                                    .color(p.text_secondary),
                                );
                                ui.add_space(2.0);

                                let hint = if creating {
                                    crate::i18n::tr("主密码（至少 8 个字符）")
                                } else {
                                    crate::i18n::tr("主密码")
                                };
                                let mut enter = false;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let w = (ui.available_width() - 36.0).max(120.0);
                                    let response = text_field_width(
                                        ui,
                                        &mut self.auth.master,
                                        hint,
                                        !self.auth.show,
                                        p,
                                        w,
                                    );
                                    if response.changed() {
                                        self.auth.error = None;
                                    }
                                    if response.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                    {
                                        enter = true;
                                    }
                                    if icon_button(
                                        ui,
                                        if self.auth.show {
                                            Icon::EyeOff
                                        } else {
                                            Icon::Eye
                                        },
                                        if self.auth.show {
                                            crate::i18n::tr("隐藏密码")
                                        } else {
                                            crate::i18n::tr("显示密码")
                                        },
                                        p,
                                    )
                                    .clicked()
                                    {
                                        self.auth.show = !self.auth.show;
                                    }
                                });
                                if creating {
                                    let response = text_field_width(
                                        ui,
                                        &mut self.auth.confirm,
                                        crate::i18n::tr("再次输入主密码"),
                                        !self.auth.show,
                                        p,
                                        ui.available_width(),
                                    );
                                    if response.changed() {
                                        self.auth.error = None;
                                    }
                                    if response.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                    {
                                        enter = true;
                                    }
                                    strength_meter(ui, &self.auth.master, p);
                                }
                                if let Some(error) = &self.auth.error {
                                    error_banner(ui, error, p);
                                }
                                if enter || ui.input(|i| i.key_pressed(Key::Enter)) {
                                    submit = true;
                                }
                                ui.add_space(2.0);
                                if button_full(
                                    ui,
                                    if creating {
                                        crate::i18n::tr("创建保险库")
                                    } else {
                                        crate::i18n::tr("解锁")
                                    },
                                    p,
                                    ButtonKind::Primary,
                                    40.0,
                                )
                                .clicked()
                                {
                                    submit = true;
                                }

                                ui.add_space(2.0);
                                divider(ui, p);
                                ui.label(
                                    RichText::new(crate::i18n::tr("保险库文件"))
                                        .size(10.5)
                                        .color(p.text_tertiary),
                                );
                                let path_text =
                                    shorten_middle(&self.vault_path.display().to_string(), 52);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(path_text).size(10.5).color(p.text_tertiary),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(self.vault_path.display().to_string());
                                ui.horizontal(|ui| {
                                    if creating {
                                        if link_button(ui, crate::i18n::tr("更改保存位置…"), p).clicked() {
                                            self.choose_create_location();
                                        }
                                    } else if link_button(ui, crate::i18n::tr("打开其他保险库…"), p).clicked()
                                    {
                                        self.open_other_vault();
                                    }
                                    if link_button(ui, crate::i18n::tr("导入保险库…"), p).clicked() {
                                        self.import_vault_dialog();
                                    }
                                    if self.prefs.last_vault_path.is_some()
                                        && link_button(ui, crate::i18n::tr("使用默认位置"), p).clicked()
                                    {
                                        self.use_default_location();
                                    }
                                });
                            });
                        });

                    if submit {
                        self.attempt_auth(ui.ctx());
                    }

                    ui.add_space(18.0);
                    let footer = crate::i18n::tr(
                        "Argon2id + XChaCha20-Poly1305 · 仅本地存储 · 不联网",
                    );
                    let footer_w = ui
                        .painter()
                        .layout_no_wrap(
                            footer.to_owned(),
                            FontId::proportional(11.5),
                            p.text_tertiary,
                        )
                        .size()
                        .x;
                    ui.horizontal(|ui| {
                        let total = 14.0 + 7.0 + footer_w;
                        ui.add_space((ui.available_width() - total).max(0.0) * 0.5);
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
                        paint_icon(
                            ui.painter(),
                            icon_rect.center(),
                            14.0,
                            Icon::Lock,
                            p.text_tertiary,
                            false,
                        );
                        ui.spacing_mut().item_spacing.x = 7.0;
                        ui.label(
                            RichText::new(footer)
                                .size(11.5)
                                .color(p.text_tertiary),
                        );
                    });
                });
            });
    }

    fn unlocked_ui(&mut self, ui: &mut Ui, p: &Palette) {
        let visible = self.filtered_ids();
        if self
            .selected
            .is_some_and(|selected| !visible.iter().any(|id| *id == selected))
        {
            self.selected = None;
            self.detail = DetailState::default();
        }

        Panel::left("keyseal-sidebar")
            .resizable(false)
            .exact_size(236.0)
            .frame(
                Frame::new()
                    .fill(p.sidebar)
                    .inner_margin(Margin::symmetric(14, 16)),
            )
            .show(ui, |ui| self.sidebar_ui(ui, p));

        if self.session.is_none() {
            return;
        }

        Panel::left("keyseal-list")
            .resizable(false)
            .exact_size(348.0)
            .frame(
                Frame::new()
                    .fill(p.list_bg)
                    .inner_margin(Margin::symmetric(14, 16)),
            )
            .show(ui, |ui| self.list_ui(ui, p));

        CentralPanel::default()
            .frame(Frame::new().fill(p.bg))
            .show(ui, |ui| self.detail_ui(ui, p));
    }

    fn sidebar_ui(&mut self, ui: &mut Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            paint_brand_mark(ui.painter(), mark);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    RichText::new("Keyseal")
                        .font(display_font(16.5))
                        .color(p.text),
                );
                ui.label(
                    RichText::new(crate::i18n::tr("本地加密保险库"))
                        .size(10.5)
                        .color(p.text_tertiary),
                );
            });
        });
        ui.add_space(14.0);
        if button_full(
            ui,
            crate::i18n::tr("新建项目"),
            p,
            ButtonKind::Primary,
            38.0,
        )
        .clicked()
        {
            self.modal = Some(Modal::AddMenu);
        }
        ui.add_space(16.0);

        let (total, favorites, logins, passkeys, totp, notes) = match self.session.as_ref() {
            Some(session) => {
                let vault = session.vault();
                (
                    vault.items.len(),
                    vault.favorite_count(),
                    vault.login_count(),
                    vault.passkey_count(),
                    vault.totp_count(),
                    vault.note_count(),
                )
            }
            None => (0, 0, 0, 0, 0, 0),
        };
        let rows = [
            (
                Filter::All,
                crate::i18n::tr("全部"),
                Icon::Shield,
                Some(total),
            ),
            (
                Filter::Favorites,
                crate::i18n::tr("收藏"),
                Icon::Star,
                Some(favorites),
            ),
            (
                Filter::Logins,
                crate::i18n::tr("密码"),
                Icon::Globe,
                Some(logins),
            ),
            (
                Filter::Passkeys,
                crate::i18n::tr("通行密钥"),
                Icon::Passkey,
                Some(passkeys),
            ),
            (
                Filter::Totp,
                crate::i18n::tr("验证码"),
                Icon::Clock,
                Some(totp),
            ),
            (
                Filter::Notes,
                crate::i18n::tr("安全笔记"),
                Icon::Note,
                Some(notes),
            ),
        ];
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            section_label(ui, crate::i18n::tr("资料库"), p);
            ui.add_space(2.0);
            for (filter, label, icon, count) in rows {
                if sidebar_row(ui, label, icon, count, self.filter == filter, p).clicked() {
                    self.filter = filter;
                    self.search.clear();
                    self.selected = self.filtered_ids().first().copied();
                    self.detail = DetailState::default();
                }
            }
        });

        ui.add_space(12.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            section_label(ui, crate::i18n::tr("工具"), p);
            ui.add_space(2.0);
            if sidebar_row(ui, crate::i18n::tr("密码生成器"), Icon::Key, None, false, p).clicked()
            {
                self.modal = Some(Modal::PasswordGenerator(PasswordGeneratorForm::new()));
            }
        });

        let auto_lock = self
            .session
            .as_ref()
            .map(|session| session.vault().settings.auto_lock_minutes)
            .unwrap_or(0);
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if button_full(ui, crate::i18n::tr("设置"), p, ButtonKind::Ghost, 32.0).clicked() {
                self.modal = Some(Modal::Settings(SettingsForm::from_app(self)));
            }
            if button_full(
                ui,
                crate::i18n::tr("立即锁定"),
                p,
                ButtonKind::Secondary,
                34.0,
            )
            .clicked()
            {
                self.lock_vault(ui.ctx(), None);
            }
            Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(13.0)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.5, p.success);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(crate::i18n::tr("已解锁"))
                                    .size(12.5)
                                    .color(p.text),
                            );
                            ui.label(
                                RichText::new(if auto_lock == 0 {
                                    crate::i18n::tr("不会自动锁定").to_string()
                                } else if auto_lock == 60 {
                                    crate::i18n::tr("闲置 1 小时后锁定").to_string()
                                } else {
                                    crate::i18n::tf("闲置 {} 分钟后锁定", &[auto_lock.to_string()])
                                })
                                .size(10.5)
                                .color(p.text_tertiary),
                            );
                        });
                    });
                });
        });
    }

    fn list_ui(&mut self, ui: &mut Ui, p: &Palette) {
        let ids = self.filtered_ids();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.filter.title())
                    .font(display_font(22.0))
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::new()
                    .fill(p.card_alt)
                    .corner_radius(9.0)
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(crate::i18n::tf("{} 项", &[ids.len().to_string()]))
                                .size(11.0)
                                .color(p.text_secondary),
                        );
                    });
            });
        });
        ui.add_space(8.0);
        search_field(ui, &mut self.search, p);
        if !self.search.is_empty() {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if link_button(ui, crate::i18n::tr("清除搜索"), p).clicked() {
                        self.search.clear();
                    }
                });
            });
        }
        ui.add_space(6.0);

        let now = now_unix().max(0) as u64;
        let selected = self.selected;
        let search_active = !self.search.is_empty();
        let filter = self.filter;
        let mut clicked: Option<Uuid> = None;
        let Some(session) = self.session.as_ref() else {
            return;
        };
        ScrollArea::vertical()
            .id_salt("keyseal-item-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if ids.is_empty() {
                    ui.add_space(54.0);
                    ui.vertical_centered(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                        paint_badge(ui.painter(), rect, Icon::Search, p.text_tertiary);
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(if search_active {
                                crate::i18n::tr("没有找到匹配的项目")
                            } else {
                                filter.empty_title()
                            })
                            .font(display_font(15.0))
                            .color(p.text),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(if search_active {
                                crate::i18n::tr("试试其他关键词，或清除搜索")
                            } else {
                                crate::i18n::tr("点击左上角“新建项目”开始")
                            })
                            .size(12.0)
                            .color(p.text_secondary),
                        );
                    });
                    return;
                }
                for id in &ids {
                    if let Some(item) = session.vault().get(*id) {
                        let response = list_row(ui, item, selected == Some(*id), p, now);
                        if response.clicked() {
                            clicked = Some(*id);
                        }
                    }
                }
            });

        if let Some(id) = clicked {
            if self.selected != Some(id) {
                self.selected = Some(id);
                self.detail = DetailState::default();
            }
        }
    }

    fn detail_ui(&mut self, ui: &mut Ui, p: &Palette) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let item = self
            .selected
            .and_then(|id| session.vault().get(id).cloned());
        let vault_empty = session.vault().items.is_empty();

        let area = ui.max_rect();
        paint_glow(
            ui.painter(),
            egui::pos2(area.right() - 70.0, area.top() + 40.0),
            420.0,
            p.accent,
            if p.dark { 0.16 } else { 0.07 },
        );
        paint_glow(
            ui.painter(),
            egui::pos2(area.left() + 20.0, area.bottom() - 20.0),
            380.0,
            p.purple,
            if p.dark { 0.12 } else { 0.05 },
        );

        match item {
            Some(item) => {
                let now = now_unix().max(0) as u64;
                let actions = render_detail(ui, &item, p, &mut self.detail, now);
                self.apply_actions(ui.ctx(), actions);
            }
            None => {
                ui.vertical_centered(|ui| {
                    ui.add_space(((ui.available_height() - 300.0) * 0.30).clamp(24.0, 140.0));
                    if vault_empty {
                        let (mark, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                        paint_brand_mark(ui.painter(), mark);
                    } else {
                        let (badge, _) = ui.allocate_exact_size(Vec2::splat(62.0), Sense::hover());
                        paint_badge(ui.painter(), badge, Icon::Shield, p.text_tertiary);
                    }
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(if vault_empty {
                            crate::i18n::tr("开始使用 Keyseal")
                        } else {
                            crate::i18n::tr("选择一个项目")
                        })
                        .font(display_font(23.0))
                        .color(p.text),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(if vault_empty {
                            crate::i18n::tr("你的密码、通行密钥和验证码会加密保存在这台设备上。")
                        } else {
                            crate::i18n::tr("从左侧列表选择项目以查看、复制或编辑详情。")
                        })
                        .size(13.0)
                        .color(p.text_secondary),
                    );
                    if vault_empty {
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            ui.add_space((ui.available_width() - 430.0).max(0.0) * 0.5);
                            if button_with(
                                ui,
                                crate::i18n::tr("新建密码"),
                                p,
                                ButtonKind::Primary,
                                Some(130.0),
                                36.0,
                            )
                            .clicked()
                            {
                                self.modal = Some(Modal::LoginEditor(LoginForm::new()));
                            }
                            if button_with(
                                ui,
                                crate::i18n::tr("扫描验证码"),
                                p,
                                ButtonKind::Secondary,
                                Some(130.0),
                                36.0,
                            )
                            .clicked()
                            {
                                self.modal = Some(Modal::TotpEditor(TotpForm::for_new_login()));
                            }
                            if button_with(
                                ui,
                                crate::i18n::tr("新建通行密钥"),
                                p,
                                ButtonKind::Secondary,
                                Some(150.0),
                                36.0,
                            )
                            .clicked()
                            {
                                self.modal = Some(Modal::PasskeyEditor(PasskeyForm::new()));
                            }
                        });
                    }
                });
            }
        }
    }

    fn apply_actions(&mut self, ctx: &Context, actions: Vec<DetailAction>) {
        for action in actions {
            match action {
                DetailAction::Copy { text, label } => self.copy_to_clipboard(ctx, &text, label),
                DetailAction::ToggleFavorite(id) => {
                    if let Some(session) = self.session.as_mut() {
                        if let Some(item) = session.vault_mut().get_mut(id) {
                            item.favorite = !item.favorite;
                            item.touch();
                        }
                    }
                    self.save_session();
                }
                DetailAction::Edit(id) => {
                    let Some(item) = self
                        .session
                        .as_ref()
                        .and_then(|session| session.vault().get(id))
                        .cloned()
                    else {
                        continue;
                    };
                    self.modal = match item.kind() {
                        ItemKind::Login => LoginForm::from_item(&item).map(Modal::LoginEditor),
                        ItemKind::Passkey => {
                            PasskeyForm::from_item(&item).map(Modal::PasskeyEditor)
                        }
                        ItemKind::SecureNote => NoteForm::from_item(&item).map(Modal::NoteEditor),
                    };
                }
                DetailAction::Delete(id) => {
                    if let Some(item) = self
                        .session
                        .as_ref()
                        .and_then(|session| session.vault().get(id))
                        .cloned()
                    {
                        let kind = item.kind();
                        self.modal = Some(Modal::ConfirmDelete {
                            id,
                            title: item.title,
                            kind,
                        });
                    }
                }
                DetailAction::EditTotp(id) => {
                    if let Some(item) = self
                        .session
                        .as_ref()
                        .and_then(|session| session.vault().get(id))
                        .cloned()
                    {
                        self.modal = Some(Modal::TotpEditor(TotpForm::for_item(&item)));
                    }
                }
                DetailAction::ShowTotpQr(id) => {
                    let Some(totp) = self
                        .session
                        .as_ref()
                        .and_then(|session| session.vault().get(id))
                        .and_then(|item| item.totp())
                        .cloned()
                    else {
                        continue;
                    };
                    match totp
                        .to_otpauth_uri()
                        .and_then(|uri| encode_qr(&uri).map(|matrix| (uri, matrix)))
                    {
                        Ok((uri, matrix)) => {
                            self.modal = Some(Modal::TotpQr {
                                title: crate::i18n::tr("验证码二维码").into(),
                                uri,
                                matrix,
                            });
                        }
                        Err(err) => self.toast_error(crate::i18n::tf(
                            "生成二维码失败：{}",
                            &[crate::i18n::tr_owned(err.to_string())],
                        )),
                    }
                }
                DetailAction::GenerateRecovery(id) => {
                    if let Some(session) = self.session.as_mut() {
                        if let Some(totp) = session
                            .vault_mut()
                            .get_mut(id)
                            .and_then(|item| item.login_mut())
                            .and_then(|login| login.totp.as_mut())
                        {
                            totp.recovery_codes = generate_recovery_codes(10);
                        }
                    }
                    if self.save_session() {
                        self.detail.reveal_recovery = true;
                        self.toast_success(crate::i18n::tr("已生成 10 个备用恢复码"));
                    }
                }
                DetailAction::ExportPasskey(id) => {
                    if let Some(item) = self
                        .session
                        .as_ref()
                        .and_then(|session| session.vault().get(id))
                        .cloned()
                    {
                        if let Some(passkey) = item.passkey() {
                            let title = item.title.clone();
                            let rp_id = passkey.rp_id.clone();
                            self.modal = Some(Modal::ConfirmExportPasskey { id, title, rp_id });
                        }
                    }
                }
            }
        }
    }

    fn show_modal(&mut self, ctx: &Context, p: &Palette) {
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let was_settings = matches!(modal, Modal::Settings(_));
        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            if was_settings {
                theme::apply_theme(ctx, self.prefs.theme);
                crate::i18n::set_language(self.prefs.language);
            }
            modal.wipe();
            return;
        }
        let mut outcome = ModalOutcome::Keep;
        let response = egui::Modal::new(modal.id())
            .frame(modal_frame(p))
            .backdrop_color(p.overlay)
            .show(ctx, |ui| {
                outcome = match &mut modal {
                    Modal::AddMenu => add_menu_ui(ui, self, p),
                    Modal::LoginEditor(form) => login_editor_ui(ui, form, self, p),
                    Modal::PasskeyEditor(form) => passkey_editor_ui(ui, form, self, p),
                    Modal::NoteEditor(form) => note_editor_ui(ui, form, self, p),
                    Modal::TotpEditor(form) => totp_editor_ui(ui, ctx, form, self, p),
                    Modal::TotpQr { title, uri, matrix } => {
                        totp_qr_ui(ui, title, uri, matrix, self, p)
                    }
                    Modal::PasswordGenerator(form) => password_generator_ui(ui, form, self, p),
                    Modal::Settings(form) => settings_ui(ui, ctx, form, self, p),
                    Modal::ConfirmDelete { id, title, kind } => {
                        confirm_delete_ui(ui, *id, title, *kind, self, p)
                    }
                    Modal::ConfirmExportPasskey { id, title, rp_id } => {
                        confirm_export_ui(ui, *id, title, rp_id, self, p)
                    }
                    Modal::ConfirmImportVault {
                        source,
                        destination,
                    } => confirm_import_vault_ui(ui, source, destination, self, p),
                };
            });
        if matches!(outcome, ModalOutcome::Keep) && response.backdrop_response.clicked() {
            outcome = ModalOutcome::Close;
        }
        match outcome {
            ModalOutcome::Keep => {
                if self.modal.is_none() {
                    self.modal = Some(modal);
                }
            }
            ModalOutcome::Close => {
                if was_settings {
                    theme::apply_theme(ctx, self.prefs.theme);
                    crate::i18n::set_language(self.prefs.language);
                }
                modal.wipe();
            }
            ModalOutcome::Replaced => {
                modal.wipe();
            }
        }
    }

    fn titlebar_ui(&mut self, ui: &mut Ui, p: &Palette) {
        let ctx = ui.ctx().clone();
        let bar = ui.max_rect();
        let painter = ui.painter().clone();
        painter.rect_filled(bar, 0.0, p.sidebar);
        painter.line_segment(
            [bar.left_bottom(), bar.right_bottom()],
            Stroke::new(1.0, p.separator),
        );

        let is_macos = cfg!(target_os = "macos");
        // On macOS the native NSWindow keeps its rounded corners and traffic
        // lights in the top-left corner; the title is centered and the rest of
        // the bar drags the window. Windows/Linux draw controls on the right.
        let btn_w = 46.0;
        let controls_w = if is_macos { 0.0 } else { btn_w * 3.0 };
        let drag_left = if is_macos { 78.0 } else { 0.0 };
        let drag_rect = egui::Rect::from_min_max(
            egui::pos2(bar.left() + drag_left, bar.top()),
            egui::pos2((bar.right() - controls_w).max(bar.left()), bar.bottom()),
        );
        let drag = ui.interact(
            drag_rect,
            ui.scope_id().with("titlebar-drag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }

        if is_macos {
            painter.text(
                egui::pos2(bar.center().x, bar.center().y),
                Align2::CENTER_CENTER,
                "Keyseal",
                display_font(13.5),
                p.text_secondary,
            );
            return;
        }

        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(bar.left() + 22.0, bar.center().y),
            Vec2::splat(20.0),
        );
        paint_brand_mark(&painter, icon_rect);
        painter.text(
            egui::pos2(icon_rect.right() + 9.0, bar.center().y),
            Align2::LEFT_CENTER,
            "Keyseal",
            display_font(13.0),
            p.text_secondary,
        );

        let close_rect = egui::Rect::from_min_max(
            egui::pos2(bar.right() - btn_w, bar.top()),
            egui::pos2(bar.right(), bar.bottom()),
        );
        let maximize_rect = close_rect.translate(Vec2::new(-btn_w, 0.0));
        let minimize_rect = maximize_rect.translate(Vec2::new(-btn_w, 0.0));

        let minimize = ui
            .interact(
                minimize_rect,
                ui.scope_id().with("titlebar-min"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if minimize.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if minimize.hovered() {
            painter.rect_filled(minimize_rect, 0.0, p.hover);
        }
        let ic = minimize_rect.center();
        painter.line_segment(
            [
                egui::pos2(ic.x - 5.0, ic.y + 1.0),
                egui::pos2(ic.x + 5.0, ic.y + 1.0),
            ],
            Stroke::new(1.2, p.text_secondary),
        );

        let maximize = ui
            .interact(
                maximize_rect,
                ui.scope_id().with("titlebar-max"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if maximize.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        if maximize.hovered() {
            painter.rect_filled(maximize_rect, 0.0, p.hover);
        }
        let mc = maximize_rect.center();
        if maximized {
            let back =
                egui::Rect::from_min_size(egui::pos2(mc.x - 2.5, mc.y - 5.0), Vec2::new(7.0, 7.0));
            let front =
                egui::Rect::from_min_size(egui::pos2(mc.x - 5.0, mc.y - 2.5), Vec2::new(7.0, 7.0));
            painter.rect_filled(front, 0.0, p.sidebar);
            for rect in [back, front] {
                painter.rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(1.1, p.text_secondary),
                    egui::StrokeKind::Inside,
                );
            }
        } else {
            painter.rect_stroke(
                egui::Rect::from_center_size(mc, Vec2::splat(10.0)),
                0.0,
                Stroke::new(1.1, p.text_secondary),
                egui::StrokeKind::Inside,
            );
        }

        let close = ui
            .interact(
                close_rect,
                ui.scope_id().with("titlebar-close"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if close.clicked() {
            self.hide_to_tray(&ctx);
        }
        if close.hovered() {
            painter.rect_filled(close_rect, 0.0, Color32::from_rgb(229, 72, 77));
        }
        let cc = close_rect.center();
        let close_color = if close.hovered() {
            Color32::WHITE
        } else {
            p.text_secondary
        };
        let d = 5.0;
        painter.line_segment(
            [
                egui::pos2(cc.x - d, cc.y - d),
                egui::pos2(cc.x + d, cc.y + d),
            ],
            Stroke::new(1.2, close_color),
        );
        painter.line_segment(
            [
                egui::pos2(cc.x + d, cc.y - d),
                egui::pos2(cc.x - d, cc.y + d),
            ],
            Stroke::new(1.2, close_color),
        );
    }

    fn show_toast(&mut self, ctx: &Context, p: &Palette) {
        let Some(toast) = self.toast.clone() else {
            return;
        };
        let (icon, icon_color) = match toast.kind {
            ToastKind::Success => (Icon::Check, p.success),
            ToastKind::Info => (Icon::Lock, p.accent),
            ToastKind::Error => (Icon::Warning, p.danger),
        };
        egui::Area::new(egui::Id::unique("keyseal-toast"))
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -26.0))
            .order(Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(if p.dark { p.card_alt } else { p.text })
                    .stroke(Stroke::new(
                        1.0,
                        if p.dark {
                            p.border
                        } else {
                            Color32::TRANSPARENT
                        },
                    ))
                    .corner_radius(12.0)
                    .inner_margin(Margin::symmetric(16, 10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: p.shadow,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            paint_icon(ui.painter(), rect.center(), 15.0, icon, icon_color, false);
                            ui.label(RichText::new(&toast.message).size(13.0).color(if p.dark {
                                p.text
                            } else {
                                p.bg
                            }));
                        });
                    });
            });
    }
}

impl eframe::App for KeysealApp {
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        #[cfg(target_os = "windows")]
        if self.hwnd.is_none() {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = frame.window_handle() {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    self.hwnd = Some(win32.hwnd.get());
                }
            }
        }
        self.handle_tray_actions(ctx);
        if ctx.input(|input| input.viewport().close_requested())
            && !self.quitting
            && self.tray.is_some()
            && Self::can_hide_to_tray()
        {
            // Closing the window keeps Keyseal alive in the system tray; only
            // "Quit Keyseal" (tray menu / Dock / Cmd+Q) really exits.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_to_tray(ctx);
        }
        self.tick(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = theme::current_palette(&ctx);
        Panel::top("keyseal-titlebar")
            .resizable(false)
            .exact_size(38.0)
            .frame(Frame::new().fill(p.sidebar))
            .show(ui, |ui| self.titlebar_ui(ui, &p));
        if self.session.is_none() {
            self.lock_screen(ui, &p);
        } else {
            self.unlocked_ui(ui, &p);
        }
        self.show_modal(&ctx, &p);
        self.show_toast(&ctx, &p);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        theme::Palette::new(visuals.dark_mode)
            .bg
            .to_normalized_gamma_f32()
    }

    fn on_exit(&mut self) {
        // Drop the tray icon before the process exits so it does not linger
        // as a ghost icon in the Windows notification area.
        self.tray = None;
        self.clear_clipboard_if_ours();
        self.session = None;
        self.auth.clear();
    }
}

fn with_vault_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension("keyseal")
    }
}

fn paths_same(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    matches!(
        (std::fs::canonicalize(a), std::fs::canonicalize(b)),
        (Ok(a), Ok(b)) if a == b
    )
}

fn item_accent(item: &Item, p: &Palette) -> Color32 {
    match item.kind() {
        ItemKind::Login => p.accent,
        ItemKind::Passkey => p.success,
        ItemKind::SecureNote => p.warning,
    }
}

fn item_icon(item: &Item) -> Icon {
    match item.kind() {
        ItemKind::Login => Icon::Globe,
        ItemKind::Passkey => Icon::Passkey,
        ItemKind::SecureNote => Icon::Note,
    }
}

fn item_subtitle(item: &Item) -> String {
    match &item.data {
        keyseal_core::ItemData::Login(login) => {
            if !login.username.is_empty() {
                login.username.clone()
            } else if !login.url.is_empty() {
                login.url.clone()
            } else if let Some(totp) = &login.totp {
                totp.suggested_title()
            } else {
                crate::i18n::tr("密码").into()
            }
        }
        keyseal_core::ItemData::Passkey(passkey) => {
            if passkey.user_name.is_empty() {
                passkey.rp_id.clone()
            } else {
                format!("{} · {}", passkey.rp_id, passkey.user_name)
            }
        }
        keyseal_core::ItemData::SecureNote(_) => crate::i18n::tr("安全笔记").into(),
    }
}

fn list_row(ui: &mut Ui, item: &Item, selected: bool, p: &Palette, now: u64) -> egui::Response {
    let (rect, response) = list_row_shell(ui, 70.0, selected, p);
    let painter = ui.painter();
    let badge_rect = egui::Rect::from_min_size(rect.min + Vec2::new(10.0, 15.0), Vec2::splat(40.0));
    paint_badge(painter, badge_rect, item_icon(item), item_accent(item, p));
    if item.has_totp() {
        painter.circle_filled(badge_rect.max - Vec2::new(2.0, 2.0), 9.0, p.list_bg);
        painter.circle_filled(badge_rect.max - Vec2::new(2.0, 2.0), 7.0, p.purple);
        paint_icon(
            painter,
            badge_rect.max - Vec2::new(2.0, 2.0),
            9.0,
            Icon::Clock,
            Color32::WHITE,
            false,
        );
    }

    let totp = item.totp().and_then(|totp| totp.code_at(now).ok());
    let star_w = if item.favorite { 22.0 } else { 0.0 };
    let code_w = if totp.is_some() { 86.0 } else { 0.0 };
    let text_x = rect.left() + 62.0;
    let max_text_w = (rect.right() - 16.0 - code_w - star_w - text_x).max(40.0);
    paint_text(
        painter,
        egui::pos2(text_x, rect.top() + 13.0),
        max_text_w,
        &item.title,
        FontId::proportional(14.5),
        p.text,
    );
    let subtitle = item_subtitle(item);
    paint_text(
        painter,
        egui::pos2(text_x, rect.top() + 35.0),
        max_text_w,
        &subtitle,
        FontId::proportional(12.0),
        p.text_secondary,
    );

    if item.favorite {
        paint_icon(
            painter,
            egui::pos2(rect.right() - 22.0, rect.top() + 14.0),
            12.0,
            Icon::Star,
            p.warning,
            true,
        );
    }

    if let Some(code) = totp {
        let code_top = if item.favorite { 25.0 } else { 20.0 };
        paint_text_right(
            painter,
            egui::pos2(rect.right() - 16.0, rect.top() + code_top),
            82.0,
            &code.pretty(),
            FontId::monospace(16.0),
            p.purple,
        );
        paint_text_right(
            painter,
            egui::pos2(rect.right() - 16.0, rect.top() + code_top + 22.0),
            82.0,
            &crate::i18n::tf("{} 秒", &[code.remaining.to_string()]),
            FontId::proportional(11.0),
            p.text_tertiary,
        );
    }
    response
}

enum DetailAction {
    Copy { text: String, label: &'static str },
    ToggleFavorite(Uuid),
    Edit(Uuid),
    Delete(Uuid),
    EditTotp(Uuid),
    ShowTotpQr(Uuid),
    GenerateRecovery(Uuid),
    ExportPasskey(Uuid),
}

fn render_detail(
    ui: &mut Ui,
    item: &Item,
    p: &Palette,
    state: &mut DetailState,
    now: u64,
) -> Vec<DetailAction> {
    let mut actions = Vec::new();
    ScrollArea::vertical()
        .id_salt(("keyseal-detail-scroll", item.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(32, 24))
                .show(ui, |ui| {
                    detail_content(ui, item, p, state, now, &mut actions);
                });
        });
    actions
}

fn detail_content(
    ui: &mut Ui,
    item: &Item,
    p: &Palette,
    state: &mut DetailState,
    now: u64,
    actions: &mut Vec<DetailAction>,
) {
    // Header
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(62.0), Sense::hover());
        paint_badge(ui.painter(), badge, item_icon(item), item_accent(item, p));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(
                RichText::new(if item.title.is_empty() {
                    crate::i18n::tr("未命名项目")
                } else {
                    &item.title
                })
                .font(display_font(26.0))
                .color(p.text),
            );
            let subtitle = item_subtitle(item);
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(13.0).color(p.text_secondary));
            }
            ui.horizontal(|ui| {
                detail_pill(ui, kind_label(item.kind()), p.card_alt, p.text_secondary);
                if item.has_totp() {
                    detail_pill(ui, "TOTP", p.purple_soft, p.purple);
                }
                if item.kind() == ItemKind::Passkey {
                    detail_pill(ui, "ES256", p.success_soft, p.success);
                }
                if item.favorite {
                    detail_pill(ui, crate::i18n::tr("已收藏"), p.accent_soft, p.accent);
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Trash, crate::i18n::tr("删除"), p).clicked() {
                actions.push(DetailAction::Delete(item.id));
            }
            if icon_button(ui, Icon::Edit, crate::i18n::tr("编辑"), p).clicked() {
                actions.push(DetailAction::Edit(item.id));
            }
            if icon_button_tinted(
                ui,
                Icon::Star,
                if item.favorite {
                    crate::i18n::tr("取消收藏")
                } else {
                    crate::i18n::tr("收藏")
                },
                if item.favorite {
                    p.warning
                } else {
                    p.text_secondary
                },
                item.favorite,
                p,
            )
            .clicked()
            {
                actions.push(DetailAction::ToggleFavorite(item.id));
            }
        });
    });
    ui.add_space(14.0);

    match &item.data {
        keyseal_core::ItemData::Login(login) => {
            ui.horizontal(|ui| {
                if !login.password.is_empty() {
                    if button(ui, crate::i18n::tr("复制密码"), p, ButtonKind::Primary).clicked()
                    {
                        actions.push(DetailAction::Copy {
                            text: login.password.clone(),
                            label: crate::i18n::tr("密码"),
                        });
                    }
                }
                if !login.username.is_empty()
                    && button(ui, crate::i18n::tr("复制用户名"), p, ButtonKind::Secondary).clicked()
                {
                    actions.push(DetailAction::Copy {
                        text: login.username.clone(),
                        label: crate::i18n::tr("用户名"),
                    });
                }
                if login.password.is_empty()
                    && button(ui, crate::i18n::tr("设置密码"), p, ButtonKind::Primary).clicked()
                {
                    actions.push(DetailAction::Edit(item.id));
                }
                if button(ui, crate::i18n::tr("编辑"), p, ButtonKind::Ghost).clicked() {
                    actions.push(DetailAction::Edit(item.id));
                }
            });
            ui.add_space(12.0);
            render_login_card(ui, login, p, state, actions);
            ui.add_space(12.0);
            if let Some(totp) = &login.totp {
                render_totp_card(ui, item.id, totp, p, state, now, actions);
            } else {
                render_add_totp_card(ui, item.id, p, actions);
            }
        }
        keyseal_core::ItemData::Passkey(passkey) => {
            ui.horizontal(|ui| {
                if button(ui, crate::i18n::tr("导出通行密钥"), p, ButtonKind::Primary).clicked()
                {
                    actions.push(DetailAction::ExportPasskey(item.id));
                }
                if button(ui, crate::i18n::tr("编辑"), p, ButtonKind::Secondary).clicked() {
                    actions.push(DetailAction::Edit(item.id));
                }
            });
            ui.add_space(12.0);
            render_passkey_card(ui, passkey, p, actions);
        }
        keyseal_core::ItemData::SecureNote(note) => {
            ui.horizontal(|ui| {
                if button(ui, crate::i18n::tr("复制内容"), p, ButtonKind::Primary).clicked() {
                    actions.push(DetailAction::Copy {
                        text: note.content.clone(),
                        label: crate::i18n::tr("笔记内容"),
                    });
                }
                if button(ui, crate::i18n::tr("编辑"), p, ButtonKind::Secondary).clicked() {
                    actions.push(DetailAction::Edit(item.id));
                }
            });
            ui.add_space(12.0);
            section_title(ui, crate::i18n::tr("笔记内容"), p);
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if note.content.is_empty() {
                    ui.label(
                        RichText::new(crate::i18n::tr(
                            "这条安全笔记还没有内容。点击“编辑”开始记录。",
                        ))
                        .size(13.0)
                        .color(p.text_tertiary),
                    );
                } else {
                    ui.add(
                        egui::Label::new(RichText::new(&note.content).size(14.0).color(p.text))
                            .wrap(),
                    );
                }
            });
        }
    }

    if item.kind() != ItemKind::SecureNote && !item.notes.is_empty() {
        ui.add_space(12.0);
        section_title(ui, crate::i18n::tr("备注"), p);
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(&item.notes).size(13.5).color(p.text)).wrap());
        });
    }

    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(crate::i18n::tf(
                "创建于 {}",
                &[format_time(item.created_at)],
            ))
            .size(11.0)
            .color(p.text_tertiary),
        );
        ui.label("·");
        ui.label(
            RichText::new(crate::i18n::tf(
                "最近更新 {}",
                &[format_time(item.updated_at)],
            ))
            .size(11.0)
            .color(p.text_tertiary),
        );
    });
    ui.add_space(10.0);
}

fn detail_pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(9.0)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).color(fg));
        });
}

fn section_title(ui: &mut Ui, text: &str, p: &Palette) {
    ui.label(RichText::new(text).size(11.5).color(p.text_tertiary));
    ui.add_space(2.0);
}

fn render_login_card(
    ui: &mut Ui,
    login: &keyseal_core::LoginData,
    p: &Palette,
    state: &mut DetailState,
    actions: &mut Vec<DetailAction>,
) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;
        section_title(ui, crate::i18n::tr("登录信息"), p);

        // Website
        ui.horizontal(|ui| {
            ui.add_sized(
                [78.0, 22.0],
                egui::Label::new(
                    RichText::new(crate::i18n::tr("网站"))
                        .size(12.5)
                        .color(p.text_secondary),
                ),
            );
            if login.url.is_empty() {
                ui.label(
                    RichText::new(crate::i18n::tr("未填写"))
                        .size(13.0)
                        .color(p.text_tertiary),
                );
            } else {
                let href = if login.url.starts_with("https://") || login.url.starts_with("http://")
                {
                    Some(login.url.clone())
                } else if login.url.contains("://") {
                    None
                } else {
                    Some(format!("https://{}", login.url))
                };
                let value_w = (ui.available_width() - 38.0).max(80.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(value_w, 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(value_w);
                        match href {
                            Some(href) => {
                                ui.hyperlink_to(
                                    RichText::new(shorten_middle(&login.url, 38))
                                        .size(13.0)
                                        .color(p.accent),
                                    href,
                                )
                                .on_hover_text(crate::i18n::tf(
                                    "{} · 点击在浏览器中打开",
                                    &[login.url.clone()],
                                ));
                            }
                            None => {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(shorten_middle(&login.url, 38))
                                            .size(13.0)
                                            .color(p.text),
                                    )
                                    .truncate()
                                    .sense(Sense::hover()),
                                )
                                .on_hover_text(&login.url);
                            }
                        }
                    },
                );
                if icon_button(ui, Icon::Copy, crate::i18n::tr("复制网站"), p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: login.url.clone(),
                        label: crate::i18n::tr("网站地址"),
                    });
                }
            }
        });

        // Username
        ui.horizontal(|ui| {
            ui.add_sized(
                [78.0, 22.0],
                egui::Label::new(
                    RichText::new(crate::i18n::tr("用户名"))
                        .size(12.5)
                        .color(p.text_secondary),
                ),
            );
            if login.username.is_empty() {
                ui.label(
                    RichText::new(crate::i18n::tr("未填写"))
                        .size(13.0)
                        .color(p.text_tertiary),
                );
            } else {
                let value_w = (ui.available_width() - 38.0).max(80.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(value_w, 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(value_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&login.username).size(13.5).color(p.text),
                            )
                            .truncate()
                            .sense(Sense::hover()),
                        )
                        .on_hover_text(&login.username);
                    },
                );
                if icon_button(ui, Icon::Copy, crate::i18n::tr("复制用户名"), p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: login.username.clone(),
                        label: crate::i18n::tr("用户名"),
                    });
                }
            }
        });

        // Password
        ui.horizontal(|ui| {
            ui.add_sized(
                [78.0, 22.0],
                egui::Label::new(
                    RichText::new(crate::i18n::tr("密码"))
                        .size(12.5)
                        .color(p.text_secondary),
                ),
            );
            if login.password.is_empty() {
                ui.label(
                    RichText::new(crate::i18n::tr("未设置密码"))
                        .size(13.0)
                        .color(p.text_tertiary),
                );
            } else {
                let masked = "•".repeat(login.password.chars().count().clamp(8, 24));
                let shown = if state.reveal_password {
                    login.password.as_str()
                } else {
                    masked.as_str()
                };
                let value_w = (ui.available_width() - 76.0).max(80.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(value_w, 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(value_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(shown)
                                    .size(13.5)
                                    .font(FontId::monospace(13.5))
                                    .color(p.text),
                            )
                            .truncate()
                            .sense(Sense::hover()),
                        );
                    },
                );
                if icon_button(
                    ui,
                    if state.reveal_password {
                        Icon::EyeOff
                    } else {
                        Icon::Eye
                    },
                    if state.reveal_password {
                        crate::i18n::tr("隐藏密码")
                    } else {
                        crate::i18n::tr("显示密码")
                    },
                    p,
                )
                .clicked()
                {
                    state.reveal_password = !state.reveal_password;
                }
                if icon_button(ui, Icon::Copy, crate::i18n::tr("复制密码"), p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: login.password.clone(),
                        label: crate::i18n::tr("密码"),
                    });
                }
            }
        });
    });
}

fn render_totp_card(
    ui: &mut Ui,
    item_id: Uuid,
    totp: &TotpConfig,
    p: &Palette,
    state: &mut DetailState,
    now: u64,
    actions: &mut Vec<DetailAction>,
) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            paint_badge(ui.painter(), badge, Icon::Clock, p.purple);
            ui.label(
                RichText::new(crate::i18n::tr("双重验证 · 验证码"))
                    .size(13.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link_button(ui, crate::i18n::tr("编辑"), p).clicked() {
                    actions.push(DetailAction::EditTotp(item_id));
                }
                if link_button(ui, crate::i18n::tr("显示二维码"), p).clicked() {
                    actions.push(DetailAction::ShowTotpQr(item_id));
                }
            });
        });

        let code = totp.code_at(now);
        ui.horizontal(|ui| {
            ui.vertical(|ui| match &code {
                Ok(code) => {
                    ui.label(
                        RichText::new(code.pretty())
                            .size(34.0)
                            .font(FontId::monospace(34.0))
                            .color(p.text),
                    );
                    let who = match (totp.issuer.is_empty(), totp.account.is_empty()) {
                        (false, false) => format!("{} · {}", totp.issuer, totp.account),
                        (false, true) => totp.issuer.clone(),
                        (true, false) => totp.account.clone(),
                        (true, true) => crate::i18n::tr("未命名验证码").into(),
                    };
                    ui.label(
                        RichText::new(crate::i18n::tf(
                            "{} · 每 {} 秒刷新 · 剩余 {} 秒",
                            &[who, totp.period.to_string(), code.remaining.to_string()],
                        ))
                        .size(12.0)
                        .color(p.text_secondary),
                    );
                }
                Err(err) => {
                    error_banner(
                        ui,
                        &crate::i18n::tf(
                            "无法生成验证码：{}",
                            &[crate::i18n::tr_owned(err.to_string())],
                        ),
                        p,
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(62.0), Sense::hover());
                if let Ok(code) = &code {
                    paint_ring(
                        ui.painter(),
                        rect.center(),
                        24.0,
                        code.fraction_remaining(),
                        p.border,
                        p.purple,
                        5.0,
                    );
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        code.remaining.to_string(),
                        FontId::monospace(15.0),
                        p.text,
                    );
                }
            });
        });

        if let Ok(code) = &code {
            ui.horizontal(|ui| {
                if button(ui, crate::i18n::tr("复制验证码"), p, ButtonKind::Primary).clicked()
                {
                    actions.push(DetailAction::Copy {
                        text: code.code.clone(),
                        label: crate::i18n::tr("验证码"),
                    });
                }
                if link_button(
                    ui,
                    if state.show_totp_secret {
                        crate::i18n::tr("隐藏密钥")
                    } else {
                        crate::i18n::tr("查看密钥")
                    },
                    p,
                )
                .clicked()
                {
                    state.show_totp_secret = !state.show_totp_secret;
                }
            });
        } else if button(ui, crate::i18n::tr("编辑验证码"), p, ButtonKind::Primary).clicked() {
            actions.push(DetailAction::EditTotp(item_id));
        }

        if state.show_totp_secret {
            let grouped = group_secret(&totp.secret);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [78.0, 22.0],
                    egui::Label::new(
                        RichText::new(crate::i18n::tr("密钥"))
                            .size(12.0)
                            .color(p.text_secondary),
                    ),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(&grouped)
                            .size(12.5)
                            .font(FontId::monospace(12.5))
                            .color(p.text),
                    )
                    .truncate(),
                );
                if icon_button(ui, Icon::Copy, crate::i18n::tr("复制密钥"), p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: totp.secret.clone(),
                        label: crate::i18n::tr("TOTP 密钥"),
                    });
                }
            });
        }

        divider(ui, p);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::i18n::tf(
                    "恢复码（{}）",
                    &[totp.recovery_codes.len().to_string()],
                ))
                .size(12.5)
                .strong()
                .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !totp.recovery_codes.is_empty() {
                    if link_button(ui, crate::i18n::tr("复制全部"), p).clicked() {
                        actions.push(DetailAction::Copy {
                            text: totp.recovery_codes.join("\n"),
                            label: crate::i18n::tr("全部恢复码"),
                        });
                    }
                    if link_button(
                        ui,
                        if state.reveal_recovery {
                            crate::i18n::tr("隐藏")
                        } else {
                            crate::i18n::tr("显示")
                        },
                        p,
                    )
                    .clicked()
                    {
                        state.reveal_recovery = !state.reveal_recovery;
                    }
                    if link_button(ui, crate::i18n::tr("编辑"), p).clicked() {
                        actions.push(DetailAction::EditTotp(item_id));
                    }
                }
            });
        });

        if totp.recovery_codes.is_empty() {
            ui.label(
                RichText::new(crate::i18n::tr(
                    "还没有保存恢复码。建议把网站提供的恢复码保存在这里，或生成一组离线备用码。",
                ))
                .size(12.0)
                .color(p.text_secondary),
            );
            ui.horizontal(|ui| {
                if button(ui, crate::i18n::tr("编辑并添加"), p, ButtonKind::Soft).clicked() {
                    actions.push(DetailAction::EditTotp(item_id));
                }
                if button(
                    ui,
                    crate::i18n::tr("生成 10 个备用码"),
                    p,
                    ButtonKind::Secondary,
                )
                .clicked()
                {
                    actions.push(DetailAction::GenerateRecovery(item_id));
                }
            });
        } else {
            for (index, code) in totp.recovery_codes.iter().enumerate() {
                Frame::new()
                    .fill(p.card_alt)
                    .corner_radius(8.0)
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{:02}", index + 1))
                                    .size(11.0)
                                    .color(p.text_tertiary),
                            );
                            let shown = if state.reveal_recovery {
                                code.as_str()
                            } else {
                                "••••-••••"
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(shown)
                                        .size(13.0)
                                        .font(FontId::monospace(13.0))
                                        .color(if state.reveal_recovery {
                                            p.text
                                        } else {
                                            p.text_tertiary
                                        }),
                                )
                                .truncate(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if state.reveal_recovery
                                    && icon_button(
                                        ui,
                                        Icon::Copy,
                                        crate::i18n::tr("复制此恢复码"),
                                        p,
                                    )
                                    .clicked()
                                {
                                    actions.push(DetailAction::Copy {
                                        text: code.clone(),
                                        label: crate::i18n::tr("恢复码"),
                                    });
                                }
                            });
                        });
                    });
            }
        }
    });
}

fn render_add_totp_card(ui: &mut Ui, item_id: Uuid, p: &Palette, actions: &mut Vec<DetailAction>) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            paint_badge(ui.painter(), badge, Icon::Clock, p.purple);
            let text_w = (ui.available_width() - 140.0).max(160.0);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(
                    RichText::new(crate::i18n::tr("添加双重验证（TOTP）"))
                        .size(13.5)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new(crate::i18n::tr(
                        "扫描网站提供的二维码，保存恢复码，并每 30/60 秒自动生成 6 位验证码。",
                    ))
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, crate::i18n::tr("扫描二维码"), p, ButtonKind::Soft).clicked() {
                    actions.push(DetailAction::EditTotp(item_id));
                }
            });
        });
    });
}

fn render_passkey_card(
    ui: &mut Ui,
    passkey: &keyseal_core::PasskeyData,
    p: &Palette,
    actions: &mut Vec<DetailAction>,
) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        section_title(ui, crate::i18n::tr("通行密钥详情"), p);
        key_value(ui, crate::i18n::tr("网站标识"), &passkey.rp_id, p);
        key_value(ui, crate::i18n::tr("网站名称"), &passkey.rp_name, p);
        key_value(ui, crate::i18n::tr("用户名"), &passkey.user_name, p);
        key_value(ui, crate::i18n::tr("显示名称"), &passkey.user_display_name, p);
        key_value(ui, crate::i18n::tr("算法"), "ES256（ECDSA P-256 / SHA-256，COSE -7）", p);
        key_value(
            ui,
            crate::i18n::tr("凭据属性"),
            &format!(
                "{} · {} · {}",
                if passkey.discoverable {
                    crate::i18n::tr("可发现凭据")
                } else {
                    crate::i18n::tr("不可发现")
                },
                if passkey.backup_eligible {
                    crate::i18n::tr("允许备份")
                } else {
                    crate::i18n::tr("不备份")
                },
                if passkey.backup_state {
                    crate::i18n::tr("已备份标记")
                } else {
                    crate::i18n::tr("未备份标记")
                }
            ),
            p,
        );
        key_value(ui, crate::i18n::tr("签名计数器"), &passkey.sign_count.to_string(), p);
        key_value(
            ui,
            crate::i18n::tr("最近使用"),
            &passkey
                .last_used_at
                .map(format_time)
                .unwrap_or_else(|| crate::i18n::tr("尚未使用").into()),
            p,
        );
        copy_value_row(
            ui,
            crate::i18n::tr("凭据 ID"),
            crate::i18n::tr("凭据 ID"),
            &passkey.credential_id_b64,
            p,
            actions,
        );
        copy_value_row(
            ui,
            crate::i18n::tr("公钥 COSE"),
            crate::i18n::tr("公钥"),
            &passkey.public_key_cose_b64,
            p,
            actions,
        );

        ui.add_space(2.0);
        info_banner(
            ui,
            crate::i18n::tr("私钥以加密形式保存在本地保险库中；导出的 .passkey.json 会包含明文私钥。当前版本提供密钥的生成、存储、签名与导入导出；系统密码管理器 / 浏览器自动填充接入需要平台原生适配器。"),
            p,
        );
    });
}

fn key_value(ui: &mut Ui, key: &str, value: &str, p: &Palette) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [86.0, 22.0],
            egui::Label::new(RichText::new(key).size(12.0).color(p.text_secondary)),
        );
        ui.add(
            egui::Label::new(RichText::new(value).size(12.5).color(p.text))
                .truncate()
                .sense(Sense::hover()),
        )
        .on_hover_text(value);
    });
}

fn copy_value_row(
    ui: &mut Ui,
    label: &str,
    copy_label: &'static str,
    value: &str,
    p: &Palette,
    actions: &mut Vec<DetailAction>,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [86.0, 22.0],
            egui::Label::new(RichText::new(label).size(12.0).color(p.text_secondary)),
        );
        let value_w = (ui.available_width() - 38.0).max(80.0);
        ui.allocate_ui_with_layout(
            Vec2::new(value_w, 26.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(value_w);
                let short = shorten_middle(value, 34);
                ui.add(
                    egui::Label::new(
                        RichText::new(short)
                            .size(12.0)
                            .font(FontId::monospace(12.0))
                            .color(p.text),
                    )
                    .truncate()
                    .sense(Sense::hover()),
                )
                .on_hover_text(value);
            },
        );
        if icon_button(ui, Icon::Copy, crate::i18n::tr("复制"), p).clicked() {
            actions.push(DetailAction::Copy {
                text: value.to_string(),
                label: copy_label,
            });
        }
    });
}

fn shorten_middle(value: &str, max_chars: usize) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= max_chars {
        return value.to_string();
    }
    let head = max_chars * 2 / 3;
    let tail = max_chars - head - 1;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(chars[chars.len() - tail..].iter());
    out
}

fn group_secret(secret: &str) -> String {
    secret
        .as_bytes()
        .chunks(4)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or(""))
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_time(unix: i64) -> String {
    chrono::DateTime::from_timestamp(unix, 0)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| crate::i18n::tr("未知时间").into())
}
