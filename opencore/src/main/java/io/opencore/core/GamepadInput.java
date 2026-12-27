package io.opencore.core;

/**
 * Direct controller input shared by the embedded GLFW and SDL3 implementations.
 * Give each device a stable slot while connected. Call release on focus loss
 * and disconnect on removal. Do not inject synthetic keys for the same device.
 */
public final class GamepadInput {
    public static final int SLOTS = 8;
    public static final int A = 1, B = 2, X = 4, Y = 8, LB = 16, RB = 32;
    public static final int BACK = 64, START = 128, GUIDE = 256, LS = 512, RS = 1024;
    public static final int UP = 2048, RIGHT = 4096, DOWN = 8192, LEFT = 16384;

    static { Native.INSTANCE.getClass(); }
    private GamepadInput() {}

    /** Sticks range from -1 to 1 (+Y down), pressures from 0 to 1. */
    public static void update(int slot, int mask, float lx, float ly, float rx, float ry,
                              float leftTrigger, float rightTrigger) {
        if (slot < 0 || slot >= SLOTS || (mask & ~32767) != 0) throw new IllegalArgumentException();
        submit(slot, mask, lx, ly, rx, ry, leftTrigger, rightTrigger);
    }

    public static void release(int slot) { update(slot, 0, 0, 0, 0, 0, 0, 0); }

    public static void disconnect(int slot) {
        if (slot < 0 || slot >= SLOTS) throw new IllegalArgumentException();
        submit(slot, -1, 0, 0, 0, 0, 0, 0);
    }

    private static native void submit(int slot, int mask, float lx, float ly, float rx, float ry,
                                      float leftTrigger, float rightTrigger);
}
