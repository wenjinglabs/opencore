#!/usr/bin/env python3
"""Deterministically derive finite fixed-sample manual UI from pinned prior
manual layout. Restored after reset, not prior uncommitted bytes."""
from pathlib import Path
import hashlib,sys
r=Path(__file__).resolve().parent;prior=r.parent/"multi-y-editable-manual-android/src/io/opencore/voxelpreview"
out=Path(sys.argv[1]);out.mkdir(parents=True,exist_ok=True)
pins={"EditableScene3DForm.java":"924d1b17c6704ad4b28a0fd5178e62266c475e707f0cad5acf9cca7c14ca4fc7","EditableScene3DManualIntent.java":"9ce0e038e17680ecba223e88c21fcc3d9eedc6f54915256ac615039abeb0c903","EditableScene3DManualActivity.java":"22f4c59516c5b837f7491c88006a5704b62d9d164d9f243f7a94a341a3bc2c63"}
for n,h in pins.items():assert hashlib.sha256((prior/n).read_bytes()).hexdigest()==h,n
for name in ("Form","ManualIntent"):
 s=(prior/("EditableScene3D"+name+".java")).read_text().replace("EditableScene3D","FiniteScene3D").replace("original SWD2","original fixed NWP2 sample")
 (out/("FiniteScene3D"+name+".java")).write_text(s)
s=(prior/"EditableScene3DManualActivity.java").read_text().replace("EditableScene3D","FiniteScene3D").replace("OpenCore-Editable3D-CPU","OpenCore-Finite3D-CPU")
def one(a,b):
 global s
 if s.count(a)!=1:raise ValueError((s.count(a),a[:130]))
 s=s.replace(a,b)
one("Source-only original SWD2 editable multi-Y preview.","Source-only fixed original NWP2 finite multi-Y sample.")
one("private static boolean initializationFault;","private static boolean initializationFault,loopShutdown;")
one('''        if(!resume&&(initializationFault||process!=null&&process.loop.phase()==Phase.QUARANTINED)){
            Toast.makeText(from,"旧原创编辑所有者未完全核验；本进程不接管",Toast.LENGTH_SHORT).show();return false;
        }''','''        releaseParkedIfProof();
        if(!resume&&(initializationFault||process!=null)){
            Toast.makeText(from,"旧有限演示所有者未完全退场；稍后手动核对，不自动接管。",Toast.LENGTH_SHORT).show();return false;
        }''')
