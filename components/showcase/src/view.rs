use super::{PAGES, State, records::health};
use rune::{Color, Cx, El, TextStyle, col, el, row, spacer, text};
use rune_extras::{
    Bind, CommandPalette, Form, Grid, Kanban, Panels, Plan, QueryBuilder, Spreadsheet, TagPicker,
    TransferList, TreeGrid, Wizard, Workflow,
};
use rune_kit_core::{Button, ButtonVariant, Kit, Switch, TextInput, root};

macro_rules! bind {
    ($field:ident) => {
        Bind::new(|s: &State| &s.$field, |s| &mut s.$field)
    };
}
fn words(s: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    text(s.into())
        .font(TextStyle::new(size, weight))
        .color(color)
        .truncate()
}
fn accent(k: &Kit) -> Color {
    Color::srgb(if k.dark { 0x6bdcc5 } else { 0x086c5a })
}
fn side(s: &State, k: &Kit) -> El {
    let nav = col().gap(4.).w(212.).padding(16.).fill(k.c.bg_deep).child(
        row()
            .gap(9.)
            .center_y()
            .h(44.)
            .child(
                row()
                    .gap(3.)
                    .center_y()
                    .child(el().size(5., 20.).radius(2.).fill(accent(k)))
                    .child(el().size(5., 12.).radius(2.).fill(accent(k))),
            )
            .child(words("Rune Extras", 19., 670., k.c.text_strong)),
    );
    let mut list = col().gap(2.).grow(1.).min_h(0.).scroll(Default::default());
    for (i, (id, name, _)) in PAGES.iter().enumerate() {
        if matches!(i, 0 | 3 | 9 | 12) {
            let title = match i {
                0 => "DATA GRIDS",
                3 => "CONTROLS",
                9 => "WORKSPACES",
                _ => "WORKFLOWS",
            };
            list = list.child(row().h(22.).center_y().px(9.).child(words(
                title,
                11.,
                600.,
                k.c.text_weak,
            )));
        }
        let active = s.page == i;
        let button = Button::new(*name)
            .help(s.keys.hint(id, name))
            .pressed(active)
            .variant(ButtonVariant::Ghost)
            .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(i, tx))
            .build(k)
            .key(format!("nav-{id}"))
            .w_full()
            .h(26.);
        list = list.child(
            row()
                .radius(7.)
                .fill(if active {
                    accent(k).alpha(0.13)
                } else {
                    Color::TRANSPARENT
                })
                .child(button),
        );
    }
    nav.child(list).child(words(
        s.keys.hint("app.commands", "Commands"),
        12.,
        520.,
        k.c.text_weak,
    ))
}
fn query(s: &State, k: &Kit, compact: bool) -> El {
    let data = s.services.data();
    let matches = data
        .records()
        .iter()
        .filter(|r| s.matches(r))
        .collect::<Vec<_>>();
    let mut results = col().min_h(0.).grow(1.).gap(4.).scroll(Default::default());
    for r in matches.iter().take(40) {
        let mut line = row()
            .center_y()
            .h(35.)
            .px(10.)
            .gap(8.)
            .radius(6.)
            .fill(k.c.bg_deep)
            .child(words(r.name, 13., 530., k.c.text_strong).grow(1.).shrink());
        if !compact {
            line = line.child(words(r.region, 13., 460., k.c.text_weak).w(142.));
        }
        results = results.child(
            line.child(words(r.status, 13., 540., health(r.status, k)).w(92.))
                .child(words(format!("{} ms", r.latency), 12., 480., k.c.text_weak).w(62.)),
        );
    }
    if matches.is_empty() {
        results = results.child(words("No matching services", 14., 500., k.c.text_weak));
    }
    col()
        .gap(12.)
        .grow(1.)
        .min_h(0.)
        .child(QueryBuilder::view(s, k, bind!(filter), compact).grow(1.2))
        .child(
            words(
                format!(
                    "{} matches   ·   showing {}",
                    matches.len(),
                    matches.len().min(40)
                ),
                13.,
                570.,
                accent(k),
            )
            .key("match-count"),
        )
        .child(results)
}

