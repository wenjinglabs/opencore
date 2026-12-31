// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
/** Host-only JNI stand-in, not APK Activity. */
public final class LauncherActivity{
    static native int nativeFiniteStatus(String dir);
    static native int nativeCreateFiniteDemo(String dir,int seed);
    static native int[] nativeListTypedSlots(String dir);
    static native int nativeCreateTypedSlot(String dir,int slot,int seed);
    static native int nativeCopyLegacySlot(String dir,int slot,byte[] legacy);
}
