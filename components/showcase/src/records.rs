use rune_extras::{Column, Data, Grid};
use rune_kit_core::{Cell, Kit};

#[derive(Clone)]
pub struct Service {
    pub id: String,
    pub name: &'static str,
    pub region: &'static str,
    pub latency: usize,
    pub status: &'static str,
}
fn service(i: usize, sample: usize) -> Service {
    let latency = if (i + sample) % 9 == 3 {
        0
    } else {
        16 + (i * 97 + sample * 43 + 12) % 390
    };
    Service {
        id: format!("svc-{i:04}"),
        name: [
            "API gateway",
            "Media worker",
            "Search index",
            "Event queue",
            "Asset store",
            "Identity",
            "Billing API",
            "Notifications",
            "Reporting",
            "Cache",
        ][i % 10],
        region: ["Virginia", "Frankfurt", "Sydney", "Oregon", "London"][(i * 3 + i / 10) % 5],
        latency,
        status: if latency == 0 {
            "Offline"
        } else if latency > 300 {
            "Degraded"
        } else {
            "Healthy"
        },
    }
}
pub fn readings(n: usize, sample: usize) -> Vec<Service> {
    (0..n).map(|i| service(i, sample)).collect()
}
pub fn services(n: usize) -> Grid<Service> {
    type C = Column<Service>;
    let data = Data::new(
        readings(n, 0),
        |r| &r.id,
        vec![
            C::new("id", "Service ID", |r| r.id.clone(), |a, b| a.id.cmp(&b.id)).width(118.),
            C::new(
                "name",
                "Service",
                |r| r.name.into(),
                |a, b| a.name.cmp(b.name),
            ),
            C::new(
                "region",
                "Region",
                |r| r.region.into(),
                |a, b| a.region.cmp(b.region),
            )
            .width(124.),
            C::new(
                "status",
                "Health",
                |r| r.status.into(),
                |a, b| a.status.cmp(b.status),
            )
            .width(128.),
            C::new(
                "ms",
                "Latency",
                |r| {
                    if r.latency == 0 {
                        "—".into()
                    } else {
                        format!("{} ms", r.latency)
                    }
                },
                |a, b| a.latency.cmp(&b.latency),
            )
            .numeric()
            .width(118.),
        ],
    )
    .unwrap();
    Grid::new("services", data).with_renderer(|r, id, k| match id {
        "status" => Some(Cell::text(r.status).color(health(r.status, k))),
        "id" => Some(Cell::text(&r.id).mono().muted()),
        _ => None,
    })
}
pub fn health(status: &str, k: &Kit) -> rune::Color {
    match status {
        "Healthy" => k.c.success.fg,
        "Degraded" => k.c.warning.fg,
        _ => k.c.danger.fg,
    }
}

#[derive(Clone)]
pub struct Entry {
    id: String,
    day: usize,
    detail: &'static str,
    category: &'static str,
    cents: i64,
}
fn money(n: i64) -> String {
    format!(
        "{}$\u{2009}{}.{:02}",
        if n < 0 { "−" } else { "" },
        n.unsigned_abs() / 100,
        n.unsigned_abs() % 100
    )
}
pub fn transactions() -> Grid<Entry> {
    type C = Column<Entry>;
    let rows = (0..1600)
        .map(|i| {
            let (detail, category, amount) = [
                ("Stationery Co.", "Supplies", -8240),
                ("Atlas Studio", "Invoice", 165000),
                ("Regional Rail", "Travel", -4790),
                ("Ink & Paper", "Supplies", -12349),
                ("Market Hall", "Meals", -3281),
                ("Lake Design", "Invoice", 49200),
                ("Post Office", "Shipping", -1611),
            ][i % 7];
            Entry {
                id: format!("TX-{:05}", 1600 - i),
                day: 28 - (i / 60),
                detail,
                category,
                cents: amount + (i % 23) as i64 * 13,
            }
        })
        .collect();
    let data = Data::new(
        rows,
        |r| &r.id,
        vec![
            C::new("id", "Reference", |r| r.id.clone(), |a, b| a.id.cmp(&b.id)).width(122.),
            C::new(
                "date",
                "Date",
                |r| format!("Nov {:02}", r.day),
                |a, b| a.day.cmp(&b.day),
            )
            .width(100.),
            C::new(
                "detail",
                "Counterparty",
                |r| r.detail.into(),
                |a, b| a.detail.cmp(b.detail),
            ),
            C::new(
                "category",
                "Category",
                |r| r.category.into(),
                |a, b| a.category.cmp(b.category),
            )
            .width(116.),
            C::new(
                "amount",
                "Amount",
                |r| money(r.cents),
                |a, b| a.cents.cmp(&b.cents),
            )
            .numeric()
            .width(130.),
        ],
    )
    .unwrap();
    Grid::new("ledger", data).with_renderer(|r, id, k| {
        if id == "amount" && r.cents > 0 {
            Some(Cell::text(money(r.cents)).mono().color(k.c.success.fg))
        } else {
            None
        }
    })
}
#[derive(Clone)]
pub struct Stock {
    pub id: String,
    pub name: &'static str,
    pub bin: String,
    pub quantity: usize,
    pub reorder: usize,
}
pub fn inventory() -> Grid<Stock> {
    type C = Column<Stock>;
    let rows = (0..72)
        .map(|i| Stock {
            id: format!("ST-{:03}", i + 1),
            name: [
                "Canvas roll",
                "Steel ruler",
                "Tracing paper",
                "Fine markers",
                "Cutting mat",
                "Binder clips",
                "Sketchbook",
                "Drafting tape",
                "Brush set",
            ][i % 9],
            bin: format!("A{}-{:02}", i / 9 + 1, i % 9 + 1),
            quantity: (i * 17 + 3) % 83,
            reorder: 12 + i % 5,
        })
        .collect();
    let data = Data::new(
        rows,
        |r| &r.id,
        vec![
            C::new("id", "SKU", |r| r.id.clone(), |a, b| a.id.cmp(&b.id)).width(110.),
            C::new(
                "name",
                "Product",
                |r| r.name.into(),
                |a, b| a.name.cmp(b.name),
            ),
            C::new("bin", "Bin", |r| r.bin.clone(), |a, b| a.bin.cmp(&b.bin))
                .width(116.)
                .editable(|r, s| {
                    if s.trim().is_empty() || s.trim().chars().count() > 12 {
                        return Err("Use a bin of 1 to 12 characters".into());
                    }
                    r.bin = s.trim().into();
                    Ok(())
                }),
            C::new(
                "qty",
                "In stock",
                |r| r.quantity.to_string(),
                |a, b| a.quantity.cmp(&b.quantity),
            )
            .numeric()
            .width(132.)
            .editable(|r, s| {
                r.quantity = s
                    .trim()
                    .parse()
                    .ok()
                    .filter(|n| *n <= 99999)
                    .ok_or("Enter a quantity from 0 to 99999")?;
                Ok(())
            }),
            C::new(
                "state",
                "Supply",
                |r| {
                    if r.quantity < r.reorder {
                        "Reorder".into()
                    } else {
                        "In stock".into()
                    }
                },
                |a, b| (a.quantity < a.reorder).cmp(&(b.quantity < b.reorder)),
            )
            .width(120.),
        ],
    )
    .unwrap();
    Grid::new("stock", data).with_renderer(|r, id, k| {
        if id == "state" && r.quantity < r.reorder {
            Some(Cell::text("Reorder").color(k.c.warning.fg))
        } else {
            None
        }
    })
}
