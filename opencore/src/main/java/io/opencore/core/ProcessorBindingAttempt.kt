package io.opencore.core

import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/**
 * Local authority for one disposable processor binding, not for the remote JVM.
 * The send claim is single-use. A send already claimed just before cancellation
 * may still finish; closing this attempt does not prove remote worker quiescence.
 */
internal class ProcessorBindingAttempt {
    private val phase = AtomicInteger(NEW)
    private val result = CompletableDeferred<Int>()

    fun connected(send: () -> Unit) {
        if (!phase.compareAndSet(WAITING, SENT)) return
        // Reduce late dispatch after terminal/cancel; never hold a lock over Binder.
        if (phase.get() != SENT) return
        runCatching(send).onFailure { error ->
            if (phase.compareAndSet(SENT, CLOSED)) result.completeExceptionally(error)
        }
    }

    fun reply(code: Int) {
        if (phase.compareAndSet(SENT, CLOSED)) result.complete(code)
    }

    // Android disconnected, null binding, or binding died: fail this attempt.
    // Do not rebind or resend an installer processor that may have started.
    fun unavailable() {
        while (true) {
            val current = phase.get()
            if (current != WAITING && current != SENT) return
            if (phase.compareAndSet(current, CLOSED)) {
                result.complete(-98)
                return
            }
        }
    }

    suspend fun bindAndAwait(bind: () -> Boolean, unbind: () -> Unit): Int {
        currentCoroutineContext().ensureActive()
        check(phase.compareAndSet(NEW, WAITING)) { "Processor binding already used" }
        var attempted = false
        try {
            currentCoroutineContext().ensureActive()
            attempted = true
            check(bind()) { "Failed to bind ProcessorService" }
            return result.await()
        } finally {
            // Close the local send/reply authority even if bind throws or the
            // caller is cancelled, then release any attempted Android binding.
            phase.set(CLOSED)
            try {
                result.cancel()
            } finally {
                if (attempted) runCatching(unbind)
            }
        }
    }

    private companion object {
        const val NEW = 0
        const val WAITING = 1
        const val SENT = 2
        const val CLOSED = 3
    }
}
