use rune_extras::*;

#[derive(Clone)]
pub struct Order {
    pub id: String,
    pub client: String,
    pub product: String,
    pub stock: String,
    pub copies: u32,
}

impl Order {
    pub fn matches(&self, query: &Query) -> bool {
        let number = self.copies.to_string();
        query.matches(|field| match field {
            "Customer" => Some(&self.client),
            "Print job" => Some(&self.product),
            "Stock" => Some(&self.stock),
            "Copies" => Some(&number),
            _ => None,
        })
    }
}

fn grid(records: Vec<Order>) -> Grid<Order> {
    let cols = vec![
        Column::<Order>::new("id", "Order", |o| o.id.clone(), |a, b| a.id.cmp(&b.id)).width(116.),
        Column::new(
            "client",
            "Customer",
            |o: &Order| o.client.clone(),
            |a, b| a.client.cmp(&b.client),
        ),
        Column::new(
            "job",
            "Print job",
            |o: &Order| o.product.clone(),
            |a, b| a.product.cmp(&b.product),
        ),
        Column::new(
            "stock",
            "Stock",
            |o: &Order| o.stock.clone(),
            |a, b| a.stock.cmp(&b.stock),
        ),
        Column::new(
            "copies",
            "Copies",
            |o: &Order| o.copies.to_string(),
            |a, b| a.copies.cmp(&b.copies),
        )
        .numeric()
        .width(136.)
        .editable(|o, value| {
            o.copies = value
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=50000).contains(n))
                .ok_or("Enter 1 to 50000 copies")?;
            Ok(())
        }),
    ];
    Grid::new("orders", Data::new(records, |o| &o.id, cols).unwrap())
}

pub struct Queue {
    pub orders: Grid<Order>,
    pub query: QueryBuilder,
    pub new_job: Form,
    pub filtered: bool,
}

impl Queue {
    pub fn new() -> Self {
        let jobs: Vec<_> = [
            ("P-218", "Green Room", "Concert poster", "Matte", 80),
            ("P-219", "Bay Bakery", "Loyalty cards", "Silk", 1200),
            ("P-220", "Kindred", "Gift tags", "Kraft", 500),
            ("P-221", "Redwood", "Lookbook", "Matte", 500),
            ("P-222", "Bay Bakery", "Cake labels", "Silk", 250),
            ("P-223", "Hill Street", "Invitations", "Linen", 90),
            ("P-224", "Oakland Books", "Bookmarks", "Matte", 2000),
            ("P-225", "Fika", "Sleeves", "Kraft", 100),
        ]
        .into_iter()
        .map(|(id, client, product, stock, copies)| Order {
            id: id.into(),
            client: client.into(),
            product: product.into(),
            stock: stock.into(),
            copies,
        })
        .collect();
        let query = QueryBuilder::new(
            "rules",
            vec!["Customer", "Stock", "Print job", "Copies"],
            Query::group(
                true,
                vec![
                    Query::rule("Copies", Op::Greater, "400"),
                    Query::group(
                        false,
                        vec![
                            Query::rule("Stock", Op::Equals, "Matte"),
                            Query::rule("Stock", Op::Equals, "Silk"),
                        ],
                    ),
                ],
            ),
        );
        Self {
            orders: grid(jobs),
            filtered: false,
            query,
            new_job: Self::ticket(),
        }
    }

    fn ticket() -> Form {
        FormBuilder::default()
            .field(Field::text("client", "Customer", "", true))
            .field(Field::text("job", "Print job", "", true))
            .field(Field::text("stock", "Stock", "Matte", true))
            .field(Field::number("copies", "Copies", 100, 1, 50000))
            .build("ticket")
            .unwrap()
    }

    pub fn matches(&self) -> impl Iterator<Item = &Order> {
        self.orders
            .data()
            .records()
            .iter()
            .filter(|o| o.matches(self.query.query()))
    }

    pub fn apply_rules(&mut self) {
        let query = self.query.query().clone();
        self.orders.search("");
        self.orders.set_filter(move |o| o.matches(&query));
        self.filtered = true;
    }

    pub fn reveal_all(&mut self) {
        self.orders.clear_filter();
        self.orders.search("");
        self.filtered = false;
    }

    // Queue the last saved ticket. Preserve existing edits and column layout, reveal all rows.
    pub fn enqueue(&mut self) {
        if self.new_job.submissions == 0 {
            return;
        }
        let v = self.new_job.values();
        let (Value::Text(client), Value::Text(product), Value::Text(stock), Value::Number(copies)) =
            (&v["client"], &v["job"], &v["stock"], &v["copies"])
        else {
            unreachable!()
        };
        let id = format!("P-{}", 218 + self.orders.data().total());
        self.orders
            .insert(Order {
                id,
                client: client.clone(),
                product: product.clone(),
                stock: stock.clone(),
                copies: *copies as u32,
            })
            .expect("Consecutive order IDs are unique");
        self.reveal_all();
        self.new_job = Self::ticket();
    }
}
