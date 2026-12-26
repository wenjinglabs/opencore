package io.opencore.openbridge

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.*
import org.junit.Test

class CapabilityDemandTest {
    @Test fun onlyGameBatchesDeferOptionalDevices() {
        val devices = listOf(Capability.CAMERA, Capability.SENSORS, Capability.AUDIO)
        val controls = listOf(Capability.DISPLAY, Capability.INPUT)
        assertEquals(controls to devices, CapabilityDemand.partition(controls + devices + devices))
        assertEquals(devices to emptyList<String>(), CapabilityDemand.partition(devices))
        assertEquals(listOf("custom") to emptyList<String>(), CapabilityDemand.partition(listOf("custom")))
    }

    @Test fun lazyRegistrationDoesNoIoAndSimultaneousProbesShareOneJob() {
        val started = CountDownLatch(1)
        val cancelled = CountDownLatch(1)
        val times = AtomicInteger()
        val gate = CapabilityDemand({
            times.incrementAndGet()
            started.countDown()
            try { awaitCancellation() } finally { cancelled.countDown() }
        }, { throw AssertionError(it) })
        gate.allow(listOf("camera"))
        gate.request("audio", false)
        assertEquals(0, times.get())
        try {
            val workers = List(12) { Thread { gate.request("camera", false) } }
            workers.forEach { it.start() }
            workers.forEach { it.join(1000); assertFalse(it.isAlive) }
            assertTrue(started.await(2, TimeUnit.SECONDS))
            assertEquals(1, times.get())
        } finally {
            gate.close()
        }
        assertTrue(cancelled.await(2, TimeUnit.SECONDS))
        gate.allow(listOf("sensors"))
        gate.request("sensors", true)
        assertEquals(1, times.get())
    }

    @Test fun failedQueriesDoNotRetryEveryFrameOrBlockOtherDevices() {
        val failures = AtomicInteger()
        val loaded = CountDownLatch(1)
        val failed = CountDownLatch(1)
        val gate = CapabilityDemand({
            if (it == "camera") error("offline")
            loaded.countDown()
        }, { failures.incrementAndGet(); failed.countDown() })
        try {
            gate.allow(listOf("camera", "audio"))
            gate.request("camera", true)
            assertTrue(failed.await(2, TimeUnit.SECONDS))
            repeat(500) { gate.request("camera", true) }
            gate.request("audio", true)
            assertTrue(loaded.await(2, TimeUnit.SECONDS))
            assertEquals(1, failures.get())
        } finally {
            gate.close()
        }
    }
}