one("static boolean canResume(){return ENTRY.canResume();}","static boolean canResume(){return process!=null&&ENTRY.canResume();}")
a=s.index("    private static void releaseParkedIfProof(){")
b=s.index("    private final Handler ui=",a)
s=s[:a]+'''    private static void releaseParkedIfProof(){
        StreamingEntryGate.Entry parked=ENTRY.parked();
        if(parked!=null&&process!=null&&process.cleanNoLease())ENTRY.releaseParked(parked,process);
        // The finite controller binds its session to one exact entry.
        // After verified clean gate release, never reuse old session or
        // create a second worker until old workers have actually retired.
        if(process==null||ENTRY.hasLease()||!process.cleanNoLease())return;
        try{
            if(!loopShutdown){if(!process.loop.shutdownClean(1000)){initializationFault=true;return;}loopShutdown=true;}
            if(processCpu==null){initializationFault=true;return;}
            processCpu.shutdown();
            if(processCpu.isTerminated()){process=null;processCpu=null;loopShutdown=false;}
        }catch(RuntimeException fault){initializationFault=true;}
    }
    private static FiniteScene3DManualSession<Surface> process(Context context,StreamingEntryGate.Entry exact){
        if(Looper.myLooper()!=Looper.getMainLooper()||initializationFault||exact==null)throw new IllegalStateException("main or retained failure");
        if(process!=null){if(!ENTRY.current(exact,process))throw new IllegalStateException("foreign entry");return process;}
        Context app=context.getApplicationContext();if(app==null)throw new IllegalStateException("app context");
        Handler mainHandler=new Handler(Looper.getMainLooper());
        Executor main=work->{if(!mainHandler.post(work))throw new RejectedExecutionException("main closed");};
        AtomicReference<Thread> identity=new AtomicReference<>();
        EglOwnerLoop<Surface> loop=null;
        try{
            ThreadPoolExecutor worker=new ThreadPoolExecutor(1,1,0,TimeUnit.MILLISECONDS,new ArrayBlockingQueue<Runnable>(1),job->{
                Thread t=new Thread(job,"OpenCore-Finite3D-CPU");t.setDaemon(true);
                return identity.compareAndSet(null,t)?t:null;
            },new ThreadPoolExecutor.AbortPolicy());
            processCpu=worker;
            if(!worker.prestartCoreThread()||identity.get()==null)throw new IllegalStateException("worker identity");
            loop=new EglOwnerLoop<>(new AndroidEgl14Backend(),2);
            process=new FiniteScene3DManualSession<>(ENTRY,exact,identity.get(),new FiniteScene3DJniCalls(app),loop,main,worker,FiniteScene3DManualActivity::releaseParkedIfProof);
            return process;
        }catch(RuntimeException|LinkageError fault){
            initializationFault=true;
            // Exact never-bound proof only. No native session was opened.
            if(ENTRY.abandonUnbound(exact)){
                if(loop!=null&&loop.canDispose())loop.shutdownClean(1000);
                if(processCpu!=null)processCpu.shutdown();
            }
            throw fault;
        }
    }

'''+s[b:]
one("scene=process(this);","scene=process(this,entry);")
one("private Object frameScope=new Object();","private Object frameScope;")
one("private Button create,open,connect,disconnect,availability,acquire,refreshFrame,remove,place,save,","private Button create,open,connect,disconnect,availability,acquire,refreshFrame,craft,remove,place,save,")
one("private TextView status,report,buffer,profileText,localNotice,modalText;","private TextView status,report,buffer,profileText,localNotice,modalText,stock;")
one("movement=new ArrayList<>(),shifts=new ArrayList<>(),materials=new ArrayList<>();","movement=new ArrayList<>(),shifts=new ArrayList<>();")
one('    private static final String[] MATERIALS={"草绿表层","棕土","灰石","浅砂砾","棕柱","绿冠","琥珀砖"};\n    private static final int[] MATERIAL_COLORS={0xff598e48,0xff79512f,0xff777d86,0xffcdc19b,0xff946537,0xff3c8547,0xffe68d2f};\n','')
one('note(root,"原创三维编辑预览 · 双层 Y",20);','note(root,"原创双层 Y 有限合成演示 · NWP2",20);')
one('note(root,"同一 Rust 原创运行时；固定 18 个热区块和独立 SWD2 存档。不是 Minecraft、Java 模组或完整生存。编辑需手动保存；退出界面保留本进程 CPU，进程被杀会丢失未存编辑。",13);','note(root,"同一 Rust 运行时，18 个热区块；固定原创声明配方、库存与世界配对保存。不是 Minecraft、Java 模组或完整生存。必须手动保存；进程退出可能丢失未存世界和库存编辑。",13);')
one('seed=field(r,"种子（有符号）","-193721",false','seed=field(r,"种子（有符号）","41",false')
one('cx=field(r,"区块 X","-101",false,setupInputs);cy=field(r,"区块 Y","-2",false,setupInputs);cz=field(r,"区块 Z","99",false,setupInputs);','cx=field(r,"区块 X","-1",false,setupInputs);cy=field(r,"区块 Y","-2",false,setupInputs);cz=field(r,"区块 Z","-1",false,setupInputs);')
one('note(setup,"只有设备应用私有的独立原创新存档。创建冲突不覆盖；打开失败不自动创建、恢复备份或改种子。",12);','note(setup,"独立 NWP2 配对存档；只有确认空存档新建才给 8 板岩、0 琥珀瓦。明确打开既有存档不补充。创建冲突不覆盖，失败不自动新建或恢复。",12);')
a=s.index('        section(root,"4 · 原创方块材料");');b=s.index('        section(root,"5 · 有符号区块转换");',a)
s=s[:a]+'''        section(root,"4 · 有限库存与固定配方");
        stock=text("暂无已核验库存。",15);root.addView(stock);
        note(root,"固定配方 native_demo:make_amber_tile：2 板岩 → 1 琥珀瓦。每次明确合成消耗库存；放置仅琥珀瓦，每次扣 1。移除无掉落、无返还，不自动补充。",12);
        r=row();craft=button("明确合成一次",this::craft);add(r,craft);root.addView(r);
        r=row();remove=button("移除瞄准方块（无掉落）",()->edit(1));place=button("放置 1 琥珀瓦",()->edit(2));add(r,remove);add(r,place);root.addView(r);
        note(root,"合成／放置／移除均只在当前完整绘制及实际 EGL 提交收据核验后，明确按一次执行一次。每次会消耗本次收据；必须手动点“刷新画面（一次）”才能获得新的操作授权。不自动渲染、再合成、编辑或保存。",12);
'''+s[b:]
one('note(root,"窗口移动先要已保存干净且无阻塞；显式转换期间旧场景可提交画面但不可编辑。",12);','note(root,"窗口移动先要世界与库存成对已保存、无阻塞；转换期间旧画面可提交但不可合成或编辑。",12);')
one('save=button("明确保存",','save=button("明确保存世界＋库存",')
one('private void cancelIntent(){intent=null;frameScope=new Object();}','''private void cancelIntent(){intent=null;frameScope=null;}
    // Only a deliberate current request may allocate a new sequencing
    // token. Revocation/drain never allocates another token.
    private Object newIntentScope(){if(frameScope==null)frameScope=new Object();return frameScope;}''')
