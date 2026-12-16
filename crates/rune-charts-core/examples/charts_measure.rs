#![forbid(unsafe_code)]
use rune_charts_core::envelope;
use std::{hint::black_box, time::Instant};
fn main() {
    let mut input: Vec<_> = (0..1_000_000)
        .map(|i| (i as f64 / 31.).sin() + (i as f64 / 137.).cos())
        .collect();
    let mut samples = Vec::new();
    let mut size = 0;
    for i in 0..61 {
        input[999999] = i as f64;
        let start = Instant::now();
        let out = envelope(black_box(&input), 1200);
        let ms = start.elapsed().as_secs_f64() * 1000.;
        assert_eq!(out.last(), Some(&999999));
        size = black_box(out.len());
        if i > 0 {
            samples.push(ms)
        }
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "{{\"source\":1000000,\"pixels\":1200,\"retained\":{size},\"runs\":60,\"medianMs\":{:.3},\"p95Ms\":{:.3}}}",
        samples[29], samples[56]
    );
}
