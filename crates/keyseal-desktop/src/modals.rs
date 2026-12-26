use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Color32, ComboBox, Context, Frame, Key, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, TextEdit, Ui,
};
use keyseal_core::generator::{generate_password, PasswordOptions};
use keyseal_core::qr::{totp_from_qr_image, totp_from_qr_rgba, QrMatrix};
use keyseal_core::{
    generate_recovery_codes, import_vault_file, Item, ItemKind, PasskeyData, TotpAlgorithm,
    TotpConfig,
};
use uuid::Uuid;
use zeroize::Zeroize;

use crate::app::KeysealApp;
use crate::theme::{self, Palette, ThemePref};
use crate::widgets::{
    button, button_with, error_banner, field_label, form_row, icon_button, info_banner,
    link_button, paint_badge, paint_qr, section_label, success_banner, text_area, text_field,
    text_field_width, toggle, ButtonKind, Icon,
};

pub enum Modal {
    AddMenu,
    LoginEditor(LoginForm),
    PasskeyEditor(PasskeyForm),
    NoteEditor(NoteForm),
    TotpEditor(TotpForm),
    TotpQr {
        title: String,
        uri: String,
        matrix: QrMatrix,
    },
    PasswordGenerator(PasswordGeneratorForm),
    Settings(SettingsForm),
    ConfirmDelete {
        id: Uuid,
        title: String,
        kind: ItemKind,
    },
    ConfirmExportPasskey {
        id: Uuid,
        title: String,
        rp_id: String,
    },
    ConfirmImportVault {
        source: PathBuf,
        destination: PathBuf,
    },
}

pub enum ModalOutcome {
    Keep,
    Close,
    Replaced,
}

impl Modal {
    pub fn id(&self) -> egui::Id {
        egui::Id::unique(match self {
            Self::AddMenu => "modal-add-menu",
            Self::LoginEditor(_) => "modal-login-editor",
            Self::PasskeyEditor(_) => "modal-passkey-editor",
            Self::NoteEditor(_) => "modal-note-editor",
            Self::TotpEditor(_) => "modal-totp-editor",
            Self::TotpQr { .. } => "modal-totp-qr",
            Self::PasswordGenerator(_) => "modal-password-generator",
            Self::Settings(_) => "modal-settings",
            Self::ConfirmDelete { .. } => "modal-confirm-delete",
            Self::ConfirmExportPasskey { .. } => "modal-confirm-export",
            Self::ConfirmImportVault { .. } => "modal-confirm-import-vault",
        })
    }

    pub fn wipe(&mut self) {
        match self {
            Self::LoginEditor(form) => form.password.zeroize(),
            Self::PasskeyEditor(form) => {
                if let Some(existing) = form.existing.as_mut() {
                    existing.private_key_b64.zeroize();
                }
            }
            Self::PasswordGenerator(form) => form.value.zeroize(),
            Self::TotpEditor(form) => {
                form.secret.zeroize();
                form.uri_input.zeroize();
                form.recovery_text.zeroize();
            }
            Self::Settings(form) => {
                form.current_pw.zeroize();
                form.new_pw.zeroize();
                form.confirm_pw.zeroize();
            }
            _ => {}
        }
    }
}

pub struct LoginForm {
    pub id: Option<Uuid>,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub favorite: bool,
    pub show_password: bool,
    pub generator_open: bool,
    pub generator: PasswordOptions,
    pub error: Option<String>,
}

impl LoginForm {
    pub fn new() -> Self {
        Self {
            id: None,
            title: String::new(),
            username: String::new(),
            password: String::new(),
            url: String::new(),
            notes: String::new(),
            favorite: false,
            show_password: false,
            generator_open: false,
            generator: PasswordOptions::default(),
            error: None,
        }
    }

    pub fn from_item(item: &Item) -> Option<Self> {
        let login = item.login()?;
        Some(Self {
            id: Some(item.id),
            title: item.title.clone(),
            username: login.username.clone(),
            password: login.password.clone(),
            url: login.url.clone(),
            notes: item.notes.clone(),
            favorite: item.favorite,
            show_password: false,
            generator_open: false,
            generator: PasswordOptions::default(),
            error: None,
        })
    }
}

pub struct PasskeyForm {
    pub id: Option<Uuid>,
    pub title: String,
    pub rp_id: String,
    pub rp_name: String,
    pub user_name: String,
    pub user_display_name: String,
    pub notes: String,
    pub discoverable: bool,
    pub backup_eligible: bool,
    pub favorite: bool,
    pub existing: Option<PasskeyData>,
    pub error: Option<String>,
}

impl PasskeyForm {
    pub fn new() -> Self {
        Self {
            id: None,
            title: String::new(),
            rp_id: String::new(),
            rp_name: String::new(),
            user_name: String::new(),
            user_display_name: String::new(),
            notes: String::new(),
            discoverable: true,
            backup_eligible: true,
            favorite: false,
            existing: None,
            error: None,
        }
    }

    pub fn from_item(item: &Item) -> Option<Self> {
        let passkey = item.passkey()?;
        Some(Self {
            id: Some(item.id),
            title: item.title.clone(),
            rp_id: passkey.rp_id.clone(),
            rp_name: passkey.rp_name.clone(),
            user_name: passkey.user_name.clone(),
            user_display_name: passkey.user_display_name.clone(),
            notes: item.notes.clone(),
            discoverable: passkey.discoverable,
            backup_eligible: passkey.backup_eligible,
            favorite: item.favorite,
            existing: Some(passkey.clone()),
            error: None,
        })
    }
}

pub struct NoteForm {
    pub id: Option<Uuid>,
    pub title: String,
    pub content: String,
    pub favorite: bool,
    pub error: Option<String>,
}

impl NoteForm {
    pub fn new() -> Self {
        Self {
            id: None,
            title: String::new(),
            content: String::new(),
            favorite: false,
            error: None,
        }
    }

