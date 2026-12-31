package io.opencore.voxelpreview;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.Application;
import android.app.ApplicationExitInfo;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.util.AtomicFile;
import android.net.Uri;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.IOException;
import java.security.SecureRandom;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Local best-effort process exit evidence, asynchronously serviced; no frame hook, logs or telemetry. */
public final class VoxelApplication extends Application implements Application.ActivityLifecycleCallbacks {
    private final ExecutorService io=Executors.newSingleThreadExecutor();
    // Lazy separate document worker: a slow user-selected provider cannot hold the exit-marker FIFO.
    private final ExecutorService worldDocuments=Executors.newSingleThreadExecutor();
    private final Handler main=new Handler(Looper.getMainLooper());
    private AtomicFile marker, latest;
    private int started;
    interface ReportCallback {void received(ExitPolicy.Report report, boolean readFailed);}
    interface Done {void received(boolean okay);}

    @Override public void onCreate() {
        super.onCreate();
        marker=new AtomicFile(new File(getNoBackupFilesDir(),"voxel-exit-marker.v1"));
        latest=new AtomicFile(new File(getNoBackupFilesDir(),"voxel-exit-report.v1"));
        // FIFO: recover the previous process before the first current-visit marker.
        io.execute(this::recover);
        registerActivityLifecycleCallbacks(this);
    }
    private static byte[] read(AtomicFile f)throws IOException {
        try(FileInputStream in=f.openRead();ByteArrayOutputStream out=new ByteArrayOutputStream()){
            byte[] buf=new byte[256];int n;
            while((n=in.read(buf))!=-1){
                if(out.size()+n>ExitPolicy.MAX_RECORD_BYTES)throw new IOException("oversize exit record");
                out.write(buf,0,n);
            }
            return out.toByteArray();
        }
    }
    private static void write(AtomicFile f,byte[] data)throws IOException {
        if(data.length>ExitPolicy.MAX_RECORD_BYTES)throw new IOException("oversize exit record");
        FileOutputStream stream=null;
        try{
            stream=f.startWrite();stream.write(data);f.finishWrite(stream);stream=null;
            if(!java.util.Arrays.equals(data,read(f)))throw new IOException("exit record write unverified");
        }catch(IOException|RuntimeException e){if(stream!=null)f.failWrite(stream);throw e;}
    }
    private void recover() {
        try {
            ExitPolicy.Marker old;
            try{old=ExitPolicy.decodeMarker(read(marker));}
            catch(java.io.FileNotFoundException absent){return;}
            catch(IOException corrupt){marker.delete();return;}
            long now=System.currentTimeMillis();
            List<ExitPolicy.Sample> matches=null;boolean failed=false;
            if(Build.VERSION.SDK_INT>=30 && old.token!=null && !ExitPolicy.expired(old.startedMs,now) && now>=old.startedMs){
                try{matches=Api30.history(this,old.pid);}
                catch(RuntimeException|LinkageError unavailable){failed=true;}
            }
            ExitPolicy.Report report=ExitPolicy.classify(old,matches,now,Build.VERSION.SDK_INT,failed);
            if(report!=null)write(latest,ExitPolicy.encodeReport(report));
            // Delete only after successful report persistence (or expiry).
            marker.delete();
        }catch(IOException|RuntimeException ignored){
            // Best effort only, never abort app startup. New foreground may supersede lost evidence.
        }finally {
            try{readLatest();}catch(IOException|RuntimeException ignored){}
        }
    }
    private void beginVisit(long began) {
        try{
            byte[] token=null;
            if(Build.VERSION.SDK_INT>=30){
                try{
                    byte[] candidate=new byte[ExitPolicy.TOKEN_BYTES];
                    new SecureRandom().nextBytes(candidate);
                    Api30.setToken(this,candidate);token=candidate;
                }catch(RuntimeException|LinkageError unavailable){/* API unavailable: marker-only evidence. */}
            }
            write(marker,ExitPolicy.encodeMarker(new ExitPolicy.Marker(Process.myPid(),Application.getProcessName(),began,token)));
        }catch(IOException|RuntimeException ignored){/* Diagnostics never block gameplay or claim success. */}
    }
    private void endVisit(){try{marker.delete();}catch(RuntimeException ignored){}}
    private ExitPolicy.Report readLatest()throws IOException {
        final ExitPolicy.Report report;
        try{report=ExitPolicy.decodeReport(read(latest));}
        catch(java.io.FileNotFoundException absent){return null;}
        catch(IOException bad){latest.delete();throw bad;}
        long now=System.currentTimeMillis();
        if(now<report.recordedMs||ExitPolicy.expired(report.recordedMs,now)){latest.delete();return null;}
        return report;
    }
    void requestLatest(ReportCallback callback) {
        io.execute(() -> {
            try{
                ExitPolicy.Report report=readLatest();
                main.post(() -> callback.received(report,false));
            }catch(IOException|RuntimeException bad){main.post(() -> callback.received(null,true));}
        });
    }
    void clearLatest(Done callback){
        io.execute(() -> {
            boolean okay;
            try{
                latest.delete();
                File base=latest.getBaseFile();
                okay=!base.exists()&&!new File(base.getPath()+".bak").exists()&&!new File(base.getPath()+".new").exists();
            }
            catch(RuntimeException bad){okay=false;}
            final boolean result=okay;main.post(() -> callback.received(result));
        });
    }
    // One isolated, manually requested MCSR inspection at a time, with no backlog.
    private final ExecutorService typedInspector=Executors.newSingleThreadExecutor();
    private final java.util.concurrent.atomic.AtomicBoolean typedBusy=new java.util.concurrent.atomic.AtomicBoolean();
    interface TypedInspection {void received(TypedSectionInspector.Result result);}
    boolean inspectTypedSectionDocument(Uri uri,TypedInspection callback){
        if(!typedBusy.compareAndSet(false,true))return false;
        typedInspector.execute(() -> {
            TypedSectionInspector.Result result;
            try(java.io.InputStream in=getContentResolver().openInputStream(uri)){
                byte[] bytes=WorldBackup.boundedRead(in,TypedSectionInspector.FILE_BYTES);
                if(bytes.length!=TypedSectionInspector.FILE_BYTES)result=TypedSectionInspector.Result.message("文件必须是恰好 4120 字节的 MCSR v1 侧车。未调用原生检查。");
                else {
                    try{result=TypedSectionInspector.inspectForPreview(bytes);}
                    catch(IOException|RuntimeException|LinkageError bad){result=TypedSectionInspector.Result.message("原生检查未返回通过一致性校验的结果。未显示网格或存储成绩，也未修改世界。");}
                }
            }catch(WorldBackup.Invalid oversized){result=TypedSectionInspector.Result.message("所选文件超过 MCSR v1 的 4120 字节限制。未调用原生检查。");}
            catch(IOException|RuntimeException bad){result=TypedSectionInspector.Result.message("无法读取所选文件。没有导入或修改世界。");}
            finally{typedBusy.set(false);}
            final TypedSectionInspector.Result response=result;main.post(() -> callback.received(response));
        });
        return true;
    }

