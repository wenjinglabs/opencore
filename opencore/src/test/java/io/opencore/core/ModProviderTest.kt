package io.opencore.core

import java.io.File
import java.security.GeneralSecurityException
import javax.crypto.KeyGenerator
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Host-side tests use the real JVM AES/GCM implementation with ephemeral test-only master keys. */
class ModProviderTest {
    @get:Rule val temp = TemporaryFolder()
    private val master = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()
    private val first = "1".repeat(64)
    private val second = "2".repeat(64)
    private fun provider(scope: String = first) =
        ModProvider("test", "LOCAL", "demo", "https://example.invalid/v1", temp.root, scope) { master }

    @Test fun saveReplaceClearAndReadAfterReopening() = runBlocking {
        val p = provider()
        val fake = "local-fixture-only".toByteArray()
        assertFalse(p.hasKey())
        p.saveKey(fake)
        assertTrue(p.hasKey())
        val disk = File(temp.root, first)
        val original = disk.readBytes()
        assertFalse(original.decodeToString().contains(fake.decodeToString()))
        assertFalse(p.toString().contains(fake.decodeToString()))
        p.saveKey(fake)
        assertFalse(original.contentEquals(disk.readBytes()))
        var held: ByteArray? = null
        provider().withKey {
            assertArrayEquals(fake, it)
            held = it
        }
        assertTrue(held!!.all { it == 0.toByte() })
        p.saveKey(byteArrayOf(13, 21))
        provider().withKey { assertArrayEquals(byteArrayOf(13, 21), it) }
        assertTrue(provider().deleteKey())
        assertFalse(p.hasKey())
        assertFalse(p.deleteKey())
        assertTrue(runCatching { p.withKey { fail() } }.exceptionOrNull() is IllegalStateException)
    }

    @Test fun scopeAndTagAreAuthenticatedAndNoFallbackKeyIsGenerated() = runBlocking {
        val secret = "synthetic".toByteArray()
        val p = provider()
        val other = provider(second)
        p.saveKey(secret)
        assertFalse(other.hasKey())
        val disk = File(temp.root, first)
        disk.copyTo(File(temp.root, second))
        assertTrue(runCatching { other.withKey { fail() } }.exceptionOrNull() is GeneralSecurityException)
        val missing = ModProvider("test", "LOCAL", "demo", "https://example.invalid/v1", temp.root, first) { create ->
            assertFalse(create)
            error("master key unavailable")
        }
        assertTrue(runCatching { missing.withKey { fail() } }.exceptionOrNull() is IllegalStateException)
        val corrupted = disk.readBytes()
        corrupted[corrupted.lastIndex] = (corrupted.last().toInt() xor 1).toByte()
        disk.writeBytes(corrupted)
        assertTrue(runCatching { p.withKey { fail() } }.exceptionOrNull() is GeneralSecurityException)
        assertTrue(p.deleteKey())
    }

    @Test fun inputBoundsDoNotDestroyExistingKeyAndFailureErasesBuffer() = runBlocking {
        val p = provider()
        val secret = ByteArray(8192) { 42 }
        p.saveKey(secret)
        for (n in listOf(0, 8193)) {
            assertTrue(runCatching { p.saveKey(ByteArray(n)) }.exceptionOrNull() is IllegalArgumentException)
        }
        var held: ByteArray? = null
        val ex = runCatching { p.withKey { held = it; assertArrayEquals(secret, it); error("callback failed") } }.exceptionOrNull()
        assertEquals("callback failed", ex?.message)
        assertTrue(held!!.all { it == 0.toByte() })
        assertTrue(runCatching { provider("../key") }.exceptionOrNull() is IllegalArgumentException)
    }

    @Test fun simultaneousWritersLeaveOneCompleteRecord() = runBlocking {
        val slots = (1..12).map { n -> ByteArray(50) { n.toByte() } }
        slots.map { async(Dispatchers.IO) { provider().saveKey(it) } }.awaitAll()
        provider().withKey { result -> assertTrue(slots.any { it.contentEquals(result) }) }
        assertEquals(setOf("lock", first), temp.root.list()!!.toSet())
    }
}
