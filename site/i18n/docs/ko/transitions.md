<!-- source: 9177015f91 -->
# 전환 애니메이션

차트의 데이터를 바꾸면(다른 주기, 다른 차트 유형, 다른 종목) 보통 새 화면이 바로 나타납니다.
전환 애니메이션은 이 전환을 화면에 있던 그림에서 새 그림으로 넘어가는 짧은 애니메이션으로
바꿉니다. 이 장에서는 전환 중에 무엇이 움직이는지, 전환을 시작하는 방법, 그리고 그 한계를
설명합니다.

## 무엇이 움직이는가

전환은 `kind: 'morph'`(기본값) 또는 `kind: 'fade'`로 시작합니다.

**주기 전환(morph).** 기존 봉 각각은 시간 구간이 겹치는 모든 새 봉과 짝지어집니다.

- 여러 기존 봉이 하나의 새 봉으로 합쳐집니다(1m에서 5m).
- 하나의 기존 봉이 여러 새 봉으로 나뉩니다(5m에서 1m).
- 새 주기의 경계에 걸친 기존 봉은 양쪽 새 봉으로 흘러 들어갑니다. 그래서 45m과 1h처럼
  서로 나누어떨어지지 않는 주기를 포함해 어떤 두 주기 사이에서도 전환할 수 있습니다.

봉 간격은 그대로이고 화면 오른쪽 가장자리의 시각도 제자리에 있습니다. 따라서 더 긴 주기로
바꾸면 더 긴 기간이 보이면서 카메라가 축소되고, 더 짧은 주기로 바꾸면 확대됩니다. 가격 축도
동시에 새 범위로 이동합니다.

**차트 유형 전환(morph).** 캔들스틱은 종가로 줄어들어 선이 되고, 선은 캔들스틱으로
펼쳐집니다. 캔들스틱, Heikin-Ashi, OHLC 바는 서로 변형됩니다.

**종목 전환(fade).** 두 종목의 가격은 공통점이 없으므로 아무것도 짝짓지 않습니다. 가격 축은
즉시 새 종목의 범위로 바뀌고, 이전 그림이 새 그림 위에서 서서히 사라집니다.

어떤 방식이든 전환의 마지막 프레임은 전환 없이 바꿨을 때의 그림과 정확히 같습니다. 마커,
드로잉, 가격선, 축 라벨은 움직이는 화면을 따라갑니다.

## 전환 시작하기

`chart.beginTransition(options?)`를 호출한 다음, 다음 프레임이 그려지기 전에 데이터를
변경하세요. `setData`, `addSeries`(및 다른 `add*Series` 메서드), `series.remove()`,
`addIndicator`가 해당됩니다. 다음 프레임까지 변경된 모든 것이 그 전환에 속합니다.

| 옵션 | 타입 | 기본값 | 의미 |
|---|---|---|---|
| `duration` | `number` | `350` | 길이(밀리초), 0이면 즉시 전환 |
| `kind` | `'morph' \| 'fade'` | `'morph'` | 주기와 차트 유형에는 `'morph'`, 종목에는 `'fade'` |

유효하지 않은 길이(음수, 유한하지 않은 값)나 알 수 없는 kind는 예외를 던집니다.

| 메서드 | 동작 |
|---|---|
| `beginTransition(options?)` | 다음 프레임 전에 이루어진 변경에 대해 전환을 시작합니다 |
| `finishTransition()` | 전환을 즉시 끝내고 새 그림을 보여 줍니다 |
| `transitionProgress()` | 진행 중인 전환의 진행률, 0에서 1까지 시간에 선형(이징 전), 진행 중인 전환이 없으면 `null` |

### 예제: 주기 전환

여기서는 페이지가 1분봉을 보관하고 선택한 주기로 집계합니다. 새 주기의 봉을 백엔드에서
불러올 때도 같은 방식으로, `setData` 바로 앞에서 `beginTransition`을 호출합니다.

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

서버에서 봉을 받는 경우에는 먼저 가져오고 데이터가 도착한 뒤에 전환을 시작하세요. 그래야
애니메이션이 네트워크를 기다리지 않습니다.

```ts
async function loadPeriod(period: string) {
  const bars = await fetchBars('BTCUSD', period); // your backend
  chart.beginTransition({ duration: 400 });
  candles.setData(bars);
}
```

### 예제: 차트 유형 전환

