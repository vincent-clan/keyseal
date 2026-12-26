use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Theme,
    ThemePreference, Visuals,
};
use keyseal_core::storage;
use serde::{Deserialize, Serialize};

const NOTO_SANS_SC: &[u8] = include_bytes!("../../../assets/fonts/NotoSansSC-Regular.otf");

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePref {
    pub fn to_egui(self) -> ThemePreference {
        match self {
            Self::System => ThemePreference::System,
            Self::Light => ThemePreference::Light,
            Self::Dark => ThemePreference::Dark,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => crate::i18n::tr("跟随系统"),
            Self::Light => crate::i18n::tr("浅色"),
            Self::Dark => crate::i18n::tr("深色"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPrefs {
    #[serde(default)]
    pub theme: ThemePref,
    #[serde(default)]
    pub language: crate::i18n::LanguagePref,
    #[serde(default)]
    pub update_channel: UpdateChannel,
    #[serde(default)]
    pub last_vault_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

impl UpdateChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stable => crate::i18n::tr("稳定版"),
            Self::Beta => crate::i18n::tr("测试版"),
        }
    }
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            theme: ThemePref::System,
            language: crate::i18n::LanguagePref::Zh,
            update_channel: UpdateChannel::Stable,
            last_vault_path: None,
        }
    }
}

impl AppPrefs {
    pub fn load() -> Self {
        let Ok(bytes) = fs::read(storage::config_path()) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = storage::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        fs::write(path, bytes)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub list_bg: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub input_bg: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub danger_hover: Color32,
    pub danger_soft: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub purple: Color32,
    pub purple_soft: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub overlay: Color32,
    pub shadow: Color32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: rgb(22, 22, 24),
                sidebar: rgb(28, 28, 31),
                list_bg: rgb(25, 25, 27),
                card: rgb(36, 36, 40),
                card_alt: rgb(44, 44, 49),
                input_bg: rgb(36, 36, 40),
                border: rgb(54, 54, 60),
                separator: rgb(44, 44, 49),
                text: rgb(245, 245, 247),
                text_secondary: rgb(166, 166, 172),
                text_tertiary: rgb(112, 112, 119),
                accent: rgb(10, 132, 255),
                accent_hover: rgb(64, 156, 255),
                accent_soft: rgba(10, 132, 255, 36),
                on_accent: Color32::WHITE,
                danger: rgb(255, 69, 58),
                danger_hover: rgb(255, 95, 86),
                danger_soft: rgba(255, 69, 58, 36),
                success: rgb(50, 215, 75),
                success_soft: rgba(50, 215, 75, 30),
                warning: rgb(255, 159, 10),
                purple: rgb(167, 139, 250),
                purple_soft: rgba(167, 139, 250, 36),
                hover: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                selected: rgba(10, 132, 255, 46),
                overlay: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
            }
        } else {
            Self {
                dark: false,
                bg: rgb(255, 255, 255),
                sidebar: rgb(242, 242, 247),
                list_bg: rgb(250, 250, 252),
                card: rgb(245, 245, 248),
                card_alt: rgb(238, 238, 243),
                input_bg: rgb(242, 242, 247),
                border: rgb(224, 224, 230),
                separator: rgb(232, 232, 237),
                text: rgb(28, 28, 30),
                text_secondary: rgb(104, 104, 112),
                text_tertiary: rgb(158, 158, 166),
                accent: rgb(0, 122, 255),
                accent_hover: rgb(0, 106, 224),
                accent_soft: rgba(0, 122, 255, 26),
                on_accent: Color32::WHITE,
                danger: rgb(225, 57, 63),
                danger_hover: rgb(200, 42, 48),
                danger_soft: rgba(225, 57, 63, 24),
                success: rgb(28, 150, 86),
                success_soft: rgba(28, 150, 86, 22),
                warning: rgb(200, 118, 10),
                purple: rgb(112, 84, 232),
                purple_soft: rgba(112, 84, 232, 24),
                hover: Color32::from_rgba_unmultiplied(0, 0, 0, 10),
                selected: rgba(0, 122, 255, 30),
                overlay: Color32::from_rgba_unmultiplied(0, 0, 0, 70),
                shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 22),
            }
        }
    }
}

pub fn current_palette(ctx: &Context) -> Palette {
    Palette::new(matches!(ctx.theme(), Theme::Dark))
}