    // ATIS shares the existing one-read MCSR worker and exact budget.
    // Cancellation revokes publication and future reads, never releases a
    // claimed or blocked provider/decoder before its actual completion.
    interface AtisRead {void received(AtisInspection.Result result);}
    boolean typedInspectionBusy(){return typedBusy.get();}
    boolean inspectAtisDocument(Uri uri,AtisInspectionGate gate,AtisInspectionGate.Ticket t,AtisRead callback){
        if(uri==null||!"content".equals(uri.getScheme())||gate==null||t==null||callback==null||!typedBusy.compareAndSet(false,true))return false;
        // Arbitration also covers execute throwing after enqueue. If the
        // callback already took the reservation, its actual finally owns it.
        java.util.concurrent.atomic.AtomicBoolean available=new java.util.concurrent.atomic.AtomicBoolean(true);
        try{typedInspector.execute(()->{
            if(!available.compareAndSet(true,false))return;
            AtisInspection.Result result=AtisInspection.Result.failure(AtisInspection.Kind.CANCELED);
            try{
                if(gate.claim(t)&&gate.allowed(t)){
                    final byte[] bytes;
                    try(java.io.InputStream in=getContentResolver().openInputStream(uri)){
                        bytes=AtisInspection.readBounded(in,()->gate.allowed(t));
                    }
                    if(gate.authorizeDecode(t))result=AtisInspection.inspect(bytes);
                }
            }catch(AtisInspection.ReadFailure refused){result=AtisInspection.Result.failure(refused.kind);}
            catch(IOException|RuntimeException unavailable){result=AtisInspection.Result.failure(AtisInspection.Kind.READ);}
            catch(LinkageError unavailable){result=AtisInspection.Result.failure(AtisInspection.Kind.UNAVAILABLE);}
            finally{try{gate.complete(t);}finally{typedBusy.set(false);}}
            final AtisInspection.Result answer=result;main.post(()->callback.received(answer));
        });return true;}catch(RuntimeException unavailable){
            if(available.compareAndSet(true,false)){typedBusy.set(false);return false;}
            return true; // already claimed; completion is sole authority
        }
    }

