package io.opencore.core

import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class LifecycleTest {
    @get:Rule val temp = TemporaryFolder()

    @Test fun removingInvalidIdPreservesAllInstances() {
        val save = temp.newFolder("instances", "one", ".minecraft", "saves")
        val other = temp.newFolder("instances", "two")
        for (id in listOf("", "..", "one/..", "one\\..", ".")) {
            removeInstance(temp.root, id)
            assertTrue(save.isDirectory && other.isDirectory)
        }
        removeInstance(temp.root, "two")
        assertFalse(other.exists())
        assertTrue(save.isDirectory)
    }

    @Test fun gracefulExitCanEscalateExactlyOnce() {
        val exit = ExitRequests()
        assertTrue(exit.request())
        assertFalse(exit.request())
        assertTrue(exit.kill())
        assertFalse(exit.kill())
        assertFalse(exit.request())
        assertTrue(exit.get())
    }
}
