package io.opencore.core

/**
 * Declarative metadata for a renderer runtime pack (library name, extra
 * environment variables and ABI / Android API / LWJGL version requirements).
 *
 * Third-party renderer packs can declare this in the runtime manifest
 * (`packs.json` / flat `renderer/<id>/...` entries) or hosts can pass it
 * explicitly via [Renderer.Custom]; host fields override manifest fields.
 */
data class RendererMetadata(
    /** OpenGL library filename loaded by LWJGL (e.g. `libmygles.so`). */
    val library: String? = null,
    /** Extra environment variables injected when this renderer is selected. */
    val env: Map<String, String> = emptyMap(),
    /** Supported Android ABIs (e.g. `listOf("arm64-v8a")`). Empty means any. */
    val abis: List<String> = emptyList(),
    /** Minimum Android API level. */
    val minApi: Int? = null,
    /** Maximum Android API level. */
    val maxApi: Int? = null,
    /** Minimum LWJGL version (numeric dotted, e.g. `"3.3"`). */
    val minLwjgl: String? = null,
    /** Maximum LWJGL version (numeric dotted, e.g. `"3.4"`). */
    val maxLwjgl: String? = null,
) {
    /** Custom renderer metadata may carry arbitrary host-provided environment values. */
    override fun toString(): String =
        "RendererMetadata(librarySet=${library != null}, envCount=${env.size}, abiCount=${abis.size}, " +
            "minApi=$minApi, maxApi=$maxApi, minLwjglSet=${minLwjgl != null}, maxLwjglSet=${maxLwjgl != null})"
}

/**
 * Graphics backend used to translate desktop OpenGL into Android GPU work.
 *
 * Each renderer ships as a runtime pack (downloaded on demand, see
 * [RuntimePacks]); the AAR itself bundles none of them.
 */
sealed interface Renderer {
    /** Stable key for a host preference or game process handoff. */
    val key: String
        get() = if (this is Custom) id else builtIns.entries.first { it.value == this }.key

    companion object {
        private val builtIns by lazy {
            mapOf(
                "mobileglues" to MobileGlues, "gl4es" to Gl4es, "angle" to Angle,
                "zink" to Zink, "turnip" to Turnip,
            )
        }

        /** Custom ids retain their case. Supply custom metadata separately. */
        fun fromKey(key: String): Renderer = builtIns[key.lowercase()] ?: Custom(key)
    }

    /** MobileGlues (GLES/Vulkan translation). */
    data object MobileGlues : Renderer

    /** OSMesa + Zink (Vulkan). */
    data object Zink : Renderer

    /** ANGLE (Vulkan backend). */
    data object Angle : Renderer

    /** Turnip (Vulkan driver). */
    data object Turnip : Renderer

    /** GL4ES (GLES wrapper). */
    data object Gl4es : Renderer

    /**
     * A renderer plugin distributed outside the built-in packs. Its pack id is
     * `renderer-<id>` (or extracted under `<runtime>/extracted/<id>` /
     * `renderer-<id>`); [metadata] optionally overrides manifest metadata.
     */
    data class Custom(
        val id: String,
        val metadata: RendererMetadata? = null,
    ) : Renderer {
        override fun toString(): String = "Custom(id=<redacted>, metadataSet=${metadata != null})"
    }
}
