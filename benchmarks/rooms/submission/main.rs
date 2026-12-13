#![forbid(unsafe_code)]

mod panels;
mod schedule;

#[cfg(test)]
mod tests;

use rune::{AppSpec, Cx, El, TextEdit, col, row};
use rune_extras::design::{Accent, Appearance, Design};
use schedule::{Day, Room};

#[derive(Default)]
struct State {
    day: Day,
    look: Appearance,
    title: TextEdit,
    start: TextEdit,
    end: TextEdit,
    message: Option<String>,
}

impl State {
    fn choose(&mut self, room: Room) {
        if room != self.day.room {
            self.day.room = room;
            self.message = None;
        }
    }

    fn reserve(&mut self, tx: &mut rune::Tx) {
        match self
            .day
            .reserve(&self.title.text, &self.start.text, &self.end.text)
        {
            Ok(start) => {
                self.message = None;
                self.title = TextEdit::default();
                tx.scroll_into_view(panels::row_key(self.day.room, start));
                tx.focus("title", true);
            }
            Err(message) => self.message = Some(message),
        }
    }

    fn undo(&mut self) {
        self.day.undo();
        self.message = None;
    }
}

#[cfg(test)]
fn bookings(s: &State) -> Vec<(String, u32, u32)> {
    s.day
        .list()
        .iter()
        .map(|b| (b.title.clone(), b.start, b.end))
        .collect()
}

fn free_hours(s: &State) -> u32 {
    s.day.remaining()
}

#[cfg(test)]
fn error(s: &State) -> bool {
    s.message.is_some()
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut d = Design::new(s.look, Accent::Pine, cx.window_size());
    let c = &mut d.kit.c;
    c.page = rune::Color::srgb(if s.look.dark { 0x101c1e } else { 0xf4f5ef });
    c.bg_base = rune::Color::srgb(if s.look.dark { 0x1a2a2b } else { 0xffffff });
    c.border_weak = rune::Color::srgb(if s.look.dark { 0x374b4b } else { 0xd9dfd9 });
    c.border_muted = c.border_base;

    let gap = if d.narrow { 12. } else { 16. };
    let body = if d.narrow { col() } else { row() };
    col()
        .w_full()
        .h_full()
        .fill(d.kit.c.page)
        .padding(d.pad)
        .gap(gap)
        .child(panels::header(&d))
        .child(panels::availability(s, &d))
        .child(
            body.gap(gap)
                .grow(1.)
                .min_h(0.)
                .shrink()
                .child(panels::form(s, &d))
                .child(panels::agenda(s, &d)),
        )
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("light", |s| s.look.dark = false),
            ("dark", |s| s.look.dark = true),
        ],
        ..AppSpec::new("Room Book", (960., 600.), State::default, view)
    });
}
