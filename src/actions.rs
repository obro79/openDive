//! Small, deliberately closed macOS action vocabulary.
//!
//! `parse` accepts only one action.  Callers must present `describe` to the
//! user before `execute` for any action that changes the desktop.

use std::env;
use std::path::PathBuf;
use std::process::Command;

/// The only commands a model or typed input can request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Open(OpenTarget),
    Press(KeyChord),
    Type(String),
    Scroll(i32),
    Click {
        x: u16,
        y: u16,
        button: MouseButton,
        count: u8,
    },
    Point {
        x: u16,
        y: u16,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenTarget {
    App(App),
    Folder(Folder),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Calendar,
    Mail,
    Calculator,
    Notes,
    Finder,
    Safari,
    Settings,
    Music,
    Camera,
    Spotify,
    Chrome,
    Slack,
    TextEdit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    Desktop,
    Downloads,
    Documents,
    Pictures,
    Videos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyChord {
    pub key: Key,
    pub command: bool,
    pub control: bool,
    pub option: bool,
    pub shift: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Space,
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Home,
    End,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
}

/// Grammar for a model's `command` JSON value. Coordinates are normalized to
/// 0..1000. The caller, rather than this grammar, owns the surrounding JSON.
pub const GUIDE: &str = "Exactly one command value: open <calendar|mail|calculator|notes|files|browser|settings|music|camera|spotify|chrome|slack|textedit|desktop|downloads|documents|pictures|videos>; type <1..256 visible characters>; press <modifier+...+key>; scroll <up|down> [1..1000]; point <x> <y>; click <x> <y>; right click <x> <y>; double click <x> <y>. Key is letter, digit, space, enter, tab, escape, backspace, delete, home, end, left, right, up, down, pageup, or pagedown. Modifiers are primary, ctrl, alt, shift, or meta. Coordinates are integers 0..1000. No URLs, scripts, shell commands, extra commands, or prose.";

fn spoken(input: &str) -> Option<String> {
    if input.len() > 8192 || input.chars().any(char::is_control) {
        return None;
    }
    let mut text = input
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .trim()
        .to_ascii_lowercase();
    for prefix in [
        "hey opendive, ",
        "hey opendive ",
        "hey open dive, ",
        "hey open dive ",
        "opendive, ",
        "opendive ",
        "open dive, ",
        "open dive ",
        "hey, opendive, ",
        "hey, open dive, ",
    ] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.to_owned();
            break;
        }
    }
    for prefix in ["can you ", "could you ", "please, "] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.to_owned();
        }
    }
    text = text.trim_end_matches(", please").trim().to_owned();
    Some(text)
}

pub fn parse(input: &str) -> Option<Action> {
    if input.is_empty() || input.len() > 8192 {
        return None;
    }
    if let Some(text) = input
        .strip_prefix("type ")
        .or_else(|| input.strip_prefix("Type "))
    {
        return valid_text(text).map(Action::Type);
    }
    let raw = input.trim();
    let text = spoken(raw)?;
    if let Some(target) = text.strip_prefix("open ").and_then(open_target) {
        return Some(Action::Open(target));
    }
    if let Some(keys) = text.strip_prefix("press ").and_then(parse_chord) {
        return Some(Action::Press(keys));
    }
    if let Some(action) = parse_shortcut(&text) {
        return Some(action);
    }
    if let Some(action) = parse_pointer(&text) {
        return Some(action);
    }
    None
}

fn valid_text(value: &str) -> Option<String> {
    (1..=256)
        .contains(&value.chars().count())
        .then(|| value.to_owned())
        .filter(|s| !s.chars().any(|c| c.is_control() || is_bidi_control(c)))
}

fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn open_target(value: &str) -> Option<OpenTarget> {
    let value = value
        .trim_start_matches("my ")
        .trim_start_matches("the ")
        .trim_end_matches(" folder");
    let folder = match value {
        "desktop" => Folder::Desktop,
        "downloads" => Folder::Downloads,
        "documents" => Folder::Documents,
        "pictures" => Folder::Pictures,
        "videos" => Folder::Videos,
        _ => return open_app(value).map(OpenTarget::App),
    };
    Some(OpenTarget::Folder(folder))
}

