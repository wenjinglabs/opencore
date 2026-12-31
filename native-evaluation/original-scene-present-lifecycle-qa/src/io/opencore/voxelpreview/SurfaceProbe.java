// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
/** Read-only actual host EGL queries. No raw EGL handles returned. */
final class SurfaceProbe {
 static {System.loadLibrary("scene_surface_qa");}
 static native int[] query();
}
