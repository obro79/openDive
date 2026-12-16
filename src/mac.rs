//! The macOS boundary for the native app.
//!
//! This module deliberately owns only the platform checks around an action. It
//! never captures a screen, starts dictation, renders a view, or executes an
//! action itself. The UI calls `switch` immediately before a reviewed action.

#![cfg(target_os = "macos")]

use objc2_core_foundation::CFString;
use objc2_core_graphics::CGEvent;
use opendive::actions::{self, Action};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{
    NSAlert, NSAlertSecondButtonReturn, NSApplication, NSApplicationActivationOptions,
    NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{NSNotification, NSOperationQueue, NSString, NSUserDefaults, NSURL};

const ACCESSIBILITY_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
const PREFERENCE_KEY: &str = "connection";
const CARBON_NO_ERR: i32 = 0;
// Carbon uses Events.h modifier bits, distinct from CGEventFlags.
const CARBON_CONTROL_OPTION: u32 = (1 << 12) | (1 << 11);
const VIRTUAL_KEY_SPACE: u32 = 49;

static TARGET: AtomicI32 = AtomicI32::new(0);
static INITIALIZED: AtomicBool = AtomicBool::new(false);
static HOTKEY_INSTALLED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static TOGGLE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Starts AppKit integration after GPUI has initialized on the macOS main
/// thread. It records the last regular foreground application and subscribes
/// to further foreground-app changes for the life of this process.
pub fn initialize() {
    if INITIALIZED.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        INITIALIZED.store(false, Ordering::Release);
        return;
    };
    let _app = NSApplication::sharedApplication(mtm);
    track_frontmost();

    let workspace = NSWorkspace::sharedWorkspace();
    let center = workspace.notificationCenter();
    let observer = RcBlock::new(move |_note: *mut NSNotification| {
        track_frontmost();
    });
    // NSWorkspace retains the opaque observer while the process runs. The
    // callback owns no UI and only stores a process identifier atomically.
    unsafe {
        let _: Retained<AnyObject> = msg_send![
            &center,
            addObserverForName: NSWorkspaceDidActivateApplicationNotification,
            object: None::<&AnyObject>,
            queue: None::<&NSOperationQueue>,
            usingBlock: &*observer
        ];
    }
    std::mem::forget(observer);
}

/// The most recently active external regular application, or zero when none
/// is available. A terminated target is never returned.
pub fn target() -> i32 {
    track_frontmost();
    let pid = TARGET.load(Ordering::Acquire);
    running(pid)
        .filter(|app| !app.isTerminated())
        .map(|_| pid)
        .unwrap_or_else(|| {
            TARGET.store(0, Ordering::Release);
            0
        })
}

/// Display only. The approval and execution paths recheck the process ID.
pub fn application_name(pid: i32) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    running(pid)?.localizedName().map(|name| name.to_string())
}

