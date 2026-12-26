package io.opencore.compose

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.hardware.display.DisplayManager
import android.os.Build
import android.util.Log
import android.view.Surface
import android.view.SurfaceView
import io.opencore.core.Native

internal data class Mode(val width: Int, val height: Int, val hz: Float)

internal fun preferredRate(width: Int, height: Int, current: Float, modes: List<Mode>): Float =
    modes.fold(current.takeIf { it in 1f..1000f } ?: 0f) { best, mode ->
        if (mode.width == width && mode.height == height && mode.hz in 1f..1000f) maxOf(best, mode.hz)
        else best
    }

/** Ask only for a rate. Android may stay on the current mode, e.g. in battery saver. */
internal class GameDisplay(private val view: SurfaceView) : DisplayManager.DisplayListener {
    private val manager = view.context.getSystemService(DisplayManager::class.java)
    private var surface: Surface? = null
    private var requested = 0f
    private var observed = 0f
    private var previousWindowRate: Float? = null
    var preferHighRefreshRate = false
        set(value) {
            if (field == value) return
            field = value
            update()
        }

    fun attach(target: Surface) {
        if (surface == null) manager?.registerDisplayListener(this, null)
        surface = target
        requested = 0f
        update()
    }

    fun detach() {
        manager?.unregisterDisplayListener(this)
        if (previousWindowRate != null) setWindowRate(0f)
        surface = null
        observed = 0f
        requested = 0f
    }

    override fun onDisplayAdded(displayId: Int) = Unit
    override fun onDisplayRemoved(displayId: Int) = Unit
    override fun onDisplayChanged(displayId: Int) {
        if (displayId == view.display?.displayId) update()
    }

    private fun update() {
        val target = surface?.takeIf { it.isValid } ?: return
        val display = view.display ?: return
        val actual = display.refreshRate
        if (actual != observed && actual in 1f..1000f) {
            observed = actual
            Native.nativeDisplayRefreshRate(actual)
            Log.d("OpenCoreDisplay", "display refreshRate=$actual")
        }
        val rate = if (preferHighRefreshRate) {
            val active = display.mode
            preferredRate(active.physicalWidth, active.physicalHeight, actual, display.supportedModes.map {
                Mode(it.physicalWidth, it.physicalHeight, it.refreshRate)
            })
        } else 0f
        if (rate == requested) return
        try {
            if (Build.VERSION.SDK_INT >= 30) {
                target.setFrameRate(rate, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT)
            } else {
                setWindowRate(rate)
            }
            requested = rate
            Log.d("OpenCoreDisplay", "surface requestedRate=$rate")
        } catch (e: RuntimeException) {
            // Some vendor surfaces reject rate hints. Keep rendering at the observed rate.
            Log.w("OpenCoreDisplay", "Refresh rate request failed", e)
        }
    }

    private fun setWindowRate(rate: Float) {
        val window = generateSequence<Context>(view.context) { (it as? ContextWrapper)?.baseContext }
            .filterIsInstance<Activity>().firstOrNull()?.window ?: return
        val params = window.attributes
        if (rate > 0f) {
            if (previousWindowRate == null) previousWindowRate = params.preferredRefreshRate
            params.preferredRefreshRate = rate
        } else {
            val previous = previousWindowRate ?: return
            previousWindowRate = null
            if (params.preferredRefreshRate != requested) return
            params.preferredRefreshRate = previous
        }
        window.attributes = params
    }
}
