//! Repeatable documentation recordings. The smoke window never submits provider
//! requests or executes desktop actions. The recording reads only our window.
use super::*;
use std::fmt::Write;

struct Clip<'a> {
    dir: &'a Path,
    sequence: String,
    index: usize,
}
impl Clip<'_> {
    async fn hold(&mut self, ms: u32) {
        self.index += 1;
        frame(self.dir, &format!("{:03}", self.index)).await;
        writeln!(
            self.sequence,
            "file '{:03}.jpg'\nduration {:.3}",
            self.index,
            ms as f32 / 1000.
        )
        .unwrap();
    }
    async fn type_text(&mut self, view: &Entity<Dive>, cx: &mut AsyncWindowContext, text: &str) {
        for c in text.chars() {
            view.update_in(cx, |s, w, cx| {
                let input = if s.panel == Panel::Commands {
                    &s.query
                } else {
                    &s.prompt
                };
                input.update(cx, |editor, cx| editor.replace(c.to_string(), w, cx));
            })
            .unwrap();
            self.hold(if c == ' ' { 120 } else { 80 }).await;
        }
    }
}

pub(super) async fn record(view: &Entity<Dive>, cx: &mut AsyncWindowContext, dir: &Path) {
    let mut clip = Clip {
        dir,
        sequence: String::from("ffconcat version 1.0\n"),
        index: 0,
    };
    clip.hold(840).await;
    if std::env::args().any(|a| a == "--light") {
        press(cx, "cmd-shift-m");
        clip.hold(1320).await;
        press(cx, "down");
        clip.hold(880).await;
        press(cx, "enter");
        view.update_in(cx, |s, _, _| assert!(s.config.provider == Provider::Codex))
            .unwrap();
        clip.hold(1240).await;
        clip.type_text(view, cx, "What should I pack for a dive?")
            .await;
        clip.hold(1000).await;
        press(cx, "cmd-shift-m");
        clip.hold(1680).await;
        press(cx, "escape");
    } else {
        press(cx, "cmd-/");
        clip.hold(1120).await;
        clip.type_text(view, cx, "type").await;
        clip.hold(640).await;
        press(cx, "enter");
        clip.hold(640).await;
        clip.type_text(view, cx, " by noon.").await;
        view.update_in(cx, |s, _, cx| {
            assert_eq!(value(&s.prompt, cx), "type I’ll send the notes by noon.")
        })
        .unwrap();
        clip.hold(920).await;
        press(cx, "enter");
        view.update_in(cx, |s, _, _| assert!(s.pending.is_some()))
            .unwrap();
        clip.hold(2440).await;
        press(cx, "escape");
        view.update_in(cx, |s, _, _| assert!(s.pending.is_none()))
            .unwrap();
    }
    clip.hold(1200).await;
    writeln!(clip.sequence, "file '{:03}.jpg'", clip.index).unwrap();
    std::fs::write(dir.join("clip.ffconcat"), clip.sequence).unwrap();
}
