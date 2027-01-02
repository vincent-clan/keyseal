//! System tray integration: keeps Keyseal running in the background so it can
//! serve future browser/autofill requests even when the main window is hidden.

use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use eframe::egui::Context;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
#[cfg(not(target_os = "macos"))]
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

// Coloured badge for Windows/Linux trays, monochrome template for the macOS menu bar.
const TRAY_COLORED_PNG: &[u8] = include_bytes!("../../../assets/icons/tray-32.png");
const TRAY_TEMPLATE_PNG: &[u8] = include_bytes!("../../../assets/icons/tray-template.png");

const OPEN_ID: &str = "keyseal-open";
const LOCK_ID: &str = "keyseal-lock";
const QUIT_ID: &str = "keyseal-quit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// Tray icon clicked or "Show Keyseal" selected.
    Show,
    /// The macOS app was activated again (e.g. Dock icon clicked).
    #[cfg(target_os = "macos")]
    DockActivate,
    /// "Lock vault" selected from the tray menu.
    Lock,
    /// "Quit Keyseal" selected from the tray menu.
    Quit,
}

pub struct TrayController {
    icon: TrayIcon,
    open_item: MenuItem,
    lock_item: MenuItem,
    quit_item: MenuItem,
    language: crate::i18n::LanguagePref,
    locked: Option<bool>,
}

impl TrayController {
    pub fn new(
        ctx: &Context,
        actions: Arc<Mutex<VecDeque<TrayAction>>>,
        language: crate::i18n::LanguagePref,
    ) -> Result<Self, String> {
        let png = if cfg!(target_os = "macos") {
            TRAY_TEMPLATE_PNG
        } else {
            TRAY_COLORED_PNG
        };
        let icon = load_icon(png)?;

        let open_item = MenuItem::with_id(OPEN_ID, crate::i18n::tr("显示主窗口"), true, None);
        let lock_item = MenuItem::with_id(LOCK_ID, crate::i18n::tr("锁定保险库"), false, None);
        let quit_item = MenuItem::with_id(QUIT_ID, crate::i18n::tr("退出 Keyseal"), true, None);
        let sep1 = PredefinedMenuItem::separator();
        let sep2 = PredefinedMenuItem::separator();
        let menu = Menu::with_items(&[&open_item, &sep1, &lock_item, &sep2, &quit_item])
            .map_err(|err| err.to_string())?;

        let open_id = open_item.id().clone();
        let lock_id = lock_item.id().clone();
        let quit_id = quit_item.id().clone();
        let menu_actions = actions.clone();
        let menu_ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let action = if event.id == open_id {
                Some(TrayAction::Show)
            } else if event.id == lock_id {
                Some(TrayAction::Lock)
            } else if event.id == quit_id {
                Some(TrayAction::Quit)
            } else {
                None
            };
            if let Some(action) = action {
                push_action(&menu_actions, action);
                menu_ctx.request_repaint();
            }
        })));

        // On macOS left click opens the status-item menu, so clicks are only
        // handled on Windows/Linux (left click = restore window).
        #[cfg(not(target_os = "macos"))]
        {
            let click_actions = actions.clone();
            let click_ctx = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    push_action(&click_actions, TrayAction::Show);
                    click_ctx.request_repaint();
                }
            }));
        }

        let builder = TrayIconBuilder::new()
            .with_tooltip(crate::i18n::tr("Keyseal — 已锁定"))
            .with_menu(Box::new(menu));
        #[cfg(target_os = "macos")]
        let builder = builder
            .with_icon_templated(icon)
            .with_menu_on_left_click(true);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon).with_menu_on_left_click(false);
        let icon = builder.build().map_err(|err| err.to_string())?;

        #[cfg(target_os = "macos")]
        install_dock_observer(ctx, actions);

        Ok(Self {
            icon,
            open_item,
            lock_item,
            quit_item,
            language,
            locked: None,
        })
    }

    /// Refresh menu labels, tooltip and the Lock item state when they change.
    pub fn sync(&mut self, language: crate::i18n::LanguagePref, locked: bool) {
        if self.language != language {
            self.language = language;
            self.open_item.set_text(crate::i18n::tr("显示主窗口"));
            self.lock_item.set_text(crate::i18n::tr("锁定保险库"));
            self.quit_item.set_text(crate::i18n::tr("退出 Keyseal"));
            // Force the tooltip to refresh in the new language as well.
            self.locked = None;
        }
        if self.locked != Some(locked) {
            self.locked = Some(locked);
            self.lock_item.set_enabled(!locked);
            let tooltip = if locked {
                crate::i18n::tr("Keyseal — 已锁定")
            } else {
                crate::i18n::tr("Keyseal — 已解锁")
            };
            if let Err(err) = self.icon.set_tooltip(Some(tooltip)) {
                log::warn!("failed to update tray tooltip: {err}");
            }
        }
    }
}

fn push_action(actions: &Arc<Mutex<VecDeque<TrayAction>>>, action: TrayAction) {
    match actions.lock() {
        Ok(mut queue) => queue.push_back(action),
        Err(poisoned) => poisoned.into_inner().push_back(action),
    }
}

fn load_icon(bytes: &[u8]) -> Result<Icon, String> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().map_err(|err| err.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "tray icon is too large".to_string())?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(|err| err.to_string())?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("tray icon must be 8-bit RGBA".into());
    }
    #[cfg(target_os = "macos")]
    let scale = 2.0;
    #[cfg(not(target_os = "macos"))]
    let scale = 1.0;
    Icon::from_rgba_with_scale(
        buf[..info.buffer_size()].to_vec(),
        info.width,
        info.height,
        scale,
    )
    .map_err(|err| err.to_string())
}

#[cfg(target_os = "macos")]
fn install_dock_observer(ctx: &Context, actions: Arc<Mutex<VecDeque<TrayAction>>>) {
    use block2::RcBlock;
    use objc2_app_kit::NSApplicationDidBecomeActiveNotification;
    use objc2_foundation::{NSNotification, NSNotificationCenter};

    let observer_ctx = ctx.clone();
    let block = RcBlock::new(move |_notification: std::ptr::NonNull<NSNotification>| {
        push_action(&actions, TrayAction::DockActivate);
        observer_ctx.request_repaint();
    });
    // The notification center retains the observer block for the lifetime of
    // the process; Keyseal's window is hidden rather than closed, so there is
    // nothing to remove on exit.
    let _observer = unsafe {
        let name = NSApplicationDidBecomeActiveNotification;
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(name),
            None,
            None,
            &block,
        )
    };
}
