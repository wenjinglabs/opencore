// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.file.*;
/** Source-only regression: existing production-scoped 3D APIs in same
 * JVM/common native module, NOT a new dual-active Android UI. */
public final class SameJvmScene3Common {
 public static void main(String[] args)throws Exception{
  Path root=Path.of(args[0]);
  Scene3DHostTest.main(new String[0]);
  Scene3DIndependent.main(new String[0]);
  Scene3DPresentHostTest.main(new String[0]);
  Editable3DHostTest.main(new String[]{Files.createTempDirectory(root,"edit3-").toString()});
  IndependentProfiles.main(new String[]{Files.createTempDirectory(root,"profiles-").toString()});
  CombinedEditable3DIsolationTest.main(new String[]{Files.createTempDirectory(root,"cross-").toString()});
  System.out.println("PASS same JVM all old read-only 3D and D224 actual regression/deferred parked-isolation tests through one common module DSO");
 }
}