    // One explicit NMOD1 declaration check/sample export at a time, separate from exit/save/typed workers.
    private final ExecutorService modDocuments=Executors.newSingleThreadExecutor();
    private final java.util.concurrent.atomic.AtomicBoolean modBusy=new java.util.concurrent.atomic.AtomicBoolean();
    interface NativeModRead {void received(String text);}
    boolean nativeModDocumentBusy(){return modBusy.get();}
    boolean inspectNativeModDocument(Uri uri,NativeModRead callback){
        if(!modBusy.compareAndSet(false,true))return false;
        modDocuments.execute(() -> {
            String message;
            try(java.io.InputStream in=getContentResolver().openInputStream(uri)){
                byte[] bytes=WorldBackup.boundedRead(in,NativeModInspector.MAX_INPUT);
                if(bytes.length==0)message="空文件不是 NMOD1 声明。未调用原生检查。";
                else {
                    try{message=NativeModInspector.inspect(bytes);}
                    catch(IOException|RuntimeException|LinkageError invalid){message="原生声明检查未返回通过一致性校验的结果。未显示统计或指纹，未安装任何模组。";}
                }
            }catch(WorldBackup.Invalid oversized){message="所选文件超过 64 KiB 的 NMOD1 输入限制。未调用原生检查。";}
            catch(IOException|RuntimeException unavailable){message="无法读取所选文件。未运行或修改任何游戏内容。";}
            finally{modBusy.set(false);}
            final String result=message;main.post(() -> callback.received(result));
        });
        return true;
    }
    boolean exportNativeModSample(Uri uri,Done callback){
        if(!modBusy.compareAndSet(false,true))return false;
        modDocuments.execute(() -> {
            boolean okay=false;
            try{
                byte[] sample=NativeModInspector.sampleBytes();
                if(sample.length==0||sample.length>NativeModInspector.MAX_INPUT)throw new IOException("sample size");
                try(OutputStream out=getContentResolver().openOutputStream(uri,"wt")){
                    if(out==null)throw new IOException("export not available");
                    out.write(sample);okay=true;
                }
            }catch(IOException|RuntimeException unavailable){okay=false;}
            finally{modBusy.set(false);}
            final boolean result=okay;main.post(() -> callback.received(result));
        });
        return true;
    }

