package io.opencore.compose

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/**
 * Backward-compatible forwarding alias for the 1.x API. New code should
 * depend on `:opencore-controls` and use `io.opencore.controls.GameControlsOverlay`.
 */
@Deprecated(
    message = "Moved to io.opencore.controls.GameControlsOverlay in the :opencore-controls artifact",
    replaceWith = ReplaceWith(
        expression = "GameControlsOverlay(modifier = modifier, initiallyVisible = initiallyVisible)",
        imports = ["io.opencore.controls.GameControlsOverlay"],
    ),
)
@Composable
fun GameControlsOverlay(
    modifier: Modifier = Modifier,
    initiallyVisible: Boolean = true,
) {
    io.opencore.controls.GameControlsOverlay(
        modifier = modifier,
        initiallyVisible = initiallyVisible,
    )
}
