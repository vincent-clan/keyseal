use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Theme,
    ThemePreference, Visuals,
};
use keyseal_core::storage;
use serde::{Deserialize, Serialize};

// Bundled faces: Geist (Latin UI), LXGW WenKai (Chinese) and JetBrains Mono (code).
// Licences: SIL Open Font License 1.1 (see assets/fonts/OFL-*.txt).
const GEIST_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Geist-Medium.ttf");
const GEIST_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Geist-Bold.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf");
const LXGW_WENKAI: &[u8] = include_bytes!("../../../assets/fonts/LXGWWenKai-Medium.ttf");

pub const FONT_DISPLAY: &str = "keyseal-display";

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
    /// Register the `.keyseal` file icon/association on startup.
    #[serde(default = "default_true")]
    pub register_file_icon: bool,
}

fn default_true() -> bool {
    true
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
            register_file_icon: true,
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
                bg: rgb(9, 13, 24),
                sidebar: rgb(11, 16, 29),
                list_bg: rgb(12, 18, 32),
                card: rgb(18, 25, 42),
                card_alt: rgb(24, 33, 54),
                input_bg: rgb(14, 21, 36),
                border: rgb(35, 47, 74),
                separator: rgb(25, 35, 56),
                text: rgb(243, 245, 250),
                text_secondary: rgb(164, 175, 199),
                text_tertiary: rgb(104, 116, 143),
                accent: rgb(120, 148, 255),
                accent_hover: rgb(146, 170, 255),
                accent_soft: rgba(120, 148, 255, 34),
                on_accent: rgb(9, 13, 26),
                danger: rgb(255, 107, 118),
                danger_hover: rgb(255, 132, 141),
                danger_soft: rgba(255, 107, 118, 34),
                success: rgb(88, 214, 166),
                success_soft: rgba(88, 214, 166, 28),
                warning: rgb(233, 184, 104),
                purple: rgb(172, 148, 255),
                purple_soft: rgba(172, 148, 255, 34),
                hover: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                selected: rgba(120, 148, 255, 40),
                overlay: Color32::from_rgba_unmultiplied(3, 6, 14, 176),
                shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 130),
            }
        } else {
            Self {
                dark: false,
                bg: rgb(248, 247, 243),
                sidebar: rgb(241, 239, 232),
                list_bg: rgb(245, 243, 238),
                card: rgb(255, 255, 255),
                card_alt: rgb(241, 239, 233),
                input_bg: rgb(243, 241, 236),
                border: rgb(224, 219, 209),
                separator: rgb(232, 228, 220),
                text: rgb(24, 27, 38),
                text_secondary: rgb(91, 99, 119),
                text_tertiary: rgb(148, 155, 173),
                accent: rgb(56, 96, 214),
                accent_hover: rgb(43, 80, 190),
                accent_soft: rgba(56, 96, 214, 22),
                on_accent: Color32::WHITE,
                danger: rgb(214, 72, 82),
                danger_hover: rgb(189, 55, 65),
                danger_soft: rgba(214, 72, 82, 24),
                success: rgb(30, 154, 106),
                success_soft: rgba(30, 154, 106, 22),
                warning: rgb(184, 120, 20),
                purple: rgb(108, 88, 222),
                purple_soft: rgba(108, 88, 222, 24),
                hover: Color32::from_rgba_unmultiplied(20, 26, 46, 10),
                selected: rgba(56, 96, 214, 28),
                overlay: Color32::from_rgba_unmultiplied(18, 22, 34, 74),
                shadow: Color32::from_rgba_unmultiplied(22, 30, 52, 26),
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
        style.visuals.window_corner_radius = CornerRadius::same(18);
        style.visuals.menu_corner_radius = CornerRadius::same(12);
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(13.8));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(13.5));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
    });
    apply_theme(ctx, prefs.theme);
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut register = |name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        name.to_owned()
    };
    let body = register("keyseal-body", GEIST_MEDIUM);
    let display = register("keyseal-display", GEIST_BOLD);
    let mono = register("keyseal-mono", JETBRAINS_MONO);
    let cjk = register("keyseal-cjk", LXGW_WENKAI);

    let families = &mut fonts.families;
    let prop = families.entry(FontFamily::Proportional).or_default();
    let mut stack = vec![body, cjk.clone()];
    stack.append(prop);
    *prop = stack;

    let mono_family = families.entry(FontFamily::Monospace).or_default();
    let mut stack = vec![mono, cjk.clone()];
    stack.append(mono_family);
    *mono_family = stack;

    // Display stack: Geist Bold + LXGW WenKai, then egui's built-in fallbacks.
    let mut display_stack = vec![display, cjk];
    if let Some(prop) = families.get(&FontFamily::Proportional) {
        display_stack.extend(prop.iter().skip(2).cloned());
    }
    families.insert(FontFamily::Name(FONT_DISPLAY.into()), display_stack);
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

