<!-- source: 7a431c2285 -->
# AIアシスタント

FerroChartのagent skillは、プラットフォーム別のセットアップ、APIの使い方、実装例をコーディングアシスタントに提供し、FerroChartの実際のAPIに沿ったチャート作成を支援します。チャートの追加、リアルタイムデータの接続、ダッシュボードのスタイル設定、既存チャートの移行に使えます。

## skillをインストールする

Claude Codeでマーケットプレイスを追加し、プラグインのインストールパネルを開きます。

```text
/plugin marketplace add 0x0077/ferrochart
/plugin install ferrochart@ferrochart
```

パネルで **Install** を選択してください。プラグインには`ferrochart` skillが含まれています。指示とトピック別リファレンスは
[`skills/ferrochart/`](https://github.com/0x0077/ferrochart/tree/main/skills/ferrochart)にあります。
インストールの詳細は[skill README](https://github.com/0x0077/ferrochart/blob/main/skills/ferrochart/README.md)を参照してください。

手動でインストールする場合は、リポジトリをクローンまたはダウンロードし、そのルートで次のコマンドを実行します。

```bash
mkdir -p ~/.claude/skills
cp -R skills/ferrochart ~/.claude/skills/
```

Agent Skillsに対応するほかのツールでは、`skills/ferrochart`ディレクトリ全体を、そのツールのskillディレクトリにコピーしてください。`SKILL.md`と`references/`は一緒に置きます。skillのインストールはアシスタントに指示を追加するものです。アプリケーション用のFerroChartライブラリは、[Web](web.md)、[Python](python.md)、[Rustデスクトップ](desktop.md)、[C、C++、C#](native.md)の各ガイドに従って別途インストールしてください。

## 具体的なタスクを伝える

プラットフォーム、データ形式、期待する動作を含めてください。たとえば、次のように依頼できます。

> FerroChart skillを使い、出来高と移動平均線を備えたReactのローソク足チャートを追加してください。データフィードはUTCミリ秒のタイムスタンプと完全なOHLCバーを送信します。バーを受信したらチャートを更新し、アンマウント時にリソースを解放してください。

必要なプラットフォームとトピックのリファレンスだけを読み、インストール済みパッケージの型定義とバージョンを確認し、作成したサンプルを実行するようアシスタントに伝えてください。FerroChartのネイティブAPIとlightweight-charts互換エントリーは別のインターフェースです。既存の連携を変更するときは[移行ガイド](migrate.md)を参照してください。

## ドキュメントをテキストで読む

- [llms.txt](https://ferrochart.com/llms.txt)はコンパクトな索引です。アシスタントに渡すと、必要なガイドの章やAPIリファレンスを探せます。
- [llms-full.txt](https://ferrochart.com/llms-full.txt)は、英語のガイドとサンプルカタログを1つのテキスト文書にまとめたものです。幅広い背景情報が必要で、大きな入力を扱える場合に使います。
- [JavaScript APIの概要](js-api.md)と[自動生成されたAPIリファレンス](https://ferrochart.com/docs/api)で、メソッド名やオプションを確認できます。[クックブック](cookbook.md)には目的別の実装例があります。

これらのテキストファイルは、ウェブサイトと同じソースから生成されます。目的が明確なタスクでは索引と必要な章を優先し、現在のドキュメントにあるオプションを使う前に、インストール済みライブラリのバージョンを確認してください。
