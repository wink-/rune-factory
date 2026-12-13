# Rune Charts

Use these workspace crates with the Rune revision and patches in the [UI manifest](../Cargo.toml). They are separate from the Rune Extras CLI catalog.

| Dependency | When to use it |
| --- | --- |
| [rune-charts-core](../../crates/rune-charts-core/src/lib.rs) | Domain data, ordered sample reduction and viewport navigation without a window or renderer |
| [rune-charts](src/lib.rs) | One Rune canvas, a cell sparkline or a custom host with its own controls |
| [rune-dashboard](../rune-dashboard/src/lib.rs) | A pair of resizable plots with readouts, legends, zoom, pan, keyboard commands and a narrow layout |
| [rune-grid](../rune-grid/README.md) with the `dashboard` feature | Link a dashboard to a remote table. The default grid builds independently. |

## Draw one series

```rust
use rune_charts::{Chart, Datum, Gesture, Kind, Viewport, color, rune::El};

struct State {
    points: Vec<Datum>,
    viewport: Viewport,
}

fn plot(state: &State) -> El {
    Chart {
        kind: Kind::Line,
        data: &state.points,
        viewport: &state.viewport,
        selected: &[],
        dark: false,
        accent: color(0, false),
        grid: color(6, false).alpha(0.2),
        width: 600.,
        height: 160.,
    }
    .paint()
    .interactive("Throughput", |s: &mut State, gesture| {
        if let Gesture::Hover(index) = gesture {
            s.viewport.focus = index;
        }
    })
}
```

Supply `Datum::new(key, value)` for a single measure. Keep the source key distinct from the optional display label. `Painting::hit_test` uses view-box coordinates and returns source indices. `interactive` maps rendered bounds back to the same space. Handle start, sweep, finish and cancel when adding range selection. In a custom host, pair each plot with a textual readout and keyboard actions. The [dashboard view](../rune-dashboard/src/view.rs) shows the complete wiring.

| Kinds | Data semantics |
| --- | --- |
| Line, area, sparkline | Ordered, evenly spaced observations. Dense series retain first, last and both extremes in each pixel bucket. The cell helper accepts a slice of floating-point values. |
| Bar, grouped, stacked, volume, waterfall | Use `other` for the second value, with matching units for a shared axis. Positive and negative stacks grow separately. Waterfalls include the balance before the visible range. |
| Scatter, bubble | `other` is horizontal, `value` vertical. Bubble size varies with record count. |
| Histogram | Supply inclusive lower and upper keys in `key` and `end`, with frequency in `value`. |
| Candlestick | Supply `open`, `high`, `low`, closing `value` and volume in `other`. |
| Donut, pie, treemap, radar, gauge, funnel | Use nonnegative measures and meaningful totals. Gauges use the maximum visible value. Order funnel stages before painting. |
| Heatmap | A sequence of cells colored by value in row order. Supply the category label for each cell. |

## Connect a dashboard

Keep a `Dashboard` in app state. Restore a `Layout`, including a title and field names for each panel. Feed it a `Data` value via `replace`. Route the view's actions to `handle`. The resulting configure and filter intents go to the host. Filter bounds are inclusive indices in the current generation. Reject stale generations and translate marks back to query keys. The [browser adapter](../../templates/dispatch/web/analytics.js) and [Laravel Rust projections](../../templates/dispatch/rune-laravel/src/analytics.rs) show the full request path.

See the [six examples](../../templates/dispatch/APPS.md#use-the-charts) and [measurements](../../benchmarks/charts/README.md). The native tests exercise geometry, hit testing and an offline grid runtime. Browser tests cover the form editor, preferences, live updates and drill-through.
