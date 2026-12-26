package io.opencore.core

import org.junit.Assert.*
import org.junit.Test

class OptimizerFlagsTest {
    private val balanced = Optimizer.flags(OptimizerProfile.BALANCED, "x86_64")

    @Test fun balancedX64LimitsSpareHeapWithoutLimitingMaxHeapOrJit() {
        assertTrue("-XX:MaxGCPauseMillis=30" in balanced)
        assertTrue("-XX:GCTimeRatio=6" in balanced)
        assertTrue("-XX:MinHeapFreeRatio=15" in balanced)
        assertTrue("-XX:MaxHeapFreeRatio=35" in balanced)
        assertFalse(balanced.any { it.startsWith("-Xmx") || "Tiered" in it || "CICompilerCount" in it })
        assertTrue(Optimizer.flags(OptimizerProfile.COMPAT, "x86_64").isEmpty())
        val performance = Optimizer.flags(OptimizerProfile.PERFORMANCE, "x86_64")
        assertTrue("-XX:CICompilerCount=2" in performance)
        assertFalse(performance.any { "HeapFreeRatio" in it })
    }

    @Test fun customHeapRatioNeverPairsWithAnIncompatibleDefault() {
        for (flag in listOf("-XX:MinHeapFreeRatio=45", "-XX:MaxHeapFreeRatio=10")) {
            val merged = Optimizer.merge(balanced, listOf(flag, "-Xmx1024m"))
            assertEquals(listOf(flag), merged.filter { "HeapFreeRatio" in it })
            assertEquals("-Xmx1024m", merged.last())
        }
    }

    @Test fun explicitGcChoiceAndBooleanOverridesWin() {
        val agent = "-javaagent:/sample/agent.jar"
        val serial = Optimizer.merge(listOf(agent) + balanced, listOf("-XX:+UseSerialGC"))
        assertEquals(listOf(agent, "-XX:+UseSerialGC"), serial)
        val override = listOf(
            "-XX:+UseG1GC", "-XX:-ParallelRefProcEnabled", "-XX:MaxGCPauseMillis=80", "-XX:GCTimeRatio=12",
        )
        val g1 = Optimizer.merge(balanced, override)
        assertEquals(override, g1.takeLast(override.size))
        assertFalse("-XX:+ParallelRefProcEnabled" in g1)
        assertEquals(1, g1.count { it == "-XX:+UseG1GC" })
        assertEquals(1, g1.count { it.startsWith("-XX:MaxGCPauseMillis=") })
        assertEquals(1, g1.count { it.startsWith("-XX:GCTimeRatio=") })
    }

    @Test fun balancedLaunchDefersFreeRatiosToThePlannerButPreservesHostOverrides() {
        val defaults = Optimizer.merge(balanced, emptyList(), deferRatios = true)
        assertEquals(balanced.filterNot { "HeapFreeRatio" in it }, defaults)
        val host = listOf("-XX:MinHeapFreeRatio=44", "-Xmx2g", "-Dopencore.optimizer.compactHeap=true")
        assertEquals(defaults + host, Optimizer.merge(balanced, host, deferRatios = true))
        val serial = listOf("-XX:+UseSerialGC")
        assertEquals(serial, Optimizer.merge(balanced, serial, deferRatios = true))
    }
}
