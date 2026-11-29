# Browser recipes

These are independent TypeScript modules for a browser application with
`@ferrochart/core` installed and a module-aware bundler. Run after the document's
body exists. The examples retain their charts for interaction; call the named
cleanup function when removing each example from the page.

For candles, volume, indicators and live updates, start with the example in
[the skill](../SKILL.md). The [cookbook](https://ferrochart.com/docs/cookbook)
and [quote-card example](https://ferrochart.com/charts/price/quote-card) cover additional tasks.

## Quote card and PNG export

The price/title belongs to the application's HTML. The chart's padding leaves
space within its own plot; it does not render the HTML heading. Its PNG contains
only the canvas.

```ts
import { FerroChart } from '@ferrochart/core';

const card = document.createElement('section');
const title = document.createElement('h2');
title.textContent = 'Example price';
const canvas = document.createElement('canvas');
canvas.style.cssText = 'display: block; width: 100%; height: 220px';
card.append(title, canvas);
document.body.append(card);

const chart = await FerroChart.create(canvas, {
  theme: { base: 'dark', background: '#101827', text: '#cbd5e1' },
  priceAxis: false,
  timeAxis: false,
  grid: false,
  padding: { top: 20, right: 16, bottom: 16, left: 16 },
  interaction: { pan: false, zoom: false, crosshair: true },
  crosshairStyle: { horizontal: false, labels: false, dot: { radius: 4 } },
});
const price = chart.addSeries('area', {
  color: '#38bdf8',
  topFill: 'rgba(56, 189, 248, 0.35)',
  bottomFill: 'rgba(56, 189, 248, 0)',
  lineWidth: 2,
  lastValueVisible: false,
  priceLineVisible: false,
});
const start = Date.UTC(2024, 0, 1);
const values = [100, 102, 101, 105, 104, 107, 106, 110];
price.setData({
  time: values.map((_, i) => start + i * 60_000),
  value: values,
});
chart.fitContent();
const png = await chart.toBlob();
console.log('PNG bytes:', png.size);

function disposeQuoteCard() {
  chart.destroy();
  card.remove();
}
```

Use `chart.applyOptions({ theme: 'light' })` when the app changes theme. Colors
set explicitly on a series stay fixed; omit them or reset them to `null` if they
should follow the new theme. Read [styling](https://ferrochart.com/docs/styling)
for appearance options and image formats.

## Pooled sparklines with synchronized crosshairs

Share one GPU device across table-cell charts. The sparkline preset disables
interaction, so this example explicitly enables the crosshair. It shares the
crosshair only: a hover on one chart maps to the same time on the other.

```ts
import init, { FerroChart, SyncGroup } from '@ferrochart/core';

const container = document.createElement('section');
document.body.append(container);
await init();
const pool = await FerroChart.createPool();
const charts: FerroChart[] = [];
const rows = [
  [10, 11, 10.5, 12, 11.5, 13],
  [24, 23, 25, 26, 25.5, 27],
];
const start = Date.UTC(2024, 0, 1);
for (const values of rows) {
  const canvas = document.createElement('canvas');
  canvas.style.cssText = 'display: block; width: 360px; height: 96px';
  container.append(canvas);
  const chart = await pool.create(canvas, {
    preset: 'sparkline',
    theme: 'dark',
    interaction: { crosshair: true },
  });
  chart.addSeries('line', {
    color: '#34d399',
    lastValueVisible: false,
    priceLineVisible: false,
  }).setData({
    time: values.map((_, i) => start + i * 60_000),
    value: values,
  });
  chart.fitContent();
  charts.push(chart);
}
const group = new SyncGroup();
for (const chart of charts) {
  chart.joinSync(group, { crosshair: true, visibleRange: false });
}

function disposeSparklines() {
  pool.destroy();
  group.free();
  container.remove();
}
```

For independent full-size charts, create them with `FerroChart.create` and join
the same group. Omit `visibleRange: false` to share panning and zooming too.
Call `leaveSync()` to detach a live chart. Read
[synchronization](https://ferrochart.com/docs/sync) before sharing drawings or
connecting charts from different WebAssembly instances.
