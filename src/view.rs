use super::*;
use gpui_component::tooltip::Tooltip;
use std::borrow::Cow;

pub struct Artwork;
impl AssetSource for Artwork {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "icons/insert.svg" => include_bytes!("../assets/insert.svg"),
            "icons/keyboard.svg" => include_bytes!("../assets/keyboard.svg"),
            "icons/dive.svg" => include_bytes!("../assets/dive.svg"),
            "icons/mic.svg" => include_bytes!("../assets/mic.svg"),
            "icons/edit.svg" => include_bytes!("../assets/edit.svg"),
            "icons/shield.svg" => include_bytes!("../assets/shield.svg"),
            "icons/commands.svg" => include_bytes!("../assets/commands.svg"),
            "icons/window.svg" => include_bytes!("../assets/window.svg"),
            "icons/chat.svg" => include_bytes!("../assets/chat.svg"),
            _ => return gpui_component_assets::Assets.load(path),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_component_assets::Assets.list(path)
    }
}

#[derive(Clone, Copy)]
struct Palette {
    canvas: Rgba,
    rail: Rgba,
    surface: Rgba,
    text: Rgba,
    muted: Rgba,
    hint: Rgba,
    line: Rgba,
    stroke: Rgba,
    hover: Rgba,
    selected: Rgba,
    accent: Rgba,
    alert: Rgba,
}
impl Palette {
    fn for_window(w: &Window) -> Self {
        let dark = matches!(
            w.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let c = |d, l| rgb(if dark { d } else { l });
        Self {
            canvas: c(0x191a1e, 0xffffff),
            rail: c(0x111216, 0xf3f3f5),
            surface: c(0x24252b, 0xffffff),
            text: c(0xf2f2f4, 0x1d1d22),
            muted: c(0xb5b5be, 0x52525d),
            hint: c(0xa2a2ac, 0x63636d),
            line: c(0x303034, 0xe7e7eb),
            stroke: c(0x55555e, 0xc5c5cd),
            hover: c(0x303035, 0xededf1),
            selected: c(0x31333c, 0xe7e7ed),
            accent: c(0x8bb8ff, 0x195ed1),
            alert: c(0xff958d, 0xb9342b),
        }
    }
}
pub fn apply_theme(w: &Window, cx: &mut App) {
    let p = Palette::for_window(w);
    let theme = Theme::global_mut(cx);
    theme.colors.muted_foreground = p.hint.into();
    theme.colors.foreground = p.text.into();
    theme.colors.background = p.canvas.into();
    theme.colors.input = p.stroke.into();
    theme.colors.ring = p.accent.into();
    theme.colors.caret = p.accent.into();
    theme.radius = px(8.);
}
fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn space() -> Div {
    div().flex_1()
}
fn label(t: impl Into<SharedString>, size: f32, color: Rgba) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size + 6.))
        .text_color(color)
        .child(t.into())
}
// GPUI SVG masks need an explicit tint, even when the parent has a text color.
fn icon(name: &'static str, n: f32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(n))
        .flex_none()
}
fn mark(n: f32, p: Palette) -> impl IntoElement {
    icon("dive", n).text_color(p.accent)
}
fn click(id: impl Into<ElementId>, a: Intent, p: Palette, cx: &Context<Dive>) -> Stateful<Div> {
    row()
        .id(id)
        .gap(px(8.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |s| s.bg(p.hover).text_color(p.text))
        .on_click(cx.listener(move |s, _, w, cx| {
            cx.stop_propagation();
            s.handle(a.clone(), w, cx);
        }))
}
fn tool(
    id: impl Into<ElementId>,
    name: &'static str,
    hint: &'static str,
    a: Intent,
    p: Palette,
    cx: &Context<Dive>,
) -> Stateful<Div> {
    click(id, a, p, cx)
        .size(px(30.))
        .flex_none()
        .justify_center()
        .text_color(p.muted)
        .child(icon(name, if name == "plus" { 19. } else { 16. }).text_color(p.muted))
        .tooltip(move |w, cx| Tooltip::new(hint).build(w, cx))
}
fn primary(
    id: &'static str,
    t: &'static str,
    a: Intent,
    p: Palette,
    cx: &Context<Dive>,
) -> Stateful<Div> {
    click(id, a, p, cx)
        .bg(p.text)
        .text_color(p.canvas)
        .h(px(31.))
        .px(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .hover(move |s| s.bg(p.muted).text_color(p.canvas))
        .child(t)
}
fn keycap(keys: &'static str, p: Palette) -> Div {
    label(keys, 11.5, p.muted)
        .min_w(px(22.))
        .text_center()
        .px(px(6.))
        .py(px(1.))
        .bg(p.rail)
        .border_1()
        .border_color(p.line)
        .rounded(px(5.))
}

fn provider(i: usize) -> (&'static str, &'static str, &'static str) {
    match i {
        1 => ("chat", "ChatGPT", "Use your Codex sign-in"),
        2 => ("globe", "API key", "OpenAI-compatible endpoint"),
        3 => (
            "square-terminal",
            "Ollama",
            "Run an installed model locally",
        ),
        _ => ("window", "On this Mac", "Built-in commands only"),
    }
}

impl Dive {
    fn rail(&self, p: Palette, cx: &Context<Self>) -> AnyElement {
        let mut rail = col()
            .w(px(218.))
            .h_full()
            .flex_none()
            .bg(p.rail)
            .px(px(10.))
            .pb(px(9.))
            .child(
                row()
                    .h(px(48.))
                    .flex_none()
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(tool(
                        "collapse",
                        "panel-left",
                        "Hide sidebar   ⌘B",
                        Intent::Sidebar,
                        p,
                        cx,
                    )),
            )
            .child(
                row()
                    .pl(px(8.))
                    .gap(px(6.))
                    .h(px(39.))
                    .flex_none()
                    .child(mark(22., p))
                    .child(label("openDive", 14.5, p.text).font_weight(FontWeight::SEMIBOLD))
                    .child(space())
                    .child(tool(
                        "search",
                        "search",
                        "Search threads   ⌘K",
                        Intent::Panel(Panel::Search),
                        p,
                        cx,
                    )),
            )
            .child(div().h(px(8.)).flex_none())
            .child(
                click("nav-new", Intent::New, p, cx)
                    .h(px(33.))
                    .px(px(9.))
                    .gap(px(9.))
                    .flex_none()
                    .when(self.current.messages.is_empty(), |s| s.bg(p.selected))
                    .child(icon("edit", 16.).text_color(p.muted))
                    .child("New thread")
                    .child(space())
                    .child(label("⌘N", 12., p.hint)),
            )
            .child(
                click("nav-commands", Intent::Panel(Panel::Commands), p, cx)
                    .h(px(33.))
                    .px(px(9.))
                    .gap(px(9.))
                    .flex_none()
                    .child(icon("commands", 15.).text_color(p.muted))
                    .child("Commands")
                    .child(space())
                    .child(label("⌘/", 12., p.hint)),
            );
        if !self.recent.is_empty() || !self.current.messages.is_empty() {
            rail = rail.child(div().h(px(18.)).flex_none()).child(
                click("recent", Intent::Recents, p, cx)
                    .h(px(28.))
                    .px(px(9.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.hint)
                    .child("Recent")
                    .child(
                        icon(
                            if self.expanded {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            },
                            12.,
                        )
                        .text_color(p.hint),
                    ),
            );
        }
        let mut threads = col()
            .id("threads")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(2.));
        if self.expanded {
            if !self.current.messages.is_empty() {
                threads = threads.child(
                    row()
                        .h(px(32.))
                        .flex_none()
                        .rounded(px(7.))
                        .px(px(9.))
                        .gap(px(9.))
                        .bg(p.selected)
                        .child(icon("chat", 14.).text_color(p.muted))
                        .child(div().flex_1().truncate().child(self.current.title())),
                );
            }
            for (i, t) in self.recent.iter().enumerate() {
                threads = threads.child(
                    row()
                        .group("thread")
                        .rounded(px(7.))
                        .hover(move |s| s.bg(p.hover))
                        .h(px(32.))
                        .flex_none()
                        .child(
                            click(("thread", i), Intent::Switch(i), p, cx)
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .pl(px(9.))
                                .child(icon("chat", 14.).text_color(p.hint))
                                .child(div().truncate().flex_1().child(t.title())),
                        )
                        .child(
                            tool(
                                ("remove", i),
                                "close",
                                "Remove thread",
                                Intent::Remove(i),
                                p,
                                cx,
                            )
                            .invisible()
                            .group_hover("thread", |s| s.visible()),
                        ),
                );
            }
        }
        rail.child(threads)
            .child(
                click("shortcuts", Intent::Panel(Panel::Shortcuts), p, cx)
                    .px(px(9.))
                    .h(px(34.))
                    .flex_none()
                    .gap(px(10.))
                    .child(icon("keyboard", 16.).text_color(p.muted))
                    .child("Shortcuts")
                    .child(space())
                    .child(label("⇧⌘/", 12., p.hint)),
            )
            .child(
                click("settings", Intent::Panel(Panel::Settings), p, cx)
                    .px(px(9.))
                    .h(px(34.))
                    .gap(px(10.))
                    .child(icon("settings", 16.).text_color(p.muted))
                    .child("Settings")
                    .child(space())
                    .child(label("⌘,", 12., p.hint)),
            )
            .into_any_element()
    }
    fn bar(&self, p: Palette, cx: &Context<Self>) -> impl IntoElement {
        let has_thread = !self.current.messages.is_empty();
        row()
            .h(px(46.))
            .flex_none()
            .px(px(16.))
            .gap(px(9.))
            .when(!self.sidebar, |s| {
                s.pl(px(85.)).child(tool(
                    "expand",
                    "panel-left",
                    "Show sidebar   ⌘B",
                    Intent::Sidebar,
                    p,
                    cx,
                ))
            })
            .child(
                row()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .window_control_area(WindowControlArea::Drag)
                    .when(has_thread, |s| {
                        s.child(icon("chat", 14.).text_color(p.hint)).child(
                            label(self.current.title(), 13., p.text)
                                .font_weight(FontWeight::MEDIUM)
                                .truncate(),
                        )
                    }),
            )
            .when(!self.sidebar, |s| {
                s.child(tool("new", "edit", "New thread   ⌘N", Intent::New, p, cx))
            })
    }
    fn composer(&self, p: Palette, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let pending = self.busy.is_some();
        let ready = self.can_send && !self.dictating;
        let focused = self.prompt.read(cx).focus_handle(cx).is_focused(w);
        let chosen = provider(self.provider_index()).1;
        let model = if self.config.model.is_empty() {
            chosen.to_string()
        } else {
            format!("{} · {}", chosen, self.config.model)
        };
        let mut editor = col()
            .w_full()
            .flex_none()
            .rounded(px(18.))
            .bg(p.surface)
            .border_1()
            .border_color(if focused {
                Rgba {
                    a: 0.58,
                    ..p.accent
                }
            } else {
                p.stroke
            })
            .shadow_sm()
            .p(px(11.))
            .gap(px(8.));
        if self.screen {
            editor = editor.child(
                click("detach", Intent::Screen, p, cx)
                    .w(px(182.))
                    .bg(p.selected)
                    .px(px(9.))
                    .h(px(27.))
                    .text_color(p.muted)
                    .text_size(px(12.))
                    .child(icon("window", 14.).text_color(p.muted))
                    .child("Main display · once")
                    .child(icon("close", 12.).text_color(p.muted)),
            );
        }
        editor = editor
            .child(
                div()
                    .w_full()
                    .px(px(5.))
                    .pt(px(3.))
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .child(
                        Input::new(&self.prompt)
                            .px(px(2.))
                            .py(px(3.))
                            .text_size(px(15.))
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false)
                            .disabled(self.dictating),
                    ),
            )
            .child(
                row()
                    .gap(px(4.))
                    .h(px(33.))
                    .child(
                        tool(
                            "plus",
                            "plus",
                            "Add to request",
                            Intent::Panel(Panel::Attach),
                            p,
                            cx,
                        )
                        .rounded_full()
                        .track_scroll(&self.attach_anchor)
                        .when(self.panel == Panel::Attach, |s| s.bg(p.hover)),
                    )
                    .when(!self.dictating && !pending, |s| {
                        let badge = match self.draft_kind {
                            Draft::Local => Some(("window", "Runs locally")),
                            Draft::Review => Some(("shield", "Review first")),
                            _ => None,
                        };
                        if let Some((glyph, text)) = badge {
                            s.child(
                                row()
                                    .gap(px(5.))
                                    .pl(px(3.))
                                    .flex_none()
                                    .child(icon(glyph, 14.).text_color(p.accent))
                                    .child(label(text, 12., p.accent)),
                            )
                        } else {
                            s
                        }
                    })
                    .child(space())
                    .child(
                        click("picker", Intent::Panel(Panel::Models), p, cx)
                            .track_scroll(&self.model_anchor)
                            .h(px(30.))
                            .px(px(8.))
                            .min_w_0()
                            .max_w(relative(0.48))
                            .gap(px(6.))
                            .text_size(px(12.5))
                            .text_color(p.muted)
                            .font_weight(FontWeight::MEDIUM)
                            .when(self.panel == Panel::Models, |s| s.bg(p.hover))
                            .child(icon(provider(self.provider_index()).0, 15.).text_color(p.muted))
                            .child(div().min_w_0().truncate().child(model))
                            .child(icon("chevron-down", 12.).text_color(p.muted))
                            .tooltip(|w, cx| Tooltip::new("Choose a model   ⇧⌘M").build(w, cx)),
                    )
                    .when(self.dictating, |s| {
                        s.child(label(
                            if self.listening {
                                "Listening…"
                            } else {
                                "Starting…"
                            },
                            12.,
                            p.alert,
                        ))
                    })
                    .child(
                        tool(
                            "mic",
                            "mic",
                            if self.dictating {
                                "Stop dictation"
                            } else {
                                "Dictate on this Mac"
                            },
                            Intent::Mic,
                            p,
                            cx,
                        )
                        .when(self.dictating, |s| s.text_color(p.alert).bg(p.hover)),
                    )
                    .child(
                        click(
                            "send",
                            if pending {
                                Intent::Cancel
                            } else {
                                Intent::Send
                            },
                            p,
                            cx,
                        )
                        .size(px(32.))
                        .rounded_full()
                        .justify_center()
                        .flex_none()
                        .bg(if pending {
                            p.text
                        } else if ready {
                            p.accent
                        } else {
                            p.stroke
                        })
                        .text_color(p.canvas)
                        .when(!ready && !pending, |s| s.cursor_default())
                        .hover(move |s| {
                            s.bg(if ready || pending { p.muted } else { p.stroke })
                                .text_color(p.canvas)
                        })
                        .when_else(
                            pending,
                            |s| s.child(div().size(px(11.)).bg(p.canvas).rounded(px(2.))),
                            |s| {
                                s.child(icon("arrow-up", 18.).text_color(if ready || pending {
                                    p.canvas
                                } else {
                                    p.text
                                }))
                            },
                        )
                        .tooltip(move |w, cx| {
                            Tooltip::new(if pending {
                                "Stop   Esc"
                            } else {
                                "Send   Return"
                            })
                            .build(w, cx)
                        }),
                    ),
            );
        col()
            .w_full()
            .max_w(px(630.))
            .flex_none()
            .gap(px(8.))
            .child(editor)
            .when(self.panel == Panel::Chat, |s| {
                s.children(
                    self.error
                        .as_ref()
                        .map(|e| label(e.clone(), 12.5, p.alert).px(px(8.))),
                )
            })
    }
    fn empty(&self, p: Palette, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let short = w.viewport_size().height < px(604.);
        let compact = short || self.long_draft || self.screen;
        let local = self.config.provider == Provider::Local;
        let mut underneath = col().w_full().max_w(px(630.)).mt(px(16.)).px(px(5.));
        if !self.can_send && !self.screen && !self.dictating {
            let starters = self.starters();
            for (i, (glyph, title, action, keys)) in [
                (starters[0].0, starters[0].1, Intent::Starter(0), "⌘1"),
                (starters[1].0, starters[1].1, Intent::Starter(1), "⌘2"),
                (
                    "commands",
                    "Browse commands",
                    Intent::Panel(Panel::Commands),
                    "⌘/",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                if i > 0 {
                    underneath = underneath.child(div().mx(px(9.)).h(px(1.)).bg(p.line));
                }
                underneath = underneath.child(
                    click(("starter", i), action, p, cx)
                        .w_full()
                        .h(px(40.))
                        .px(px(9.))
                        .gap(px(11.))
                        .text_size(px(13.5))
                        .text_color(p.muted)
                        .child(icon(glyph, 16.).text_color(p.muted))
                        .child(title)
                        .child(space())
                        .child(keycap(keys, p)),
                );
            }
        } else if !self.dictating && self.error.is_none() {
            if self.draft_kind == Draft::Question && local {
                underneath = underneath.child(
                    click("choose-model", Intent::Panel(Panel::Models), p, cx)
                        .px(px(9.))
                        .h(px(34.))
                        .gap(px(8.))
                        .child(icon("insert", 15.).text_color(p.accent))
                        .child(label("Choose a model for questions", 13., p.accent))
                        .child(space())
                        .child(keycap("⇧⌘M", p)),
                );
            } else if self.can_send {
                let hint = match self.draft_kind {
                    Draft::Local if self.screen => "Run locally without the image",
                    Draft::Review if self.screen => "Review without the image",
                    Draft::Local => "Run command",
                    Draft::Review => "Preview action",
                    Draft::Invalid => "Check input",
                    _ if self.screen => "Review screen sharing",
                    _ => "Send",
                };
                underneath = underneath.child(
                    row()
                        .h(px(28.))
                        .gap(px(6.))
                        .px(px(6.))
                        .when_else(
                            self.draft_kind == Draft::Question,
                            |s| {
                                s.child(keycap("⇧↩", p))
                                    .child(label("New line", 12., p.hint))
                            },
                            |s| {
                                s.child(
                                    click("other-command", Intent::Panel(Panel::Commands), p, cx)
                                        .px(px(4.))
                                        .h(px(26.))
                                        .child(keycap("⌘/", p))
                                        .child(label("Commands", 12., p.muted)),
                                )
                            },
                        )
                        .child(space())
                        .child(label(hint, 12., p.muted))
                        .child(keycap("↩", p)),
                );
            }
        }
        col()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .px(px(32.))
            .pb(px(if compact { 8. } else { 28. }))
            .when(!compact, |s| s.child(mark(49., p)).child(div().h(px(10.))))
            .child(
                row()
                    .gap(px(9.))
                    .mb(px(if compact { 18. } else { 24. }))
                    .when(compact, |s| s.child(mark(30., p)))
                    .child(
                        label(
                            if local {
                                "What should your Mac do?"
                            } else {
                                "What can I help with?"
                            },
                            if compact { 23. } else { 27. },
                            p.text,
                        )
                        .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(self.composer(p, w, cx))
            .child(underneath.when(!self.long_draft && !self.screen, |s| s.h(px(122.))))
    }
    fn transcript(&self, p: Palette, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let mut turns = col().w_full().max_w(px(630.)).gap(px(20.)).py(px(23.));
        for (i, m) in self.current.messages.iter().enumerate() {
            turns =
                turns.child(match m.role {
                    Role::User => row()
                        .justify_end()
                        .w_full()
                        .child(
                            div()
                                .max_w(relative(0.85))
                                .bg(p.selected)
                                .rounded(px(17.))
                                .px(px(15.))
                                .py(px(9.))
                                .text_size(px(14.))
                                .line_height(px(21.))
                                .child(m.text.clone()),
                        )
                        .into_any_element(),
                    Role::Answer => col()
                        .gap(px(5.))
                        .child(row().gap(px(7.)).child(mark(18., p)).child(
                            label("openDive", 13., p.text).font_weight(FontWeight::SEMIBOLD),
                        ))
                        .child(label(m.text.clone(), 14., p.text).line_height(px(22.)))
                        .child(
                            tool(
                                ("copy", i),
                                if self.copied == Some(i) {
                                    "check"
                                } else {
                                    "copy"
                                },
                                "Copy response",
                                Intent::Copy(i),
                                p,
                                cx,
                            )
                            .size(px(23.)),
                        )
                        .into_any_element(),
                    Role::Error => label(m.text.clone(), 13., p.alert).into_any_element(),
                    Role::Status => label(m.text.clone(), 13., p.hint).into_any_element(),
                });
        }
        if self.busy.is_some() {
            turns = turns.child(row().gap(px(8.)).child(mark(18., p)).child(label(
                "Thinking…",
                13.,
                p.muted,
            )));
        }
        if let Some(r) = &self.pending {
            turns = turns.child(
                col()
                    .rounded(px(15.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.stroke)
                    .p(px(16.))
                    .gap(px(10.))
                    .child(
                        row()
                            .gap(px(7.))
                            .text_color(p.muted)
                            .child(icon("shield", 16.).text_color(p.accent))
                            .child(
                                label("Review action", 13., p.muted)
                                    .font_weight(FontWeight::MEDIUM),
                            )
                            .child(space())
                            .when_some(r.destination.clone(), |s, app| {
                                s.child(icon("window", 14.).text_color(p.hint))
                                    .child(label(app, 12.5, p.text).max_w(relative(0.5)).truncate())
                            }),
                    )
                    .child(
                        label(actions::describe(&r.action), 15., p.text)
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(label("Nothing has run yet", 12., p.hint))
                            .child(space())
                            .child(
                                click("reject", Intent::Decline, p, cx)
                                    .h(px(31.))
                                    .px(px(10.))
                                    .child("Dismiss")
                                    .child(label("Esc", 11.5, p.hint)),
                            )
                            .child(
                                primary("allow", "Review…", Intent::Review, p, cx)
                                    .child(label("⌘↩", 11.5, p.canvas))
                                    .tooltip(|w, cx| {
                                        Tooltip::new("Review in macOS   ⌘↩").build(w, cx)
                                    }),
                            ),
                    ),
            );
        }
        col()
            .flex_1()
            .min_h_0()
            .pb(px(6.))
            .child(
                col()
                    .id("scroll")
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(35.))
                    .child(turns.flex_none()),
            )
            .child(
                col()
                    .items_center()
                    .px(px(35.))
                    .pt(px(8.))
                    .child(self.composer(p, w, cx)),
            )
    }
    fn footer(&self, p: Palette, cx: &Context<Self>) -> impl IntoElement {
        let status = match self.config.provider {
            Provider::Local => "Local commands only",
            Provider::Compatible if self.key.is_empty() => "API key needed",
            _ => self.config.destination(),
        };
        row()
            .h(px(40.))
            .flex_none()
            .px(px(17.))
            .gap(px(12.))
            .child(
                click("status", Intent::Panel(Panel::Settings), p, cx)
                    .h(px(26.))
                    .max_w(relative(0.62))
                    .px(px(5.))
                    .gap(px(6.))
                    .text_size(px(11.5))
                    .text_color(p.hint)
                    .child(icon("shield", 13.).text_color(p.hint))
                    .child(div().truncate().child(status.to_string())),
            )
            .child(space())
            .when_else(
                self.shortcut,
                |s| {
                    s.child(label("Show or hide", 11.5, p.hint)).child(
                        label("⌃ ⌥ Space", 11.5, p.muted)
                            .px(px(6.))
                            .border_1()
                            .border_color(p.line)
                            .rounded(px(5.)),
                    )
                },
                |s| s.child(label("Shortcut unavailable", 11.5, p.hint)),
            )
    }

    fn settings(&self, p: Palette, cx: &Context<Self>) -> Div {
        let i = self.editing;
        let explanation = match i {
            1 => "Sign in to ChatGPT with Codex on this Mac. Run “codex login” in Terminal if you haven’t signed in yet.",
            2 => "Use a Chat Completions endpoint. The key stays in memory for this session and only goes to the address below.",
            3 => "Use an installed Ollama model on this Mac. Run “ollama list” in Terminal to find its exact name.",
            _ => "Run built-in Mac commands without an account. Choose a model to ask questions or describe a task in your own words.",
        };
        let mut form = col()
            .gap(px(13.))
            .child(
                row()
                    .gap(px(3.))
                    .p(px(3.))
                    .rounded(px(9.))
                    .bg(p.rail)
                    .children((0..4).map(|j| {
                        click(("connection", j), Intent::Select(j), p, cx)
                            .justify_center()
                            .flex_1()
                            .h(px(29.))
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .when(i == j, |s| {
                                s.bg(p.surface)
                                    .text_color(p.text)
                                    .shadow_sm()
                                    .font_weight(FontWeight::MEDIUM)
                            })
                            .child(provider(j).1)
                    })),
            )
            .child(label(explanation, 13., p.muted));
        let field = |name: &'static str, input: &Entity<InputState>| {
            col()
                .gap(px(5.))
                .child(label(name, 12., p.text).font_weight(FontWeight::MEDIUM))
                .child(Input::new(input))
        };
        if i == 2 {
            form = form.child(field("Base URL", &self.endpoint));
        }
        if i != 0 {
            form = form.child(field(
                match i {
                    1 => "Model ID · optional",
                    3 => "Ollama model",
                    _ => "Model ID",
                },
                &self.model,
            ));
        }
        if i == 2 {
            form = form.child(field("API key · this session only", &self.secret));
        }
        form.children(self.error.as_ref().map(|e| label(e.clone(), 12., p.alert)))
            .child(
                row()
                    .pt(px(13.))
                    .border_t_1()
                    .border_color(p.line)
                    .child(
                        click("access", Intent::Access, p, cx)
                            .text_color(p.accent)
                            .text_size(px(12.))
                            .h(px(30.))
                            .px(px(4.))
                            .child(icon("shield", 14.).text_color(p.accent))
                            .child(if self.access {
                                "Accessibility enabled"
                            } else {
                                "Accessibility settings"
                            }),
                    )
                    .child(space())
                    .child(primary("save", "Save connection", Intent::Save, p, cx)),
            )
    }
    fn shortcut_table(&self, p: Palette, compact: bool) -> impl IntoElement {
        let mut list = col()
            .id("shortcut-table")
            .min_h_0()
            .overflow_y_scroll()
            .px(px(5.));
        for (section, bindings) in [
            (
                "Navigation",
                &[
                    (
                        if self.shortcut {
                            "Show or hide openDive"
                        } else {
                            "Global shortcut unavailable"
                        },
                        "⌃⌥Space",
                    ),
                    ("New thread", "⌘N"),
                    ("Search threads and drafts", "⌘K"),
                    ("Toggle sidebar", "⌘B"),
                    ("Focus composer", "⌘L"),
                ][..],
            ),
            (
                "Composer",
                &[
                    ("Insert a starter in an empty thread", "⌘1 / ⌘2"),
                    ("Browse commands", "⌘/"),
                    ("Choose a model", "⇧⌘M"),
                    ("Connection settings", "⌘,"),
                    ("Send", "Return"),
                    ("New line", "⇧Return"),
                ][..],
            ),
            (
                "Review",
                &[
                    ("Review an action or save settings", "⌘Return"),
                    ("Dismiss, stop or hide", "Esc"),
                ][..],
            ),
        ] {
            list = list.child(
                label(section, 12., p.hint)
                    .font_weight(FontWeight::MEDIUM)
                    .mt(px(if compact { 5. } else { 11. }))
                    .mb(px(if compact { 1. } else { 5. }))
                    .flex_none(),
            );
            for &(title, keys) in bindings {
                list = list.child(
                    row()
                        .h(px(if compact { 24. } else { 30. }))
                        .flex_none()
                        .child(label(title, 13.5, p.text))
                        .child(space())
                        .child(keycap(keys, p)),
                );
            }
        }
        list
    }

    fn overlay(&self, p: Palette, w: &Window, cx: &Context<Self>) -> AnyElement {
        if matches!(self.panel, Panel::Models | Panel::Attach) {
            let models = self.panel == Panel::Models;
            let bounds = if models {
                self.model_anchor.bounds()
            } else {
                self.attach_anchor.bounds()
            };
            let below = self.current.messages.is_empty()
                && bounds.bottom() + px(232.) < w.viewport_size().height;
            let (corner, origin) = match (below, models) {
                (true, true) => (Corner::TopRight, bounds.bottom_right()),
                (true, false) => (Corner::TopLeft, bounds.bottom_left()),
                (false, true) => (Corner::BottomRight, bounds.top_right()),
                (false, false) => (Corner::BottomLeft, bounds.origin),
            };
            let mut pop = col()
                .id("quick-menu")
                .occlude()
                .w(px(252.))
                .rounded(px(13.))
                .gap(px(2.))
                .border_1()
                .border_color(p.stroke)
                .bg(p.surface)
                .p(px(5.))
                .shadow_lg()
                .on_click(|_, _, cx| cx.stop_propagation());
            if let Some(e) = &self.error {
                pop = pop.child(label(e.clone(), 12., p.muted).p(px(7.)));
            }
            for (i, item) in self.menu_actions(cx).into_iter().enumerate() {
                let (name, t, hint) = match item {
                    Intent::Select(j) => provider(j),
                    Intent::Screen => (
                        "window",
                        if self.screen {
                            "Remove main display"
                        } else {
                            "Share main display once"
                        },
                        "",
                    ),
                    _ => ("commands", "Insert a command", ""),
                };
                let checked = models && i == self.provider_index();
                pop = pop.child(
                    click(("pick", i), item, p, cx)
                        .w_full()
                        .px(px(9.))
                        .py(px(6.))
                        .gap(px(9.))
                        .when(i == self.cursor, |s| s.bg(p.selected))
                        .child(icon(name, 16.).text_color(if checked { p.accent } else { p.muted }))
                        .child(
                            col()
                                .flex_1()
                                .child(label(t, 13., p.text).font_weight(FontWeight::MEDIUM))
                                .when(!hint.is_empty(), |s| s.child(label(hint, 11.5, p.hint))),
                        )
                        .when(checked, |s| {
                            s.child(icon("check", 15.).text_color(p.accent))
                        }),
                );
            }
            let pos = origin + point(px(0.), if below { px(8.) } else { px(-8.) });
            return div()
                .absolute()
                .inset_0()
                .id("quick-backdrop")
                .occlude()
                .on_click(cx.listener(|s, _, w, cx| s.show(Panel::Chat, w, cx)))
                .child(
                    anchored()
                        .position(pos)
                        .anchor(corner)
                        .snap_to_window_with_margin(px(10.))
                        .child(pop),
                )
                .into_any_element();
        }
        let settings = self.panel == Panel::Settings;
        let shortcuts = self.panel == Panel::Shortcuts;
        let centered = settings || shortcuts;
        let mut body = col()
            .id("panel")
            .occlude()
            .w(px(if centered { 480. } else { 556. }))
            .max_h(w.viewport_size().height - px(if centered { 56. } else { 110. }))
            .rounded(px(16.))
            .bg(p.surface)
            .shadow_lg()
            .p(px(if centered { 16. } else { 8. }))
            .gap(px(8.))
            .on_click(|_, _, cx| cx.stop_propagation());
        let close = tool("dismiss", "close", "Close   Esc", Intent::Focus, p, cx);
        if shortcuts {
            body = body
                .child(
                    row()
                        .flex_none()
                        .gap(px(9.))
                        .pl(px(4.))
                        .child(icon("keyboard", 19.).text_color(p.accent))
                        .child(
                            label("Keyboard shortcuts", 17., p.text)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(space())
                        .child(close),
                )
                .child(self.shortcut_table(p, w.viewport_size().height < px(635.)));
        } else if settings {
            body = body
                .child(
                    row()
                        .flex_none()
                        .pl(px(4.))
                        .child(label("Connections", 17., p.text).font_weight(FontWeight::SEMIBOLD))
                        .child(space())
                        .child(close),
                )
                .child(
                    div()
                        .id("settings-scroll")
                        .overflow_y_scroll()
                        .px(px(4.))
                        .pb(px(3.))
                        .child(self.settings(p, cx)),
                );
        } else {
            let commands = self.panel == Panel::Commands;
            body = body
                .child(
                    row()
                        .flex_none()
                        .h(px(40.))
                        .pl(px(9.))
                        .pr(px(3.))
                        .gap(px(9.))
                        .child(icon("search", 17.).text_color(p.accent))
                        .child(
                            div().flex_1().min_w_0().child(
                                Input::new(&self.query)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .text_size(px(15.))
                                    .px(px(1.))
                                    .cleanable(true),
                            ),
                        )
                        .child(
                            click("close-search", Intent::Focus, p, cx)
                                .px(px(7.))
                                .h(px(23.))
                                .border_1()
                                .border_color(p.line)
                                .child(label("Esc", 12., p.hint)),
                        ),
                )
                .child(div().flex_none().h(px(1.)).bg(p.line));
            let mut list = col()
                .id("menu")
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.choices)
                .gap(px(2.));
            let items = self.menu_actions(cx);
            let has_items = !items.is_empty();
            if !has_items {
                list = list.child(
                    label(
                        if commands {
                            "No matching commands. Try “open”, “tab” or “type”."
                        } else if self.recent.is_empty() {
                            "Previous threads will appear here."
                        } else {
                            "No matching threads."
                        },
                        13.,
                        p.muted,
                    )
                    .p(px(12.)),
                );
            }
            for (i, action) in items.into_iter().enumerate() {
                let (glyph, t, hint) = match action {
                    Intent::Switch(j) => ("chat", self.recent[j].title(), String::new()),
                    Intent::Example(j) => {
                        let (g, t, h) = EXAMPLES[j];
                        (g, t.into(), h.into())
                    }
                    _ => unreachable!("only threads and commands appear in the search list"),
                };
                list = list.child(
                    row()
                        .id(("choice", i))
                        .cursor_pointer()
                        .rounded(px(7.))
                        .on_mouse_move(cx.listener(move |s, _, _, cx| {
                            if s.cursor != i {
                                s.cursor = i;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            s.handle(action.clone(), w, cx);
                        }))
                        .flex_none()
                        .h(px(40.))
                        .px(px(10.))
                        .gap(px(11.))
                        .when(i == self.cursor, |s| s.bg(p.selected))
                        .child(icon(glyph, 16.).text_color(if i == self.cursor {
                            p.accent
                        } else {
                            p.muted
                        }))
                        .child(
                            label(t, 13.5, p.text)
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .when(!hint.is_empty(), |s| {
                            s.child(label(hint, 12.5, p.hint).truncate())
                        }),
                );
            }
            let action = match (commands, self.can_send) {
                (true, true) => "Edit in new thread",
                (true, false) => "Edit command",
                _ => "Open thread",
            };
            body = body.child(list).when(has_items, |s| {
                s.child(div().flex_none().h(px(1.)).bg(p.line)).child(
                    row()
                        .flex_none()
                        .px(px(9.))
                        .h(px(23.))
                        .gap(px(7.))
                        .child(label("↑ ↓", 12., p.muted))
                        .child(label("Navigate", 12., p.hint))
                        .child(space())
                        .child(label("↩", 13., p.muted))
                        .child(label(action, 12., p.hint)),
                )
            });
        }
        row()
            .id("backdrop")
            .when(!centered, |s| {
                s.items_start()
                    .pt((w.viewport_size().height * 0.12).min(px(85.)))
            })
            .absolute()
            .inset_0()
            .occlude()
            .justify_center()
            .bg(rgba(0x07081148))
            .on_click(cx.listener(|s, _, w, cx| s.show(Panel::Chat, w, cx)))
            .child(body)
            .into_any_element()
    }
}
impl Render for Dive {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(w);
        let mut root = row()
            .relative()
            .size_full()
            .bg(p.rail)
            .text_color(p.text)
            .text_size(px(13.5))
            .line_height(px(19.));
        if self.sidebar {
            root = root.child(self.rail(p, cx));
        }
        let body = if self.current.messages.is_empty() {
            self.empty(p, w, cx).into_any_element()
        } else {
            self.transcript(p, w, cx).into_any_element()
        };
        root.child(
            col()
                .h_full()
                .min_w_0()
                .flex_1()
                .bg(p.canvas)
                .when(self.sidebar, |s| {
                    s.my(px(6.))
                        .mr(px(6.))
                        .h(w.viewport_size().height - px(12.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.line)
                        .overflow_hidden()
                })
                .child(self.bar(p, cx))
                .child(body)
                .child(self.footer(p, cx)),
        )
        .when(self.panel != Panel::Chat, |s| {
            s.child(self.overlay(p, w, cx))
        })
    }
}