fn panel(s: &State, k: &Kit, id: &str) -> El {
    let mut pane = col().gap(12.).padding(14.).scroll(Default::default());
    match id {
        "Outline" => {
            for (index, line) in [
                "Overview",
                "Service levels",
                "Traffic",
                "Incidents",
                "Next steps",
            ]
            .iter()
            .enumerate()
            {
                pane = pane.child(words(
                    format!("{:02}   {line}", index + 1),
                    14.,
                    510.,
                    if index == 1 { accent(k) } else { k.c.text_weak },
                ));
            }
        }
        "Preview" => {
            pane = pane.child(words("Service levels", 20., 630., k.c.text_strong));
            for r in s.services.data().records().iter().take(4) {
                pane = pane.child(
                    row()
                        .gap(6.)
                        .center_y()
                        .child(words(r.name, 13., 520., k.c.text_base).shrink().grow(1.))
                        .child(words(r.status, 12., 510., health(r.status, k))),
                );
            }
        }
        _ => {
            for line in [
                "Review slow endpoints",
                "Confirm queue recovery",
                "Publish the report",
            ] {
                pane = pane.child(words(line, 13., 480., k.c.text_base));
            }
        }
    }
    pane
}
fn wizard_step(s: &State, k: &Kit, step: &str) -> El {
    match step {
        "version" => {
            let mut channels = row().gap(8.).center_y();
            for ch in ["Stable", "Beta", "Canary"] {
                let active = s.release.channel == ch;
                let mut choice = Button::new(ch)
                    .variant(ButtonVariant::Outline)
                    .pressed(active);
                if active {
                    let fill = k.c.bg_accent.alpha(0.14);
                    let ring = k.c.bg_accent;
                    let ink = k.c.text_strong;
                    choice = choice.skin_with(move |skin| {
                        skin.fill(fill).ring(Some((1.0, ring))).ink(ink).icon(ink)
                    });
                }
                channels = channels.child(
                    choice
                        .on_press(move |s: &mut State| s.release.channel = ch)
                        .build(k)
                        .key(format!("release-ch-{}", ch.to_lowercase())),
                );
            }
            col()
                .gap(12.)
                .child(
                    col()
                        .gap(6.)
                        .child(words("Version tag", 13., 580., k.c.text_strong))
                        .child(
                            TextInput::new(&s.release.version)
                                .large()
                                .width(Some(260.))
                                .label("Release version")
                                .placeholder("v0.4.0")
                                .on_edit(|s: &mut State| &mut s.release.version)
                                .on_change(|s: &mut State, _| s.wizard.stepper.clear_error())
                                .build(k)
                                .key("release-version")
                                .key_context("Typing"),
                        ),
                )
                .child(
                    col()
                        .gap(6.)
                        .child(words("Channel", 13., 580., k.c.text_strong))
                        .child(channels),
                )
        }
        "checks" => col()
            .gap(12.)
            .child(
                row()
                    .center_y()
                    .gap(10.)
                    .padding(10.)
                    .radius(8.)
                    .fill(k.c.bg_base)
                    .child(
                        col()
                            .gap(2.)
                            .grow(1.)
                            .child(words("Automated checks green", 13., 580., k.c.text_strong))
                            .child(words(
                                "Required to publish release artifacts.",
                                12.,
                                480.,
                                k.c.text_weak,
                            )),
                    )
                    .child(
                        Switch::new(s.release.tests_green)
                            .label("Automated checks green")
                            .on_toggle(|s: &mut State| {
                                s.release.tests_green = !s.release.tests_green;
                                s.wizard.stepper.clear_error();
                            })
                            .build(k)
                            .key("release-tests"),
                    ),
            )
            .child(
                row()
                    .center_y()
                    .gap(10.)
                    .padding(10.)
                    .radius(8.)
                    .fill(k.c.bg_base)
                    .child(
                        col()
                            .gap(2.)
                            .grow(1.)
                            .child(words(
                                "Docs and changelog updated",
                                13.,
                                580.,
                                k.c.text_strong,
                            ))
                            .child(words(
                                "Recommended for every public tag.",
                                12.,
                                480.,
                                k.c.text_weak,
                            )),
                    )
                    .child(
                        Switch::new(s.release.docs_checked)
                            .label("Docs and changelog updated")
                            .on_toggle(|s: &mut State| {
                                s.release.docs_checked = !s.release.docs_checked;
                            })
                            .build(k)
                            .key("release-docs"),
                    ),
            ),
        "notes" => col()
            .gap(8.)
            .child(words("Summary", 13., 580., k.c.text_strong))
            .child(
                TextInput::new(&s.release.notes)
                    .large()
                    .width(None)
                    .label("Release notes")
                    .placeholder("Highlights for this release")
                    .on_edit(|s: &mut State| &mut s.release.notes)
                    .build(k)
                    .key("release-notes")
                    .key_context("Typing")
                    .w_full(),
            ),
        _ => {
            let notes = if s.release.notes.text.trim().is_empty() {
                "Skipped"
            } else {
                s.release.notes.text.trim()
            };
            col()
                .gap(8.)
                .padding(12.)
                .radius(8.)
                .fill(k.c.bg_base)
                .child(words(
                    format!(
                        "Version: {} ({})",
                        s.release.version.text.trim(),
                        s.release.channel
                    ),
                    14.,
                    620.,
                    k.c.text_strong,
                ))
                .child(words(
                    format!(
                        "Checks: {} · Docs: {}",
                        if s.release.tests_green {
                            "Passing"
                        } else {
                            "Pending"
                        },
                        if s.release.docs_checked {
                            "Updated"
                        } else {
                            "Not yet"
                        }
                    ),
                    13.,
                    500.,
                    k.c.text_base,
                ))
                .child(words(format!("Notes: {notes}"), 13., 480., k.c.text_weak))
        }
    }
}
fn content(s: &State, k: &Kit, size: [f32; 2], compact: bool) -> El {
    match s.page {
        0 => Grid::view(s, k, bind!(services), "services", compact),
        1 => Grid::view(s, k, bind!(ledger), "transactions", compact),
        2 => Grid::view(s, k, bind!(stock), "inventory", compact),
        3 => query(s, k, compact),
        4 => Form::inspector(s, k, bind!(props)),
        5 => TreeGrid::view(s, k, bind!(team), "Organization"),
        6 => Panels::view(s, k, bind!(panels), |id| panel(s, k, id)),
        7 => s.palette.labeled(
            k,
            |s: &mut State| &mut s.palette,
            State::run,
            State::dismiss,
            |cmd| s.keys.label(cmd.id).unwrap_or_default(),
        ),
        8 => Form::view(s, k, bind!(order), "Submit request"),
        9 => Spreadsheet::view(s, k, bind!(sheet)),
        10 => Plan::view(s, k, bind!(plan), size),
        11 => Workflow::view(s, k, bind!(graph), size),
        12 => Kanban::view(s, k, bind!(kanban), compact),
        13 => TagPicker::view(s, k, bind!(tags), "Filter or add a label"),
        14 => Wizard::view(
            s,
            k,
            bind!(wizard),
            "Ship release",
            compact,
            State::validate_release,
            |step| wizard_step(s, k, step),
        ),
        15 => TransferList::view(
            s,
            k,
            bind!(transfer),
            "Available regions",
            "Active deployment",
            compact,
        ),
        _ => unreachable!("trade log mounts its own overlays"),
    }
}
pub fn theme(dark: bool) -> Kit {
    let mut k = Kit::neutral(dark);
    let tone = |d, l| Color::srgb(if dark { d } else { l });
    k.c.bg_base = tone(0x243041, 0xffffff);
    k.c.bg_deep = tone(0x101620, 0xf0f4f8);
    k.c.bg_accent = tone(0x3bb9a3, 0x087864);
    k.c.text_muted = tone(0xb2bfd0, 0x506076);
    k.c.text_weak = tone(0xb7c4d4, 0x45546b);
    k.c.text_faint = tone(0xa8b5c6, 0x53657a);
    k.c.success.fg = tone(0x79e1b1, 0x096349);
    k.c.warning.fg = tone(0xffca72, 0x884700);
    k.c.danger.fg = tone(0xff9b92, 0xad272f);
    if !dark {
        k.c.layer_04 = Color::srgb(0x8999ad);
    }
    k
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = theme(s.dark);
    let (w, h) = cx.window_size();
    let narrow = w < 840.;
    let pad = if narrow { 15. } else { 28. };
    let width = w - 2. * pad - if narrow { 0. } else { 212. };
    let compact = width < 595.;
    let mut commands = rune_extras::shortcuts::Actions::new(bind!(keys));
    for (i, (id, _, _)) in PAGES.iter().enumerate() {
        commands.on(id, move |s, tx| s.go(i, tx));
    }
    match s.page {
        0 => Grid::actions(s, &mut commands, bind!(services)),
        1 => Grid::actions(s, &mut commands, bind!(ledger)),
        2 => Grid::actions(s, &mut commands, bind!(stock)),
        3 => QueryBuilder::actions(&mut commands, bind!(filter)),
        4 => Form::inspector_actions(&mut commands, bind!(props)),
        5 => TreeGrid::actions(&mut commands, bind!(team)),
        6 => Panels::actions(&mut commands, bind!(panels)),
        7 => CommandPalette::actions(&mut commands, bind!(palette)),
        8 => Form::actions(&mut commands, bind!(order), None),
        9 => Spreadsheet::actions(&mut commands, bind!(sheet)),
        10 => Plan::actions(s, &mut commands, bind!(plan)),
        11 => Workflow::actions(s, &mut commands, bind!(graph)),
        12 => Kanban::actions(s, &mut commands, bind!(kanban)),
        13 => TagPicker::actions(s, &mut commands, bind!(tags)),
        14 => Wizard::actions(s, &mut commands, bind!(wizard), State::validate_release),
        15 => TransferList::actions(s, &mut commands, bind!(transfer)),
        _ => (),
    }
    let mut tools = row().gap(if w < 480. { 3. } else { 8. }).center_y().h(32.);
    if narrow {
        tools = tools.child(
            Button::new("Views")
                .help(s.keys.hint("palette", "Find a view"))
                .on_press(|s: &mut State, tx: &mut rune::Tx| s.go(7, tx))
                .build(&k)
                .key("open-views"),
        );
    } else {
        tools = tools.child(words("COMPONENT LIBRARY", 11., 630., accent(&k)));
    }
    tools = tools.child(spacer());
    if s.page == 0 {
        tools = tools.child(
            Button::new("Refresh")
                .on_press(|s: &mut State, tx: &mut rune::Tx| {
                    s.sample = (s.sample + 1) % 1170;
                    let data = super::records::readings(s.services.data().total(), s.sample);
                    s.notice = match s.services.refresh(data) {
                        Ok(()) => format!(
                            "Updated {} services   ·   Sample {}",
                            s.services.data().total(),
                            s.sample + 1
                        ),
                        Err(e) => e,
                    };
                    tx.focus("refresh", true);
                })
                .build(&k)
                .key("refresh"),
        );
    }
    if matches!(s.page, 0..=2 | 6) {
        for (save, title, id) in [
            (
                true,
                if narrow { "Save" } else { "Save layout" },
                "save-layout",
            ),
            (false, "Load", "load-layout"),
        ] {
            tools = tools.child(
                Button::new(title)
                    .variant(ButtonVariant::Outline)
                    .on_press(move |s: &mut State| s.settings(save))
                    .build(&k)
                    .key(id),
            );
        }
    }
    tools = tools.child(commands.button(s, &k)).child(
        Button::new(if s.dark { "Light" } else { "Dark" })
            .on_press(|s: &mut State| s.dark = !s.dark)
            .build(&k)
            .key("theme"),
    );
    let mut header = col()
        .gap(6.)
        .h(66.)
        .child(words(PAGES[s.page].1, 26., 660., k.c.text_strong));
    header = header.child(
        words(
            if s.notice.is_empty() {
                PAGES[s.page].2
            } else {
                &s.notice
            },
            13.,
            480.,
            k.c.text_weak,
        )
        .key("summary"),
    );
    let mut layers = Vec::new();
    let panel = if s.page == 16 {
        rune_showcase_demo::trade_log::panel(s, &k, bind!(trade_dates), width, &mut layers)
    } else {
        content(s, &k, [width, (h - 2. * pad - 130.).max(170.)], compact)
    };
    let page = col()
        .key(format!("page-{}", PAGES[s.page].0))
        .padding(pad)
        .gap(16.)
        .grow(1.)
        .min_w(0.)
        .child(tools)
        .child(header)
        .child(col().key("workspace").grow(1.).min_h(0.).child(panel));
    let mut layout = row().fill(if s.dark {
        Color::srgb(0x171e29)
    } else {
        k.c.bg_base
    });
    if !narrow {
        layout = layout.child(side(s, &k));
    }
    commands.wrap(s, &k, root(layout.child(page), layers))
}
