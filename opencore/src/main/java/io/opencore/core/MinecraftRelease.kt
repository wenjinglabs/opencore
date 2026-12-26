package io.opencore.core

import io.opencore.core.RuntimePacks.PackId

/** Numeric release line used when selecting packs before the game metadata is available. */
data class MinecraftRelease(val major: Int, val minor: Int, val patch: Int = 0) : Comparable<MinecraftRelease> {
    override fun compareTo(other: MinecraftRelease) =
        compareValuesBy(this, other, MinecraftRelease::major, MinecraftRelease::minor, MinecraftRelease::patch)

    /** Renderer-independent packs for the built-in Android runtime. */
    val requiredPacks: List<PackId>
        get() {
            val (jdk, graphics) = when {
                this >= MinecraftRelease(26, 3) -> PackId.JRE_25 to PackId.LWJGL_3_4_3
                this >= MinecraftRelease(26, 1) -> PackId.JRE_25 to PackId.LWJGL_3_4
                this >= MinecraftRelease(1, 20, 5) -> PackId.JRE_21 to PackId.LWJGL_3_3
                else -> PackId.JRE_17 to PackId.LWJGL_3_3
            }
            return listOf(jdk, graphics, PackId.OPENAL, PackId.JNA, PackId.LIBJSOUND)
        }

    companion object {
        private val prefix = Regex("""^(\d+)(?:\.(\d+))?(?:\.(\d+))?""")
        /** Ignores release qualifiers. Missing or invalid numbers default to zero. */
        fun parse(text: String): MinecraftRelease {
            val groups = prefix.find(text)?.groupValues
            fun number(position: Int) = groups?.get(position)?.toIntOrNull() ?: 0
            return MinecraftRelease(number(1), number(2), number(3))
        }
    }
}