one('private void edit(int action){if(live&&scene.canEdit(visit))action(FiniteScene3DManualSession.Action.edit(action),true,false);else{localNotice.setText("需当前一次明确的绘制及 EGL 接受收据；请先刷新。");refresh();}}','''private void craft(){
        FiniteScene3DInfo b=live?scene.snapshot(visit):null;
        if(b!=null&&b.slate()>=2&&scene.canEdit(visit))action(FiniteScene3DManualSession.Action.craft(),false,false);
        else{localNotice.setText("合成需至少 2 板岩及当前明确提交收据。");refresh();}
    }
    private void edit(int action){
        FiniteScene3DInfo b=live?scene.snapshot(visit):null;
        if(b!=null&&(action==1||action==2&&b.amber()>0)&&scene.canEdit(visit))action(FiniteScene3DManualSession.Action.edit(action),false,false);
        else{localNotice.setText("放置需 1 琥珀瓦；移除无返还。均需当前绘制及提交收据。");refresh();}
    }''')
s=s.replace("FiniteScene3DManualIntent.frame(frameScope,","FiniteScene3DManualIntent.frame(newIntentScope(),").replace("FiniteScene3DManualIntent.stages(frameScope,","FiniteScene3DManualIntent.stages(newIntentScope(),")
one("if(live){frameScope=new Object();scene.foreground(visit,true);","if(live){frameScope=null;scene.foreground(visit,true);")
one("ENTRY.detach(entry,scene.cleanNoLease());","ENTRY.detach(entry,scene);")
one('''                ENTRY.detach(entry,!initializationFault&&process!=null&&process.cleanNoLease());''','''                if(process!=null&&ENTRY.current(entry,process)&&process.detached())ENTRY.detach(entry,process);
                else ENTRY.abandonUnbound(entry);''')
a=s.index("            if(b==null)report.setText");
b=s.index("            setup.setVisibility",a)
s=s[:a]+'''            if(b==null){report.setText(has?"保留原生所有权；当前快照不可核验。":"无已核验 CPU 世界。");stock.setText("暂无已核验库存。");}
            else{
                report.setText(String.format(Locale.ROOT,
                    "上次已核验：seed %d · 中心 (%d,%d,%d) · 局部脚 %.2f %.2f %.2f\\n场景 r%d · 配对版本 %d / 已存 %d · 增量版本 %d / 已存 %d · %s%s\\n%s · %s",
                    b.seed(),b.x(),b.y(),b.z(),b.local(0),b.local(1),b.local(2),b.scene(),b.live(),b.saved(),b.deltaRevision(),b.savedDelta(),
                    b.dirty()?"未保存":"干净",b.blocked()!=0?" / 配对存档受阻":"",b.pending()?"待转换 "+b.staged()+"/"+b.total():"无待转换",scene.canEdit(visit)?"当前明确提交收据可操作":"当前无新操作收据"));
                stock.setText(String.format(Locale.ROOT,"原生上次核验：板岩 %d · 琥珀瓦 %d · 库存修订 %d",b.slate(),b.amber(),b.inventoryRevision()));
            }
'''+s[b:]
one('''            for(int i=0;i<materials.size();i++){Button x=materials.get(i);x.setText((b!=null&&b.material()==i+1?"✓ ":"")+MATERIALS[i]);enabled(x,ordinary&&b!=null&&b.route()&&scene.can(visit,Kind.SELECT));}
            enabled(remove,ordinary&&scene.canEdit(visit));enabled(place,ordinary&&scene.canEdit(visit));''','''            boolean editReady=ordinary&&b!=null&&scene.canEdit(visit);
            enabled(craft,editReady&&b.slate()>=2);enabled(remove,editReady);enabled(place,editReady&&b.amber()>0);''')
one('String detail=" 当前编辑版本 "+m.live+"／已存 "+m.saved+"。";','String detail=" 当前世界＋库存配对版本 "+m.live+"／已存 "+m.saved+"。";')
one('丢弃未保存或受阻的内存编辑：确认会释放内存 CPU 所有权，未存编辑不能恢复。','丢弃未保存或受阻的配对内存：确认释放 CPU 所有权；未存世界和库存编辑不能恢复。')
# Scheduler cancellation must not precede actual holder drain.
one("destroyed=true;live=false;cancelIntent();visibleModal=null;ui.removeCallbacks(poll);pollPosted=false;","destroyed=true;live=false;cancelIntent();visibleModal=null;")
one("}finally{super.onDestroy();}","}finally{try{ui.removeCallbacks(poll);}finally{pollPosted=false;super.onDestroy();}}")
# All lifecycle cancellation before actual holder barrier is nonallocating.
assert "new Object()" not in s[s.index("private void cancelIntent()"):s.index("// Only a deliberate")]
assert "Kind.SELECT" not in s and ".select(id)" not in s
(out/"FiniteScene3DManualActivity.java").write_text(s)
