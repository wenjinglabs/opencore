// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Intent;
import android.widget.Toast;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.graphics.Color;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceView;
import android.view.View;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.Locale;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;

/** Internal source-only Activity for the original read-only multi-Y sample.
 * One explicit manual command at a time; no implicit redraw, swap, resize,
 * world save, gameplay loop, or screen/FPS promise. Not exported. */
public final class OriginalScene3DManualActivity extends Activity {
    // Main-thread-only process authority. Leaving/recreating Activity never
    // constructs another engine/loop or loses a pending CPU lease. Retain even
    // after quarantine: no automatic replacement of unresolved EGL/native.
    private static final Scene3DEntryHandoff ENTRY=new Scene3DEntryHandoff(StreamingPreviewLaunch.GATE);
    private static Scene3DManualSession<Surface> process;
    /** Existing LauncherActivity must first authorize its WorldSlotGate preview token. */
    static boolean open(Activity from){return launch(from,false);}
    static boolean resume(Activity from){return launch(from,true);}
    private static boolean launch(Activity from,boolean resume){
        if(from==null||from.isFinishing()||from.isDestroyed()||Looper.myLooper()!=Looper.getMainLooper())return false;
        if(!resume&&process!=null&&process.loop.phase()==Phase.QUARANTINED){Toast.makeText(from,"旧 EGL 所有者已隔离，本进程不新建另一所有者",Toast.LENGTH_SHORT).show();return false;}
        Scene3DEntryHandoff.Offer offer=ENTRY.offer(resume);if(offer==null){Toast.makeText(from,"已有原生预览或编辑会话，先关闭或明确继续原会话",Toast.LENGTH_SHORT).show();return false;}
        try{from.startActivity(new Intent(from,OriginalScene3DManualActivity.class));return true;}catch(RuntimeException error){ENTRY.cancel(offer);return false;}
    }
    static void cancelUnclaimed(){ENTRY.cancelUnclaimed();releaseParkedIfProof();}
    static boolean canResume(){return ENTRY.canResume();}static boolean hasLease(){return ENTRY.hasLease();}
    private static void releaseParkedIfProof(){StreamingEntryGate.Entry parked=ENTRY.parked();if(parked!=null&&process!=null&&process.cleanNoLease())ENTRY.releaseParked(parked,true);}
    private static Scene3DManualSession<Surface> process(){
        if(Looper.myLooper()!=Looper.getMainLooper())throw new IllegalStateException("main");
        if(process==null){
            Handler h=new Handler(Looper.getMainLooper());
            Executor main=work->{if(!h.post(work))throw new RejectedExecutionException("main closed");}; // ALWAYS async
            EglOwnerLoop<Surface> loop=new EglOwnerLoop<>(new AndroidEgl14Backend(),2);
            process=new Scene3DManualSession<>(new Scene3DRoute(new Scene3DPresentJniAdapter()),loop,main,StreamingPreviewLaunch.CPU,OriginalScene3DManualActivity::releaseParkedIfProof);
        }return process;
    }
    private StreamingEntryGate.Entry entry;private Scene3DManualSession<Surface> scene;private Scene3DManualSession.Visit visit;
    private SurfaceHolderEglBridge bridge;private Size selected;
    private final Handler ui=new Handler(Looper.getMainLooper());
    private boolean resumed,focused,live,refreshing,destroyed,pollPosted;private int pollBudget;
    private TextView status,report,buffer,interactiveStatus;
    private Scene3DInteractiveTicker ticker;private Scene3DTouchInput touch;private SurfaceView lookSurface;
    private boolean manualPresentPending,manualCurrent;private long manualAcceptedBefore,manualGeneration,manualRoute;
    private Button start30,start60,stopInteractive,jumpInteractive,stopOverlay;private LinearLayout overlayPad,overlayRight;private final ArrayList<Button> held=new ArrayList<>();
    private Button open,attach,revoke,availability,close,cancelRetired,acquire,draw,present,stage,commit,cancel,reset;
    private final ArrayList<Button> sizes=new ArrayList<>(),motion=new ArrayList<>(),shift=new ArrayList<>();
    private final Runnable poll=()->{pollPosted=false;if(live&&!destroyed&&pollBudget>0){pollBudget--;refresh();}};
    @Override protected void onCreate(Bundle saved){
        super.onCreate(saved);entry=ENTRY.claim();if(entry==null){blockedPanel("启动授权缺失或已失效；不会新建原生会话。");return;}Scene3DManualSession<Surface> p;
        try{p=process();}catch(RuntimeException|LinkageError err){blockedPanel("原生预览不可用；未创建替代引擎。");return;}
        scene=p;visit=scene.claim(this::refresh);
        if(visit==null){blockedPanel("另一个界面仍持有原创预览；不会新建第二个所有者。");return;}
        build();refresh();
    }
    private int dp(int n){return Math.round(n*getResources().getDisplayMetrics().density);}
    private TextView text(String value,int sp){TextView t=new TextView(this);t.setText(value);t.setTextSize(sp);t.setTextColor(Color.WHITE);return t;}
    private Button button(String title,Runnable action){Button b=new Button(this);b.setAllCaps(false);b.setText(title);b.setTextSize(12);b.setOnClickListener(v->action.run());return b;}
    private LinearLayout row(){LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.HORIZONTAL);l.setGravity(Gravity.CENTER);return l;}
    private void add(LinearLayout row,Button b){row.addView(b,new LinearLayout.LayoutParams(0,-2,1f));}
    private void blockedPanel(String m){LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.VERTICAL);l.setPadding(dp(15),dp(15),dp(15),dp(15));l.setBackgroundColor(Color.DKGRAY);l.addView(text(m,16));l.addView(button("返回",this::finish));setContentView(l);}
    private static final class RatioSurface extends SurfaceView {
        RatioSurface(Activity a){super(a);}
        @Override protected void onMeasure(int wSpec,int hSpec){
            int maxW=View.MeasureSpec.getSize(wSpec);int h=Math.max(1,Math.min((int)((long)maxW*3/4),getResources().getDisplayMetrics().heightPixels*2/3));int w=Math.max(1,Math.min(maxW,h*4/3));
            setMeasuredDimension(w,h); // view 4:3 only; actual logical buffer separately fixed and verified
        }
    }
    private void build(){
        ScrollView scroll=new ScrollView(this);LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.VERTICAL);l.setBackgroundColor(0xff1a2027);l.setPadding(dp(8),dp(8),dp(8),dp(16));scroll.addView(l);
        l.addView(text("原创只读三维区块 · 双层 Y · 手动测试（非 Minecraft）",17));
        l.addView(text("seed 41 · 固定18个16³区块。仅内存样例；无存档、无模组、无 Java 引擎。每次移动是明确步进。",12));
        buffer=text("请选择逻辑测试缓冲；系统合成尺寸可不同。不会自动降分辨率。",12);l.addView(buffer);
        LinearLayout r=row();for(Size s:new Size[]{new Size(160,120),new Size(320,240),new Size(512,384)}){
            Button b=button(s.width+"×"+s.height,()->select(s));sizes.add(b);add(r,b);
        }l.addView(r);
        RatioSurface surface=new RatioSurface(this);
        bridge=new SurfaceHolderEglBridge(surface.getHolder(),scene.loop,3000,new SurfaceHolderEglBridge.LifecycleListener(){
            public void onRevoking(SurfaceLease<Surface> lease){clearManualReceipt();stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);if(visit!=null)scene.onRevoking(lease);}
            public void onRetired(SurfaceLease<Surface> lease,Retirement result){if(visit!=null)scene.onRetired(lease,result);}
        }); // callback duration is diagnostic constructor field, never destruction timeout
        FrameLayout frame=new FrameLayout(this);frame.setMotionEventSplittingEnabled(true);frame.addView(surface,new FrameLayout.LayoutParams(-2,-2,Gravity.CENTER));l.addView(frame,new LinearLayout.LayoutParams(-1,-2));
        setupInteractive(surface);
        overlayPad=new LinearLayout(this);overlayPad.setOrientation(LinearLayout.VERTICAL);overlayPad.setGravity(Gravity.CENTER);
        overlayPad.setPadding(dp(2),dp(2),dp(2),dp(2));overlayPad.addView(holdButton("↑",Scene3DTouchInput.FORWARD));
        LinearLayout padRow=row();padRow.setMotionEventSplittingEnabled(true);overlayPad.setMotionEventSplittingEnabled(true);for(int i:new int[]{Scene3DTouchInput.LEFT,Scene3DTouchInput.BACK,Scene3DTouchInput.RIGHT})padRow.addView(holdButton(i==Scene3DTouchInput.LEFT?"←":i==Scene3DTouchInput.BACK?"↓":"→",i));overlayPad.addView(padRow);
        frame.addView(overlayPad,new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.LEFT));
        overlayRight=new LinearLayout(this);overlayRight.setOrientation(LinearLayout.VERTICAL);
        stopOverlay=button("停止",()->stopPlaying(Scene3DInteractive.Stop.USER));jumpInteractive=button("跳",()->{if(live&&touch!=null)touch.jump();});overlayRight.addView(stopOverlay);overlayRight.addView(jumpInteractive);
        frame.addView(overlayRight,new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.RIGHT));overlayPad.setVisibility(View.GONE);overlayRight.setVisibility(View.GONE);
        status=text("待明确操作",14);report=text("尚无已核验状态。",12);l.addView(status);l.addView(report);
        r=row();open=button("打开样例 CPU",()->{if(live)scene.open(visit);});attach=button("连接 EGL",this::attach);
        add(r,open);add(r,attach);l.addView(r);
        r=row();availability=button("恢复 Surface 可用",()->{if(live){bridge.resumeAvailability();pollBudget=100;refresh();}});revoke=button("退出 EGL（保留 CPU）",this::retire);
        add(r,availability);add(r,revoke);l.addView(r);
        r=row();acquire=actionButton("获取提交路径",Action.simple(DEFAULT_ACQUIRE));draw=actionButton("绘制私有前帧",Action.simple(DRAW));present=actionButton("明确 EGL 提交",Action.simple(PRESENT_DEFAULT));
        add(r,acquire);add(r,draw);add(r,present);l.addView(r);
        l.addView(text("连续漫游（明确开始，固定30Hz仿真；30/60档为逻辑提交上限，不是屏幕FPS）",14));
        interactiveStatus=text("未开始连续漫游。",12);l.addView(interactiveStatus);
        r=row();start30=button("开始漫游·30档",()->startPlaying(Scene3DInteractive.Target.HZ30));start60=button("开始漫游·60档",()->startPlaying(Scene3DInteractive.Target.HZ60));stopInteractive=button("停止漫游",()->stopPlaying(Scene3DInteractive.Stop.USER));
        add(r,start30);add(r,start60);add(r,stopInteractive);l.addView(r);
        l.addView(text("画面内按住方向移动，可组合两键；拖动画面调整视角。右侧跳跃/停止。逻辑缓冲不变，4:3画面区域按屏幕空间显示。停止后可精确手动切换区块。",12));
        l.addView(text("手动运动：每次固定 100 ms，不自动绘制或提交。",12));
        r=row();for(Action a:new Action[]{Action.step(.10f,0,1,false),Action.step(.10f,-1,0,false),Action.step(.10f,1,0,false),Action.step(.10f,0,-1,false),Action.step(.10f,0,0,true)}){
            String name=motion.size()==0?"前":motion.size()==1?"左":motion.size()==2?"右":motion.size()==3?"后":"跳";Button b=actionButton(name,a);motion.add(b);add(r,b);
        }l.addView(r);
        r=row();for(Action a:new Action[]{Action.look(-.16f,0),Action.look(.16f,0),Action.look(0,-.12f),Action.look(0,.12f)}){
            String name=motion.size()==5?"视角左":motion.size()==6?"视角右":motion.size()==7?"视角下":"视角上";Button b=actionButton(name,a);motion.add(b);add(r,b);
        }l.addView(r);
        l.addView(text("有符号区块滑动：先选 ±1 轴，再逐步暂存，完成后明确提交；不改变方块。",12));
        r=row();for(int i=0;i<6;i++){final int axis=i/2,d=i%2==0?-1:1;Action a=Action.shift(axis==0?d:0,axis==1?d:0,axis==2?d:0);
            Button b=actionButton((axis==0?"X":axis==1?"Y":"Z")+(d<0?"−":"+"),a);shift.add(b);add(r,b);
        }l.addView(r);
        r=row();stage=actionButton("暂存一步",Action.simple(STAGE));commit=actionButton("提交滑动",Action.simple(COMMIT));cancel=actionButton("取消滑动",Action.simple(CANCEL));add(r,stage);add(r,commit);add(r,cancel);l.addView(r);
        r=row();reset=actionButton("明确重置可恢复渲染器",Action.simple(RESET));add(r,reset);l.addView(r);
        r=row();cancelRetired=button("退出 EGL 后取消转换",()->{if(live)scene.cancelRetired(visit);});close=button("关闭 CPU 样例",()->{if(live)scene.closeCpu(visit);});add(r,cancelRetired);add(r,close);l.addView(r);
        r=row();add(r,button("核对当前状态",this::refresh));add(r,button("返回（保留 CPU）",this::finish));l.addView(r);
        l.addView(text("EGL 接受收据仅证明一次原生提交调用获接受，不证明可见屏幕、刷新率、耗电或 FPS。退出 EGL 会等待实际旧所有者停止；驱动若挂起可能 ANR，不假报清理。",12));
        setContentView(scroll);
    }
    private void setupInteractive(SurfaceView surface){
        lookSurface=surface;ticker=new Scene3DInteractiveTicker(SystemClock::elapsedRealtimeNanos,new Scene3DInteractiveTicker.Scheduler(){
            public boolean post(Runnable r,long delay){return ui.postDelayed(r,delay);}public void remove(Runnable r){ui.removeCallbacks(r);}
        },target->{if(!live||visit==null)return null;Scene3DManualSession.Interactive token=scene.beginInteractive(visit);return token==null?null:new Scene3DInteractive.ManualDriver<>(scene,token);},this::interactiveChanged);
        touch=new Scene3DTouchInput(new Scene3DTouchInput.Sink(){
            public void move(float s,float f){ticker.move(s,f);}public void look(float x,float y){ticker.look(x,y);}public void jump(){ticker.jump();}
        });
        surface.setOnTouchListener((v,e)->{
            if(!live||!ticker.running()){touch.cancelLook();return false;}
            int action=e.getActionMasked();if(action==MotionEvent.ACTION_CANCEL){touch.cancelLook();intercept(v,touch.engaged());return true;}if(e.getPointerCount()==0)return false;int i=e.getActionIndex(),id=e.getPointerId(i);
            if(action==MotionEvent.ACTION_DOWN||action==MotionEvent.ACTION_POINTER_DOWN){
                if(touch.beginLook(id,e.getX(i),e.getY(i)))intercept(v,true);
                return true;
            }
            if(action==MotionEvent.ACTION_MOVE){int heldId=touch.viewPointer(),at=heldId<0?-1:e.findPointerIndex(heldId);if(at>=0)touch.drag(heldId,e.getX(at),e.getY(at),v.getWidth(),v.getHeight());else{touch.cancelLook();intercept(v,touch.engaged());}return true;}
            if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_POINTER_UP){if(touch.endLook(id))intercept(v,touch.engaged());if(action==MotionEvent.ACTION_UP)v.performClick();return true;}
            return true;
        });
    }
    private void intercept(View v,boolean disallow){if(v.getParent()!=null)v.getParent().requestDisallowInterceptTouchEvent(disallow);}
    private Button holdButton(String label,int direction){
        Button b=button(label,()->{});b.setMinWidth(dp(44));b.setMinimumWidth(dp(44));b.setMinHeight(dp(44));b.setMinimumHeight(dp(44));b.setTextSize(15);held.add(b);
        b.setOnTouchListener((v,e)->{
            if(!live||!ticker.running()){touch.cancel(direction);return false;}
            int action=e.getActionMasked();if(action==MotionEvent.ACTION_CANCEL){touch.cancel(direction);intercept(v,touch.engaged());return true;}if(e.getPointerCount()==0)return false;int i=e.getActionIndex(),id=e.getPointerId(i);
            if(action==MotionEvent.ACTION_DOWN||action==MotionEvent.ACTION_POINTER_DOWN){if(touch.down(direction,id))intercept(v,true);return true;}
            if(action==MotionEvent.ACTION_MOVE){int heldId=touch.heldPointer(direction);if(heldId>=0&&e.findPointerIndex(heldId)<0){touch.cancel(direction);intercept(v,touch.engaged());}return true;}
            if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_POINTER_UP){touch.up(direction,id);if(action==MotionEvent.ACTION_UP){intercept(v,touch.engaged());v.performClick();}return true;}
            return true;
        });return b;
    }
    private void startPlaying(Scene3DInteractive.Target target){
        if(!live||ticker==null)return;if(ticker.start(target)){clearManualReceipt();touch.active(true);}else if(interactiveStatus!=null)interactiveStatus.setText("无法开始当前确切 EGL 会话；不会重试/切换渲染路径。");refresh();
    }
    private void clearTouch(){if(touch!=null)touch.active(false);if(lookSurface!=null)intercept(lookSurface,false);for(Button b:held)intercept(b,false);}
    private void stopPlaying(Scene3DInteractive.Stop reason){clearTouch();if(ticker!=null)ticker.stop(reason);}
    private void interactiveChanged(){
        if(destroyed||ticker==null||interactiveStatus==null)return;Scene3DInteractive.Stats s=ticker.stats();
        if(s!=null)interactiveStatus.setText((ticker.running()?"运行中 ":"已停止 "+s.stopped+"，历史 ")+" · "+ticker.target()+" · EGL 接受 "+s.accepted+" · 固定步 "+s.simulationSteps+" · 相同画面省略 "+s.idleSameVisual+" · 错过节拍 "+s.missedPaceSlots+" · 丢仿真步 "+s.droppedSteps+"（不是FPS）");
        refresh();
    }
    private void clearManualReceipt(){manualPresentPending=false;manualCurrent=false;}
    private Button actionButton(String label,Action a){return button(label,()->{if(live){
        Scene3DPresentInfo before=scene.snapshot(visit);
        if(scene.command(visit,a)){
            clearManualReceipt();
            if(a.kind==PRESENT_DEFAULT&&before!=null){manualPresentPending=true;manualAcceptedBefore=before.swapsAccepted();manualGeneration=before.generation();manualRoute=before.routeSerial();}
        }refresh();
    }});}
    private void select(Size s){if(!live||scene.hasPort(visit)||scene.pending(visit))return;if(bridge.selectSize(s)){selected=s;pollBudget=100;buffer.setText("已明确选择逻辑测试缓冲 "+s.width+"×"+s.height+"；只接受实际尺寸与 RGBA8 条件一致的 Surface。");}refresh();}
    private void attach(){if(!live||selected==null)return;SurfaceLease<Surface> exact=bridge.available();if(exact!=null&&selected.equals(exact.size))scene.attach(visit,exact);refresh();}
    private void retire(){if(!live)return;stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);bridge.pauseAndRevoke();pollBudget=100;refresh();}
    private void updateFocus(){
        if(scene==null||visit==null||destroyed)return;boolean next=resumed&&focused;
        if(live==next)return;live=next;
        if(live){scene.foreground(visit,true);bridge.resumeAvailability();pollBudget=100;}
        else{clearManualReceipt();stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);scene.foreground(visit,false);bridge.pauseAndRevoke();ui.removeCallbacks(poll);pollPosted=false;}
        refresh();
    }
    @Override protected void onResume(){super.onResume();resumed=true;focused=hasWindowFocus();updateFocus();}
    @Override public void onWindowFocusChanged(boolean hasFocus){super.onWindowFocusChanged(hasFocus);focused=hasFocus;updateFocus();}
    @Override protected void onPause(){resumed=false;updateFocus();super.onPause();} // early async revoke before possible surface destruction
    @Override protected void onDestroy(){
        destroyed=true;live=false;stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);ui.removeCallbacks(poll);pollPosted=false;
        if(visit!=null&&scene!=null){scene.foreground(visit,false);try{if(bridge!=null)bridge.detachCallbacks();}finally{boolean releasedView=scene.detach(visit);visit=null;if(releasedView&&entry!=null)ENTRY.detach(entry,scene.cleanNoLease());}}
        else if(entry!=null){/* No Activity visit was claimed; no native work issued here. Preserve existing process if not exact clear. */ENTRY.detach(entry,process==null||process.cleanNoLease());}
        entry=null;releaseParkedIfProof();
        super.onDestroy(); // no automatic CPU close or cancel on lifecycle exit
    }
    private void refresh(){
        if(destroyed||refreshing||visit==null||bridge==null||status==null)return;refreshing=true;
        try{
            if(scene.wantsSurfaceRevoke(visit))bridge.pauseAndRevoke(); // cleanup only, never attach
            bridge.lastLifecycleRetirement(); // exact UI retirement delivery; no native work
            Scene3DPresentInfo b=scene.snapshot(visit);boolean wait=scene.pending(visit),gl=scene.currentGl(visit),playing=ticker!=null&&ticker.running(),interactiveBusy=ticker!=null&&(playing||ticker.busy()),idle=live&&!wait&&!interactiveBusy;
            if(touch!=null&&!playing)clearTouch();
            if(manualPresentPending&&!wait){manualPresentPending=false;manualCurrent=live&&b!=null&&b.generation()==manualGeneration&&b.routeSerial()==manualRoute&&manualAcceptedBefore<Long.MAX_VALUE&&b.swapsAccepted()==manualAcceptedBefore+1&&scene.currentAccepted(visit);}
            if(manualCurrent&&(!live||!scene.currentAccepted(visit)))manualCurrent=false;
            boolean pending=b!=null&&b.pending(),healthy=b!=null&&b.fault()==0;
            status.setText(scene.notice(visit)+(scene.blocked(visit)?" · 保持隔离/未核验":""));
            if(b==null)report.setText("上次已核验状态：无。");
            else report.setText(String.format(Locale.ROOT,"上次已核验快照 r%d/e%d · 中心 (%d,%d,%d) · 局部脚 %.2f %.2f %.2f\n%s · 原生代次 %d；本提交路径已接受 %d；%s",b.revision(),b.epoch(),b.x(),b.layer(),b.z(),b.local(0),b.local(1),b.local(2),
                pending?("待转换 "+b.staged()+"/"+b.total()):"无待转换",b.generation(),b.swapsAccepted(),manualCurrent?"当前明确手动收据：EGL 已接受":ticker!=null&&ticker.stats()!=null?"连续模式记录为历史；只认明确新收据":scene.currentAccepted(visit)?"当前收据：EGL 已接受":"当前新提交收据未核验"));
            SurfaceLease<Surface> available=live?bridge.available():null;
            open.setEnabled(idle&&selected!=null&&scene.canOpen(visit));attach.setEnabled(idle&&selected!=null&&available!=null&&selected.equals(available.size)&&scene.canAttach(visit,available));
            availability.setEnabled(live&&!scene.hasPort(visit)&&!wait&&scene.loop.canSelectSize());revoke.setEnabled(live&&scene.hasPort(visit));
            for(Button x:sizes)x.setEnabled(idle&&!scene.hasPort(visit)&&scene.loop.canSelectSize());
            acquire.setEnabled(idle&&gl&&healthy&&!b.routePresent());draw.setEnabled(idle&&gl&&healthy);
            present.setEnabled(idle&&gl&&healthy&&b.routePresent()&&scene.drawReady(visit));
            start30.setEnabled(idle&&gl&&healthy&&!pending);start60.setEnabled(idle&&gl&&healthy&&!pending);stopInteractive.setEnabled(live&&playing);
            for(Button x:held)x.setEnabled(live&&playing);jumpInteractive.setEnabled(live&&playing);stopOverlay.setEnabled(live&&playing);overlayPad.setVisibility(playing?View.VISIBLE:View.GONE);overlayRight.setVisibility(playing?View.VISIBLE:View.GONE);
            for(Button x:motion)x.setEnabled(idle&&gl&&healthy&&!pending);for(Button x:shift)x.setEnabled(idle&&gl&&healthy&&!pending);
            stage.setEnabled(idle&&gl&&healthy&&pending&&b.staged()<b.total());commit.setEnabled(idle&&gl&&healthy&&pending&&b.staged()==b.total());
            cancel.setEnabled(idle&&gl&&pending&&b.fault()!=2);reset.setEnabled(idle&&gl&&b!=null&&b.fault()==1);
            cancelRetired.setEnabled(idle&&scene.canCancelRetired(visit));close.setEnabled(idle&&scene.canClose(visit));
            // Bounded metadata-only poll while foreground is waiting for async
            // retirement or exact Surface callback. No frame or EGL work here.
            if(live&&pollBudget>0&&!pollPosted&&(scene.retiring(visit)||selected!=null&&!scene.hasPort(visit)&&available==null)){
                pollPosted=true;ui.postDelayed(poll,100);
            }
        }finally{refreshing=false;}
    }
}
