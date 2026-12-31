// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.Arrays;

/** One explicitly opted-in run. Main-thread only. Never an authority to
 * render/edit or a physical display, GPU/CPU/power measurement. */
final class FiniteContinuousMetrics {
    static final String VERSION="0.26.0";
    static final long LIMIT_NS=120_000_000_000L,STEP_NS=33_333_333L;
    static final int MAX=(int)(LIMIT_NS/STEP_NS)+1;
    enum Invalid {LIFECYCLE,AUTHORITY,REFUSED,CLOCK,FAULT,TIME_CAP,IN_FLIGHT,NO_FRAME,INCONSISTENT}
    static final class Report {
        private final String json;
        private Report(String json){this.json=json;}
        String json(){return json;}
    }
    private final Thread ui=Thread.currentThread();
    private final String prefix;
    private final int profile,width,height;
    private final long start;
    private long last,drawStart=-1,sum;
    private int count;
    private long[] times=new long[MAX];
    private Invalid invalid;
    private Report report;
    static boolean supported(String version){return VERSION.equals(version);}
    static boolean dimensions(int profile,int w,int h){
        return profile>=0&&profile<=2&&(w==160&&h==120||w==320&&h==240||w==512&&h==384);
    }
    FiniteContinuousMetrics(String version,int profile,int width,int height,long now){
        if(!supported(version)||!dimensions(profile,width,height)||now<0)throw new IllegalArgumentException("measurement scope");
        this.profile=profile;this.width=width;this.height=height;start=last=now;
        prefix="{\"schema_version\":1,\"kind\":\"finite_continuous_local\",\"app_version\":\""+version+
            "\",\"scope\":\"original_nwp2_continuous\",\"clock\":\"elapsed_realtime_ns\",\"timing_scope\":\"draw_dispatch_to_accepted_present_ui_receipt\"";
    }
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main thread");}
    Invalid invalid(){ui();return invalid;}
    Report report(){ui();return report;}
    private void fail(Invalid why){if(report==null&&invalid==null){invalid=why;times=null;drawStart=-1;}}
    boolean observe(long now){
        ui();if(report!=null||invalid!=null)return false;
        if(now<last||now<0){fail(Invalid.CLOCK);return false;}
        if(now-start>LIMIT_NS){fail(Invalid.TIME_CAP);return false;}
        last=now;return true;
    }
    void beginDraw(long now){
        ui();if(!observe(now))return;
        if(drawStart!=-1||count==MAX){fail(Invalid.INCONSISTENT);return;}
        drawStart=now;
    }
    void accepted(long now,long serial){
        ui();if(!observe(now))return;
        if(drawStart<0||serial!=(long)count+1||count==MAX){fail(Invalid.INCONSISTENT);return;}
        long elapsed=now-drawStart;
        if(elapsed<0||elapsed>LIMIT_NS-sum){fail(Invalid.INCONSISTENT);return;}
        times[count++]=elapsed;sum+=elapsed;drawStart=-1;
    }
    // Called only after endInteractive; the exact current token and fresh
    // accepted receipt must have succeeded independently of this observer.
    void finish(long now,Invalid why,long chains,long completed,long accepted,long draws,long steps,long looks,long acquires,long missed,long dropped){
        ui();if(report!=null)return;
        if(why!=null)fail(why);
        if(invalid==null&&observe(now)){
            long wall=now-start,slots=wall/STEP_NS+1;
            if(drawStart!=-1)fail(Invalid.IN_FLIGHT);
            else if(count==0)fail(Invalid.NO_FRAME);
            else if(wall==0||sum==0)fail(Invalid.CLOCK); // no measurable elapsed interval
            else if(chains!=count||completed!=count||accepted!=count||draws!=count||steps<0||steps>chains||looks<0||looks>chains||
                    acquires<0||acquires>1||missed<0||missed>slots-chains||dropped<0||dropped>wall/STEP_NS-steps||sum>wall)fail(Invalid.INCONSISTENT);
            else{
                Arrays.sort(times,0,count); // exact ranks only once, on explicit healthy Stop
                long p50=times[(count*50+99)/100-1],p95=times[(count*95+99)/100-1],max=times[count-1];
                report=new Report(prefix+",\"status\":\"ok\",\"renderer_profile\":"+profile+",\"logical_width\":"+width+",\"logical_height\":"+height+
                    ",\"elapsed_ns\":"+wall+",\"chains\":"+chains+",\"accepted_swaps\":"+accepted+",\"draws\":"+draws+
                    ",\"simulation_steps\":"+steps+",\"look_calls\":"+looks+",\"route_acquires\":"+acquires+",\"missed_slots\":"+missed+",\"dropped_steps\":"+dropped+
                    ",\"samples\":"+count+",\"p50_ns\":"+p50+",\"p95_ns\":"+p95+",\"max_ns\":"+max+",\"sum_ns\":"+sum+"}");
            }
        }
        if(report==null){if(invalid==null)fail(Invalid.INCONSISTENT);report=new Report(prefix+",\"status\":\"invalid\",\"reason\":\""+invalid.name().toLowerCase(java.util.Locale.ROOT)+"\"}");}
        times=null;drawStart=-1;
    }
}
