#![forbid(unsafe_code)]
use rune_extras_core::*;

type Item = (String, usize);
fn data(rows: Vec<Item>) -> Result<Data<Item>, String> {
    Data::new(
        rows,
        |r| &r.0,
        vec![
            Column::<Item>::new("name", "Name", |r| r.0.clone(), |a, b| a.0.cmp(&b.0)).editable(
                |r, s| {
                    r.0 = s.into();
                    Ok(())
                },
            ),
            Column::<Item>::new("stock", "Stock", |r| r.1.to_string(), |a, b| a.1.cmp(&b.1))
                .numeric()
                .editable(|r, s| {
                    r.1 = s.parse().map_err(|_| "Whole numbers only")?;
                    Ok(())
                }),
        ],
    )
}
#[test]
fn search_requires_every_term_in_one_row_and_rechecks_changes() {
    let mut d = data(vec![
        ("Aster Office".into(), 128),
        ("Field Office".into(), 84),
        ("Aster Studio".into(), 12),
    ])
    .unwrap();
    d.search("off");
    assert_eq!(d.len(), 2);
    d.search("off 12");
    assert_eq!(d.len(), 1);
    assert_eq!(d.id(0), "Aster Office");
    d.search("  12\t OFF   ast ");
    assert_eq!(d.len(), 1);
    d.search("12 off missing");
    assert!(d.is_empty());
    d.search("12 off");
    d.sort("stock", false).unwrap();
    d.edit("Field Office", "stock", "12").unwrap();
    d.edit("Aster Office", "stock", "9").unwrap();
    d.insert(("Home Office".into(), 112)).unwrap();
    assert_eq!(d.len(), 2);
    assert_eq!(d.id(0), "Field Office");
    assert_eq!(d.id(1), "Home Office");
    d.set_filter(|r| r.1 > 100);
    assert_eq!(d.len(), 1);
    d.clear_filter();
    d.search("off ast");
    assert_eq!(d.len(), 1);
    assert_eq!(d.id(0), "Aster Office");
    d.search(" \t ");
    assert_eq!(d.len(), d.total());
}
#[test]
fn predicate_and_search_compose_across_inserts_and_edits() {
    let mut d = data(vec![("a".into(), 2), ("b".into(), 9)]).unwrap();
    d.sort("stock", true).unwrap();
    d.set_filter(|r| r.1 > 1);
    d.search("a");
    d.insert(("aa".into(), 12)).unwrap();
    assert_eq!(d.id(0), "aa");
    assert!(d.insert(("aa".into(), 5)).is_err());
    d.edit("aa", "stock", "1").unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(d.records().len(), 3);
    d.clear_filter();
    assert_eq!(d.len(), 2);
    d.search("");
    assert_eq!(d.id(0), "b");
}
#[test]
fn identity_and_empty_boundaries() {
    assert!(data(vec![("A".into(), 0), ("A".into(), 1)]).is_err());
    let mut empty = data(vec![]).unwrap();
    empty.search("no");
    empty.sort("stock", true).unwrap();
    assert!(empty.is_empty());
    let mut single = data(vec![("A".into(), 1)]).unwrap();
    assert!(single.edit("A", "name", "B").is_err());
    assert!(single.edit("A", "stock", "-1").is_err());
    assert_eq!(single.id(0), "A");
    assert_eq!(single.row(0).1, 1);
}
#[test]
fn typed_stable_sort_and_edits_refresh_index() {
    let mut d = data(vec![
        ("Item A".into(), 2),
        ("Item B".into(), 10),
        ("Item C".into(), 2),
    ])
    .unwrap();
    d.sort("stock", true).unwrap();
    d.search(" ITEM ");
    assert_eq!(
        d.tsv(&["stock", "name"], |_| true),
        "Stock\tName\n10\tItem B\n2\tItem A\n2\tItem C"
    );
    d.search("10");
    d.edit("Item B", "stock", "0").unwrap();
    assert!(d.is_empty());
    d.search("");
    assert_eq!(d.id(2), "Item B");
    d.reset_order();
    assert_eq!(d.id(1), "Item B");
}
#[test]
fn nested_boolean_rules_ignore_blanks() {
    let mut q = Query::group(
        true,
        vec![
            Query::rule("team", Op::Equals, "EAST"),
            Query::group(
                false,
                vec![
                    Query::rule("stock", Op::Less, "2"),
                    Query::rule("stock", Op::Greater, "10"),
                    Query::rule("team", Op::Contains, ""),
                ],
            ),
        ],
    );
    let matches = |q: &Query| q.matches(|id| Some(if id == "team" { "East" } else { "5" }));
    assert!(!matches(&q));
    *q.at_mut(&[1, 1]).unwrap() = Query::rule("stock", Op::Greater, "3");
    assert!(matches(&q));
    assert!(!q.matches(|_| None));
}
#[test]
fn sheet_paste_is_atomic_and_reversible() {
    let mut sheet = Sheet::new(vec![vec!["".into(); 3]; 3]).unwrap();
    sheet.select(1, 1, false);
    sheet.paste("a\tb\r\nc\td\r\n").unwrap();
    assert_eq!(sheet.copy(), "a\tb\nc\td");
    assert!(sheet.paste("one\ntwo\tthree").is_err());
    sheet.select(2, 2, false);
    assert!(sheet.paste("x\ty").is_err());
    assert_eq!(sheet.copy(), "d");
    sheet.select(1, 1, true);
    assert_eq!(sheet.copy(), "a\tb\nc\td");
    assert!(sheet.undo());
    assert_eq!(sheet.bounds(), [1, 1, 1, 1]);
    sheet.select(2, 2, true);
    assert_eq!(sheet.copy(), "\t\n\t");
    assert!(!sheet.undo());
}
#[test]
fn fields_and_command_ranking() {
    let qty = Field::number("qty", "Quantity", 2, 1, 10);
    assert!(qty.parse("0", false).is_err());
    assert_eq!(qty.parse("10", false), Ok(Value::Number(10)));
    assert!(
        Field::text("name", "Name", "", true)
            .parse("  ", false)
            .is_err()
    );
    assert!(fuzzy_rank("Export", "ex").unwrap() < fuzzy_rank("Edit index", "ex").unwrap());
    assert!(fuzzy_rank("Export", "xpt").is_some());
    assert!(fuzzy_rank("Export", "xyt").is_none());
}

