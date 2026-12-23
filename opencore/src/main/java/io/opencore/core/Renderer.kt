package io.opencore.core

/**
 * Graphics backend used to translate desktop OpenGL into Android GPU work.
 *
 * Each renderer ships as a runtime pack (downloaded on demand, see
 * [RuntimePacks]); the AAR itself bundles none of them.
 */
@UnstableApi
sealed interface Renderer {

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

    /** A renderer plugin distributed outside the built-in packs. */
    data class Custom(val id: String) : Renderer
}
