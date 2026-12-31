package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Intent;
import android.widget.Toast;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Future LauncherActivity tile adapter; this isolated directory does not change launcher/manifest. */
final class StreamingPreviewLaunch {
    static final StreamingEntryGate GATE=new StreamingEntryGate();
    // Lazy, one worker for native CPU open/close; no network or file provider.
    static final ExecutorService CPU=Executors.newSingleThreadExecutor();
    private StreamingPreviewLaunch(){}
    static boolean open(Activity activity){
        if(activity==null||activity.isFinishing()||activity.isDestroyed())return false;
        StreamingEntryGate.Entry token=GATE.offer();
        if(token==null){Toast.makeText(activity,"已有漫游在使用或清理，稍后重试",Toast.LENGTH_SHORT).show();return false;}
        try{activity.startActivity(new Intent(activity,StreamingPreviewActivity.class));return true;}
        catch(RuntimeException unavailable){GATE.cancel(token);Toast.makeText(activity,"无法打开原创漫游演示",Toast.LENGTH_SHORT).show();return false;}
    }
    static void cancelUnclaimed(){GATE.cancelUnclaimed();}
}
