use crate::{Bind, fuzzy_rank, muted};
use rune::{El, Key, TextEdit, col, row, spacer};
use rune_kit_core::{Button, ButtonVariant, Kit, TextInput};

use std::rc::Rc;

pub struct Command {
    pub id: &'static str,
    pub title: &'static str,
    pub shortcut: &'static str,
}
pub struct CommandPalette {
    key: String,
    commands: Rc<[Command]>,
    query: TextEdit,
    cursor: usize,
}
impl CommandPalette {
    pub fn actions<S: 'static>(a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("palette.focus", move |s, tx| {
            tx.focus(format!("{}-search", (b.get)(s).key), true)
        });
    }
    pub fn new(key: &str, commands: Vec<Command>) -> Self {
        Self {
            key: key.into(),
            commands: commands.into(),
            query: TextEdit::default(),
            cursor: 0,
        }
    }
    pub fn reset(&mut self) {
        self.query = TextEdit::default();
        self.cursor = 0;
    }
    fn matches<'a>(&self, commands: &'a [Command]) -> Vec<&'a Command> {
        let mut hits = commands
            .iter()
            .filter_map(|c| fuzzy_rank(c.title, &self.query.text).map(|n| (n, c)))
            .collect::<Vec<_>>();
        hits.sort_by_key(|(rank, _)| *rank);
        hits.into_iter().map(|(_, cmd)| cmd).collect()
    }
    /// The host decides whether the palette is inline, in a dialog or activated by a shortcut.
    pub fn view<S: 'static>(
        s: &S,
        k: &Kit,
        b: Bind<S, Self>,
        run: fn(&mut S, &str, &mut rune::Tx),
        dismiss: fn(&mut S, &mut rune::Tx),
    ) -> El {
        (b.get)(s).labeled(k, b.edit, run, dismiss, |cmd| cmd.shortcut.to_string())
    }
    /// Render labels from the currently installed profile, including unassigned commands.
    pub fn labeled<S: 'static>(
        &self,
        k: &Kit,
        edit: impl Fn(&mut S) -> &mut Self + Copy + 'static,
        run: impl Fn(&mut S, &str, &mut rune::Tx) + Clone + 'static,
        dismiss: impl Fn(&mut S, &mut rune::Tx) + 'static,
        hint: impl Fn(&Command) -> String,
    ) -> El {
        self.render(k, self.commands.clone(), edit, run, dismiss, hint)
    }
    pub(crate) fn render<S: 'static>(
        &self,
        k: &Kit,
        commands: Rc<[Command]>,
        edit: impl Fn(&mut S) -> &mut Self + Copy + 'static,
        run: impl Fn(&mut S, &str, &mut rune::Tx) + Clone + 'static,
        dismiss: impl Fn(&mut S, &mut rune::Tx) + 'static,
        hint: impl Fn(&Command) -> String,
    ) -> El {
        let activate = run.clone();
        let p = self;
        let key = &p.key;
        let choices = commands.clone();
        let visible = commands.clone();
        let hits = p.matches(&visible);
        let input = TextInput::new(&p.query)
            .large()
            .width(None)
            .label("Find a command")
            .placeholder("Type a command")
            .leading_icon(k.glyph.search)
            .on_edit(move |s: &mut S| &mut edit(s).query)
            .on_change(move |s: &mut S, tx| {
                let p = edit(s);
                p.cursor = 0;
                tx.scroll_to_y(format!("{}-results", p.key), 0.);
            })
            .on_key(move |s: &mut S, e, tx| {
                let p = edit(s);
                let n = p.matches(&commands).len();
                match e.key {
                    Key::Escape => {
                        dismiss(s, tx);
                        return true;
                    }
                    Key::Down if n > 0 => p.cursor = (p.cursor + 1) % n,
                    Key::Up if n > 0 => p.cursor = (p.cursor + n - 1) % n,
                    _ => return false,
                }
                if let Some(cmd) = p.matches(&commands).get(p.cursor) {
                    tx.scroll_into_view(format!("{}-{}", p.key, cmd.id));
                }
                true
            })
            .on_submit(move |s: &mut S, tx| {
                let p = edit(s);
                let hits = p.matches(&choices);
                if let Some(cmd) = hits.get(p.cursor.min(hits.len().saturating_sub(1))) {
                    activate(s, cmd.id, tx);
                }
            })
            .build(k)
            .key(format!("{key}-search"))
            .key_context("Typing");
        let mut list = col()
            .key(format!("{key}-results"))
            .gap(5.)
            .min_h(0.)
            .grow(1.)
            .scroll(Default::default());
        if hits.is_empty() {
            list = list.child(muted("No commands found", k).key(format!("{key}-empty")));
        }
        for (i, c) in hits.iter().enumerate() {
            let id = c.id;
            let run = run.clone();
            let active = i == p.cursor.min(hits.len() - 1);
            let item = Button::new(c.title)
                .variant(if active {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Ghost
                })
                .pressed(active)
                .on_press(move |s: &mut S, tx: &mut rune::Tx| run(s, id, tx))
                .build(k)
                .key(format!("{key}-{id}"));
            list = list.child(
                row()
                    .key(format!("{key}-row-{id}"))
                    .gap(8.)
                    .center_y()
                    .padding(7.)
                    .radius(7.)
                    .fill(if active {
                        k.c.bg_accent.alpha(0.11)
                    } else {
                        k.c.bg_deep
                    })
                    .child(item)
                    .child(spacer())
                    .child(muted(hint(c), k).key(format!("{key}-hint-{id}"))),
            );
        }
        col()
            .gap(12.)
            .grow(1.)
            .min_h(0.)
            .child(input)
            .child(list)
            .child(muted("↑ ↓  Navigate      Enter  Run      Esc  Dismiss", k))
    }
}
