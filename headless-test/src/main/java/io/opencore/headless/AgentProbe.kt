package io.opencore.headless

import android.content.Context
import io.opencore.agent.*
import io.opencore.core.LaunchHandle
import io.opencore.core.OpenCore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.*

internal suspend fun checkAgent(
    context: Context, core: OpenCore, game: LaunchHandle, id: String, frames: Long, ready: Boolean,
): String = withContext(Dispatchers.IO) {
    val version = core.installer.listInstalled().single { it.id == id }
    val registry = AgentRegistry().games(CoreGame(context, core, version, existing = game))
    val recording = AgentRecording()
    val session = registry.session("headless", setOf("instance.list", "mod.list", "game.startup.observe",
        "game.performance.observe"), recording = recording)
    val target = buildJsonObject { put("instance", id) }
    check(session.call("instance.list").value.getValue("instances").jsonArray.size == 1)
    val mods = session.call("mod.list", target)
    mods.error?.let { throw ToolFailure(it) }
    val count = mods.value.getValue("jars").jsonArray.size
    val mcp = McpAdapter(session)
    mcp.handle("""{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}""")
    mcp.handle("""{"jsonrpc":"2.0","method":"notifications/initialized"}""")
    val response = mcp.handle("""{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"game.startup.observe","arguments":$target}}""")
    val snapshot = Json.parseToJsonElement(requireNotNull(response)).jsonObject.getValue("result")
        .jsonObject.getValue("structuredContent").jsonObject
    if (ready) check(snapshot["phase"] == JsonPrimitive("READY"))
    val perf = session.callFunction("game_performance_observe", target.toString())
    perf.error?.let { throw ToolFailure(it) }
    check(perf.value.getValue("submittedFrames").jsonPrimitive.long >= frames)
    check(session.call("instance.stop", target).error == AgentError.DENIED)
    val replay = AgentReplay.fromJson(recording.exportJson())
    replay.expect("instance.list")
    replay.expect("mod.list", target)
    check(replay.expect("game.startup.observe", target).value == snapshot)
    check(replay.expect("game.performance.observe", target) == perf && replay.finished)
    check(session.audit().size == 5 && session.audit().last().error == AgentError.DENIED)
    session.close()
    "AGENT $count ${session.audit().size} DENIED REPLAY"
}
