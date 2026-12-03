<!-- source: 62c7600319 -->
# Python

`ferrochart`パッケージは、Pythonからネイティブウィンドウ、Jupyter、またはPNGにチャートを描画します。描画にはGPU（Metal、Vulkan、DirectX 12）を使い、CPUへのフォールバックもあります。pandasやpolarsのDataFrame、またはNumPy配列のdictを受け取ります。

```bash
pip install ferrochart              # windows and PNG
pip install "ferrochart[jupyter]"   # also the Jupyter widget
```

プラットフォームごとに1つのwheelでPython 3.10以降に対応します。

## クイックスタート


```python
import ferrochart as fc

chart = fc.Chart(theme="dark", width=1200, height=700)
candles = chart.add_series("candlestick")
candles.set_data(df)                 # columns time, open, high, low, close[, volume]
chart.add_volume_series(candles)
chart.add_indicator(candles, "ema", n=20)
chart.add_indicator(candles, "macd")  # in a new pane

chart.show()                         # a window; returns when it is closed
chart.to_png("chart.png")            # offscreen, GPU or CPU
chart                                # in Jupyter: an interactive chart
```

`time`は`datetime64`のカラム（タイムゾーンなしの時刻はUTCとみなします）または整数のミリ秒です。`time`カラムがない場合はpandasの`DatetimeIndex`が使われます。ライン、エリア、ベースライン、ヒストグラム、ポイントのシリーズは`time`と`value`、および省略可能なポイントごとの`color`を受け取ります。

## リアルタイムデータ

```python
candles.update_last(t, open=o, high=h, low=l, close=c, volume=v)  # same time: update, later: new bar
candles.append(new_bars)
```

インジケーターはデータに追従します。チャートの表示中に行った変更は、他のスレッドからの変更も含め、すぐに描画されます。

## オプション、インジケーター、描画

オプションとパラメーターはキーワード引数です。不明な名前は`ValueError`を送出します。

```python
line = chart.add_series("line", color="#ff9800", line_width=2)
candles.apply_options(down_color="#e91e63")
candles.create_price_line(101.5, title="target", line_style="dashed")
stop = candles.create_price_line(98.5, title="stop", draggable=True, price_step=0.25)
y = candles.price_to_coordinate(98.5)      # CSS px from the top; None before the first frame
price = candles.coordinate_to_price(200)   # and back
candles.set_markers([{"time": t, "position": "below_bar", "shape": "arrow_up", "text": "buy"}])
whale = chart.add_icon(avatar)       # a (height, width, 4) uint8 array; RGB works too
candles.set_markers([{"time": t, "icon": whale, "size": 24, "border": "#2fbf71"},
                     {"time": t, "label": "DB", "position": "below_bar"}])
candles.apply_options(marker_stack_limit=4, marker_cluster=28)
candles.set_markers([{"id": 101, "time": t, "position": "at_price", "price": 101.5, "text": "fill"}])
candles.set_bar_flags([t], filled=[True], clipped=[False])
candles.apply_options(filled_bar_color="#78909c")
chart.apply_price_scale_options(mode="logarithmic")
chart.apply_price_scale_options(smoothing=150)  # auto-scaling eases over ~150 ms
chart.begin_transition()             # animate the next set_data (period, type or symbol switch)

rsi = chart.add_indicator(candles, "rsi", n=14)
boll = chart.add_indicator(candles, "boll", n=20, k=2)

bricks = fc.Chart()                  # a transform series is the only series of its chart
renko = bricks.add_transform_series("renko", box_size=2.0)
renko.set_data(df)                   # OHLC bars in, Renko bricks drawn

d = chart.drawings
trend = d.add("trend_line", [(t0, 100.0), (t1, 120.0)], style={"line": "#e91e63", "line_width": 2})
d.add("fib_retracement", [(t0, 90.0), (t1, 130.0)], params={"levels": [0, 0.382, 0.618, 1]})
d.add("long_position", [(t0, 100.0), (t1, 106.0), (t1, 98.0)], params={"quantity": 250, "currency": "$"})
d.start_tool("rectangle")            # the next clicks in the window draw one
d.undo()

import json
saved = json.dumps(chart.save_state())   # view, panes, price scales, drawings
chart.load_state(json.loads(saved))      # on a chart set up the same way
```

