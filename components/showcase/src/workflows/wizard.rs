//! Step wizard: validation that holds through revisits, skips and the final step.

use super::*;

#[test]
fn wizard_validates_skips_optional_jumps_and_finishes() {
    let mut ui = runtime(14);
    fill(&mut ui, "release-version", "0.4.0");
    tap(&mut ui, "release-next");
    assert!(ui.find("release-error").is_some());
    assert_eq!(ui.state.wizard.stepper.current(), 0);
    fill(&mut ui, "release-version", "v0.5.0");
    tap(&mut ui, "release-next");
    assert_eq!(ui.state.wizard.stepper.current(), 1);
    tap(&mut ui, "release-tests");
    tap(&mut ui, "release-next");
    assert!(ui.find("release-error").is_some());
    assert_eq!(ui.state.wizard.stepper.current(), 1);
    tap(&mut ui, "release-tests");
    tap(&mut ui, "release-next");
    assert_eq!(ui.state.wizard.stepper.current(), 2);
    tap(&mut ui, "release-skip");
    assert_eq!(ui.state.wizard.stepper.current(), 3);
    assert_eq!(
        ui.state.wizard.stepper.status(2),
        rune_extras::StepStatus::Skipped
    );
    tap(&mut ui, "release-step-version");
    assert_eq!(ui.state.wizard.stepper.current(), 0);
    tap(&mut ui, "release-step-review");
    assert_eq!(ui.state.wizard.stepper.current(), 3);
    tap(&mut ui, "release-next");
    assert!(ui.state.wizard.stepper.is_finished());
    assert!(ui.find("release-done").is_some());
    assert_eq!(ui.state.wizard.completions, 1);
    tap(&mut ui, "release-reset");
    assert!(!ui.state.wizard.stepper.is_finished());
    assert_eq!(ui.state.wizard.stepper.current(), 0);
}

#[test]
fn wizard_failed_revisit_blocks_forward_jumps_and_finish() {
    let mut ui = runtime(14);
    for _ in 0..3 {
        tap(&mut ui, "release-next");
    }
    assert_eq!(ui.state.wizard.stepper.current(), 3);
    // Revisit the completed first step and fail its validation.
    tap(&mut ui, "release-step-version");
    fill(&mut ui, "release-version", "0.9.0");
    tap(&mut ui, "release-next");
    assert!(ui.find("release-error").is_some());
    // Nothing ahead is reachable until the failed step passes again.
    tap(&mut ui, "release-step-review");
    assert_eq!(ui.state.wizard.stepper.current(), 0);
    tap(&mut ui, "release-next");
    assert!(!ui.state.wizard.stepper.is_finished());
    assert_eq!(ui.state.wizard.completions, 0);
    // Repair it and the way forward opens.
    fill(&mut ui, "release-version", "v1.0.0");
    tap(&mut ui, "release-next");
    assert_eq!(ui.state.wizard.stepper.current(), 1);
    tap(&mut ui, "release-step-review");
    tap(&mut ui, "release-next");
    assert!(ui.state.wizard.stepper.is_finished());
    assert_eq!(ui.state.wizard.completions, 1);
}

#[test]
fn wizard_rechecks_an_edited_completed_step_before_finishing() {
    let mut ui = runtime(14);
    for _ in 0..2 {
        tap(&mut ui, "release-next");
    }
    tap(&mut ui, "release-skip");
    assert_eq!(ui.state.wizard.stepper.current(), 3);
    // Break the completed version step without pressing Next on it.
    tap(&mut ui, "release-step-version");
    fill(&mut ui, "release-version", "broken");
    tap(&mut ui, "release-step-review");
    assert_eq!(ui.state.wizard.stepper.current(), 3);
    // Shipping re-checks every earlier completed step and returns to the broken one.
    tap(&mut ui, "release-next");
    assert!(!ui.state.wizard.stepper.is_finished());
    assert_eq!(ui.state.wizard.stepper.current(), 0);
    assert_eq!(
        ui.state.wizard.stepper.status(0),
        rune_extras::StepStatus::Error
    );
    assert!(ui.find("release-done").is_none());
    // The wizard changed step under the button that was pressed, so focus follows the error.
    assert!(
        within(&mut ui, "release-error"),
        "focus on {}",
        focused(&mut ui)
    );
    assert_eq!(role(&ui, "release-error").as_deref(), Some("alert"));
    fill(&mut ui, "release-version", "v1.2.0");
    tap(&mut ui, "release-next");
    tap(&mut ui, "release-step-review");
    tap(&mut ui, "release-next");
    assert!(ui.state.wizard.stepper.is_finished());
}

#[test]
fn wizard_skipping_the_last_optional_step_still_checks_earlier_steps() {
    let wizard = Wizard::new(
        "release",
        vec![
            StepSpec::new("version", "Target version"),
            StepSpec::new("notes", "Release notes").optional(true),
        ],
    )
    .unwrap();
    let mut ui = sized(
        State {
            page: 14,
            wizard,
            ..State::default()
        },
        1040.,
        1.,
    );
    tap(&mut ui, "release-next");
    assert_eq!(ui.state.wizard.stepper.current(), 1);
    // Leave the completed version step broken, without pressing Next on it.
    tap(&mut ui, "release-step-version");
    fill(&mut ui, "release-version", "broken");
    tap(&mut ui, "release-step-notes");
    tap(&mut ui, "release-skip");
    assert!(!ui.state.wizard.stepper.is_finished());
    assert_eq!(ui.state.wizard.stepper.current(), 0);
    assert!(
        within(&mut ui, "release-error"),
        "focus on {}",
        focused(&mut ui)
    );
    // Repaired, the optional step can be skipped to the end.
    fill(&mut ui, "release-version", "v2.0.0");
    tap(&mut ui, "release-next");
    tap(&mut ui, "release-skip");
    assert!(ui.state.wizard.stepper.is_finished());
    assert_eq!(ui.state.wizard.completions, 1);
}

#[test]
fn keyboard_wizard_rail_and_shortcuts_work_from_the_field_and_the_rail() {
    let mut ui = runtime(14);
    // A pending step is neither a focus stop nor announced as an actionable button.
    assert_ne!(role(&ui, "release-step-review").as_deref(), Some("button"));
    ui.try_focus_by_role("button", "Step 2 Safety checks")
        .expect_err("a pending step must not be a focus stop");
    // Next is an in-field command: it runs while the version field has focus.
    fill(&mut ui, "release-version", "v9.9.9");
    press(&mut ui, "mod+enter");
    assert_eq!(ui.state.wizard.stepper.current(), 1);
    ui.try_focus_by_role("button", "Step 3 Release notes")
        .expect_err("a pending step must not be a focus stop");
    press(&mut ui, "mod+left");
    assert_eq!(ui.state.wizard.stepper.current(), 0);
    // Enter on a rail pill jumps, like a click.
    focus_role(&mut ui, "button", "Step 2 Safety checks");
    key(&mut ui, Key::Enter);
    assert_eq!(ui.state.wizard.stepper.current(), 1);
    press(&mut ui, "mod+shift+r");
    assert_eq!(ui.state.wizard.stepper.current(), 0);
    assert_eq!(
        ui.state.wizard.stepper.status(1),
        rune_extras::StepStatus::Pending
    );
}