/// App icon generated at runtime: a midnight-blue squircle with a golden wax
/// seal and a dark keyhole. Mirrors `docs/public/logo.svg`.
pub fn app_icon() -> egui::IconData {
    render_icon(64, 3)
}

fn render_icon(size: u32, samples: u32) -> egui::IconData {
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let color_at = |x: f32, y: f32| -> [f32; 3] {
        let diag = ((x + y) / 128.0).clamp(0.0, 1.0);
        let mut c = gradient_rgb(
            diag,
            &[
                (0.0, [14.0, 44.0, 87.0]),
                (0.52, [10.0, 30.0, 60.0]),
                (1.0, [5.0, 15.0, 33.0]),
            ],
        );

        // Top-left cool glow.
        let gx = (x / 64.0 - 0.2) / 0.9;
        let gy = (y / 64.0 - 0.12) / 0.9;
        let (glow_rgb, glow_a) = gradient_rgba(
            (gx * gx + gy * gy).sqrt(),
            &[
                (0.0, [63.0, 140.0, 255.0, 0.58]),
                (0.55, [43.0, 106.0, 208.0, 0.12]),
                (1.0, [10.0, 30.0, 60.0, 0.0]),
            ],
        );
        over(&mut c, glow_rgb, glow_a);

        // Bottom-right warm bounce from the seal.
        let wx = (x / 64.0 - 0.84) / 0.7;
        let wy = (y / 64.0 - 0.96) / 0.7;
        let (warm_rgb, warm_a) = gradient_rgba(
            (wx * wx + wy * wy).sqrt(),
            &[
                (0.0, [255.0, 180.0, 77.0, 0.22]),
                (1.0, [255.0, 180.0, 77.0, 0.0]),
            ],
        );
        over(&mut c, warm_rgb, warm_a);

        // Subtle inner rim highlight.
        let edge_sd = sd_round_rect(x, y, 32.0, 32.0, 31.25, 31.25, 14.25);
        let edge_cov = (0.75 - edge_sd.abs()).clamp(0.0, 1.0);
        let edge_a = gradient_scalar(diag, &[(0.0, 0.30), (0.5, 0.04), (1.0, 0.14)]) * edge_cov;
        over(&mut c, [1.0, 1.0, 1.0], edge_a);

        // Seal shadow.
        let shadow_sd = ((x - 32.0).powi(2) + (y - 33.1).powi(2)).sqrt() - 19.0;
        over(
            &mut c,
            [5.0 / 255.0, 16.0 / 255.0, 31.0 / 255.0],
            0.45 * coverage(shadow_sd),
        );

        // Golden seal disc.
        let gold_sd = ((x - 32.0).powi(2) + (y - 32.0).powi(2)).sqrt() - 19.0;
        let gold_cov = coverage(gold_sd);
        if gold_cov > 0.0 {
            let vx = 44.8;
            let vy = 57.6;
            let gt = (((x - 9.6) * vx + (y - 3.84) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
            let gold = gradient_rgb(
                gt,
                &[
                    (0.0, [255.0, 241.0, 196.0]),
                    (0.38, [247.0, 201.0, 110.0]),
                    (0.72, [217.0, 146.0, 60.0]),
                    (1.0, [169.0, 97.0, 36.0]),
                ],
            );
            over(&mut c, gold, gold_cov);
        }

        let r = ((x - 32.0).powi(2) + (y - 32.0).powi(2)).sqrt();
        over(
            &mut c,
            [255.0 / 255.0, 244.0 / 255.0, 208.0 / 255.0],
            0.5 * (0.35 - (r - 18.6).abs()).clamp(0.0, 1.0),
        );
        over(
            &mut c,
            [154.0 / 255.0, 99.0 / 255.0, 36.0 / 255.0],
            0.55 * (0.55 - (r - 15.6).abs()).clamp(0.0, 1.0),
        );

        // Specular arc along the upper-left rim.
        over(
            &mut c,
            [1.0, 248.0 / 255.0, 220.0 / 255.0],
            0.7 * specular_arc(x, y),
        );

        // Keyhole with a debossed light edge on the lower-right.
        over(
            &mut c,
            [1.0, 240.0 / 255.0, 190.0 / 255.0],
            0.5 * coverage(keyhole_sd(x - 0.35, y - 0.95)),
        );
        over(
            &mut c,
            [10.0 / 255.0, 27.0 / 255.0, 53.0 / 255.0],
            coverage(keyhole_sd(x, y)),
        );
        c
    };

    let samples_f = (samples * samples) as f32;
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..samples {
                for sx in 0..samples {
                    let px = (x as f32 + (sx as f32 + 0.5) / samples as f32) * 64.0 / size as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / samples as f32) * 64.0 / size as f32;
                    let a = coverage(sd_round_rect(px, py, 32.0, 32.0, 32.0, 32.0, 15.0));
                    if a <= 0.0 {
                        continue;
                    }
                    let c = color_at(px, py);
                    acc[0] += c[0] * a;
                    acc[1] += c[1] * a;
                    acc[2] += c[2] * a;
                    acc[3] += a;
                }
            }
            let i = ((y * size + x) * 4) as usize;
            if acc[3] > 0.0 {
                rgba[i] = (acc[0] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                rgba[i + 1] = (acc[1] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                rgba[i + 2] = (acc[2] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                rgba[i + 3] = (acc[3] / samples_f * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

fn coverage(sd: f32) -> f32 {
    (0.5 - sd).clamp(0.0, 1.0)
}

fn over(dst: &mut [f32; 3], src: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    for i in 0..3 {
        dst[i] = src[i] * a + dst[i] * (1.0 - a);
    }
}

fn gradient_scalar(t: f32, stops: &[(f32, f32)]) -> f32 {
    let t = t.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return v0 + (v1 - v0) * f;
        }
    }
    stops.last().map_or(0.0, |(_, v)| *v)
}

fn gradient_rgb(t: f32, stops: &[(f32, [f32; 3])]) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return [
                (c0[0] + (c1[0] - c0[0]) * f) / 255.0,
                (c0[1] + (c1[1] - c0[1]) * f) / 255.0,
                (c0[2] + (c1[2] - c0[2]) * f) / 255.0,
            ];
        }
    }
    let c = stops.last().map_or([0.0; 3], |(_, c)| *c);
    [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0]
}

fn gradient_rgba(t: f32, stops: &[(f32, [f32; 4])]) -> ([f32; 3], f32) {
    let t = t.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * f;
            return (
                [
                    mix(c0[0], c1[0]) / 255.0,
                    mix(c0[1], c1[1]) / 255.0,
                    mix(c0[2], c1[2]) / 255.0,
                ],
                mix(c0[3], c1[3]),
            );
        }
    }
    let last = stops.last().copied().unwrap_or((1.0, [0.0; 4]));
    (
        [last.1[0] / 255.0, last.1[1] / 255.0, last.1[2] / 255.0],
        last.1[3],
    )
}

