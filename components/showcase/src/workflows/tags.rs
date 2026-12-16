//! Tag picker: what Enter adds, the tag limit, keyboard-only input.

use super::*;

#[test]
fn tag_picker_fuzzy_keyboard_custom_limit_and_backspace() {
    let mut ui = runtime(13);
    assert_eq!(ui.state.tags.tokens.selected().len(), 3);
    fill(&mut ui, "labels-input", "sec");
    key(&mut ui, Key::Down);
    key(&mut ui, Key::Enter);
    assert!(ui.state.tags.tokens.contains("security"));
    // Create a custom tag via the explicit Create button.
    fill(&mut ui, "labels-input", "Observability");
    assert!(ui.find("labels-create").is_some());
    tap(&mut ui, "labels-create");
    assert!(ui.state.tags.tokens.contains("Observability"));
    assert_eq!(ui.state.tags.tokens.selected().len(), 5);
    // A tag that is already selected is refused without mutating the selection.
    fill(&mut ui, "labels-input", "Performance");
    tap(&mut ui, "labels-add");
    assert!(ui.find("labels-message").is_some());
    assert_eq!(ui.state.tags.tokens.selected().len(), 5);
    // Escape clears input, Backspace on empty input pops the last tag.
    key(&mut ui, Key::Escape);
    key(&mut ui, Key::Backspace);
    assert_eq!(ui.state.tags.tokens.selected().len(), 4);
    assert!(!ui.state.tags.tokens.contains("Observability"));
    tap(&mut ui, "labels-undo");
    assert!(ui.state.tags.tokens.contains("Observability"));
    tap(&mut ui, "labels-clear");
    assert!(ui.find("labels-none").is_some());
    tap(&mut ui, "labels-undo");
    assert_eq!(ui.state.tags.tokens.selected().len(), 5);
}

#[test]
fn tag_picker_enter_adds_the_highlighted_suggestion_or_the_typed_tag() {
    let mut ui = runtime(13);
    let selected = |ui: &Ui| ui.state.tags.tokens.selected().len();
    press(&mut ui, "mod+f");
    // Enter on an empty input adds nothing. It used to add the first suggestion.
    key(&mut ui, Key::Enter);
    assert_eq!(selected(&ui), 3);
    assert!(says(&ui, "labels-message").contains("Type a tag"));
    // Enter commits what was typed, even when a suggestion only fuzzy-matches it.
    type_text(&mut ui, "sec");
    key(&mut ui, Key::Enter);
    assert!(
        within(&mut ui, "labels-input"),
        "focus on {}",
        focused(&mut ui)
    );
    assert_eq!(selected(&ui), 4);
    assert!(ui.state.tags.tokens.contains("sec"));
    assert!(!ui.state.tags.tokens.contains("security"));
    // An arrow key highlights a suggestion. Enter then adds that one, not the typed text.
    tap(&mut ui, "labels-undo");
    assert!(!ui.state.tags.tokens.contains("sec"));
    press(&mut ui, "mod+f");
    type_text(&mut ui, "sec");
    let highlighted = |ui: &Ui| {
        ui.accessibility_json()
            .to_string()
            .contains(r#""activeDescendant":"labels-opt-security""#)
    };
    assert!(
        !highlighted(&ui),
        "nothing is highlighted before an arrow key"
    );
    key(&mut ui, Key::Down);
    // The field names the highlighted row, so assistive technology can read it out.
    assert!(highlighted(&ui));
    key(&mut ui, Key::Enter);
    assert!(ui.state.tags.tokens.contains("security"));
    assert!(!ui.state.tags.tokens.contains("sec"));
    // A whole known tag adds that tag, not a custom look-alike of it.
    type_text(&mut ui, "Docs");
    key(&mut ui, Key::Enter);
    assert!(ui.state.tags.tokens.contains("docs"));
    type_text(&mut ui, "docs");
    key(&mut ui, Key::Enter);
    assert_eq!(selected(&ui), 5);
    assert!(says(&ui, "labels-message").contains("already selected"));
    // The Add button follows the same rule as Enter.
    press(&mut ui, "mod+a");
    type_text(&mut ui, "brea");
    key(&mut ui, Key::Down);
    tap(&mut ui, "labels-add");
    assert!(ui.state.tags.tokens.contains("breaking"));
    assert_eq!(selected(&ui), 6);
}

#[test]
fn tag_picker_refuses_tags_past_the_limit_and_recovers_after_a_removal() {
    let mut ui = runtime(13);
    let selected = |ui: &Ui| ui.state.tags.tokens.selected().len();
    press(&mut ui, "mod+f");
    for name in ["security", "browser", "docs"] {
        type_text(&mut ui, name);
        key(&mut ui, Key::Enter);
    }
    assert_eq!(selected(&ui), 6);
    type_text(&mut ui, "layout");
    key(&mut ui, Key::Enter);
    assert_eq!(selected(&ui), 6);
    assert!(says(&ui, "labels-message").contains("Maximum of 6 tags"));
    // An over-long custom tag is refused too, and the input keeps the text for editing.
    let long = "x".repeat(29);
    type_text(&mut ui, &long);
    key(&mut ui, Key::Enter);
    assert_eq!(selected(&ui), 6);
    assert!(says(&ui, "labels-message").contains("under 28 characters"));
    // Removing a chip frees a slot. Enter on the chip's dismiss button works like Space.
    focus_role(&mut ui, "button", "Remove Browser");
    key(&mut ui, Key::Enter);
    assert!(!ui.state.tags.tokens.contains("browser"));
    assert!(
        within(&mut ui, "labels-input"),
        "focus on {}",
        focused(&mut ui)
    );
    // The refused text is still there to edit. Replace it.
    press(&mut ui, "mod+a");
    type_text(&mut ui, "layout");
    key(&mut ui, Key::Enter);
    assert!(ui.state.tags.tokens.contains("layout"));
    assert_eq!(selected(&ui), 6);
    assert!(ui.find("labels-message").is_none());
}

#[test]
fn keyboard_tag_picker_adds_removes_and_undoes_without_a_pointer() {
    let mut ui = runtime(13);
    press(&mut ui, "mod+f");
    assert!(within(&mut ui, "labels-input"));
    type_text(&mut ui, "sec");
    key(&mut ui, Key::Down);
    key(&mut ui, Key::Enter);
    assert!(ui.state.tags.tokens.contains("security"));
    type_text(&mut ui, "obs");
    key(&mut ui, Key::Enter);
    assert!(ui.state.tags.tokens.contains("obs"));
    key(&mut ui, Key::Backspace);
    assert!(!ui.state.tags.tokens.contains("obs"));
    // Clear is not an in-field command. Tab back out to its button before using the chord.
    let mut stops = 0;
    while !within(&mut ui, "labels-clear") {
        extend(&mut ui, Key::Tab);
        stops += 1;
        assert!(stops < 20, "Tab never reached the Clear button");
    }
    space(&mut ui);
    assert!(ui.state.tags.tokens.selected().is_empty());
    press(&mut ui, "mod+z");
    assert_eq!(ui.state.tags.tokens.selected().len(), 4);
}
