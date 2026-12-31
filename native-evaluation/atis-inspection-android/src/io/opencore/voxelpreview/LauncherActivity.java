package io.opencore.voxelpreview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;
import android.graphics.Typeface;
import android.widget.*;
import android.view.View;

/** Local lightweight entry; native slot storage calls run only on the application worker. */
public final class LauncherActivity extends Activity {
    static native int[] nativeListTypedSlots(String filesDir);
    static native int nativeCreateTypedSlot(String filesDir,int slot,int seed);
    static native int nativeCopyLegacySlot(String filesDir,int slot,byte[] exactVxl);
    static native int nativeFiniteStatus(String filesDir);
    static native int nativeCreateFiniteDemo(String filesDir,int seed);
    private final WorldSlotGate slotGate=new WorldSlotGate();
    private WorldSlotContract.ListResult slotList;
    private TextView slotNotice;
    private Button refreshSlots;
    private final TextView[] slotLabels=new TextView[5];
    private final Button[] slotOpen=new Button[5],slotNew=new Button[5],slotCopy=new Button[5];
    private static final int EXPORT_EXIT=186, EXPORT_WORLD=187, INSPECT_WORLD=188, INSPECT_TYPED=191,
        INSPECT_NMOD=192, EXPORT_NMOD_SAMPLE=193, IMPORT_BENCHMARK=194;
    private static String pendingExit="";
    private static byte[] pendingWorld;
    private static boolean pendingWorldValid;
    private String pendingInspection,pendingModInspection;
    // Only a matched user-requested picker result may read/export; process death clears it.
    private static int nativeModPicker;
    private boolean nativeModReading;
    private TypedSectionInspector.Result pendingTypedInspection;
    private static boolean typedPickerPending;
    private boolean worldReading,typedReading;
    private LinearLayout content;
    private RadioGroup choices;
    private TextView pacingStatus;
    private Button play,streamingPreview,scene3DPreview,editable3DPreview,benchmarkStart,benchmarkImport,finite3DPreview;
    private boolean finite3DResumeOffered;
    private TextView editableStatus;private EditText editableCenterX,editableCenterZ;
    private Button editableResume;
    private TextView benchmarkStatus;
    private final BenchmarkImportGate benchmarkGate=new BenchmarkImportGate();
    private BenchmarkImportGate.Ticket benchmarkPicker;
    private BenchmarkPlanDocuments.Callback benchmarkReadCallback;
    private String benchmarkNotice="尚未导入测试方案";
    private FeedbackPanel feedbackPanel;
    private boolean resumed,scene3DResumeOffered,editable3DResumeOffered;
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        ScrollView scroll=new ScrollView(this);scroll.setFitsSystemWindows(true);
        content=new LinearLayout(this);content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(20),dp(20),dp(20),dp(24));scroll.addView(content);setContentView(scroll);
        title("OpenCore Launcher",26);
        String version=null;
        try{version=getPackageManager().getPackageInfo(getPackageName(),0).versionName;}
        catch(android.content.pm.PackageManager.NameNotFoundException ignored){}
        label("原创 Rust 体素世界预览"+(version==null?"":" · "+version),16);
        label("目前是有限大小的原创体素场景，可移动、转向、跳跃、放置和移除方块，保留原始世界、三个独立类型化世界及一个有限合成演示。不是 Minecraft 正式客户端，不接入 Java/JVM、Minecraft 资源或整合包。",15);
        play=button("继续 / 开始原始世界（VXL1）");
        play.setOnClickListener(v->openWorld());
        label("保留已存在的原始 VXL1 存档及原入口。类型化操作不会自动迁移、覆盖或删除原存档。",14);
        title("独立类型化世界（原创 VXS2）",19);
        label("三个固定独立存档槽；只在确认空槽时新建或复制已保存的有效原始世界。类型化世界允许七种原创方块（含琥珀瓦），使用原生浮点渲染；不支持 Minecraft 模组运行、背包或正式整合包。",14);
        slotNotice=label("等待检查本地槽位",14);
        refreshSlots=button("刷新本地槽位状态");refreshSlots.setOnClickListener(v->refreshSlotList());
        for(int slot=1;slot<=3;slot++){
            final int id=slot;
            slotLabels[id]=label(WorldSlotContract.label(id)+" · 状态未确认",16);
            slotOpen[id]=button("打开世界 "+id);slotOpen[id].setOnClickListener(v->openSlot(id));
            slotNew[id]=button("新建世界 "+id);slotNew[id].setOnClickListener(v->proposeSlot(WorldSlotGate.Action.CREATE,id));
            slotCopy[id]=button("复制已保存原始世界至 "+id);slotCopy[id].setOnClickListener(v->proposeSlot(WorldSlotGate.Action.DUPLICATE,id));
        }
        title("有限库存 / 合成测试（原创）",19);
        label("固定独立演示，初始 4 板岩、0 琥珀瓦；2 板岩合成 1 琥珀瓦。放置扣库存，销毁不掉落、不返还；库存耗尽不会补充。世界和库存配对保存。不是完整生存或 Minecraft 模组。",14);
        final int finite=FiniteDemoContract.SLOT;
        slotLabels[finite]=label(WorldSlotContract.label(finite)+" · 状态未确认",16);
        slotOpen[finite]=button("打开有限合成演示");slotOpen[finite].setOnClickListener(v->openSlot(finite));
        slotNew[finite]=button("新建有限合成演示");slotNew[finite].setOnClickListener(v->proposeSlot(WorldSlotGate.Action.CREATE,finite));
        renderSlots();
        label("没有覆盖、删除、重置、自动恢复或任意模组安装操作。未完成事务或无效、不兼容的槽位保留原数据并锁定。",13);
        title("原创区块漫游（只读实验）",19);
        label("独立原生生成的有界 3×3 区块 / 一层，可步行、转向、明确尝试移动窗口或传送当前窗中心。不会打开、编辑、导入或保存任何已有世界；未知边界暂缓，不支持状态为阻挡。不是 Minecraft 客户端。",14);
        streamingPreview=button("打开原创区块漫游（只读）");
        streamingPreview.setOnClickListener(v->openStreamingPreview());renderSlots();
        title("原创多高度区块漫游（只读实验）",19);
        label("独立原生生成的多高度区块，可移动、转向、跳跃及明确尝试切换有界窗口。手动选择固定测试缓冲区；不编辑或保存、不读取已有世界。不运行 Minecraft Java 客户端或模组。",14);
        scene3DPreview=button("打开多高度区块漫游（只读）");
        scene3DPreview.setOnClickListener(v->launchScene3D());refreshScene3D();
        title("原创可编辑区块世界（独立实验）",19);
        label("固定一个独立本地原创世界；新建仅在确认空存档时发生，打开不自动新建。可放置/移除原创方块，必须主动保存；未知边界为阻挡。有未保存更改不移动窗口，不自动回退、覆盖或删除已有存档。不是 Minecraft 导入或整合包。",14);
        editableStatus=label("尚未打开独立编辑世界",13);
        LinearLayout editableCoords=new LinearLayout(this);editableCoords.setOrientation(LinearLayout.HORIZONTAL);
        editableCenterX=editableCenterField();editableCenterZ=editableCenterField();
        editableCoords.addView(editableCenterX,new LinearLayout.LayoutParams(0,-2,1));editableCoords.addView(editableCenterZ,new LinearLayout.LayoutParams(0,-2,1));content.addView(editableCoords);
        label("明确选择出生区块中心 X / Z（默认 -1,-1；若站位受阻，可选其他有符号中心重新打开同一世界，不创建第二世界）。",12);
        Button editableCreate=button("明确新建独立世界（仅空）");editableCreate.setOnClickListener(v->chooseEditable(true));
        Button editableOpen=button("打开已保存的独立编辑世界");editableOpen.setOnClickListener(v->chooseEditable(false));
        editableResume=button("继续内存中的编辑会话");editableResume.setOnClickListener(v->launchEditable(false,0,0,true));refreshEditable();
        title("原创多高度可编辑世界（独立 SWD2）",19);
        label("固定独立的新格式存档，明确选择种子、有符号 X/Y/Z 中心和局部出生坐标，只在空存储创建。七种原创方块；须有当前 EGL 接受收据才可移除/放置。离开 EGL 后手动保存、对账或明确处置未存编辑，不自动保存、回退、迁移或删除旧世界。返回可继续本进程保留的会话。不是 Minecraft/模组导入。",14);
        editable3DPreview=button("打开多高度编辑世界（选择参数）");
        editable3DPreview.setOnClickListener(v->launchEditable3D());refreshEditable3D();
        title("原创多高度有限合成演示（独立 NWP2）",19);
        label("固定原创声明配方；独立配对存档，只有确认空存档新建才得到 8 板岩、0 琥珀瓦；明确打开不会补库存。2 板岩合成 1 琥珀瓦，放置扣 1，移除不返还。当前 EGL 提交收据才允许明确合成/编辑，世界与库存成对主动保存。不自动恢复、覆盖或丢弃，不导入 Minecraft 模组。",14);
        finite3DPreview=button("打开多高度有限合成演示（选择参数）");
        finite3DPreview.setOnClickListener(v->launchFinite3D());refreshFinite3D();
        title("原创区块测试方案（本地数据）",19);
        label("手动选择不超过16 KiB、适配本版本的 JSON 数据。仅允许已定义移动/转向/空闲/显式区块移动或传送，最多120秒；不执行代码、不覆盖存档、不自动更新 APK。所选文档提供方可能自行同步。",14);
        benchmarkStatus=label(benchmarkNotice,13);
        benchmarkImport=button("导入测试方案（JSON）");benchmarkImport.setOnClickListener(v->chooseBenchmarkPlan());
        benchmarkStart=button("开始已校验测试方案");benchmarkStart.setOnClickListener(v->startBenchmarkPlan());
        Button benchmarkExample=button("复制本版本示例 JSON");benchmarkExample.setOnClickListener(v->copyBenchmarkExample());
        refreshBenchmark();
        title("世界备份（手动）",19);
        label("只读已提交的原始 VXL1 存档，可导出 VXL1 文件；在原始世界可直接导出当前场景，不覆盖原存档。类型化 VXS2 备份导出尚未开放。外部备份目前仅检查，暂不恢复或改写存档。",14);
        Button exportSaved=button("导出已保存世界");
        exportSaved.setOnClickListener(v -> readSavedWorld());
        Button inspectBackup=button("检查 VXL1 备份（仅检查）");
        inspectBackup.setOnClickListener(v -> chooseInspection());
        title("类型化区块（实验）",19);
        label("检查 MCSR v1 固定 4120 字节的区块侧车：真实 Rust 类型化存储、受支持的 UNIT 网格及未知邻区暂缓信息。不是 VXL1 世界、不是原生 Minecraft .mca 存档；不导入当前原创世界。",14);
        Button typed=button("检查类型化区块（MCSR v1）");
        typed.setOnClickListener(v->chooseTypedInspection());
        title("ATIS 区块备份（独立只读检查）",19);
        label("ATIS v1，储存登记表 v2。单文件 Android 上限 256 KiB；只检查规范储存和属性计数，不进入游戏或生成几何。",14);
        Button atis=button("打开 ATIS 备份检查（只读）");atis.setOnClickListener(v->launchAtisInspection());
        title("原创模组声明（实验、只读）",19);
        label("NMOD1 是原创声明格式（单个 .nmod 文件最多 64 KiB）。使用 Rust 严格检查包、状态、物品、无序配方及内容指纹。依赖缺失则拒绝；不会加载 Java/JAR、脚本、Forge/Fabric 模组或执行玩法。",14);
        Button inspectMod=button("检查 NMOD1 声明（只读）");
        inspectMod.setOnClickListener(v->chooseNativeMod(false));
        Button sampleMod=button("导出原创 NMOD1 示例（手动）");
        sampleMod.setOnClickListener(v -> new AlertDialog.Builder(this).setTitle("导出原创声明示例？")
            .setMessage("native-demo.nmod 仅包含两个原创声明状态、两种物品及一个无序配方，没有脚本或游戏资源。可重新在本机选择该文件检查。文件不会加入世界或安装模组；所选文档提供方可能同步。")
            .setNegativeButton("取消",null).setPositiveButton("选择保存位置",(d,w)->chooseNativeMod(true)).show());
        title("回调节奏（手动）",19);
        label("保持连续回调是原默认。选择 30/60 后，依据系统垂直同步节奏请求渲染，可能降低设备负载；手机功耗和呈现 FPS 尚未实测，不是画面帧率保证，也不会自动降画质。快速重复点击同一动作可能在同一次回调中合并；低回调目标下建议有节奏地操作。",14);
        choices=new RadioGroup(this);choices.setOrientation(LinearLayout.VERTICAL);
        final int continuous=View.generateViewId(), thirty=View.generateViewId(), sixty=View.generateViewId();
        radio(continuous,"连续（默认，不限请求节奏）");
        radio(thirty,"30 次/秒请求目标");
        radio(sixty,"60 次/秒请求目标");
        final int saved=PacingSettings.read(this);
        choices.check(saved==30?thirty:saved==60?sixty:continuous);
        content.addView(choices);
        pacingStatus=label("当前："+PacingSettings.describe(saved),14);
        choices.setOnCheckedChangeListener((group,id)->{
            int target=id==thirty?30:id==sixty?60:0;
            try{
                PacingSettings.write(this,target);
                pacingStatus.setText("已选择："+PacingSettings.describe(target)+"；进入世界后应用。");
            }catch(RuntimeException error){pacingStatus.setText("未确认保存；进入世界以实际读取为准。");}
        });
        title("诊断与帮助",19);
        feedbackPanel=new FeedbackPanel(this);content.addView(feedbackPanel.view());
        Button exit=button("查看本地退出诊断");exit.setOnClickListener(v->showExitReport());
        Button perf=button("性能报告说明");perf.setOnClickListener(v->new AlertDialog.Builder(this)
            .setTitle("现场性能报告").setMessage("请进入世界并实际操作，观察墙钟/GL线程CPU/相邻回调间隔，再在世界中点击“性能报告”。这些不是屏幕呈现帧率、功耗或完整内存。也可在游戏中主动开启“持续测量”，连续记录 30/60/120 秒采样、手动停止并查看/导出测量报告；失焦或切换环境会使测量无效。可选内存与热状态采样默认关闭。所有报告手动导出，不会自动上传。")
            .setNegativeButton("关闭",null).setPositiveButton("进入世界",(d,w)->openWorld()).show());
        Button help=button("玩法与存档说明");help.setOnClickListener(v->new AlertDialog.Builder(this)
            .setTitle("原创体素预览帮助").setMessage("左侧方向键长按移动，拖动空白区域转向，准星指向方块后点放置/移除，另有跳跃键。底部面板选择原创方块材料，原始世界六色、类型化世界七色；有限合成演示仅板岩/琥珀瓦，合成与放置消耗库存、销毁无掉落。原生确认后再点放置才改变世界。保存记录方块状态，视角不保存；互不覆盖。游戏内保存并返回菜单，失败可重试，类型化读取需明确确认。类型化及有限演示需主动保存；后台不会自动保存，未保存编辑可能随进程退出丢失。原始世界后台尽量保存（无效旧档不会自动覆盖）。实验紧凑网格只用于原始世界，默认关闭。目前没有正式 Minecraft 登录、模组支持或多人联机。")
            .setPositiveButton("知道了",null).show());
        label("完全本地运行，无网络权限。手动文件导出后，所选文档提供方可能自行同步。",13);
    }
    @Override protected void onResume(){super.onResume();resumed=true;slotGate.beginVisit();slotList=null;renderSlots();refreshSlotList();TypedPreviewHandoff.cancelUnclaimed();AtisInspectionActivity.cancelUnclaimed();BenchmarkLaunch.cancelUnclaimed();EditableLaunch.cancelUnclaimed();OriginalScene3DManualActivity.cancelUnclaimed();EditableScene3DManualActivity.cancelUnclaimed();FiniteScene3DManualActivity.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();refreshScene3D();refreshBenchmark();refreshEditable();refreshEditable3D();refreshFinite3D();showPendingInspection();showPendingTypedInspection();showPendingModInspection();if(feedbackPanel!=null)feedbackPanel.foreground(hasWindowFocus());}
    @Override public void onWindowFocusChanged(boolean focus){
        super.onWindowFocusChanged(focus);if(feedbackPanel!=null)feedbackPanel.foreground(resumed&&focus&&!isFinishing()&&!isDestroyed());if(resumed&&focus){refreshEditable3D();refreshFinite3D();}
    }
    @Override protected void onPause(){
        if(feedbackPanel!=null)feedbackPanel.foreground(false);
        resumed=false;slotGate.endVisit();slotList=null;
        if(benchmarkPicker==null&&(benchmarkGate.busy()||benchmarkGate.ready()!=null))benchmarkNotice="离开启动器，未启动方案已取消";
        benchmarkGate.pause();if(benchmarkPicker==null)benchmarkReadCallback=null;super.onPause();
    }
    @Override protected void onDestroy(){
        if(feedbackPanel!=null)feedbackPanel.destroy();
        benchmarkGate.destroy();benchmarkPicker=null;benchmarkReadCallback=null;
        if(isFinishing()){typedPickerPending=false;nativeModPicker=0;}
        if(pendingTypedInspection!=null){pendingTypedInspection.discardPreview();pendingTypedInspection=null;}
        super.onDestroy();
    }
    private void openWorld(){openSlot(WorldSlotGate.LEGACY);}
    private EditText editableCenterField(){
        EditText e=new EditText(this);e.setSingleLine(true);e.setInputType(android.text.InputType.TYPE_CLASS_NUMBER|android.text.InputType.TYPE_NUMBER_FLAG_SIGNED);e.setText("-1");return e;
    }
    private void refreshEditable(){
        if(editableStatus==null)return;
        editableStatus.setText(EditableLaunch.hasLease()?(EditableLaunch.canResume()?"同一原生编辑会话可继续（未经自动保存）":"已有原生编辑会话或正在清理；不要开启另一世界。"):"可明确新建空世界，或打开已有独立主档。");
        if(editableResume!=null)editableResume.setEnabled(slotGate.canOpenPreview());
    }
    private void chooseEditable(boolean create){
        if(!liveLauncher())return;final int x,z;
        try{x=Integer.parseInt(editableCenterX.getText().toString());z=Integer.parseInt(editableCenterZ.getText().toString());if(!EditableNativeContract.center(x,z))throw new NumberFormatException();}
        catch(Exception invalid){toast("出生区块中心须为 ±1874999 内有符号整数。");return;}
        if(create)new AlertDialog.Builder(this).setTitle("明确新建独立原创世界？")
            .setMessage("中心 ("+x+","+z+")；仅空的独立存储才创建一个世界。不会替换旧世界或迁移现有槽位；已有主档时需明确打开。")
            .setNegativeButton("取消",null).setPositiveButton("新建",(d,w)->launchEditable(true,x,z,false)).show();
        else launchEditable(false,x,z,false);
    }
    private void launchEditable(boolean create,int x,int z,boolean resumeLease){
        if(!liveLauncher())return;
        if(resumeLease&&!EditableLaunch.canResume()){toast("没有可继续会话，或原生会话仍需清理");refreshEditable();return;}
        if(!resumeLease&&StreamingPreviewLaunch.GATE.busy()){toast("已有原生会话；继续同一编辑会话或等待清理。");return;}
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token)){toast("等待本地槽位检查完成");return;}
        renderSlots();boolean started=resumeLease?EditableLaunch.resume(this):EditableLaunch.open(this,create,x,z);
        if(!started){slotGate.launchFailed(token);renderSlots();refreshEditable();}
    }
    private void openStreamingPreview(){
        if(!liveLauncher())return;
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        if(!StreamingPreviewLaunch.open(this)){slotGate.launchFailed(token);renderSlots();}
    }
    private void openSlot(int slot){
        if(!resumed||isFinishing()||isDestroyed())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("漫游或测试原生会话尚在使用/清理，请稍后重试。");return;}
        WorldSlotGate.Token token=slotGate.beginOpen(slot);
        // No async launch preflight: real activation is verified in MainActivity before any frames or input.
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        try{startActivity(new Intent(this,MainActivity.class).putExtra(WorldSlotContract.EXTRA_SLOT,slot));}
        catch(RuntimeException error){slotGate.launchFailed(token);renderSlots();toast("无法打开所选世界");}
    }
    private void launchScene3D(){
        boolean resume=scene3DResumeOffered;
        if(resume!=OriginalScene3DManualActivity.hasLease()||(resume&&!OriginalScene3DManualActivity.canResume())){
            refreshScene3D();toast("多高度会话状态已变化，请重新选择。");return;
        }
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        boolean started=resume?OriginalScene3DManualActivity.resume(this):OriginalScene3DManualActivity.open(this);
        if(!started){
            slotGate.launchFailed(token);renderSlots();toast("已有原生会话使用中，或多高度会话未完成退场，请稍后重试。");
        }
    }
    private void refreshScene3D(){
        if(scene3DPreview==null)return;
        boolean retained=OriginalScene3DManualActivity.hasLease();
        boolean resumable=retained&&OriginalScene3DManualActivity.canResume();
        scene3DResumeOffered=resumable;
        scene3DPreview.setText(resumable?"查看 / 继续保留的多高度会话":retained?"多高度会话未完成退场":"打开多高度区块漫游（只读）");
        scene3DPreview.setEnabled(slotGate.canOpenPreview()&&(!retained||resumable));
    }
    private void launchEditable3D(){
        if(!liveLauncher()||!hasWindowFocus())return;
        boolean resume=editable3DResumeOffered,retained=EditableScene3DManualActivity.hasLease();
        if(resume!=retained||(resume&&!EditableScene3DManualActivity.canResume())||(!resume&&StreamingPreviewLaunch.GATE.busy())){
            refreshEditable3D();toast("多高度编辑会话状态已变化，或已有另一原生所有者；请重新选择。");return;
        }
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        boolean started=resume?EditableScene3DManualActivity.resume(this):EditableScene3DManualActivity.open(this);
        if(!started){slotGate.launchFailed(token);renderSlots();toast("无法连接所选多高度会话；不会开启另一个世界。");}
    }
    private void refreshEditable3D(){
        if(editable3DPreview==null)return;
        boolean retained=EditableScene3DManualActivity.hasLease();
        boolean resumable=retained&&EditableScene3DManualActivity.canResume();
        editable3DResumeOffered=resumable;
        editable3DPreview.setText(resumable?"继续保留的多高度编辑会话（未自动保存）":retained?"多高度编辑会话未完成退场":"打开多高度编辑世界（选择参数）");
        editable3DPreview.setEnabled(slotGate.canOpenPreview()&&(resumable||!retained&&!StreamingPreviewLaunch.GATE.busy()));
    }
    private void launchFinite3D(){
        if(!liveLauncher()||!hasWindowFocus())return;
        boolean resume=finite3DResumeOffered,retained=FiniteScene3DManualActivity.hasLease();
        if(resume!=retained||(resume&&!FiniteScene3DManualActivity.canResume())||(!resume&&StreamingPreviewLaunch.GATE.busy())){
            refreshFinite3D();toast("有限演示状态已变化，或已有另一原生所有者；请重新选择。");return;
        }
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();boolean started=resume?FiniteScene3DManualActivity.resume(this):FiniteScene3DManualActivity.open(this);
        if(!started){slotGate.launchFailed(token);renderSlots();toast("尚未连接选定有限演示；不会开启第二世界。");}
    }
    private void refreshFinite3D(){
        if(finite3DPreview==null)return;
        boolean retained=FiniteScene3DManualActivity.hasLease(),resumable=retained&&FiniteScene3DManualActivity.canResume();
        finite3DResumeOffered=resumable;
        finite3DPreview.setText(resumable?"继续保留的有限演示（未自动保存）":retained?"有限演示会话尚未退场":"打开多高度有限合成演示（选择参数）");
        finite3DPreview.setEnabled(slotGate.canOpenPreview()&&(resumable||!retained&&!StreamingPreviewLaunch.GATE.busy()));
    }
    private void renderSlots(){
        refreshBenchmark();refreshEditable();refreshScene3D();refreshEditable3D();refreshFinite3D();
        if(play!=null)play.setEnabled(slotGate.canOpen(0));
        if(streamingPreview!=null)streamingPreview.setEnabled(slotGate.canOpenPreview());
        if(refreshSlots!=null)refreshSlots.setEnabled(slotGate.canRefresh());
        for(int id=1;id<=FiniteDemoContract.SLOT;id++){
            if(slotLabels[id]==null)continue;
            String state=id==FiniteDemoContract.SLOT?FiniteDemoContract.statusLabel(slotList==null?4:slotList.finiteCode):WorldSlotContract.slotStatus(slotList==null?4:slotList.code(id));
            slotLabels[id].setText(WorldSlotContract.label(id)+" · "+state);
            slotOpen[id].setEnabled(slotGate.canOpen(id));
            slotNew[id].setEnabled(slotGate.canPropose(WorldSlotGate.Action.CREATE,id));
            if(slotCopy[id]!=null)slotCopy[id].setEnabled(slotGate.canPropose(WorldSlotGate.Action.DUPLICATE,id));
        }
    }
    private void refreshBenchmark(){
        if(benchmarkStatus==null||benchmarkStart==null)return;
        BenchmarkPlan plan=benchmarkGate.ready();
        if(plan==null)benchmarkStatus.setText(benchmarkNotice);
        else {
            StringBuilder summary=new StringBuilder("已校验（尚未运行） · "+plan.appVersion+" · "+plan.size()+" 步 / "+plan.totalTicks+" 模拟步，固定20ms；窗口操作 "+plan.moveCount+"。\n");
            for(int i=0;i<plan.size();i++){
                BenchmarkPlan.Step s=plan.step(i);summary.append(i+1).append(". ").append(s.action.name()).append(" ×").append(s.ticks);
                if(s.action==BenchmarkPlan.Action.WALK)summary.append(" 左右/前后% ").append(s.a).append(",").append(s.b);
                else if(s.action==BenchmarkPlan.Action.LOOK)summary.append(" 转向/俯仰mrad每步 ").append(s.a).append(",").append(s.b);
                else if(s.windowAction())summary.append(" 区块 ").append(s.a).append(",").append(s.b);
                if(s.windowAction())summary.append(" / ").append(s.expected.name());summary.append('\n');
            }
            summary.append("仅此方案，不读取任何旧世界。须主动点击开始；失焦或超时结果无效。");
            benchmarkStatus.setText(summary.toString());
        }
        benchmarkStart.setEnabled(plan!=null&&slotGate.canOpenPreview());
        if(benchmarkImport!=null)benchmarkImport.setEnabled(!benchmarkGate.busy());
    }
    private void chooseBenchmarkPlan(){
        if(!liveLauncher()||benchmarkGate.busy()||BenchmarkPlanDocuments.busy()){toast("已有方案读取，稍后重试");return;}
        BenchmarkImportGate.Ticket ticket=benchmarkGate.choose();if(ticket==null)return;
        benchmarkPicker=ticket;benchmarkNotice="选择测试方案 JSON";refreshBenchmark();
        try{
            Intent choose=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            startActivityForResult(choose,IMPORT_BENCHMARK);
        }catch(RuntimeException unavailable){benchmarkPicker=null;benchmarkGate.cancelPicker(ticket);benchmarkNotice="文件选择未打开";refreshBenchmark();}
    }
    private void startBenchmarkPlan(){
        if(!liveLauncher())return;
        BenchmarkPlan plan=benchmarkGate.ready();if(plan==null)return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("原生会话尚未清理，请稍后重试");return;}
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        if(BenchmarkLaunch.open(this,plan)){benchmarkGate.consume(plan);benchmarkNotice="方案已启动；再次测试需重新导入";}
        else {slotGate.launchFailed(token);renderSlots();}
    }
    private void copyBenchmarkExample(){
        if(!liveLauncher())return;
        String sample=BenchmarkPlanDocuments.example(BenchmarkPlanDocuments.installed(this));
        if(sample==null){toast("无法确认本版本测试示例");return;}
        try{
            android.content.ClipboardManager clipboard=(android.content.ClipboardManager)getSystemService(CLIPBOARD_SERVICE);
            if(clipboard==null){toast("剪贴板不可用");return;}
            clipboard.setPrimaryClip(android.content.ClipData.newPlainText("OpenCore 测试方案",sample));toast("示例已复制；可保存为本地 JSON 后手动导入");
        }catch(RuntimeException unavailable){toast("复制未确认");}
    }
    private boolean liveLauncher(){return resumed&&!isFinishing()&&!isDestroyed();}
    private void refreshSlotList(){
        if(!liveLauncher())return;
        WorldSlotGate.Token token=slotGate.beginRefresh();if(token==null)return;
        slotList=null;slotNotice.setText("检查本地槽位及已保存 VXL1…");renderSlots();
        boolean started=((VoxelApplication)getApplication()).readSlotList(list->{
            boolean current=slotGate.finishRefresh(token,list==null?null:list.gate);
            if(!liveLauncher())return;
            if(!current){refreshSlotList();return;}
            slotList=list;
            slotNotice.setText(list==null?"无法确认类型化槽位。可以继续原始世界，或手动刷新。":
                list.gate.legacyCopyEligible?"原始已保存 VXL1 校验有效，可复制至空槽。":"未找到可复制的有效已提交 VXL1；仍可新建类型化空槽。");
            renderSlots();
        });
        if(!started){slotGate.finishRefresh(token,null);slotNotice.setText("已有本地槽位检查或创建；完成后手动刷新。");renderSlots();}
    }
    private void proposeSlot(WorldSlotGate.Action action,int slot){
        if(!liveLauncher())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("等待原生漫游或测试清理");return;}
        WorldSlotGate.Proposal proposal=slotGate.propose(action,slot);if(proposal==null)return;
        final boolean copy=action==WorldSlotGate.Action.DUPLICATE;
        final boolean finite=slot==FiniteDemoContract.SLOT;
        new AlertDialog.Builder(this).setTitle(finite?"新建有限合成演示？":(copy?"复制已保存原始世界至 ":"新建独立世界 ")+slot+"？")
            .setMessage((finite?"一次性创建独立原创配对世界，初始 4 板岩、0 琥珀瓦。合成消耗 2 板岩得 1 琥珀瓦；库存不会自动补充，销毁无掉落。不是完整生存。":copy?"再次读取并严格检查已提交的原始 VXL1（不含尚未保存编辑），将受支持的原创方块复制到该空槽。原始存档不会改动。":
                "使用独立种子生成原创有限世界，保存到该空槽。")+"\n\n不会覆盖任何已有槽位，不会自动进入世界或安装模组。")
            .setNegativeButton("取消",null).setPositiveButton(copy?"确认复制":"确认新建",(d,w)->createSlot(proposal)).show();
    }
    private void createSlot(WorldSlotGate.Proposal proposal){
        if(!liveLauncher())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("等待原生漫游或测试清理");return;}
        WorldSlotGate.Token token=slotGate.confirm(proposal);
        if(token==null){toast("槽位信息已变化，请重新检查");return;}
        slotList=null;slotNotice.setText("正在创建独立槽位 "+token.slot+"…");renderSlots();
        boolean started=((VoxelApplication)getApplication()).createTypedWorld(token.slot,token.action==WorldSlotGate.Action.DUPLICATE,status->{
            boolean current=slotGate.finishMutation(token);
            if(!liveLauncher())return;
            if(current)new AlertDialog.Builder(this).setTitle(status==WorldSlotContract.OK?"创建已确认":"创建未确认")
                .setMessage(status==WorldSlotContract.OK?"独立槽位 "+token.slot+" 已完成原生保存。刷新确认后可打开。原始世界保持不变。":WorldSlotContract.error(status)+"。不会自动覆盖或清理任何候选文件；请查看刷新状态。")
                .setPositiveButton("关闭",null).show();
            refreshSlotList();
        });
        if(!started){slotGate.finishMutation(token);slotNotice.setText("本地槽位操作正在使用；请稍后刷新。");renderSlots();}
    }
    private int dp(int n){return Math.round(getResources().getDisplayMetrics().density*n);}
    private TextView label(String text,float size){TextView t=new TextView(this);t.setText(text);t.setTextSize(size);t.setPadding(0,dp(6),0,dp(6));content.addView(t);return t;}
    private void title(String text,float size){label(text,size).setTypeface(Typeface.DEFAULT,Typeface.BOLD);}
    private Button button(String text){Button b=new Button(this);b.setText(text);b.setAllCaps(false);content.addView(b);return b;}
    private void radio(int id,String text){RadioButton b=new RadioButton(this);b.setId(id);b.setText(text);choices.addView(b);}
    private void toast(String text){Toast.makeText(this,text,Toast.LENGTH_SHORT).show();}
    private void readSavedWorld(){
        if(!resumed||worldReading||isFinishing())return;
        worldReading=true;
        ((VoxelApplication)getApplication()).readCommittedWorld((committed,error)->{
            worldReading=false;
            if(!resumed||isFinishing()||isDestroyed())return;
            if(error!=null){new AlertDialog.Builder(this).setTitle("未导出")
                .setMessage(WorldBackup.explain(error)+" 原存档未修改。").setPositiveButton("关闭",null).show();return;}
            if(committed==null){new AlertDialog.Builder(this).setTitle("没有已提交的本地存档")
                .setMessage("请进入世界并主动保存，或者在世界中直接导出当前场景。此操作不会新建存档。").setPositiveButton("关闭",null).show();return;}
            if(committed.info!=null){
                new AlertDialog.Builder(this).setTitle("导出有效的 VXL1 备份")
                    .setMessage(committed.info.description()+(committed.legacyBackup?"\n读取旧版 AtomicFile 回退存档，未进行迁移。":"")
                        +"\n这是已保存状态，不含未保存编辑或视角。原存档保持不变。所选文档提供方可能同步文件。")
                    .setNegativeButton("取消",null).setPositiveButton("选择保存位置",(d,w)->exportWorld(committed.bytes,true)).show();
            }else{
                new AlertDialog.Builder(this).setTitle("原存档校验未通过")
                    .setMessage(WorldBackup.explain(committed.invalidCode)+" 原文件尚未改动。可以仅备份其原始 "+committed.bytes.length
                        +" 字节用于恢复研究；此文件不是已验证可用的 VXL1。所选文档提供方可能同步文件。")
                    .setNegativeButton("取消",null).setPositiveButton("导出原始损坏数据",(d,w)->exportWorld(committed.bytes,false)).show();
            }
        });
    }
    private void exportWorld(byte[] bytes,boolean valid){
        if(!resumed||isFinishing())return;
        try{
            pendingWorld=bytes;pendingWorldValid=valid;
            Intent choose=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/octet-stream")
                .putExtra(Intent.EXTRA_TITLE,valid?"opencore-saved-world.vxl":"opencore-corrupt-save-raw.bin");
            startActivityForResult(choose,EXPORT_WORLD);
        }catch(RuntimeException error){pendingWorld=null;toast("无法打开保存位置");}
    }
    private void chooseInspection(){
        if(!resumed||worldReading||isFinishing())return;
        try{
            Intent choose=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*");
            startActivityForResult(choose,INSPECT_WORLD);
        }catch(RuntimeException error){toast("无法打开文件选择器");}
    }
    private void showPendingInspection(){
        if(!resumed||isDestroyed()||isFinishing()||pendingInspection==null)return;
        String text=pendingInspection;pendingInspection=null;
        new AlertDialog.Builder(this).setTitle("VXL1 备份检查")
            .setMessage(text+"\n\n只检查，不恢复、不读取进游戏、不替换现有存档。")
            .setPositiveButton("关闭",null).show();
    }
    private void launchAtisInspection(){
        if(!liveLauncher()||!hasWindowFocus()||StreamingPreviewLaunch.GATE.busy()){
            toast("请先返回并清理当前原生会话。");return;
        }
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token)){toast("等待本地槽位检查完成");return;}
        renderSlots();
        if(!AtisInspectionActivity.open(this)){slotGate.launchFailed(token);renderSlots();toast("无法打开只读 ATIS 检查");}
    }
    private void chooseTypedInspection(){
        if(!resumed||isFinishing()||typedReading||typedPickerPending)return;
        try{
            typedPickerPending=true;
            Intent choose=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            startActivityForResult(choose,INSPECT_TYPED);
        }catch(RuntimeException error){typedPickerPending=false;toast("无法打开文件选择器");}
    }
    private void showPendingTypedInspection(){
        if(!resumed||isDestroyed()||isFinishing()||pendingTypedInspection==null)return;
        TypedSectionInspector.Result result=pendingTypedInspection;pendingTypedInspection=null;
        ScrollView scroll=new ScrollView(this);
        TextView report=new TextView(this);
        String previewNote=result.canPreview()
            ? "\n\n可在独立原生 GLES3 查看器中预览已支持网格（原创纯色，不是 Minecraft 纹理）。"+
                (result.knownFaces()==0?"已知面为 0，预览应为空场景；未知边界不生成面。":"")
            : "\n\n当前结果不提供几何预览。";
        report.setText(result.text+previewNote+"\n\n本地只读检查；用户选中的文档提供方可能需要自己的同步机制。应用不自动上传。");
        report.setTextIsSelectable(true);report.setPadding(dp(16),dp(8),dp(16),dp(8));scroll.addView(report);
        AlertDialog.Builder builder=new AlertDialog.Builder(this).setTitle("MCSR v1 类型化区块检查").setView(scroll)
            .setNegativeButton("关闭",null);
        if(result.canPreview())builder.setPositiveButton("预览已支持区块",(d,w)->openTypedViewer(result));
        AlertDialog dialog=builder.create();
        dialog.setOnDismissListener(d->result.discardPreview());
        dialog.show();
    }
    private void openTypedViewer(TypedSectionInspector.Result result){
        if(!resumed||isFinishing()||isDestroyed())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("等待原生漫游或测试清理");return;}
        TypedPreviewHandoff.Payload payload=result.takePreview();
        if(!TypedPreviewHandoff.offer(payload)){toast("预览已失效或已有查看器，请重新选择区块。");return;}
        try{startActivity(new Intent(this,TypedSectionViewerActivity.class));}
        catch(RuntimeException error){TypedPreviewHandoff.cancelPending(payload);toast("无法打开独立区块查看器");}
    }
    private void chooseNativeMod(boolean exportSample){
        if(!resumed||isFinishing()||nativeModReading||nativeModPicker!=0)return;
        if(((VoxelApplication)getApplication()).nativeModDocumentBusy()){
            toast("已有声明文档操作，请完成后再试。");return;
        }
        int request=exportSample?EXPORT_NMOD_SAMPLE:INSPECT_NMOD;
        try{
            nativeModPicker=request;
            Intent choose=new Intent(exportSample?Intent.ACTION_CREATE_DOCUMENT:Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType(exportSample?"application/octet-stream":"*/*");
            if(exportSample)choose.putExtra(Intent.EXTRA_TITLE,"native-demo.nmod");
            startActivityForResult(choose,request);
        }catch(RuntimeException unavailable){nativeModPicker=0;toast("无法打开文件选择器");}
    }
    private void showPendingModInspection(){
        if(!resumed||isDestroyed()||isFinishing()||pendingModInspection==null)return;
        String detail=pendingModInspection;pendingModInspection=null;
        ScrollView scroll=new ScrollView(this);
        TextView text=new TextView(this);
        text.setText(detail+"\n\n仅检查用户选中的本地声明，不运行或安装，不自动上传。所选文档提供方可能自行同步。");
        text.setTextIsSelectable(true);text.setPadding(dp(16),dp(8),dp(16),dp(8));scroll.addView(text);
        new AlertDialog.Builder(this).setTitle("NMOD1 原创模组声明检查").setView(scroll).setPositiveButton("关闭",null).show();
    }

    private void showExitReport(){
        if(!resumed||isFinishing())return;
        VoxelApplication app=(VoxelApplication)getApplication();
        app.requestLatest((report,failed)->{
            if(!resumed||isFinishing()||isDestroyed())return;
            final String scope="\n\n仅是先前前台标记未清理的本地诊断，证据不足不推断为崩溃；没有记录不等于从未崩溃。仅最近一条、7 天，无自动上传。";
            AlertDialog.Builder dialog=new AlertDialog.Builder(this).setTitle("本地退出诊断");
            if(report==null){dialog.setMessage((failed?"本地记录无法读取。":"暂无可用记录。")+scope).setPositiveButton("关闭",null).show();return;}
            dialog.setMessage(report.reason.label+(report.reason.matched?"\n已匹配 Android 进程退出记录。":"\n仅前台标记，原因未确认。")+scope)
                .setNegativeButton("关闭",null)
                .setNeutralButton("清除",(d,w)->new AlertDialog.Builder(this).setTitle("清除本地退出诊断？")
                    .setMessage("不删除体素世界或存档。").setNegativeButton("取消",null)
                    .setPositiveButton("清除",(x,y)->app.clearLatest(ok->{if(!isDestroyed())toast(ok?"已清除":"清除未确认");})).show())
                .setPositiveButton("导出 JSON",(d,w)->{
                    try{
                        pendingExit=report.json();
                        Intent choose=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                            .setType("application/json").putExtra(Intent.EXTRA_TITLE,"opencore-voxel-exit.json");
                        startActivityForResult(choose,EXPORT_EXIT);
                    }catch(RuntimeException error){pendingExit="";toast("无法打开文件选择器");}
                }).show();
        });
    }
    @Override protected void onActivityResult(int request,int result,Intent data){
        super.onActivityResult(request,result,data);
        if(request==IMPORT_BENCHMARK){
            BenchmarkImportGate.Ticket t=benchmarkPicker;benchmarkPicker=null;
            if(result!=RESULT_OK||data==null||data.getData()==null){benchmarkGate.cancelPicker(t);benchmarkNotice="测试方案未选择";refreshBenchmark();return;}
            if(!benchmarkGate.beginRead(t)){toast("测试方案选择已失效");return;}
            benchmarkNotice="正在有界读取并校验本地方案…";refreshBenchmark();
            benchmarkReadCallback=plan->{
                if(isFinishing()||isDestroyed()||!benchmarkGate.finishRead(t,plan))return;
                benchmarkReadCallback=null;
                benchmarkNotice=plan==null?"方案读取或校验未通过；仅接受本版本有界 JSON 数据":"已校验方案";
                if(resumed)refreshBenchmark();
            };
            boolean started=BenchmarkPlanDocuments.read(this,data.getData(),BenchmarkPlanDocuments.installed(this),benchmarkReadCallback);
            if(!started){benchmarkReadCallback=null;benchmarkGate.finishRead(t,null);benchmarkNotice="无法开始方案读取";refreshBenchmark();}
            return;
        }
        if(request==INSPECT_NMOD||request==EXPORT_NMOD_SAMPLE){
            final boolean matched=nativeModPicker==request;
            if(matched)nativeModPicker=0;
            if(result!=RESULT_OK||data==null||data.getData()==null)return;
            if(!matched){toast("文件选择已失效，请重试");return;}
            nativeModReading=true;
            VoxelApplication app=(VoxelApplication)getApplication();
            boolean started;
            if(request==INSPECT_NMOD){
                started=app.inspectNativeModDocument(data.getData(),text->{
                    nativeModReading=false;
                    if(isDestroyed()||isFinishing())return;
                    pendingModInspection=text;showPendingModInspection();
                });
            }else started=app.exportNativeModSample(data.getData(),okay->{
                nativeModReading=false;
                if(!isDestroyed()&&!isFinishing())toast(okay?"原创示例已写入所选文档；未安装":"示例写入未确认");
            });
            if(!started){nativeModReading=false;toast("已有声明文档操作，请完成后重试。");}
            return;
        }
        if(request==INSPECT_TYPED){
            boolean matched=typedPickerPending;typedPickerPending=false;
            if(result!=RESULT_OK||data==null||data.getData()==null)return;
            if(!matched){toast("文件选择已失效，请重新检查");return;}
            typedReading=true;
            boolean started=((VoxelApplication)getApplication()).inspectTypedSectionDocument(data.getData(),resultData->{
                typedReading=false;
                if(isDestroyed()||isFinishing()){resultData.discardPreview();return;}
                if(pendingTypedInspection!=null)pendingTypedInspection.discardPreview();
                pendingTypedInspection=resultData;showPendingTypedInspection();
            });
            if(!started){typedReading=false;toast("已有类型化检查正在进行，请完成后再试。");}
            return;
        }
        if(request==EXPORT_WORLD){
            byte[] bytes=pendingWorld;boolean valid=pendingWorldValid;pendingWorld=null;
            if(result!=RESULT_OK||data==null||data.getData()==null)return;
            if(bytes==null){toast("备份已失效，请重试");return;}
            ((VoxelApplication)getApplication()).exportWorldDocument(data.getData(),bytes,valid,ok->{
                if(!isDestroyed())toast(ok?"已写入所选文档；原存档不变":"备份写入未确认；原存档不变");
            });return;
        }
        if(request==INSPECT_WORLD){
            if(result!=RESULT_OK||data==null||data.getData()==null)return;
            worldReading=true;
            ((VoxelApplication)getApplication()).inspectWorldDocument(data.getData(),(info,error)->{
                worldReading=false;if(isDestroyed()||isFinishing())return;
                pendingInspection=error==null&&info!=null?info.description():WorldBackup.explain(error==null?"read":error);
                showPendingInspection();
            });return;
        }
        if(request!=EXPORT_EXIT)return;
        String json=pendingExit;pendingExit="";
        if(result!=RESULT_OK||data==null||data.getData()==null)return;
        if(json.isEmpty()){toast("报告已失效，请重试");return;}
        ((VoxelApplication)getApplication()).exportLatest(data.getData(),json,ok->{if(!isDestroyed())toast(ok?"已手动导出 JSON":"导出失败");});
    }
}