#[test]
fn incremental_views_match_a_fresh_snapshot() {
    let mut d = data(
        (0..111)
            .map(|i| (format!("Montréal {i:03}"), i % 7))
            .collect(),
    )
    .unwrap();
    for descending in [None, Some(false), Some(true), Some(false), None] {
        if let Some(desc) = descending {
            d.sort("stock", desc).unwrap();
        } else {
            d.reset_order();
        }
        for q in ["MONTR", " montrÉal 0", "al 01", "5", "55", "555", "", "2"] {
            d.search(q);
            d.edit("Montréal 001", "stock", "55").unwrap();
            d.edit("Montréal 022", "stock", "1").unwrap();
            d.insert((format!("Montréal {}", d.total()), 2)).unwrap();
            let mut rebuilt = data(d.records().to_vec()).unwrap();
            if let Some(desc) = descending {
                rebuilt.sort("stock", desc).unwrap();
            }
            rebuilt.search(q);
            assert_eq!(d.len(), rebuilt.len());
            for i in 0..d.len() {
                assert_eq!(d.row(i), rebuilt.row(i), "{descending:?} {q} row {i}");
            }
            d.edit("Montréal 001", "stock", "2").unwrap();
            d.edit("Montréal 022", "stock", "55").unwrap();
        }
    }
}

#[test]
fn editing_one_sorted_row_does_not_resort_its_neighbors() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COMPARISONS: AtomicUsize = AtomicUsize::new(0);
    let mut col = Column::<Item>::new(
        "stock",
        "Stock",
        |r| r.1.to_string(),
        |a, b| {
            COMPARISONS.fetch_add(1, Ordering::Relaxed);
            a.1.cmp(&b.1)
        },
    );
    col = col.editable(|r, _| {
        r.1 = 0;
        Ok(())
    });
    let mut d = Data::new(
        (0..10000).map(|i| (i.to_string(), i)).collect(),
        |r| &r.0,
        vec![col],
    )
    .unwrap();
    d.sort("stock", false).unwrap();
    COMPARISONS.store(0, Ordering::Relaxed);
    d.edit("9999", "stock", "0").unwrap();
    assert!(COMPARISONS.load(Ordering::Relaxed) < 50);
    assert_eq!(d.id(1), "9999");
}

