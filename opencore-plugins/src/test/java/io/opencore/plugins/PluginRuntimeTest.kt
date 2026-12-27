package io.opencore.plugins

import io.opencore.agent.*
import kotlinx.coroutines.*
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class PluginRuntimeTest {
    @get:Rule val dir = TemporaryFolder()
    private val reg = AgentRegistry()
        .register(AgentTool("count", "Read.")) { buildJsonObject { put("n", 2) } }
        .register(AgentTool("save", "Write.", Schema.obj("n" to Schema.integer()), Effect.WRITE)) {
            writes++
            it
        }
    private var writes = 0
    private fun plugin(v: Int, code: String? = null) = PluginPackage.parse(
        """{"api":1,"id":"demo","version":$v,"name":"Test","actions":[{"id":"run","title":"Go",""" +
            (if (code == null) """"steps":[{"tool":"count"}]""" else """"script":${JsonPrimitive(code)}""") + "}]}")
    private val v1 = plugin(1)
    private val v2 = plugin(2, """
        call count
        let size = previous.n
        if var.size > 1
          if input.active == true
            return "on"
          else
            return "off"
          end
        end
        return "empty"
    """.trimIndent())
    private val v3 = plugin(3, """call count
call save {"n":{"previous":"n"}}""")
    private val PluginPackage.item get() = listing("alice")
    private class Market(var pkg: PluginPackage) : PluginMarket {
        override suspend fun catalog() = listOf(pkg.listing("alice"))
        override suspend fun download(listing: PluginListing) = pkg.json
        override suspend fun upload(plugin: PluginPackage): PluginListing {
            pkg = plugin
            return plugin.listing("alice")
        }
    }
    private suspend fun PluginRuntime.installFirst() = install(v1.item, v1, v1.permissions)
    private suspend fun expectInvalid(block: suspend () -> Unit) {
        try { block(); fail("unexpected success") } catch (_: IllegalArgumentException) { }
    }

    @Test fun hotSwitchRollbackPersistenceAndUninstall() = runTest {
        val host = PluginRuntime.open(dir.root, reg)
        host.installFirst()
        assertEquals(JsonPrimitive(2), host.run(v1.item, "run").value["n"])
        val market = Market(v2)
        assertTrue(host.update(market, v2.item))
        assertEquals(v2.item, host.cards.value.single().listing)
        assertEquals(AgentError.CLOSED, host.run(v1.item, "run").error)
        for (b in listOf(true, false)) {
            val input = buildJsonObject { put("active", b) }
            assertEquals(JsonPrimitive(if (b) "on" else "off"), host.run(v2.item, "run", input).value["message"])
        }
        assertEquals(AgentError.INVALID_ARGUMENTS, host.run(v2.item, "run").error)
        host.rollback(v2.item)
        assertFalse(host.update(market, v2.item))
        host.setEnabled(v1.item, false)
        val restored = PluginRuntime.open(dir.root, reg)
        assertEquals(AgentError.CLOSED, restored.run(v1.item, "run").error)
        assertEquals(2, restored.cards.value.single().previousVersion)
        restored.setEnabled(v1.item, true)
        restored.rollback(v1.item)
        assertEquals(v2.item, restored.cards.value.single().listing)
        restored.uninstall(v2.item)
        assertTrue(PluginRuntime.open(dir.root, reg).cards.value.isEmpty())
    }

    @Test fun tamperSpoofAndDowngradeKeepTheOldVersion() = runTest {
        val host = PluginRuntime.open(dir.root, reg)
        host.installFirst()
        val market = Market(v1)
        expectInvalid { host.update(market, v2.item) }
        expectInvalid { host.install(v2.item.copy(sha256 = "0".repeat(64)), v2, v2.permissions) }
        expectInvalid { host.install(v2.listing("other"), v2, v2.permissions) }
        expectInvalid { host.install(v1.item, v1, v1.permissions) }
        assertFalse(host.update(market, v2.listing("other")))
        val bad = plugin(2, """call count {"extra":true}""")
        assertFalse(host.update(Market(bad), bad.item))
        assertTrue(host.run(v1.item, "run").ok)
    }

    @Test fun updatesCannotExpandAuthorityAndWritesRequireApproval() = runTest {
        val host = PluginRuntime.open(dir.root, reg)
        host.installFirst()
        assertFalse(host.update(Market(v3), v3.item))
        expectInvalid { host.install(v3.item, v3, v1.permissions) }
        assertEquals(v1.item, host.cards.value.single().listing)
        host.install(v3.item, v3, v3.permissions)
        assertEquals(AgentError.REJECTED, host.run(v3.item, "run").error)
        assertEquals(0, writes)
        val audit = mutableListOf<String>()
        val permitted = PluginRuntime.open(dir.root, reg, approve = { listing, req ->
            listing == v3.item && req.arguments["n"] == JsonPrimitive(2)
        }, audit = { _, event -> audit.add(event.tool) })
        assertTrue(permitted.run(v3.item, "run").ok)
        assertEquals(1, writes)
        assertEquals(listOf("count", "save"), audit)
    }

    @Test fun disablingDuringApprovalRevokesTheInFlightSession() = runTest {
        val entered = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        val host = PluginRuntime.open(dir.root, reg, approve = { _, _ ->
            entered.complete(Unit)
            release.await()
            true
        })
        host.install(v3.item, v3, v3.permissions)
        // Match the real clock used by the concurrent disk commit.
        val call = async(Dispatchers.Default) { host.run(v3.item, "run") }
        entered.await()
        host.setEnabled(v3.item, false)
        release.complete(Unit)
        assertEquals(AgentError.CLOSED, call.await().error)
        assertEquals(0, writes)
    }

    @Test fun updateCannotResurrectAnUninstalledPlugin() = runTest {
        val host = PluginRuntime.open(dir.root, reg)
        host.installFirst()
        val market = object : PluginMarket by Market(v2) {
            override suspend fun download(listing: PluginListing): String {
                host.uninstall(v1.item)
                return v2.json
            }
        }
        assertFalse(host.update(market, v2.item))
        assertTrue(host.cards.value.isEmpty())
    }

    @Test fun boundedLanguageAndStrictManifest() = runTest {
        for (bad in listOf("loop", "call ../file", "if var.x == 1", "else", "end", "return null",
            "call count\n".repeat(17), "return true\n".repeat(65), "if 1 == 1\n".repeat(9) + "end\n".repeat(9))) {
            expectInvalid { plugin(4, bad) }
        }
        for (bad in listOf(v1.json.replace("demo", "../demo"), v1.json.replace("\"api\":1", "\"api\":2"),
            v1.json.replace("\"api\":1", "\"entry\":\"file\",\"api\":1"), " ".repeat(65537))) {
            expectInvalid { PluginPackage.parse(bad) }
        }
        val unknown = plugin(4, "call unregistered")
        expectInvalid { PluginRuntime.open(dir.root, reg).install(unknown.item, unknown, unknown.permissions) }
    }

    @Test fun scopedAgentAndScriptSharePermissionsAndRevokeOnReturn() = runTest {
        val pkg = plugin(4, "agent functions\nfunction count\nagent audit\nreturn previous.message")
        val host = PluginRuntime.open(dir.root, reg)
        host.install(pkg.item, pkg, pkg.permissions)
        assertEquals(JsonPrimitive("count OK"), host.run(pkg.item, "run").value["message"])
        val recording = AgentRecording()
        val expired = host.withAgent(pkg.item, recording) { session ->
            assertEquals(1, session.functions().size)
            assertEquals(AgentError.DENIED, session.call("save").error)
            assertTrue(session.callFunction("count", "{}").ok)
            session
        }
        assertEquals(AgentError.CLOSED, expired.call("count").error)
        assertTrue(recording.replay().expect("count").ok)
        assertEquals(0, writes)
    }
}
