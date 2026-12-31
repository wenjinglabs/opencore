package io.opencore.coldownerbench;

import android.content.Context;
import android.os.Build;
import android.os.Looper;
import android.os.PowerManager;
import java.util.Objects;

/** Optional source-only local Android caller. Explicit user tap/worker
 * ownership is the caller's job; no automatic run or background service.
 * Future integration must hold shared streaming/world gate first.
 */
public final class AndroidColdOwner {
    private AndroidColdOwner(){}
    private static Integer thermal(Context app){
        if(Build.VERSION.SDK_INT<29)return null;
        try {
            final PowerManager pm=app.getSystemService(PowerManager.class);
            if(pm==null)return null;
            int s=pm.getCurrentThermalStatus();
            return s>=PowerManager.THERMAL_STATUS_NONE&&s<=PowerManager.THERMAL_STATUS_SHUTDOWN?s:null;
        } catch(RuntimeException unavailable){return null;}
    }
    private static String num(Integer x){return x==null?"null":x.toString();}
    /** Must NOT call on the UI/GL thread. The caller supplies exactly one
     * isolated worker and retains process-wide scene exclusion. No upload.
     */
    public static String runExplicit(Context context,NativeColdOwner.Profile profile){
        Objects.requireNonNull(context);Objects.requireNonNull(profile);
        if(Looper.myLooper()==Looper.getMainLooper())throw new IllegalStateException("cold owner benchmark must run on explicit worker");
        Context app=context.getApplicationContext();if(app==null)app=context;
        Integer before=thermal(app);
        if(before!=null && before>=PowerManager.THERMAL_STATUS_SEVERE)
            throw new IllegalStateException("device thermal status severe; benchmark not started");
        String raw=NativeColdOwner.runExplicit(profile);
        Integer after=thermal(app);
        String observation=before==null||after==null?"unavailable":before.equals(after)&&after<PowerManager.THERMAL_STATUS_SEVERE?"same_reported_status":"changed_or_severe";
        // A coarse framework thermal status, not temperature or guaranteed
        // thermal control. Even same status does not prove thermal stability.
        return "{\"local_only\":true,\"thermal_status_start\":"+num(before)+",\"thermal_status_end\":"+num(after)+
          ",\"thermal_observation\":\""+observation+"\",\"physical_temperature_celsius\":null,\"native_report\":"+raw+"}";
    }
}
