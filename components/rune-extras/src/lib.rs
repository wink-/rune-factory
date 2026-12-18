#![forbid(unsafe_code)]
//! Composable Rune components. Each view borrows its model and binds callbacks into app state.
use kit::Kit;
pub use rune;
use rune::{El, TextStyle, row, text};
pub use rune_extras_core::*;
pub use rune_kit_core as kit;
#[cfg(feature = "date_range")]
mod date_range;
pub mod design;
#[cfg(feature = "dock")]
mod dock;
#[cfg(feature = "form")]
mod form;
#[cfg(feature = "grid")]
mod grid;
#[cfg(feature = "kanban")]
mod kanban;
mod palette;
#[cfg(feature = "plan")]
mod plan;
#[cfg(feature = "query")]
mod query;
#[cfg(feature = "sheet")]
mod sheet;
pub mod shortcuts;
#[cfg(feature = "tags")]
mod tags;
#[cfg(feature = "transfer")]
mod transfer;
#[cfg(feature = "tree")]
mod tree;
#[cfg(feature = "wizard")]
mod wizard;
#[cfg(feature = "workflow")]
mod workflow;

#[cfg(feature = "date_range")]
pub use date_range::*;
#[cfg(feature = "dock")]
pub use dock::*;
#[cfg(feature = "form")]
pub use form::*;
#[cfg(feature = "grid")]
pub use grid::*;
#[cfg(feature = "kanban")]
pub use kanban::*;
pub use palette::*;
#[cfg(feature = "plan")]
pub use plan::*;
#[cfg(feature = "query")]
pub use query::*;
#[cfg(feature = "sheet")]
pub use sheet::*;
#[cfg(feature = "tags")]
pub use tags::*;
#[cfg(feature = "transfer")]
pub use transfer::*;
#[cfg(feature = "tree")]
pub use tree::*;
#[cfg(feature = "wizard")]
pub use wizard::*;
#[cfg(feature = "workflow")]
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

/// A status line shared by the workflow components. An error is an assertive alert on Kit's
/// danger surface, whose text the theme keeps at AA contrast. Anything else is a polite
/// status region, so a screen reader hears the result of what it just did.
#[allow(dead_code)]
pub(crate) fn notice(message: &str, error: bool, k: &Kit, key: String) -> El {
    row()
        .key(key)
        .role(if error { "alert" } else { "status" })
        .label(message)
        .px(10.)
        .py(6.)
        .radius(7.)
        .fill(if error {
            k.c.danger.bg
        } else {
            k.c.bg_accent.alpha(0.12)
        })
        .border(
            1.,
            if error {
                k.c.danger.border
            } else {
                k.c.bg_accent.alpha(0.3)
            },
        )
        .child(label(message, k).color(if error {
            k.c.danger.fg
        } else {
            k.c.text_strong
        }))
}
