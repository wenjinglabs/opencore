package io.opencore.core

import java.io.File

/** Mod loaders supported by the installer (Minecraft 1.20.1+ only). */
@UnstableApi
sealed interface ModLoader {
    val id: String

    data object Fabric : ModLoader {
        override val id: String get() = "fabric"
    }

    data object Forge : ModLoader {
        override val id: String get() = "forge"
    }

    data object NeoForge : ModLoader {
        override val id: String get() = "neoforge"
    }
}

/** What to download and install: a modern Minecraft version, optionally with a mod loader. */
@UnstableApi
data class InstallRequest(
    /** Minecraft version id, e.g. "1.20.1". Only 1.20.1+ is supported. */
    val mcVersion: String,
    val loader: ModLoader? = null,
    /** Exact loader version, or null for "latest compatible with [mcVersion]". */
    val loaderVersion: String? = null,
)

/** A version present in the managed game directory. */
@UnstableApi
data class InstalledVersion(
    /** Unique id of the installed profile (may differ from [mcVersion] for loader installs). */
    val id: String,
    val mcVersion: String,
    val loader: ModLoader?,
    val gameDirectory: File,
)

/** Streamed progress of [Installer.install] / [Installer.installModpack]. */
@UnstableApi
sealed interface InstallEvent {
    enum class Phase { MANIFEST, RUNTIME_PACK, LIBRARIES, ASSETS, MOD_LOADER, MODPACK, VERIFY }

    data class Progress(
        val phase: Phase,
        val currentFile: String?,
        val downloadedBytes: Long,
        /** Null when the server does not report a content length. */
        val totalBytes: Long?,
    ) : InstallEvent

    data class Completed(val versionId: String) : InstallEvent

    data class Failed(
        val cause: Throwable,
        /** True when simply retrying (same request) may succeed, e.g. network errors. */
        val retriable: Boolean,
    ) : InstallEvent
}