#[test]
fn unsigned_keys_match_comparison_sort_and_keep_ties_stable() {
    let rows: Vec<_> = (0..2050u32)
        .map(|i| {
            let n = match i % 8 {
                0 => u32::MAX,
                1 => 0,
                2 => 65536,
                _ => i.wrapping_mul(2654435761),
            };
            (i.to_string(), n as usize)
        })
        .collect();
    let mut fast = data(rows.clone()).unwrap();
    let mut reference = data(rows).unwrap();
    fast.sort("stock", true).unwrap();
    fast.set_u32_sort_key("stock", |r| r.1 as u32).unwrap();
    assert!(fast.set_u32_sort_key("missing", |_| 0).is_err());
    for d in [&mut fast, &mut reference] {
        d.sort("name", true).unwrap();
    }
    for desc in [false, true, false] {
        for d in [&mut fast, &mut reference] {
            d.sort("stock", desc).unwrap();
            d.edit("3", "stock", if desc { "0" } else { "65536" })
                .unwrap();
            d.insert((format!("extra{}", d.total()), 0)).unwrap();
        }
        for i in 0..reference.len() {
            assert_eq!(fast.row(i), reference.row(i));
        }
    }
}

#[test]
fn kanban_board_enforces_wip_limits_filters_and_undo_redo() {
    assert!(Board::new(vec![], vec![]).is_err());
    assert!(Board::new(vec![Lane::new("todo", "Todo").wip_limit(0)], vec![]).is_err());
    let mut board = Board::new(
        vec![
            Lane::new("todo", "Backlog"),
            Lane::new("doing", "In Progress").wip_limit(1),
            Lane::new("done", "Ready"),
        ],
        vec![
            Card::new("c1", "Audit tokens", "todo")
                .assignee("Mira")
                .priority(Priority::High)
                .tags(["ui", "a11y"]),
            Card::new("c2", "Ship binary", "doing")
                .assignee("Kai")
                .priority(Priority::Urgent)
                .tags(["release"]),
        ],
    )
    .unwrap();
    // Moving into a lane at its WIP limit fails cleanly without mutating state.
    assert!(board.move_card("c1", "doing").is_err());
    assert_eq!(board.lane_count("doing"), 1);
    assert!(!board.can_undo());
    // Free the slot, move c1 in, then undo and redo.
    board.step_lane("c2", 1).unwrap();
    assert_eq!(board.card("c2").unwrap().lane, "done");
    board.step_lane("c1", 1).unwrap();
    assert_eq!(board.card("c1").unwrap().lane, "doing");
    let added = board
        .add_card(
            "Write guide",
            "todo",
            Priority::Low,
            "Ana",
            vec!["docs".into()],
        )
        .unwrap();
    assert_eq!(board.total_cards(), 3);
    assert!(board.cycle_priority(&added));
    assert_eq!(board.card(&added).unwrap().priority, Priority::Normal);
    board.search("mira");
    assert_eq!(board.visible_cards(), 1);
    board.clear_filters();
    board.set_tag(Some("release".into()));
    assert_eq!(board.visible_cards(), 1);
    board.clear_filters();
    assert!(board.undo()); // priority
    assert!(board.undo()); // add_card
    assert_eq!(board.total_cards(), 2);
    assert!(board.redo()); // re-add
    assert_eq!(board.total_cards(), 3);
    assert!(
        board
            .add_card("   ", "todo", Priority::Normal, "", vec![])
            .is_err()
    );
}

#[test]
fn kanban_blank_ids_are_rejected_and_removal_keeps_selection_visible() {
    let mut board = Board::new(
        vec![Lane::new("todo", "Backlog")],
        vec![
            Card::new("h", "Hidden ui", "todo"),
            Card::new("v", "Visible perf", "todo"),
            Card::new("w", "Other perf", "todo"),
        ],
    )
    .unwrap();
    assert_eq!(
        board.add(Card::new("", "Title", "todo")).unwrap_err(),
        "Card ID cannot be blank"
    );
    board.search("perf");
    assert!(!board.is_visible("h"));
    board.select(Some("v"));
    board.remove_card("v").unwrap();
    assert_eq!(board.selected(), Some("w"));
    // If no visible card remains, do not fall back to a hidden card.
    board.search("missing");
    board.select(Some("h"));
    board.remove_card("h").unwrap();
    assert_eq!(board.selected(), None);
}

