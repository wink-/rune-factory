//! Dual-list transfer picker view with independent search, multi-select, locks, reordering, and undo/redo.
use crate::{Bind, Transfer, TransferItem, muted, notice};
use rune::{El, TextEdit, TextStyle, Tx, col, row, spacer, text};
use rune_kit_core::{Button, ButtonVariant, Kit, TextInput};

pub struct TransferList {
    key: String,
    pub transfer: Transfer,
    avail_search: TextEdit,
    assigned_search: TextEdit,
    pub message: String,
    error: bool,
}

impl TransferList {
    pub fn new(key: &str, transfer: Transfer) -> Self {
        Self {
            key: key.into(),
            transfer,
            avail_search: TextEdit::default(),
            assigned_search: TextEdit::default(),
            message: String::new(),
            error: false,
        }
    }

    fn apply_result(&mut self, res: Result<usize, String>, verb: &str) {
        match res {
            Ok(n) => {
                self.message = format!("{verb} {n} item{}", if n == 1 { "" } else { "s" });
                self.error = false;
            }
            Err(e) => {
                self.message = e;
                self.error = true;
            }
        }
    }

    /// The first item a transfer will move: the first selected one that the pane's filter
    /// shows, or the first shown one for a transfer of everything.
    fn first_moved(&self, from_assigned: bool, selected_only: bool) -> Option<String> {
        let shown = if from_assigned {
            self.transfer.assigned()
        } else {
            self.transfer.available()
        };
        shown
            .into_iter()
            .find(|item| {
                !selected_only
                    || if from_assigned {
                        self.transfer.is_assigned_selected(&item.id)
                    } else {
                        self.transfer.is_available_selected(&item.id)
                    }
            })
            .map(|item| item.id.clone())
    }

    /// A transfer disables the button that started it, so focus needs a new home: the
    /// first moved item in its new pane, or that pane's search when its filter hides it.
    fn focus_arrival(&self, tx: &mut Tx, moved: Option<&str>, to_assigned: bool) {
        let (pane, shown) = if to_assigned {
            ("assigned", self.transfer.assigned())
        } else {
            ("avail", self.transfer.available())
        };
        let visible = moved.is_some_and(|id| shown.iter().any(|item| item.id == id));
        let target = match (moved, visible) {
            (Some(id), true) => format!("{}-{pane}-{id}", self.key),
            _ => format!("{}-{pane}-search", self.key),
        };
        tx.focus(target, true);
    }

    fn transfer_with_focus(
        &mut self,
        tx: &mut Tx,
        verb: &str,
        moved: Option<String>,
        to_assigned: bool,
        op: impl FnOnce(&mut Transfer) -> Result<usize, String>,
    ) {
        let res = op(&mut self.transfer);
        let ok = res.is_ok();
        self.apply_result(res, verb);
        if ok {
            self.focus_arrival(tx, moved.as_deref(), to_assigned);
        }
    }

    pub fn assign_selected(&mut self, tx: &mut Tx) {
        let moved = self.first_moved(false, true);
        self.transfer_with_focus(tx, "Assigned", moved, true, Transfer::assign_selected);
    }

    pub fn assign_all(&mut self, tx: &mut Tx) {
        let moved = self.first_moved(false, false);
        self.transfer_with_focus(tx, "Assigned", moved, true, Transfer::assign_all_visible);
    }

    pub fn remove_selected(&mut self, tx: &mut Tx) {
        let moved = self.first_moved(true, true);
        self.transfer_with_focus(tx, "Removed", moved, false, Transfer::remove_selected);
    }

    pub fn remove_all(&mut self, tx: &mut Tx) {
        let moved = self.first_moved(true, false);
        self.transfer_with_focus(tx, "Removed", moved, false, Transfer::remove_all_visible);
    }

    fn undo(&mut self) {
        if self.transfer.undo() {
            self.message.clear();
            self.error = false;
        }
    }

    fn redo(&mut self) {
        if self.transfer.redo() {
            self.message.clear();
            self.error = false;
        }
    }

