//! Multi-select token/tag picker with removable chips, fuzzy suggestions, custom creation, and undo.
use crate::{Bind, TagOption, TagTone, TokenSet, muted, notice};
use rune::{AutoComplete, Color, El, Key, TextEdit, TextStyle, Tx, col, el, row, spacer, text};
use rune_kit_core::{Button, ButtonVariant, Kit, TextInput};

pub struct TagPicker {
    key: String,
    pub tokens: TokenSet,
    input: TextEdit,
    /// The suggestion the arrow keys highlight. `None` leaves Enter to commit what was typed.
    cursor: Option<usize>,
    pub message: String,
    error: bool,
}

/// A tone's dot and border colour.
fn tone_color(tone: TagTone, k: &Kit) -> Color {
    match tone {
        TagTone::Neutral => k.c.text_weak,
        TagTone::Accent => k.c.bg_accent,
        TagTone::Success => k.c.success.fg,
        TagTone::Warning => k.c.warning.fg,
        TagTone::Danger => k.c.danger.fg,
    }
}

/// The surface a chip of that tone is drawn on. Status tones take Kit's own surface so the
/// label keeps its contrast; neutral and accent are quiet tints under the strong text.
fn tone_surface(tone: TagTone, k: &Kit) -> Color {
    match tone {
        TagTone::Neutral => k.c.surface_weak,
        TagTone::Accent => k.c.bg_accent.alpha(0.14),
        TagTone::Success => k.c.success.bg,
        TagTone::Warning => k.c.warning.bg,
        TagTone::Danger => k.c.danger.bg,
    }
}

impl TagPicker {
    pub fn new(key: &str, tokens: TokenSet) -> Self {
        Self {
            key: key.into(),
            tokens,
            input: TextEdit::default(),
            cursor: None,
            message: String::new(),
            error: false,
        }
    }

    pub fn query(&self) -> &str {
        &self.input.text
    }

    fn clear_feedback(&mut self) {
        self.message.clear();
        self.error = false;
    }

    fn pick_option(&mut self, id: &str) {
        match self.tokens.add_option(id) {
            Ok(()) => {
                self.input = TextEdit::default();
                self.cursor = None;
                self.clear_feedback();
            }
            Err(e) => {
                self.message = e;
                self.error = true;
            }
        }
    }

    /// Enter and the Add button. A highlighted suggestion is what gets added. Otherwise
    /// the typed text is committed as typed, so a keyboard-only user never has to accept
    /// a fuzzy guess in place of the tag they wrote.
    pub fn submit_text(&mut self, tx: &mut Tx) {
        let raw = self.input.text.trim().to_owned();
        if raw.is_empty() {
            self.message = "Type a tag or choose a suggestion".into();
            self.error = true;
        } else {
            self.commit(&raw);
        }
        // Clearing the input rebuilds it; keep focus there for the next tag.
        tx.focus(format!("{}-input", self.key), true);
    }

    fn commit(&mut self, raw: &str) {
        let hits: Vec<String> = self
            .tokens
            .suggestions(raw)
            .into_iter()
            .map(|o| o.id.clone())
            .collect();
        if let Some(id) = self.cursor.and_then(|i| hits.get(i)) {
            self.pick_option(id);
            return;
        }
        // Typing a whole known tag adds that tag, not a custom copy of it.
        let exact = self
            .tokens
            .options()
            .iter()
            .find(|o| o.id.eq_ignore_ascii_case(raw) || o.label.eq_ignore_ascii_case(raw))
            .map(|o| o.id.clone());
        if let Some(id) = exact {
            self.pick_option(&id);
            return;
        }
        // Without custom tags the best match is the only thing Enter can add.
        if !self.tokens.policy().allow_custom {
            if let Some(id) = hits.first() {
                self.pick_option(id);
            } else {
                self.message = "No matching suggestion".into();
                self.error = true;
            }
            return;
        }
        self.add_raw(raw);
    }

    fn add_raw(&mut self, raw: &str) {
        match self.tokens.add_text(raw) {
            Ok(_) => {
                self.input = TextEdit::default();
                self.cursor = None;
                self.clear_feedback();
            }
            Err(e) => {
                self.message = e;
                self.error = true;
            }
        }
    }

    fn remove_tag(&mut self, id: &str) {
        if self.tokens.remove(id) {
            self.clear_feedback();
        }
    }

    fn undo(&mut self) {
        if self.tokens.undo() {
            self.clear_feedback();
        }
    }

    fn clear_all(&mut self) {
        if self.tokens.clear() {
            self.clear_feedback();
        }
    }

