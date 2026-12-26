package io.opencore.core

import kotlinx.coroutines.flow.Flow
import java.io.File

/**
 * Installs game versions (and their runtime packs) into the core-managed
 * game directory.
 */
interface Installer {
    /**
     * Cold flow: collecting it starts the install; cancelling the collector
     * cancels the install (partial downloads are resumed on retry).
     */
    fun install(request: InstallRequest): Flow<InstallEvent>

    /** Installs a Modrinth modpack (`.mrpack`) into an isolated instance directory. */
    fun installModpack(mrpack: File): Flow<InstallEvent>

    /** Uses a host-selected instance ID without changing the archive or its pack name. */
    fun installModpack(mrpack: File, instanceId: String): Flow<InstallEvent> =
        throw UnsupportedOperationException("Custom instance IDs are not supported by this installer")

    fun listInstalled(): List<InstalledVersion>

    fun remove(versionId: String)
}