    // One process-wide typed slot worker. Native store is the authority for exact occupancy and durable creation.
    private final ExecutorService slotWorker=Executors.newSingleThreadExecutor();
    private final java.util.concurrent.atomic.AtomicBoolean slotBusy=new java.util.concurrent.atomic.AtomicBoolean();
    interface SlotList {void received(WorldSlotContract.ListResult list);}
    interface SlotResult {void received(int status);}
    boolean readSlotList(SlotList callback){
        if(!slotBusy.compareAndSet(false,true))return false;
        slotWorker.execute(() -> {
            WorldSlotContract.ListResult result=null;
            try{
                boolean copy=false;
                try{WorldBackup.Committed old=WorldBackup.readCommitted(getFilesDir());copy=old!=null&&old.info!=null;}
                catch(IOException|RuntimeException invalid){/* invalid source is never copy-eligible */}
                System.loadLibrary("voxelpreview");
                String dir=getFilesDir().getAbsolutePath();int[] typed=null;int finite=FiniteDemoContract.UNAVAILABLE;
                try{typed=LauncherActivity.nativeListTypedSlots(dir);}catch(RuntimeException|LinkageError unavailable){}
                try{finite=LauncherActivity.nativeFiniteStatus(dir);}catch(RuntimeException|LinkageError unavailable){}
                result=WorldSlotContract.combinedList(typed,copy,finite);
            }catch(RuntimeException|LinkageError unavailable){}
            finally{slotBusy.set(false);}
            final WorldSlotContract.ListResult list=result;main.post(() -> callback.received(list));
        });return true;
    }
    boolean createTypedWorld(int slot,boolean copy,SlotResult callback){
        if((!WorldSlotGate.typedSlot(slot)&&(slot!=FiniteDemoContract.SLOT||copy))||!slotBusy.compareAndSet(false,true))return false;
        slotWorker.execute(() -> {
            int status=WorldSlotContract.INTERNAL;
            try{
                System.loadLibrary("voxelpreview");
                String dir=getFilesDir().getAbsolutePath();
                if(slot==FiniteDemoContract.SLOT){
                    status=LauncherActivity.nativeCreateFiniteDemo(dir,new SecureRandom().nextInt());
                }else if(copy){
                    // Recheck committed source on the worker after explicit confirmation. Never read live/native VXL here.
                    WorldBackup.Committed old=null;boolean readOkay=false;
                    try{old=WorldBackup.readCommitted(getFilesDir());readOkay=true;}
                    catch(IOException|RuntimeException invalid){status=WorldSlotContract.INCOMPATIBLE;}
                    if(readOkay)status=old==null?WorldSlotContract.MISSING:old.info==null?WorldSlotContract.INCOMPATIBLE:
                        LauncherActivity.nativeCopyLegacySlot(dir,slot,old.bytes);
                }else status=LauncherActivity.nativeCreateTypedSlot(dir,slot,new SecureRandom().nextInt());
            }catch(RuntimeException|LinkageError unavailable){status=WorldSlotContract.IO;}
            finally{slotBusy.set(false);}
            final int result=status;main.post(() -> callback.received(result));
        });return true;
    }

    interface WorldRead {void received(WorldBackup.Committed committed,String error);}
    interface WorldInspection {void received(WorldBackup.Info info,String error);}
    void readCommittedWorld(WorldRead callback){
        worldDocuments.execute(() -> {
            try{
                WorldBackup.Committed data=WorldBackup.readCommitted(getFilesDir());
                main.post(() -> callback.received(data,null));
            }catch(WorldBackup.Invalid bad){main.post(() -> callback.received(null,bad.code));}
            catch(IOException|RuntimeException bad){main.post(() -> callback.received(null,"read"));}
        });
    }
    void inspectWorldDocument(Uri uri,WorldInspection callback){
        worldDocuments.execute(() -> {
            try(java.io.InputStream in=getContentResolver().openInputStream(uri)){
                WorldBackup.Info info=WorldBackup.inspect(WorldBackup.boundedRead(in,WorldBackup.VXL_BYTES));
                main.post(() -> callback.received(info,null));
            }catch(WorldBackup.Invalid bad){main.post(() -> callback.received(null,bad.code));}
            catch(IOException|RuntimeException bad){main.post(() -> callback.received(null,"read"));}
        });
    }
    void exportWorldDocument(Uri uri,byte[] bytes,boolean validVxl,Done callback){
        worldDocuments.execute(() -> {
            boolean okay=false;
            try{
                if(bytes==null||bytes.length>WorldBackup.MAX_RAW_BYTES)throw new IOException("export size");
                if(validVxl)WorldBackup.inspect(bytes);
                try(OutputStream out=getContentResolver().openOutputStream(uri,"wt")){
                    if(out==null)throw new IOException("export not available");
                    out.write(bytes);okay=true;
                }
            }catch(IOException|RuntimeException bad){okay=false;}
            final boolean result=okay;main.post(() -> callback.received(result));
        });
    }

