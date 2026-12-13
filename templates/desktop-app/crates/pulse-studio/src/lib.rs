#![forbid(unsafe_code)]

pub mod components;
mod theme;
mod views;

pub use theme::Theme;
pub use views::view;

pub const APP_TITLE: &str = "Pulse";

#[derive(Default)]
pub struct State {
    pub light: bool,
    pub issues_only: bool,
    pub recovered: bool,
}
