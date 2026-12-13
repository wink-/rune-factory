#![forbid(unsafe_code)]
mod orders;
mod shop;
#[cfg(test)]
mod tests;

use orders::Queue;
use rune::{AppSpec, Color, Cx, El, TextStyle, Tx, col, row, text};
use rune_extras::{
    kit::{Button, ButtonVariant, Kit, root},
    *,
};

const PAGES: [(&str, &str); 10] = [
    ("orders", "Orders"),
    ("filters", "Order filters"),
    ("ticket", "New job"),
    ("press", "Press settings"),
    ("floor", "Production floor"),
    ("desk", "Split workspace"),
    ("stock", "Paper planning"),
    ("schedule", "Run schedule"),
    ("steps", "Print steps"),
    ("commands", "Commands"),
];

struct State {
    queue: Queue,
    press: Form,
    floor: TreeGrid,
    desk: Panels,
    stock: Spreadsheet,
    schedule: Plan,
    workflow: Workflow,
    commands: CommandPalette,
    page: usize,
    dark: bool,
}

impl Default for State {
    fn default() -> Self {
        let commands = PAGES[..9]
            .iter()
            .map(|&(id, title)| Command {
                id,
                title,
                shortcut: "",
            })
            .collect();
        Self {
            queue: Queue::new(),
            press: shop::press(),
            floor: shop::production(),
            desk: Panels::split("dock", "Stations", "Paper"),
            stock: shop::stock(),
            schedule: shop::schedule(),
            workflow: shop::workflow(),
            commands: CommandPalette::new("actions", commands),
            page: 0,
            dark: false,
        }
    }
}

fn caption(value: impl Into<String>, size: f32, color: Color) -> El {
    text(value.into())
        .font(TextStyle::new(size, 560.))
        .color(color)
        .truncate()
}

fn navigate(s: &mut State, index: usize, tx: &mut Tx) {
    s.page = index;
    if index == 9 {
        s.commands.reset();
        tx.focus("actions-search", true);
    }
}

fn filters(s: &State, k: &Kit, compact: bool) -> El {
    let builder = QueryBuilder::view(
        s,
        k,
        Bind::new(|s| &s.queue.query, |s| &mut s.queue.query),
        compact,
    );
    let mut list = col().gap(4.).scroll(Default::default()).h(148.);
    let mut n = 0;
    for order in s.queue.matches() {
        n += 1;
        list = list.child(
            Button::new(format!(
                "{}    {}    ·    {}    ·    {} copies",
                order.id, order.client, order.product, order.copies
            ))
            .on_press({
                let id = order.id.clone();
                move |s: &mut State| {
                    s.queue.reveal_all();
                    s.queue.orders.search(&id);
                    s.page = 0;
                }
            })
            .build(k)
            .key(format!("match-{}", order.id)),
        );
    }
    col()
        .gap(10.)
        .child(builder)
        .child(
            row()
                .center_y()
                .gap(8.)
                .child(
                    caption(
                        format!("{n} matching order{}", if n == 1 { "" } else { "s" }),
                        15.,
                        k.c.text_strong,
                    )
                    .grow(1.)
                    .shrink(),
                )
                .child(
                    Button::new("Apply to orders")
                        .on_press(|s: &mut State| {
                            s.queue.apply_rules();
                            s.page = 0;
                        })
                        .variant(ButtonVariant::Contrast)
                        .build(k)
                        .key("apply-rules"),
                ),
        )
        .child(list)
}