    // Process-wide sustained measurement ownership, one optional sparse resource worker.
    // No device API may run on the GL callback or main thread; no network or persistent telemetry.
    final SustainedRunGate sustainedGate=new SustainedRunGate();
    private final ResourceWindow sustainedResources=new ResourceWindow();
    private final ExecutorService sustainedResourceWorker=Executors.newSingleThreadExecutor();
    boolean beginSustainedResources(Object identity,long start,long end,boolean optIn){
        return sustainedResources.begin(identity,start,end,optIn);
    }
    void cancelSustainedResources(Object identity){sustainedResources.close(identity,false,-1);}
    void requestSustainedResources(SustainedRunGate.Token token){
        Object identity=sustainedGate.resourceIdentity(token);if(identity==null)return;
        final ResourceWindow.Ticket ticket=sustainedResources.request(identity,android.os.SystemClock.elapsedRealtimeNanos());
        if(ticket==null)return;
        try{sustainedResourceWorker.execute(() -> {
            int thermal=-1;long pss=-1;
            try{
                long now=android.os.SystemClock.elapsedRealtimeNanos();
                if(sustainedGate.resourceAllowed(token)&&sustainedResources.shouldRead(ticket,now)){
                    try{
                        android.os.PowerManager pm=(android.os.PowerManager)getSystemService(POWER_SERVICE);
                        if(pm!=null)thermal=pm.getCurrentThermalStatus();
                    }catch(RuntimeException|LinkageError unavailable){}
                    if(sustainedGate.resourceAllowed(token)&&sustainedResources.shouldRead(ticket,android.os.SystemClock.elapsedRealtimeNanos())){
                        try{pss=android.os.Debug.getPss();}catch(RuntimeException|LinkageError unavailable){}
                    }
                }
            }finally{sustainedResources.complete(ticket,android.os.SystemClock.elapsedRealtimeNanos(),thermal,pss);}
        });}catch(RuntimeException unavailable){sustainedResources.complete(ticket,android.os.SystemClock.elapsedRealtimeNanos(),-1,-1);}
    }
    boolean finishSustained(SustainedRunGate.Token token,SustainedTiming.Result reserved){
        if(reserved==null)return false;
        ResourceWindow.Summary resources=sustainedResources.close(reserved.runIdentity,reserved.valid,reserved.endNs);
        return sustainedGate.publish(token,reserved,resources);
    }
    void abandonSustained(Object owner){abandonSustained(sustainedGate.owned(owner));}
    void abandonSustained(SustainedRunGate.Token token){
        SustainedTiming.Result invalid=sustainedGate.reserveAbandon(token,android.os.SystemClock.elapsedRealtimeNanos());
        if(token!=null&&invalid!=null)finishSustained(token,invalid);
    }