/// Re-activates the reviewed target and proves it still owns the intended
/// point or focused control.
pub fn switch(pid: i32, action: &Action) -> bool {
    if !trusted() || pid <= 0 || pid != target() || !app_is_active() {
        return false;
    }
    let Some(app) = running(pid) else {
        return false;
    };
    if !app.activateWithOptions(NSApplicationActivationOptions::empty()) {
        return false;
    }
    for _ in 0..20 {
        if frontmost_pid() == pid && !app.isTerminated() {
            return target_matches(pid, action) && frontmost_pid() == pid;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

/// Presents an application-modal approval sheet. Cancel is deliberately the
/// default button. A stale target, an inactive app, or a missing main thread
/// always declines the request.
pub fn confirm(title: &str, detail: &str, button: &str, pid: i32) -> bool {
    if title.is_empty()
        || detail.is_empty()
        || button.is_empty()
        || title.chars().count() > 160
        || detail.chars().count() > 4096
        || button.chars().count() > 80
        || !app_is_active()
        || (pid != 0 && pid != target())
    {
        return false;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    let named_detail = if pid == 0 {
        detail.to_owned()
    } else {
        let Some(app) = running(pid) else {
            return false;
        };
        let name = app
            .localizedName()
            .map(|name| name.to_string())
            .unwrap_or_else(|| "Target app".to_owned());
        format!("Target app    {name}\n\n{detail}")
    };
    alert.setInformativeText(&NSString::from_str(&named_detail));
    // NSAlert makes its first button Return by default. This intentionally
    // makes Cancel the safe default and puts the requested action second.
    alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    alert.addButtonWithTitle(&NSString::from_str(button));
    alert.runModal() == NSAlertSecondButtonReturn
}

/// Opens the system Accessibility privacy pane. It does not attempt to bypass
/// macOS permission prompts.
pub fn access() {
    let url = NSURL::URLWithString(&NSString::from_str(ACCESSIBILITY_URL));
    if let Some(url) = url {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

/// Whether macOS has granted this process Accessibility permission.
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

fn valid_preference(value: &str) -> bool {
    value.len() <= 32 * 1024 && !value.chars().any(char::is_control)
}
pub fn load() -> Option<String> {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&NSString::from_str(PREFERENCE_KEY))
        .map(|value| value.to_string())
        .filter(|value| valid_preference(value))
}

pub fn save(settings: &str) {
    if !valid_preference(settings) {
        return;
    }
    let key = NSString::from_str(PREFERENCE_KEY);
    let value = NSString::from_str(settings);
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&value), &key);
    }
}

/// Registers Control-Option-Space. Carbon invokes the callback on the macOS
/// main thread. A second registration is refused.
pub fn register_shortcut(on_toggle: impl Fn() + 'static) -> bool {
    if HOTKEY_INSTALLED.swap(true, Ordering::AcqRel) {
        return false;
    }
    TOGGLE.with(|callback| *callback.borrow_mut() = Some(Box::new(on_toggle)));
    let kind = EventTypeSpec {
        event_class: EVENT_CLASS_KEYBOARD,
        event_kind: EVENT_HOT_KEY_PRESSED,
    };
    let handler_status = unsafe {
        InstallEventHandler(
            GetApplicationEventTarget(),
            Some(hotkey_handler),
            1,
            &kind,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    let id = EventHotKeyID {
        signature: u32::from_be_bytes(*b"Dive"),
        id: 1,
    };
    let mut hotkey = std::ptr::null_mut();
    let hotkey_status = if handler_status == CARBON_NO_ERR {
        unsafe {
            RegisterEventHotKey(
                VIRTUAL_KEY_SPACE,
                CARBON_CONTROL_OPTION,
                id,
                GetApplicationEventTarget(),
                0,
                &mut hotkey,
            )
        }
    } else {
        handler_status
    };
    if hotkey_status == CARBON_NO_ERR && !hotkey.is_null() {
        true
    } else {
        TOGGLE.with(|callback| callback.borrow_mut().take());
        HOTKEY_INSTALLED.store(false, Ordering::Release);
        false
    }
}

fn track_frontmost() {
    let Some(frontmost) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return;
    };
    let pid = frontmost.processIdentifier();
    if pid != std::process::id() as i32
        && !frontmost.isTerminated()
        && frontmost.activationPolicy() == NSApplicationActivationPolicy::Regular
    {
        TARGET.store(pid, Ordering::Release);
    }
}

fn running(pid: i32) -> Option<Retained<NSRunningApplication>> {
    (pid > 0).then(|| NSRunningApplication::runningApplicationWithProcessIdentifier(pid))?
}

fn frontmost_pid() -> i32 {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|application| application.processIdentifier())
        .unwrap_or(0)
}

fn app_is_active() -> bool {
    MainThreadMarker::new()
        .map(NSApplication::sharedApplication)
        .map(|application| application.isActive())
        .unwrap_or(false)
}

fn target_matches(pid: i32, action: &Action) -> bool {
    if !matches!(
        action,
        Action::Type(_) | Action::Click { .. } | Action::Scroll(_)
    ) {
        return true;
    }
    unsafe {
        let system = AXUIElementCreateSystemWide();
        if system.is_null() {
            return false;
        }
        AXUIElementSetMessagingTimeout(system, 0.3);
        let mut element = std::ptr::null_mut();
        let status = if matches!(action, Action::Scroll(_)) {
            if let Some(event) = CGEvent::new(None) {
                let location = CGEvent::location(Some(&event));
                AXUIElementCopyElementAtPosition(system, location.x, location.y, &mut element)
            } else {
                -1
            }
        } else if let Some((x, y)) = actions::click_point(action) {
            let bounds = CGDisplayBounds(CGMainDisplayID());
            let point_x = (bounds.origin.x + bounds.size.width * x.clamp(0, 1000) as f64 / 1000.0)
                .min(bounds.origin.x + bounds.size.width - 1.0);
            let point_y = (bounds.origin.y + bounds.size.height * y.clamp(0, 1000) as f64 / 1000.0)
                .min(bounds.origin.y + bounds.size.height - 1.0);
            AXUIElementCopyElementAtPosition(system, point_x, point_y, &mut element)
        } else {
            AXUIElementCopyAttributeValue(
                system,
                std::ptr::from_ref(&*CFString::from_str("AXFocusedUIElement")).cast(),
                &mut element,
            )
        };
        CFRelease(system);
        if status != 0 || element.is_null() {
            return false;
        }
        let mut owner = 0i32;
        let owner_status = AXUIElementGetPid(element, &mut owner);
        let mut subrole = std::ptr::null_mut();
        let subrole_status = AXUIElementCopyAttributeValue(
            element,
            std::ptr::from_ref(&*CFString::from_str("AXSubrole")).cast(),
            &mut subrole,
        );
        let secure = subrole_status == 0
            && !subrole.is_null()
            && CFEqual(
                subrole,
                std::ptr::from_ref(&*CFString::from_str("AXSecureTextField")).cast(),
            ) != 0;
        if !subrole.is_null() {
            CFRelease(subrole);
        }
        CFRelease(element);
        owner_status == 0 && owner == pid && !secure
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Size {
    width: f64,
    height: f64,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Rect {
    origin: Point,
    size: Size,
}

#[repr(C)]
struct EventTypeSpec {
    event_class: u32,
    event_kind: u32,
}

#[repr(C)]
struct EventHotKeyID {
    signature: u32,
    id: u32,
}

const EVENT_CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const EVENT_HOT_KEY_PRESSED: u32 = 5;

unsafe extern "C" fn hotkey_handler(
    _next: *mut c_void,
    _event: *mut c_void,
    _data: *mut c_void,
) -> i32 {
    TOGGLE.with(|callback| {
        if let Some(callback) = callback.borrow().as_ref() {
            callback();
        }
    });
    CARBON_NO_ERR
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateSystemWide() -> *mut c_void;
    fn AXUIElementSetMessagingTimeout(element: *mut c_void, seconds: f32) -> i32;
    fn AXUIElementCopyElementAtPosition(
        element: *mut c_void,
        x: f64,
        y: f64,
        result: *mut *mut c_void,
    ) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: *mut c_void,
        attribute: *const c_void,
        result: *mut *mut c_void,
    ) -> i32;
    fn AXUIElementGetPid(element: *mut c_void, pid: *mut i32) -> i32;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> Rect;
    fn CFEqual(left: *const c_void, right: *const c_void) -> u8;
    fn CFRelease(value: *const c_void);
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32>,
        event_count: u32,
        event_types: *const EventTypeSpec,
        user_data: *mut c_void,
        handler_ref: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        hot_key_id: EventHotKeyID,
        target: *mut c_void,
        options: u32,
        hot_key_ref: *mut *mut c_void,
    ) -> i32;
    fn GetApplicationEventTarget() -> *mut c_void;
}

#[cfg(test)]
mod tests {
    #[test]
    fn shortcut_is_control_option_space_on_press() {
        // HIToolbox/Events.h and CarbonEvents.h.
        assert_eq!(super::CARBON_CONTROL_OPTION, 0x1800);
        assert_eq!(super::VIRTUAL_KEY_SPACE, 0x31);
        assert_eq!(super::EVENT_CLASS_KEYBOARD, 0x6b65_7962);
        assert_eq!(super::EVENT_HOT_KEY_PRESSED, 5);
    }

    #[test]
    fn preference_limits_reject_control_text() {
        assert!(super::valid_preference("{}"));
        assert!(!super::valid_preference(&"x".repeat(32 * 1024 + 1)));
        assert!(!super::valid_preference("open\0dive"));
    }
}
