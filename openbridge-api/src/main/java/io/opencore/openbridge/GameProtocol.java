package io.opencore.openbridge;

/** Fixed-size, primitive-only ABI. The two VMs never share a Java reference. */
public final class GameProtocol {
    private GameProtocol() {}

    public static final int VERSION = 1;
    public static final int REPORT_SIZE = 16, COMMAND_SIZE = 4;
    // V1 remains available for older clients. Size and version must match as a pair.
    public static final int PERF_VERSION = 2, PERF_REPORT_SIZE = 24, PERF_COMMAND_SIZE = 5;
    public static final int MODEL_HITS = 16, MODEL_READS = 17, TEXTURE_HITS = 18, TEXTURE_READS = 19;
    public static final int SHAPE_HITS = 20, SHAPE_READS = 21, MERGED_MARKS = 22, MERGED_TASKS = 23;
    // Reply index 4: zero = normal pressure policy, 1/2 = lighter sorts / fewer uploads.
    public static final int TRIAL = 4;

    public static boolean validReport(int[] r) {
        return r != null && ((r.length == REPORT_SIZE && r[ABI] == VERSION)
                || (r.length == PERF_REPORT_SIZE && r[ABI] == PERF_VERSION));
    }

    public static final int AUTO = 0, OFF = 1, BALANCED = 2, RELIEF = 3;
    public static final int MENU = 0, PLAYING = 1, SCREEN = 2;
    public static final int ABI = 0, REVISION = 1, MODE = 2, PRESSURE = 3;
    public static final int STAGE = 3, LEVEL = 4, FRAMES = 5, MILLIS = 6, P95_US = 7;
    public static final int USED_MIB = 8, MAX_MIB = 9, DEFERRED = 10, REUSES = 11;
    public static final int SHADOW_CHECKS = 12, AMBIENT_SAVED = 13, SORT_PASSES = 14, SWITCHES = 15;
}
