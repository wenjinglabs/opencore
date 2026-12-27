# Community plugins

For Songxu Launcher see [the Chinese author guide](PLUGIN_DEVELOPMENT.zh-CN.md)
and a [runnable JSON example](../opencore-plugins/src/test/resources/instance-check.json).
The tool names below describe a custom host. Each host supplies its own registry.
For a separate Android project, run `python3 scripts/publish_android.py` in a Git
clone and use the printed Maven repository with `mavenLocal()`. This builds
`io.opencore:opencore-plugins:1.0.0` and its dependencies locally.

Use `implementation(project(":opencore-plugins"))` in the host. The optional
library uses `io.opencore.plugins`. The host provides an authenticated origin,
tool registry, UI and a private storage directory. No background worker starts
automatically. Community packages are UTF-8 JSON documents up to 65,536 bytes.

## Example

```json
{
  "api": 1,
  "id": "queue",
  "version": 1,
  "name": "Queue",
  "description": "Show pending work.",
  "actions": [
    {"id":"status","title":"Count","steps":[{"tool":"queue.count"}]},
    {"id":"check","title":"Check","script":"call queue.count\nif previous.count == 0\n  return \"Idle\"\nelse\n  return previous.count\nend"}
  ]
}
```

Each package declares 1–16 unique actions. Plugin, publisher and action IDs
match `[a-z][a-z0-9_-]{0,47}`. Increment the positive integer version for each
release. Each action contains either 1–16 ordered steps or a script.
The runtime derives permissions from every call, including inactive branches.

```kotlin
import io.opencore.agent.*
import io.opencore.plugins.*
import java.io.File
import kotlinx.serialization.json.*

suspend fun installReviewed(
    directory: File, market: PluginMarket, item: PluginListing,
    ask: suspend (PluginPackage) -> Boolean,
): PluginRuntime {
    val registry = AgentRegistry().register(AgentTool("queue.count", "Count queued jobs.")) {
        buildJsonObject { put("count", 2) }
    }
    val runtime = PluginRuntime.open(directory, registry)
    val pkg = market.fetch(item)
    if (ask(pkg)) runtime.install(item, pkg, pkg.permissions)
    return runtime
}
```

Use one runtime per private directory. Render `runtime.cards` as a StateFlow.
Pass the displayed listing and action ID to `runtime.run(listing, id, input)`.
A host may expose custom [Agent tools](AGENT.md), including AI workflows.
Each invocation gets a separate session. Actual arguments pass through Agent
validation. Non-read tools require an additional host approval on each call.
Use the runtime's audit callback for persistent host-side auditing.

A trusted host can connect a model or an MCP client to an installed revision.
Use a new adapter per client and keep its connection inside the block.

```kotlin
runtime.withAgent(listing) { session ->
    val definitions = session.functions()
    val rpc = McpAdapter(session)
    // Forward definitions to the host model or use rpc.handle(message) for MCP.
    // Run session.callFunction(alias, argumentsJson) with the model's response.
}
```

Only tools authorized for that plugin are visible. The session closes on block
exit, update, disable or uninstall. An unavailable revision raises `ToolFailure`.
The optional recording captures sensitive arguments and results. Keep it local
and pass it explicitly only when needed. See [Agent replay](AGENT.md).

## Script rules

A script contains up to 8,192 UTF-16 code units, 64 instructions, 16 calls
and 8 nested conditions. Use one instruction per line. Blank lines and
lines beginning with `#` after trimming are ignored.

| Instruction | Meaning |
| --- | --- |
| `call queue.count` | Invoke a literal tool name and replace the previous result |
| `function queue.count` | Invoke the same scoped tool through its function alias |
| `agent tools` | List this plugin's canonical tool names in `message` and `count` |
| `agent functions` | List its function aliases in `message` and `count` |
| `agent audit` | Inspect this action's completed call names and outcomes only |
| `call queue.item {"id":{"input":"id"}}` | Bind a scalar argument from host input |
| `let n = previous.count` | Save a scalar field |
| `if var.n > 0`, `else`, `end` | Conditional execution with optional alternative |
| `return "Idle"` | Return a scalar in the result's message field |

Expressions are JSON strings, booleans, finite numbers or single fields on
`input`, `previous` and `var`. The left operand of a condition must be one token.
Use `==` and `!=` for scalar equality, or `<`, `>`, `<=`, `>=` for numeric
comparisons. Step arguments use the same JSON object as a call, with literal
scalars or single-key reference objects. Missing fields and invalid comparisons
fail the action. A failed tool stops execution. Without a return, the final
tool response is returned. There are no loops, code imports or native entry points.

## Updates

The market implements `catalog`, `download` and `upload`. Validate authors on the
server. SHA-256 checks the exact downloaded bytes against a trusted listing.
A digest cannot authenticate a compromised origin. Use HTTPS and keep authority
on the host. Treat names, descriptions and results as untrusted text.

For each newer listing, call `runtime.update(market, listing)`. Automatic
activation requires the same publisher, an enabled installation, known tools
and no new permissions. A false return means there was no switch. For new
permissions, preview the fetched package and obtain explicit consent before
calling `install`. Exceptions during download, validation or disk replacement
leave the current version active. A bad runtime result may still require manual
rollback. Committed external side effects cannot be undone by a switch.

The current package and one previous version share an atomically replaced file.
`rollback` exchanges these versions. The higher version remains the automatic
update floor so a rollback survives refresh. Disable and uninstall close active
sessions. Operations already executing may finish. Old UI actions cannot dispatch
against a different version. This mechanism updates host plugins only. It does
not replace the game JVM, loaded mods, native libraries or the host application.
