# AI assistants

The FerroChart agent skill gives coding assistants platform-specific setup,
API guidance and recipes, so they can build charts with FerroChart's actual
API. Use it when adding a chart, connecting live data, styling a dashboard or
migrating an existing chart.

## Install the skill

In Claude Code, add the marketplace and open the plugin's installation panel:

```text
/plugin marketplace add 0x0077/ferrochart
/plugin install ferrochart@ferrochart
```

Choose **Install** in the panel. The plugin includes the `ferrochart` skill;
its instructions and topic references live in
[`skills/ferrochart/`](https://github.com/0x0077/ferrochart/tree/main/skills/ferrochart).
See the [skill README](https://github.com/0x0077/ferrochart/blob/main/skills/ferrochart/README.md)
for installation details.

To install manually, clone or download the repository, then run these commands
from its root:

```bash
mkdir -p ~/.claude/skills
cp -R skills/ferrochart ~/.claude/skills/
```

For other tools that support Agent Skills, copy the complete `skills/ferrochart`
directory into the tool's skill directory. Keep `SKILL.md` and `references/`
together. Installing the skill adds instructions for the assistant; install
the FerroChart library separately in your application as described in the
[Web](web.md), [Python](python.md), [Rust desktop](desktop.md) or
[C, C++ and C#](native.md) guide.

## Give the assistant a concrete task

Include the platform, data format and expected behavior. For example:

> Use the FerroChart skill to add a React candlestick chart with volume and a
> moving average. My feed sends UTC millisecond timestamps and full OHLC bars.
> Update the chart as bars arrive, and release its resources on unmount.

Have the assistant read only the platform and topic references it needs, check
the installed package's types and version, and run the resulting example.
FerroChart's native API and its lightweight-charts compatibility entry are
different interfaces; use the [migration guide](migrate.md) when adapting an
existing integration.

## Read the documentation as text

- [llms.txt](https://ferrochart.com/llms.txt) is the compact index. Give it to an
  assistant to locate the relevant guide chapters and API reference.
- [llms-full.txt](https://ferrochart.com/llms-full.txt) contains the English guide
  and example catalog in one text document. Use it when the assistant needs
  broader context and can accept a larger input.
- The [JavaScript API overview](js-api.md) and
  [generated API reference](https://ferrochart.com/docs/api) help verify method
  names and options. The [cookbook](cookbook.md) gives task-oriented examples.

The text files are generated from the same sources as the website. Prefer the
index and selected chapters for a focused task; check the installed library's
version before using an option shown in the current documentation.
