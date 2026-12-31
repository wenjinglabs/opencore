// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
public final class Scene3DHostEgl {
    static { System.loadLibrary("scene3preview"); }
    public static native boolean create(int slot);
    public static native boolean makeCurrent(int slot);
    public static native boolean destroy(int slot);
    public static native long pixelDigest();
    public static native int nonSky();
    public static native int inject(long s,long g,int kind);
    public static native void rawError();
    public static native int corruptStage(long s,long g,long token);
    public static native byte[] snapshot(long s,long g,boolean reference);
    public static native byte[] snapshotCopy(long s,long g);
}
