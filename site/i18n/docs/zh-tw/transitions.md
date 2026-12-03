<!-- source: 9177015f91 -->
# 轉場動畫

替換圖表資料（換週期、換圖表類型、換商品）時，新畫面通常會立刻出現。轉場動畫把這次切換變成一段短動畫，從螢幕上的畫面過渡到新畫面。本章介紹轉場期間哪些內容會動、如何啟動轉場，以及它的限制。

## 哪些內容會動

啟動轉場時可以使用 `kind: 'morph'`（預設）或 `kind: 'fade'`。

**切換週期（morph）。** 每根舊 K 線都會與時間區間和它重疊的所有新 K 線配對：

- 多根舊 K 線合併成一根新 K 線（1m 到 5m）。
- 一根舊 K 線拆分成多根新 K 線（5m 到 1m）。
- 跨越新週期邊界的舊 K 線會流入兩側的新 K 線。因此任意兩個週期之間都能轉場，包括彼此無法整除的週期，例如 45m 與 1h。

K 線間距保持不變，視圖右邊緣的時間也維持不動。所以切換到較長的週期會顯示較長的時間區段，鏡頭隨之拉遠；切換到較短的週期則會拉近。價格軸同時移動到新的範圍。

**切換圖表類型（morph）。** K 線收縮到收盤價並變成折線，折線也能展開成 K 線。K 線、Heikin-Ashi 與 OHLC 棒之間可以互相變形。

**切換商品（fade）。** 兩個商品的價格毫無關聯，所以不做任何配對。價格軸立刻切換到新商品的範圍，舊畫面在新畫面之上淡出。

無論哪種方式，轉場的最後一幀都與不使用轉場直接切換得到的畫面完全相同。標記、繪圖、價格線與座標軸標籤都會跟著移動的視圖。

## 啟動轉場

呼叫 `chart.beginTransition(options?)`，然後在下一幀繪製之前修改資料：`setData`、`addSeries`（以及其他 `add*Series` 方法）、`series.remove()` 與 `addIndicator`。直到下一幀之前的所有修改都屬於這次轉場。

| 選項 | 型別 | 預設值 | 意義 |
|---|---|---|---|
| `duration` | `number` | `350` | 長度（毫秒）；0 表示立即切換 |
| `kind` | `'morph' \| 'fade'` | `'morph'` | `'morph'` 用於週期與圖表類型，`'fade'` 用於商品 |

長度無效（負數或非有限值）或 kind 未知時會擲出例外。

| 方法 | 作用 |
|---|---|
| `beginTransition(options?)` | 為下一幀之前的修改啟動一次轉場 |
| `finishTransition()` | 立即結束轉場並顯示新畫面 |
| `transitionProgress()` | 執行中轉場的進度，從 0 到 1，隨時間線性變化（套用緩動之前）；沒有轉場時為 `null` |

### 範例：切換週期

這裡頁面保存一分鐘 K 線，並把它們彙總成所選週期。從後端載入新週期的 K 線也是同樣的做法：在 `setData` 之前呼叫 `beginTransition`。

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

如果 K 線來自伺服器，請先取得資料，等資料到達後再啟動轉場，這樣動畫就不必等待網路：

```ts
async function loadPeriod(period: string) {
  const bars = await fetchBars('BTCUSD', period); // your backend
  chart.beginTransition({ duration: 400 });
  candles.setData(bars);
}
```

### 範例：切換圖表類型

要從 K 線切換到收盤價折線，先移除 K 線系列，再新增一個時間相同的折線系列：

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

K 線、Heikin-Ashi 與 OHLC 棒之間也用同樣的方式切換。

### 範例：切換商品

```ts
async function loadSymbol(symbol: string) {
  const bars = await fetchBars(symbol, '1h');
  chart.beginTransition({ kind: 'fade' });
  candles.setData(bars);
}
```

### 由頁面計算的指標系列

用 `addIndicator` 新增的指標會跟著其來源系列。如果你的頁面自行根據 K 線計算系列（例如畫成折線系列的移動平均線），請在同一次轉場中、在主系列的 `setData` 之前替換或清除它們：

```ts
chart.beginTransition();
sma.setData(computeSma(newBars, 20)); // or sma.remove()
candles.setData(newBars);
```

所有系列共用一條時間軸。仍保留舊 K 線時間上數值的系列會把這些時間留在時間軸上，新 K 線就無法得到你預期的間距。

## 中斷

- 手勢會立即結束執行中的轉場，並停在新畫面：按下、滾輪、雙指縮放、按鍵、雙擊。移動指標不會；轉場期間十字游標會隱藏，結束時再出現。
- `finishTransition()` 從程式中結束轉場。
- 在週期切換過程中再次呼叫 `beginTransition`（使用者快速連續點選多個週期）時，下一次轉場會從當時螢幕上的畫面開始，因此動作不會跳動。執行中的類型切換或淡入淡出則會先跳到終點。

## 減少動態效果

當系統要求減少動態效果（`prefers-reduced-motion: reduce`）時，`beginTransition` 會立即切換。若仍要播放動畫，請在建立圖表時傳入 `respectReducedMotion: false`：

```ts
const chart = await FerroChart.create(canvas, { respectReducedMotion: false });
```

## 限制

- 區域圖與基準線系列（以及點圖與階梯線）不會從一種類型變形成另一種類型。轉場期間它們照常以新資料繪製。
- 可見的 K 線非常多時（圖表寬度上每個像素有好幾根），K 線會立即切換，只有鏡頭與價格軸有動畫。

若希望價格軸在轉場之後、即時更新期間以及平移時也平滑移動，請參見[平滑](price-scale.md#smoothing)。

## Python

```python
chart.begin_transition()                      # duration=350, kind="morph"
candles.set_data(df_45m)

chart.begin_transition(duration=500, kind="fade")
candles.set_data(other_symbol)

chart.finish_transition()
p = chart.transition_progress()               # 0.0 to 1.0, None when none runs
```

長度為 0 或更小時會立即切換。`to_png` 與 `render_png` 會先結束執行中的轉場：圖片沒有時鐘，所以顯示的是新畫面。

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

轉場會隨你傳給 `build_frame` 的 `now_ms` 推進，執行期間 `is_animating()` 為 true。長度為 0、負數或 `NaN` 時會立即切換。

## C

```c
ferrochart_begin_transition(chart, 350.0f, FERROCHART_TRANSITION_MORPH);
ferrochart_set_data_ohlc(chart, candles, time, open, high, low, close, vol, n);

/* FERROCHART_TRANSITION_FADE for a symbol switch */

ferrochart_finish_transition(chart);

float p;
ferrochart_transition_progress(chart, &p);    /* 0 to 1; -1 when none */
```

轉場會隨你傳給 `ferrochart_render` 或 `ferrochart_render_rgba` 的 `now_ms` 推進；執行期間 `ferrochart_needs_redraw` 傳回 1。
