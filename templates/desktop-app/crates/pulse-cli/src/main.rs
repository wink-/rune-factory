#![forbid(unsafe_code)]

use std::process::ExitCode;

use pulse_core::{issue_count, services};

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--version" | "-V") => {
            println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
        }
        Some("replay") => {
            let before = issue_count(&services(false));
            let after = issue_count(&services(true));
            println!("issues {before} -> {after}");
            if (before, after) != (2, 0) {
                return ExitCode::FAILURE;
            }
        }
        _ => {
            eprintln!("Usage: {} --version | replay", env!("CARGO_PKG_NAME"));
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