fn open_app(value: &str) -> Option<App> {
    Some(match value {
        "calendar" => App::Calendar,
        "mail" => App::Mail,
        "calculator" => App::Calculator,
        "notes" => App::Notes,
        "files" | "finder" | "file explorer" => App::Finder,
        "browser" | "safari" | "web browser" | "default browser" => App::Safari,
        "settings" | "system settings" | "system preferences" => App::Settings,
        "music" | "apple music" => App::Music,
        "camera" | "photo booth" => App::Camera,
        "spotify" => App::Spotify,
        "chrome" | "google chrome" => App::Chrome,
        "slack" => App::Slack,
        "textedit" | "notepad" => App::TextEdit,
        _ => return None,
    })
}

fn parse_shortcut(text: &str) -> Option<Action> {
    let chord = match text {
        "new tab" | "open a new tab" | "open new tab" => "primary+t",
        "next tab" | "go to next tab" | "switch to next tab" => "ctrl+tab",
        "previous tab" | "go to previous tab" | "switch to previous tab" => "ctrl+shift+tab",
        "last tab" | "go to last tab" | "switch to last tab" => "primary+9",
        "reopen closed tab" | "reopen the last tab" => "primary+shift+t",
        "address bar" | "select the address bar" | "focus the address bar" => "primary+l",
        "find on page" | "find on this page" => "primary+f",
        "zoom in" => "primary+=",
        "zoom out" => "primary+-",
        "reset zoom" | "actual size" => "primary+0",
        "page down" => "pagedown",
        "page up" => "pageup",
        "select all" => "primary+a",
        "copy selection" | "copy the selection" | "copy selected text" => "primary+c",
        "bold the selection" | "bold selected text" => "primary+b",
        "italicize the selection" | "italicize selected text" => "primary+i",
        "underline the selection" | "underline selected text" => "primary+u",
        "go back" => "primary+[",
        "go forward" => "primary+]",
        "switch apps" => "primary+tab",
        "scroll to the top" => "primary+up",
        "scroll to the bottom" => "primary+down",
        "start of line" => "primary+left",
        "end of line" => "primary+right",
        _ => return parse_scroll(text),
    };
    parse_chord(chord).map(Action::Press)
}

fn parse_scroll(text: &str) -> Option<Action> {
    let rest = text.strip_prefix("scroll ")?;
    let (direction, amount) = rest.split_once(' ').unwrap_or((rest, ""));
    let n = match amount {
        "" | "more" | "again" => 600,
        "a little" | "a little bit" | "a bit" | "a little more" | "a bit more" => 200,
        other => other.parse::<i32>().ok()?,
    };
    if !(1..=1000).contains(&n) {
        return None;
    }
    match direction {
        "up" => Some(Action::Scroll(-n)),
        "down" => Some(Action::Scroll(n)),
        _ => None,
    }
}

fn parse_pointer(text: &str) -> Option<Action> {
    let (kind, coords) = if let Some(rest) = text.strip_prefix("right click ") {
        ("right", rest)
    } else if let Some(rest) = text.strip_prefix("double click ") {
        ("double", rest)
    } else if let Some(rest) = text.strip_prefix("click ") {
        ("click", rest)
    } else {
        let rest = text
            .strip_prefix("point to ")
            .or_else(|| text.strip_prefix("point "))
            .or_else(|| text.strip_prefix("move cursor to "))?;
        ("point", rest)
    };
    let mut values = coords
        .trim_start_matches("at ")
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty());
    let x = values.next()?.parse::<u16>().ok()?;
    let y = values.next()?.parse::<u16>().ok()?;
    if values.next().is_some() || x > 1000 || y > 1000 {
        return None;
    }
    Some(match kind {
        "right" => Action::Click {
            x,
            y,
            button: MouseButton::Right,
            count: 1,
        },
        "double" => Action::Click {
            x,
            y,
            button: MouseButton::Left,
            count: 2,
        },
        "click" => Action::Click {
            x,
            y,
            button: MouseButton::Left,
            count: 1,
        },
        _ => Action::Point { x, y },
    })
}

fn parse_chord(value: &str) -> Option<KeyChord> {
    if value.is_empty() || value.trim() != value {
        return None;
    }
    let mut chord = KeyChord {
        key: Key::Tab,
        command: false,
        control: false,
        option: false,
        shift: false,
    };
    let parts: Vec<_> = value.split('+').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || part.trim() != *part)
    {
        return None;
    }
    let (key, modifiers) = parts.split_last()?;
    chord.key = parse_key(key)?;
    for modifier in modifiers {
        match *modifier {
            "primary" | "meta" | "cmd" | "command" if !chord.command => chord.command = true,
            "ctrl" | "control" if !chord.control => chord.control = true,
            "alt" | "option" if !chord.option => chord.option = true,
            "shift" if !chord.shift => chord.shift = true,
            _ => return None,
        }
    }
    Some(chord)
}

