//! Remote data windows retain the grid layout, but the host owns filtering and ordering.
use super::{Bind, Cell, Data, Grid, Key, Kit, Tx};
use crate::Column;
use rune::row;
use serde::Serialize;

#[derive(Default)]
pub(super) struct Window {
    anchor: Option<(usize, String)>,
    pub(super) locked: bool,
    pub(super) active: Option<(usize, String)>,
    pub(super) changed: Option<String>,
}

#[derive(Serialize)]
pub struct GridRange {
    pub top: usize,
    pub bottom: usize,
    pub left: usize,
    pub right: usize,
    pub columns: Vec<String>,
    pub text: String,
}

impl<R: Clone + 'static> Grid<R> {
    pub fn windowed(mut self) -> Self {
        self.window = Some(Window::default());
        self
    }

    pub fn set_window_busy(&mut self, busy: bool) {
        if let Some(w) = self.window.as_mut() {
            w.locked = busy;
        }
    }
    pub fn query(&self) -> &str {
        &self.search.text
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn changed_row(&self) -> Option<&R> {
        self.data.get(self.window.as_ref()?.changed.as_deref()?)
    }

    /// Keep search, width, visibility, sort indicators and column order across pages.
    pub fn replace_window(
        &mut self,
        data: Data<R>,
        reset_scroll: bool,
        tx: &mut Tx,
    ) -> Result<(), String> {
        if self.window.is_none()
            || self.editing()
            || self
                .data
                .columns()
                .iter()
                .map(|c| c.id.as_str())
                .ne(data.columns().iter().map(|c| c.id.as_str()))
        {
            return Err("Incompatible window or unfinished edit".into());
        }
        let same = data.records().len() == self.data.records().len()
            && (0..data.len()).all(|i| data.id(i) == self.data.id(i));
        self.data = data;
        if !same || reset_scroll {
            self.deselect();
        }
        if reset_scroll {
            self.top(tx);
        }
        self.window.as_mut().unwrap().changed = None;
        self.message.clear();
        Ok(())
    }

    pub(super) fn deselect(&mut self) {
        self.table.clear_selection();
        if let Some(w) = self.window.as_mut() {
            w.anchor = None;
            w.active = None;
        }
    }

    pub(super) fn visible_ids(&self) -> Vec<String> {
        self.table
            .visible_columns(&self.columns())
            .iter()
            .map(|c| c.id().to_owned())
            .collect()
    }

    fn bounds(&self, ids: &[String]) -> Option<[usize; 4]> {
        let w = self.window.as_ref()?;
        let (a, ac) = w.anchor.as_ref()?;
        let (b, bc) = w.active.as_ref()?;
        let x = ids.iter().position(|k| k == ac)?;
        let y = ids.iter().position(|k| k == bc)?;
        if *a.max(b) >= self.data.len() {
            return None;
        }
        Some([*a.min(b), x.min(y), *a.max(b), x.max(y)])
    }

    pub fn cell_range(&self) -> Option<GridRange> {
        self.window.as_ref()?.active.as_ref()?;
        let columns = self.visible_ids();
        let [top, left, bottom, right] = self.bounds(&columns)?;
        let text = (top..=bottom)
            .map(|i| {
                columns[left..=right]
                    .iter()
                    .map(|id| {
                        self.data
                            .column(id)
                            .map(|column| {
                                (column.value)(self.data.row(i)).replace(['\n', '\r', '\t'], " ")
                            })
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n");
        Some(GridRange {
            top,
            bottom,
            left,
            right,
            columns,
            text,
        })
    }

    pub(super) fn window_caption(&self) -> String {
        let mut text = format!("{} rows on page", self.data.len());
        if let Some([a, x, b, y]) = self.bounds(&self.visible_ids()) {
            text.push_str(&format!("   ·   {} × {} cells", b - a + 1, y - x + 1));
        }
        text
    }

    fn select_cell(&mut self, i: usize, id: &str, extend: bool, tx: &mut Tx) {
        if i >= self.data.len() || self.editing() {
            return;
        }
        let Some(w) = self.window.as_mut() else {
            return;
        };
        if !extend || w.anchor.is_none() {
            w.anchor = Some((i, id.to_owned()));
        }
        w.active = Some((i, id.to_owned()));
        self.table.select(self.data.id(i));
        tx.focus(format!("{}-cell-{i}-{id}", self.key), true);
    }

    pub(super) fn window_cell<S: 'static>(
        &self,
        b: Bind<S, Self>,
        k: &Kit,
        i: usize,
        c: &Column<R>,
        ids: &[String],
    ) -> Cell {
        let id = c.id.as_str();
        let press = c.id.clone();
        let double = c.id.clone();
        let enter = c.id.clone();
        let val = (c.value)(self.data.row(i));
        let j = ids.iter().position(|x| x == id).unwrap_or(0);
        let selected = self
            .bounds(ids)
            .is_some_and(|[a, x, b, y]| (a..=b).contains(&i) && (x..=y).contains(&j));
        let active = self.window.as_ref().is_some_and(|w| {
            w.active
                .as_ref()
                .is_some_and(|(index, key)| *index == i && key == id)
        });
        let mut el = row()
            .grow(1.)
            .min_h(25.)
            .center_y()
            .px(5.)
            .key(format!("{}-cell-{i}-{id}", self.key))
            .role("button")
            .label(format!("{} for {}, {val}", c.title, self.data.id(i)))
            .focusable(true)
            .hit()
            .on_press(move |s: &mut S, tx: &mut Tx| {
                (b.edit)(s).select_cell(i, &press, tx.mods().shift, tx)
            })
            .on_double_press(move |s: &mut S, tx: &mut Tx| {
                (b.edit)(s).start_cell_edit(i, &double, tx)
            })
            .on_key(move |s: &mut S, e, tx| {
                let g = (b.edit)(s);
                if e.key == Key::Enter {
                    g.start_cell_edit(i, &enter, tx);
                    return true;
                }
                let (r, col) = match e.key {
                    Key::Up => (i.saturating_sub(1), j),
                    Key::Down => (i + 1, j),
                    Key::Left => (i, j.saturating_sub(1)),
                    Key::Right => (i, j + 1),
                    _ => return false,
                };
                if let Some(next) = g.visible_ids().get(col) {
                    g.select_cell(r, next, e.mods.shift, tx);
                }
                true
            });
        if selected {
            el = el.fill(k.c.bg_accent.alpha(0.16));
        }
        if active {
            el = el.border(1., k.c.border_focus);
        }
        if c.numeric {
            el = el.child(rune::spacer());
        }
        let ink = if c.write.is_some() {
            k.c.text_accent
        } else {
            k.c.text_base
        };
        Cell::el(
            el.child(super::highlight_matches(
                crate::label(val, k)
                    .color(ink)
                    .shrink()
                    .font(rune::TextStyle::new(13., 520.).features("'liga' 0, 'clig' 0")),
                &self.highlights,
                k,
            )),
        )
    }
    pub(super) fn start_cell_edit(&mut self, i: usize, id: &str, tx: &mut Tx) {
        if i >= self.data.len() {
            return;
        }
        let key = self.data.id(i).to_owned();
        if self.begin_edit(&key, id) {
            tx.focus(format!("{}-editor", self.key), true);
        }
    }
}
