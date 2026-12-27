package io.opencore.agent

import java.nio.file.Files
import org.junit.Assert.*
import org.junit.Test

class ModDirectoryTest {
    @Test fun listsOnlyJarFilesInsideManagedDirectory() {
        val root = Files.createTempDirectory("agent").toFile()
        try {
            val mods = root.resolve("instances/demo/.minecraft/mods")
            assertEquals(emptyList<String>(), listModJars(root, "demo"))
            mods.mkdirs()
            mods.resolve("b.jar").createNewFile()
            mods.resolve("a.JAR").createNewFile()
            mods.resolve("x.jar").mkdir()
            mods.resolve("off.jar.disabled").createNewFile()
            assertEquals(listOf("a.JAR", "b.jar"), listModJars(root.resolve("."), "demo"))
        } finally {
            root.deleteRecursively()
        }
    }
}
