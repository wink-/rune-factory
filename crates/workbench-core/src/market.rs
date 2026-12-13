//! Deterministic paper portfolio. All monetary values are cents until chart projection.
#[derive(Clone, Debug)]
pub struct Holding {
    pub symbol: &'static str,
    pub company: &'static str,
    pub shares: i64,
    pub basis: i64,
    pub price: i64,
    pub open: i64,
}
impl Holding {
    pub fn value(&self) -> i64 {
        self.price * self.shares
    }
    pub fn change(&self) -> i64 {
        (self.price - self.open) * self.shares
    }
    pub fn gain(&self) -> i64 {
        (self.price - self.basis) * self.shares
    }
}
pub fn money(n: i64) -> String {
    let cents = n.unsigned_abs();
    let digits = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',')
        }
        grouped.push(c);
    }
    format!(
        "{}${}.{:02}",
        if n < 0 { "−" } else { "" },
        grouped,
        cents % 100
    )
}
pub struct Portfolio {
    pub tick: usize,
    pub holdings: Vec<Holding>,
    pub history: Vec<i64>,
}
impl Default for Portfolio {
    fn default() -> Self {
        let holdings = [
            ("ORBT", "Orbit Labs", 60, 12102, 14368),
            ("COVE", "Cove Health", 34, 18720, 18320),
            ("ALTO", "Alto Robotics", 90, 7440, 8160),
            ("RILL", "Rill Energy", 110, 5260, 4710),
            ("MINT", "Mint Systems", 78, 10120, 12820),
            ("PLUM", "Plum Freight", 55, 9980, 9206),
            ("BIRK", "Birk Materials", 36, 11820, 14355),
            ("LOOP", "Loop Audio", 125, 1924, 2467),
        ]
        .into_iter()
        .map(|(symbol, company, shares, basis, open)| Holding {
            symbol,
            company,
            shares,
            basis,
            open,
            price: open,
        })
        .collect();
        let mut p = Self {
            holdings,
            tick: 0,
            history: vec![],
        };
        p.history.push(p.value());
        for _ in 0..60 {
            p.step()
        }
        p
    }
}
impl Portfolio {
    pub fn value(&self) -> i64 {
        self.holdings.iter().map(Holding::value).sum()
    }
    pub fn today(&self) -> i64 {
        self.holdings.iter().map(Holding::change).sum()
    }
    pub fn gain(&self) -> i64 {
        self.holdings.iter().map(Holding::gain).sum()
    }
    pub fn step(&mut self) {
        self.tick += 1;
        for (i, h) in self.holdings.iter_mut().enumerate() {
            let t = (self.tick % 1024) as i64;
            let j = i as i64 + 1;
            let delta = ((t * 31 + j * 71 + t * j * 23 + t * t * 9) % 101) - 50
                + if i % 3 == 0 { -5 } else { 4 };
            h.price = (h.price + delta).clamp(100, 5_000_000);
        }
        self.history.push(self.value());
        if self.history.len() > 120 {
            self.history.remove(0);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_totals_and_bounded_stream() {
        let mut p = Portfolio::default();
        let open = p.history[0];
        for _ in 0..200 {
            p.step();
            assert_eq!(p.value() - open, p.today());
        }
        assert_eq!(p.history.len(), 120);
        assert_eq!(money(-104500), "−$1,045.00");
        assert_eq!(money(1), "$0.01");
        assert_eq!(p.history.last(), Some(&p.value()));
    }
}
