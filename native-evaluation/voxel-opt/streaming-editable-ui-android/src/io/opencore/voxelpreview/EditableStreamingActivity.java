package io.opencore.voxelpreview;

import android.app.Activity;
import android.content.Context;
import android.graphics.Color;
import android.opengl.GLSurfaceView;
import android.os.Bundle;
import android.os.SystemClock;
import android.text.InputType;
import android.view.Choreographer;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.*;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;
import static io.opencore.voxelpreview.EditableNativeContract.*;

/** Separate original app-private editable demo. All game operations native; never imports MC saves. */
public final class EditableStreamingActivity extends Activity {
    static native long nativeEditableOpen(Context context,boolean create,int x,int z);
    static native int nativeEditableRendererCreate(long s,long g);
    static native int nativeEditableFrame(long s,long g,float dt,float x,float z,float yaw,float pitch,boolean jump,int w,int h);
    static native int nativeEditableSelect(long s,long g,int material);
    static native int nativeEditableEdit(long s,long g,long rev,long op,long window,int action);
    static native int nativeEditableMove(long s,long g,long rev,long op,long window,int x,int z,int mode);
    static native int nativeEditableSave(long s,long g,long rev,long op,byte[] digest);
    static native int nativeEditableReconcile(long s,long g,long rev,long op);
    static native int nativeEditableDiscardReopen(long s,long g,long rev,long op,boolean confirm,int x,int z);
    static native int nativeEditableRelease(long s,long g);
    static native int nativeEditableContextLost(long s,long g);
    static native int nativeEditableClose(long s,long rev,long op);
    static native long nativeEditablePrepareAbandon(long s,long rev,long op);
    static native int nativeEditableAbandon(long s,long token,boolean confirm);
    static native long[] nativeEditableInfo(long s);
    static Api api(Context app){return new Api(){
        public long open(boolean c,int x,int z){return nativeEditableOpen(app,c,x,z);}
        public int create(long s,long g){return nativeEditableRendererCreate(s,g);}
        public int frame(long s,long g,float dt,float x,float z,float yaw,float pitch,boolean j,int w,int h){return nativeEditableFrame(s,g,dt,x,z,yaw,pitch,j,w,h);}
        public int select(long s,long g,int m){return nativeEditableSelect(s,g,m);}
        public int edit(long s,long g,long r,long o,long w,int a){return nativeEditableEdit(s,g,r,o,w,a);}
        public int move(long s,long g,long r,long o,long w,int x,int z,int m){return nativeEditableMove(s,g,r,o,w,x,z,m);}
        public int save(long s,long g,long r,long o,byte[] d){return nativeEditableSave(s,g,r,o,d);}
        public int reconcile(long s,long g,long r,long o){return nativeEditableReconcile(s,g,r,o);}
        public int discard(long s,long g,long r,long o,boolean c,int x,int z){return nativeEditableDiscardReopen(s,g,r,o,c,x,z);}
        public int release(long s,long g){return nativeEditableRelease(s,g);}
        public int contextLost(long s,long g){return nativeEditableContextLost(s,g);}
        public int close(long s,long r,long o){return nativeEditableClose(s,r,o);}
        public long prepareAbandon(long s,long r,long o){return nativeEditablePrepareAbandon(s,r,o);}
        public int abandon(long s,long t,boolean c){return nativeEditableAbandon(s,t,c);}
        public long[] info(long s){return nativeEditableInfo(s);}
    };}
    private static final String[] MATERIALS={"草地","泥土","石材","沙色","木材","叶片","琥珀瓦"};
    private final StreamingInput input=new StreamingInput();
    private final java.util.concurrent.atomic.AtomicBoolean jumpPulse=new java.util.concurrent.atomic.AtomicBoolean();
    private final CallbackPacer pacer=new CallbackPacer();
    private final Choreographer.FrameCallback pacingFrame=this::pace;
    private EditableLaunch.Lease lease;private EditableRoute route;private WalkView view;private Scene renderer;private FrameLayout sceneRoot;
    private volatile boolean resumed,destroyed,surfaceRunning;
    private boolean opened,opening,parking,closeRequested,detached,manualPaused,operation,pacingActive,pacingPosted,rendererInstalled,teardownPending;
    private boolean releaseQueued;private int pacingTarget,renderMode=-1;
    private TextView status,summary,confirmText;private EditText targetX,targetZ;
    private Button save,reconcile,discard,abandon,refresh,recreate,back,confirm,cancel;
    private final java.util.ArrayList<Button> walking=new java.util.ArrayList<>(),edits=new java.util.ArrayList<>(),shifts=new java.util.ArrayList<>();
    private EditableRoute.Consent consent;private EditableRoute.Command consentKind;private int consentX,consentZ;
    private long preparedAbandon;private Info preparedStamp;
    @Override public void onCreate(Bundle saved){
        super.onCreate(saved);lease=EditableLaunch.claim();if(lease==null){waiting("编辑会话未授权或已失效，请回启动器。");return;}
        route=lease.route;pacingTarget=PacingSettings.read(this);pacer.configure(pacingTarget);
        if(route.session()>0){if(route.needsOpenRefresh()){waitingOpenRetry();return;}opened=true;installIfReady();return;}
        opening=true;waiting(lease.create?"正在明确新建独立原创世界…":"正在明确打开已保存原创世界…");
        try{StreamingPreviewLaunch.CPU.execute(()->{
            int r;try{System.loadLibrary("voxelpreview");r=route.openWorker(lease.create,lease.x,lease.z);}catch(RuntimeException|LinkageError unavailable){r=INTERNAL;}
            final int result=r;runOnUiThread(()->{
                opening=false;if(result!=OK){
                    if(route.session()==0)EditableLaunch.finish(lease,true);
                    else if(destroyed){parkAfterDestroy();return;}
                    else if(route.needsOpenRefresh()){waitingOpenRetry();return;}
                    if(!destroyed)waiting(EditableNativeContract.status(result)+"（"+result+"）。没有自动创建、回退或覆盖。若站位被占用，返回后明确选择其他中心。");return;
                }
                opened=true;if(destroyed){parkAfterDestroy();return;}installIfReady();
            });
        });}catch(RuntimeException unavailable){opening=false;EditableLaunch.finish(lease,true);waiting("打开任务未调度，请返回重试。");}
    }
    private int dp(float n){return Math.round(n*getResources().getDisplayMetrics().density);}
    private TextView label(String s,int sp){TextView t=new TextView(this);t.setText(s);t.setTextSize(sp);t.setTextColor(Color.WHITE);return t;}
    private Button button(String s){Button b=new Button(this);b.setAllCaps(false);b.setText(s);b.setTextSize(11);b.setMinHeight(dp(34));b.setMinimumHeight(dp(34));return b;}
    private LinearLayout row(){LinearLayout r=new LinearLayout(this);r.setOrientation(LinearLayout.HORIZONTAL);r.setGravity(Gravity.CENTER);return r;}
    private void waiting(String message){
        LinearLayout p=new LinearLayout(this);p.setOrientation(LinearLayout.VERTICAL);p.setBackgroundColor(0xff202020);p.setPadding(dp(16),dp(16),dp(16),dp(16));
        status=label(message,16);p.addView(status);Button leave=button("返回启动器");leave.setOnClickListener(v->finish());p.addView(leave);setContentView(p);
    }
    private void waitingOpenRetry(){
        waiting("原生返回了实际会话，但首次状态报告未确认。仅可重新读取此会话，不会再次新建/打开。");
        LinearLayout panel=(LinearLayout)((android.view.ViewGroup)findViewById(android.R.id.content)).getChildAt(0);Button retry=button("重新核对打开状态");
        retry.setOnClickListener(v->{
            if(opening||destroyed||!resumed||!route.needsOpenRefresh())return;opening=true;retry.setEnabled(false);
            try{StreamingPreviewLaunch.CPU.execute(()->{boolean ok=route.refreshOpen();runOnUiThread(()->{
                opening=false;if(destroyed){parkAfterDestroy();return;}
                if(ok){opened=true;installIfReady();}else{retry.setEnabled(route.needsOpenRefresh());notice("仍未确认实际会话；不自动重试或覆盖。");}
            });});}catch(RuntimeException unavailable){opening=false;retry.setEnabled(true);notice("核对未调度。");}
        });panel.addView(retry);
    }
    private void installIfReady(){
        if(!opened||destroyed||!resumed||sceneRoot!=null||route==null)return;
        FrameLayout root=new FrameLayout(this);sceneRoot=root;root.setBackgroundColor(Color.BLACK);root.setMotionEventSplittingEnabled(true);
        root.setOnApplyWindowInsetsListener((v,insets)->{
            if(android.os.Build.VERSION.SDK_INT>=30){android.graphics.Insets s=insets.getInsets(android.view.WindowInsets.Type.systemBars()|android.view.WindowInsets.Type.displayCutout());v.setPadding(s.left,s.top,s.right,s.bottom);}
            else v.setPadding(insets.getSystemWindowInsetLeft(),insets.getSystemWindowInsetTop(),insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());return insets;
        });
        try{
            route.foreground(hasWindowFocus());
            TextView cross=label("+",24);cross.setGravity(Gravity.CENTER);FrameLayout.LayoutParams crossPos=new FrameLayout.LayoutParams(dp(40),dp(40),Gravity.CENTER);root.addView(cross,crossPos);
            LinearLayout top=new LinearLayout(this);top.setOrientation(LinearLayout.VERTICAL);top.setPadding(dp(6),dp(3),dp(6),dp(3));top.setBackgroundColor(0xb0000000);
            top.addView(label("原创可编辑区块 · 单独本地世界（非 Minecraft）",14));status=label("等待新绘制确认",12);summary=label("原生状态未确认",12);top.addView(status);top.addView(summary);
            top.addView(label("未知/不支持为阻挡；有界 3×3 一层。主动保存，不自动覆盖。",11));root.addView(top,new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.LEFT));
            LinearLayout dpad=new LinearLayout(this);dpad.setOrientation(LinearLayout.VERTICAL);dpad.setGravity(Gravity.CENTER_HORIZONTAL);
            dpad.addView(hold("前",StreamingInput.FORWARD));LinearLayout pair=row();pair.addView(hold("左",StreamingInput.LEFT));pair.addView(hold("右",StreamingInput.RIGHT));dpad.addView(pair);dpad.addView(hold("后",StreamingInput.BACK));
            Button jump=button("跳跃");walking.add(jump);jump.setOnClickListener(v->{if(canWalk())jumpPulse.set(true);});dpad.addView(jump);root.addView(dpad,new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.LEFT));
            ScrollView sc=new ScrollView(this);sc.setBackgroundColor(0xb0000000);LinearLayout right=new LinearLayout(this);right.setOrientation(LinearLayout.VERTICAL);right.setPadding(dp(4),dp(4),dp(4),dp(4));sc.addView(right);
            LinearLayout two=row();Button remove=cmdButton("移除",EditableRoute.Command.EDIT,REMOVE,edits),place=cmdButton("放置",EditableRoute.Command.EDIT,PLACE,edits);two.addView(remove);two.addView(place);right.addView(two);
            for(int i=0;i<MATERIALS.length;i+=2){LinearLayout m=row();for(int j=i;j<Math.min(i+2,MATERIALS.length);j++)m.addView(cmdButton(MATERIALS[j],EditableRoute.Command.SELECT,j+1,edits));right.addView(m);}
            LinearLayout wz=row();wz.addView(shift("西",-1,0));wz.addView(shift("东",1,0));right.addView(wz);
            wz=row();wz.addView(shift("北",0,-1));wz.addView(shift("南",0,1));right.addView(wz);
            right.addView(label("明确中心 X / Z",11));targetX=number();targetZ=number();LinearLayout coords=row();coords.addView(targetX,new LinearLayout.LayoutParams(dp(90),-2));coords.addView(targetZ,new LinearLayout.LayoutParams(dp(90),-2));right.addView(coords);
            Button teleport=button("传送所选中心");shifts.add(teleport);teleport.setOnClickListener(v->{int[] c=centerInput();if(c!=null)request(EditableRoute.Command.MOVE,TELEPORT,c[0],c[1],null);});right.addView(teleport);
            save=button("保存");save.setOnClickListener(v->request(EditableRoute.Command.SAVE,0,0,0,null));right.addView(save);
            reconcile=button("核对保存状态");reconcile.setOnClickListener(v->request(EditableRoute.Command.RECONCILE,0,0,0,null));right.addView(reconcile);
            discard=button("放弃修改 / 重开主档");discard.setOnClickListener(v->{int[] c=centerInput();if(c!=null)proposeConsent(EditableRoute.Command.DISCARD,c[0],c[1]);});right.addView(discard);
            abandon=button("退出未解决会话");abandon.setOnClickListener(v->{Info a=route.info();if(a!=null)proposeConsent(EditableRoute.Command.PREPARE_ABANDON,a.x,a.z);});right.addView(abandon);
            confirmText=label("",11);right.addView(confirmText);LinearLayout conf=row();confirm=button("确认");cancel=button("取消");confirm.setOnClickListener(v->confirmConsent());cancel.setOnClickListener(v->clearConsent());conf.addView(confirm);conf.addView(cancel);right.addView(conf);
            refresh=button("重新核对原生状态");refresh.setOnClickListener(v->refreshAuthority());right.addView(refresh);
            recreate=button("停用画面 / 恢复画面");recreate.setOnClickListener(v->toggleSurface());right.addView(recreate);
            back=button("返回（需已保存）");back.setOnClickListener(v->requestReturn());right.addView(back);
            root.addView(sc,new FrameLayout.LayoutParams(dp(220),-1,Gravity.RIGHT));setContentView(root);root.requestApplyInsets();
            Info a=route.info();if(a!=null){targetX.setText(Integer.toString(a.x));targetZ.setText(Integer.toString(a.z));}
            if(route.uncertain()||route.authorityFault()){manualPaused=true;notice("原生状态未确认；先重新核对，不会自动重开。");}
            else resumeScene();
            refreshUi();updatePacing();
        }catch(RuntimeException|LinkageError unavailable){waiting("画面初始化未确认。未自动保存或丢弃；可返回并继续同一会话。");}
    }
    private EditText number(){EditText e=new EditText(this);e.setTextSize(11);e.setSingleLine(true);e.setInputType(InputType.TYPE_CLASS_NUMBER|InputType.TYPE_NUMBER_FLAG_SIGNED);return e;}
    private int[] centerInput(){try{int x=Integer.parseInt(targetX.getText().toString()),z=Integer.parseInt(targetZ.getText().toString());if(!center(x,z))throw new NumberFormatException();return new int[]{x,z};}catch(Exception e){notice("中心须为 ±1874999 内有符号整数。");return null;}}
    private Button cmdButton(String text,EditableRoute.Command command,int value,java.util.ArrayList<Button> group){Button b=button(text);group.add(b);b.setOnClickListener(v->request(command,value,0,0,null));return b;}
    private Button shift(String s,int dx,int dz){Button b=button(s);shifts.add(b);b.setOnClickListener(v->{Info a=route.info();if(a!=null)request(EditableRoute.Command.MOVE,KEEP_POSE,a.x+dx,a.z+dz,null);});return b;}
    private Button hold(String s,int bit){Button b=button(s);walking.add(b);b.setOnTouchListener((v,e)->{
        if(e.getActionMasked()==MotionEvent.ACTION_DOWN){if(canWalk()){input.hold(bit,true);v.setPressed(true);}return true;}
        if(e.getActionMasked()==MotionEvent.ACTION_UP||e.getActionMasked()==MotionEvent.ACTION_CANCEL){input.hold(bit,false);v.setPressed(false);return true;}return true;
    });return b;}
    private boolean live(){return resumed&&!destroyed&&!isFinishing()&&hasWindowFocus()&&route!=null&&!parking&&!closeRequested;}
    private boolean noPrompt(){return consent==null&&preparedAbandon==0;}
    private boolean canWalk(){return live()&&noPrompt()&&!operation&&surfaceRunning&&route.canWalk(route.context());}
    private void clearControls(){input.clear();jumpPulse.set(false);}
    private void notice(String s){if(status!=null)status.setText(s);}
    private void refreshUi(){
        if(summary==null||route==null)return;Info a=route.info(),f=route.frameInfo();
        if(a==null||route.authorityFault())summary.setText("原生权威状态未确认，禁止修改或开启其他场景。");
        else summary.setText("区块 ("+a.x+","+a.z+") · 版本 "+a.live+" / 已保存 "+a.saved+(a.dirty?" · 未保存":" · 已保存")+(a.blocked!=0?" · 需核对磁盘":"")+" · 材料 "+MATERIALS[a.selected-1]+(f==null?"":" · 已知面 "+f.knownFaces+" / 暂缓 "+f.deferred));
        boolean ready=live()&&noPrompt()&&!operation,walk=ready&&surfaceRunning&&route.canWalk(route.context());
        for(Button b:walking)b.setEnabled(walk);for(Button b:edits)b.setEnabled(walk&&route.canEdit(route.context()));for(Button b:shifts)b.setEnabled(walk&&route.canShift(route.context()));
        boolean disk=ready&&route.canDisk(route.context());
        save.setEnabled(disk&&a!=null&&a.dirty&&a.blocked==0);
        reconcile.setEnabled(disk&&a!=null&&a.blocked!=0);
        discard.setEnabled(disk&&a!=null);abandon.setEnabled(disk&&a!=null&&a.blocked!=0);
        refresh.setEnabled(live()&&!operation&&route.uncertain());recreate.setEnabled(live()&&!operation&&noPrompt());back.setEnabled(live()&&!operation&&noPrompt());
        confirm.setEnabled(live()&&!operation&&!noPrompt());cancel.setEnabled(live()&&!operation&&!noPrompt());
    }
    private void proposeConsent(EditableRoute.Command kind,int x,int z){
        if(!live()||operation||!noPrompt())return;
        EditableRoute.Consent t=route.consent(kind,x,z);if(t==null){notice("当前状态不能确认此操作。");return;}
        consent=t;consentKind=kind;consentX=x;consentZ=z;clearControls();
        confirmText.setText(kind==EditableRoute.Command.DISCARD?"确认放弃未保存修改并从已核对主档重开 ("+x+","+z+")？不写磁盘、不自动回退。":"先明确核对未解决退出条件；不会删除或改写磁盘。");refreshUi();
    }
    private void clearConsent(){
        consent=null;consentKind=null;preparedAbandon=0;preparedStamp=null;if(route!=null)route.cancelAbandon();if(confirmText!=null)confirmText.setText("");refreshUi();
    }
    private void confirmConsent(){
        if(!live()||operation)return;
        if(preparedAbandon>0){long t=preparedAbandon;Info stamp=preparedStamp;if(!route.confirmAbandon(t,stamp)){clearConsent();notice("退出令牌失效，须重新核对。");return;}
            preparedAbandon=0;preparedStamp=null;confirmText.setText("");closeRequested=true;stopAndPark(false);return;
        }
        if(consent==null)return;EditableRoute.Consent t=consent;EditableRoute.Command k=consentKind;int x=consentX,z=consentZ;consent=null;consentKind=null;confirmText.setText("");request(k,0,x,z,t);
    }
    private void request(EditableRoute.Command command,int value,int x,int z,EditableRoute.Consent t){
        if(!live()||operation||!noPrompt())return;EditableRoute.Context c=route.context();
        EditableRoute.Request r=route.prepare(command,c,value,x,z,t);if(r==null){notice("操作未授权：请确认最新画面或保存状态。");refreshUi();return;}
        clearControls();operation=true;refreshUi();Runnable action=()->{
            EditableRoute.Result result=route.execute(r);runOnUiThread(()->{
                operation=false;if(destroyed)return;
                if(result.visible){
                    if(command==EditableRoute.Command.PREPARE_ABANDON&&result.confirmed&&result.token>0){preparedAbandon=result.token;preparedStamp=route.info();confirmText.setText("磁盘仍未解决。确认放弃内存会话并退出？不会写入、清理或删除任何候选文件。");}
                    else notice(EditableNativeContract.status(result.status)+(result.confirmed?"":"；结果未确认，请重新核对。"));
                }
                refreshUi();updatePacing();if(view!=null&&surfaceRunning)view.requestRender();
            });
        };
        try{if(c!=null&&view!=null&&surfaceRunning)view.queueEvent(action);else StreamingPreviewLaunch.CPU.execute(action);}
        catch(RuntimeException unavailable){route.cancel(r);operation=false;notice("命令未调度；未自动执行。");refreshUi();}
    }
    private void refreshAuthority(){
        if(!live()||operation||!route.uncertain())return;operation=true;refreshUi();Runnable a=()->{boolean ok=route.refreshUnknown();runOnUiThread(()->{operation=false;if(!destroyed){notice(ok?"已重新确认实际原生状态":"仍未确认；不自动重试或覆盖。");refreshUi();updatePacing();}});};
        try{if(surfaceRunning&&view!=null)view.queueEvent(a);else StreamingPreviewLaunch.CPU.execute(a);}catch(RuntimeException unavailable){operation=false;refreshUi();}
    }
    private void requestReturn(){
        if(!live()||operation||!noPrompt())return;
        if(!route.requestClose()){notice("不能退出：先主动保存，或明确放弃并重开；磁盘未解决时先核对。");refreshUi();return;}
        closeRequested=true;stopAndPark(false);
    }
    private void toggleSurface(){
        if(!live()||operation||!noPrompt())return;
        if(surfaceRunning||teardownPending){manualPaused=true;stopAndPark(false);}
        else {manualPaused=false;resumeScene();}
    }
    @Override protected void onResume(){super.onResume();resumed=true;if(route!=null&&opened){
        if(sceneRoot==null)installIfReady();else if(!manualPaused&&!surfaceRunning&&!parking)resumeScene();else route.foreground(hasWindowFocus());refreshUi();
    }}
    @Override public void onWindowFocusChanged(boolean focus){super.onWindowFocusChanged(focus);if(route==null)return;route.foreground(focus&&resumed&&!parking&&!closeRequested);if(!focus){clearControls();clearConsent();}refreshUi();updatePacing();}
    @Override protected void onPause(){resumed=false;if(route!=null&&opened){clearConsent();stopAndPark(false);}super.onPause();}
    @Override protected void onDestroy(){destroyed=true;clearControls();stopPacing();if(route!=null&&opened&&!detached)stopAndPark(true);else if(route!=null&&!opening&&route.session()>0&&!detached)parkAfterDestroy();super.onDestroy();}
    @Override public void onBackPressed(){if(route==null||!opened)finish();else requestReturn();}
    private void parkAfterDestroy(){
        if(detached||lease==null)return;detached=true;EditableLaunch.parking(lease);
        if(route.needsOpenRefresh()){EditableLaunch.parked(lease,true);return;} // no GL ever attempted; retained lease for explicit read retry
        try{StreamingPreviewLaunch.CPU.execute(()->{route.parkWorker();EditableLaunch.parked(lease,true);});}
        catch(RuntimeException unavailable){EditableLaunch.parked(lease,true);}
    }
    private void stopAndPark(boolean detach){
        if(route==null)return;if(route.closed()){detached=true;return;}if(detach)detached=true;clearControls();route.foreground(false);stopPacing();getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        EditableRoute.Context old=route.pause();
        if(view!=null&&rendererInstalled&&(surfaceRunning||teardownPending)){
            surfaceRunning=false;applyMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
            try{if(old!=null&&!releaseQueued){releaseQueued=true;view.queueEvent(()->route.releaseGl(old));}}catch(RuntimeException unavailable){}
            try{
                view.onPause(); // actual returned nonpreserving teardown only
                EditableRoute.Context stopped=route.pause();route.knownStopped(stopped);teardownPending=false;
            }catch(RuntimeException unavailable){teardownPending=true;}
        }
        if(parking)return;parking=true;EditableLaunch.parking(lease);refreshUi();
        try{StreamingPreviewLaunch.CPU.execute(()->{
            boolean ok=closeRequested?route.closeWorker():route.parkWorker();boolean complete=closeRequested&&ok;
            if(complete)EditableLaunch.finish(lease,false);
            runOnUiThread(()->{
                parking=false;releaseQueued=false;EditableLaunch.parked(lease,detached||destroyed);
                if(destroyed)return;
                if(complete){finish();return;}
                if(closeRequested){closeRequested=false;notice("未确认退出；原生会话保留。"+EditableNativeContract.status(route.error()));}
                else notice(ok?"原生画面已停用；内存编辑保留，未自动保存。":"原生上下文未确认清理，禁止新会话。");
                if(resumed){route.foreground(hasWindowFocus());if(ok&&!manualPaused&&!closeRequested&&!route.uncertain()&&!teardownPending)resumeScene();}
                refreshUi();
            });
        });}catch(RuntimeException unavailable){parking=false;EditableLaunch.parked(lease,detached||destroyed);notice("清理未调度，原生会话仍受保护。");refreshUi();}
    }
    private void resumeScene(){
        if(destroyed||!resumed||parking||closeRequested||route==null||sceneRoot==null||surfaceRunning)return;
        if(teardownPending){notice("旧画面停用未确认，请再次明确停用。");return;}
        if(!route.canResumeParked()||route.uncertain()){notice("先重新核对实际原生状态。");refreshUi();return;}
        try{
            route.foreground(hasWindowFocus());route.allowAttach();
            if(view==null){
                view=new WalkView(this);view.setEGLContextClientVersion(3);view.setEGLConfigChooser(8,8,8,8,16,0);view.setPreserveEGLContextOnPause(false);
                renderer=new Scene();view.setRenderer(renderer);rendererInstalled=true;surfaceRunning=true;teardownPending=true;sceneRoot.addView(view,0,new FrameLayout.LayoutParams(-1,-1));
                applyMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
            }else{surfaceRunning=true;teardownPending=true;view.onResume();}
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);updatePacing();view.requestRender();
        }catch(RuntimeException unavailable){notice("恢复画面未确认。");manualPaused=true;if(rendererInstalled){teardownPending=true;stopAndPark(false);}else surfaceRunning=false;}
    }
    private void applyMode(int mode){if(view!=null&&renderMode!=mode){try{view.setRenderMode(mode);renderMode=mode;}catch(RuntimeException unavailable){}}}
    private void updatePacing(){
        boolean active=view!=null&&surfaceRunning&&resumed&&!destroyed&&hasWindowFocus()&&route!=null&&route.canDraw(route.context());
        if(view!=null)applyMode(active&&pacingTarget==0?GLSurfaceView.RENDERMODE_CONTINUOUSLY:GLSurfaceView.RENDERMODE_WHEN_DIRTY);
        if(!active||pacingTarget==0){stopPacing();return;}if(!pacingActive){pacingActive=true;pacer.reset();postPacing();}
    }
    private void postPacing(){if(pacingActive&&!pacingPosted){pacingPosted=true;Choreographer.getInstance().postFrameCallback(pacingFrame);}}
    private void stopPacing(){pacingActive=false;if(pacingPosted){Choreographer.getInstance().removeFrameCallback(pacingFrame);pacingPosted=false;}pacer.reset();}
    private void pace(long t){pacingPosted=false;if(!pacingActive||!resumed||destroyed||!surfaceRunning)return;if(pacer.request(t))view.requestRender();postPacing();}
    private final class WalkView extends GLSurfaceView {
        private int pointer=-1;private float x,y;WalkView(Context c){super(c);setClickable(true);}
        @Override public boolean onTouchEvent(MotionEvent e){switch(e.getActionMasked()){
            case MotionEvent.ACTION_DOWN:pointer=e.getPointerId(0);x=e.getX(0);y=e.getY(0);return true;
            case MotionEvent.ACTION_MOVE:int i=e.findPointerIndex(pointer);if(i>=0){float nx=e.getX(i),ny=e.getY(i);if(canWalk())input.look((nx-x)*.0035f/getResources().getDisplayMetrics().density,(ny-y)*.0035f/getResources().getDisplayMetrics().density);x=nx;y=ny;}return true;
            case MotionEvent.ACTION_POINTER_UP:if(e.getPointerId(e.getActionIndex())==pointer){int n=e.getActionIndex()==0?1:0;if(n<e.getPointerCount()){pointer=e.getPointerId(n);x=e.getX(n);y=e.getY(n);}else pointer=-1;}return true;
            case MotionEvent.ACTION_UP:case MotionEvent.ACTION_CANCEL:pointer=-1;return true;default:return true;
        }}
    }
    private final class Scene implements GLSurfaceView.Renderer {
        private EditableRoute.Context c;private long previous,lastSample;private final float[] v=new float[4];
        @Override public void onSurfaceCreated(GL10 ignored,EGLConfig config){previous=lastSample=0;clearControls();c=route.attachContext();runOnUiThread(()->{if(!destroyed){notice(c!=null&&c.ready?"等待首帧确认":"原生画面未确认；可停用画面进行恢复。");refreshUi();updatePacing();}});}
        @Override public void onSurfaceChanged(GL10 ignored,int w,int h){previous=0;if(c!=null)route.resize(c,w,h);runOnUiThread(()->{if(!destroyed){refreshUi();updatePacing();}});}
        @Override public void onDrawFrame(GL10 ignored){
            if(!surfaceRunning||destroyed||!route.canDraw(c)){previous=0;return;}
            long now=SystemClock.elapsedRealtimeNanos();float dt=previous==0?0f:Math.max(0f,Math.min(.05f,(float)((now-previous)/1e9)));previous=now;
            boolean sample=!c.first||lastSample==0||now-lastSample>=1_000_000_000L;input.consume(v);boolean jump=jumpPulse.getAndSet(false);
            int r=route.frame(c,dt,v[0],v[1],v[2],v[3],jump,sample);
            if(r==OK&&sample){lastSample=now;runOnUiThread(()->{if(!destroyed&&route.context()==c){refreshUi();updatePacing();}});}
            else if(r<0){clearControls();runOnUiThread(()->{if(!destroyed){notice(EditableNativeContract.status(r)+"；旧帧不再有效。");refreshUi();updatePacing();}});}
        }
    }
}
