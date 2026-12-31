// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;
import static io.opencore.voxelpreview.Finite3DHostTest.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
/** Actual chosen .25 JNI / original pbuffer; trace only one nativeDraw.
 * Snapshot/reference and actual accepted swap outside tracing. */
public final class ProfileActualFinite {
 static final String[] C={"bind_array","same_bind","data_calls","data_bytes","same_size_same_vbo","sub_calls","sub_bytes","genbuf","delbuf","genvao","delvao","bindvao","draw_calls","vertices","finish_calls","use_program","uniform_offset","uniform_matrix","get_error","clear","stream_hint","static_hint"};
 static String digestPixels(byte[] p)throws Exception{return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(p));}
 static String frameTrace(long s,long g,int profile,String label)throws Exception{
  long[] v=info(s);ok(RenderTrace.start());int rc=nativeFinite3DDraw(s,g,v[6],v[133],v[135],v[151]);long[] c=RenderTrace.stop();eq(rc,0);ok(c!=null&&c.length==C.length);
  long[] after=info(s);eq(after[61],18);eq(after[62],c[12]);eq(after[65],c[3]+c[6]);ok(c[14]>=1);eq(after[108],1);
  byte[] a=FiniteScene3DHostEgl.snapshot(s,g,0),ref=FiniteScene3DHostEgl.snapshot(s,g,1);equal(a,ref);eq(a.length,W*H*8);
  eq(FiniteScene3DHostEgl.inject(s,g,0,false),0);
  eq(nativeFinite3DPresentDefault(s,g,after[6],after[133],after[135],after[151],after[56],after[114],after[130]),0);equal(Arrays.copyOf(a,W*H*4),FiniteScene3DHostEgl.snapshot(s,g,2));
  v=info(s);eq(v[152],1);String d=digestPixels(a);
  System.out.print(profile+","+label+","+after[60]+","+after[63]+","+after[64]+","+after[65]+","+d);
  for(long x:c)System.out.print(","+x);System.out.println();return d;
 }
 public static void main(String[]args)throws Exception{
  Path root=Path.of(args[0]);Map<String,String> prior=new LinkedHashMap<>();
  System.out.print("profile,stage,receipt_mode,hits,rebuilds,receipt_upload_bytes,pixel_sha256");for(String n:C)System.out.print(","+n);System.out.println();
  for(int profile=0;profile<=1;profile++){
   Path p=dir(root,"profile-"+profile);long s=nativeFinite3DOpen(new Context(p.toFile()),true,41,-1,-2,-1,8.2f,16.001f,12.2f,profile);ok(s>0);egl();begin(s,1);
   Map<String,String> r=new LinkedHashMap<>();
   r.put("cold",frameTrace(s,1,profile,"cold"));r.put("stationary1",frameTrace(s,1,profile,"stationary1"));r.put("stationary2",frameTrace(s,1,profile,"stationary2"));
   aim(s,1);r.put("aim",frameTrace(s,1,profile,"aim"));craftCheck(s,1);r.put("crafted",frameTrace(s,1,profile,"crafted"));
   placeCheck(s,1,-2,15);r.put("placed",frameTrace(s,1,profile,"placed"));r.put("edited_stay",frameTrace(s,1,profile,"edited_stay"));save(s,1,0);
   stream(s,1,1874999,62,-1874999,19.2f,14.001f,12.2f);r.put("far",frameTrace(s,1,profile,"far"));r.put("far_stay",frameTrace(s,1,profile,"far_stay"));
   stream(s,1,-1,-2,-1,12.2f,17.001f,12.2f);r.put("return",frameTrace(s,1,profile,"return"));
   retire(s,1);close(s);if(profile==0)prior=r;else ok(prior.equals(r));
  }
  System.err.println("PASS 20 actual selected .25 F256 private draws, exact RGBA+D24 reference/profile pair and accepted pbuffer swaps; forwarding-call trace only, not timing or GPU measurement.");
 }
}
