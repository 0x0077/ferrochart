<!-- source: 7a431c2285 -->
# AI 助手

FerroChart 的 agent skill 为编程助手提供各平台的安装步骤、API 指南和实用配方，让它们依据 FerroChart 的实际 API 构建图表。添加图表、接入实时数据、设置仪表盘样式或迁移已有图表时，都可以使用它。

## 安装 skill

在 Claude Code 中添加 marketplace，然后打开插件的安装面板：

```text
/plugin marketplace add 0x0077/ferrochart
/plugin install ferrochart@ferrochart
```

在面板中选择 **Install**。插件包含 `ferrochart` skill，指令和分主题参考文档位于
[`skills/ferrochart/`](https://github.com/0x0077/ferrochart/tree/main/skills/ferrochart)。
安装详情请参阅 [skill README](https://github.com/0x0077/ferrochart/blob/main/skills/ferrochart/README.md)。

如需手动安装，请克隆或下载仓库，然后在仓库根目录执行：

```bash
mkdir -p ~/.claude/skills
cp -R skills/ferrochart ~/.claude/skills/
```

对于其他支持 Agent Skills 的工具，将完整的 `skills/ferrochart` 目录复制到该工具的 skill 目录即可。请将 `SKILL.md` 与 `references/` 保留在一起。安装 skill 会为助手添加指令；应用中的 FerroChart 库需要另外安装，步骤见 [Web](web.md)、[Python](python.md)、[Rust 桌面](desktop.md) 或 [C、C++ 与 C#](native.md) 指南。

## 给助手一个具体任务

说明平台、数据格式和预期行为。例如：

> 使用 FerroChart skill 添加一个 React 蜡烛图，包含成交量和移动平均线。我的数据源发送 UTC 毫秒时间戳和完整的 OHLC 数据条。收到数据条时更新图表，并在组件卸载时释放资源。

让助手只读取任务需要的平台和主题参考，检查已安装包的类型定义与版本，并实际运行生成的示例。FerroChart 原生 API 和 lightweight-charts 兼容入口是不同的接口；改造已有集成时，请参阅[迁移指南](migrate.md)。

## 以文本形式读取文档

- [llms.txt](https://ferrochart.com/llms.txt) 是精简索引。将它提供给助手，可以定位相关指南章节和 API 参考。
- [llms-full.txt](https://ferrochart.com/llms-full.txt) 将英文指南与示例目录汇集在一份文本文档中。适合助手需要更广泛的背景资料、且能接受较大输入的情况。
- [JavaScript API 概览](js-api.md)和[自动生成的 API 参考](https://ferrochart.com/docs/api)可用于核对方法名和选项。[实用配方](cookbook.md)提供面向具体任务的示例。

这些文本文件与网站使用同一份源文件生成。处理明确的任务时，优先使用索引和相关章节；使用当前文档中的选项之前，请检查已安装库的版本。
