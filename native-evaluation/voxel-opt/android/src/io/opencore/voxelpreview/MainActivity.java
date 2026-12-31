package io.opencore.voxelpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Debug;
import android.os.PowerManager;
import android.text.InputFilter;
import android.text.InputType;
import android.widget.EditText;
import android.widget.CheckBox;
import android.widget.ScrollView;
import org.json.JSONObject;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.opengl.GLSurfaceView;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.AtomicFile;
import android.view.Gravity;
import android.view.Choreographer;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;

import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/** Android lifecycle/input/storage only. Rust owns world, player, raycast, editing and GLES rendering. */
public final class MainActivity extends Activity {
    static native boolean nativeSurfaceCreated();
    static native void nativeResize(int w, int h);
    static native int nativeFrame(float dt, float strafe, float forward, float lookX, float lookY, int actions);
    static native byte[] nativeSave();
    static native boolean nativeLoad(byte[] bytes);
    static native long[] nativeStats();
    static native boolean nativeSetPacked(boolean enabled);
    static native boolean nativeSetMaterial(int id);
    static native int nativeGetMaterial();

    private static final int EXIT_EXPORT = 184, PERF_EXPORT = 185, WORLD_EXPORT=189, WORLD_INSPECT=190;
    private static String pendingExitExport = "", pendingPerfExport = "";
    // Main-thread document state survives Activity recreation; never persisted or auto uploaded.
    private static final WorldDocumentGate WORLD_DOCUMENT=new WorldDocumentGate();
    private boolean backupPreparing, inspectingWorld;
    private String pendingWorldInspection;
    private static final int MAX_FEEDBACK = 1000;
    private static final java.util.concurrent.atomic.AtomicLong LAST_TIMING_UI_NS =
        new java.util.concurrent.atomic.AtomicLong();
    private final java.util.concurrent.atomic.AtomicLong timingEpoch =
        new java.util.concurrent.atomic.AtomicLong();
    private volatile boolean timingActive;
    // Main-thread snapshot; overwritten at a bounded cadence after valid GL work.
    private FrameTiming.Snapshot latestTiming;
    private long latestTimingEpoch;
    private static final int MAX_SAVE = 64 * 1024;
    // Rust world persists across EGL context/Activity recreation in one process.
    private static final java.util.concurrent.atomic.AtomicBoolean STARTUP_LOAD =
        new java.util.concurrent.atomic.AtomicBoolean(false);
    private static volatile boolean autoSaveBlocked;
    private static volatile boolean packedOptIn;
    private static final java.util.concurrent.atomic.AtomicLong LAST_STATS_NS =
        new java.util.concurrent.atomic.AtomicLong(0L);
    private static final int MOVE_LEFT = 1, MOVE_RIGHT = 2, MOVE_FORWARD = 4, MOVE_BACK = 8;
    private static final int ACTION_REMOVE = 1, ACTION_PLACE = 2, ACTION_JUMP = 4;
    private final Input input = new Input();
    private GameView view;
    private GameRenderer renderer;
    private TextView status, diagnostics, timingLabel;
    private Button save, load, packedToggle, placeAction;
    private TextView materialLabel;
    private final Button[] materialSwatches=new Button[CreativeMaterials.LAST+1];
    private final CreativeMaterials.Gate materialGate=new CreativeMaterials.Gate();
    private int materialSelected, materialRequested;
    private boolean materialHostReady, materialPending;
    private String materialNotice="等待原生同步";
    private boolean packedUi, switchPending, preparingPerformance;
    private boolean resumed;
    private volatile boolean destroyed;
    private volatile int callbackTarget;
    private final CallbackPacer pacer=new CallbackPacer();
    private final Choreographer.FrameCallback pacingFrame=this::onPacingFrame;
    private boolean pacingActive,pacingPosted;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);
        root.setMotionEventSplittingEnabled(true);
        root.setOnApplyWindowInsetsListener((v,insets) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets safe = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                v.setPadding(safe.left,safe.top,safe.right,safe.bottom);
            } else {
                v.setPadding(insets.getSystemWindowInsetLeft(),insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());
            }
            return insets;
        });

        view = new GameView(this);
        view.setEGLContextClientVersion(3);
        view.setEGLConfigChooser(8,8,8,8,16,0);
        view.setPreserveEGLContextOnPause(true);
        renderer = new GameRenderer(getFilesDir());
        callbackTarget=PacingSettings.read(this);
        pacer.configure(callbackTarget);
        view.setRenderer(renderer);
        view.setRenderMode(callbackTarget==0?GLSurfaceView.RENDERMODE_CONTINUOUSLY:GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        root.addView(view,new FrameLayout.LayoutParams(-1,-1));

        // Reticle overlays the view without intercepting touch.
        TextView crosshair = new TextView(this);
        crosshair.setText("+");
        crosshair.setTextColor(Color.WHITE);
        crosshair.setTextSize(28);
        crosshair.setTypeface(Typeface.MONOSPACE,Typeface.BOLD);
        crosshair.setGravity(Gravity.CENTER);
        crosshair.setShadowLayer(dp(2),1,1,Color.BLACK);
        crosshair.setClickable(false);
        crosshair.setFocusable(false);
        root.addView(crosshair,new FrameLayout.LayoutParams(dp(48),dp(48),Gravity.CENTER));

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.VERTICAL);
        top.setPadding(dp(8),dp(3),dp(8),dp(3));
        top.setBackgroundColor(0xA0000000);
        TextView title = new TextView(this);
        title.setTextColor(Color.WHITE);
        title.setTypeface(Typeface.DEFAULT,Typeface.BOLD);
        String appVersion;
        try{appVersion=getPackageManager().getPackageInfo(getPackageName(),0).versionName;}
        catch(android.content.pm.PackageManager.NameNotFoundException unknown){appVersion=null;}
        title.setText("OpenCore · Rust 体素世界预览"+(appVersion==null?"":" "+appVersion));
        title.setTextSize(14);
        top.addView(title);
        status = new TextView(this);
        status.setTextColor(Color.WHITE);
        status.setTextSize(12);
        status.setText("初始化 OpenGL ES 3 与原生世界…");
        top.addView(status);
        diagnostics = new TextView(this);
        diagnostics.setTextColor(Color.WHITE);
        diagnostics.setTextSize(12);
        diagnostics.setText("网格本地诊断：等待有效帧");
        top.addView(diagnostics);
        timingLabel=new TextView(this);
        timingLabel.setTextColor(Color.WHITE);timingLabel.setTextSize(11);
        timingLabel.setText("帧回调诊断：等待前台采样");
        top.addView(timingLabel);
        FrameLayout.LayoutParams header = new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.LEFT);
        header.setMargins(dp(8),dp(8),dp(8),0);
        root.addView(top,header);

        LinearLayout rightTop = new LinearLayout(this);
        rightTop.setOrientation(LinearLayout.VERTICAL);
        LinearLayout files = row();
        save = smallButton("保存");
        load = smallButton("读取");
        save.setEnabled(false); load.setEnabled(false);
        files.addView(save); files.addView(load);
        Button menu=smallButton("菜单");
        menu.setOnClickListener(v -> {
            if(!resumed)return;
            startActivity(new Intent(this,LauncherActivity.class));finish();
        });
        files.addView(menu);
        save.setOnClickListener(v -> { if (resumed) view.queueEvent(() -> renderer.save(true)); });
        load.setOnClickListener(v -> { if (resumed) {
            input.clear();
            view.queueEvent(() -> renderer.load(true));
        }});
        FrameLayout.LayoutParams filePos = new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.RIGHT);
        filePos.setMargins(dp(8),dp(8),dp(8),0);
        rightTop.addView(files);
        packedToggle=smallButton("实验紧凑网格：关闭");
        packedToggle.setEnabled(false);
        LinearLayout worldTools=row();
        worldTools.addView(packedToggle);
        Button worldBackup=smallButton("世界备份");
        worldBackup.setOnClickListener(v -> showWorldBackup());
        worldTools.addView(worldBackup);
        rightTop.addView(worldTools);
        packedToggle.setOnClickListener(v -> {
            if(!resumed || switchPending) return;
            if(packedUi) requestPacked(false);
            else new android.app.AlertDialog.Builder(this)
                .setTitle("开启实验紧凑网格？")
                .setMessage("该路径与原始路径共享同一世界和存档。云端对照出现极少数单像素边缘差异，尚未完成手机真机验证。可随时关闭，恢复原始路径。")
                .setNegativeButton("取消",null)
                .setPositiveButton("开启实验",(d,w) -> requestPacked(true)).show();
        });
        LinearLayout reports=row();
        Button exitReport=smallButton("退出诊断");
        exitReport.setOnClickListener(v -> showExitReport());
        reports.addView(exitReport);
        Button perfReport=smallButton("性能报告");
        perfReport.setOnClickListener(v -> showPerformanceReport());
        reports.addView(perfReport);
        rightTop.addView(reports);
        root.addView(rightTop,filePos);

        // Movement buttons use hold/release states and support concurrent aim drag.
        LinearLayout dpad = new LinearLayout(this);
        dpad.setOrientation(LinearLayout.VERTICAL);
        dpad.setGravity(Gravity.CENTER_HORIZONTAL);
        dpad.addView(movement("前进",MOVE_FORWARD));
        LinearLayout lr=row();
        lr.addView(movement("左移",MOVE_LEFT)); lr.addView(movement("右移",MOVE_RIGHT));
        dpad.addView(lr);
        dpad.addView(movement("后退",MOVE_BACK));
        FrameLayout.LayoutParams dpPos = new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.LEFT);
        dpPos.setMargins(dp(10),0,0,dp(10));
        root.addView(dpad,dpPos);

        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.VERTICAL);
        TextView hint = new TextView(this);
        hint.setTextColor(Color.WHITE);
        hint.setTextSize(12);
        hint.setShadowLayer(dp(2),1,1,Color.BLACK);
        hint.setText("拖动空白画面转向\n用十字准星进行编辑");
        actions.addView(hint);
        actions.addView(action("跳跃",ACTION_JUMP));
        actions.addView(action("移除方块",ACTION_REMOVE));
        placeAction=action("放置方块",ACTION_PLACE);
        actions.addView(placeAction);
        FrameLayout.LayoutParams actionPos = new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT);
        actionPos.setMargins(0,0,dp(10),dp(10));
        root.addView(actions,actionPos);

        LinearLayout palette=new LinearLayout(this);
        palette.setOrientation(LinearLayout.VERTICAL);palette.setGravity(Gravity.CENTER_HORIZONTAL);
        palette.setPadding(dp(3),dp(2),dp(3),dp(2));palette.setBackgroundColor(0xA0000000);
        materialLabel=new TextView(this);materialLabel.setTextColor(Color.WHITE);
        materialLabel.setTextSize(12);materialLabel.setGravity(Gravity.CENTER);
        materialLabel.setOnClickListener(v -> {if(resumed&&!materialPending)requestMaterialSync();});
        palette.addView(materialLabel,new LinearLayout.LayoutParams(-2,-2));
        for(int start=1;start<=CreativeMaterials.LAST;start+=3){
            LinearLayout swatches=row();
            for(int id=start;id<start+3;id++){
                final int chosen=id;
                Button swatch=new Button(this);
                swatch.setAllCaps(false);swatch.setTextSize(11);swatch.setPadding(0,0,0,0);
                swatch.setMinWidth(0);swatch.setMinimumWidth(0);swatch.setMinHeight(0);swatch.setMinimumHeight(0);
                swatch.setOnClickListener(v -> chooseMaterial(chosen));
                LinearLayout.LayoutParams cell=new LinearLayout.LayoutParams(dp(52),dp(42));
                cell.setMargins(dp(1),dp(1),dp(1),dp(1));swatches.addView(swatch,cell);
                materialSwatches[id]=swatch;
            }
            palette.addView(swatches);
        }
        FrameLayout.LayoutParams palettePos=new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
        palettePos.setMargins(0,0,0,dp(5));root.addView(palette,palettePos);
        renderMaterial();

        setContentView(root);
        root.requestApplyInsets();
    }

    @Override protected void onResume() {
        super.onResume();
        resumed=true;
        requestMaterialSync();
        int requested=PacingSettings.read(this);
        if(requested!=callbackTarget){
            callbackTarget=requested;pacer.configure(requested);invalidateTiming();
            view.setRenderMode(requested==0?GLSurfaceView.RENDERMODE_CONTINUOUSLY:GLSurfaceView.RENDERMODE_WHEN_DIRTY);
            view.queueEvent(renderer::resetFrameClock);
        }
        setTimingActive(hasWindowFocus());
        view.onResume();
        updatePacing(hasWindowFocus());
        showPendingWorldInspection();
    }
    @Override protected void onPause() {
        resumed=false;
        requestMaterialSync();
        updatePacing(false);
        setTimingActive(false);
        input.clear();
        // GLSurfaceView executes queued events on its GL thread. No separate latch or UI-thread disk I/O.
        if (view != null) {
            // A manual read-only backup/inspection chooser must not implicitly overwrite a save.
            if(!WORLD_DOCUMENT.suppressAutosave(backupPreparing))view.queueEvent(() -> renderer.save(false));
            view.onPause();
        }
        super.onPause();
    }
    @Override protected void onDestroy() {
        destroyed=true;
        updatePacing(false);
        setTimingActive(false);
        input.clear();
        if(isFinishing())WORLD_DOCUMENT.clear();
        super.onDestroy();
    }
    @Override public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (!hasFocus) input.clear();
        setTimingActive(resumed && hasFocus);
        updatePacing(hasFocus);
    }
    private int dp(float n) { return Math.round(getResources().getDisplayMetrics().density*n); }
    private LinearLayout row() {
        LinearLayout row=new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMotionEventSplittingEnabled(true);
        return row;
    }
    private Button smallButton(String text) {
        Button b=new Button(this);
        b.setText(text); b.setTextSize(12);
        b.setAllCaps(false);
        b.setMinWidth(dp(64));b.setMinimumWidth(dp(64));
        b.setMinHeight(dp(42));b.setMinimumHeight(dp(42));
        return b;
    }
    private Button movement(String text, int bit) {
        Button b=smallButton(text);
        b.setOnTouchListener((v,e) -> {
            switch(e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    input.hold(bit,true);v.setPressed(true);return true;
                case MotionEvent.ACTION_UP:
                    input.hold(bit,false);v.setPressed(false);v.performClick();return true;
                case MotionEvent.ACTION_CANCEL:
                    input.hold(bit,false);v.setPressed(false);return true;
                default:return true;
            }
        });
        return b;
    }
    private Button action(String text,int flag) {
        Button b=smallButton(text);
        b.setOnClickListener(v -> {
            if(resumed && (flag!=ACTION_PLACE || (materialHostReady&&!materialPending&&CreativeMaterials.valid(materialSelected))))
                input.pulse(flag);
        });
        return b;
    }
    private void requestMaterialSync(){
        final long token=materialGate.requestSync();
        runOnUiThread(() -> {
            if(destroyed||!materialGate.current(token))return;
            materialHostReady=false;materialPending=false;materialSelected=0;materialRequested=0;
            materialNotice="等待原生同步";
            renderMaterial();
        });
    }
    private void chooseMaterial(int desired){
        if(!resumed||!materialHostReady||materialPending||!CreativeMaterials.valid(materialSelected)
                ||!CreativeMaterials.valid(desired)||desired==materialSelected)return;
        // A prior Place tap queued for the next (possibly capped) frame must use the old material.
        // Don't reorder the native selection before that pending action.
        if(input.hasPending(ACTION_PLACE)){
            Toast.makeText(this,"请等上一放置操作处理后再切换材料",Toast.LENGTH_SHORT).show();
            return;
        }
        final long token=materialGate.selection();
        materialPending=true;materialRequested=desired;
        renderMaterial();
        view.queueEvent(() -> renderer.selectMaterial(desired,token));
    }
    private void publishMaterial(long token,int actual,boolean usable,String notice){
        runOnUiThread(() -> {
            if(destroyed||!materialGate.current(token))return;
            materialSelected=CreativeMaterials.confirmed(actual);
            materialHostReady=usable;materialPending=false;materialRequested=0;
            materialNotice=notice;
            renderMaterial();
        });
    }
    private void renderMaterial(){
        if(materialLabel==null)return;
        boolean known=CreativeMaterials.valid(materialSelected);
        String title=known?"放置："+CreativeMaterials.label(materialSelected):"放置材质未确认";
        if(materialPending)title+="（确认 "+CreativeMaterials.label(materialRequested)+"…）";
        else if(materialNotice!=null&&!materialNotice.isEmpty())title+=" · "+materialNotice;
        materialLabel.setText(title);
        for(int id=1;id<=CreativeMaterials.LAST;id++){
            Button b=materialSwatches[id];if(b==null)continue;
            boolean selected=known&&materialSelected==id;
            String label=CreativeMaterials.label(id);
            b.setText((selected?"✓":"")+label);
            b.setContentDescription(label+(selected?"，原生当前选中":"，原创建造方块"));
            GradientDrawable background=new GradientDrawable();
            background.setColor(0xff000000|CreativeMaterials.rgb(id));
            background.setCornerRadius(dp(4));
            background.setStroke(dp(selected?3:1),selected?Color.WHITE:0xFF252525);
            b.setBackgroundTintList(null);
            b.setBackground(background);
            b.setSelected(selected);
            b.setTextColor(CreativeMaterials.darkText(id)?Color.BLACK:Color.WHITE);
            b.setEnabled(resumed&&materialHostReady&&known&&!materialPending);
            b.setAlpha(materialHostReady&&known&&!materialPending?1f:0.65f);
        }
        materialLabel.setContentDescription(title+"，点击重新同步材质");
        if(placeAction!=null)placeAction.setEnabled(resumed&&materialHostReady&&known&&!materialPending);
    }

    private void showStatus(String text, boolean usable) {
        runOnUiThread(() -> {
            if (destroyed || status == null) return;
            status.setText(text);
            if(!usable && diagnostics != null) diagnostics.setText("网格本地诊断：尚未就绪");
            save.setEnabled(usable);
            load.setEnabled(usable);
            if(packedToggle!=null)packedToggle.setEnabled(usable && !switchPending);
            if(!usable){materialHostReady=false;renderMaterial();}
        });
    }

    // Main-thread request pacing only. Rust still receives the measured elapsed dt of each GL callback.
    private void updatePacing(boolean focused){
        final boolean want=resumed&&focused&&!destroyed&&view!=null&&callbackTarget!=0;
        if(want==pacingActive)return;
        pacingActive=want;
        pacer.reset();
        if(!want){
            if(pacingPosted)Choreographer.getInstance().removeFrameCallback(pacingFrame);
            pacingPosted=false;
        }else{
            // Do not integrate the time during loss of focus/pause as world simulation.
            view.queueEvent(renderer::resetFrameClock);
            postPacingFrame();
        }
    }
    private void postPacingFrame(){
        if(pacingActive&&!pacingPosted){
            pacingPosted=true;
            Choreographer.getInstance().postFrameCallback(pacingFrame);
        }
    }
    private void onPacingFrame(long frameTimeNanos){
        pacingPosted=false;
        if(!pacingActive||!resumed||destroyed||callbackTarget==0)return;
        if(pacer.request(frameTimeNanos))view.requestRender();
        postPacingFrame();
    }

    private void setTimingActive(boolean active){
        if(timingActive!=active){timingActive=active;invalidateTiming();}
    }

    private void invalidateTiming(){
        final long epoch=timingEpoch.incrementAndGet();
        runOnUiThread(() -> {
            if(destroyed||epoch!=timingEpoch.get())return;
            latestTiming=null;
            if(timingLabel!=null)timingLabel.setText(timingActive?"帧回调诊断：新窗口采样中":"帧回调诊断：前台采样已暂停");
        });
    }

    private void publishTiming(FrameTiming.Snapshot snapshot,long epoch){
        runOnUiThread(() -> {
            if(destroyed||!timingActive||epoch!=timingEpoch.get())return;
            latestTiming=snapshot;latestTimingEpoch=epoch;
            timingLabel.setText(snapshot.display());
        });
    }

    private static final String FRAME_SCOPE="每4次连续成功前台回调采样一次，最近128个样本；最近邻秩 P50/P95/P99（少于8个样本不计算，低样本尾分位不稳定）。工作墙钟和GL线程CPU覆盖输入处理/nativeFrame调用区段（含测量开销），不含之后诊断计算、回调外EGL交换或屏幕呈现。相邻回调间隔为实际起始时间差，含期间调度、诊断及交换等等待，不是呈现FPS。失去焦点、暂停、变更画面尺寸、读写存档、更换渲染路径或回调目标均重置窗口；不同手机/位置/负载不可直接比较。";

    private static JSONObject metricJson(FrameTiming.Quantiles q)throws org.json.JSONException {
        JSONObject obj=new JSONObject().put("count",q.count);
        obj.put("p50_ns",q.ready()?Long.valueOf(q.p50):JSONObject.NULL);
        obj.put("p95_ns",q.ready()?Long.valueOf(q.p95):JSONObject.NULL);
        obj.put("p99_ns",q.ready()?Long.valueOf(q.p99):JSONObject.NULL);
        return obj;
    }
    private static JSONObject performanceJson(Context app,FrameTiming.Snapshot snap,String feedback,boolean includeDevice,boolean includeMemory)throws Exception{
        String version=app.getPackageManager().getPackageInfo(app.getPackageName(),0).versionName;
        JSONObject report=new JSONObject()
            .put("report_schema_version",1).put("kind","voxel_gl_callback_diagnostics")
            .put("app_version",version==null?"unknown":version)
            .put("sample_stride",FrameTiming.STRIDE).put("window_capacity",FrameTiming.CAPACITY)
            .put("min_samples_for_quantiles",FrameTiming.MIN_SAMPLES)
            .put("scope",FRAME_SCOPE);
        Object device=JSONObject.NULL, thermal=JSONObject.NULL;
        if(includeDevice){
            device=new JSONObject().put("manufacturer",Build.MANUFACTURER)
                .put("model",Build.MODEL).put("android_api_level",Build.VERSION.SDK_INT);
            try{
                PowerManager service=(PowerManager)app.getSystemService(Context.POWER_SERVICE);
                if(service!=null){int n=service.getCurrentThermalStatus();if(n>=0&&n<=6)thermal=n;}
            }catch(RuntimeException ignored){}
        }
        report.put("device",device).put("thermal_status_at_export",thermal);
        Object memory=JSONObject.NULL;
        if(includeMemory){
            // User-requested one-time read on the diagnostic worker, never on the GL callback or UI thread.
            Object pss=JSONObject.NULL, javaHeap=JSONObject.NULL, nativeHeap=JSONObject.NULL;
            try{long n=Debug.getPss();if(n>0)pss=n;}catch(RuntimeException|LinkageError ignored){}
            try{
                Runtime runtime=Runtime.getRuntime();
                long n=runtime.totalMemory()-runtime.freeMemory();if(n>=0)javaHeap=n;
            }catch(RuntimeException ignored){}
            try{long n=Debug.getNativeHeapAllocatedSize();if(n>=0)nativeHeap=n;}catch(RuntimeException|LinkageError ignored){}
            memory=new JSONObject().put("process_pss_kib",pss)
                .put("estimated_java_heap_used_bytes",javaHeap)
                .put("native_allocator_allocated_bytes",nativeHeap)
                .put("scope","single_read_at_manual_export_not_peak_not_gpu_memory_do_not_sum");
        }
        report.put("memory_at_export",memory);
        if(snap==null)report.put("timing_window",JSONObject.NULL);
        else report.put("timing_window",new JSONObject()
            .put("renderer_path",snap.packed?"packed_experimental":"original_baseline")
            .put("surface_width_px",snap.width).put("surface_height_px",snap.height)
            .put("callback_request_target_hz",snap.callbackTarget)
            .put("callback_pacing_mode",snap.callbackTarget==0?"continuous":"choreographer_when_dirty")
            .put("callback_work_wall",metricJson(snap.wall)).put("gl_thread_cpu",metricJson(snap.cpu))
            .put("callback_start_interval",metricJson(snap.interval)));
        // Optional text is separate from measurements; no account, saved world or device identifier.
        report.put("feedback",feedback.isEmpty()?JSONObject.NULL:new JSONObject().put("message",feedback));
        return report;
    }

    private void showWorldBackup(){
        if(!resumed||destroyed||backupPreparing||inspectingWorld||WORLD_DOCUMENT.busy())return;
        new AlertDialog.Builder(this).setTitle("世界备份（不写原存档）")
            .setItems(new String[]{"导出当前世界（包含未保存方块）","检查 VXL1 备份（仅检查，不恢复）"},(d,which)->{
                if(which==0)new AlertDialog.Builder(this).setTitle("导出当前世界？")
                    .setMessage("从原生世界取得一份 VXL1 方块快照，不改写本地存档、不记录视角。文件选择器期间暂停自动保存，请先主动保存重要编辑（若旧档已损坏，保存可能覆盖旧档，请先导出旧档原始数据）。应用被系统终止可能使尚未完成的导出失效。所选文档提供方可能同步文件。")
                    .setNegativeButton("取消",null).setPositiveButton("获取快照",(c,w)->beginLiveBackup()).show();
                else new AlertDialog.Builder(this).setTitle("仅检查备份文件")
                    .setMessage("只读取并验证 VXL1；不会导入、恢复、重置或覆盖现有世界。选择文件期间暂停自动保存。")
                    .setNegativeButton("取消",null).setPositiveButton("选择文件",(c,w)->chooseWorldInspection()).show();
            }).setNegativeButton("关闭",null).show();
    }
    private void beginLiveBackup(){
        if(!resumed||destroyed||backupPreparing||WORLD_DOCUMENT.busy())return;
        backupPreparing=true;
        view.queueEvent(() -> {
            byte[] result=renderer.liveBackup();
            runOnUiThread(() -> {
                backupPreparing=false;
                if(!resumed||destroyed||isFinishing())return;
                if(result==null){Toast.makeText(this,"当前世界快照未通过校验，未导出或写入存档",Toast.LENGTH_SHORT).show();return;}
                try{
                    if(!WORLD_DOCUMENT.startExport(result))return;
                    Intent choose=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE,"opencore-current-world.vxl");
                    startActivityForResult(choose,WORLD_EXPORT);
                }catch(RuntimeException unavailable){
                    WORLD_DOCUMENT.clear();
                    Toast.makeText(this,"无法打开保存位置",Toast.LENGTH_SHORT).show();
                }
            });
        });
    }
    private void chooseWorldInspection(){
        if(!resumed||destroyed||WORLD_DOCUMENT.busy())return;
        try{
            if(!WORLD_DOCUMENT.startInspection())return;
            Intent choose=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            startActivityForResult(choose,WORLD_INSPECT);
        }catch(RuntimeException unavailable){
            WORLD_DOCUMENT.clear();Toast.makeText(this,"无法打开文件选择器",Toast.LENGTH_SHORT).show();
        }
    }
    private void showPendingWorldInspection(){
        if(!resumed||destroyed||isFinishing()||pendingWorldInspection==null)return;
        String text=pendingWorldInspection;pendingWorldInspection=null;
        new AlertDialog.Builder(this).setTitle("VXL1 备份检查")
            .setMessage(text+"\n\n只检查，不恢复、不加载到当前世界、不替换本地存档。")
            .setPositiveButton("关闭",null).show();
    }

    private void showPerformanceReport() {
        if(!resumed||destroyed)return;
        if(preparingPerformance){Toast.makeText(this,"正在准备报告",Toast.LENGTH_SHORT).show();return;}
        final FrameTiming.Snapshot snapshot=timingActive&&latestTimingEpoch==timingEpoch.get()?latestTiming:null;
        LinearLayout panel=new LinearLayout(this);panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(16),dp(8),dp(16),dp(8));
        TextView text=new TextView(this);
        text.setText((snapshot==null?"当前窗口暂无可用统计；可仅导出反馈。":
            (snapshot.packed?"实验紧凑路径":"原始对照路径")+" · "+snapshot.width+"×"+snapshot.height+"\n"+snapshot.display())
            +"\n\n"+FRAME_SCOPE+"\n\n只手动保存 JSON，设备与热状态信息可选，无唯一设备标识。应用不联网或自动发送；你选中的文档提供方可能同步文件。");
        panel.addView(text);
        EditText feedback=new EditText(this);
        feedback.setHint("可选反馈（最多1000字符，请勿填写账号、密钥或个人信息）");
        feedback.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        feedback.setMinLines(2);feedback.setMaxLines(4);
        feedback.setFilters(new InputFilter[]{new InputFilter.LengthFilter(MAX_FEEDBACK)});
        feedback.setSaveEnabled(false);feedback.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        panel.addView(feedback);
        CheckBox includeDevice=new CheckBox(this);
        includeDevice.setText("附上手机型号、Android API 和导出时热状态");
        includeDevice.setChecked(true);panel.addView(includeDevice);
        CheckBox includeMemory=new CheckBox(this);
        includeMemory.setText("导出时读取一次进程 PSS / Java 堆 / 原生分配（非峰值、非 GPU）");
        includeMemory.setChecked(true);panel.addView(includeMemory);
        ScrollView scroll=new ScrollView(this);scroll.addView(panel);
        new AlertDialog.Builder(this).setTitle("导出本地性能/反馈报告")
            .setView(scroll).setNegativeButton("关闭",null).setPositiveButton("保存 JSON",(d,w) -> {
                final String message=feedback.getText().toString().trim();
                if(message.length()>MAX_FEEDBACK){Toast.makeText(this,"反馈过长",Toast.LENGTH_SHORT).show();return;}
                final boolean withDevice=includeDevice.isChecked(), withMemory=includeMemory.isChecked();
                final VoxelApplication app=(VoxelApplication)getApplication();
                preparingPerformance=true;
                app.preparePerformance(() -> performanceJson(app,snapshot,message,withDevice,withMemory).toString(2),json -> {
                    preparingPerformance=false;
                    if(!resumed||destroyed||isFinishing())return;
                    if(json==null){Toast.makeText(this,"无法准备性能报告",Toast.LENGTH_SHORT).show();return;}
                    try{
                        pendingPerfExport=json;
                        Intent choose=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                            .setType("application/json").putExtra(Intent.EXTRA_TITLE,"opencore-voxel-performance.json");
                        startActivityForResult(choose,PERF_EXPORT);
                    }catch(RuntimeException unavailable){
                        pendingPerfExport="";
                        Toast.makeText(this,"无法打开文件选择器",Toast.LENGTH_SHORT).show();
                    }
                });
            }).show();
    }

    private void showExitReport() {
        if (!resumed || destroyed) return;
        VoxelApplication app=(VoxelApplication)getApplication();
        app.requestLatest((report,failed) -> {
            if(!resumed||destroyed||isFinishing())return;
            final String scope="\n\n只追踪先前前台标记未清理的情况，可能是崩溃、系统结束、强停或未记录的退出。没有记录不等于从未崩溃。记录仅保存在本机，最多保留最近一条、7 天，不会自动上传。";
            AlertDialog.Builder dialog=new AlertDialog.Builder(this).setTitle("本地退出诊断");
            if(report==null){
                dialog.setMessage((failed?"本地诊断记录不可读取。":"暂无符合条件且未过期的退出记录。")+scope)
                    .setPositiveButton("关闭",null).show();
                return;
            }
            String evidence=report.reason.matched
                ? "系统证据：已匹配进程 PID、名称、时间与该次运行的随机关联标记。"
                : "系统证据：只有未清理的前台标记；不将其推断为崩溃。";
            dialog.setMessage(report.reason.label+"\n"+evidence+scope)
                .setNegativeButton("关闭",null)
                .setNeutralButton("清除",(d,w) -> new AlertDialog.Builder(this).setTitle("清除本地退出诊断？")
                    .setMessage("删除最近一条记录，不删除体素世界或存档。")
                    .setNegativeButton("取消",null).setPositiveButton("清除",(c,n) ->
                        app.clearLatest(ok -> {if(!destroyed)Toast.makeText(this,ok?"已清除":"清除未确认",Toast.LENGTH_SHORT).show();})).show())
                .setPositiveButton("导出 JSON",(d,w) -> exportExitReport(report.json()))
                .show();
        });
    }
    private void exportExitReport(String json) {
        try {
            pendingExitExport=json;
            Intent choose=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/json").putExtra(Intent.EXTRA_TITLE,"opencore-voxel-exit.json");
            startActivityForResult(choose,EXIT_EXPORT);
        } catch(RuntimeException unavailable) {
            pendingExitExport="";
            Toast.makeText(this,"无法打开文件选择器",Toast.LENGTH_SHORT).show();
        }
    }
    @Override protected void onActivityResult(int request,int result,Intent data) {
        super.onActivityResult(request,result,data);
        if(request==WORLD_EXPORT){
            final boolean accepted=result==RESULT_OK&&data!=null&&data.getData()!=null;
            final byte[] snapshot=WORLD_DOCUMENT.finishExport(accepted);
            if(!accepted)return;
            if(snapshot==null){Toast.makeText(this,"快照已失效，请重新导出",Toast.LENGTH_SHORT).show();return;}
            ((VoxelApplication)getApplication()).exportWorldDocument(data.getData(),snapshot,true,ok -> {
                if(!destroyed)Toast.makeText(this,ok?"快照已写入所选文档；原存档不变":"快照写入未确认；原存档不变",Toast.LENGTH_SHORT).show();
            });return;
        }
        if(request==WORLD_INSPECT){
            final boolean accepted=result==RESULT_OK&&data!=null&&data.getData()!=null;
            if(!WORLD_DOCUMENT.finishInspection(accepted)){
                if(accepted)Toast.makeText(this,"文件选择已失效，请重新检查",Toast.LENGTH_SHORT).show();
                return;
            }
            inspectingWorld=true;
            ((VoxelApplication)getApplication()).inspectWorldDocument(data.getData(),(info,error)->{
                inspectingWorld=false;
                if(destroyed||isFinishing())return;
                pendingWorldInspection=error==null&&info!=null?info.description():WorldBackup.explain(error==null?"read":error);
                showPendingWorldInspection();
            });return;
        }
        if(request==PERF_EXPORT){
            final String performance=pendingPerfExport;pendingPerfExport="";
            if(result!=RESULT_OK||data==null||data.getData()==null)return;
            if(performance.isEmpty()){Toast.makeText(this,"报告已失效，请重新打开性能报告。",Toast.LENGTH_SHORT).show();return;}
            ((VoxelApplication)getApplication()).exportPerformance(data.getData(),performance,ok -> {
                if(!destroyed)Toast.makeText(this,ok?"已手动导出性能 JSON":"性能报告导出失败",Toast.LENGTH_SHORT).show();
            });
            return;
        }
        if(request!=EXIT_EXPORT)return;
        final String snapshot=pendingExitExport;pendingExitExport="";
        if(result!=RESULT_OK||data==null||data.getData()==null)return;
        if(snapshot.isEmpty()){Toast.makeText(this,"报告已失效，请重新打开诊断。",Toast.LENGTH_SHORT).show();return;}
        ((VoxelApplication)getApplication()).exportLatest(data.getData(),snapshot,ok -> {
            if(!destroyed)Toast.makeText(this,ok?"已手动导出 JSON":"导出失败",Toast.LENGTH_SHORT).show();
        });
    }

    private void requestPacked(boolean desired) {
        if(!resumed || switchPending || packedToggle == null || !packedToggle.isEnabled())return;
        switchPending=true;
        packedToggle.setEnabled(false);
        packedToggle.setText("切换渲染路径…");
        view.queueEvent(() -> renderer.setPacked(desired));
    }
    private void publishMode(boolean packed, boolean usable, boolean switched) {
        runOnUiThread(() -> {
            if(destroyed || packedToggle==null)return;
            packedUi=packed;switchPending=false;
            packedToggle.setText("实验紧凑网格：" + (packed?"开启":"关闭"));
            packedToggle.setEnabled(usable);
            diagnostics.setText(packed?"实验路径：等待真实网格诊断":"原始对照路径（非紧凑网格）");
            if(!switched) status.setText("渲染路径切换未成功，保留原路径");
        });
    }

    /** Format only the logical Rust CPU mesh counters, not process, GPU memory or frame rate. */
    private static String formatStats(long[] stats) {
        if (stats == null || stats.length != 5) return "网格本地诊断：数据不可用";
        for (long v : stats) if (v < 0) return "网格本地诊断：数据不可用";
        if (stats[1] > stats[2] || stats[4] > stats[3]) return "网格本地诊断：数据不可用";
        return String.format(java.util.Locale.ROOT,
            "网格顶点 %,d · 重建区块 本帧 %,d / 累计 %,d\nCPU 网格有效 %,d B / 保留容量 %,d B\n逻辑 CPU 缓冲，不代表 PSS、GPU 内存或 FPS",
            stats[0], stats[4], stats[3], stats[1], stats[2]);
    }

    private void publishStats(String text) {
        runOnUiThread(() -> {
            if (!destroyed && diagnostics != null) diagnostics.setText(text);
        });
    }

    /** Thread-safe input events only. No player/world logic in Java. */
    static final class Input {
        private int moves, actions;
        private float dx,dy;
        synchronized void hold(int mask,boolean on) { if(on)moves|=mask;else moves&=~mask; }
        synchronized void pulse(int mask) { actions|=mask; }
        synchronized boolean hasPending(int mask){return (actions&mask)!=0;}
        synchronized void look(float x,float y) {
            // Bound queued angular deltas if the renderer is briefly delayed.
            dx=Math.max(-1.5f,Math.min(1.5f,dx+x));
            dy=Math.max(-1.5f,Math.min(1.5f,dy+y));
        }
        synchronized void clear() { moves=actions=0;dx=dy=0; }
        synchronized void consume(float[] out,int[] buttons) {
            float strafe=((moves&MOVE_RIGHT)!=0?1f:0f)-((moves&MOVE_LEFT)!=0?1f:0f);
            float forward=((moves&MOVE_FORWARD)!=0?1f:0f)-((moves&MOVE_BACK)!=0?1f:0f);
            // A diagonal control gesture has the same maximum unit input magnitude.
            if(strafe!=0f&&forward!=0f){strafe*=0.70710677f;forward*=0.70710677f;}
            out[0]=strafe;out[1]=forward;out[2]=dx;out[3]=dy;buttons[0]=actions;
            dx=dy=0;actions=0;
        }
    }
    private final class GameView extends GLSurfaceView {
        private int pointer=-1;
        private float lastX,lastY;
        private final float sensitivity;
        GameView(Context c){super(c);sensitivity=0.0035f/c.getResources().getDisplayMetrics().density;setClickable(true);}
        @Override public boolean onTouchEvent(MotionEvent e) {
            int action=e.getActionMasked();
            switch(action){
                case MotionEvent.ACTION_DOWN:
                    pointer=e.getPointerId(0);lastX=e.getX(0);lastY=e.getY(0);return true;
                case MotionEvent.ACTION_MOVE:
                    int idx=e.findPointerIndex(pointer);
                    if(idx>=0){
                        float x=e.getX(idx), y=e.getY(idx);
                        if(resumed)input.look((x-lastX)*sensitivity,(y-lastY)*sensitivity);
                        lastX=x;lastY=y;
                    }
                    return true;
                case MotionEvent.ACTION_POINTER_UP:
                    if(e.getPointerId(e.getActionIndex())==pointer){
                        int next=e.getActionIndex()==0?1:0;
                        if(next<e.getPointerCount()){pointer=e.getPointerId(next);lastX=e.getX(next);lastY=e.getY(next);}
                        else pointer=-1;
                    }return true;
                case MotionEvent.ACTION_UP:
                    pointer=-1;performClick();return true;
                case MotionEvent.ACTION_CANCEL:
                    pointer=-1;return true;
                default:return true;
            }
        }
        @Override public boolean performClick(){super.performClick();return true;}
    }
    private final class GameRenderer implements GLSurfaceView.Renderer {
        private final AtomicFile worldFile;
        private final float[] controls=new float[4];
        private final int[] action=new int[1];
        private final FrameTiming timings=new FrameTiming();
        private long lastFrame, seenTimingEpoch=-1;
        private boolean cpuTimerAvailable=true;
        private int surfaceWidth,surfaceHeight;
        private boolean ready, sized, packed;
        private String loadNotice;
        GameRenderer(File dir){worldFile=new AtomicFile(new File(dir,"voxel-world.bin"));}
        @Override public void onSurfaceCreated(GL10 gl,EGLConfig config) {
            ready=false;sized=false;packed=false;lastFrame=0;loadNotice=null;input.clear();
            requestMaterialSync();
            invalidateTiming();
            try {
                System.loadLibrary("voxelpreview");
                ready=nativeSurfaceCreated();
                if(!ready){showStatus("原生世界或 GLES 初始化失败",false);return;}
                boolean restoreFailed=false;
                if(packedOptIn) {
                    packed=nativeSetPacked(true);
                    if(!packed) { packedOptIn=false;restoreFailed=true; }
                }
                publishMode(packed,false,!restoreFailed);
                showStatus("原生世界已初始化，等待画面尺寸",false);
                // A successful GL initialization is not a fresh world if this process already ran.
                // Only the first initialized context may restore the persistent snapshot automatically.
                if(STARTUP_LOAD.compareAndSet(false,true)) load(false);
                else if(autoSaveBlocked) loadNotice="旧存档未通过校验，自动覆盖仍已禁用。";
                if(restoreFailed) loadNotice=(loadNotice==null?"":loadNotice+"\n")+"实验路径恢复失败；使用原始对照路径。";
            }catch(Exception|LinkageError error){ready=false;showStatus("原生初始化失败："+error.getClass().getSimpleName(),false);}
        }
        @Override public void onSurfaceChanged(GL10 gl,int width,int height) {
            if(!ready)return;
            if(width<=0||height<=0){
                sized=false;lastFrame=0;invalidateTiming();
                showStatus("等待有效画面尺寸",false);return;
            }
            try{
                nativeResize(width,height);sized=true;lastFrame=0;
                surfaceWidth=width;surfaceHeight=height;invalidateTiming();
                requestMaterialSync();
                showStatus(loadNotice == null ? "原生世界已就绪 · 原创有限体素场景（非 Minecraft）" : loadNotice,true);
                publishMode(packed,true,true);
            }catch(Exception|LinkageError error){ready=false;sized=false;lastFrame=0;invalidateTiming();showStatus("原生画面尺寸初始化失败",false);}
        }
        @Override public void onDrawFrame(GL10 gl) {
            if(!ready||!sized)return;
            final long now=SystemClock.elapsedRealtimeNanos();
            final long epoch=timingEpoch.get();
            if(seenTimingEpoch!=epoch){timings.reset();seenTimingEpoch=epoch;}
            final boolean active=timingActive;
            final boolean sample=active&&timings.begin(now);
            final long cpuBegin=sample&&cpuTimerAvailable?threadCpuTime():-1;
            float dt=lastFrame==0?0f:Math.max(0f,Math.min(0.05f,(float)((now-lastFrame)/1e9)));
            lastFrame=now;
            input.consume(controls,action);
            try{
                int result=nativeFrame(dt,controls[0],controls[1],controls[2],controls[3],action[0]);
                if(result!=0){ready=false;invalidateTiming();showStatus("原生帧执行错误："+result,false);return;}
                if(active&&timingActive&&timingEpoch.get()==epoch){
                    if(sample){
                        long cpuEnd=cpuBegin>=0?threadCpuTime():-1;
                        long wallEnd=SystemClock.elapsedRealtimeNanos();
                        if(cpuBegin<0||cpuEnd<cpuBegin)cpuTimerAvailable=false;
                        long cpuDelta=cpuBegin>=0&&cpuEnd>=cpuBegin?cpuEnd-cpuBegin:-1;
                        timings.complete(wallEnd-now,cpuDelta);
                    }
                    maybePublishTiming(now,epoch);
                }
                if(packed) sampleStats(now);
                // Query only requested synchronization after successful game work; preserve the
                // existing callback-start clock and timing-work boundary.
                final long materialToken=materialGate.pollSync();
                if(materialToken!=0)syncMaterial(materialToken);
            }catch(Exception|LinkageError e){ready=false;invalidateTiming();showStatus("原生帧执行失败："+e.getClass().getSimpleName(),false);}
        }
        private int getConfirmedMaterial(){
            try{return CreativeMaterials.confirmed(nativeGetMaterial());}
            catch(RuntimeException|LinkageError unavailable){return 0;}
        }
        private void syncMaterial(long token){
            int actual=getConfirmedMaterial();
            publishMaterial(token,actual,ready&&sized,actual==0?"点此重试同步":"");
        }
        void selectMaterial(int desired,long token){
            if(!materialGate.current(token))return;
            if(!ready||!sized){
                publishMaterial(token,0,false,"世界未就绪");return;
            }
            boolean set=false;
            try{set=nativeSetMaterial(desired);}catch(RuntimeException|LinkageError unavailable){}
            int actual=getConfirmedMaterial();
            boolean confirmed=CreativeMaterials.selectionConfirmed(desired,set,actual);
            String notice=confirmed?"":actual==0?"选择未确认·点此同步":"选择未确认，保留原生当前值";
            publishMaterial(token,actual,true,notice);
        }
        void resetFrameClock(){lastFrame=0;}
        private long threadCpuTime(){
            try{return Debug.threadCpuTimeNanos();}
            catch(RuntimeException|LinkageError unavailable){cpuTimerAvailable=false;return -1;}
        }
        private void maybePublishTiming(long frameStart,long epoch){
            final long old=LAST_TIMING_UI_NS.get();
            if(old!=0L&&frameStart-old<1000000000L)return;
            final long t=SystemClock.elapsedRealtimeNanos();
            if(!LAST_TIMING_UI_NS.compareAndSet(old,t))return;
            publishTiming(timings.snapshot(packed,surfaceWidth,surfaceHeight,callbackTarget),epoch);
        }
        void setPacked(boolean desired) {
            invalidateTiming();
            if(!ready || !sized) { publishMode(packed,false,false); return; }
            try {
                boolean ok=nativeSetPacked(desired);
                if(ok) { packed=desired;packedOptIn=desired; }
                publishMode(packed,true,ok);
            } catch(Exception | LinkageError error) {
                publishMode(packed,true,false);
            }
        }
        byte[] liveBackup(){
            invalidateTiming();
            if(!ready)return null;
            try{
                byte[] snapshot=nativeSave();
                WorldBackup.inspect(snapshot);
                return snapshot;
            }catch(Exception|LinkageError invalid){return null;}
        }
        private void sampleStats(long frameStart) {
            // The GL thread samples after a successful native frame. Time gating is process-scoped
            // so a surface recreation does not create a burst of JNI or UI updates.
            final long old=LAST_STATS_NS.get();
            // Reuse the existing per-frame clock to avoid an additional hot-path time query.
            if (old != 0L && frameStart-old < 1000000000L) return;
            final long t=SystemClock.elapsedRealtimeNanos();
            if (!LAST_STATS_NS.compareAndSet(old,t)) return;
            try {
                publishStats(formatStats(nativeStats()));
            } catch (Exception | LinkageError error) {
                publishStats("网格本地诊断：读取失败");
            }
        }
        void save(boolean manual){
            invalidateTiming();
            if(!ready){if(manual)showStatus("世界未就绪，无法保存",false);return;}
            // A failed/invalid existing snapshot must survive backgrounding. Only a deliberate save
            // can overwrite it after the user sees the warning.
            if(!manual && autoSaveBlocked)return;
            FileOutputStream stream=null;
            try{
                byte[] snapshot=nativeSave();
                if(snapshot==null||snapshot.length==0||snapshot.length>MAX_SAVE)throw new IOException("invalid snapshot");
                stream=worldFile.startWrite();
                stream.write(snapshot);
                worldFile.finishWrite(stream);
                stream=null;
                // AtomicFile may only log an I/O failure; read back exact bytes before showing success.
                byte[] verified=readSnapshot();
                if(!java.util.Arrays.equals(snapshot,verified))throw new IOException("save mismatch");
                autoSaveBlocked=false;
                if(manual)showStatus("方块已保存（"+snapshot.length+" 字节）；视角不保存",true);
            }catch(Exception|LinkageError error){
                if(stream!=null)worldFile.failWrite(stream);
                if(manual)showStatus("保存失败，未确认新存档",true);
            }
        }
        private byte[] readSnapshot() throws IOException{
            try(FileInputStream in=worldFile.openRead();ByteArrayOutputStream out=new ByteArrayOutputStream()){
                byte[] buffer=new byte[4096];
                int n;
                while((n=in.read(buffer))!=-1){
                    if(out.size()+n>MAX_SAVE)throw new IOException("save exceeds limit");
                    out.write(buffer,0,n);
                }
                if(out.size()==0)throw new IOException("empty save");
                return out.toByteArray();
            }
        }
        private void load(boolean manual){
            invalidateTiming();
            if(!ready){if(manual)showStatus("世界未就绪，无法读取",false);return;}
            if(!worldFile.getBaseFile().exists()&&!new File(worldFile.getBaseFile().getPath()+".bak").exists()){
                if(manual)showStatus("还没有本地存档",sized);return;
            }
            try{
                byte[] bytes=readSnapshot();
                if(!nativeLoad(bytes)){
                    autoSaveBlocked=true;
                    loadNotice="存档无效；已保留旧存档，禁用自动覆盖。主动保存可替换。";
                    showStatus(loadNotice,sized);return;
                }
                autoSaveBlocked=false;
                input.clear();lastFrame=0;requestMaterialSync();
                loadNotice="本地方块已载入（"+bytes.length+" 字节），视角恢复默认";
                showStatus(loadNotice,sized);
            }catch(Exception|LinkageError error){
                autoSaveBlocked=true;
                loadNotice="存档读取失败；已保留旧存档，禁用自动覆盖。";
                showStatus(loadNotice,sized);
            }
        }
    }
}
