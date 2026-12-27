package io.opencore.game;

import static io.opencore.openbridge.GameProtocol.*;

/** A small hysteresis controller. No timer waits, FPS cap, GC requests or settings writes. */
final class LoadController {
    int mode = OFF;
    int revision;
    int level;
    int transitions;
    int trial;
    private int up, down;

    boolean apply(int[] command, int stage, int p95Us, int usedMiB, int limitMiB) {
        boolean extended = command != null && command.length == PERF_COMMAND_SIZE
                && command[ABI] == PERF_VERSION && command[TRIAL] >= 0 && command[TRIAL] <= 2;
        if ((!extended && (command == null || command.length != COMMAND_SIZE || command[ABI] != VERSION))
                || command[REVISION] <= 0 || command[MODE] < AUTO || command[MODE] > RELIEF
                || command[PRESSURE] < 0 || command[PRESSURE] > 2) {
            reset();
            return false;
        }
        int previous = level;
        boolean changed = mode != command[MODE] || revision != command[REVISION];
        if (changed) {
            mode = command[MODE];
            revision = command[REVISION];
            up = down = 0;
        }
        if (stage != PLAYING || mode == OFF) set(0);
        else if (mode == RELIEF) set(2);
        else if (mode == BALANCED) set(1);
        else {
            int heap = (int) (100L * usedMiB / Math.max(1, limitMiB));
            int os = command[PRESSURE];
            // A transient frame spike must not permanently change world visuals.
            if (os == 2 || heap >= 92) set(2);
            else if (p95Us >= 25000 || heap >= 84) rise(2);
            else if (os == 1 || p95Us >= 10000 || heap >= 72) {
                if (level == 2 && p95Us < 18000 && heap < 76) recover();
                else rise(1);
            } else if (p95Us <= 8500 && heap <= 65) recover();
            else if (level == 2) recover();
            else up = down = 0;
        }
        trial = extended && !changed && level == previous && stage == PLAYING && mode == AUTO
                ? command[TRIAL] : 0;
        return true;
    }

    private void rise(int target) {
        down = 0;
        if (++up >= 2) set(Math.max(level, target));
    }

    private void recover() {
        up = 0;
        if (++down >= 8) set(Math.max(0, level - 1));
    }

    private void set(int next) {
        up = down = 0;
        if (level != next) {
            level = next;
            if (transitions < Integer.MAX_VALUE) ++transitions;
        }
    }

    void reset() {
        mode = OFF;
        revision = 0;
        trial = 0;
        set(0);
    }
}
