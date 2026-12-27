# OpenCore Agent integration

Add `implementation(project(":opencore-agent"))` to the host. The optional Android
library uses `io.opencore.agent` and exposes Core and kotlinx.serialization JSON
as API dependencies. No model, account, socket or background worker is started by
registering tools. The host owns authentication, policy, interaction and transport.

## Try it without a game

```kotlin
import io.opencore.agent.*
import kotlinx.serialization.json.*

suspend fun demo() {
    val game = SimulatedGame("demo", "1.21.8", "fabric")
    val registry = AgentRegistry().games(game)
    val trace = AgentRecording()
    val args = buildJsonObject { put("instance", "demo") }
    val session = registry.session(
        principal = "offline_test",
        grants = setOf("instance.launch", "game.startup.observe"),
        approve = { it.tool.effect == Effect.LAUNCH && it.arguments == args },
        recording = trace,
    )
    session.use {
        check(it.call("instance.launch", args).ok)
        check(game.advance())
        val result = it.callFunction("game_startup_observe", args.toString())
        check(result.value["phase"] == JsonPrimitive("READY"))
        check(it.call("instance.stop", args).error == AgentError.DENIED)
        check(it.audit().size == 3)
    }
    val replay = AgentReplay.fromJson(trace.exportJson())
    check(replay.expect("instance.launch", args).ok)
    check(replay.expect("game.startup.observe", args).ok && replay.finished)
}
```

Supply a deterministic `timeline` of `GameSample` values to simulate stalls between
samples or a terminal `crashCode`. Advance explicitly with `advance()`. Use
`issues` to model a failed health check and `SimulatedSetting` to test updates.
The simulator has one revision per instance. Real configuration revisions belong
to individual files. Each simulated game has its own state.

## Bind a real instance

```kotlin
import android.content.Context
import io.opencore.core.*
import io.opencore.agent.*

fun toolsFor(
    context: Context, core: OpenCore, version: InstalledVersion,
    config: () -> LaunchConfig, attach: (LaunchHandle) -> Unit,
    confirm: suspend (Approval) -> Boolean,
): AgentSession {
    val game = CoreGame(context, core, version,
        bindings = mapOf("sound" to SettingBinding("example.json", "/sound", Schema.bool())),
        launchConfig = config, onLaunch = attach)
    val registry = AgentRegistry().games(game)
        .installs(mapOf("stable" to core.installRecipe(InstallRequest("1.21.8"))))
    return registry.session(
        principal = "local_player",
        grants = setOf("game.startup.observe", "instance.launch",
            "mod.config.read", "mod.config.update"),
        approve = confirm,
    )
}
```

Replace the example field with a known, non-sensitive field from `ModConfigs`.
Pass the installed version from `core.installer.listInstalled()`. Use one
`CoreGame` per managed instance and share it across authorized sessions.
Supply `existing` for a handle already launched for that instance in this process.
Keep credentials, JVM flags, renderer selection and surface attachment in the host.
The launch config must match the instance and use its default game directory.
A requested launch or graceful stop returns immediately. Watch the handle for
completion. Use a new game process for another real JVM launch.

| Tool | Input fields | Result |
| --- | --- | --- |
| `instance.list` | none | Shared instance IDs, versions and loaders |
| `mod.list` | instance | Top-level JAR filenames |
| `game.health.check` | instance | Issue codes and levels |
| `game.crash.diagnose` | instance | Last recognized crash code or null |
| `game.startup.observe` | instance | Phase, elapsed time, counts, optional task and diagnostics |
| `game.performance.observe` | instance | Cumulative submitted frames and host-provided metrics |
| `instance.launch`, `instance.stop` | instance | Request acknowledgement |
| `mod.config.list` | instance | Allowed aliases and value schemas |
| `mod.config.read` | instance, setting | Scalar value and revision |
| `mod.config.update` | instance, setting, revision, value | Updated value and revision |
| `instance.install` | recipe | Installed instance ID |

Config tools require field bindings. Values are strings, finite numbers or booleans.
Read again on `CONFLICT` and review the new value before retrying. `BUSY` indicates a
concurrent operation or an active instance. Installation requires a host-defined
recipe. Grant `instance.install` separately and set an appropriate session timeout.
Recreate the registry to share a newly installed instance.

## Policy and custom tools

* Build a separate registry for each allowed set of instances, field aliases and
  recipes. Grants are exact tool names and cover the whole registered scope.
  Session creation snapshots the tool table and grants. Never accept a principal,
  grant list or approval from the model.
* Use `registry.register(AgentTool("pack.info", "Read pack status.")) { ... }`
  with a handler returning a JSON object. The default effect is `READ`. Declare
  every side effect explicitly with `WRITE`, `INSTALL`, `LAUNCH` or `STOP`.
  Handlers and validators are trusted host code. Keep validators pure.
* `Schema.obj` rejects extra keys. Use `text`, `choice`, `integer`, `number`,
  `bool`, `array` and `anyOf` for constraints. Optional output schemas validate
  successful responses. This is a JSON Schema subset. The optional `validate`
  callback checks additional policy before approval, including per-instance types.
* Every non-read call needs the host's suspending `approve` callback. Inspect its
  principal, tool, effect and validated arguments. Missing approval yields
  `APPROVAL_REQUIRED`, a refusal yields `REJECTED`. Use `ToolFailure(AgentError...)`
  for known failures. Other exceptions yield `FAILED` without exception text.
* Calls serialize within one session. Avoid re-entering it from handlers or callbacks.
  `close()` prevents new dispatch and rechecks pending approvals. Cancellation and
  the default 30 second timeout are cooperative and cannot undo committed changes.
  Check actual state before retrying. Caller cancellation propagates.
* `audit()` keeps the last 128 dispatched calls by default, including denial and
  validation errors. `onAudit` receives metadata without arguments or results.
  Transport errors before dispatch are outside this history.
* `AgentRecording` is off by default. Captures include **raw arguments and results**
  of granted, validated calls, including execution failures and rejected approvals.
  Store them privately. The default bounds are 128 steps and 1,048,576 characters.
  A truncated recording cannot be replayed. Replay reads captured results only,
  never invokes handlers, and leaves the cursor unchanged on an expectation mismatch.
  Use `peek()`, `next()`, `expect()` and `rewind()` to inspect it.

## Transport adapters

`session.tools()` returns the granted tools. `session.functions()` exports nested
function definitions with dots converted to underscores. Duplicate aliases are
rejected. Pass the alias and JSON argument object string to `callFunction`.
Direct Kotlin calls use canonical names and a `JsonObject`.

Create one `McpAdapter(session)` per client. Pass one complete JSON-RPC message to
`handle(message)` and send its response when non-null. This implements the
[2025-11-25 MCP tools subset](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)
with `initialize`, `notifications/initialized`, `ping`, `tools/list` and `tools/call`.
Notifications never execute tools. Unknown and ungranted tools share one RPC
error. Execution errors return `isError` with an error code. Success includes
structured content and a text representation. The host handles framing, connection
lifetime, authentication and rate limits. Messages and argument strings are limited
to 65,536 characters and 32 nesting levels. Handler results are limited to 262,144
characters. See [headless verification](HEADLESS.md).
