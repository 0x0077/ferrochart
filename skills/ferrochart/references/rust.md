# Rust desktop

Use `ferrochart-core` to own chart state and `ferrochart-winit` when the
application needs a window and event loop. This is not the browser API:
series are IDs and data is supplied through the chart.

## Minimal window

`Cargo.toml`:

```toml
[package]
name = "chart-example"
version = "0.1.0"
edition = "2021"

[dependencies]
ferrochart-core = "0.7"
ferrochart-winit = "0.7"
```

`src/main.rs`:

```rust
use ferrochart_core::data::OhlcColumns;
use ferrochart_core::{Chart, ChartOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut chart = Chart::new(ChartOptions::default());
    let candles = chart.add_candlestick()?;
    chart.add_volume(candles)?;
    chart.set_data(candles, OhlcColumns {
        time: vec![1735689600000, 1735689660000, 1735689720000],
        open: vec![100.0, 102.0, 101.0],
        high: vec![103.0, 104.0, 105.0],
        low: vec![99.0, 100.0, 100.0],
        close: vec![102.0, 101.0, 104.0],
        volume: Some(vec![10.0, 12.0, 15.0]),
    })?;
    ferrochart_winit::show(chart)?;
    Ok(())
}
```

Run with `cargo run --release`. Times are UTC milliseconds; all columns
represent the same bars. `show` owns the chart for the window session and
returns when the window closes. Rust ownership manages resources; do not add
a JavaScript-style `destroy()` call.

## Extend the window

| Need | Documented entry point |
|---|---|
| Custom title, size, callbacks | `ferrochart_winit::run(WindowOptions, chart, app)` |
| Live feed | Implement `ChartApp::update(&mut self, chart: &mut Chart, now_ms: f64) -> Option<f64>` |
| Last-bar update | `chart.update_last(series_id, bar_update)` |
| Crosshair, range, history events | `ChartApp::on_event` |
| Render timing | `ChartApp::on_frame` |
| Existing window/event loop | `InputConverter`, `Chart::build_frame`, `WgpuRenderer::render` |

`update` returns the next desired callback time on the same millisecond clock
as `now_ms`, or `None`. It is an event-loop clock, not a substitute for bar
UTC timestamps. Handle errors from `update_last`; do not recreate the chart
for every feed update.

For named indicators, add `ferrochart-indicators = "0.7"` to dependencies and
import `ferrochart_indicators::named::ChartExt`. Before handing the chart to
the window, use `chart.add_indicator_by_name(candles, "ema", &[("n", 20.into())])?`.

For CJK or other scripts, configure `WindowOptions.fonts` with font bytes.
The renderer does not scan system fonts. Reuse `WindowOptions::default()`
for fields not being changed.

Use [the Desktop guide](https://ferrochart.com/docs/desktop) for complete
callback wiring and [the Rust API index](https://ferrochart.com/docs/rust-api)
for crate documentation. For custom rendering, consult
[rendering](https://ferrochart.com/docs/rendering) before taking ownership of
the event loop or GPU surface.
