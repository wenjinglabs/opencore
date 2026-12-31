    // One user-explicit bounded local diagnostic window, tied to a single
    // current interactive token. No Android objects, timer, JNI, or route work.
    private static final int DIAGNOSTIC_SWAPS=6,DIAGNOSTIC_OPS=128;
    private static final long DIAGNOSTIC_LIMIT=10_000_000_000L;
    private final class Diagnostics {
        final Interactive run;final Scene3DOwnerRoutePort<S> p;final OwnerToken o;final Object scope=new Object();
        final java.util.function.LongSupplier wall;final long start;long last;OwnedRouteDiagnostics<S> observer;String report;
        Diagnostics(Interactive run,java.util.function.LongSupplier wall,long now){this.run=run;p=port;o=owner;this.wall=wall;start=last=now;}
    }
    private Diagnostics diagnostics;private Completion diagnosticsWarmup;
    private String diagnosticsNotice="未启用本地诊断。";
    private boolean diagnosticCurrent(Diagnostics d){
        Scene3DPresentInfo b=route.authoritative();return d!=null&&d.run==interactive&&d.p==port&&d.o==owner&&d.p.diagnosticsCurrent()&&
            exactInteractive(d.run)&&b!=null&&!b.pending()&&b.fault()==0;
    }
    private boolean diagnosticTime(Diagnostics d){
        try{long now=d.wall.getAsLong();if(now<d.last||now<0||now-d.start>=DIAGNOSTIC_LIMIT)return false;d.last=now;return true;}
        catch(RuntimeException|LinkageError error){return false;}
    }
    private void releaseDiagnosticObserver(Diagnostics d){
        if(d.observer!=null){d.p.revokeDiagnosticsVisit(d.scope);d.p.clearDiagnostics(d.observer,d.scope);d.observer=null;}
    }
    private void discardDiagnostics(String reason){
        Diagnostics d=diagnostics;diagnostics=null;
        if(d!=null){releaseDiagnosticObserver(d);d.report=null;diagnosticsNotice=reason;}
    }
    private void leaveDiagnostics(){discardDiagnostics("本地诊断已停止；报告已清除。");diagnosticsWarmup=null;}
    boolean canArmDiagnostics(Visit v){
        ui();return diagnostics==null&&interactive!=null&&interactive.visit==v&&exactInteractive(interactive)&&quiet(v)&&currentAccepted(v)&&
            diagnosticsWarmup!=null&&diagnosticsWarmup.status==0&&diagnosticsWarmup.snapshot==route.authoritative();
    }
    private boolean refuseDiagnosticsArm(Visit v){
        if(current(v)&&diagnostics==null)diagnosticsNotice="当前不是已核验的空闲提交边界；正常漫游后再明确开始。";return false;
    }
    boolean armDiagnostics(Visit v,java.util.function.LongSupplier wall,OwnedEglPerfWindow.Clock clock){
        ui();if(wall==null||clock==null||!canArmDiagnostics(v))return refuseDiagnosticsArm(v);
        long now;try{now=wall.getAsLong();}catch(RuntimeException|LinkageError error){return refuseDiagnosticsArm(v);}
        if(now<0||now>Long.MAX_VALUE-DIAGNOSTIC_LIMIT)return refuseDiagnosticsArm(v);
        Diagnostics d=new Diagnostics(interactive,wall,now);
        d.observer=d.p.armDiagnostics(d.o,d.scope,diagnosticsWarmup,
            new OwnedEglPerfWindow.Config(DIAGNOSTIC_SWAPS,DIAGNOSTIC_OPS,DIAGNOSTIC_LIMIT),clock);
        if(d.observer==null)return refuseDiagnosticsArm(v);
        diagnostics=d;diagnosticsNotice="诊断中：最多6次接受提交、128次操作、10秒；继续正常漫游。";return true;
    }
    // Called by the existing ticker status/Activity refresh and exact result.
    // Idle unchanged-visual suppression need not produce swaps. If it does
    // not reach target by deadline, discard without forcing one new frame.
    void diagnosticsTick(Visit v){
        ui();if(!current(v))return;Diagnostics d=diagnostics;if(d==null)return;
        if(!diagnosticCurrent(d)){discardDiagnostics("诊断已失效；没有可复制报告。");return;}
        if(d.report==null&&(!diagnosticTime(d)||d.observer==null||d.observer.rejected())){
            discardDiagnostics("诊断超时或未核验；没有可复制报告。");
        }
    }
    boolean abortDiagnostics(Visit v){ui();if(!current(v))return false;boolean had=diagnostics!=null;leaveDiagnostics();return had;}
    boolean hasDiagnostics(Visit v){ui();diagnosticsTick(v);return current(v)&&diagnostics!=null;}
    String diagnosticsStatus(Visit v){ui();diagnosticsTick(v);return current(v)?diagnosticsNotice:"本地诊断无当前界面。";}
    String diagnosticsReport(Visit v){ui();diagnosticsTick(v);return current(v)&&diagnostics!=null?diagnostics.report:null;}
    private void diagnosticsOnResult(Interactive i,Scene3DOwnerRoutePort<S> p,OwnerToken o,Command c,CommandResult<Scene3DOwnerRoutePort.Reply> result,Completion accepted){
        boolean exact=i!=null&&exactInteractive(i)&&port==p&&owner==o;
        diagnosticsWarmup=exact&&c.action.kind==Kind.PRESENT_DEFAULT&&accepted!=null&&accepted.status==0?accepted:null;
        Diagnostics d=diagnostics;if(d==null)return;
        if(!exact||d.run!=i||d.p!=p||d.o!=o||!diagnosticCurrent(d)||accepted==null||accepted.status!=0){discardDiagnostics("诊断操作未获当前有效收据；报告已清除。");return;}
        if(d.report!=null)return; // already sealed historical report in this run
        if(!diagnosticTime(d)||d.observer==null||d.observer.rejected()){discardDiagnostics("诊断超时或未核验；没有可复制报告。");return;}
        if(!d.observer.sealed())return;
        // Existing UI consumed the route receipt immediately above, exactly
        // once. Take the observer's immutable sealed report BEFORE passing
        // the interactive completion that may dispatch another command.
        String sealed=d.observer.takeForUi(d.scope,true,o,c,result,accepted);
        if(sealed==null){discardDiagnostics("诊断最终收据未核验；没有可复制报告。");return;}
        releaseDiagnosticObserver(d);d.report=sealed;diagnosticsNotice="已完成本次历史诊断；可主动查看/复制。不是屏幕FPS。停止漫游后清除。";
    }