    pub fn actions<S: 'static>(s: &S, a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("transfer.search", move |s, tx| {
            tx.focus(format!("{}-avail-search", (b.get)(s).key), true)
        });
        let m = (b.get)(s);
        if m.transfer.selected_available_count() > 0 {
            a.on("transfer.assign", move |s, tx| {
                (b.edit)(s).assign_selected(tx)
            });
        }
        if m.transfer.selected_assigned_count() > 0 {
            a.on("transfer.remove", move |s, tx| {
                (b.edit)(s).remove_selected(tx)
            });
        }
        if m.transfer.can_undo() {
            a.on("transfer.undo", move |s, _| (b.edit)(s).undo());
        }
        if m.transfer.can_redo() {
            a.on("transfer.redo", move |s, _| (b.edit)(s).redo());
        }
    }

    fn item_row<S: 'static>(
        &self,
        k: &Kit,
        b: Bind<S, Self>,
        item: &TransferItem,
        assigned_pane: bool,
        index: usize,
        total: usize,
    ) -> El {
        let key = &self.key;
        let id = item.id.clone();
        let selected = if assigned_pane {
            self.transfer.is_assigned_selected(&id)
        } else {
            self.transfer.is_available_selected(&id)
        };
        let prefix = if assigned_pane { "assigned" } else { "avail" };
        let id_toggle = id.clone();

        let check = row()
            .size(18., 18.)
            .radius(5.)
            .center()
            .fill(if selected { k.c.bg_accent } else { k.c.bg_deep })
            .border(
                1.5,
                if selected {
                    k.c.bg_accent
                } else {
                    k.c.text_weak.alpha(0.55)
                },
            )
            .child(
                text(if selected { "✓" } else { "" })
                    .font(TextStyle::new(11., 700.))
                    .color(k.c.bg_base),
            );

        let mut info = col().gap(1.).grow(1.).shrink().min_w(0.).child(
            text(&item.label)
                .font(TextStyle::new(13., 560.))
                .color(k.c.text_strong)
                .truncate(),
        );
        if !item.detail.is_empty() {
            info = info.child(muted(&item.detail, k));
        }

        let pick = row()
            .key(format!("{key}-{prefix}-{id}"))
            .role("button")
            .label(format!(
                "{} {}",
                if selected { "Selected" } else { "Select" },
                item.label
            ))
            .focusable(true)
            .hit()
            .press_on_return()
            .focus_ring(2., -2., k.c.border_focus)
            .center_y()
            .gap(8.)
            .grow(1.)
            .shrink()
            .min_w(0.)
            .on_press(move |s: &mut S| {
                let m = (b.edit)(s);
                if assigned_pane {
                    m.transfer.toggle_assigned(&id_toggle);
                } else {
                    m.transfer.toggle_available(&id_toggle);
                }
            })
            .child(check)
            .child(info);

        let mut line = row()
            .key(format!("{key}-{prefix}-row-{id}"))
            .center_y()
            .gap(6.)
            .padding(8.)
            .radius(8.)
            .fill(if selected {
                k.c.bg_accent.alpha(0.14)
            } else {
                k.c.bg_base
            })
            .border(
                1.,
                if selected {
                    k.c.bg_accent
                } else {
                    k.c.border_weak
                },
            )
            .child(pick);

        if assigned_pane {
            if item.locked {
                line = line.child(
                    row().px(6.).py(2.).radius(99.).fill(k.c.warning.bg).child(
                        text("Required")
                            .font(TextStyle::new(11., 600.))
                            .color(k.c.warning.fg),
                    ),
                );
            }
            // A step button disables itself once the item reaches the visible edge. Focus
            // then returns to the item's row, which every shown item keeps.
            let pick_key = format!("{key}-assigned-{}", item.id);
            let step_btn = |glyph: &'static str,
                            a11y: String,
                            btn_key: String,
                            disabled: bool,
                            ends_at_edge: bool,
                            id: String,
                            delta: isize| {
                let mut el = row()
                    .key(btn_key)
                    .role("button")
                    .label(a11y)
                    .size(24., 22.)
                    .center()
                    .radius(5.)
                    .disabled(disabled)
                    .focus_ring(2., -2., k.c.border_focus)
                    .child(
                        text(glyph)
                            .font(TextStyle::new(12., 620.))
                            .color(if disabled {
                                k.c.text_weak.alpha(0.45)
                            } else {
                                k.c.text_base
                            }),
                    );
                if !disabled {
                    let pick_key = pick_key.clone();
                    el = el.focusable(true).hit().press_on_return().on_press(
                        move |s: &mut S, tx: &mut Tx| {
                            let moved = (b.edit)(s).transfer.move_assigned(&id, delta);
                            if moved && ends_at_edge {
                                tx.focus(&pick_key, true);
                            }
                        },
                    );
                }
                el
            };
            line = line
                .child(step_btn(
                    "↑",
                    format!("Move {} up", item.label),
                    format!("{key}-up-{id}"),
                    index == 0,
                    index == 1,
                    id.clone(),
                    -1,
                ))
                .child(step_btn(
                    "↓",
                    format!("Move {} down", item.label),
                    format!("{key}-down-{id}"),
                    index + 1 >= total,
                    index + 2 >= total,
                    id.clone(),
                    1,
                ));
        }
        line
    }

    pub fn view<S: 'static>(
        s: &S,
        k: &Kit,
        b: Bind<S, Self>,
        left_title: &str,
        right_title: &str,
        compact: bool,
    ) -> El {
        let m = (b.get)(s);
        let key = &m.key;
        let avail = m.transfer.available();
        let assigned = m.transfer.assigned();

        let cap = match m.transfer.max_assigned() {
            Some(max) => format!("{} / {}", m.transfer.all_assigned_count(), max),
            None => m.transfer.all_assigned_count().to_string(),
        };

        let top = row()
            .gap(8.)
            .center_y()
            .child(muted(
                format!(
                    "{} available   ·   {} assigned",
                    m.transfer.all_available_count(),
                    cap
                ),
                k,
            ))
            .child(spacer())
            .child(
                Button::new("Undo")
                    .variant(ButtonVariant::Outline)
                    .disabled(!m.transfer.can_undo())
                    .on_press(move |s: &mut S| (b.edit)(s).undo())
                    .build(k)
                    .key(format!("{key}-undo")),
            )
            .child(
                Button::new("Redo")
                    .variant(ButtonVariant::Outline)
                    .disabled(!m.transfer.can_redo())
                    .on_press(move |s: &mut S| (b.edit)(s).redo())
                    .build(k)
                    .key(format!("{key}-redo")),
            );

        let avail_search = TextInput::new(&m.avail_search)
            .width(None)
            .label(format!("Search {left_title}"))
            .placeholder(format!("Filter {}", left_title.to_lowercase()))
            .leading_icon(k.glyph.search)
            .on_edit(move |s: &mut S| &mut (b.edit)(s).avail_search)
            .on_change(move |s: &mut S, _| {
                let m = (b.edit)(s);
                let q = m.avail_search.text.clone();
                m.transfer.set_available_query(&q);
            })
            .build(k)
            .key(format!("{key}-avail-search"))
            .key_context("Typing")
            .w_full();

        let assigned_search = TextInput::new(&m.assigned_search)
            .width(None)
            .label(format!("Search {right_title}"))
            .placeholder(format!("Filter {}", right_title.to_lowercase()))
            .leading_icon(k.glyph.search)
            .on_edit(move |s: &mut S| &mut (b.edit)(s).assigned_search)
            .on_change(move |s: &mut S, _| {
                let m = (b.edit)(s);
                let q = m.assigned_search.text.clone();
                m.transfer.set_assigned_query(&q);
            })
            .build(k)
            .key(format!("{key}-assigned-search"))
            .key_context("Typing")
            .w_full();

        let mut avail_list = col().key(format!("{key}-avail-list")).gap(6.);
        avail_list = if compact {
            avail_list.grow(1.).min_h(0.).scroll(Default::default())
        } else {
            avail_list.max_h(300.).scroll(Default::default())
        };
        if avail.is_empty() {
            avail_list = avail_list.child(muted("No available items", k));
        } else {
            let n = avail.len();
            for (i, item) in avail.iter().enumerate() {
                avail_list = avail_list.child(m.item_row(k, b, item, false, i, n));
            }
        }

        let mut assigned_list = col().key(format!("{key}-assigned-list")).gap(6.);
        assigned_list = if compact {
            assigned_list.grow(1.).min_h(0.).scroll(Default::default())
        } else {
            assigned_list.max_h(300.).scroll(Default::default())
        };
        if assigned.is_empty() {
            assigned_list = assigned_list.child(muted("No assigned items", k));
        } else {
            let n = assigned.len();
            for (i, item) in assigned.iter().enumerate() {
                assigned_list = assigned_list.child(m.item_row(k, b, item, true, i, n));
            }
        }

        let left_pane = col()
            .gap(8.)
            .padding(10.)
            .radius(10.)
            .fill(k.c.bg_deep)
            .border(1., k.c.border_weak)
            .grow(1.)
            .min_w(0.)
            .min_h(0.)
            .child(
                row()
                    .center_y()
                    .gap(8.)
                    .child(
                        text(left_title)
                            .font(TextStyle::new(14., 650.))
                            .color(k.c.text_strong),
                    )
                    .child(muted(avail.len().to_string(), k))
                    .child(spacer())
                    .child(
                        Button::new("Select all")
                            .variant(ButtonVariant::Ghost)
                            .disabled(avail.is_empty())
                            .on_press(move |s: &mut S| (b.edit)(s).transfer.select_all_available())
                            .build(k)
                            .key(format!("{key}-avail-all")),
                    ),
            )
            .child(avail_search)
            .child(avail_list);

        let right_pane = col()
            .gap(8.)
            .padding(10.)
            .radius(10.)
            .fill(k.c.bg_deep)
            .border(1., k.c.border_weak)
            .grow(1.)
            .min_w(0.)
            .min_h(0.)
            .child(
                row()
                    .center_y()
                    .gap(8.)
                    .child(
                        text(right_title)
                            .font(TextStyle::new(14., 650.))
                            .color(k.c.text_strong),
                    )
                    .child(muted(cap, k))
                    .child(spacer())
                    .child(
                        Button::new("Select all")
                            .variant(ButtonVariant::Ghost)
                            .disabled(assigned.is_empty())
                            .on_press(move |s: &mut S| (b.edit)(s).transfer.select_all_assigned())
                            .build(k)
                            .key(format!("{key}-assigned-all")),
                    ),
            )
            .child(assigned_search)
            .child(assigned_list);

        let assign_btn = Button::new("Add →")
            .variant(ButtonVariant::Contrast)
            .disabled(m.transfer.selected_available_count() == 0)
            .on_press(move |s: &mut S, tx: &mut Tx| (b.edit)(s).assign_selected(tx))
            .build(k)
            .key(format!("{key}-assign"));
        let assign_all_btn = Button::new("All ⇒")
            .variant(ButtonVariant::Outline)
            .disabled(avail.is_empty())
            .on_press(move |s: &mut S, tx: &mut Tx| (b.edit)(s).assign_all(tx))
            .build(k)
            .key(format!("{key}-assign-all"));
        let remove_btn = Button::new("← Remove")
            .variant(ButtonVariant::Outline)
            .disabled(m.transfer.selected_assigned_count() == 0)
            .on_press(move |s: &mut S, tx: &mut Tx| (b.edit)(s).remove_selected(tx))
            .build(k)
            .key(format!("{key}-remove"));
        let remove_all_btn = Button::new("⇐ Clear")
            .variant(ButtonVariant::Ghost)
            .disabled(assigned.is_empty())
            .on_press(move |s: &mut S, tx: &mut Tx| (b.edit)(s).remove_all(tx))
            .build(k)
            .key(format!("{key}-remove-all"));

        let middle = if compact {
            row()
                .gap(6.)
                .center_y()
                .flex_wrap()
                .child(assign_btn)
                .child(assign_all_btn)
                .child(remove_btn)
                .child(remove_all_btn)
        } else {
            col()
                .gap(8.)
                .w(112.)
                .center_y()
                .child(assign_btn.w_full())
                .child(assign_all_btn.w_full())
                .child(remove_btn.w_full())
                .child(remove_all_btn.w_full())
        };

        let panes = if compact {
            col()
                .gap(10.)
                .grow(1.)
                .min_h(0.)
                .child(left_pane)
                .child(middle)
                .child(right_pane)
        } else {
            row()
                .gap(12.)
                .min_h(0.)
                .child(left_pane)
                .child(middle)
                .child(right_pane)
        };

        let mut root = col()
            .key(format!("{key}-transfer"))
            .role("group")
            .label("Transfer list")
            .gap(10.)
            .grow(1.)
            .min_h(0.);
        if !compact {
            root = root.scroll(Default::default());
        }
        root = root.child(top);
        if !m.message.is_empty() {
            root = root.child(notice(&m.message, m.error, k, format!("{key}-message")));
        }
        root.child(panes)
    }
}
