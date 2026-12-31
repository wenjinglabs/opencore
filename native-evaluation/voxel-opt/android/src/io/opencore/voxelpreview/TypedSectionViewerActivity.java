package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.opengl.GLSurfaceView;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.widget.*;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/** One independent read-only native typed mesh scene; never uses the game or save pipeline. */
public final class TypedSectionViewerActivity extends Activity {
    private static native int nativeViewerCreate(byte[] section);
    private static native void nativeViewerResize(int width,int height);
    private static native int nativeViewerDraw(float yaw,float pitch,float zoom);
    private static native void nativeViewerRelease();

    private TypedPreviewHandoff.Payload payload;
    private final Orbit orbit=new Orbit();
    private OrbitView view;
    private SceneRenderer renderer;
    private TextView status;
    // Surface callbacks are on the GL thread. No creation/recreation after main-thread pause starts.
    private volatile boolean allowScene,destroyed;
    private boolean surfaceRunning,resumed;

    @Override public void onCreate(Bundle saved){
        super.onCreate(saved);
        // Claim a process-memory payload only. Never use exported intents or re-open saved paths.
        payload=TypedPreviewHandoff.claim();
        if(payload==null){
            LinearLayout missing=new LinearLayout(this);missing.setOrientation(LinearLayout.VERTICAL);
            missing.setPadding(dp(20),dp(20),dp(20),dp(20));
            TextView text=new TextView(this);text.setText("临时区块已失效。请返回启动器，重新检查 MCSR v1 后选择预览。");
            missing.addView(text);Button close=new Button(this);close.setText("返回");close.setOnClickListener(v->finish());missing.addView(close);
            setContentView(missing);return;
        }
        FrameLayout root=new FrameLayout(this);root.setBackgroundColor(Color.BLACK);
        root.setOnApplyWindowInsetsListener((v,insets)->{
            if(Build.VERSION.SDK_INT>=30){
                android.graphics.Insets safe=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());
                v.setPadding(safe.left,safe.top,safe.right,safe.bottom);
            }else v.setPadding(insets.getSystemWindowInsetLeft(),insets.getSystemWindowInsetTop(),
                insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());
            return insets;
        });
        view=new OrbitView(this);
        view.setEGLContextClientVersion(3);
        view.setEGLConfigChooser(8,8,8,8,16,0);
        view.setPreserveEGLContextOnPause(false);
        renderer=new SceneRenderer(payload);
        allowScene=true;
        view.setRenderer(renderer);
        view.setRenderMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        surfaceRunning=true;
        root.addView(view,new FrameLayout.LayoutParams(-1,-1));

