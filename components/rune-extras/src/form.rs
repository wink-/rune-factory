//! Typed field schemas shared by a validated form and a compact property inspector.
use crate::{Bind, Field, Value, label, muted};
use rune::{El, TextEdit, col, row, spacer};
use rune_kit_core::{Button, ButtonVariant, Kit, Switch, TextInput};
use std::collections::BTreeMap;

pub type FormValues = BTreeMap<&'static str, Value>;
pub type Commit<S> = fn(&mut S, &FormValues) -> bool;

struct Input {
    spec: Field,
    text: TextEdit,
    flag: bool,
    error: Option<String>,
}
impl Input {
    fn reset(&mut self, v: &Value) {
        self.error = None;
        match v {
            Value::Text(s) => self.text = TextEdit::new(s),
            Value::Number(i) => self.text = TextEdit::new(i.to_string()),
            Value::Flag(v) => self.flag = *v,
        }
    }
}
#[derive(Default)]
pub struct FormBuilder {
    fields: Vec<Field>,
}
impl FormBuilder {
    pub fn field(mut self, field: Field) -> Self {
        self.fields.push(field);
        self
    }
    pub fn build(self, key: &str) -> Result<Form, String> {
        Form::new(key, self.fields)
    }
}
pub struct Form {
    key: String,
    inputs: Vec<Input>,
    saved: BTreeMap<&'static str, Value>,
    search: TextEdit,
    pub submissions: u64,
    dirty: bool,
}
impl Form {
    pub fn new(key: &str, fields: Vec<Field>) -> Result<Self, String> {
        let mut inputs = vec![];
        let mut saved = BTreeMap::new();
        for spec in fields {
            if spec.id.is_empty() || saved.insert(spec.id, spec.initial.clone()).is_some() {
                return Err("Duplicate or missing field ID".into());
            }
            let initial = spec.initial.clone();
            if !matches!(
                (&spec.kind, &initial),
                (crate::Kind::Text { .. }, Value::Text(_))
                    | (crate::Kind::Flag, Value::Flag(_))
                    | (crate::Kind::Number { .. }, Value::Number(_))
            ) {
                return Err("Field type mismatch".into());
            }
            let mut input = Input {
                spec,
                text: TextEdit::default(),
                flag: false,
                error: None,
            };
            input.reset(&initial);
            inputs.push(input);
        }
        Ok(Self {
            key: key.into(),
            inputs,
            saved,
            search: TextEdit::default(),
            submissions: 0,
            dirty: false,
        })
    }
    pub fn values(&self) -> &BTreeMap<&'static str, Value> {
        &self.saved
    }
    pub fn submit(&mut self) -> bool {
        let Some(next) = self.validate() else {
            return false;
        };
        self.accept(next);
        true
    }
    fn validate(&mut self) -> Option<FormValues> {
        let mut next = BTreeMap::new();
        for input in &mut self.inputs {
            input.error = None;
            match input.spec.parse(&input.text.text, input.flag) {
                Ok(value) => {
                    next.insert(input.spec.id, value);
                }
                Err(msg) => input.error = Some(msg),
            }
        }
        if next.len() != self.inputs.len() {
            self.search = TextEdit::default();
            return None;
        }
        Some(next)
    }
    fn accept(&mut self, next: FormValues) {
        self.saved = next;
        self.submissions += 1;
        self.dirty = false;
    }
    pub fn revert(&mut self) {
        for input in &mut self.inputs {
            input.reset(&self.saved[input.spec.id]);
        }
        self.dirty = false;
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, submit: &str) -> El {
        Self::render(s, k, b, submit, false, None)
    }
    /// Validate fields before calling the host. Return false from commit to keep the
    /// draft and the previous revert point. Keep the form bound through the callback.
    pub fn view_checked<S: 'static>(
        s: &S,
        k: &Kit,
        b: Bind<S, Self>,
        submit: &str,
        commit: Commit<S>,
    ) -> El {
        Self::render(s, k, b, submit, false, Some(commit))
    }
    pub fn inspector<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>) -> El {
        Self::render(s, k, b, "Apply", true, None)
    }
    fn apply<S: 'static>(
        s: &mut S,
        tx: &mut rune::Tx,
        b: Bind<S, Self>,
        commit: Option<Commit<S>>,
    ) {
        let f = (b.edit)(s);
        if let Some(values) = f.validate() {
            if commit.is_none_or(|apply| apply(s, &values)) {
                (b.edit)(s).accept(values);
            }
        } else if let Some(item) = f.inputs.iter().find(|i| i.error.is_some()) {
            tx.focus(format!("{}-{}", f.key, item.spec.id), true);
        }
    }
    pub fn actions<S: 'static>(
        a: &mut crate::shortcuts::Actions<S>,
        b: Bind<S, Self>,
        commit: Option<Commit<S>>,
    ) {
        a.on("form.submit", move |s, tx| Self::apply(s, tx, b, commit));
        a.on("form.revert", move |s, _| (b.edit)(s).revert());
    }
    pub fn inspector_actions<S: 'static>(a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("inspector.apply", move |s, tx| Self::apply(s, tx, b, None));
        a.on("inspector.revert", move |s, _| (b.edit)(s).revert());
        a.on("inspector.search", move |s, tx| {
            tx.focus(format!("{}-search", (b.get)(s).key), true)
        });
    }
    fn render<S: 'static>(
        s: &S,
        k: &Kit,
        b: Bind<S, Self>,
        submit: &str,
        inspector: bool,
        commit: Option<Commit<S>>,
    ) -> El {
        let f = (b.get)(s);
        let key = &f.key;
        let mut body = col().gap(14.).grow(1.).min_h(0.);
        if inspector {
            body = body.child(
                TextInput::new(&f.search)
                    .width(None)
                    .large()
                    .label("Find property")
                    .placeholder("Find a property")
                    .leading_icon(k.glyph.search)
                    .on_edit(move |s: &mut S| &mut (b.edit)(s).search)
                    .build(k)
                    .key(format!("{key}-search"))
                    .key_context("Typing"),
            );
        }
        let q = f.search.text.trim().to_lowercase();
        let mut count = 0;
        let mut list = col()
            .gap(if inspector { 6. } else { 18. })
            .grow(1.)
            .min_h(0.)
            .scroll(Default::default())
            .padding(3.);
        for (i, item) in f.inputs.iter().enumerate() {
            let field = &item.spec;
            if inspector && !field.label.to_lowercase().contains(&q) {
                continue;
            }
            count += 1;
            let mut block = col().gap(5.);
            let name = field.label;
            let control = if matches!(field.initial, Value::Flag(_)) {
                Switch::new(item.flag)
                    .label(name)
                    .on_toggle(move |s: &mut S| {
                        let f = (b.edit)(s);
                        f.dirty = true;
                        f.inputs[i].flag = !f.inputs[i].flag;
                    })
                    .build(k)
            } else {
                TextInput::new(&item.text)
                    .label(name)
                    .width(None)
                    .large()
                    .invalid(item.error.is_some())
                    .on_edit(move |s: &mut S| &mut (b.edit)(s).inputs[i].text)
                    .on_change(move |s: &mut S, _| {
                        let f = (b.edit)(s);
                        f.inputs[i].error = None;
                        f.dirty = true;
                    })
                    .build(k)
                    .key_context("Typing")
                    .grow(1.)
                    .shrink()
                    .min_w(0.)
            }
            .key(format!("{key}-{}", field.id));
            let mut line = if inspector {
                row()
                    .center_y()
                    .gap(8.)
                    .padding(9.)
                    .radius(6.)
                    .fill(k.c.bg_deep)
            } else {
                col().gap(6.)
            };
            if !matches!(field.initial, Value::Flag(_)) {
                line = line.child(label(name, k).w(if inspector { 147. } else { 215. }));
            } else if inspector {
                line = line.child(spacer());
            }
            line = line.child(control);
            if inspector {
                line = line.child(
                    Button::new("Reset")
                        .help(format!("Reset {name}"))
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut S| {
                            let f = (b.edit)(s);
                            let input = &mut f.inputs[i];
                            input.reset(&input.spec.initial.clone());
                            f.dirty = true;
                        })
                        .build(k)
                        .key(format!("{key}-reset-{}", field.id)),
                );
            }
            block = block.child(line);
            if let Some(msg) = &item.error {
                block = block.child(
                    label(msg, k)
                        .color(k.c.danger.fg)
                        .key(format!("{key}-error-{}", field.id)),
                );
            }
            list = list.child(block);
        }
        if count == 0 {
            list = list.child(muted("No matching properties", k));
        }
        let status = if f.inputs.iter().any(|i| i.error.is_some()) {
            "Check the highlighted fields"
        } else if f.dirty {
            "Unsaved changes"
        } else if f.submissions > 0 {
            "Saved"
        } else {
            ""
        };
        body.child(list).child(
            row()
                .center_y()
                .gap(8.)
                .child(muted(status, k).grow(1.).shrink())
                .child(
                    Button::new("Revert")
                        .on_press(move |s: &mut S| (b.edit)(s).revert())
                        .build(k)
                        .key(format!("{key}-revert")),
                )
                .child(
                    Button::new(submit)
                        .variant(ButtonVariant::Contrast)
                        .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                            Self::apply(s, tx, b, commit);
                        })
                        .build(k)
                        .key(format!("{key}-submit")),
                ),
        )
    }
}
