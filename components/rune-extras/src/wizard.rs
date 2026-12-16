//! Guided multi-step wizard view with progress rail, validation gates, optional skips, and reset.
use crate::{Bind, StepSpec, StepStatus, Stepper, muted, notice};
use rune::{Color, El, TextStyle, Tx, col, el, row, spacer, text};
use rune_kit_core::{Button, ButtonVariant, Kit};

pub type ValidateStep<S> = fn(&S, &str) -> Result<(), String>;

pub struct Wizard {
    key: String,
    pub stepper: Stepper,
    pub completions: u64,
}

impl Wizard {
    pub fn new(key: &str, steps: Vec<StepSpec>) -> Result<Self, String> {
        Ok(Self {
            key: key.into(),
            stepper: Stepper::new(steps)?,
            completions: 0,
        })
    }

    /// Run `op` on a copy of the stepper so the validator can read the app state while
    /// the step changes. Returns false when a step failed validation.
    fn leave<S>(
        s: &mut S,
        b: Bind<S, Self>,
        validate: ValidateStep<S>,
        op: impl FnOnce(
            &mut Stepper,
            &mut dyn FnMut(usize) -> Result<(), String>,
        ) -> Result<bool, String>,
    ) -> bool {
        let ids: Vec<String> = (b.get)(s)
            .stepper
            .steps()
            .iter()
            .map(|step| step.id.clone())
            .collect();
        let mut stepper = (b.get)(s).stepper.clone();
        let mut check = |index: usize| validate(s, &ids[index]);
        let outcome = op(&mut stepper, &mut check);
        let w = (b.edit)(s);
        w.stepper = stepper;
        if outcome == Ok(true) {
            w.completions += 1;
        }
        outcome.is_ok()
    }

    /// Validate the current step and continue. Returns false when validation failed. An
    /// earlier step that no longer passes is checked again before the wizard finishes and
    /// then becomes the current step.
    pub fn advance<S>(s: &mut S, b: Bind<S, Self>, validate: ValidateStep<S>) -> bool {
        Self::leave(s, b, validate, |stepper, check| stepper.advance(check))
    }

    /// Skip the current optional step. The earlier completed steps are checked first when
    /// this is the last step, so skipping is not a way around validation.
    pub fn skip<S>(s: &mut S, b: Bind<S, Self>, validate: ValidateStep<S>) -> bool {
        Self::leave(s, b, validate, |stepper, check| stepper.skip(check))
    }

    /// After a failed step moved the wizard to another step, the control that had focus is
    /// gone. Put focus on that step's error, one Tab away from its first field.
    fn focus_error_if_moved<S>(s: &mut S, tx: &mut Tx, b: Bind<S, Self>, before: usize) {
        let w = (b.get)(s);
        if w.stepper.current() != before && w.stepper.current_error().is_some() {
            tx.focus(format!("{}-error", w.key), true);
        }
    }