    pub fn from_item(item: &Item) -> Option<Self> {
        let note = item.note()?;
        Some(Self {
            id: Some(item.id),
            title: item.title.clone(),
            content: note.content.clone(),
            favorite: item.favorite,
            error: None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TotpTarget {
    Existing(Uuid),
    NewLogin,
}

pub struct TotpForm {
    pub target: TotpTarget,
    pub editing: bool,
    pub new_title: String,
    pub issuer: String,
    pub account: String,
    pub secret: String,
    pub algorithm: TotpAlgorithm,
    pub digits: u8,
    pub period: u64,
    pub recovery_text: String,
    pub uri_input: String,
    pub show_secret: bool,
    pub error: Option<String>,
    pub info: Option<String>,
}

impl TotpForm {
    pub fn for_new_login() -> Self {
        Self {
            target: TotpTarget::NewLogin,
            editing: false,
            new_title: String::new(),
            issuer: String::new(),
            account: String::new(),
            secret: String::new(),
            algorithm: TotpAlgorithm::Sha1,
            digits: 6,
            period: 30,
            recovery_text: String::new(),
            uri_input: String::new(),
            show_secret: false,
            error: None,
            info: None,
        }
    }

    pub fn for_item(item: &Item) -> Self {
        let mut form = Self::for_new_login();
        form.target = TotpTarget::Existing(item.id);
        if let Some(totp) = item.totp() {
            form.editing = true;
            form.issuer = totp.issuer.clone();
            form.account = totp.account.clone();
            form.secret = totp.secret.clone();
            form.algorithm = totp.algorithm;
            form.digits = totp.digits;
            form.period = totp.period;
            form.recovery_text = totp.recovery_codes.join("\n");
        } else {
            form.account = item.login().map(|l| l.username.clone()).unwrap_or_default();
        }
        form
    }

    fn apply_config(&mut self, config: &TotpConfig, source: &str) {
        self.issuer = config.issuer.clone();
        self.account = config.account.clone();
        self.secret = config.secret.clone();
        self.algorithm = config.algorithm;
        self.digits = config.digits;
        self.period = config.period;
        self.error = None;
        self.info = Some(format!(
            "{source}：{} / {}",
            if config.issuer.is_empty() {
                "未命名"
            } else {
                &config.issuer
            },
            if config.account.is_empty() {
                "未填写账号"
            } else {
                &config.account
            }
        ));
    }
}

pub struct PasswordGeneratorForm {
    pub options: PasswordOptions,
    pub value: String,
    pub error: Option<String>,
}

impl PasswordGeneratorForm {
    pub fn new() -> Self {
        let options = PasswordOptions::default();
        let value = generate_password(&options).unwrap_or_default();
        Self {
            options,
            value,
            error: None,
        }
    }

    fn regenerate(&mut self) {
        match generate_password(&self.options) {
            Ok(value) => {
                self.value = value;
                self.error = None;
            }
            Err(err) => self.error = Some(err.to_string()),
        }
    }
}

pub struct SettingsForm {
    pub theme: ThemePref,
    pub auto_lock_minutes: u32,
    pub clipboard_clear_seconds: u32,
    pub current_pw: String,
    pub new_pw: String,
    pub confirm_pw: String,
    pub show_pw: bool,
    pub pw_error: Option<String>,
    pub pw_success: Option<String>,
    pub error: Option<String>,
}

impl SettingsForm {
    pub fn from_app(app: &KeysealApp) -> Self {
        let settings = app
            .session
            .as_ref()
            .map(|session| session.vault().settings.clone())
            .unwrap_or_default();
        Self {
            theme: app.prefs.theme,
            auto_lock_minutes: settings.auto_lock_minutes,
            clipboard_clear_seconds: settings.clipboard_clear_seconds,
            current_pw: String::new(),
            new_pw: String::new(),
            confirm_pw: String::new(),
            show_pw: false,
            pw_error: None,
            pw_success: None,
            error: None,
        }
    }
}

pub fn password_strength(password: &str) -> (u8, &'static str) {
    if password.is_empty() {
        return (0, "未输入");
    }
    let len = password.chars().count();
    let lower = password.chars().any(|c| c.is_ascii_lowercase());
    let upper = password.chars().any(|c| c.is_ascii_uppercase());
    let digit = password.chars().any(|c| c.is_ascii_digit());
    let symbol = password.chars().any(|c| !c.is_ascii_alphanumeric());
    let classes = [lower, upper, digit, symbol].iter().filter(|x| **x).count();
    let mut score = 0u8;
    if len >= 8 {
        score += 1;
    }
    if len >= 12 {
        score += 1;
    }
    if len >= 16 {
        score += 1;
    }
    if classes >= 3 && len >= 10 {
        score += 1;
    }
    if classes == 4 && len >= 14 {
        score += 1;
    }
    let score = score.min(4);
    let label = match score {
        0 => "太短",
        1 => "较弱",
        2 => "一般",
        3 => "强",
        _ => "很强",
    };
    (score, label)
}

pub fn strength_meter(ui: &mut Ui, password: &str, p: &Palette) {
    let (score, label) = password_strength(password);
    let color = match score {
        0 | 1 => p.danger,
        2 => p.warning,
        _ => p.success,
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let total = (ui.available_width() - 56.0).max(80.0);
        let bar_w = ((total - 12.0) / 4.0).max(12.0);
        for i in 0..4 {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 4.0), Sense::hover());
            let fill = if i < score { color } else { p.border };
            ui.painter().rect_filled(rect, 2.0, fill);
        }
        ui.label(RichText::new(label).size(11.5).color(color));
    });
}

fn modal_header(ui: &mut Ui, title: &str, p: &Palette) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(20.0).strong().color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Close, "关闭", p).clicked() {
                close = true;
            }
        });
    });
    close
}

fn footer_buttons(
    ui: &mut Ui,
    cancel_label: &str,
    save_label: &str,
    kind: ButtonKind,
    p: &Palette,
) -> (bool, bool) {
    let mut cancel = false;
    let mut save = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button_with(ui, save_label, p, kind, Some(112.0), 36.0).clicked() {
                save = true;
            }
            if button_with(ui, cancel_label, p, ButtonKind::Secondary, Some(84.0), 36.0).clicked() {
                cancel = true;
            }
        });
    });
    (cancel, save)
}

pub fn login_editor_ui(
    ui: &mut Ui,
    form: &mut LoginForm,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(520.0);
    let editing = form.id.is_some();
    let mut outcome = ModalOutcome::Keep;
    if modal_header(
        ui,
        if editing {
            "编辑密码"
        } else {
            "新建密码"
        },
        p,
    ) {
        return ModalOutcome::Close;
    }
    ui.add_space(2.0);

    form_row(ui, "名称", p, |ui| {
        text_field(ui, &mut form.title, "例如 GitHub、公司邮箱", false, p);
    });
    form_row(ui, "网站", p, |ui| {
        text_field(ui, &mut form.url, "https://example.com", false, p);
    });
    form_row(ui, "用户名", p, |ui| {
        text_field(ui, &mut form.username, "邮箱或用户名", false, p);
    });

    field_label(ui, "密码", p);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let field_w = (ui.available_width() - 74.0).max(120.0);
        text_field_width(
            ui,
            &mut form.password,
            "密码",
            !form.show_password,
            p,
            field_w,
        );
        if icon_button(
            ui,
            if form.show_password {
                Icon::EyeOff
            } else {
                Icon::Eye
            },
            if form.show_password {
                "隐藏密码"
            } else {
                "显示密码"
            },
            p,
        )
        .clicked()
        {
            form.show_password = !form.show_password;
        }
        if button(ui, "生成", p, ButtonKind::Soft).clicked() {
            form.generator_open = !form.generator_open;
        }
    });

    if form.generator_open {
        ui.add_space(2.0);
        Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(12.0)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 24.0).max(100.0));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("密码生成器")
                            .size(12.5)
                            .strong()
                            .color(p.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if link_button(ui, "收起", p).clicked() {
                            form.generator_open = false;
                        }
                    });
                });
                ui.spacing_mut().slider_width = 260.0;
                ui.add(
                    egui::Slider::new(&mut form.generator.length, 8..=64)
                        .text("长度")
                        .trailing_fill(true),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut form.generator.uppercase, "A-Z");
                    ui.checkbox(&mut form.generator.lowercase, "a-z");
                    ui.checkbox(&mut form.generator.digits, "0-9");
                    ui.checkbox(&mut form.generator.symbols, "!@#");
                });
                ui.horizontal(|ui| {
                    if button(ui, "生成并填入", p, ButtonKind::Soft).clicked() {
                        match generate_password(&form.generator) {
                            Ok(value) => {
                                form.password = value;
                                form.show_password = true;
                                form.generator_open = false;
                                form.error = None;
                            }
                            Err(err) => form.error = Some(err.to_string()),
                        }
                    }
                });
            });
    }

    form_row(ui, "备注", p, |ui| {
        text_area(ui, &mut form.notes, "仅自己可见的备注", 3, p);
    });

    if let Some(error) = &form.error {
        error_banner(ui, error, p);
    }
    ui.add_space(2.0);
    let ctrl_enter = ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
    let (cancel, save) = footer_buttons(ui, "取消", "保存", ButtonKind::Primary, p);
    if cancel {
        outcome = ModalOutcome::Close;
    }
    if save || ctrl_enter {
        if commit_login(app, form) {
            outcome = ModalOutcome::Close;
        }
    }
    outcome
}

