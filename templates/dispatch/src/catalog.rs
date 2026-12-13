use rune_grid_protocol::{
    Field,
    Kind::{self, *},
    Schema,
};
use rune_laravel::Source;

fn field(key: &str, title: &str, kind: Kind, width: u16) -> Field {
    Field {
        key: key.into(),
        title: title.into(),
        kind,
        width,
        options: vec![],
        editable: false,
    }
}
fn edit(key: &str, title: &str, kind: Kind, width: u16) -> Field {
    Field {
        editable: true,
        ..field(key, title, kind, width)
    }
}
fn choices(title: &str, values: &[&str]) -> Field {
    Field {
        options: values.iter().map(|s| s.to_string()).collect(),
        ..edit("stage", title, Choice, 145)
    }
}
fn catalog(
    identity: (&str, &str, &str, &str, &str),
    fields: Vec<Field>,
    derived: &[(&str, &'static str)],
    limits: &[(&str, i64, i64)],
) -> Source {
    let (id, name, caption, action, metric) = identity;
    Source {
        shipments: id == "dispatch",
        schema: Schema {
            id: id.into(),
            name: name.into(),
            caption: caption.into(),
            action: action.into(),
            metric: metric.into(),
            fields,
        },
        expressions: derived.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        limits: limits
            .iter()
            .map(|(k, min, max)| (k.to_string(), (*min, *max)))
            .collect(),
    }
}
pub fn sources() -> Vec<Source> {
    vec![
        catalog(
            (
                "portfolio",
                "Portfolio",
                "Holdings · Simulated quotes",
                "Live quotes",
                "market",
            ),
            vec![
                field("id", "Ticker", Text, 108),
                field("label", "Security", Text, 195),
                field("category", "Sector", Text, 145),
                field("owner", "Account", Text, 140),
                edit("qty", "Shares", Integer, 92),
                edit("base", "Avg cost", Money, 114),
                edit("cents", "Price", Money, 106),
                field("market", "Market value", Money, 145),
                field("gain", "Gain / loss", Signed, 132),
            ],
            &[("market", "qty*cents"), ("gain", "qty*(cents-base)")],
            &[
                ("qty", 0, 1000000),
                ("base", 0, 100000000),
                ("cents", 1, 100000000),
            ],
        ),
        catalog(
            (
                "inventory",
                "Inventory",
                "Warehouse stock · Scan a SKU to receive units",
                "Scan SKU",
                "value",
            ),
            vec![
                field("id", "SKU", Text, 128),
                field("label", "Item", Text, 205),
                field("category", "Warehouse", Text, 135),
                field("owner", "Bin", Text, 96),
                field("stock", "Availability", Status, 135),
                edit("qty", "On hand", Integer, 109),
                edit("base", "Reorder at", Integer, 110),
                edit("cents", "Unit cost", Money, 110),
                field("value", "Stock value", Money, 140),
                field("units_sold", "Sold · 30 days", Integer, 138),
                field("turns", "Turns · 30 days", Ratio, 142),
            ],
            &[
                (
                    "stock",
                    "CASE WHEN qty=0 THEN 'Out of stock' WHEN qty<=base THEN 'Reorder' ELSE 'Available' END",
                ),
                ("value", "qty*cents"),
                (
                    "turns",
                    "coalesce(round(units_sold::numeric * 100/nullif(avg_stock,0))::bigint,0)",
                ),
            ],
            &[
                ("qty", 0, 100000),
                ("base", 0, 100000),
                ("cents", 0, 100000000),
            ],
        ),
        catalog(
            (
                "crm",
                "Accounts",
                "Pipeline · Contacts and opportunities",
                "Related contacts",
                "cents",
            ),
            vec![
                field("id", "Deal", Text, 116),
                field("label", "Contact", Text, 183),
                field("category", "Company", Text, 170),
                edit("owner", "Owner", Text, 135),
                choices("Stage", &["Lead", "Qualified", "Proposal", "Won", "Lost"]),
                edit("cents", "Deal value", Money, 136),
                edit("qty", "Chance %", Integer, 108),
                field("expected", "Weighted", Money, 132),
            ],
            &[(
                "expected",
                "CASE WHEN stage='Lost' THEN 0 WHEN stage='Won' THEN cents ELSE (qty*cents+50)/100 END",
            )],
            &[("qty", 0, 100), ("cents", 0, 2000000000)],
        ),
        catalog(
            (
                "ledger",
                "Ledger",
                "Journal · Integer cents",
                "Reconcile",
                "cents",
            ),
            vec![
                field("id", "Entry", Text, 120),
                field("owner", "Date", Text, 132),
                field("label", "Description", Text, 210),
                field("category", "Account", Text, 150),
                choices("State", &["Open", "Cleared"]),
                field("debit", "Debit", Money, 128),
                field("credit", "Credit", Money, 128),
                edit("cents", "Net amount", Signed, 136),
            ],
            &[
                ("debit", "greatest(cents,0)"),
                ("credit", "greatest(-cents,0)"),
            ],
            &[("cents", -2000000000, 2000000000)],
        ),
        catalog(
            (
                "operations",
                "Operations",
                "Service health · Simulated telemetry",
                "Live metrics",
                "qty",
            ),
            vec![
                field("id", "Node", Text, 118),
                field("label", "Service", Text, 162),
                field("category", "Region", Text, 142),
                field("health", "Health", Status, 123),
                edit("qty", "Requests / s", Integer, 132),
                edit("base", "Latency ms", Integer, 124),
                edit("cents", "Errors", Percent, 110),
                choices("Incident", &["New", "Investigating", "Resolved"]),
            ],
            &[(
                "health",
                "CASE WHEN cents>=500 THEN 'Critical' WHEN base>=350 OR cents>=200 THEN 'Degraded' ELSE 'Healthy' END",
            )],
            &[("qty", 0, 1000000), ("base", 0, 60000), ("cents", 0, 10000)],
        ),
        catalog(
            (
                "dispatch",
                "Dispatch",
                "Freight · Continuous view",
                "Find shipment",
                "cents",
            ),
            vec![
                field("id", "Shipment", Text, 132),
                field("client", "Customer", Text, 184),
                field("destination", "Destination", Text, 167),
                field("service", "Service", Text, 136),
                field("status", "Status", Status, 142),
                edit("units", "Units", Integer, 97),
                edit("cents", "Freight", Money, 135),
            ],
            &[],
            &[("units", 1, 9999), ("cents", 0, 2000000000)],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_grid_protocol::{Query, Sort};
    #[test]
    fn schemas_reject_unknown_column_and_duplicate_order() {
        let sources = sources();
        assert_eq!(sources.len(), 6);
        for src in sources {
            let mut q = Query {
                dataset: src.schema.id.clone(),
                ..Query::default()
            };
            assert!(src.schema.validate(&q).is_ok());
            q.sort.push(Sort {
                key: "missing".into(),
                desc: false,
            });
            assert!(src.schema.validate(&q).is_err());
            q.sort[0].key = "id".into();
            q.sort.push(q.sort[0].clone());
            assert!(src.schema.validate(&q).is_err());
        }
    }
}
