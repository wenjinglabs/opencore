package io.opencore.voxelpreview;
import java.nio.file.*;
import java.util.*;

/** Offline decode of pre-existing synthetic actual JNI vectors from the native
 * candidate team's trace. Does not open EGL, a save, user files or Android.
 */
final class EditableScene3DTraceTest {
    public static void main(String[] args)throws Exception{
        Set<String> names=new HashSet<>();int count=0;List<String> rejected=new ArrayList<>();
        for(String row:Files.readAllLines(Path.of(args[0]))){
            String[] f=row.split(" ");if(f.length!=225||!names.add(f[0]))throw new AssertionError("trace shape");
            long[] v=new long[224];for(int i=0;i<v.length;i++)v[i]=Long.parseLong(f[i+1]);
            EditableScene3DInfo parsed=EditableScene3DInfo.checked(v,v[1]);if(parsed==null)rejected.add(f[0]);else count++;
        }
        if(!rejected.isEmpty())throw new AssertionError("rejected actual trace "+rejected);
        if(count!=31||!names.contains("constructor_uncertain")||!names.contains("saved_epoch_advanced")||!names.contains("failed_reconcile_new_op")||!names.contains("clean_recovery_token"))throw new AssertionError("trace coverage");
        System.out.println("PASS "+count+" actual pre-existing synthetic D224 vectors decoded; no physical Android claim");
    }
}
