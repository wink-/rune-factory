use super::Spec;
const fn cmd(id: &'static str, title: &'static str, key: &'static str) -> Spec {
    Spec::new(id, title, key)
}
pub(super) const SYSTEM: &[Spec] = &[
    cmd("app.commands", "Command palette", "mod+shift+p").in_field(),
    cmd("app.keys", "Keyboard shortcuts", "mod+shift+k").in_field(),
];
pub const GRID: &[Spec] = &[
    cmd("grid.search", "Find rows", "mod+f").in_field(),
    cmd("grid.edit", "Edit selected row", "f2"),
    cmd("grid.copy", "Copy selected rows", "mod+c"),
    cmd("grid.select_all", "Select all visible rows", "mod+a"),
    cmd("grid.toggle_columns", "Show or hide columns", "mod+shift+c"),
    cmd("grid.clear_filters", "Clear filters", "mod+shift+f").in_field(),
];
pub const QUERY: &[Spec] = &[
    cmd("query.rule", "Add filter rule", "mod+r"),
    cmd("query.group", "Add filter group", "mod+g"),
];
pub const FORM: &[Spec] = &[
    cmd("form.submit", "Apply form", "mod+enter").in_field(),
    cmd("form.revert", "Revert draft", "mod+shift+r").in_field(),
];
pub const INSPECTOR: &[Spec] = &[
    cmd("inspector.search", "Find property", "mod+f").in_field(),
    cmd("inspector.apply", "Apply properties", "mod+enter").in_field(),
    cmd("inspector.revert", "Revert properties", "mod+shift+r").in_field(),
];
pub const TREE: &[Spec] = &[
    cmd("tree.expand", "Expand all folders", "mod+right"),
    cmd("tree.collapse", "Collapse all folders", "mod+left"),
];
pub const DOCK: &[Spec] = &[cmd("dock.reset", "Restore panel layout", "mod+shift+r")];
pub const PALETTE: &[Spec] = &[cmd("palette.focus", "Find a command", "mod+f").in_field()];
pub const SHEET: &[Spec] = &[
    cmd("sheet.copy", "Copy range", "mod+c"),
    cmd("sheet.paste", "Paste cells", "mod+v"),
    cmd("sheet.undo", "Undo changes", "mod+z"),
    cmd("sheet.edit", "Edit active cell", "f2"),
];
pub const TIMELINE: &[Spec] = &[
    cmd("timeline.in", "Zoom in", "mod+equal"),
    cmd("timeline.out", "Zoom out", "mod+minus"),
    cmd("timeline.undo", "Undo schedule edit", "mod+z"),
];
pub const GRAPH: &[Spec] = &[
    cmd("graph.fit", "Fit graph", "mod+0"),
    cmd("graph.undo", "Undo graph change", "mod+z"),
    cmd("graph.redo", "Redo graph change", "mod+shift+z"),
];
pub const KANBAN: &[Spec] = &[
    cmd("kanban.search", "Filter board cards", "mod+f").in_field(),
    cmd("kanban.add", "New board card", "mod+n").in_field(),
    cmd("kanban.move_right", "Move card right", "mod+right"),
    cmd("kanban.move_left", "Move card left", "mod+left"),
    cmd("kanban.undo", "Undo board edit", "mod+z"),
    cmd("kanban.redo", "Redo board edit", "mod+shift+z"),
];
pub const TAGS: &[Spec] = &[
    cmd("tags.focus", "Focus tag input", "mod+f").in_field(),
    cmd("tags.clear", "Clear selected tags", "mod+shift+x"),
    cmd("tags.undo", "Undo tag change", "mod+z"),
];
pub const WIZARD: &[Spec] = &[
    cmd("wizard.next", "Continue to next step", "mod+enter").in_field(),
    cmd("wizard.back", "Previous step", "mod+left"),
    cmd("wizard.reset", "Reset wizard", "mod+shift+r"),
];
pub const TRANSFER: &[Spec] = &[
    cmd("transfer.search", "Filter available items", "mod+f").in_field(),
    cmd("transfer.assign", "Assign selected items", "mod+right"),
    cmd("transfer.remove", "Remove selected items", "mod+left"),
    cmd("transfer.undo", "Undo transfer", "mod+z"),
    cmd("transfer.redo", "Redo transfer", "mod+shift+z"),
];
pub const COMPONENTS: &[&[Spec]] = &[
    GRID, QUERY, INSPECTOR, TREE, DOCK, PALETTE, FORM, SHEET, TIMELINE, GRAPH, KANBAN, TAGS,
    WIZARD, TRANSFER,
];
