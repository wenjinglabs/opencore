// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.file.*;
import java.util.Arrays;
/** Same shared DSO, sequential old D224 and new finite route. No dual-active gameplay. */
public final class SharedFiniteIsolationTest {
 public static void main(String[] args)throws Exception{
  Path r=Path.of(args[0]),old=Files.createDirectory(r.resolve("d224")),fresh=Files.createDirectory(r.resolve("finite"));
  Editable3DHostTest.main(new String[]{old.toString()});
  // Exact prior D224 synthetic store bytes remain intact through finite run.
  java.util.Map<Path,byte[]> saved=new java.util.HashMap<>();
  try(var files=Files.walk(old)){for(Path p:files.filter(Files::isRegularFile).toList())if(p.getFileName().toString().equals("world.swd2"))saved.put(p,Files.readAllBytes(p));}
  if(saved.isEmpty())throw new AssertionError("no old actual world");
  Finite3DHostTest.main(new String[]{fresh.toString()});
  for(var entry:saved.entrySet())if(!Arrays.equals(entry.getValue(),Files.readAllBytes(entry.getKey())))throw new AssertionError("old SWD2 changed");
  System.out.println("PASS one actual shared-module DSO sequential old D224 + new finite F256, "+saved.size()+" prior complete SWD2 primary files byte-identical");
 }
}
