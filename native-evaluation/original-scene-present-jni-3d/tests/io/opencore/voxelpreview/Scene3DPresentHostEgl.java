// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
public final class Scene3DPresentHostEgl {
    static { System.loadLibrary("scene3preview"); }
    public static native boolean create(boolean depth,int w,int h);
    public static native boolean bind(int draw,int read);
    public static native boolean destroy();
    public static native int inject(long s,long g,long route,int kind);
    public static native byte[] color(long s,long g,long route);
}
