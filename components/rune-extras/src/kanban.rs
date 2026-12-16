//! Multi-lane Kanban board view with WIP limits, live search, tag filters, quick-add, and undo/redo.
use crate::{Bind, Board, Card, Priority, muted, notice};
use rune::{Color, El, TextEdit, TextStyle, Tx, col, el, row, spacer, text};
use rune_kit_core::{Button, ButtonVariant, Kit, TextInput};

pub struct Kanban {
    key: String,
    pub board: Board,
    search: TextEdit,
    draft: TextEdit,
    target_lane: usize,
    pub message: String,
    error: bool,
}

/// A priority pill's surface and its text. Urgent and High use Kit's status surfaces, which
/// the theme pairs for contrast. Normal is a quiet accent tint and Low a neutral one.
fn priority_style(p: Priority, k: &Kit) -> (Color, Color) {
    match p {
        Priority::Urgent => (k.c.danger.bg, k.c.danger.fg),
        Priority::High => (k.c.warning.bg, k.c.warning.fg),
        Priority::Normal => (k.c.bg_accent.alpha(0.14), k.c.text_strong),
        Priority::Low => (k.c.surface_weak, k.c.text_base),
    }
}

fn tag_key(tag: &str) -> String {
    // Keep existing readable keys for simple tags. Complex tags get a stable hash suffix,
    // so distinct tags such as "a b" and "a-b" cannot collide on the same element key.
    if !tag.is_empty()
        && tag
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return tag.to_owned();
    }
    let slug: String = tag
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "tag" } else { slug };
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in tag.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{slug}-{hash:016x}")
}

fn mini_btn<S: 'static>(
    k: &Kit,
    glyph: &str,
    a11y: String,
    key: String,
    disabled: bool,
    outlined: bool,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut b = row()
        .key(key)
        .role("button")
        .label(a11y)
        .size(26., 22.)
        .center()
        .radius(5.)
        .fill(if outlined {
            k.c.bg_deep
        } else {
            Color::TRANSPARENT
        })
        .border(
            if outlined { 1. } else { 0. },
            if disabled {
                k.c.border_weak.alpha(0.5)
            } else {
                k.c.border_weak
            },
        )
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
        b = b.focusable(true).hit().press_on_return().on_press(on_press);
    }
    b
}

impl Kanban {
    pub fn new(key: &str, board: Board) -> Self {
        Self {
            key: key.into(),
            board,
            search: TextEdit::default(),
            draft: TextEdit::default(),
            target_lane: 0,
            message: String::new(),
            error: false,
        }
    }

    pub fn set_search(&mut self, query: &str) {
        self.search = TextEdit::new(query);
        self.board.search(query);
    }

    pub fn clear_filters(&mut self) {
        self.search = TextEdit::default();
        self.board.clear_filters();
        self.message.clear();
        self.error = false;
    }

    /// The lane quick-add writes to. Kept inside the board in case the host replaced it.
    fn target(&self) -> usize {
        self.target_lane
            .min(self.board.lanes().len().saturating_sub(1))
    }

    pub fn submit_draft(&mut self) -> Result<String, String> {
        let target = self.target();
        let lane_id = self.board.lanes()[target].id.clone();
        let title = self.draft.text.clone();
        let res = self
            .board
            .add_card(&title, &lane_id, Priority::Normal, "", vec![]);
        match &res {
            Ok(id) => {
                self.draft = TextEdit::default();
                // A filter can hide the card just added. Say so, or the add looks like a no-op.
                self.message = if self.board.is_visible(id) {
                    format!("Added to {}", self.board.lanes()[target].title)
                } else {
                    format!(
                        "Added to {}. The filter hides it.",
                        self.board.lanes()[target].title
                    )
                };
                self.error = false;
            }
            Err(e) => {
                self.message = e.clone();
                self.error = true;
            }
        }
        res
    }

    fn cycle_target(&mut self) {
        let count = self.board.lanes().len();
        if count > 0 {
            self.target_lane = (self.target_lane + 1) % count;
        }
    }

    /// Move the selected card from the keyboard. A selection the filter hides is kept
    /// but not acted on: moving a card nobody can see would look like a lost keystroke.
    fn step_selected(&mut self, delta: isize) {
        if let Some(id) = self.board.selected().map(str::to_owned) {
            if !self.board.is_visible(&id) {
                self.message = "The selected card is hidden by the filter".into();
                self.error = true;
                return;
            }
            self.step_card(&id, delta);
        }
    }

