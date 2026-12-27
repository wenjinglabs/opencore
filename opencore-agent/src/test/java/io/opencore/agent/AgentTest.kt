package io.opencore.agent

import kotlinx.coroutines.*
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

internal fun obj(text: String) = Json.parseToJsonElement(text).jsonObject

class AgentTest {
    private val tool = AgentTool("demo.set", "Change test state.",
        Schema.obj("level" to Schema.integer(1, 3)), Effect.WRITE, Schema.obj("ok" to Schema.bool()))
    private val input = obj("""{"level":2}""")
    private val done = obj("""{"ok":true}""")

    @Test fun defaultDenyAndSnapshots() = runTest {
        var count = 0
        val registry = AgentRegistry().register(tool) { count++; done }
        val none = registry.session("alice")
        val user = registry.session("bob", setOf(tool.name))
        registry.register(AgentTool("read", "New tool.")) { done }
        assertTrue(none.tools().isEmpty())
        assertEquals(listOf("demo.set"), user.tools().map { it.name })
        assertEquals(AgentError.DENIED, none.call(tool.name, input).error)
        assertEquals(AgentError.APPROVAL_REQUIRED, user.call(tool.name, input).error)
        assertEquals(AgentError.UNKNOWN_TOOL, user.call("read").error)
        assertEquals(0, count)
        assertThrows(IllegalArgumentException::class.java) { registry.register(tool) { done } }
        assertThrows(IllegalArgumentException::class.java) {
            registry.register(AgentTool("demo_set", "Collision")) { done }
        }
        assertThrows(IllegalArgumentException::class.java) { registry.session("bad", setOf("*")) }
    }

    @Test fun validatesBeforeApprovalAndDoesNotTrustAliasOrPayload() = runTest {
        var count = 0
        var approvals = 0
        val session = AgentRegistry().register(tool) { count++; done }.session("bob", setOf(tool.name), approve = {
            approvals++
            assertEquals("bob", it.principal)
            assertEquals(input, it.arguments)
            assertEquals(Effect.WRITE, it.tool.effect)
            true
        })
        for (bad in listOf("{}", "[]", "not json", """{"level":0}""", """{"level":"2"}""",
            """{"level":2,"approved":true}""", """{"level":2,"principal":"administrator"}""")) {
            assertEquals(AgentError.INVALID_ARGUMENTS, session.callFunction("demo_set", bad).error)
        }
        assertEquals(0, approvals)
        assertEquals(AgentError.UNKNOWN_TOOL, session.callFunction("demo.set", "{}").error)
        assertEquals(done, session.callFunction("demo_set", input.toString()).value)
        assertEquals(1, count)
        assertEquals(1, approvals)
        assertEquals("demo_set", session.functions().single().jsonObject.getValue("function").jsonObject.text("name"))
        assertEquals("demo.set", session.audit().last().tool)
    }

    @Test fun deniedOrRevokedAtApprovalNeverRuns() = runTest {
        val registry = AgentRegistry().register(tool) { error("unexpected handler") }
        val denied = registry.session("test", setOf(tool.name), approve = { false })
        assertEquals(AgentError.REJECTED, denied.call(tool.name, input).error)
        lateinit var closed: AgentSession
        closed = registry.session("test", setOf(tool.name), approve = { closed.close(); true })
        assertEquals(AgentError.CLOSED, closed.call(tool.name, input).error)
        assertTrue(closed.functions().isEmpty())
    }

    @Test fun malformedOutputAndExceptionsFailClosed() = runTest {
        val audit = mutableListOf<AuditEntry>()
        val registry = AgentRegistry()
            .register(tool) { obj("""{"ok":"true"}""") }
            .register(AgentTool("broken", "Fails without exposing internals.")) { error("private contents") }
        val session = registry.session("test", setOf(tool.name, "broken"), approve = { true },
            onAudit = { audit.add(it); error("observer failed") }, historyLimit = 2)
        assertEquals(AgentError.INVALID_RESULT, session.call(tool.name, input).error)
        assertEquals(AgentError.FAILED, session.call("broken").error)
        session.call("private contents", obj("""{"secret":"private contents"}"""))
        assertEquals(listOf(2L, 3L), session.audit().map { it.sequence })
        assertEquals(3, audit.size)
        assertFalse(audit.toString().contains("private contents"))
    }

    @Test fun cancellationAndTimeoutAreDifferent() = runTest {
        val entered = CompletableDeferred<Unit>()
        val session = AgentRegistry().register(AgentTool("slow", "Suspend.")) {
            entered.complete(Unit)
            awaitCancellation()
        }.session("test", setOf("slow"), timeoutMs = 25)
        val job = launch { session.call("slow") }
        entered.await()
        job.cancelAndJoin()
        assertTrue(job.isCancelled)
        assertEquals(AgentError.CANCELLED, session.audit().last().error)
        assertEquals(AgentError.TIMEOUT, session.call("slow").error)
    }

    @Test fun objectArrayAndScalarValidation() {
        val schema = Schema.obj("direction" to Schema.choice(listOf("N", "S")),
            "values" to Schema.array(Schema.number(-2.0, 1.0), 2), "name" to Schema.text(1),
            optional = setOf("name"))
        assertTrue(schema.accepts(obj("""{"direction":"N","values":[0.4,1],"name":"🚀"}""")))
        assertFalse(schema.accepts(obj("""{"direction":"X","values":[]}""")))
        assertFalse(schema.accepts(obj("""{"direction":"N","values":[0,0,0]}""")))
        assertFalse(schema.accepts(obj("""{"direction":"N","values":["1"]}""")))
        assertFalse(schema.accepts(obj("""{"direction":"N","values":[1.1]}""")))
        assertEquals(JsonPrimitive(false), schema.json()["additionalProperties"])
        assertEquals(2, schema.json().getValue("required").jsonArray.size)
    }

    @Test fun boundedReplayNeverReexecutesOrSkipsWrongInput() = runTest {
        var executions = 0
        val recording = AgentRecording()
        val session = AgentRegistry().register(tool) { executions++; done }
            .session("test", setOf(tool.name), approve = { true }, recording = recording)
        session.call(tool.name, input)
        session.close()
        val replay = AgentReplay.fromJson(recording.exportJson())
        assertThrows(IllegalArgumentException::class.java) { replay.expect(tool.name, EMPTY) }
        assertEquals(0, replay.position)
        assertEquals(done, replay.expect(tool.name, input).value)
        assertTrue(replay.finished)
        assertThrows(IllegalStateException::class.java) { replay.next() }
        replay.rewind()
        assertEquals(done, replay.next().result.value)
        assertEquals(1, executions)
    }

    @Test fun truncatedTraceCannotMasqueradeAsComplete() = runTest {
        val trace = AgentRecording(maxSteps = 1)
        val session = AgentRegistry().register(tool) { done }
            .session("test", setOf(tool.name), recording = trace)
        repeat(2) { session.call(tool.name, input) }
        assertTrue(trace.truncated)
        assertThrows(IllegalArgumentException::class.java) { trace.replay() }
    }
}