    pub fn actions<S: 'static>(s: &S, a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("tags.focus", move |s, tx| {
            tx.focus(format!("{}-input", (b.get)(s).key), true)
        });
        let m = (b.get)(s);
        if !m.tokens.selected().is_empty() {
            a.on("tags.clear", move |s, _| (b.edit)(s).clear_all());
        }
        if m.tokens.can_undo() {
            a.on("tags.undo", move |s, _| (b.edit)(s).undo());
        }
    }

    fn chip<S: 'static>(&self, k: &Kit, b: Bind<S, Self>, tag: &TagOption) -> El {
        let key = &self.key;
        let id = tag.id.clone();
        let color = tone_color(tag.tone, k);
        let dismiss = row()
            .key(format!("{key}-remove-{}", tag.id))
            .role("button")
            .label(format!("Remove {}", tag.label))
            .size(20., 20.)
            .center()
            .radius(99.)
            .focusable(true)
            .hit()
            .press_on_return()
            .focus_ring(2., -2., k.c.border_focus)
            .on_press(move |s: &mut S, tx: &mut Tx| {
                let m = (b.edit)(s);
                m.remove_tag(&id);
                tx.focus(format!("{}-input", m.key), true);
            })
            .child(
                text("×")
                    .font(TextStyle::new(13., 620.))
                    .color(k.c.text_weak),
            );
        row()
            .key(format!("{key}-chip-{}", tag.id))
            .center_y()
            .gap(6.)
            .pl(10.)
            .pr(6.)
            .py(4.)
            .radius(99.)
            .fill(tone_surface(tag.tone, k))
            .border(1., color.alpha(0.45))
            .child(el().size(7., 7.).radius(99.).fill(color))
            .child(
                text(&tag.label)
                    .font(TextStyle::new(13., 580.))
                    .color(k.c.text_strong),
            )
            .child(dismiss)
    }

    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, placeholder: &str) -> El {
        let m = (b.get)(s);
        let key = &m.key;
        let policy = m.tokens.policy();
        let selected = m.tokens.selected();
        let count_text = match policy.max_tags {
            Some(max) => format!("{} / {} selected", selected.len(), max),
            None => format!("{} selected", selected.len()),
        };

        let header = row()
            .gap(8.)
            .center_y()
            .child(
                row()
                    .px(9.)
                    .py(4.)
                    .radius(99.)
                    .fill(k.c.bg_accent.alpha(0.14))
                    .child(
                        text(count_text)
                            .font(TextStyle::new(12., 620.))
                            .color(k.c.text_strong)
                            .key(format!("{key}-count")),
                    ),
            )
            .child(muted(
                if policy.allow_custom {
                    "Pick suggestions or type a custom tag"
                } else {
                    "Choose from the available options"
                },
                k,
            ))
            .child(spacer())
            .child(
                Button::new("Undo")
                    .variant(ButtonVariant::Outline)
                    .disabled(!m.tokens.can_undo())
                    .on_press(move |s: &mut S| (b.edit)(s).undo())
                    .build(k)
                    .key(format!("{key}-undo")),
            )
            .child(
                Button::new("Clear")
                    .variant(ButtonVariant::Ghost)
                    .disabled(selected.is_empty())
                    .on_press(move |s: &mut S| (b.edit)(s).clear_all())
                    .build(k)
                    .key(format!("{key}-clear")),
            );

        let mut chips = row().gap(8.).center_y().flex_wrap();
        if selected.is_empty() {
            chips = chips.child(muted("No tags selected yet", k).key(format!("{key}-none")));
        } else {
            for tag in selected {
                chips = chips.child(m.chip(k, b, tag));
            }
        }
        let token_box = col()
            .key(format!("{key}-selected"))
            .padding(12.)
            .radius(10.)
            .fill(k.c.bg_deep)
            .border(1., k.c.border_weak)
            .child(chips);

        let hits = m.tokens.suggestions(&m.input.text);
        let highlighted = m.cursor.filter(|&c| c < hits.len());
        let input = TextInput::new(&m.input)
            .large()
            .width(None)
            .label("Find or add tags")
            .placeholder(placeholder)
            .leading_icon(k.glyph.search)
            .auto_complete(AutoComplete::List)
            .active_descendant(highlighted.map(|i| format!("{key}-opt-{}", hits[i].id)))
            .on_edit(move |s: &mut S| &mut (b.edit)(s).input)
            .on_change(move |s: &mut S, tx| {
                let m = (b.edit)(s);
                m.cursor = None;
                m.clear_feedback();
                tx.scroll_to_y(format!("{}-suggestions", m.key), 0.);
            })
            .on_key(move |s: &mut S, e, tx| {
                let m = (b.edit)(s);
                let hits = m.tokens.suggestions(&m.input.text);
                let n = hits.len();
                match e.key {
                    Key::Down if n > 0 => {
                        m.cursor = Some(match m.cursor {
                            Some(c) => (c + 1) % n,
                            None => 0,
                        });
                        let target = format!("{}-opt-{}", m.key, hits[m.cursor.unwrap_or(0)].id);
                        tx.scroll_into_view(target);
                        true
                    }
                    Key::Up if n > 0 => {
                        m.cursor = Some(match m.cursor {
                            Some(c) => (c + n - 1) % n,
                            None => n - 1,
                        });
                        let target = format!("{}-opt-{}", m.key, hits[m.cursor.unwrap_or(0)].id);
                        tx.scroll_into_view(target);
                        true
                    }
                    _ => false,
                }
            })
            .on_submit(move |s: &mut S, tx| (b.edit)(s).submit_text(tx))
            .build(k)
            .on_key_preview(move |s: &mut S, e, tx| match e.key {
                Key::Backspace => {
                    let m = (b.edit)(s);
                    if m.input.text.is_empty() && m.tokens.pop_last().is_some() {
                        m.clear_feedback();
                        return true;
                    }
                    false
                }
                Key::Escape => {
                    let m = (b.edit)(s);
                    if !m.input.text.is_empty() || !m.message.is_empty() {
                        m.input = TextEdit::default();
                        m.cursor = None;
                        m.clear_feedback();
                        tx.focus(format!("{}-input", m.key), true);
                        return true;
                    }
                    false
                }
                _ => false,
            })
            .key(format!("{key}-input"))
            .key_context("Typing")
            .grow(1.)
            .shrink()
            .min_w(0.);

        let entry_row = row().gap(8.).center_y().child(input).child(
            Button::new("Add")
                .variant(ButtonVariant::Contrast)
                .on_press(move |s: &mut S, tx: &mut Tx| {
                    (b.edit)(s).submit_text(tx);
                })
                .build(k)
                .key(format!("{key}-add")),
        );

        let mut list = col()
            .key(format!("{key}-suggestions"))
            .gap(6.)
            .max_h(280.)
            .min_h(0.)
            .scroll(Default::default());

        let typed = m.input.text.trim();
        let exact_match = !typed.is_empty()
            && (m.tokens.contains(typed)
                || m.tokens.options().iter().any(|o| {
                    o.id.eq_ignore_ascii_case(typed) || o.label.eq_ignore_ascii_case(typed)
                }));
        if policy.allow_custom && !typed.is_empty() && !exact_match {
            let value = typed.to_owned();
            list = list.child(
                row()
                    .center_y()
                    .gap(8.)
                    .padding(9.)
                    .radius(8.)
                    .fill(k.c.bg_accent.alpha(0.14))
                    .border(1., k.c.bg_accent)
                    .child(
                        Button::new(format!("Create \"{typed}\""))
                            .variant(ButtonVariant::Contrast)
                            .on_press(move |s: &mut S, tx: &mut Tx| {
                                let m = (b.edit)(s);
                                m.add_raw(&value);
                                tx.focus(format!("{}-input", m.key), true);
                            })
                            .build(k)
                            .key(format!("{key}-create")),
                    )
                    .child(muted("Adds a custom tag", k)),
            );
        }

        if hits.is_empty() {
            if !policy.allow_custom || typed.is_empty() {
                list = list.child(
                    muted(
                        if typed.is_empty() {
                            "All suggested tags are already selected"
                        } else {
                            "No matching suggestions"
                        },
                        k,
                    )
                    .key(format!("{key}-empty")),
                );
            }
        } else {
            for (i, opt) in hits.iter().enumerate() {
                let id = opt.id.clone();
                let active = Some(i) == highlighted;
                let color = tone_color(opt.tone, k);
                let btn = Button::new(&opt.label)
                    .variant(if active {
                        ButtonVariant::Contrast
                    } else {
                        ButtonVariant::Ghost
                    })
                    .pressed(active)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        let m = (b.edit)(s);
                        m.pick_option(&id);
                        tx.focus(format!("{}-input", m.key), true);
                    })
                    .build(k)
                    .key(format!("{key}-opt-{}", opt.id));
                list = list.child(
                    row()
                        .key(format!("{key}-row-{}", opt.id))
                        .center_y()
                        .gap(10.)
                        .padding(8.)
                        .radius(8.)
                        .fill(if active {
                            k.c.bg_accent.alpha(0.12)
                        } else {
                            k.c.bg_deep
                        })
                        .border(
                            1.,
                            if active {
                                k.c.bg_accent
                            } else {
                                k.c.border_weak
                            },
                        )
                        .child(el().size(8., 8.).radius(99.).fill(color))
                        .child(btn)
                        .child(spacer())
                        .child(muted(&opt.detail, k)),
                );
            }
        }

        let mut root = col()
            .key(format!("{key}-picker"))
            .role("group")
            .label("Tag picker")
            .gap(12.)
            .grow(1.)
            .min_h(0.)
            .scroll(Default::default())
            .child(header)
            .child(token_box)
            .child(entry_row);
        if !m.message.is_empty() {
            root = root.child(notice(&m.message, m.error, k, format!("{key}-message")));
        }
        // One hint is one wrapping unit, so a narrow picker never cuts a key from its action.
        let mut hints = row().gap(14.).center_y().flex_wrap();
        for (keys, what) in [
            ("↑ ↓", "Highlight a suggestion"),
            ("Enter", "Add it, or the typed tag"),
            ("Backspace", "Remove last"),
            ("Esc", "Clear"),
        ] {
            hints = hints.child(
                row()
                    .gap(5.)
                    .center_y()
                    .child(muted(keys, k))
                    .child(muted(what, k)),
            );
        }
        root.child(list).child(hints)
    }
}
