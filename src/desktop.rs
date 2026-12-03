//! Desktop entry points. Construct on the UI thread after its event loop starts.

#[cfg(target_os = "macos")]
mod native_menu;
pub(crate) mod shortcut;
#[cfg(target_os = "macos")]
pub use native_menu::ApplicationMenu;
#[cfg(target_os = "macos")]
mod termination;
#[cfg(target_os = "macos")]
pub use termination::TerminationGuard;

use std::sync::{
    Arc, Mutex, Once, Weak,
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
};

use eframe::egui;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey},
};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

const CAPTURE_ID: &str = "myimage.capture";
const PANEL_ID: &str = "myimage.capture-panel";
const SHOW_ID: &str = "myimage.show";
const CAPTURE_SETTINGS_ID: &str = "myimage.capture-settings";
const LIBRARY_ID: &str = "myimage.library";
const QUIT_ID: &str = "myimage.quit";
const ABOUT_ID: &str = "myimage.about";
const HELP_ID: &str = "myimage.help";
const WHATS_NEW_ID: &str = "myimage.whats-new";
const CHECK_UPDATES_ID: &str = "myimage.check-updates";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopEvent {
    Capture,
    CancelCapture,
    ToggleScrollPause,
    FinishScrollCapture,
    CapturePanel,
    Show,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Reopen,
    CaptureSettings,
    Library,
    About,
    Help,
    WhatsNew,
    CheckUpdates,
    Quit,
}

struct EventSink {
    ctx: egui::Context,
    sender: Sender<DesktopEvent>,
    hotkeys: Mutex<Vec<Arc<RegisteredHotkey>>>,
    capture_escape: AtomicBool,
    scroll_controls: [(RegisteredHotkey, DesktopEvent); 2],
}

struct RegisteredHotkey {
    shortcut: shortcut::CaptureHotkey,
    registered: AtomicBool,
    pressed: AtomicBool,
}

impl RegisteredHotkey {
    fn new(shortcut: shortcut::CaptureHotkey) -> Self {
        Self {
            shortcut,
            registered: AtomicBool::new(false),
            pressed: AtomicBool::new(false),
        }
    }

    fn capture_on_event(&self, state: HotKeyState) -> bool {
        self.registered.load(Ordering::Acquire) && capture_on_release(&self.pressed, state)
    }
}

impl EventSink {
    fn send(&self, event: DesktopEvent) {
        if self.sender.send(event).is_ok() {
            // Deliver commands even when native redraws or egui callbacks are suppressed.
            crate::runtime::wake_root(&self.ctx);
        }
    }
}

// Both libraries install process-wide callbacks only once. Indirection permits
// a later initialization retry without leaving callbacks pointing at a dead UI.
static CALLBACKS: Once = Once::new();
static EVENT_TARGET: Mutex<Option<Weak<EventSink>>> = Mutex::new(None);

fn with_event_sink(action: impl FnOnce(&EventSink)) {
    let sink = EVENT_TARGET
        .lock()
        .ok()
        .and_then(|target| target.as_ref().and_then(Weak::upgrade));
    // Do not hold the routing lock while waking the UI event loop.
    if let Some(sink) = sink {
        action(&sink);
    }
}

fn menu_action(id: &str) -> Option<DesktopEvent> {
    match id {
        CAPTURE_ID => Some(DesktopEvent::Capture),
        PANEL_ID => Some(DesktopEvent::CapturePanel),
        SHOW_ID => Some(DesktopEvent::Show),
        CAPTURE_SETTINGS_ID => Some(DesktopEvent::CaptureSettings),
        LIBRARY_ID => Some(DesktopEvent::Library),
        QUIT_ID => Some(DesktopEvent::Quit),
        ABOUT_ID => Some(DesktopEvent::About),
        HELP_ID => Some(DesktopEvent::Help),
        WHATS_NEW_ID => Some(DesktopEvent::WhatsNew),
        CHECK_UPDATES_ID => Some(DesktopEvent::CheckUpdates),
        _ => None,
    }
}