pub fn commit_login(app: &mut KeysealApp, form: &mut LoginForm) -> bool {
    if form.title.trim().is_empty() {
        form.error = Some("请输入名称".into());
        return false;
    }
    let existing = form
        .id
        .and_then(|id| app.session.as_ref().and_then(|s| s.vault().get(id)))
        .cloned();
    let editing = existing.is_some();
    let mut item = match existing {
        Some(item) => item,
        None => Item::new_login("", "", "", "", ""),
    };
    if item.login().is_none() {
        form.error = Some("所选项目不是密码条目".into());
        return false;
    }
    item.title = form.title.trim().to_string();
    item.favorite = form.favorite;
    item.notes = form.notes.trim_end().to_string();
    if let Some(login) = item.login_mut() {
        login.username = form.username.trim().to_string();
        login.password = form.password.clone();
        login.url = form.url.trim().to_string();
    }
    item.touch();
    let id = item.id;
    let Some(session) = app.session.as_mut() else {
        form.error = Some("保险库已锁定".into());
        return false;
    };
    session.vault_mut().upsert(item);
    if app.save_session() {
        app.selected = Some(id);
        app.detail = Default::default();
        app.toast_success(if editing {
            "已保存更改"
        } else {
            "已保存密码"
        });
        true
    } else {
        form.error = Some("无法写入保险库文件".into());
        false
    }
}

pub fn passkey_editor_ui(
    ui: &mut Ui,
    form: &mut PasskeyForm,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(520.0);
    let editing = form.id.is_some();
    let mut outcome = ModalOutcome::Keep;
    if modal_header(
        ui,
        if editing {
            "编辑通行密钥"
        } else {
            "新建通行密钥"
        },
        p,
    ) {
        return ModalOutcome::Close;
    }
    ui.add_space(2.0);

    form_row(ui, "名称", p, |ui| {
        text_field(ui, &mut form.title, "例如 GitHub 通行密钥", false, p);
    });
    if editing {
        field_label(ui, "网站标识（Relying Party ID，创建后不可更改）", p);
        Frame::new()
            .fill(p.card)
            .corner_radius(10.0)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 24.0).max(24.0));
                ui.label(
                    RichText::new(&form.rp_id)
                        .size(14.0)
                        .color(p.text_secondary),
                );
            });
    } else {
        form_row(ui, "网站标识（Relying Party ID）", p, |ui| {
            text_field(ui, &mut form.rp_id, "例如 github.com", false, p);
        });
    }
    form_row(ui, "网站显示名称", p, |ui| {
        text_field(ui, &mut form.rp_name, "例如 GitHub", false, p);
    });
    form_row(ui, "用户名", p, |ui| {
        text_field(ui, &mut form.user_name, "账号名称或邮箱", false, p);
    });
    form_row(ui, "显示名称（可选）", p, |ui| {
        text_field(ui, &mut form.user_display_name, "例如 Alice", false, p);
    });

    if !editing {
        ui.add_space(2.0);
        Frame::new()
            .fill(p.card)
            .corner_radius(12.0)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 24.0).max(100.0));
                option_row(
                    ui,
                    "可发现凭据（Discoverable）",
                    "凭据 ID 与用户信息保存在密钥本身，可免用户名登录",
                    &mut form.discoverable,
                    p,
                );
                option_row(
                    ui,
                    "允许云备份（Backup Eligible）",
                    "标记为可同步到用户的密码管理器（是否同步由系统决定）",
                    &mut form.backup_eligible,
                    p,
                );
            });
    }

    form_row(ui, "备注", p, |ui| {
        text_area(ui, &mut form.notes, "仅自己可见的备注", 2, p);
    });

    if let Some(error) = &form.error {
        error_banner(ui, error, p);
    }
    let ctrl_enter = ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
    let (cancel, save) = footer_buttons(
        ui,
        "取消",
        if editing { "保存" } else { "生成并保存" },
        ButtonKind::Primary,
        p,
    );
    if cancel {
        outcome = ModalOutcome::Close;
    }
    if save || ctrl_enter {
        if commit_passkey(app, form) {
            outcome = ModalOutcome::Close;
        }
    }
    outcome
}

fn option_row(ui: &mut Ui, title: &str, desc: &str, value: &mut bool, p: &Palette) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 56.0).max(80.0));
            ui.label(RichText::new(title).size(13.0).color(p.text));
            ui.label(RichText::new(desc).size(11.5).color(p.text_secondary));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            toggle(ui, value, p);
        });
    });
}