fn parse_key(value: &str) -> Option<Key> {
    Some(match value {
        "space" => Key::Space,
        "enter" | "return" => Key::Enter,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "home" => Key::Home,
        "end" => Key::End,
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        s if s.chars().count() == 1
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || ",./=[]-".contains(c)) =>
        {
            Key::Char(s.chars().next()?)
        }
        _ => return None,
    })
}

pub fn describe(action: &Action) -> String {
    match action {
        Action::Open(target) => format!("Open {}", target_name(target)),
        Action::Type(text) => format!("Type {}", quoted(text)),
        Action::Scroll(amount) => format!(
            "Scroll {} {} pixels",
            if *amount < 0 { "up" } else { "down" },
            amount.unsigned_abs()
        ),
        Action::Point { x, y } => format!("Move the pointer to ({x}, {y})"),
        Action::Click {
            x,
            y,
            button,
            count,
        } => format!(
            "{} at ({x}, {y})",
            if *count == 2 {
                "Double-click"
            } else if *button == MouseButton::Right {
                "Right-click"
            } else {
                "Click"
            }
        ),
        Action::Press(chord) => format!("Press {}", chord_name(chord)),
    }
}

/// Opening an allowlisted app or a standard user folder does not need target
/// restoration. The caller can therefore execute it without a foreground-app
/// guard after its normal model-action review.
pub fn opens_app(action: &Action) -> bool {
    matches!(action, Action::Open(_))
}

/// Actions that can alter another application, navigate away, or create a
/// misleading click always require an explicit local confirmation. The UI may
/// impose a stricter policy, especially for model-produced actions.
pub fn needs_review(action: &Action) -> bool {
    match action {
        Action::Open(_) | Action::Point { .. } | Action::Scroll(_) => false,
        Action::Click { .. } | Action::Type(_) => true,
        Action::Press(chord) => key_needs_review(chord),
    }
}

/// Returns a normalized click target for callers that need to restore and
/// verify the foreground target immediately before the click.
pub fn click_point(action: &Action) -> Option<(u16, u16)> {
    match action {
        Action::Click { x, y, .. } => Some((*x, *y)),
        _ => None,
    }
}

fn key_needs_review(chord: &KeyChord) -> bool {
    !matches!(
        chord,
        KeyChord {
            key: Key::Tab,
            command: false,
            control: true,
            option: false,
            shift: _
        } | KeyChord {
            key: Key::Char('9'),
            command: true,
            control: false,
            option: false,
            shift: false
        }
    )
}

fn quoted(value: &str) -> String {
    format!("“{value}”")
}
fn target_name(target: &OpenTarget) -> &'static str {
    match target {
        OpenTarget::App(app) => match app {
            App::Calendar => "Calendar",
            App::Mail => "Mail",
            App::Calculator => "Calculator",
            App::Notes => "Notes",
            App::Finder => "Finder",
            App::Safari => "Safari",
            App::Settings => "System Settings",
            App::Music => "Music",
            App::Camera => "Photo Booth",
            App::Spotify => "Spotify",
            App::Chrome => "Google Chrome",
            App::Slack => "Slack",
            App::TextEdit => "TextEdit",
        },
        OpenTarget::Folder(folder) => match folder {
            Folder::Desktop => "Desktop",
            Folder::Downloads => "Downloads",
            Folder::Documents => "Documents",
            Folder::Pictures => "Pictures",
            Folder::Videos => "Videos",
        },
    }
}
fn chord_name(c: &KeyChord) -> String {
    let mut bits = Vec::new();
    if c.command {
        bits.push("⌘");
    }
    if c.control {
        bits.push("⌃");
    }
    if c.option {
        bits.push("⌥");
    }
    if c.shift {
        bits.push("⇧");
    }
    bits.push(match c.key {
        Key::Char(c) => return format!("{}{}", bits.concat(), c.to_ascii_uppercase()),
        Key::Space => "Space",
        Key::Enter => "Return",
        Key::Tab => "Tab",
        Key::Escape => "Escape",
        Key::Backspace => "Delete",
        Key::Delete => "Forward Delete",
        Key::Home => "Home",
        Key::End => "End",
        Key::Left => "←",
        Key::Right => "→",
        Key::Up => "↑",
        Key::Down => "↓",
        Key::PageUp => "Page Up",
        Key::PageDown => "Page Down",
    });
    bits.concat()
}

