<!-- source: 2ba1529a0a -->
# 画线工具

画线是由用户或代码放置在图表上的对象：趋势线、矩形、斐波那契工具、多空仓位、形态、文本等等。每个画线对象的锚点都位于数据空间（时间和价格）中，因此在图表平移、缩放或改变尺寸时，它始终附着在 K 线上。创建、选中、拖动、删除和撤销/重做都由 FerroChart 自行处理；你的页面只需启用工具，并在需要时响应画线事件。

## Drawings 对象

所有画线方法都在 `chart.drawings` 上：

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

画线以数字 id 标识。同一图表内 id 永不复用；通过撤销恢复的画线会取回原来的 id。

| 方法 / 属性 | 作用 |
|---|---|
| `kinds()` | `add` 和 `startTool` 接受的类型（29 个内置类型加上已注册的类型） |
| `startTool(kind)` / `cancelTool()` / `activeTool` | 交互式创建 |
| `add(data, pane?)` | 添加一个画线；返回其 id |
| `get(id)` | 该画线的 `DrawingData`（类型、锚点、样式、参数），未知 id 返回 `null` |
| `ids()` | 所有 id，从底层到顶层 |
| `paneOf(id)` | 画线所在窗格的 id |
| `setAnchors(id, anchors)` | 移动锚点 |
| `setStyle(id, style)` | 修改部分样式键 |
| `setParam(id, key, value)` | 设置工具参数（`text`、`levels`、`quantity`、`currency`） |
| `select(id)` / `selected` | 选中 |
| `setVisible(id, visible)` / `isVisible(id)` | 显示或隐藏 |
| `setLocked(id, locked)` / `isLocked(id)` | 锁定以防拖动 |
| `bringToFront(id)` / `sendToBack(id)` | 叠放顺序 |
| `remove(id)` | 移除一个画线 |
| `undo()` / `redo()` / `canUndo` / `canRedo` / `clearHistory()` | 历史记录 |
| `register(kind, tool)` | 添加一个用 JavaScript 编写的画线工具 |

接收 id 的方法遇到未知 id 时会抛出异常（`get`、`paneOf`、
`isVisible` 和 `isLocked` 除外，它们返回 `null` 或 `undefined`）。画线会随图表状态一起保存和恢复（参见[保存状态](state.md)）。

## 内置类型

类型名称是 snake_case 字符串。

**线条**

| 类型 | 锚点 | 说明 |
|---|---|---|
| `trend_line` | 2 | 两个锚点之间的线段 |
| `ray` | 2 | 从第一个锚点出发，经过第二个锚点，延伸到绘图区边缘 |
| `extended_line` | 2 | 经过两个锚点，向两端延伸到绘图区边缘 |
| `horizontal_line` | 1 | 在锚点价格处横贯绘图区，右侧边缘带价格标签 |
| `horizontal_ray` | 1 | 从锚点延伸到右侧边缘，带价格标签 |
| `vertical_line` | 1 | 在锚点时间处纵贯绘图区 |
| `arrow` | 2 | 在第二个锚点处带箭头的线段 |

**图形与文本**

| 类型 | 锚点 | 说明 |
|---|---|---|
| `parallel_channel` | 3 | 经过前两个锚点的直线，以及经过第三个锚点的平行线；带填充和虚线中线 |
| `rectangle` | 2 | 两个对角；带填充 |
| `ellipse` | 2 | 内切于两个锚点构成的矩形；带填充 |
| `text` | 1 | 从锚点开始的文本。参数 `text`（默认 `'Text'`）。填充色不透明时，绘制在 `fill` 颜色的背景上 |
| `callout` | 2 | 位于第二个锚点的文本框，带一条指向第一个锚点的引线。参数 `text`（默认 `'Callout'`）。文本框以线条颜色填充，文字为白色 |
| `path` | 2 个或更多 | 折线；每个点单击一次，以双击或 Enter 结束 |
| `brush` | 2 个或更多 | 自由手绘线：按下、拖动、松开。没有控制柄；只能整体移动 |

**测量与仓位**

