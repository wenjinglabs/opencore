package io.opencore.openbridge

/** Optional client observation for input overlays. Never includes text or world identifiers. */
enum class GameInputScene(val editing: Boolean = false) {
    UNKNOWN, TITLE, WALK, MOUNT, INVENTORY, COMBAT, PAUSED, MENU, INVENTORY_TEXT(true), TEXT(true),
    DISCONNECTED, INVALID_SESSION, AUTH_UNAVAILABLE, MULTIPLAYER_RESTRICTED;

    companion object {
        internal fun decode(value: Int): GameInputScene = when (value) {
            1 -> TITLE
            2 -> WALK
            3 -> MOUNT
            4 -> INVENTORY
            5 -> COMBAT
            6 -> PAUSED
            7 -> MENU
            8 -> DISCONNECTED
            9 -> INVALID_SESSION
            10 -> AUTH_UNAVAILABLE
            11 -> MULTIPLAYER_RESTRICTED
            20 -> INVENTORY_TEXT
            23 -> TEXT
            else -> UNKNOWN
        }
    }
}
