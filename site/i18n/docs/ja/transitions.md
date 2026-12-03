<!-- source: 9177015f91 -->
# トランジション

チャートのデータを置き換えると（別の時間足、別のチャートタイプ、別の銘柄）、通常は新しい画面がすぐに表示されます。トランジションは、この切り替えを画面上の表示から新しい表示への短いアニメーションにします。この章では、トランジション中に何が動くか、トランジションの開始方法、そして制限について説明します。

## 何が動くか

トランジションは`kind: 'morph'`（デフォルト）または`kind: 'fade'`で開始します。

**時間足の切り替え（morph）。** 古い足はそれぞれ、時間区間が重なるすべての新しい足と対応付けられます。

- 複数の古い足が1本の新しい足にまとまります（1mから5m）。
- 1本の古い足が複数の新しい足に分かれます（5mから1m）。
- 新しい時間足の境界をまたぐ古い足は、両側の新しい足に流れ込みます。そのため、45mと1hのように割り切れない組み合わせも含め、どの2つの時間足の間でも切り替えられます。

足の間隔は変わらず、表示の右端の時刻もそのまま保たれます。そのため長い時間足に切り替えるとより長い期間が表示され、カメラはズームアウトします。短い時間足ではズームインします。価格スケールも同時に新しい範囲へ移ります。

**チャートタイプの切り替え（morph）。** ローソク足は終値まで縮んでラインになり、ラインはローソク足に広がります。ローソク足、Heikin-Ashi、OHLCバーは互いに変形できます。

**銘柄の切り替え（fade）。** 2つの銘柄の価格には共通点がないため、対応付けは行いません。価格スケールはすぐに新しい銘柄の範囲に変わり、古い画面が新しい画面の上でフェードアウトします。

どの種類でも、トランジションの最後のフレームは、トランジションなしで切り替えた場合の画面とまったく同じです。マーカー、描画、価格ライン、軸ラベルは動いている表示に追従します。

## トランジションの開始

`chart.beginTransition(options?)`を呼び、次のフレームが描画される前にデータを変更します。対象は`setData`、`addSeries`（およびその他の`add*Series`メソッド）、`series.remove()`、`addIndicator`です。次のフレームまでに行った変更はすべてそのトランジションに含まれます。

| オプション | 型 | デフォルト | 意味 |
|---|---|---|---|
| `duration` | `number` | `350` | 長さ（ミリ秒）。0ですぐに切り替わります |
| `kind` | `'morph' \| 'fade'` | `'morph'` | 時間足とチャートタイプには`'morph'`、銘柄には`'fade'` |

無効な長さ（負の値、有限でない値）や未知のkindは例外を投げます。

| メソッド | 動作 |
|---|---|
| `beginTransition(options?)` | 次のフレームまでに行った変更についてトランジションを開始します |
| `finishTransition()` | トランジションをすぐに終了し、新しい画面を表示します |
| `transitionProgress()` | 実行中のトランジションの進捗。0から1で、時間に対して線形（イージング前）。実行中のものがなければ`null` |

### 例：時間足の切り替え

ここではページが1分足を保持し、選んだ時間足に集計しています。新しい時間足の足をバックエンドから読み込む場合も同じで、`setData`の直前に`beginTransition`を呼びます。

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

サーバーから足を取得する場合は、先に取得し、データが届いてからトランジションを開始します。こうすればアニメーションがネットワークを待つことはありません。

```ts
async function loadPeriod(period: string) {
  const bars = await fetchBars('BTCUSD', period); // your backend
  chart.beginTransition({ duration: 400 });
  candles.setData(bars);
}
```

### 例：チャートタイプの切り替え

ローソク足から終値のラインに切り替えるには、ローソク足シリーズを削除し、同じ時刻を持つラインシリーズを追加します。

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

ローソク足、Heikin-Ashi、OHLCバーの切り替えも同じ方法です。

### 例：銘柄の切り替え

```ts
async function loadSymbol(symbol: string) {
  const bars = await fetchBars(symbol, '1h');
  chart.beginTransition({ kind: 'fade' });
  candles.setData(bars);
}
```

### ページで計算するインジケーターシリーズ

`addIndicator`で追加したインジケーターは元のシリーズに追従します。一方、ページが足から独自にシリーズを計算している場合（たとえばラインシリーズとして描く移動平均）は、同じトランジションの中で、メインシリーズの`setData`より前にそれらを置き換えるかクリアしてください。

```ts
chart.beginTransition();
sma.setData(computeSma(newBars, 20)); // or sma.remove()
candles.setData(newBars);
```

すべてのシリーズは1本の時間軸を共有します。古い足の時刻に値を持ったままのシリーズがあると、それらの時刻が時間軸に残り、新しい足が期待どおりの間隔になりません。

## 中断

- ジェスチャーは実行中のトランジションをすぐに終了させ、新しい画面にします。対象は押下、ホイール、ピンチ、キー操作、ダブルクリックです。ポインターの移動では終了しません。トランジション中はクロスヘアが非表示になり、終了時に戻ります。
- `finishTransition()`でコードから終了できます。
- 時間足の切り替え中に再び`beginTransition`を呼ぶと（ユーザーが複数の時間足をすばやくクリックした場合）、次のトランジションはその時点の画面から始まるため、動きが飛びません。実行中のタイプ切り替えやフェードは、まず終点までジャンプします。

## 視差効果を減らす

システムが視差効果の軽減を求めている間（`prefers-reduced-motion: reduce`）、`beginTransition`はすぐに切り替えます。それでもアニメーションさせるには、チャートの作成時に`respectReducedMotion: false`を渡します。

```ts
const chart = await FerroChart.create(canvas, { respectReducedMotion: false });
```

## 制限

- エリアシリーズとベースラインシリーズ（およびポイントとステップライン）は、あるタイプから別のタイプへは変形しません。トランジション中は新しいデータで通常どおり描画されます。
- 表示中の足が非常に多い場合（チャートの幅1ピクセルあたり数本）は、足はすぐに切り替わり、カメラと価格スケールだけがアニメーションします。

トランジションの後、リアルタイム更新中、パン中にも価格スケールをなめらかに動かすには、[スムージング](price-scale.md#smoothing)を参照してください。

## Python

```python
chart.begin_transition()                      # duration=350, kind="morph"
candles.set_data(df_45m)

chart.begin_transition(duration=500, kind="fade")
candles.set_data(other_symbol)

chart.finish_transition()
p = chart.transition_progress()               # 0.0 to 1.0, None when none runs
```

長さが0以下ならすぐに切り替わります。`to_png`と`render_png`は実行中のトランジションを先に終了させます。画像には時計がないため、新しい画面が出力されます。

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

トランジションは`build_frame`に渡す`now_ms`によって進み、実行中は`is_animating()`がtrueになります。長さが0、負の値、`NaN`のときはすぐに切り替わります。

## C

```c
ferrochart_begin_transition(chart, 350.0f, FERROCHART_TRANSITION_MORPH);
ferrochart_set_data_ohlc(chart, candles, time, open, high, low, close, vol, n);

/* FERROCHART_TRANSITION_FADE for a symbol switch */

ferrochart_finish_transition(chart);

float p;
ferrochart_transition_progress(chart, &p);    /* 0 to 1; -1 when none */
```

トランジションは`ferrochart_render`または`ferrochart_render_rgba`に渡す`now_ms`によって進みます。実行中は`ferrochart_needs_redraw`が1を返します。