/// Executes a validated command. The app needs macOS Accessibility permission.
pub fn execute(action: &Action) -> Result<String, String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = action;
        return Err("openDive desktop actions are available on macOS only.".into());
    }
    #[cfg(target_os = "macos")]
    unsafe {
        match action {
            Action::Open(target) => open(target)?,
            Action::Point { x, y } => warp(*x, *y)?,
            Action::Click {
                x,
                y,
                button,
                count,
            } => click(*x, *y, *button, *count)?,
            Action::Scroll(amount) => scroll(*amount)?,
            Action::Press(chord) => press(chord)?,
            Action::Type(text) => type_text(text)?,
        }
        Ok(describe(action))
    }
}

#[cfg(target_os = "macos")]
fn open(target: &OpenTarget) -> Result<(), String> {
    let mut command = Command::new("/usr/bin/open");
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    match target {
        OpenTarget::App(_) => {
            command.args(["-a", target_name(target)]);
        }
        OpenTarget::Folder(folder) => {
            let home =
                env::var_os("HOME").ok_or("Cannot resolve the current user’s home folder.")?;
            let leaf = match folder {
                Folder::Desktop => "Desktop",
                Folder::Downloads => "Downloads",
                Folder::Documents => "Documents",
                Folder::Pictures => "Pictures",
                Folder::Videos => "Movies",
            };
            command.arg(PathBuf::from(home).join(leaf));
        }
    }
    command
        .status()
        .map_err(|e| format!("Could not ask macOS to open {}: {e}", target_name(target)))?
        .success()
        .then_some(())
        .ok_or_else(|| format!("macOS could not open {}.", target_name(target)))
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy)]
#[repr(C)]
struct Point {
    x: f64,
    y: f64,
}
#[cfg(target_os = "macos")]
#[derive(Clone, Copy)]
#[repr(C)]
struct Size {
    width: f64,
    height: f64,
}
#[cfg(target_os = "macos")]
#[derive(Clone, Copy)]
#[repr(C)]
struct Rect {
    origin: Point,
    size: Size,
}
#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> Rect;
    fn CGWarpMouseCursorPosition(point: Point) -> i32;
    fn CGEventCreateMouseEvent(
        source: *const core::ffi::c_void,
        event_type: u32,
        point: Point,
        button: u32,
    ) -> *mut core::ffi::c_void;
    fn CGEventCreateScrollWheelEvent2(
        source: *const core::ffi::c_void,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> *mut core::ffi::c_void;
    fn CGEventCreateKeyboardEvent(
        source: *const core::ffi::c_void,
        key: u16,
        down: bool,
    ) -> *mut core::ffi::c_void;
    fn CGEventKeyboardSetUnicodeString(
        event: *mut core::ffi::c_void,
        length: usize,
        chars: *const u16,
    );
    fn CGEventSetFlags(event: *mut core::ffi::c_void, flags: u64);
    fn CGEventSetIntegerValueField(event: *mut core::ffi::c_void, field: u32, value: i64);
    fn CGEventPost(tap: u32, event: *mut core::ffi::c_void);
    fn CFRelease(value: *const core::ffi::c_void);
}
#[cfg(target_os = "macos")]
unsafe fn point(x: u16, y: u16) -> Point {
    let bounds = CGDisplayBounds(CGMainDisplayID());
    Point {
        x: (bounds.origin.x + bounds.size.width * x as f64 / 1000.0)
            .clamp(bounds.origin.x, bounds.origin.x + bounds.size.width - 1.),
        y: (bounds.origin.y + bounds.size.height * y as f64 / 1000.0)
            .clamp(bounds.origin.y, bounds.origin.y + bounds.size.height - 1.),
    }
}
#[cfg(target_os = "macos")]
unsafe fn warp(x: u16, y: u16) -> Result<(), String> {
    (CGWarpMouseCursorPosition(point(x, y)) == 0)
        .then_some(())
        .ok_or_else(|| {
            "macOS could not move the pointer. Enable Accessibility for openDive.".into()
        })
}
#[cfg(target_os = "macos")]
unsafe fn post(event: *mut core::ffi::c_void) -> Result<(), String> {
    if event.is_null() {
        return Err(
            "macOS could not create an input event. Enable Accessibility for openDive.".into(),
        );
    }
    CGEventPost(0, event);
    CFRelease(event);
    Ok(())
}
#[cfg(target_os = "macos")]
unsafe fn click(x: u16, y: u16, button: MouseButton, count: u8) -> Result<(), String> {
    let (down, up, native_button) = match button {
        MouseButton::Left => (1, 2, 0),
        MouseButton::Right => (3, 4, 1),
    };
    let p = point(x, y);
    for click_number in 1..=count {
        let down_event = CGEventCreateMouseEvent(core::ptr::null(), down, p, native_button);
        if !down_event.is_null() {
            CGEventSetIntegerValueField(down_event, 1, click_number.into());
        }
        post(down_event)?;
        let up_event = CGEventCreateMouseEvent(core::ptr::null(), up, p, native_button);
        if !up_event.is_null() {
            CGEventSetIntegerValueField(up_event, 1, click_number.into());
        }
        post(up_event)?;
    }
    Ok(())
}
#[cfg(target_os = "macos")]
unsafe fn scroll(amount: i32) -> Result<(), String> {
    post(CGEventCreateScrollWheelEvent2(
        core::ptr::null(),
        0,
        1,
        -amount,
        0,
        0,
    ))
}
#[cfg(target_os = "macos")]
unsafe fn press(chord: &KeyChord) -> Result<(), String> {
    let key = key_code(chord.key).ok_or("Unsupported key chord.")?;
    let flags = (if chord.command { 1 << 20 } else { 0 })
        | (if chord.shift { 1 << 17 } else { 0 })
        | (if chord.option { 1 << 19 } else { 0 })
        | (if chord.control { 1 << 18 } else { 0 });
    let down = CGEventCreateKeyboardEvent(core::ptr::null(), key, true);
    if down.is_null() {
        return Err(
            "macOS could not create a key event. Enable Accessibility for openDive.".into(),
        );
    }
    CGEventSetFlags(down, flags);
    CGEventPost(0, down);
    CFRelease(down);
    let up = CGEventCreateKeyboardEvent(core::ptr::null(), key, false);
    if up.is_null() {
        return Err(
            "macOS could not create a key event. Enable Accessibility for openDive.".into(),
        );
    }
    CGEventSetFlags(up, flags);
    CGEventPost(0, up);
    CFRelease(up);
    Ok(())
}
#[cfg(target_os = "macos")]
unsafe fn type_text(text: &str) -> Result<(), String> {
    let mut chunk = Vec::with_capacity(20);
    for character in text.chars() {
        let mut units = [0u16; 2];
        let encoded = character.encode_utf16(&mut units);
        if chunk.len() + encoded.len() > 20 {
            send_unicode(&chunk)?;
            chunk.clear();
        }
        chunk.extend_from_slice(encoded);
    }
    if !chunk.is_empty() {
        send_unicode(&chunk)?;
    }
    Ok(())
}
#[cfg(target_os = "macos")]
unsafe fn send_unicode(units: &[u16]) -> Result<(), String> {
    let down = CGEventCreateKeyboardEvent(core::ptr::null(), 0, true);
    if down.is_null() {
        return Err(
            "macOS could not create a text event. Enable Accessibility for openDive.".into(),
        );
    }
    CGEventKeyboardSetUnicodeString(down, units.len(), units.as_ptr());
    CGEventPost(0, down);
    CFRelease(down);
    let up = CGEventCreateKeyboardEvent(core::ptr::null(), 0, false);
    if up.is_null() {
        return Err(
            "macOS could not create a text event. Enable Accessibility for openDive.".into(),
        );
    }
    CGEventKeyboardSetUnicodeString(up, units.len(), units.as_ptr());
    CGEventPost(0, up);
    CFRelease(up);
    Ok(())
}
#[cfg(target_os = "macos")]
fn key_code(key: Key) -> Option<u16> {
    Some(match key {
        Key::Char('a') => 0,
        Key::Char('s') => 1,
        Key::Char('d') => 2,
        Key::Char('f') => 3,
        Key::Char('h') => 4,
        Key::Char('g') => 5,
        Key::Char('z') => 6,
        Key::Char('x') => 7,
        Key::Char('c') => 8,
        Key::Char('v') => 9,
        Key::Char('b') => 11,
        Key::Char('q') => 12,
        Key::Char('w') => 13,
        Key::Char('e') => 14,
        Key::Char('r') => 15,
        Key::Char('y') => 16,
        Key::Char('t') => 17,
        Key::Char('1') => 18,
        Key::Char('2') => 19,
        Key::Char('3') => 20,
        Key::Char('4') => 21,
        Key::Char('6') => 22,
        Key::Char('5') => 23,
        Key::Char('=') => 24,
        Key::Char('9') => 25,
        Key::Char('7') => 26,
        Key::Char('-') => 27,
        Key::Char('8') => 28,
        Key::Char('0') => 29,
        Key::Char(']') => 30,
        Key::Char('o') => 31,
        Key::Char('u') => 32,
        Key::Char('[') => 33,
        Key::Char('i') => 34,
        Key::Char('p') => 35,
        Key::Char('l') => 37,
        Key::Char('j') => 38,
        Key::Char('k') => 40,
        Key::Char(';') => 41,
        Key::Char('/') => 44,
        Key::Char(',') => 43,
        Key::Char('.') => 47,
        Key::Char(_) => return None,
        Key::Space => 49,
        Key::Enter => 36,
        Key::Tab => 48,
        Key::Escape => 53,
        Key::Backspace => 51,
        Key::Delete => 117,
        Key::Home => 115,
        Key::End => 119,
        Key::Left => 123,
        Key::Right => 124,
        Key::Down => 125,
        Key::Up => 126,
        Key::PageUp => 116,
        Key::PageDown => 121,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_one_closed_command() {
        assert_eq!(
            parse("Hey open Dive, open downloads"),
            Some(Action::Open(OpenTarget::Folder(Folder::Downloads)))
        );
        assert_eq!(parse("open terminal"), None);
        assert_eq!(parse("open https://example.com"), None);
        assert_eq!(parse("open downloads; rm -rf /"), None);
    }
    #[test]
    fn command_aliases_and_keys() {
        assert_eq!(
            parse("focus the address bar"),
            Some(Action::Press(parse_chord("primary+l").unwrap()))
        );
        assert_eq!(
            parse("press ctrl+shift+tab"),
            Some(Action::Press(parse_chord("ctrl+shift+tab").unwrap()))
        );
        assert!(parse("press command+f+g").is_none());
        assert!(parse("press ctrl+ctrl+tab").is_none());
        assert!(parse("press ctrl++tab").is_none());
        assert!(parse("press ctrl+").is_none());
    }
    #[test]
    fn cursor_actions_are_bounded() {
        assert_eq!(
            parse("right click at 0, 1000"),
            Some(Action::Click {
                x: 0,
                y: 1000,
                button: MouseButton::Right,
                count: 1
            })
        );
        assert!(parse("click 1001 1").is_none());
        assert!(parse("click 1 2 3").is_none());
        assert_eq!(
            parse("point to 12 34"),
            Some(Action::Point { x: 12, y: 34 })
        );
    }
    #[test]
    fn text_is_literal_and_limited() {
        assert_eq!(
            parse("type Hello, 世界"),
            Some(Action::Type("Hello, 世界".into()))
        );
        assert!(parse("type a\0b").is_none());
        assert!(parse("type one\ntwo").is_none());
        assert!(parse("type one\u{202e}two").is_none());
        assert!(parse(&format!("type {}", "a".repeat(257))).is_none());
    }
    #[test]
    fn descriptions_do_not_hide_effects() {
        assert_eq!(
            describe(&parse("scroll down 321").unwrap()),
            "Scroll down 321 pixels"
        );
        assert_eq!(
            describe(&parse("type keep every character ").unwrap()),
            "Type “keep every character ”"
        );
    }
    #[test]
    fn guide_excludes_arbitrary_execution() {
        assert!(GUIDE.contains("No URLs"));
    }
    #[test]
    fn review_policy_is_explicit() {
        assert!(opens_app(&parse("open calculator").unwrap()));
        assert!(!opens_app(&parse("scroll down").unwrap()));
        assert!(needs_review(&parse("click 1 2").unwrap()));
        assert!(needs_review(&parse("press primary+w").unwrap()));
        assert!(!needs_review(&parse("next tab").unwrap()));
        assert_eq!(
            click_point(&parse("double click 12 34").unwrap()),
            Some((12, 34))
        );
    }
    #[test]
    #[ignore = "Local parsing benchmark, run with --ignored; does not automate the desktop."]
    fn parse_timing() {
        for _ in 0..100_000 {
            assert!(parse("scroll down 200").is_some());
        }
    }
}
