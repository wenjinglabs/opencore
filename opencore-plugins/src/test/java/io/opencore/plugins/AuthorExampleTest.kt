package io.opencore.plugins

import io.opencore.agent.AgentRegistry
import io.opencore.agent.AgentTool
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class AuthorExampleTest {
    @get:Rule val directory = TemporaryFolder()

    @Test fun exampleUsesOnlyTwoReadToolsAndRunsWithoutAGame() = runTest {
        val json = requireNotNull(javaClass.getResourceAsStream("/instance-check.json"))
            .bufferedReader().use { it.readText() }
        val plugin = PluginPackage.parse(json)
        assertEquals(setOf("library.summary", "downloads.summary"), plugin.permissions)
        val registry = AgentRegistry()
            .register(AgentTool("library.summary", "Game count")) { buildJsonObject { put("count", 3) } }
            .register(AgentTool("downloads.summary", "Queue")) { buildJsonObject { put("failed", 2) } }
        val runtime = PluginRuntime.open(directory.root, registry)
        val item = plugin.listing("local")
        runtime.install(item, plugin, plugin.permissions)
        assertEquals(JsonPrimitive(3), runtime.run(item, "count").value["count"])
        assertEquals(JsonPrimitive("有下载失败，请打开下载管理。"), runtime.run(item, "check").value["message"])
    }

    @Test fun apiOneRejectsEnginePayloads() {
        val header = """{"api":1,"id":"engine","name":"Engine","version":1,"actions":["""
        val action = """{"id":"play","title":"Start","steps":[{"tool":"library.summary"}]}"""
        for (field in listOf("engine", "entrypoint", "nativeLibrary", "jvmArgs", "classpath")) {
            assertThrows(IllegalArgumentException::class.java) {
                PluginPackage.parse(header + action + """],"$field":"payload"}""")
            }
        }
    }
}
