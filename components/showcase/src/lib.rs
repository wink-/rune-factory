#![forbid(unsafe_code)]

pub mod trade_log;

#[cfg(target_arch = "wasm32")]
mod trade_web;
