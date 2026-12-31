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
    static native int nativeActiveSlot();
    static native int nativeActivateSlot(String filesDir,int slot);
    static native int nativeSaveTypedSlot(String filesDir,int slot);
    static native int nativeReloadTypedSlot(String filesDir,int slot);
    static native int[] nativeFiniteInfo();
    static native int nativeFiniteSelect(int id);
    static native int nativeCraftFinite();
    static native int nativeSaveFiniteDemo();
    static native int nativeReloadFiniteDemo(boolean confirmedDiscard);

    private static final int EXIT_EXPORT = 184, PERF_EXPORT = 185, WORLD_EXPORT=189, WORLD_INSPECT=190, SUSTAINED_EXPORT=194;
    private static String pendingExitExport = "", pendingPerfExport = "", pendingSustainedExport="";
    private final Object sustainedOwner=new Object();
    private Button sustainedButton,sustainedExportButton;
    private TextView sustainedStatus;
    private Runnable sustainedResourceTick;
    private SustainedRunGate.Token sustainedResourceTickToken;
    private boolean preparingSustainedExport;
    private String armedSustainedExport="";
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
    private Button save, load, packedToggle, placeAction, removeAction, menu;
    private Button craftButton;
    private final FiniteInventoryGate finiteGate=new FiniteInventoryGate();
    private FiniteDemoContract.Info finiteInfo;
    private long finiteInfoEpoch;
    private String finiteNotice="等待原生库存同步";
    private int requestedSlot;
    private String filesDirPath;
    private volatile boolean worldUsable,activated,leaving,loadingWorld;
    private final java.util.concurrent.atomic.AtomicLong worldEpoch=new java.util.concurrent.atomic.AtomicLong();
    private TextView materialLabel;
    private final Button[] materialSwatches=new Button[CreativeMaterials.TYPED_LAST+1];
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
        // Internal Activity only; keep the same immutable requested slot across recreation.
        requestedSlot=requestedSlot(getIntent());
        filesDirPath=getFilesDir().getAbsolutePath();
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
        title.setText("OpenCore · "+WorldSlotContract.label(requestedSlot)+(appVersion==null?"":" "+appVersion));
        title.setTextSize(14);
        top.addView(title);
        status = new TextView(this);
        status.setTextColor(Color.WHITE);
        status.setTextSize(12);
        status.setText("初始化 OpenGL ES 3 与所选原生世界…");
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
        sustainedStatus=new TextView(this);sustainedStatus.setTextColor(Color.WHITE);sustainedStatus.setTextSize(11);
        sustainedStatus.setText("持续测量：手动开始");top.addView(sustainedStatus);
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
        menu=smallButton("保存并返回");
        menu.setOnClickListener(v -> requestMenu());
        files.addView(menu);
        save.setOnClickListener(v -> requestSave());
        load.setOnClickListener(v -> requestReload());
        FrameLayout.LayoutParams filePos = new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.RIGHT);
        filePos.setMargins(dp(8),dp(8),dp(8),0);
        rightTop.addView(files);
        packedToggle=smallButton("实验紧凑网格：关闭");
        packedToggle.setEnabled(false);
        LinearLayout worldTools=row();
        worldTools.addView(packedToggle);
        Button worldBackup=smallButton(modernSlot()?"备份未开放":"世界备份");
        worldBackup.setEnabled(!modernSlot());
        worldBackup.setOnClickListener(v -> showWorldBackup());
        worldTools.addView(worldBackup);
        rightTop.addView(worldTools);
        packedToggle.setOnClickListener(v -> {
            if(!resumed || modernSlot() || switchPending || leaving || loadingWorld) return;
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
        LinearLayout sustainedRow=row();
        sustainedButton=smallButton("持续测量");sustainedButton.setOnClickListener(v->onSustainedButton());
        sustainedExportButton=smallButton("测量报告");sustainedExportButton.setOnClickListener(v->showSustainedResult());
        sustainedRow.addView(sustainedButton);sustainedRow.addView(sustainedExportButton);rightTop.addView(sustainedRow);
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
        removeAction=action(finiteSlot()?"销毁·无掉落":"移除方块",ACTION_REMOVE);actions.addView(removeAction);
        placeAction=action(finiteSlot()?"放置·扣库存":"放置方块",ACTION_PLACE);
        actions.addView(placeAction);
        FrameLayout.LayoutParams actionPos = new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT);
        actionPos.setMargins(0,0,dp(10),dp(10));
        root.addView(actions,actionPos);

        LinearLayout palette=new LinearLayout(this);
        palette.setOrientation(LinearLayout.VERTICAL);palette.setGravity(Gravity.CENTER_HORIZONTAL);
        palette.setPadding(dp(3),dp(2),dp(3),dp(2));palette.setBackgroundColor(0xA0000000);
        materialLabel=new TextView(this);materialLabel.setTextColor(Color.WHITE);
        materialLabel.setTextSize(12);materialLabel.setGravity(Gravity.CENTER);
        materialLabel.setOnClickListener(v -> {if(resumed&&(finiteSlot()?!finiteGate.pending():!materialPending))requestMaterialSync();});
        palette.addView(materialLabel,new LinearLayout.LayoutParams(-2,-2));
        for(int start=1;start<=materialLast();start+=typedSlot()?4:3){
            LinearLayout swatches=row();
            for(int id=start;id<=materialLast()&&id<start+(typedSlot()?4:3);id++){
                final int chosen=id;
                Button swatch=new Button(this);
                swatch.setAllCaps(false);swatch.setTextSize(11);swatch.setPadding(0,0,0,0);
                swatch.setMinWidth(0);swatch.setMinimumWidth(0);swatch.setMinHeight(0);swatch.setMinimumHeight(0);
                swatch.setOnClickListener(v -> {if(finiteSlot())chooseFinite(chosen);else chooseMaterial(chosen);});
                LinearLayout.LayoutParams cell=new LinearLayout.LayoutParams(dp(finiteSlot()?84:52),dp(42));
                cell.setMargins(dp(1),dp(1),dp(1),dp(1));swatches.addView(swatch,cell);
                materialSwatches[id]=swatch;
            }
            palette.addView(swatches);
        }
        if(finiteSlot()){
            craftButton=smallButton("合成 2 板岩 → 1 琥珀瓦");craftButton.setOnClickListener(v->craftFinite());palette.addView(craftButton);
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
        updateWorldButtons();
        updatePacing(hasWindowFocus());
        showPendingWorldInspection();
        updateSustainedControls();
    }
    @Override protected void onPause() {
        resumed=false;
        interruptSustained(SustainedTiming.Reason.INTERRUPTED,true);
        stopResourceTicks();
        // GLSurfaceView might pause before draining a queued finish. Publish only invalid
        // evidence now; stale GL owner cannot publish over it or hold the process gate.
        voxelApp().abandonSustained(sustainedOwner);
        requestMaterialSync();
        updateWorldButtons();
        updatePacing(false);
        setTimingActive(false);
        input.clear();
        // GLSurfaceView executes queued events on its GL thread. No separate latch or UI-thread disk I/O.
        if (view != null) {
            // A manual read-only backup/inspection chooser must not implicitly overwrite a save.
            if(requestedSlot==0&&!leaving&&!WORLD_DOCUMENT.suppressAutosave(backupPreparing)&&pendingSustainedExport.isEmpty())view.queueEvent(() -> renderer.save(false));
            view.onPause();
        }
        super.onPause();
    }
    @Override protected void onDestroy() {
        destroyed=true;worldUsable=false;
        interruptSustained(SustainedTiming.Reason.INTERRUPTED,true);stopResourceTicks();
        ((VoxelApplication)getApplication()).abandonSustained(sustainedOwner);
        updatePacing(false);
        setTimingActive(false);
        input.clear();
        if(isFinishing()){WORLD_DOCUMENT.clear();if(!armedSustainedExport.isEmpty()&&pendingSustainedExport==armedSustainedExport)pendingSustainedExport="";}
        super.onDestroy();
    }
    @Override public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (!hasFocus) input.clear();
        setTimingActive(resumed && hasFocus);
        updatePacing(hasFocus);
        if(hasFocus){if(finiteSlot()&&!finiteGate.pending()&&!finiteKnown())requestFiniteSync();maybeDispatchSustained();}
        updateSustainedControls();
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
                    if(canInput()){input.hold(bit,true);v.setPressed(true);}return true;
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
            if(canInput() && (finiteSlot()?finiteActionAllowed(flag):(flag!=ACTION_PLACE || (materialHostReady&&!materialPending&&validMaterial(materialSelected)))))
                input.pulse(flag);
        });
        return b;
    }
    private void requestMaterialSync(){
        if(finiteSlot()){requestFiniteSync();return;}
        final long token=materialGate.requestSync();
        runOnUiThread(() -> {
            if(destroyed||!materialGate.current(token))return;
            materialHostReady=false;materialPending=false;materialSelected=0;materialRequested=0;
            materialNotice="等待原生同步";
            renderMaterial();
        });
    }
    private void chooseMaterial(int desired){
        if(!canInput()||!materialHostReady||materialPending||!validMaterial(materialSelected)
                ||!validMaterial(desired)||desired==materialSelected)return;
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
            materialSelected=CreativeMaterials.confirmed(actual,typedSlot());
            materialHostReady=usable;materialPending=false;materialRequested=0;
            materialNotice=notice;
            renderMaterial();
        });
    }
    private void renderMaterial(){
        if(materialLabel==null)return;
        if(finiteSlot()){renderFinite();return;}
        boolean known=validMaterial(materialSelected);
        String title=known?"放置："+CreativeMaterials.label(materialSelected,typedSlot()):"放置材质未确认";
        if(materialPending)title+="（确认 "+CreativeMaterials.label(materialRequested,typedSlot())+"…）";
        else if(materialNotice!=null&&!materialNotice.isEmpty())title+=" · "+materialNotice;
        materialLabel.setText(title);
        for(int id=1;id<=materialLast();id++){
            Button b=materialSwatches[id];if(b==null)continue;
            boolean selected=known&&materialSelected==id;
            String label=CreativeMaterials.label(id,typedSlot());
            b.setText((selected?"✓":"")+label);
            b.setContentDescription(label+(selected?"，原生当前选中":"，原创建造方块"));
            GradientDrawable background=new GradientDrawable();
            background.setColor(0xff000000|CreativeMaterials.rgb(id,typedSlot()));
            background.setCornerRadius(dp(4));
            background.setStroke(dp(selected?3:1),selected?Color.WHITE:0xFF252525);
            b.setBackgroundTintList(null);
            b.setBackground(background);
            b.setSelected(selected);
            b.setTextColor(CreativeMaterials.darkText(id,typedSlot())?Color.BLACK:Color.WHITE);
            b.setEnabled(canInput()&&materialHostReady&&known&&!materialPending);
            b.setAlpha(materialHostReady&&known&&!materialPending?1f:0.65f);
        }
        materialLabel.setContentDescription(title+"，点击重新同步材质");
        if(placeAction!=null)placeAction.setEnabled(canInput()&&materialHostReady&&known&&!materialPending);
    }

    private boolean finiteKnown(){return finiteInfo!=null&&finiteGate.usable(finiteInfoEpoch);}
    private boolean finiteActionAllowed(int flag){
        if(flag==ACTION_JUMP)return true;
        return finiteKnown()&&(flag==ACTION_PLACE?finiteInfo.canPlace():finiteInfo.canEdit());
    }
    private void requestFiniteSync(){
        final long token=finiteGate.requestSync();
        runOnUiThread(()->{
            if(destroyed||!finiteGate.current(token))return;
            finiteInfo=null;finiteInfoEpoch=0;finiteNotice="等待原生库存同步";renderFinite();
        });
    }
    private void publishFinite(FiniteInventoryGate.Publication update){
        if(update==null)return;
        runOnUiThread(()->{
            if(destroyed||!finiteGate.accept(update))return;
            finiteInfo=update.info;finiteInfoEpoch=update.epoch;finiteNotice=update.notice;renderFinite();
        });
    }
    private boolean finiteCommandReady(){return canInput()&&finiteKnown()&&finiteInfo.canEdit();}
    private void chooseFinite(int desired){
        if(!finiteCommandReady()||!FiniteDemoContract.validItem(desired)||finiteInfo.selected==desired)return;
        beginFiniteCommand(false,desired);
    }
    private void craftFinite(){
        if(!finiteCommandReady()||!finiteInfo.canCraft())return;
        beginFiniteCommand(true,0);
    }
    private void beginFiniteCommand(boolean crafting,int id){
        if(input.hasPending(ACTION_PLACE|ACTION_REMOVE)){
            Toast.makeText(this,"先等待上一编辑请求处理，再操作库存",Toast.LENGTH_SHORT).show();return;
        }
        final long token=finiteGate.beginCommand();if(token==0)return;
        finiteNotice=crafting?"合成确认中…":"选择确认中…";renderFinite();
        try{view.queueEvent(()->renderer.finiteCommand(token,crafting,id));}
        catch(RuntimeException unavailable){publishFinite(finiteGate.publication(token,true,null,"库存操作未开始，点击同步"));}
    }
    private void renderFinite(){
        if(materialLabel==null||!finiteSlot())return;
        boolean known=finiteKnown(),pending=finiteGate.pending();FiniteDemoContract.Info info=known?finiteInfo:null;
        String selected=known?FiniteDemoContract.name(info.selected):"未确认";
        String text="有限库存 · 选择 "+selected;
        if(known)text+=info.needsReopen?" · 需重新读取":info.dirty?" · 未保存":" · 已保存";
        if(finiteNotice!=null&&!finiteNotice.isEmpty())text+="\n"+finiteNotice;
        materialLabel.setText(text);materialLabel.setContentDescription(text+"，点击同步库存");
        for(int id=1;id<=2;id++){
            Button b=materialSwatches[id];if(b==null)continue;
            boolean chosen=known&&info.selected==id;
            b.setText((chosen?"✓":"")+FiniteDemoContract.name(id)+" ×"+(known?Integer.toString(info.count(id)):"?"));
            b.setContentDescription(FiniteDemoContract.name(id)+(known?" 库存 "+info.count(id):" 库存未确认")+(chosen?"，原生选中":""));
            GradientDrawable bg=new GradientDrawable();bg.setColor(0xff000000|FiniteDemoContract.rgb(id));bg.setCornerRadius(dp(4));bg.setStroke(dp(chosen?3:1),chosen?Color.WHITE:0xff252525);
            b.setBackgroundTintList(null);b.setBackground(bg);b.setTextColor(id==FiniteDemoContract.AMBER?Color.BLACK:Color.WHITE);b.setSelected(chosen);
            b.setEnabled(canInput()&&known&&info.canEdit()&&!pending);
        }
        if(craftButton!=null)craftButton.setEnabled(canInput()&&known&&info.canCraft()&&!pending);
        if(placeAction!=null){placeAction.setText(known?"放置·余 "+info.count(info.selected):"放置·扣库存");placeAction.setEnabled(canInput()&&known&&info.canPlace()&&!pending);}
        if(removeAction!=null)removeAction.setEnabled(canInput()&&known&&info.canEdit()&&!pending);
        updateWorldButtons();
    }

    private void showStatus(String text, boolean usable) {
        final long epoch=worldEpoch.get();
        runOnUiThread(() -> {
            if (destroyed || status == null || epoch!=worldEpoch.get()) return;
            worldUsable=usable;status.setText(text);
            if(!usable && diagnostics != null) diagnostics.setText("网格本地诊断：尚未就绪");
            if(!usable){input.clear();materialHostReady=false;}
            updateWorldButtons();renderMaterial();updateSustainedControls();
        });
    }

    private static int requestedSlot(Intent intent){
        if(intent==null)return -1;
        try{Bundle extras=intent.getExtras();if(extras==null||!extras.containsKey(WorldSlotContract.EXTRA_SLOT))return 0;
            Object value=extras.get(WorldSlotContract.EXTRA_SLOT);return value instanceof Integer?(Integer)value:-1;
        }catch(RuntimeException invalid){return -1;}
    }
    private boolean typedSlot(){return WorldSlotGate.typedSlot(requestedSlot);}
    private boolean finiteSlot(){return requestedSlot==FiniteDemoContract.SLOT;}
    private boolean modernSlot(){return typedSlot()||finiteSlot();}
    private int materialLast(){return finiteSlot()?2:typedSlot()?CreativeMaterials.TYPED_LAST:CreativeMaterials.LAST;}
    private boolean validMaterial(int id){return CreativeMaterials.valid(id,typedSlot());}
    private boolean canInput(){return resumed&&worldUsable&&!leaving&&!loadingWorld&&!destroyed;}
    private void updateWorldButtons(){
        boolean usable=resumed&&worldUsable&&!leaving&&!loadingWorld&&(!finiteSlot()||!finiteGate.pending());
        if(save!=null)save.setEnabled(usable);
        if(load!=null)load.setEnabled(usable);
        if(menu!=null){menu.setEnabled(resumed&&!leaving&&!loadingWorld&&(!finiteSlot()||!finiteGate.pending()));menu.setText(leaving?"保存中…":activated?"保存并返回":"返回菜单");}
        if(packedToggle!=null)packedToggle.setEnabled(usable&&!modernSlot()&&!switchPending);
    }
    @Override public void onBackPressed(){requestMenu();}
    @Override protected void onNewIntent(Intent intent){
        super.onNewIntent(intent);
        // Never reuse a live GL Activity for a different slot or change its immutable requested slot.
        int next=requestedSlot(intent);
        if(next==requestedSlot)setIntent(intent);
        else Toast.makeText(this,"当前场景仍在使用，请保存并返回后重新打开所选槽位。",Toast.LENGTH_LONG).show();
    }
    private void returnToLauncher(){
        if(!resumed||destroyed||isFinishing())return;
        try{startActivity(new Intent(this,LauncherActivity.class));finish();}
        catch(RuntimeException unavailable){leaving=false;updateWorldButtons();renderMaterial();Toast.makeText(this,"无法返回菜单",Toast.LENGTH_SHORT).show();}
    }
    private void requestMenu(){
        if(!resumed||destroyed||leaving||loadingWorld||isFinishing()||backupPreparing||WORLD_DOCUMENT.busy())return;
        if(finiteSlot()&&finiteGate.pending()){Toast.makeText(this,"请等当前库存操作确认后保存并返回",Toast.LENGTH_SHORT).show();return;}
        if(!activated){
            new AlertDialog.Builder(this).setTitle("当前场景未确认")
                .setMessage("返回菜单不会保存或打开其他世界。若进程中仍有未保存编辑，退出进程可能丢失。")
                .setNegativeButton("留在此页",null).setPositiveButton("返回菜单",(d,w)->{
                    if(!resumed||destroyed||leaving||loadingWorld)return;
                    if(activated){Toast.makeText(this,"场景已就绪，请重新选择保存并返回。",Toast.LENGTH_SHORT).show();return;}
                    leaving=true;returnToLauncher();
                }).show();return;
        }
        if(requestedSlot==0&&autoSaveBlocked){
            new AlertDialog.Builder(this).setTitle("原始存档未通过校验")
                .setMessage("不会在返回时覆盖损坏旧档。可以返回菜单备份原文件；当前临时编辑只在进程内保留，进程退出可能丢失。")
                .setNegativeButton("留在当前世界",null).setPositiveButton("返回且不覆盖",(d,w)->{
                    if(!resumed||destroyed||leaving||loadingWorld)return;
                    leaving=true;input.clear();returnToLauncher();
                }).show();return;
        }
        leaving=true;input.clear();invalidateTiming();updateWorldButtons();renderMaterial();
        try{view.queueEvent(() -> {
            boolean saved=renderer.saveConfirmed(true,false);
            runOnUiThread(() -> {
                if(destroyed||isFinishing())return;
                if(saved&&resumed){returnToLauncher();return;}
                leaving=false;updateWorldButtons();renderMaterial();
                if(!saved&&resumed)Toast.makeText(this,"保存未确认，保留当前世界，请查看状态并重试。",Toast.LENGTH_LONG).show();
            });
        });}catch(RuntimeException unavailable){leaving=false;updateWorldButtons();renderMaterial();Toast.makeText(this,"保存请求未确认入队，未返回菜单",Toast.LENGTH_LONG).show();}
    }
    private void requestSave(){
        if(!canInput()||(finiteSlot()&&finiteGate.pending()))return;
        if(requestedSlot==0&&autoSaveBlocked){
            new AlertDialog.Builder(this).setTitle("替换无效原始存档？")
                .setMessage("原始旧档未通过校验。请先备份原始数据；此明确保存会用当前场景替换旧档。")
                .setNegativeButton("取消",null).setPositiveButton("确认保存",(d,w)->{
                    if(canInput())runWorldOperation(true,true);
                }).show();
        }else runWorldOperation(true,false);
    }
    private void requestReload(){
        if(!canInput()||(finiteSlot()&&finiteGate.pending()))return;
        new AlertDialog.Builder(this).setTitle("读取 "+WorldSlotContract.label(requestedSlot)+"？")
            .setMessage(finiteSlot()?"只读取本演示已提交的世界＋库存配对。成功读取会放弃未保存的方块、库存和合成变化，并重置视角及默认琥珀瓦选择。失败保留当前场景，不补充库存、不切换槽位。":"只读取本槽已保存状态。成功读取会放弃当前未保存方块编辑，并重置视角。失败时保留现有场景，不切换槽位。")
            .setNegativeButton("取消",null).setPositiveButton("确认读取",(d,w)->{
                if(canInput())runWorldOperation(false,false);
            }).show();
    }
    private void runWorldOperation(boolean writing,boolean allowBadLegacy){
        loadingWorld=true;input.clear();invalidateTiming();updateWorldButtons();renderMaterial();
        try{view.queueEvent(() -> {
            if(writing)renderer.saveConfirmed(true,allowBadLegacy);else renderer.load(true);
            runOnUiThread(() -> {if(!destroyed){loadingWorld=false;updateWorldButtons();renderMaterial();}});
        });}catch(RuntimeException unavailable){loadingWorld=false;updateWorldButtons();renderMaterial();Toast.makeText(this,"存档请求未确认入队",Toast.LENGTH_SHORT).show();}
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
        if(timingActive!=active){
            // Start dialog temporarily steals focus. An explicit armed token may wait briefly
            // for focus restoration; a started/dispatched run never survives focus loss.
            if(!active)interruptSustained(SustainedTiming.Reason.FOCUS_LOST,false);
            timingActive=active;invalidateTiming(null,false);
        }
    }

    private void invalidateTiming(){invalidateTiming(SustainedTiming.Reason.SCOPE_CHANGED,true);}
    private void invalidateTiming(SustainedTiming.Reason reason,boolean cancelArmed){
        if(reason!=null)interruptSustained(reason,cancelArmed);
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

    private VoxelApplication voxelApp(){return (VoxelApplication)getApplication();}
    private boolean canArmSustained(){return canInput()&&!switchPending&&!backupPreparing&&!WORLD_DOCUMENT.busy()
        &&!preparingSustainedExport&&pendingSustainedExport.isEmpty();}
    private void updateSustainedControls(){
        if(sustainedButton==null||destroyed)return;
        SustainedRunGate gate=voxelApp().sustainedGate;
        SustainedRunGate.Token token=gate.current();
        SustainedRunGate.Terminal last=gate.latest();
        if(token==null){
            sustainedButton.setText("持续测量");sustainedButton.setEnabled(canArmSustained());
            sustainedStatus.setText(last==null?"持续测量：手动开始":last.timing.valid?"持续测量：有效结果，可查看报告":"持续测量：未通过，原因可查看");
        }else if(token.owner==sustainedOwner&&token.phase==SustainedRunGate.Phase.RUNNING){
            sustainedButton.setText("停止测量");sustainedButton.setEnabled(resumed);
        }else{
            sustainedButton.setText(token.phase==SustainedRunGate.Phase.ARMED?"等待前台…":"测量处理中…");
            sustainedButton.setEnabled(false);sustainedStatus.setText("持续测量：等待原生确认或结束");
        }
        sustainedExportButton.setEnabled(resumed&&token==null&&last!=null&&!preparingSustainedExport&&pendingSustainedExport.isEmpty());
    }
    private void onSustainedButton(){
        if(!resumed||destroyed)return;
        SustainedRunGate gate=voxelApp().sustainedGate;
        SustainedRunGate.Token current=gate.owned(sustainedOwner);
        if(current!=null){
            if(gate.requestStop(current)){
                stopResourceTicks(current);updateSustainedControls();
                try{view.queueEvent(() -> renderer.stopSustained(current));}
                catch(RuntimeException unavailable){interruptSustained(SustainedTiming.Reason.INTERRUPTED,true);voxelApp().abandonSustained(current);updateSustainedControls();}
            }
            return;
        }
        if(gate.current()!=null||!canArmSustained())return;
        LinearLayout panel=new LinearLayout(this);panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(16),dp(8),dp(16),dp(8));
        TextView info=new TextView(this);info.setText("测量期间可正常操作；不改变渲染、回调节奏或画质。切换世界/路径、保存读取、失去焦点或暂停会使测量作废。有效停止前至少 30 秒，停止按原生回调线程实际处理时刻记录；结果是采样回调工作时间与间隔，不是呈现 FPS。只手动导出，新的结果替换本进程上一份结果。");panel.addView(info);
        android.widget.RadioGroup durations=new android.widget.RadioGroup(this);
        int[] seconds={30,60,120};int[] ids={View.generateViewId(),View.generateViewId(),View.generateViewId()};
        for(int i=0;i<3;i++){android.widget.RadioButton r=new android.widget.RadioButton(this);r.setId(ids[i]);r.setText(seconds[i]+" 秒");durations.addView(r);}
        durations.check(ids[0]);panel.addView(durations);
        CheckBox resources=new CheckBox(this);resources.setText("可选：每至少 10 秒读取一次进程 PSS 与热状态（非真实峰值/功耗）");resources.setChecked(false);panel.addView(resources);
        new AlertDialog.Builder(this).setTitle("持续前台性能测量").setView(panel)
            .setNegativeButton("取消",null).setPositiveButton("开始",(d,w)->{
                if(!canArmSustained()||gate.current()!=null)return;
                int selected=durations.getCheckedRadioButtonId();int duration=selected==ids[2]?120:selected==ids[1]?60:30;
                SustainedRunGate.Token token=gate.arm(sustainedOwner,duration,resources.isChecked(),requestedSlot,callbackTarget,packedUi,worldEpoch.get());
                if(token==null)return;
                updateSustainedControls();
                // Do not begin while the confirmation dialog owns focus. A real pause or
                // stage change cancels this arm; after a short failed handoff require another tap.
                view.post(this::maybeDispatchSustained);
                view.postDelayed(()->{if(gate.cancelStart(token)){updateSustainedControls();if(resumed&&!destroyed)Toast.makeText(this,"前台原生场景未确认，测量未开始",Toast.LENGTH_SHORT).show();}},3000);
            }).show();
    }
    private void maybeDispatchSustained(){
        if(destroyed||!resumed||!hasWindowFocus()||!timingActive)return;
        SustainedRunGate gate=voxelApp().sustainedGate;SustainedRunGate.Token token=gate.owned(sustainedOwner);
        if(token==null||token.phase!=SustainedRunGate.Phase.ARMED)return;
        if(!canArmSustained()||token.worldEpoch!=worldEpoch.get()||token.slot!=requestedSlot||token.pacing!=callbackTarget||token.packed!=packedUi){gate.cancelStart(token);updateSustainedControls();return;}
        final long dispatchEpoch=timingEpoch.get();
        if(gate.dispatch(token)){
            updateSustainedControls();
            try{view.queueEvent(()->renderer.startSustained(token,dispatchEpoch));}
            catch(RuntimeException unavailable){gate.cancelStart(token);updateSustainedControls();}
        }
    }
    private void interruptSustained(SustainedTiming.Reason reason,boolean cancelArmed){
        VoxelApplication app=voxelApp();SustainedRunGate.Token owned=app.sustainedGate.owned(sustainedOwner);
        if(owned==null)return;
        SustainedRunGate.Token token=app.sustainedGate.interrupt(owned,SystemClock.elapsedRealtimeNanos(),reason,cancelArmed);
        if(token!=null){
            if(view==null||renderer==null)app.abandonSustained(token);
            else try{view.queueEvent(()->renderer.finishInterruptedSustained(token));}catch(RuntimeException unavailable){app.abandonSustained(token);}
        }
        runOnUiThread(()->{if(!destroyed){stopResourceTicks(owned);updateSustainedControls();}});
    }
    private void startResourceTicks(SustainedRunGate.Token token){
        stopResourceTicks();if(!token.resources||!voxelApp().sustainedGate.resourceAllowed(token))return;
        sustainedResourceTickToken=token;sustainedResourceTick=new Runnable(){public void run(){
            if(destroyed||!resumed||!voxelApp().sustainedGate.resourceAllowed(token))return;
            voxelApp().requestSustainedResources(token);
            view.postDelayed(this,10_000L);
        }};sustainedResourceTick.run();
    }
    private void stopResourceTicks(){if(sustainedResourceTick!=null&&view!=null)view.removeCallbacks(sustainedResourceTick);sustainedResourceTick=null;sustainedResourceTickToken=null;}
    private void stopResourceTicks(SustainedRunGate.Token token){if(token!=null&&token==sustainedResourceTickToken)stopResourceTicks();}
    private static String reasonLabel(SustainedTiming.Reason reason){
        switch(reason){
            case TARGET_REACHED:return "达到目标时长";case USER_STOPPED:return "手动结束（实际时长）";
            case TOO_SHORT:return "不足 30 秒";case SCOPE_CHANGED:return "测量环境或存档操作改变";
            case FOCUS_LOST:return "失去焦点";case FRAME_FAILED:return "原生帧执行失败";
            case INTERRUPTED:return "暂停或退出中断";case INSUFFICIENT_SAMPLES:return "有效样本不足";
            case INVALID_CLOCK:return "时钟不连续";case INVALID_SAMPLE:return "样本无效";case LIMIT:return "计数达到上限";
            default:return "测量未确认";
        }
    }
    private static String pctRange(long lo,long hi){return lo<0||hi<0?"—":String.format(java.util.Locale.ROOT,"%.3f–%.3f",lo/1e6,hi/1e6);}
    private static String sustainedMetric(String title,SustainedTiming.Metric m){
        return title+"（"+m.count+" 样本） P50/95/99 ms："+pctRange(m.p50Low,m.p50High)+" / "+pctRange(m.p95Low,m.p95High)+" / "+pctRange(m.p99Low,m.p99High);
    }
    private void showSustainedResult(){
        SustainedRunGate gate=voxelApp().sustainedGate;SustainedRunGate.Terminal record=gate.latest();
        if(!resumed||destroyed||gate.current()!=null||record==null||preparingSustainedExport||!pendingSustainedExport.isEmpty())return;
        if(voxelApp().sustainedDocumentBusy()){Toast.makeText(this,"已有持续测量报告正在写入，请稍后再试",Toast.LENGTH_SHORT).show();return;}
        SustainedTiming.Result r=record.timing;
        String text=(r.valid?"有效":"无效，不作为性能成绩")+" · "+reasonLabel(r.reason)+"\n目标 "+r.targetSeconds+"s；观察窗口 "+(r.elapsedNs<0?"未确认":String.format(java.util.Locale.ROOT,"%.2fs",r.elapsedNs/1e9));
        if(r.valid){
            text+="\n成功回调 "+r.successfulCallbacks+"；每四次采一次，区间包住实际采样百分位（最多约6.25%宽度）。\n"+
                sustainedMetric("回调工作墙钟",r.wall)+"\n"+sustainedMetric("GL线程CPU",r.cpu)+"\n"+sustainedMetric("相邻回调间隔",r.interval)+
                String.format(java.util.Locale.ROOT,"\n首回调偏移 %.2fms / 末尾间隔 %.2fms / 完成证据延后 %.2fms；窗口内最大已观测起始间隔 %.2fms。边界未完整采样 %d。",r.firstCallbackStartOffsetNs/1e6,r.endFromLastCallbackStartNs/1e6,r.completionEvidenceLatenessNs/1e6,r.maxObservedStartGapNs/1e6,r.boundarySamplesOmitted);
            if(record.resources!=null){ResourceWindow.Summary m=record.resources;text+="\n低频资源：热状态 "+m.thermalCount+" 次，最高观测 "+(m.maxObservedThermal<0?"—":m.maxObservedThermal)+"；PSS "+m.pssCount+" 次，最高观测 "+(m.maxObservedPssKiB<0?"—":m.maxObservedPssKiB+" KiB")+"（不是峰值/功耗）。";}
        }
        text+="\n\n不是屏幕呈现 FPS；采样可能遗漏卡顿。只保存本地 JSON，不包含手机型号、唯一 ID 或世界文件。所选文档提供方可能同步。";
        ScrollView scroll=new ScrollView(this);TextView label=new TextView(this);label.setText(text);label.setTextIsSelectable(true);label.setPadding(dp(16),dp(8),dp(16),dp(8));scroll.addView(label);
        new AlertDialog.Builder(this).setTitle("持续测量报告").setView(scroll).setNegativeButton("关闭",null)
            .setPositiveButton("保存 JSON",(d,w)->exportSustained(record)).show();
    }
    private void exportSustained(SustainedRunGate.Terminal record){
        VoxelApplication app=voxelApp();
        if(!resumed||destroyed||app.sustainedGate.current()!=null||app.sustainedGate.latest()!=record||preparingSustainedExport||!pendingSustainedExport.isEmpty()||app.sustainedDocumentBusy())return;
        preparingSustainedExport=true;updateSustainedControls();
        app.preparePerformance(()->{
            String version=app.getPackageManager().getPackageInfo(app.getPackageName(),0).versionName;
            return SustainedReport.encode(version,record.timing,record.resources);
        },json->{
            preparingSustainedExport=false;if(destroyed||!resumed||isFinishing())return;updateSustainedControls();
            if(json==null||app.sustainedGate.latest()!=record||app.sustainedGate.current()!=null){Toast.makeText(this,"报告已失效，请重新查看",Toast.LENGTH_SHORT).show();return;}
            try{pendingSustainedExport=json;armedSustainedExport=json;startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/json").putExtra(Intent.EXTRA_TITLE,"opencore-voxel-sustained.json"),SUSTAINED_EXPORT);}
            catch(RuntimeException unavailable){if(pendingSustainedExport==armedSustainedExport)pendingSustainedExport="";armedSustainedExport="";updateSustainedControls();Toast.makeText(this,"无法打开文件选择器",Toast.LENGTH_SHORT).show();}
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
    private static JSONObject performanceJson(Context app,FrameTiming.Snapshot snap,String feedback,boolean includeDevice,boolean includeMemory,int slot)throws Exception{
        String version=app.getPackageManager().getPackageInfo(app.getPackageName(),0).versionName;
        JSONObject report=new JSONObject()
            .put("report_schema_version",2).put("kind","voxel_gl_callback_diagnostics")
            .put("app_version",version==null?"unknown":version)
            .put("sample_stride",FrameTiming.STRIDE).put("window_capacity",FrameTiming.CAPACITY)
            .put("min_samples_for_quantiles",FrameTiming.MIN_SAMPLES)
            .put("scope",FRAME_SCOPE).put("world_storage",slot==FiniteDemoContract.SLOT?"finite_nwp1":WorldSlotGate.typedSlot(slot)?"typed_vxs2":"legacy_vxl1");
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
            .put("renderer_path",slot==FiniteDemoContract.SLOT?"finite_baseline":WorldSlotGate.typedSlot(slot)?"typed_baseline":snap.packed?"packed_experimental":"original_baseline")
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
        if(modernSlot()||!canInput()||backupPreparing||inspectingWorld||WORLD_DOCUMENT.busy())return;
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
        if(modernSlot()||!canInput()||backupPreparing||WORLD_DOCUMENT.busy())return;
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
        if(modernSlot()||!canInput()||WORLD_DOCUMENT.busy())return;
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
        if(finiteSlot()&&!activated){Toast.makeText(this,"有限演示原生场景未确认，不能生成该模式报告",Toast.LENGTH_SHORT).show();return;}
        if(preparingPerformance){Toast.makeText(this,"正在准备报告",Toast.LENGTH_SHORT).show();return;}
        final FrameTiming.Snapshot snapshot=timingActive&&latestTimingEpoch==timingEpoch.get()?latestTiming:null;
        LinearLayout panel=new LinearLayout(this);panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(16),dp(8),dp(16),dp(8));
        TextView text=new TextView(this);
        text.setText((snapshot==null?"当前窗口暂无可用统计；可仅导出反馈。":
            (finiteSlot()?"有限演示浮点路径":typedSlot()?"类型化浮点路径":snapshot.packed?"实验紧凑路径":"原始对照路径")+" · "+snapshot.width+"×"+snapshot.height+"\n"+snapshot.display())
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
                app.preparePerformance(() -> performanceJson(app,snapshot,message,withDevice,withMemory,requestedSlot).toString(2),json -> {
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
        if(request==SUSTAINED_EXPORT){
            final String json=pendingSustainedExport;pendingSustainedExport="";armedSustainedExport="";updateSustainedControls();
            if(result!=RESULT_OK||data==null||data.getData()==null)return;
            if(json.isEmpty()){Toast.makeText(this,"持续报告已失效，请重新打开",Toast.LENGTH_SHORT).show();return;}
            boolean started=voxelApp().exportSustained(data.getData(),json,ok->{
                if(!destroyed){updateSustainedControls();Toast.makeText(this,ok?"已手动导出持续测量 JSON":"持续测量报告导出失败",Toast.LENGTH_SHORT).show();}
            });if(!started)Toast.makeText(this,"报告写入未开始，请稍后重试",Toast.LENGTH_SHORT).show();return;
        }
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
        if(modernSlot()||!canInput()||switchPending||packedToggle==null||!packedToggle.isEnabled())return;
        switchPending=true;interruptSustained(SustainedTiming.Reason.SCOPE_CHANGED,true);
        packedToggle.setEnabled(false);
        packedToggle.setText("切换渲染路径…");
        view.queueEvent(() -> renderer.setPacked(desired));
    }
    private void publishMode(boolean packed, boolean usable, boolean switched) {
        final long epoch=worldEpoch.get();
        runOnUiThread(() -> {
            if(destroyed || packedToggle==null||epoch!=worldEpoch.get())return;
            packedUi=packed;switchPending=false;
            packedToggle.setText(finiteSlot()?"有限演示浮点渲染":typedSlot()?"类型化浮点渲染":"实验紧凑网格：" + (packed?"开启":"关闭"));
            packedToggle.setEnabled(usable&&!modernSlot()&&canInput());
            diagnostics.setText(finiteSlot()?"有限演示原生浮点路径（不提供紧凑网格统计）":typedSlot()?"类型化原生浮点路径（不提供紧凑网格统计）":packed?"实验路径：等待真实网格诊断":"原始对照路径（非紧凑网格）");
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
                        if(canInput())input.look((x-lastX)*sensitivity,(y-lastY)*sensitivity);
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
        private FiniteDemoContract.Info lastFiniteNative;
        // GL thread only; allocate histogram on explicit accepted Start, not ordinary game launch.
        private SustainedTiming sustained;
        private SustainedRunGate.Token sustainedToken;
        private long sustainedStartNs;
        private long lastFrame, seenTimingEpoch=-1;
        private boolean cpuTimerAvailable=true;
        private int surfaceWidth,surfaceHeight;
        private boolean ready, sized, packed;
        private String loadNotice;
        GameRenderer(File dir){worldFile=new AtomicFile(new File(dir,"voxel-world.bin"));}
        @Override public void onSurfaceCreated(GL10 gl,EGLConfig config) {
            worldEpoch.incrementAndGet();ready=false;sized=false;packed=false;activated=false;worldUsable=false;lastFrame=0;loadNotice=null;lastFiniteNative=null;input.clear();
            requestMaterialSync();
            invalidateTiming();
            try {
                if(!WorldSlotGate.validSlot(requestedSlot)){showStatus("请求的世界槽位无效；未打开其它世界",false);return;}
                if(destroyed)return;
                System.loadLibrary("voxelpreview");
                if(!nativeSurfaceCreated()){showStatus("原生世界或 GLES 初始化失败",false);return;}
                final int activation=nativeActivateSlot(filesDirPath,requestedSlot);
                final int actual=nativeActiveSlot();
                if(!WorldSlotContract.confirmedActive(requestedSlot,activation,actual)){
                    showStatus("未打开 "+WorldSlotContract.label(requestedSlot)+"："+WorldSlotContract.error(activation==0?WorldSlotContract.INACTIVE:activation)+"；未切换到其他世界。",false);return;
                }
                boolean restoreFailed=false;
                if(!modernSlot()) {
                    boolean desired=packedOptIn;
                    boolean modeConfirmed=nativeSetPacked(desired);
                    packed=desired&&modeConfirmed;
                    if(!modeConfirmed){
                        packedOptIn=false;restoreFailed=true;
                        if(!nativeSetPacked(false)){
                            ready=false;showStatus("原始渲染路径未确认；未绘制或修改场景。",false);return;
                        }
                    }
                    // Do not authorize legacy saving before the requested renderer mode and startup restore.
                    activated=true;ready=true;
                    // Legacy snapshot is restored only on the first confirmed legacy activation in this process.
                    if(STARTUP_LOAD.compareAndSet(false,true)) load(false);
                    else if(autoSaveBlocked) loadNotice="旧存档未通过校验，自动覆盖仍已禁用。";
                }else {
                    activated=true;ready=true;
                    loadNotice=WorldSlotContract.label(requestedSlot)+(finiteSlot()?" · 有限库存/合成测试，不是完整生存；主动保存。":" · 已激活；请主动保存，后台不自动保存。");
                }
                publishMode(packed,false,!restoreFailed);
                showStatus("原生世界已激活，等待画面尺寸",false);
                if(restoreFailed) loadNotice=(loadNotice==null?"":loadNotice+"\n")+"实验路径恢复失败；使用原始对照路径。";
            }catch(Exception|LinkageError error){ready=false;activated=false;showStatus("原生初始化失败："+error.getClass().getSimpleName(),false);}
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
                showStatus(loadNotice==null?WorldSlotContract.label(requestedSlot)+" · 原创有限体素场景（非 Minecraft）":loadNotice,true);
                publishMode(packed,true,true);
            }catch(Exception|LinkageError error){ready=false;sized=false;lastFrame=0;invalidateTiming();showStatus("原生画面尺寸初始化失败",false);}
        }
        void startSustained(SustainedRunGate.Token token,long dispatchEpoch){
            if(sustainedToken!=null&&sustainedToken.phase==SustainedRunGate.Phase.DONE){sustained=null;sustainedToken=null;sustainedStartNs=0;}
            VoxelApplication app=voxelApp();SustainedRunGate gate=app.sustainedGate;
            if(token==null||token.phase!=SustainedRunGate.Phase.DISPATCHED||destroyed||!ready||!sized||leaving||loadingWorld||
                !timingActive||dispatchEpoch!=timingEpoch.get()||token.worldEpoch!=worldEpoch.get()||token.slot!=requestedSlot||
                token.pacing!=callbackTarget||token.packed!=packed||!activeConfirmed()||sustained!=null){
                cancelSustainedStart(token);return;
            }
            Object preparedIdentity=null;boolean activatedRun=false;
            try{
                SustainedTiming.Scope scope=new SustainedTiming.Scope(finiteSlot()?SustainedTiming.Storage.FINITE_NWP1:typedSlot()?SustainedTiming.Storage.TYPED_VXS2:SustainedTiming.Storage.LEGACY_VXL1,
                    finiteSlot()?SustainedTiming.Renderer.FINITE_BASELINE:typedSlot()?SustainedTiming.Renderer.TYPED_BASELINE:packed?SustainedTiming.Renderer.PACKED_EXPERIMENTAL:SustainedTiming.Renderer.ORIGINAL_BASELINE,
                    surfaceWidth,surfaceHeight,callbackTarget);
                long now=SystemClock.elapsedRealtimeNanos();SustainedTiming model=new SustainedTiming();
                if(!model.start(now,dispatchEpoch,scope,token.seconds)){cancelSustainedStart(token);return;}
                Object identity=model.runIdentity();preparedIdentity=identity;
                // Prepare optional resource window before activation; if foreground cancellation races,
                // exact identity closes this unused window without running any device read.
                app.beginSustainedResources(identity,now,now+token.seconds*SustainedTiming.SECOND,token.resources);
                if(!timingActive||dispatchEpoch!=timingEpoch.get()||!gate.activate(token,now,dispatchEpoch,scope,identity)){
                    app.cancelSustainedResources(identity);cancelSustainedStart(token);return;
                }
                activatedRun=true;sustained=model;sustainedToken=token;sustainedStartNs=now;
                runOnUiThread(()->{if(!destroyed&&gate.owned(sustainedOwner)==token&&token.phase==SustainedRunGate.Phase.RUNNING){
                    sustainedStatus.setText("持续测量：0 / "+token.seconds+" 秒");updateSustainedControls();startResourceTicks(token);
                }});
            }catch(RuntimeException unavailable){
                if(!activatedRun){if(preparedIdentity!=null)app.cancelSustainedResources(preparedIdentity);cancelSustainedStart(token);}
                else{app.sustainedGate.interrupt(token,SystemClock.elapsedRealtimeNanos(),SustainedTiming.Reason.INTERRUPTED,true);finishInterruptedSustained(token);}
            }
        }
        private void cancelSustainedStart(SustainedRunGate.Token token){
            final boolean cancelled=voxelApp().sustainedGate.cancelStart(token);
            runOnUiThread(()->{if(!destroyed){updateSustainedControls();if(cancelled&&resumed)Toast.makeText(MainActivity.this,"场景或焦点未确认，测量未开始",Toast.LENGTH_SHORT).show();}});
        }
        void stopSustained(SustainedRunGate.Token token){
            if(sustained==null||sustainedToken!=token)return;
            if(token.interrupted())finishInterruptedSustained(token);
            else{
                sustained.stop(SystemClock.elapsedRealtimeNanos(),timingEpoch.get());finishSustainedIfTerminal(token);
            }
        }
        void finishInterruptedSustained(SustainedRunGate.Token token){
            if(sustained==null||sustainedToken!=token)return;
            if(sustained.running())sustained.interrupt(token.abortAt,token.abort==null?SustainedTiming.Reason.INTERRUPTED:token.abort);
            finishSustainedIfTerminal(token);
        }
        private void finishSustainedIfTerminal(SustainedRunGate.Token token){
            if(sustained==null||sustainedToken!=token||sustained.running())return;
            VoxelApplication app=voxelApp();
            SustainedTiming.Result reserved=app.sustainedGate.reserveTerminal(token,sustained.result(),timingEpoch.get(),SystemClock.elapsedRealtimeNanos());
            sustained=null;sustainedToken=null;sustainedStartNs=0;
            if(reserved!=null)app.finishSustained(token,reserved);
            runOnUiThread(()->{if(!destroyed){stopResourceTicks(token);updateSustainedControls();}});
        }
        private void observeSustained(long now,long currentEpoch,boolean eligible,boolean sampled,long wallNs,long cpuNs){
            SustainedTiming session=sustained;SustainedRunGate.Token token=sustainedToken;
            if(session==null||token==null)return;
            if(token.interrupted()){finishInterruptedSustained(token);return;}
            if(!eligible)session.interrupt(now,SustainedTiming.Reason.SCOPE_CHANGED);
            else session.successfulCallback(now,currentEpoch,sampled,wallNs,cpuNs);
            if(!session.running())finishSustainedIfTerminal(token);
        }
        private void publishSustainedProgress(long now){
            if(sustained==null||sustainedToken==null||!sustained.running())return;
            final SustainedRunGate.Token token=sustainedToken;
            final long elapsed=Math.max(0,Math.min(token.seconds,(now-sustainedStartNs)/SustainedTiming.SECOND));
            runOnUiThread(()->{
                if(!destroyed&&voxelApp().sustainedGate.owned(sustainedOwner)==token&&token.phase==SustainedRunGate.Phase.RUNNING){
                    sustainedStatus.setText("持续测量："+elapsed+" / "+token.seconds+" 秒");
                }
            });
        }
        @Override public void onDrawFrame(GL10 gl) {
            if(!ready||!sized||leaving||loadingWorld||destroyed)return;
            final long now=SystemClock.elapsedRealtimeNanos();
            final long epoch=timingEpoch.get();
            if(seenTimingEpoch!=epoch){timings.reset();seenTimingEpoch=epoch;}
            final boolean active=timingActive;
            final boolean sample=active&&timings.begin(now);
            final long cpuBegin=sample&&cpuTimerAvailable?threadCpuTime():-1;
            float dt=lastFrame==0?0f:Math.max(0f,Math.min(0.05f,(float)((now-lastFrame)/1e9)));
            lastFrame=now;
            input.consume(controls,action);
            final boolean finite=finiteSlot();
            final long finiteActionEpoch=finite&&(action[0]&(ACTION_PLACE|ACTION_REMOVE))!=0?finiteGate.currentEpoch():0;
            try{
                int result=nativeFrame(dt,controls[0],controls[1],controls[2],controls[3],action[0]);
                if(result!=0){ready=false;invalidateTiming(SustainedTiming.Reason.FRAME_FAILED,true);showStatus("原生帧执行错误："+result,false);return;}
                final boolean eligible=active&&timingActive&&timingEpoch.get()==epoch;
                long wallDelta=0,cpuDelta=-1;
                if(eligible&&sample){
                    long cpuEnd=cpuBegin>=0?threadCpuTime():-1;
                    long wallEnd=SystemClock.elapsedRealtimeNanos();
                    if(cpuBegin<0||cpuEnd<cpuBegin)cpuTimerAvailable=false;
                    cpuDelta=cpuBegin>=0&&cpuEnd>=cpuBegin?cpuEnd-cpuBegin:-1;
                    wallDelta=wallEnd-now;
                    timings.complete(wallDelta,cpuDelta);
                }
                // Reuse the SAME existing stride and measured values. Only an explicitly started
                // model sees successful in-scope callbacks; its terminal path alone reads a clock.
                if(sustained!=null)observeSustained(now,timingEpoch.get(),eligible&&timingActive,sample,wallDelta,cpuDelta);
                if(eligible)maybePublishTiming(now,epoch);
                if(packed) sampleStats(now);
                // Query only requested synchronization after successful game work; preserve the
                // existing callback-start clock and timing-work boundary.
                if(finite){
                    final long syncToken=finiteGate.pollSync();
                    if(finiteActionEpoch!=0){
                        FiniteDemoContract.Info before=lastFiniteNative,after=readFiniteNative();
                        publishFinite(finiteGate.publication(finiteActionEpoch,false,after,FiniteDemoContract.actionLabel(action[0],before,after)));
                        if(syncToken!=0&&syncToken!=finiteActionEpoch)publishFinite(finiteGate.publication(syncToken,false,after,after==null?"库存未确认，点击同步":""));
                    }else if(syncToken!=0){
                        FiniteDemoContract.Info after=readFiniteNative();publishFinite(finiteGate.publication(syncToken,false,after,after==null?"库存未确认，点击同步":""));
                    }
                }else{
                    final long materialToken=materialGate.pollSync();
                    if(materialToken!=0)syncMaterial(materialToken);
                }
            }catch(Exception|LinkageError e){ready=false;invalidateTiming(SustainedTiming.Reason.FRAME_FAILED,true);showStatus("原生帧执行失败："+e.getClass().getSimpleName(),false);}
        }
        private FiniteDemoContract.Info readFiniteNative(){
            FiniteDemoContract.Info info=null;
            if(finiteSlot())try{info=FiniteDemoContract.checkedInfo(nativeFiniteInfo());}catch(RuntimeException|LinkageError unavailable){}
            lastFiniteNative=info;return info;
        }
        void finiteCommand(long token,boolean crafting,int id){
            if(!finiteGate.current(token))return;
            if(!finiteSlot()||!ready||!sized||destroyed||leaving||loadingWorld||!timingActive||!activeConfirmed()){
                publishFinite(finiteGate.publication(token,true,null,"有限场景未确认"));return;
            }
            FiniteDemoContract.Info before=readFiniteNative();
            if(!finiteGate.current(token))return;
            if(!timingActive||destroyed||leaving||loadingWorld){publishFinite(finiteGate.publication(token,true,before,"前台变化，库存操作未执行"));return;}
            int result=WorldSlotContract.INTERNAL;
            if(before==null)result=WorldSlotContract.INCOMPATIBLE;
            else if(before.needsReopen)result=FiniteDemoContract.NEEDS_REOPEN;
            else if(crafting&&!before.canCraft())result=FiniteDemoContract.INSUFFICIENT;
            else if(!crafting&&!FiniteDemoContract.validItem(id))result=WorldSlotContract.INVALID;
            else try{result=crafting?nativeCraftFinite():nativeFiniteSelect(id);}catch(RuntimeException|LinkageError unavailable){}
            FiniteDemoContract.Info after=readFiniteNative();
            boolean confirmed=crafting?FiniteDemoContract.craftConfirmed(result,before,after):FiniteDemoContract.selectionConfirmed(result,id,before,after);
            String notice=confirmed?(crafting?"合成已确认：2 板岩 → 1 琥珀瓦":"原生选择已确认"):
                result==0?"操作返回成功，但库存变化未确认，请同步":"操作未确认："+WorldSlotContract.error(result);
            publishFinite(finiteGate.publication(token,true,after,notice));
        }
        private void publishFiniteState(FiniteDemoContract.Info actual,String notice){
            long token=finiteGate.requestSync();finiteGate.consumeSync(token);
            publishFinite(finiteGate.publication(token,false,actual,notice));
        }
        private int getConfirmedMaterial(){
            try{return CreativeMaterials.confirmed(nativeGetMaterial(),typedSlot());}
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
            boolean confirmed=CreativeMaterials.selectionConfirmed(desired,set,actual,typedSlot());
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
            publishSustainedProgress(frameStart);
        }
        void setPacked(boolean desired) {
            invalidateTiming();
            if(modernSlot()||!ready||!sized) { publishMode(packed,false,false); return; }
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
            if(!ready||modernSlot()||!activeConfirmed())return null;
            try{
                byte[] snapshot=nativeSave();
                WorldBackup.inspect(snapshot);
                return snapshot;
            }catch(Exception|LinkageError invalid){return null;}
        }
        private boolean activeConfirmed(){
            if(!activated)return false;
            try{return nativeActiveSlot()==requestedSlot;}
            catch(RuntimeException|LinkageError unavailable){return false;}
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
        void save(boolean manual){saveConfirmed(manual,false);}
        boolean saveConfirmed(boolean manual,boolean allowBadLegacy){
            invalidateTiming();lastFrame=0;
            if(!activeConfirmed()){if(manual)showStatus("当前槽位未确认，未写入任何存档",false);return false;}
            if(finiteSlot()){
                if(!manual)return false;
                FiniteDemoContract.Info before=readFiniteNative();int result=WorldSlotContract.INTERNAL;
                if(before==null)result=WorldSlotContract.INCOMPATIBLE;
                else if(before.needsReopen)result=FiniteDemoContract.NEEDS_REOPEN;
                else try{result=nativeSaveFiniteDemo();}catch(RuntimeException|LinkageError unavailable){result=WorldSlotContract.IO;}
                FiniteDemoContract.Info after=readFiniteNative();boolean saved=FiniteDemoContract.saveConfirmed(result,before,after);
                publishFiniteState(after,saved?"世界和库存配对已保存":result==0?"保存返回成功，库存未确认":"保存未确认："+WorldSlotContract.error(result));
                showStatus(saved?"有限演示配对已保存；视角不保存":"有限演示保存未确认："+(result==0?"库存状态未确认":WorldSlotContract.error(result))+"。保留当前场景，不自动切换。",ready&&sized);
                return saved;
            }
            if(typedSlot()){
                if(!manual)return false; // typed saves require explicit user action.
                int result;
                try{result=nativeSaveTypedSlot(filesDirPath,requestedSlot);}
                catch(RuntimeException|LinkageError unavailable){result=WorldSlotContract.IO;}
                if(result==WorldSlotContract.OK){showStatus(WorldSlotContract.label(requestedSlot)+" 已原生保存；视角不保存",ready&&sized);return true;}
                showStatus("类型化保存未确认："+WorldSlotContract.error(result)+"。保留当前场景；不自动切换。",ready&&sized);return false;
            }
            if(autoSaveBlocked&&!allowBadLegacy){if(manual)showStatus("已保护无效旧档；请先备份并主动确认替换。",ready&&sized);return false;}
            FileOutputStream stream=null;
            try{
                byte[] snapshot=nativeSave();
                WorldBackup.inspect(snapshot);
                stream=worldFile.startWrite();
                stream.write(snapshot);
                worldFile.finishWrite(stream);
                stream=null;
                // AtomicFile may only log an I/O failure; read back exact bytes before showing success.
                byte[] verified=readSnapshot();
                if(!java.util.Arrays.equals(snapshot,verified))throw new IOException("save mismatch");
                autoSaveBlocked=false;
                if(manual)showStatus("方块已保存（"+snapshot.length+" 字节）；视角不保存",ready&&sized);
                return true;
            }catch(Exception|LinkageError error){
                if(stream!=null)worldFile.failWrite(stream);
                if(manual)showStatus("原始保存失败，未确认新存档",ready&&sized);
                return false;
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
            invalidateTiming();lastFrame=0;
            if(!ready||!activeConfirmed()){if(manual)showStatus("当前槽位未确认，无法读取",false);return;}
            if(finiteSlot()){
                if(!manual)return;
                int result;
                try{result=nativeReloadFiniteDemo(true);}catch(RuntimeException|LinkageError unavailable){result=WorldSlotContract.IO;}
                FiniteDemoContract.Info after=readFiniteNative();boolean loaded=FiniteDemoContract.reloadConfirmed(result,after);
                if(loaded){input.clear();lastFrame=0;loadNotice="有限演示已读取配对；视角及选择重置";}
                String notice=loaded?loadNotice:result==0?"读取返回成功，但库存未确认，请同步":"配对读取未确认："+WorldSlotContract.error(result)+"；当前场景保留。";
                publishFiniteState(after,notice);showStatus(notice,sized);return;
            }
            if(typedSlot()){
                if(!manual)return; // activation handles first load; never reload typed state on context recreation.
                int result;
                try{result=nativeReloadTypedSlot(filesDirPath,requestedSlot);}
                catch(RuntimeException|LinkageError unavailable){result=WorldSlotContract.IO;}
                if(result==WorldSlotContract.OK){
                    input.clear();requestMaterialSync();loadNotice=WorldSlotContract.label(requestedSlot)+" 已读取；视角恢复默认";
                    showStatus(loadNotice,sized);
                }else showStatus("类型化读取未确认："+WorldSlotContract.error(result)+"。保留当前场景，不自动切换。",sized);
                return;
            }
            File base=worldFile.getBaseFile();
            if(!base.exists()&&!new File(base.getPath()+".bak").exists()){
                if(new File(base.getPath()+".new").exists()){
                    autoSaveBlocked=true;loadNotice="原始旧档存在未提交临时文件，自动覆盖已禁用。";showStatus(loadNotice,sized);
                }else if(manual)showStatus("还没有本地存档",sized);
                return;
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
