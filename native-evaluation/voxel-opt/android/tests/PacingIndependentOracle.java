package io.opencore.voxelpreview;
import java.util.Random;
public class PacingIndependentOracle{
 static int n;
 static void check(boolean v){if(!v)throw new AssertionError("case "+n);n++;}
 public static void main(String[] args){
  Random r=new Random(0x1938ca7fL);
  for(int hz:new int[]{30,60}){
   long period=1_000_000_000L/hz;
   for(int refresh:new int[]{24,30,48,50,60,75,90,120,144,165,240}){
    CallbackPacer gate=new CallbackPacer();gate.configure(hz);
    long first=7_000_000_000L;long requests=0,previous=0;
    for(int frame=0;frame<20000;frame++){
      long t=first+Math.round(frame*1e9/refresh);
      boolean b=gate.request(t);
      if(b){requests++;if(previous!=0)check(t>previous);previous=t;}
      check(!gate.request(t));
      long totalFloor=(t-first+500000)/period+1;
      check(requests<=totalFloor);
    }
    double expected=Math.min(hz,refresh)*(19999.0/refresh)+1;
    check(Math.abs(requests-expected)<=2);
   }
   for(int trial=0;trial<100;trial++){
    CallbackPacer gate=new CallbackPacer();gate.configure(hz);long first=10_000L+trial,now=first,requests=0;
    for(int frame=0;frame<3000;frame++){
      // Unpredictable display rate, skipped callbacks, nominal jitter.
      if(frame>0)now+=r.nextInt(75_000_000)+1;
      boolean b=gate.request(now);
      if(b)requests++;
      check(requests<=(now-first+500000)/period+1);
      check(!gate.request(now));
      if(frame%101==0){check(!gate.request(0));check(!gate.request(Long.MAX_VALUE));}
    }
    gate.reset();check(gate.request(100));check(!gate.request(100));check(!gate.request(200));
    check(gate.request(50)); // clock moved backwards, new phase
    check(!gate.request(50));check(!gate.request(51));check(gate.request(50+period));
    gate.configure(0);check(!gate.request(1));check(!gate.request(1_000_000_000L));
    gate.configure(Integer.MAX_VALUE);check(gate.target()==0&&!gate.request(100));
   }
   // Overflow guard: near max valid timestamp no undefined addition.
   CallbackPacer gate=new CallbackPacer();gate.configure(hz);
   long first=Long.MAX_VALUE-period*2-1;
   check(gate.request(first));check(!gate.request(first));check(gate.request(first+period));
   check(!gate.request(Long.MAX_VALUE-period+1));check(!gate.request(Long.MAX_VALUE));
  }
  System.out.println("PASS "+n+" independent callback-pacing bounds, constant/jittered rates, resets/invalid timestamps, duplicates/overflow");
 }
}
