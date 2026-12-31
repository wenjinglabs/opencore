package io.opencore.voxelpreview;
/** Host-only JNI declaration for independent source evaluation. Not app code. */
final class AtisInspection {
    static { System.loadLibrary("atisinspect"); }
    static native int[] nativeInspectAtis(byte[] data);
    private AtisInspection() {}
}
