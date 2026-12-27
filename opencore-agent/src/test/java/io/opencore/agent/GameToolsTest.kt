package io.opencore.agent

import kotlinx.coroutines.async
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class GameToolsTest {
    private val game = SimulatedGame("demo", "1.21.8", "fabric", jars = listOf("test.jar"),
        settings = mapOf("sound" to SimulatedSetting(Schema.bool(), JsonPrimitive(true))))
    private val target = obj("""{"instance":"demo"}""")
    private val read = obj("""{"instance":"demo","setting":"sound"}""")
    private val write = obj("""{"instance":"demo","setting":"sound","revision":"1","value":false}""")
    private fun AgentRegistry.allowed(trace: AgentRecording? = null) =
        session("demo", tools().map { it.name }.toSet(), approve = { true }, recording = trace)

    @Test fun scopesAndPerFieldSchemaAreCheckedBeforeApproval() = runTest {
        val other = SimulatedGame("other", "1.20.1", settings = mapOf(
            "sound" to SimulatedSetting(Schema.integer(0, 5), JsonPrimitive(1))))
        val registry = AgentRegistry().games(game, other)
        var approvals = 0
        val s = registry.session("test", setOf("mod.config.update"), approve = { approvals++; true })
        for (bad in listOf(write.toString().replace("demo", "other"), write.toString().replace("demo", "../demo"),
            write.toString().replace("sound", "key"), write.toString().replace("false", "1"),
            write.toString().dropLast(1) + ""","path":"config"}""")) {
            assertEquals(AgentError.INVALID_ARGUMENTS, s.call("mod.config.update", obj(bad)).error)
        }
        assertEquals(0, approvals)
        assertEquals(JsonPrimitive(true), game.read("sound")["value"])
        assertEquals(AgentError.DENIED, s.call("mod.config.read", read).error)
    }

    @Test fun concurrentUpdatesUseOneRevisionAndReplayHasNoEffects() = runTest {
        val registry = AgentRegistry().games(game)
        val trace = AgentRecording()
        val a = registry.allowed(trace)
        val b = registry.allowed()
        assertEquals(Schema.bool().json(), a.call("mod.config.list", target).value["sound"])
        assertEquals("1", a.call("mod.config.read", read).value.text("revision"))
        val jobs = listOf(a, b).map { async { it.call("mod.config.update", write) } }
        val results = jobs.map { it.await() }
        assertEquals(1, results.count { it.ok })
        assertEquals(1, results.count { it.error == AgentError.CONFLICT })
        val replay = trace.replay()
        replay.expect("mod.config.list", target)
        replay.expect("mod.config.read", read)
        assertEquals(results.first(), replay.expect("mod.config.update", write))
        assertEquals(obj("""{"revision":"2","value":false}"""), game.read("sound"))
    }

    @Test fun timelineAndMetrics() = runTest {
        val s = AgentRegistry().games(game).allowed()
        assertEquals(JsonPrimitive("test.jar"), s.call("mod.list", target).value["jars"]!!.jsonArray.single())
        assertEquals(AgentError.UNAVAILABLE, s.call("game.startup.observe", target).error)
        assertTrue(s.call("instance.launch", target).ok)
        assertEquals(AgentError.BUSY, s.call("instance.launch", target).error)
        assertEquals(AgentError.BUSY, s.call("mod.config.update", write).error)
        assertEquals("JVM", s.call("game.startup.observe", target).value.text("phase"))
        assertTrue(game.advance())
        assertFalse(game.advance())
        assertEquals("READY", s.call("game.startup.observe", target).value.text("phase"))
        assertEquals("12", s.call("game.performance.observe", target).value.text("submittedFrames"))
        assertTrue(s.call("instance.stop", target).ok)
        assertEquals(AgentError.UNAVAILABLE, s.call("game.performance.observe", target).error)
        assertTrue(s.call("instance.launch", target).ok)
        assertTrue(s.call("instance.stop", target).ok)
        assertFalse(game.advance())
        assertEquals("STOPPED", game.startup().text("phase"))
        assertEquals("0", game.startup().text("elapsedMs"))
    }

    @Test fun crashAndHealthScenarios() = runTest {
        val broken = SimulatedGame("demo", "1.21.8", issues = listOf("MISSING"))
        val s = AgentRegistry().games(broken).allowed()
        assertEquals(AgentError.FAILED, s.call("instance.launch", target).error)
        assertEquals("MISSING", s.call("game.health.check", target).value.getValue("issues")
            .jsonArray.single().jsonObject.text("code"))
        val crash = SimulatedGame("demo", "1.21.8", timeline = listOf(
            GameSample("JVM", 0), GameSample("MIXINS", 100, crashCode = "MIXIN_ERROR")))
        val c = AgentRegistry().games(crash).allowed()
        c.call("instance.launch", target)
        assertTrue(crash.advance())
        assertEquals("MIXIN_ERROR", c.call("game.crash.diagnose", target).value.text("code"))
        assertEquals("FAILED", c.call("game.startup.observe", target).value.text("phase"))
    }

    @Test fun recipeIsFixedAndDoesNotExpandScope() = runTest {
        var installs = 0
        val registry = AgentRegistry().games(game).installs(mapOf("stable" to { installs++; "new" }))
        val s = registry.allowed()
        assertEquals(12, s.tools().size)
        assertEquals(AgentError.INVALID_ARGUMENTS,
            s.call("instance.install", obj("""{"recipe":"stable","url":"untrusted"}""")).error)
        assertEquals("new", s.call("instance.install", obj("""{"recipe":"stable"}""")).value.text("instance"))
        assertEquals(1, installs)
        assertEquals(1, s.call("instance.list").value.getValue("instances").jsonArray.size)
        assertEquals(AgentError.INVALID_ARGUMENTS, s.call("instance.launch", obj("""{"instance":"new"}""")).error)
    }
}
