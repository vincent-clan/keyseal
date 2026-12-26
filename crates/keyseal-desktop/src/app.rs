use std::path::{Path, PathBuf};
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
use crate::theme::{self, AppPrefs, Palette};
use crate::widgets::{
    button, button_full, button_with, card_frame, divider, error_banner, icon_button,
    icon_button_tinted, info_banner, link_button, list_row_shell, modal_frame, paint_badge,
    paint_icon, paint_ring, paint_text, paint_text_right, search_field, section_label, sidebar_row,
    text_field_width, ButtonKind, Icon,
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
            Self::All => "全部项目",
            Self::Favorites => "收藏",
            Self::Logins => "密码",
            Self::Passkeys => "通行密钥",
            Self::Totp => "验证码",
            Self::Notes => "安全笔记",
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
            Self::All => "保险库为空",
            Self::Favorites => "还没有收藏项目",
            Self::Logins => "还没有密码",
            Self::Passkeys => "还没有通行密钥",
            Self::Totp => "还没有验证码",
            Self::Notes => "还没有安全笔记",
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
    clipboard_guard: Option<ClipboardGuard>,
    last_activity: Instant,
}

impl KeysealApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let prefs = AppPrefs::load();
        theme::install(&cc.egui_ctx, &prefs);
        let vault_path = prefs
            .last_vault_path
            .clone()
            .filter(|path| path.is_file())
            .unwrap_or_else(storage::default_vault_path);
        let creating = !vault_path.is_file();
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
            clipboard_guard: None,
            last_activity: Instant::now(),
        }
    }

    pub fn save_session(&mut self) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        match session.save() {
            Ok(()) => true,
            Err(err) => {
                self.toast_error(format!("保存失败：{err}"));
                false
            }
        }
    }

    pub fn toast_success(&mut self, message: impl Into<String>) {
        self.toast = Some(Toast {
            message: message.into(),
            kind: ToastKind::Success,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    pub fn toast_error(&mut self, message: impl Into<String>) {
        self.toast = Some(Toast {
            message: message.into(),
            kind: ToastKind::Error,
            expires_at: Instant::now() + Duration::from_secs(5),
        });
    }

    pub fn toast_info(&mut self, message: impl Into<String>) {
        self.toast = Some(Toast {
            message: message.into(),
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
            self.toast_success(format!("已复制{label}，{clear_seconds} 秒后自动清除剪贴板"));
        } else {
            self.clipboard_guard = None;
            self.toast_success(format!("已复制{label}"));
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
        let had_events = ctx.input(|input| !input.events.is_empty());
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
                self.lock_vault(ctx, Some("已因闲置自动锁定"));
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

        if self.session.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if self.toast.is_some() || self.clipboard_guard.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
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
            "保险库已创建，开始添加你的第一个项目吧"
        } else {
            "保险库已解锁"
        });
        ctx.request_repaint();
    }

    fn attempt_auth(&mut self, ctx: &Context) {
        if self.session.is_some() {
            return;
        }
        if self.auth.creating {
            if let Err(err) = validate_master_password(&self.auth.master) {
                self.auth.error = Some(err.to_string());
                return;
            }
            if self.auth.master != self.auth.confirm {
                self.auth.error = Some("两次输入的主密码不一致".into());
                return;
            }
            match VaultSession::create(&self.vault_path, &self.auth.master) {
                Ok(session) => self.after_unlocked(session, ctx, true),
                Err(err) => self.auth.error = Some(err.to_string()),
            }
        } else {
            if self.auth.master.is_empty() {
                self.auth.error = Some("请输入主密码".into());
                return;
            }
            match VaultSession::open(&self.vault_path, &self.auth.master) {
                Ok(session) => self.after_unlocked(session, ctx, false),
                Err(err) => self.auth.error = Some(err.to_string()),
            }
        }
    }

    fn import_vault_dialog(&mut self) {
        let Some(source) = rfd::FileDialog::new()
            .set_title("导入 Keyseal 保险库")
            .add_filter("Keyseal 保险库", &["keyseal"])
            .pick_file()
        else {
            return;
        };
        if let Err(err) = validate_vault_file(&source) {
            self.toast_error(format!("无法导入：{err}"));
            return;
        }
        let destination = self.vault_path.clone();
        if paths_same(&source, &destination) {
            self.auth.clear();
            self.auth.error = None;
            self.auth.creating = false;
            self.toast_info("该文件已经是当前保险库，请直接输入主密码解锁");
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
                self.toast_success("保险库已导入，请输入原主密码解锁");
            }
            Err(err) => self.toast_error(format!("导入失败：{err}")),
        }
    }

    pub fn finish_import(&mut self, destination: PathBuf) {
        let default_path = storage::default_vault_path();
        self.vault_path = destination;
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
            .set_title("打开 Keyseal 保险库")
            .add_filter("Keyseal 保险库", &["keyseal"])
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
            .set_title("选择保险库保存位置")
            .set_file_name("vault.keyseal")
            .add_filter("Keyseal 保险库", &["keyseal"])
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
                ui.painter().circle_filled(
                    egui::pos2(
                        rect.left() + rect.width() * 0.12,
                        rect.top() + rect.height() * 0.18,
                    ),
                    270.0,
                    p.accent_soft,
                );
                ui.painter().circle_filled(
                    egui::pos2(
                        rect.right() - rect.width() * 0.1,
                        rect.bottom() - rect.height() * 0.08,
                    ),
                    310.0,
                    p.purple_soft,
                );

                let top = ((ui.available_height() - 610.0) * 0.35).clamp(16.0, 110.0);
                ui.add_space(top);
                let card_w = 440.0;
                let creating = self.auth.creating;

                ui.vertical_centered(|ui| {
                    let (badge, _) = ui.allocate_exact_size(Vec2::splat(76.0), Sense::hover());
                    paint_badge(ui.painter(), badge, Icon::Key, p.accent);
                    ui.add_space(6.0);
                    ui.label(RichText::new("Keyseal").size(30.0).strong().color(p.text));
                    ui.label(
                        RichText::new("你的密码、通行密钥与验证码，只属于这台设备")
                            .size(13.0)
                            .color(p.text_secondary),
                    );
                    ui.add_space(18.0);

                    let mut submit = false;
                    Frame::new()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(18.0)
                        .inner_margin(Margin::same(24))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 10],
                            blur: 28,
                            spread: 0,
                            color: p.shadow,
                        })
                        .show(ui, |ui| {
                            ui.set_width(card_w - 48.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 9.0;
                                ui.label(
                                    RichText::new(if creating {
                                        "创建主密码"
                                    } else {
                                        "欢迎回来"
                                    })
                                    .size(19.0)
                                    .strong()
                                    .color(p.text),
                                );
                                ui.label(
                                    RichText::new(if creating {
                                        "主密码用于加密整个保险库，只保存在你的记忆中，无法找回。"
                                    } else {
                                        "输入主密码以解锁本地加密保险库。"
                                    })
                                    .size(12.5)
                                    .color(p.text_secondary),
                                );
                                ui.add_space(2.0);

                                let hint = if creating {
                                    "主密码（至少 8 个字符）"
                                } else {
                                    "主密码"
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
                                            "隐藏密码"
                                        } else {
                                            "显示密码"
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
                                        "再次输入主密码",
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
                                        "创建保险库"
                                    } else {
                                        "解锁"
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
                                    RichText::new("保险库文件")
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
                                        if link_button(ui, "更改保存位置…", p).clicked() {
                                            self.choose_create_location();
                                        }
                                    } else if link_button(ui, "打开其他保险库…", p).clicked()
                                    {
                                        self.open_other_vault();
                                    }
                                    if link_button(ui, "导入保险库…", p).clicked() {
                                        self.import_vault_dialog();
                                    }
                                    if self.prefs.last_vault_path.is_some()
                                        && link_button(ui, "使用默认位置", p).clicked()
                                    {
                                        self.use_default_location();
                                    }
                                });
                            });
                        });

                    if submit {
                        self.attempt_auth(ui.ctx());
                    }

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 310.0).max(0.0) * 0.5);
                        paint_icon(
                            ui.painter(),
                            ui.cursor().min + Vec2::new(8.0, 9.0),
                            14.0,
                            Icon::Lock,
                            p.text_tertiary,
                            false,
                        );
                        ui.add_space(16.0);
                        ui.label(
                            RichText::new("Argon2id + XChaCha20-Poly1305 · 仅本地存储 · 不联网")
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
            .exact_size(228.0)
            .frame(
                Frame::new()
                    .fill(p.sidebar)
                    .inner_margin(Margin::symmetric(12, 14)),
            )
            .show(ui, |ui| self.sidebar_ui(ui, p));

        if self.session.is_none() {
            return;
        }

        Panel::left("keyseal-list")
            .resizable(false)
            .exact_size(342.0)
            .frame(
                Frame::new()
                    .fill(p.list_bg)
                    .inner_margin(Margin::symmetric(10, 14)),
            )
            .show(ui, |ui| self.list_ui(ui, p));

        CentralPanel::default()
            .frame(Frame::new().fill(p.bg))
            .show(ui, |ui| self.detail_ui(ui, p));
    }

    fn sidebar_ui(&mut self, ui: &mut Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
            paint_badge(ui.painter(), badge, Icon::Key, p.accent);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Keyseal").size(16.0).strong().color(p.text));
                ui.label(
                    RichText::new("本地加密保险库")
                        .size(10.5)
                        .color(p.text_tertiary),
                );
            });
        });
        ui.add_space(12.0);
        if button_full(ui, "新建项目", p, ButtonKind::Primary, 38.0).clicked() {
            self.modal = Some(Modal::AddMenu);
        }
        ui.add_space(14.0);
        section_label(ui, "资料库", p);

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
            (Filter::All, "全部", Icon::Shield, Some(total)),
            (Filter::Favorites, "收藏", Icon::Star, Some(favorites)),
            (Filter::Logins, "密码", Icon::Globe, Some(logins)),
            (Filter::Passkeys, "通行密钥", Icon::Passkey, Some(passkeys)),
            (Filter::Totp, "验证码", Icon::Clock, Some(totp)),
            (Filter::Notes, "安全笔记", Icon::Note, Some(notes)),
        ];
        for (filter, label, icon, count) in rows {
            if sidebar_row(ui, label, icon, count, self.filter == filter, p).clicked() {
                self.filter = filter;
                self.search.clear();
                self.selected = self.filtered_ids().first().copied();
                self.detail = DetailState::default();
            }
        }

        ui.add_space(12.0);
        section_label(ui, "工具", p);
        if sidebar_row(ui, "密码生成器", Icon::Key, None, false, p).clicked() {
            self.modal = Some(Modal::PasswordGenerator(PasswordGeneratorForm::new()));
        }

        let bottom = 116.0;
        let gap = (ui.available_height() - bottom).max(10.0);
        ui.add_space(gap);
        divider(ui, p);
        let auto_lock = self
            .session
            .as_ref()
            .map(|session| session.vault().settings.auto_lock_minutes)
            .unwrap_or(0);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, p.success);
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("已解锁").size(12.0).color(p.text));
                ui.label(
                    RichText::new(if auto_lock == 0 {
                        "不会自动锁定".to_string()
                    } else if auto_lock == 60 {
                        "闲置 1 小时后锁定".to_string()
                    } else {
                        format!("闲置 {auto_lock} 分钟后锁定")
                    })
                    .size(10.5)
                    .color(p.text_tertiary),
                );
            });
        });
        ui.add_space(2.0);
        if button_full(ui, "立即锁定", p, ButtonKind::Secondary, 34.0).clicked() {
            self.lock_vault(ui.ctx(), None);
        }
        if button_full(ui, "设置", p, ButtonKind::Ghost, 32.0).clicked() {
            self.modal = Some(Modal::Settings(SettingsForm::from_app(self)));
        }
    }

    fn list_ui(&mut self, ui: &mut Ui, p: &Palette) {
        let ids = self.filtered_ids();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.filter.title())
                    .size(21.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} 项", ids.len()))
                        .size(12.0)
                        .color(p.text_tertiary),
                );
            });
        });
        ui.add_space(2.0);
        search_field(ui, &mut self.search, p);
        if !self.search.is_empty() {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if link_button(ui, "清除搜索", p).clicked() {
                        self.search.clear();
                    }
                });
            });
        }
        ui.add_space(4.0);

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
                if ids.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                        paint_badge(ui.painter(), rect, Icon::Search, p.text_tertiary);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(if search_active {
                                "没有找到匹配的项目"
                            } else {
                                filter.empty_title()
                            })
                            .size(14.0)
                            .color(p.text)
                            .strong(),
                        );
                        ui.label(
                            RichText::new(if search_active {
                                "试试其他关键词，或清除搜索"
                            } else {
                                "点击左上角“新建项目”开始"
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

        match item {
            Some(item) => {
                let now = now_unix().max(0) as u64;
                let actions = render_detail(ui, &item, p, &mut self.detail, now);
                self.apply_actions(ui.ctx(), actions);
            }
            None => {
                ui.vertical_centered(|ui| {
                    ui.add_space(((ui.available_height() - 280.0) * 0.32).clamp(24.0, 140.0));
                    let (badge, _) = ui.allocate_exact_size(Vec2::splat(68.0), Sense::hover());
                    paint_badge(
                        ui.painter(),
                        badge,
                        if vault_empty { Icon::Key } else { Icon::Shield },
                        if vault_empty {
                            p.accent
                        } else {
                            p.text_tertiary
                        },
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(if vault_empty {
                            "开始使用 Keyseal"
                        } else {
                            "选择一个项目"
                        })
                        .size(20.0)
                        .strong()
                        .color(p.text),
                    );
                    ui.label(
                        RichText::new(if vault_empty {
                            "你的密码、通行密钥和验证码会加密保存在这台设备上。"
                        } else {
                            "从左侧列表选择项目以查看、复制或编辑详情。"
                        })
                        .size(13.0)
                        .color(p.text_secondary),
                    );
                    if vault_empty {
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.add_space((ui.available_width() - 470.0).max(0.0) * 0.5);
                            if button_with(
                                ui,
                                "新建密码",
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
                                "扫描验证码",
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
                                "新建通行密钥",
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
                                title: "验证码二维码".into(),
                                uri,
                                matrix,
                            });
                        }
                        Err(err) => self.toast_error(format!("生成二维码失败：{err}")),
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
                        self.toast_success("已生成 10 个备用恢复码");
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
                }
                modal.wipe();
            }
            ModalOutcome::Replaced => {
                modal.wipe();
            }
        }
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
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = theme::current_palette(&ctx);
        self.tick(&ctx);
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
                "密码".into()
            }
        }
        keyseal_core::ItemData::Passkey(passkey) => {
            if passkey.user_name.is_empty() {
                passkey.rp_id.clone()
            } else {
                format!("{} · {}", passkey.rp_id, passkey.user_name)
            }
        }
        keyseal_core::ItemData::SecureNote(_) => "安全笔记".into(),
    }
}

