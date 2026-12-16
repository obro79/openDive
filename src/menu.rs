use super::{Dive, Intent, Panel};
use gpui::{actions, Action, App, Entity, KeyBinding, Menu, MenuItem, OsAction, Window};
use gpui_component::input;

actions!(
    opendive,
    [
        Settings,
        Hide,
        Quit,
        NewThread,
        SearchThreads,
        FocusComposer,
        ToggleSidebar,
        Commands,
        ChooseModel,
        KeyboardShortcuts,
    ]
);

fn route<A: Action>(_: A, intent: Intent, view: &Entity<Dive>, w: &Window, cx: &mut App) {
    let view = view.downgrade();
    let window = w.window_handle();
    cx.on_action(move |_: &A, cx| {
        let view = view.clone();
        let intent = intent.clone();
        // GPUI may already be dispatching a shortcut inside this window.
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, w, cx| {
                let _ = view.update(cx, |dive, cx| dive.handle(intent, w, cx));
            });
        });
    });
}

pub(super) fn install(view: &Entity<Dive>, w: &Window, cx: &mut App) {
    route(Settings, Intent::Panel(Panel::Settings), view, w, cx);
    route(NewThread, Intent::New, view, w, cx);
    route(SearchThreads, Intent::Panel(Panel::Search), view, w, cx);
    route(FocusComposer, Intent::Focus, view, w, cx);
    route(ToggleSidebar, Intent::Sidebar, view, w, cx);
    route(Commands, Intent::Panel(Panel::Commands), view, w, cx);
    route(ChooseModel, Intent::Panel(Panel::Models), view, w, cx);
    route(
        KeyboardShortcuts,
        Intent::Panel(Panel::Shortcuts),
        view,
        w,
        cx,
    );
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &Quit, cx| cx.quit());

    cx.bind_keys([
        KeyBinding::new("cmd-,", Settings, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-n", NewThread, None),
        KeyBinding::new("cmd-k", SearchThreads, None),
        KeyBinding::new("cmd-l", FocusComposer, None),
        KeyBinding::new("cmd-b", ToggleSidebar, None),
        KeyBinding::new("cmd-/", Commands, None),
        KeyBinding::new("cmd-shift-m", ChooseModel, None),
        KeyBinding::new("cmd-shift-/", KeyboardShortcuts, None),
    ]);

    cx.set_menus(vec![
        Menu {
            name: "openDive".into(),
            items: vec![
                MenuItem::action("Settings…", Settings),
                MenuItem::separator(),
                MenuItem::action("Hide openDive", Hide),
                MenuItem::separator(),
                MenuItem::action("Quit openDive", Quit),
            ],
        },
        Menu {
            name: "Thread".into(),
            items: vec![
                MenuItem::action("New Thread", NewThread),
                MenuItem::action("Search Threads…", SearchThreads),
                MenuItem::separator(),
                MenuItem::action("Focus Composer", FocusComposer),
            ],
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
                MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
                MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
                MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
                MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
            ],
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::action("Toggle Sidebar", ToggleSidebar),
                MenuItem::separator(),
                MenuItem::action("Commands…", Commands),
                MenuItem::action("Choose Model…", ChooseModel),
            ],
        },
        Menu {
            name: "Help".into(),
            items: vec![MenuItem::action("Keyboard Shortcuts…", KeyboardShortcuts)],
        },
    ]);
}
