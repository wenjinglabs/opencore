package io.opencore.compose

import org.junit.Assert.assertEquals
import org.junit.Test

class SurfaceTouchTest {
    private val pointer = mutableListOf<Triple<Float, Float, Int>>()
    private val motion = mutableListOf<Pair<Float, Float>>()
    private val touch = SurfaceTouch(
        { x, y, action -> pointer.add(Triple(x, y, action)) },
        { x, y -> motion.add(x to y) },
    )

    @Test fun liftingAndRetouchingNeverMovesTheCameraOrAttacks() {
        touch.down(1181f, 547f, true)
        touch.move(1240f, 543f, true)
        touch.end(1240f, 543f, false, true)
        touch.down(704f, 333f, true)
        touch.move(764f, 334f, true)
        touch.end(764f, 334f, false, true)
        assertEquals(listOf(59f to -4f, 60f to 1f), motion)
        assertEquals(0, pointer.size)
    }

    @Test fun menuGetsAbsoluteCoordinatesAndReleaseEvenIfGrabChanges() {
        touch.down(960f, 441f, false)
        touch.move(966f, 440f, false)
        touch.end(966f, 440f, false, true)
        assertEquals(listOf(Triple(960f,441f,0), Triple(966f,440f,2), Triple(966f,440f,1)), pointer)
        assertEquals(0, motion.size)
    }

    @Test fun openingMenuWhileDraggingDoesNotClickOrRotate() {
        touch.down(240f, 390f, true)
        touch.move(420f, 500f, false)
        touch.move(421f, 502f, true)
        touch.end(460f, 500f, false, false)
        assertEquals(0, pointer.size)
        assertEquals(0, motion.size)
    }

    @Test fun cancellationReleasesMenuClickOnce() {
        touch.down(24f, 32f, false)
        touch.end(32f, 43f, true, false)
        touch.end(32f, 43f, false, false)
        assertEquals(listOf(Triple(24f,32f,0), Triple(32f,43f,3)), pointer)
    }
}
