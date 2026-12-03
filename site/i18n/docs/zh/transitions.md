<!-- source: 9177015f91 -->
# 过渡动画

替换图表数据（换周期、换图表类型、换品种）时，新画面通常会立即出现。过渡动画把这次切换变成一段短动画，从屏幕上的画面过渡到新画面。本章介绍过渡期间哪些内容会动、如何启动过渡，以及它的限制。

## 哪些内容会动

启动过渡时可以使用 `kind: 'morph'`（默认）或 `kind: 'fade'`。

**切换周期（morph）。** 每根旧 K 线都与时间区间和它重叠的所有新 K 线配对：

- 多根旧 K 线合并成一根新 K 线（1m 到 5m）。
- 一根旧 K 线拆分成多根新 K 线（5m 到 1m）。
- 跨越新周期边界的旧 K 线会流入两侧的新 K 线。因此任意两个周期之间都可以过渡，包括彼此不能整除的周期，例如 45m 和 1h。

K 线间距保持不变，视图右边缘的时间也保持不动。所以切换到更长的周期会显示更长的时间段，镜头随之拉远；切换到更短的周期则会拉近。价格轴同时移动到新的范围。

**切换图表类型（morph）。** K 线收缩到收盘价并变成折线，折线也能展开成 K 线。K 线、Heikin-Ashi 和 OHLC 柱之间可以互相变形。

**切换品种（fade）。** 两个品种的价格毫无关联，所以不做任何配对。价格轴立即切换到新品种的范围，旧画面在新画面之上淡出。

无论哪种方式，过渡的最后一帧都与不使用过渡直接切换得到的画面完全相同。标记、画线、价格线和坐标轴标签都会跟随移动的视图。

## 启动过渡

调用 `chart.beginTransition(options?)`，然后在下一帧绘制之前修改数据：`setData`、`addSeries`（以及其他 `add*Series` 方法）、`series.remove()` 和 `addIndicator`。直到下一帧之前的所有修改都属于这次过渡。

| 选项 | 类型 | 默认值 | 含义 |
|---|---|---|---|
| `duration` | `number` | `350` | 时长（毫秒）；0 表示立即切换 |
| `kind` | `'morph' \| 'fade'` | `'morph'` | `'morph'` 用于周期和图表类型，`'fade'` 用于品种 |

时长无效（为负或非有限值）或 kind 未知时会抛出异常。

| 方法 | 作用 |
|---|---|
| `beginTransition(options?)` | 为下一帧之前的修改启动一次过渡 |
| `finishTransition()` | 立即结束过渡并显示新画面 |
| `transitionProgress()` | 正在运行的过渡的进度，从 0 到 1，随时间线性变化（缓动之前）；没有过渡时为 `null` |

### 示例：切换周期

这里页面保存一分钟 K 线，并把它们聚合成所选周期。从后端加载新周期的 K 线也是同样的做法：在 `setData` 之前调用 `beginTransition`。

```ts
import { FerroChart, type OhlcRow } from '@ferrochart/core';

declare const minuteBars: OhlcRow[]; // oldest first, time in UTC ms

function aggregate(bars: OhlcRow[], periodMs: number): OhlcRow[] {
  const out: OhlcRow[] = [];
  for (const b of bars) {
    const t = Math.floor(Number(b.time) / periodMs) * periodMs;
    const last = out[out.length - 1];
    if (last && last.time === t) {
      last.high = Math.max(last.high, b.high);
      last.low = Math.min(last.low, b.low);
      last.close = b.close;
      last.volume = (last.volume ?? 0) + (b.volume ?? 0);
    } else {
      out.push({ time: t, open: b.open, high: b.high, low: b.low, close: b.close, volume: b.volume ?? 0 });
    }
  }
  return out;
}

const chart = await FerroChart.create(canvas);
const candles = chart.addCandlestickSeries();
chart.addVolumeSeries(candles);
candles.setData(aggregate(minuteBars, 60 * 60_000)); // 1h

function setPeriod(periodMs: number) {
  chart.beginTransition();                    // 350 ms morph
  candles.setData(aggregate(minuteBars, periodMs));
}

setPeriod(45 * 60_000);                       // 1h -> 45m
```

如果 K 线来自服务器，先获取数据，等数据到达后再启动过渡，这样动画就不用等待网络：

```ts
async function loadPeriod(period: string) {
  const bars = await fetchBars('BTCUSD', period); // your backend
  chart.beginTransition({ duration: 400 });
  candles.setData(bars);
}
```

### 示例：切换图表类型