    fn step_card(&mut self, id: &str, delta: isize) -> bool {
        match self.board.step_lane(id, delta) {
            Ok(()) => {
                self.message.clear();
                self.error = false;
                true
            }
            Err(e) => {
                self.message = e;
                self.error = true;
                false
            }
        }
    }

    /// After a move the button that had focus can be the one that is now disabled at
    /// the edge. Focus returns to the card's title, which every card keeps.
    fn refocus_if_at_edge(tx: &mut Tx, key: &str, id: &str, at_edge: bool) {
        if at_edge {
            tx.focus(format!("{key}-card-{id}"), true);
        }
    }

    fn undo(&mut self) {
        if self.board.undo() {
            self.message.clear();
            self.error = false;
        }
    }

    fn redo(&mut self) {
        if self.board.redo() {
            self.message.clear();
            self.error = false;
        }
    }

    pub fn actions<S: 'static>(s: &S, a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("kanban.search", move |s, tx| {
            tx.focus(format!("{}-search", (b.get)(s).key), true)
        });
        a.on("kanban.add", move |s, tx| {
            tx.focus(format!("{}-draft", (b.get)(s).key), true)
        });
        let m = (b.get)(s);
        if m.board.selected().is_some() {
            a.on("kanban.move_right", move |s, _| {
                (b.edit)(s).step_selected(1)
            });
            a.on("kanban.move_left", move |s, _| {
                (b.edit)(s).step_selected(-1)
            });
        }
        if m.board.can_undo() {
            a.on("kanban.undo", move |s, _| (b.edit)(s).undo());
        }
        if m.board.can_redo() {
            a.on("kanban.redo", move |s, _| (b.edit)(s).redo());
        }
    }

    fn card_view<S: 'static>(
        &self,
        k: &Kit,
        b: Bind<S, Self>,
        card: &Card,
        lane_pos: (usize, usize),
        card_pos: (usize, usize),
    ) -> El {
        let (lane_index, lane_count) = lane_pos;
        let (card_index, lane_len) = card_pos;
        let key = &self.key;
        let root = self.key.clone();
        let id = card.id.clone();
        let selected = self.board.selected() == Some(card.id.as_str());
        let (p_fill, p_color) = priority_style(card.priority, k);

        let id_sel = id.clone();
        let title_btn = row()
            .key(format!("{key}-card-{id}"))
            .role("button")
            .label(&card.title)
            .focusable(true)
            .hit()
            .press_on_return()
            .w_full()
            .min_w(0.)
            .py(2.)
            .radius(5.)
            .focus_ring(2., -2., k.c.border_focus)
            .on_press(move |s: &mut S| (b.edit)(s).board.select(Some(&id_sel)))
            .child(
                text(&card.title)
                    .font(TextStyle::new(13., 620.))
                    .color(k.c.text_strong)
                    .truncate()
                    .grow(1.)
                    .shrink(),
            );

        let id_prio = id.clone();
        let prio_btn = row()
            .px(7.)
            .py(2.)
            .radius(99.)
            .fill(p_fill)
            .role("button")
            .label(format!(
                "Priority {} for {}",
                card.priority.label(),
                card.title
            ))
            .focusable(true)
            .hit()
            .press_on_return()
            .focus_ring(2., -2., k.c.border_focus)
            .on_press(move |s: &mut S| {
                let m = (b.edit)(s);
                m.board.cycle_priority(&id_prio);
                m.message.clear();
                m.error = false;
            })
            .key(format!("{key}-prio-{id}"))
            .child(
                text(card.priority.label())
                    .font(TextStyle::new(11., 640.))
                    .color(p_color),
            );

        let id_rm = id.clone();
        let lane = card.lane.clone();
        let remove_btn = mini_btn(
            k,
            "×",
            format!("Remove {}", card.title),
            format!("{key}-remove-{id}"),
            false,
            false,
            move |s: &mut S, tx: &mut Tx| {
                let m = (b.edit)(s);
                if m.board.remove_card(&id_rm).is_err() {
                    return;
                }
                m.message.clear();
                m.error = false;
                // Removing the focused card drops focus. Hand it, and the selection, to
                // the card that took this one's place, or the one above it.
                let neighbour = |pos: usize| {
                    m.board
                        .visible_in_lane(&lane)
                        .get(pos)
                        .map(|c| c.id.clone())
                };
                let next = neighbour(card_index).or_else(|| neighbour(card_index.wrapping_sub(1)));
                if let Some(id) = &next {
                    m.board.select(Some(id));
                }
                let target = next
                    .map(|id| format!("{}-card-{id}", m.key))
                    .unwrap_or_else(|| format!("{}-search", m.key));
                tx.focus(target, true);
            },
        );

        let mut meta = row().gap(5.).center_y().flex_wrap();
        if !card.assignee.is_empty() {
            meta = meta.child(muted(&card.assignee, k));
        }
        for tag in &card.tags {
            meta = meta.child(
                row().px(6.).py(2.).radius(5.).fill(k.c.bg_deep).child(
                    text(tag)
                        .font(TextStyle::new(11., 520.))
                        .color(k.c.text_weak),
                ),
            );
        }

        let id_left = id.clone();
        let id_right = id.clone();
        let id_up = id.clone();
        let id_down = id.clone();
        let key_l = root.clone();
        let key_r = root.clone();
        let key_u = root.clone();
        let key_d = root.clone();
        let controls = row()
            .gap(4.)
            .center_y()
            .child(mini_btn(
                k,
                "←",
                format!("Move {} left", card.title),
                format!("{key}-left-{id}"),
                lane_index == 0,
                true,
                move |s: &mut S, tx: &mut Tx| {
                    let moved = (b.edit)(s).step_card(&id_left, -1);
                    if moved {
                        Self::refocus_if_at_edge(tx, &key_l, &id_left, lane_index == 1);
                    }
                },
            ))
            .child(mini_btn(
                k,
                "↑",
                format!("Move {} up", card.title),
                format!("{key}-up-{id}"),
                card_index == 0,
                false,
                move |s: &mut S, tx: &mut Tx| {
                    let moved = (b.edit)(s).board.reorder_in_lane(&id_up, -1);
                    if moved {
                        Self::refocus_if_at_edge(tx, &key_u, &id_up, card_index == 1);
                    }
                },
            ))
            .child(mini_btn(
                k,
                "↓",
                format!("Move {} down", card.title),
                format!("{key}-down-{id}"),
                card_index + 1 >= lane_len,
                false,
                move |s: &mut S, tx: &mut Tx| {
                    let moved = (b.edit)(s).board.reorder_in_lane(&id_down, 1);
                    if moved {
                        Self::refocus_if_at_edge(tx, &key_d, &id_down, card_index + 2 >= lane_len);
                    }
                },
            ))
            .child(mini_btn(
                k,
                "→",
                format!("Move {} right", card.title),
                format!("{key}-right-{id}"),
                lane_index + 1 >= lane_count,
                true,
                move |s: &mut S, tx: &mut Tx| {
                    let moved = (b.edit)(s).step_card(&id_right, 1);
                    if moved {
                        Self::refocus_if_at_edge(
                            tx,
                            &key_r,
                            &id_right,
                            lane_index + 2 >= lane_count,
                        );
                    }
                },
            ));

        col()
            .key(format!("{key}-item-{id}"))
            .gap(6.)
            .padding(9.)
            .radius(8.)
            .fill(k.c.bg_base)
            .border(
                if selected { 1.5 } else { 1. },
                if selected {
                    k.c.bg_accent
                } else {
                    k.c.border_weak
                },
            )
            .child(
                row()
                    .gap(6.)
                    .center_y()
                    .child(prio_btn)
                    .child(spacer())
                    .child(remove_btn),
            )
            .child(title_btn)
            .child(meta)
            .child(controls)
    }

    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, compact: bool) -> El {
        let m = (b.get)(s);
        let key = &m.key;
        let search = TextInput::new(&m.search)
            .width(None)
            .label("Filter cards")
            .placeholder("Search cards, owners, tags")
            .leading_icon(k.glyph.search)
            .on_edit(move |s: &mut S| &mut (b.edit)(s).search)
            .on_change(move |s: &mut S, _| {
                let m = (b.edit)(s);
                let q = m.search.text.clone();
                m.board.search(&q);
            })
            .build(k)
            .key(format!("{key}-search"))
            .key_context("Typing")
            .grow(1.)
            .shrink()
            .min_w(140.);

        let lane_name = m
            .board
            .lanes()
            .get(m.target())
            .map_or("Lane", |l| l.title.as_str());
        let draft = TextInput::new(&m.draft)
            .width(None)
            .label("New card title")
            .placeholder(format!("New card for {lane_name}"))
            .on_edit(move |s: &mut S| &mut (b.edit)(s).draft)
            .on_submit(move |s: &mut S, _| {
                let _ = (b.edit)(s).submit_draft();
            })
            .build(k)
            .key(format!("{key}-draft"))
            .key_context("Typing")
            .grow(1.)
            .shrink()
            .min_w(140.);

        let add_bar = row()
            .gap(6.)
            .center_y()
            .grow(1.1)
            .shrink()
            .min_w(0.)
            .child(draft)
            .child(
                Button::new(format!("→ {lane_name}"))
                    .variant(ButtonVariant::Outline)
                    .on_press(move |s: &mut S| (b.edit)(s).cycle_target())
                    .build(k)
                    .key(format!("{key}-target"))
                    .label("Switch target lane"),
            )
            .child(
                Button::new("Add")
                    .variant(ButtonVariant::Contrast)
                    .on_press(move |s: &mut S| {
                        let _ = (b.edit)(s).submit_draft();
                    })
                    .build(k)
                    .key(format!("{key}-add")),
            );

        let history = row()
            .gap(6.)
            .center_y()
            .child(
                Button::new("Undo")
                    .variant(ButtonVariant::Outline)
                    .disabled(!m.board.can_undo())
                    .on_press(move |s: &mut S| (b.edit)(s).undo())
                    .build(k)
                    .key(format!("{key}-undo")),
            )
            .child(
                Button::new("Redo")
                    .variant(ButtonVariant::Outline)
                    .disabled(!m.board.can_redo())
                    .on_press(move |s: &mut S| (b.edit)(s).redo())
                    .build(k)
                    .key(format!("{key}-redo")),
            );

        let toolbar = if compact {
            col()
                .gap(8.)
                .child(row().gap(8.).center_y().child(search).child(history))
                .child(add_bar)
        } else {
            row()
                .gap(8.)
                .center_y()
                .child(search)
                .child(add_bar)
                .child(history)
        };

        let mut tags = row().gap(6.).center_y().flex_wrap();
        let active_tag = m.board.active_tag();
        tags = tags.child(
            Button::new("All")
                .variant(if active_tag.is_none() {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Ghost
                })
                .pressed(active_tag.is_none())
                .on_press(move |s: &mut S| (b.edit)(s).board.set_tag(None))
                .build(k)
                .key(format!("{key}-tag-all")),
        );
        for tag in m.board.all_tags() {
            let active = active_tag.is_some_and(|t| t.eq_ignore_ascii_case(&tag));
            let slug = tag_key(&tag);
            let value = tag.clone();
            tags = tags.child(
                Button::new(&tag)
                    .variant(if active {
                        ButtonVariant::Contrast
                    } else {
                        ButtonVariant::Outline
                    })
                    .pressed(active)
                    .on_press(move |s: &mut S| {
                        let m = (b.edit)(s);
                        if m.board
                            .active_tag()
                            .is_some_and(|t| t.eq_ignore_ascii_case(&value))
                        {
                            m.board.set_tag(None);
                        } else {
                            m.board.set_tag(Some(value.clone()));
                        }
                    })
                    .build(k)
                    .key(format!("{key}-tag-{slug}")),
            );
        }
        if !m.board.query().is_empty() || m.board.active_tag().is_some() {
            tags = tags.child(
                Button::new("Clear filters")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        let m = (b.edit)(s);
                        m.clear_filters();
                        tx.focus(format!("{}-search", m.key), true);
                    })
                    .build(k)
                    .key(format!("{key}-clear")),
            );
        }
        // On a narrow board the filter buttons fill the row. The count then drops to the
        // next line instead of being cut off.
        let status_row = row()
            .gap(10.)
            .center_y()
            .flex_wrap()
            .child(tags)
            .child(spacer())
            .child(
                muted(
                    format!(
                        "{} of {} cards",
                        m.board.visible_cards(),
                        m.board.total_cards()
                    ),
                    k,
                )
                .key(format!("{key}-count")),
            );

        let lane_total = m.board.lanes().len();
        // A wide board lines the lanes up and scrolls each one. A narrow board stacks them
        // in one vertical scroller: Rune reveals a focused control vertically only, so a
        // sideways lane row would take Tab onto controls that are off screen.
        let mut lanes: El = if compact { col() } else { row() };
        lanes = lanes.gap(12.);
        if !compact {
            lanes = lanes.grow(1.).min_h(0.);
        }
        for (i, lane) in m.board.lanes().iter().enumerate() {
            let total = m.board.lane_count(&lane.id);
            let at_wip = m.board.is_at_wip(&lane.id);
            let over_wip = m.board.is_over_wip(&lane.id);
            let badge_text = match lane.wip_limit {
                Some(limit) => format!("{total} / {limit}"),
                None => total.to_string(),
            };
            let (badge_fill, badge_color) = if over_wip {
                (k.c.danger.bg, k.c.danger.fg)
            } else if at_wip {
                (k.c.warning.bg, k.c.warning.fg)
            } else {
                (k.c.bg_base, k.c.text_weak)
            };
            let stripe = if over_wip {
                k.c.danger.fg
            } else if at_wip {
                k.c.warning.fg
            } else if i == m.target() {
                k.c.bg_accent
            } else {
                k.c.border_weak
            };
            let visible = m.board.visible_in_lane(&lane.id);
            let mut stack = col().gap(8.);
            if !compact {
                stack = stack.grow(1.).min_h(0.).scroll(Default::default());
            }
            if visible.is_empty() {
                stack = stack.child(
                    row()
                        .padding(12.)
                        .radius(8.)
                        .border(1., k.c.border_weak)
                        .child(muted(
                            if m.board.query().is_empty() && m.board.active_tag().is_none() {
                                "No cards in this lane"
                            } else {
                                "No matching cards"
                            },
                            k,
                        )),
                );
            } else {
                let len = visible.len();
                for (pos, card) in visible.into_iter().enumerate() {
                    stack = stack.child(m.card_view(k, b, card, (i, lane_total), (pos, len)));
                }
            }
            let header = row()
                .center_y()
                .gap(8.)
                .child(
                    text(&lane.title)
                        .font(TextStyle::new(14., 650.))
                        .color(k.c.text_strong)
                        .truncate()
                        .grow(1.)
                        .shrink(),
                )
                .child(
                    row().px(8.).py(3.).radius(99.).fill(badge_fill).child(
                        text(badge_text)
                            .font(TextStyle::new(11., 640.))
                            .color(badge_color),
                    ),
                );
            let mut lane_col = col()
                .key(format!("{key}-lane-{}", lane.id))
                .gap(10.)
                .padding(10.)
                .radius(10.)
                .fill(k.c.bg_deep)
                .border(1., k.c.border_weak)
                .min_w(0.)
                .grow(1.)
                .shrink()
                .child(el().h(3.).w_full().radius(2.).fill(stripe))
                .child(header)
                .child(stack);
            if !compact {
                lane_col = lane_col.min_h(0.);
            }
            lanes = lanes.child(lane_col);
        }

        let mut root = col()
            .key(format!("{key}-board"))
            .role("group")
            .label("Kanban board")
            .gap(10.)
            .grow(1.)
            .min_h(0.)
            .child(toolbar.key(format!("{key}-toolbar")))
            .child(status_row.key(format!("{key}-status")));
        if !m.message.is_empty() {
            root = root.child(notice(&m.message, m.error, k, format!("{key}-message")));
        }
        if compact {
            root.child(
                col()
                    .key(format!("{key}-lanes-wrap"))
                    .grow(1.)
                    .min_h(0.)
                    .scroll(Default::default())
                    .child(lanes),
            )
        } else {
            root.child(lanes.key(format!("{key}-lanes")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::tag_key;

    #[test]
    fn tag_keys_are_readable_for_simple_tags_and_distinct_for_complex_tags() {
        assert_eq!(tag_key("a11y"), "a11y");
        assert_ne!(tag_key("a b"), tag_key("a-b"));
        assert_ne!(tag_key("ci/cd"), tag_key("ci cd"));
        assert!(!tag_key("!!!").is_empty());
        assert_eq!(tag_key("a b"), tag_key("a b"));
    }
}