pub fn commit_passkey(app: &mut KeysealApp, form: &mut PasskeyForm) -> bool {
    if form.user_name.trim().is_empty() {
        form.error = Some("请输入用户名".into());
        return false;
    }
    let editing = form.id.is_some();
    let mut item = if let Some(existing) = form.existing.clone() {
        let mut passkey = existing;
        passkey.rp_name = if form.rp_name.trim().is_empty() {
            passkey.rp_id.clone()
        } else {
            form.rp_name.trim().to_string()
        };
        passkey.user_name = form.user_name.trim().to_string();
        passkey.user_display_name = if form.user_display_name.trim().is_empty() {
            passkey.user_name.clone()
        } else {
            form.user_display_name.trim().to_string()
        };
        if let Err(err) = passkey.validate() {
            form.error = Some(err.to_string());
            return false;
        }
        let mut item = form
            .id
            .and_then(|id| app.session.as_ref().and_then(|s| s.vault().get(id)))
            .cloned()
            .unwrap_or_else(|| Item::new_passkey("", "", passkey.clone()));
        item.title = if form.title.trim().is_empty() {
            passkey.rp_name.clone()
        } else {
            form.title.trim().to_string()
        };
        item.favorite = form.favorite;
        item.notes = form.notes.trim_end().to_string();
        item.data = keyseal_core::ItemData::Passkey(passkey);
        item
    } else {
        let passkey = match PasskeyData::generate(
            &form.rp_id,
            &form.rp_name,
            &form.user_name,
            &form.user_display_name,
            form.discoverable,
            form.backup_eligible,
        ) {
            Ok(passkey) => passkey,
            Err(err) => {
                form.error = Some(err.to_string());
                return false;
            }
        };
        let mut item = Item::new_passkey(&form.title, &form.notes, passkey);
        item.favorite = form.favorite;
        item
    };
    item.touch();
    let id = item.id;
    let Some(session) = app.session.as_mut() else {
        form.error = Some("保险库已锁定".into());
        return false;
    };
    session.vault_mut().upsert(item);
    if app.save_session() {
        app.selected = Some(id);
        app.detail = Default::default();
        app.toast_success(if editing {
            "已保存通行密钥更改"
        } else {
            "已生成并保存通行密钥"
        });
        true
    } else {
        form.error = Some("无法写入保险库文件".into());
        false
    }
}

pub fn note_editor_ui(
    ui: &mut Ui,
    form: &mut NoteForm,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(520.0);
    let editing = form.id.is_some();
    let mut outcome = ModalOutcome::Keep;
    if modal_header(
        ui,
        if editing {
            "编辑安全笔记"
        } else {
            "新建安全笔记"
        },
        p,
    ) {
        return ModalOutcome::Close;
    }
    ui.add_space(2.0);
    form_row(ui, "名称", p, |ui| {
        text_field(ui, &mut form.title, "例如 恢复码、软件许可证", false, p);
    });
    form_row(ui, "内容", p, |ui| {
        text_area(ui, &mut form.content, "笔记内容会随保险库一起加密", 10, p);
    });
    if let Some(error) = &form.error {
        error_banner(ui, error, p);
    }
    let ctrl_enter = ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
    let (cancel, save) = footer_buttons(ui, "取消", "保存", ButtonKind::Primary, p);
    if cancel {
        outcome = ModalOutcome::Close;
    }
    if save || ctrl_enter {
        if commit_note(app, form) {
            outcome = ModalOutcome::Close;
        }
    }
    outcome
}

pub fn commit_note(app: &mut KeysealApp, form: &mut NoteForm) -> bool {
    if form.title.trim().is_empty() {
        form.error = Some("请输入名称".into());
        return false;
    }
    let editing = form.id.is_some();
    let mut item = form
        .id
        .and_then(|id| app.session.as_ref().and_then(|s| s.vault().get(id)))
        .cloned()
        .unwrap_or_else(|| Item::new_note("", ""));
    if item.note().is_none() {
        form.error = Some("所选项目不是安全笔记".into());
        return false;
    }
    item.title = form.title.trim().to_string();
    item.favorite = form.favorite;
    if let Some(note) = item.note_mut() {
        note.content = form.content.clone();
    }
    item.touch();
    let id = item.id;
    let Some(session) = app.session.as_mut() else {
        form.error = Some("保险库已锁定".into());
        return false;
    };
    session.vault_mut().upsert(item);
    if app.save_session() {
        app.selected = Some(id);
        app.detail = Default::default();
        app.toast_success(if editing {
            "已保存更改"
        } else {
            "已保存安全笔记"
        });
        true
    } else {
        form.error = Some("无法写入保险库文件".into());
        false
    }
}

pub fn totp_editor_ui(
    ui: &mut Ui,
    ctx: &Context,
    form: &mut TotpForm,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    let max_h = (ctx.content_rect().height() - 240.0).clamp(280.0, 560.0);
    ui.set_width(560.0);
    ui.set_min_height(max_h + 96.0);
    let title = match (form.target, form.editing) {
        (TotpTarget::NewLogin, _) => "添加验证码",
        (TotpTarget::Existing(_), true) => "编辑验证码",
        (TotpTarget::Existing(_), false) => "添加验证码",
    };
    if modal_header(ui, title, p) {
        return ModalOutcome::Close;
    }
    ui.add_space(2.0);
    ScrollArea::vertical()
        .max_height(max_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_width(560.0);

            if matches!(form.target, TotpTarget::NewLogin) {
                form_row(ui, "名称（可选）", p, |ui| {
                    text_field(ui, &mut form.new_title, "默认使用签发方与账号", false, p);
                });
            }

            Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12.0)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 28.0).max(100.0));
                    ui.label(
                        RichText::new("扫描 / 导入二维码")
                            .size(13.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new("选择网站保存的二维码图片，或先截图再点“从剪贴板识别”。也可以直接粘贴 otpauth:// 链接。")
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        if button(ui, "选择二维码图片…", p, ButtonKind::Soft).clicked() {
                            scan_qr_file(form);
                        }
                        if button(ui, "从剪贴板识别", p, ButtonKind::Soft).clicked() {
                            scan_qr_clipboard(form);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let w = (ui.available_width() - 90.0).max(120.0);
                        text_field_width(
                            ui,
                            &mut form.uri_input,
                            "otpauth://totp/...",
                            false,
                            p,
                            w,
                        );
                        if button(ui, "解析链接", p, ButtonKind::Secondary).clicked() {
                            match TotpConfig::from_otpauth_uri(&form.uri_input) {
                                Ok(config) => form.apply_config(&config, "已解析 otpauth 链接"),
                                Err(err) => form.error = Some(err.to_string()),
                            }
                        }
                    });
                });

            if let Some(info) = &form.info {
                info_banner(ui, info, p);
            }

            ui.add_space(2.0);
            ui.columns(2, |cols| {
                form_row(&mut cols[0], "签发方", p, |ui| {
                    text_field(ui, &mut form.issuer, "例如 GitHub", false, p);
                });
                form_row(&mut cols[1], "账号", p, |ui| {
                    text_field(ui, &mut form.account, "邮箱或用户名", false, p);
                });
            });

            field_label(ui, "密钥（Base32）", p);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let w = (ui.available_width() - 36.0).max(120.0);
                text_field_width(ui, &mut form.secret, "JBSWY3DPEHPK3PXP", !form.show_secret, p, w);
                if icon_button(
                    ui,
                    if form.show_secret {
                        Icon::EyeOff
                    } else {
                        Icon::Eye
                    },
                    if form.show_secret {
                        "隐藏密钥"
                    } else {
                        "显示密钥"
                    },
                    p,
                )
                .clicked()
                {
                    form.show_secret = !form.show_secret;
                }
            });

            ui.columns(3, |cols| {
                let col_widths = [
                    cols[0].available_width(),
                    cols[1].available_width(),
                    cols[2].available_width(),
                ];
                form_row(&mut cols[0], "哈希算法", p, |ui| {
                    ComboBox::from_id_salt("totp-algorithm")
                        .width(col_widths[0])
                        .selected_text(form.algorithm.as_str())
                        .show_ui(ui, |ui| {
                            for algorithm in TotpAlgorithm::ALL {
                                ui.selectable_value(
                                    &mut form.algorithm,
                                    algorithm,
                                    algorithm.as_str(),
                                );
                            }
                        });
                });
                form_row(&mut cols[1], "位数", p, |ui| {
                    ComboBox::from_id_salt("totp-digits")
                        .width(col_widths[1])
                        .selected_text(format!("{} 位", form.digits))
                        .show_ui(ui, |ui| {
                            for digits in [6u8, 7, 8] {
                                ui.selectable_value(
                                    &mut form.digits,
                                    digits,
                                    format!("{digits} 位"),
                                );
                            }
                        });
                });
                form_row(&mut cols[2], "刷新周期", p, |ui| {
                    let mut periods = vec![15u64, 30, 60, 120];
                    if !periods.contains(&form.period) {
                        periods.push(form.period);
                        periods.sort_unstable();
                    }
                    ComboBox::from_id_salt("totp-period")
                        .width(col_widths[2])
                        .selected_text(format!("{} 秒", form.period))
                        .show_ui(ui, |ui| {
                            for period in &periods {
                                let label = match *period {
                                    30 => "30 秒（标准）".to_string(),
                                    60 => "60 秒".to_string(),
                                    other => format!("{other} 秒"),
                                };
                                ui.selectable_value(&mut form.period, *period, label);
                            }
                        });
                });
            });

            field_label(ui, "恢复码（可选，每行一个）", p);
            ui.horizontal(|ui| {
                if button(ui, "生成 10 个备用码", p, ButtonKind::Soft).clicked() {
                    form.recovery_text = generate_recovery_codes(10).join("\n");
                    form.error = None;
                }
                ui.label(
                    RichText::new("也可以直接粘贴网站提供的恢复码")
                        .size(11.5)
                        .color(p.text_tertiary),
                );
            });
            text_area(
                ui,
                &mut form.recovery_text,
                "每行一个恢复码，例如 ABCD-EFGH\n生成会替换当前文本",
                4,
                p,
            );

            if let Some(error) = &form.error {
                error_banner(ui, error, p);
            }
        });

    let ctrl_enter = ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
    let save_label = if form.editing {
        "保存"
    } else {
        "添加验证码"
    };
    let (cancel, save) = footer_buttons(ui, "取消", save_label, ButtonKind::Primary, p);
    if cancel {
        return ModalOutcome::Close;
    }
    if (save || ctrl_enter) && commit_totp(app, form) {
        return ModalOutcome::Close;
    }
    ModalOutcome::Keep
}

