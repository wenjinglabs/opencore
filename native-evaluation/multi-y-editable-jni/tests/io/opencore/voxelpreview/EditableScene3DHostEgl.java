// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
final class EditableScene3DHostEgl {
 static {System.loadLibrary("editable3d");}
 static native boolean create(boolean depth,int w,int h);
 static native boolean bind(int draw,int read);
 static native boolean destroy();
 static native boolean rawEglError();
 static native int inject(long lease,long gen,int kind,boolean exit);
 static native byte[] snapshot(long lease,long gen,int kind);
}
