// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputFilter;
import android.text.InputType;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceView;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.Locale;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.Kind;

/** Source-only original SWD2 editable multi-Y preview. No Minecraft/Java
 * game, external world import, background autosave/placement or telemetry.
 * Existing launcher and exact shared gate must grant one entry; no
 * Intent/Bundle seed, path, lease or permission is trusted. */
public final class EditableScene3DManualActivity extends Activity {
    private static final EditableScene3DEntryHandoff ENTRY=new EditableScene3DEntryHandoff(StreamingPreviewLaunch.GATE);
    private static EditableScene3DManualSession<Surface> process;
    private static ThreadPoolExecutor processCpu;
    private static boolean initializationFault;
    static boolean open(Activity from){return launch(from,false);}
    static boolean resume(Activity from){return launch(from,true);}
    private static boolean launch(Activity from,boolean resume){
        if(from==null||from.isFinishing()||from.isDestroyed()||Looper.myLooper()!=Looper.getMainLooper())return false;
        if(!resume&&(initializationFault||process!=null&&process.loop.phase()==Phase.QUARANTINED)){
            Toast.makeText(from,"旧原创编辑所有者未完全核验；本进程不接管",Toast.LENGTH_SHORT).show();return false;
        }
        EditableScene3DEntryHandoff.Offer offer=ENTRY.offer(resume);
        if(offer==null){Toast.makeText(from,"已有原生会话，先明确关闭或继续原会话",Toast.LENGTH_SHORT).show();return false;}
        try{from.startActivity(new Intent(from,EditableScene3DManualActivity.class));return true;}
        catch(RuntimeException unavailable){ENTRY.cancel(offer);return false;}
    }
    static void cancelUnclaimed(){ENTRY.cancelUnclaimed();releaseParkedIfProof();}
    static boolean canResume(){return ENTRY.canResume();}
    static boolean hasLease(){return ENTRY.hasLease();}
    private static void releaseParkedIfProof(){
        StreamingEntryGate.Entry parked=ENTRY.parked();
        if(parked!=null&&process!=null&&process.cleanNoLease())ENTRY.releaseParked(parked,true);
    }
    /** One known CPU Thread + one existing strict EGL loop per process.
     * No UI blocking on native I/O. A failed or died worker cannot be
     * replaced with a fresh authoritative Thread/route in this process. */
    private static EditableScene3DManualSession<Surface> process(Context context){
        if(Looper.myLooper()!=Looper.getMainLooper()||initializationFault)throw new IllegalStateException("main or retained failure");
        if(process!=null)return process;
        Context app=context.getApplicationContext();if(app==null)throw new IllegalStateException("app context");
        Handler mainHandler=new Handler(Looper.getMainLooper());
        Executor main=work->{if(!mainHandler.post(work))throw new RejectedExecutionException("main closed");};
        AtomicReference<Thread> identity=new AtomicReference<>();
        try{
            ThreadPoolExecutor worker=new ThreadPoolExecutor(1,1,0,TimeUnit.MILLISECONDS,new ArrayBlockingQueue<Runnable>(1),job->{
                Thread t=new Thread(job,"OpenCore-Editable3D-CPU");t.setDaemon(true);
                return identity.compareAndSet(null,t)?t:null; // never create replacement owner
            },new ThreadPoolExecutor.AbortPolicy());
            processCpu=worker;
            if(!worker.prestartCoreThread()||identity.get()==null)throw new IllegalStateException("worker identity");
            EglOwnerLoop<Surface> loop=new EglOwnerLoop<>(new AndroidEgl14Backend(),2);
            process=new EditableScene3DManualSession<>(identity.get(),new EditableScene3DJniCalls(app),loop,main,worker,EditableScene3DManualActivity::releaseParkedIfProof);
            return process;
        }catch(RuntimeException|LinkageError fault){initializationFault=true;throw fault;}
    }

