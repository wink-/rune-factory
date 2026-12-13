use super::*;

#[test]
fn keyboard_conflicts_only_across_simultaneous_actions() {
    let mut hub = Shortcuts::new(&[], COMPONENTS).unwrap();
    let before = hub.export();
    let message = hub.rebind("grid.search", Some("mod+c")).unwrap_err();
    assert!(message.contains("Find rows") && message.contains("Copy selected rows"));
    assert!(hub.rebind("app.keys", Some("mod+f")).is_err());
    assert!(hub.rebind("grid.search", Some("f")).is_err());
    assert!(hub.rebind("missing", None).is_err());
    assert!(Shortcuts::new(&[GRID, INSPECTOR], &[]).is_err());
    assert!(Shortcuts::new(&[], &[GRID, GRID]).is_err());
    assert_eq!(hub.export(), before);
    hub.rebind("grid.search", Some("mod+enter")).unwrap();
    assert_eq!(hub.label("grid.search"), hub.label("form.submit"));
}
#[test]
fn keyboard_round_trip_clear_reset_and_bad_preferences() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/profile.json");
    let mut keys = Shortcuts::new(&[GRID], &[]).unwrap();
    let default = keys.export();
    keys.attach(&path).unwrap();
    keys.rebind("grid.copy", None).unwrap();
    keys.rebind("grid.search", Some("mod+c")).unwrap();
    let saved = keys.export();
    assert!(keys.reset("grid.copy").is_err());
    let mut loaded = Shortcuts::new(&[GRID], &[]).unwrap();
    loaded.attach(&path).unwrap();
    assert_eq!(loaded.export(), saved);
    assert_eq!(loaded.label("grid.copy"), None);
    for input in [
        "bad",
        r#"{"bindings":{"x":null}}"#,
        r#"{"bindings":{"grid.search":"mod+c"}}"#,
    ] {
        assert!(loaded.import(input).is_err());
        assert_eq!(loaded.export(), saved);
    }
    loaded.reset("grid.search").unwrap();
    loaded.reset_all().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), default);
    fs::write(&path, "malformed").unwrap();
    let mut fresh = Shortcuts::new(&[GRID], &[]).unwrap();
    assert!(fresh.attach(&path).is_err());
    fresh.rebind("grid.copy", None).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "malformed");
}
#[test]
fn keyboard_failed_write_preserves_active_keys() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile");
    let mut keys = Shortcuts::new(&[GRID], &[]).unwrap();
    keys.attach(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let before = keys.export();
    assert!(keys.rebind("grid.copy", None).is_err());
    assert_eq!(keys.export(), before);
    assert!(keys.label("grid.copy").is_some());
}