        LinearLayout top=new LinearLayout(this);top.setOrientation(LinearLayout.VERTICAL);
        top.setBackgroundColor(0xA0000000);top.setPadding(dp(8),dp(6),dp(8),dp(6));
        TextView title=text("MCSR v1 独立区块预览",16);
        title.setTypeface(Typeface.DEFAULT,Typeface.BOLD);top.addView(title);
        top.addView(text("原点："+payload.x+", "+payload.y+", "+payload.z+" · 16³ 单一区块",13));
        top.addView(text("已知 UNIT 面："+payload.knownFaces+" · 未知邻区暂缓："+payload.deferredFaces,13));
        top.addView(text("原创纯色全立方几何，非 Minecraft 纹理、光照或完整游戏世界。",12));
        if(payload.knownFaces==0)top.addView(text("没有已知可生成面；空场景符合结果，暂缓面不会被画出。",12));
        status=text("初始化独立原生 GLES3 场景…",13);top.addView(status);
        FrameLayout.LayoutParams topPos=new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.LEFT);
        topPos.setMargins(dp(8),dp(8),dp(8),0);root.addView(top,topPos);

        LinearLayout controls=new LinearLayout(this);controls.setOrientation(LinearLayout.HORIZONTAL);
        controls.setGravity(Gravity.CENTER_VERTICAL);
        Button closer=button("拉近"),farther=button("拉远"),reset=button("重置视角"),close=button("返回");
        closer.setOnClickListener(v->{orbit.zoomBy(0.85f);requestFrame();});
        farther.setOnClickListener(v->{orbit.zoomBy(1.18f);requestFrame();});
        reset.setOnClickListener(v->{orbit.reset();requestFrame();});
        close.setOnClickListener(v->finish());
        for(Button b:new Button[]{closer,farther,reset,close})controls.addView(b);
        FrameLayout.LayoutParams controlPos=new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT);
        controlPos.setMargins(dp(8),0,dp(8),dp(8));root.addView(controls,controlPos);
        TextView hint=text("拖动画面环绕  ·  仅本地查看",13);
        hint.setShadowLayer(dp(2),1,1,Color.BLACK);
        FrameLayout.LayoutParams hintPos=new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.LEFT);
        hintPos.setMargins(dp(10),0,dp(10),dp(20));root.addView(hint,hintPos);
        setContentView(root);root.requestApplyInsets();
    }
    @Override protected void onResume(){
        super.onResume();resumed=true;
        if(view!=null){allowScene=true;view.onResume();surfaceRunning=true;view.requestRender();}
    }
    @Override protected void onPause(){
        resumed=false;
        stopSurface();
        super.onPause();
    }
    @Override protected void onDestroy(){
        destroyed=true;
        stopSurface();
        if(renderer!=null)renderer.dropPayload();
        TypedPreviewHandoff.finish(payload);payload=null;
        super.onDestroy();
    }
    private void stopSurface(){
        allowScene=false;
        if(view!=null&&surfaceRunning){
            // Native release only on this GL thread. If context was lost, native abandons stale GL names.
            final SceneRenderer scene=renderer;
            view.queueEvent(scene::release);
            view.onPause();surfaceRunning=false;
        }
    }
    private int dp(float v){return Math.round(getResources().getDisplayMetrics().density*v);}
    private TextView text(String value,int size){TextView t=new TextView(this);t.setText(value);t.setTextSize(size);t.setTextColor(Color.WHITE);return t;}
    private Button button(String value){Button b=new Button(this);b.setText(value);b.setTextSize(12);b.setAllCaps(false);return b;}
    private void requestFrame(){if(resumed&&!destroyed&&view!=null)view.requestRender();}
    private void status(String text){runOnUiThread(()->{if(!destroyed&&status!=null)status.setText(text);});}

    /** Input-only orbit values. No geometry or simulation in Java. */
    static final class Orbit {
        private float yaw=0.75f,pitch=0.45f,zoom=1.0f;
        synchronized void drag(float right,float up){
            if(!Float.isFinite(right)||!Float.isFinite(up))return;
            yaw=(yaw+right)%(float)(2.0*Math.PI);
            pitch=Math.max(-1.35f,Math.min(1.35f,pitch+up));
        }
        synchronized void zoomBy(float factor){
            if(!Float.isFinite(factor)||factor<=0)return;
            zoom=Math.max(0.75f,Math.min(2.0f,zoom*factor));
        }
        synchronized void reset(){yaw=0.75f;pitch=0.45f;zoom=1f;}
        synchronized void read(float[] a){a[0]=yaw;a[1]=pitch;a[2]=zoom;}
    }
    private final class OrbitView extends GLSurfaceView {
        private int pointer=-1;
        private float x,y;
        private final float sensitivity;
        OrbitView(Context c){super(c);sensitivity=0.004f/c.getResources().getDisplayMetrics().density;setClickable(true);}
        @Override public boolean onTouchEvent(MotionEvent e){
            switch(e.getActionMasked()){
                case MotionEvent.ACTION_DOWN:
                    pointer=e.getPointerId(0);x=e.getX(0);y=e.getY(0);return true;
                case MotionEvent.ACTION_MOVE:
                    int i=e.findPointerIndex(pointer);
                    if(i>=0){
                        float nx=e.getX(i),ny=e.getY(i);
                        if(resumed){orbit.drag((nx-x)*sensitivity,(y-ny)*sensitivity);requestFrame();}
                        x=nx;y=ny;
                    }return true;
                case MotionEvent.ACTION_POINTER_UP:
                    if(e.getPointerId(e.getActionIndex())==pointer){
                        int next=e.getActionIndex()==0?1:0;
                        if(next<e.getPointerCount()){pointer=e.getPointerId(next);x=e.getX(next);y=e.getY(next);}
                        else pointer=-1;
                    }return true;
                case MotionEvent.ACTION_UP:
                    pointer=-1;performClick();return true;
                case MotionEvent.ACTION_CANCEL:pointer=-1;return true;
                default:return true;
            }
        }
        @Override public boolean performClick(){super.performClick();return true;}
    }
    private static String createStatus(int code){
        if(code<=27&&code>=0)return TypedSectionInspector.status(code);
        switch(code){
            case 100:return "GLES 初始化失败";
            case 101:return "场景未激活";
            case 102:return "相机参数无效";
            case 103:return "GL 绘制失败";
            default:return "原生检查/渲染失败";
        }
    }
    private final class SceneRenderer implements GLSurfaceView.Renderer {
        private TypedPreviewHandoff.Payload scene;
        private final float[] camera=new float[3];
        private boolean attempted,ready,sized,first;
        SceneRenderer(TypedPreviewHandoff.Payload p){scene=p;}
        @Override public void onSurfaceCreated(GL10 ignored,EGLConfig config){
            ready=sized=first=false;
            if(!allowScene||scene==null)return;
            try{
                System.loadLibrary("voxelpreview");
                attempted=true;
                int code=nativeViewerCreate(scene.copyForNative());
                ready=code==0;
                if(!ready){status("原生预览验证/初始化未通过："+createStatus(code)+"（"+code+"）");return;}
                status("原生独立区块已验证，等待画面尺寸");
            }catch(Exception|LinkageError error){status("无法初始化原生预览");ready=false;}
        }
        @Override public void onSurfaceChanged(GL10 ignored,int w,int h){
            if(!ready||!allowScene)return;
            if(w<=0||h<=0){sized=false;return;}
            try{nativeViewerResize(w,h);sized=true;}
            catch(Exception|LinkageError error){ready=sized=false;status("原生预览尺寸设置失败");}
        }
        @Override public void onDrawFrame(GL10 ignored){
            if(!ready||!sized||!allowScene)return;
            try{
                orbit.read(camera);
                int code=nativeViewerDraw(camera[0],camera[1],camera[2]);
                if(code!=0){ready=false;status("原生预览绘制调用失败："+createStatus(code)+"（"+code+"）");return;}
                if(!first){
                    first=true;
                    status(scene!=null&&scene.knownFaces==0?"原生空场景绘制调用成功；已知面为 0。":"原生网格绘制调用成功 · 按需重绘");
                }
            }catch(Exception|LinkageError error){ready=false;status("原生预览绘制失败");}
        }
        void release(){
            ready=sized=first=false;
            if(attempted){
                try{nativeViewerRelease();}catch(Exception|LinkageError ignored){}
                attempted=false;
            }
        }
        void dropPayload(){scene=null;}
    }
}