fn scan_qr_file(form: &mut TotpForm) {
    let Some(path) = rfd::FileDialog::new()
        .set_title("选择 TOTP 二维码图片")
        .add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
        .pick_file()
    else {
        return;
    };
    match totp_from_qr_image(&path) {
        Ok(config) => form.apply_config(&config, "已识别二维码图片"),
        Err(err) => form.error = Some(err.to_string()),
    }
}

fn scan_qr_clipboard(form: &mut TotpForm) {
    match arboard::Clipboard::new() {
        Ok(mut clipboard) => match clipboard.get_image() {
            Ok(image) => match totp_from_qr_rgba(image.width, image.height, &image.bytes) {
                Ok(config) => form.apply_config(&config, "已识别剪贴板图片中的二维码"),
                Err(err) => form.error = Some(err.to_string()),
            },
            Err(_) => {
                form.error = Some(
                    "剪贴板里没有图片。请先截图包含二维码的区域，再点击“从剪贴板识别”。".into(),
                )
            }
        },
        Err(_) => form.error = Some("无法访问系统剪贴板".into()),
    }
}

fn parse_recovery_codes(text: &str) -> Result<Vec<String>, String> {
    let mut codes = Vec::new();
    for line in text.lines() {
        let code = line.trim();
        if code.is_empty() {
            continue;
        }
        if code.chars().count() > 128 {
            return Err("单条恢复码过长".into());
        }
        if !codes.iter().any(|existing| existing == code) {
            codes.push(code.to_string());
        }
    }
    if codes.len() > 100 {
        return Err("恢复码数量不能超过 100 条".into());
    }
    Ok(codes)
}

pub fn commit_totp(app: &mut KeysealApp, form: &mut TotpForm) -> bool {
    if form.issuer.trim().is_empty() && form.account.trim().is_empty() {
        form.error = Some("请至少填写签发方或账号".into());
        return false;
    }
    let codes = match parse_recovery_codes(&form.recovery_text) {
        Ok(codes) => codes,
        Err(err) => {
            form.error = Some(err);
            return false;
        }
    };
    let mut config = match TotpConfig::new(
        &form.issuer,
        &form.account,
        &form.secret,
        form.algorithm,
        form.digits,
        form.period,
    ) {
        Ok(config) => config,
        Err(err) => {
            form.error = Some(err.to_string());
            return false;
        }
    };
    config.recovery_codes = codes;

    let result = match form.target {
        TotpTarget::Existing(id) => {
            let Some(mut item) = app
                .session
                .as_ref()
                .and_then(|session| session.vault().get(id).cloned())
            else {
                form.error = Some("找不到要编辑的项目".into());
                return false;
            };
            let Some(login) = item.login_mut() else {
                form.error = Some("只有密码条目可以保存验证码".into());
                return false;
            };
            login.totp = Some(config);
            item.touch();
            item
        }
        TotpTarget::NewLogin => {
            let title = if form.new_title.trim().is_empty() {
                config.suggested_title()
            } else {
                form.new_title.trim().to_string()
            };
            let mut item = Item::new_login(title, config.account.clone(), "", "", "");
            if let Some(login) = item.login_mut() {
                login.totp = Some(config);
            }
            item
        }
    };
    let id = result.id;
    let Some(session) = app.session.as_mut() else {
        form.error = Some("保险库已锁定".into());
        return false;
    };
    session.vault_mut().upsert(result);
    if app.save_session() {
        app.selected = Some(id);
        app.detail = Default::default();
        app.toast_success(if form.editing {
            "已保存验证码设置"
        } else if matches!(form.target, TotpTarget::NewLogin) {
            "已添加验证码"
        } else {
            "已添加验证码"
        });
        true
    } else {
        form.error = Some("无法写入保险库文件".into());
        false
    }
}

