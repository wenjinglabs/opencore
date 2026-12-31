// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
/** Internal exact JNI signatures; no Activity and no direct UI dispatch. */
public final class OriginalScene3DPreview {
 static {System.loadLibrary("voxelpreview");}
 static native long nativeSceneOpen(int seed,int x,int layer,int z,float fx,float fy,float fz,int profile);
 static native int nativeSceneRendererCreate(long s,long g,int w,int h);
 static native int nativeSceneControl(long s,long g,long revision,int kind,float dt,float strafe,float forward,float yaw,float pitch);
 static native long nativeSceneBeginShift(long s,long g,long revision,int dx,int dy,int dz);
 static native long nativeSceneBeginTeleport(long s,long g,long revision,int x,int layer,int z,float fx,float fy,float fz);
 static native int nativeSceneStage(long s,long g,long token);
 static native int nativeSceneCommit(long s,long g,long token);
 static native int nativeSceneCancel(long s,long g,long token);
 static native int nativeSceneTeleportCurrent(long s,long g,long revision,float x,float y,float z);
 static native int nativeSceneDraw(long s,long g,long revision);
 static native int nativeSceneReset(long s,long g);
 static native int nativeSceneRelease(long s,long g);
 static native int nativeSceneContextLost(long s,long g);
 static native int nativeSceneClose(long s,long revision);
 static native long[] nativeSceneInfo(long s);
 static native long nativeSceneCopyTargetCreate(long s,long g,int w,int h,long byteBudget);
 static native int nativeSceneCopyCurrent(long s,long g,long revision,long frontSequence,long target);
 static native int nativeSceneCopyTargetClose(long s,long g,long target);
    public static native long nativeSceneDefaultAcquire(long s,long g,int w,int h);
    public static native int nativeScenePresentDefault(long s,long g,long rev,long frontSeq,long route,long expectedCompleted);
    public static native int nativeSceneDefaultRetire(long s,long g,long route);
    public static native long[] nativeScenePresentInfo(long s);
}
