<!-- source: 2ba1529a0a -->
# 描画ツール

描画オブジェクトとは、ユーザーまたはコードによってチャート上に配置されるオブジェクトです。トレンドライン、矩形、フィボナッチ系ツール、ポジション、パターン、テキストなどがあります。各描画オブジェクトはデータ空間（時刻と価格）にアンカーを持つため、チャートをパン、ズーム、リサイズしても足に固定されたままです。作成、選択、ドラッグ、削除、アンドゥ/リドゥはFerroChartが処理します。ページ側はツールを有効にし、必要に応じて描画イベントに反応するだけです。

## Drawingsオブジェクト

描画関連のメソッドはすべて`chart.drawings`にあります。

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

描画オブジェクトは数値のidで識別されます。idはチャート内で再利用されることはなく、アンドゥで描画オブジェクトが復活した場合は元のidが復元されます。

| メソッド / プロパティ | 機能 |
|---|---|
| `kinds()` | `add`と`startTool`が受け付ける種類（組み込みの29種類と登録済みのもの） |
| `startTool(kind)` / `cancelTool()` / `activeTool` | インタラクティブな作成 |
| `add(data, pane?)` | 描画オブジェクトを追加し、そのidを返す |
| `get(id)` | 描画オブジェクトの`DrawingData`（種類、アンカー、スタイル、パラメーター）。未知のidには`null` |
| `ids()` | すべてのid（下から上の順） |
| `paneOf(id)` | 描画オブジェクトのペインid |
| `setAnchors(id, anchors)` | アンカーを移動する |
| `setStyle(id, style)` | スタイルの一部のキーを変更する |
| `setParam(id, key, value)` | ツールのパラメーター（`text`、`levels`、`quantity`、`currency`）を設定する |
| `select(id)` / `selected` | 選択 |
| `setVisible(id, visible)` / `isVisible(id)` | 表示・非表示 |
| `setLocked(id, locked)` / `isLocked(id)` | ドラッグに対するロック |
| `bringToFront(id)` / `sendToBack(id)` | 重なり順 |
| `remove(id)` | 描画オブジェクトを削除する |
| `undo()` / `redo()` / `canUndo` / `canRedo` / `clearHistory()` | 履歴 |
| `register(kind, tool)` | JavaScriptで書いた描画ツールを追加する |

idを受け取るメソッドは、未知のidに対して例外をthrowします（ただし`get`、`paneOf`、`isVisible`、`isLocked`は`null`または`undefined`を返します）。描画オブジェクトはチャートの状態と一緒に保存・復元されます（[状態の保存](state.md)を参照）。

## 組み込みの種類

種類の名前はsnake_caseの文字列です。

**ライン**

| 種類 | アンカー | 備考 |
|---|---|---|
| `trend_line` | 2 | アンカー間の線分 |
| `ray` | 2 | 最初のアンカーから2番目のアンカーを通ってプロットの端まで |
| `extended_line` | 2 | 両方のアンカーを通り、プロットの両端まで |
| `horizontal_line` | 1 | アンカーの価格でプロットを横断し、右端に価格ラベルを表示 |
| `horizontal_ray` | 1 | アンカーから右端まで、価格ラベル付き |
| `vertical_line` | 1 | アンカーの時刻でプロットを縦断 |
| `arrow` | 2 | 2番目のアンカーに矢じりが付いた線分 |

**図形とテキスト**

| 種類 | アンカー | 備考 |
|---|---|---|
| `parallel_channel` | 3 | 最初の2つのアンカーを通るラインと、3番目のアンカーを通るその平行線。塗りつぶしと破線の中央線付き |
| `rectangle` | 2 | 対角の2隅。塗りつぶしあり |
| `ellipse` | 2 | 2つのアンカーが作る矩形に内接。塗りつぶしあり |
| `text` | 1 | アンカーから始まるテキスト。パラメーター`text`（デフォルト`'Text'`）。fillが透明でない場合は`fill`色の背景上に描画 |
| `callout` | 2 | 2番目のアンカーにテキストボックスを置き、最初のアンカーへの引き出し線を引く。パラメーター`text`（デフォルト`'Callout'`）。ボックスはラインの色で塗られ、テキストは白 |
| `path` | 2以上 | ポリライン。1点ごとに1クリックし、ダブルクリックまたはEnterで終了 |
| `brush` | 2以上 | フリーハンドの線：押してドラッグし、離す。ハンドルはなく、全体として移動 |

