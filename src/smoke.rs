//! Exercise the real packaged GPUI window using only local fixture data.
use super::*;
use std::path::Path;
mod demo;

/// Override only this isolated QA process, without changing macOS preferences.
pub fn set_appearance(light: bool) {
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    };
    let mtm = objc2::MainThreadMarker::new().expect("AppKit main thread");
    let name = unsafe {
        if light {
            NSAppearanceNameAqua
        } else {
            NSAppearanceNameDarkAqua
        }
    };
    let appearance = NSAppearance::appearanceNamed(name);
    NSApplication::sharedApplication(mtm).setAppearance(appearance.as_deref());
}
fn press(cx: &mut AsyncWindowContext, key: &str) {
    cx.update(|w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
}
async fn snapshot(name: &str) {
    let Some(dir) = std::env::var_os("OPENDIVE_SMOKE_DIR") else {
        return;
    };
    frame(Path::new(&dir), name).await;
}

async fn frame(dir: &Path, name: &str) {
    Timer::after(Duration::from_millis(140)).await;
    let (tx, rx) = async_channel::bounded(1);
    thread::spawn(move || {
        let _ = tx.send_blocking(capture::capture_own_window());
    });
    let img = rx
        .recv()
        .await
        .unwrap()
        .expect("capture only the app window");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(format!("{name}.jpg")), img).unwrap();
}

pub fn run(view: &Entity<Dive>, started: Instant, w: &mut Window, _cx: &mut App) {
    let view = view.clone();
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(60));
        eprintln!("Packaged window did not finish smoke checks.");
        std::process::exit(1);
    });
    w.on_next_frame(move |w, cx| {
        println!("first_frame_ms={}", started.elapsed().as_millis());
        w.spawn(cx, async move |cx| {
            check(view, cx).await;
        })
        .detach();
    });
}