要从 K 线切换到收盘价折线，先移除 K 线系列，再添加一个时间相同的折线系列：

```ts
let candles: Series | null = chart.addCandlestickSeries();
candles.setData(bars);
let line: Series | null = null;

function showLine() {
  if (!candles) return;
  chart.beginTransition();
  candles.remove();
  candles = null;
  line = chart.addSeries('line', { color: '#2962ff' });
  line.setData({ time: bars.map((b) => b.time), value: bars.map((b) => b.close) });
}

function showCandles() {
  if (!line) return;
  chart.beginTransition();
  line.remove();
  line = null;
  candles = chart.addCandlestickSeries();
  candles.setData(bars);
}
```

K 线、Heikin-Ashi 和 OHLC 柱之间也用同样的方式切换。

### 示例：切换品种

```ts
async function loadSymbol(symbol: string) {
  const bars = await fetchBars(symbol, '1h');
  chart.beginTransition({ kind: 'fade' });
  candles.setData(bars);
}
```

### 由页面计算的指标系列

用 `addIndicator` 添加的指标会跟随其源系列。如果你的页面自己根据 K 线计算系列（例如画成折线系列的移动平均线），请在同一次过渡中、在主系列的 `setData` 之前替换或清除它们：

```ts
chart.beginTransition();
sma.setData(computeSma(newBars, 20)); // or sma.remove()
candles.setData(newBars);
```

所有系列共用一条时间轴。仍保留旧 K 线时间上数值的系列会把这些时间留在时间轴上，新 K 线就得不到你预期的间距。

## 中断

- 手势会立即结束正在运行的过渡，并停在新画面：按下、滚轮、双指缩放、按键、双击。移动指针不会；过渡期间十字光标隐藏，结束时重新出现。
- `finishTransition()` 从代码中结束过渡。
- 在周期切换过程中再次调用 `beginTransition`（用户快速连续点击多个周期）时，下一次过渡从当时屏幕上的画面开始，因此运动不会跳变。正在运行的类型切换或淡入淡出则会先跳到终点。

## 减少动态效果

当系统要求减少动态效果（`prefers-reduced-motion: reduce`）时，`beginTransition` 会立即切换。如果仍要播放动画，请在创建图表时传入 `respectReducedMotion: false`：

```ts
const chart = await FerroChart.create(canvas, { respectReducedMotion: false });
```

## 限制

- 面积图和基线图系列（以及点图和阶梯线）不会从一种类型变形为另一种类型。过渡期间它们照常以新数据绘制。
- 可见的 K 线非常多时（图表宽度上每像素有好几根），K 线会立即切换，只有镜头和价格轴有动画。

如果希望价格轴在过渡之后、实时更新期间以及平移时也平滑移动，请参见[平滑](price-scale.md#smoothing)。

## Python

```python
chart.begin_transition()                      # duration=350, kind="morph"
candles.set_data(df_45m)

chart.begin_transition(duration=500, kind="fade")
candles.set_data(other_symbol)

chart.finish_transition()
p = chart.transition_progress()               # 0.0 to 1.0, None when none runs
```

时长为 0 或更小时会立即切换。`to_png` 和 `render_png` 会先结束正在运行的过渡：图像没有时钟，所以显示的是新画面。

## Rust

```rust
use ferrochart_core::chart::{Transition, TransitionKind};

chart.begin_transition(Transition { duration_ms: 350.0, kind: TransitionKind::Morph });
// or: chart.begin_transition(Transition::default());
chart.set_data(series, SeriesData::Ohlc(bars_5m))?;

// In your render loop: each frame advances it.
chart.build_frame(now_ms, &text);
if chart.is_animating() {
    // request another frame
}

chart.finish_transition();
let p: Option<f32> = chart.transition_progress();
```

过渡随你传给 `build_frame` 的 `now_ms` 推进，运行期间 `is_animating()` 为 true。时长为 0、负数或 `NaN` 时会立即切换。

## C

```c
ferrochart_begin_transition(chart, 350.0f, FERROCHART_TRANSITION_MORPH);
ferrochart_set_data_ohlc(chart, candles, time, open, high, low, close, vol, n);

/* FERROCHART_TRANSITION_FADE for a symbol switch */

ferrochart_finish_transition(chart);

float p;
ferrochart_transition_progress(chart, &p);    /* 0 to 1; -1 when none */
```

过渡随你传给 `ferrochart_render` 或 `ferrochart_render_rgba` 的 `now_ms` 推进；运行期间 `ferrochart_needs_redraw` 返回 1。