fn list_row(ui: &mut Ui, item: &Item, selected: bool, p: &Palette, now: u64) -> egui::Response {
    let (rect, response) = list_row_shell(ui, 72.0, selected, p);
    let painter = ui.painter();
    let badge_rect = egui::Rect::from_min_size(rect.min + Vec2::new(18.0, 17.0), Vec2::splat(38.0));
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
    let text_x = rect.left() + 68.0;
    let max_text_w = (rect.right() - 16.0 - code_w - star_w - text_x).max(40.0);
    paint_text(
        painter,
        egui::pos2(text_x, rect.top() + 14.0),
        max_text_w,
        &item.title,
        FontId::proportional(14.5),
        p.text,
    );
    let subtitle = item_subtitle(item);
    paint_text(
        painter,
        egui::pos2(text_x, rect.top() + 36.0),
        max_text_w,
        &subtitle,
        FontId::proportional(12.0),
        p.text_secondary,
    );

    if item.favorite {
        paint_icon(
            painter,
            egui::pos2(rect.right() - 24.0, rect.top() + 15.0),
            12.0,
            Icon::Star,
            p.warning,
            true,
        );
    }

    if let Some(code) = totp {
        let code_top = if item.favorite { 26.0 } else { 21.0 };
        paint_text_right(
            painter,
            egui::pos2(rect.right() - 18.0, rect.top() + code_top),
            82.0,
            &code.pretty(),
            FontId::monospace(16.0),
            p.purple,
        );
        paint_text_right(
            painter,
            egui::pos2(rect.right() - 18.0, rect.top() + code_top + 22.0),
            82.0,
            &format!("{} 秒", code.remaining),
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
                .inner_margin(Margin::symmetric(28, 22))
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
        ui.spacing_mut().item_spacing.x = 14.0;
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(58.0), Sense::hover());
        paint_badge(ui.painter(), badge, item_icon(item), item_accent(item, p));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(
                RichText::new(if item.title.is_empty() {
                    "未命名项目"
                } else {
                    &item.title
                })
                .size(24.0)
                .strong()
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
                    detail_pill(ui, "已收藏", p.accent_soft, p.accent);
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Trash, "删除", p).clicked() {
                actions.push(DetailAction::Delete(item.id));
            }
            if icon_button(ui, Icon::Edit, "编辑", p).clicked() {
                actions.push(DetailAction::Edit(item.id));
            }
            if icon_button_tinted(
                ui,
                Icon::Star,
                if item.favorite {
                    "取消收藏"
                } else {
                    "收藏"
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
                    if button(ui, "复制密码", p, ButtonKind::Primary).clicked() {
                        actions.push(DetailAction::Copy {
                            text: login.password.clone(),
                            label: "密码",
                        });
                    }
                }
                if !login.username.is_empty()
                    && button(ui, "复制用户名", p, ButtonKind::Secondary).clicked()
                {
                    actions.push(DetailAction::Copy {
                        text: login.username.clone(),
                        label: "用户名",
                    });
                }
                if login.password.is_empty()
                    && button(ui, "设置密码", p, ButtonKind::Primary).clicked()
                {
                    actions.push(DetailAction::Edit(item.id));
                }
                if button(ui, "编辑", p, ButtonKind::Ghost).clicked() {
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
                if button(ui, "导出通行密钥", p, ButtonKind::Primary).clicked() {
                    actions.push(DetailAction::ExportPasskey(item.id));
                }
                if button(ui, "编辑", p, ButtonKind::Secondary).clicked() {
                    actions.push(DetailAction::Edit(item.id));
                }
            });
            ui.add_space(12.0);
            render_passkey_card(ui, passkey, p, actions);
        }
        keyseal_core::ItemData::SecureNote(note) => {
            ui.horizontal(|ui| {
                if button(ui, "复制内容", p, ButtonKind::Primary).clicked() {
                    actions.push(DetailAction::Copy {
                        text: note.content.clone(),
                        label: "笔记内容",
                    });
                }
                if button(ui, "编辑", p, ButtonKind::Secondary).clicked() {
                    actions.push(DetailAction::Edit(item.id));
                }
            });
            ui.add_space(12.0);
            section_title(ui, "笔记内容", p);
            card_frame(p).show(ui, |ui| {
                if note.content.is_empty() {
                    ui.label(
                        RichText::new("这条安全笔记还没有内容。点击“编辑”开始记录。")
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
        section_title(ui, "备注", p);
        card_frame(p).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(&item.notes).size(13.5).color(p.text)).wrap());
        });
    }

    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("创建于 {}", format_time(item.created_at)))
                .size(11.0)
                .color(p.text_tertiary),
        );
        ui.label("·");
        ui.label(
            RichText::new(format!("最近更新 {}", format_time(item.updated_at)))
                .size(11.0)
                .color(p.text_tertiary),
        );
    });
    ui.add_space(10.0);
}

