<!-- source: 7a431c2285 -->
# AI 助手

FerroChart 的 agent skill 為程式開發助手提供各平台的安裝步驟、API 指南和實用範例，讓它們依據 FerroChart 的實際 API 建立圖表。新增圖表、接入即時資料、設定儀表板樣式或遷移既有圖表時，都可以使用它。

## 安裝 skill

在 Claude Code 中新增 marketplace，然後開啟外掛的安裝面板：

```text
/plugin marketplace add 0x0077/ferrochart
/plugin install ferrochart@ferrochart
```

在面板中選擇 **Install**。外掛包含 `ferrochart` skill，指令和依主題分類的參考文件位於
[`skills/ferrochart/`](https://github.com/0x0077/ferrochart/tree/main/skills/ferrochart)。
安裝詳情請參閱 [skill README](https://github.com/0x0077/ferrochart/blob/main/skills/ferrochart/README.md)。

若要手動安裝，請複製或下載儲存庫，然後在儲存庫根目錄執行：

```bash
mkdir -p ~/.claude/skills
cp -R skills/ferrochart ~/.claude/skills/
```

對於其他支援 Agent Skills 的工具，將完整的 `skills/ferrochart` 目錄複製到該工具的 skill 目錄即可。請將 `SKILL.md` 與 `references/` 保留在一起。安裝 skill 會為助手新增指令；應用程式中的 FerroChart 函式庫需要另外安裝，步驟見 [Web](web.md)、[Python](python.md)、[Rust 桌面](desktop.md) 或 [C、C++ 與 C#](native.md) 指南。

## 給助手一個具體任務

說明平台、資料格式和預期行為。例如：

> 使用 FerroChart skill 新增一個 React 蠟燭圖，包含成交量和移動平均線。我的資料來源傳送 UTC 毫秒時間戳記和完整的 OHLC 資料列。收到資料列時更新圖表，並在元件卸載時釋放資源。

讓助手只讀取任務需要的平台和主題參考，檢查已安裝套件的型別定義與版本，並實際執行產生的範例。FerroChart 原生 API 和 lightweight-charts 相容入口是不同的介面；改造既有整合時，請參閱[遷移指南](migrate.md)。

## 以文字形式讀取文件

- [llms.txt](https://ferrochart.com/llms.txt) 是精簡索引。將它提供給助手，可以找到相關指南章節和 API 參考。
- [llms-full.txt](https://ferrochart.com/llms-full.txt) 將英文指南與範例目錄彙集在一份文字文件中。適合助手需要更廣泛的背景資料，且能接受較大輸入的情況。
- [JavaScript API 概覽](js-api.md)和[自動產生的 API 參考](https://ferrochart.com/docs/api)可用於核對方法名稱和選項。[實用配方](cookbook.md)提供針對具體任務的範例。

這些文字檔案與網站使用相同的來源檔案產生。處理明確的任務時，優先使用索引和相關章節；使用目前文件中的選項之前，請檢查已安裝函式庫的版本。
