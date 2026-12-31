// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Looper;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** Explicit local read-only ATIS screen. No game owner, path, persistent URI,
 * automatic picker/read on create, report export or rendering. */
public final class AtisInspectionActivity extends Activity {
    private static final AtisInspectionGate.Launch LAUNCH=new AtisInspectionGate.Launch();
    static boolean open(Activity from){
        if(Looper.myLooper()!=Looper.getMainLooper()||from==null||from.isFinishing()||from.isDestroyed()||StreamingPreviewLaunch.GATE.busy())return false;
        AtisInspectionGate.Launch.Entry e=LAUNCH.offer();if(e==null)return false;
        try{from.startActivity(new Intent(from,AtisInspectionActivity.class));return true;}
        catch(RuntimeException fail){LAUNCH.cancel(e);return false;}
    }
    static void cancelUnclaimed(){LAUNCH.cancelUnclaimed();}
    private final AtisInspectionGate gate=new AtisInspectionGate();
    private AtisInspectionGate.Launch.Entry entry;
    private boolean resumed,focused,destroyed;
    private AtisInspectionGate.Ticket selected;
    private Uri selectedUri; // only exact returned picker pending first foreground dispatch
    private Button choose,inspect,cancel;
    private TextView result;
    @Override protected void onCreate(Bundle saved){
        super.onCreate(saved);
        entry=LAUNCH.claim();
        if(entry==null||StreamingPreviewLaunch.GATE.busy()){finish();return;}
        ScrollView scroll=new ScrollView(this);
        LinearLayout content=new LinearLayout(this);content.setOrientation(LinearLayout.VERTICAL);
        int pad=(int)(16*getResources().getDisplayMetrics().density+.5f);content.setPadding(pad,pad,pad,pad);scroll.addView(content);
        label(content,"ATIS 规范区块备份检查（只读）",22);
        label(content,"单个 ATIS v1 文件，登记表 v2。Android 检查上限 256 KiB（不是格式理论上限）；不是 MCSR、Minecraft 世界、游戏导入、渲染或模组兼容测试。",15);
        label(content,"只显示规范调色板条目、实际格子和属性计数。不显示名称、路径、坐标、指纹或原始身份，不写存档、不复制、不上传。文档提供方可能自行同步，读取可能阻塞；选择后必须再明确点击检查，不会自动读取或重试。",14);
        choose=new Button(this);choose.setText("明确选择一个 ATIS 文件");choose.setAllCaps(false);choose.setOnClickListener(v->pick());content.addView(choose);
        inspect=new Button(this);inspect.setText("读取并检查所选文件");inspect.setOnClickListener(v->dispatchSelected());content.addView(inspect);
        cancel=new Button(this);cancel.setText("取消本次选择或检查");cancel.setOnClickListener(v->cancelInspection());content.addView(cancel);
        result=label(content,"尚未检查文件。",14);result.setTextIsSelectable(false);result.setSaveEnabled(false);
        Button back=new Button(this);back.setText("返回启动器");back.setOnClickListener(v->finish());content.addView(back);
        setContentView(scroll);refresh();
    }
    private TextView label(LinearLayout parent,String text,int size){
        TextView v=new TextView(this);v.setText(text);v.setTextSize(size);v.setPadding(0,8,0,8);parent.addView(v);return v;
    }
    private boolean live(){return entry!=null&&resumed&&focused&&!destroyed&&!isFinishing()&&!isDestroyed();}
    private void refresh(){
        if(choose!=null)choose.setEnabled(live()&&!gate.busy()&&!StreamingPreviewLaunch.GATE.busy());
        if(inspect!=null)inspect.setEnabled(live()&&selected!=null&&selectedUri!=null&&gate.ready(selected)&&!StreamingPreviewLaunch.GATE.busy());
        if(cancel!=null)cancel.setEnabled(live()&&gate.busy());
    }
    private void cancelInspection(){
        if(!live())return;
        forgetSelection();gate.cancelCurrent();notice("本次检查已取消。已开始的提供方读取实际返回之前，不会再启动另一个区块检查。");refresh();
    }
    private void notice(String text){if(result!=null)result.setText(text);}
    private void forgetSelection(){selected=null;selectedUri=null;}
    private Uri exactContent(Intent data){
        if(data==null)return null;
        Uri uri=data.getData();if(uri==null||!"content".equals(uri.getScheme()))return null;
        ClipData clip=data.getClipData();
        // Some document providers return a redundant one-item ClipData.
        // Accept only an exact same single content URI, never multi-item.
        if(clip!=null&&(clip.getItemCount()!=1||!uri.equals(clip.getItemAt(0).getUri())||clip.getItemAt(0).getIntent()!=null))return null;
        return uri;
    }
    private void pick(){
        if(!live()||StreamingPreviewLaunch.GATE.busy())return;
        VoxelApplication app=(VoxelApplication)getApplication();
        if(app.typedInspectionBusy()){notice("已有区块读取未完成。等待实际退出后再手动选择。");return;}
        AtisInspectionGate.Ticket t=gate.choose();if(t==null){notice("当前已有选择或读取，或本进程选择号已耗尽。");return;}
        notice("等待你选择单个 ATIS 文件。");refresh();
        try{
            Intent choose=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            choose.putExtra(Intent.EXTRA_ALLOW_MULTIPLE,false);choose.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            startActivityForResult(choose,t.request);
        }catch(RuntimeException unavailable){gate.cancelPicker(t);notice("文件选择器不可用。");refresh();}
    }
    @Override protected void onActivityResult(int request,int status,Intent data){
        super.onActivityResult(request,status,data);
        if(entry==null||destroyed||isFinishing()||!gate.matchesPicker(request))return;
        Uri uri=null;try{if(status==RESULT_OK)uri=exactContent(data);}catch(RuntimeException invalid){}
        AtisInspectionGate.Ticket t=gate.result(request,uri!=null);
        if(t==null){forgetSelection();notice("未选择有效的单个文档；未读取。");refresh();return;}
        selected=t;selectedUri=uri;
        notice("已选择一个文档。回到当前前台后，明确点击“读取并检查所选文件”。");refresh();
    }
    private void dispatchSelected(){
        if(!live()||selected==null||selectedUri==null||!gate.ready(selected))return;
        AtisInspectionGate.Ticket t=selected;Uri uri=selectedUri;forgetSelection();
        if(!gate.dispatch(t))return;
        if(StreamingPreviewLaunch.GATE.busy()){gate.rejectSubmission(t);notice("其他原生会话仍在使用；未读取。");refresh();return;}
        notice("有界读取并校验中…");
        VoxelApplication app=(VoxelApplication)getApplication();
        if(!app.inspectAtisDocument(uri,gate,t,answer->{
            if(!destroyed&&!isFinishing()&&!isDestroyed()&&gate.take(t)&&live())notice(answer.message());
            if(!destroyed)refresh();
        })){
            gate.rejectSubmission(t);notice("已有区块读取或工作线程不可用；未读取。");
        }
        refresh();
    }
    private void update(){
        if(destroyed)return;
        boolean was=gate.live(),now=live();
        gate.foreground(now);
        if(was&&!now){forgetSelection();notice("已离开前台，之前的检查或显示已取消。");}
        refresh(); // never dispatch a read on return/focus callbacks
    }
    @Override protected void onResume(){super.onResume();resumed=true;focused=hasWindowFocus();update();}
    @Override public void onWindowFocusChanged(boolean focus){super.onWindowFocusChanged(focus);focused=focus;update();}
    @Override protected void onPause(){
        resumed=false;forgetSelection();
        try{gate.pause();notice("已离开前台；未完成检查不可显示。");refresh();}
        finally{super.onPause();}
    }
    @Override protected void onDestroy(){
        destroyed=true;forgetSelection();
        try{gate.destroy();}finally{try{if(entry!=null)LAUNCH.finish(entry);entry=null;}finally{super.onDestroy();}}
    }
}