**計測とポジション**

| 種類 | アンカー | 備考 |
|---|---|---|
| `price_range` | 2 | 網掛けした範囲に、最初のアンカーから2番目のアンカーまでの価格変化と変化率を表示 |
| `date_range` | 2 | 網掛けした範囲に、足の本数と期間を表示 |
| `long_position` | 3（2クリック） | エントリー（最初のアンカー）、利確目標（2番目）、損切り（3番目）。作成時、損切りはエントリーを中心に利確目標と対称な位置に置かれます。損益エリア、価格と変化率のラベル、リスクリワード比を表示。パラメーター`quantity`と`currency`（[チャートトレード](#chart-trading)を参照） |
| `short_position` | 3（2クリック） | `long_position`と同様で、変化率は売りポジションとして計算 |

**フィボナッチとギャン**

| 種類 | アンカー | 備考 |
|---|---|---|
| `fib_retracement` | 2 | 各レベルについて`p2 + (p1 − p2) · level`にレベルラインを引き、`level (price)`のラベルと交互の網掛けバンドを表示。パラメーター`levels`（デフォルト`[0, 0.236, 0.382, 0.5, 0.618, 0.786, 1]`） |
| `fib_extension` | 3 | 3番目のアンカーから`p3 + (p2 − p1) · level`にレベルを描画。パラメーター`levels`（デフォルト`[0, 0.382, 0.618, 1, 1.272, 1.618, 2, 2.618]`） |
| `fib_time_zones` | 2 | フィボナッチ数F = 0, 1, 2, 3, 5, 8, …について、足`i1 + (i2 − i1) · F`の位置に垂直線 |
| `gann_fan` | 2 | 最初のアンカーから、2番目のアンカーへのラインの傾きの1/8〜8倍の傾きを持つ放射線。ラベルは`1x8`〜`8x1` |
| `pitchfork` | 3 | アンドリューのピッチフォーク：最初のアンカーから他の2つのアンカーの中点を通る中央線と、その2つを通る平行線。平行線の間は塗りつぶし |
| `schiff_pitchfork` | 3 | `pitchfork`と同様だが、起点を価格方向に2番目のアンカーへ半分だけ寄せる |
| `modified_schiff_pitchfork` | 3 | `pitchfork`と同様だが、起点を最初の2つのアンカーの中点に置く |

**パターンと波動**

| 種類 | アンカー | 備考 |
|---|---|---|
| `xabcd_pattern` | 5 | 点X、A、B、C、Dと各レッグ間のリトレースメント比率。XABとBCDの三角形は塗りつぶし |
| `head_and_shoulders` | 7 | 左肩、頭、右肩のラベルと、3番目と5番目のアンカーを通るネックライン。塗りつぶしあり |
| `elliott_impulse` | 6 | 0〜5のラベルが付いた波動 |
| `elliott_correction` | 4 | 0、A、B、Cのラベルが付いた波動 |

`p1`、`p2`、`p3`は順にアンカーの価格です。パターンと波動のラベルは、山では上に、谷では下に表示されます。

## インタラクティブな作成

```ts
chart.drawings.startTool('rectangle');
```

`startTool(kind)`はツールを有効にします。プロット上のカーソルが十字になり、次にいずれかのペインを押すとそこで描画が始まります。未知の種類を指定すると例外がthrowされます。ツールを有効にすると、作成中の描画はキャンセルされます。

描画の完了方法は種類によって異なります。

- **アンカー数が固定**（ほとんどの種類）：最初に押した位置に最初のアンカーが置かれ、次のアンカーはもう一度クリックするまでポインターに追従します。これを最後のアンカーが置かれるまで繰り返します。アンカーが1つの種類（`horizontal_line`、`horizontal_ray`、`vertical_line`、`text`）は最初に押した時点で完了します。最初の2つのアンカーは、押してドラッグし、離すことでも配置できます。
- **可変個数**（`path`）：アンカーごとに1クリックします。ダブルクリックまたはEnterで終了します（ダブルクリックによる重複点は除かれます）。終了には2つ以上のアンカーが必要です。
- **フリーハンド**（`brush`）：押してドラッグし、離します。3 CSS px移動するごとにアンカーが追加されます。アンカーが2つ未満のストロークは破棄されます。

アンカーの配置中、xは最も近い足にスナップし（最後の足より後の時刻は外挿されます）、クロスヘアがマグネットモードのときはyも最も近い始値・高値・安値・終値にスナップします。フリーハンドのアンカーはスナップしません。

描画が完了すると、その描画オブジェクトが選択され、`drawingCreated`イベントが送られ、**ツールは無効になります**。1回の`startTool`で作成できる描画オブジェクトは1つです。同じ種類を続けて描くには、`drawingCreated`リスナーの中でツールを再び有効にしてください（後述のツールバーの例を参照）。

| キー | 作成中の動作 |
|---|---|
| Escape | 作成中の描画をキャンセルする（アンカーが2つ以上ある`path`は代わりに完了する）、または有効なツールを無効にする |
| Enter | `path`を完了する |

`cancelTool()`はツールを無効にし、作成中の描画を破棄します。イベントは送られません。`activeTool`は有効なツールの種類、または作成中の描画の種類で、それ以外の場合は`undefined`です。

描画の作成中は`click`イベントは送られません。

## 選択と編集

ツールが有効でないとき：

- **描画オブジェクトを押す**と選択されます（`drawingSelected`）。ハンドルが表示されます。ほとんどの種類ではアンカーごとに1つ、ポジションではエントリー、利確目標、損切り、右端にハンドルがあり、水平線と垂直線ではプロットの中央に1つ、ブラシにはハンドルがありません。
- 描画オブジェクトを**ドラッグ**すると移動します。水平方向は足単位で、垂直方向はポインターに追従します。ハンドルをドラッグするとそのアンカーが移動します。ドラッグが終わると`drawingModified`が送られます。ドラッグ中にEscapeを押すと描画オブジェクトは元に戻ります。
- **何もない場所を押す**と選択が解除されます。
- ヒット判定は、選択中の描画オブジェクトのハンドル、選択中の描画オブジェクト、その他の描画オブジェクト（上から順）の順に行われます。
- 非表示の描画オブジェクトはヒットしません。矩形、楕円、チャネルは輪郭でヒットし、塗りが透明でない場合は内部のどこでもヒットします。

描画オブジェクトを押してもパンにはなりません。ロックされた描画オブジェクトを押すと、それが選択され、そのままチャートがパンします。

### キーボード

canvasはフォーカスがあるときにキーボード入力を受け取ります。押されたときにフォーカスされます。

| キー | 動作 |
|---|---|
| Delete | 選択中の描画オブジェクトを削除する（ロックされたものも含む） |
| Escape | 作成をキャンセルする、ツールを無効にする、または現在のドラッグを元に戻す |
| Enter | 作成中の`path`を完了する |
| Ctrl+Z / ⌘+Z | アンドゥ |
| Ctrl+Shift+Z / ⌘+Shift+Z、Ctrl+Y / ⌘+Y | リドゥ |

Backspaceは何もしません。別のキーで削除するには、自分でcanvasのイベントを監視してください。

```ts
canvas.addEventListener('keydown', (e) => {
  const id = chart.drawings.selected;
  if (e.key === 'Backspace' && id != null) chart.drawings.remove(id);
});
```

## コードからの追加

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

- `time`はUTCのミリ秒（整数）です。足の時刻である必要はありません。
- `price`はペインの最初の価格シリーズの単位で、有限の値である必要があります。
- アンカーの数は種類に合っている必要があります。ほとんどの種類は表のとおりちょうどその数、ポジションは2または3（2の場合、損切りは利確目標と対称な位置に追加されます）、`path`と`brush`は2〜4096です。
- `pane`のデフォルトはメインペインです。別のペインに描画するにはペインidを渡します。
- 省略したスタイルのキーは後述のデフォルト値になります。種類が使わないパラメーターのキーは無視されます。

未知の種類、アンカーの過不足、有限でない価格、未知のペイン、無効なスタイル、無効なパラメーターの場合、`add`は例外をthrowし、何も追加しません。コードから追加した描画オブジェクトは選択されません。

`get(id)`は、すべてのキーを含む保存形式を返します。`kind`、`anchors`、完全な`style`、そして種類のパラメーターを含む`params`（`text`と`callout`の`text`、フィボナッチ・リトレースメントとエクステンションの`levels`、設定されている場合はポジションの`quantity`と`currency`）です。これを`add`に渡すと描画オブジェクトをコピーできます。

```ts
const copy = chart.drawings.get(id);
if (copy) chart.drawings.add(copy, chart.drawings.paneOf(id));
```

`setAnchors(id, anchors)`は描画オブジェクトを移動します。描画オブジェクトが持つのと同じ数のアンカーが必要です（完成したポジションなら3）。

## スタイル

```ts
chart.drawings.setStyle(id, { line: '#26a69a', lineWidth: 2, lineDash: 'dashed' });
```

| キー | 型 | デフォルト | 用途 |
|---|---|---|---|
| `line` | `Color` | `#2962ff` | ラインと輪郭、範囲とポジションのラベル背景、コールアウトのボックス |
| `lineWidth` | `number` | `1` | CSS px、0より大きい値 |
| `lineDash` | `'solid' \| 'dashed' \| 'dotted'` | `'solid'` | ラインの破線パターン |
| `fill` | `Color` | 不透明度16%の`#2962ff` | 領域：チャネル、矩形、楕円、範囲、フィボナッチのバンド、ピッチフォーク、パターンの三角形、テキストの背景 |
| `text` | `Color` | `#2962ff` | 背景のないテキストとラベル |
| `fontSize` | `number` | `12` | CSS px、テキストとラベル |

`setStyle`は渡したキーだけを変更します。色に`null`は指定できません。塗りなしにするには`'transparent'`を使います。ポジションの損益エリアの色は緑と赤で固定です。

## パラメーター

```ts
chart.drawings.setParam(textId, 'text', 'Breakout');
chart.drawings.setParam(fibId, 'levels', [0, 0.5, 1, 1.618]);
```

| パラメーター | 種類 | 値 |
|---|---|---|
| `text` | `text`、`callout` | 文字列 |
| `levels` | `fib_retracement`、`fib_extension` | 最大24個の有限の数値 |
| `quantity` | `long_position`、`short_position` | 0より大きい有限の数値。デフォルトは未設定 |
| `currency` | `long_position`、`short_position` | 8バイト以内（UTF-8）の文字列。金額の前に表示。デフォルトは空 |

型が誤っている値は例外をthrowし、描画オブジェクトは変更されません。スタイルとパラメーターの変更は`drawingModified`を送り、アンドゥできます。

## 表示、ロック、重なり順

```ts
chart.drawings.setVisible(id, false);   // hidden drawings are not drawn or hit
chart.drawings.setLocked(id, true);     // can be selected and deleted, not dragged
chart.drawings.bringToFront(id);
chart.drawings.sendToBack(id);
console.log(chart.drawings.isVisible(id), chart.drawings.isLocked(id), chart.drawings.ids());
```

選択中の描画オブジェクトを非表示にすると、選択が解除されます。ロックしても、コードからの`setAnchors`、`setStyle`、`remove`は妨げられません。表示、ロック、重なり順の変更はイベントを送らず、アンドゥ履歴にも含まれませんが、チャートの状態と一緒に保存されます。

## 選択

```ts
chart.drawings.select(id);      // selects it and shows its handles
chart.drawings.select(null);    // clears the selection
const sel = chart.drawings.selected; // the selected id, or undefined
```

## 削除

```ts
chart.drawings.remove(id);
for (const d of chart.drawings.ids()) chart.drawings.remove(d); // remove all
```

ペインを削除すると、その描画オブジェクトも削除されます。描画オブジェクトがあった場合、アンドゥ履歴はクリアされます。

## アンドゥとリドゥ

ユーザーによるものかコードによるものかにかかわらず、次の変更が記録されます：追加、削除、移動（ドラッグ、`setAnchors`）、スタイルやパラメーターの変更。選択、表示、ロック、重なり順は記録されません。

```ts
chart.drawings.undo();          // false if there was nothing to undo
chart.drawings.redo();
if (chart.drawings.canUndo) { /* enable the undo button */ }
chart.drawings.clearHistory();
```

履歴は直近256件の変更を保持します。新しい変更を行うとリドゥのリストはクリアされます。`undo`と`redo`は作成中の描画をキャンセルします。状態を読み込む（`loadState`）と履歴はクリアされます。同期グループから受け取った描画オブジェクトは記録されません。

## 描画イベント

| イベント | ペイロード | タイミング |
|---|---|---|
| `drawingCreated` | `{ id }` | ユーザーによる描画の完了、コードからの追加、アンドゥ/リドゥによる復元、または読み込み |
| `drawingModified` | `{ id }` | 移動、スタイル変更、またはパラメーター変更 |
| `drawingRemoved` | `{ id }` | 削除 |
| `drawingSelected` | `{ id: number \| null }` | 選択の変更 |

イベントはメソッド呼び出しの中ではなく、変更が発生したフレームの後に届きます。[クロスヘアとイベント](crosshair-events.md)を参照してください。

```ts
chart.on('drawingCreated', (e: ChartEventMap['drawingCreated']) => {
  const d = chart.drawings.get(e.id);
  console.log('new', d?.kind, d?.anchors);
});
```

## 例：ツールバー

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

ボタンから実行したアンドゥとリドゥは、次のフレームの後に`drawingCreated`、`drawingModified`、`drawingRemoved`のいずれかを送り、それによってボタンの状態が更新されます。

## チャートトレード

買いポジションと売りポジションには数量を表示でき、オプションのモジュール`@ferrochart/core/trading`は注文チケット、注文ライン、注文ボタン、売買ボタン、ラダー注文、トレーリングストップ、清算価格、約定マーカーを提供します。これらのツールが通知するのは**意図**、つまりユーザーが何をしたいかだけです。ネットワークリクエストは一切送らず、口座や認証情報も保持しません。注文の送信、署名、リスクチェックはアプリケーションの役割です。

### ポジションの数量

`long_position`と`short_position`はパラメーター`quantity`と`currency`を受け付けます。数量を設定すると、利確目標と損切りのラベルには価格の代わりに変化率と損益（価格差 × 数量）が表示され、エントリーのラベルには売買方向、数量、リスクリワード比が表示されます。`currency`は金額の前に付ける通貨記号です。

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

`riskQuantity`は、`entry`から`stop`までで`risk`だけ損失が出る数量を求め、`step`（省略可）の倍数に切り捨てます。価格差がない、リスク額がない、または1`step`に満たない場合は0を返します。

```ts
import { riskQuantity } from '@ferrochart/core/trading';

riskQuantity({ entry: 100, stop: 98, risk: 500, step: 0.1 }); // 250
```

### 注文チケット

`createTradeTicket(chart, series, options)`は、選択中のポジションの横に、売買方向、数量、リスク額、注文ボタンを備えたカードを表示します。カードはcanvasの後に挿入されるため、canvasの親要素には位置指定（`position: relative`）をしてください。canvasの幅が480 CSSピクセル未満の場合、親要素のcanvasの下に余白（約96ピクセル）があればカードはcanvasの下に固定され、なければcanvasの下端に重ねて表示されます。

| オプション | 意味 |
|---|---|
| `canvas` | チャートのcanvas。必須 |
| `onPlaceOrder(intent)` | ボタンが押されたときに呼ばれます。ボタンは返されたPromiseを待ち、拒否された場合はそのメッセージを表示します。必須 |
| `risk` | 損切り時に失う金額。数量のないポジションの数量を決めます |
| `currency` | 描画オブジェクトの金額の前に付ける記号。最大8バイト |
| `priceStep` | 意図の価格をこの値の倍数に丸めます |
| `quantityStep` | 数量はこの値の倍数になります |
| `text` | カードの文言（翻訳用）：`long`、`short`、`quantity`、`risk`、`placeOrder`、`placing`、`failed` |

リスクから数量を決めたポジションは、ユーザーが数量を入力するまで、エントリーと損切りの変更に合わせて数量が変わります。リスク額を入力すると、再びリスクから決まります。ポジションに数量があり、利確目標と損切りがエントリーの正しい側にあるとき、ボタンが有効になります。意図には`side`（`'buy'`または`'sell'`）、`entry`、`target`、`stop`、`quantity`、`drawing`（ポジションの描画オブジェクトのid）が含まれます。

### 注文ライン

`createTradingLines(chart, series, options?)`は、注文、保有ポジション、利確、損切りの[価格ライン](markers.md#price-lines)を管理します。`set(line)`はラインを追加するか、同じ`id`のラインを置き換えます。`get(id)`、`ids()`、`remove(id)`で読み取りと削除を行います。

| フィールド | 意味 |
|---|---|
| `id` | 独自のid。文字列または数値 |
| `kind` | `'order'`、`'position'`、`'takeProfit'`、`'stopLoss'`、`'liquidation'`（オレンジの実線）のいずれか |
| `price` | 価格。有限でなければなりません |
| `quantity` | デフォルトのタイトルに表示 |
| `title` | 右端のテキスト。デフォルトは種類と数量 |
| `color` | デフォルトは種類ごとの色 |
| `draggable` | デフォルトは`true`、保有ポジションと清算価格では`false` |

ユーザーがラインをドラッグして離すと、`onModify({ id, kind, from, price })`が呼ばれます。返されたPromiseが確定するまで、そのラインは再びドラッグできません。拒否されるか`false`が返ると、ラインは`from`に戻ります。拒否の理由は`onError(error, id)`に渡されます。その間に`set`または削除したラインは、その状態のまま保たれます。`onModify`がなければラインはドラッグできません。`priceStep`はドラッグした価格を丸めます。

### 「+」注文ボタン

`createOrderButton(chart, series, options)`は、メインペインの価格軸の横、クロスヘアの高さに「+」を表示します。これをタップするか、プロット領域の空いている場所を右クリックすると、その価格で意味のある2種類の注文を並べたメニューが開きます。直近価格より下では買い指値と売り逆指値、上では売り指値と買い逆指値、同じ価格では買い指値と売り指値です。描画オブジェクト、価格ライン、軸の上での右クリックはページに任せます。タッチスクリーンでは長押しでクロスヘアと「+」が表示され、指を離してもそのまま残ります。

| オプション | 意味 |
|---|---|
| `canvas` | チャートのcanvas。親要素には位置指定をしてください。必須 |
| `lastPrice()` | 直近の約定価格。正でない間は何も提示しません。必須 |
| `onOrder(intent)` | `{ side, type: 'limit' \| 'stop', price, quantity }`を受け取ります。メニューは返されたPromiseを待ち、拒否された場合はそのメッセージを表示します。必須 |
| `quantity` | 数値、または数値を返す関数（例：独自の入力欄から読む）。正でない間は項目が無効になります。必須 |
| `priceStep` | 価格をこの値の倍数に丸め、この値の小数桁数で表示します |
| `formatPrice(price)` | メニュー内の価格のテキスト |
| `text` | 翻訳：`buyLimit`、`sellLimit`、`buyStop`、`sellStop`、`add`（「+」のアクセシブルネーム）、`failed` |

メニューは`role="menu"`を持ちます。矢印キーで移動し、Enterで選択し、Escape、メニューの外側のクリック、チャートのパンで閉じます。`open(price)`は独自のコントロールからメニューを開き、`close()`は閉じます。

### 売買ボタン

`createQuickTrade(chart, options)`は、プロット領域の左上に売りボタン（ビッド）と買いボタン（アスク）を置き、その間にスプレッドと数量の入力欄を表示します。クリックするたびに成行注文`{ side, type: 'market', quantity }`を`onOrder`に送ります。価格はフィードから`setQuote({ bid, ask })`で渡します。気配がない（`setQuote(null)`）か数量がない間、ボタンは無効です。デフォルトでは、最初のクリックでボタンが確認待ちになり（Confirmと表示）、3秒以内に2回目をクリックすると送信します。Escapeで取り消します。`confirm: false`を渡すと最初のクリックで送信します。

| オプション | 意味 |
|---|---|
| `canvas` | チャートのcanvas。親要素には位置指定をしてください。必須 |
| `onOrder(intent)` | 注文を送ります。ボタンは返されたPromiseを待ち、拒否された場合はそのメッセージを表示します。必須 |
| `quantity` | 初期数量。ユーザーが変更でき、`quantity`で読み取りや設定ができます |
| `quantityStep` | 入力された数量をこの値の倍数に切り捨てます |
| `confirm` | デフォルトは`true` |
| `priceStep` | 価格をこの値の小数桁数で表示します。デフォルトは有効数字6桁 |
| `formatPrice(price)` | ビッド、アスク、スプレッドのテキスト。`priceStep`より優先されます |
| `text` | 翻訳：`buy`、`sell`、`confirm`、`quantity`、`spread`、`failed` |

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

### ライントリガー

オプションのモジュール`@ferrochart/core/trading-trigger`は、価格が描いたラインに達するか、ラインを越えたときに発火します。注文になるかアラートになるかは`onTrigger`の処理次第です。`createLineTrigger(chart, drawingId, options)`が監視できるのは、`trend_line`（アンカー間）、`ray`（最初のアンカーから2番目のアンカーを通る）、`extended_line`、`horizontal_line`、`horizontal_ray`（アンカーから先）です。その他の種類では`TypeError`を投げます。

価格ごとに`update(time, price)`を呼びます。`time`は通常、その価格が属する足の開始時刻です。戻り値は発火したかどうかです。ある時刻でのラインの価格はチャートに従います。足と足の間やデータの外側では描いたとおりの直線、対数スケールでは対数価格での直線です。`lineAt(time)`はこの価格を返し、線分や半直線の範囲外では`null`を返します。

| オプション | 意味 |
|---|---|
| `mode` | `'touch'`（デフォルト）：価格がラインに達するか越える。`'crossUp'`：下からライン上またはその上へ。`'crossDown'`：上からライン上またはその下へ。`'close'`：`closed`がtrueの更新（`update(time, price, true)`）だけを数え、終値が前回と反対側にあるとき |
| `once` | デフォルトは`true`。発火後にトリガーは停止します（`active`が`false`になります） |
| `onTrigger(event)` | `{ drawing, mode, time, price, line }`を受け取ります。同期的に呼ばれ、投げた例外は`update`の呼び出し元に渡ります。必須 |

最初の更新は基準を取るだけです。価格が線分の範囲外にあった後の最初の更新と、ユーザーがラインを動かした後の最初の更新も同様です。そのため、ラインをドラッグして価格の上を通過させても発火しません。描画オブジェクトが削除されるとトリガーは無効になります。`destroy()`はリスナーを削除します。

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

同じモジュールの`logicalIndexOf(chart, time)`は、同じ規則で任意の時刻の論理インデックスを返します。

### ラダー注文

`ladderOrders(options)`は、数量を`count`（1–1000）本の指値注文に分け、市場価格に最も近い`from`から`to`まで等間隔に並べます。返すのは意図`{ side, type: 'limit', price, quantity }`で、何も送信しません。送信する前に注文ラインでプレビューしてください。

| オプション | 意味 |
|---|---|
| `side` | `'buy'`または`'sell'` |
| `from`、`to` | 最初（最も近い）と最後（最も遠い）の注文の価格 |
| `count` | 注文の数。1–1000 |
| `total` | 注文で分け合う数量。合計がこれを超えることはありません |
| `distribution` | `'flat'`（デフォルト、均等）、`'linear'`（1, 2, …, n）、`'geometric'`（`ratio`のk乗）のいずれか |
| `ratio` | `'geometric'`で使用。デフォルトは1.5 |
| `priceStep` | 価格をこの値の倍数に丸めます |
| `quantityStep` | 数量をこの値の倍数に切り捨てます。端数は最も遠い注文に加えます |

丸めた結果、同じ価格になった注文はまとめられ、数量のない注文は除かれるため、注文の数が`count`より少なくなることがあります。グリッドにするには、市場価格の下と上で1回ずつ呼びます。約定したグリッド注文の再発注はアプリケーションの役割です。

```ts
import { ladderOrders } from '@ferrochart/core/trading';

ladderOrders({ side: 'buy', from: 99, to: 95, count: 5, total: 1, distribution: 'linear', quantityStep: 0.01 });
// 99 × 0.06, 98 × 0.13, 97 × 0.2, 96 × 0.26, 95 × 0.35
```

### トレーリングストップ

`trailingStop(options)`は、ストップを市場価格から`distance`（価格差）または`percent`（1 = 1%）だけ離して保ちます。`update(price)`はストップが動いたときに新しいストップを返し、それ以外は`null`を返します。`stop`と`active`で状態を読み取ります。ストップはポジションに有利な方向にだけ動き、買い（`side: 'buy'`）では価格の下、売りでは価格の上にあります。`activation`を指定すると、価格がその水準に達してから追従を始めます。`stop`は初期のストップで、`priceStep`はストップを市場価格から離れる方向に丸めます。正の有限値でない価格は無視されます。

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

### 清算価格

`liquidationPrice({ side, entry, quantity, margin, maintenanceRate })`は、分離マージンの線形契約が清算される価格を、維持証拠金率を1つとし手数料なしで見積もります。買いでは`(entry − margin / quantity) / (1 − maintenanceRate)`、売りでは`(entry + margin / quantity) / (1 + maintenanceRate)`です。結果が正でなければ`null`を返します。取引所によって異なる（手数料、証拠金の段階、クロスマージン）ため、取引所が報告する価格を優先し、この関数はプレビューに使ってください。

```ts
import { liquidationPrice } from '@ferrochart/core/trading';

// 10× long: 1 BTC at 60,000 with 6,000 margin, 0.5% maintenance.
const liq = liquidationPrice({ side: 'buy', entry: 60_000, quantity: 1, margin: 6_000, maintenanceRate: 0.005 });
if (liq !== null) lines.set({ id: 'liq', kind: 'liquidation', price: liq }); // ≈ 54,271
```

### 約定マーカー

`tradeMarkers(fills, options?)`は、約定`{ id?, time, price, quantity, side }`をその価格の[マーカー](markers.md)に変換します。買いは上向き、売りは下向きの矢印です。同じ足で同じ売買方向の約定は、数量で加重した平均価格にまとめられます。各マーカーは約定を`fills`に保持し、`click`と`markerHover`がそれを返します。マーカーの最初の約定の`id`が整数なら、それがマーカーの`id`になります。`setMarkers`はシリーズのマーカーをすべて置き換えるので、独自のマーカーとまとめて渡してください。

| オプション | 意味 |
|---|---|
| `times` | 足の始まりの時刻。昇順（例：`time`列）。約定はそれが起きた足に移され、最初の足より前の約定は除かれます。指定しなければ、同じ時刻の約定だけがまとめられます |
| `buyColor`、`sellColor` | デフォルトは`'#26a69a'`と`'#ef5350'` |
| `size` | 直径（CSSピクセル）。4–64 |
| `text` | `side`、`price`、`quantity`、`fills`を持つ`m`を受け取る`(m) => string`。デフォルトは`'B 2'`または`'S 2'`。`false`で表示なし |

```ts
import { tradeMarkers } from '@ferrochart/core/trading';

candles.setMarkers([...myMarkers, ...tradeMarkers(fills, { times: bars.time })]);
```

### 例：ポジションから注文まで

`chart.destroy()`の前に、チケット、ライン、トリガー、その他のツールの`destroy()`を呼んでください。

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

## カスタムツール

`chart.drawings.register(kind, tool)`は、JavaScriptで書いた描画ツールを追加します。ツールは作成方法（`anchorCount`：クリック数、`{ open: min }`、または`'freehand'`）を指定し、`build(ctx)`から描画コマンドを返します。任意の`hitTest`で、押した位置が何にヒットするかを決めます。その種類は、このチャートの`add`、`startTool`、`loadState`で使用できます。組み込みの種類は置き換えられません。[プラグイン](plugins.md#drawing-tools)を参照してください。
