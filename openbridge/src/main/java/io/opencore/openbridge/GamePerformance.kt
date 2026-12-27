package io.opencore.openbridge

/** Window-level evidence, not hardware utilization. A delayed fence may include driver work. */
enum class GameBottleneck { UNKNOWN, RENDER_CPU, GPU_BACKLOG, PRESENT_WAIT, MIXED, BALANCED }

data class FrameLoad(
    val renderThreadPermille: Int, val swapPermille: Int, val submissions: Int,
    val fenceSamples: Int, val pendingFences: Int, val probeMicros: Int = 0,
) {
    val bottleneck: GameBottleneck get() {
        if (submissions < 4) return GameBottleneck.UNKNOWN
        val cpu = renderThreadPermille >= 700
        val gpu = fenceSamples >= 4 && pendingFences * 5L >= fenceSamples * 2L
        return when {
            cpu && gpu -> GameBottleneck.MIXED
            gpu -> GameBottleneck.GPU_BACKLOG
            swapPermille >= 350 -> GameBottleneck.PRESENT_WAIT
            cpu -> GameBottleneck.RENDER_CPU
            fenceSamples < 4 -> GameBottleneck.UNKNOWN
            else -> GameBottleneck.BALANCED
        }
    }

    internal companion object {
        fun read(a: IntArray?): FrameLoad? {
            if (a == null || a.size != 6 || a[0] !in 0..1000 || a[1] !in 0..1000 ||
                a[2] <= 0 || a[3] !in 0..12 || a[4] !in 0..a[3] || a[5] < 0) return null
            return FrameLoad(a[0], a[1], a[2], a[3], a[4], a[5])
        }
    }
}

enum class GameTrial { IDLE, BASELINE, TESTING, CONFIRMING, RETAINED, COOLDOWN }
enum class WorkPolicy(internal val id: Int) { DEFAULT(0), LIGHTER_SORTS(1), FEWER_UPLOADS(2) }

/** Decision for the next window. All counts reset when a game JVM starts. */
data class PerformanceDecision(
    val trial: GameTrial, val policy: WorkPolicy, val baselineP95Us: Int, val testedP95Us: Int,
    val accepted: Int, val rollbacks: Int,
)

data class GamePerformance(
    val load: FrameLoad?, val decision: PerformanceDecision,
    val modelHits: Int, val modelReads: Int, val textureHits: Int, val textureReads: Int,
    val staticFaceHits: Int, val staticFaceReads: Int,
    val coalescedDirtyMarks: Int, val duplicateRebuildTasks: Int, val receivedAtMs: Long,
) {
    val bottleneck: GameBottleneck get() = load?.bottleneck ?: GameBottleneck.UNKNOWN
}

/** Render-thread only. Compare like-for-like windows without changing graphics settings,
 * frame limits, pressure level or manual choices. Keep the control policy on ties. */
internal class WorkAdvisor {
    private var state = GameTrial.IDLE
    private var policy = WorkPolicy.DEFAULT
    private var level = -1
    private var revision = 0
    private var remaining = 0
    private var samples = 0
    private var wins = 0
    private var losses = 0
    private var regressions = 0
    private var base = 0
    private var tested = 0
    private var baseMean = 0
    private var gpuWindows = 0
    private var testedMean = 0
    private var candidate = WorkPolicy.DEFAULT
    private val p95 = IntArray(5)
    private val means = IntArray(5)

    private fun reset(next: GameTrial, delay: Int) {
        state = next
        policy = WorkPolicy.DEFAULT
        samples = 0
        gpuWindows = 0
        remaining = delay
        regressions = 0
    }

    private fun rollback() {
        ++losses
        reset(GameTrial.COOLDOWN, 40)
    }

    private fun beats(p95: Int, mean: Int): Boolean {
        val improved = tested <= p95 * 0.94 || testedMean <= mean * 0.95
        return improved && tested <= p95 * 1.02 && testedMean <= mean * 1.02
    }

    private fun snapshot() = PerformanceDecision(state, policy, base, tested, wins, losses)

    fun decide(s: GameStatus, load: FrameLoad?): PerformanceDecision {
        if (s.stage != GameStage.PLAYING || s.mode != GameMode.AUTO || s.appliedRevision <= 0 ||
            s.frames < 5 || s.windowMs !in 450..900 || s.p95Micros <= 0 ||
            s.heapUsedMiB * 100L >= 92L * s.heapLimitMiB) {
            reset(GameTrial.IDLE, 0)
            level = -1
            return snapshot()
        }
        if (s.level != level || s.appliedRevision != revision || state == GameTrial.IDLE) {
            level = s.level
            revision = s.appliedRevision
            base = 0
            tested = 0
            reset(GameTrial.BASELINE, 3)
        }
        if (remaining > 0) {
            --remaining
            return snapshot()
        }
        if (state == GameTrial.COOLDOWN) {
            reset(GameTrial.BASELINE, 0)
            base = 0
            tested = 0
        }
        val mean = s.windowMs * 1000 / s.frames
        if (state == GameTrial.RETAINED || state == GameTrial.TESTING) {
            val slow = s.p95Micros > base * 1.20 || mean > baseMean * 1.12
            regressions = if (slow) regressions + 1 else 0
            if (regressions >= 2) {
                tested = s.p95Micros
                rollback()
                return snapshot()
            }
            if (state == GameTrial.RETAINED) return snapshot()
        }
        if (load?.bottleneck == GameBottleneck.GPU_BACKLOG) ++gpuWindows
        p95[samples] = s.p95Micros
        means[samples] = mean
        if (++samples < p95.size) return snapshot()
        p95.sort()
        means.sort()
        samples = 0
        if (state == GameTrial.BASELINE) {
            base = p95[2]
            baseMean = means[2]
            // Don't reward normal scene changes or a fixed presentation interval.
            if (p95[3] > p95[1] * 1.40 || means[3] > means[1] * 1.25 ||
                load?.bottleneck == GameBottleneck.PRESENT_WAIT) {
                reset(GameTrial.COOLDOWN, 10)
            } else {
                policy = if (gpuWindows >= 3) WorkPolicy.FEWER_UPLOADS else WorkPolicy.LIGHTER_SORTS
                state = GameTrial.TESTING
                remaining = 1
            }
        } else if (state == GameTrial.TESTING) {
            tested = p95[2]
            testedMean = means[2]
            if (beats(base, baseMean)) {
                // Switch back for a second control window. Otherwise improving
                // spawn load alone could make almost any policy look faster.
                candidate = policy
                policy = WorkPolicy.DEFAULT
                state = GameTrial.CONFIRMING
                remaining = 1
            } else rollback()
        } else if (state == GameTrial.CONFIRMING) {
            if (beats(p95[2], means[2]) && p95[2].toDouble() in base * 0.8..base * 1.2 &&
                means[2].toDouble() in baseMean * 0.85..baseMean * 1.15) {
                ++wins
                policy = candidate
                state = GameTrial.RETAINED
            } else rollback()
        }
        return snapshot()
    }
}