#[test]
fn token_set_ranks_suggestions_dedups_enforces_limits_and_undoes() {
    let options = vec![
        TagOption::new("perf", "Performance").detail("Latency and frame budgets"),
        TagOption::new("a11y", "Accessibility").detail("Keyboard and roles"),
        TagOption::new("sec", "Security").detail("Auth and audit"),
    ];
    let policy = TagPolicy {
        max_tags: Some(3),
        allow_custom: true,
        max_len: 20,
    };
    let mut set = TokenSet::new(options, vec!["perf".into()], policy).unwrap();
    assert_eq!(set.selected().len(), 1);
    assert_eq!(set.remaining(), Some(2));
    // Case-insensitive duplicate is rejected.
    assert!(set.add_text("PERFORMANCE").is_err());
    assert!(set.add_text("   ").is_err());
    // Fuzzy ranking finds Accessibility before Security for "accy".
    let hits = set.suggestions("accy");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "a11y");
    set.add_option("a11y").unwrap();
    let custom_id = set.add_text("Desktop UX").unwrap();
    assert!(custom_id.starts_with("custom-"));
    // Capacity limit reached.
    assert!(set.add_option("sec").is_err());
    // Pop last removes custom tag and undo restores it.
    let popped = set.pop_last().unwrap();
    assert_eq!(popped.label, "Desktop UX");
    assert_eq!(set.selected().len(), 2);
    assert!(set.undo());
    assert_eq!(set.selected().len(), 3);
    assert!(set.clear());
    assert!(set.selected().is_empty());
    assert!(set.undo());
    assert_eq!(set.selected().len(), 3);
}

#[test]
fn stepper_validates_skips_optional_steps_and_controls_jumping() {
    let mut stepper = Stepper::new(vec![
        StepSpec::new("target", "Target"),
        StepSpec::new("notes", "Release notes").optional(true),
        StepSpec::new("review", "Review"),
    ])
    .unwrap();
    assert_eq!(stepper.status(0), StepStatus::Active);
    assert!(stepper.jump(2).is_err());
    assert!(stepper.skip(|_| Ok(())).is_err()); // required step cannot be skipped
    assert!(stepper.advance(|_| Err("Pick a version".into())).is_err());
    assert_eq!(stepper.status(0), StepStatus::Error);
    assert_eq!(stepper.current_error(), Some("Pick a version"));
    assert_eq!(stepper.advance(|_| Ok(())), Ok(false));
    assert_eq!(stepper.status(0), StepStatus::Completed);
    assert_eq!(stepper.current(), 1);
    assert_eq!(stepper.skip(|_| Ok(())), Ok(false));
    assert_eq!(stepper.status(1), StepStatus::Skipped);
    assert_eq!(stepper.current(), 2);
    assert!(stepper.jump(0).is_ok());
    assert!(stepper.jump(2).is_ok());
    assert_eq!(stepper.advance(|_| Ok(())), Ok(true));
    assert!(stepper.is_finished());
    assert_eq!(stepper.progress_fraction(), 1.0);
    assert!(stepper.back());
    assert!(!stepper.is_finished());
    stepper.reset();
    assert_eq!(stepper.current(), 0);
    assert_eq!(stepper.completed_count(), 0);
}

#[test]
fn transfer_handles_search_locks_capacity_reorder_and_undo() {
    let items = vec![
        TransferItem::new("us-east", "US East")
            .detail("Primary")
            .locked(true),
        TransferItem::new("eu-west", "EU West").detail("Dublin"),
        TransferItem::new("ap-south", "AP South").detail("Sydney"),
        TransferItem::new("us-west", "US West").detail("Oregon"),
    ];
    let mut t = Transfer::new(items, vec!["us-east".into()], Some(3)).unwrap();
    assert_eq!(t.all_available_count(), 3);
    assert_eq!(t.all_assigned_count(), 1);
    // Locked item cannot be removed.
    t.toggle_assigned("us-east");
    assert!(t.remove_selected().is_err());
    assert_eq!(t.all_assigned_count(), 1);
    // Assigning all 3 visible items exceeds capacity (1 + 3 > 3).
    assert!(t.assign_all_visible().is_err());
    // Search narrows available list and allows assigning matches.
    t.set_available_query("west");
    assert_eq!(t.available().len(), 2);
    assert_eq!(t.assign_all_visible(), Ok(2));
    assert_eq!(t.all_assigned_count(), 3);
    assert!(!t.move_assigned("us-west", 0));
    assert_eq!(t.assigned_ids(), ["us-east", "eu-west", "us-west"]);
    assert!(t.move_assigned("us-west", -1));
    assert_eq!(t.assigned_ids(), ["us-east", "us-west", "eu-west"]);
    assert!(t.undo());
    assert_eq!(t.assigned_ids(), ["us-east", "eu-west", "us-west"]);
    assert!(t.redo());
    assert_eq!(t.assigned_ids(), ["us-east", "us-west", "eu-west"]);
    // Removing all visible assigned leaves locked item intact.
    assert_eq!(t.remove_all_visible(), Ok(2));
    assert_eq!(t.assigned_ids(), ["us-east"]);
}

