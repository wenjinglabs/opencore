package io.opencore.core

import kotlinx.coroutines.flow.StateFlow

/**
 * The heavyweight binaries (JREs, renderers, LWJGL, OpenAL, SDL3, JNA) are NOT
 * bundled in the AAR; they are downloaded on demand as versioned packs with
 * sha256 verification and resumable downloads.
 *
 * Hosts configure their own manifest mirrors in priority order via
 * [configureSources]; the core does not hardcode private CDN URLs.
 */
interface RuntimePacks {
    enum class PackId(internal val key: String) {
        JRE_17("jre-17"), JRE_21("jre-21"), JRE_25("jre-25"),
        LWJGL_3_3("lwjgl-3.3"), LWJGL_3_4("lwjgl-3.4"), LWJGL_3_4_3("lwjgl-3.4.3"),
        RENDERER_MOBILEGLUES("renderer-mobileglues"), RENDERER_ZINK("renderer-zink"),
        RENDERER_ANGLE("renderer-angle"), RENDERER_TURNIP("renderer-turnip"), RENDERER_GL4ES("renderer-gl4es"),
        OPENAL("openal"), SDL3("sdl3"), JNA("jna"), LIBJSOUND("libjsound"),
    }

    sealed interface PackState {
        data object NotDownloaded : PackState
        data class Downloading(val downloadedBytes: Long, val totalBytes: Long?) : PackState
        data class Ready(val localPath: String) : PackState
        data object Corrupted : PackState
    }

    val status: StateFlow<Map<PackId, PackState>>

    /**
     * Replaces the source list in priority order. With no sources, reads a
     * host-provided `files/runtime/packs.json` backed by local verified blobs.
     */
    fun configureSources(vararg urls: String)

    /** Verifies the extracted files, repairing missing files from cached blobs when possible. */
    suspend fun prefetch(pack: PackId)

    /**
     * Prepares several packs in one batch: the manifest is loaded once, shared
     * blobs are downloaded once with bounded concurrency, and per-pack failures
     * are reflected in [status] without throwing.
     */
    suspend fun prefetchAll(packs: List<PackId>) {
        for (pack in packs) prefetch(pack)
    }

    /**
     * Prepares [preferred] for launch. If its pack cannot be prepared the
     * built-in renderer matrix is tried in fallback order; returns the
     * renderer that is ready, or `null` when none could be prepared.
     */
    suspend fun prefetchRenderer(preferred: Renderer): Renderer?
}
