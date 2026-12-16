#![forbid(unsafe_code)]
use rune_extras_core::{Column, Data};
use std::{hint::black_box, time::Instant};
fn main() {
    println!("rows,index_us,sort_us,search_median_us,search_p95_us");
    for n in [1_000usize, 10_000, 100_000] {
        let rows: Vec<_> = (0..n)
            .map(|i| (format!("Record {i:06}"), (i * 8191) % n))
            .collect();
        let start = Instant::now();
        let mut d = Data::new(
            rows,
            |r| &r.0,
            vec![
                Column::<(String, usize)>::new("id", "ID", |r| r.0.clone(), |a, b| a.0.cmp(&b.0)),
                Column::<(String, usize)>::new(
                    "n",
                    "Count",
                    |r| r.1.to_string(),
                    |a, b| a.1.cmp(&b.1),
                )
                .numeric(),
            ],
        )
        .unwrap();
        let index = start.elapsed().as_micros();
        let start = Instant::now();
        d.sort("n", false).unwrap();
        let sort = start.elapsed().as_micros();
        assert_eq!(d.row(0).1, 0);
        let mut times = Vec::new();
        for q in ["7", "73", "731", "Record", "nothing", ""]
            .into_iter()
            .cycle()
            .take(60)
        {
            let start = Instant::now();
            d.search(black_box(q));
            black_box(d.len());
            times.push(start.elapsed().as_micros());
        }
        assert_eq!(d.len(), n);
        times.sort_unstable();
        println!("{n},{index},{sort},{},{}", times[30], times[56]);
    }
}
