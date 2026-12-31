// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
/** Host-only stand-in exposing the unchanged save/load JNI names. */
public final class MainActivity {
    static native byte[] nativeSave();
    static native boolean nativeLoad(byte[] bytes);
}
