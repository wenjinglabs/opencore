// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
public final class EditableScene3DPreview {
 static {System.loadLibrary("voxelpreview");}
 static native long nativeEditable3DOpen(Context context,boolean create,int seed,int x,int y,int z,float fx,float fy,float fz,int profile);
 static native int nativeEditable3DRendererCreate(long s,long g,int w,int h);
 static native long nativeEditable3DDefaultAcquire(long s,long g,int w,int h);
 static native int nativeEditable3DControl(long s,long g,long r,long d,long o,int kind,float dt,float x,float z,float yaw,float pitch);
 static native int nativeEditable3DSelect(long s,long g,long r,long d,long o,long selection,int material);
 static native long nativeEditable3DBeginShift(long s,long g,long r,long d,long o,int dx,int dy,int dz);
 static native long nativeEditable3DBeginTeleport(long s,long g,long r,long d,long o,int x,int y,int z,float fx,float fy,float fz);
 static native int nativeEditable3DStage(long s,long g,long token,int expectedStaged);
 static native int nativeEditable3DCommit(long s,long g,long token,int expectedStaged);
 static native int nativeEditable3DCancel(long s,long g,long token);
 static native int nativeEditable3DTeleportCurrent(long s,long g,long r,long d,long o,float x,float y,float z);
 static native int nativeEditable3DDraw(long s,long g,long r,long d,long o,long selection);
 static native int nativeEditable3DPresentDefault(long s,long g,long r,long d,long o,long selection,long front,long route,long expectedCompleted);
 static native int nativeEditable3DEdit(long s,long g,long r,long d,long o,long selection,int material,long front,long route,long acceptedSwap,long expectedAttempt,int action);
 static native int nativeEditable3DSave(long s,long g,long r,long d,long o,byte[] digest);
 static native int nativeEditable3DReconcile(long s,long g,long r,long d,long o);
 static native int nativeEditable3DReset(long s,long g);
 static native int nativeEditable3DDefaultRetire(long s,long g,long route);
 static native int nativeEditable3DRelease(long s,long g);
 static native int nativeEditable3DContextLost(long s,long g);
 static native int nativeEditable3DClose(long s,long r,long d,long o);
 static native long nativeEditable3DPrepareDiscard(long s,long r,long d,long o);
 static native int nativeEditable3DConfirmDiscard(long s,long consent,boolean confirmed);
 static native long nativeEditable3DPrepareCloseRecovery(long s,long r,long d,long o,long rejectionSerial);
 static native int nativeEditable3DConfirmCloseRecovery(long s,long consent,boolean confirmed);
 static native long[] nativeEditable3DInfo(long s);
}
