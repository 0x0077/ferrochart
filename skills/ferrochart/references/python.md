# Python and Jupyter

Use the Python binding's snake_case methods. Do not translate a JavaScript
example mechanically: Python accepts DataFrames or dictionaries of NumPy
arrays, and native marker events carry IDs rather than application objects.

## Install and render

```bash
pip install ferrochart
# For interactive notebook output:
pip install "ferrochart[jupyter]"
```

This complete example writes a PNG without opening a window:

```python
import numpy as np
import ferrochart as fc

chart = fc.Chart(theme="dark", width=640, height=400)
candles = chart.add_series("candlestick")
candles.set_data({
    "time": np.array([1735689600000, 1735689660000, 1735689720000], dtype=np.int64),
    "open": np.array([100.0, 102.0, 101.0]),
    "high": np.array([103.0, 104.0, 105.0]),
    "low": np.array([99.0, 100.0, 100.0]),
    "close": np.array([102.0, 101.0, 104.0]),
    "volume": np.array([10.0, 12.0, 15.0]),
})
chart.add_volume_series(candles)
chart.to_png("chart.png")
```

For a native window, call `chart.show()` on the main thread. It blocks until
the window closes and can be called again. In Jupyter, use `chart` as the
last expression in a cell, or use `chart.widget()` in an ipywidgets layout.
Without the Jupyter extra, the notebook representation is a PNG.

## Data and call forms

| Task | Python call / data shape |
|---|---|
| OHLC | `candles.set_data(df)` with `time`, `open`, `high`, `low`, `close`, optional `volume` |
| Line, area, baseline, histogram, points | `series.set_data(df)` with `time`, `value`, optional `color` |
| Live bar | `candles.update_last(t, open=o, high=h, low=l, close=c, volume=v)` |
| Batch append | `candles.append(new_bars)` |
| Overlay indicator | `chart.add_indicator(candles, "ema", n=20)` |
| Separate indicator pane | `chart.add_indicator(candles, "rsi", n=14)` |
| Series style | `candles.apply_options(down_color="#e91e63")` |
| Logarithmic price scale | `chart.apply_price_scale_options(mode="logarithmic")` |
| Event callback | `chart.on("crosshair_move", callback)` |
| Snapshot | `chart.to_png("chart.png")` |

Times are integer UTC milliseconds or a `datetime64` column; naive datetimes
are UTC. A pandas `DatetimeIndex` supplies time if no `time` column exists.
Updating at the same timestamp replaces the last bar; a later timestamp adds
one. Indicators follow their input series. Unknown option or parameter names
raise `ValueError`.

## App-style charts: version boundary

The following require **ferrochart >= 0.6.0**: chart-level `appearance`,
`interaction`, `crosshair_style`, `preset="sparkline"`, dictionary-valued
`theme`, `Chart.apply_options(**options)` and `Chart.options()`. Check the
installed package version before suggesting them; a package installed from
PyPI may not yet provide the version described by the repository docs.
Do not assume JavaScript's flat `priceAxis` option is a Python keyword.
Use the installed Python API for the precise nested option shape.

## Lifetime and events

Do not introduce the JavaScript `destroy()` method into Python examples.
The documented window lifecycle is `show()` returning when the window closes;
the chart remains usable for subsequent output. Callbacks run on the main
thread while the chart is shown.

On Linux and Windows, `chart.show(block=False)` can open a background window.
Callbacks then run between main-thread Python statements or when
`ferrochart.process_events()` is called. The first `show` call fixes the
process's window mode; do not switch between modes later.

For native CJK labels, pass fallback font paths or bytes using
`fc.Chart(fonts=["NotoSansSC-Regular.otf"])`. The notebook widget uses browser
fonts instead.

Source: [Python guide](https://ferrochart.com/docs/python),
[release notes](https://github.com/0x0077/ferrochart/blob/main/CHANGELOG.md).
