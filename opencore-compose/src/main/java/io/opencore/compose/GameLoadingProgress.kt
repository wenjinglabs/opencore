package io.opencore.compose

import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.text.style.TextOverflow
import io.opencore.core.StartupTask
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
    var expanded by remember { mutableStateOf(false) }
    StartupPanel(progress, expanded, { expanded = it }, modifier, contentColor, accent)
}

@Composable
private fun phaseLabel(phase: Phase) = stringResource(when (phase) {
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
        Phase.READY -> R.string.oc_ready
        Phase.ENTERING_WORLD -> R.string.oc_entering
        Phase.PLAYING -> R.string.oc_playing
        Phase.STOPPED -> R.string.oc_stopped
        Phase.FAILED -> R.string.oc_failed
    })


@Composable
private fun taskLabel(task: StartupTask) = stringResource(when (task.kind) {
    StartupTask.Kind.CLASS -> R.string.oc_class
    StartupTask.Kind.MOD -> when {
        task.errorClass != null -> R.string.oc_mod_failed
        task.isActive -> R.string.oc_active
        else -> R.string.oc_done
    }
    StartupTask.Kind.IMAGE -> R.string.oc_image
    StartupTask.Kind.MODEL -> R.string.oc_model
    StartupTask.Kind.RESOURCE -> R.string.oc_resource
    StartupTask.Kind.PACK -> R.string.oc_pack
    StartupTask.Kind.SOUND_EVENT -> R.string.oc_sound_event
    StartupTask.Kind.SOUND -> R.string.oc_sound
    StartupTask.Kind.TEXTURE -> R.string.oc_texture
})

/** Controlled layout. Null callbacks hide the corresponding controls. */
@Composable
fun StartupPanel(
    progress: StartupProgress,
    expanded: Boolean,
    onExpandedChange: ((Boolean) -> Unit)?,
    modifier: Modifier = Modifier,
    contentColor: Color = Color.White,
    accent: Color = Color(0xFF63DFB8),
    showTime: Boolean = true,
    showEstimate: Boolean = true,
    showStalls: Boolean = true,
    showNames: Boolean = true,
    onTaskClick: ((StartupTask) -> Unit)? = null,
    name: (StartupTask) -> String = { it.displayName },
    title: @Composable (Phase) -> String = { phaseLabel(it) },
    actions: @Composable (StartupProgress) -> Unit = {},
) {
    val label = title(progress.phase)
    val small = TextStyle(color = contentColor.copy(alpha = 0.8f), fontSize = 13.sp)
    val count = when {
        progress.total > 0 -> "  ${progress.completed} / ${progress.total}"
        progress.completed > 0 -> "  ${progress.completed}"
        else -> ""
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        BasicText(label + count, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = TextStyle(color = contentColor, fontSize = 15.sp))
        if (showNames) progress.task?.let { item ->
            val clickable = if (onTaskClick == null) Modifier else Modifier.clickable { onTaskClick(item) }
            BasicText(taskLabel(item) + "  " + name(item), clickable, style = small,
                maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        if (progress.phase !in listOf(Phase.STOPPED, Phase.FAILED, Phase.PLAYING, Phase.READY)) {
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
        val elapsed = if (showTime) stringResource(R.string.oc_elapsed, progress.elapsedMs / 1000f) else null
        val eta = if (showEstimate && progress.remainingMs > 0)
            stringResource(R.string.oc_eta, (progress.remainingMs + 999) / 1000) else null
        if (elapsed != null || eta != null)
            BasicText(listOfNotNull(elapsed, eta).joinToString("   ·   "), style = small)
        if (showStalls && progress.stalled) {
            val active = progress.task?.takeIf { it.isActive && showNames }
            val message = if (active == null) stringResource(R.string.oc_quiet, progress.idleMs / 1000f)
                else stringResource(R.string.oc_waiting, name(active), (progress.elapsedMs - active.startedMs) / 1000f)
            BasicText(message, style = small.copy(color = Color(0xFFFFC778)))
        }
        if (onExpandedChange != null) {
            BasicText(stringResource(if (expanded) R.string.oc_collapse else R.string.oc_expand),
                Modifier.clickable(role = Role.Button) { onExpandedChange(!expanded) }.padding(vertical = 10.dp),
                style = small.copy(color = accent))
        }
        if (expanded) {
            Column(Modifier.heightIn(max = 210.dp).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (showNames) for (item in progress.recent.asReversed()) {
                    val clickable = if (onTaskClick == null) Modifier else Modifier.clickable { onTaskClick(item) }
                    val duration = if (item.durationUs < 0) "" else "  ·  " +
                        stringResource(R.string.oc_ms, item.durationUs / 1000f)
                    val detail = item.mappedClassName?.takeIf { it != item.id }
                        ?.let { "$it  ·  ${item.id}" } ?: item.id
                    val version = item.modVersion?.let { "  ·  $it" }.orEmpty()
                    val error = item.errorClass?.let { "  ·  $it" }.orEmpty()
                    BasicText(taskLabel(item) + "  " + detail + version + duration + error, clickable, style = small)
                }
                if (showTime) for ((phase, ms) in progress.phaseTimesMs) {
                    BasicText(title(phase) + "  ·  " + stringResource(R.string.oc_ms, ms.toFloat()), style = small)
                }
            }
        }
        actions(progress)
    }
}
