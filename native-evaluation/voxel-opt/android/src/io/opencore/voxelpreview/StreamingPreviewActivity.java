package io.opencore.voxelpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.opengl.GLSurfaceView;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.Choreographer;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.*;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;
import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** Independent generated original signed-world read-only preview. Not an import, game save or network route. */
public final class StreamingPreviewActivity extends Activity {
    private static native long nativeStreamingOpen(int seed,int centerX,int centerZ);
    private static native int nativeStreamingRendererCreate(long session,long generation);
    private static native int nativeStreamingFrame(long session,long generation,float dt,float strafe,float forward,float yawDelta,float pitchDelta,int width,int height);
    private static native int nativeStreamingMove(long session,long generation,int centerX,int centerZ,int mode);
    private static native long[] nativeStreamingInfo(long session);
    private static native int nativeStreamingRelease(long session,long generation);
    private static native int nativeStreamingAbandon(long session,long generation);
    private static native int nativeStreamingClose(long session);
    private static final StreamingNativeContract.Api NATIVE=new StreamingNativeContract.Api(){
        public long open(int s,int x,int z){return nativeStreamingOpen(s,x,z);}
        public int rendererCreate(long s,long g){return nativeStreamingRendererCreate(s,g);}
        public int frame(long s,long g,float dt,float x,float z,float yaw,float pitch,int w,int h){return nativeStreamingFrame(s,g,dt,x,z,yaw,pitch,w,h);}
        public int move(long s,long g,int x,int z,int m){return nativeStreamingMove(s,g,x,z,m);}
        public long[] info(long s){return nativeStreamingInfo(s);}
        public int release(long s,long g){return nativeStreamingRelease(s,g);}
        public int abandon(long s,long g){return nativeStreamingAbandon(s,g);}
        public int close(long s){return nativeStreamingClose(s);}
    };
    static StreamingNativeContract.Api benchmarkApi(){return NATIVE;}
    private final StreamingInput input=new StreamingInput();
    private final CallbackPacer pacer=new CallbackPacer();
    private final Choreographer.FrameCallback pacingFrame=this::pace;
    private StreamingEntryGate.Entry entry;
    private StreamingRoute route;
    private WalkView view;
    private SceneRenderer renderer;
    private TextView status,counts,position,pacingLabel;
    private final java.util.ArrayList<Button> actions=new java.util.ArrayList<>();
    private volatile boolean destroyed,resumed,surfaceRunning;
    private boolean opened,pacingActive,pacingPosted,movePending;
    private int callbackTarget,renderMode=-1;
    private long diagnosticRequest;
    private boolean diagnosticPending;
    private Button diagnostics;

    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        entry=StreamingPreviewLaunch.GATE.claim();
        if(entry==null){waiting("漫游会话未授权或已失效。请返回启动器重新开始。");return;}
        route=new StreamingRoute(NATIVE);
        waiting("正在生成有界原创只读窗口…");
        StreamingPreviewLaunch.CPU.execute(()->{
            int code;
            try{System.loadLibrary("voxelpreview");code=route.openWorker();}
            catch(RuntimeException|LinkageError unavailable){code=INTERNAL;}
            final int result=code;runOnUiThread(()->{
                if(destroyed||isFinishing()||!StreamingPreviewLaunch.GATE.active(entry))return;
                opened=result==OK;
                if(!opened){waiting("原生漫游未打开："+StreamingNativeContract.status(result)+"（"+result+"）。未触碰其他世界。");return;}
                if(resumed)installScene();
            });
        });
    }
    private void waiting(String text){
        LinearLayout panel=new LinearLayout(this);panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(20),dp(20),dp(20),dp(20));
        TextView label=new TextView(this);label.setText(text);label.setTextSize(16);panel.addView(label);
        Button close=new Button(this);close.setText("返回启动器");close.setOnClickListener(v->finish());panel.addView(close);setContentView(panel);
    }
    private void installScene(){
        if(!opened||destroyed||!resumed||view!=null)return;
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        FrameLayout root=new FrameLayout(this);root.setBackgroundColor(Color.BLACK);root.setMotionEventSplittingEnabled(true);
        root.setOnApplyWindowInsetsListener((v,insets)->{
            if(Build.VERSION.SDK_INT>=30){android.graphics.Insets safe=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());v.setPadding(safe.left,safe.top,safe.right,safe.bottom);}
            else v.setPadding(insets.getSystemWindowInsetLeft(),insets.getSystemWindowInsetTop(),insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());return insets;
        });
        view=new WalkView(this);view.setEGLContextClientVersion(3);view.setEGLConfigChooser(8,8,8,8,16,0);view.setPreserveEGLContextOnPause(false);
        renderer=new SceneRenderer();callbackTarget=PacingSettings.read(this);pacer.configure(callbackTarget);
        route.foreground(resumed&&hasWindowFocus());surfaceRunning=true;
        view.setRenderer(renderer);applySurfaceMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        root.addView(view,new FrameLayout.LayoutParams(-1,-1));
        LinearLayout top=new LinearLayout(this);top.setOrientation(LinearLayout.VERTICAL);top.setBackgroundColor(0xa0000000);top.setPadding(dp(8),dp(4),dp(8),dp(4));
        TextView title=text("原创有界区块漫游 · 只读",16);title.setTypeface(Typeface.DEFAULT,Typeface.BOLD);top.addView(title);
        top.addView(text("3×3 区块 / 一层 · 原创生成，不是 Minecraft 导入或存档",12));
        status=text("等待原生画面",13);position=text("窗口及站位待确认",12);counts=text("面数待实际绘制",12);
        top.addView(status);top.addView(position);top.addView(counts);
        top.addView(text("暂缓面不绘制；不支持状态和未知外界为阻挡，不是空气。",12));
        pacingLabel=text("回调请求："+PacingSettings.describe(callbackTarget)+"（非呈现 FPS）",11);top.addView(pacingLabel);
        diagnostics=button("本地诊断快照");diagnostics.setOnClickListener(v->requestDiagnostics());top.addView(diagnostics);
        FrameLayout.LayoutParams topPos=new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.LEFT);topPos.setMargins(dp(8),dp(8),0,0);root.addView(top,topPos);
        LinearLayout dpad=new LinearLayout(this);dpad.setOrientation(LinearLayout.VERTICAL);dpad.setGravity(Gravity.CENTER_HORIZONTAL);
        dpad.addView(hold("前进",StreamingInput.FORWARD));LinearLayout pair=row();pair.addView(hold("左移",StreamingInput.LEFT));pair.addView(hold("右移",StreamingInput.RIGHT));dpad.addView(pair);dpad.addView(hold("后退",StreamingInput.BACK));
        FrameLayout.LayoutParams dpPos=new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.LEFT);dpPos.setMargins(dp(8),0,0,dp(8));root.addView(dpad,dpPos);
        LinearLayout windows=new LinearLayout(this);windows.setOrientation(LinearLayout.VERTICAL);windows.setBackgroundColor(0xa0000000);
        windows.addView(text("显式移动窗口 · 保持站位",12));LinearLayout wx=row();wx.addView(shift("西窗",-1,0));wx.addView(shift("东窗",1,0));windows.addView(wx);
        LinearLayout wz=row();wz.addView(shift("北窗",0,-1));wz.addView(shift("南窗",0,1));windows.addView(wz);
        Button teleport=button("传送当前窗中心");teleport.setOnClickListener(v->requestWindow(0,0,TELEPORT));windows.addView(teleport);actions.add(teleport);
        LinearLayout nav=row();Button recreate=button("重建画面"),close=button("返回");recreate.setOnClickListener(v->recreateSurface());close.setOnClickListener(v->finish());nav.addView(recreate);nav.addView(close);windows.addView(nav);
        FrameLayout.LayoutParams winPos=new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT);winPos.setMargins(0,0,dp(8),dp(8));root.addView(windows,winPos);
        setContentView(root);root.requestApplyInsets();refreshControls();updatePacing();
    }
    private LinearLayout row(){LinearLayout a=new LinearLayout(this);a.setOrientation(LinearLayout.HORIZONTAL);a.setGravity(Gravity.CENTER);return a;}
    private int dp(float v){return Math.round(getResources().getDisplayMetrics().density*v);}
    private TextView text(String s,int sp){TextView t=new TextView(this);t.setText(s);t.setTextSize(sp);t.setTextColor(Color.WHITE);return t;}
    private Button button(String s){Button b=new Button(this);b.setAllCaps(false);b.setText(s);b.setTextSize(12);b.setMinHeight(dp(40));b.setMinimumHeight(dp(40));return b;}
    private Button hold(String s,int bit){Button b=button(s);actions.add(b);b.setOnTouchListener((v,e)->{
        if(e.getActionMasked()==MotionEvent.ACTION_DOWN){if(canWalk()){input.hold(bit,true);v.setPressed(true);}return true;}
        if(e.getActionMasked()==MotionEvent.ACTION_UP||e.getActionMasked()==MotionEvent.ACTION_CANCEL){input.hold(bit,false);v.setPressed(false);return true;}
        return true;
    });return b;}
    private Button shift(String s,int dx,int dz){Button b=button(s);actions.add(b);b.setOnClickListener(v->requestWindow(dx,dz,KEEP_POSE));return b;}
    private boolean canWalk(){return resumed&&!destroyed&&hasWindowFocus()&&surfaceRunning&&!movePending&&route!=null&&route.canWalk(route.context());}
    private void refreshControls(){boolean active=canWalk();for(Button b:actions)b.setEnabled(active);if(diagnostics!=null)diagnostics.setEnabled(active&&!diagnosticPending);}
    private void cancelDiagnostics(){diagnosticRequest++;diagnosticPending=false;}
    /** One explicit, fresh native read serialized with frame/move work; no idle query or upload. */
    private void requestDiagnostics(){
        if(!canWalk()||diagnosticPending)return;
        final StreamingRoute.Context c=route.context();final long request=++diagnosticRequest;final int target=callbackTarget;
        diagnosticPending=true;refreshControls();
        try{view.queueEvent(()->{
            Info snapshot=route.diagnosticSnapshot(c);
            runOnUiThread(()->{
                if(request!=diagnosticRequest||destroyed)return;
                diagnosticPending=false;refreshControls();
                if(!resumed||!hasWindowFocus()||route.context()!=c)return;
                if(snapshot==null||!route.canWalk(c)){
                    Toast.makeText(this,"原生有效绘制未确认，未生成诊断",Toast.LENGTH_SHORT).show();
                    if(route.info()==null)publish(c,"未确认当前原生绘制，旧诊断不可用");return;
                }
                String version="unknown";try{version=getPackageManager().getPackageInfo(getPackageName(),0).versionName;}catch(Exception unavailable){}
                String json=StreamingSnapshot.json(snapshot,version,target);
                if(json==null){Toast.makeText(this,"诊断快照校验失败",Toast.LENGTH_SHORT).show();return;}
                showDiagnostic(json);
            });
        });}catch(RuntimeException unavailable){cancelDiagnostics();refreshControls();Toast.makeText(this,"诊断未入队",Toast.LENGTH_SHORT).show();}
    }
    private void showDiagnostic(String json){
        LinearLayout panel=new LinearLayout(this);panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(16),dp(10),dp(16),dp(10));
        TextView note=new TextView(this);note.setText("最后一次原生成功绘制的瞬时数据，非呈现 FPS、非整机/进程内存或物理 GPU 占用。仅在本机查看；复制后由你决定是否分享。");panel.addView(note);
        ScrollView scroll=new ScrollView(this);TextView body=new TextView(this);body.setTypeface(Typeface.MONOSPACE);body.setTextSize(12);body.setTextIsSelectable(true);body.setText(json);scroll.addView(body);panel.addView(scroll,new LinearLayout.LayoutParams(-1,dp(200)));
        new AlertDialog.Builder(this).setTitle("原创漫游本地诊断").setView(panel).setNegativeButton("关闭",null).setPositiveButton("复制 JSON",(d,w)->{
            ClipboardManager clipboard=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);
            if(clipboard==null){Toast.makeText(this,"剪贴板不可用",Toast.LENGTH_SHORT).show();return;}
            try{clipboard.setPrimaryClip(ClipData.newPlainText("OpenCore 漫游诊断",json));Toast.makeText(this,"已复制到系统剪贴板，应用未上传",Toast.LENGTH_SHORT).show();}
            catch(RuntimeException unavailable){Toast.makeText(this,"复制失败",Toast.LENGTH_SHORT).show();}
        }).show();
    }
    private void requestWindow(int dx,int dz,int mode){
        if(!canWalk())return;Info current=route.info();if(current==null)return;
        StreamingRoute.Context c=route.context();StreamingRoute.Move m=route.prepareMove(c,current.x+dx,current.z+dz,mode);
        if(m==null){Toast.makeText(this,"目标窗口或当前场景未确认",Toast.LENGTH_SHORT).show();return;}
        movePending=true;input.clear();refreshControls();status.setText(mode==TELEPORT?"正在验证明确传送…":"正在验证显式邻窗…");
        try{view.queueEvent(()->renderer.move(m));}
        catch(RuntimeException unavailable){route.cancelMove(m);movePending=false;refreshControls();status.setText("窗口请求未确认入队，未自动移动");}
    }
    @Override protected void onResume(){super.onResume();resumed=true;input.clear();
        if(route==null)return;
        if(view==null){if(opened)installScene();}
        else if(!surfaceRunning){
            int requested=PacingSettings.read(this);if(requested!=callbackTarget){callbackTarget=requested;pacer.configure(requested);if(pacingLabel!=null)pacingLabel.setText("回调请求："+PacingSettings.describe(callbackTarget)+"（非呈现 FPS）");}
            surfaceRunning=true;route.foreground(hasWindowFocus());view.onResume();updatePacing();refreshControls();
        }
    }
    @Override public void onWindowFocusChanged(boolean focus){super.onWindowFocusChanged(focus);if(!focus){input.clear();movePending=false;cancelDiagnostics();}if(route!=null)route.foreground(resumed&&surfaceRunning&&focus);pacer.reset();updatePacing();refreshControls();}
    @Override protected void onPause(){resumed=false;stopSurface();super.onPause();}
    @Override protected void onDestroy(){
        destroyed=true;input.clear();if(route!=null){route.requestClose();stopSurface();final StreamingEntryGate.Entry token=entry;final StreamingRoute old=route;
            StreamingPreviewLaunch.CPU.execute(()->{if(old.closeWorker())StreamingPreviewLaunch.GATE.finish(token);});}
        super.onDestroy();
    }
    private void stopSurface(){
        input.clear();movePending=false;cancelDiagnostics();stopPacing();
        if(route==null)return;
        StreamingRoute.Context retired=route.pause();
        if(view!=null&&surfaceRunning){
            surfaceRunning=false;applySurfaceMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
            try{if(retired!=null)view.queueEvent(()->route.releaseGl(retired));}catch(RuntimeException unavailable){}
            // Preserve=false: after actual pause the EGL owner is retired. If release could not run,
            // next actual onSurfaceCreated explicitly abandons only this retired generation.
            try{view.onPause();route.glThreadStopped(retired);}catch(RuntimeException unavailable){}
        }
        refreshControls();
    }
    private void recreateSurface(){
        if(!resumed||destroyed||view==null)return;
        input.clear();stopSurface();surfaceRunning=true;route.foreground(hasWindowFocus());view.onResume();updatePacing();refreshControls();view.requestRender();
        if(status!=null)status.setText("正在重建渲染上下文；保留同一原生漫游会话");
    }
    private void applySurfaceMode(int mode){if(view!=null&&mode!=renderMode){view.setRenderMode(mode);renderMode=mode;}}
    private void updatePacing(){
        StreamingRoute.Context c=route==null?null:route.context();
        boolean foreground=view!=null&&surfaceRunning&&resumed&&!destroyed&&hasWindowFocus()&&(c==null||!c.failed)&&route!=null&&!route.uncertain();
        // Lifecycle suspension only, not a change to the user's persisted callback preference.
        // Continuous renderer must not spin on background/modal focus or known failed native state.
        if(view!=null)applySurfaceMode(foreground&&callbackTarget==0?GLSurfaceView.RENDERMODE_CONTINUOUSLY:GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        if(!foreground||callbackTarget==0){stopPacing();return;}if(!pacingActive){pacingActive=true;pacer.reset();postPacing();}
    }
    private void postPacing(){if(pacingActive&&!pacingPosted){pacingPosted=true;Choreographer.getInstance().postFrameCallback(pacingFrame);}}
    private void stopPacing(){pacingActive=false;if(pacingPosted){Choreographer.getInstance().removeFrameCallback(pacingFrame);pacingPosted=false;}pacer.reset();}
    private void pace(long t){pacingPosted=false;if(!pacingActive||!resumed||destroyed||!surfaceRunning)return;if(pacer.request(t))view.requestRender();postPacing();}

    private void publish(StreamingRoute.Context c,String message){runOnUiThread(()->{
        if(destroyed||route.context()!=c||!resumed)return;
        Info data=route.info();
        status.setText(data==null&&route.error()!=OK?"当前原生状态未确认："+StreamingNativeContract.status(route.error()):message);
        if(data==null){position.setText("窗口状态未确认；不显示旧位置");counts.setText("绘制状态未确认");}
        else{
            position.setText(String.format(java.util.Locale.ROOT,"窗中心 (%d, %d) · 最近采样站位 %.2f / %.2f / %.2f",data.x,data.z,data.positionX,data.positionY,data.positionZ));
            counts.setText(data.frameValid?"区块 "+data.sections+" · 已知面 "+data.knownFaces+" · 暂缓 "+data.deferredFaces+" · 不支持单元 "+data.unsupportedCells:"窗口已确认；尚无该窗口的有效绘制");
        }
        refreshControls();updatePacing();
    });}
    private final class WalkView extends GLSurfaceView{
        private int pointer=-1;private float x,y;private final float sensitivity;
        WalkView(Context c){super(c);sensitivity=0.0035f/c.getResources().getDisplayMetrics().density;setClickable(true);}
        @Override public boolean onTouchEvent(MotionEvent e){switch(e.getActionMasked()){
            case MotionEvent.ACTION_DOWN:pointer=e.getPointerId(0);x=e.getX(0);y=e.getY(0);return true;
            case MotionEvent.ACTION_MOVE:int i=e.findPointerIndex(pointer);if(i>=0){float nx=e.getX(i),ny=e.getY(i);if(canWalk())input.look((nx-x)*sensitivity,(ny-y)*sensitivity);x=nx;y=ny;}return true;
            case MotionEvent.ACTION_POINTER_UP:if(e.getPointerId(e.getActionIndex())==pointer){int next=e.getActionIndex()==0?1:0;if(next<e.getPointerCount()){pointer=e.getPointerId(next);x=e.getX(next);y=e.getY(next);}else pointer=-1;}return true;
            case MotionEvent.ACTION_UP:pointer=-1;performClick();return true;
            case MotionEvent.ACTION_CANCEL:pointer=-1;return true;
            default:return true;
        }}
        @Override public boolean performClick(){super.performClick();return true;}
    }
    private final class SceneRenderer implements GLSurfaceView.Renderer {
        private StreamingRoute.Context context;
        private long previousStart,lastSample;
        private final float[] controls=new float[4];
        @Override public void onSurfaceCreated(GL10 ignored,EGLConfig config){
            previousStart=lastSample=0;input.clear();if(destroyed||!surfaceRunning)return;
            context=route.attachContext();
            if(context==null||!context.ready){publish(context,"渲染上下文未确认："+StreamingNativeContract.status(route.error()));return;}
            publish(context,"同一原生会话已确认，等待画面尺寸");
        }
        @Override public void onSurfaceChanged(GL10 ignored,int w,int h){
            previousStart=0;if(context!=null&&!route.resize(context,w,h))publish(context,"等待有效画面尺寸");
        }
        @Override public void onDrawFrame(GL10 ignored){
            StreamingRoute.Context c=context;
            if(destroyed||!surfaceRunning||!route.canDraw(c)){previousStart=0;return;}
            long now=SystemClock.elapsedRealtimeNanos();
            float dt=previousStart==0?0f:Math.max(0f,Math.min(0.05f,(float)((now-previousStart)/1e9)));previousStart=now;
            boolean sample=!c.first||lastSample==0||now-lastSample>=1_000_000_000L;
            input.consume(controls);
            int result=route.frame(c,dt,controls[0],controls[1],controls[2],controls[3],sample);
            if(result==OK&&sample){lastSample=now;publish(c,"原创只读原生绘制已确认 · 暂缓面未绘制");}
            else if(result<0){input.clear();publish(c,"原生绘制未确认（站位也可能已变化）："+StreamingNativeContract.status(result)+"（"+result+"），可重建画面或返回。");}
        }
        void move(StreamingRoute.Move request){
            previousStart=lastSample=0;StreamingRoute.MoveResult result=route.executeMove(request);StreamingRoute.Context c=request.context;
            runOnUiThread(()->{
                if(destroyed||route.context()!=c)return;
                movePending=false;input.clear();refreshControls();
                if(result.visible)publish(c,result.confirmed?StreamingNativeContract.status(result.status):"窗口结果未确认，需明确重建画面检查原生状态");
            });
        }
    }
}
