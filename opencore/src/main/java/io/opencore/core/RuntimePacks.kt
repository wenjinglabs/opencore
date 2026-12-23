package io.opencore.core

import kotlinx.coroutines.flow.StateFlow

/**
 * The heavyweight binaries (JREs, renderers, LWJGL, OpenAL, SDL3, JNA) are NOT
 * bundled in the AAR; they are downloaded on demand as versioned packs with
 * sha256 verification and resumable downloads.
 *
 * Sources are tried in order; hosts may prepend their own mirrors (server
 * owners pointing at their own CDN). The built-in defaults are
 * GitHub Releases (authoritative) plus a China mirror.
 */
@UnstableApi
interface RuntimePacks {
    enum class PackId {
        JRE_17, JRE_21, JRE_25,
        LWJGL_3_3, LWJGL_3_4,
        RENDERER_MOBILEGLUES, RENDERER_ZINK, RENDERER_ANGLE, RENDERER_TURNIP, RENDERER_GL4ES,
        OPENAL, SDL3, JNA, LIBJSOUND,
    }

    sealed interface PackState {
        data object NotDownloaded : PackState
        data class Downloading(val downloadedBytes: Long, val totalBytes: Long?) : PackState
        data class Ready(val localPath: String) : PackState
        data object Corrupted : PackState
    }

    val status: StateFlow<Map<PackId, PackState>>

    /**
     * Replaces the source list. Earlier entries win; the built-in defaults are
     * appended automatically when not present.
     */
    fun configureSources(vararg urls: String)

    /** Downloads a pack ahead of time (no-op when already [PackState.Ready]). */
    suspend fun prefetch(pack: PackId)

    /**
     * Prepares [preferred] for launch. If its pack cannot be prepared the
     * built-in renderer matrix is tried in fallback order; returns the
     * renderer that is ready, or `null` when none could be prepared.
     */
    suspend fun prefetchRenderer(preferred: Renderer): Renderer?
}
