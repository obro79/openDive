mod capture;
mod dictation;
mod mac;
mod menu;
mod session;
mod smoke;
mod view;

use gpui::{prelude::*, *};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    Root, Theme,
};
use opendive::{
    actions,
    assistant::{self, Provider, Settings},
    models,
};
use session::{Conversation, Draft, Review, Role};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const PROVIDERS: [Provider; 4] = [
    Provider::Local,
    Provider::Codex,
    Provider::Compatible,
    Provider::Ollama,
];
const EXAMPLES: &[(&str, &str, &str)] = &[
    ("folder", "Open Downloads", "open downloads"),
    ("window", "Switch tabs", "next tab"),
    ("calendar", "Open Calendar", "open calendar"),
    ("arrow-down", "Scroll down", "scroll down 400"),
    ("undo-2", "Reopen the last tab", "reopen closed tab"),
    ("edit", "Type a short message", "type I’ll send the notes"),
    (
        "square-terminal",
        "Press a shortcut",
        "press primary+shift+s",
    ),
    ("folder", "Open Documents", "open documents"),
    ("edit", "Open Notes", "open notes"),
    ("window", "Open Calculator", "open calculator"),
];

fn command_matches(query: &str) -> impl Iterator<Item = usize> + '_ {
    let query = query.to_ascii_lowercase();
    EXAMPLES
        .iter()
        .enumerate()
        .filter_map(move |(index, &(_, name, command))| {
            if query.trim().is_empty() {
                return Some(index);
            }
            let title = name.to_ascii_lowercase();
            let literal = command.to_ascii_lowercase();
            query
                .split_whitespace()
                .all(|term| title.contains(term) || literal.contains(term))
                .then_some(index)
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Chat,
    Search,
    Commands,
    Shortcuts,
    Models,
    Settings,
    Attach,
}

#[derive(Clone)]
enum Intent {
    New,
    Switch(usize),
    Remove(usize),
    Sidebar,
    Recents,
    Panel(Panel),
    Select(usize),
    Save,
    Access,
    Example(usize),
    Starter(usize),
    Screen,
    Mic,
    Send,
    Cancel,
    Review,
    Decline,
    Copy(usize),
    Escape,
    Focus,
}

struct Dive {
    prompt: Entity<InputState>,
    query: Entity<InputState>,
    endpoint: Entity<InputState>,
    model: Entity<InputState>,
    secret: Entity<InputState>,
    config: Settings,
    key: String,
    editing: usize,
    current: Conversation,
    recent: Vec<Conversation>,
    panel: Panel,
    sidebar: bool,
    expanded: bool,
    cursor: usize,
    error: Option<String>,
    screen: bool,
    busy: Option<Arc<AtomicBool>>,
    pending: Option<Review>,
    dictating: bool,
    listening: bool,
    voice_id: u64,
    shortcut: bool,
    access: bool,
    can_send: bool,
    draft_kind: Draft,
    long_draft: bool,
    model_anchor: ScrollHandle,
    attach_anchor: ScrollHandle,
    scroll: ScrollHandle,
    choices: ScrollHandle,
    copied: Option<usize>,
    smoke: bool,
}

fn value(input: &Entity<InputState>, cx: &App) -> String {
    input.read(cx).value().to_string()
}
fn put(input: &Entity<InputState>, text: impl Into<SharedString>, w: &mut Window, cx: &mut App) {
    input.update(cx, |s, cx| s.set_value(text, w, cx));
}
fn focus(input: &Entity<InputState>, w: &mut Window, cx: &mut App) {
    input.update(cx, |s, cx| s.focus(w, cx));
}

fn empty_prompt(provider: &Provider) -> &'static str {
    if *provider == Provider::Local {
        "Type a command or use the microphone"
    } else {
        "Ask a question or give a Mac command"
    }
}

