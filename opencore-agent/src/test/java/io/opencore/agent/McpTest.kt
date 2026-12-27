package io.opencore.agent

import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class McpTest {
    private var count = 0
    private val tool = AgentTool("demo.write", "Update.", Schema.obj("ok" to Schema.bool()), Effect.WRITE)
    private val registry = AgentRegistry().register(tool) { count++; it }
        .register(AgentTool("hidden", "Unshared tool.")) { count++; EMPTY }
    private val session = registry.session("demo", setOf(tool.name), approve = { true })
    private val rpc = McpAdapter(session)
    private val params = """{"name":"demo.write","arguments":{"ok":true}}"""
    private suspend fun request(method: String, data: String = "{}"): JsonObject =
        obj(rpc.handle("""{"jsonrpc":"2.0","id":"abc","method":"$method","params":$data}""")!!).also {
            assertEquals(JsonPrimitive("abc"), it["id"])
        }
    private fun JsonObject.code() = getValue("error").jsonObject.getValue("code").jsonPrimitive.int
    private suspend fun initialize() {
        val data = """{"protocolVersion":"other","clientInfo":{"name":"test","version":"1"},"capabilities":{}}"""
        assertEquals(McpAdapter.VERSION, request("initialize", data).getValue("result").jsonObject.text("protocolVersion"))
        assertEquals(-32002, request("tools/call", params).code())
        assertNull(rpc.handle("""{"jsonrpc":"2.0","method":"notifications/initialized"}"""))
    }

    @Test fun handshakeAndSchemas() = runTest {
        assertEquals(-32002, request("tools/list").code())
        assertEquals(-32602, request("initialize").code())
        initialize()
        assertEquals(-32600, request("initialize").code())
        assertEquals(-32601, request("other").code())
        assertEquals(EMPTY, request("ping")["result"])
        val listed = request("tools/list").getValue("result").jsonObject.getValue("tools").jsonArray
        assertEquals(tool.mcp(), listed.single())
        assertEquals(tool.function().getValue("function").jsonObject["parameters"],
            listed.single().jsonObject["inputSchema"])
        assertEquals(0, count)
    }

    @Test fun mcpCallsUseSessionPolicyAndValidation() = runTest {
        initialize()
        assertEquals(-32602, request("tools/call", """{"name":"hidden"}""").code())
        assertEquals(AgentError.DENIED, session.audit().last().error)
        assertEquals(-32602, request("tools/call", """{"name":"unknown"}""").code())
        val bad = request("tools/call", """{"name":"demo.write"}""").getValue("result").jsonObject
        assertEquals(JsonPrimitive(true), bad["isError"])
        assertEquals("INVALID_ARGUMENTS", bad.getValue("content").jsonArray.single().jsonObject.text("text"))
        assertEquals(0, count)
        val ok = request("tools/call", params).getValue("result").jsonObject
        assertEquals(obj("""{"ok":true}"""), ok["structuredContent"])
        assertEquals(1, count)
    }

    @Test fun notificationsAndMalformedInputCannotDispatch() = runTest {
        initialize()
        assertNull(rpc.handle("""{"jsonrpc":"2.0","method":"tools/call","params":$params}"""))
        for (raw in listOf("{", "[".repeat(64) + "]".repeat(64), " ".repeat(65537), """{"id":bad}"""))
            assertEquals(-32700, obj(rpc.handle(raw)!!).code())
        for (raw in listOf("[]", """{"jsonrpc":"2.0","id":null,"method":"tools/call","params":$params}"""))
            assertEquals(-32600, obj(rpc.handle(raw)!!).code())
        assertEquals(0, count)
        assertTrue(session.audit().isEmpty())
    }
}
