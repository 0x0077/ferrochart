# Web and TypeScript reference

Use the native entry point `@ferrochart/core`. Its installed TypeScript declarations
are the authority for available options. The [generated API reference](https://ferrochart.com/docs/api)
provides the complete inventory; this page covers decisions that commonly cause
incorrect integrations.

## Creation, data and ownership

```text
FerroChart.create(canvas: HTMLCanvasElement, options?: ChartCreateOptions): Promise<FerroChart>
chart.addSeries(kind: SeriesKind, options?: SeriesOptions, pane?: number): Series
chart.addCandlestickSeries(options?: SeriesOptions, pane?: number): Series
chart.addVolumeSeries(source: Series, pane?: number | null): Series
chart.addPane(stretch?: number | null): number
series.setData(data: OhlcData | ValueData | OhlcRow[] | ValueRow[]): void
series.update(bar: Bar | ValuePoint): void
chart.fitContent(): void
chart.destroy(): void
```

Give the canvas a CSS width and height before creation. The chart manages the
backing-store size and device pixel ratio. WebGPU or WebGL2 is required;
`renderer: 'auto'` tries them in that order. There is no Canvas2D rendering fallback.

| Data | Columns | Row-array alternative |
|---|---|---|
| Candlestick, OHLC, Heikin-Ashi | `time`, `open`, `high`, `low`, `close`, optional `volume` | `{ time, open, high, low, close, volume? }[]` |
| Line, area, baseline, histogram, points | `time`, `value`, optional histogram `color` | `{ time, value?, color? }[]` |

Times are strictly increasing UTC milliseconds. Columnar times accept
`BigInt64Array`, `Float64Array` or `number[]`; price and volume columns accept
`Float64Array` or `number[]`. Every column has the same length. Row times also
accept `Date` and `bigint`. Prefer columns for large data; rows are converted to
columns first. `NaN` values make gaps in a single-value series.

`update` replaces the final point at the same time or appends at a later time.
Keep one chart and its series alive across feed messages. Use `append` for a batch
strictly after existing data and `prepend` for a batch strictly before it. Volume
must be present in those batches exactly when the existing series has volume.
`setData` replaces the entire dataset.

A pane is a numeric id, not a chart. Series in different panes share the chart's
time axis. `addVolumeSeries(source)` derives volume from an OHLC source; do not
feed it independently. The default is an overlay at the bottom of the main pane.
Use the second argument to place it in a pane returned by `addPane`.

`series.dataAt(index)` returns `BarValues | { value: number } | null` even when the
series kind is known. Check for `null`, then use `'open' in point` or `'value' in
point` before accessing the corresponding fields.

## Appearance

The following are look options accepted by both `create` and `applyOptions`.
Keys omitted from `applyOptions` keep their values. `chart.options()` reads them.

| Option | Shape / use |
|---|---|
| `theme` | `'light'`, `'dark'`, or `{ base?, background?, text?, grid?, axisLine?, up?, down?, upWick?, downWick?, volumeUp?, volumeDown?, crosshair?, crosshairLabelBg?, crosshairLabelText?, line?, fontSize?, axisPadding? }` |
| `priceAxis`, `timeAxis` | Booleans; hidden axes give their space to the plot |
| `grid` | Boolean or `{ horizontal?, vertical? }` |
| `padding` | CSS pixels: number or `{ top?, right?, bottom?, left? }` |
| `interaction` | Boolean or `{ pan?, zoom?, crosshair? }` |
| `crosshairStyle` | `{ vertical?, horizontal?, labels?, dot?: { radius?, color? } | null }` |
| `preset` | `'sparkline'`: no axes/grid, small padding, interaction disabled, vertical crosshair with a dot when crosshair interaction is enabled |

`renderer`, `maxBarSpacing`, `attributionLogo` and `touchScroll` are creation
options, not `applyOptions` keys. Change the latter two with
`setAttributionLogo(boolean)` and `setTouchScroll('chart' | 'page')`.

Series appearance is separate: pass `SeriesOptions` to `addSeries` or use
`series.applyOptions`. `color` is the line/up-candle color, `downColor` the
down-candle color; an area uses `topFill` and `bottomFill`. Use `lineWidth`,
`lineStyle: 'solid' | 'dashed' | 'dotted'`, `lastValueVisible` and
`priceLineVisible` for line details. A `null` series color restores the theme.

Accepted colors: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()` and
`transparent`. Named colors such as `red`, `hsl()` and percentage channels are
not accepted. See [styling](https://ferrochart.com/docs/styling) for exact forms.

## Indicators, annotations and events

```text
chart.addIndicator(source: Series, name: string, params?: Record<string, number | string>, placement?: Placement): Indicator
indicator.outputs(): Series[]
indicator.remove(): void
series.setMarkers(markers: Marker[]): void
series.createPriceLine(options: PriceLineOptions): PriceLine
```

Use `addIndicator(source, 'sma', { n: 20 })` for a moving average. Parameters are
specific to the indicator: unknown keys throw. Outputs are normal series and
follow source updates automatically. Placement is `'default'`, `'overlay'`,
`'newPane'`, `'volume'` or a pane id. Use the
[indicator parameter tables](https://ferrochart.com/docs/indicators) instead of
inventing names such as `period`.

For [markers and price lines](https://ferrochart.com/docs/markers), `setMarkers`
replaces all markers; `'atPrice'` requires `price`, which other positions forbid.
For [drawing tools](https://ferrochart.com/docs/drawings), use `chart.drawings`:
`startTool(kind)` arms an interactive tool; `add({ kind, anchors, ... })` creates
one programmatically. Read the tool's anchor requirements first.

For crosshair UI use `chart.on('crosshairMove', handler)` and check `point` for
absence before accessing it. Events are delivered after the producing frame.
The callback receives FerroChart event data, not a lightweight-charts event.
Read the [web guide](https://ferrochart.com/docs/web) and installed declarations
for callback types.

## Framework lifecycle

React and Vue use the same package; no wrapper is required. Create the chart
only after its canvas is mounted (`useEffect` in React, `onMounted` in Vue).
Initialize it only on the client in applications with server-side rendering.
Keep the chart and series in refs or component-owned variables so subsequent
feed updates call `update` without recreating the GPU device.

Creation is asynchronous. If the component unmounts before creation resolves,
destroy the newly resolved chart instead of attaching it to a dead component.
On ordinary unmount, stop the component's feed subscriptions and call
`chart.destroy()`. React's development setup/cleanup cycle also needs this
ownership discipline. See the [framework guide](https://ferrochart.com/docs/frameworks)
for mounting examples.

## Pools, export and synchronization

See the [complete recipes](recipes.md) for runnable examples.

- Before using a pool as the first entry point, load WebAssembly with
  `import init from '@ferrochart/core'; await init();`.
  `await FerroChart.createPool({ renderer? })` creates one shared GPU device;
  `await pool.create(canvas, options?)` creates each chart. The pool selects the
  renderer. On WebGL2, pooled canvases receive a 2D context, so do not obtain
  another context on them first. `pool.destroy()` destroys all its charts.
- `await chart.toBlob()` exports PNG. Pass `'image/webp'` or `'image/jpeg'` and
  optional quality for those formats. `toImageBitmap()` returns an
  `ImageBitmap`. The image includes the canvas, not HTML overlays or the logo.
- Construct `new SyncGroup()` after the WebAssembly module has initialized
  through chart creation; alternatively initialize the module first. Join each
  chart with `chart.joinSync(group, options?)`. Defaults share crosshair and
  visible range, not drawings. Options are `crosshair`, `visibleRange`,
  `drawings`. Synchronization uses time, not matching bar indices.

## Migrating an existing integration

Native FerroChart uses a canvas, asynchronous `FerroChart.create`, UTC
milliseconds, `chart.fitContent()` and `chart.destroy()`. Do not mix in
`createChart`, `chart.timeScale().fitContent()` or `chart.remove()` from another
API. Native candle colors are `color` and `downColor`, not `upColor`.

If the task explicitly calls for compatibility, use the separate
`@ferrochart/core/lightweight-charts` entry and read the
[migration guide](https://ferrochart.com/docs/migrate). Its supported subset,
time inputs and lifecycle differ from the native API.
