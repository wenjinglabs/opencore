package io.opencore.compose

internal class SurfaceTouch(
    private val pointer: (Float, Float, Int) -> Unit,
    private val look: (Float, Float) -> Unit,
) {
    private enum class Mode { NONE, MENU, LOOK }
    private var mode = Mode.NONE
    private var lastX = 0f
    private var lastY = 0f

    fun down(x: Float, y: Float, grabbed: Boolean) {
        mode = if (grabbed) Mode.LOOK else Mode.MENU
        lastX = x
        lastY = y
        if (!grabbed) pointer(x, y, 0)
    }

    fun move(x: Float, y: Float, grabbed: Boolean) {
        when (mode) {
            Mode.MENU -> if (!grabbed) pointer(x, y, 2)
            Mode.LOOK -> {
                if (!grabbed) mode = Mode.NONE
                else if (x != lastX || y != lastY) look(x - lastX, y - lastY)
            }
            Mode.NONE -> return
        }
        lastX = x
        lastY = y
    }

    fun end(x: Float, y: Float, cancelled: Boolean, grabbed: Boolean) {
        if (mode == Mode.MENU) pointer(x, y, if (cancelled) 3 else 1)
        if (mode == Mode.LOOK && !cancelled) move(x, y, grabbed)
        mode = Mode.NONE
    }
}