#[test]
fn reordering_moves_a_record_past_its_visible_neighbors() {
    // Hidden records sit between visible ones, so a move must change the visible order.
    let mut board = Board::new(
        vec![Lane::new("todo", "Backlog")],
        vec![
            Card::new("a", "Alpha perf", "todo"),
            Card::new("h", "Hidden ui", "todo"),
            Card::new("b", "Beta perf", "todo"),
        ],
    )
    .unwrap();
    board.search("perf");
    assert!(!board.is_visible("h"));
    assert!(board.reorder_in_lane("a", 1));
    assert_eq!(
        board
            .visible_in_lane("todo")
            .into_iter()
            .map(|c| c.id.clone())
            .collect::<Vec<_>>(),
        ["b", "a"]
    );
    assert_eq!(
        board
            .cards()
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        ["h", "b", "a"]
    );
    // The visible edge and a hidden card refuse to move without recording history.
    assert!(!board.reorder_in_lane("a", 1));
    assert!(!board.reorder_in_lane("h", 1));
    assert!(board.undo());
    assert!(!board.can_undo());
    assert_eq!(
        board
            .cards()
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "h", "b"]
    );
    // Without a filter the same call is an adjacent swap.
    board.clear_filters();
    assert!(!board.reorder_in_lane("a", 0));
    assert!(board.reorder_in_lane("a", 1));
    assert_eq!(
        board
            .cards()
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        ["h", "a", "b"]
    );

    let mut t = Transfer::new(
        vec![
            TransferItem::new("a", "Alpha perf"),
            TransferItem::new("h", "Hidden ui"),
            TransferItem::new("b", "Beta perf"),
        ],
        vec!["a".into(), "h".into(), "b".into()],
        None,
    )
    .unwrap();
    t.set_assigned_query("perf");
    assert!(t.move_assigned("a", 1));
    assert_eq!(
        t.assigned()
            .iter()
            .map(|i| i.id.as_str())
            .collect::<Vec<_>>(),
        ["b", "a"]
    );
    assert_eq!(t.assigned_ids(), ["h", "b", "a"]);
    assert!(!t.move_assigned("a", 1));
    assert!(!t.move_assigned("h", 1));
    assert!(t.undo());
    assert_eq!(t.assigned_ids(), ["a", "h", "b"]);
    assert!(!t.can_undo());
    t.set_assigned_query("");
    assert!(!t.move_assigned("a", 0));
    assert_eq!(t.assigned_ids(), ["a", "h", "b"]);
    assert!(t.move_assigned("a", 1));
    assert_eq!(t.assigned_ids(), ["h", "a", "b"]);
}

#[test]
fn transfer_bulk_actions_skip_selected_items_hidden_by_a_filter() {
    let mut t = Transfer::new(
        vec![
            TransferItem::new("a", "Alpha perf"),
            TransferItem::new("h", "Hidden ui"),
        ],
        vec![],
        None,
    )
    .unwrap();
    t.toggle_available("a");
    t.toggle_available("h");
    assert_eq!(t.selected_available_count(), 2);
    t.set_available_query("perf");
    // h stays selected but is hidden, so Add moves only what the filter shows.
    assert!(t.is_available_selected("h"));
    assert_eq!(t.selected_available_count(), 1);
    assert_eq!(t.assign_selected(), Ok(1));
    assert!(t.is_available_selected("h"));
    t.set_available_query("");
    assert_eq!(t.selected_available_count(), 1);
    assert_eq!(t.assign_selected(), Ok(1));
    assert_eq!(t.assigned_ids(), ["a", "h"]);
    // The same rule holds on the assigned side.
    t.toggle_assigned("h");
    t.set_assigned_query("alpha");
    assert_eq!(
        t.remove_selected(),
        Err("Select at least one assigned item".into())
    );
    t.set_assigned_query("");
    assert_eq!(t.remove_selected(), Ok(1));
    assert_eq!(t.assigned_ids(), ["a"]);
}

