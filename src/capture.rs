//! In-memory ScreenCaptureKit screenshots.
//!
//! Call these functions only after the caller has obtained an explicit, one-time
//! approval from the person using the app. They synchronously wait for Apple's
//! asynchronous APIs, so callers must use a worker thread rather than GPUI's
//! main thread.

use std::{sync::mpsc, time::Duration};

use block2::RcBlock;
use objc2::{runtime::AnyObject, AnyThread};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_graphics::{CGDisplayPixelsHigh, CGDisplayPixelsWide, CGMainDisplayID};
use objc2_foundation::{NSArray, NSDictionary, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCRunningApplication, SCScreenshotManager, SCShareableContent,
    SCStreamConfiguration, SCWindow,
};

const MAX_EDGE: usize = 1440;
const TIMEOUT: Duration = Duration::from_secs(8);

/// Capture the main display as an in-memory JPEG.
///
/// The current process is excluded from the filter, matching the old native
/// implementation so that openDive never sends its own approval UI or bar.
/// This can cause macOS to show its normal Screen Recording approval prompt;
/// callers must invoke it only after their own explicit approval UI.
pub fn capture() -> Result<Vec<u8>, String> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let handler = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            if !error.is_null() || content.is_null() {
                let _ = sender.send(Err("Screen Recording was not available.".into()));
                return;
            }

            // ScreenCaptureKit exposes the main display by its Core Graphics ID.
            let Some(display) = unsafe { (&*content).displays() }
                .iter()
                .find(|display| unsafe { display.displayID() == CGMainDisplayID() })
            else {
                let _ = sender.send(Err("The main display is not available for capture.".into()));
                return;
            };

            let pid = std::process::id() as i32;
            let Some(ours) = unsafe { (&*content).applications() }
                .iter()
                .find(|application| unsafe { application.processID() == pid })
            else {
                // Failing closed avoids ever sending our own approval UI when the
                // process is not present in ScreenCaptureKit's shareable content.
                let _ = sender.send(Err("openDive could not exclude its own windows.".into()));
                return;
            };

            capture_display(&display, &ours, sender.clone());
        },
    );

    // SAFETY: ScreenCaptureKit copies the completion handler for its async request.
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&handler) };
    wait(receiver)
}

/// Capture an on-screen window owned by this process without requesting Screen
/// Recording permission. This is intended for a smoke-test image of GPUI's
/// own main window; it never selects another application's window.
///
/// `getCurrentProcessShareableContent…` is available on macOS 14.4 and later.
pub fn capture_own_window() -> Result<Vec<u8>, String> {
    if !objc2::available!(macos = 14.4) {
        return Err("App snapshots require macOS 14.4 or newer.".into());
    }
    let (sender, receiver) = mpsc::sync_channel(1);
    let handler = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            if !error.is_null() || content.is_null() {
                let _ = sender.send(Err(
                    "This macOS version cannot capture the app window.".into()
                ));
                return;
            }

            let pid = std::process::id() as i32;
            let Some(window) = unsafe { (&*content).windows() }
                .iter()
                .find(|window| unsafe {
                    window.isOnScreen()
                        && window
                            .owningApplication()
                            .is_some_and(|application| application.processID() == pid)
                })
            else {
                let _ = sender.send(Err(
                    "No on-screen openDive window is available to capture.".into()
                ));
                return;
            };

            let frame = unsafe { window.frame() };
            let (width, height) = dimensions(
                (frame.size.width.max(1.0) * 2.) as usize,
                (frame.size.height.max(1.0) * 2.) as usize,
            );
            capture_window(&window, width, height, sender.clone());
        },
    );

    // SAFETY: This API returns only the current process's redacted shareable content.
    unsafe { SCShareableContent::getCurrentProcessShareableContentWithCompletionHandler(&handler) };
    wait(receiver)
}

fn capture_display(
    display: &SCDisplay,
    ours: &SCRunningApplication,
    sender: mpsc::SyncSender<Result<Vec<u8>, String>>,
) {
    let applications = NSArray::from_slice(&[ours]);
    // SAFETY: Both objects originate from the live SCShareableContent callback.
    let filter = unsafe {
        SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            display,
            &applications,
            &NSArray::<SCWindow>::new(),
        )
    };
    let id = unsafe { display.displayID() };
    let (width, height) = dimensions(CGDisplayPixelsWide(id), CGDisplayPixelsHigh(id));
    capture_with_filter(&filter, width, height, sender);
}

fn capture_window(
    window: &SCWindow,
    width: usize,
    height: usize,
    sender: mpsc::SyncSender<Result<Vec<u8>, String>>,
) {
    // SAFETY: `window` comes from the current-process-only ScreenCaptureKit result.
    let filter = unsafe {
        SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), window)
    };
    capture_with_filter(&filter, width, height, sender);
}

fn capture_with_filter(
    filter: &SCContentFilter,
    width: usize,
    height: usize,
    sender: mpsc::SyncSender<Result<Vec<u8>, String>>,
) {
    let config = unsafe { SCStreamConfiguration::new() };
    // SAFETY: The requested dimensions are non-zero and bounded by MAX_EDGE.
    unsafe {
        config.setWidth(width);
        config.setHeight(height);
        config.setShowsCursor(false);
    }

    let image_handler = RcBlock::new(
        move |image: *mut objc2_core_graphics::CGImage, error: *mut NSError| {
            let result = if !error.is_null() || image.is_null() {
                Err("macOS could not capture the requested image.".into())
            } else {
                // SAFETY: ScreenCaptureKit guarantees a valid CGImage for a non-null image callback.
                jpeg(unsafe { &*image })
            };
            let _ = sender.send(result);
        },
    );

    // SAFETY: ScreenCaptureKit copies its filter, configuration, and completion handler.
    unsafe {
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            filter,
            &config,
            Some(&image_handler),
        )
    };
}

fn jpeg(image: &objc2_core_graphics::CGImage) -> Result<Vec<u8>, String> {
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    let properties = NSDictionary::<objc2_app_kit::NSBitmapImageRepPropertyKey, AnyObject>::new();
    // SAFETY: The empty dictionary is valid for JPEG representation properties.
    let bytes = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::JPEG, &properties)
    }
    .ok_or_else(|| "macOS could not encode the screenshot as JPEG.".to_string())?;
    Ok(bytes.to_vec())
}

fn dimensions(width: usize, height: usize) -> (usize, usize) {
    let longest = width.max(height).max(1);
    if longest <= MAX_EDGE {
        return (width.max(1), height.max(1));
    }
    (
        (width * MAX_EDGE / longest).max(1),
        (height * MAX_EDGE / longest).max(1),
    )
}

fn wait(receiver: mpsc::Receiver<Result<Vec<u8>, String>>) -> Result<Vec<u8>, String> {
    receiver
        .recv_timeout(TIMEOUT)
        .map_err(|_| "Screen capture timed out after 8 seconds.".to_string())?
}