    private final Handler ui=new Handler(Looper.getMainLooper());
    private StreamingEntryGate.Entry entry;private EditableScene3DManualSession<Surface> scene;private EditableScene3DManualSession.Visit visit;
    private SurfaceHolderEglBridge bridge;private Size selected;
    private boolean resumed,focused,live,destroyed,refreshing,pollPosted;
    private int pollBudget,profile=-1;
    private Object frameScope=new Object();
    private EditableScene3DManualIntent intent;
    private EditableScene3DManualSession.Modal visibleModal;
    private final Runnable poll=()->{pollPosted=false;if(live&&!destroyed&&pollBudget>0){pollBudget--;refresh(false);}};
    private TextView status,report,buffer,profileText,localNotice,modalText;
    private LinearLayout setup,modalPanel;
    private EditText seed,cx,cy,cz,fx,fy,fz,tx,ty,tz,tfx,tfy,tfz;
    private Button create,open,connect,disconnect,availability,acquire,refreshFrame,remove,place,save,reconcile,closeCpu,prepareDiscard,prepareRecovery,confirm,cancelConfirm,stage,stageAll,commit,cancel,teleport,teleportCurrent,reset;
    private final ArrayList<Button> profileButtons=new ArrayList<>(),sizes=new ArrayList<>(),movement=new ArrayList<>(),shifts=new ArrayList<>(),materials=new ArrayList<>();
    private final ArrayList<EditText> setupInputs=new ArrayList<>(),targetInputs=new ArrayList<>();
    private static final String[] MATERIALS={"草绿表层","棕土","灰石","浅砂砾","棕柱","绿冠","琥珀砖"};
    private static final int[] MATERIAL_COLORS={0xff598e48,0xff79512f,0xff777d86,0xffcdc19b,0xff946537,0xff3c8547,0xffe68d2f};
    private static final String[] PROFILES={"0 缓存渲染","1 诊断路径","2 小预算"};
    @Override protected void onCreate(Bundle saved){
        super.onCreate(saved);
        entry=ENTRY.claim();if(entry==null){blockedPanel("缺少原生启动授权；不会自动打开或创建世界。");return;}
        try{scene=process(this);}catch(RuntimeException|LinkageError unavailable){blockedPanel("原创编辑组件未核验可用；保留旧所有者，不自动接管。");return;}
        visit=scene.claim(this::refresh);
        if(visit==null){blockedPanel("另一页面仍持有原创编辑会话；不会新建第二所有者。");return;}
        build();refresh();
    }
    private int dp(int n){return Math.round(n*getResources().getDisplayMetrics().density);}
    private TextView text(String s,int sp){TextView t=new TextView(this);t.setTextColor(Color.WHITE);t.setTextSize(sp);t.setText(s);return t;}
    private LinearLayout row(){LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.HORIZONTAL);l.setGravity(Gravity.CENTER_VERTICAL);return l;}
    private LinearLayout column(){LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.VERTICAL);return l;}
    private Button button(String label,Runnable action){Button b=new Button(this);b.setAllCaps(false);b.setTextSize(13);b.setText(label);b.setMinHeight(dp(48));b.setMinimumHeight(dp(48));b.setOnClickListener(v->action.run());return b;}
    private void add(LinearLayout r,View v){r.addView(v,new LinearLayout.LayoutParams(0,-2,1));}
    private void note(LinearLayout r,String value,int sp){TextView t=text(value,sp);t.setPadding(dp(4),dp(5),dp(4),dp(4));r.addView(t,new LinearLayout.LayoutParams(-1,-2));}
    private void section(LinearLayout root,String heading){TextView t=text(heading,17);t.setPadding(0,dp(12),0,dp(4));root.addView(t);}
    private EditText field(LinearLayout r,String title,String initial,boolean decimal,ArrayList<EditText> list){
        LinearLayout cell=column();TextView label=text(title,12);cell.addView(label);EditText e=new EditText(this);
        e.setText(initial);e.setSingleLine(true);e.setTextColor(Color.WHITE);e.setTextSize(15);
        e.setInputType(InputType.TYPE_CLASS_NUMBER|InputType.TYPE_NUMBER_FLAG_SIGNED|(decimal?InputType.TYPE_NUMBER_FLAG_DECIMAL:0));
        e.setFilters(new InputFilter[]{new InputFilter.LengthFilter(decimal?16:14)});
        e.setSaveEnabled(false);e.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);cell.addView(e);add(r,cell);list.add(e);return e;
    }
    private String value(EditText t){return t.getText().toString();}
    private void blockedPanel(String m){LinearLayout l=column();l.setBackgroundColor(0xff1c252d);l.setPadding(dp(16),dp(16),dp(16),dp(16));l.addView(text(m,16));l.addView(button("返回",this::finish));setContentView(l);}
    private static final class RatioSurface extends SurfaceView{
        RatioSurface(Activity a){super(a);}
        @Override protected void onMeasure(int ws,int hs){
            int maxW=View.MeasureSpec.getSize(ws);int h=Math.max(1,Math.min((int)((long)maxW*3/4),getResources().getDisplayMetrics().heightPixels/2));
            setMeasuredDimension(Math.max(1,Math.min(maxW,h*4/3)),h); // view only, selected buffer independent
        }
    }
    private static final class Reticle extends View{
        private final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
        Reticle(Activity a){super(a);setClickable(false);setFocusable(false);p.setColor(0xeeffffff);p.setStrokeWidth(2);}
        @Override protected void onDraw(Canvas c){float x=getWidth()*.5f,y=getHeight()*.5f,len=Math.max(5,Math.min(getWidth(),getHeight())*.025f);
            c.drawLine(x-len,y,x+len,y,p);c.drawLine(x,y-len,x,y+len,p);}
    }
    private void build(){
        ScrollView scroll=new ScrollView(this);LinearLayout root=column();root.setBackgroundColor(0xff182129);root.setPadding(dp(10),dp(10),dp(10),dp(20));scroll.addView(root);
        note(root,"原创三维编辑预览 · 双层 Y",20);
        note(root,"同一 Rust 原创运行时；固定 18 个热区块和独立 SWD2 存档。不是 Minecraft、Java 模组或完整生存。编辑需手动保存；退出界面保留本进程 CPU，进程被杀会丢失未存编辑。",13);
        setup=column();root.addView(setup);
        section(setup,"1 · 明确选择生成参数");
        LinearLayout r=row();seed=field(r,"种子（有符号）","-193721",false,setupInputs);setup.addView(r);
        r=row();cx=field(r,"区块 X","-101",false,setupInputs);cy=field(r,"区块 Y","-2",false,setupInputs);cz=field(r,"区块 Z","99",false,setupInputs);setup.addView(r);
        r=row();fx=field(r,"局部脚 X","8.2",true,setupInputs);fy=field(r,"局部脚 Y","16.001",true,setupInputs);fz=field(r,"局部脚 Z","12.2",true,setupInputs);setup.addView(r);
        note(setup,"示例参数在主机验证过。中心 X/Z：±1,874,999，Y：−64..62；局部脚坐标必须精确在 48×32×48 区域内，原生另核对站立位置。打开时不能偷换种子/位置。",12);
        profileText=text("配置：尚未选择。",13);setup.addView(profileText);
        r=row();for(int i=0;i<3;i++){final int id=i;Button b=button(PROFILES[i],()->chooseProfile(id));profileButtons.add(b);add(r,b);}setup.addView(r);
        note(setup,"0 使用元素缓存；1 原创诊断路径；2 限定所有者预算，远处窗口可能被拒绝。不会自动换模式。",12);
        r=row();create=button("创建新存档（仅空）",()->openWorld(true));open=button("明确打开现有",()->openWorld(false));add(r,create);add(r,open);setup.addView(r);
        note(setup,"只有设备应用私有的独立原创新存档。创建冲突不覆盖；打开失败不自动创建、恢复备份或改种子。",12);
        section(root,"2 · 可编辑窗口");
        status=text("等待明确操作。",14);report=text("暂无已核验快照。",12);root.addView(status);root.addView(report);
        localNotice=text("",12);localNotice.setTextColor(0xffffd080);root.addView(localNotice);
        buffer=text("请选择明确的逻辑像素缓冲（不自动降级）。",12);root.addView(buffer);
        r=row();for(Size s:new Size[]{new Size(160,120),new Size(320,240),new Size(512,384)}){
            Button b=button(s.width+"×"+s.height,()->selectSize(s));sizes.add(b);add(r,b);
        }root.addView(r);
        RatioSurface surface=new RatioSurface(this);FrameLayout frame=new FrameLayout(this);frame.setBackgroundColor(0xff10171c);
        frame.addView(surface,new FrameLayout.LayoutParams(-2,-2,Gravity.CENTER));
        Reticle reticle=new Reticle(this);frame.addView(reticle,new FrameLayout.LayoutParams(-1,-1,Gravity.CENTER));root.addView(frame,new LinearLayout.LayoutParams(-1,-2));
        // Existing strict holder adapter: no automatic attach, no second
        // EGL renderer or implicit framework swap.
        bridge=new SurfaceHolderEglBridge(surface.getHolder(),scene.loop,3000,new SurfaceHolderEglBridge.LifecycleListener(){
            @Override public void onRevoking(SurfaceLease<Surface> lease){cancelIntent();visibleModal=null;if(visit!=null)scene.onRevoking(lease);}
            @Override public void onRetired(SurfaceLease<Surface> lease,Retirement proof){if(visit!=null)scene.onRetired(lease,proof);}
        });
        note(root,"十字仅指示观察方向。EGL 接受一次提交不等于屏幕实际显示，也不代表 FPS。",12);
        r=row();connect=button("连接 EGL",this::connect);availability=button("核对 Surface 可用",this::availability);add(r,connect);add(r,availability);root.addView(r);
        r=row();acquire=button("获取提交路径并刷新",()->action(EditableScene3DManualSession.Action.simple(Kind.ACQUIRE),true,true));
        refreshFrame=button("刷新画面（一次）",this::refreshPicture);add(r,acquire);add(r,refreshFrame);root.addView(r);
        r=row();disconnect=button("退出 EGL（保留编辑）",this::retire);reset=button("重置可恢复渲染器",()->action(EditableScene3DManualSession.Action.simple(Kind.RESET),false,false));add(r,disconnect);add(r,reset);root.addView(r);
        section(root,"3 · 操作一次并刷新");
        note(root,"每次按键固定 100 ms 位移或一次转向，只执行一个明确动作和至多一次私有绘制＋EGL 提交。不会自动移动、循环绘制或放置方块。",12);
        r=row();movementButton(r,"前",EditableScene3DManualSession.Action.step(.1f,0,1,false));movementButton(r,"左",EditableScene3DManualSession.Action.step(.1f,-1,0,false));movementButton(r,"后",EditableScene3DManualSession.Action.step(.1f,0,-1,false));movementButton(r,"右",EditableScene3DManualSession.Action.step(.1f,1,0,false));movementButton(r,"跳",EditableScene3DManualSession.Action.step(.1f,0,0,true));root.addView(r);
        r=row();movementButton(r,"向左看",EditableScene3DManualSession.Action.look(-.16f,0));movementButton(r,"向右看",EditableScene3DManualSession.Action.look(.16f,0));
        movementButton(r,"向上看",EditableScene3DManualSession.Action.look(0,-.12f));movementButton(r,"向下看",EditableScene3DManualSession.Action.look(0,.12f));root.addView(r);
        section(root,"4 · 原创方块材料");
        r=row();for(int i=0;i<7;i++){final int id=i+1;Button b=button(MATERIALS[i],()->action(EditableScene3DManualSession.Action.select(id),true,false));
            b.setBackgroundTintList(android.content.res.ColorStateList.valueOf(MATERIAL_COLORS[i]));b.setTextColor(Color.WHITE);materials.add(b);add(r,b);
            if(i==3){root.addView(r);r=row();}
        }root.addView(r);
        r=row();remove=button("移除瞄准方块",()->edit(1));place=button("放置所选材料",()->edit(2));add(r,remove);add(r,place);root.addView(r);
        note(root,"编辑按钮只在当前明确绘制及实际 EGL 提交收据均核验后启用。一按只尝试一次；未命中则不改变方块，不补执行，不自动放置。",12);
        section(root,"5 · 有符号区块转换");
        note(root,"窗口移动先要已保存干净且无阻塞；显式转换期间旧场景可提交画面但不可编辑。",12);
        r=row();for(int i=0;i<6;i++){int axis=i/2,d=i%2==0?-1:1;
            Button b=button((axis==0?"X":axis==1?"Y":"Z")+(d<0?"−":"+"),()->action(EditableScene3DManualSession.Action.shift(axis==0?d:0,axis==1?d:0,axis==2?d:0),false,false));shifts.add(b);add(r,b);
        }root.addView(r);
        r=row();tx=field(r,"目标区块 X","101",false,targetInputs);ty=field(r,"目标区块 Y","62",false,targetInputs);tz=field(r,"目标区块 Z","-101",false,targetInputs);root.addView(r);
        r=row();tfx=field(r,"目标脚 X","19.2",true,targetInputs);tfy=field(r,"目标脚 Y","14.001",true,targetInputs);tfz=field(r,"目标脚 Z","12.2",true,targetInputs);root.addView(r);
        r=row();teleport=button("明确转换到目标区块",()->teleport(false));teleportCurrent=button("只移动到本窗口脚坐标",()->teleport(true));add(r,teleport);add(r,teleportCurrent);root.addView(r);
        r=row();stage=button("暂存一步",()->action(EditableScene3DManualSession.Action.simple(Kind.STAGE),false,false));stageAll=button("暂存剩余（最多18）",this::stageRemaining);
        commit=button("明确提交转换",()->action(EditableScene3DManualSession.Action.simple(Kind.COMMIT),true,false));cancel=button("取消转换",()->action(EditableScene3DManualSession.Action.simple(Kind.CANCEL),false,false));add(r,stage);add(r,stageAll);add(r,commit);add(r,cancel);root.addView(r);
        note(root,"批量暂存只在当前精确转换授权下逐块执行，任何失败立即停止，不自动提交。退出 EGL 后仍能明确取消待转换。",12);
        section(root,"6 · 退出 EGL 后手动保存与恢复");
        r=row();save=button("明确保存",()->action(EditableScene3DManualSession.Action.simple(Kind.SAVE),false,false));reconcile=button("明确对账（不写入重试）",()->action(EditableScene3DManualSession.Action.simple(Kind.RECONCILE),false,false));closeCpu=button("关闭干净 CPU",()->action(EditableScene3DManualSession.Action.simple(Kind.CLOSE),false,false));add(r,save);add(r,reconcile);add(r,closeCpu);root.addView(r);
        r=row();prepareDiscard=button("准备丢弃未保存／阻塞内存",()->action(EditableScene3DManualSession.Action.simple(Kind.PREPARE_DISCARD),false,false));prepareRecovery=button("准备处理干净关闭障碍",()->action(EditableScene3DManualSession.Action.simple(Kind.PREPARE_RECOVERY),false,false));add(r,prepareDiscard);add(r,prepareRecovery);root.addView(r);
        modalPanel=column();modalPanel.setPadding(dp(10),dp(8),dp(10),dp(8));modalPanel.setBackgroundColor(0xff543d32);modalText=text("",14);modalPanel.addView(modalText);
        r=row();confirm=button("独立确认本次操作",()->confirmModal(true));cancelConfirm=button("取消确认",()->confirmModal(false));add(r,confirm);add(r,cancelConfirm);modalPanel.addView(r);modalPanel.setVisibility(View.GONE);root.addView(modalPanel);
        r=row();add(r,button("核对当前状态",()->{pollBudget=100;refresh();}));add(r,button("返回（保留 CPU）",this::finish));root.addView(r);
        note(root,"退场必须等旧 Surface 的所有者实际停止。若驱动挂住可能 ANR；不会假报清理或启用第二个所有者。此预览无自动同步、上传、救援覆盖或执行模组。",12);
        setContentView(scroll);
    }
    private void movementButton(LinearLayout r,String name,EditableScene3DManualSession.Action a){Button b=button(name,()->action(a,true,false));movement.add(b);add(r,b);}
    private void chooseProfile(int id){if(!live||scene==null||!scene.canOpen(visit))return;profile=id;localNotice.setText("");refresh();}
    private void openWorld(boolean createNew){
        if(!live||profile<0||!scene.canOpen(visit))return;
        try{
            EditableScene3DRoute.Open exact=EditableScene3DForm.open(createNew,value(seed),value(cx),value(cy),value(cz),value(fx),value(fy),value(fz),profile);
            localNotice.setText("");scene.open(visit,exact);
        }catch(IllegalArgumentException invalid){localNotice.setText("输入不合法：请输入明确有符号整数和有限局部坐标；没有调用原生打开。");}
        refresh();
    }
    private void selectSize(Size exact){
        if(!live||visit==null||intent!=null||scene.pending(visit)||scene.hasPort(visit)||scene.blocked(visit)||scene.modal(visit)!=null)return;
        if(bridge.selectSize(exact)){cancelIntent();selected=exact;pollBudget=100;buffer.setText("明确选择逻辑缓冲 "+exact.width+"×"+exact.height+"（仍需实际 Surface 与 RGBA8 匹配）");}
        else localNotice.setText("原 Surface 未完成退场；不会改尺寸或回退。");refresh();
    }
    private void connect(){if(!live||selected==null||intent!=null)return;SurfaceLease<Surface> exact=bridge.available();if(exact!=null&&selected.equals(exact.size)&&scene.canAttach(visit,exact)){cancelIntent();scene.attach(visit,exact);}else localNotice.setText("尚无实际匹配的 Surface，请核对尺寸/退场。");refresh();}
    private void availability(){if(!live||scene.hasPort(visit)||scene.pending(visit)||scene.blocked(visit))return;bridge.resumeAvailability();pollBudget=100;refresh();}
    private void retire(){if(!live)return;cancelIntent();visibleModal=null;bridge.pauseAndRevoke();pollBudget=100;refresh();}
    private void cancelIntent(){intent=null;frameScope=new Object();}
    private void edit(int action){if(live&&scene.canEdit(visit))action(EditableScene3DManualSession.Action.edit(action),true,false);else{localNotice.setText("需当前一次明确的绘制及 EGL 接受收据；请先刷新。");refresh();}}
    private void action(EditableScene3DManualSession.Action a,boolean refreshAfter,boolean acquireAction){
        if(!live||intent!=null||scene.pending(visit)||!scene.can(visit,a.kind))return;
        localNotice.setText("");
        if(refreshAfter)intent=EditableScene3DManualIntent.frame(frameScope,scene.snapshot(visit),true,acquireAction);
        if(!scene.command(visit,a)){intent=null;localNotice.setText("本次操作未获当前授权；没有自动重试。");}
        refresh();
    }
    private void teleport(boolean currentOnly){
        if(!live||intent!=null)return;
        try{
            if(currentOnly){float[] feet=EditableScene3DForm.localFeet(value(tfx),value(tfy),value(tfz));action(EditableScene3DManualSession.Action.teleportCurrent(feet[0],feet[1],feet[2]),true,false);}
            else{EditableScene3DForm.Target t=EditableScene3DForm.target(value(tx),value(ty),value(tz),value(tfx),value(tfy),value(tfz));action(EditableScene3DManualSession.Action.teleport(t.x,t.y,t.z,t.fx,t.fy,t.fz),false,false);}
        }catch(IllegalArgumentException invalid){localNotice.setText("目标有符号坐标或局部脚坐标不合法；没有调用转换。");refresh();}
    }
    private void refreshPicture(){if(!live||intent!=null||!scene.can(visit,Kind.DRAW))return;
        intent=EditableScene3DManualIntent.frame(frameScope,scene.snapshot(visit),false,false);localNotice.setText("");refresh();}
    private void stageRemaining(){if(!live||intent!=null||!scene.can(visit,Kind.STAGE))return;
        intent=EditableScene3DManualIntent.stages(frameScope,scene.snapshot(visit));localNotice.setText("");refresh();}
    private void advanceIntent(){
        EditableScene3DManualIntent p=intent;if(p==null)return;
        if(p.awaitingAction()&&!scene.pending(visit))localNotice.setText(scene.notice(visit));
        EditableScene3DManualIntent.Next next=p.next(frameScope,scene.snapshot(visit),live,scene.currentGl(visit),scene.blocked(visit),scene.pending(visit),
                scene.can(visit,Kind.DRAW),scene.drawReady(visit),scene.can(visit,Kind.PRESENT),scene.can(visit,Kind.STAGE));
        if(next==EditableScene3DManualIntent.Next.WAIT)return;
        if(next==EditableScene3DManualIntent.Next.STOP){intent=null;localNotice.setText("明确的单次画面／暂存请求已停止；不会重试或自动编辑。");return;}
        if(next==EditableScene3DManualIntent.Next.DONE){intent=null;return;} // not proof of native success
        Kind k=next==EditableScene3DManualIntent.Next.DRAW?Kind.DRAW:next==EditableScene3DManualIntent.Next.PRESENT?Kind.PRESENT:Kind.STAGE;
        if(!scene.command(visit,EditableScene3DManualSession.Action.simple(k))){intent=null;localNotice.setText("后续单次请求未获当前授权；停止。");}
    }
    private void confirmModal(boolean decision){
        if(!live||visibleModal==null||visibleModal!=scene.modal(visit))return;
        EditableScene3DManualSession.Modal exact=visibleModal;visibleModal=null;localNotice.setText("");
        scene.confirm(visit,exact,decision);refresh();
    }
    private void updateFocus(){
        if(scene==null||visit==null||destroyed)return;boolean next=resumed&&focused;if(live==next)return;live=next;
        if(live){frameScope=new Object();scene.foreground(visit,true);bridge.resumeAvailability();pollBudget=100;}
        else{
            cancelIntent();visibleModal=null;
            try{scene.foreground(visit,false);}
            finally{try{bridge.pauseAndRevoke();}finally{ui.removeCallbacks(poll);pollPosted=false;}}
        }
        refresh();
    }
    @Override protected void onResume(){super.onResume();resumed=true;focused=hasWindowFocus();updateFocus();}
    @Override public void onWindowFocusChanged(boolean value){super.onWindowFocusChanged(value);focused=value;updateFocus();}
    @Override protected void onPause(){resumed=false;try{updateFocus();}finally{super.onPause();}}
    @Override protected void onDestroy(){
        destroyed=true;live=false;cancelIntent();visibleModal=null;ui.removeCallbacks(poll);pollPosted=false;
        try{
            if(scene!=null&&visit!=null){
                try{scene.foreground(visit,false);}
                finally{
                    try{if(bridge!=null)bridge.detachCallbacks();}
                    finally{
                        boolean detached=scene.detach(visit);visit=null;
                        if(detached&&entry!=null)ENTRY.detach(entry,scene.cleanNoLease());
                    }
                }
            }else if(entry!=null){
                // Failed claim/init is not verified clean ownership. Retain
                // shared authority conservatively rather than start another.
                ENTRY.detach(entry,!initializationFault&&process!=null&&process.cleanNoLease());
            }
            entry=null;releaseParkedIfProof();
        }finally{super.onDestroy();}
    }
    private void enabled(Button b,boolean yes){if(b!=null)b.setEnabled(yes);}
    private void refresh(){refresh(true);}
    private void refresh(boolean allowExplicitIntent){
        if(destroyed||refreshing||visit==null||bridge==null||status==null)return;refreshing=true;
        try{
            if(scene.wantsSurfaceRevoke(visit)){cancelIntent();bridge.pauseAndRevoke();}
            bridge.lastLifecycleRetirement(); // exact main delivery only
            if(allowExplicitIntent)advanceIntent();
            EditableScene3DInfo b=scene.snapshot(visit);
            boolean busy=scene.pending(visit)||intent!=null,blocked=scene.blocked(visit),gl=scene.currentGl(visit);
            boolean has=scene.hasCpu(visit);
            visibleModal=scene.modal(visit);boolean ordinary=live&&!busy&&!blocked&&visibleModal==null;
            status.setText(scene.notice(visit)+(blocked?" · 保持隔离/未核验":"")+(intent!=null?" · 本次请求进行中":""));
            if(b==null)report.setText(has?"保留原生所有权；当前快照不可核验。":"无已核验 CPU 世界。");
            else report.setText(String.format(Locale.ROOT,
                "上次已核验快照：seed %d · 中心 (%d,%d,%d) · 局部脚 %.2f %.2f %.2f\n场景 r%d · 编辑版本 %d / 已存 %d · 改动项 %d · %s%s\n%s · 原生当前材料：%s · %s",
                b.seed(),b.x(),b.y(),b.z(),b.local(0),b.local(1),b.local(2),b.scene(),b.live(),b.saved(),b.at(137),b.dirty()?"未保存":"干净",b.blocked()!=0?" / 存档操作受阻":"",b.pending()?"待转换 "+b.staged()+"/"+b.total():"无待转换",
                MATERIALS[b.material()-1],scene.canEdit(visit)?"当前明确提交收据可编辑":"当前无可编辑新收据"));
            setup.setVisibility(has?View.GONE:View.VISIBLE);
            boolean editableForm=ordinary&&!has&&scene.canOpen(visit);
            for(EditText e:setupInputs)e.setEnabled(editableForm);
            for(int i=0;i<profileButtons.size();i++){profileButtons.get(i).setText((i==profile?"✓ ":"")+PROFILES[i]);enabled(profileButtons.get(i),editableForm);}
            profileText.setText(profile<0?"配置：尚未选择。":"配置："+PROFILES[profile]);
            enabled(create,editableForm&&profile>=0);enabled(open,editableForm&&profile>=0);
            SurfaceLease<Surface> available=live?bridge.available():null;
            enabled(connect,ordinary&&has&&selected!=null&&available!=null&&selected.equals(available.size)&&scene.canAttach(visit,available));
            enabled(availability,ordinary&&!scene.hasPort(visit)&&scene.loop.canSelectSize());
            enabled(disconnect,live&&scene.hasPort(visit));for(Button s:sizes)enabled(s,ordinary&&!scene.hasPort(visit)&&scene.loop.canSelectSize());
            enabled(acquire,ordinary&&scene.can(visit,Kind.ACQUIRE));enabled(refreshFrame,ordinary&&b!=null&&b.route()&&scene.can(visit,Kind.DRAW));
            enabled(reset,ordinary&&scene.can(visit,Kind.RESET));
            for(Button x:movement)enabled(x,ordinary&&b!=null&&b.route()&&scene.can(visit,Kind.CONTROL));
            for(int i=0;i<materials.size();i++){Button x=materials.get(i);x.setText((b!=null&&b.material()==i+1?"✓ ":"")+MATERIALS[i]);enabled(x,ordinary&&b!=null&&b.route()&&scene.can(visit,Kind.SELECT));}
            enabled(remove,ordinary&&scene.canEdit(visit));enabled(place,ordinary&&scene.canEdit(visit));
            for(Button x:shifts)enabled(x,ordinary&&scene.can(visit,Kind.BEGIN_SHIFT));
            for(EditText x:targetInputs)x.setEnabled(ordinary&&gl&&(scene.can(visit,Kind.BEGIN_TELEPORT)||scene.can(visit,Kind.TELEPORT_CURRENT)));
            enabled(teleport,ordinary&&scene.can(visit,Kind.BEGIN_TELEPORT));enabled(teleportCurrent,ordinary&&scene.can(visit,Kind.TELEPORT_CURRENT));
            enabled(stage,ordinary&&scene.can(visit,Kind.STAGE));enabled(stageAll,ordinary&&scene.can(visit,Kind.STAGE));enabled(commit,ordinary&&scene.can(visit,Kind.COMMIT));enabled(cancel,ordinary&&scene.can(visit,Kind.CANCEL));
            enabled(save,ordinary&&scene.can(visit,Kind.SAVE));enabled(reconcile,ordinary&&scene.can(visit,Kind.RECONCILE));enabled(closeCpu,ordinary&&scene.can(visit,Kind.CLOSE));
            enabled(prepareDiscard,ordinary&&scene.can(visit,Kind.PREPARE_DISCARD));enabled(prepareRecovery,ordinary&&scene.can(visit,Kind.PREPARE_RECOVERY));
            EditableScene3DManualSession.Modal m=visibleModal;
            modalPanel.setVisibility(m==null?View.GONE:View.VISIBLE);
            if(m!=null){
                String detail=" 当前编辑版本 "+m.live+"／已存 "+m.saved+"。";
                if(m.cleanRecovery){modalText.setText("干净关闭障碍：仅在当前实际障碍仍相同的情况下，明确释放内存 CPU 所有权；不写、不删、不自动回退。若已修复则保留所有权，需另点关闭。"+detail);confirm.setText("确认释放干净受阻所有权");}
                else{modalText.setText("丢弃未保存或受阻的内存编辑：确认会释放内存 CPU 所有权，未存编辑不能恢复。已有主文件及待处理残留不删除、不补写或自动恢复。"+detail+(m.blocked!=0?" 当前存在存档阻塞。":""));confirm.setText("确认丢弃未保存内存编辑");}
            }
            enabled(confirm,live&&m!=null&&!busy&&!blocked);enabled(cancelConfirm,live&&m!=null&&!busy&&!blocked);
            // Only bounded metadata poll waiting exact surface/retirement.
            // No implicit attach/GL/frame or save in polling.
            if(live&&pollBudget>0&&!pollPosted&&(scene.retiring(visit)||selected!=null&&!scene.hasPort(visit)&&available==null)){
                pollPosted=true;ui.postDelayed(poll,100);
            }
        }finally{refreshing=false;}
    }
}
