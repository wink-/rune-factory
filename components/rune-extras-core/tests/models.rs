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
    col.write = Some(|r, _| {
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
