use super::{
    State, free_hours,
    schedule::{Booking, CLOSE, OPEN, Room},
};
use rune::{Color, El, ScrollSpec, TextEdit, TextStyle, col, el, row, spacer, text};
use rune_extras::{
    design::{Design, Tone, Type},
    kit::{Button, ButtonVariant, ControlSize, Switch, TextInput},
};

pub fn header(d: &Design) -> El {
    let c = &d.kit.c;
    let mut mark = el()
        .size(42., 42.)
        .radius(11.)
        .fill(c.text_accent)
        .child(
            el().size(24., 22.)
                .absolute(9., 11.)
                .radius(4.)
                .border(2., c.submit_fg),
        )
        .child(el().size(22., 2.).absolute(10., 17.).fill(c.submit_fg));
    for x in [15., 25.] {
        mark = mark.child(
            el().size(2., 7.)
                .absolute(x, 8.)
                .radius(1.)
                .fill(c.submit_fg),
        );
    }
    for x in [14., 20., 26.] {
        mark = mark.child(
            el().size(3., 4.)
                .absolute(x, 23.)
                .radius(1.)
                .fill(c.submit_fg),
        );
    }
    d.line()
        .gap(12.)
        .h(if d.narrow { 46. } else { 54. })
        .child(mark.a11y_hidden())
        .child(
            col()
                .gap(2.)
                .child(d.words("Room Book", Type::Title, Tone::Main))
                .child(d.caption("Community Center")),
        )
        .child(spacer())
        .child(
            Switch::new(d.kit.dark)
                .label("Dark mode")
                .control_size(ControlSize::Regular)
                .on_toggle(|s: &mut State| s.look.toggle_theme())
                .build(&d.kit)
                .h(32.)
                .key("theme"),
        )
}

fn room_button(d: &Design, current: Room, room: Room) -> El {
    let selected = current == room;
    Button::new(format!("{} room", room.name()))
        .pressed(selected)
        .press_on_return(true)
        .variant(if selected {
            ButtonVariant::Submit
        } else {
            ButtonVariant::Ghost
        })
        .control_size(ControlSize::Large)
        .on_press(move |s: &mut State| s.choose(room))
        .build(&d.kit)
        .h(34.)
        .w(if d.narrow { 82. } else { 108. })
        .key(room.name().to_lowercase())
}

fn slot(d: &Design, hour: u32, busy: bool) -> El {
    let (bg, fg) = match (busy, d.kit.dark) {
        (false, false) => (0xdff2e8, 0x125440),
        (false, true) => (0x1e423a, 0xa1f4cf),
        (true, false) => (0xffe3ca, 0x82390f),
        (true, true) => (0x513826, 0xffca99),
    };
    let color = Color::srgb(fg);
    col()
        .w(0.)
        .grow(1.)
        .min_w(0.)
        .h(if d.narrow { 50. } else { 64. })
        .center()
        .gap(3.)
        .radius(7.)
        .fill(Color::srgb(bg))
        .child(
            text(format!("{hour:02}:00"))
                .font(TextStyle::new(if d.narrow { 12. } else { 16. }, 660.))
                .color(color),
        )
        .child(
            text(if busy { "Busy" } else { "Free" })
                .font(Type::Caption.style())
                .color(color),
        )
}

pub fn availability(s: &State, d: &Design) -> El {
    let current = s.day.room;
    let choose = row()
        .gap(3.)
        .padding(3.)
        .radius(9.)
        .fill(d.kit.c.page)
        .child(room_button(d, current, Room::Oak))
        .child(room_button(d, current, Room::Elm));
    let free = free_hours(s);
    let value = if free == 1 {
        "1 hour free".to_owned()
    } else {
        format!("{free} hours free")
    };
    let summary = d
        .line()
        .gap(if d.narrow { 7. } else { 14. })
        .child(choose)
        .child(spacer())
        .child(d.caption("Open 09:00 – 17:00").key("opening-hours"))
        .child(el().w(1.).h(20.).fill(d.kit.c.border_weak))
        .child(
            d.words(
                value,
                if d.narrow { Type::Heading } else { Type::Title },
                Tone::Accent,
            )
            .key("free-hours")
            .role("status"),
        );
    let mut slots = row().gap(if d.narrow { 4. } else { 8. });
    for hour in OPEN..CLOSE {
        let busy = s
            .day
            .list()
            .iter()
            .any(|event| event.overlaps(hour, hour + 1));
        slots = slots.child(slot(d, hour, busy));
    }
    d.card()
        .padding(if d.narrow { 12. } else { 18. })
        .gap(if d.narrow { 10. } else { 16. })
        .child(summary)
        .child(slots)
}

