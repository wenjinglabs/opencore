// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.app.Activity;
import android.content.*;
import android.os.*;
import android.graphics.Color;
import android.view.View;
import android.view.WindowManager;
import android.widget.*;
import io.opencore.coldownerbench.AndroidColdOwner;
import io.opencore.coldownerbench.NativeColdOwner;

/** Optional source-only internal CPU A/F test panel; no GL, game saves,
 * network, provider export, automatic start or mid-native cancellation. */
public final class ColdOwnerBenchmarkActivity extends Activity {
    private static final ColdOwnerIsolation ISOLATION=new ColdOwnerIsolation(StreamingPreviewLaunch.GATE);
    private static ColdOwnerBenchmarkFlow process;
    static boolean admitOldOwner(){return ISOLATION.enterOldOwner();}
    static boolean olderEntered(){return ISOLATION.oldEntered();}
    static boolean appWorkIdle(){return ISOLATION.workIdle();}
    /** Shared application worker admission: atomically exclude cold
     * pending/active before queue, keep exact permit across a dropped UI
     * callback, release only after actual task return. No false completion
     * on arbitrary fatal worker Error. */
    static boolean queueAppWork(java.util.concurrent.Executor executor,Runnable job){
        return ISOLATION.enqueue(executor,job);
    }
    static boolean coldBusy(){reap();return ISOLATION.coldBusy();}
    private static void reap(){if(Looper.myLooper()==Looper.getMainLooper()&&process!=null){process.reconcile();if(process.closed())process=null;}}
    private static boolean idle(VoxelApplication app){return app!=null&&app.coldOwnerAppIdle()&&!TypedPreviewHandoff.busy()&&!BenchmarkPlanDocuments.busy();}
    static boolean canLaunch(Activity from){
        if(from==null||Looper.myLooper()!=Looper.getMainLooper())return false;reap();
        return from.getApplication() instanceof VoxelApplication&&idle((VoxelApplication)from.getApplication())&&ISOLATION.canOffer(TypedPreviewHandoff.busy());
    }
    static boolean open(Activity from){
        if(from==null||!from.hasWindowFocus()||from.isFinishing()||from.isDestroyed()||!canLaunch(from))return false;
        StreamingEntryGate.Entry token=ISOLATION.offer(TypedPreviewHandoff.busy());if(token==null)return false;
        try{from.startActivity(new Intent(from,ColdOwnerBenchmarkActivity.class));return true;}
        catch(RuntimeException unavailable){ISOLATION.cancel(token);return false;}
    }
    static void cancelUnclaimed(){ISOLATION.cancelUnclaimed();reap();}
    private ColdOwnerBenchmarkFlow session;private ColdOwnerBenchmarkFlow.Visit visit;
    private boolean resumed,focused,live,destroyed,refreshing;
    private TextView status,preview;private Button quick,full,cancel,reveal,copy;private String shown;
    @Override protected void onCreate(Bundle saved){
        super.onCreate(saved);reap();
        VoxelApplication app=(VoxelApplication)getApplication();
        StreamingEntryGate.Entry entry=ISOLATION.claim(!idle(app));
        if(entry==null){blocked("缺少本次明确测试授权，或已有原生/文档工作。不会自动开始或接管旧会话。");return;}
        if(process!=null){blocked("旧测试所有者未核验退场。不会启用第二工作者。");return;}
        try{
            Handler main=new Handler(Looper.getMainLooper());
            process=session=new ColdOwnerBenchmarkFlow(ISOLATION,entry,ColdOwnerBenchmarkWorker.INSTANCE,
                p->AndroidColdOwner.runExplicit(app,p==ColdOwnerBenchmarkFlow.Profile.QUICK?NativeColdOwner.Profile.QUICK:NativeColdOwner.Profile.FULL),
                ColdOwnerReportCheck::android,main::post,()->idle(app));
            visit=session.attach(this::refresh);if(visit==null)throw new IllegalStateException("visit");
        }catch(RuntimeException|LinkageError unavailable){
            // No run was submitted before UI construction.
            if(session!=null){session.reconcile();if(session.closed())process=null;}else ISOLATION.finish(entry);
            blocked("测试组件／授权不可用；未开始本次测试。");return;
        }
        build();refresh();
    }
    private int dp(int n){return Math.round(n*getResources().getDisplayMetrics().density);}
    private LinearLayout column(){LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.VERTICAL);l.setPadding(dp(14),dp(12),dp(14),dp(12));l.setBackgroundColor(0xff1a232a);return l;}
    private TextView label(LinearLayout root,String s,int size){TextView t=new TextView(this);t.setTextColor(Color.WHITE);t.setTextSize(size);t.setText(s);root.addView(t);return t;}
    private Button button(LinearLayout root,String s,Runnable action){Button b=new Button(this);b.setAllCaps(false);b.setText(s);b.setOnClickListener(v->action.run());root.addView(b);return b;}
    private void blocked(String why){LinearLayout root=column();label(root,why,16);button(root,"返回",this::finish);setContentView(root);}
    private void build(){
        ScrollView scroll=new ScrollView(this);LinearLayout root=column();scroll.addView(root);
        label(root,"原创冷区块 CPU 对照 A/F（ARM64）",20);
        label(root,"本进程须从未进入原始/类型化/有限世界或区块查看器；其他原生会话、槽位及文档工作实际退场。不关闭、清除旧世界或强制停止进程。",13);
        label(root,"A 原路径 / F 组合候选；相同原创生成与校验，顺序执行。只测热进程中新建居民区块所有者及完整转换，不是 app 冷启动、画面 FPS、GPU、温度、功耗或 Minecraft 模组。",13);
        label(root,"系统报告严重热状态会拒绝开始；相同热状态代码也不证明温度稳定。选择一次固定快速或完整测试才运行。",13);
        status=label(root,"等待明确选择。",15);
        quick=button(root,"明确运行快速测试（5 路径 / 20 对）",()->start(ColdOwnerBenchmarkFlow.Profile.QUICK));
        full=button(root,"明确运行完整测试（13 路径 / 156 对）",()->start(ColdOwnerBenchmarkFlow.Profile.FULL));
        cancel=button(root,"取消本次报告（已执行工作不能强制中断）",()->{if(session!=null)session.cancel(visit);});
        button(root,"核对实际完成状态",this::refresh);
        label(root,"失焦、退出或取消会废弃结果；已取得授权的固定原生任务可能继续到实际返回，此前共享入口仍排他。没有计时器、自动重试、后台服务或自动上传。",12);
        reveal=button(root,"明确预览本地 JSON",()->{if(session!=null)session.reveal(visit);refresh();});
        copy=button(root,"复制已预览 JSON",this::copy);
        preview=label(root,"",11);preview.setTextIsSelectable(true);preview.setVisibility(View.GONE);
        label(root,"完整本地报告需离线参考工具进一步比较；逻辑字节不是实际 PSS。系统剪贴板可能自行同步。",12);
        button(root,"返回（保留未完成排他门）",this::finish);setContentView(scroll);
    }
    private void start(ColdOwnerBenchmarkFlow.Profile p){if(live&&!destroyed&&session!=null&&visit!=null&&idle((VoxelApplication)getApplication()))session.start(visit,p);refresh();}
    private void copy(){
        if(!live||session==null)return;String exact=session.copy(visit);if(exact==null){refresh();return;}
        try{ClipboardManager c=getSystemService(ClipboardManager.class);if(c==null){Toast.makeText(this,"剪贴板不可用",Toast.LENGTH_SHORT).show();return;}
            c.setPrimaryClip(ClipData.newPlainText("OpenCore local cold owner A-F",exact));Toast.makeText(this,"已复制本地报告；系统剪贴板可能同步。",Toast.LENGTH_SHORT).show();
        }catch(RuntimeException refused){Toast.makeText(this,"复制未确认；应用没有上传。",Toast.LENGTH_SHORT).show();}
    }
    private void refresh(){
        if(destroyed||refreshing||session==null||visit==null||status==null)return;refreshing=true;
        try{
            session.reconcile();ColdOwnerReportCheck.Checked r=session.report(visit);String line;
            if(session.busy())line=session.phase()==ColdOwnerBenchmarkFlow.Phase.DRAINING?"已废弃结果；仍等待实际原生工作返回。":"正在运行所选固定测试；保持当前前台。";
            else if(r!=null){String thermal=r.thermal.equals("same_reported_status")?"热状态代码相同（非温度稳定）":r.thermal.equals("changed_or_severe")?"热状态变化或严重（非受控结论）":"热状态不可用";
                line="完整本地 CPU 报告 · "+r.workloads+" 路径 / "+r.pairs+" 平衡对 · "+thermal+"。";}
            else line=session.phase()==ColdOwnerBenchmarkFlow.Phase.INVALID?"本次无可用当前报告（取消、热限制、组件/原生校验不可用或失去前台）。不会自动重试。":"等待明确选择。";
            if(olderEntered())line+=" 此进程曾尝试旧世界入口，禁止新测试。";
            status.setText(line);boolean start=live&&session.canStart(visit);quick.setEnabled(start);full.setEnabled(start);cancel.setEnabled(session.hasAnything(visit));
            reveal.setEnabled(live&&session.canPreview(visit));copy.setEnabled(live&&session.canCopy(visit));
            String exact=session.previewed(visit);if(exact!=shown){shown=exact;preview.setText(exact==null?"":exact);preview.setVisibility(exact==null?View.GONE:View.VISIBLE);}
            if(live&&session.busy())getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }finally{refreshing=false;}
    }
    private void focus(){boolean next=resumed&&focused&&!destroyed;if(live==next)return;live=next;if(session!=null&&visit!=null)session.foreground(visit,next);refresh();}
    @Override protected void onResume(){super.onResume();resumed=true;focused=hasWindowFocus();focus();}
    @Override public void onWindowFocusChanged(boolean value){super.onWindowFocusChanged(value);focused=value;focus();}
    @Override protected void onPause(){resumed=false;try{focus();}finally{getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);super.onPause();}}
    @Override protected void onDestroy(){destroyed=true;live=false;try{if(session!=null&&visit!=null){session.detach(visit);visit=null;}reap();}finally{super.onDestroy();}}
}
