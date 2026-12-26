package io.opencore.core

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties.*
import java.io.File
import java.io.RandomAccessFile
import java.nio.file.Files
import java.nio.file.StandardCopyOption.*
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Immutable local profile. Credentials never enter game files, JNI requests or publisher snapshots. */
class ModProvider internal constructor(
    val id: String, val provider: String, val model: String, val endpoint: String,
    private val directory: File, private val scope: String, private val master: (Boolean) -> SecretKey = ::masterKey,
) {
    private val entry = File(directory, scope)
    init { require(scope.matches(Regex("[0-9a-f]{64}"))) }

    private fun <T> withLockFile(action: () -> T) = synchronized(ModProvider::class.java) {
        check(directory.isDirectory || directory.mkdirs() || directory.isDirectory)
        RandomAccessFile(File(directory, "lock"), "rw").use { f -> f.channel.lock().use { action() } }
    }
    private suspend fun <T> locked(action: () -> T) = withContext(Dispatchers.IO) { withLockFile(action) }
    suspend fun hasKey() = locked { entry.isFile }
    suspend fun deleteKey() = locked { Files.deleteIfExists(entry.toPath()) }
    suspend fun saveKey(key: ByteArray) = locked {
        require(key.size in 1..8192)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, master(true))
        cipher.updateAAD(scope.toByteArray())
        check(cipher.iv.size == 12)
        val temp = File.createTempFile("vault-", ".tmp", directory)
        try {
            temp.writeBytes(cipher.iv + cipher.doFinal(key))
            Files.move(temp.toPath(), entry.toPath(), ATOMIC_MOVE, REPLACE_EXISTING)
            Unit
        } finally { temp.delete() }
    }

    /** Use synchronously with this profile's pinned endpoint. The buffer is cleared after the callback. */
    suspend fun withKey(consume: (ByteArray) -> Unit) = withContext(Dispatchers.IO) {
        // Already on IO. Do not suspend between decryption and installing the cleanup guard.
        val key = withLockFile {
            check(entry.length() in 29L..8220L) { "[MOD_KEY_MISSING] Missing or invalid credential" }
            val bytes = entry.readBytes()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, master(false), GCMParameterSpec(128, bytes, 0, 12))
            cipher.updateAAD(scope.toByteArray())
            cipher.doFinal(bytes, 12, bytes.size - 12)
        }
        try { consume(key) } finally { key.fill(0) }
    }
}

private fun masterKey(create: Boolean): SecretKey {
    val alias = "io.opencore.mod-keys.v1"
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    (store.getKey(alias, null) as? SecretKey)?.let { return it }
    check(create) { "[MOD_KEY_MISSING] Android Keystore entry unavailable" }
    val spec = KeyGenParameterSpec.Builder(alias, PURPOSE_ENCRYPT or PURPOSE_DECRYPT)
        .setKeySize(256).setBlockModes(BLOCK_MODE_GCM).setEncryptionPaddings(ENCRYPTION_PADDING_NONE).build()
    return KeyGenerator.getInstance(KEY_ALGORITHM_AES, store.type).apply { init(spec) }.generateKey()
}
