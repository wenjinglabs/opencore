package io.opencore.core

import android.content.Context
import kotlinx.coroutines.flow.SharedFlow

/**
 * Entry point of the library. Create once per process:
 *
 * ```
 * val core = OpenCore.create(context)
 * core.installer.install(InstallRequest(mcVersion = "1.21.1")).collect { ... }
 * val account = core.auth.offline("Steve")
 * val handle = core.launch(LaunchConfig(account = account, versionId = "1.21.1"))
 * ```
 *
 * UI glue (surface + input) lives in the optional `:opencore-compose`
 * artifact; everything else is here.
 */
interface OpenCore {
    val installer: Installer
    val auth: Auth
    val runtimePacks: RuntimePacks

    /** See [CoreEvent]. */
    val events: SharedFlow<CoreEvent>

    fun launch(config: LaunchConfig): LaunchHandle
    fun launch(config: LaunchConfig, options: StartupOptions): LaunchHandle =
        throw UnsupportedOperationException("Startup options require an updated Core implementation")

    companion object {
        @JvmStatic
        fun create(context: Context, config: OpenCoreConfig = OpenCoreConfig()): OpenCore =
            OpenCoreImpl(context.applicationContext ?: context, config)
    }
}
