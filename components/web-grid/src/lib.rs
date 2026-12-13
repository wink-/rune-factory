#![forbid(unsafe_code)]
#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(any(target_arch = "wasm32", test))]
mod dispatch;
#[cfg(target_arch = "wasm32")]
mod live;