fn body(s: &State, k: &Kit, size: [f32; 2]) -> El {
    let compact = size[0] < 680.;
    let floor = || {
        TreeGrid::view(
            s,
            k,
            Bind::new(|s| &s.floor, |s| &mut s.floor),
            "Production stations",
        )
    };
    let stock = || Spreadsheet::view(s, k, Bind::new(|s| &s.stock, |s| &mut s.stock));
    match s.page {
        0 => {
            let grid = Grid::view(
                s,
                k,
                Bind::new(|s| &s.queue.orders, |s| &mut s.queue.orders),
                "print orders",
                compact,
            );
            if !s.queue.filtered {
                grid
            } else {
                col()
                    .gap(12.)
                    .child(
                        Button::new("Show all orders")
                            .on_press(|s: &mut State| s.queue.reveal_all())
                            .build(k)
                            .key("reveal-all"),
                    )
                    .child(grid)
            }
        }
        1 => filters(s, k, compact),
        2 => {
            let form = Form::view(
                s,
                k,
                Bind::new(|s| &s.queue.new_job, |s| &mut s.queue.new_job),
                "Save ticket",
            );
            let mut panel = col().gap(12.).child(form);
            if s.queue.new_job.submissions > 0 {
                panel = panel.child(
                    Button::new("Add saved ticket to orders")
                        .on_press(|s: &mut State| {
                            s.queue.enqueue();
                            s.page = 0;
                        })
                        .build(k)
                        .key("enqueue"),
                );
            }
            panel
        }
        3 => Form::inspector(s, k, Bind::new(|s| &s.press, |s| &mut s.press)),
        4 => floor(),
        5 => Panels::view(s, k, Bind::new(|s| &s.desk, |s| &mut s.desk), |pane| {
            col()
                .padding(10.)
                .child(if pane == "Stations" { floor() } else { stock() })
        }),
        6 => stock(),
        7 => Plan::view(s, k, Bind::new(|s| &s.schedule, |s| &mut s.schedule), size),
        8 => Workflow::view(s, k, Bind::new(|s| &s.workflow, |s| &mut s.workflow), size),
        _ => CommandPalette::view(
            s,
            k,
            Bind::new(|s| &s.commands, |s| &mut s.commands),
            |s, cmd, tx| navigate(s, PAGES.iter().position(|&(id, _)| id == cmd).unwrap(), tx),
            |s, tx| navigate(s, 0, tx),
        ),
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut k = Kit::neutral(s.dark);
    if !s.dark {
        k.c.layer_04 = Color::srgb(0x8698ae);
        k.c.text_faint = Color::srgb(0x495666);
        if s.page == 8 || s.page == 7 {
            k.c.border_muted = Color::srgb(0xe1e6ea);
            k.c.border_strong = Color::srgb(0x287c90);
        }
    }
    let narrow = cx.window_width() < 850.;
    let mut frame = row().fill(k.c.bg_base);
    if !narrow {
        let mut sidebar = col()
            .w(182.)
            .padding(18.)
            .gap(8.)
            .fill(k.c.bg_deep)
            .child(caption("PRINT DESK", 16., k.c.text_strong).h(48.));
        for (index, &(id, title)) in PAGES.iter().enumerate() {
            sidebar = sidebar.child(
                Button::new(title)
                    .variant(if index == s.page {
                        ButtonVariant::Contrast
                    } else {
                        ButtonVariant::Ghost
                    })
                    .pressed(index == s.page)
                    .on_press(move |s: &mut State, tx: &mut Tx| navigate(s, index, tx))
                    .build(&k)
                    .key(format!("nav-{id}")),
            );
        }
        frame = frame.child(sidebar);
    }
    let mut head = row().h(38.).gap(10.).center_y().child(
        caption(PAGES[s.page].1, 23., k.c.text_strong)
            .grow(1.)
            .shrink()
            .key("title"),
    );
    if narrow {
        head = head.child(
            Button::new("Go to")
                .on_press(|s: &mut State, tx: &mut Tx| navigate(s, 9, tx))
                .build(&k)
                .key("nav-commands"),
        );
    }
    head = head.child(
        Button::new(if s.dark { "Light" } else { "Dark" })
            .on_press(|s: &mut State| s.dark = !s.dark)
            .build(&k)
            .key("theme"),
    );
    let pad = if narrow { 14. } else { 24. };
    let size = [
        cx.window_width() - 2. * pad - if narrow { 0. } else { 182. },
        cx.window_height() - 2. * pad - 56.,
    ];
    let panel = col()
        .grow(1.)
        .min_w(0.)
        .padding(pad)
        .gap(18.)
        .child(head)
        .child(body(s, &k, size).grow(1.).min_h(0.));
    root(frame.child(panel), vec![])
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("orders", |_| {}),
            ("filters", |s| s.page = 1),
            ("ticket", |s| s.page = 2),
            ("press", |s| s.page = 3),
            ("floor", |s| s.page = 4),
            ("desk", |s| s.page = 5),
            ("stock", |s| s.page = 6),
            ("schedule", |s| s.page = 7),
            ("steps", |s| s.page = 8),
            ("commands", |s| s.page = 9),
            ("night", |s| s.dark = true),
            ("empty", |s| s.queue.orders.search("No order")),
            ("matched", |s| s.queue.apply_rules()),
        ],
        ..AppSpec::new("Print Desk", (1120., 696.), State::default, view)
    });
}
