package com.wenjinglabs.opencorebench;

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

import java.io.IOException;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Asset-free mechanism benchmarks only. No renderer, network, analytics or persistent identifiers. */
public final class MainActivity extends Activity {
    private static native String nativeRun(int profile);
    private static final ExecutorService worker = Executors.newSingleThreadExecutor();
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static WeakReference<MainActivity> visible = new WeakReference<>(null);
    // Main-thread state. One process-wide run, independent of Activity recreation.
    private static boolean busy, lostForeground;
    private static int activeProfile;
    private static String status = "尚未测试", summary = "", json = "", pendingExport = "";
    private static final int EXPORT = 71;
    private static final int TEXT_LIMIT = 32768;
    private LinearLayout content;
    private Button quick, full, copy, share, save, toggle;
    private TextView progressLabel, results, raw;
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
        TextView title = label("OpenCore Bench", 26);
        title.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        label("手机 ARM64 · 引擎机制对照测试", 16);
        label("比较同一组数据上两种 Rust 实现的线程 CPU 时间。不是可玩的 Minecraft，不测 FPS、功耗或整机内存。", 15);
        label("请保持前台，尽量在相同温度、电量模式下复测。结果仅在本次应用进程中保留，可手动保存。", 14);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        content.addView(row);
        quick = flexButton(row, "快速测试");
        full = flexButton(row, "完整测试");
        quick.setOnClickListener(v -> start(0));
        full.setOnClickListener(v -> start(1));
        progressLabel = label("", 16);
        progressLabel.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setIndeterminate(true);
        content.addView(progress);
        results = label("", 15);
        results.setTextIsSelectable(true);
        toggle = button("查看原始 JSON");
        raw = label("", 12);
        raw.setTypeface(Typeface.MONOSPACE);
        raw.setTextIsSelectable(true);
        toggle.setOnClickListener(v -> { showJson = !showJson; render(); });
        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        content.addView(actions);
        copy = flexButton(actions, "复制");
        save = flexButton(actions, "保存 JSON");
        share = flexButton(actions, "分享");
        copy.setOnClickListener(v -> {
            try {
                ClipboardManager cb = (ClipboardManager)getSystemService(CLIPBOARD_SERVICE);
                if (cb == null) throw new IllegalStateException("剪贴板不可用");
                cb.setPrimaryClip(ClipData.newPlainText("OpenCore Bench JSON", json));
                if (Build.VERSION.SDK_INT < 33) toast(this, "已复制结果");
            } catch (RuntimeException e) { toast(this, "未复制：" + reason(e)); }
        });
        share.setOnClickListener(v -> {
            try {
                Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain");
                send.putExtra(Intent.EXTRA_SUBJECT, "OpenCore Bench");
                send.putExtra(Intent.EXTRA_TEXT, json);
                startActivity(Intent.createChooser(send, "分享测试结果"));
            } catch (RuntimeException e) { toast(this, "无法分享：" + reason(e)); }
        });
        save.setOnClickListener(v -> {
            try {
                Intent doc = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("application/json").putExtra(Intent.EXTRA_TITLE, "opencore-bench-" + (activeProfile == 1 ? "full" : "quick") + ".json");
                pendingExport = json;
                startActivityForResult(doc, EXPORT);
            } catch (RuntimeException e) { pendingExport = ""; toast(this, "无法打开文件选择器：" + reason(e)); }
        });
        if (state != null) showJson = state.getBoolean("showJson", false);
        render();
    }

    @Override protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putBoolean("showJson", showJson); // Never put the report into a Binder transaction.
    }
    @Override protected void onResume() {
        super.onResume(); visible = new WeakReference<>(this); render();
    }
    @Override protected void onPause() {
        if (visible.get() == this) visible.clear();
        if (busy && !isChangingConfigurations()) lostForeground = true;
        super.onPause();
    }

    @Override protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code != EXPORT) return;
        final String snapshot = pendingExport;
        pendingExport = "";
        if (result != RESULT_OK || data == null || data.getData() == null) return;
        if (snapshot.isEmpty()) { toast(this, "结果已失效，请重新测试后保存"); return; }
        final Uri destination = data.getData();
        final Context app = getApplicationContext();
        worker.execute(() -> {
            String notice;
            try (OutputStream out = app.getContentResolver().openOutputStream(destination, "wt")) {
                if (out == null) throw new IOException("无法打开目标文件");
                out.write(snapshot.getBytes(StandardCharsets.UTF_8));
                notice = "已保存 JSON";
            } catch (Exception e) { notice = "保存失败：" + reason(e); }
            final String n = notice;
            main.post(() -> toast(app, n));
        });
    }

    private int dp(int px) { return Math.round(getResources().getDisplayMetrics().density * px); }
    private TextView label(String text, float size) {
        TextView t = new TextView(this); t.setText(text); t.setTextSize(size);
        t.setPadding(0, dp(6), 0, dp(6)); content.addView(t); return t;
    }
    private Button button(String t) {
        Button b = new Button(this); b.setText(t); content.addView(b); return b;
    }
    private Button flexButton(LinearLayout parent, String t) {
        Button b = new Button(this); b.setText(t); b.setMinWidth(0); b.setMinimumWidth(0);
        parent.addView(b, new LinearLayout.LayoutParams(0, -2, 1)); return b;
    }
    private static void toast(Context c, String text) { Toast.makeText(c, text, Toast.LENGTH_SHORT).show(); }
    private void render() {
        boolean has = !json.isEmpty();
        quick.setEnabled(!busy); full.setEnabled(!busy);
        content.setKeepScreenOn(busy);
        progressLabel.setText(status);
        progress.setVisibility(busy ? View.VISIBLE : View.GONE);
        results.setText(summary);
        results.setVisibility(summary.isEmpty() ? View.GONE : View.VISIBLE);
        toggle.setVisibility(has ? View.VISIBLE : View.GONE);
        toggle.setText(showJson ? "收起原始 JSON" : "查看原始 JSON");
        raw.setVisibility(has && showJson ? View.VISIBLE : View.GONE);
        raw.setText(has && showJson ? (json.length() > TEXT_LIMIT ? json.substring(0, TEXT_LIMIT) + "\n…完整数据请使用「保存 JSON」。" : json) : "");
        for (Button b : new Button[]{copy, share, save}) b.setVisibility(has ? View.VISIBLE : View.GONE);
        copy.setEnabled(has && json.length() <= TEXT_LIMIT);
        share.setEnabled(has && json.length() <= TEXT_LIMIT);
    }
    private static void refresh() { MainActivity a = visible.get(); if (a != null) a.render(); }
    private void start(int profile) {
        if (busy) return;
        busy = true; lostForeground = false; activeProfile = profile; showJson = false;
        summary = ""; json = "";
        status = (profile == 0 ? "快速" : "完整") + "测试进行中，请等候。此阶段不估算百分比。";
        refresh();
        final Context app = getApplicationContext();
        worker.execute(() -> measure(app, profile));
    }

    private static String reason(Throwable e) {
        String msg = e.getMessage();
        return e.getClass().getSimpleName() + (msg == null || msg.isEmpty() ? "" : ": " + msg);
    }
    private static Object thermal(Context c) {
        if (Build.VERSION.SDK_INT < 29) return JSONObject.NULL;
        try {
            PowerManager pm = (PowerManager)c.getSystemService(Context.POWER_SERVICE);
            if (pm != null) return pm.getCurrentThermalStatus();
        } catch (RuntimeException ignored) { /* unsupported vendor API */ }
        return JSONObject.NULL;
    }
    private static void measure(Context app, int profile) {
        final long startNs = SystemClock.elapsedRealtimeNanos();
        final String p = profile == 0 ? "quick" : "full";
        final Object beginThermal = thermal(app);
        try {
            System.loadLibrary("opencorebench");
            JSONObject bench = new JSONObject(nativeRun(profile));
            Object endThermal = thermal(app);
            JSONObject device = new JSONObject().put("manufacturer", Build.MANUFACTURER).put("model", Build.MODEL)
                .put("abis", new JSONArray(Arrays.asList(Build.SUPPORTED_ABIS)))
                .put("android_release", Build.VERSION.RELEASE).put("api_level", Build.VERSION.SDK_INT);
            JSONObject report = new JSONObject().put("report_schema_version", 1).put("app_version", "0.1.0")
                .put("profile", p).put("device", device).put("thermal_status_start", beginThermal)
                .put("thermal_status_end", endThermal)
                .put("benchmark", bench);
            final long elapsedMs = (SystemClock.elapsedRealtimeNanos()-startNs)/1000000L;
            boolean ok = "ok".equals(bench.optString("status"));
            String headline;
            if (ok) {
                try { headline = prepareSummary(bench); }
                catch (Exception invalid) { ok = false; headline = "无效结果：" + reason(invalid); }
            } else {
                headline = "未通过：" + bench.optString("error", "原生测试未返回成功状态");
            }
            report.put("report_valid", ok);
            if (ok) report.put("elapsed_wall_ms", elapsedMs);
            final boolean passed = ok;
            final String message = headline;
            main.post(() -> finishReport(report, passed, message));
        } catch (Exception | LinkageError e) {
            final String error = reason(e);
            main.post(() -> { busy = false; status = "测试失败"; summary = error; json = ""; refresh(); });
        }
    }

    private static String prepareSummary(JSONObject bench) throws Exception {
        JSONArray cases = bench.getJSONArray("results");
        if (cases.length() == 0) throw new IllegalStateException("原生测试未返回任何场景");
        StringBuilder out = new StringBuilder("场景 · A 基线 / B 候选\n各列为多次样本的线程 CPU 时间中位数，越低越好。");
        for (int i = 0; i < cases.length(); i++) {
            JSONObject c = cases.getJSONObject(i);
            if (!c.getBoolean("oracle_ok")) throw new IllegalStateException("结果一致性检查未通过：" + c.getString("id"));
            JSONArray samples = c.getJSONArray("samples");
            if (samples.length() == 0) throw new IllegalStateException("缺少实测样本：" + c.getString("id"));
            long[] a = new long[samples.length()], b = new long[samples.length()];
            for (int j = 0; j < samples.length(); j++) {
                JSONObject s = samples.getJSONObject(j);
                a[j] = s.getLong("a_ns"); b[j] = s.getLong("b_ns");
                if (a[j] <= 0 || b[j] <= 0) throw new IllegalStateException("无效的计时样本");
            }
            String id = c.getString("id");
            String name;
            switch (id) {
                case "freelist_fragmented_miss": name = "空闲列表：碎片未命中"; break;
                case "freelist_first_hit": name = "空闲列表：首项命中"; break;
                case "topk_shuffled": name = "Top-K：打乱顺序"; break;
                case "topk_descending": name = "Top-K：降序"; break;
                default: name = id;
            }
            out.append(String.format(Locale.ROOT, "\n\n%s（%d 对）\nA %.3f ms  /  B %.3f ms", name, a.length, median(a)/1e6, median(b)/1e6));
        }
        return out.toString();
    }

    private static double median(long[] n) {
        Arrays.sort(n); int m = n.length/2;
        return (n.length & 1) == 1 ? n[m] : n[m-1]/2.0+n[m]/2.0;
    }
    private static void finishReport(JSONObject report, boolean ok, String headline) {
        busy = false;
        try {
            report.put("interrupted_foreground", lostForeground);
            json = report.toString(2);
            status = ok ? "测试完成" : "测试未通过";
            summary = (lostForeground ? "注意：测试期间前台曾中断，建议重新测一次。\n\n" : "") + headline
                + "\n\n设备：" + Build.MANUFACTURER + " " + Build.MODEL + " · Android " + Build.VERSION.RELEASE
                + "\n系统热状态（开始 → 结束）：" + thermalLabel(report.opt("thermal_status_start")) + " → " + thermalLabel(report.opt("thermal_status_end"));
        } catch (Exception e) {
            json = ""; status = "生成报告失败"; summary = reason(e);
        }
        refresh();
    }
    private static String thermalLabel(Object value) {
        if (!(value instanceof Number)) return "未提供";
        String[] names = {"无告警", "轻微", "中等", "严重", "危急", "紧急", "关机"};
        int n = ((Number)value).intValue();
        return n >= 0 && n < names.length ? names[n] : "未知（" + n + "）";
    }
}