fn field(
    d: &Design,
    key: &str,
    label: &str,
    hint: &str,
    value: &TextEdit,
    access: fn(&mut State) -> &mut TextEdit,
) -> El {
    let input = TextInput::new(value)
        .width(None)
        .height(36.)
        .text_style(Type::Body.style())
        .label(label)
        .placeholder(hint)
        .on_edit(access)
        .on_submit(State::reserve)
        .build(&d.kit)
        .border(1., d.kit.c.border_base)
        .key(key);
    col()
        .gap(5.)
        .min_w(0.)
        .child(d.words(label, Type::Label, Tone::Secondary))
        .child(input)
}

pub fn form(s: &State, d: &Design) -> El {
    let title = field(d, "title", "Event title", "e.g. Book club", &s.title, |s| {
        &mut s.title
    });
    let start = field(d, "start", "Start", "e.g. 09", &s.start, |s| &mut s.start);
    let end = field(d, "end", "End", "e.g. 10", &s.end, |s| &mut s.end);
    let submit = Button::new("Reserve")
        .variant(ButtonVariant::Submit)
        .control_size(ControlSize::ExtraLarge)
        .press_on_return(true)
        .on_press(State::reserve)
        .build(&d.kit)
        .key("reserve");
    let note = match &s.message {
        Some(message) => d
            .words(message, Type::Label, Tone::Error)
            .key("error")
            .role("alert"),
        None => d.caption("Enter whole hours in 24-hour time."),
    };
    let heading = d.heading(format!("Reserve the {} room", s.day.room.name()));
    if d.narrow {
        return d
            .card()
            .padding(14.)
            .gap(9.)
            .child(heading)
            .child(
                row()
                    .gap(10.)
                    .child(title.w(0.).grow(1.))
                    .child(start.w(76.))
                    .child(end.w(76.)),
            )
            .child(d.line().child(note).child(spacer()).child(submit.w(110.)));
    }
    d.card()
        .w(328.)
        .padding(20.)
        .gap(14.)
        .child(heading)
        .child(title)
        .child(
            row()
                .gap(12.)
                .child(start.w(0.).grow(1.))
                .child(end.w(0.).grow(1.)),
        )
        .child(note)
        .child(spacer())
        .child(submit.w_full())
}

pub fn row_key(room: Room, start: u32) -> String {
    format!("{}-{start}", room.name())
}

fn event_row(d: &Design, room: Room, b: &Booking) -> El {
    let start = b.start;
    let cancel = Button::new("Cancel")
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Large)
        .press_on_return(true)
        .help(format!("Cancel {} at {start:02}:00", b.title))
        .on_press(move |s: &mut State| {
            s.day.cancel(start);
            s.message = None;
        })
        .build(&d.kit)
        .key(format!("cancel-{start}"));
    let length = b.end - b.start;
    let duration = if length == 1 {
        "1 hour".into()
    } else {
        format!("{length} hours")
    };
    let mut item = d
        .line()
        .key(row_key(room, start))
        .gap(12.)
        .h(if d.narrow { 56. } else { 74. })
        .w_full()
        .pr(8.)
        .child(
            el().size(4., 34.)
                .radius(2.)
                .fill(Color::srgb(if d.kit.dark { 0xffbf88 } else { 0xe58b46 })),
        )
        .child(d.words(b.range(), Type::Body, Tone::Secondary).w(109.))
        .child(d.heading(&b.title).w(0.).grow(1.).help(&b.title));
    if !d.narrow {
        item = item.child(d.caption(duration).w(58.));
    }
    item.child(cancel)
}

pub fn agenda(s: &State, d: &Design) -> El {
    let target = s.day.undo_room();
    let undo = Button::new("Undo")
        .control_size(ControlSize::Large)
        .variant(ButtonVariant::Outline)
        .press_on_return(true)
        .help(match target {
            Some(room) => format!("Undo last change in the {} room", room.name()),
            None => "No changes to undo".into(),
        })
        .disabled(target.is_none())
        .on_press(State::undo)
        .build(&d.kit)
        .key("undo");
    let intro = d
        .line()
        .child(d.heading(format!("{} room bookings", s.day.room.name())))
        .child(
            d.label(s.day.list().len().to_string())
                .px(8.)
                .py(3.)
                .radius(8.)
                .fill(d.kit.c.page),
        )
        .child(spacer())
        .child(undo);
    let mut list = col()
        .grow(1.)
        .min_h(0.)
        .shrink()
        .scroll(ScrollSpec::default())
        .key("bookings");
    if s.day.list().is_empty() {
        list = list
            .center()
            .gap(6.)
            .child(d.heading("No bookings yet"))
            .child(d.caption("The room is free all day."));
    }
    for event in s.day.list() {
        list = list
            .child(event_row(d, s.day.room, event))
            .child(el().h(1.).fill(d.kit.c.border_weak));
    }
    d.card()
        .padding(if d.narrow { 14. } else { 20. })
        .gap(10.)
        .grow(1.)
        .shrink()
        .child(intro)
        .child(list)
}