async fn check(view: Entity<Dive>, cx: &mut AsyncWindowContext) {
    Timer::after(Duration::from_millis(120)).await;
    view.update_in(cx, |s, w, cx| {
        assert!(s.smoke && s.current.messages.is_empty() && s.sidebar);
        assert!(
            s.prompt.read(cx).focus_handle(cx).is_focused(w),
            "new thread needs keyboard focus"
        );
    })
    .unwrap();
    if let Some(dir) = std::env::var_os("OPENDIVE_DEMO_DIR") {
        demo::record(&view, cx, Path::new(&dir)).await;
        cx.update(|_, cx| cx.quit()).unwrap();
        return;
    }
    snapshot("composer").await;
    press(cx, "cmd-shift-/");
    view.update_in(cx, |s, _, _| assert!(s.panel == Panel::Shortcuts))
        .unwrap();
    snapshot("shortcuts").await;
    press(cx, "escape");
    press(cx, "cmd-2");
    view.update_in(cx, |s, w, cx| {
        assert_eq!(s.draft_kind, Draft::Review);
        assert_eq!(value(&s.prompt, cx), EXAMPLES[5].2);
        assert!(s.pending.is_none() && s.current.messages.is_empty());
        assert!(s.prompt.read(cx).focus_handle(cx).is_focused(w));
    })
    .unwrap();
    snapshot("preview").await;
    press(cx, "cmd-1");
    view.update_in(cx, |s, w, cx| {
        assert_eq!(value(&s.prompt, cx), EXAMPLES[5].2);
        put(&s.prompt, "", w, cx);
    })
    .unwrap();
    press(cx, "cmd-1");
    view.update_in(cx, |s, w, cx| {
        assert_eq!(s.draft_kind, Draft::Local);
        assert_eq!(value(&s.prompt, cx), EXAMPLES[0].2);
        put(&s.prompt, "", w, cx);
    })
    .unwrap();
    view.update_in(cx, |s, w, cx| s.handle(Intent::Panel(Panel::Attach), w, cx))
        .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, _, _| assert!(s.panel == Panel::Models && !s.screen))
        .unwrap();
    press(cx, "escape");
    press(cx, "cmd-b");
    view.update_in(cx, |s, _, _| assert!(!s.sidebar, "sidebar shortcut"))
        .unwrap();
    press(cx, "cmd-b");
    press(cx, "cmd-/");
    snapshot("commands").await;
    view.update_in(cx, |s, w, cx| {
        assert!(s.panel == Panel::Commands);
        assert!(s.query.read(cx).focus_handle(cx).is_focused(w));
        put(&s.query, "no such action", w, cx);
    })
    .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, w, cx| {
        assert!(s.panel == Panel::Commands && s.menu_actions(cx).is_empty());
        put(&s.query, "TAB", w, cx);
    })
    .unwrap();
    press(cx, "down");
    press(cx, "up");
    press(cx, "enter");
    view.update_in(cx, |s, w, cx| {
        assert_eq!(value(&s.prompt, cx), "next tab");
        assert!(s.can_send, "a selected command enables Send");
        put(&s.prompt, "What can you do?", w, cx);
    })
    .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, _, _| {
        assert_eq!(s.current.messages.len(), 2, "Return should send")
    })
    .unwrap();
    press(cx, "cmd-n");
    view.update_in(cx, |s, w, cx| {
        assert_eq!(s.recent.len(), 1);
        assert!(s.current.messages.is_empty());
        put(
            &s.prompt,
            "type Thanks for sharing the draft. I’ll review it this afternoon.",
            w,
            cx,
        );
    })
    .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, _, _| {
        let review = s.pending.as_ref().expect("a proposed action needs review");
        assert_eq!(review.destination, Some(SharedString::from("TextEdit")));
    })
    .unwrap();
    snapshot("review").await;
    press(cx, "escape");
    press(cx, "cmd-k");
    view.update_in(cx, |s, _, _| {
        assert!(s.pending.is_none() && s.panel == Panel::Search)
    })
    .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, _, _| {
        assert_eq!(s.current.title(), "What can you do?")
    })
    .unwrap();
    press(cx, "cmd-shift-m");
    view.update_in(cx, |s, _, _| assert!(s.panel == Panel::Models))
        .unwrap();
    view.update_in(cx, |s, _, _| {
        assert!(
            s.model_anchor.bounds().size.width > px(25.),
            "model anchor must have a layout"
        )
    })
    .unwrap();
    snapshot("models").await;
    press(cx, "down");
    press(cx, "down");
    press(cx, "enter");
    view.update_in(cx, |s, _, _| {
        assert!(s.panel == Panel::Settings && s.editing == 2)
    })
    .unwrap();
    snapshot("connections").await;
    press(cx, "enter");
    view.update_in(cx, |s, _, _| {
        assert!(s.error.is_some() && s.config == Settings::default())
    })
    .unwrap();
    press(cx, "escape");
    press(cx, "cmd-n");
    press(cx, "cmd-shift-m");
    press(cx, "down");
    press(cx, "enter");
    view.update_in(cx, |s, _, _| {
        assert!(s.config.provider == Provider::Codex && s.panel == Panel::Chat)
    })
    .unwrap();
    press(cx, "cmd-1");
    view.update_in(cx, |s, w, cx| {
        assert!(value(&s.prompt, cx).starts_with("Summarize"));
        assert_eq!(s.draft_kind, Draft::Question);
        put(&s.prompt, "", w, cx);
    })
    .unwrap();
    press(cx, "cmd-shift-m");
    press(cx, "up");
    press(cx, "enter");
    view.update_in(cx, |s, _, _| {
        assert!(s.config.provider == Provider::Local && !s.screen)
    })
    .unwrap();
    view.update_in(cx, |s, w, cx| {
        put(&s.prompt, "type private\nmessage", w, cx);
    })
    .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, w, cx| {
        assert!(s.error.is_some() && s.current.messages.is_empty());
        put(&s.prompt, "", w, cx);
    })
    .unwrap();
    view.update_in(cx, |s, w, cx| s.fill_prompt("Keep my draft", w, cx))
        .unwrap();
    press(cx, "cmd-/");
    view.update_in(cx, |s, w, cx| put(&s.query, "type", w, cx))
        .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, _, cx| {
        assert!(s.pending.is_none() && s.current.messages.is_empty());
        assert_eq!(value(&s.prompt, cx), EXAMPLES[5].2);
        assert_eq!(s.recent[0].draft, "Keep my draft");
    })
    .unwrap();
    press(cx, "cmd-k");
    view.update_in(cx, |s, w, cx| put(&s.query, "keep", w, cx))
        .unwrap();
    press(cx, "enter");
    view.update_in(cx, |s, w, cx| {
        assert_eq!(value(&s.prompt, cx), "Keep my draft");
        put(&s.prompt, "", w, cx);
    })
    .unwrap();
    press(cx, "shift-enter");
    view.update_in(cx, |s, _, cx| {
        assert!(s.current.messages.is_empty());
        assert!(value(&s.prompt,cx).contains('\n'));
        assert!(s.busy.is_none() && s.pending.is_none() && !s.screen);
        println!("openDive smoke passed — GPUI, starters, shortcuts, drafts, threads, review, models and settings");
        cx.quit();
    }).unwrap();
}
