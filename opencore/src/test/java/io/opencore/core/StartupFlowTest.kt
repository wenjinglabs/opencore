package io.opencore.core

import java.io.File
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import org.junit.Assert.*
import org.junit.Test

class StartupFlowTest {
    @Test fun concurrentSamplesReachHostWithoutReplacingActiveEntry() = runBlocking {
        val options = StartupOptions.DEFAULT
        val session = StartupSession(options, StartupHistory(File("."), "test", null, options)) { 42L }
        val tasks = async(start = CoroutineStart.UNDISPATCHED) { session.tasks.take(4).toList() }
        session.accept("[oc-item] MOD client 24 39 modmenu TW9kIE1lbnU")
        session.accept("[oc-item] CLASS 7001 net.minecraft.class_310")
        session.accept("[oc-item] PACK vanilla")
        assertEquals("modmenu", session.snapshot().task.id)
        session.accept("[oc-item] DONE client 25 1234")
        val entries = withTimeout(2000) { tasks.await() }
        assertEquals(listOf("modmenu", "net.minecraft.class_310", "vanilla", "modmenu"), entries.map { it.id })
        assertTrue(entries.first().isActive)
        assertEquals(1234L, entries.last().durationUs)
        session.finish(false)
    }
}