pub fn password_generator_ui(
    ui: &mut Ui,
    form: &mut PasswordGeneratorForm,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(460.0);
    if modal_header(ui, "密码生成器", p) {
        return ModalOutcome::Close;
    }
    ui.add_space(2.0);
    let previous = form.options;
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 24.0).max(100.0));
            ui.add(
                TextEdit::singleline(&mut form.value)
                    .font(egui::FontId::monospace(16.0))
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .text_color(p.text),
            );
        });
    strength_meter(ui, &form.value, p);
    ui.spacing_mut().slider_width = 260.0;
    ui.add(
        egui::Slider::new(&mut form.options.length, 8..=64)
            .text("长度")
            .trailing_fill(true),
    );
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut form.options.uppercase, "大写字母 A-Z");
        ui.checkbox(&mut form.options.lowercase, "小写字母 a-z");
        ui.checkbox(&mut form.options.digits, "数字 0-9");
        ui.checkbox(&mut form.options.symbols, "符号 !@#");
    });
    if form.options != previous {
        form.regenerate();
    }
    if let Some(error) = &form.error {
        error_banner(ui, error, p);
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if button(ui, "重新生成", p, ButtonKind::Secondary).clicked() {
            form.regenerate();
        }
        if button(ui, "复制密码", p, ButtonKind::Primary).clicked() {
            if !form.value.is_empty() {
                app.copy_to_clipboard(ui.ctx(), &form.value, "密码");
            }
        }
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button_with(ui, "关闭", p, ButtonKind::Secondary, Some(84.0), 36.0).clicked() {
                return ModalOutcome::Close;
            }
            ModalOutcome::Keep
        })
        .inner
    })
    .inner
}

pub fn settings_ui(
    ui: &mut Ui,
    ctx: &Context,
    form: &mut SettingsForm,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    let max_h = (ctx.content_rect().height() - 240.0).clamp(280.0, 580.0);
    ui.set_width(560.0);
    ui.set_min_height(max_h + 96.0);
    if modal_header(ui, "设置", p) {
        return ModalOutcome::Close;
    }
    ui.add_space(2.0);
    ScrollArea::vertical()
        .max_height(max_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_width(560.0);

            section_label(ui, "外观", p);
            ui.horizontal(|ui| {
                for pref in [ThemePref::System, ThemePref::Light, ThemePref::Dark] {
                    let kind = if form.theme == pref {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    };
                    if button_with(ui, pref.label(), p, kind, Some(106.0), 34.0).clicked() {
                        form.theme = pref;
                        theme::apply_theme(ctx, pref);
                    }
                }
            });
            ui.add_space(8.0);

            section_label(ui, "安全", p);
            Frame::new()
                .fill(p.card)
                .corner_radius(12.0)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 28.0).max(100.0));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("自动锁定").size(13.0).color(p.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = auto_lock_label(form.auto_lock_minutes);
                            ComboBox::from_id_salt("settings-auto-lock")
                                .width(140.0)
                                .selected_text(label)
                                .show_ui(ui, |ui| {
                                    for (value, text) in [
                                        (1u32, "1 分钟"),
                                        (5, "5 分钟"),
                                        (15, "15 分钟"),
                                        (30, "30 分钟"),
                                        (60, "1 小时"),
                                        (0, "从不"),
                                    ] {
                                        ui.selectable_value(
                                            &mut form.auto_lock_minutes,
                                            value,
                                            text,
                                        );
                                    }
                                });
                        });
                    });
                    ui.label(
                        RichText::new("闲置超过设定时间后自动锁定保险库并清除内存中的密钥。")
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("剪贴板自动清除").size(13.0).color(p.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = clipboard_label(form.clipboard_clear_seconds);
                            ComboBox::from_id_salt("settings-clipboard-clear")
                                .width(140.0)
                                .selected_text(label)
                                .show_ui(ui, |ui| {
                                    for (value, text) in [
                                        (15u32, "15 秒"),
                                        (30, "30 秒"),
                                        (60, "60 秒"),
                                        (120, "120 秒"),
                                        (0, "从不"),
                                    ] {
                                        ui.selectable_value(
                                            &mut form.clipboard_clear_seconds,
                                            value,
                                            text,
                                        );
                                    }
                                });
                        });
                    });
                    ui.label(
                        RichText::new(
                            "复制密码、验证码或恢复码后，若剪贴板内容未被替换，将在到期后清空。",
                        )
                        .size(11.5)
                        .color(p.text_secondary),
                    );
                });
            ui.add_space(8.0);

            section_label(ui, "更改主密码", p);
            Frame::new()
                .fill(p.card)
                .corner_radius(12.0)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 28.0).max(100.0));
                    form_row(ui, "当前主密码", p, |ui| {
                        text_field(ui, &mut form.current_pw, "当前主密码", true, p);
                    });
                    form_row(ui, "新主密码（至少 8 个字符）", p, |ui| {
                        text_field(ui, &mut form.new_pw, "新主密码", !form.show_pw, p);
                    });
                    form_row(ui, "确认新主密码", p, |ui| {
                        text_field(
                            ui,
                            &mut form.confirm_pw,
                            "再次输入新主密码",
                            !form.show_pw,
                            p,
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut form.show_pw,
                            RichText::new("显示新密码").color(p.text_secondary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(ui, "更新主密码", p, ButtonKind::Secondary).clicked() {
                                form.pw_error = None;
                                form.pw_success = None;
                                if form.new_pw.chars().count() < 8 {
                                    form.pw_error = Some("新主密码至少需要 8 个字符".into());
                                } else if form.new_pw != form.confirm_pw {
                                    form.pw_error = Some("两次输入的新主密码不一致".into());
                                } else {
                                    match app.session.as_mut() {
                                        Some(session) => match session
                                            .change_master_password(&form.current_pw, &form.new_pw)
                                        {
                                            Ok(()) => {
                                                form.current_pw.zeroize();
                                                form.new_pw.zeroize();
                                                form.confirm_pw.zeroize();
                                                form.pw_success = Some(
                                                    "主密码已更新，保险库已使用新密钥重新加密。"
                                                        .into(),
                                                );
                                                app.toast_success("主密码已更新");
                                            }
                                            Err(err) => form.pw_error = Some(err.to_string()),
                                        },
                                        None => form.pw_error = Some("保险库尚未解锁".into()),
                                    }
                                }
                            }
                        });
                    });
                    if let Some(error) = &form.pw_error {
                        error_banner(ui, error, p);
                    }
                    if let Some(success) = &form.pw_success {
                        success_banner(ui, success, p);
                    }
                });
            ui.add_space(8.0);

            section_label(ui, "保险库", p);
            Frame::new()
                .fill(p.card)
                .corner_radius(12.0)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 28.0).max(100.0));
                    if let Some(session) = app.session.as_ref() {
                        ui.label(
                            RichText::new(format!("文件位置：{}", session.path().display()))
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(format!(
                                "共 {} 个项目 · Argon2id（{} MiB / {} 轮）· XChaCha20-Poly1305",
                                session.vault().items.len(),
                                session.kdf().m_cost_kib / 1024,
                                session.kdf().t_cost
                            ))
                            .size(11.5)
                            .color(p.text_tertiary),
                        );
                    }
                    ui.add_space(4.0);
                    if button(ui, "导出保险库文件…", p, ButtonKind::Secondary).clicked() {
                        export_vault_dialog(app, form);
                    }
                    ui.label(
                        RichText::new("导出的文件仍由当前主密码加密，可在另一台电脑的解锁界面通过「导入保险库…」使用相同主密码解锁。")
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                });
            ui.add_space(8.0);

            section_label(ui, "关于", p);
            ui.label(
                RichText::new("Keyseal 0.1.0 · Rust + egui · 跨平台桌面客户端")
                    .size(12.5)
                    .color(p.text_secondary),
            );
            ui.label(
                RichText::new("所有数据仅保存在本机；应用不包含网络同步功能。")
                    .size(11.5)
                    .color(p.text_tertiary),
            );
        });

    if let Some(error) = &form.error {
        error_banner(ui, error, p);
    }
    let (cancel, save) = footer_buttons(ui, "关闭", "保存设置", ButtonKind::Primary, p);
    if cancel {
        return ModalOutcome::Close;
    }
    if save {
        let mut ok = true;
        if let Some(session) = app.session.as_mut() {
            session.vault_mut().settings.auto_lock_minutes = form.auto_lock_minutes;
            session.vault_mut().settings.clipboard_clear_seconds = form.clipboard_clear_seconds;
        }
        if !app.save_session() {
            form.error = Some("无法写入保险库文件".into());
            ok = false;
        }
        if ok {
            app.prefs.theme = form.theme;
            if let Err(err) = app.prefs.save() {
                form.error = Some(format!("无法保存界面偏好：{err}"));
                ok = false;
            }
        }
        if ok {
            theme::apply_theme(ctx, form.theme);
            app.toast_success("设置已保存");
            return ModalOutcome::Close;
        }
    }
    ModalOutcome::Keep
}

