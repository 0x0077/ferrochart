<!-- source: 2ba1529a0a -->
# 繪圖工具

繪圖物件是由使用者或程式碼放置在圖表上的物件：趨勢線、矩形、斐波那契工具、部位、型態、文字等。每個繪圖物件都有位於資料空間（時間與價格）的錨點，因此在平移、縮放或調整圖表大小時，它會固定在 K 線上。FerroChart 自行處理建立、選取、拖曳、刪除與復原/重做；你的頁面只需啟用工具，並視需要回應繪圖事件。

## Drawings 物件

所有繪圖方法都在 `chart.drawings` 上：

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

繪圖物件以數字 id 識別。同一張圖表內的 id 永不重複使用；以復原找回的繪圖物件會恢復其原本的 id。

| 方法 / 屬性 | 作用 |
|---|---|
| `kinds()` | `add` 與 `startTool` 接受的類型（29 種內建類型加上已註冊的類型） |
| `startTool(kind)` / `cancelTool()` / `activeTool` | 互動式建立 |
| `add(data, pane?)` | 加入一個繪圖物件；回傳其 id |
| `get(id)` | 該繪圖物件的 `DrawingData`（類型、錨點、樣式、參數），未知 id 回傳 `null` |
| `ids()` | 所有 id，由下而上 |
| `paneOf(id)` | 繪圖物件所在窗格的 id |
| `setAnchors(id, anchors)` | 移動錨點 |
| `setStyle(id, style)` | 修改部分樣式鍵 |
| `setParam(id, key, value)` | 設定工具參數（`text`、`levels`、`quantity`、`currency`） |
| `select(id)` / `selected` | 選取 |
| `setVisible(id, visible)` / `isVisible(id)` | 顯示或隱藏 |
| `setLocked(id, locked)` / `isLocked(id)` | 鎖定以防止拖曳 |
| `bringToFront(id)` / `sendToBack(id)` | 疊放順序 |
| `remove(id)` | 移除繪圖物件 |
| `undo()` / `redo()` / `canUndo` / `canRedo` / `clearHistory()` | 歷史紀錄 |
| `register(kind, tool)` | 加入以 JavaScript 撰寫的繪圖工具 |

接受 id 的方法遇到未知 id 時會拋出錯誤（`get`、`paneOf`、`isVisible` 與 `isLocked` 除外，它們回傳 `null` 或 `undefined`）。繪圖物件會隨圖表狀態一起儲存與還原（請見[儲存狀態](state.md)）。

## 內建類型

類型名稱是 snake_case 字串。

**線條**

| 類型 | 錨點 | 說明 |
|---|---|---|
| `trend_line` | 2 | 兩錨點之間的線段 |
| `ray` | 2 | 從第一個錨點經過第二個錨點延伸到繪圖區邊緣 |
| `extended_line` | 2 | 穿過兩個錨點，向兩側延伸到繪圖區邊緣 |
| `horizontal_line` | 1 | 在錨點價格處橫跨繪圖區，右側邊緣有價格標籤 |
| `horizontal_ray` | 1 | 從錨點延伸到右側邊緣，附價格標籤 |
| `vertical_line` | 1 | 在錨點時間處縱貫繪圖區 |
| `arrow` | 2 | 在第二個錨點處帶有箭頭的線段 |

**形狀與文字**

| 類型 | 錨點 | 說明 |
|---|---|---|
| `parallel_channel` | 3 | 穿過前兩個錨點的直線，以及穿過第三個錨點的平行線；有填色，並有一條虛線中線 |
| `rectangle` | 2 | 對角兩點；有填色 |
| `ellipse` | 2 | 內切於兩錨點構成的矩形；有填色 |
| `text` | 1 | 從錨點開始的文字。參數 `text`（預設 `'Text'`）。填色不透明時，繪製在 `fill` 顏色的背景上 |
| `callout` | 2 | 位於第二個錨點的文字框，以引線連到第一個錨點。參數 `text`（預設 `'Callout'`）。文字框以線條顏色填滿，文字為白色 |
| `path` | 2 個以上 | 折線；每點擊一次加一個點，以雙擊或 Enter 結束 |
| `brush` | 2 個以上 | 手繪線：按下、拖曳後放開。沒有控制點；只能整體移動 |

