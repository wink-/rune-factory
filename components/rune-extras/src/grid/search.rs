use super::{Bind, Button, ButtonVariant, Cell, Grid, Kit, TableStyle};
use crate::SearchQuery;
use rune::{Align, Color, El, TextHighlight, Tx, col, icon, row, text};
use rune_kit_core::{Popover, Switch};
use serde::{Deserialize, Serialize};

/// Preferences are per grid. Saved layouts never contain the search text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridSearchOptions {
    pub multi_term: bool,
    pub highlight_matches: bool,
}

impl Default for GridSearchOptions {
    fn default() -> Self {
        Self {
            multi_term: true,
            highlight_matches: true,
        }
    }
}

impl GridSearchOptions {
    pub fn query(self, text: &str) -> SearchQuery {
        if self.multi_term {
            SearchQuery::all_terms(text)
        } else {
            SearchQuery::phrase(text)
        }
    }
}

fn highlights(
    query: &SearchQuery,
    value: &str,
    dark: bool,
) -> impl Iterator<Item = TextHighlight> + use<> {
    let (bg, ink) = if dark {
        (0x85591c, 0xfff4cb)
    } else {
        (0xffdf80, 0x452c04)
    };
    query.ranges(value).into_iter().map(move |range| {
        TextHighlight::new(range, Color::srgb(bg))
            .color(Color::srgb(ink))
            .pad(0.6)
            .radius(2.5)
            .vpad(0.5)
    })
}

/// Decorate text in a custom element, leaving input fields and labels intact.
pub fn highlight_matches(el: El, query: &SearchQuery, k: &Kit) -> El {
    if query.is_empty() {
        return el;
    }
    el.highlight_texts(|s| highlights(query, s, k.dark))
}

/// Style a column's display text without losing the grid's inline highlights.
pub struct GridText {
    color: Color,
    mono: bool,
}
impl GridText {
    pub fn new(color: Color) -> Self {
        Self { color, mono: false }
    }
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    pub fn cell(self, value: String, numeric: bool, query: &SearchQuery, k: &Kit) -> Cell {
        let mut marks = highlights(query, &value, k.dark).peekable();
        if marks.peek().is_none() {
            let cell = Cell::text(value).color(self.color);
            return if self.mono || numeric {
                cell.mono()
            } else {
                cell
            };
        }
        let style = TableStyle::from_kit(k);
        Cell::el(
            text(value.clone())
                .font(if self.mono || numeric {
                    style.mono
                } else {
                    // Keep an ffi ligature from extending an 'off' match through the i.
                    style.font.features("'liga' 0, 'clig' 0")
                })
                .color(self.color)
                .align(if numeric { Align::End } else { Align::Start })
                .truncate()
                .shrink()
                .min_w(0.)
                .help_when_truncated(value)
                .text_highlights(marks),
        )
    }
}

impl<R: Clone + 'static> Grid<R> {
    pub fn with_search_options(mut self, options: GridSearchOptions) -> Self {
        self.set_search_options(options);
        self
    }

    pub fn search_options(&self) -> GridSearchOptions {
        self.search_options
    }

    pub fn set_search_options(&mut self, options: GridSearchOptions) {
        if options != self.search_options {
            self.search_options = options;
            self.update_search();
        }
    }

    pub(super) fn update_search(&mut self) {
        let query = self.search_options.query(&self.search.text);
        if self.window.is_none() {
            self.data.apply_search(query.clone());
        }
        self.highlights = if self.search_options.highlight_matches {
            query
        } else {
            SearchQuery::default()
        };
    }

    pub(super) fn search_button<S: 'static>(&self, b: Bind<S, Self>, k: &Kit) -> El {
        Button::new(if self.search_options.multi_term {
            "All terms"
        } else {
            "Phrase"
        })
        .variant(ButtonVariant::Ghost)
        .trailing(icon(k.glyph.chevron_down, 12.).color(k.c.text_muted))
        .expanded(self.search_menu)
        .help("Search options")
        .on_press(move |s: &mut S| {
            let g = (b.edit)(s);
            g.configuring = false;
            g.search_menu = !g.search_menu;
        })
        .build(k)
        .label("Search options")
        .key(format!("{}-search-options", self.key))
    }

    pub(super) fn panels<S: 'static>(&self, b: Bind<S, Self>, k: &Kit, layer: &mut Vec<El>) {
        if !self.configuring && !self.search_menu {
            return;
        }
        let mut menu_kit = k.clone();
        menu_kit.popover_escape = true;
        let k = &menu_kit;
        let key = &self.key;
        if self.configuring {
            Popover::new(format!("{key}-column-panel"))
                .anchor_key(format!("{key}-columns"))
                .title("Columns")
                .open(true)
                .width(356.)
                .gutter(6.)
                .on_close(move |s: &mut S| (b.edit)(s).configuring = false)
                .child(self.options(b, k))
                .build_overlay(k, layer);
        }
        if !self.search_menu {
            return;
        }
        let options = self.search_options;
        let mut modes = row().gap(6.);
        for (multi, label) in [(true, "All terms"), (false, "Phrase")] {
            modes = modes.child(
                Button::new(label)
                    .pressed(options.multi_term == multi)
                    .variant(if options.multi_term == multi {
                        ButtonVariant::Contrast
                    } else {
                        ButtonVariant::Outline
                    })
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        let g = (b.edit)(s);
                        if g.search_options.multi_term != multi {
                            g.set_search_options(GridSearchOptions {
                                multi_term: multi,
                                ..g.search_options
                            });
                            g.top(tx);
                        }
                    })
                    .build(k)
                    .grow(1.)
                    .key(format!("{key}-mode-{multi}")),
            );
        }
        let hint = if options.multi_term {
            "Find every term in any column."
        } else {
            "Find the words together, in order."
        };
        let content = col()
            .gap(10.)
            .child(modes)
            .child(crate::muted(hint, k))
            .child(
                Switch::new(options.highlight_matches)
                    .label("Highlight matches")
                    .on_toggle(move |s: &mut S| {
                        let g = (b.edit)(s);
                        g.set_search_options(GridSearchOptions {
                            highlight_matches: !g.search_options.highlight_matches,
                            ..g.search_options
                        });
                    })
                    .build(k)
                    .key(format!("{key}-highlight")),
            );
        Popover::new(format!("{key}-search-panel"))
            .anchor_key(format!("{key}-search-options"))
            .title("Search options")
            .open(true)
            .width(264.)
            .gutter(6.)
            .on_close(move |s: &mut S| (b.edit)(s).search_menu = false)
            .child(content)
            .build_overlay(k, layer);
    }
}
