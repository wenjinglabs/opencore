// SPDX-License-Identifier: Apache-2.0
// Independently authored synthetic profile parity and bound refusal gate.
package io.opencore.voxelpreview;
import java.nio.file.*;
import java.util.*;
import static io.opencore.voxelpreview.EditableScene3DPreview.*;
import static io.opencore.voxelpreview.Editable3DHostTest.*;
public final class IndependentProfiles {
 public static void main(String[] args)throws Exception {
   Path root=Path.of(args[0]);byte[][] views=new byte[3][];byte[][] contents=new byte[3][];
   for(int profile=0;profile<3;profile++) {
    Path p=fixture(root,"profile"+profile);long s=open(p,true,SEED,profile);ok(s>0,"exact supported profile");
    byte[] before=bytes(p);long route=renderer(s,1);aim(s,1,0,-1.50f);views[profile]=frame(s,1,route);
    long[] a=info(s);eq(a[31],profile,"exact profile");eq(a[38],profile==2?163960:319668,"exact cap");
    if(profile==1)eq(a[60],2,"actual diagnostic selected");
    else eq(a[60],1,"actual cache selected");
    if(profile==2){
      int status=(int)nativeEditable3DBeginTeleport(s,1,a[6],a[133],a[135],101,62,-101,19.2f,14.001f,12.2f);
      eq(status,-10,"actual bounded owner backpressure");
      long[] b=info(s);eq(b[6],a[6],"pose epoch");eq(b[5],a[5],"owner epoch");eq(b[133],a[133],"delta");eq(b[135],a[135],"operation");eq(b[7],0,"no pending");
      eq(b[152],1,"failed budget preflight preserves authorized source");
    }
    eq(edit(s,1,1),0,"exact lower signed seam edit");
    long[] a2=info(s);eq(a2[171],-2,"exact lower Y");eq(a2[173]/256,15,"exact local Y");
    eq(save(s,1),0,"explicit durable actual profile save");contents[profile]=bytes(p);
    ok(!Arrays.equals(before,contents[profile]),"changed authority only on explicit save");
    retire(s,1,route);close(s);
   }
   for(int p=1;p<3;p++){ok(Arrays.equals(views[0],views[p]),"exact profiles all RGBA+D24");ok(Arrays.equals(contents[0],contents[p]),"exact profiles SWD2 bytes");}
   System.out.println("PASS independent three profile same rendered RGBA+D24 57600 pixels, same signed edit+durable bytes and tiny budget unchanged refusal, "+checks+" checks");
 }
}
