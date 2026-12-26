package io.opencore.multiplayer

import io.opencore.core.OpenCore
import kotlinx.coroutines.flow.StateFlow

/** Host preference only. P2P explicitly permits direct inbound access and relay fallback. */
enum class RoomMode { LAN, P2P, RELAY }

enum class RouteStage { IDLE, CONNECTING, ONLINE, RECONNECTING, FAILED, CLOSED }

enum class RouteIssue { AUTH, QUOTA, DUPLICATE, CAPACITY, ENTRY, PROTOCOL, NETWORK }

/**
 * Report observed connections separately from the requested mode.
 * A verified listener does not imply a guest has connected directly.
 * Relay RTT measures the host's control link. It is not game latency.
 */
data class RoomRoute(
    val mode: RoomMode,
    val stage: RouteStage,
    val directPeers: Int = 0,
    val relayPeers: Int = 0,
    val directListening: Boolean = false,
    val directVerified: Boolean = false,
    val relayRttMs: Long? = null,
    val remainingBytes: Long? = null,
    val issue: RouteIssue? = null,
)

/** Optional extension for providers supporting explicit host routing. */
interface RoutedMultiplayerProvider : MultiplayerProvider {
    /** Return a launch-scoped configuration. This must not open sockets or change other sessions. */
    fun forHosting(mode: RoomMode): MultiplayerProvider
}

interface RoutedMultiplayerRoom : MultiplayerRoom {
    val route: StateFlow<RoomRoute>
}

/** Use the regular joinRoom entry point for guests. Routing comes from a checked invitation. */
fun OpenCore.multiplayer(provider: RoutedMultiplayerProvider, hostingMode: RoomMode): Multiplayer =
    multiplayer(provider.forHosting(hostingMode))
