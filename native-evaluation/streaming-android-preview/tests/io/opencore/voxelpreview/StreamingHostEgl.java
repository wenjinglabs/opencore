// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
public final class StreamingHostEgl {
    static { System.loadLibrary("streamingpreview"); }
    public static native boolean create(int slot);
    public static native boolean makeCurrent(int slot);
    public static native boolean destroy(int slot);
    public static native long pixelDigest();
    public static native int nonSky();
}
