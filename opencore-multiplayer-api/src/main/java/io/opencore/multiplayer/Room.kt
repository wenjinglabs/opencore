package io.opencore.multiplayer

import kotlinx.coroutines.flow.StateFlow
import java.io.Closeable

/** Opaque, transferable room credential. Never log or persist it as a preference. */
class RoomInvitation(data: ByteArray) {
    init {
        require(data.size in 1..MAX_BYTES) { "Invalid invitation size" }
    }

    private val bytes = data.copyOf()
    fun export(): ByteArray = bytes.copyOf()
    override fun toString(): String = "RoomInvitation([redacted])"

    companion object {
        const val MAX_BYTES = 8192
    }
}

/** A room lasts for one game launch. A zero uplink delegates rate control to the transport. */
sealed interface RoomRequest {
    val optimize: Boolean

    data class Host(
        val bindAddress: String,
        val uplinkMbps: Int = 0,
        override val optimize: Boolean = true,
    ) : RoomRequest {
        init {
            require(bindAddress.isNotBlank() && uplinkMbps in 0..1000)
        }
    }

    data class Join(
        val invitation: RoomInvitation,
        override val optimize: Boolean = true,
    ) : RoomRequest
}

/** Only metadata needed to choose a provider adapter. No account, token, JVM args or save paths. */
data class GameTarget(val minecraft: String, val loader: String?)

/** Local capability after optional invitation checks. No connection has been opened. */
data class RoomCapabilities(val canOptimize: Boolean, val canSuggestLanPort: Boolean)

enum class RoomPhase {
    WAITING_FOR_LAN, READY, CONNECTED, RETRY_COMPATIBLE, FAILED, CLOSED,
}

enum class RoomProblem {
    INVALID_INVITATION, EXPIRED, INCOMPATIBLE, ADDRESS_UNAVAILABLE, GAME_UNAVAILABLE,
    UNREACHABLE, AUTHENTICATION, AGENT_UNAVAILABLE, TRANSPORT,
}

/** Safe for UI display. Bytes are cumulative transport counters, never inferred bandwidth savings. */
data class RoomStatus(
    val phase: RoomPhase,
    val localPort: Int? = null,
    val suggestedLanPort: Int? = null,
    val peers: Int = 0,
    val optimizedPeers: Int = 0,
    val sentBytes: Long = 0,
    val receivedBytes: Long = 0,
    val problem: RoomProblem? = null,
    /** Local support is ready. Only [optimizedPeers] confirms successful negotiation. */
    val optimizationReady: Boolean = false,
)

/** Providers translate implementation-specific exceptions into a stable, sanitized reason. */
class RoomException(val problem: RoomProblem) : Exception(problem.name)

interface MultiplayerRoom : Closeable {
    val status: StateFlow<RoomStatus>

    /** Available to the host only after explicit publication. */
    fun invitation(): RoomInvitation?

    /** Publish the local game port chosen by the host, never a remote target. */
    suspend fun publishLan(port: Int)

    /** Stop accepting and forwarding without terminating the game. Thread-safe and idempotent. */
    override fun close()
}

/**
 * Trusted, explicitly supplied implementation. Called on an IO dispatcher.
 * A failed open must release all partial resources. Never derive JVM arguments from invitations.
 */
fun interface MultiplayerProvider {
    /** Local metadata check. Throw [RoomException] for invalid or incompatible invitations. */
    fun inspect(target: GameTarget, invitation: RoomInvitation?): RoomCapabilities =
        RoomCapabilities(canOptimize = false, canSuggestLanPort = false)

    fun open(target: GameTarget, request: RoomRequest): PreparedRoom
}

/** Local agent, bootstrap JAR append and property options. No credentials or game arguments. */
class PreparedRoom(val room: MultiplayerRoom, jvmArgs: List<String> = emptyList()) {
    val jvmArgs: List<String> = jvmArgs.toList()
}
