package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Intent;
import android.widget.Toast;

/** Process-local exact typed handoff. No Intent plan bytes/URI/path/seed or automatic restore. */
final class BenchmarkLaunch {
    static final class Lease {
        final StreamingEntryGate.Entry entry;final BenchmarkPlan plan;
        private Lease(StreamingEntryGate.Entry entry,BenchmarkPlan plan){this.entry=entry;this.plan=plan;}
    }
    private static Lease pending;
    private BenchmarkLaunch(){}
    static synchronized boolean open(Activity a,BenchmarkPlan plan){
        if(a==null||a.isFinishing()||a.isDestroyed()||plan==null||pending!=null)return false;
        StreamingEntryGate.Entry t=StreamingPreviewLaunch.GATE.offer(StreamingEntryGate.Mode.BENCHMARK);
        if(t==null){Toast.makeText(a,"已有原生漫游或测试会话使用中，请等待清理",Toast.LENGTH_SHORT).show();return false;}
        pending=new Lease(t,plan);
        try{a.startActivity(new Intent(a,StreamingBenchmarkActivity.class));return true;}
        catch(RuntimeException unavailable){cancelUnclaimed();Toast.makeText(a,"无法打开测试会话",Toast.LENGTH_SHORT).show();return false;}
    }
    static synchronized Lease claim(){
        StreamingEntryGate.Entry t=StreamingPreviewLaunch.GATE.claim(StreamingEntryGate.Mode.BENCHMARK);
        if(t==null)return null;
        Lease result=pending;pending=null;
        if(result==null||result.entry!=t){StreamingPreviewLaunch.GATE.finish(t);return null;}
        return result;
    }
    static synchronized void cancelUnclaimed(){if(pending!=null){StreamingPreviewLaunch.GATE.cancel(pending.entry);pending=null;}}
}