impl Dive {
    fn new(w: &mut Window, cx: &mut Context<Self>, smoke: bool) -> Self {
        let config: Settings = if smoke {
            Settings::default()
        } else {
            mac::load()
                .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
                .filter(|s| s.validate().is_ok())
                .unwrap_or_default()
        };
        view::apply_theme(w, cx);
        let prompt = cx.new(|cx| {
            InputState::new(w, cx)
                .auto_grow(2, 6)
                .placeholder(empty_prompt(&config.provider))
        });
        let query = cx.new(|cx| InputState::new(w, cx).placeholder("Search threads"));
        let endpoint = cx.new(|cx| InputState::new(w, cx).placeholder("https://api.openai.com/v1"));
        let model = cx.new(|cx| InputState::new(w, cx).placeholder("Model ID"));
        let secret = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder("Provider API key")
        });
        cx.subscribe(&prompt, |s, field, ev: &InputEvent, cx| {
            // Redraw the surrounding view only on changes to the action hint,
            // composer layout or error state. The editor draws its own caret.
            if matches!(ev, InputEvent::Change) {
                let draft = field.read(cx).value();
                let kind = Draft::classify(&draft);
                let long = draft.len() > 110 || draft.lines().count() > 2;
                let cleared = s.panel == Panel::Chat && s.error.take().is_some();
                if kind != s.draft_kind || long != s.long_draft || cleared {
                    s.draft_kind = kind;
                    s.long_draft = long;
                    s.can_send = kind != Draft::Empty;
                    cx.notify();
                }
            } else if matches!(ev, InputEvent::Focus | InputEvent::Blur) {
                cx.notify();
            }
        })
        .detach();
        cx.observe_window_activation(w, |s, w, cx| {
            if !w.is_window_active() && s.listening {
                s.end_voice();
            } else if s.panel == Panel::Settings && !s.smoke {
                s.access = mac::trusted();
            }
            cx.notify();
        })
        .detach();
        cx.subscribe(&query, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.cursor = 0;
                this.choices.scroll_to_item(0);
                cx.notify();
            }
        })
        .detach();
        cx.observe_window_appearance(w, |_, w, cx| {
            Theme::sync_system_appearance(Some(w), cx);
            view::apply_theme(w, cx);
            cx.notify();
        })
        .detach();
        let (tx, rx) = async_channel::bounded(1);
        let check_shortcut = smoke && std::env::args().any(|a| a == "--check-shortcut");
        let shortcut = (smoke && !check_shortcut)
            || mac::register_shortcut(move || {
                let _ = tx.try_send(());
            });
        if check_shortcut {
            assert!(shortcut, "Control-Option-Space unavailable");
            println!("Registered Control-Option-Space with Carbon");
        }
        if !smoke {
            cx.spawn_in(w, async move |this, cx| {
                while rx.recv().await.is_ok() {
                    if this
                        .update_in(cx, |s, w, cx| {
                            if w.is_window_active() {
                                s.end_voice();
                                cx.hide();
                            } else {
                                cx.activate(true);
                                w.activate_window();
                                s.show(Panel::Chat, w, cx);
                            }
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        let this = cx.weak_entity();
        cx.intercept_keystrokes(move |event, w, cx| {
            let _ = this.update(cx, |s, cx| s.key(event, w, cx));
        })
        .detach();
        focus(&prompt, w, cx);
        Self {
            prompt,
            query,
            endpoint,
            model,
            secret,
            config,
            key: String::new(),
            editing: 0,
            current: Conversation::default(),
            recent: vec![],
            panel: Panel::Chat,
            sidebar: true,
            expanded: true,
            cursor: 0,
            error: None,
            screen: false,
            busy: None,
            pending: None,
            dictating: false,
            listening: false,
            voice_id: 0,
            shortcut,
            access: false,
            can_send: false,
            draft_kind: Draft::Empty,
            long_draft: false,
            model_anchor: ScrollHandle::new(),
            attach_anchor: ScrollHandle::new(),
            scroll: ScrollHandle::new(),
            choices: ScrollHandle::new(),
            copied: None,
            smoke,
        }
    }

    fn starters(&self) -> [(&'static str, &'static str, &'static str); 2] {
        if self.config.provider == Provider::Local {
            [EXAMPLES[0], EXAMPLES[5]]
        } else {
            [
                (
                    "file",
                    "Summarize notes",
                    "Summarize these notes and list the next steps.\n\n",
                ),
                (
                    "edit",
                    "Draft a reply",
                    "Draft a short, friendly reply to this message.\n\n",
                ),
            ]
        }
    }

    fn can_insert_starter(&self) -> bool {
        self.panel == Panel::Chat
            && self.current.messages.is_empty()
            && !self.can_send
            && !self.dictating
            && !self.screen
    }

    fn update_placeholder(&self, w: &mut Window, cx: &mut App) {
        let placeholder = if self.current.messages.is_empty() {
            empty_prompt(&self.config.provider)
        } else {
            "Ask a follow-up"
        };
        self.prompt
            .update(cx, |s, cx| s.set_placeholder(placeholder, w, cx));
    }

    fn provider_index(&self) -> usize {
        PROVIDERS
            .iter()
            .position(|p| *p == self.config.provider)
            .unwrap_or(0)
    }
    fn results(&self, cx: &App) -> Vec<usize> {
        let q = value(&self.query, cx).trim().to_lowercase();
        self.recent
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.matches(&q).then_some(i))
            .collect()
    }
    fn menu_actions(&self, cx: &App) -> Vec<Intent> {
        match self.panel {
            Panel::Search => self.results(cx).into_iter().map(Intent::Switch).collect(),
            Panel::Commands => command_matches(&value(&self.query, cx))
                .map(Intent::Example)
                .collect(),
            Panel::Models => (0..4).map(Intent::Select).collect(),
            Panel::Attach => vec![Intent::Screen, Intent::Panel(Panel::Commands)],
            _ => vec![],
        }
    }
    fn show(&mut self, p: Panel, w: &mut Window, cx: &mut Context<Self>) {
        if p != Panel::Chat {
            self.end_voice();
            w.blur();
        }
        if self.panel == Panel::Settings && p != Panel::Settings {
            // Drop the field and its undo history when closing connection settings.
            self.secret = cx.new(|cx| {
                InputState::new(w, cx)
                    .masked(true)
                    .placeholder("Provider API key")
            });
        }
        self.error = None;
        self.panel = p;
        self.cursor = 0;
        self.choices.set_offset(point(px(0.), px(0.)));
        match p {
            Panel::Chat => focus(&self.prompt, w, cx),
            Panel::Search | Panel::Commands => {
                let placeholder = if p == Panel::Commands {
                    "Search commands"
                } else {
                    "Search threads"
                };
                self.query.update(cx, |q, cx| {
                    q.set_placeholder(placeholder, w, cx);
                    q.set_value("", w, cx);
                });
                focus(&self.query, w, cx);
            }
            Panel::Models => self.cursor = self.provider_index(),
            Panel::Settings => self.edit(self.provider_index(), w, cx),
            _ => {}
        }
        cx.notify();
    }
    fn edit(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.panel = Panel::Settings;
        w.blur();
        self.editing = i;
        self.error = None;
        self.access = !self.smoke && mac::trusted();
        let same = i == self.provider_index();
        let ep = if same {
            &self.config.endpoint
        } else {
            "https://api.openai.com/v1"
        };
        put(&self.endpoint, ep.to_owned(), w, cx);
        put(
            &self.model,
            if same {
                self.config.model.clone()
            } else {
                String::new()
            },
            w,
            cx,
        );
        self.model.update(cx, |s, cx| {
            s.set_placeholder(
                match i {
                    1 => "Use the Codex default",
                    3 => "Installed model tag",
                    _ => "Provider model ID",
                },
                w,
                cx,
            )
        });
        let hint = if same && !self.key.is_empty() {
            "Leave blank to keep the current key"
        } else {
            "Paste your provider key"
        };
        self.secret = cx.new(|cx| InputState::new(w, cx).masked(true).placeholder(hint));
        if i == 2 {
            focus(&self.endpoint, w, cx);
        } else if i != 0 {
            focus(&self.model, w, cx);
        }
    }
    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        if self.busy.is_some() {
            return Err("Stop the current request before switching models.".into());
        }
        let provider = PROVIDERS[self.editing].clone();
        let cfg = Settings {
            endpoint: match provider {
                Provider::Compatible => value(&self.endpoint, cx)
                    .trim()
                    .trim_end_matches('/')
                    .to_string(),
                Provider::Ollama => "http://127.0.0.1:11434".into(),
                _ => String::new(),
            },
            model: if provider == Provider::Local {
                String::new()
            } else {
                value(&self.model, cx).trim().to_owned()
            },
            provider,
        };
        let key = session::resolve_key(&cfg, &self.config, &self.key, value(&self.secret, cx))?;
        if !self.smoke {
            mac::save(&serde_json::to_string(&cfg).map_err(|_| "Couldn’t save settings.")?);
        }
        self.config = cfg;
        self.update_placeholder(w, cx);
        self.key = key;
        self.current.context.clear();
        for t in &mut self.recent {
            t.context.clear();
        }
        self.screen = false;
        self.dismiss();
        self.show(Panel::Chat, w, cx);
        Ok(())
    }
    fn end_voice(&mut self) {
        if self.dictating {
            self.voice_id += 1;
            self.dictating = false;
            if !self.smoke {
                dictation::stop();
            }
        }
    }
    fn voice(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.dictating {
            self.end_voice();
            return;
        }
        if self.smoke || self.busy.is_some() {
            return;
        }
        self.error = None;
        self.listening = false;
        self.dictating = true;
        self.voice_id += 1;
        let id = self.voice_id;
        let base = value(&self.prompt, cx);
        let (sender, rx) = std::sync::mpsc::channel();
        let (tx, events) = async_channel::unbounded();
        dictation::start(sender);
        thread::spawn(move || {
            for event in rx {
                if tx.send_blocking(event).is_err() {
                    break;
                }
            }
        });
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if !this
                    .update_in(cx, |s, w, cx| {
                        if s.voice_id != id || !s.dictating {
                            return false;
                        }
                        match event {
                            dictation::Event::Listening => {
                                s.listening = true;
                                if !w.is_window_active() {
                                    s.end_voice();
                                }
                            }
                            dictation::Event::Transcript(words) => put(
                                &s.prompt,
                                format!("{} {}", base.trim_end(), words)
                                    .trim_start()
                                    .to_string(),
                                w,
                                cx,
                            ),
                            dictation::Event::Stopped => s.dictating = false,
                            dictation::Event::Error(e) => {
                                s.dictating = false;
                                s.error = Some(e);
                            }
                        }
                        if !s.dictating {
                            focus(&s.prompt, w, cx);
                        }
                        cx.notify();
                        s.dictating
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn fill_prompt(&self, text: impl Into<SharedString>, w: &mut Window, cx: &mut App) {
        use gpui_component::input::RopeExt;
        self.prompt.update(cx, |s, cx| {
            s.set_value(text, w, cx);
            let end = s.text().offset_to_position(s.text().len());
            s.set_cursor_position(end, w, cx);
        });
    }
    fn dismiss(&mut self) {
        if self.pending.take().is_some() {
            self.current.add(Role::Status, "Dismissed. Nothing ran.");
        }
    }
    fn cancel(&mut self) {
        if let Some(stop) = self.busy.take() {
            stop.store(true, Ordering::Release);
            self.current.add(Role::Status, "Stopped.");
        }
        self.end_voice();
        self.dismiss();
    }
    fn switch_thread(&mut self, index: Option<usize>, w: &mut Window, cx: &mut Context<Self>) {
        self.cancel();
        self.screen = false;
        self.copied = None;
        self.current.draft = value(&self.prompt, cx);
        let next = index.map(|i| self.recent.remove(i)).unwrap_or_default();
        let previous = std::mem::replace(&mut self.current, next);
        if !previous.messages.is_empty() || !previous.draft.trim().is_empty() {
            self.recent.insert(0, previous);
            self.recent.truncate(31);
        }
        self.fill_prompt(self.current.draft.clone(), w, cx);
        self.update_placeholder(w, cx);
        self.scroll.scroll_to_bottom();
        self.show(Panel::Chat, w, cx);
    }
    fn handle(&mut self, action: Intent, w: &mut Window, cx: &mut Context<Self>) {
        use Intent::*;
        match action {
            New => self.switch_thread(None, w, cx),
            Switch(i) => self.switch_thread(Some(i), w, cx),
            Remove(i) => {
                self.recent.remove(i);
            }
            Sidebar => self.sidebar = !self.sidebar,
            Recents => self.expanded = !self.expanded,
            Panel(p) => self.show(p, w, cx),
            Select(i)
                if self.panel == crate::Panel::Models
                    && i == self.provider_index()
                    && (i != 2 || !self.key.is_empty()) =>
            {
                self.show(crate::Panel::Chat, w, cx)
            }
            Select(i) if self.panel == crate::Panel::Models && i < 2 && self.error.is_none() => {
                self.edit(i, w, cx);
                if let Err(e) = self.save(w, cx) {
                    self.error = Some(e);
                }
            }
            Select(i) => self.edit(i, w, cx),
            Save => {
                if let Err(e) = self.save(w, cx) {
                    self.error = Some(e);
                }
            }
            Access => {
                if !self.smoke {
                    mac::access();
                }
            }
            Starter(i) => {
                if self.can_insert_starter() {
                    let (_, _, draft) = self.starters()[i];
                    self.fill_prompt(draft, w, cx);
                    focus(&self.prompt, w, cx);
                }
            }
            Example(i) => {
                // Keep existing work reachable from Recents instead of replacing a draft.
                if !self.prompt.read(cx).value().trim().is_empty() {
                    self.switch_thread(None, w, cx);
                } else {
                    self.show(crate::Panel::Chat, w, cx);
                }
                self.fill_prompt(EXAMPLES[i].2, w, cx);
            }
            Screen => {
                if self.config.provider == Provider::Local {
                    self.show(crate::Panel::Models, w, cx);
                    self.error = Some("Choose a model to share your screen.".into());
                } else {
                    self.screen = !self.screen;
                    self.show(crate::Panel::Chat, w, cx);
                }
            }
            Mic => self.voice(w, cx),
            Send => self.submit(w, cx),
            Cancel => self.cancel(),
            Review => self.run_review(),
            Decline => self.dismiss(),
            Focus => self.show(crate::Panel::Chat, w, cx),
            Copy(i) => {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    self.current.messages[i].text.to_string(),
                ));
                self.copied = Some(i);
                cx.spawn(async move |this, cx| {
                    Timer::after(Duration::from_millis(1500)).await;
                    let _ = this.update(cx, |s, cx| {
                        if s.copied == Some(i) {
                            s.copied = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            Escape => {
                if self.panel != crate::Panel::Chat {
                    self.show(crate::Panel::Chat, w, cx);
                } else if self.busy.is_some() || self.dictating || self.pending.is_some() {
                    self.cancel();
                } else if self.screen || self.error.is_some() {
                    self.screen = false;
                    self.error = None;
                } else if !self.smoke {
                    cx.hide();
                }
            }
        }
        cx.notify();
    }

    fn key(&mut self, ev: &KeystrokeEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let cmd = k.modifiers.platform;
        let key = k.key.as_str();
        if matches!(key, "enter" | "escape" | "down" | "up") {
            let input = match self.panel {
                Panel::Chat => Some(&self.prompt),
                Panel::Search | Panel::Commands => Some(&self.query),
                Panel::Settings => [&self.model, &self.secret, &self.endpoint]
                    .into_iter()
                    .find(|field| field.read(cx).focus_handle(cx).is_focused(w)),
                _ => None,
            };
            if input.is_some_and(|field| {
                field.update(cx, |state, cx| state.marked_text_range(w, cx).is_some())
            }) {
                return;
            }
        }
        let action = if key == "escape" {
            Intent::Escape
        } else if cmd {
            match key {
                "n" => Intent::New,
                "b" => Intent::Sidebar,
                "k" => Intent::Panel(Panel::Search),
                "," => Intent::Panel(Panel::Settings),
                "?" => Intent::Panel(Panel::Shortcuts),
                "/" if k.modifiers.shift => Intent::Panel(Panel::Shortcuts),
                "/" => Intent::Panel(Panel::Commands),
                "1" | "2" if self.can_insert_starter() => Intent::Starter(usize::from(key == "2")),
                "l" => Intent::Focus,
                "m" if k.modifiers.shift => Intent::Panel(Panel::Models),
                "enter" if self.panel == Panel::Chat && self.pending.is_some() => Intent::Review,
                "enter" if self.panel == Panel::Settings => Intent::Save,
                "q" | "w" => {
                    cx.quit();
                    return;
                }
                _ => return,
            }
        } else if self.panel == Panel::Settings {
            if key == "tab" {
                let fields = match self.editing {
                    2 => vec![&self.endpoint, &self.model, &self.secret],
                    0 => vec![],
                    _ => vec![&self.model],
                };
                if !fields.is_empty() {
                    let pos = fields
                        .iter()
                        .position(|v| v.read(cx).focus_handle(cx).is_focused(w))
                        .unwrap_or(0);
                    let next =
                        (pos + if k.modifiers.shift {
                            fields.len() - 1
                        } else {
                            1
                        }) % fields.len();
                    focus(fields[next], w, cx);
                }
                cx.stop_propagation();
                w.prevent_default();
                return;
            }
            if key != "enter" {
                return;
            }
            Intent::Save
        } else if self.panel != Panel::Chat {
            let items = self.menu_actions(cx);
            if key == "up" || key == "down" {
                if !items.is_empty() {
                    self.cursor =
                        (self.cursor + if key == "up" { items.len() - 1 } else { 1 }) % items.len();
                    self.choices.scroll_to_item(self.cursor);
                    cx.notify();
                }
                cx.stop_propagation();
                w.prevent_default();
                return;
            }
            if key != "enter" {
                return;
            }
            let Some(item) = items.get(self.cursor) else {
                return;
            };
            item.clone()
        } else if key == "enter" {
            if k.modifiers.shift {
                self.prompt.update(cx, |s, cx| s.replace("\n", w, cx));
                cx.stop_propagation();
                w.prevent_default();
                return;
            }
            Intent::Send
        } else {
            return;
        };
        cx.stop_propagation();
        w.prevent_default();
        self.handle(action, w, cx);
    }
}

fn main() {
    let started = Instant::now();
    let smoke = std::env::args().any(|s| s == "--smoke");
    Application::new()
        .with_assets(view::Artwork)
        .run(move |cx| {
            gpui_component::init(cx);
            mac::initialize();
            if smoke && std::env::args().any(|a| a == "--light" || a == "--dark") {
                smoke::set_appearance(std::env::args().any(|a| a == "--light"));
            }
            let minimum = size(px(740.), px(520.));
            let initial = if smoke && std::env::args().any(|a| a == "--compact") {
                minimum
            } else {
                size(px(1040.), px(700.))
            };
            let bounds = Bounds::centered(None, initial, cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(minimum),
                    titlebar: Some(TitlebarOptions {
                        title: Some("openDive".into()),
                        appears_transparent: true,
                        traffic_light_position: Some(point(px(18.), px(18.))),
                    }),
                    ..Default::default()
                },
                move |w, cx| {
                    let view = cx.new(|cx| Dive::new(w, cx, smoke));
                    menu::install(&view, w, cx);
                    if smoke {
                        smoke::run(&view, started, w, cx);
                    }
                    cx.new(|cx| Root::new(view, w, cx))
                },
            )
            .expect("openDive could not open a Mac window");
            cx.activate(true);
            cx.on_window_closed(|cx| cx.quit()).detach();
        });
}

#[cfg(test)]
mod command_tests {
    use super::{actions, command_matches, EXAMPLES};

    #[test]
    fn examples_are_real_local_commands() {
        for &(_, _, command) in EXAMPLES {
            assert!(actions::parse(command).is_some(), "{command}");
        }
    }

    #[test]
    fn command_results_keep_the_original_selection() {
        assert_eq!(command_matches("  ").count(), EXAMPLES.len());
        assert_eq!(command_matches("Switch NEXT").collect::<Vec<_>>(), vec![1]);
        assert_eq!(command_matches("type").collect::<Vec<_>>(), vec![5]);
        assert_eq!(command_matches("unknown").count(), 0);
    }
}
