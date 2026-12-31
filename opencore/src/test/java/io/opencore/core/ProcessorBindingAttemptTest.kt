package io.opencore.core

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.*
import kotlin.coroutines.Continuation
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.startCoroutine
import org.junit.Assert.*
import org.junit.Test

/** Generic local callback/order model; not Android Binder or remote-process tests. */
class ProcessorBindingAttemptTest {
    @Test fun successfulSendAndReplyRemainSingleUse() = runBlocking {
        val binding = ProcessorBindingAttempt()
        var binds = 0
        var sends = 0
        var unbinds = 0
        binding.connected { sends++ }
        binding.reply(90)
        binding.unavailable()
        val code = binding.bindAndAwait(
            bind = {
                binds++
                binding.connected { sends++ }
                binding.connected { sends++ }
                binding.reply(0)
                binding.unavailable()
                binding.reply(44)
                true
            },
            unbind = { unbinds++ },
        )
        assertEquals(0, code)
        binding.connected { sends++ }
        binding.reply(17)
        assertEquals(1, binds)
        assertEquals(1, sends)
        assertEquals(1, unbinds)
        try {
            binding.bindAndAwait({ binds++; true }, { unbinds++ })
            fail("second use must refuse")
        } catch (expected: IllegalStateException) {
            assertEquals("Processor binding already used", expected.message)
        }
        assertEquals(1, binds)
        assertEquals(1, unbinds)
    }

    @Test fun explicitUnavailableTerminalBeforeOrAfterConnection() = runBlocking {
        // All three Android callbacks map to unavailable() in ProcessorService.
        for (label in listOf("disconnected", "bindingDied", "nullBinding")) {
            for (afterSend in listOf(false, true)) {
                val binding = ProcessorBindingAttempt()
                var sends = 0
                var unbinds = 0
                val code = binding.bindAndAwait(
                    bind = {
                        if (afterSend) binding.connected { sends++ }
                        binding.unavailable()
                        binding.connected { sends++ }
                        binding.reply(0)
                        binding.unavailable()
                        true
                    },
                    unbind = { unbinds++ },
                )
                assertEquals(label, -98, code)
                assertEquals(label, if (afterSend) 1 else 0, sends)
                assertEquals(label, 1, unbinds)
            }
        }
    }

    @Test fun failedBindStillAttemptsUnbindAndOriginalErrorSurvives() = runBlocking {
        val binding = ProcessorBindingAttempt()
        var binds = 0
        var unbinds = 0
        val problem = try {
            binding.bindAndAwait(
                bind = { binds++; false },
                unbind = { unbinds++; throw IllegalArgumentException("not registered") },
            )
            throw AssertionError("false binding accepted")
        } catch (error: IllegalStateException) { error }
        assertEquals("Failed to bind ProcessorService", problem.message)
        assertEquals(1, binds)
        assertEquals(1, unbinds)
        var sends = 0
        binding.connected { sends++ }
        assertEquals(0, sends)
    }

    @Test fun throwingBindPreservesExactExceptionAndReleasesAttempt() = runBlocking {
        val binding = ProcessorBindingAttempt()
        val denied = SecurityException("authored")
        var unbinds = 0
        try {
            binding.bindAndAwait({ throw denied }, { unbinds++; throw IllegalArgumentException("fake unbind") })
            fail("exception masked")
        } catch (caught: SecurityException) { assertSame(denied, caught) }
        assertEquals(1, unbinds)
        var sends = 0
        binding.connected { sends++ }
        assertEquals(0, sends)
    }

    @Test fun dispatchFailurePreservesExceptionAndNeverResends() = runBlocking {
        val binding = ProcessorBindingAttempt()
        val failure = IllegalArgumentException("authored send")
        var sends = 0
        var unbinds = 0
        try {
            binding.bindAndAwait(
                bind = {
                    binding.connected { sends++; throw failure }
                    binding.connected { sends++ }
                    binding.unavailable()
                    binding.reply(0)
                    true
                },
                unbind = { unbinds++ },
            )
            fail("send failure masked")
        } catch (caught: IllegalArgumentException) {
            // Coroutine stack-trace recovery may copy the same exception with
            // the original as cause; do not introduce a different failure.
            assertEquals(failure.message, caught.message)
            assertTrue(caught === failure || caught.cause === failure)
        }
        assertEquals(1, sends)
        assertEquals(1, unbinds)
    }

    @Test fun failedUnbindDoesNotOverwriteSuccessfulReply() = runBlocking {
        val binding = ProcessorBindingAttempt()
        var unbinds = 0
        val code = binding.bindAndAwait(
            bind = {
                binding.connected { binding.reply(7) }
                true
            },
            unbind = { unbinds++; throw IllegalArgumentException("fake unbind") },
        )
        assertEquals(7, code)
        assertEquals(1, unbinds)
    }

