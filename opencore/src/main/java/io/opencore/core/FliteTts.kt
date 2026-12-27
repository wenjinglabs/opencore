package io.opencore.core

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import java.util.Locale
import kotlinx.coroutines.CompletableDeferred

/** Android side of the Flite/Narrator JNI bridge. All engine access runs on the main looper. */
class FliteTts @JvmOverloads constructor(context: Context, private val offlineOnly: Boolean = false) :
    TextToSpeech.OnInitListener {
    private val main = Handler(Looper.getMainLooper())
    private val initialized = CompletableDeferred<Boolean>()
    private var pending: String? = null
    private var ready = false
    private val tts = TextToSpeech(context.applicationContext, this)
    init {
        System.loadLibrary("flite")
        System.loadLibrary("fliteWrapper")
        instance = this
    }

    override fun onInit(status: Int) {
        main.post {
            if (instance !== this) return@post
            ready = status == TextToSpeech.SUCCESS && runCatching { selectVoice() }.getOrDefault(false)
            initialized.complete(ready)
            if (ready) pending?.let(::speak)
            pending = null
        }
    }
    private fun selectVoice(): Boolean {
        val locale = Locale.getDefault()
        if (!offlineOnly) return tts.setLanguage(locale) >= 0
        val voice = tts.voices.orEmpty().filter {
            !it.isNetworkConnectionRequired && TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features.orEmpty()
        }.maxByOrNull { if (it.locale == locale) 2 else if (it.locale.language == locale.language) 1 else 0 }
        return voice != null && tts.setVoice(voice) == TextToSpeech.SUCCESS && tts.voice?.isNetworkConnectionRequired == false
    }
    suspend fun awaitReady(): Boolean = initialized.await()
    fun speak(text: String) {
        main.post {
            if (instance !== this || text.isBlank()) return@post
            if (!initialized.isCompleted) pending = text.take(TextToSpeech.getMaxSpeechInputLength())
            if (ready && (!offlineOnly || tts.voice?.isNetworkConnectionRequired == false))
                tts.speak(text, TextToSpeech.QUEUE_FLUSH, null, "opencore")
        }
    }
    fun shutdown() {
        if (instance === this) instance = null
        initialized.complete(false)
        main.post { tts.shutdown() }
    }
    companion object {
        @Volatile private var instance: FliteTts? = null
        @JvmStatic fun onNativeSpeak(text: String) { instance?.speak(text) }
    }
}
