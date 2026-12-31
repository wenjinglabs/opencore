package io.opencore.launcher.preview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.*;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputFilter;
import android.text.InputType;
import android.view.View;
import android.widget.*;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Initial launcher shell plus a user-reviewed, manually delivered diagnostic outbox. */
public final class MainActivity extends Activity {
    private static final ExecutorService worker = Executors.newSingleThreadExecutor();
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static final String PREFS = "preview.ui.v1";
    private static final int EXPORT = 81;
    private static WeakReference<MainActivity> visible = new WeakReference<>(null);
    private static List<DiagnosticStore.Event> events = Collections.emptyList();
    private static boolean busy, loaded;
    private static String endpoint = "", notice = "本地队列尚未读取", exportSnapshot = "";
    private LinearLayout content, queue;
    private TextView status, reporting;
    private Button perf, feedback, settings, refresh, exportAll, clear;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        if (!loaded) {
            endpoint = getSharedPreferences(PREFS, MODE_PRIVATE).getString("endpoint", "");
            if (!endpoint.isEmpty() && !PreviewTransport.isValidEndpoint(endpoint)) endpoint = "";
            loaded = true;
        }
        ScrollView scroll = new ScrollView(this);
        scroll.setFitsSystemWindows(true);
        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(20),dp(20),dp(20),dp(24));
        scroll.addView(content); setContentView(scroll);
        title("OpenCore Launcher");
        label("开发预览 0.1.0 · ARM64 原生引擎方向", 16);
        label("游戏运行时尚未接入，当前不可进入 Minecraft 或整合包。没有 Java 游戏回退、账号登录、游戏资源下载或存档迁移。", 15);
        Button play = button(content,"启动游戏（尚未实现）");
        play.setEnabled(false);
        title("本机诊断");
        label("已接入可实际运行的本地网格构建 CPU 测试：Padding A/B、Sides A/B/C。它们不是 GPU、整机性能或游戏帧率测试。", 14);
        perf = button(content,"开始性能测试");
        perf.setOnClickListener(v -> { if (!busy) startActivity(new Intent(this, io.opencore.rendererbench.MainActivity.class)); });
        feedback = button(content,"提交意见（先存本地）");
        feedback.setOnClickListener(v -> openFeedback());
        label("无需填写账号、手机号或设备标识。程序异常诊断包含受限代码，不等于完整崩溃堆栈；异常结束也可能是系统终止或用户强停。", 14);
        title("本地待发送箱");
        label("本地队列最多保留 32 条、512 KiB 或 7 天，超限会清理旧记录；重要报告请及时导出。", 14);
        reporting = label("",14);
        settings = button(content,"设置报告接收服务器");
        settings.setOnClickListener(v -> openSettings());
        refresh = button(content,"刷新本地记录");
        refresh.setOnClickListener(v -> reload());
        exportAll = button(content,"导出全部待发送记录");
        exportAll.setOnClickListener(v -> {
            if (busy || events.isEmpty()) return;
            org.json.JSONArray out = new org.json.JSONArray();
            try {
                for (DiagnosticStore.Event ev: events) out.put(new org.json.JSONObject(ev.json));
                export(out.toString(2),"opencore-preview-outbox.json");
            } catch (Exception e) { toast("无法生成队列导出"); }
        });
        clear = button(content,"清空待发送箱");
        clear.setOnClickListener(v -> {
            if (busy || events.isEmpty()) return;
            new AlertDialog.Builder(this).setTitle("确认清空本地待发送箱？")
                .setMessage("永久删除未发送的本地记录，不删除已导出的文件或服务器已收到的记录。")
                .setNegativeButton("取消",null).setPositiveButton("清空",(d,w) -> clearAll()).show();
        });
        status = label("",14);
        status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        queue = new LinearLayout(this);
        queue.setOrientation(LinearLayout.VERTICAL);
        content.addView(queue);
        render();
    }
    @Override protected void onResume() {
        super.onResume();
        visible = new WeakReference<>(this);
        if (!busy) reload(); else render();
    }
    @Override protected void onPause() {
        if (visible.get() == this) visible.clear();
        super.onPause();
    }

    private int dp(int x) { return Math.round(getResources().getDisplayMetrics().density*x); }
    private TextView label(String value,float size) {
        TextView view = new TextView(this); view.setText(value); view.setTextSize(size);
        view.setPadding(0,dp(5),0,dp(5)); content.addView(view); return view;
    }
    private void title(String text) { label(text,22).setTypeface(Typeface.DEFAULT,Typeface.BOLD); }
    private Button button(LinearLayout parent,String text) {
        Button b=new Button(this); b.setText(text); parent.addView(b); return b;
    }
    private void toast(String text) { Toast.makeText(this,text,Toast.LENGTH_SHORT).show(); }
    private static String kind(String value) {
        switch (value) {
            case "feedback": return "意见反馈";
            case "performance": return "性能报告";
            case "crash": return "异常诊断";
            default: return "其他记录";
        }
    }
    private void render() {
        perf.setEnabled(!busy); feedback.setEnabled(!busy); settings.setEnabled(!busy);
        refresh.setEnabled(!busy); exportAll.setEnabled(!busy && !events.isEmpty());
        clear.setEnabled(!busy && !events.isEmpty());
        reporting.setText(endpoint.isEmpty()
            ? "离线模式：未设置接收服务器，不会尝试联网。服务器需自行部署。"
            : "已设置接收地址。仅点击某条记录并确认发送时联网；没有自动上报或后台重试。");
        status.setText(notice + "\n本地待发送 " + events.size() + " 条");
        queue.removeAllViews();
        for (DiagnosticStore.Event event : events) {
            Button row = button(queue,kind(event.type) + " · " +
                new java.text.SimpleDateFormat("MM-dd HH:mm", Locale.getDefault()).format(new java.util.Date(event.createdAtMs))
                + "\n查看、导出、发送");
            row.setAllCaps(false); row.setEnabled(!busy);
            row.setOnClickListener(v -> detail(event));
        }
    }
    private static void refreshVisible() { MainActivity a=visible.get(); if(a!=null) a.render(); }
    private static void begin(String text) { busy=true; notice=text; refreshVisible(); }
    private static void finish(List<DiagnosticStore.Event> list,String text) {
        if (list!=null) events=list;
        busy=false; notice=text; refreshVisible();
    }
    private void reload() {
        if (busy) return;
        Context app=getApplicationContext();
        begin("读取本地待发送记录…");
        worker.execute(() -> {
            try {
                List<DiagnosticStore.Event> found=DiagnosticStore.open(app).pending();
                main.post(() -> finish(found,"已读取本地待发送记录"));
            } catch(Exception e) { main.post(() -> finish(null,"读取本地记录失败，请重试")); }
        });
    }
    private void openSettings() {
        if (busy) return;
        LinearLayout box=new LinearLayout(this); box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20),dp(8),dp(20),dp(8));
        TextView explanation=new TextView(this);
        explanation.setText("默认留空禁用。只使用已部署且自己信任的 HTTPS 服务器；必须以 /v1/launcher-preview/events 结尾。保存不会联网，未部署则不能接收。不要在 URL 中填写凭据。");
        box.addView(explanation);
        EditText input=new EditText(this); input.setSingleLine(true);
        input.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_URI);
        input.setText(endpoint); input.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        input.setSaveEnabled(false); box.addView(input);
        AlertDialog dlg=new AlertDialog.Builder(this).setTitle("报告接收地址").setView(box)
            .setNegativeButton("取消",null).setPositiveButton("保存",null).create();
        dlg.setOnShowListener(d -> dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            final String canonical=input.getText().toString().trim();
            if (!canonical.isEmpty() && !PreviewTransport.isValidEndpoint(canonical)) {
                input.setError("请输入有效 HTTPS 完整接收地址，使用标准端口，不含凭据、查询参数或片段。"); return;
            }
            if (busy) return;
            dlg.dismiss(); Context app=getApplicationContext(); begin("保存本地配置…");
            worker.execute(() -> {
                boolean saved=app.getSharedPreferences(PREFS,MODE_PRIVATE).edit().putString("endpoint",canonical).commit();
                main.post(() -> {
                    if(saved) endpoint=canonical;
                    finish(null,saved?"设置已保存；没有联网。":"保存失败；原设置保持不变。");
                });
            });
        }));
        dlg.show();
    }
    private void openFeedback() {
        if(busy) return;
        LinearLayout box=new LinearLayout(this); box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20),dp(8),dp(20),dp(8));
        TextView prompt=new TextView(this);
        prompt.setText("描述问题、复现步骤或改进建议。不要输入账号、口令、密钥、电话、地址等私人信息。本次仅保存在手机。");
        box.addView(prompt);
        Spinner category = new Spinner(this);
        ArrayAdapter<String> adapter=new ArrayAdapter<>(this,android.R.layout.simple_spinner_item,
            new String[]{"错误与兼容性","运行性能","其他建议"});
        adapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        category.setAdapter(adapter);box.addView(category);
        EditText input=new EditText(this);
        input.setHint("输入反馈（最多 1000 字符）");
        input.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        input.setMinLines(4); input.setMaxLines(7);
        input.setFilters(new InputFilter[]{new InputFilter.LengthFilter(1000)});
        input.setSaveEnabled(false); input.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        box.addView(input);
        AlertDialog dlg=new AlertDialog.Builder(this).setTitle("意见反馈").setView(box)
            .setNegativeButton("取消",null).setPositiveButton("保存到本地",null).create();
        dlg.setOnShowListener(d -> dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            String message=input.getText().toString().trim();
            final String categoryCode = new String[]{"bug","performance","other"}[Math.max(0,category.getSelectedItemPosition())];
            if(message.isEmpty()){input.setError("请输入反馈内容");return;}
            if(busy) return;
            dlg.dismiss(); Context app=getApplicationContext(); begin("保存本地反馈…");
            worker.execute(() -> {
                try {
                    DiagnosticStore store=DiagnosticStore.open(app);
                    store.recordFeedback(categoryCode,message);
                    List<DiagnosticStore.Event> found=store.pending();
                    main.post(() -> finish(found,"反馈已保存本地，尚未发送"));
                } catch(Exception e) { main.post(() -> finish(null,"保存未确认，请刷新队列后重试")); }
            });
        }));
        dlg.show();
    }
    private void detail(DiagnosticStore.Event event) {
        if (busy) return;
        ScrollView scroll=new ScrollView(this);
        TextView text=new TextView(this); text.setTextIsSelectable(true); text.setTypeface(Typeface.MONOSPACE);
        text.setPadding(dp(16),dp(12),dp(16),dp(12)); text.setText(event.json);
        scroll.addView(text);
        AlertDialog.Builder builder=new AlertDialog.Builder(this).setTitle(kind(event.type)+" · 待发送")
            .setView(scroll).setNeutralButton("导出 JSON",(d,w) -> export(event.json,"opencore-"+event.type+".json"))
            .setNegativeButton("删除",(d,w) -> confirmDelete(event));
        if (!endpoint.isEmpty()) builder.setPositiveButton("选择发送",(d,w) -> confirmSend(event));
        else builder.setPositiveButton("关闭",null);
        builder.show();
    }
    private void confirmDelete(DiagnosticStore.Event event) {
        new AlertDialog.Builder(this).setTitle("删除这条本地记录？")
            .setNegativeButton("取消",null).setPositiveButton("删除",(d,w) -> {
                if(busy) return;
                Context app=getApplicationContext(); begin("删除本地记录…");
                worker.execute(() -> {
                    try {
                        DiagnosticStore store=DiagnosticStore.open(app);store.remove(event.id);
                        List<DiagnosticStore.Event> found=store.pending();
                        main.post(() -> finish(found,"本地记录已删除"));
                    } catch(Exception e) { main.post(() -> finish(null,"删除未确认，请刷新")); }
                });
            }).show();
    }
    private void clearAll() {
        if(busy) return;
        Context app=getApplicationContext(); begin("清空本地记录…");
        worker.execute(() -> {
            try {
                DiagnosticStore store=DiagnosticStore.open(app); store.clear();
                List<DiagnosticStore.Event> found=store.pending();
                main.post(() -> finish(found,"本地待发送记录已清空"));
            } catch(Exception e){main.post(() -> finish(null,"清空未确认，请刷新"));}
        });
    }
    private void confirmSend(DiagnosticStore.Event event) {
        if (busy || endpoint.isEmpty()) return;
        final String destination = endpoint;
        new AlertDialog.Builder(this).setTitle("确认发送这一条报告？")
            .setMessage("将刚才查看的 "+kind(event.type)+" JSON 发送至：\n"+destination+"\n\n服务器可获知网络来源。仅本次发送，不开启自动上报。")
            .setNegativeButton("取消",null).setPositiveButton("确认发送",(d,w) -> {
                if(busy || !destination.equals(endpoint))return;
                Context app=getApplicationContext();begin("发送所选报告，等待服务器回执…");
                worker.execute(() -> {
                    try {
                        PreviewTransport.Result result=PreviewTransport.submit(destination,event.json);
                        if(!result.accepted) {
                            main.post(() -> finish(null,result.message+"；记录留在本地。"));
                            return;
                        }
                        // Delete only after server acknowledged this ID; duplicate ack is safe.
                        DiagnosticStore store=DiagnosticStore.open(app);store.remove(event.id);
                        List<DiagnosticStore.Event> found=store.pending();
                        main.post(() -> finish(found,"服务器已确认；该报告从待发送箱移除"));
                    } catch(Exception e) {
                        main.post(() -> finish(null,"尚未确认发送或移除。保留记录；可手动重试。"));
                    }
                });
            }).show();
    }
    private void export(String snapshot,String filename) {
        if(busy) return;
        try {
            exportSnapshot=snapshot;
            Intent chooser=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/json").putExtra(Intent.EXTRA_TITLE,filename);
            startActivityForResult(chooser,EXPORT);
        } catch(RuntimeException e) { exportSnapshot="";toast("无法打开保存对话框"); }
    }
    @Override protected void onActivityResult(int request,int code,Intent data) {
        super.onActivityResult(request,code,data);
        if(request!=EXPORT) return;
        String snapshot=exportSnapshot;exportSnapshot="";
        if(code!=RESULT_OK||data==null||data.getData()==null)return;
        if(snapshot.isEmpty()){toast("导出数据已失效，请重试");return;}
        Uri uri=data.getData();Context app=getApplicationContext();
        worker.execute(() -> {
            String text;
            try(OutputStream out=app.getContentResolver().openOutputStream(uri,"wt")){
                if(out==null)throw new IOException("file unavailable");
                out.write(snapshot.getBytes(StandardCharsets.UTF_8));text="已导出本地 JSON";
            }catch(Exception e){text="导出失败";}
            final String result=text;main.post(() -> Toast.makeText(app,result,Toast.LENGTH_SHORT).show());
        });
    }
}