マーカーには整数の`id`を指定できます（0はなし）。`"at_price"`には有限の`price`が必要で、積み重ねやクラスタリングの対象にはなりません。`marker_cluster`はCSSピクセル単位の正の距離で、`None`にすると無効になります。`marker_stack_limit`は引き続き1本の足での折りたたみを制御します。`set_bar_flags`はUTCミリ秒の時刻と同じ長さの真偽値配列を使って品質フラグを置き換えます。`filled`は足を中空に描画し、`clipped`はヒゲの両端に目盛りを付けます。ツールチップ用の元の価格はアプリケーション側で保持してください。[マーカーの配置](markers.md#placement-and-snapping)、[クラスタリング](markers.md#clustering-across-bars)、[足の品質フラグ](data.md#bar-quality-flags)を参照してください。

## イベント

```python
@chart.on("click")
def clicked(e):
    print(e["time"], e["price"], e["target"])

chart.on("crosshair_move", lambda e: print(e["point"]))
```

イベント：`click`、`crosshair_move`、`visible_range_changed`、`need_more_history`、`drawing_created`、`drawing_modified`、`drawing_removed`、`drawing_selected`、`warning`、`marker_hover`（`series`、`index`、`id`、`overflow`、`bars`、`x`、`y`、`size`を持つdict。ポインターがマーカーから離れたときは`None`）、`price_line_drag`（`line`、`id`、`phase`、`from`、`price`を持つdict。[価格ライン](markers.md#price-lines)を参照）。コールバックはチャートの表示中にメインスレッドで実行されます。

ドラッグ可能な価格ラインをクリックすると、ターゲットの種類は`price_line`になり、そのラインの`id`が含まれます。マーカーのクリックターゲットには`id`が含まれます。`marker_overflow`ターゲットには、両端を含む足の論理インデックス範囲を表す`bars`も含まれます（ネイティブウィンドウのイベントでは`(from, to)`タプル）。バッジの`id`は、描画されなかった最初のマーカーを識別します。ネイティブPythonのイベントは元のマーカー辞書を返しません。アプリケーションのオブジェクトは、`id`をキーとする対応表に保持してください。

## 中国語、日本語、韓国語のテキスト

同梱フォントはラテン文字、数字、一般的な記号に対応しています。その他の文字体系には、フォントファイル（パスまたはバイト列）を渡します。フォントは指定した順に検索され、どのフォントにもない文字は`□`として描画されます。

```python
chart = fc.Chart(fonts=["/System/Library/Fonts/Hiragino Sans GB.ttc"])  # macOS
chart = fc.Chart(fonts=["NotoSansSC-Regular.otf"])                     # any system
```

フォントは`show()`と`to_png()`で使われます。Jupyterではブラウザーが自身のフォントで描画するため、`fonts`は不要です。[マーカー](markers.md)を参照してください。

## ウィンドウ

`chart.show()`はウィンドウが閉じられるまでブロックし、何度でも呼べます。メインスレッドで実行する必要があります。LinuxとWindowsでは、`chart.show(block=False)`がバックグラウンドスレッドからウィンドウを開いてすぐに戻ります。その場合、イベントのコールバックはPythonの文と文の間か、`ferrochart.process_events()`を呼んだときにメインスレッドで実行されます。プロセスで最初の`show`がモードを決めます。

ウィンドウ内では、ドラッグでパン、ホイールまたはピンチでズーム、軸のドラッグでスケール変更、軸のダブルクリックでリセットします。ツールを開始した状態では、クリックでアンカーを配置します。Escで取り消し、Deleteで選択中の描画を削除、Ctrl/⌘+Zで元に戻します。

## Jupyter

セルの最後の式になったチャートは、インタラクティブなウィジェットとして表示されます（`ferrochart[jupyter]`がある場合。ない場合はPNG）。新しい足など後からの変更は、そのチャートのすべての表示に反映されます。`chart.widget()`はウィジェットを返すので、たとえばipywidgetsのレイアウトに配置できます。

## プロット

`ferrochart.Plot`は、数値、カテゴリー、日付の軸上に、ライン、エリア、散布図、棒グラフ、ウォーターフォール、ヒートマップを描画します。表示方法はチャートと同じ3通りです：`plot.show()`、ノートブックのセルの最後の式、`plot.to_png()`。

```python
import ferrochart as fc

plot = fc.Plot(width=640, height=400)
plot.axis("x").apply_options(type="category")
plot.axis("x").set_categories(["north", "south", "east"])
plot.add_mark("bars", [4, 6, 5], color="#2196f3")
plot.add_mark("line", {"x": [0, 1, 2], "y": [3, 5.5, 4.5]}, line_width=2)
plot.add_rule(5, label="target", line_style="dashed")
plot.add_label(1, 6, "best", icon="arrow_down")

@plot.on("click")
def clicked(e):
    if e["hit"]:
        print(e["hit"]["mark"], e["hit"]["index"], e["hit"]["y"])

plot.to_png("plot.png")
```

`set_data`が受け取るのは、カラム`x`、`y`と省略可能な`y0`、`value`（マークのカラースケールで色付け）、`size`、`color`、`step`（ウォーターフォール）、`label`を持つDataFrameまたはdict、pandasのSeries（xはインデックスから）、y値のリストまたは配列、あるいはキーワード引数（`mark.set_data(x=xs, y=ys)`）です。`x`の日時は`plot.axis("x").apply_options(format="date")`で扱えます。イベント：`hover`、`click`、`view_change`。
