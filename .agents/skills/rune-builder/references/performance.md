# Measuring component behavior

Match data shape, size and mutation frequency to the intended application. Use empty, singleton and representative large inputs where relevant. Keep data generation outside timed sections. Report build profile, hardware or host, sample count, statistic and scope.

In Rune Factory run `cargo run --locked --release -p rune-extras-core --example extras_measure` with Rustup first on PATH. This measures indexing, a numeric sort and sixty changing search strings including resets at three sizes. Inspect the CSV. Treat timings as observations on that host. Avoid portable millisecond pass thresholds.

A virtual grid can still allocate or sort the whole dataset during each keystroke. Cache searchable values, retain sorted row indices and refresh affected entries after edits. Measure rendering separately. For virtual rows, inspect the number of mounted cells and use Runtime to reach the last row. A single headless PNG includes startup work and cannot establish interactive frame rates.

For [charts](charts.md), measure reduction separately from feedback after pointer input. In Factory the release example in `rune-charts-core` checks a million samples. The browser dashboard benchmark checks real hovered marks with the grid visible. Record the actual renderer for each measurement.

For large or remote results test cancellation and late replies when applicable. Recheck correctness and keyboard focus after optimizations. Record untested scales and renderer differences.

For WASM, use the [browser checks](browser.md) to distinguish renderer startup, input latency, transfer size and server query time. For remote data, benchmark the time until a correct page is drawn and include the number of database rows and loaded rows separately.

For remote grids, end the sort timer on a Rune draw that matches the requested direction and correct leading record. A completed fetch or a busy indicator can arrive earlier. Compare WASM linear memory before and after scrolling even if the mounted cell count stays flat. Keep CPU readiness and GPU takeover separate when measuring fallback. In Factory the repeatable workload is `scripts/browser/suite-check.mjs`, run through the local Dispatch gate.
