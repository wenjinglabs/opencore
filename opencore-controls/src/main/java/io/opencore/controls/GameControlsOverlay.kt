package io.opencore.controls

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.platform.LocalConfiguration
import io.opencore.core.Native
import kotlinx.coroutines.delay

private object AndroidKeys {
    const val A = 29
    const val D = 32
    const val E = 33
    const val S = 47
    const val T = 48
    const val W = 51
    const val SHIFT_LEFT = 59
    const val SPACE = 62
    const val ENTER = 66
    const val DEL = 67
    const val ESCAPE = 111
    const val CTRL_LEFT = 113
}

/**
 * On-screen touch controls for the game surface (MinecraftSurface): WASD + jump/sneak/sprint,
 * mouse mine/use buttons, inventory, Escape, chat, and an IME text bar that
 * forwards committed text to the game via Unicode char callbacks.
 *
 * Place it in the same Box after MinecraftSurface so buttons receive touches
 * while the rest of the screen still reaches the game surface.
 */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun GameControlsOverlay(
    modifier: Modifier = Modifier,
    initiallyVisible: Boolean = true,
) {
    Controls(modifier, initiallyVisible, null)
}

/** Show the full layout during play and a compact toolbar in menus. */
@Composable
fun AdaptiveGameControlsOverlay(modifier: Modifier = Modifier) {
    var grabbed by remember { mutableStateOf(Native.nativeIsPointerGrabbed()) }
    LaunchedEffect(Unit) {
        while (true) {
            withFrameNanos { grabbed = Native.nativeIsPointerGrabbed() }
            delay(100)
        }
    }
    Controls(modifier, true, grabbed)
}

/**
 * Host-driven variant for a custom layout. A change to true opens the IME
 * once, false closes it. Null leaves manual input in control.
 */
@Composable
fun AdaptiveGameControlsOverlay(
    modifier: Modifier,
    grabbed: Boolean,
    editing: Boolean?,
    customLayout: Boolean,
) {
    Controls(modifier, true, grabbed, editing, customLayout)
}

@OptIn(ExperimentalComposeUiApi::class)
@Composable
private fun Controls(
    modifier: Modifier,
    initiallyVisible: Boolean,
    grabbed: Boolean?,
    editing: Boolean? = null,
    customLayout: Boolean = false,
) {
    val chinese = LocalConfiguration.current.locales[0].language == "zh"
    fun label(zh: String, en: String) = if (chinese) zh else en
    var full by remember { mutableStateOf(initiallyVisible) }
    var menuExpanded by remember(grabbed) { mutableStateOf(false) }
    val inMenu = grabbed == false
    val visible = !customLayout && if (inMenu) menuExpanded else full
    var imeOpen by remember { mutableStateOf(false) }
    var field by remember { mutableStateOf(TextFieldValue("")) }
    var committed by remember { mutableStateOf("") }
    val focusRequester = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current

    fun openIme() {
        if (imeOpen) return
        field = TextFieldValue("")
        committed = ""
        imeOpen = true
    }

    fun closeIme() {
        if (imeOpen) {
            field = TextFieldValue("")
            committed = ""
            imeOpen = false
            keyboard?.hide()
        }
    }

    fun submitIme() {
        // Tapping our send button can precede finishComposingText on Android.
        sendTextDiff(committed, field.text)
        tapKey(AndroidKeys.ENTER)
        closeIme()
    }

    LaunchedEffect(editing) {
        when (editing) {
            true -> openIme()
            false -> closeIme()
            null -> Unit
        }
    }

    LaunchedEffect(imeOpen) {
        if (imeOpen) {
            focusRequester.requestFocus()
            keyboard?.show()
        } else {
            keyboard?.hide()
        }
    }

    Box(modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
        Row(
            Modifier.align(Alignment.TopEnd).padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (!imeOpen) {
                if (inMenu && !visible) {
                    TapControl(label("返回", "Esc"), size = 42.dp) { tapKey(AndroidKeys.ESCAPE) }
                }
                if (visible || inMenu || customLayout) {
                    TapControl(label("键盘", "Key"), size = 42.dp) { openIme() }
                }
                if (!customLayout) {
                    val toggle = if (visible) label("收起", "Hide") else label("展开", "Show")
                    TapControl(toggle, size = 42.dp) {
                        if (inMenu) menuExpanded = !menuExpanded else full = !full
                    }
                }
            }
        }

        if (imeOpen) {
            Row(
                Modifier.align(Alignment.TopCenter).padding(top = 8.dp)
                    .widthIn(max = 400.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(Color(0xDD101820))
                    .border(1.dp, Color(0x88FFFFFF), RoundedCornerShape(18.dp))
                    .padding(horizontal = 8.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                BasicTextField(
                    value = field,
                    onValueChange = change@{ next ->
                        // Some IMEs deliver finishComposingText after a field has lost focus.
                        if (!imeOpen) return@change
                        if (next.composition == null && next.text != committed) {
                            sendTextDiff(committed, next.text)
                            committed = next.text
                        }
                        field = next
                    },
                    singleLine = true,
                    textStyle = TextStyle(color = Color.White, fontSize = 14.sp),
                    cursorBrush = SolidColor(Color.White),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = {
                        submitIme()
                    }),
                    modifier = Modifier.weight(1f).focusRequester(focusRequester),
                    decorationBox = { inner ->
                        Box(contentAlignment = Alignment.CenterStart) {
                            if (field.text.isEmpty()) {
                                BasicText(
                                    label("输入游戏文字…", "Type into game…"),
                                    style = TextStyle(
                                        color = Color.White.copy(alpha = .5f),
                                        fontSize = 14.sp,
                                    ),
                                )
                            }
                            inner()
                        }
                    },
                )
                TapControl(label("发送", "Send"), size = 40.dp) {
                    submitIme()
                }
                TapControl("X", size = 36.dp) { closeIme() }
            }
        }

        if (visible) {
            Column(
                Modifier.align(Alignment.BottomStart).padding(12.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    HoldKeyControl(label("疾跑", "Run"), AndroidKeys.CTRL_LEFT, size = 48.dp)
                    HoldKeyControl("W", AndroidKeys.W, size = 54.dp)
                    HoldKeyControl(label("潜行", "Sneak"), AndroidKeys.SHIFT_LEFT, size = 48.dp)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    HoldKeyControl("A", AndroidKeys.A, size = 54.dp)
                    HoldKeyControl("S", AndroidKeys.S, size = 54.dp)
                    HoldKeyControl("D", AndroidKeys.D, size = 54.dp)
                }
            }

            Column(
                Modifier.align(Alignment.BottomEnd).padding(12.dp),
                horizontalAlignment = Alignment.End,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TapControl(label("菜单", "Esc"), size = 42.dp) { tapKey(AndroidKeys.ESCAPE) }
                    TapControl(label("背包", "Inv"), size = 42.dp) { tapKey(AndroidKeys.E) }
                    TapControl(label("聊天", "Chat"), size = 42.dp) {
                        tapKey(AndroidKeys.T)
                        openIme()
                    }
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    HoldKeyControl(label("跳跃", "Jump"), AndroidKeys.SPACE, size = 58.dp)
                    HoldMouseControl(label("破坏", "Mine"), 0, size = 58.dp)
                    HoldMouseControl(label("使用", "Use"), 1, size = 58.dp)
                }
            }
        }
    }
}