fn auto_lock_label(minutes: u32) -> String {
    match minutes {
        0 => "从不".into(),
        60 => "1 小时".into(),
        other => format!("{other} 分钟"),
    }
}

fn clipboard_label(seconds: u32) -> String {
    match seconds {
        0 => "从不".into(),
        other => format!("{other} 秒"),
    }
}

fn export_vault_dialog(app: &mut KeysealApp, form: &mut SettingsForm) {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M");
    let Some(destination) = rfd::FileDialog::new()
        .set_title("导出保险库文件")
        .set_file_name(format!("keyseal-{stamp}.keyseal"))
        .add_filter("Keyseal 保险库", &["keyseal"])
        .save_file()
    else {
        return;
    };
    let Some(session) = app.session.as_mut() else {
        form.error = Some("保险库尚未解锁".into());
        return;
    };
    match session.export_vault_file(&destination) {
        Ok(()) => {
            app.toast_success("已导出保险库文件，可在其他电脑导入并用相同主密码解锁");
            form.error = None;
        }
        Err(err) => form.error = Some(format!("导出失败：{err}")),
    }
}

pub fn totp_qr_ui(
    ui: &mut Ui,
    title: &str,
    uri: &str,
    matrix: &QrMatrix,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(380.0);
    let mut outcome = ModalOutcome::Keep;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(18.0).strong().color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Close, "关闭", p).clicked() {
                outcome = ModalOutcome::Close;
            }
        });
    });
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("用手机验证器扫码，即可在另一台设备上生成相同的验证码。")
                .size(12.0)
                .color(p.text_secondary),
        );
        ui.add_space(6.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(300.0, 300.0), Sense::hover());
        paint_qr(ui.painter(), rect, matrix);
        ui.add_space(6.0);
        if button(ui, "复制 otpauth 链接", p, ButtonKind::Secondary).clicked() {
            app.copy_to_clipboard(ui.ctx(), uri, "验证码绑定链接");
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button_with(ui, "关闭", p, ButtonKind::Secondary, Some(84.0), 36.0).clicked() {
                outcome = ModalOutcome::Close;
            }
        });
    });
    outcome
}

pub fn confirm_delete_ui(
    ui: &mut Ui,
    id: Uuid,
    title: &str,
    kind: ItemKind,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(420.0);
    let mut outcome = ModalOutcome::Keep;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::hover());
        paint_badge(ui.painter(), rect, Icon::Warning, p.danger);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new("删除这个项目？")
                    .size(18.0)
                    .strong()
                    .color(p.text),
            );
            ui.label(
                RichText::new(format!("{} · {}", kind_label(kind), title))
                    .size(12.5)
                    .color(p.text_secondary),
            );
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "删除后无法恢复。如果这是唯一保存该密码、验证码或通行密钥的地方，请先确认已有备份。",
        )
        .size(12.5)
        .color(p.text_secondary),
    );
    let (cancel, delete) = footer_buttons(ui, "取消", "删除", ButtonKind::Danger, p);
    if cancel {
        outcome = ModalOutcome::Close;
    }
    if delete {
        if let Some(session) = app.session.as_mut() {
            session.vault_mut().remove(id);
        }
        if app.save_session() {
            app.selected = None;
            app.detail = Default::default();
            app.toast_success("已删除项目");
            outcome = ModalOutcome::Close;
        }
    }
    outcome
}

pub fn confirm_import_vault_ui(
    ui: &mut Ui,
    source: &Path,
    destination: &Path,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(500.0);
    let mut outcome = ModalOutcome::Keep;
    let source_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("所选文件");
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::hover());
        paint_badge(ui.painter(), rect, Icon::Warning, p.warning);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new("导入保险库？")
                    .size(18.0)
                    .strong()
                    .color(p.text),
            );
            ui.label(
                RichText::new(source_name)
                    .size(12.5)
                    .color(p.text_secondary),
            );
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "当前保险库位置已存在文件，导入会覆盖它。原保险库不会被自动备份，请先确认已经导出过备份。",
        )
        .size(12.5)
        .color(p.text_secondary),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(format!("来源：{}", source.display()))
            .size(11.5)
            .color(p.text_tertiary),
    );
    ui.label(
        RichText::new(format!("目标：{}", destination.display()))
            .size(11.5)
            .color(p.text_tertiary),
    );
    let (cancel, confirm) = footer_buttons(ui, "取消", "覆盖并导入", ButtonKind::Danger, p);
    if cancel {
        outcome = ModalOutcome::Close;
    }
    if confirm {
        match import_vault_file(source, destination) {
            Ok(()) => {
                app.finish_import(destination.to_path_buf());
                app.toast_success("保险库已导入，请输入原主密码解锁");
            }
            Err(err) => app.toast_error(format!("导入失败：{err}")),
        }
        outcome = ModalOutcome::Close;
    }
    outcome
}

