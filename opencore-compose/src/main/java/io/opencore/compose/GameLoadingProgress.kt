package io.opencore.compose

import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.opencore.core.LaunchHandle
import io.opencore.core.StartupProgress
import io.opencore.core.StartupProgress.Phase

/** Overlay on the loading surface. The host decides when to reveal the game. */
@Composable
fun GameLoadingProgress(
    handle: LaunchHandle,
    modifier: Modifier = Modifier,
    contentColor: Color = Color.White,
    accent: Color = Color(0xFF63DFB8),
) {
    val progress by handle.startup.collectAsState()
    GameLoadingProgress(progress, modifier, contentColor, accent)
}

/** Also usable before a handle exists or with a state relayed across processes. */
@Composable
fun GameLoadingProgress(
    progress: StartupProgress,
    modifier: Modifier = Modifier,
    contentColor: Color = Color.White,
    accent: Color = Color(0xFF63DFB8),
) {
    val label = stringResource(when (progress.phase) {
        Phase.CHECKING -> R.string.oc_checking
        Phase.REMAPPING -> R.string.oc_remapping
        Phase.JVM -> R.string.oc_jvm
        Phase.DISCOVERY -> R.string.oc_discovery
        Phase.MIXINS -> R.string.oc_mixins
        Phase.COMMON_MODS -> R.string.oc_common
        Phase.CLIENT_MODS -> R.string.oc_client
        Phase.GRAPHICS -> R.string.oc_graphics
        Phase.RESOURCES -> R.string.oc_resources
        Phase.AUDIO -> R.string.oc_audio
        Phase.TEXTURES -> R.string.oc_textures
        Phase.ENTERING_WORLD -> R.string.oc_entering
        Phase.PLAYING -> R.string.oc_playing
        Phase.STOPPED -> R.string.oc_stopped
        Phase.FAILED -> R.string.oc_failed
    })
    val count = when {
        progress.total > 0 -> "  ${progress.completed} / ${progress.total}"
        progress.completed > 0 -> "  ${progress.completed}"
        else -> ""
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        BasicText(label + count, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = TextStyle(color = contentColor, fontSize = 15.sp))
        if (progress.phase !in listOf(Phase.STOPPED, Phase.FAILED, Phase.PLAYING)) {
            val fraction = if (progress.total > 0) progress.completed.toFloat() / progress.total else null
            val motion = if (fraction == null) rememberInfiniteTransition(label = "activity").animateFloat(
                0f, 1f, infiniteRepeatable(tween(950), RepeatMode.Reverse), label = "position"
            ) else null
            Canvas(Modifier.fillMaxWidth().height(5.dp).semantics {
                progressBarRangeInfo = fraction?.let { ProgressBarRangeInfo(it, 0f..1f) }
                    ?: ProgressBarRangeInfo.Indeterminate
            }) {
                val radius = CornerRadius(size.height / 2)
                drawRoundRect(contentColor.copy(alpha = 0.18f), cornerRadius = radius)
                val width = size.width * (fraction ?: 0.28f)
                val x = (size.width - width) * (motion?.value ?: 0f)
                drawRoundRect(accent, Offset(x, 0f), Size(width, size.height), radius)
            }
        }
    }
}