fn detail_pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(7.0)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).color(fg));
        });
}

fn section_title(ui: &mut Ui, text: &str, p: &Palette) {
    ui.label(
        RichText::new(text)
            .size(12.0)
            .strong()
            .color(p.text_secondary),
    );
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
        ui.spacing_mut().item_spacing.y = 10.0;
        section_title(ui, "登录信息", p);

        // Website
        ui.horizontal(|ui| {
            ui.add_sized(
                [78.0, 22.0],
                egui::Label::new(RichText::new("网站").size(12.5).color(p.text_secondary)),
            );
            if login.url.is_empty() {
                ui.label(RichText::new("未填写").size(13.0).color(p.text_tertiary));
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
                                .on_hover_text(format!("{} · 点击在浏览器中打开", login.url));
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
                if icon_button(ui, Icon::Copy, "复制网站", p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: login.url.clone(),
                        label: "网站地址",
                    });
                }
            }
        });

        // Username
        ui.horizontal(|ui| {
            ui.add_sized(
                [78.0, 22.0],
                egui::Label::new(RichText::new("用户名").size(12.5).color(p.text_secondary)),
            );
            if login.username.is_empty() {
                ui.label(RichText::new("未填写").size(13.0).color(p.text_tertiary));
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
                if icon_button(ui, Icon::Copy, "复制用户名", p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: login.username.clone(),
                        label: "用户名",
                    });
                }
            }
        });

        // Password
        ui.horizontal(|ui| {
            ui.add_sized(
                [78.0, 22.0],
                egui::Label::new(RichText::new("密码").size(12.5).color(p.text_secondary)),
            );
            if login.password.is_empty() {
                ui.label(
                    RichText::new("未设置密码")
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
                        "隐藏密码"
                    } else {
                        "显示密码"
                    },
                    p,
                )
                .clicked()
                {
                    state.reveal_password = !state.reveal_password;
                }
                if icon_button(ui, Icon::Copy, "复制密码", p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: login.password.clone(),
                        label: "密码",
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
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            paint_badge(ui.painter(), badge, Icon::Clock, p.purple);
            ui.label(
                RichText::new("双重验证 · 验证码")
                    .size(13.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link_button(ui, "编辑", p).clicked() {
                    actions.push(DetailAction::EditTotp(item_id));
                }
                if link_button(ui, "显示二维码", p).clicked() {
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
                        (true, true) => "未命名验证码".into(),
                    };
                    ui.label(
                        RichText::new(format!(
                            "{} · 每 {} 秒刷新 · 剩余 {} 秒",
                            who, totp.period, code.remaining
                        ))
                        .size(12.0)
                        .color(p.text_secondary),
                    );
                }
                Err(err) => {
                    error_banner(ui, &format!("无法生成验证码：{err}"), p);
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
                if button(ui, "复制验证码", p, ButtonKind::Primary).clicked() {
                    actions.push(DetailAction::Copy {
                        text: code.code.clone(),
                        label: "验证码",
                    });
                }
                if link_button(
                    ui,
                    if state.show_totp_secret {
                        "隐藏密钥"
                    } else {
                        "查看密钥"
                    },
                    p,
                )
                .clicked()
                {
                    state.show_totp_secret = !state.show_totp_secret;
                }
            });
        } else if button(ui, "编辑验证码", p, ButtonKind::Primary).clicked() {
            actions.push(DetailAction::EditTotp(item_id));
        }

        if state.show_totp_secret {
            let grouped = group_secret(&totp.secret);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [78.0, 22.0],
                    egui::Label::new(RichText::new("密钥").size(12.0).color(p.text_secondary)),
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
                if icon_button(ui, Icon::Copy, "复制密钥", p).clicked() {
                    actions.push(DetailAction::Copy {
                        text: totp.secret.clone(),
                        label: "TOTP 密钥",
                    });
                }
            });
        }

        divider(ui, p);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("恢复码（{}）", totp.recovery_codes.len()))
                    .size(12.5)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !totp.recovery_codes.is_empty() {
                    if link_button(ui, "复制全部", p).clicked() {
                        actions.push(DetailAction::Copy {
                            text: totp.recovery_codes.join("\n"),
                            label: "全部恢复码",
                        });
                    }
                    if link_button(
                        ui,
                        if state.reveal_recovery {
                            "隐藏"
                        } else {
                            "显示"
                        },
                        p,
                    )
                    .clicked()
                    {
                        state.reveal_recovery = !state.reveal_recovery;
                    }
                    if link_button(ui, "编辑", p).clicked() {
                        actions.push(DetailAction::EditTotp(item_id));
                    }
                }
            });
        });

        if totp.recovery_codes.is_empty() {
            ui.label(
                RichText::new(
                    "还没有保存恢复码。建议把网站提供的恢复码保存在这里，或生成一组离线备用码。",
                )
                .size(12.0)
                .color(p.text_secondary),
            );
            ui.horizontal(|ui| {
                if button(ui, "编辑并添加", p, ButtonKind::Soft).clicked() {
                    actions.push(DetailAction::EditTotp(item_id));
                }
                if button(ui, "生成 10 个备用码", p, ButtonKind::Secondary).clicked() {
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
                                    && icon_button(ui, Icon::Copy, "复制此恢复码", p).clicked()
                                {
                                    actions.push(DetailAction::Copy {
                                        text: code.clone(),
                                        label: "恢复码",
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
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
            paint_badge(ui.painter(), badge, Icon::Clock, p.purple);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new("添加双重验证（TOTP）")
                        .size(13.5)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new(
                        "扫描网站提供的二维码，保存恢复码，并每 30/60 秒自动生成 6 位验证码。",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, "扫描二维码", p, ButtonKind::Soft).clicked() {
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
        ui.spacing_mut().item_spacing.y = 8.0;
        section_title(ui, "通行密钥详情", p);
        key_value(ui, "网站标识", &passkey.rp_id, p);
        key_value(ui, "网站名称", &passkey.rp_name, p);
        key_value(ui, "用户名", &passkey.user_name, p);
        key_value(ui, "显示名称", &passkey.user_display_name, p);
        key_value(ui, "算法", "ES256（ECDSA P-256 / SHA-256，COSE -7）", p);
        key_value(
            ui,
            "凭据属性",
            &format!(
                "{} · {} · {}",
                if passkey.discoverable {
                    "可发现凭据"
                } else {
                    "不可发现"
                },
                if passkey.backup_eligible {
                    "允许备份"
                } else {
                    "不备份"
                },
                if passkey.backup_state {
                    "已备份标记"
                } else {
                    "未备份标记"
                }
            ),
            p,
        );
        key_value(ui, "签名计数器", &passkey.sign_count.to_string(), p);
        key_value(
            ui,
            "最近使用",
            &passkey
                .last_used_at
                .map(format_time)
                .unwrap_or_else(|| "尚未使用".into()),
            p,
        );
        copy_value_row(ui, "凭据 ID", &passkey.credential_id_b64, p, actions);
        copy_value_row(
            ui,
            "公钥 COSE",
            &passkey.public_key_cose_b64,
            p,
            actions,
        );

        ui.add_space(2.0);
        info_banner(
            ui,
            "私钥以加密形式保存在本地保险库中；导出的 .passkey.json 会包含明文私钥。当前版本提供密钥的生成、存储、签名与导入导出；系统密码管理器 / 浏览器自动填充接入需要平台原生适配器。",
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
        if icon_button(ui, Icon::Copy, "复制", p).clicked() {
            actions.push(DetailAction::Copy {
                text: value.to_string(),
                label: if label.contains("公钥") {
                    "公钥"
                } else {
                    "凭据 ID"
                },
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
        .unwrap_or_else(|| "未知时间".into())
}
