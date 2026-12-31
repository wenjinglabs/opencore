package io.opencore.voxelpreview;

import android.app.Activity;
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

    private static final int MAX_SAVE = 64 * 1024;
    // Rust world persists across EGL context/Activity recreation in one process.
    private static final java.util.concurrent.atomic.AtomicBoolean STARTUP_LOAD =
        new java.util.concurrent.atomic.AtomicBoolean(false);
    private static volatile boolean autoSaveBlocked;
    private static final int MOVE_LEFT = 1, MOVE_RIGHT = 2, MOVE_FORWARD = 4, MOVE_BACK = 8;
    private static final int ACTION_REMOVE = 1, ACTION_PLACE = 2, ACTION_JUMP = 4;
    private final Input input = new Input();
    private GameView view;
    private GameRenderer renderer;
    private TextView status;
    private Button save, load;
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
        title.setText("OpenCore · Rust 体素世界预览");
        title.setTextSize(14);
        top.addView(title);
        status = new TextView(this);
        status.setTextColor(Color.WHITE);
        status.setTextSize(12);
        status.setText("初始化 OpenGL ES 3 与原生世界…");
        top.addView(status);
        FrameLayout.LayoutParams header = new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.LEFT);
        header.setMargins(dp(8),dp(8),dp(8),0);
        root.addView(top,header);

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
        root.addView(files,filePos);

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
            save.setEnabled(usable);
            load.setEnabled(usable);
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
        private boolean ready, sized;
        private String loadNotice;
        GameRenderer(File dir){worldFile=new AtomicFile(new File(dir,"voxel-world.bin"));}
        @Override public void onSurfaceCreated(GL10 gl,EGLConfig config) {
            ready=false;sized=false;lastFrame=0;loadNotice=null;input.clear();
            try {
                System.loadLibrary("voxelpreview");
                ready=nativeSurfaceCreated();
                if(!ready){showStatus("原生世界或 GLES 初始化失败",false);return;}
                showStatus("原生世界已初始化，等待画面尺寸",false);
                // A successful GL initialization is not a fresh world if this process already ran.
                // Only the first initialized context may restore the persistent snapshot automatically.
                if(STARTUP_LOAD.compareAndSet(false,true)) load(false);
                else if(autoSaveBlocked) loadNotice="旧存档未通过校验，自动覆盖仍已禁用。";
            }catch(Exception|LinkageError error){ready=false;showStatus("原生初始化失败："+error.getClass().getSimpleName(),false);}
        }
        @Override public void onSurfaceChanged(GL10 gl,int width,int height) {
            if(!ready||width<=0||height<=0)return;
            try{
                nativeResize(width,height);sized=true;lastFrame=0;
                showStatus(loadNotice == null ? "原生世界已就绪 · 原创有限体素场景（非 Minecraft）" : loadNotice,true);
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
            }catch(Exception|LinkageError e){ready=false;showStatus("原生帧执行失败："+e.getClass().getSimpleName(),false);}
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
