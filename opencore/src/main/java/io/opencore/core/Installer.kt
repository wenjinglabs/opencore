package io.opencore.core

import kotlinx.coroutines.flow.Flow
import java.io.File

/**
 * Installs game versions (and their runtime packs) into the core-managed
 * game directory.
 */
@UnstableApi
interface Installer {
    /**
     * Cold flow: collecting it starts the install; cancelling the collector
     * cancels the install (partial downloads are resumed on retry).
     */
    fun install(request: InstallRequest): Flow<InstallEvent>

    /** Installs a Modrinth modpack (`.mrpack`) into an isolated instance directory. */
    fun installModpack(mrpack: File): Flow<InstallEvent>

    fun listInstalled(): List<InstalledVersion>

    fun remove(versionId: String)
}
