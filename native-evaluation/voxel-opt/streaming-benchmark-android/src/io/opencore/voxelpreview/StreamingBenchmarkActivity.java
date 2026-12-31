package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Color;
import android.opengl.GLSurfaceView;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.Choreographer;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.*;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;
import java.util.concurrent.atomic.AtomicBoolean;
import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** Explicit data-only read-only native replay. No game input, imports, saves or network. */
public final class StreamingBenchmarkActivity extends Activity {
    private final Handler main=new Handler(Looper.getMainLooper());
    private final CallbackPacer pacer=new CallbackPacer();
    private final Choreographer.FrameCallback pacingFrame=this::pace;
    private final AtomicBoolean terminalPosted=new AtomicBoolean();
    private final Runnable setupDeadline=this::checkSetupDeadline;
    private final Runnable runDeadline=this::checkDeadline;
    private BenchmarkLaunch.Lease lease;
    private BenchmarkSession session;
    private GLSurfaceView view;
    private TextView status;
    private Button stop,copy,back;
    private boolean opened,pacingActive,pacingPosted,surfaceRunning,releaseQueued,closeQueued,deadlinePosted,everFocus;
    private int callbackTarget,renderMode=-1;
    private volatile boolean resumed,destroyed;

    @Override public void onCreate(Bundle saved){
        super.onCreate(saved);lease=BenchmarkLaunch.claim();buildWaiting();
        if(lease==null){status.setText("测试方案授权已失效。请回启动器重新导入；不会自动恢复测试。");stop.setEnabled(false);return;}
        BenchmarkPlan.RuntimeTarget target=BenchmarkPlanDocuments.installed(this);
        if(target==null||!lease.plan.appVersion.equals(target.appVersion)||!lease.plan.nativeVariant.equals(target.nativeVariant)||lease.plan.nativeContract!=target.nativeContract){
            StreamingPreviewLaunch.GATE.finish(lease.entry);lease=null;status.setText("本机安装版本或原生目标与测试方案不符。未运行任何代码。");stop.setEnabled(false);return;
        }
        callbackTarget=PacingSettings.read(this);pacer.configure(callbackTarget);
        session=new BenchmarkSession(StreamingPreviewActivity.benchmarkApi(),lease.plan,target,SystemClock::elapsedRealtimeNanos);
        armSetupDeadline();
        try{StreamingPreviewLaunch.CPU.execute(()->{
            int code;try{System.loadLibrary("voxelpreview");code=session.openWorker();}
            catch(RuntimeException|LinkageError unavailable){session.cancel(BenchmarkRunner.Failure.NATIVE_STATUS);code=INTERNAL;}
            final int actual=code;main.post(()->{
                if(destroyed)return;
                if(actual!=OK||session.closing()){showTerminal();return;}
                opened=true;if(resumed)installScene();
            });
        });}catch(RuntimeException unavailable){session.cancel(BenchmarkRunner.Failure.NATIVE_STATUS);showTerminal();}
    }
    private int dp(float n){return Math.round(getResources().getDisplayMetrics().density*n);}
    private TextView text(String s,int sp){TextView t=new TextView(this);t.setText(s);t.setTextSize(sp);return t;}
    private Button button(String s){Button b=new Button(this);b.setAllCaps(false);b.setText(s);return b;}
    private LinearLayout panel(boolean overlay){
        LinearLayout p=new LinearLayout(this);p.setOrientation(LinearLayout.VERTICAL);p.setPadding(dp(12),dp(10),dp(12),dp(10));
        if(overlay)p.setBackgroundColor(0xb0000000);
        TextView title=text("原创区块 · 数据方案测试",16);if(overlay)title.setTextColor(Color.WHITE);p.addView(title);
        status=text("等待原生测试会话…",14);if(overlay)status.setTextColor(Color.WHITE);p.addView(status);
        TextView note=text("固定模拟 20ms 步长；不是呈现 FPS。失焦、暂停、尺寸变化、超时即终止。不写入存档、不联网。",12);if(overlay)note.setTextColor(Color.WHITE);p.addView(note);
        LinearLayout row=new LinearLayout(this);row.setOrientation(LinearLayout.HORIZONTAL);
        stop=button("停止");copy=button("复制报告 JSON");back=button("返回");copy.setEnabled(false);
        stop.setOnClickListener(v->cancelAndShow());copy.setOnClickListener(v->copyReport());back.setOnClickListener(v->{cancelAndShow();finish();});
        row.addView(stop);row.addView(copy);row.addView(back);p.addView(row);
        return p;
    }
    private void buildWaiting(){setContentView(panel(false));}
    private void installScene(){
        if(view!=null||!opened||session==null||session.closing()||!resumed||destroyed)return;
        try{getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        FrameLayout root=new FrameLayout(this);root.setBackgroundColor(Color.BLACK);
        view=new GLSurfaceView(this);view.setEGLContextClientVersion(3);view.setEGLConfigChooser(8,8,8,8,16,0);view.setPreserveEGLContextOnPause(false);
        // No gesture/game controls: imported bounded plan is the only scene input.
        session.foreground(hasWindowFocus());view.setRenderer(new Scene());surfaceRunning=true;applyMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        root.addView(view,new FrameLayout.LayoutParams(-1,-1));
        LinearLayout overlay=panel(true);
        overlay.setOnApplyWindowInsetsListener((v,insets)->{
            if(android.os.Build.VERSION.SDK_INT>=30){
                android.graphics.Insets safe=insets.getInsets(android.view.WindowInsets.Type.systemBars()|android.view.WindowInsets.Type.displayCutout());v.setPadding(dp(12)+safe.left,dp(10)+safe.top,dp(12)+safe.right,dp(10)+safe.bottom);
            }else v.setPadding(dp(12)+insets.getSystemWindowInsetLeft(),dp(10)+insets.getSystemWindowInsetTop(),dp(12)+insets.getSystemWindowInsetRight(),dp(10)+insets.getSystemWindowInsetBottom());
            return insets;
        });
        root.addView(overlay,new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.CENTER_HORIZONTAL));setContentView(root);
        root.requestApplyInsets();updatePacing();
        }catch(RuntimeException|LinkageError unavailable){session.cancel(BenchmarkRunner.Failure.START_PROOF);showTerminal();}
    }
    @Override protected void onResume(){super.onResume();resumed=true;
        if(session==null)return;
        if(session.closing()){showTerminal();return;}
        // One-use Activity, no benchmark resume after any actual pause.
        if(opened&&view==null)installScene();
        if(hasWindowFocus()){everFocus=true;session.foreground(true);updatePacing();}
    }
    @Override public void onWindowFocusChanged(boolean focus){
        super.onWindowFocusChanged(focus);if(session==null||destroyed)return;
        if(focus&&resumed&&!session.closing()){everFocus=true;session.foreground(true);updatePacing();}
        else if(!focus&&everFocus&&!session.closing()){session.cancel(BenchmarkRunner.Failure.INTERRUPTED);showTerminal();}
    }
    @Override protected void onPause(){
        resumed=false;getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if(session!=null){session.cancel(BenchmarkRunner.Failure.INTERRUPTED);stopTimersAndPacing();pauseSurfaceNow();scheduleClose();}
        super.onPause();
    }
    @Override protected void onDestroy(){
        destroyed=true;stopTimersAndPacing();
        if(session!=null){session.cancel(BenchmarkRunner.Failure.INTERRUPTED);pauseSurfaceNow();scheduleClose();}
        super.onDestroy();
    }
    @Override public void onBackPressed(){cancelAndShow();super.onBackPressed();}
    private void cancelAndShow(){if(session!=null){session.cancel(BenchmarkRunner.Failure.INTERRUPTED);showTerminal();}}
    private void postTerminal(){if(terminalPosted.compareAndSet(false,true))main.post(()->{if(!destroyed)showTerminal();});}
    private void stopTimersAndPacing(){main.removeCallbacks(setupDeadline);main.removeCallbacks(runDeadline);deadlinePosted=false;stopPacing();}
    private void showTerminal(){
        if(session==null||destroyed)return;
        if(!session.closing())return;
        stopTimersAndPacing();getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);if(view!=null)applyMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        BenchmarkRunner.Report report=session.runner.report();stop.setEnabled(false);copy.setEnabled(report!=null);
        if(report!=null)status.setText(report.valid?"测试已确认： "+report.verifiedSteps+" 步 / "+report.completedTicks+" 次原生回调；可手动复制报告。不是呈现 FPS。":"本次无效（"+report.reason.name()+"）；不提供有效性能成绩，仅可复制诊断。");
        else status.setText("测试已终止，等待原生状态确认。");
        if(view!=null&&surfaceRunning&&!releaseQueued){
            // Do not block the UI watchdog waiting for an in-flight native call. Stop new draws,
            // queue exact release, then pause on the main thread after GL callback finishes.
            releaseQueued=true;try{view.queueEvent(()->{session.releaseGl();main.post(()->{pauseSurfaceNow();scheduleClose();});});}
            catch(RuntimeException unavailable){pauseSurfaceNow();scheduleClose();}
        }else if(view==null||!surfaceRunning)scheduleClose();
    }
    private void pauseSurfaceNow(){
        if(view==null||!surfaceRunning||session==null)return;
        surfaceRunning=false;applyMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        if(!releaseQueued){releaseQueued=true;try{view.queueEvent(()->session.releaseGl());}catch(RuntimeException unavailable){}}
        // Proof of retirement only after actual pause returns (preserve=false).
        try{view.onPause();session.knownStopped();}catch(RuntimeException unavailable){}
    }
    private void scheduleClose(){
        if(closeQueued||session==null||lease==null||surfaceRunning)return;
        closeQueued=true;final BenchmarkSession exact=session;final StreamingEntryGate.Entry entry=lease.entry;
        try{StreamingPreviewLaunch.CPU.execute(()->{
            boolean closed=exact.closeWorker();if(closed)StreamingPreviewLaunch.GATE.finish(entry);
            main.post(()->{
                if(destroyed)return;
                if(!closed)status.append("\n原生会话未确认清理：不会再打开其他世界，可重启应用进程。");
                else status.append("\n原生会话已清理。");
            });
        });}catch(RuntimeException unavailable){if(!destroyed)status.append("\n原生清理调度未确认；其他世界保持锁定。");}
    }
    private void copyReport(){
        if(session==null)return;String json=BenchmarkReport.json(session.runner.report());if(json==null)return;
        ClipboardManager clipboard=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);
        if(clipboard==null){Toast.makeText(this,"剪贴板不可用",Toast.LENGTH_SHORT).show();return;}
        try{clipboard.setPrimaryClip(ClipData.newPlainText("OpenCore 数据方案报告",json));Toast.makeText(this,"已复制本地报告；应用未上传",Toast.LENGTH_SHORT).show();}
        catch(RuntimeException unavailable){Toast.makeText(this,"复制失败",Toast.LENGTH_SHORT).show();}
    }
    private void armSetupDeadline(){
        if(session==null||session.closing()||session.runner.state()!=BenchmarkRunner.Terminal.NEW)return;
        long remaining=session.setupDeadlineNs()-SystemClock.elapsedRealtimeNanos();
        main.postDelayed(setupDeadline,remaining<=0?0:Math.min(15_000,(remaining+999_999)/1_000_000));
    }
    private void checkSetupDeadline(){
        if(session==null||session.runner.state()!=BenchmarkRunner.Terminal.NEW)return;
        if(session.setupWatchdog(SystemClock.elapsedRealtimeNanos()))showTerminal();else armSetupDeadline();
    }
    private void checkDeadline(){
        deadlinePosted=false;if(session==null||destroyed||session.closing())return;
        if(session.watchdog(SystemClock.elapsedRealtimeNanos()))showTerminal();else armDeadline();
    }
    private void armDeadline(){
        if(deadlinePosted||session==null||destroyed||session.closing())return;
        long at=session.runner.deadlineNs();if(at<=0)return;
        main.removeCallbacks(setupDeadline);long remain=at-SystemClock.elapsedRealtimeNanos();
        deadlinePosted=true;main.postDelayed(runDeadline,remain<=0?0:Math.min(120_000,(remain+999_999)/1_000_000));
    }
    private void applyMode(int mode){
        if(view!=null&&renderMode!=mode&&(surfaceRunning||renderMode>=0)){
            try{view.setRenderMode(mode);renderMode=mode;}
            catch(RuntimeException unavailable){if(session!=null)session.cancel(BenchmarkRunner.Failure.INTERRUPTED);stopPacing();postTerminal();}
        }
    }
    private void updatePacing(){
        boolean active=view!=null&&surfaceRunning&&resumed&&!destroyed&&session!=null&&session.isForeground();
        if(view!=null)applyMode(active&&callbackTarget==0?GLSurfaceView.RENDERMODE_CONTINUOUSLY:GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        if(!active||session.closing()||callbackTarget==0){stopPacing();return;}
        if(!pacingActive){pacingActive=true;pacer.reset();postPacing();}
    }
    private void postPacing(){if(pacingActive&&!pacingPosted){pacingPosted=true;Choreographer.getInstance().postFrameCallback(pacingFrame);}}
    private void stopPacing(){pacingActive=false;if(pacingPosted){Choreographer.getInstance().removeFrameCallback(pacingFrame);pacingPosted=false;}pacer.reset();}
    private void pace(long t){pacingPosted=false;if(!pacingActive||!surfaceRunning||!resumed||destroyed)return;if(pacer.request(t))view.requestRender();postPacing();}
    private final class Scene implements GLSurfaceView.Renderer {
        private long lastProgress;
        @Override public void onSurfaceCreated(GL10 ignored,EGLConfig config){if(!session.createGl())postTerminal();}
        @Override public void onSurfaceChanged(GL10 ignored,int w,int h){if(!session.resize(w,h,callbackTarget))postTerminal();}
        @Override public void onDrawFrame(GL10 ignored){
            session.drawGl();if(session.closing()){postTerminal();return;}
            long now=SystemClock.elapsedRealtimeNanos();
            if(session.runner.state()==BenchmarkRunner.Terminal.RUNNING&&(lastProgress==0||now-lastProgress>=1_000_000_000L)){
                lastProgress=now;main.post(()->{if(!destroyed&&!session.closing()){
                    armDeadline();status.setText("原生测试："+session.runner.completedTicks()+"/"+lease.plan.totalTicks+"，已验证 "+session.runner.verifiedSteps()+"/"+lease.plan.size()+" 步；"+PacingSettings.describe(callbackTarget));
                }});
            }
        }
    }
}
