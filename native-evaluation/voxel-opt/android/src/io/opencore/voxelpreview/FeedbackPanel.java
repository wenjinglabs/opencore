package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Context;
import android.content.ClipboardManager;
import android.content.ClipData;
import android.graphics.Typeface;
import android.widget.*;
import android.view.View;
import java.lang.ref.WeakReference;

/** Inline explicitly local coded feedback UI. No new Activity, permissions, network or auto upload. */
final class FeedbackPanel {
    private final Activity activity;
    private final FeedbackGate gate;
    private final VoxelApplication app;
    private final LinearLayout root,choices;
    private final TextView preview,status;
    private final Button copy,cancel,evidence,show;
    private final java.util.ArrayList<Button> codes=new java.util.ArrayList<>();
    private FeedbackGate.Choice chosen;
    private VoxelApplication.ReportCallback evidenceCallback;
    private boolean destroyed,expanded;
    FeedbackPanel(Activity activity){
        this.activity=activity;app=(VoxelApplication)activity.getApplication();gate=new FeedbackGate(installedVersion(activity));
        root=new LinearLayout(activity);root.setOrientation(LinearLayout.VERTICAL);
        TextView note=text("编码反馈（本地草稿）",16);note.setTypeface(Typeface.DEFAULT,Typeface.BOLD);root.addView(note);
        root.addView(text("只选择固定问题类型，不收集设备、账号、世界、日志、堆栈或自由文字。预览后由你明确复制 JSON；本应用不上传，系统剪贴板可能由系统或你选择的其他应用处理。",13));
        show=button("选择反馈问题");root.addView(show);
        choices=new LinearLayout(activity);choices.setOrientation(LinearLayout.VERTICAL);root.addView(choices);choices.setVisibility(View.GONE);
        add("显示异常",ManualFeedback.Feedback.RENDER_INCORRECT);add("操作控制问题",ManualFeedback.Feedback.CONTROLS_ISSUE);
        add("区块窗口移动失败",ManualFeedback.Feedback.WINDOW_MOVE_FAILED);add("绘制较慢",ManualFeedback.Feedback.SLOW_RENDER);
        add("卡顿",ManualFeedback.Feedback.STUTTER);add("内存压力",ManualFeedback.Feedback.MEMORY_PRESSURE);
        add("启动较慢",ManualFeedback.Feedback.STARTUP_SLOW);add("其他问题（不含文字）",ManualFeedback.Feedback.OTHER);
        evidence=button("读取最近未清理前台标记（可选）");choices.addView(evidence);
        choices.addView(text("仅现有本地诊断读取；过期或损坏的诊断记录按既有策略清理，不影响世界存档。",12));
        preview=text("",13);preview.setTypeface(Typeface.MONOSPACE);preview.setTextIsSelectable(true);choices.addView(preview);
        status=text("",13);choices.addView(status);
        copy=button("确认并复制 JSON");cancel=button("取消草稿");LinearLayout row=new LinearLayout(activity);row.setOrientation(LinearLayout.HORIZONTAL);row.addView(copy);row.addView(cancel);choices.addView(row);
        show.setOnClickListener(v->{if(!live())return;expanded=!expanded;choices.setVisibility(expanded?View.VISIBLE:View.GONE);show.setText(expanded?"收起反馈":"选择反馈问题");if(!expanded)clear("已取消未提交草稿。");update();});
        evidence.setOnClickListener(v->readEvidence());copy.setOnClickListener(v->copy());cancel.setOnClickListener(v->clear("已取消草稿。已复制内容无法撤回系统剪贴板。"));
        if(!gate.supported()){show.setText("当前版本尚未纳入反馈编码");root.addView(text("安装版本不在已核对本地编码范围内；不会伪造为旧版本。",13));}
        else if(gate.prospective()){root.addView(text("0.26.0 本地候选封包；接收端需独立核对该版本。本应用不发送。",13));}
        update();
    }
    View view(){return root;}
    private static String installedVersion(Context c){try{return c.getPackageManager().getPackageInfo(c.getPackageName(),0).versionName;}catch(Exception unavailable){return null;}}
    private TextView text(String s,float sp){TextView t=new TextView(activity);t.setText(s);t.setTextSize(sp);return t;}
    private Button button(String s){Button b=new Button(activity);b.setAllCaps(false);b.setText(s);return b;}
    private void add(String name,ManualFeedback.Feedback f){Button b=button(name);codes.add(b);choices.addView(b);b.setOnClickListener(v->{
        if(!live())return;evidenceCallback=null;chosen=gate.choose(f);display("已选择："+name);
    });}
    private boolean live(){return !destroyed&&!activity.isDestroyed()&&!activity.isFinishing()&&activity.hasWindowFocus()&&gate.active();}
    void foreground(boolean active){
        gate.foreground(active);
        if(!active){chosen=null;evidenceCallback=null;preview.setText("");status.setText("离开界面，草稿已取消；已复制内容不能撤回剪贴板。");}
        update();
    }
    void destroy(){destroyed=true;foreground(false);}
    private void clear(String message){gate.cancel();chosen=null;evidenceCallback=null;preview.setText("");status.setText(message);update();}
    private void display(String message){
        String body=gate.preview(chosen);
        if(body==null){clear("无法确认草稿。");return;}
        preview.setText(body+"\n确认后添加一次性随机报告编号（UUID）、固定封包字段。");
        status.setText(message);update();
    }
    private void update(){
        boolean a=live();show.setEnabled(a);
        for(Button b:codes)b.setEnabled(a);evidence.setEnabled(a&&!gate.evidenceBusy());
        copy.setEnabled(a&&gate.canConfirm(chosen));cancel.setEnabled(a&&(chosen!=null||gate.pendingEvidence()));
        copy.setText(gate.wasCopied(chosen)?"再次复制同一份 JSON":"确认并复制 JSON");
    }
    private void readEvidence(){
        if(!live())return;
        FeedbackGate.EvidenceRead ticket=gate.beginEvidence();if(ticket==null)return;
        chosen=null;preview.setText("");status.setText("正在读取用户明确请求的最近本地标记…");update();
        // VoxelApplication FIFO may callback after lifecycle loss. Do not retain this panel
        // through that worker; exact ticket and weak panel result handoff.
        WeakReference<FeedbackPanel> weak=new WeakReference<>(this);
        evidenceCallback=(report,failed)->{
            FeedbackPanel self=weak.get();if(self!=null)self.evidenceResult(ticket,report,failed);
        };
        try{app.requestLatest(evidenceCallback);}
        catch(RuntimeException unavailable){gate.finishEvidence(ticket,null,true,System.currentTimeMillis());clear("读取未调度，没有生成诊断草稿。");}
    }
    private void evidenceResult(FeedbackGate.EvidenceRead ticket,ExitPolicy.Report report,boolean failed){
        boolean expected=live()&&gate.exactEvidence(ticket);
        FeedbackGate.Choice actual=gate.finishEvidence(ticket,report,failed,System.currentTimeMillis());
        if(!expected){if(!destroyed)update();return;}
        // A stale evidence callback must not clear/replace newer user-selected feedback.
        if(actual==null){if(gate.pendingEvidence()||chosen!=null)return;evidenceCallback=null;preview.setText("");status.setText("没有可确认的保留标记，未生成诊断草稿。");update();return;}
        evidenceCallback=null;chosen=actual;
        display("实际本地记录表明上一前台标记未清理；diagnostics 仅是证据来源，不是故障归因。不推断崩溃或 fatal。版本字段为当前安装版本，不证明上一标记来自该版本。");
    }
    private void copy(){
        if(!live()||chosen==null)return;
        FeedbackGate.Copy approved=gate.authorizeCopy(chosen,System.currentTimeMillis());
        if(approved==null){clear("草稿失效或未确认，须重新选择。");return;}
        // Main-thread explicit click, preview and exact token already checked.
        if(!live()){gate.cancel();update();return;}
        boolean success=false;
        try{
            ClipboardManager clipboard=(ClipboardManager)activity.getSystemService(Context.CLIPBOARD_SERVICE);
            if(clipboard!=null){clipboard.setPrimaryClip(ClipData.newPlainText("OpenCore 编码反馈",approved.json()));success=true;}
        }catch(RuntimeException unavailable){}
        if(gate.finishCopy(approved,success)){
            status.setText(success?"已复制至系统剪贴板。未上传；由你决定是否分享。再次复制沿用同一报告编号。":"复制未确认。可主动重试同一份报告，不生成新编号。");
        }
        update();
    }
}
