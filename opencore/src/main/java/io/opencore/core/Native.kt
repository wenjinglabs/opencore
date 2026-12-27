package io.opencore.core

import android.view.Surface

fun interface FileProgress {
    /** Return false to cancel. Total is zero until known. */
    fun update(written: Long, total: Long, lanes: Int): Boolean
}

/**
 * Low-level JNI bridge. Loaded once per process; engine work stays in Rust
 * (`libopencore.so`) and the clean-room native launch/surface/input bridge
 * (`libopencore_bridge.so`).
 */
object Native {
    @Volatile var logSink: ((String) -> Unit)? = null

    init {
        System.loadLibrary("opencore")
        System.loadLibrary("opencore_bridge")
        // Clean-room SDL3 compatibility layer for Minecraft 26.3+ (loaded on demand by LWJGL).
        runCatching { System.loadLibrary("opencore_sdl") }
        // Load the clean-room TTS shim up front so JNI_OnLoad can cache FliteTts.
        runCatching { System.loadLibrary("flite") }
        runCatching { System.loadLibrary("fliteWrapper") }
        runCatching { System.loadLibrary("flite_cmu_us_kal16") }
    }

    @JvmStatic fun onNativeLog(line: String) { logSink?.invoke(line) }
    /** ABI of the loaded bridge, including on devices with binary translation. */
    external fun nativeAbi(): String
    external fun nativeVersion(): String
    external fun nativeCompileLaunchPlan(inputJson: String): Array<String>
    external fun nativeScanInstances(root: String): Array<String>
    external fun nativeModConfigs(root: String, id: String, game: String, templates: String, request: String): String
    external fun nativeInstanceJars(instanceDir: String): Array<String>
    external fun nativeDownloadBudget(): Int
    external fun nativeConfigureDownloadMirrors(rules: String)
    /** Blocking, no redirects. Validate the source URL before calling. */
    external fun nativeDownloadFile(
        url: String, destination: String, expectedSize: Long, digest: String,
        maxBytes: Long, progress: FileProgress,
    )
    external fun nativeInstall(requestJson: String): String
    external fun nativePrepareTracked(
        root: String, request: String, archive: String, sources: String, progress: java.util.function.Predicate<String>,
    ): Array<String>
    external fun nativePrepareSession(
        root: String, request: String, archive: String, sources: String, progress: java.util.function.LongPredicate,
    ): Array<String>
    external fun nativeWarmGame(root: String, id: String)
    external fun nativeClassMappings(root: String, id: String, mode: Int): ByteArray?
    external fun nativeCheckGame(root: String, id: String, game: String, sources: String, repair: Boolean): Array<String>
    external fun nativeDiagnose(log: String): Array<String>
    external fun nativeDiagnoseLast(root: String, id: String, game: String): Array<String>
    external fun nativePrepareInstall(requestJson: String): Array<String>
    external fun nativeFinalizeInstall(instanceDir: String)
    external fun nativeInstallMrpack(archivePath: String, root: String): String
    external fun nativePrepareMrpackInstall(archivePath: String, root: String): Array<String>
    external fun nativePrepareLaunch(requestJson: String): Array<String>
    external fun nativeEnsureRuntimePack(runtimeRoot: String, packKey: String, manifestPath: String, sourcesLines: String): String
    external fun nativeEnsureRuntimePacks(runtimeRoot: String, packKeys: String, manifestPath: String, sourcesLines: String): String
    external fun nativeLaunchJvm(
        javaBinary: String, jvmArgs: Array<String>, mainClass: String,
        gameArgs: Array<String>, env: Array<String>, workingDir: String,
    ): Int
    external fun nativeRequestExitJvm()
    external fun nativeKillJvm()
    external fun nativeRunProcessors(
        javaBinary: String, mainClasses: Array<String>, classpaths: Array<Array<String>>,
        argLists: Array<Array<String>>, workingDir: String,
    ): Int
    /** The effective refresh rate reported by the attached Android display. */
    external fun nativeDisplayRefreshRate(hz: Float)
    /** Process-wide successful main-window EGL swaps, excluding offscreen surfaces. */
    external fun nativeSubmittedFrames(): Long
    external fun nativeAttachSurface(surface: Surface?, width: Int, height: Int): Boolean
    external fun nativeDetachSurface()
    external fun nativeSwapBuffers(): Boolean
    external fun nativeTuneRenderThread(): Int
    external fun nativeInputKey(keycode: Int, action: Int): Int
    external fun nativeInputPointer(x: Float, y: Float, action: Int): Int
    external fun nativeIsPointerGrabbed(): Boolean
    external fun nativeInputLook(dx: Float, dy: Float): Int
    external fun nativeInputMouseButton(button: Int, action: Int): Int
    external fun nativeInputChar(codePoint: Int): Int
    external fun nativePendingInputCount(): Int
    external fun nativePollInput(out: IntArray): Int
}