    pub fn actions<S: 'static>(
        s: &S,
        a: &mut crate::shortcuts::Actions<S>,
        b: Bind<S, Self>,
        validate: ValidateStep<S>,
    ) {
        let w = (b.get)(s);
        if !w.stepper.is_finished() {
            a.on("wizard.next", move |s, tx| {
                let before = (b.get)(s).stepper.current();
                Self::advance(s, b, validate);
                Self::focus_error_if_moved(s, tx, b, before);
            });
        }
        if !w.stepper.is_first() || w.stepper.is_finished() {
            a.on("wizard.back", move |s, _| {
                (b.edit)(s).stepper.back();
            });
        }
        a.on("wizard.reset", move |s, _| (b.edit)(s).stepper.reset());
    }

    /// A rail badge's surface, ink, ring and mark. Each status sits on a Kit surface that
    /// the theme pairs with its ink, so the mark keeps its contrast in both appearances.
    fn badge_style(status: StepStatus, k: &Kit) -> (Color, Color, Color, &'static str) {
        match status {
            StepStatus::Completed => (k.c.success.bg, k.c.success.fg, k.c.success.fg, "✓"),
            StepStatus::Skipped => (k.c.bg_base, k.c.text_weak, k.c.text_weak, "–"),
            StepStatus::Error => (k.c.danger.bg, k.c.danger.fg, k.c.danger.fg, "!"),
            StepStatus::Active => (
                k.c.bg_accent.alpha(0.14),
                k.c.text_strong,
                k.c.bg_accent,
                "",
            ),
            StepStatus::Pending => (k.c.bg_base, k.c.text_weak, k.c.text_weak, ""),
        }
    }

    fn rail<S: 'static>(&self, k: &Kit, b: Bind<S, Self>, compact: bool) -> El {
        let key = &self.key;
        let steps = self.stepper.steps();
        // Show progress through the current step, so the first step already fills a quarter
        // of the track instead of leaving the bar empty until an advance completes.
        let frac = if self.stepper.is_finished() {
            1.
        } else {
            (self.stepper.current() + 1) as f32 / steps.len() as f32
        }
        .clamp(0., 1.);
        let bar = row()
            .h(6.)
            .w_full()
            .radius(3.)
            .fill(k.c.border_strong.alpha(0.32))
            .child(
                el().h_full()
                    .w_frac(frac)
                    .radius(3.)
                    .fill(if self.stepper.is_finished() {
                        k.c.success.fg
                    } else {
                        k.c.bg_accent
                    }),
            );

        let mut rail = row().gap(8.).center_y().flex_wrap();
        for (i, step) in steps.iter().enumerate() {
            let status = self.stepper.status(i);
            let (surface, ink, ring, mark) = Self::badge_style(status, k);
            let num = (i + 1).to_string();
            let glyph = if mark.is_empty() { num.as_str() } else { mark };
            let active = status == StepStatus::Active || status == StepStatus::Error;
            let allowed = self.stepper.can_jump(i);

            let badge = row()
                .size(24., 24.)
                .radius(99.)
                .center()
                .fill(surface)
                .border(1., ring)
                .child(text(glyph).font(TextStyle::new(12., 700.)).color(ink));

            let mut item_text = col().gap(1.).child(
                text(&step.title)
                    .font(TextStyle::new(13., if active { 650. } else { 520. }))
                    .color(if active || allowed {
                        k.c.text_strong
                    } else {
                        k.c.text_weak
                    })
                    .truncate(),
            );
            if !compact && step.optional {
                item_text = item_text.child(muted("Optional", k));
            }

            let mut pill = row()
                .key(format!("{key}-step-{}", step.id))
                .gap(8.)
                .center_y()
                .px(10.)
                .py(7.)
                .radius(8.)
                .fill(if status == StepStatus::Error {
                    k.c.danger.bg
                } else if active {
                    k.c.bg_accent.alpha(0.12)
                } else {
                    k.c.bg_base
                })
                .border(1., if active { ring } else { k.c.border_weak })
                .child(badge)
                .child(item_text);

            if allowed {
                pill = pill
                    .role("button")
                    .label(format!("Step {} {}", i + 1, step.title))
                    .focus_ring(2., -2., k.c.border_focus)
                    .focusable(true)
                    .hit()
                    .press_on_return()
                    .on_press(move |s: &mut S| {
                        let _ = (b.edit)(s).stepper.jump(i);
                    });
            }
            rail = rail.child(pill);

            if i + 1 < steps.len() && !compact {
                let done = matches!(status, StepStatus::Completed | StepStatus::Skipped);
                rail = rail.child(el().h(2.).w(18.).radius(1.).fill(if done {
                    k.c.success.fg
                } else {
                    k.c.border_weak
                }));
            }
        }

        col()
            .gap(10.)
            .padding(12.)
            .radius(10.)
            .fill(k.c.bg_deep)
            .border(1., k.c.border_weak)
            .child(bar)
            .child(rail)
    }

    pub fn view<S: 'static>(
        s: &S,
        k: &Kit,
        b: Bind<S, Self>,
        finish_label: &str,
        compact: bool,
        validate: ValidateStep<S>,
        body: impl FnOnce(&str) -> El,
    ) -> El {
        let w = (b.get)(s);
        let key = &w.key;
        let finished = w.stepper.is_finished();
        let step = w.stepper.current_step();
        let total = w.stepper.steps().len();
        let current = w.stepper.current();

        let content = if finished {
            col()
                .key(format!("{key}-done"))
                .gap(12.)
                .padding(16.)
                .radius(10.)
                .fill(k.c.bg_deep)
                .border(1., k.c.success.fg)
                .w_full()
                .child(
                    row()
                        .gap(8.)
                        .center_y()
                        .child(
                            row().px(9.).py(3.).radius(99.).fill(k.c.success.bg).child(
                                text("Completed")
                                    .font(TextStyle::new(12., 650.))
                                    .color(k.c.success.fg),
                            ),
                        )
                        .child(muted(
                            format!(
                                "{} of {} steps finalized",
                                w.stepper.completed_count(),
                                total
                            ),
                            k,
                        )),
                )
                .child(body("complete"))
        } else {
            let mut card = col()
                .key(format!("{key}-body"))
                .gap(12.)
                .padding(16.)
                .radius(10.)
                .fill(k.c.bg_deep)
                .border(1., k.c.border_weak)
                .w_full()
                .min_h(220.)
                .child(
                    col()
                        .key(format!("{key}-header"))
                        .gap(4.)
                        .child(muted(
                            format!(
                                "Step {} of {}{}",
                                current + 1,
                                total,
                                if step.optional { "  ·  Optional" } else { "" }
                            ),
                            k,
                        ))
                        .child(
                            text(&step.title)
                                .font(TextStyle::new(18., 650.))
                                .color(k.c.text_strong),
                        )
                        .child(muted(&step.subtitle, k)),
                );
            if let Some(err) = w.stepper.current_error() {
                card = card.child(
                    notice(err, true, k, format!("{key}-error"))
                        .focusable(true)
                        .focus_ring(2., -2., k.c.border_focus),
                );
            }
            card.child(
                col()
                    .key(format!("{key}-step-body-{}", step.id))
                    .child(body(&step.id)),
            )
        };

        let mut footer = row()
            .gap(8.)
            .center_y()
            .child(
                Button::new(if finished { "Review" } else { "Back" })
                    .variant(ButtonVariant::Outline)
                    .disabled(!finished && w.stepper.is_first())
                    .on_press(move |s: &mut S| {
                        (b.edit)(s).stepper.back();
                    })
                    .build(k)
                    .key(format!("{key}-back")),
            )
            .child(
                Button::new("Reset")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut S| (b.edit)(s).stepper.reset())
                    .build(k)
                    .key(format!("{key}-reset")),
            )
            .child(spacer());

        if !finished && step.optional {
            footer = footer.child(
                Button::new("Skip")
                    .variant(ButtonVariant::Outline)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        let before = (b.get)(s).stepper.current();
                        Self::skip(s, b, validate);
                        Self::focus_error_if_moved(s, tx, b, before);
                    })
                    .build(k)
                    .key(format!("{key}-skip")),
            );
        }

        if !finished {
            let next_title = if w.stepper.is_last() {
                finish_label
            } else {
                "Next"
            };
            footer = footer.child(
                Button::new(next_title)
                    .variant(ButtonVariant::Contrast)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        let before = (b.get)(s).stepper.current();
                        Self::advance(s, b, validate);
                        Self::focus_error_if_moved(s, tx, b, before);
                    })
                    .build(k)
                    .key(format!("{key}-next")),
            );
        }

        let card = col()
            .w_full()
            .max_w(760.)
            .gap(12.)
            .min_h(0.)
            .child(content)
            .child(footer);
        col()
            .key(format!("{key}-wizard"))
            .role("group")
            .label("Step wizard")
            .gap(12.)
            .grow(1.)
            .min_h(0.)
            .child(w.rail(k, b, compact))
            .child(
                col()
                    .key(format!("{key}-stage"))
                    .gap(12.)
                    .grow(1.)
                    .min_h(0.)
                    .items_center()
                    .scroll(Default::default())
                    .child(card),
            )
    }
}
