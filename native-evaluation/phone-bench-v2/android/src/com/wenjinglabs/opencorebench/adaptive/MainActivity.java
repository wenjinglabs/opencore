package com.wenjinglabs.opencorebench.adaptive;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.SharedPreferences;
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
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.widget.*;
import org.json.JSONArray;
import org.json.JSONObject;

import java.io.IOException;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Locale;
import java.util.HashSet;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Asset-free mechanism benchmarks only. Network destinations are opt-in and user-configured. */
public final class MainActivity extends Activity {
    private static native String nativeRun(int profile, int caseMask, int multiplier);
    private static final ExecutorService worker = Executors.newSingleThreadExecutor();
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static WeakReference<MainActivity> visible = new WeakReference<>(null);
    // Main-thread state. One process-wide run, independent of Activity recreation.
    private static boolean busy, lostForeground, networkBusy, validReport;
    private static String networkStatus = "未连接任何服务器";
    private static String manifestUrl = "", reportEndpoint = "";
    private static boolean autoUpload, settingsLoaded, coldDownloaded;
    private static UpdateClient.Config config;
    private static long installedVersion = Long.MAX_VALUE;
    private static UpdateClient.Plan available;
    private static final String SETTINGS = "bench.ui.v1";
    private static int activeProfile;
    private static String status = "尚未测试", summary = "", json = "", pendingExport = "";
    private static final int EXPORT = 71;
    private static final int TEXT_LIMIT = 32768;
    private LinearLayout content;
    private Button quick, full, copy, share, save, toggle;
    private Button settings, checkUpdate, applyHot, resetConfig, downloadCold, installCold, installPermission,
            submitReport, retryReport, discardReports;
    private TextView configLabel, networkLabel;
    private TextView progressLabel, results, raw;
    private ProgressBar progress;
    private boolean showJson;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        if (!settingsLoaded) {
            SharedPreferences p = getSharedPreferences(SETTINGS, MODE_PRIVATE);
            manifestUrl = p.getString("manifest_url", "");
            reportEndpoint = p.getString("report_endpoint", "");
            autoUpload = !reportEndpoint.isEmpty() && p.getBoolean("auto_upload", false);
            settingsLoaded = true;
        }
        config = UpdateClient.current(getApplicationContext());
        try { installedVersion = UpdateClient.currentVersion(this); }
        catch (IOException ignored) { installedVersion = Long.MAX_VALUE; } // Disable unknown-version installation.
        ScrollView scroll = new ScrollView(this);
        scroll.setFitsSystemWindows(true);
        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(20), dp(20), dp(20), dp(24));
        scroll.addView(content);
        setContentView(scroll);
        TextView title = label("OpenCore Adaptive Bench", 26);
        title.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        label("手机 ARM64 · 区块候选 Top-K 对照测试", 16);
        label("从同一批候选中选取优先级最高的 K 项，对比 A 原版、B 上轮限内存版、C 实验性自适应版（非引擎默认）。只测线程 CPU 时间，不是游戏 FPS、功耗或整机内存。", 15);
        label("请保持前台，尽量在相同温度、电量模式下复测。结果可手动保存；只有明确授权才会上报。", 14);
        configLabel = label("", 14);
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
                cb.setPrimaryClip(ClipData.newPlainText("OpenCore Adaptive Bench JSON", json));
                if (Build.VERSION.SDK_INT < 33) toast(this, "已复制结果");
            } catch (RuntimeException e) { toast(this, "未复制：" + reason(e)); }
        });
        share.setOnClickListener(v -> {
            try {
                Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain");
                send.putExtra(Intent.EXTRA_SUBJECT, "OpenCore Adaptive Bench");
                send.putExtra(Intent.EXTRA_TEXT, json);
                startActivity(Intent.createChooser(send, "分享测试结果"));
            } catch (RuntimeException e) { toast(this, "无法分享：" + reason(e)); }
        });
        save.setOnClickListener(v -> {
            try {
                Intent doc = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("application/json").putExtra(Intent.EXTRA_TITLE, "opencore-adaptive-bench-" + (activeProfile == 1 ? "full" : "quick") + ".json");
                pendingExport = json;
                startActivityForResult(doc, EXPORT);
            } catch (RuntimeException e) { pendingExport = ""; toast(this, "无法打开文件选择器：" + reason(e)); }
        });
        label("配置更新与数据上报", 18).setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        label("默认离线。热更新只读取和应用测试参数，不加载代码；冷更新由 Android 安装器确认。以后同包升级必须使用同一签名。", 14);
        settings = button("设置服务器和上报权限");
        checkUpdate = button("检查更新");
        applyHot = button("应用热配置");
        resetConfig = button("恢复内置测试配置");
        downloadCold = button("下载冷更新（APK 校验）");
        installPermission = button("打开 Android 安装权限设置");
        installCold = button("安装已校验 APK");
        submitReport = button("上报本次有效结果");
        retryReport = button("重试待上报结果");
        discardReports = button("清空本地待上报队列");
        networkLabel = label("", 14);
        networkLabel.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        settings.setOnClickListener(v -> openSettings());
        checkUpdate.setOnClickListener(v -> check());
        applyHot.setOnClickListener(v -> apply());
        resetConfig.setOnClickListener(v -> restoreDefaults());
        downloadCold.setOnClickListener(v -> download());
        installCold.setOnClickListener(v -> install());
        installPermission.setOnClickListener(v -> {
            if (idle() && coldDownloaded) {
                try { UpdateClient.openInstallerPermission(this); }
                catch (RuntimeException failed) { networkStatus = "无法打开 Android 安装权限设置"; refresh(); }
            }
        });
        submitReport.setOnClickListener(v -> upload(getApplicationContext()));
        retryReport.setOnClickListener(v -> retry());
        discardReports.setOnClickListener(v -> {
            if (idle()) new AlertDialog.Builder(this).setTitle("清空待上报队列？")
                .setMessage("只删除尚未成功上报的本地排队副本，不删除已保存的 JSON。")
                .setNegativeButton("取消", null).setPositiveButton("清空", (d,w) -> discard()).show();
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
        final boolean idle = idle();
        quick.setEnabled(idle); full.setEnabled(idle);
        configLabel.setText("配置版本 " + config.version + " · " + Integer.bitCount(config.caseMask)
            + "/9 个场景 · " + config.multiplier + " 倍操作次数");
        settings.setEnabled(idle);
        checkUpdate.setEnabled(idle && !manifestUrl.isEmpty());
        applyHot.setEnabled(idle && available != null && available.configVersion > config.version);
        resetConfig.setEnabled(idle && config.version != 0);
        downloadCold.setEnabled(idle && available != null && available.hasApk
            && !coldDownloaded && available.latestVersion > installedVersion);
        installCold.setEnabled(idle && coldDownloaded && available != null);
        installPermission.setVisibility(coldDownloaded && Build.VERSION.SDK_INT >= 26
                && !getPackageManager().canRequestPackageInstalls() ? View.VISIBLE : View.GONE);
        installPermission.setEnabled(idle);
        submitReport.setEnabled(idle && validReport && !reportEndpoint.isEmpty());
        retryReport.setEnabled(idle && !reportEndpoint.isEmpty());
        discardReports.setEnabled(idle);
        networkLabel.setText("更新服务器：" + (manifestUrl.isEmpty() ? "未设置" : "已设置")
            + " · 上报服务器：" + (reportEndpoint.isEmpty() ? "未设置" : "已设置")
            + "\n自动上报：" + (autoUpload ? "已开启" : "关闭")
            + (available == null ? "" : "\n可用计划：配置版本 " + available.configVersion
                + " · APK 版本号 " + available.latestVersion)
            + "\n" + networkStatus);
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
        if (!idle()) return;
        busy = true; lostForeground = false; activeProfile = profile; showJson = false; validReport = false;
        summary = ""; json = "";
        status = (profile == 0 ? "快速" : "完整") + "测试进行中，请等候。此阶段不估算百分比。";
        refresh();
        final Context app = getApplicationContext();
        final UpdateClient.Config snapshot = config;
        worker.execute(() -> measure(app, profile, snapshot));
    }

    private static boolean idle() { return !busy && !networkBusy; }
    private static void beginNetwork(String message) {
        networkBusy = true;
        networkStatus = message;
        refresh();
    }
    private static void endNetwork(String message) {
        networkBusy = false;
        networkStatus = message;
        refresh();
    }
    private EditText field(LinearLayout panel, String name, String current, boolean secret) {
        TextView caption = new TextView(this);
        caption.setText(name);
        panel.addView(caption);
        EditText input = new EditText(this);
        input.setSingleLine(true);
        input.setInputType(InputType.TYPE_CLASS_TEXT |
                (secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_URI));
        input.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        input.setSaveEnabled(false);
        input.setText(current);
        panel.addView(input);
        return input;
    }
    private void openSettings() {
        if (!idle()) return;
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(20), dp(8), dp(20), dp(8));
        final EditText updateInput = field(panel, "HTTPS 更新清单 URL（留空禁用）", manifestUrl, false);
        final EditText reportInput = field(panel, "HTTPS 上报地址（留空禁用）", reportEndpoint, false);
        final EditText tokenInput = field(panel, "Bearer 令牌（留空保留同地址已保存令牌）", "", true);
        final CheckBox clearToken = new CheckBox(this);
        clearToken.setText("清除已保存令牌");
        panel.addView(clearToken);
        final CheckBox consent = new CheckBox(this);
        consent.setText("我同意每次有效测试结束后自动将报告发往此上报地址");
        consent.setChecked(autoUpload && !reportEndpoint.isEmpty());
        panel.addView(consent);
        reportInput.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence t, int a, int c, int after) {}
            public void onTextChanged(CharSequence t, int a, int before, int count) { consent.setChecked(false); }
            public void afterTextChanged(Editable e) {}
        });
        TextView explanation = new TextView(this);
        explanation.setText("报告包含手机型号、Android 版本、ABI、热状态及测试数据，不包含账户、设备唯一标识或令牌。服务器仍可看到网络地址。改变上报地址会清除旧令牌；只有明确开启才自动发送。旧地址失败队列不会发给新地址，可切回原地址重试。");
        panel.addView(explanation);
        ScrollView scroll = new ScrollView(this); scroll.addView(panel);
        AlertDialog dialog = new AlertDialog.Builder(this)
            .setTitle("自主服务器设置").setView(scroll)
            .setNegativeButton("取消", null).setPositiveButton("保存", null).create();
        dialog.setOnShowListener(d -> dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            if (!idle()) return;
            final String u = updateInput.getText().toString().trim();
            final String r = reportInput.getText().toString().trim();
            final String token = tokenInput.getText().toString().trim();
            final boolean erase = clearToken.isChecked();
            final boolean auto = consent.isChecked();
            if (erase && !token.isEmpty()) {
                tokenInput.setError("不能同时清除和设置新令牌"); return;
            }
            if (r.isEmpty() && (!token.isEmpty() || auto)) {
                reportInput.setError("必须先提供有效的上报地址"); return;
            }
            try { if (!u.isEmpty()) UpdateClient.validateManifestUrl(u); }
            catch (Exception e) { updateInput.setError("请输入允许的 HTTPS URL"); return; }
            final String endpoint;
            try { endpoint = r.isEmpty() ? "" : ReportClient.validateEndpoint(r); }
            catch (Exception e) { reportInput.setError("请输入允许的 HTTPS 地址"); return; }
            final Context app = getApplicationContext();
            final boolean changed = !endpoint.equals(reportEndpoint);
            tokenInput.setText("");
            dialog.dismiss();
            beginNetwork("保存设置…");
            worker.execute(() -> {
                try {
                    // Disable persisted opt-in first so an interrupted save cannot authorize a new endpoint.
                    SharedPreferences prefs = app.getSharedPreferences(SETTINGS, MODE_PRIVATE);
                    if (!prefs.edit().putBoolean("auto_upload", false).commit()) throw new IOException("settings persistence");
                    if (changed || erase || !token.isEmpty()) ReportClient.setAuth(app, endpoint, erase ? "" : token);
                    boolean saved = prefs.edit()
                        .putString("manifest_url", u).putString("report_endpoint", endpoint)
                        .putBoolean("auto_upload", auto && !endpoint.isEmpty()).commit();
                    if (!saved) throw new IOException("settings persistence");
                    main.post(() -> {
                        if (!manifestUrl.equals(u)) { available = null; coldDownloaded = false; }
                        manifestUrl = u; reportEndpoint = endpoint; autoUpload = auto && !endpoint.isEmpty();
                        endNetwork("设置已保存，未主动连接服务器。");
                    });
                } catch (Exception e) {
                    main.post(() -> { autoUpload = false; endNetwork("保存失败，已关闭本次进程自动上报；请重新保存设置。"); });
                }
            });
        }));
        dialog.show();
    }
    private void check() {
        if (!idle() || manifestUrl.isEmpty()) return;
        final String url = manifestUrl;
        final Context app = getApplicationContext();
        available = null; coldDownloaded = false;
        beginNetwork("检查更新计划…");
        worker.execute(() -> {
            try {
                final UpdateClient.Plan plan = UpdateClient.check(url);
                final boolean newerApk = plan.hasApk && plan.latestVersion > UpdateClient.currentVersion(app);
                final UpdateClient.Config cfg = UpdateClient.current(app);
                main.post(() -> {
                    available = plan; config = cfg;
                    endNetwork(newerApk || plan.configVersion > cfg.version
                            ? "发现可用更新。请选择应用热配置或下载、安装新版 APK。"
                            : "未发现更高版本的配置或 APK。");
                });
            } catch (Exception e) {
                main.post(() -> endNetwork("检查更新失败。请检查清单 URL、网络和清单格式。"));
            }
        });
    }
    private void apply() {
        if (!idle() || available == null || available.configVersion <= config.version) return;
        final UpdateClient.Plan plan = available;
        final Context app = getApplicationContext();
        new AlertDialog.Builder(this).setTitle("应用热配置？")
            .setMessage("版本 " + plan.configVersion + "，选中 " + Integer.bitCount(plan.caseMask)
                + "/9 个测试场景，操作次数 " + plan.multiplier + " 倍。只改变下次测试参数，不替换执行代码。")
            .setNegativeButton("取消", null).setPositiveButton("应用", (d,w) -> {
                if (!idle() || available != plan) return;
                beginNetwork("应用热配置…");
                worker.execute(() -> {
                    try {
                        UpdateClient.apply(app, plan);
                        final UpdateClient.Config cfg = UpdateClient.current(app);
                        main.post(() -> {
                            config = cfg;
                            endNetwork("热配置已应用，将用于下一次测试。");
                        });
                    } catch (Exception e) { main.post(() -> endNetwork("热配置未应用，请检查配置版本和范围。")); }
                });
            }).show();
    }
    private void restoreDefaults() {
        if (!idle() || config.version == 0) return;
        final Context app = getApplicationContext();
        new AlertDialog.Builder(this).setTitle("恢复内置测试配置？")
            .setMessage("下次测试将使用全部 9 个场景、1 倍操作次数，配置版本归零。保留服务器设置、已存报告和 APK。不会联网。")
            .setNegativeButton("取消", null).setPositiveButton("恢复", (d,w) -> {
                if (!idle()) return;
                beginNetwork("恢复本地测试参数…");
                worker.execute(() -> {
                    try {
                        UpdateClient.resetConfig(app);
                        final UpdateClient.Config cfg = UpdateClient.current(app);
                        main.post(() -> {
                            config = cfg;
                            endNetwork("内置测试参数已恢复。未联网。");
                        });
                    } catch (Exception e) { main.post(() -> endNetwork("恢复内置测试配置失败，请重试。")); }
                });
            }).show();
    }
    private void download() {
        if (!idle() || available == null || !available.hasApk ||
                available.latestVersion <= installedVersion) return;
        final UpdateClient.Plan plan = available;
        final Context app = getApplicationContext();
        beginNetwork("下载并校验 APK…");
        worker.execute(() -> {
            try {
                UpdateClient.download(app, plan);
                main.post(() -> { coldDownloaded = true; endNetwork("APK 校验通过；尚未安装。请手动打开系统安装器。"); });
            } catch (Exception e) {
                main.post(() -> { coldDownloaded = false; endNetwork("未接受 APK。下载、版本、摘要、应用包名或签名校验失败。"); });
            }
        });
    }
    private void install() {
        if (!idle() || !coldDownloaded || available == null) return;
        if (!getPackageManager().canRequestPackageInstalls()) {
            networkStatus = "请先打开 Android 安装权限设置，授权后返回这里。";
            refresh(); return;
        }
        final UpdateClient.Plan plan = available;
        final Context app = getApplicationContext();
        beginNetwork("安装前再次校验 APK…");
        worker.execute(() -> {
            try {
                final Intent intent = UpdateClient.prepareInstaller(app, plan);
                main.post(() -> {
                    MainActivity active = visible.get();
                    if (active == null || active != this) { endNetwork("安装尚未启动，请返回前台再次选择安装。"); return; }
                    try {
                        active.startActivity(intent);
                        endNetwork("已请求 Android 安装器，请在系统界面确认；尚未确认安装。");
                    } catch (Exception failed) { endNetwork("未打开安装器，请检查 Android 安装权限。"); }
                });
            } catch (Exception e) { main.post(() -> endNetwork("安装前校验失败。请重新检查和下载。")); }
        });
    }
    private static void upload(Context app) {
        if (!idle() || !validReport || reportEndpoint.isEmpty() || json.isEmpty()) return;
        final String endpoint = reportEndpoint;
        final String report = json;
        beginNetwork("上报本次有效报告…");
        worker.execute(() -> {
            try {
                final String notice = ReportClient.submit(app, endpoint, report);
                main.post(() -> endNetwork(notice));
            } catch (Exception e) {
                main.post(() -> endNetwork("上报未确认，请检查设置并重试待上报队列，或手动保存 JSON。"));
            }
        });
    }
    private void retry() {
        if (!idle() || reportEndpoint.isEmpty()) return;
        final String endpoint = reportEndpoint;
        final Context app = getApplicationContext();
        beginNetwork("重试当前地址的待上报结果…");
        worker.execute(() -> {
            try {
                final String notice = ReportClient.retry(app, endpoint);
                main.post(() -> endNetwork(notice));
            } catch (Exception e) { main.post(() -> endNetwork("重试未确认，待上报队列仍可手动处理。")); }
        });
    }
    private void discard() {
        if (!idle()) return;
        final Context app = getApplicationContext();
        beginNetwork("清理本地待上报队列…");
        worker.execute(() -> {
            try {
                int n = ReportClient.discardAll(app);
                main.post(() -> endNetwork("已清理 " + n + " 项待上报结果。"));
            } catch (Exception e) { main.post(() -> endNetwork("清理队列未确认。")); }
        });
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
    private static void measure(Context app, int profile, UpdateClient.Config cfg) {
        final long startNs = SystemClock.elapsedRealtimeNanos();
        final String p = profile == 0 ? "quick" : "full";
        final Object beginThermal = thermal(app);
        try {
            System.loadLibrary("opencorebench");
            JSONObject bench = new JSONObject(nativeRun(profile, cfg.caseMask, cfg.multiplier));
            Object endThermal = thermal(app);
            JSONObject device = new JSONObject().put("manufacturer", Build.MANUFACTURER).put("model", Build.MODEL)
                .put("abis", new JSONArray(Arrays.asList(Build.SUPPORTED_ABIS)))
                .put("android_release", Build.VERSION.RELEASE).put("api_level", Build.VERSION.SDK_INT);
            JSONObject report = new JSONObject().put("report_schema_version", 2).put("app_version", "0.2.0")
                .put("report_valid", false).put("interrupted_foreground", false)
                .put("config_version", cfg.version).put("case_mask", cfg.caseMask)
                .put("operation_multiplier", cfg.multiplier)
                .put("profile", p).put("device", device).put("thermal_status_start", beginThermal)
                .put("thermal_status_end", endThermal)
                .put("benchmark", bench);
            final long elapsedMs = (SystemClock.elapsedRealtimeNanos()-startNs)/1000000L;
            boolean ok = "ok".equals(bench.optString("status"));
            String headline;
            if (ok) {
                try { headline = prepareSummary(bench, p, cfg.caseMask, cfg.multiplier); }
                catch (Exception invalid) { ok = false; headline = "无效结果：" + reason(invalid); }
            } else {
                headline = "未通过：" + bench.optString("error", "原生测试未返回成功状态");
            }
            if (ok) report.put("elapsed_wall_ms", elapsedMs);
            final boolean passed = ok;
            final String message = headline;
            main.post(() -> finishReport(app, report, passed, message));
        } catch (Exception | LinkageError e) {
            final String error = reason(e);
            main.post(() -> { busy = false; status = "测试失败"; summary = error; json = ""; refresh(); });
        }
    }

    private static String prepareSummary(JSONObject bench, String requestedProfile, int caseMask, int multiplier) throws Exception {
        if (caseMask < 1 || caseMask > 511 || multiplier < 1 || multiplier > 4
                || integer(bench, "case_mask") != caseMask || integer(bench, "operation_multiplier") != multiplier) {
            throw new IllegalStateException("测试配置与原生返回不匹配");
        }
        if (bench.getInt("schema_version") != 2 || !requestedProfile.equals(bench.getString("profile"))
                || !"thread_cpu_ns".equals(bench.getString("clock"))) {
            throw new IllegalStateException("测试档位或计时器不匹配");
        }
        JSONArray cases = bench.getJSONArray("results");
        if (cases.length() != Integer.bitCount(caseMask)) throw new IllegalStateException("测试场景数量与配置不符");
        int completedMask = 0;
        final int expectedPerOrder = "full".equals(requestedProfile) ? 2 : 1;
        HashSet<String> seen = new HashSet<>();
        StringBuilder out = new StringBuilder("线程 CPU 时间中位数（越低越好）\nA 原版 · B 上轮限内存版 · C 实验自适应版\n临时缓冲容量不是进程内存。");
        for (int i = 0; i < cases.length(); i++) {
            JSONObject c = cases.getJSONObject(i);
            String id = c.getString("id");
            if (id.isEmpty() || !seen.add(id)) throw new IllegalStateException("场景名缺失或重复：" + id);
            if (!Boolean.TRUE.equals(c.get("oracle_ok"))) throw new IllegalStateException("结果一致性检查未通过：" + id);
            JSONArray samples = c.getJSONArray("samples");
            if (samples.length() != 6*expectedPerOrder) throw new IllegalStateException("A/B/C 样本数量与档位不符：" + id);
            int[] orders = new int[6];
            long[] a = new long[samples.length()], b = new long[samples.length()], adaptive = new long[samples.length()];
            for (int j = 0; j < samples.length(); j++) {
                JSONObject s = samples.getJSONObject(j);
                switch (s.getString("order")) {
                    case "ABC": orders[0]++; break;
                    case "ACB": orders[1]++; break;
                    case "BAC": orders[2]++; break;
                    case "BCA": orders[3]++; break;
                    case "CAB": orders[4]++; break;
                    case "CBA": orders[5]++; break;
                    default: throw new IllegalStateException("无效的 A/B/C 顺序：" + id);
                }
                a[j] = nanos(s, "a_ns"); b[j] = nanos(s, "b_ns"); adaptive[j] = nanos(s, "c_ns");
            }
            for (int count : orders) {
                if (count != expectedPerOrder) throw new IllegalStateException("A/B/C 测试顺序不均衡：" + id);
            }
            String name;
            int caseBit;
            switch (id) {
                case "topk_shuffled": name = "打乱顺序"; caseBit = 1; break;
                case "topk_descending": name = "完全降序"; caseBit = 2; break;
                case "topk_ascending": name = "完全升序"; caseBit = 4; break;
                case "topk_late_break": name = "后段打乱"; caseBit = 8; break;
                case "topk_runs": name = "分段降序"; caseBit = 16; break;
                case "topk_early_break": name = "降序中夹一个早期逆转"; caseBit = 32; break;
                case "topk_small_random": name = "小批量乱序"; caseBit = 64; break;
                case "topk_wide_shuffled": name = "引擎宽度条目：乱序"; caseBit = 128; break;
                case "topk_wide_descending": name = "引擎宽度条目：降序"; caseBit = 256; break;
                default: throw new IllegalStateException("未知场景：" + id);
            }
            if ((caseBit & caseMask) == 0 || (completedMask & caseBit) != 0) throw new IllegalStateException("场景不匹配：" + id);
            completedMask |= caseBit;
            final int inputSize = caseBit == 64 ? 256 : 8192;
            final int room = caseBit == 64 ? 32 : 64;
            final int keyBytes = caseBit >= 128 ? 48 : 24;
            final int operations = 12 * expectedPerOrder * multiplier;
            if (integer(c, "input_size") != inputSize || integer(c, "room") != room ||
                    integer(c, "key_size_bytes") != keyBytes || integer(c, "operations") != operations) {
                throw new IllegalStateException("场景参数不匹配：" + id);
            }
            if (!c.getString("output_digest_hex").matches("[0-9a-f]{16}"))
                throw new IllegalStateException("结果校验摘要无效：" + id);
            out.append(String.format(Locale.ROOT,
                "\n\n%s（%d 组）\nA %.3f ms  /  B %.3f ms  /  C %.3f ms",
                name, a.length, median(a)/1e6, median(b)/1e6, median(adaptive)/1e6));
            out.append(String.format(Locale.ROOT, "\n临时缓冲 A/B/C：%.2f / %.2f / %.2f KiB",
                capacity(c, "a_scratch_capacity_bytes")/1024.0,
                capacity(c, "b_scratch_capacity_bytes")/1024.0,
                capacity(c, "c_scratch_capacity_bytes")/1024.0));
        }
        if (caseMask != completedMask) throw new IllegalStateException("测试场景不完整");
        return out.toString();
    }

    private static long integer(JSONObject obj, String key) throws Exception {
        Object value = obj.get(key);
        if (!(value instanceof Long) && !(value instanceof Integer))
            throw new IllegalStateException("字段不是整数：" + key);
        return ((Number)value).longValue();
    }

    private static long capacity(JSONObject c, String key) throws Exception {
        Object v = c.get(key);
        if (!(v instanceof Integer) && !(v instanceof Long)) throw new IllegalStateException("无效的临时缓冲容量：" + key);
        long n = ((Number)v).longValue();
        if (n < 0) throw new IllegalStateException("负的临时缓冲容量：" + key);
        return n;
    }
    private static long nanos(JSONObject sample, String key) throws Exception {
        Object value = sample.get(key);
        if (!(value instanceof Long) && !(value instanceof Integer)) throw new IllegalStateException("计时不是整数：" + key);
        long n = ((Number)value).longValue();
        if (n <= 0) throw new IllegalStateException("无效的计时样本：" + key);
        return n;
    }

    private static double median(long[] n) {
        Arrays.sort(n); int m = n.length/2;
        return (n.length & 1) == 1 ? n[m] : n[m-1]/2.0+n[m]/2.0;
    }
    private static void finishReport(Context app, JSONObject report, boolean ok, String headline) {
        busy = false;
        try {
            report.put("interrupted_foreground", lostForeground);
            report.put("report_valid", ok && !lostForeground);
            if (!ok || lostForeground) report.remove("elapsed_wall_ms");
            json = report.toString(2);
            validReport = ok && !lostForeground;
            status = !ok ? "测试未通过" : lostForeground ? "本次测试无效" : "测试完成";
            summary = (!ok ? headline : lostForeground ? "测试期间离开前台，本次时间不用于比较。请保持前台重新测试。" : headline)
                + "\n\n设备：" + Build.MANUFACTURER + " " + Build.MODEL + " · Android " + Build.VERSION.RELEASE
                + "\n系统热状态（开始 → 结束）：" + thermalLabel(report.opt("thermal_status_start")) + " → " + thermalLabel(report.opt("thermal_status_end"));
        } catch (Exception e) {
            json = ""; validReport = false; status = "生成报告失败"; summary = reason(e);
        }
        refresh();
        if (validReport && autoUpload && visible.get() != null && !reportEndpoint.isEmpty()) upload(app);
    }
    private static String thermalLabel(Object value) {
        if (!(value instanceof Number)) return "未提供";
        String[] names = {"无告警", "轻微", "中等", "严重", "危急", "紧急", "关机"};
        int n = ((Number)value).intValue();
        return n >= 0 && n < names.length ? names[n] : "未知（" + n + "）";
    }
}
