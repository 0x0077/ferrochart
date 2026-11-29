# FerroChart skill

Give a coding assistant FerroChart-specific setup, API guidance and working
examples. The skill covers browser charts, frameworks, Python/Jupyter, Rust
desktop applications and C ABI integrations. It includes focused references
and links to the generated API documentation.

## Claude Code plugin

In a Claude Code session:

```text
/plugin marketplace add 0x0077/ferrochart
/plugin install ferrochart@ferrochart
```

Choose Install in the plugin panel. To install from a terminal instead:

```sh
claude plugin marketplace add 0x0077/ferrochart && claude plugin install ferrochart@ferrochart
```

Start a new session to load the plugin, then ask for a FerroChart task. You can
also invoke `/ferrochart:ferrochart` explicitly. The plugin only supplies the
skill; install the runtime package for your application separately.

The repository root is the plugin root; its `skills/` directory is discovered
automatically. The marketplace and plugin use the same name. See the official
[marketplace format](https://code.claude.com/docs/en/plugins/marketplace-reference)
and [plugin manifest](https://code.claude.com/docs/en/plugins/manifest-reference).

## Manual installation

Clone or download [the repository](https://github.com/0x0077/ferrochart), then
from its root copy the whole skill directory, including `references/`:

```sh
mkdir -p ~/.claude/skills
cp -R skills/ferrochart ~/.claude/skills/
```

Use this for a first installation; when updating, replace the existing
`ferrochart` skill directory with the new copy. A manually installed skill is
invoked as `/ferrochart`. Choose either the plugin or manual route to avoid
loading two copies.

For other tools supporting Agent Skills, copy `skills/ferrochart/` into the
tool's skill directory. Keep `SKILL.md` and `references/` together; follow that
tool's instructions for loading local skills.

## Try it

> Use FerroChart to make a React candlestick chart with volume and an SMA.
> Feed live bars without recreating the chart, and clean up on unmount.

The entry point is [SKILL.md](SKILL.md). The website's
[AI assistants guide](https://ferrochart.com/docs/ai-assistants) explains the
[llms.txt index](https://ferrochart.com/llms.txt) and
[full-text guide](https://ferrochart.com/llms-full.txt).
