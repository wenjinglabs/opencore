package io.opencore.openbridge

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull

/** Only the host can opt a capability in. A mod cannot cause arbitrary module downloads. */
internal class CapabilityDemand(
    private val load: suspend (String) -> Unit,
    private val failure: (Throwable) -> Unit,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val allowed = mutableSetOf<String>()
    private val requests = mutableMapOf<String, Job>()
    private var closed = false

    @Synchronized
    fun allow(names: Collection<String>) {
        if (!closed) allowed += names
    }

    // A single lazy job covers concurrent probes. A failure stays unavailable until
    // the host explicitly requests a retry, even if a mod polls every frame.
    fun request(name: String, canWait: Boolean) {
        val (task, first) = synchronized(this) {
            if (closed || name !in allowed) return
            val existing = requests[name]
            if (existing != null) existing to false
            else {
                val job = scope.launch(start = CoroutineStart.LAZY) {
                    try {
                        load(name)
                    } catch (e: Exception) {
                        if (e !is kotlinx.coroutines.CancellationException) failure(e)
                    }
                }
                requests[name] = job
                job to true
            }
        }
        task.start()
        // Allow a cached module to attach on the first off-main-thread call.
        // A slow network fetch continues on IO without blocking later polls.
        if (first && canWait && !task.isCompleted) runBlocking {
            withTimeoutOrNull(150L) { task.join() }
        }
    }

    @Synchronized
    fun close() {
        closed = true
        allowed.clear()
        scope.cancel()
    }

    companion object {
        private val optional = setOf(Capability.SENSORS, Capability.AUDIO, Capability.CAMERA)

        /** Keep single-purpose prepares eager, including an explicit camera-only request. */
        fun partition(names: List<String>): Pair<List<String>, List<String>> {
            val unique = names.distinct()
            if (Capability.INPUT !in unique && Capability.DISPLAY !in unique) return unique to emptyList()
            return unique.partition { it !in optional }
        }
    }
}
