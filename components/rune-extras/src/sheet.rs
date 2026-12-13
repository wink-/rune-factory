use crate::{Bind, Sheet, label, muted};
use rune::{El, Key, KeyEvent, TextEdit, Tx, col, row};
use rune_kit_core::{Button, ButtonVariant, Kit, TextInput};

pub struct Spreadsheet {
    key: String,
    pub sheet: Sheet,
    edit: TextEdit,
    pub error: Option<String>,
}
fn column(mut i: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            return name;
        }
        i = i / 26 - 1;
    }
}
impl Spreadsheet {
    pub fn new(key: &str, sheet: Sheet) -> Self {
        let mut m = Self {
            key: key.into(),
            sheet,
            edit: TextEdit::default(),
            error: None,
        };
        m.sync();
        m
    }
    fn sync(&mut self) {
        let [r, c] = self.sheet.active();
        self.edit = TextEdit::new(&self.sheet.rows()[r][c]);
        self.error = None;
    }
    fn select(&mut self, r: usize, c: usize, extend: bool, tx: &mut Tx) {
        self.sheet.select(r, c, extend);
        self.sync();
        let [r, c] = self.sheet.active();
        let key = format!("{}-{r}-{c}", self.key);
        tx.focus(&key, true);
        tx.scroll_into_view(key);
    }
    pub fn paste(&mut self, text: &str) {
        match self.sheet.paste(text) {
            Ok(()) => self.sync(),
            Err(e) => self.error = Some(e),
        }
    }
    fn paste_clipboard<S: 'static>(b: Bind<S, Self>, tx: &mut Tx) {
        tx.read_clipboard(move |s: &mut S, c, _| {
            if !c.text().is_empty() {
                (b.edit)(s).paste(c.text());
            }
        });
    }
    fn undo(&mut self) {
        self.sheet.undo();
        self.sync();
    }
    fn copy(&self, tx: &mut Tx) {
        tx.copy(self.sheet.copy());
    }
    pub fn actions<S: 'static>(a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("sheet.undo", move |s, _| (b.edit)(s).undo());
        a.on("sheet.copy", move |s, tx| (b.get)(s).copy(tx));
        a.on("sheet.paste", move |_, tx| Self::paste_clipboard(b, tx));
        a.on("sheet.edit", move |s, tx| {
            tx.focus(format!("{}-edit", (b.get)(s).key), true)
        });
    }
    fn handle<S: 'static>(s: &mut S, b: Bind<S, Self>, e: &KeyEvent, tx: &mut Tx) -> bool {
        let m = (b.edit)(s);
        let [r, c] = m.sheet.active();
        if !tx.has_key_context("Managed") && e.is_command('c') {
            m.copy(tx);
            return true;
        }
        if !tx.has_key_context("Managed") && e.is_command('v') {
            Self::paste_clipboard(b, tx);
            return true;
        }
        if !tx.has_key_context("Managed") && e.is_command('z') {
            m.undo();
            return true;
        }
        let (y, x) = match e.key {
            Key::Up => (r.saturating_sub(1), c),
            Key::Down => (r + 1, c),
            Key::Left => (r, c.saturating_sub(1)),
            Key::Right => (r, c + 1),
            Key::Enter => {
                tx.focus(format!("{}-edit", m.key), true);
                return true;
            }
            _ => return false,
        };
        m.select(y, x, e.mods.shift, tx);
        true
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>) -> El {
        let m = (b.get)(s);
        let key = &m.key;
        let [r, c] = m.sheet.active();
        let [top, left, bottom, right] = m.sheet.bounds();
        let input = TextInput::new(&m.edit)
            .label("Cell value")
            .width(None)
            .large()
            .on_edit(move |s: &mut S| &mut (b.edit)(s).edit)
            .on_key(move |s: &mut S, e, tx| {
                if e.key == Key::Escape {
                    let m = (b.edit)(s);
                    m.sync();
                    let [r, c] = m.sheet.active();
                    tx.focus(format!("{}-{r}-{c}", m.key), true);
                    true
                } else {
                    false
                }
            })
            .on_input_paste(move |s: &mut S, content, _| {
                if content.text().contains(['\n', '\t']) {
                    (b.edit)(s).paste(content.text());
                    true
                } else {
                    false
                }
            })
            .on_submit(move |s: &mut S, tx| {
                let m = (b.edit)(s);
                let [r, c] = m.sheet.active();
                m.sheet.select(r, c, false);
                let value = m.edit.text.clone();
                m.paste(&value);
                tx.focus(format!("{}-{r}-{c}", m.key), true);
            })
            .build(k)
            .key(format!("{key}-edit"))
            .key_context("Typing")
            .shrink()
            .min_w(0.);
        let actions = row()
            .gap(7.)
            .center_y()
            .child(
                Button::new("Copy")
                    .on_press(move |s: &mut S, tx: &mut Tx| (b.get)(s).copy(tx))
                    .build(k)
                    .key(format!("{key}-copy")),
            )
            .child(
                Button::new("Paste")
                    .on_press(move |_: &mut S, tx: &mut Tx| Self::paste_clipboard(b, tx))
                    .build(k)
                    .key(format!("{key}-paste")),
            )
            .child(
                Button::new("Undo")
                    .on_press(move |s: &mut S| {
                        (b.edit)(s).undo();
                    })
                    .build(k)
                    .key(format!("{key}-undo")),
            )
            .child(muted(
                match (right - left + 1) * (bottom - top + 1) {
                    1 => "1 cell".into(),
                    count => format!("{count} cells"),
                },
                k,
            ));
        let mut headers = row().gap(2.).h(28.).center_y().child(muted("", k).w(36.));
        for j in 0..m.sheet.rows()[0].len() {
            headers = headers.child(muted(column(j), k).w(110.));
        }
        let mut cells = col().gap(2.).child(headers);
        for (i, values) in m.sheet.rows().iter().enumerate() {
            let mut line = row()
                .gap(2.)
                .center_y()
                .child(muted((i + 1).to_string(), k).w(36.));
            for (j, value) in values.iter().enumerate() {
                let selected = (top..=bottom).contains(&i) && (left..=right).contains(&j);
                let active = (i, j) == (r, c);
                let color = if selected {
                    k.c.bg_accent.alpha(if active { 0.24 } else { 0.12 })
                } else {
                    k.c.bg_deep
                };
                let name = format!("{}{} {}", column(j), i + 1, value);
                let cell = row()
                    .size(110., 34.)
                    .px(8.)
                    .center_y()
                    .fill(color)
                    .key(format!("{key}-{i}-{j}"))
                    .role("button")
                    .label(name)
                    .focusable(true)
                    .hit()
                    .border(
                        1.,
                        if active {
                            k.c.bg_accent
                        } else {
                            k.c.border_weak
                        },
                    )
                    .focus_ring(2., -2., k.c.border_focus)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        (b.edit)(s).select(i, j, tx.mods().shift, tx)
                    })
                    .on_double_press(move |s: &mut S, tx: &mut Tx| {
                        let m = (b.edit)(s);
                        m.sheet.select(i, j, false);
                        m.sync();
                        tx.focus(format!("{}-edit", m.key), true);
                    })
                    .on_key(move |s: &mut S, e, tx| Self::handle(s, b, e, tx))
                    .child(label(value, k).shrink());
                line = line.child(cell);
            }
            cells = cells.child(line);
        }
        let mut panel = col()
            .gap(12.)
            .grow(1.)
            .min_h(0.)
            .child(actions)
            .child(
                row()
                    .gap(9.)
                    .center_y()
                    .child(label(format!("{}{}", column(c), r + 1), k).w(32.))
                    .child(input)
                    .child(
                        Button::new("Apply")
                            .variant(ButtonVariant::Contrast)
                            .on_press(move |s: &mut S| {
                                let m = (b.edit)(s);
                                let [r, c] = m.sheet.active();
                                m.sheet.select(r, c, false);
                                let value = m.edit.text.clone();
                                m.paste(&value);
                            })
                            .build(k)
                            .key(format!("{key}-apply")),
                    ),
            )
            .child(
                col()
                    .scroll(Default::default())
                    .scroll_xy()
                    .grow(1.)
                    .min_h(0.)
                    .child(cells),
            );
        if let Some(err) = &m.error {
            panel = panel.child(label(err, k).color(k.c.danger.fg));
        }
        panel
    }
}
