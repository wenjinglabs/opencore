// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.file.*;
import java.util.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
import static io.opencore.voxelpreview.Finite3DHostTest.*;
public final class ReviewerFiniteProfiles {
 public static void main(String[] args)throws Exception{
  byte[] priorFrame=null,priorWire=null; Path root=Path.of(args[0]);
  for(int profile=0;profile<3;profile++){
   Path p=dir(root,"fixture-"+profile);
   long s=nativeFinite3DOpen(new Context(p.toFile()),true,41,-1,-2,-1,8.2f,16.001f,12.2f,profile);ok(s>0);eq(info(s)[31],profile);egl();begin(s,1);frame(s,1);if(profile==1)eq(info(s)[60],2);craftCheck(s,1);aim(s,1);frame(s,1);placeCheck(s,1,-2,15);byte[] f=frame(s,1);save(s,1,0);long[] v=info(s);byte[] wire=Files.readAllBytes(primary(p));wire(wire,3,2,1,0,6,v);
   if(priorFrame!=null){equal(priorFrame,f);equal(priorWire,wire);}priorFrame=f;priorWire=wire;
   if(profile==2){eq(nativeFinite3DBeginTeleport(s,1,v[6],v[133],v[135],1874999,62,-1874999,19.2f,14.001f,12.2f),-10);long[] a=info(s);eq(a[7],0);for(int i:new int[]{4,5,6,7,8,9,10,11,12,13,133,134,135,137,138,139,225,226,227,228,229,230})eq(a[i],v[i]);equal(wire,Files.readAllBytes(primary(p)));}
   retire(s,1);close(s);
  }
  System.out.printf("PASS %d reviewer F256 profile predicates, %d exact RGBA+D24 frames, %d accepted pbuffer swaps; all three paired saves and final color/depth bytes identical; tiny far shift refused unchanged%n",checks,frames,swaps);
 }
}
