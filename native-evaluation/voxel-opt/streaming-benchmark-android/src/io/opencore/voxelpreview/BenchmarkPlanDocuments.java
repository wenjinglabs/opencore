package io.opencore.voxelpreview;

import android.content.Context;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import java.io.InputStream;
import java.util.concurrent.Executors;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.atomic.AtomicBoolean;

/** Worker-only local capability read; no URI/path/permission retained or reported. */
final class BenchmarkPlanDocuments {
    interface Callback {void result(BenchmarkPlan plan);}
    private static final ExecutorService WORKER=Executors.newSingleThreadExecutor();
    private static final AtomicBoolean BUSY=new AtomicBoolean();
    private BenchmarkPlanDocuments(){}
    static boolean busy(){return BUSY.get();}
    /** Trusted installed signed-package version and compiled renderer capability. Native status ABI checked at open/start. */
    static BenchmarkPlan.RuntimeTarget installed(Context ctx){
        try{
            String actual=ctx.getPackageManager().getPackageInfo(ctx.getPackageName(),0).versionName;
            return new BenchmarkPlan.RuntimeTarget(actual,BenchmarkPlan.NATIVE_VARIANT,BenchmarkPlan.NATIVE_CONTRACT);
        }catch(Exception unavailable){return null;}
    }
    static boolean read(Context context,Uri uri,BenchmarkPlan.RuntimeTarget target,Callback callback){
        if(context==null||uri==null||!"content".equals(uri.getScheme())||target==null||callback==null||!BUSY.compareAndSet(false,true))return false;
        Context app=context.getApplicationContext();
        java.lang.ref.WeakReference<Callback> recipient=new java.lang.ref.WeakReference<>(callback);
        try{WORKER.execute(()->{
            BenchmarkPlan parsed=null;
            try(InputStream in=app.getContentResolver().openInputStream(uri)){
                parsed=BenchmarkPlan.parse(BenchmarkPlanBytes.read(in),target);
            }catch(Exception unavailable){/* no path, raw data, provider or exception disclosed */}
            finally{BUSY.set(false);}
            final BenchmarkPlan result=parsed;
            new Handler(Looper.getMainLooper()).post(()->{Callback live=recipient.get();if(live!=null)live.result(result);});
        });return true;}catch(RuntimeException unavailable){BUSY.set(false);return false;}
    }
    static String example(BenchmarkPlan.RuntimeTarget target){
        if(target==null)return null;
        String json="{\n  \"schema_version\": 1,\n  \"app_version\": \""+target.appVersion+"\",\n  \"native_variant\": \""+target.nativeVariant+"\",\n  \"native_contract\": "+target.nativeContract+",\n  \"steps\": [\n    {\"action\": \"idle\", \"ticks\": 50},\n    {\"action\": \"walk\", \"ticks\": 20, \"strafe_percent\": 0, \"forward_percent\": 60},\n    {\"action\": \"look\", \"ticks\": 20, \"yaw_millirad\": 25, \"pitch_millirad\": 0},\n    {\"action\": \"teleport\", \"ticks\": 50, \"center_x\": 0, \"center_z\": 0, \"expect\": \"moved\"}\n  ]\n}";
        try{BenchmarkPlan.parse(json.getBytes(java.nio.charset.StandardCharsets.US_ASCII),target);return json;}catch(BenchmarkPlan.Invalid unavailable){return null;}
    }
}
