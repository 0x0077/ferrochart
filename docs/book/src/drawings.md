# Drawing tools

Drawings are objects placed on the chart by the user or by code: trend lines,
rectangles, Fibonacci tools, positions, patterns, text and more. Each drawing
has anchors in data space (time and price), so it stays attached to the bars
when the chart is panned, zoomed or resized. FerroChart handles creation,
selection, dragging, deletion and undo/redo itself; your page only arms a tool
and, if it wants, reacts to the drawing events.

## The Drawings object

All drawing methods are on `chart.drawings`:

```ts
const drawings = chart.drawings;

drawings.startTool('trend_line');   // the next clicks draw a trend line
const id = drawings.add({           // or add one from code
  kind: 'horizontal_line',
  anchors: [{ time: Date.UTC(2024, 0, 2), price: 101.5 }],
});
drawings.setStyle(id, { line: '#ef5350', lineWidth: 2 });
drawings.undo();
```

Drawings are identified by numeric ids. Ids are never reused within a chart;
an undo that brings a drawing back restores its old id.

| Method / property | What it does |
|---|---|
| `kinds()` | Kinds that `add` and `startTool` accept (the 29 built-in ones plus registered ones) |
| `startTool(kind)` / `cancelTool()` / `activeTool` | Interactive creation |
| `add(data, pane?)` | Adds a drawing; returns its id |
| `get(id)` | The drawing's `DrawingData` (kind, anchors, style, params), `null` for an unknown id |
| `ids()` | All ids, bottom to top |
| `paneOf(id)` | The pane id of a drawing |
| `setAnchors(id, anchors)` | Moves the anchors |
| `setStyle(id, style)` | Changes some style keys |
| `setParam(id, key, value)` | Sets a tool parameter (`text`, `levels`, `quantity`, `currency`) |
| `select(id)` / `selected` | Selection |
| `setVisible(id, visible)` / `isVisible(id)` | Show or hide |
| `setLocked(id, locked)` / `isLocked(id)` | Lock against dragging |
| `bringToFront(id)` / `sendToBack(id)` | Z order |
| `remove(id)` | Removes a drawing |
| `undo()` / `redo()` / `canUndo` / `canRedo` / `clearHistory()` | History |
| `register(kind, tool)` | Adds a drawing tool written in JavaScript |

Methods that take an id throw for an unknown id (except `get`, `paneOf`,
`isVisible` and `isLocked`, which return `null` or `undefined`). Drawings are
saved and restored with the chart state (see [Saving state](state.md)).

## Built-in kinds

Kind names are snake_case strings.

**Lines**

| Kind | Anchors | Notes |
|---|---|---|
| `trend_line` | 2 | Segment between the anchors |
| `ray` | 2 | From the first anchor through the second to the plot edge |
| `extended_line` | 2 | Through both anchors, to both plot edges |
| `horizontal_line` | 1 | Across the plot at the anchor's price, with a price label at the right edge |
| `horizontal_ray` | 1 | From the anchor to the right edge, with a price label |
| `vertical_line` | 1 | Across the plot at the anchor's time |
| `arrow` | 2 | Segment with an arrow head at the second anchor |

**Shapes and text**

| Kind | Anchors | Notes |
|---|---|---|
| `parallel_channel` | 3 | Line through the first two anchors and a parallel copy through the third; filled, with a dashed middle line |
| `rectangle` | 2 | Opposite corners; filled |
| `ellipse` | 2 | Inscribed in the rectangle of the two anchors; filled |
| `text` | 1 | Text starting at the anchor. Parameter `text` (default `'Text'`). Drawn on a `fill`-colored background when the fill is not transparent |
| `callout` | 2 | A text box at the second anchor with a leader line to the first. Parameter `text` (default `'Callout'`). The box is filled with the line color, the text is white |
| `path` | 2 or more | Polyline; one click per point, finished with a double click or Enter |
| `brush` | 2 or more | Freehand line: press, drag and release. No handles; it is moved as a whole |

**Measurements and positions**