    // Manual sustained report documents: at most one pending provider write; a slow provider
    // cannot accumulate queued reports or hold the exit-marker / sparse measurement worker.
    private final ExecutorService sustainedDocuments=Executors.newSingleThreadExecutor();
    private final java.util.concurrent.atomic.AtomicBoolean sustainedDocumentBusy=new java.util.concurrent.atomic.AtomicBoolean();
    boolean sustainedDocumentBusy(){return sustainedDocumentBusy.get();}
    boolean exportSustained(Uri uri,String json,Done callback){
        if(uri==null||json==null||json.isEmpty()||json.length()>8192||!sustainedDocumentBusy.compareAndSet(false,true))return false;
        try{sustainedDocuments.execute(()->{
            boolean okay=false;
            try{
                byte[] bytes=json.getBytes(StandardCharsets.UTF_8);if(bytes.length>8192)throw new IOException("size");
                try(OutputStream out=getContentResolver().openOutputStream(uri,"wt")){
                    if(out==null)throw new IOException("export unavailable");out.write(bytes);okay=true;
                }
            }catch(IOException|RuntimeException unavailable){okay=false;}
            finally{sustainedDocumentBusy.set(false);}
            final boolean result=okay;main.post(()->callback.received(result));
        });return true;}catch(RuntimeException unavailable){sustainedDocumentBusy.set(false);return false;}
    }

    static final int MAX_PERF_REPORT_BYTES=16*1024;
    interface PerformancePrepared {void received(String json);}
    void preparePerformance(java.util.concurrent.Callable<String> factory,PerformancePrepared callback){
        io.execute(() -> {
            String result;
            try{
                result=factory.call();
                if(result==null||result.getBytes(StandardCharsets.UTF_8).length>MAX_PERF_REPORT_BYTES)result=null;
            }catch(Exception|LinkageError bad){result=null;}
            final String json=result;
            main.post(() -> callback.received(json));
        });
    }
    void exportLatest(Uri uri,String validatedJson,Done callback){
        export(uri,validatedJson,ExitPolicy.MAX_RECORD_BYTES,callback);
    }
    void exportPerformance(Uri uri,String validatedJson,Done callback){
        export(uri,validatedJson,MAX_PERF_REPORT_BYTES,callback);
    }
    private void export(Uri uri,String validatedJson,int maxBytes,Done callback) {
        // Invoked only following manual ACTION_CREATE_DOCUMENT; no direct network or file permissions.
        io.execute(() -> {
            boolean okay=false;
            try{
                byte[] data=validatedJson.getBytes(StandardCharsets.UTF_8);
                if(data.length==0||data.length>maxBytes)throw new IOException("export size");
                try(OutputStream out=getContentResolver().openOutputStream(uri,"wt")){
                    if(out==null)throw new IOException("export not available");
                    out.write(data);okay=true;
                }
            }catch(IOException|RuntimeException bad){okay=false;}
            final boolean result=okay;main.post(() -> callback.received(result));
        });
    }
    @Override public void onActivityStarted(Activity activity){
        if(started++==0){final long began=System.currentTimeMillis();io.execute(() -> beginVisit(began));}
    }
    @Override public void onActivityStopped(Activity activity){
        if(started>0 && --started==0)io.execute(this::endVisit);
    }
    @Override public void onActivityCreated(Activity activity,Bundle state){}
    @Override public void onActivityResumed(Activity activity){}
    @Override public void onActivityPaused(Activity activity){}
    @Override public void onActivitySaveInstanceState(Activity activity,Bundle state){}
    @Override public void onActivityDestroyed(Activity activity){}

    // Isolate API30 types/methods; Android 29 uses marker-only reporting.
    private static final class Api30 {
        private static ActivityManager manager(Application app) {
            ActivityManager service=(ActivityManager)app.getSystemService(ACTIVITY_SERVICE);
            if(service==null)throw new IllegalStateException("ActivityManager unavailable");
            return service;
        }
        static void setToken(Application app,byte[] token){manager(app).setProcessStateSummary(token);}
        static List<ExitPolicy.Sample> history(Application app,int pid) {
            List<ApplicationExitInfo> history=manager(app).getHistoricalProcessExitReasons(app.getPackageName(),pid,8);
            if(history==null)return null;
            List<ExitPolicy.Sample> samples=new ArrayList<>();
            for(ApplicationExitInfo exit:history){
                if(exit!=null)samples.add(new ExitPolicy.Sample(exit.getPid(),exit.getProcessName(),
                    exit.getTimestamp(),exit.getProcessStateSummary(),exit.getReason()));
            }
            return samples;
        }
    }
}
