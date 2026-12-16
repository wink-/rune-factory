#![forbid(unsafe_code)]
//! Offline data models shared by UI and command-line applications.
mod data;
mod date_range;
mod fields;
mod kanban;
mod query;
mod search;
mod sheet;
mod tags;
mod transfer;
mod wizard;

pub use data::*;
pub use date_range::*;
pub use fields::*;
pub use kanban::*;
pub use query::*;
pub use search::*;
pub use sheet::*;
pub use tags::*;
pub use transfer::*;
pub use wizard::*;

/// Move the item at `pos` to sit just past the item at `target` (after it when moving
/// down, before it when moving up). Items between them shift by one.
pub(crate) fn move_past<T>(items: &mut Vec<T>, pos: usize, target: usize) {
    let item = items.remove(pos);
    items.insert(target, item);
}
