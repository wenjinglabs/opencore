package io.opencore.compose

import android.app.Activity
import android.content.Context
import android.os.Build
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import io.opencore.core.LaunchHandle
import io.opencore.core.Native

/**
 * Enables edge-to-edge cutout fullscreen on Android 11+ using
 * `LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS`; Android 10 falls back to layout flags.
 */
@Suppress("DEPRECATION")
fun enableCutoutFullscreen(activity: Activity) {
    val window = activity.window
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        window.setDecorFitsSystemWindows(false)
        window.attributes = window.attributes.apply {
            layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        }
    } else {
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
            View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE
    }
}

/**
 * Surface + input pipeline for a running game session. Touch, keyboard and
 * gamepad events are forwarded to the native input bridge; by default the
 * bottom gesture bar safe area is avoided.
 */
@Composable
fun MinecraftSurface(
    handle: LaunchHandle,
    modifier: Modifier = Modifier,
    avoidBottomGestureBar: Boolean = true,
) = MinecraftSurface(handle, modifier, avoidBottomGestureBar, preferHighRefreshRate = false)

/**
 * Opt into the fastest advertised refresh rate at the current resolution.
 * The OS retains control over the actual mode. Does not change game settings.
 */
@Composable
fun MinecraftSurface(
    handle: LaunchHandle,
    modifier: Modifier = Modifier,
    avoidBottomGestureBar: Boolean = true,
    preferHighRefreshRate: Boolean,
) {
    val bottomSafe = if (avoidBottomGestureBar) {
        Modifier.windowInsetsPadding(WindowInsets.navigationBars.only(WindowInsetsSides.Bottom))
    } else {
        Modifier
    }
    AndroidView(
        factory = { context -> MinecraftSurfaceView(context, handle) },
        update = { it.gameDisplay.preferHighRefreshRate = preferHighRefreshRate },
        modifier = modifier.fillMaxSize().then(bottomSafe),
    )
}

private class MinecraftSurfaceView(
    context: Context,
    private val handle: LaunchHandle,
) : SurfaceView(context), SurfaceHolder.Callback {
    val gameDisplay = GameDisplay(this)
    private val touch = SurfaceTouch(
        pointer = { x, y, action -> Native.nativeInputPointer(x, y, action) },
        look = { dx, dy -> Native.nativeInputLook(dx, dy) },
    )
    private var primaryPointerId = MotionEvent.INVALID_POINTER_ID

    init {
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
        keepScreenOn = true
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        gameDisplay.attach(holder.surface)
        handle.attachSurface(holder.surface)
        requestFocus()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        if (width > 0 && height > 0) {
            handle.attachSurface(holder.surface)
        }
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        gameDisplay.detach()
        handle.attachSurface(null)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val action = event.actionMasked
        if (action == MotionEvent.ACTION_DOWN) {
            primaryPointerId = event.getPointerId(0)
            val finger = event.getToolType(0) == MotionEvent.TOOL_TYPE_FINGER
            touch.down(event.x, event.y, finger && Native.nativeIsPointerGrabbed())
        } else if (primaryPointerId != MotionEvent.INVALID_POINTER_ID) {
            val index = event.findPointerIndex(primaryPointerId)
            val grabbed = Native.nativeIsPointerGrabbed()
            if (action == MotionEvent.ACTION_CANCEL || index < 0) {
                touch.end(event.x, event.y, true, grabbed)
                primaryPointerId = MotionEvent.INVALID_POINTER_ID
            } else if (action == MotionEvent.ACTION_MOVE) {
                touch.move(event.getX(index), event.getY(index), grabbed)
            } else if (action == MotionEvent.ACTION_UP ||
                (action == MotionEvent.ACTION_POINTER_UP && index == event.actionIndex)
            ) {
                touch.end(event.getX(index), event.getY(index), false, grabbed)
                primaryPointerId = MotionEvent.INVALID_POINTER_ID
            }
        }
        return true
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_VOLUME_UP || event.keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) {
            return super.dispatchKeyEvent(event)
        }
        val action = if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount > 0) {
            2
        } else {
            event.action
        }
        Native.nativeInputKey(event.keyCode, action)
        if (event.action == KeyEvent.ACTION_DOWN && event.unicodeChar >= 32) {
            Native.nativeInputChar(event.unicodeChar)
        }
        return true
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.isFromSource(android.view.InputDevice.SOURCE_CLASS_POINTER)) {
            Native.nativeInputPointer(event.getX(0), event.getY(0), event.actionMasked)
            return true
        }
        return super.onGenericMotionEvent(event)
    }
}
