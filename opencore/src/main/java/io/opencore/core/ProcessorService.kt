package io.opencore.core

import android.app.Service
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.Process
import kotlinx.coroutines.CompletableDeferred
import kotlin.concurrent.thread

/**
 * Isolated helper process (`:opencore_processor`) that runs Forge/NeoForge
 * installer processors via `JNI_CreateJavaVM` without calling `execv()` on
 * app-writable JRE binaries (blocked by SELinux on Android 10+) and without
 * consuming the main app process's single HotSpot JVM slot.
 */
internal class ProcessorService : Service() {
    private val incoming = receiver(MSG_RUN) { message ->
        // The Handler recycles the message as soon as the callback returns.
        val reply = message.replyTo
        val data = message.data
        thread(name = "opencore-processor-worker") {
            val count = data.getInt(KEY_COUNT, 0)
            fun arrays(prefix: String) = Array(count) { data.getStringArray("$prefix$it") ?: emptyArray() }
            val result = runCatching {
                Native.nativeRunProcessors(
                    data.getString(KEY_JAVA_BINARY).orEmpty(),
                    Array(count) { data.getString("$KEY_MAIN_PREFIX$it").orEmpty() },
                    arrays(KEY_CP_PREFIX), arrays(KEY_ARGS_PREFIX), data.getString(KEY_WORKING_DIR).orEmpty(),
                )
            }.getOrElse { -99 }
            runCatching { reply?.send(Message.obtain(null, MSG_RESULT).apply { arg1 = result }) }
            Handler(Looper.getMainLooper()).postDelayed({ Process.killProcess(Process.myPid()) }, 150L)
        }
    }

    override fun onBind(intent: Intent?): IBinder = incoming.binder

    internal data class ProcessorSpec(val mainClass: String, val classpath: Array<String>, val args: Array<String>)

    companion object {
        private const val MSG_RUN = 1
        private const val MSG_RESULT = 2
        private const val KEY_JAVA_BINARY = "javaBinary"
        private const val KEY_WORKING_DIR = "workingDir"
        private const val KEY_COUNT = "count"
        private const val KEY_MAIN_PREFIX = "main_"
        private const val KEY_CP_PREFIX = "cp_"
        private const val KEY_ARGS_PREFIX = "args_"

        private fun receiver(code: Int, receive: (Message) -> Unit) = Messenger(Handler(Looper.getMainLooper()) {
            if (it.what == code) receive(it)
            it.what == code
        })

        suspend fun runInIsolatedProcess(
            context: Context,
            javaBinary: String,
            workingDir: String,
            processors: List<ProcessorSpec>,
        ) {
            if (processors.isEmpty()) return
            val result = CompletableDeferred<Int>()
            val replyMessenger = receiver(MSG_RESULT) { result.complete(it.arg1) }
            val connection = object : ServiceConnection {
                override fun onServiceConnected(name: ComponentName?, binder: IBinder?) {
                    val remote = Messenger(binder)
                    val bundle = Bundle().apply {
                        putString(KEY_JAVA_BINARY, javaBinary)
                        putString(KEY_WORKING_DIR, workingDir)
                        putInt(KEY_COUNT, processors.size)
                        processors.forEachIndexed { i, spec ->
                            putString("${KEY_MAIN_PREFIX}$i", spec.mainClass)
                            putStringArray("${KEY_CP_PREFIX}$i", spec.classpath)
                            putStringArray("${KEY_ARGS_PREFIX}$i", spec.args)
                        }
                    }
                    val msg = Message.obtain(null, MSG_RUN).apply {
                        data = bundle
                        replyTo = replyMessenger
                    }
                    runCatching { remote.send(msg) }.onFailure { result.completeExceptionally(it) }
                }

                override fun onServiceDisconnected(name: ComponentName?) { result.complete(-98) }
            }
            val intent = Intent(context, ProcessorService::class.java)
            check(context.bindService(intent, connection, Context.BIND_AUTO_CREATE)) { "Failed to bind ProcessorService" }
            val code = try {
                result.await()
            } finally {
                runCatching { context.unbindService(connection) }
            }
            check(code == 0) { "Forge/NeoForge processor batch failed with exit code $code" }
        }
    }
}