fn install_callbacks() {
    CALLBACKS.call_once(|| {
        TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| {
            if matches!(event, TrayIconEvent::Click {
                ref id, button: MouseButton::Left, button_state: MouseButtonState::Up, ..
            } if id.as_ref() == "myimage.tray")
            {
                with_event_sink(|sink| sink.send(DesktopEvent::CapturePanel));
            }
        }));
        MenuEvent::set_event_handler(Some(|event: MenuEvent| {
            let Some(action) = menu_action(event.id.as_ref()) else {
                return;
            };
            #[cfg(target_os = "macos")]
            if native_menu::send(action) {
                return;
            }
            with_event_sink(|sink| sink.send(action));
        }));

        GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
            with_event_sink(|sink| {
                if event.id == capture_escape().id() && sink.capture_escape.load(Ordering::Acquire)
                {
                    if event.state == HotKeyState::Pressed {
                        sink.send(DesktopEvent::CancelCapture);
                    }
                    return;
                }
                if let Some((key, action)) = sink.scroll_controls.iter().find(|(key, _)| {
                    key.shortcut.hotkey.id() == event.id && key.registered.load(Ordering::Acquire)
                }) {
                    if key.capture_on_event(event.state) {
                        sink.send(*action);
                    }
                    return;
                }
                let hotkey = sink.hotkeys.lock().ok().and_then(|hotkeys| {
                    hotkeys
                        .iter()
                        .find(|hotkey| hotkey.shortcut.hotkey.id() == event.id)
                        .cloned()
                });
                // Wait for release so key-repeat never opens multiple captures
                // and the selection overlay does not inherit the shortcut press.
                if hotkey.is_some_and(|hotkey| hotkey.capture_on_event(event.state)) {
                    sink.send(DesktopEvent::Capture);
                }
            });
        }));
    });
}

fn capture_escape() -> HotKey {
    HotKey::new(None, Code::Escape)
}

fn capture_on_release(pressed: &AtomicBool, state: HotKeyState) -> bool {
    match state {
        HotKeyState::Pressed => {
            pressed.store(true, Ordering::Relaxed);
            false
        }
        HotKeyState::Released => pressed.swap(false, Ordering::Relaxed),
    }
}

/// Owns the native tray/menu-bar icon and shortcut registration.
///
/// A successful construction guarantees that a tray icon was created, even if
/// the shortcut is unavailable. On `Err`, keep the editor visible and do not
/// enable close-to-tray: otherwise the user could lose their way back into it.
pub struct DesktopIntegration {
    _tray: TrayIcon,
    capture_item: MenuItem,
    summary_item: MenuItem,
    menu_summary: String,
    menu_enabled: bool,
    manager: Option<GlobalHotKeyManager>,
    hotkeys: Vec<Arc<RegisteredHotkey>>,
    primary_shortcut: shortcut::CaptureShortcut,
    hotkey_resolution_errors: Vec<String>,
    hotkey_error: Option<String>,
    sink: Arc<EventSink>,
    capture_active: bool,
    scroll_controls_active: bool,
}

