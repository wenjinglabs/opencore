package io.opencore.rendererbench;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.view.View;
import android.widget.*;
import org.json.JSONArray;
import org.json.JSONObject;
import io.opencore.launcher.preview.DiagnosticStore;

import java.io.IOException;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Locale;
import java.util.HashSet;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Offline synthetic renderer benchmark; no game assets, networking or persistent identifiers. */
public final class MainActivity extends Activity {
    private static native String nativeRun(int suite, int profile);
    private static final ExecutorService worker = Executors.newSingleThreadExecutor();
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static WeakReference<MainActivity> visible = new WeakReference<>(null);
    // Main-thread owned state; one process-wide test including Activity recreation.
    private static boolean busy, lostForeground, reportValid, queueBusy, queued;
    private static int activeProfile, activeSuite, selectedSuite;
    private static String status = "尚未测试", summary = "", json = "", pendingExport = "";
    private static final int EXPORT = 173;
    private static final int TEXT_LIMIT = 32768;
    private LinearLayout content;
    private Button quick, full, save, copy, share, toggle, outbox;
    private Spinner suiteSelector;
    private TextView result, raw, progressLabel;
    private ProgressBar progress;
    private boolean showJson;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        ScrollView scroll = new ScrollView(this);
        scroll.setFitsSystemWindows(true);
        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(20), dp(20), dp(20), dp(24));
        scroll.addView(content);
        setContentView(scroll);
        label("OpenCore Renderer Bench", 25).setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        label("ARM64 · 网格构建 CPU 机制测试", 17);
        label("使用本地合成输入比较区块网格构建的 CPU 算法；不调用 GPU，不运行 Minecraft，不包含游戏资源。数据不代表游戏 FPS、整机内存或耗电。", 15);
        label("请保持前台，测试期间进度条只表示运行中，不预估完成百分比；完成后可手动导出 JSON。测试本身不联网。有效成绩可手动加入本地待发送箱，不会自动发送；存入待发送箱时去除设备型号、系统版本等信息。", 14);
        label("选择测试工作负载", 16);
        suiteSelector = new Spinner(this);
        ArrayAdapter<String> options = new ArrayAdapter<>(this, android.R.layout.simple_spinner_item,
            new String[]{"Padding：区块边界填充 A/B", "Sides：面可见性筛选 A/B/C"});
        options.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        suiteSelector.setAdapter(options);
        content.addView(suiteSelector);
        suiteSelector.setSelection(busy ? activeSuite : selectedSuite);
        suiteSelector.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int pos, long id) { if (!busy) selectedSuite = pos; }
            @Override public void onNothingSelected(AdapterView<?> parent) {}
        });
        quick = button("快速测试");
        quick.setOnClickListener(v -> start(0));
        full = button("完整测试");
        full.setOnClickListener(v -> start(1));
        progressLabel = label("", 16);
        progressLabel.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setIndeterminate(true);
        content.addView(progress);
        result = label("", 15);
        result.setTextIsSelectable(true);
        toggle = button("查看原始 JSON");
        raw = label("", 12);
        raw.setTextIsSelectable(true);
        raw.setTypeface(Typeface.MONOSPACE);
        toggle.setOnClickListener(v -> { showJson = !showJson; render(); });
        save = button("保存 JSON 文件");
        copy = button("复制完整 JSON");
        share = button("分享 JSON 文本");
        outbox = button("加入本地待发送箱");
        outbox.setOnClickListener(v -> enqueueValidatedReport());
        save.setOnClickListener(v -> {
            try {
                Intent choose = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("application/json").putExtra(Intent.EXTRA_TITLE, "opencore-renderer-bench-" + (activeSuite == 1 ? "sides" : "padding") + "-" + (activeProfile == 1 ? "full" : "quick") + ".json");
                pendingExport = json;
                startActivityForResult(choose, EXPORT);
            } catch (RuntimeException e) {
                pendingExport = "";
                toast(this, "无法打开文件选择器：" + reason(e));
            }
        });
        copy.setOnClickListener(v -> {
            try {
                ClipboardManager clipboard = (ClipboardManager)getSystemService(CLIPBOARD_SERVICE);
                if (clipboard == null) throw new IllegalStateException("剪贴板不可用");
                clipboard.setPrimaryClip(ClipData.newPlainText("OpenCore Renderer Bench JSON", json));
                if (Build.VERSION.SDK_INT < 33) toast(this, "已复制");
            } catch (RuntimeException e) { toast(this, "复制失败：" + reason(e)); }
        });
        share.setOnClickListener(v -> {
            try {
                Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain")
                    .putExtra(Intent.EXTRA_SUBJECT, "OpenCore Renderer Bench")
                    .putExtra(Intent.EXTRA_TEXT, json);
                startActivity(Intent.createChooser(send, "分享测试报告"));
            } catch (RuntimeException e) { toast(this, "分享失败：" + reason(e)); }
        });
        if (state != null) showJson = state.getBoolean("showJson", false);
        render();
    }
    @Override protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putBoolean("showJson", showJson); // Don't put large reports into a Binder transaction.
    }
    @Override protected void onResume() {
        super.onResume();
        visible = new WeakReference<>(this);
        render();
    }
    @Override protected void onPause() {
        if (visible.get() == this) visible.clear();
        if (busy) lostForeground = true;
        super.onPause();
    }
    @Override protected void onActivityResult(int code, int value, Intent data) {
        super.onActivityResult(code, value, data);
        if (code != EXPORT) return;
        final String snapshot = pendingExport;
        pendingExport = "";
        if (value != RESULT_OK || data == null || data.getData() == null) return;
        if (snapshot.isEmpty()) {
            toast(this, "报告已失效，请重新测试再保存");
            return;
        }
        final Uri target = data.getData();
        final Context app = getApplicationContext();
        worker.execute(() -> {
            String message;
            try (OutputStream out = app.getContentResolver().openOutputStream(target, "wt")) {
                if (out == null) throw new IOException("无法打开目标文件");
                out.write(snapshot.getBytes(StandardCharsets.UTF_8));
                message = "已保存完整 JSON";
            } catch (Exception e) { message = "保存失败：" + reason(e); }
            final String done = message;
            main.post(() -> toast(app, done));
        });
    }

    private int dp(int pixel) { return Math.round(getResources().getDisplayMetrics().density * pixel); }
    private TextView label(String text, float size) {
        TextView t = new TextView(this);
        t.setText(text); t.setTextSize(size);
        t.setPadding(0, dp(6), 0, dp(6));
        content.addView(t);
        return t;
    }
    private Button button(String text) {
        Button b = new Button(this); b.setText(text); content.addView(b); return b;
    }
    private static void toast(Context c, String text) { Toast.makeText(c, text, Toast.LENGTH_SHORT).show(); }
    private void render() {
        boolean hasReport = !json.isEmpty();
        suiteSelector.setEnabled(!busy && !queueBusy);
        quick.setEnabled(!busy && !queueBusy);
        full.setEnabled(!busy && !queueBusy);
        content.setKeepScreenOn(busy);
        progressLabel.setText(status);
        progress.setVisibility(busy ? View.VISIBLE : View.GONE);
        result.setText(summary);
        result.setVisibility(summary.isEmpty() ? View.GONE : View.VISIBLE);
        toggle.setVisibility(hasReport ? View.VISIBLE : View.GONE);
        toggle.setText(showJson ? "收起原始 JSON" : "查看原始 JSON");
        raw.setVisibility(hasReport && showJson ? View.VISIBLE : View.GONE);
        raw.setText(hasReport && showJson
            ? (json.length() > TEXT_LIMIT ? json.substring(0, TEXT_LIMIT) + "\n…完整报告请保存 JSON。" : json) : "");
        for (Button b : new Button[]{save, copy, share}) b.setVisibility(hasReport ? View.VISIBLE : View.GONE);
        copy.setEnabled(hasReport && json.length() <= TEXT_LIMIT);
        share.setEnabled(hasReport && json.length() <= TEXT_LIMIT);
        outbox.setVisibility(hasReport && reportValid ? View.VISIBLE : View.GONE);
        outbox.setText(queued ? "已加入本地待发送箱" : queueBusy ? "正在保存…" : "加入本地待发送箱");
        outbox.setEnabled(reportValid && !queued && !queueBusy && !busy);
    }
    private void enqueueValidatedReport() {
        if (busy || queueBusy || queued || !reportValid || json.isEmpty()) return;
        queueBusy = true;
        final String snapshot = json;
        final Context app = getApplicationContext();
        render();
        worker.execute(() -> {
            boolean ok = false;
            try {
                DiagnosticStore.open(app).recordPerformance(new JSONObject(snapshot));
                ok = true;
            } catch (Exception ignored) {}
            final boolean saved = ok;
            main.post(() -> {
                queueBusy = false;
                queued = saved;
                refresh();
                MainActivity activity = visible.get();
                if (activity != null) toast(activity, saved ? "已在本机保存，尚未发送。" : "本地待发送箱保存失败。");
            });
        });
    }
    private static void refresh() { MainActivity a = visible.get(); if (a != null) a.render(); }
    private void start(int profile) {
        if (busy || queueBusy) return;
        reportValid = false; queued = false;
        activeSuite = suiteSelector.getSelectedItemPosition() == 1 ? 1 : 0;
        selectedSuite = activeSuite;
        busy = true; lostForeground = false; activeProfile = profile; showJson = false;
        summary = ""; json = "";
        final int suite = activeSuite;
        status = (suite == 0 ? "Padding " : "Sides ") + (profile == 0 ? "快速" : "完整") + "测试进行中，请保持前台…";
        refresh();
        Context app = getApplicationContext();
        worker.execute(() -> measure(app, suite, profile));
    }
    private static String reason(Throwable e) {
        String msg = e.getMessage();
        return e.getClass().getSimpleName() + (msg == null || msg.isEmpty() ? "" : ": " + msg);
    }
    private static Object thermal(Context c) {
        try {
            PowerManager pm = (PowerManager)c.getSystemService(POWER_SERVICE);
            if (pm != null) return pm.getCurrentThermalStatus();
        } catch (RuntimeException ignored) {}
        return JSONObject.NULL;
    }
    private static String thermalLabel(Object value) {
        if (!(value instanceof Number)) return "未提供";
        int n = ((Number)value).intValue();
        String[] names = {"无告警", "轻微", "中等", "严重", "危急", "紧急", "关机"};
        return n >= 0 && n < names.length ? names[n] : "未知（" + n + "）";
    }

    private static void measure(Context app, int suite, int profile) {
        final long startNs = SystemClock.elapsedRealtimeNanos();
        final String p = profile == 0 ? "quick" : "full";
        final Object thermalStart = thermal(app);
        try {
            System.loadLibrary("rendererbench");
            String nativeJson = nativeRun(suite, profile);
            if (nativeJson == null || nativeJson.length() > 1048576)
                throw new IllegalStateException("原生报告大小或内容不合法");
            JSONObject bench = new JSONObject(nativeJson);
            JSONObject device = new JSONObject().put("manufacturer", Build.MANUFACTURER).put("model", Build.MODEL)
                .put("abis", new JSONArray(Arrays.asList(Build.SUPPORTED_ABIS))).put("android_release", Build.VERSION.RELEASE)
                .put("api_level", Build.VERSION.SDK_INT);
            JSONObject report = new JSONObject().put("report_schema_version", 1).put("app_version", "0.1.0")
                .put("report_valid", false).put("interrupted_foreground", false)
                .put("suite", suite == 0 ? "padding" : "sides").put("profile", p).put("device", device)
                .put("thermal_status_start", thermalStart).put("thermal_status_end", thermal(app))
                .put("benchmark", bench);
            long elapsedMs = (SystemClock.elapsedRealtimeNanos() - startNs) / 1000000L;
            boolean ok = false;
            String message;
            try {
                message = prepareSummary(bench, suite, p, elapsedMs);
                ok = true;
            } catch (Exception invalid) {
                message = "数据无效或测试未完成：" + reason(invalid);
            }
            if (ok) report.put("elapsed_wall_ms", elapsedMs);
            final boolean qualified = ok;
            final String headline = message;
            main.post(() -> finishReport(report, qualified, headline));
        } catch (Exception | LinkageError e) {
            final String error = reason(e);
            main.post(() -> { busy = false; status = "测试失败"; summary = error; json = ""; refresh(); });
        }
    }
    private static void finishReport(JSONObject report, boolean ok, String headline) {
        busy = false;
        try {
            report.put("interrupted_foreground", lostForeground);
            report.put("report_valid", ok && !lostForeground);
            if (!ok || lostForeground) report.remove("elapsed_wall_ms");
            json = report.toString(2);
            reportValid = ok && !lostForeground;
            status = !ok ? "测试未通过" : lostForeground ? "本次测试无效" : "测试完成";
            summary = (!ok ? headline : lostForeground ? "测试中断，未展示计时成绩。请保持前台重新测试。" : headline)
                + "\n\n设备：" + Build.MANUFACTURER + " " + Build.MODEL + " · Android " + Build.VERSION.RELEASE
                + "\n系统热状态（开始 → 结束）：" + thermalLabel(report.opt("thermal_status_start"))
                + " → " + thermalLabel(report.opt("thermal_status_end"));
        } catch (Exception e) {
            reportValid = false; json = ""; status = "生成报告失败"; summary = reason(e);
        }
        refresh();
    }

    // Pinned fixture contracts from native-evaluation/experiments/mesher-device and mesher-followup.
    private static final String[] PADDING_IDS = {
        "f4_all_loaded", "f4_mixed_75pct_full", "f4_isolated", "f4_one_west_missing",
        "f0_all_loaded", "f0_mixed_75pct_full", "f0_isolated", "f0_one_west_missing",
        "f3_all_loaded", "f3_mixed_75pct_full", "f3_isolated", "f3_one_west_missing"
    };
    private static final String[] PADDING_DIGEST = {
        "d03f3cb1833d06a5","4ba3f60c7ba747b5","4b59845c19d3f125","04a126474a2e26a5",
        "d535bb2d450a7725","4346702f448ac0e5","dba59829d4cd0325","653ab4fcd0e61725",
        "7e11e2185e9dfd25","d9cbaf0d7ac76499","468529f4e4a11025","3b429fb849a02d25"
    };
    private static final String[] SIDE_IDS = {
        "single_pass_only","mostly_single_pass","mixed_uniform","grouped_material_heavy",
        "sparse_empty_heavy","coherent_mixed","every_heavy"
    };
    private static final String[] SIDE_FIXTURE = {
        "4f91a2754f4bc858","ae9aff1f1d6ca139","70b39c91407ffad9","bce2b73dd39bf012",
        "839fd22b570aea55","f5252d937864570f","e75223e01d1a5806"
    };
    private static final String[] SIDE_TRACE_QUICK = {
        "59370b408b6d7300","025aea4708cd9cc0","1e6044ba29bbe830","d1fc13b2c06fd080",
        "d28efe271f55c670","3cfe156b0b4f64c0","0c2956b4c49bd5a0"
    };
    private static final String[] SIDE_TRACE_FULL = {
        "18ce84f4b69b3000","d5ca6ed7d9476c00","4abd196f1cac0900","27d6ce13594df800",
        "c25bc570fb213f00","6fd41beaffe37c00","db6b6db701b4da00"
    };
    private static final int[] SIDE_CALLBACKS = {3978,3954,4011,5032,2147,4108,3237};
    private static final String[] SIDE_ORDER = ("CAB ABC BCA ACB BAC CBA CBA BCA ABC ACB BAC CAB " +
        "ABC BCA ACB CAB BAC CBA CAB ACB BAC BCA ABC CBA").split(" ");
    private static final String SIDE_HEADER = "case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum";
    private static void require(boolean ok, String reason) throws Exception {
        if (!ok) throw new IllegalStateException(reason);
    }
    private static void literal(JSONObject o, String key, String val) throws Exception {
        require(val.equals(o.get(key)), "字段不符：" + key);
    }
    private static long integer(JSONObject o, String key) throws Exception {
        Object v = o.get(key);
        require(v instanceof Integer || v instanceof Long, "无效整数字段：" + key);
        return ((Number)v).longValue();
    }
    private static void number(JSONObject o, String key, long n) throws Exception {
        require(integer(o,key) == n, "数值不符：" + key);
    }
    private static long positive(JSONObject o, String key) throws Exception {
        long n = integer(o,key);
        require(n > 0, "非正时间：" + key); return n;
    }
    private static void fields(JSONObject o, String keys) throws Exception {
        String[] names = keys.split(" ");
        require(o.length() == names.length, "字段数量不符");
        for (String key : names) require(o.has(key), "缺少字段：" + key);
    }
    private static double median(long[] values) {
        Arrays.sort(values);
        int m = values.length/2;
        return (values.length & 1) == 1 ? values[m] : values[m-1]/2.0 + values[m]/2.0;
    }
    private static String prepareSummary(JSONObject bench, int suite, String profile, long wallMs) throws Exception {
        require(suite == 0 || suite == 1, "未知测试");
        require("quick".equals(profile) || "full".equals(profile), "未知档位");
        literal(bench,"status","ok");
        literal(bench,"profile",profile);
        literal(bench,"target_os","android");
        literal(bench,"target_arch","aarch64");
        literal(bench,"clock","thread_cpu_ns");
        number(bench,"schema_version",1);
        if (suite == 0) return paddingSummary(bench,profile,wallMs);
        return sidesSummary(bench,profile,wallMs);
    }
    private static String paddingSummary(JSONObject b, String p, long wallMs) throws Exception {
        fields(b,"schema_version status kind target_arch target_os profile upstream a_blob b_blob clock oracle_cases oracle_cells_per_variant elapsed_wall_ms results");
        literal(b,"kind","standalone_padding_cpu");
        literal(b,"upstream","97dd36553a67cbd7af3038603464f7725b9efaa0");
        literal(b,"a_blob","9c87aecdaed8b44b4f7e5f913294019a64f7a120");
        literal(b,"b_blob","caeadad09079723b769e2595a7cfe124b92679ec");
        number(b,"oracle_cases",7680);
        number(b,"oracle_cells_per_variant",61440000L);
        long nativeWall = positive(b,"elapsed_wall_ms");
        require(nativeWall <= (double)wallMs + 1.0, "内部时间超过完整测试时间");
        JSONArray rows = b.getJSONArray("results");
        require(rows.length() == PADDING_IDS.length, "Padding 场景不完整");
        final int n = p.equals("quick") ? 6 : 12;
        final int fills = p.equals("quick") ? 192 : 1024;
        boolean[] seen = new boolean[PADDING_IDS.length];
        double sum = 0;
        StringBuilder report = new StringBuilder("Padding 区块边界填充：7680 组精确校验通过。\nA 基线 · B 候选\n每次填充的线程 CPU 时间中位数（μs），越低越好。");
        for (int i=0; i<rows.length(); i++) {
            JSONObject item = rows.getJSONObject(i);
            fields(item,"id oracle_ok output_digest_hex padded_cells section_fills samples");
            String id = item.getString("id");
            int index = Arrays.asList(PADDING_IDS).indexOf(id);
            require(index >= 0 && !seen[index], "Padding 场景错误或重复");
            seen[index] = true;
            require(Boolean.TRUE.equals(item.get("oracle_ok")), "输出一致性检查失败");
            literal(item,"output_digest_hex",PADDING_DIGEST[index]);
            number(item,"padded_cells",8000);
            number(item,"section_fills",fills);
            JSONArray samples = item.getJSONArray("samples");
            require(samples.length() == n, "Padding 样本数量不符");
            long[] a = new long[n], c = new long[n];
            for (int j=0; j<n; j++) {
                JSONObject r = samples.getJSONObject(j);
                fields(r,"order a_ns b_ns");
                literal(r,"order",j % 2 == 0 ? "AB" : "BA");
                a[j] = positive(r,"a_ns"); c[j] = positive(r,"b_ns");
                sum += (double)a[j] + c[j];
            }
            report.append(String.format(Locale.ROOT,"\n\n%s · %d 组\nA %.3f μs / B %.3f μs",id,n,median(a)/fills/1000.0,median(c)/fills/1000.0));
        }
        require(sum <= (nativeWall+1.0)*1000000.0, "串行线程总 CPU 时间超过测试时间");
        return report.toString();
    }
    private static long positiveDecimal(String t) throws Exception {
        require(t.matches("[1-9][0-9]{0,18}"), "CSV 含无效时间");
        long n = Long.parseLong(t); require(n > 0, "CSV 时间无效"); return n;
    }
    private static String sidesSummary(JSONObject b, String p, long wallMs) throws Exception {
        fields(b,"schema_version status kind target_arch target_os profile clock upstream harness_sha256 elapsed_wall_ms oracle csv");
        literal(b,"kind","standalone_sides_cpu");
        literal(b,"upstream","97dd36553a67cbd7af3038603464f7725b9efaa0");
        literal(b,"harness_sha256","c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf");
        long nativeWall = positive(b,"elapsed_wall_ms");
        require(nativeWall <= (double)wallMs + 1.0, "内部时间超过完整测试时间");
        JSONObject oracle = b.getJSONObject("oracle");
        fields(oracle,"mask_triples view_and_every_triples mixed_fixture_triples");
        number(oracle,"mask_triples",2315264);
        number(oracle,"view_and_every_triples",98304);
        number(oracle,"mixed_fixture_triples",14000);
        String csv = b.getString("csv");
        if (csv.endsWith("\n")) csv = csv.substring(0,csv.length()-1);
        String[] rows = csv.split("\n",-1);
        int n = p.equals("quick")?6:24;
        int queries = p.equals("quick")?32000:512000;
        String[] trace = p.equals("quick")?SIDE_TRACE_QUICK:SIDE_TRACE_FULL;
        require(rows.length == 1+SIDE_IDS.length*n && SIDE_HEADER.equals(rows[0]), "Sides CSV 行数或头部不匹配");
        double sum = 0;
        StringBuilder text = new StringBuilder("Sides 面可见性筛选：回调输出逐项一致。\nA 基线 · B 候选 · C 候选\n每次查询线程 CPU 时间中位数（ns），越低越好。");
        for (int i=0; i<SIDE_IDS.length; i++) {
            long[] a = new long[n], c = new long[n], d = new long[n];
            for (int j=0; j<n; j++) {
                String[] f = rows[1+i*n+j].split(",",-1);
                require(f.length == 10 && SIDE_IDS[i].equals(f[0]) && Integer.toString(j).equals(f[1])
                    && SIDE_ORDER[j].equals(f[2]) && Integer.toString(queries).equals(f[3]), "Sides CSV 场景、档位或顺序不符");
                require(trace[i].equals(f[7]) && Integer.toString(SIDE_CALLBACKS[i]).equals(f[8])
                    && SIDE_FIXTURE[i].equals(f[9]), "Sides CSV 输出校验不符");
                a[j] = positiveDecimal(f[4]); c[j] = positiveDecimal(f[5]); d[j] = positiveDecimal(f[6]);
                sum += (double)a[j] + c[j] + d[j];
            }
            text.append(String.format(Locale.ROOT,"\n\n%s · %d 组\nA %.3f ns / B %.3f ns / C %.3f ns",SIDE_IDS[i],n,median(a)/queries,median(c)/queries,median(d)/queries));
        }
        require(sum <= (nativeWall+1.0)*1000000.0, "串行线程总 CPU 时间超过测试时间");
        return text.toString();
    }
}
