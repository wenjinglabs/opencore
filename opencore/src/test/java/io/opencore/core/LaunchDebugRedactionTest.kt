package io.opencore.core

import java.io.File
import org.junit.Assert.*
import org.junit.Test

class LaunchDebugRedactionTest {
    private val canary = "synthetic-launch-private-canary"
    private val metadata = RendererMetadata(
        library = "${canary}-library", env = mapOf("${canary}-env-key" to "${canary}-env-value"),
        abis = listOf("${canary}-abi"), minApi = 29, maxApi = 37,
        minLwjgl = "${canary}-min", maxLwjgl = "${canary}-max",
    )
    private val renderer = Renderer.Custom("${canary}-renderer", metadata)
    private val account = Account.Microsoft(
        "${canary}-id", "${canary}-name", "${canary}-access",
        "${canary}-refresh", 123456L,
    )

    @Test fun routineDumpOmitsAllHostProvidedStrings() {
        val config = LaunchConfig(
            account = account, versionId = "${canary}-version", renderer = renderer,
            allowRendererFallback = false, jvmArgs = listOf("-Dtest=${canary}-argument", canary),
            memoryMb = 1024, renderScale = .75f, gameDirectory = File("/${canary}-directory"),
            extraEnv = mapOf("${canary}-key" to "${canary}-value"), optimizer = OptimizerConfig(),
        )
        for (obj in listOf(config, renderer, metadata, listOf(config, renderer, metadata))) {
            assertFalse(obj.toString().contains(canary))
        }
        assertTrue(config.toString().contains("jvmArgsCount=2"))
        assertTrue(config.toString().contains("extraEnvCount=1"))
        assertTrue(config.toString().contains("memoryMb=1024"))
        assertEquals(config, config.copy())
        assertEquals(config.hashCode(), config.copy().hashCode())
        assertEquals(account.accessToken, (config.account as Account.Microsoft).accessToken)
        assertEquals("${canary}-env-value", renderer.metadata!!.env["${canary}-env-key"])
        assertEquals("${canary}-renderer", renderer.key)
        assertEquals(canary, config.jvmArgs[1])
        assertEquals(config.extraEnv, config.copy().extraEnv)
        assertFalse(LaunchConfig(Account.offline(canary), canary).toString().contains(canary))
    }

    @Test fun failureDiagnosticIsStillAvailableExplicitlyButNotThroughToString() {
        val failure = LaunchState.Crashed("$canary actual explicit diagnostic")
        assertFalse(failure.toString().contains(canary))
        assertTrue(failure.toString().contains("logTailPresent=true"))
        assertEquals("$canary actual explicit diagnostic", failure.logTail)
        assertEquals(failure, failure.copy())
        assertEquals("Crashed(logTailPresent=false)", LaunchState.Crashed(null).toString())
    }
}
