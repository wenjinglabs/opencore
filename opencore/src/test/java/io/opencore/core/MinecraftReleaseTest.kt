package io.opencore.core

import io.opencore.core.RuntimePacks.PackId.*
import org.junit.Assert.*
import org.junit.Test

class MinecraftReleaseTest {
    @Test fun runtimeChoicesChangeAtNumericBoundaries() {
        listOf(
            Triple("1.20.1", JRE_17, LWJGL_3_3),
            Triple("1.20.4+build", JRE_17, LWJGL_3_3),
            Triple("1.20.5-rc1", JRE_21, LWJGL_3_3),
            Triple("1.20.10", JRE_21, LWJGL_3_3),
            Triple("1.21.8", JRE_21, LWJGL_3_3),
            Triple("26.1", JRE_25, LWJGL_3_4),
            Triple("26.2.8", JRE_25, LWJGL_3_4),
            Triple("26.3-pre1", JRE_25, LWJGL_3_4_3),
            Triple("26.10", JRE_25, LWJGL_3_4_3),
        ).forEach { (text, java, lwjgl) ->
            val release = MinecraftRelease.parse(text)
            assertEquals(text, listOf(java, lwjgl, OPENAL, JNA, LIBJSOUND), release.requiredPacks)
        }
    }

    @Test fun handlesMissingSegmentsAndMalformedInput() {
        assertEquals(MinecraftRelease.parse("26.1.0"), MinecraftRelease.parse("26.1"))
        assertTrue(MinecraftRelease.parse("1.20") < MinecraftRelease(1, 20, 1))
        assertTrue(MinecraftRelease.parse("unknown") < MinecraftRelease(1, 20, 1))
        assertTrue(MinecraftRelease.parse("1.20.5+local") >= MinecraftRelease(1, 20, 5))
        assertTrue(MinecraftRelease.parse("1.20.5-beta.7").requiredPacks.contains(JRE_21))
    }

    @Test fun stableRendererKeysDoNotDependOnObfuscatedClassNames() {
        val builtins = listOf(Renderer.Angle, Renderer.Gl4es, Renderer.Turnip, Renderer.MobileGlues, Renderer.Zink)
        for (item in builtins) assertSame(item, Renderer.fromKey(item.key.uppercase()))
        assertEquals(Renderer.Custom("Test.GL"), Renderer.fromKey("Test.GL"))
        assertEquals("NewGL", Renderer.Custom("NewGL").key)
    }
}