pub fn confirm_export_ui(
    ui: &mut Ui,
    id: Uuid,
    title: &str,
    rp_id: &str,
    app: &mut KeysealApp,
    p: &Palette,
) -> ModalOutcome {
    ui.set_width(460.0);
    let mut outcome = ModalOutcome::Keep;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::hover());
        paint_badge(ui.painter(), rect, Icon::Warning, p.warning);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new("导出通行密钥？")
                    .size(18.0)
                    .strong()
                    .color(p.text),
            );
            ui.label(
                RichText::new(format!("{title} · {rp_id}"))
                    .size(12.5)
                    .color(p.text_secondary),
            );
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new("导出的 .passkey.json 文件包含未加密的 P-256 私钥。任何拿到该文件的人都可以冒充此通行密钥。请只保存到安全位置，用完及时删除。")
            .size(12.5)
            .color(p.text_secondary),
    );
    let (cancel, confirm) = footer_buttons(ui, "取消", "继续导出", ButtonKind::Danger, p);
    if cancel {
        outcome = ModalOutcome::Close;
    }
    if confirm {
        let Some(item) = app
            .session
            .as_ref()
            .and_then(|session| session.vault().get(id))
            .cloned()
        else {
            app.toast_error("找不到要导出的通行密钥");
            return ModalOutcome::Close;
        };
        let Some(passkey) = item.passkey() else {
            app.toast_error("所选项目不是通行密钥");
            return ModalOutcome::Close;
        };
        let bundle = match passkey.export_bundle() {
            Ok(bundle) => bundle,
            Err(err) => {
                app.toast_error(format!("导出失败：{err}"));
                return ModalOutcome::Close;
            }
        };
        let safe_name = passkey
            .rp_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();
        let Some(destination) = rfd::FileDialog::new()
            .set_title("导出通行密钥")
            .set_file_name(format!("{safe_name}.passkey.json"))
            .add_filter("Passkey 导出文件", &["json"])
            .save_file()
        else {
            return ModalOutcome::Keep;
        };
        match fs::write(&destination, bundle) {
            Ok(()) => {
                app.toast_success("已导出通行密钥文件");
                outcome = ModalOutcome::Close;
            }
            Err(err) => {
                app.toast_error(format!("写入文件失败：{err}"));
                outcome = ModalOutcome::Close;
            }
        }
    }
    outcome
}

pub fn add_menu_ui(ui: &mut Ui, app: &mut KeysealApp, p: &Palette) -> ModalOutcome {
    ui.set_width(430.0);
    if modal_header(ui, "新建项目", p) {
        return ModalOutcome::Close;
    }
    ui.add_space(2.0);
    let options = [
        (
            Icon::Globe,
            p.accent,
            "密码",
            "保存网站或 App 的用户名、密码与双重验证",
            MenuAction::NewLogin,
        ),
        (
            Icon::Clock,
            p.purple,
            "验证码（TOTP）",
            "扫描二维码绑定，自动生成 6 位验证码并保存恢复码",
            MenuAction::NewTotp,
        ),
        (
            Icon::Passkey,
            p.success,
            "通行密钥（Passkey）",
            "生成真实的 ES256 WebAuthn 凭据并加密保存",
            MenuAction::NewPasskey,
        ),
        (
            Icon::Note,
            p.warning,
            "安全笔记",
            "加密保存恢复代码、许可证或其他私密文本",
            MenuAction::NewNote,
        ),
    ];
    for (icon, color, title, subtitle, action) in options {
        if menu_option(ui, icon, color, title, subtitle, p) {
            app.modal = Some(match action {
                MenuAction::NewLogin => Modal::LoginEditor(LoginForm::new()),
                MenuAction::NewTotp => Modal::TotpEditor(TotpForm::for_new_login()),
                MenuAction::NewPasskey => Modal::PasskeyEditor(PasskeyForm::new()),
                MenuAction::NewNote => Modal::NoteEditor(NoteForm::new()),
            });
            return ModalOutcome::Replaced;
        }
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if link_button(ui, "导入通行密钥文件…", p).clicked() {
            if import_passkey_file(app) {
                return ModalOutcome::Close;
            }
        }
        if link_button(ui, "打开密码生成器", p).clicked() {
            app.modal = Some(Modal::PasswordGenerator(PasswordGeneratorForm::new()));
            return ModalOutcome::Replaced;
        }
        ModalOutcome::Keep
    })
    .inner
}

enum MenuAction {
    NewLogin,
    NewTotp,
    NewPasskey,
    NewNote,
}

fn menu_option(
    ui: &mut Ui,
    icon: Icon,
    color: Color32,
    title: &str,
    subtitle: &str,
    p: &Palette,
) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 64.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter();
    let hovered = response.hovered();
    painter.rect_filled(rect, 12.0, if hovered { p.card_alt } else { p.card });
    let badge =
        egui::Rect::from_min_size(rect.min + egui::vec2(14.0, 14.0), egui::vec2(36.0, 36.0));
    paint_badge(painter, badge, icon, color);
    crate::widgets::paint_text(
        painter,
        rect.min + egui::vec2(62.0, 11.0),
        width - 92.0,
        title,
        egui::FontId::proportional(14.0),
        p.text,
    );
    crate::widgets::paint_text(
        painter,
        rect.min + egui::vec2(62.0, 33.0),
        width - 92.0,
        subtitle,
        egui::FontId::proportional(11.5),
        p.text_secondary,
    );
    crate::widgets::paint_icon(
        painter,
        egui::pos2(rect.right() - 20.0, rect.center().y),
        15.0,
        Icon::ChevronRight,
        if hovered { p.accent } else { p.text_tertiary },
        false,
    );
    response.clicked()
}

pub fn import_passkey_file(app: &mut KeysealApp) -> bool {
    let Some(path) = rfd::FileDialog::new()
        .set_title("导入通行密钥文件")
        .add_filter("Passkey 导出文件", &["json"])
        .pick_file()
    else {
        return false;
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) => {
            app.toast_error(format!("无法读取文件：{err}"));
            return false;
        }
    };
    let passkey = match PasskeyData::import_bundle(&text) {
        Ok(passkey) => passkey,
        Err(err) => {
            app.toast_error(err.to_string());
            return false;
        }
    };
    if app.session.as_ref().is_some_and(|s| {
        s.vault()
            .credential_id_exists(&passkey.credential_id_b64, None)
    }) {
        app.toast_error("该通行密钥已存在于保险库中");
        return false;
    }
    let title = passkey.rp_name.clone();
    let item = Item::new_passkey(&title, "", passkey);
    let id = item.id;
    let Some(session) = app.session.as_mut() else {
        app.toast_error("保险库已锁定");
        return false;
    };
    session.vault_mut().upsert(item);
    if app.save_session() {
        app.selected = Some(id);
        app.detail = Default::default();
        app.toast_success("已导入通行密钥");
        true
    } else {
        false
    }
}

pub fn kind_label(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Login => "密码",
        ItemKind::Passkey => "通行密钥",
        ItemKind::SecureNote => "安全笔记",
    }
}
