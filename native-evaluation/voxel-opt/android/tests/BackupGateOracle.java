package io.opencore.voxelpreview;
import java.nio.file.*;
import java.util.*;
public class BackupGateOracle {
 static int n;
 static void check(boolean ok){if(!ok)throw new AssertionError("case "+n);n++;}
 public static void main(String[] args)throws Exception{
  byte[] valid;
  try(var s=Files.list(Path.of(args[0]))){valid=Files.readAllBytes(s.filter(p->p.toString().endsWith(".vxl")).findFirst().get());}
  Random r=new Random(0x71b9ac4L);WorldDocumentGate g=new WorldDocumentGate();int mode=0;byte[] expected=null;
  for(int i=0;i<100_000;i++){
   check(g.busy()==(mode!=0));check(g.suppressAutosave(false)==(mode!=0));check(g.suppressAutosave(true));
   switch(r.nextInt(8)){
    case 0:{
      byte[] b=valid.clone();boolean accepted=g.startExport(b);check(accepted==(mode==0));
      if(accepted){mode=1;expected=b.clone();b[5]^=33;} // mutation after clone cannot alter exported snapshot
      break;
    }
    case 1:check(!g.startExport(new byte[1]));break;
    case 2:check(g.startInspection()==(mode==0));if(mode==0){mode=2;expected=null;}break;
    case 3:
    case 4:{
      boolean accepted=r.nextBoolean();byte[] snapshot=g.finishExport(accepted);
      if(mode==1){check(Arrays.equals(snapshot,accepted?expected:null));mode=0;expected=null;}
      else check(snapshot==null);
      break;
    }
    case 5:
    case 6:{
      boolean accepted=r.nextBoolean();check(g.finishInspection(accepted)==(mode==2&&accepted));if(mode==2){mode=0;expected=null;}break;
    }
    default:g.clear();mode=0;expected=null;
   }
  }
  Path dir=Files.createTempDirectory("symlink-save"),other=Files.createTempFile("symlink-target",".bin");
  try{
   Files.write(other,valid);Files.createSymbolicLink(dir.resolve("voxel-world.bin"),other);
   try{WorldBackup.readCommitted(dir.toFile());throw new AssertionError("symlink accepted");}catch(java.io.IOException e){check(true);}
   check(Arrays.equals(Files.readAllBytes(other),valid));check(Files.isSymbolicLink(dir.resolve("voxel-world.bin")));
  }finally{Files.deleteIfExists(dir.resolve("voxel-world.bin"));Files.deleteIfExists(dir);Files.deleteIfExists(other);}
  System.out.println("PASS "+n+" independent picker state/cancel/mismatched/clone/autosave and symlink protection assertions");
 }
}
