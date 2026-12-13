#![forbid(unsafe_code)]

use rune::AppSpec;

use pulse_studio::{APP_TITLE, State, view};

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return;
    }
    rune::run(AppSpec::<State> {
        scenes: &[
            ("overview", |_| {}),
            ("issues", |s| s.issues_only = true),
            ("light", |s| s.light = true),
            ("recovered", |s| s.recovered = true),
            ("clear", |s| {
                s.recovered = true;
                s.issues_only = true;
            }),
        ],
        ..AppSpec::new(APP_TITLE, (840.0, 616.0), State::default, view)
    });
}