#[test]
fn a_failed_required_step_blocks_forward_jumps_and_is_checked_again_at_the_end() {
    let mut s = Stepper::new(vec![
        StepSpec::new("a", "A"),
        StepSpec::new("b", "B"),
        StepSpec::new("c", "C"),
    ])
    .unwrap();
    let ok = |_: usize| Ok(());
    s.advance(ok).unwrap();
    s.advance(ok).unwrap();
    assert_eq!(s.current(), 2);
    // Revisit the completed first step and fail it: nothing ahead is reachable.
    s.jump(0).unwrap();
    assert!(s.advance(|_| Err("required".into())).is_err());
    assert!(!s.can_jump(1));
    assert!(!s.can_jump(2));
    assert!(s.jump(2).is_err());
    assert_eq!(s.current(), 0);
    // Repair it, then continue.
    s.advance(ok).unwrap();
    assert_eq!(s.current(), 1);
    s.jump(2).unwrap();
    assert_eq!(s.advance(ok), Ok(true));
    assert!(s.is_finished());

    // A finished step is edited underneath the wizard without pressing Next. It is the
    // active step again, yet still counts as completed for forward jumps.
    s.jump(0).unwrap();
    assert_eq!(s.status(0), StepStatus::Active);
    assert!(s.can_jump(2));
    s.jump(2).unwrap();
    let stale = |i: usize| {
        if i == 0 {
            Err("version is no longer valid".into())
        } else {
            Ok(())
        }
    };
    assert_eq!(s.advance(stale), Err("version is no longer valid".into()));
    assert_eq!(s.current(), 0);
    assert_eq!(s.status(0), StepStatus::Error);
    assert!(!s.is_finished());
    assert!(!s.can_jump(2));
    s.clear_error();
    assert_eq!(s.status(0), StepStatus::Active);
    assert_eq!(s.advance(ok), Ok(false));
    s.jump(2).unwrap();
    assert_eq!(s.advance(ok), Ok(true));

    // A skipped optional step is not checked again; a completed one still is.
    let notes = |i: usize| {
        if i == 1 {
            Err("notes are no longer valid".into())
        } else {
            Ok(())
        }
    };
    let mut s = Stepper::new(vec![
        StepSpec::new("a", "A"),
        StepSpec::new("b", "B").optional(true),
        StepSpec::new("c", "C"),
    ])
    .unwrap();
    s.advance(ok).unwrap();
    assert_eq!(s.skip(ok), Ok(false));
    assert_eq!(s.advance(notes), Ok(true));
    s.jump(1).unwrap();
    assert_eq!(s.advance(ok), Ok(false));
    assert_eq!(s.advance(notes), Err("notes are no longer valid".into()));
    assert_eq!(s.current(), 1);
}

#[test]
fn skipping_the_last_optional_step_cannot_bypass_earlier_steps() {
    let mut s = Stepper::new(vec![
        StepSpec::new("version", "Version"),
        StepSpec::new("notes", "Release notes").optional(true),
    ])
    .unwrap();
    let ok = |_: usize| Ok(());
    s.advance(ok).unwrap();
    assert_eq!(s.current(), 1);
    // Leave the completed version step without pressing Next, after breaking its value.
    s.jump(0).unwrap();
    s.jump(1).unwrap();
    let stale = |i: usize| {
        if i == 0 {
            Err("Version is required".into())
        } else {
            Ok(())
        }
    };
    assert_eq!(s.skip(stale), Err("Version is required".into()));
    assert!(!s.is_finished());
    assert_eq!(s.current(), 0);
    assert_eq!(s.status(0), StepStatus::Error);
    assert!(!s.can_jump(1), "the failed step still blocks forward jumps");
    s.clear_error();
    s.advance(ok).unwrap();
    assert_eq!(s.skip(ok), Ok(true));
    assert!(s.is_finished());
}
