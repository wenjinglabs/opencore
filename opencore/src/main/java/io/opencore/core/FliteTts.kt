package io.opencore.core

import android.content.Context
import android.speech.tts.TextToSpeech
import java.util.Locale

/**
 * Kotlin side of the clean-room 4-symbol TTS shim. The native `libflite.so` /
 * `libfliteWrapper.so` libraries forward Minecraft's NarratorLinux JNA calls to
 * [onNativeSpeak], which speaks through the Android system TextToSpeech engine.
 */
@UnstableApi
class FliteTts(context: Context) : TextToSpeech.OnInitListener {
    private val tts = TextToSpeech(context.applicationContext, this)
    private val pending = ArrayDeque<String>()

    @Volatile
    private var ready = false

    init {
        instance = this
        System.loadLibrary("flite")
        System.loadLibrary("fliteWrapper")
    }

    override fun onInit(status: Int) {
        if (status != TextToSpeech.SUCCESS) return
        tts.language = Locale.getDefault()
        ready = true
        synchronized(pending) {
            while (pending.isNotEmpty()) {
                tts.speak(pending.removeFirst(), TextToSpeech.QUEUE_FLUSH, null, "opencore")
            }
        }
    }

    fun speak(text: String) {
        if (ready) {
            tts.speak(text, TextToSpeech.QUEUE_FLUSH, null, "opencore")
        } else {
            synchronized(pending) { pending.addLast(text) }
        }
    }

    fun shutdown() {
        tts.shutdown()
        if (instance === this) instance = null
    }

    companion object {
        @Volatile
        private var instance: FliteTts? = null

        @JvmStatic
        fun onNativeSpeak(text: String) {
            instance?.speak(text)
        }
    }
}
