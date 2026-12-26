package io.opencore.core

import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.util.UUID
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Exercise real Android JSON, JNI, file locks and per-field merge behavior. */
class ModConfigsTest {
    @Test fun publishEditAndMergeAcrossInstances() = runBlocking {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val instances = File(context.filesDir, "instances")
        val created = mutableListOf<File>()
        fun instance(): String {
            val id = UUID.randomUUID().toString()
            val dir = File(instances, id)
            check(instances.isDirectory || instances.mkdirs())
            check(dir.mkdir())
            created += dir
            check(dir.resolve(".minecraft").mkdir())
            dir.resolve("instance.json").writeText("""{"id":"$id","mcVersion":"1.21.8","loader":"fabric"}""")
            return id
        }

        val file = "demo/options.json5"
        val template = "{\n// min: 0, max: 10\n delay: 2, active: true, note: 'private',\n}"
        val defaults = mapOf(file to template)
        val allowed = mapOf(file to listOf("/delay", "/active"))
        try {
            val author = ModConfigs(context, instance(), templates = defaults)
            val id = instance()
            val player = ModConfigs(context, id, templates = defaults)
            assertEquals(listOf(file), author.listFiles())
            val original = author.read(file)
            assertTrue(original.fromTemplate)
            assertEquals(10.0, original.fields.single { it.key == "/delay" }.max)
            val saved = author.update(original, mapOf("/delay" to 4))
            val first = author.exportPreset("pack", 1L, allowed)
            assertFalse(first.contains("private"))
            assertTrue(player.previewPreset("pack", first, allowed).all { it.action == "SET" })
            assertTrue(player.read(file).fromTemplate)
            player.applyPreset("pack", first, allowed)
            player.update(player.read(file), mapOf("/delay" to 5))
            author.update(saved, mapOf("/delay" to 3, "/active" to false))
            val second = author.exportPreset("pack", 2L, allowed)
            val changes = player.applyPreset("pack", second, allowed)
            assertEquals("KEEP_LOCAL", changes.single { it.key == "/delay" }.action)
            assertEquals("SET", changes.single { it.key == "/active" }.action)
            val actual = File(instances, "$id/.minecraft/config/$file").readText()
            assertEquals(template.replace("delay: 2", "delay: 5").replace("true", "false"), actual)
            val error = runCatching { player.applyPreset("pack", first, allowed) }.exceptionOrNull()
            assertTrue(error?.message?.contains("PRESET_REVISION") == true)
        } finally {
            created.forEach { it.deleteRecursively() }
        }
    }
}
