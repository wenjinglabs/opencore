// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
final class RenderTrace {
 static {System.loadLibrary("rendertrace");}
 static native boolean start();
 static native long[] stop();
}