**測量與部位**

| 類型 | 錨點 | 說明 |
|---|---|---|
| `price_range` | 2 | 帶底色的區間，顯示從第一個錨點到第二個錨點的價格變化與百分比變化 |
| `date_range` | 2 | 帶底色的區間，顯示 K 線數量與持續時間 |
| `long_position` | 3（點擊 2 次） | 進場（第一個錨點）、目標（第二個）與停損（第三個）。建立時，停損會以進場價為中心與目標對稱。顯示獲利與虧損區域、含價格與百分比的標籤，以及報酬風險比。參數 `quantity` 與 `currency`（請見[圖表交易](#chart-trading)） |
| `short_position` | 3（點擊 2 次） | 與 `long_position` 相同，百分比以空單計算 |

**斐波那契與江恩**

| 類型 | 錨點 | 說明 |
|---|---|---|
| `fib_retracement` | 2 | 對每個水準在 `p2 + (p1 − p2) · level` 處畫一條水準線，標示為 `level (price)`，並以交替的底色帶區隔。參數 `levels`（預設 `[0, 0.236, 0.382, 0.5, 0.618, 0.786, 1]`） |
| `fib_extension` | 3 | 水準位於 `p3 + (p2 − p1) · level`，從第三個錨點開始繪製。參數 `levels`（預設 `[0, 0.382, 0.618, 1, 1.272, 1.618, 2, 2.618]`） |
| `fib_time_zones` | 2 | 在 K 線 `i1 + (i2 − i1) · F` 處的垂直線，F 為斐波那契數 0、1、2、3、5、8、… |
| `gann_fan` | 2 | 從第一個錨點發出的射線，斜率為連到第二個錨點之直線的 1/8 … 8 倍，標示為 `1x8` … `8x1` |
| `pitchfork` | 3 | 安德魯音叉線：從第一個錨點穿過另兩點中點的中線，以及穿過那兩點的平行叉齒；叉齒之間有填色 |
| `schiff_pitchfork` | 3 | 與 `pitchfork` 相同，但原點在價格上往第二個錨點移動一半 |
| `modified_schiff_pitchfork` | 3 | 與 `pitchfork` 相同，但原點位於前兩個錨點的中點 |

**型態與波浪**

| 類型 | 錨點 | 說明 |
|---|---|---|
| `xabcd_pattern` | 5 | X、A、B、C、D 五點，並標示各段之間的回撤比率；XAB 與 BCD 三角形有填色 |
| `head_and_shoulders` | 7 | 左肩、頭部、右肩的標籤，以及穿過第三與第五個錨點的頸線；有填色 |
| `elliott_impulse` | 6 | 標示為 0 到 5 的波浪 |
| `elliott_correction` | 4 | 標示為 0、A、B、C 的波浪 |

`p1`、`p2`、`p3` 依序為各錨點的價格。型態與波浪的標籤在波峰時位於上方，在波谷時位於下方。

## 以互動方式建立繪圖物件

```ts
chart.drawings.startTool('rectangle');
```

`startTool(kind)` 會啟用一個工具。游標在繪圖區上方變成十字形，下一次在任一窗格上按下時就會在那裡開始繪製。未知的類型會拋出錯誤。啟用工具會取消正在進行中的繪製。

繪圖物件如何完成取決於類型：

- **固定數量的錨點**（大多數類型）：第一次按下放置第一個錨點；下一個錨點會跟著指標移動，直到你再次點擊，依此類推直到放置最後一個錨點。單一錨點的類型（`horizontal_line`、`horizontal_ray`、`vertical_line`、`text`）在第一次按下時即完成。前兩個錨點也可以透過按下、拖曳、放開來放置。
- **不定數量**（`path`）：每點擊一次放一個錨點。雙擊或 Enter 結束繪製（雙擊產生的重複點會被捨棄）。結束時至少需要兩個錨點。
- **手繪**（`brush`）：按下、拖曳後放開。每移動 3 CSS px 就新增一個錨點。少於兩個錨點的筆畫會被捨棄。

放置錨點時，x 會吸附到最近的 K 線（超過最後一根 K 線的時間會以外插計算），在磁吸十字游標模式下，y 會吸附到最近的開盤、最高、最低或收盤價。手繪錨點不會吸附。

繪圖物件完成時，它會被選取、送出 `drawingCreated` 事件，並且**解除工具的啟用**：一次 `startTool` 建立一個繪圖物件。若要持續繪製同一類型，請在 `drawingCreated` 監聽器中再次啟用它（請見下方的工具列範例）。

| 按鍵 | 建立期間 |
|---|---|
| Escape | 取消正在進行中的繪製（至少有兩個錨點的 `path` 則改為完成繪製），或解除已啟用的工具 |
| Enter | 完成 `path` |

`cancelTool()` 會解除工具的啟用並捨棄進行中的繪製，不送出事件。`activeTool` 是已啟用的類型，或正在建立的繪圖物件類型；其他情況下為 `undefined`。

建立繪圖物件期間不會送出 `click` 事件。

## 選取與編輯

沒有啟用工具時：

- **按下繪圖物件**會選取它（`drawingSelected`），並顯示其控制點：大多數類型每個錨點一個；部位在進場、目標、停損與右側邊緣各有一個控制點；水平線與垂直線在繪圖區中央有一個；筆刷則沒有。
- **拖曳**繪圖物件會移動它：水平方向以整根 K 線為單位，垂直方向跟隨指標。拖曳控制點會移動該錨點。拖曳完成時送出 `drawingModified`。拖曳期間按 Escape 會將繪圖物件放回原處。
- **按下空白處**會清除選取。
- 命中判定的順序是：先是已選取繪圖物件的控制點，接著是已選取的繪圖物件，然後是其他繪圖物件（由上而下）。
- 隱藏的繪圖物件無法被命中。矩形、橢圓與通道在其外框上可被命中，填色不透明時則在內部任何位置皆可。

在繪圖物件上按下不會造成平移。在鎖定的繪圖物件上按下會選取它，然後平移圖表。

### 鍵盤

canvas 取得焦點時才會接收鍵盤輸入；按下 canvas 即會使其取得焦點。

| 按鍵 | 效果 |
|---|---|
| Delete | 移除已選取的繪圖物件（鎖定的也會移除） |
| Escape | 取消建立、解除工具，或還原目前的拖曳 |
| Enter | 完成正在建立的 `path` |
| Ctrl+Z / ⌘+Z | 復原 |
| Ctrl+Shift+Z / ⌘+Shift+Z、Ctrl+Y / ⌘+Y | 重做 |

Backspace 沒有作用。若要以其他按鍵刪除，請自行在 canvas 上監聽：

```ts
canvas.addEventListener('keydown', (e) => {
  const id = chart.drawings.selected;
  if (e.key === 'Backspace' && id != null) chart.drawings.remove(id);
});
```

## 從程式碼加入繪圖物件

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

- `time` 是 UTC 毫秒（整數）。不必是某根 K 線的時間。
- `price` 以窗格第一個價格系列的單位表示，且必須為有限值。
- 錨點數量必須符合類型：大多數類型須與表中完全一致；部位為 2 或 3 個（給 2 個時，停損會以目標的對稱點加入）；`path` 與 `brush` 為 2 到 4096 個。
- `pane` 預設為主窗格。傳入窗格 id 可在其他窗格上繪製。
- 未指定的樣式鍵採用下方的預設值；類型不使用的參數鍵會被忽略。

遇到未知類型、錨點過少或過多、非有限的價格、未知窗格、無效樣式或無效參數時，`add` 會拋出錯誤且不加入任何東西。從程式碼加入的繪圖物件不會被選取。

`get(id)` 回傳包含所有鍵的儲存格式：`kind`、`anchors`、完整的 `style`，以及含有該類型參數的 `params`（`text` 與 `callout` 為 `text`，斐波那契回撤與延伸為 `levels`，部位若有設定則為 `quantity` 與 `currency`）。將它傳給 `add` 即可複製一個繪圖物件：

```ts
const copy = chart.drawings.get(id);
if (copy) chart.drawings.add(copy, chart.drawings.paneOf(id));
```

`setAnchors(id, anchors)` 會移動繪圖物件。它需要與該繪圖物件相同數量的錨點（已完成的部位為 3 個）。

## 樣式

```ts
chart.drawings.setStyle(id, { line: '#26a69a', lineWidth: 2, lineDash: 'dashed' });
```

| 鍵 | 型別 | 預設值 | 用於 |
|---|---|---|---|
| `line` | `Color` | `#2962ff` | 線條與外框；區間與部位的標籤背景；callout 文字框 |
| `lineWidth` | `number` | `1` | CSS px，大於 0 |
| `lineDash` | `'solid' \| 'dashed' \| 'dotted'` | `'solid'` | 線條的虛線樣式 |
| `fill` | `Color` | `#2962ff`，不透明度 16% | 區域：通道、矩形、橢圓、區間、斐波那契色帶、音叉線、型態三角形、文字背景 |
| `text` | `Color` | `#2962ff` | 沒有背景的文字與標籤 |
| `fontSize` | `number` | `12` | CSS px，文字與標籤 |

`setStyle` 只會修改你傳入的鍵。顏色不可為 `null`；不要填色時請使用 `'transparent'`。部位的獲利與虧損區域使用固定的綠色與紅色。

## 參數

```ts
chart.drawings.setParam(textId, 'text', 'Breakout');
chart.drawings.setParam(fibId, 'levels', [0, 0.5, 1, 1.618]);
```

| 參數 | 類型 | 值 |
|---|---|---|
| `text` | `text`、`callout` | 字串 |
| `levels` | `fib_retracement`、`fib_extension` | 最多 24 個有限數 |
| `quantity` | `long_position`、`short_position` | 大於 0 的有限數；預設不設定 |
| `currency` | `long_position`、`short_position` | 不超過 8 位元組（UTF-8）的字串，寫在金額前；預設為空字串 |

型別錯誤的值會拋出錯誤，且繪圖物件保持不變。樣式與參數的變更會送出 `drawingModified`，並且可以復原。

## 可見性、鎖定與順序

```ts
chart.drawings.setVisible(id, false);   // hidden drawings are not drawn or hit
chart.drawings.setLocked(id, true);     // can be selected and deleted, not dragged
chart.drawings.bringToFront(id);
chart.drawings.sendToBack(id);
console.log(chart.drawings.isVisible(id), chart.drawings.isLocked(id), chart.drawings.ids());
```

隱藏已選取的繪圖物件會清除選取。鎖定不會阻止程式碼呼叫 `setAnchors`、`setStyle` 或 `remove`。可見性、鎖定與順序不會送出事件，也不屬於復原歷史；它們會隨圖表狀態一起儲存。

## 選取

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

移除窗格會移除其上的繪圖物件；若其中有任何繪圖物件，復原歷史會被清除。

## 復原與重做

下列變更無論由使用者或程式碼發起都會被記錄：加入、移除、移動（拖曳、`setAnchors`），以及修改樣式或參數。選取、可見性、鎖定與疊放順序則不會。

```ts
chart.drawings.undo();          // false if there was nothing to undo
chart.drawings.redo();
if (chart.drawings.canUndo) { /* enable the undo button */ }
chart.drawings.clearHistory();
```

歷史紀錄保留最近 256 次變更。新的變更會清除重做清單。`undo` 與 `redo` 會取消進行中的繪製。載入狀態（`loadState`）會清除歷史紀錄。從同步群組收到的繪圖物件不會被記錄。

## 繪圖事件

| 事件 | 內容 | 時機 |
|---|---|---|
| `drawingCreated` | `{ id }` | 繪圖物件由使用者完成、從程式碼加入、經復原/重做還原或被載入 |
| `drawingModified` | `{ id }` | 繪圖物件被移動、變更樣式或修改了參數 |
| `drawingRemoved` | `{ id }` | 繪圖物件被移除 |
| `drawingSelected` | `{ id: number \| null }` | 選取狀態改變 |

事件在發生變更的那一幀之後送達，而不是在方法呼叫內部。請見[十字游標與事件](crosshair-events.md)。

```ts
chart.on('drawingCreated', (e: ChartEventMap['drawingCreated']) => {
  const d = chart.drawings.get(e.id);
  console.log('new', d?.kind, d?.anchors);
});
```

## 範例：工具列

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

由按鈕觸發的復原與重做會在下一幀之後送出 `drawingCreated`、`drawingModified` 或 `drawingRemoved`，進而更新按鈕狀態。

## 圖表交易

多單與空單部位可以顯示數量，選用模組 `@ferrochart/core/trading` 則提供下單列、委託單線、下單按鈕、買賣按鈕、階梯委託單、移動停損、強平價與成交標記。這些工具只回報**意圖**，也就是使用者想做什麼。它們不會發出任何網路請求，也不會保存帳戶或憑證。送出委託、簽章與風險檢查都由你的應用程式負責。

### 部位數量

`long_position` 與 `short_position` 接受參數 `quantity` 與 `currency`。設定數量後，目標與停損標籤會顯示百分比與損益金額（價差 × 數量），不再顯示價格；進場標籤則顯示方向、數量與報酬風險比。`currency` 是寫在金額前的貨幣符號。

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

`riskQuantity` 計算從 `entry` 到 `stop` 剛好虧損 `risk` 的數量，並向下取整為 `step`（選填）的倍數。沒有可用數量時傳回 0：價差為零、沒有風險金額，或不足一個 `step`。

```ts
import { riskQuantity } from '@ferrochart/core/trading';

riskQuantity({ entry: 100, stop: 98, risk: 500, step: 0.1 }); // 250
```

### 下單列

`createTradeTicket(chart, series, options)` 會在選取的部位旁顯示一張卡片，包含方向、數量、風險金額與下單按鈕。它會插入在畫布之後，因此畫布的父元素應設定定位（`position: relative`）。畫布寬度小於 480 CSS 像素時，如果父元素在畫布下方留有空間（約 96 像素），卡片會固定在畫布下方，否則覆蓋在畫布底部。

| 選項 | 意義 |
|---|---|
| `canvas` | 圖表的畫布；必填 |
| `onPlaceOrder(intent)` | 按下按鈕時呼叫，按鈕會等待傳回的 Promise；若被拒絕，會顯示其錯誤訊息。必填 |
| `risk` | 觸及停損時虧損的金額；用來計算未設定數量的部位 |
| `currency` | 繪圖物件上寫在金額前的貨幣符號，最多 8 位元組 |
| `priceStep` | 意圖中的價格會取整為它的倍數 |
| `quantityStep` | 數量為它的倍數 |
| `text` | 卡片的文字，供翻譯使用：`long`、`short`、`quantity`、`risk`、`placeOrder`、`placing`、`failed` |

依風險計算的部位會隨進場價與停損價調整數量，直到使用者輸入數量為止；再輸入風險金額則恢復依風險計算。部位有數量，且目標與停損位於進場價的正確一側時，按鈕才可使用。意圖包含 `side`（`'buy'` 或 `'sell'`）、`entry`、`target`、`stop`、`quantity` 與 `drawing`（部位繪圖物件的 id）。

### 委託單線

`createTradingLines(chart, series, options?)` 管理委託單、持有部位、停利與停損的[價格線](markers.md#price-lines)。`set(line)` 會加入一條線，或取代 `id` 相同的線；`get(id)`、`ids()` 與 `remove(id)` 用於讀取與移除。

| 欄位 | 意義 |
|---|---|
| `id` | 自訂 id，字串或數字 |
| `kind` | `'order'`、`'position'`、`'takeProfit'`、`'stopLoss'` 或 `'liquidation'`（橘色實線） |
| `price` | 價格，必須為有限值 |
| `quantity` | 顯示在預設標題中 |
| `title` | 右端的文字；預設為類型與數量 |
| `color` | 預設為該類型的顏色 |
| `draggable` | 預設 `true`，持有部位與強平價為 `false` |

使用者拖曳一條線並放開後，會呼叫 `onModify({ id, kind, from, price })`。在傳回的 Promise 完成之前，這條線無法再次拖曳。Promise 被拒絕或傳回 `false` 時，線會回到 `from`；`onError(error, id)` 會收到拒絕的原因。期間由你 `set` 或移除的線會保持你設定的狀態。沒有 `onModify` 時，線無法拖曳。`priceStep` 會將拖曳的價格取整。

### 「+」下單按鈕

`createOrderButton(chart, series, options)` 會在主窗格的價格軸旁、十字游標所在的高度顯示一個「+」。點選它，或在繪圖區的空白處按右鍵，會開啟一個選單，列出在該價格下合理的兩種委託單：低於最新價時為買進限價與賣出停損，高於最新價時為賣出限價與買進停損，等於最新價時為買進限價與賣出限價。在繪圖物件、價格線或座標軸上按右鍵時，交由頁面處理。在觸控螢幕上，長按會顯示十字游標與「+」，手指放開後它們仍會保留。

| 選項 | 意義 |
|---|---|
| `canvas` | 圖表的畫布；其父元素應設定定位。必填 |
| `lastPrice()` | 最新成交價；不為正數時不提供任何委託單。必填 |
| `onOrder(intent)` | 接收 `{ side, type: 'limit' \| 'stop', price, quantity }`。選單會等待傳回的 Promise；若被拒絕，會顯示其錯誤訊息。必填 |
| `quantity` | 一個數字，或傳回數字的函式（例如讀取你自己的輸入欄位）；不為正數時選單項目無法使用。必填 |
| `priceStep` | 價格會取整為它的倍數，並依它的小數位數顯示 |
| `formatPrice(price)` | 選單中價格的文字 |
| `text` | 翻譯：`buyLimit`、`sellLimit`、`buyStop`、`sellStop`、`add`（「+」的無障礙名稱）、`failed` |

選單具有 `role="menu"`：方向鍵移動，Enter 選擇，Escape、點選選單外部或平移圖表會關閉選單。`open(price)` 可從你自己的控制項開啟選單，`close()` 則關閉選單。

### 買賣按鈕

`createQuickTrade(chart, options)` 會在繪圖區左上方放置一個賣出按鈕（以買價）與一個買進按鈕（以賣價），兩者之間是價差與數量輸入欄位。每次點選都會將市價委託單 `{ side, type: 'market', quantity }` 傳給 `onOrder`。價格由你的行情透過 `setQuote({ bid, ask })` 提供；沒有報價（`setQuote(null)`）或沒有數量時，按鈕無法使用。預設情況下，第一次點選會讓按鈕進入待確認狀態（顯示 Confirm），3 秒內再次點選才會送出；Escape 會取消。傳入 `confirm: false` 則第一次點選就會送出。

| 選項 | 意義 |
|---|---|
| `canvas` | 圖表的畫布；其父元素應設定定位。必填 |
| `onOrder(intent)` | 送出委託單；按鈕會等待傳回的 Promise，若被拒絕，會顯示其錯誤訊息。必填 |
| `quantity` | 初始數量；使用者可以修改，`quantity` 用於讀取或設定它 |
| `quantityStep` | 輸入的數量會無條件捨去為它的倍數 |
| `confirm` | 預設 `true` |
| `priceStep` | 價格依它的小數位數顯示；預設顯示 6 位有效數字 |
| `formatPrice(price)` | 買價、賣價與價差的文字；優先於 `priceStep` |
| `text` | 翻譯：`buy`、`sell`、`confirm`、`quantity`、`spread`、`failed` |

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

### 畫線觸發

選用模組 `@ferrochart/core/trading-trigger` 會在價格到達或穿越一條畫出的線時觸發：是委託單還是警示，取決於你的 `onTrigger` 做什麼。`createLineTrigger(chart, drawingId, options)` 會監看 `trend_line`（兩錨點之間）、`ray`（從第一個錨點經過第二個錨點）、`extended_line`、`horizontal_line` 或 `horizontal_ray`（從其錨點開始）。其他類型會擲出 `TypeError`。

每收到一個價格就呼叫 `update(time, price)`，其中 `time` 通常是該價格所在 K 線的開盤時間；它會傳回是否觸發。線在某個時間的價格與圖表一致：在 K 線之間以及資料之外依畫出的樣子保持直線，在對數座標軸上則是對數價格中的直線。`lineAt(time)` 會傳回該價格，在線段或射線之外傳回 `null`。

| 選項 | 意義 |
|---|---|
| `mode` | `'touch'`（預設）：價格到達或穿越該線。`'crossUp'`：從下方到達線上或線的上方。`'crossDown'`：從上方到達線上或線的下方。`'close'`：只計入 `closed` 為 true 的更新（`update(time, price, true)`），且收盤價位於與上一次相反的一側 |
| `once` | 預設 `true`：觸發後停止（`active` 變為 `false`） |
| `onTrigger(event)` | 接收 `{ drawing, mode, time, price, line }`。同步呼叫；它擲出的錯誤會交給 `update` 的呼叫端。必填 |

第一次更新只記錄基準；價格位於線段之外後的第一次更新，以及使用者移動線之後的第一次更新也是如此：把線拖過價格不會觸發。繪圖物件被移除後，觸發器便不再作用。`destroy()` 會移除其監聽器。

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

同一模組中的 `logicalIndexOf(chart, time)` 會依相同規則求出任意時間的邏輯索引。

### 階梯委託單

`ladderOrders(options)` 將一個數量拆成 `count`（1–1000）筆限價委託單，價格從最接近市價的 `from` 到 `to` 等距分布。它會傳回意圖 `{ side, type: 'limit', price, quantity }`，不會送出任何內容；送出前可以用委託單線預覽。

| 選項 | 意義 |
|---|---|
| `side` | `'buy'` 或 `'sell'` |
| `from`、`to` | 第一筆（最近）與最後一筆（最遠）委託單的價格 |
| `count` | 委託單筆數，1–1000 |
| `total` | 各筆委託單分攤的數量；總和不會超過它 |
| `distribution` | `'flat'`（預設，均分）、`'linear'`（1, 2, …, n）或 `'geometric'`（`ratio` 的 k 次方） |
| `ratio` | 用於 `'geometric'`；預設 1.5 |
| `priceStep` | 價格會取整為它的倍數 |
| `quantityStep` | 數量會無條件捨去為它的倍數；餘數歸入最遠的委託單 |

取整後價格相同的委託單會合併，沒有數量的委託單會被捨棄，因此筆數可能少於 `count`。若要建立網格，請在市價下方與上方各呼叫一次。成交後重新掛出網格委託單由你的應用程式負責。

```ts
import { ladderOrders } from '@ferrochart/core/trading';

ladderOrders({ side: 'buy', from: 99, to: 95, count: 5, total: 1, distribution: 'linear', quantityStep: 0.01 });
// 99 × 0.06, 98 × 0.13, 97 × 0.2, 96 × 0.26, 95 × 0.35
```

### 移動停損

`trailingStop(options)` 讓停損與市價保持 `distance`（價差）或 `percent`（1 = 1%）的距離。停損移動時 `update(price)` 會傳回新的停損價，否則傳回 `null`；`stop` 與 `active` 用於讀取狀態。停損只會朝有利於部位的方向移動：多單（`side: 'buy'`）在價格下方，空單在價格上方。設定 `activation` 時，價格到達該水準後才開始追蹤；`stop` 是初始停損；`priceStep` 會將停損朝遠離市價的方向取整。不是正有限值的價格會被忽略。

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

### 強平價

`liquidationPrice({ side, entry, quantity, margin, maintenanceRate })` 估算逐倉保證金的線性合約會在什麼價格被強制平倉，只考慮單一維持保證金率，不計手續費：多單為 `(entry − margin / quantity) / (1 − maintenanceRate)`，空單為 `(entry + margin / quantity) / (1 + maintenanceRate)`。結果不為正時傳回 `null`。各交易所的規則不同（手續費、保證金級距、全倉保證金），因此應優先使用交易所回報的價格，本函式用於預覽。

```ts
import { liquidationPrice } from '@ferrochart/core/trading';

// 10× long: 1 BTC at 60,000 with 6,000 margin, 0.5% maintenance.
const liq = liquidationPrice({ side: 'buy', entry: 60_000, quantity: 1, margin: 6_000, maintenanceRate: 0.005 });
if (liq !== null) lines.set({ id: 'liq', kind: 'liquidation', price: liq }); // ≈ 54,271
```

### 成交標記

`tradeMarkers(fills, options?)` 將成交 `{ id?, time, price, quantity, side }` 轉換為位於成交價的[標記](markers.md)：買進為向上箭頭，賣出為向下箭頭。同一根 K 線上同一方向的成交會合併為依數量加權的平均價，每個標記會在 `fills` 中保留其成交，`click` 與 `markerHover` 會將其傳回。標記中第一筆成交的整數 `id` 會成為該標記的 `id`。`setMarkers` 會取代一個系列的所有標記，因此請與你自己的標記合併。

| 選項 | 意義 |
|---|---|
| `times` | K 線的開盤時間，遞增排列（例如你的 `time` 欄）。成交會移到其發生時所在的 K 線，早於第一根 K 線的成交會被捨棄。未設定時只合併時間相同的成交 |
| `buyColor`、`sellColor` | 預設 `'#26a69a'` 與 `'#ef5350'` |
| `size` | 直徑，單位為 CSS 像素，4–64 |
| `text` | `(m) => string`，`m` 包含 `side`、`price`、`quantity` 與 `fills`；預設 `'B 2'` 或 `'S 2'`；`false` 表示不顯示 |

```ts
import { tradeMarkers } from '@ferrochart/core/trading';

candles.setMarkers([...myMarkers, ...tradeMarkers(fills, { times: bars.time })]);
```

### 範例：從部位到委託單

請在 `chart.destroy()` 之前，對下單列、委託單線、觸發器與其他工具呼叫 `destroy()`。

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

## 自訂工具

`chart.drawings.register(kind, tool)` 會加入一個以 JavaScript 撰寫的繪圖工具。工具會說明自己的建立方式（`anchorCount`：點擊次數、`{ open: min }` 或 `'freehand'`），並從 `build(ctx)` 回傳繪圖指令；可選的 `hitTest` 決定按下時命中什麼。此類型可供這張圖表的 `add`、`startTool` 與 `loadState` 使用；內建類型無法被取代。請見[外掛](plugins.md#drawing-tools)。
