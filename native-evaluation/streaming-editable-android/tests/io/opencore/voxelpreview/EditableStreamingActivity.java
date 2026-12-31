// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
// Host exact JNI signatures, no Android Activity execution.
public final class EditableStreamingActivity {
    static {System.loadLibrary("voxelpreview");}
    static native long nativeEditableOpen(Context context,boolean create,int x,int z);
    static native int nativeEditableRendererCreate(long s,long g);
    static native int nativeEditableFrame(long s,long g,float dt,float x,float z,float yaw,float pitch,boolean jump,int w,int h);
    static native int nativeEditableSelect(long s,long g,int material);
    static native int nativeEditableEdit(long s,long g,long rev,long op,long window,int action);
    static native int nativeEditableMove(long s,long g,long rev,long op,long window,int x,int z,int mode);
    static native int nativeEditableSave(long s,long g,long rev,long op,byte[] digest);
    static native int nativeEditableReconcile(long s,long g,long rev,long op);
    static native int nativeEditableDiscardReopen(long s,long g,long rev,long op,boolean confirm,int x,int z);
    static native int nativeEditableRelease(long s,long g);
    static native int nativeEditableContextLost(long s,long g);
    static native int nativeEditableClose(long s,long rev,long op);
    static native long nativeEditablePrepareAbandon(long s,long rev,long op);
    static native int nativeEditableAbandon(long s,long token,boolean confirm);
    static native long[] nativeEditableInfo(long s);
}
