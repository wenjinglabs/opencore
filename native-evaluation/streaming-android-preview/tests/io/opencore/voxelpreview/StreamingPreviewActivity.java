// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
// Host-only exact JNI class stub; Android UI agent owns production Activity.
public final class StreamingPreviewActivity {
    static { System.loadLibrary("streamingpreview"); }
    public static native long nativeStreamingOpen(int seed,int centerX,int centerZ);
    public static native int nativeStreamingRendererCreate(long session,long generation);
    public static native int nativeStreamingFrame(long session,long generation,float dt,float strafe,float forward,float yaw,float pitch,int width,int height);
    public static native int nativeStreamingMove(long session,long generation,int centerX,int centerZ,int mode);
    public static native long[] nativeStreamingInfo(long session);
    public static native int nativeStreamingRelease(long session,long generation);
    public static native int nativeStreamingAbandon(long session,long generation);
    public static native int nativeStreamingClose(long session);
}
