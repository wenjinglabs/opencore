package io.opencore.core

import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.util.UUID
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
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

    @Test fun localProfileUsesAndroidKeyStoreWithoutMaterializingTheCredential() = runBlocking {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val id = UUID.randomUUID().toString()
        val instance = File(context.filesDir, "instances/$id")
        val file = "demo.json"
        val policy = """
            {"version":1,"providers":[{
              "id":"chat","file":"demo.json","providerKey":"/service","modelKey":"/model",
              "endpointKey":"/url","credentialKey":"/apiKey","profiles":[
                {"id":"a","provider":"A","model":"small","endpoint":"https://one.example/v1"},
                {"id":"b","provider":"B","model":"large","endpoint":"https://two.example/v1"}
              ]
            }]}
        """.trimIndent()
        val defaults = mapOf(file to """{"service":"","model":"","url":"","apiKey":""}""")
        val secret = "instrumentation-test-only".toByteArray()
        fun editor() = ModConfigs(context, id, policyJson = policy, templates = defaults)
        check(instance.resolve(".minecraft").mkdirs())
        try {
            instance.resolve("instance.json").writeText("""{"id":"$id","mcVersion":"1.20.1","loader":"forge"}""")
            val config = editor()
            assertTrue(config.activeProvider("chat") == null)
            val options = config.providerProfiles("chat", "player1")
            assertEquals(listOf("a", "b"), options.map { it.id })
            val profile = options.first()
            try {
                profile.saveKey(secret)
                assertFalse(instance.resolve(".minecraft/config/$file").exists())
                val selected = config.selectProvider(config.read(file), "chat", "a")
                val reopened = checkNotNull(editor().activeProvider("chat", "player1"))
                assertTrue(reopened.hasKey())
                assertFalse(checkNotNull(config.activeProvider("chat", "player2")).hasKey())
                var borrowed: ByteArray? = null
                reopened.withKey { bytes -> assertArrayEquals(secret, bytes); borrowed = bytes }
                assertTrue(checkNotNull(borrowed).all { it == 0.toByte() })
                val other = config.selectProvider(selected, "chat", "b")
                assertFalse(checkNotNull(config.activeProvider("chat", "player1")).hasKey())
                config.selectProvider(other, "chat", "a")
                assertTrue(checkNotNull(config.activeProvider("chat", "player1")).hasKey())
                val current = instance.resolve(".minecraft/config/$file").readText()
                assertEquals("", org.json.JSONObject(current).getString("apiKey"))
                assertFalse(current.contains(secret.decodeToString()))
                config.selectProvider(config.read(file), "chat", "b")
                assertTrue(editor().providerProfiles("chat", "player1").first().deleteKey())
                assertFalse(reopened.hasKey())
            } finally {
                profile.deleteKey()
            }
        } finally {
            secret.fill(0)
            instance.deleteRecursively()
        }
    }
}
