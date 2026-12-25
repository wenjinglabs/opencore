package io.opencore.sample

import android.os.Bundle
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.opencore.controls.GameControlsOverlay
import io.opencore.compose.MinecraftSurface
import io.opencore.compose.enableCutoutFullscreen
import io.opencore.core.InstallEvent
import io.opencore.core.InstallRequest
import io.opencore.core.LaunchConfig
import io.opencore.core.LaunchHandle
import io.opencore.core.ModLoader
import io.opencore.core.OpenCore
import io.opencore.core.OptimizerConfig
import io.opencore.core.OptimizerProfile
import io.opencore.core.Renderer
import io.opencore.core.RuntimePacks
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private fun mcVersionAtLeast(version: String, threshold: String): Boolean {
        fun parts(value: String) = value
            .substringBefore('-').substringBefore('+').split('.')
            .map { part -> part.takeWhile(Char::isDigit).toIntOrNull() ?: 0 }
        val left = parts(version)
        val right = parts(threshold)
        for (index in 0 until maxOf(left.size, right.size)) {
            val a = left.getOrElse(index) { 0 }
            val b = right.getOrElse(index) { 0 }
            if (a != b) return a > b
        }
        return true
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableCutoutFullscreen(this)
        val core = OpenCore.create(applicationContext)
        val manifestUrl = intent.getStringExtra("manifestUrl")?.takeIf { it.isNotBlank() }
            ?: BuildConfig.RUNTIME_MANIFEST_URL.takeIf { it.isNotBlank() }
        if (manifestUrl != null) {
            core.runtimePacks.configureSources(manifestUrl)
        }
        val status = mutableStateOf("opencore $core")
        val mcVersion = intent.getStringExtra("mcVersion")?.takeIf { it.isNotBlank() } ?: "1.20.1"
        fun report(message: String) {
            Log.i("OpenCoreSample", message)
            status.value = message
        }
        setContent {
            val scope = rememberCoroutineScope()
            var handle by remember { mutableStateOf<LaunchHandle?>(null) }
            var gameRunning by remember { mutableStateOf(false) }

            suspend fun prefetchCorePacks(renderer: Renderer): Renderer? {
                report("selecting renderer $renderer...")
                val resolved = if (renderer is Renderer.Custom) {
                    renderer
                } else {
                    val selected = core.runtimePacks.prefetchRenderer(renderer)
                    if (selected == null) {
                        report("no renderer pack available (requested $renderer)")
                        return null
                    }
                    selected
                }
                report("renderer ready: $resolved")
                val java = when {
                    mcVersionAtLeast(mcVersion, "26.1") -> RuntimePacks.PackId.JRE_25
                    mcVersionAtLeast(mcVersion, "1.20.5") -> RuntimePacks.PackId.JRE_21
                    else -> RuntimePacks.PackId.JRE_17
                }
                val lwjgl = when {
                    mcVersionAtLeast(mcVersion, "26.3") -> RuntimePacks.PackId.LWJGL_3_4_3
                    mcVersionAtLeast(mcVersion, "26.1") -> RuntimePacks.PackId.LWJGL_3_4
                    else -> RuntimePacks.PackId.LWJGL_3_3
                }
                val packs = listOf(
                    java,
                    lwjgl,
                    RuntimePacks.PackId.OPENAL,
                    RuntimePacks.PackId.JNA,
                    RuntimePacks.PackId.LIBJSOUND,
                )
                for (pack in packs) {
                    report("prefetching $pack...")
                    core.runtimePacks.prefetch(pack)
                    val state = core.runtimePacks.status.value[pack]
                    report("pack $pack: $state")
                    if (state !is RuntimePacks.PackState.Ready) {
                        return null
                    }
                }
                return resolved
            }

            fun selectedLoader(): ModLoader? = when (intent.getStringExtra("loader")?.lowercase()) {
                "forge" -> ModLoader.Forge
                "neoforge" -> ModLoader.NeoForge
                "vanilla", "none" -> null
                else -> ModLoader.Fabric
            }

            suspend fun installLoaderSync(loader: ModLoader?): String? {
                val existing = core.installer.listInstalled()
                    .firstOrNull { it.mcVersion == mcVersion && it.loader == loader }
                if (existing != null) {
                    report("reusing installed: ${existing.id}")
                    return existing.id
                }
                var installedId: String? = null
                core.installer.install(InstallRequest(mcVersion = mcVersion, loader = loader))
                    .collect { event ->
                        report("install: $event")
                        if (event is InstallEvent.Completed) {
                            installedId = event.versionId
                            report("installed: ${event.versionId}")
                        }
                    }
                return installedId
            }

            fun selectedRenderer(): Renderer {
                val raw = intent.getStringExtra("renderer")?.trim()?.lowercase() ?: "gl4es"
                if (raw.startsWith("custom:")) {
                    return Renderer.Custom(raw.removePrefix("custom:"))
                }
                return when (raw) {
                    "mobileglues", "mg" -> Renderer.MobileGlues
                    "angle" -> Renderer.Angle
                    "zink" -> Renderer.Zink
                    "turnip" -> Renderer.Turnip
                    else -> Renderer.Gl4es
                }
            }

            fun launchVersion(versionId: String, renderer: Renderer = selectedRenderer()) {
                val extraJvm = intent.getStringExtra("jvmArgs")
                    ?.split(' ')
                    ?.filter { it.isNotBlank() }
                    ?: emptyList()
                val optimizer = if (intent.getBooleanExtra("optimizer", false)) {
                    val profile = when (intent.getStringExtra("optimizerProfile")?.lowercase()) {
                        "performance" -> OptimizerProfile.PERFORMANCE
                        "compat" -> OptimizerProfile.COMPAT
                        else -> OptimizerProfile.BALANCED
                    }
                    OptimizerConfig(profile = profile, verbose = true)
                } else {
                    null
                }
                val memoryMb = intent.getIntExtra("memoryMb", 0).takeIf { it > 0 }
                val renderScale = intent.getStringExtra("renderScale")?.toFloatOrNull() ?: 1f
                val eglStats = intent.getBooleanExtra("eglStats", false)
                val created = core.launch(
                    LaunchConfig(
                        account = core.auth.offline("Steve"),
                        versionId = versionId,
                        renderer = renderer,
                        jvmArgs = extraJvm,
                        memoryMb = memoryMb,
                        renderScale = renderScale,
                        optimizer = optimizer,
                        extraEnv = if (eglStats) mapOf("OPENCORE_EGL_STATS" to "1") else emptyMap(),
                    )
                )
                handle = created
                scope.launch {
                    created.state.collect { state ->
                        if (state is io.opencore.core.LaunchState.GameRunning) gameRunning = true
                        report("launch state: $state")
                    }
                }
                scope.launch { created.logs.collect { Log.i("OpenCoreSample", "log: $it") } }
            }

            fun runEndToEnd(loader: ModLoader? = selectedLoader()) {
                scope.launch {
                    val renderer = prefetchCorePacks(selectedRenderer())
                    if (renderer == null) {
                        report("e2e aborted: runtime pack prefetch failed")
                        return@launch
                    }
                    val versionId = installLoaderSync(loader)
                    if (versionId == null) {
                        report("e2e aborted: $loader $mcVersion install failed")
                        return@launch
                    }
                    launchVersion(versionId, renderer)
                }
            }

            fun installFabric() {
                scope.launch { installLoaderSync(ModLoader.Fabric) }
            }

            fun prefetchJre() {
                scope.launch {
                    core.runtimePacks.prefetch(RuntimePacks.PackId.JRE_17)
                    report("runtime pack: ${core.runtimePacks.status.value[RuntimePacks.PackId.JRE_17]}")
                }
            }

            fun installTestMrpack() {
                scope.launch {
                    core.installer.installModpack(java.io.File(filesDir, "test.mrpack"))
                        .collect { event ->
                            report("mrpack: $event")
                            if (event is InstallEvent.Completed) report("mrpack installed: ${event.versionId}")
                        }
                }
            }

            LaunchedEffect(Unit) {
                when (intent.getStringExtra("auto")) {
                    "e2e" -> runEndToEnd()
                    "install" -> installFabric()
                    "prefetch" -> prefetchJre()
                    "mrpack" -> installTestMrpack()
                    "launch" -> launchVersion(intent.getStringExtra("versionId") ?: "1.20.1")
                }
            }

            Box(Modifier.fillMaxSize()) {
                handle?.let { MinecraftSurface(handle = it) }
                if (gameRunning) {
                    GameControlsOverlay(Modifier.fillMaxSize())
                }
                if (!gameRunning) {
                    Column(
                        modifier = Modifier.align(Alignment.TopStart).padding(24.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(status.value)
                        if (handle == null) {
                            Button(onClick = { runEndToEnd(ModLoader.Fabric) }) { Text("Run E2E (1.20.1 Fabric)") }
                            Button(onClick = { runEndToEnd(ModLoader.Forge) }) { Text("Run E2E (1.20.1 Forge)") }
                            Button(onClick = { installFabric() }) { Text("Install Fabric 1.20.1") }
                            Button(onClick = { prefetchJre() }) { Text("Prefetch JRE 17") }
                            Button(onClick = { installTestMrpack() }) { Text("Install test.mrpack") }
                            Button(onClick = { launchVersion("1.20.1") }) { Text("Launch 1.20.1") }
                        }
                    }
                }
            }
        }
    }
}