fn sd_round_rect(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let dx = (x - cx).abs() - (hw - r);
    let dy = (y - cy).abs() - (hh - r);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

fn keyhole_sd(x: f32, y: f32) -> f32 {
    let head = ((x - 32.0).powi(2) + (y - 26.2).powi(2)).sqrt() - 5.9;
    let taper_t = ((y - 31.2) / 11.2).clamp(0.0, 1.0);
    let half_w = 3.5 + 0.9 * taper_t;
    let taper = ((x - 32.0).abs() - half_w).max((y - 36.8).abs() - 5.6);
    let base = sd_round_rect(x, y, 32.0, 42.4, 4.4, 1.4, 1.4);
    head.min(taper).min(base)
}

fn specular_arc(x: f32, y: f32) -> f32 {
    let dx = x - 32.0;
    let dy = y - 32.0;
    let a0 = 199.2_f32.to_radians();
    let a1 = 257.1_f32.to_radians();
    let mut ang = dy.atan2(dx);
    if ang < 0.0 {
        ang += std::f32::consts::TAU;
    }
    let dist = if (a0..=a1).contains(&ang) {
        (dx.hypot(dy) - 17.2).abs()
    } else {
        let p0 = (32.0 + 17.2 * a0.cos(), 32.0 + 17.2 * a0.sin());
        let p1 = (32.0 + 17.2 * a1.cos(), 32.0 + 17.2 * a1.sin());
        ((x - p0.0).powi(2) + (y - p0.1).powi(2))
            .sqrt()
            .min(((x - p1.0).powi(2) + (y - p1.1).powi(2)).sqrt())
    };
    (0.675 - dist).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::AppPrefs;

    #[test]
    fn file_icon_pref_defaults_to_enabled_and_preserves_disabled() {
        let legacy: AppPrefs = serde_json::from_str(
            r#"{"theme":"system","language":"zh","update_channel":"stable","last_vault_path":null}"#,
        )
        .unwrap();
        assert!(legacy.register_file_icon);

        let disabled: AppPrefs = serde_json::from_str(r#"{"register_file_icon":false}"#).unwrap();
        assert!(!disabled.register_file_icon);
    }
}