    @Test fun cancelWhileWaitingClosesLocalAuthorityAndUnbinds() = runBlocking {
        val binding = ProcessorBindingAttempt()
        var unbinds = 0
        var binds = 0
        val finished = AtomicReference<Throwable?>()
        val job = launch(start = CoroutineStart.UNDISPATCHED) {
            try {
                binding.bindAndAwait({ binds++; true }, { unbinds++; throw IllegalArgumentException("fake unbind") })
                fail("cancelled wait returned")
            } catch (error: CancellationException) {
                finished.set(error)
                throw error
            }
        }
        assertEquals(1, binds)
        job.cancel(CancellationException("authored cancel"))
        job.join()
        assertTrue(job.isCancelled)
        assertTrue(finished.get() is CancellationException)
        assertEquals("authored cancel", finished.get()?.message)
        assertEquals(1, unbinds)
        var late = 0
        binding.connected { late++ }
        assertEquals(0, late)
        binding.reply(0)
        binding.unavailable()
    }

    @Test fun claimedSendMayFinishAfterCancelButCannotReopenOrResend() = runBlocking {
        val binding = ProcessorBindingAttempt()
        val sends = AtomicInteger()
        val unbinds = AtomicInteger()
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val failure = AtomicReference<Throwable?>()
        val job = launch(start = CoroutineStart.UNDISPATCHED) {
            binding.bindAndAwait({ true }, { unbinds.incrementAndGet() })
        }
        val worker = Thread {
            try {
                binding.connected {
                    sends.incrementAndGet()
                    entered.countDown()
                    if (!release.await(5, TimeUnit.SECONDS)) {
                        val error = AssertionError("fixture release missing")
                        failure.set(error)
                        throw error
                    }
                    binding.reply(0)
                }
            } catch (error: Throwable) { failure.set(error) }
        }
        worker.start()
        try {
            assertTrue(entered.await(5, TimeUnit.SECONDS))
            job.cancelAndJoin()
            assertTrue(job.isCancelled)
            assertEquals(1, unbinds.get())
            binding.connected { sends.incrementAndGet() }
            binding.unavailable()
        } finally {
            release.countDown()
            worker.join(5000)
        }
        assertFalse(worker.isAlive)
        assertNull(failure.get())
        assertEquals(1, sends.get())
        // This proves local rejection of a later callback only; the already
        // claimed remote send is deliberately not asserted stopped.
        binding.connected { sends.incrementAndGet() }
        assertEquals(1, sends.get())
    }

    @Test fun oldTerminalCallbackCannotAffectIndependentNextAttempt() = runBlocking {
        val old = ProcessorBindingAttempt()
        val fresh = ProcessorBindingAttempt()
        var sends = 0
        var unbinds = 0
        assertEquals(-98, old.bindAndAwait(
            { old.unavailable(); true }, { unbinds++ },
        ))
        val actual = fresh.bindAndAwait(
            bind = {
                old.connected { sends++ }
                old.reply(77)
                old.unavailable()
                fresh.connected { sends++; fresh.reply(0) }
                true
            },
            unbind = { unbinds++ },
        )
        assertEquals(0, actual)
        assertEquals(1, sends)
        assertEquals(2, unbinds)
    }


    @Test fun alreadyCancelledContextDoesNotBindUnbindOrConsumeAttempt() = runBlocking {
        val binding = ProcessorBindingAttempt()
        val cancelled = Job().apply { cancel(CancellationException("authored pre-cancel")) }
        val answer = CompletableDeferred<Result<Int>>()
        var entered = 0
        var binds = 0
        var unbinds = 0
        var sends = 0
        // Execute the suspend function directly with a cancelled Job context
        // (no dispatcher can suppress entry); verify it actually enters.
        val invoke: suspend () -> Int = {
            entered++
            binding.bindAndAwait({ binds++; true }, { unbinds++ })
        }
        invoke.startCoroutine(object : Continuation<Int> {
            override val context: CoroutineContext = cancelled
            override fun resumeWith(result: Result<Int>) { answer.complete(result) }
        })
        val error = answer.await().exceptionOrNull()
        assertEquals(1, entered)
        assertTrue(error is CancellationException)
        assertEquals("authored pre-cancel", error?.message)
        assertEquals(0, binds)
        assertEquals(0, unbinds)
        binding.connected { sends++ }
        assertEquals(0, sends)
        // The pre-cancelled caller never claimed the fresh local attempt.
        val code = binding.bindAndAwait(
            bind = { binds++; binding.connected { sends++; binding.reply(0) }; true },
            unbind = { unbinds++ },
        )
        assertEquals(0, code)
        assertEquals(1, binds)
        assertEquals(1, sends)
        assertEquals(1, unbinds)
    }

    @Test fun synchronousReplyNeverOverridesFalseOrThrowingBind() = runBlocking {
        for (throwBind in listOf(false, true)) {
            val binding = ProcessorBindingAttempt()
            val original = SecurityException("authored synchronous bind failure")
            var binds = 0
            var sends = 0
            var unbinds = 0
            val actual = try {
                binding.bindAndAwait(
                    bind = {
                        binds++
                        binding.connected { sends++; binding.reply(0) }
                        if (throwBind) throw original
                        false
                    },
                    unbind = { unbinds++; throw IllegalArgumentException("fake unbind") },
                )
                throw AssertionError("failed bind overridden by accepted reply")
            } catch (error: Exception) { error }
            if (throwBind) assertSame(original, actual)
            else {
                assertTrue(actual is IllegalStateException)
                assertEquals("Failed to bind ProcessorService", actual.message)
            }
            binding.connected { sends++ }
            binding.reply(1)
            assertEquals(1, binds)
            assertEquals(1, sends)
            assertEquals(1, unbinds)
        }
    }
}