impl DesktopIntegration {
    pub fn new(
        ctx: egui::Context,
        sender: Sender<DesktopEvent>,
        primary_shortcut: shortcut::CaptureShortcut,
        register_shortcuts: bool,
    ) -> Result<Self, String> {
        if EVENT_TARGET
            .lock()
            .map_err(|_| "Desktop event routing is unavailable".to_owned())?
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some()
        {
            return Err("Desktop integration is already running".to_owned());
        }

        let menu = Menu::new();
        // A label, rather than a second local accelerator, avoids dispatching
        // both a menu event and a global-hotkey event for the same keypress.
        let capture_label = if cfg!(target_os = "macos") {
            "Capture now    ⌃⇧C / ⌃⇧. / ⌘⇧."
        } else {
            "Capture now    Ctrl+Shift+C / Ctrl+Shift+."
        };
        let capture = MenuItem::with_id(CAPTURE_ID, capture_label, true, None);
        let panel = MenuItem::with_id(PANEL_ID, "Capture panel…", true, None);
        let summary = MenuItem::new("Loading capture setup…", false, None);
        let settings = MenuItem::with_id(CAPTURE_SETTINGS_ID, "Capture settings…", true, None);
        let library = MenuItem::with_id(LIBRARY_ID, "Image library", true, None);
        let show = MenuItem::with_id(SHOW_ID, "Open Editor", true, None);
        let separator = PredefinedMenuItem::separator();
        let quit = MenuItem::with_id(
            QUIT_ID,
            format!("Quit {}", crate::branding::NAME),
            true,
            None,
        );
        menu.append_items(&[
            &panel,
            &capture,
            &summary,
            &settings,
            &separator,
            &library,
            &show,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .map_err(|error| {
            format!(
                "Could not create the {} tray menu: {error}",
                crate::branding::NAME
            )
        })?;

        install_callbacks();
        let tray = TrayIconBuilder::new()
            .with_id("myimage.tray")
            .with_tooltip(format!(
                "{} — Capture: {}",
                crate::branding::NAME,
                if cfg!(target_os = "macos") {
                    "Ctrl+Shift+C / Ctrl+Shift+. / Cmd+Shift+."
                } else {
                    "Ctrl+Shift+C / Ctrl+Shift+."
                }
            ))
            .with_icon(camera_icon()?)
            .with_icon_as_template(cfg!(target_os = "macos"))
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|error| {
                format!(
                    "Could not create the {} tray icon: {error}",
                    crate::branding::NAME
                )
            })?;

        let sink = Arc::new(EventSink {
            ctx,
            sender,
            hotkeys: Mutex::new(Vec::new()),
            capture_escape: AtomicBool::new(false),
            scroll_controls: [
                (Code::Space, "Space", DesktopEvent::ToggleScrollPause),
                (Code::Enter, "Return", DesktopEvent::FinishScrollCapture),
            ]
            .map(|(code, label, action)| {
                (
                    RegisteredHotkey::new(shortcut::CaptureHotkey {
                        label: label.into(),
                        alternative: false,
                        hotkey: HotKey::new(None, code),
                    }),
                    action,
                )
            }),
        });
        *EVENT_TARGET
            .lock()
            .map_err(|_| "Desktop event routing is unavailable".to_owned())? =
            Some(Arc::downgrade(&sink));

        let mut integration = Self {
            _tray: tray,
            capture_item: capture,
            summary_item: summary,
            menu_summary: String::new(),
            menu_enabled: true,
            manager: None,
            hotkeys: Vec::new(),
            primary_shortcut,
            hotkey_resolution_errors: Vec::new(),
            hotkey_error: None,
            sink,
            capture_active: false,
            scroll_controls_active: false,
        };
        // Demo instances are independent and must not take the user's keys.
        // Conflicts and manager errors must not remove the working tray menu.
        if register_shortcuts {
            let _ = integration.retry_hotkey();
        }
        integration.update_shortcut_label();
        Ok(integration)
    }

    /// Temporarily own Escape while capturing, including while another app has
    /// focus for manual scrolling. Normal Escape is untouched outside capture.
    pub fn set_capture_active(&mut self, active: bool) {
        if self.capture_active == active {
            return;
        }
        self.capture_active = active;
        let Some(manager) = &self.manager else {
            return;
        };
        if active {
            match manager.register(capture_escape()) {
                Ok(()) => self.sink.capture_escape.store(true, Ordering::Release),
                Err(error) => log::warn!("Could not register capture Escape: {error}"),
            }
        } else if self.sink.capture_escape.swap(false, Ordering::AcqRel) {
            let _ = manager.unregister(capture_escape());
        }
    }

    /// Keep these keys available while the source app owns keyboard focus.
    /// Only reserve them after starting auto-scroll, until it is dismissed.
    pub fn set_scroll_controls_active(&mut self, active: bool) {
        if self.scroll_controls_active == active {
            return;
        }
        self.scroll_controls_active = active;
        let Some(manager) = &self.manager else {
            return;
        };
        for (key, _) in &self.sink.scroll_controls {
            let hotkey = key.shortcut.hotkey;
            if active {
                match manager.register(hotkey) {
                    Ok(()) => key.registered.store(true, Ordering::Release),
                    Err(error) => log::warn!(
                        "Could not register scroll capture {}: {error}",
                        key.shortcut.label,
                    ),
                }
            } else if key.registered.swap(false, Ordering::AcqRel) {
                key.pressed.store(false, Ordering::Relaxed);
                let _ = manager.unregister(hotkey);
            }
        }
    }

    pub fn has_scroll_shortcut(&self, action: DesktopEvent) -> bool {
        self.sink
            .scroll_controls
            .iter()
            .any(|(key, event)| *event == action && key.registered.load(Ordering::Acquire))
    }

    fn update_shortcut_label(&self) {
        let alternatives = if cfg!(target_os = "macos") {
            "⌃⇧. / ⌘⇧."
        } else {
            "Ctrl+Shift+."
        };
        self.capture_item.set_text(format!(
            "Capture now    {} / {alternatives}",
            self.primary_shortcut.label()
        ));
        let _ = self._tray.set_tooltip(Some(format!(
            "{} — Capture: {} / {alternatives}",
            crate::branding::NAME,
            self.primary_shortcut.label()
        )));
    }

    /// Reserve the replacement before changing settings or releasing the old key.
    pub fn change_capture_shortcut(
        &mut self,
        shortcut: &shortcut::CaptureShortcut,
        persist: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let replacement = shortcut.resolve()?;
        if self.manager.is_none() {
            self.manager = Some(GlobalHotKeyManager::new().map_err(|e| e.to_string())?);
        }
        let manager = self
            .manager
            .as_ref()
            .ok_or("Shortcut manager unavailable")?;
        let mut routed = self
            .sink
            .hotkeys
            .lock()
            .map_err(|_| "Shortcut event routing is unavailable")?;
        let result = replace_primary_hotkey(
            &mut self.hotkeys,
            replacement,
            |key, register| {
                if register {
                    register_capture_hotkey(manager, key)
                } else {
                    manager.unregister(key).map_err(|e| e.to_string())
                }
            },
            persist,
        );
        *routed = self.hotkeys.clone();
        result?;
        self.primary_shortcut = shortcut.clone();
        // Recompute any surviving alias errors without re-registering good keys.
        self.hotkey_resolution_errors
            .retain(|e| e.starts_with("Period capture shortcuts unavailable:"));
        self.hotkey_error =
            register_missing_hotkeys(&self.hotkeys, &self.hotkey_resolution_errors, |key| {
                register_capture_hotkey(manager, key)
            })
            .err();
        self.update_shortcut_label();
        Ok(())
    }

    pub fn update_capture_menu(&mut self, summary: String, enabled: bool) {
        if self.menu_summary != summary {
            self.summary_item.set_text(&summary);
            self.menu_summary = summary;
        }
        if self.menu_enabled != enabled {
            self.capture_item.set_enabled(enabled);
            self.menu_enabled = enabled;
        }
    }

    /// Tray library returns desktop physical pixels on both supported platforms.
    pub fn tray_bounds(&self) -> Option<egui::Rect> {
        self._tray.rect().map(|r| {
            egui::Rect::from_min_size(
                egui::pos2(r.position.x as f32, r.position.y as f32),
                egui::vec2(r.size.width as f32, r.size.height as f32),
            )
        })
    }

    pub fn hotkey_warning(&self) -> Option<(&str, bool)> {
        self.hotkey_error.as_deref().map(|message| {
            let any_registered = self
                .hotkeys
                .iter()
                .any(|key| key.registered.load(Ordering::Acquire));
            (message, any_registered)
        })
    }

    pub fn dismiss_hotkey_warning(&mut self) {
        self.hotkey_error = None;
    }

    pub fn capture_feedback(&self, message: &str) {
        let _ = self._tray.set_tooltip(Some(message));
        #[cfg(target_os = "macos")]
        if objc2::MainThreadMarker::new().is_some() {
            // Merely ordering out the capture window leaves MyImage as the
            // active Mac application. Hide it to return keyboard input to the
            // previous app, so Command+V reaches the intended destination.
            // SAFETY: AppKit is initialized and this is its main thread.
            unsafe {
                let app: *mut objc2::runtime::AnyObject =
                    objc2::msg_send![objc2::class!(NSApplication), sharedApplication];
                let _: () =
                    objc2::msg_send![app, hide: std::ptr::null::<objc2::runtime::AnyObject>()];
            }
        }
    }

    pub fn reveal_application(&self) {
        #[cfg(target_os = "macos")]
        if objc2::MainThreadMarker::new().is_some() {
            // SAFETY: AppKit is initialized and accessed on its main thread.
            // Window activation remains controlled by the caller's Focus command.
            unsafe {
                let app: *mut objc2::runtime::AnyObject =
                    objc2::msg_send![objc2::class!(NSApplication), sharedApplication];
                let _: () = objc2::msg_send![app, unhideWithoutActivation];
            }
        }
    }

    /// Retry unavailable shortcuts without disturbing working registrations.
    /// Must be called on the same UI thread as `new`.
    pub fn retry_hotkey(&mut self) -> Result<(), String> {
        let result = self.register_hotkeys();
        match result {
            Ok(()) => {
                self.hotkey_error = None;
                Ok(())
            }
            Err(error) => {
                let message = format!(
                    "{error}. Quit any other copies of Bediz, SkyImage, or MyImage from the capture menu, then retry. \
                     You can still start capture from the menu or editor."
                );
                self.hotkey_error = Some(message.clone());
                Err(message)
            }
        }
    }

    fn register_hotkeys(&mut self) -> Result<(), String> {
        if self.hotkeys.is_empty() {
            let resolved = shortcut::capture_hotkeys(&self.primary_shortcut);
            self.hotkey_resolution_errors = resolved.errors;
            let hotkeys: Vec<_> = resolved
                .hotkeys
                .into_iter()
                .map(|shortcut| Arc::new(RegisteredHotkey::new(shortcut)))
                .collect();
            *self
                .sink
                .hotkeys
                .lock()
                .map_err(|_| "Shortcut event routing is unavailable".to_owned())? = hotkeys.clone();
            self.hotkeys = hotkeys;
        }
        if self.manager.is_none() {
            self.manager = Some(GlobalHotKeyManager::new().map_err(|error| error.to_string())?);
        }
        let manager = self
            .manager
            .as_ref()
            .ok_or("The operating system did not provide a shortcut manager")?;
        register_missing_hotkeys(&self.hotkeys, &self.hotkey_resolution_errors, |hotkey| {
            register_capture_hotkey(manager, hotkey)
        })
    }
}

fn register_capture_hotkey(manager: &GlobalHotKeyManager, key: HotKey) -> Result<(), String> {
    manager.register(key).map_err(|error| {
        log::warn!("Could not register capture shortcut {key:?}: {error}");
        match error {
            global_hotkey::Error::AlreadyRegistered(_) => "already in use".into(),
            error => error.to_string(),
        }
    })
}

/// Transaction boundary shared by OS registration and settings persistence.
fn replace_primary_hotkey(
    hotkeys: &mut Vec<Arc<RegisteredHotkey>>,
    replacement: shortcut::CaptureHotkey,
    mut change: impl FnMut(HotKey, bool) -> Result<(), String>,
    persist: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let id = replacement.hotkey.id();
    let existing = hotkeys
        .iter()
        .find(|h| h.shortcut.hotkey.id() == id)
        .cloned();
    let candidate = existing.unwrap_or_else(|| Arc::new(RegisteredHotkey::new(replacement)));
    let newly_registered = !candidate.registered.load(Ordering::Acquire);
    if newly_registered {
        change(candidate.shortcut.hotkey, true).map_err(|e| {
            format!("Shortcut unavailable: {e}. Your previous shortcut is unchanged.")
        })?;
        candidate.registered.store(true, Ordering::Release);
    }
    let obsolete: Vec<_> = hotkeys
        .iter()
        .filter(|h| !h.shortcut.alternative && h.shortcut.hotkey.id() != id)
        .cloned()
        .collect();
    let mut released: Vec<Arc<RegisteredHotkey>> = Vec::new();
    let result = (|| {
        for old in &obsolete {
            if old.registered.load(Ordering::Acquire) {
                change(old.shortcut.hotkey, false)?;
                old.registered.store(false, Ordering::Release);
                old.pressed.store(false, Ordering::Release);
                released.push(old.clone());
            }
        }
        persist()
    })();
    if let Err(mut error) = result {
        for old in released {
            match change(old.shortcut.hotkey, true) {
                Ok(()) => old.registered.store(true, Ordering::Release),
                Err(e) => {
                    error.push_str(&format!("; restoring {} failed: {e}", old.shortcut.label))
                }
            }
        }
        if newly_registered {
            match change(candidate.shortcut.hotkey, false) {
                Ok(()) => {
                    candidate.registered.store(false, Ordering::Release);
                }
                Err(e) => {
                    error.push_str(&format!("; releasing the new shortcut failed: {e}"));
                    // Keep ownership so Drop can clean up the native registration.
                    if !hotkeys.iter().any(|h| h.shortcut.hotkey.id() == id) {
                        hotkeys.push(candidate);
                    }
                }
            }
        }
        return Err(error);
    }
    hotkeys.retain(|h| h.shortcut.alternative || h.shortcut.hotkey.id() == id);
    if !hotkeys.iter().any(|h| h.shortcut.hotkey.id() == id) {
        hotkeys.insert(0, candidate);
    }
    Ok(())
}

fn register_missing_hotkeys(
    hotkeys: &[Arc<RegisteredHotkey>],
    resolution_errors: &[String],
    mut register: impl FnMut(HotKey) -> Result<(), String>,
) -> Result<(), String> {
    let mut errors = resolution_errors.to_vec();
    for hotkey in hotkeys {
        if hotkey.registered.load(Ordering::Acquire) {
            continue;
        }
        match register(hotkey.shortcut.hotkey) {
            Ok(()) => hotkey.registered.store(true, Ordering::Release),
            Err(error) => errors.push(format!(
                "{} could not be registered: {error}",
                hotkey.shortcut.label
            )),
        }
    }
    if errors.is_empty() {
        return Ok(());
    }
    let working: Vec<_> = hotkeys
        .iter()
        .filter(|hotkey| hotkey.registered.load(Ordering::Acquire))
        .map(|hotkey| hotkey.shortcut.label.as_str())
        .collect();
    let mut message = errors.join("; ");
    if !working.is_empty() {
        message.push_str(&format!(". Still available: {}", working.join(", ")));
    }
    Err(message)
}

impl Drop for DesktopIntegration {
    fn drop(&mut self) {
        self.set_scroll_controls_active(false);
        self.set_capture_active(false);
        for hotkey in &self.hotkeys {
            if hotkey.registered.swap(false, Ordering::AcqRel)
                && let Some(manager) = self.manager.as_ref()
            {
                let _ = manager.unregister(hotkey.shortcut.hotkey);
            }
        }
        if let Ok(mut target) = EVENT_TARGET.lock()
            && target
                .as_ref()
                .is_some_and(|weak| weak.ptr_eq(&Arc::downgrade(&self.sink)))
        {
            *target = None;
        }
    }
}

fn camera_icon() -> Result<Icon, String> {
    const SIDE: u32 = 36;
    let mut rgba = vec![0; (SIDE * SIDE * 4) as usize];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let body = (5..31).contains(&x) && (11..29).contains(&y);
            let top = (12..24).contains(&x) && (7..11).contains(&y);
            let lens_distance = (x as f32 - 17.5).powi(2) + (y as f32 - 19.5).powi(2);
            let lens_hole = (16.0..42.0).contains(&lens_distance);
            if (body || top) && !lens_hole {
                let offset = ((y * SIDE + x) * 4) as usize;
                // macOS tints this template's alpha; a blue camera remains
                // distinguishable on both light and dark Windows taskbars.
                let color = if cfg!(target_os = "macos") {
                    [0, 0, 0, 255]
                } else {
                    [69, 154, 244, 255]
                };
                rgba[offset..offset + 4].copy_from_slice(&color);
            }
        }
    }
    Icon::from_rgba(rgba, SIDE, SIDE).map_err(|error| {
        format!(
            "Could not create the {} tray image: {error}",
            crate::branding::NAME
        )
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn menu_routes_quick_capture_and_workspace_links_separately() {
        use super::*;
        assert_eq!(menu_action(CAPTURE_ID), Some(DesktopEvent::Capture));
        assert_eq!(menu_action(PANEL_ID), Some(DesktopEvent::CapturePanel));
        assert_eq!(
            menu_action(CAPTURE_SETTINGS_ID),
            Some(DesktopEvent::CaptureSettings)
        );
        assert_eq!(menu_action(LIBRARY_ID), Some(DesktopEvent::Library));
        assert_eq!(menu_action(SHOW_ID), Some(DesktopEvent::Show));
        assert_eq!(menu_action(QUIT_ID), Some(DesktopEvent::Quit));
        assert_eq!(menu_action(ABOUT_ID), Some(DesktopEvent::About));
        assert_eq!(menu_action(WHATS_NEW_ID), Some(DesktopEvent::WhatsNew));
        assert_eq!(menu_action(HELP_ID), Some(DesktopEvent::Help));
        assert_eq!(
            menu_action(CHECK_UPDATES_ID),
            Some(DesktopEvent::CheckUpdates)
        );
        assert_eq!(menu_action("unknown"), None);
    }

    use super::*;
    use global_hotkey::hotkey::{Code, Modifiers};

    fn three_shortcuts() -> Vec<Arc<RegisteredHotkey>> {
        [
            ("Ctrl+Shift+C", Modifiers::CONTROL, Code::KeyC),
            ("Ctrl+Shift+.", Modifiers::CONTROL, Code::Period),
            ("Cmd+Shift+.", Modifiers::SUPER, Code::Period),
        ]
        .into_iter()
        .map(|(label, modifier, key)| {
            Arc::new(RegisteredHotkey::new(shortcut::CaptureHotkey {
                label: label.into(),
                alternative: key == Code::Period,
                hotkey: HotKey::new(Some(modifier | Modifiers::SHIFT), key),
            }))
        })
        .collect()
    }

    fn replacement() -> shortcut::CaptureHotkey {
        shortcut::CaptureHotkey {
            label: "Ctrl+Shift+F8".into(),
            alternative: false,
            hotkey: HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::F8),
        }
    }

    #[test]
    fn conflicting_replacement_keeps_existing_shortcuts_and_preferences() {
        let mut keys = three_shortcuts();
        register_missing_hotkeys(&keys, &[], |_| Ok(())).unwrap();
        let ids: Vec<_> = keys.iter().map(|h| h.shortcut.hotkey.id()).collect();
        let error = replace_primary_hotkey(
            &mut keys,
            replacement(),
            |_, register| {
                assert!(register);
                Err("owned by another app".into())
            },
            || panic!("conflict must not save preferences"),
        )
        .unwrap_err();
        assert!(error.contains("previous shortcut is unchanged"));
        assert_eq!(
            keys.iter()
                .map(|h| h.shortcut.hotkey.id())
                .collect::<Vec<_>>(),
            ids
        );
        assert!(keys.iter().all(|h| h.registered.load(Ordering::Acquire)));
    }

    #[test]
    fn failed_preference_write_restores_old_registration_and_releases_new_one() {
        let mut keys = three_shortcuts();
        register_missing_hotkeys(&keys, &[], |_| Ok(())).unwrap();
        let old = keys[0].shortcut.hotkey.id();
        let new = replacement().hotkey.id();
        let mut calls = Vec::new();
        replace_primary_hotkey(
            &mut keys,
            replacement(),
            |key, register| {
                calls.push((key.id(), register));
                Ok(())
            },
            || Err("disk full".into()),
        )
        .unwrap_err();
        assert_eq!(
            calls,
            vec![(new, true), (old, false), (old, true), (new, false)]
        );
        assert!(keys.iter().all(|h| h.registered.load(Ordering::Acquire)));
        assert_eq!(keys.len(), 3);
    }

    #[test]
    fn replacement_preserves_aliases_and_reuses_an_already_registered_alias() {
        let mut keys = three_shortcuts();
        register_missing_hotkeys(&keys, &[], |_| Ok(())).unwrap();
        let old = keys[0].shortcut.hotkey.id();
        let new = replacement().hotkey.id();
        let mut calls = Vec::new();
        replace_primary_hotkey(
            &mut keys,
            replacement(),
            |key, register| {
                calls.push((key.id(), register));
                Ok(())
            },
            || Ok(()),
        )
        .unwrap();
        assert_eq!(calls, vec![(new, true), (old, false)]);
        assert_eq!(keys.len(), 3);
        let alias = shortcut::CaptureHotkey {
            label: "Ctrl+Shift+.".into(),
            alternative: false,
            hotkey: keys[1].shortcut.hotkey,
        };
        calls.clear();
        replace_primary_hotkey(
            &mut keys,
            alias,
            |key, register| {
                calls.push((key.id(), register));
                Ok(())
            },
            || Ok(()),
        )
        .unwrap();
        assert_eq!(calls, vec![(new, false)]);
        assert_eq!(keys.len(), 2);
        assert!(
            keys.iter()
                .all(|h| h.shortcut.alternative && h.registered.load(Ordering::Acquire))
        );
    }

    #[test]
    fn held_shortcut_captures_once_on_release() {
        let pressed = AtomicBool::new(false);
        assert!(!capture_on_release(&pressed, HotKeyState::Released));
        for _ in 0..8 {
            assert!(!capture_on_release(&pressed, HotKeyState::Pressed));
        }
        assert!(capture_on_release(&pressed, HotKeyState::Released));
        assert!(!capture_on_release(&pressed, HotKeyState::Released));
        assert!(!capture_on_release(&pressed, HotKeyState::Pressed));
        assert!(capture_on_release(&pressed, HotKeyState::Released));
    }

    #[test]
    fn all_capture_shortcuts_keep_independent_press_state() {
        let hotkeys = three_shortcuts();
        register_missing_hotkeys(&hotkeys, &[], |_| Ok(())).unwrap();
        let ids: std::collections::HashSet<_> = hotkeys
            .iter()
            .map(|hotkey| hotkey.shortcut.hotkey.id())
            .collect();
        assert_eq!(ids.len(), hotkeys.len());
        for hotkey in &hotkeys {
            assert!(!hotkey.capture_on_event(HotKeyState::Released));
            for _ in 0..8 {
                assert!(!hotkey.capture_on_event(HotKeyState::Pressed));
            }
        }
        for hotkey in &hotkeys {
            assert!(hotkey.capture_on_event(HotKeyState::Released));
            assert!(!hotkey.capture_on_event(HotKeyState::Released));
        }
    }

    #[test]
    fn partial_registration_keeps_working_shortcut_and_retries_only_failure() {
        for failed_index in 0..3 {
            let hotkeys = three_shortcuts();
            let failed = &hotkeys[failed_index];
            let working: Vec<_> = hotkeys
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != failed_index)
                .map(|(_, hotkey)| hotkey)
                .collect();
            let error = register_missing_hotkeys(&hotkeys, &[], |hotkey| {
                if hotkey.id() == failed.shortcut.hotkey.id() {
                    Err("already registered by another application".to_owned())
                } else {
                    Ok(())
                }
            })
            .unwrap_err();
            assert!(error.contains(&format!(
                "{} could not be registered",
                failed.shortcut.label
            )));
            let working_labels: Vec<_> = working
                .iter()
                .map(|hotkey| hotkey.shortcut.label.as_str())
                .collect();
            assert!(error.contains(&format!("Still available: {}", working_labels.join(", "))));
            assert!(!failed.capture_on_event(HotKeyState::Pressed));
            assert!(!failed.capture_on_event(HotKeyState::Released));
            for hotkey in &working {
                assert!(!hotkey.capture_on_event(HotKeyState::Pressed));
            }

            let mut retried = Vec::new();
            register_missing_hotkeys(&hotkeys, &[], |hotkey| {
                retried.push(hotkey.id());
                Ok(())
            })
            .unwrap();
            assert_eq!(retried, vec![failed.shortcut.hotkey.id()]);
            // Retrying the failed chord must not reset a held working chord.
            for hotkey in &working {
                assert!(hotkey.capture_on_event(HotKeyState::Released));
                assert!(!hotkey.capture_on_event(HotKeyState::Released));
            }
            assert!(!failed.capture_on_event(HotKeyState::Released));
            assert!(!failed.capture_on_event(HotKeyState::Pressed));
            assert!(failed.capture_on_event(HotKeyState::Released));
            register_missing_hotkeys(&hotkeys, &[], |_| {
                panic!("registered shortcuts must not be registered again")
            })
            .unwrap();
        }
    }

    #[test]
    fn unresolved_period_does_not_disable_c_or_lose_its_error_on_retry() {
        let hotkeys = vec![three_shortcuts().remove(0)];
        let errors = vec!["Period capture shortcuts unavailable: missing period key".to_owned()];
        let error = register_missing_hotkeys(&hotkeys, &errors, |_| Ok(())).unwrap_err();
        assert!(error.contains(&errors[0]));
        assert!(error.contains("Still available: Ctrl+Shift+C"));
        assert!(!hotkeys[0].capture_on_event(HotKeyState::Pressed));
        assert_eq!(
            register_missing_hotkeys(&hotkeys, &errors, |_| panic!(
                "working shortcut must not be registered again"
            ))
            .unwrap_err(),
            error
        );
        assert!(hotkeys[0].capture_on_event(HotKeyState::Released));
        assert!(!hotkeys[0].capture_on_event(HotKeyState::Released));
    }
}
