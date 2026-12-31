package com.wenjinglabs.opencorebench.adaptive;
public class MainActivity {
    static native String nativeRun(int profile,int mask,int multiplier);
    public static void main(String[] a) {
      System.load(a[0]);
      String r=nativeRun(0,64,2);
      if (!r.contains("\"case_mask\":64") || !r.contains("\"operation_multiplier\":2") || !r.contains("\"operations\":24") || !r.contains("topk_small_random") || r.contains("topk_shuffled")) throw new AssertionError("config snapshot lost");
      int count=0;
      for(int[] x:new int[][]{{-1,1,1},{2,1,1},{0,0,1},{0,512,1},{0,1,0},{0,1,5},{0,Integer.MAX_VALUE,Integer.MAX_VALUE}})
        try { nativeRun(x[0],x[1],x[2]);throw new AssertionError("invalid config accepted"); } catch(IllegalStateException ok){count++;}
      System.out.println("configured JNI success + "+count+" invalid calls rejected");
    }
}
