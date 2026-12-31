package io.opencore.voxelpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.opengl.GLSurfaceView;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.AtomicFile;
import android.view.Gravity;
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

    private static final int EXIT_EXPORT = 184;
    private static String pendingExitExport = "";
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
    private TextView status, diagnostics;
    private Button save, load, packedToggle;
    private boolean packedUi, switchPending;
    private boolean resumed;
    private volatile boolean destroyed;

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
        view.setRenderer(renderer);
        view.setRenderMode(GLSurfaceView.RENDERMODE_CONTINUOUSLY);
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
        title.setText("OpenCore · Rust 体素世界预览 0.3");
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
        rightTop.addView(packedToggle);
        packedToggle.setOnClickListener(v -> {
            if(!resumed || switchPending) return;
            if(packedUi) requestPacked(false);
            else new android.app.AlertDialog.Builder(this)
                .setTitle("开启实验紧凑网格？")
                .setMessage("该路径与原始路径共享同一世界和存档。云端对照出现极少数单像素边缘差异，尚未完成手机真机验证。可随时关闭，恢复原始路径。")
                .setNegativeButton("取消",null)
                .setPositiveButton("开启实验",(d,w) -> requestPacked(true)).show();
        });
        Button exitReport=smallButton("本地退出诊断");
        exitReport.setOnClickListener(v -> showExitReport());
        rightTop.addView(exitReport);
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
        actions.addView(action("放置方块",ACTION_PLACE));
        FrameLayout.LayoutParams actionPos = new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT);
        actionPos.setMargins(0,0,dp(10),dp(10));
        root.addView(actions,actionPos);

        setContentView(root);
        root.requestApplyInsets();
    }

    @Override protected void onResume() {
        super.onResume();
        resumed=true;
        view.onResume();
    }
    @Override protected void onPause() {
        resumed=false;
        input.clear();
        // GLSurfaceView executes queued events on its GL thread. No separate latch or UI-thread disk I/O.
        if (view != null) {
            view.queueEvent(() -> renderer.save(false));
            view.onPause();
        }
        super.onPause();
    }
    @Override protected void onDestroy() {
        destroyed=true;
        input.clear();
        super.onDestroy();
    }
    @Override public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (!hasFocus) input.clear();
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
        b.setOnClickListener(v -> { if(resumed) input.pulse(flag); });
        return b;
    }
    private void showStatus(String text, boolean usable) {
        runOnUiThread(() -> {
            if (destroyed || status == null) return;
            status.setText(text);
            if(!usable && diagnostics != null) diagnostics.setText("网格本地诊断：尚未就绪");
            save.setEnabled(usable);
            load.setEnabled(usable);
            if(packedToggle!=null)packedToggle.setEnabled(usable && !switchPending);
        });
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
        private long lastFrame;
        private boolean ready, sized, packed;
        private String loadNotice;
        GameRenderer(File dir){worldFile=new AtomicFile(new File(dir,"voxel-world.bin"));}
        @Override public void onSurfaceCreated(GL10 gl,EGLConfig config) {
            ready=false;sized=false;packed=false;lastFrame=0;loadNotice=null;input.clear();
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
            if(!ready||width<=0||height<=0)return;
            try{
                nativeResize(width,height);sized=true;lastFrame=0;
                showStatus(loadNotice == null ? "原生世界已就绪 · 原创有限体素场景（非 Minecraft）" : loadNotice,true);
                publishMode(packed,true,true);
            }catch(Exception|LinkageError error){ready=false;sized=false;showStatus("原生画面尺寸初始化失败",false);}
        }
        @Override public void onDrawFrame(GL10 gl) {
            if(!ready||!sized)return;
            final long now=SystemClock.elapsedRealtimeNanos();
            float dt=lastFrame==0?0f:Math.max(0f,Math.min(0.05f,(float)((now-lastFrame)/1e9)));
            lastFrame=now;
            input.consume(controls,action);
            try{
                int result=nativeFrame(dt,controls[0],controls[1],controls[2],controls[3],action[0]);
                if(result!=0){ready=false;showStatus("原生帧执行错误："+result,false);}
                else if(packed) sampleStats(now);
            }catch(Exception|LinkageError e){ready=false;showStatus("原生帧执行失败："+e.getClass().getSimpleName(),false);}
        }
        void setPacked(boolean desired) {
            if(!ready || !sized) { publishMode(packed,false,false); return; }
            try {
                boolean ok=nativeSetPacked(desired);
                if(ok) { packed=desired;packedOptIn=desired; }
                publishMode(packed,true,ok);
            } catch(Exception | LinkageError error) {
                publishMode(packed,true,false);
            }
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
                input.clear();lastFrame=0;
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