| Kind | Anchors | Notes |
|---|---|---|
| `price_range` | 2 | Shaded range with the price change and percent change from the first anchor to the second |
| `date_range` | 2 | Shaded range with the number of bars and the duration |
| `long_position` | 3 (2 clicks) | Entry (first anchor), target (second) and stop (third). The stop mirrors the target around the entry when created. Profit and loss areas, labels with prices and percentages, and the reward/risk ratio. Parameters `quantity` and `currency` (see [Chart trading](#chart-trading)) |
| `short_position` | 3 (2 clicks) | As `long_position`, with percentages for a short trade |

**Fibonacci and Gann**

| Kind | Anchors | Notes |
|---|---|---|
| `fib_retracement` | 2 | A level line at `p2 + (p1 − p2) · level` for each level, labelled `level (price)`, with alternating shaded bands. Parameter `levels` (default `[0, 0.236, 0.382, 0.5, 0.618, 0.786, 1]`) |
| `fib_extension` | 3 | Levels at `p3 + (p2 − p1) · level`, drawn from the third anchor. Parameter `levels` (default `[0, 0.382, 0.618, 1, 1.272, 1.618, 2, 2.618]`) |
| `fib_time_zones` | 2 | Vertical lines at bar `i1 + (i2 − i1) · F` for the Fibonacci numbers F = 0, 1, 2, 3, 5, 8, … |
| `gann_fan` | 2 | Rays from the first anchor with slopes 1/8 … 8 times that of the line to the second anchor, labelled `1x8` … `8x1` |
| `pitchfork` | 3 | Andrews' pitchfork: median line from the first anchor through the midpoint of the other two, with parallel tines through them; filled between the tines |
| `schiff_pitchfork` | 3 | As `pitchfork`, with the origin moved halfway towards the second anchor in price |
| `modified_schiff_pitchfork` | 3 | As `pitchfork`, with the origin at the midpoint of the first two anchors |

**Patterns and waves**

| Kind | Anchors | Notes |
|---|---|---|
| `xabcd_pattern` | 5 | Points X, A, B, C, D with the retracement ratios between the legs; the XAB and BCD triangles are filled |
| `head_and_shoulders` | 7 | Labels for left shoulder, head and right shoulder, and the neckline through the third and fifth anchors; filled |
| `elliott_impulse` | 6 | Waves labelled 0 to 5 |
| `elliott_correction` | 4 | Waves labelled 0, A, B, C |

`p1`, `p2`, `p3` are the anchors' prices in order. Labels of patterns and
waves go above peaks and below troughs.

## Creating drawings interactively

```ts
chart.drawings.startTool('rectangle');
```

`startTool(kind)` arms a tool. The cursor becomes a crosshair over the plots,
and the next press on any pane starts a drawing there. An unknown kind
throws. Arming a tool cancels a drawing in progress.

How the drawing is completed depends on the kind:

- **Fixed number of anchors** (most kinds): the first press places the first
  anchor; the next anchor follows the pointer until you click again, and so
  on until the last anchor is placed. One-anchor kinds (`horizontal_line`,
  `horizontal_ray`, `vertical_line`, `text`) are finished by the first press.
  The first two anchors can also be placed by pressing, dragging and
  releasing.
- **Open** (`path`): one click per anchor. A double click or Enter finishes
  it (the duplicate point of the double click is dropped). Finishing needs at
  least two anchors.
- **Freehand** (`brush`): press, drag and release. An anchor is added every
  3 CSS px of movement. A stroke with fewer than two anchors is dropped.

While placing anchors, x snaps to the nearest bar (times past the last bar are
extrapolated), and in magnet crosshair mode y snaps to the nearest open, high,
low or close. Freehand anchors are not snapped.

When a drawing is finished, it is selected, the `drawingCreated` event is
sent, and **the tool is disarmed**: one `startTool` creates one drawing. To
keep drawing the same kind, arm it again in the `drawingCreated` listener (see
the toolbar example below).

| Key | While creating |
|---|---|
| Escape | Cancels the drawing in progress (a `path` with at least two anchors is finished instead), or disarms an armed tool |
| Enter | Finishes a `path` |

`cancelTool()` disarms the tool and drops a drawing in progress, without an
event. `activeTool` is the armed kind, or the kind of the drawing being
created; it is `undefined` otherwise.

No `click` events are sent while a drawing is being created.

## Selecting and editing

Without an armed tool:

- **Pressing a drawing** selects it (`drawingSelected`). Its handles appear:
  one per anchor for most kinds; positions have handles for the entry, target,
  stop and right edge; horizontal and vertical lines have one in the middle of
  the plot; brushes have none.
- **Dragging** the drawing moves it: whole bars horizontally, following the
  pointer vertically. Dragging a handle moves that anchor. A finished drag
  sends `drawingModified`. Escape during a drag puts the drawing back.
- **Pressing empty space** clears the selection.
- The selected drawing's handles are hit first, then the selected drawing,
  then the other drawings from the top.
- Hidden drawings cannot be hit. Rectangles, ellipses and channels are hit on
  their outline, or anywhere inside when their fill is not transparent.

A press on a drawing is not a pan. A press on a locked drawing selects it and
then pans the chart.

### Keyboard

The canvas takes keyboard input when it has focus; it is focused when pressed.

| Key | Effect |
|---|---|
| Delete | Removes the selected drawing (locked ones too) |
| Escape | Cancels creation, disarms the tool, or undoes the current drag |
| Enter | Finishes a `path` being created |
| Ctrl+Z / ⌘+Z | Undo |
| Ctrl+Shift+Z / ⌘+Shift+Z, Ctrl+Y / ⌘+Y | Redo |

Backspace does nothing. To delete with another key, listen on the canvas
yourself:

```ts
canvas.addEventListener('keydown', (e) => {
  const id = chart.drawings.selected;
  if (e.key === 'Backspace' && id != null) chart.drawings.remove(id);
});
```

## Adding drawings from code

```ts
const id = chart.drawings.add({
  kind: 'fib_retracement',
  anchors: [
    { time: Date.UTC(2024, 0, 10), price: 120 },
    { time: Date.UTC(2024, 1, 20), price: 95 },
  ],
  style: { line: '#787b86', fill: 'rgba(120, 123, 134, 0.15)' },
  params: { levels: [0, 0.382, 0.5, 0.618, 1] },
});
```

```ts
interface DrawingData {
  kind: string;
  anchors: { time: number | bigint; price: number }[];
  style?: DrawingStyle;
  params?: Record<string, number | boolean | string | number[]>;
}
```

- `time` is UTC milliseconds (an integer). It need not be the time of a bar.
- `price` is in the units of the pane's first price series and must be finite.
- The number of anchors must match the kind: exactly as in the table for most
  kinds; 2 or 3 for positions (with 2, the stop is added as the mirror of the
  target); 2 to 4096 for `path` and `brush`.
- `pane` defaults to the main pane. Pass a pane id to draw on another pane.
- Missing style keys take the defaults below; parameter keys a kind does not
  use are ignored.

`add` throws, and adds nothing, for an unknown kind, too few or too many
anchors, a non-finite price, an unknown pane, an invalid style or an invalid
parameter. A drawing added from code is not selected.

`get(id)` returns the saved form with every key: `kind`, `anchors`, the full
`style`, and `params` with the kind's parameters (`text` for `text` and
`callout`, `levels` for the Fibonacci retracement and extension, `quantity` and
`currency` for positions that have them). Pass it to `add` to copy a drawing:

```ts
const copy = chart.drawings.get(id);
if (copy) chart.drawings.add(copy, chart.drawings.paneOf(id));
```

`setAnchors(id, anchors)` moves a drawing. It needs the same number of anchors
the drawing has (3 for a finished position).

## Style

```ts
chart.drawings.setStyle(id, { line: '#26a69a', lineWidth: 2, lineDash: 'dashed' });
```

| Key | Type | Default | Used for |
|---|---|---|---|
| `line` | `Color` | `#2962ff` | Lines and outlines; label backgrounds of ranges and positions; callout boxes |
| `lineWidth` | `number` | `1` | CSS px, greater than 0 |
| `lineDash` | `'solid' \| 'dashed' \| 'dotted'` | `'solid'` | Dash pattern of lines |
| `fill` | `Color` | `#2962ff` at 16% opacity | Areas: channels, rectangles, ellipses, ranges, Fibonacci bands, pitchforks, pattern triangles, the text background |
| `text` | `Color` | `#2962ff` | Text and labels without a background |
| `fontSize` | `number` | `12` | CSS px, texts and labels |

`setStyle` changes only the keys you pass. Colors cannot be `null`; use
`'transparent'` for no fill. The profit and loss areas of positions have fixed
green and red colors.

## Parameters

```ts
chart.drawings.setParam(textId, 'text', 'Breakout');
chart.drawings.setParam(fibId, 'levels', [0, 0.5, 1, 1.618]);
```

| Parameter | Kinds | Value |
|---|---|---|
| `text` | `text`, `callout` | A string |
| `levels` | `fib_retracement`, `fib_extension` | Up to 24 finite numbers |
| `quantity` | `long_position`, `short_position` | A finite number above 0; not set by default |
| `currency` | `long_position`, `short_position` | A string of at most 8 bytes (UTF-8), written before amounts; empty by default |

A value of the wrong type throws and leaves the drawing unchanged. Style and
parameter changes send `drawingModified` and can be undone.

## Visibility, locking and order

```ts
chart.drawings.setVisible(id, false);   // hidden drawings are not drawn or hit
chart.drawings.setLocked(id, true);     // can be selected and deleted, not dragged
chart.drawings.bringToFront(id);
chart.drawings.sendToBack(id);
console.log(chart.drawings.isVisible(id), chart.drawings.isLocked(id), chart.drawings.ids());
```

Hiding the selected drawing clears the selection. Locking does not prevent
`setAnchors`, `setStyle` or `remove` from code. Visibility, locking and order
send no events and are not part of the undo history; they are saved with the
chart state.

## Selection

```ts
chart.drawings.select(id);      // selects it and shows its handles
chart.drawings.select(null);    // clears the selection
const sel = chart.drawings.selected; // the selected id, or undefined
```

## Removing

```ts
chart.drawings.remove(id);
for (const d of chart.drawings.ids()) chart.drawings.remove(d); // remove all
```

Removing a pane removes its drawings; if it had any, the undo history is
cleared.

## Undo and redo

These changes are recorded, whether made by the user or by code: adding,
removing, moving (dragging, `setAnchors`), and changing the style or a
parameter. Selection, visibility, locking and z order are not.

```ts
chart.drawings.undo();          // false if there was nothing to undo
chart.drawings.redo();
if (chart.drawings.canUndo) { /* enable the undo button */ }
chart.drawings.clearHistory();
```

The history keeps the last 256 changes. A new change clears the redo list.
`undo` and `redo` cancel a drawing in progress. Loading a state
(`loadState`) clears the history. Drawings received from a sync group are not
recorded.

## Drawing events

| Event | Payload | When |
|---|---|---|
| `drawingCreated` | `{ id }` | A drawing was finished by the user, added from code, restored by undo/redo or loaded |
| `drawingModified` | `{ id }` | It was moved, restyled or had a parameter changed |
| `drawingRemoved` | `{ id }` | It was removed |
| `drawingSelected` | `{ id: number \| null }` | The selection changed |

Events arrive after the frame in which the change happened, not inside the
method call. See [Crosshair and events](crosshair-events.md).

```ts
chart.on('drawingCreated', (e: ChartEventMap['drawingCreated']) => {
  const d = chart.drawings.get(e.id);
  console.log('new', d?.kind, d?.anchors);
});
```

## Example: a toolbar

```html
<div id="toolbar">
  <button data-kind="trend_line">Trend</button>
  <button data-kind="horizontal_line">Horizontal</button>
  <button data-kind="rectangle">Rectangle</button>
  <button data-kind="fib_retracement">Fib</button>
  <button data-kind="long_position">Long</button>
  <button data-kind="path">Path</button>
  <button data-kind="brush">Brush</button>
  <button data-kind="text">Text</button>
  <label><input id="sticky" type="checkbox"> Keep drawing</label>
  <button id="lock">Lock</button>
  <button id="delete">Delete</button>
  <button id="undo">Undo</button>
  <button id="redo">Redo</button>
</div>
<canvas id="chart" style="width: 100%; height: 480px"></canvas>
```

```ts
import { FerroChart, type ChartEventMap } from '@ferrochart/core';

const canvas = document.getElementById('chart') as HTMLCanvasElement;
const chart = await FerroChart.create(canvas);
const candles = chart.addCandlestickSeries();
candles.setData(bars);

const d = chart.drawings;
const toolbar = document.getElementById('toolbar') as HTMLDivElement;
const sticky = document.getElementById('sticky') as HTMLInputElement;
const button = (id: string) => document.getElementById(id) as HTMLButtonElement;
let lastKind: string | null = null;

function refresh() {
  const active = d.activeTool ?? null;
  toolbar.querySelectorAll<HTMLButtonElement>('button[data-kind]').forEach((b) => {
    b.classList.toggle('active', b.dataset.kind === active);
  });
  const sel = d.selected;
  button('delete').disabled = sel == null;
  button('lock').disabled = sel == null;
  button('lock').textContent = sel != null && d.isLocked(sel) ? 'Unlock' : 'Lock';
  button('undo').disabled = !d.canUndo;
  button('redo').disabled = !d.canRedo;
}

toolbar.addEventListener('click', (e) => {
  const kind = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-kind]')?.dataset.kind;
  if (!kind) return;
  if (d.activeTool === kind) {
    d.cancelTool();
    lastKind = null;
  } else {
    d.startTool(kind);
    lastKind = kind;
  }
  canvas.focus(); // so that Escape and Enter reach the chart
  refresh();
});

button('delete').onclick = () => {
  const sel = d.selected;
  if (sel != null) d.remove(sel);
};
button('lock').onclick = () => {
  const sel = d.selected;
  if (sel != null) d.setLocked(sel, !d.isLocked(sel));
  refresh();
};
button('undo').onclick = () => d.undo();
button('redo').onclick = () => d.redo();

chart.on('drawingCreated', (_e: ChartEventMap['drawingCreated']) => {
  if (sticky.checked && lastKind && d.activeTool == null) d.startTool(lastKind);
  refresh();
});
chart.on('drawingModified', refresh);
chart.on('drawingRemoved', refresh);
chart.on('drawingSelected', refresh);
// Escape disarms a tool without an event.
canvas.addEventListener('keyup', refresh);
refresh();
```

Undo and redo triggered from the buttons send `drawingCreated`,
`drawingModified` or `drawingRemoved` after the next frame, which refreshes the
buttons.

## Chart trading

Long and short positions can show a size, and the optional module
`@ferrochart/core/trading` adds an order ticket, order lines, an order button,
buy and sell buttons, ladder orders, trailing stops, liquidation prices and
trade markers. The tools only
report **intents**: what the user wants to do. They make no network requests
and keep no accounts or credentials. Sending orders, signing them and checking
risk belong to your application.

### Position size

`long_position` and `short_position` take the parameters `quantity` and
`currency`. With a quantity, the target and stop labels show the percentage and
the profit or loss (price difference × quantity) instead of the price, and the
entry label shows the side, the quantity and the reward/risk ratio. `currency`
is the sign written before the amounts.

```ts
const id = chart.drawings.add({
  kind: 'long_position',
  anchors: [
    { time: Date.UTC(2024, 0, 10), price: 100 },  // entry
    { time: Date.UTC(2024, 0, 20), price: 106 },  // target
    { time: Date.UTC(2024, 0, 20), price: 98 },   // stop
  ],
  params: { quantity: 250, currency: '$' },
});
chart.drawings.setParam(id, 'quantity', 100);
```

`riskQuantity` gives the quantity that loses `risk` between `entry` and `stop`,
rounded down to a multiple of `step` (optional). It returns 0 when there is
none: no distance, no risk, or less than one step.

```ts
import { riskQuantity } from '@ferrochart/core/trading';

riskQuantity({ entry: 100, stop: 98, risk: 500, step: 0.1 }); // 250
```

### Order ticket

`createTradeTicket(chart, series, options)` shows a card beside the selected
position, with its side, quantity and risk and a Place order button. It is
placed after the canvas, so the canvas' parent should be positioned
(`position: relative`). On a canvas narrower than 480 CSS px the card is docked
below the canvas if the parent has room there (about 96 px), and over the
canvas' bottom otherwise.

| Option | Meaning |
|---|---|
| `canvas` | The chart's canvas; required |
| `onPlaceOrder(intent)` | Called by the button, which waits for the returned promise; the message of a rejection is shown. Required |
| `risk` | Amount to lose at the stop; sizes positions that have no quantity |
| `currency` | Sign written before amounts on the drawing, at most 8 bytes |
| `priceStep` | Prices of intents are rounded to a multiple of this |
| `quantityStep` | Quantities are multiples of this |
| `text` | Texts of the card, to translate them: `long`, `short`, `quantity`, `risk`, `placeOrder`, `placing`, `failed` |

A position sized by risk follows its entry and stop until the user types a
quantity; typing a risk sizes it by risk again. The button is enabled when the
position has a quantity and its target and stop are on the right sides of the
entry. The intent has `side` (`'buy'` or `'sell'`), `entry`, `target`, `stop`,
`quantity` and `drawing`, the id of the position drawing.

### Order lines

`createTradingLines(chart, series, options?)` manages [price
lines](markers.md#price-lines) for orders, positions, take profits and stops.
`set(line)` adds a line or replaces the one with the same `id`; `get(id)`,
`ids()` and `remove(id)` read and remove them.

| Line field | Meaning |
|---|---|
| `id` | Your own id, a string or a number |
| `kind` | `'order'`, `'position'`, `'takeProfit'`, `'stopLoss'` or `'liquidation'` (solid orange) |
| `price` | Price, must be finite |
| `quantity` | Shown in the default title |
| `title` | Text at the right end; by default the kind and quantity |
| `color` | By default the color of the kind |
| `draggable` | Default `true`, `false` for positions and liquidations |

When the user drops a line, `onModify({ id, kind, from, price })` is called.
The line cannot be dragged again until the returned promise settles. A
rejection or `false` puts the line back to `from`; `onError(error, id)` receives
a rejection. Lines that you `set` or remove in the meantime keep your state.
Without `onModify`, lines cannot be dragged. `priceStep` rounds dragged prices.

### Order button

`createOrderButton(chart, series, options)` shows a "+" at the crosshair's
height, beside the price axis of the main pane. Tapping it, or right-clicking
an empty part of the plot, opens a menu with the two orders that make sense at
that price: below the last price a buy limit and a sell stop, above it a sell
limit and a buy stop, at it a buy limit and a sell limit. A right click on a
drawing, a price line or an axis is left to the page. On touch screens a long
press shows the crosshair and the "+", which stay after the finger lifts.

| Option | Meaning |
|---|---|
| `canvas` | The chart's canvas; its parent should be positioned. Required |
| `lastPrice()` | The last traded price; nothing is offered while it is not positive. Required |
| `onOrder(intent)` | Receives `{ side, type: 'limit' \| 'stop', price, quantity }`. The menu waits for the returned promise and shows the message of a rejection. Required |
| `quantity` | A number, or a function that returns one (e.g. from your own field); items are disabled while it is not positive. Required |
| `priceStep` | Prices are rounded to a multiple of this and shown with its decimals |
| `formatPrice(price)` | Text of a price in the menu |
| `text` | Translations: `buyLimit`, `sellLimit`, `buyStop`, `sellStop`, `add` (the accessible name of the "+"), `failed` |

The menu has `role="menu"`: the arrow keys move, Enter chooses, and Escape, a
click outside or panning the chart close it. `open(price)` opens it from your
own control and `close()` closes it.

### Buy and sell buttons

`createQuickTrade(chart, options)` puts a sell button (at the bid) and a buy
button (at the ask) over the top left of the plot, with the spread and a
quantity field between them. Each click sends a market order `{ side, type:
'market', quantity }` to `onOrder`. Prices come from your feed through
`setQuote({ bid, ask })`; without a quote (`setQuote(null)`) or a quantity
the buttons are disabled. By default the first click arms a button (it reads
Confirm) and a second click within 3 seconds sends; Escape cancels. Pass
`confirm: false` to send on the first click.

| Option | Meaning |
|---|---|
| `canvas` | The chart's canvas; its parent should be positioned. Required |
| `onOrder(intent)` | Sends the order; the buttons wait for the returned promise and show the message of a rejection. Required |
| `quantity` | Initial quantity; the user can change it, and `quantity` reads or sets it |
| `quantityStep` | Typed quantities are rounded down to a multiple of this |
| `confirm` | Default `true` |
| `priceStep` | Prices are shown with its decimals; by default with 6 significant digits |
| `formatPrice(price)` | Text of the bid, the ask and the spread; overrides `priceStep` |
| `text` | Translations: `buy`, `sell`, `confirm`, `quantity`, `spread`, `failed` |

```ts
import { createOrderButton, createQuickTrade } from '@ferrochart/core/trading';

let last = 0;
const quick = createQuickTrade(chart, { canvas, quantity: 1, quantityStep: 0.001, onOrder: (i) => send('/orders', i) });
const button = createOrderButton(chart, candles, {
  canvas, priceStep: 0.5, lastPrice: () => last, quantity: () => quick.quantity, onOrder: (i) => send('/orders', i),
});
feed.onquote = ({ bid, ask, price }) => {
  last = price;
  quick.setQuote({ bid, ask });
};
```

### Line triggers

The optional module `@ferrochart/core/trading-trigger` fires when the price
reaches or crosses a drawn line: an order or an alert, depending on what your
`onTrigger` does. `createLineTrigger(chart, drawingId, options)` watches a
`trend_line` (between its anchors), `ray` (from the first anchor through the
second), `extended_line`, `horizontal_line` or `horizontal_ray` (from its
anchor on). Other kinds throw a `TypeError`.

Call `update(time, price)` with each price, where `time` is usually the opening
time of its bar; it returns whether the trigger fired. The line's price at a
time follows the chart: straight between bars and beyond the data as drawn,
and straight in log price on a logarithmic scale. `lineAt(time)` returns it,
or `null` outside a segment or ray.

| Option | Meaning |
|---|---|
| `mode` | `'touch'` (default): the price reaches or crosses the line. `'crossUp'`: from below to on or above it. `'crossDown'`: from above to on or below it. `'close'`: only updates with `closed` true (`update(time, price, true)`) count, and the close is on the other side than the last one |
| `once` | Default `true`: the trigger stops after firing (`active` becomes `false`) |
| `onTrigger(event)` | Receives `{ drawing, mode, time, price, line }`. Called synchronously; what it throws goes to the caller of `update`. Required |

The first update only takes a base, and so does the first update after the
price was outside the segment and the first one after the user moved the
line: dragging a line over the price does not fire it. A removed drawing makes
the trigger inactive. `destroy()` removes its listeners.

```ts
import { createLineTrigger } from '@ferrochart/core/trading-trigger';

const breakout = createLineTrigger(chart, lineId, {
  mode: 'crossUp',
  onTrigger: ({ price }) => send('/orders', { side: 'buy', type: 'market', quantity: 1, price }),
});
const alert = createLineTrigger(chart, supportId, {
  mode: 'close',
  once: false,
  onTrigger: ({ line }) => new Notification(`Closed through ${line.toFixed(2)}`),
});
feed.ontick = ({ barTime, price }) => breakout.update(barTime, price);
feed.onclose = (bar) => alert.update(bar.time, bar.close, true);
```

`logicalIndexOf(chart, time)`, from the same module, gives the logical index of
any time by the same rules.

### Ladder orders

`ladderOrders(options)` splits a quantity into `count` (1–1000) limit orders
evenly spaced from `from`, the price nearest the market, to `to`. It returns
intents `{ side, type: 'limit', price, quantity }` and sends nothing; preview
them with order lines before sending.

| Option | Meaning |
|---|---|
| `side` | `'buy'` or `'sell'` |
| `from`, `to` | Prices of the first (nearest) and last (farthest) orders |
| `count` | Number of orders, 1–1000 |
| `total` | Quantity shared by the orders; their sum never exceeds it |
| `distribution` | `'flat'` (default, equal), `'linear'` (1, 2, …, n) or `'geometric'` (`ratio` to the power k) |
| `ratio` | Of `'geometric'`; default 1.5 |
| `priceStep` | Prices are rounded to a multiple of this |
| `quantityStep` | Quantities are rounded down to a multiple of this; the remainder goes to the farthest order |

Orders that round to the same price are merged and orders with no quantity are
dropped, so there may be fewer than `count`. For a grid, call it once below the
market and once above. Re-placing filled grid orders is your application's.

```ts
import { ladderOrders } from '@ferrochart/core/trading';

ladderOrders({ side: 'buy', from: 99, to: 95, count: 5, total: 1, distribution: 'linear', quantityStep: 0.01 });
// 99 × 0.06, 98 × 0.13, 97 × 0.2, 96 × 0.26, 95 × 0.35
```

### Trailing stop

`trailingStop(options)` keeps a stop at `distance` (a price difference) or
`percent` (1 = 1%) from the market. `update(price)` returns the new stop when it
moved, else `null`; `stop` and `active` read the state. The stop only moves in
the position's favour, below the price for a long (`side: 'buy'`) and above it
for a short. With `activation` it starts to trail when the price reaches that
level; `stop` is the initial stop; `priceStep` rounds stops away from the
market. Prices that are not positive and finite are ignored.

```ts
import { trailingStop } from '@ferrochart/core/trading';

// `send` and `lines` as in the example at the end of this chapter.
const trail = trailingStop({ side: 'buy', distance: 2, activation: 105, stop: 95, priceStep: 0.5 });
socket.onmessage = async ({ data }) => {
  const stop = trail.update(JSON.parse(data).price);
  if (stop !== null) {
    await send('/orders/modify', { id: 'sl', price: stop });
    lines.set({ id: 'sl', kind: 'stopLoss', price: stop });
  }
};
```

### Liquidation price

`liquidationPrice({ side, entry, quantity, margin, maintenanceRate })`
estimates where a linear contract with isolated margin is liquidated, with one
maintenance margin rate and no fees: `(entry − margin / quantity) / (1 −
maintenanceRate)` for a long, `(entry + margin / quantity) / (1 +
maintenanceRate)` for a short. It returns `null` when the result is not
positive. Exchanges differ (fees, margin tiers, cross margin), so prefer the
price your exchange reports and use this for previews.

```ts
import { liquidationPrice } from '@ferrochart/core/trading';

// 10× long: 1 BTC at 60,000 with 6,000 margin, 0.5% maintenance.
const liq = liquidationPrice({ side: 'buy', entry: 60_000, quantity: 1, margin: 6_000, maintenanceRate: 0.005 });
if (liq !== null) lines.set({ id: 'liq', kind: 'liquidation', price: liq }); // ≈ 54,271
```

### Trade markers

`tradeMarkers(fills, options?)` turns fills `{ id?, time, price, quantity, side }`
into [markers](markers.md) at their price: an arrow up for buys and down for
sells. Fills of the same bar and side are merged at their average price,
weighted by quantity, and each marker keeps its fills in `fills`, which `click`
and `markerHover` hand back. An integer `id` of a marker's first fill becomes
the marker's `id`. `setMarkers` replaces all markers of a series, so merge them
with your own.

| Option | Meaning |
|---|---|
| `times` | Opening times of the bars, ascending (e.g. your `time` column). Fills are moved to the bar they happened in, and fills before the first bar are dropped. Without it only fills at the same time are merged |
| `buyColor`, `sellColor` | Default `'#26a69a'` and `'#ef5350'` |
| `size` | Diameter in CSS px, 4–64 |
| `text` | `(m) => string` with `side`, `price`, `quantity` and `fills`; default `'B 2'` or `'S 2'`; `false` for none |

```ts
import { tradeMarkers } from '@ferrochart/core/trading';

candles.setMarkers([...myMarkers, ...tradeMarkers(fills, { times: bars.time })]);
```

### Example: from position to order

Call `destroy()` on the ticket, the lines, the triggers and the other tools before
`chart.destroy()`.

```ts
import { FerroChart } from '@ferrochart/core';
import { createTradeTicket, createTradingLines } from '@ferrochart/core/trading';

const canvas = document.getElementById('chart') as HTMLCanvasElement;
const chart = await FerroChart.create(canvas);
const candles = chart.addCandlestickSeries();
candles.setData(bars); // your OHLC columns

// Your own code: your server checks, signs and sends the order.
async function send(path: string, body: object): Promise<void> {
  const r = await fetch(path, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!r.ok) throw new Error(`refused: ${r.status}`);
}

const lines = createTradingLines(chart, candles, {
  priceStep: 0.5,
  onModify: ({ id, price }) => send('/orders/modify', { id, price }),
  onError: (e, id) => console.warn(`${id} not changed`, e),
});

const ticket = createTradeTicket(chart, candles, {
  canvas,
  risk: 500,
  currency: '$',
  priceStep: 0.5,
  quantityStep: 0.001,
  async onPlaceOrder(intent) {
    await send('/orders', intent);
    const { entry, target, stop, quantity, drawing } = intent;
    lines.set({ id: 'entry', kind: 'order', price: entry, quantity });
    lines.set({ id: 'tp', kind: 'takeProfit', price: target, quantity });
    lines.set({ id: 'sl', kind: 'stopLoss', price: stop, quantity });
    chart.drawings.remove(drawing);
  },
});

chart.drawings.startTool('long_position'); // two clicks: entry, then target

// When the page removes the chart:
function dispose() {
  ticket.destroy();
  lines.destroy();
  chart.destroy();
}
```

## Custom tools

`chart.drawings.register(kind, tool)` adds a drawing tool written in
JavaScript. The tool says how it is created (`anchorCount`: a number of
clicks, `{ open: min }` or `'freehand'`) and returns drawing commands from
`build(ctx)`; an optional `hitTest` decides what a press hits. The kind is
available to this chart's `add`, `startTool` and `loadState`; built-in kinds
cannot be replaced. See [Plugins](plugins.md#drawing-tools).