| 类型 | 锚点 | 说明 |
|---|---|---|
| `price_range` | 2 | 带阴影的区间，显示从第一个锚点到第二个锚点的价格变化和百分比变化 |
| `date_range` | 2 | 带阴影的区间，显示 K 线数量和时长 |
| `long_position` | 3（单击 2 次） | 入场（第一个锚点）、止盈（第二个）和止损（第三个）。创建时止损以入场价为中心与止盈对称。显示盈亏区域、带价格和百分比的标签以及盈亏比。参数 `quantity` 和 `currency`（见[图表交易](#chart-trading)） |
| `short_position` | 3（单击 2 次） | 同 `long_position`，百分比按空头交易计算 |

**斐波那契与江恩**

| 类型 | 锚点 | 说明 |
|---|---|---|
| `fib_retracement` | 2 | 每个水平在 `p2 + (p1 − p2) · level` 处画一条水平线，标注为 `level (price)`，相邻水平间交替着色。参数 `levels`（默认 `[0, 0.236, 0.382, 0.5, 0.618, 0.786, 1]`） |
| `fib_extension` | 3 | 水平位于 `p3 + (p2 − p1) · level`，从第三个锚点开始绘制。参数 `levels`（默认 `[0, 0.382, 0.618, 1, 1.272, 1.618, 2, 2.618]`） |
| `fib_time_zones` | 2 | 对斐波那契数 F = 0, 1, 2, 3, 5, 8, …，在第 `i1 + (i2 − i1) · F` 根 K 线处画垂直线 |
| `gann_fan` | 2 | 从第一个锚点发出的射线，斜率为到第二个锚点连线斜率的 1/8 … 8 倍，标注为 `1x8` … `8x1` |
| `pitchfork` | 3 | 安德鲁音叉线：中线从第一个锚点出发，经过另外两个锚点的中点，两条平行叉齿分别经过这两个锚点；叉齿之间带填充 |
| `schiff_pitchfork` | 3 | 同 `pitchfork`，但起点在价格上向第二个锚点移动一半 |
| `modified_schiff_pitchfork` | 3 | 同 `pitchfork`，但起点位于前两个锚点的中点 |

**形态与波浪**

| 类型 | 锚点 | 说明 |
|---|---|---|
| `xabcd_pattern` | 5 | X、A、B、C、D 五个点，并标出各段之间的回撤比例；XAB 和 BCD 三角形带填充 |
| `head_and_shoulders` | 7 | 左肩、头部和右肩的标签，以及经过第三和第五个锚点的颈线；带填充 |
| `elliott_impulse` | 6 | 标注为 0 到 5 的波浪 |
| `elliott_correction` | 4 | 标注为 0、A、B、C 的波浪 |

`p1`、`p2`、`p3` 依次为各锚点的价格。形态和波浪的标签放在波峰上方、波谷下方。

## 交互式创建画线

```ts
chart.drawings.startTool('rectangle');
```

`startTool(kind)` 启用一个工具。光标在绘图区上方变为十字，下一次在任意窗格上按下时就在那里开始画线。未知类型会抛出异常。启用工具会取消正在进行的画线。

画线如何完成取决于类型：

- **固定数量的锚点**（大多数类型）：第一次按下放置第一个锚点；下一个锚点跟随指针移动，直到再次单击，依此类推，直到放置最后一个锚点。单锚点类型（`horizontal_line`、
  `horizontal_ray`、`vertical_line`、`text`）在第一次按下时即完成。
  前两个锚点也可以通过按下、拖动、松开来放置。
- **不定数量**（`path`）：每个锚点单击一次。双击或 Enter 结束绘制（双击产生的重复点会被丢弃）。结束时至少需要两个锚点。
- **自由手绘**（`brush`）：按下、拖动、松开。每移动 3 CSS px 添加一个锚点。少于两个锚点的笔画会被丢弃。

放置锚点时，x 会吸附到最近的 K 线（最后一根 K 线之后的时间按外推计算）；在磁吸十字光标模式下，y 会吸附到最近的开盘价、最高价、最低价或收盘价。自由手绘的锚点不吸附。

画线完成后会被选中，并发送 `drawingCreated` 事件，同时**工具会被停用**：一次 `startTool` 只创建一个画线。要连续绘制同一类型，请在 `drawingCreated` 监听器中再次启用它（参见下面的工具栏示例）。

| 按键 | 创建过程中 |
|---|---|
| Escape | 取消正在进行的画线（至少有两个锚点的 `path` 则会结束绘制），或停用已启用的工具 |
| Enter | 结束 `path` |

`cancelTool()` 停用工具并丢弃正在进行的画线，不发送事件。`activeTool` 是已启用的类型，或正在创建的画线的类型；其他情况下为 `undefined`。

创建画线期间不会发送 `click` 事件。

## 选中与编辑

在未启用工具时：

- **按下画线**会选中它（`drawingSelected`）。它的控制柄随即出现：大多数类型每个锚点一个；仓位在入场、止盈、止损和右边缘各有一个控制柄；水平线和垂直线在绘图区中间有一个；画笔没有控制柄。
- **拖动**画线会移动它：水平方向按整根 K 线移动，垂直方向跟随指针。拖动控制柄会移动对应的锚点。拖动结束时发送 `drawingModified`。拖动过程中按 Escape 会把画线放回原处。
- **按下空白处**会清除选中。
- 命中检测的优先顺序是：先是选中画线的控制柄，然后是选中的画线，再从顶层往下是其他画线。
- 隐藏的画线不会被命中。矩形、椭圆和通道在轮廓上命中；填充色不透明时，在内部任意位置都能命中。

在画线上按下不会触发平移。在锁定的画线上按下会选中它，然后平移图表。

### 键盘

canvas 获得焦点时接收键盘输入；按下它时就会获得焦点。

| 按键 | 效果 |
|---|---|
| Delete | 移除选中的画线（包括锁定的画线） |
| Escape | 取消创建、停用工具，或撤销当前的拖动 |
| Enter | 结束正在创建的 `path` |
| Ctrl+Z / ⌘+Z | 撤销 |
| Ctrl+Shift+Z / ⌘+Shift+Z、Ctrl+Y / ⌘+Y | 重做 |

Backspace 没有任何作用。要用其他按键删除，请自己在 canvas 上监听：

```ts
canvas.addEventListener('keydown', (e) => {
  const id = chart.drawings.selected;
  if (e.key === 'Backspace' && id != null) chart.drawings.remove(id);
});
```

## 通过代码添加画线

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

- `time` 是 UTC 毫秒（整数）。不必是某根 K 线的时间。
- `price` 使用窗格中第一个价格系列的单位，必须是有限值。
- 锚点数量必须与类型匹配：大多数类型与表中完全一致；仓位为 2 或 3 个（为 2 个时，止损按止盈的镜像添加）；`path` 和 `brush` 为 2 到 4096 个。
- `pane` 默认为主窗格。传入窗格 id 可在其他窗格上画线。
- 缺省的样式键取下文的默认值；类型不使用的参数键会被忽略。

遇到未知类型、锚点过少或过多、非有限价格、未知窗格、无效样式或无效参数时，`add` 会抛出异常，且不添加任何内容。通过代码添加的画线不会被选中。

`get(id)` 返回包含所有键的保存形式：`kind`、`anchors`、完整的
`style`，以及包含该类型参数的 `params`（`text` 和 `callout` 的 `text`，斐波那契回撤和扩展的 `levels`，以及已设置时仓位的 `quantity` 和 `currency`）。把它传给
`add` 即可复制一个画线：

```ts
const copy = chart.drawings.get(id);
if (copy) chart.drawings.add(copy, chart.drawings.paneOf(id));
```

`setAnchors(id, anchors)` 用于移动画线。传入的锚点数量必须与画线现有的相同（已完成的仓位为 3 个）。

## 样式

```ts
chart.drawings.setStyle(id, { line: '#26a69a', lineWidth: 2, lineDash: 'dashed' });
```

| 键 | 类型 | 默认值 | 用于 |
|---|---|---|---|
| `line` | `Color` | `#2962ff` | 线条和轮廓；区间和仓位的标签背景；标注框 |
| `lineWidth` | `number` | `1` | CSS px，大于 0 |
| `lineDash` | `'solid' \| 'dashed' \| 'dotted'` | `'solid'` | 线条的虚线样式 |
| `fill` | `Color` | `#2962ff`，不透明度 16% | 区域：通道、矩形、椭圆、区间、斐波那契色带、音叉线、形态三角形、文本背景 |
| `text` | `Color` | `#2962ff` | 文本以及无背景的标签 |
| `fontSize` | `number` | `12` | CSS px，文本和标签 |

`setStyle` 只修改你传入的键。颜色不能为 `null`；不需要填充时使用
`'transparent'`。仓位的盈亏区域使用固定的绿色和红色。

## 参数

```ts
chart.drawings.setParam(textId, 'text', 'Breakout');
chart.drawings.setParam(fibId, 'levels', [0, 0.5, 1, 1.618]);
```

| 参数 | 类型 | 值 |
|---|---|---|
| `text` | `text`、`callout` | 字符串 |
| `levels` | `fib_retracement`、`fib_extension` | 最多 24 个有限数 |
| `quantity` | `long_position`、`short_position` | 大于 0 的有限数；默认不设置 |
| `currency` | `long_position`、`short_position` | 不超过 8 字节（UTF-8）的字符串，写在金额前；默认为空 |

类型错误的值会抛出异常，画线保持不变。样式和参数的修改会发送 `drawingModified`，并且可以撤销。

## 可见性、锁定与叠放顺序

```ts
chart.drawings.setVisible(id, false);   // hidden drawings are not drawn or hit
chart.drawings.setLocked(id, true);     // can be selected and deleted, not dragged
chart.drawings.bringToFront(id);
chart.drawings.sendToBack(id);
console.log(chart.drawings.isVisible(id), chart.drawings.isLocked(id), chart.drawings.ids());
```

隐藏选中的画线会清除选中。锁定不会阻止通过代码调用
`setAnchors`、`setStyle` 或 `remove`。可见性、锁定和叠放顺序不发送事件，也不计入撤销历史；它们会随图表状态一起保存。

## 选中

```ts
chart.drawings.select(id);      // selects it and shows its handles
chart.drawings.select(null);    // clears the selection
const sel = chart.drawings.selected; // the selected id, or undefined
```

## 移除

```ts
chart.drawings.remove(id);
for (const d of chart.drawings.ids()) chart.drawings.remove(d); // remove all
```

移除窗格会移除其上的画线；如果其上有画线，撤销历史会被清空。

## 撤销与重做

以下修改无论由用户还是代码发起都会被记录：添加、移除、移动（拖动、`setAnchors`），以及修改样式或参数。选中、可见性、锁定和叠放顺序不会被记录。

```ts
chart.drawings.undo();          // false if there was nothing to undo
chart.drawings.redo();
if (chart.drawings.canUndo) { /* enable the undo button */ }
chart.drawings.clearHistory();
```

历史记录保留最近 256 次修改。新的修改会清空重做列表。
`undo` 和 `redo` 会取消正在进行的画线。加载状态（`loadState`）会清空历史记录。从联动组接收到的画线不会被记录。

## 画线事件

| 事件 | 负载 | 触发时机 |
|---|---|---|
| `drawingCreated` | `{ id }` | 画线由用户完成、通过代码添加、经撤销/重做恢复或被加载 |
| `drawingModified` | `{ id }` | 画线被移动、修改样式或修改参数 |
| `drawingRemoved` | `{ id }` | 画线被移除 |
| `drawingSelected` | `{ id: number \| null }` | 选中状态改变 |

事件在发生变化的那一帧之后到达，而不是在方法调用内部。参见[十字光标与事件](crosshair-events.md)。

```ts
chart.on('drawingCreated', (e: ChartEventMap['drawingCreated']) => {
  const d = chart.drawings.get(e.id);
  console.log('new', d?.kind, d?.anchors);
});
```

## 示例：工具栏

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

通过按钮触发的撤销和重做会在下一帧之后发送 `drawingCreated`、
`drawingModified` 或 `drawingRemoved`，从而刷新按钮状态。

## 图表交易

多头和空头仓位可以显示数量，可选模块 `@ferrochart/core/trading` 则提供下单条、委托线、下单按钮、买卖按钮、阶梯委托、移动止损、强平价和成交标记。这些工具只报告**意图**，即用户想做什么。它们不发出任何网络请求，也不保存账户或凭证。发送委托、签名和风险检查都由你的应用负责。

### 仓位数量

`long_position` 和 `short_position` 接受参数 `quantity` 和 `currency`。设置数量后，止盈和止损标签显示百分比和盈亏金额（价差 × 数量），不再显示价格；入场标签显示方向、数量和盈亏比。`currency` 是写在金额前的货币符号。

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

`riskQuantity` 计算从 `entry` 到 `stop` 正好亏损 `risk` 的数量，并向下取整为 `step`（可选）的倍数。没有可用数量时返回 0：价差为零、没有风险金额，或不足一个 `step`。

```ts
import { riskQuantity } from '@ferrochart/core/trading';

riskQuantity({ entry: 100, stop: 98, risk: 500, step: 0.1 }); // 250
```

### 下单条

`createTradeTicket(chart, series, options)` 在选中的仓位旁显示一张卡片，包含方向、数量、风险金额和下单按钮。它插入在 canvas 之后，因此 canvas 的父元素应设置定位（`position: relative`）。canvas 宽度小于 480 CSS 像素时，如果父元素在 canvas 下方留有空间（约 96 像素），卡片固定在 canvas 下方，否则盖在 canvas 底部。

| 选项 | 含义 |
|---|---|
| `canvas` | 图表的 canvas；必填 |
| `onPlaceOrder(intent)` | 点击按钮时调用，按钮会等待返回的 Promise；被拒绝时显示其错误信息。必填 |
| `risk` | 触及止损时亏损的金额；用于计算未设置数量的仓位 |
| `currency` | 画线上写在金额前的货币符号，最多 8 字节 |
| `priceStep` | 意图中的价格取整为它的倍数 |
| `quantityStep` | 数量为它的倍数 |
| `text` | 卡片的文字，用于翻译：`long`、`short`、`quantity`、`risk`、`placeOrder`、`placing`、`failed` |

按风险计算的仓位会随入场价和止损价调整数量，直到用户输入数量；再输入风险金额则恢复按风险计算。仓位有数量，且止盈和止损位于入场价的正确一侧时，按钮才可用。意图包含 `side`（`'buy'` 或 `'sell'`）、`entry`、`target`、`stop`、`quantity` 和 `drawing`（仓位画线的 id）。

### 委托线

`createTradingLines(chart, series, options?)` 管理委托、持仓、止盈和止损的[价格线](markers.md#price-lines)。`set(line)` 添加一条线，或替换 `id` 相同的线；`get(id)`、`ids()` 和 `remove(id)` 用于读取和移除。

| 字段 | 含义 |
|---|---|
| `id` | 自定义 id，字符串或数字 |
| `kind` | `'order'`、`'position'`、`'takeProfit'`、`'stopLoss'` 或 `'liquidation'`（橙色实线） |
| `price` | 价格，必须是有限值 |
| `quantity` | 显示在默认标题中 |
| `title` | 右端的文字；默认为类型和数量 |
| `color` | 默认为该类型的颜色 |
| `draggable` | 默认 `true`，持仓和强平价为 `false` |

用户拖动一条线并松开后，会调用 `onModify({ id, kind, from, price })`。在返回的 Promise 完成之前，这条线不能再次拖动。Promise 被拒绝或返回 `false` 时，线回到 `from`；`onError(error, id)` 会收到拒绝的原因。期间由你 `set` 或移除的线保持你设置的状态。没有 `onModify` 时，线不能拖动。`priceStep` 对拖动的价格取整。

### “+” 下单按钮

`createOrderButton(chart, series, options)` 在主窗格的价格轴旁、十字光标所在的高度显示一个“+”。点击它，或右键点击绘图区的空白处，会打开一个菜单，列出在该价格下合理的两种委托：低于最新价时为买入限价和卖出止损，高于最新价时为卖出限价和买入止损，等于最新价时为买入限价和卖出限价。在画线、价格线或坐标轴上右键点击时，交给页面处理。在触摸屏上，长按会显示十字光标和“+”，手指抬起后它们仍然保留。

| 选项 | 含义 |
|---|---|
| `canvas` | 图表的 canvas；其父元素应设置定位。必填 |
| `lastPrice()` | 最新成交价；不为正时不提供任何委托。必填 |
| `onOrder(intent)` | 接收 `{ side, type: 'limit' \| 'stop', price, quantity }`。菜单会等待返回的 Promise；被拒绝时显示其错误信息。必填 |
| `quantity` | 一个数，或返回数的函数（例如读取你自己的输入框）；不为正时菜单项不可用。必填 |
| `priceStep` | 价格取整为它的倍数，并按它的小数位数显示 |
| `formatPrice(price)` | 菜单中价格的文字 |
| `text` | 翻译：`buyLimit`、`sellLimit`、`buyStop`、`sellStop`、`add`（“+”的无障碍名称）、`failed` |

菜单具有 `role="menu"`：方向键移动，Enter 选择，Escape、点击菜单外部或平移图表会关闭菜单。`open(price)` 从你自己的控件打开菜单，`close()` 关闭菜单。

### 买卖按钮

`createQuickTrade(chart, options)` 在绘图区左上方放置一个卖出按钮（按买价）和一个买入按钮（按卖价），两者之间是点差和数量输入框。每次点击会把市价委托 `{ side, type: 'market', quantity }` 发给 `onOrder`。价格由你的行情通过 `setQuote({ bid, ask })` 提供；没有报价（`setQuote(null)`）或没有数量时，按钮不可用。默认情况下，第一次点击使按钮进入待确认状态（显示 Confirm），3 秒内再次点击才会发送；Escape 取消。传入 `confirm: false` 则第一次点击即发送。

| 选项 | 含义 |
|---|---|
| `canvas` | 图表的 canvas；其父元素应设置定位。必填 |
| `onOrder(intent)` | 发送委托；按钮会等待返回的 Promise，被拒绝时显示其错误信息。必填 |
| `quantity` | 初始数量；用户可以修改，`quantity` 用于读取或设置它 |
| `quantityStep` | 输入的数量向下取整为它的倍数 |
| `confirm` | 默认 `true` |
| `priceStep` | 价格按它的小数位数显示；默认显示 6 位有效数字 |
| `formatPrice(price)` | 买价、卖价和点差的文字；优先于 `priceStep` |
| `text` | 翻译：`buy`、`sell`、`confirm`、`quantity`、`spread`、`failed` |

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

### 画线触发

可选模块 `@ferrochart/core/trading-trigger` 在价格到达或穿过一条画线时触发：是委托还是提醒，取决于你的 `onTrigger` 做什么。`createLineTrigger(chart, drawingId, options)` 监视 `trend_line`（两个锚点之间）、`ray`（从第一个锚点出发，经过第二个锚点）、`extended_line`、`horizontal_line` 或 `horizontal_ray`（从其锚点开始）。其他类型会抛出 `TypeError`。

每来一个价格就调用 `update(time, price)`，其中 `time` 通常是该价格所在 K 线的开盘时间；它返回是否触发。画线在某个时间的价格与图表一致：在 K 线之间以及数据之外按画出的样子保持直线，在对数坐标轴上则是对数价格中的直线。`lineAt(time)` 返回该价格，在线段或射线之外返回 `null`。

| 选项 | 含义 |
|---|---|
| `mode` | `'touch'`（默认）：价格到达或穿过画线。`'crossUp'`：从下方到达画线或其上方。`'crossDown'`：从上方到达画线或其下方。`'close'`：只计入 `closed` 为 true 的更新（`update(time, price, true)`），且收盘价位于与上一次相反的一侧 |
| `once` | 默认 `true`：触发后停止（`active` 变为 `false`） |
| `onTrigger(event)` | 接收 `{ drawing, mode, time, price, line }`。同步调用；它抛出的错误交给 `update` 的调用者。必填 |

第一次更新只记录基准；价格位于线段之外后的第一次更新，以及用户移动画线后的第一次更新也是如此：把画线拖过价格不会触发。画线被删除后，触发器不再生效。`destroy()` 移除其监听器。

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

同一模块中的 `logicalIndexOf(chart, time)` 按相同规则给出任意时间的逻辑索引。

### 阶梯委托

`ladderOrders(options)` 把一个数量拆成 `count`（1–1000）笔限价委托，价格从最接近市价的 `from` 到 `to` 等距分布。它返回意图 `{ side, type: 'limit', price, quantity }`，不发送任何内容；发送前可以用委托线预览。

| 选项 | 含义 |
|---|---|
| `side` | `'buy'` 或 `'sell'` |
| `from`、`to` | 第一笔（最近）和最后一笔（最远）委托的价格 |
| `count` | 委托笔数，1–1000 |
| `total` | 各笔委托分摊的数量；总和不会超过它 |
| `distribution` | `'flat'`（默认，均分）、`'linear'`（1, 2, …, n）或 `'geometric'`（`ratio` 的 k 次方） |
| `ratio` | 用于 `'geometric'`；默认 1.5 |
| `priceStep` | 价格取整为它的倍数 |
| `quantityStep` | 数量向下取整为它的倍数；余数归入最远的委托 |

取整后价格相同的委托会合并，没有数量的委托会被丢弃，因此笔数可能少于 `count`。如需网格，在市价下方和上方各调用一次。成交后重新挂出网格委托由你的应用负责。

```ts
import { ladderOrders } from '@ferrochart/core/trading';

ladderOrders({ side: 'buy', from: 99, to: 95, count: 5, total: 1, distribution: 'linear', quantityStep: 0.01 });
// 99 × 0.06, 98 × 0.13, 97 × 0.2, 96 × 0.26, 95 × 0.35
```

### 移动止损

`trailingStop(options)` 让止损与市价保持 `distance`（价差）或 `percent`（1 = 1%）的距离。止损移动时 `update(price)` 返回新的止损价，否则返回 `null`；`stop` 和 `active` 用于读取状态。止损只向有利于仓位的方向移动：多头（`side: 'buy'`）在价格下方，空头在价格上方。设置 `activation` 时，价格到达该水平后才开始跟踪；`stop` 是初始止损；`priceStep` 将止损向远离市价的方向取整。不是正有限值的价格会被忽略。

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

### 强平价

`liquidationPrice({ side, entry, quantity, margin, maintenanceRate })` 估算逐仓保证金的线性合约在什么价格被强平，只考虑一个维持保证金率，不计手续费：多头为 `(entry − margin / quantity) / (1 − maintenanceRate)`，空头为 `(entry + margin / quantity) / (1 + maintenanceRate)`。结果不为正时返回 `null`。各交易所的规则不同（手续费、保证金档位、全仓保证金），因此应优先使用交易所报告的价格，本函数用于预览。

```ts
import { liquidationPrice } from '@ferrochart/core/trading';

// 10× long: 1 BTC at 60,000 with 6,000 margin, 0.5% maintenance.
const liq = liquidationPrice({ side: 'buy', entry: 60_000, quantity: 1, margin: 6_000, maintenanceRate: 0.005 });
if (liq !== null) lines.set({ id: 'liq', kind: 'liquidation', price: liq }); // ≈ 54,271
```

### 成交标记

`tradeMarkers(fills, options?)` 把成交 `{ id?, time, price, quantity, side }` 转换为位于成交价的[标记](markers.md)：买入为向上箭头，卖出为向下箭头。同一根 K 线上同一方向的成交会合并为按数量加权的平均价，每个标记在 `fills` 中保留其成交，`click` 和 `markerHover` 会将其传回。标记中第一笔成交的整数 `id` 会成为该标记的 `id`。`setMarkers` 会替换一个系列的全部标记，因此请与你自己的标记合并。

| 选项 | 含义 |
|---|---|
| `times` | K 线的开盘时间，升序（例如你的 `time` 列）。成交会移到其发生时所在的 K 线，早于第一根 K 线的成交被丢弃。不设置时只合并时间相同的成交 |
| `buyColor`、`sellColor` | 默认 `'#26a69a'` 和 `'#ef5350'` |
| `size` | 直径，单位为 CSS 像素，4–64 |
| `text` | `(m) => string`，`m` 包含 `side`、`price`、`quantity` 和 `fills`；默认 `'B 2'` 或 `'S 2'`；`false` 表示不显示 |

```ts
import { tradeMarkers } from '@ferrochart/core/trading';

candles.setMarkers([...myMarkers, ...tradeMarkers(fills, { times: bars.time })]);
```

### 示例：从仓位到委托

请在 `chart.destroy()` 之前，对下单条、委托线、触发器和其他工具调用 `destroy()`。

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

## 自定义工具

`chart.drawings.register(kind, tool)` 添加一个用 JavaScript 编写的画线工具。工具需说明其创建方式（`anchorCount`：点击次数、
`{ open: min }` 或 `'freehand'`），并从 `build(ctx)` 返回绘制命令；可选的 `hitTest` 决定按下时命中什么。该类型可用于此图表的 `add`、`startTool` 和 `loadState`；内置类型不能被替换。参见[插件](plugins.md#drawing-tools)。
