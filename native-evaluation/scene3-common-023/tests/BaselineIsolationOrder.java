// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.file.*;
/** Negative fixture proof. These two preexisting host tests were meant to
 * use separate JVMs: each may terminate a host helper EGL display while
 * another helper caches its config. Even the canonical baseline fails
 * this ordering; do not attribute it to merged engine source. */
public final class BaselineIsolationOrder {
 public static void main(String[] a)throws Exception{
  Path p=Path.of(a[0]);
  CombinedSceneIsolationTest.main(new String[]{Files.createTempDirectory(p,"old").toString()});
  CombinedEditable3DIsolationTest.main(new String[]{Files.createTempDirectory(p,"new").toString()});
 }
}
