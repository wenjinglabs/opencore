// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
/** Host-only stand-in exposing the unchanged save/load JNI names. */
public final class MainActivity {
    static native boolean nativeSurfaceCreated();
    static native void nativeResize(int w,int h);
    static native int nativeFrame(float dt,float strafe,float forward,float lx,float ly,int actions);
    static native boolean nativeSetPacked(boolean enabled);
    static native boolean nativeSetMaterial(int id);
    static native int nativeGetMaterial();
    static native byte[] nativeSave();
    static native boolean nativeLoad(byte[] bytes);
}
