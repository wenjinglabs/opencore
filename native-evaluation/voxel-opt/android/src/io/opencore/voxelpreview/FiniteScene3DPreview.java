// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
public final class FiniteScene3DPreview {
 static {System.loadLibrary("voxelpreview");}
 static native long nativeFinite3DOpen(Context context,boolean create,int seed,int x,int y,int z,float fx,float fy,float fz,int profile);
 static native int nativeFinite3DRendererCreate(long s,long g,int w,int h);
 static native long nativeFinite3DDefaultAcquire(long s,long g,int w,int h);
 static native int nativeFinite3DControl(long s,long g,long r,long d,long o,int kind,float dt,float x,float z,float yaw,float pitch);
 static native int nativeFinite3DCraft(long s,long g,long r,long d,long o,long selection,int recipe,long front,long route,long swap,long attempt);
 static native long nativeFinite3DBeginShift(long s,long g,long r,long d,long o,int dx,int dy,int dz);
 static native long nativeFinite3DBeginTeleport(long s,long g,long r,long d,long o,int x,int y,int z,float fx,float fy,float fz);
 static native int nativeFinite3DStage(long s,long g,long token,int expectedStaged);
 static native int nativeFinite3DCommit(long s,long g,long token,int expectedStaged);
 static native int nativeFinite3DCancel(long s,long g,long token);
 static native int nativeFinite3DTeleportCurrent(long s,long g,long r,long d,long o,float x,float y,float z);
 static native int nativeFinite3DDraw(long s,long g,long r,long d,long o,long selection);
 static native int nativeFinite3DPresentDefault(long s,long g,long r,long d,long o,long selection,long front,long route,long expectedCompleted);
 static native int nativeFinite3DEdit(long s,long g,long r,long d,long o,long selection,int material,long front,long route,long acceptedSwap,long expectedAttempt,int action);
 static native int nativeFinite3DSave(long s,long g,long r,long d,long o,byte[] digest);
 static native int nativeFinite3DReconcile(long s,long g,long r,long d,long o);
 static native int nativeFinite3DReset(long s,long g);
 static native int nativeFinite3DDefaultRetire(long s,long g,long route);
 static native int nativeFinite3DRelease(long s,long g);
 static native int nativeFinite3DContextLost(long s,long g);
 static native int nativeFinite3DClose(long s,long r,long d,long o);
 static native long nativeFinite3DPrepareDiscard(long s,long r,long d,long o);
 static native int nativeFinite3DConfirmDiscard(long s,long consent,boolean confirmed);
 static native long nativeFinite3DPrepareCloseRecovery(long s,long r,long d,long o,long rejectionSerial);
 static native int nativeFinite3DConfirmCloseRecovery(long s,long consent,boolean confirmed);
 static native long[] nativeFinite3DInfo(long s);
}