pub fn apply_theme(ctx: &Context, pref: ThemePref) {
    ctx.set_theme(pref.to_egui());
}

pub fn install(ctx: &Context, prefs: &AppPrefs) {
    install_fonts(ctx);
    ctx.set_visuals_of(Theme::Light, visuals(&Palette::new(false)));
    ctx.set_visuals_of(Theme::Dark, visuals(&Palette::new(true)));
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = false;
        style.visuals.window_corner_radius = CornerRadius::same(16);
        style.visuals.menu_corner_radius = CornerRadius::same(10);
    });
    apply_theme(ctx, prefs.theme);
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let name = "noto-sans-sc".to_owned();
    fonts
        .font_data
        .insert(name.clone(), Arc::new(FontData::from_static(NOTO_SANS_SC)));
    // Noto Sans SC first keeps Chinese and Latin text visually consistent;
    // egui's bundled fonts remain as fallbacks for symbols and emoji.
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, name.clone());
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
        family.push(name);
    }
    ctx.set_fonts(fonts);
}

fn visuals(p: &Palette) -> Visuals {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.override_text_color = Some(p.text);
    v.weak_text_color = Some(p.text_secondary);
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(10);
    v.faint_bg_color = p.card;
    v.extreme_bg_color = p.input_bg;
    v.text_edit_bg_color = Some(p.input_bg);
    v.hyperlink_color = p.accent;
    v.error_fg_color = p.danger;
    v.warn_fg_color = p.warning;
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive = widget_visuals(p.card, p.border, p.text);
    v.widgets.inactive = widget_visuals(p.input_bg, p.border, p.text);
    v.widgets.hovered = widget_visuals(p.card_alt, p.border, p.text);
    v.widgets.active = widget_visuals(p.accent_soft, p.accent, p.text);
    v.widgets.open = widget_visuals(p.card_alt, p.border, p.text);
    v
}

fn widget_visuals(bg: Color32, border: Color32, text: Color32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, border),
        corner_radius: CornerRadius::same(9),
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    }
}

pub fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// App icon generated at runtime: a blue rounded square with a white key.
pub fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let color_at = |x: f32, y: f32| -> Color32 {
        let half = (SIZE as f32) * 0.5;
        let corner = 15.0;
        // Rounded-rectangle signed distance.
        let qx = (x - half).abs() - (half - corner);
        let qy = (y - half).abs() - (half - corner);
        let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        let sd = outside + qx.max(qy).min(0.0) - corner;
        if sd > 0.5 {
            return Color32::TRANSPARENT;
        }
        let t = (x + y) / (2.0 * SIZE as f32);
        let blue = Color32::from_rgb(
            (48.0 + 20.0 * t) as u8,
            (130.0 + 28.0 * t) as u8,
            (255.0 - 20.0 * t) as u8,
        );
        // Key: ring at (25, 25), diagonal shaft to (49, 49), two teeth.
        let ring_dist = ((x - 25.0).powi(2) + (y - 25.0).powi(2)).sqrt();
        let on_ring = (ring_dist - 7.2).abs() < 2.5;
        let (ax, ay) = (25.0, 25.0);
        let (bx, by) = (49.0, 49.0);
        let vx = bx - ax;
        let vy = by - ay;
        let proj = (((x - ax) * vx + (y - ay) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
        let px = ax + vx * proj;
        let py = ay + vy * proj;
        let shaft_dist = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
        let on_shaft = proj > 0.45 && shaft_dist < 2.7;
        let on_tooth1 = ((x - 36.0).powi(2) + (y - 47.0).powi(2)).sqrt() < 2.7;
        let on_tooth2 = ((x - 44.0).powi(2) + (y - 39.0).powi(2)).sqrt() < 2.7;
        if on_ring || on_shaft || on_tooth1 || on_tooth2 {
            Color32::WHITE
        } else {
            blue
        }
    };
    for y in 0..SIZE {
        for x in 0..SIZE {
            let c = color_at(x as f32 + 0.5, y as f32 + 0.5);
            let i = ((y * SIZE + x) * 4) as usize;
            rgba[i] = c.r();
            rgba[i + 1] = c.g();
            rgba[i + 2] = c.b();
            rgba[i + 3] = c.a();
        }
    }
    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}