private fun Modifier.controlStyle(size: Dp, label: String): Modifier = this
    .size(size)
    .clip(CircleShape)
    .background(Color(0x66000000))
    .border(1.dp, Color(0x88FFFFFF), CircleShape)
    .semantics { contentDescription = label }

@Composable
private fun ControlLabel(label: String) {
    BasicText(
        label,
        style = TextStyle(
            color = Color.White,
            fontWeight = FontWeight.Bold,
            fontSize = if (label.length <= 2) 14.sp else 11.sp,
        ),
    )
}

@Composable
private fun HoldKeyControl(
    label: String,
    keyCode: Int,
    modifier: Modifier = Modifier,
    size: Dp,
) {
    Box(
        modifier.controlStyle(size, label).pointerInput(keyCode) {
            detectTapGestures(onPress = {
                Native.nativeInputKey(keyCode, 0)
                try {
                    tryAwaitRelease()
                } finally {
                    Native.nativeInputKey(keyCode, 1)
                }
            })
        },
        contentAlignment = Alignment.Center,
    ) {
        ControlLabel(label)
    }
}

@Composable
private fun HoldMouseControl(
    label: String,
    button: Int,
    modifier: Modifier = Modifier,
    size: Dp,
) {
    Box(
        modifier.controlStyle(size, label).pointerInput(button) {
            detectTapGestures(onPress = {
                Native.nativeInputMouseButton(button, 0)
                try {
                    tryAwaitRelease()
                } finally {
                    Native.nativeInputMouseButton(button, 1)
                }
            })
        },
        contentAlignment = Alignment.Center,
    ) {
        ControlLabel(label)
    }
}

@Composable
private fun TapControl(
    label: String,
    modifier: Modifier = Modifier,
    size: Dp,
    onClick: () -> Unit,
) {
    val currentOnClick by rememberUpdatedState(onClick)
    Box(
        modifier.controlStyle(size, label).pointerInput(Unit) {
            detectTapGestures { currentOnClick() }
        },
        contentAlignment = Alignment.Center,
    ) {
        ControlLabel(label)
    }
}

private fun tapKey(keyCode: Int) {
    Native.nativeInputKey(keyCode, 0)
    Native.nativeInputKey(keyCode, 1)
}

private fun sendTextDiff(old: String, new: String) {
    emitTextChange(old, new, { tapKey(AndroidKeys.DEL) }, { Native.nativeInputChar(it) })
}

// The game cursor stays at the end even if the Android user edits in the middle.
// Compare whole code points and replace only the changed tail.
internal inline fun emitTextChange(old: String, new: String, backspace: () -> Unit, type: (Int) -> Unit) {
    var index = 0
    while (index < old.length && index < new.length) {
        val code = old.codePointAt(index)
        if (code != new.codePointAt(index)) break
        index += Character.charCount(code)
    }
    repeat(old.codePointCount(index, old.length)) { backspace() }
    while (index < new.length) {
        val code = new.codePointAt(index)
        if (code in 32..0x10ffff && code !in 0xd800..0xdfff && code != 127) type(code)
        index += Character.charCount(code)
    }
}
