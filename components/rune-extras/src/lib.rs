#![forbid(unsafe_code)]
//! Composable Rune components. Each view borrows its model and binds callbacks into app state.
use kit::Kit;
pub use rune;
use rune::{El, TextStyle, text};
pub use rune_extras_core::*;
pub use rune_kit_core as kit;
mod date_range;
pub mod design;
mod dock;
mod form;
mod grid;
mod palette;
mod plan;
mod query;
mod sheet;
pub mod shortcuts;
mod tree;
mod workflow;

pub use date_range::*;
pub use dock::*;
pub use form::*;
pub use grid::*;
pub use palette::*;
pub use plan::*;
pub use query::*;
pub use sheet::*;
pub use tree::*;
pub use workflow::*;

/// Pair of noncapturing accessors. Keeps widget instances independent in one application.
pub struct Bind<S, T> {
    pub get: fn(&S) -> &T,
    pub edit: fn(&mut S) -> &mut T,
}
impl<S, T> Copy for Bind<S, T> {}
impl<S, T> Clone for Bind<S, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S, T> Bind<S, T> {
    pub fn new(get: fn(&S) -> &T, edit: fn(&mut S) -> &mut T) -> Self {
        Self { get, edit }
    }
}

fn label(value: impl Into<String>, k: &Kit) -> El {
    text(value.into())
        .font(TextStyle::new(13., 520.))
        .color(k.c.text_base)
        .truncate()
}
fn muted(value: impl Into<String>, k: &Kit) -> El {
    text(value.into())
        .font(TextStyle::new(12., 480.))
        .color(k.c.text_weak)
        .truncate()
}