캔들스틱에서 종가 선으로 바꾸려면 캔들스틱 시리즈를 제거하고 같은 시각을 가진 라인 시리즈를
추가합니다.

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

캔들스틱, Heikin-Ashi, OHLC 바도 같은 방식으로 전환합니다.

### 예제: 종목 전환

```ts
async function loadSymbol(symbol: string) {
  const bars = await fetchBars(symbol, '1h');
  chart.beginTransition({ kind: 'fade' });
  candles.setData(bars);
}
```

### 페이지에서 계산하는 지표 시리즈

`addIndicator`로 추가한 지표는 원본 시리즈를 따라갑니다. 반면 페이지가 봉으로부터 직접
시리즈를 계산한다면(예: 라인 시리즈로 그린 이동평균) 같은 전환 안에서, 메인 시리즈의
`setData`보다 먼저 그 시리즈를 교체하거나 비우세요.

```ts
chart.beginTransition();
sma.setData(computeSma(newBars, 20)); // or sma.remove()
candles.setData(newBars);
```

모든 시리즈는 하나의 시간 축을 공유합니다. 기존 봉의 시각에 값을 그대로 가진 시리즈가
있으면 그 시각들이 축에 남아, 새 봉이 기대한 간격을 얻지 못합니다.

## 중단

- 제스처는 진행 중인 전환을 즉시 끝내고 새 그림을 보여 줍니다. 누르기, 휠, 핀치, 키 입력,
  더블클릭이 해당됩니다. 포인터 이동은 해당되지 않으며, 전환 중에는 크로스헤어가 숨겨졌다가
  끝나면 다시 나타납니다.
- `finishTransition()`으로 코드에서 끝낼 수 있습니다.
- 주기 전환 중에 `beginTransition`을 다시 호출하면(사용자가 여러 주기를 빠르게 클릭할 때)
  다음 전환은 그 순간 화면에 있는 그림에서 시작하므로 움직임이 튀지 않습니다. 진행 중인
  유형 전환이나 페이드는 먼저 끝으로 건너뜁니다.

## 동작 줄이기

시스템이 동작 줄이기를 요청하는 동안(`prefers-reduced-motion: reduce`) `beginTransition`은
즉시 전환합니다. 그래도 애니메이션을 하려면 차트를 만들 때 `respectReducedMotion: false`를
전달하세요.

```ts
const chart = await FerroChart.create(canvas, { respectReducedMotion: false });
```

## 제한 사항

- 영역 및 기준선 시리즈(그리고 점과 계단선)는 한 유형에서 다른 유형으로 변형되지 않습니다.
  전환 중에는 새 데이터로 평소처럼 그려집니다.
- 보이는 봉이 매우 많을 때(차트 너비의 픽셀당 여러 개)는 봉이 즉시 바뀌고 카메라와 가격
  축만 애니메이션됩니다.

전환 뒤, 실시간 업데이트 중, 이동 중에도 가격 축이 부드럽게 움직이게 하려면
[스무딩](price-scale.md#smoothing)을 참고하세요.

## Python

```python
chart.begin_transition()                      # duration=350, kind="morph"
candles.set_data(df_45m)

chart.begin_transition(duration=500, kind="fade")
candles.set_data(other_symbol)

chart.finish_transition()
p = chart.transition_progress()               # 0.0 to 1.0, None when none runs
```

길이가 0 이하이면 즉시 전환합니다. `to_png`와 `render_png`는 진행 중인 전환을 먼저
끝냅니다. 이미지에는 시계가 없으므로 새 그림이 나옵니다.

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

전환은 `build_frame`에 전달하는 `now_ms`에 따라 진행되며, 진행 중에는 `is_animating()`이
true입니다. 길이가 0, 음수 또는 `NaN`이면 즉시 전환합니다.

## C

```c
ferrochart_begin_transition(chart, 350.0f, FERROCHART_TRANSITION_MORPH);
ferrochart_set_data_ohlc(chart, candles, time, open, high, low, close, vol, n);

/* FERROCHART_TRANSITION_FADE for a symbol switch */

ferrochart_finish_transition(chart);

float p;
ferrochart_transition_progress(chart, &p);    /* 0 to 1; -1 when none */
```

전환은 `ferrochart_render` 또는 `ferrochart_render_rgba`에 전달하는 `now_ms`에 따라
진행되며, 진행 중에는 `ferrochart_needs_redraw`가 1을 반환합니다.
