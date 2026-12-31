package io.opencore.voxelpreview;

import java.util.Arrays;
import static io.opencore.voxelpreview.EditableScene3DInfo.*;

/** Source-only authority/receipt model, no JNI side effects or Android calls.
 * UI, one CPU worker and one exact EGL owner use opaque one-use dispatches.
 * A future trusted adapter performs exactly one native call per authorized
 * dispatch and reads Info224 under the same serialized owner. It must not
 * invoke native calls for null/foreign/stale tokens. A revoked in-flight
 * call can settle authoritative state but never stale UI success.
 */
final class EditableScene3DRoute {
    enum Kind { OPEN,ATTACH,ACQUIRE,CONTROL,SELECT,BEGIN_SHIFT,BEGIN_TELEPORT,STAGE,COMMIT,CANCEL,TELEPORT_CURRENT,DRAW,PRESENT,EDIT,SAVE,RECONCILE,RESET,RETIRE,RELEASE,CONTEXT_LOST,CLOSE,PREPARE_DISCARD,CONFIRM_DISCARD,PREPARE_RECOVERY,CONFIRM_RECOVERY }
    static final class Open {
        final boolean create;final int seed,x,y,z,profile;final float fx,fy,fz;
        Open(boolean create,int seed,int x,int y,int z,float fx,float fy,float fz,int profile){
            if(!center(x,y,z)||!feet(fx,fy,fz)||profile<0||profile>2)throw new IllegalArgumentException("open");
            this.create=create;this.seed=seed;this.x=x;this.y=y;this.z=z;this.fx=fx;this.fy=fy;this.fz=fz;this.profile=profile;
        }
    }
    static final class Surface {
        final Thread owner;final long generation;final int width,height;
        private Surface(Thread owner,long g,int w,int h){this.owner=owner;generation=g;width=w;height=h;}
    }
    static final class Command {
        final Kind kind;final EditableScene3DInfo before;final Open open;
        final long sequence,visit;final Surface surface;final boolean teardown,confirmed;
        final int x,y,z;final float f0,f1,f2,f3,f4;
        private Command(Kind kind,EditableScene3DInfo b,Open open,long seq,long visit,Surface surf,boolean teardown,boolean confirmed,int x,int y,int z,float f0,float f1,float f2,float f3,float f4){
            this.kind=kind;before=b;this.open=open;sequence=seq;this.visit=visit;surface=surf;this.teardown=teardown;this.confirmed=confirmed;
            this.x=x;this.y=y;this.z=z;this.f0=f0;this.f1=f1;this.f2=f2;this.f3=f3;this.f4=f4;
        }
        long generation(){return surface==null?0:surface.generation;}
        long lease(){return before==null?0:before.lease();}
        byte[] exactPriorDigest(){return kind==Kind.SAVE?before.priorDigest():null;}
    }
    static final class Dispatch {
        final Command command;private final EditableScene3DRoute route;private final Thread thread;
        private Dispatch(EditableScene3DRoute r,Command c,Thread t){route=r;command=c;thread=t;}
    }
    static final class Completion {
        private final Command command;final long nativeStatus;final EditableScene3DInfo state;
        private Completion(Command c,long status,EditableScene3DInfo a){command=c;nativeStatus=status;state=a;}
        Kind kind(){return command.kind;}
    }
    static final class Consent {
        private final EditableScene3DRoute owner;private final EditableScene3DInfo before;private final long visit,serial;
        final boolean cleanRecovery;
        private Consent(EditableScene3DRoute owner,EditableScene3DInfo before,long visit,long serial,boolean recovery){this.owner=owner;this.before=before;this.visit=visit;this.serial=serial;cleanRecovery=recovery;}
    }
    private final Thread ui=Thread.currentThread(),cpuWorker;
    private long visit=1,serial=0,lease,generationHigh=0;
    private boolean foreground=false,destroyed=false,quarantined=false,revoked=false,actualDestroyed=false,surfaceClean=false;
    private Surface surface;
    private EditableScene3DInfo state,freshDraw,freshAccepted;
    private Command queued,moveIntent;
    private Dispatch inFlight,unresolved;
    private Long knownStatus;
    private Completion completion;
    private Consent consent;
    EditableScene3DRoute(Thread cpuWorker){if(cpuWorker==null||cpuWorker==ui)throw new IllegalArgumentException("dedicated worker");this.cpuWorker=cpuWorker;}
    private boolean ui(){return Thread.currentThread()==ui;}
    private boolean idle(){return queued==null&&inFlight==null&&unresolved==null;}
    private boolean ready(){return ui()&&!destroyed&&foreground&&!quarantined&&idle();}
    private void revokeView(){freshDraw=freshAccepted=null;completion=null;consent=null;if(queued!=null&&!queued.teardown)queued=null;if(visit==Long.MAX_VALUE){quarantined=true;}else visit++;}
    synchronized void foreground(boolean yes){if(!ui()||destroyed||foreground==yes)return;foreground=yes;revokeView();}
    synchronized void destroy(){if(!ui())return;destroyed=true;foreground=false;revokeView();}
    synchronized EditableScene3DInfo state(){return state;}
    synchronized boolean hasLease(){return lease!=0||unresolved!=null&&unresolved.command.kind==Kind.OPEN;}
    synchronized boolean blockedByUnknown(){return quarantined||unresolved!=null;}
    synchronized boolean canEdit(){return ready()&&state!=null&&surface!=null&&!revoked&&state.generation()==surface.generation&&freshAccepted==state&&state.editMetadataEligible();}
    synchronized Surface reserveSurface(Thread owner,int width,int height){
        if(!ready()||state==null||state.generation()!=0||surface!=null||owner==null||owner==ui||owner==cpuWorker||!size(width,height)||generationHigh==Long.MAX_VALUE||serial==Long.MAX_VALUE||visit==Long.MAX_VALUE)return null;
        generationHigh=Math.max(generationHigh,state.lastGeneration());if(generationHigh==Long.MAX_VALUE)return null;
        surface=new Surface(owner,++generationHigh,width,height);revoked=actualDestroyed=surfaceClean=false;revokeView();return surface;
    }
    /** Must precede holder/owner drain; a timeout is NOT actual destruction. */
    synchronized boolean revokeSurface(Surface exact){
        if(!ui()||exact==null||surface!=exact)return false;
        if(!revoked){revoked=true;revokeView();}return true;
    }
    /** Exact EGL worker may revoke its own route for driver failure or
     * owner-loop retirement. No UI consent, command dispatch or disk authority. */
    synchronized boolean revokeSurfaceFromOwner(Surface exact){
        if(exact==null||surface!=exact||Thread.currentThread()!=exact.owner)return false;
        if(!revoked){revoked=true;revokeView();}return true;
    }
    synchronized boolean cancelQueuedMain(Command c){
        if(!ui()||c==null||queued!=c||c.teardown)return false;
        queued=null;return true;
    }
    synchronized boolean cancelQueuedOwner(Surface exact,Command c){
        if(exact==null||surface!=exact||Thread.currentThread()!=exact.owner||c==null||c.surface!=exact||queued!=c||c.teardown)return false;
        queued=null;return true;
    }
    /** Current exact known-result readback dispatch only; not a native
     * mutation permit. Caller may read Info, never invoke command again. */
    synchronized Dispatch knownReadback(Surface exact){
        if(unresolved==null||knownStatus==null||quarantined||Thread.currentThread()!=unresolved.thread||
                unresolved.command.surface!=exact||exact!=null&&surface!=exact)return null;
        return unresolved;
    }
    synchronized long knownReadbackLease(Dispatch d){
        return d!=null&&unresolved==d&&knownStatus!=null&&Thread.currentThread()==d.thread?lease:0;
    }
    private void clearFullyRetired(){
        if(surfaceClean&&actualDestroyed&&unresolved==null&&!quarantined&&state!=null&&state.generation()==0){
            surface=null;revoked=actualDestroyed=surfaceClean=false;
        }
    }
    /** Known context destruction may exist while actual surface cleanup is
     * unverified. Permit explicit native ContextLost, but retain the old
     * Java surface reservation until separately proved full EGL cleanup. */
    synchronized boolean afterActualContextDestroyed(Surface exact){
        if(exact==null||surface!=exact||Thread.currentThread()!=exact.owner||!revoked||queued!=null||inFlight!=null)return false;
        actualDestroyed=true;freshDraw=freshAccepted=null;return true;
    }
    /** Full actual unbind/context/surface/thread-owner cleanup proof from
     * trusted adapter, never a timeout or a guessed numeric handle. */
    synchronized boolean afterActualTeardown(Surface exact){
        if(!afterActualContextDestroyed(exact))return false;
        surfaceClean=true;clearFullyRetired();return true;
    }
    /** Trusted outer scheduler has exact clean NO_NATIVE drain proof and
     * no native attach reservation. The UI validates that proof before this
     * method. Only the unused Java scope may be cleared. */
    synchronized boolean finishUnusedSurface(Surface exact){
        if(!ui()||exact==null||surface!=exact||!revoked||!idle()||quarantined||
                state==null||state.generation()!=0||state.lastGeneration()>=exact.generation)return false;
        surface=null;revoked=actualDestroyed=surfaceClean=false;return true;
    }
    synchronized boolean scopeCurrent(Surface exact){return exact!=null&&surface==exact;}
    synchronized boolean freshDrawForUi(){return ready()&&freshDraw==state&&state!=null&&state.frontEligible();}
    private Command issue(Kind k,Open open,boolean teardown,boolean confirmed,int x,int y,int z,float f0,float f1,float f2,float f3,float f4,Surface surf){
        if(serial==Long.MAX_VALUE)return null;
        if(!teardown&&!ready())return null;
        if(teardown&&(!idle()||quarantined||surf!=surface||surf==null||!revoked||Thread.currentThread()!=surf.owner))return null;
        freshDraw=freshAccepted=null;completion=null;
        Command c=new Command(k,state,open,++serial,visit,surf,teardown,confirmed,x,y,z,f0,f1,f2,f3,f4);queued=c;return c;
    }
    private Command simple(Kind k,Surface surf){return issue(k,null,false,false,0,0,0,0,0,0,0,0,surf);}
    private boolean gl(){return ready()&&state!=null&&surface!=null&&!revoked&&!actualDestroyed&&state.generation()==surface.generation&&state.fault()!=2;}
    private boolean retired(){return ready()&&state!=null&&state.generation()==0&&surface==null;}
    private boolean disk(){return gl()||retired();}
    synchronized Command open(Open spec){if(spec==null||!ready()||lease!=0||surface!=null||state!=null)return null;return issue(Kind.OPEN,spec,false,false,0,0,0,0,0,0,0,0,null);}
    synchronized Command attach(Surface exact){
        if(!ready()||state==null||state.generation()!=0||surface!=exact||exact==null||revoked||actualDestroyed)return null;
        return simple(Kind.ATTACH,exact);
    }
    synchronized Command acquire(){return gl()&&!state.route()&&state.fault()==0?simple(Kind.ACQUIRE,surface):null;}
    synchronized Command control(int kind,float dt,float strafe,float forward,float yaw,float pitch){
        if(!gl()||state.pending()||!Float.isFinite(dt)||!Float.isFinite(strafe)||!Float.isFinite(forward)||!Float.isFinite(yaw)||!Float.isFinite(pitch)||
                dt<0||dt>.1f||Math.abs(strafe)>1||Math.abs(forward)>1||Math.abs(yaw)>(float)Math.PI||Math.abs(pitch)>(float)Math.PI||
                !(kind==1&&dt==0&&strafe==0&&forward==0||(kind==0||kind==2)&&yaw==0&&pitch==0))return null;
        return issue(Kind.CONTROL,null,false,false,kind,0,0,dt,strafe,forward,yaw,pitch,surface);
    }
    synchronized Command select(int id){return gl()&&!state.pending()&&id>=1&&id<=7?issue(Kind.SELECT,null,false,false,id,0,0,0,0,0,0,0,surface):null;}
    synchronized Command shift(int dx,int dy,int dz){
        if(!gl()||state.pending()||state.dirty()||state.blocked()!=0||Math.abs((long)dx)>1||Math.abs((long)dy)>1||Math.abs((long)dz)>1||dx==0&&dy==0&&dz==0||
                !center((long)state.x()+dx,(long)state.y()+dy,(long)state.z()+dz))return null;
        return issue(Kind.BEGIN_SHIFT,null,false,false,dx,dy,dz,0,0,0,0,0,surface);
    }
    synchronized Command teleport(int x,int y,int z,float fx,float fy,float fz){
        if(!gl()||state.pending()||state.dirty()||state.blocked()!=0||!center(x,y,z)||!feet(fx,fy,fz)||x==state.x()&&y==state.y()&&z==state.z())return null;
        return issue(Kind.BEGIN_TELEPORT,null,false,false,x,y,z,fx,fy,fz,0,0,surface);
    }
    synchronized Command stage(){return gl()&&state.pending()&&moveIntent!=null?simple(Kind.STAGE,surface):null;}
    synchronized Command commit(){return gl()&&state.pending()&&state.staged()==state.total()&&moveIntent!=null?simple(Kind.COMMIT,surface):null;}
    synchronized Command cancelMove(){return disk()&&state.pending()&&moveIntent!=null?simple(Kind.CANCEL,gl()?surface:null):null;}
    synchronized Command teleportCurrent(float x,float y,float z){return gl()&&!state.pending()&&feet(x,y,z)?issue(Kind.TELEPORT_CURRENT,null,false,false,0,0,0,x,y,z,0,0,surface):null;}
    synchronized Command draw(){return gl()&&state.fault()==0?simple(Kind.DRAW,surface):null;}
    synchronized Command present(){return gl()&&freshDraw==state&&state.route()&&state.frontEligible()&&state.fault()==0?simple(Kind.PRESENT,surface):null;}
    synchronized Command edit(int action){return canEdit()&&(action==1||action==2)?issue(Kind.EDIT,null,false,false,action,0,0,0,0,0,0,0,surface):null;}
    synchronized Command save(){return disk()&&!state.pending()&&state.blocked()==0?simple(Kind.SAVE,gl()?surface:null):null;}
    synchronized Command reconcile(){return disk()&&!state.pending()&&state.blocked()!=0?simple(Kind.RECONCILE,gl()?surface:null):null;}
    synchronized Command reset(){return gl()&&state.fault()==1?simple(Kind.RESET,surface):null;}
    synchronized Command close(){return retired()&&!state.pending()&&!state.dirty()&&state.blocked()==0?simple(Kind.CLOSE,null):null;}
    synchronized Command prepareDiscard(){return retired()&&!state.pending()&&(state.dirty()||state.blocked()!=0)?simple(Kind.PREPARE_DISCARD,null):null;}
    synchronized Command prepareRecovery(){return retired()&&!state.pending()&&!state.dirty()&&state.blocked()==0&&state.closeRejection()>0?simple(Kind.PREPARE_RECOVERY,null):null;}
    /** UI obtains a modal token only after receipt delivery, not from a stale
     * historical native flag. One-use even when canceled/never dispatched. */
    synchronized Consent takeConsent(){if(!ready())return null;Consent c=consent;consent=null;return c!=null&&c.visit==visit&&c.before==state?c:null;}
    synchronized Command confirm(Consent c,boolean userDecision){
        if(!retired()||c==null||c.owner!=this||c.visit!=visit||c.before!=state||c.serial!=(c.cleanRecovery?state.recoveryToken():state.discardToken()))return null;
        // Invalidate this visit-specific modal before queuing. No same token
        // can propose again even if focus/dispatch cancellation intervenes.
        if(visit==Long.MAX_VALUE)return null;
        visit++;return issue(c.cleanRecovery?Kind.CONFIRM_RECOVERY:Kind.CONFIRM_DISCARD,null,false,userDecision,0,0,0,0,0,0,0,0,null);
    }
    synchronized Command retire(Surface exact){return exact!=null&&surface==exact&&state!=null&&state.generation()==exact.generation&&!actualDestroyed&&state.route()&&state.fault()!=2?
            issue(Kind.RETIRE,null,true,false,0,0,0,0,0,0,0,0,exact):null;}
    synchronized Command release(Surface exact){return exact!=null&&surface==exact&&state!=null&&state.generation()==exact.generation&&!actualDestroyed&&!state.route()&&state.fault()!=2?
            issue(Kind.RELEASE,null,true,false,0,0,0,0,0,0,0,0,exact):null;}
    synchronized Command contextLost(Surface exact){return exact!=null&&surface==exact&&state!=null&&state.generation()==exact.generation&&actualDestroyed?
            issue(Kind.CONTEXT_LOST,null,true,false,0,0,0,0,0,0,0,0,exact):null;}
    synchronized Dispatch authorize(Command c){
        if(c==null||queued!=c||inFlight!=null||unresolved!=null||quarantined)return null;
        Thread expected=c.surface==null?cpuWorker:c.surface.owner;
        if(Thread.currentThread()!=expected)return null;
        if(c.before!=state||!c.teardown&&(!foreground||destroyed||c.visit!=visit||c.surface!=null&&(c.surface!=surface||revoked))||
                c.teardown&&(c.surface!=surface||!revoked||(c.kind==Kind.CONTEXT_LOST)!=actualDestroyed)){
            queued=null;return null;
        }
        queued=null;inFlight=new Dispatch(this,c,expected);return inFlight;
    }
    private static boolean openProof(Open o,EditableScene3DInfo a,long returned){
        return a!=null&&a.lease()==returned&&a.generation()==0&&a.lastGeneration()==0&&a.seed()==o.seed&&a.profile()==o.profile&&
                a.x()==o.x&&a.y()==o.y&&a.z()==o.z&&a.initialPose(o.fx,o.fy,o.fz)&&a.epoch()==1&&a.scene()==1&&!a.pending()&&
                a.live()==a.saved()&&!a.dirty()&&a.blocked()==0&&a.operation()==1&&a.material()==1&&a.selection()==1&&a.attempts()==0&&
                (!o.create||a.live()==1&&a.at(137)==0);
    }
    private static boolean noNewAuthority(EditableScene3DInfo a){return !a.frontEligible()&&!a.swapCurrent()&&!a.editMetadataEligible();}
    private static boolean fixedRender(EditableScene3DInfo b,EditableScene3DInfo a){
        return b.sameGeneration(a)&&b.fault()==a.fault()&&b.sameFront(a)&&b.sameRoute(a)&&b.sameSwap(a)&&b.sameSwapCounters(a)&&b.rangeEquals(a,66,83);
    }
    private static boolean common(EditableScene3DInfo b,EditableScene3DInfo a){
        return b.sameIdentity(a)&&b.sameGeneration(a)&&b.sameWindow(a)&&b.samePending(a)&&b.sameSelection(a)&&b.sameAttempts(a)&&b.sameDisk(a);
    }
    private static boolean unchangedCpuExceptCounters(EditableScene3DInfo b,EditableScene3DInfo a){
        return b.sameIdentity(a)&&b.rangeEquals(a,4,50)&&b.sameDurable(a)&&b.sameSelection(a)&&b.sameAttempts(a)&&b.sameDisk(a);
    }
    private static boolean sameCore(EditableScene3DInfo b,EditableScene3DInfo a){
        return b.sameIdentity(a)&&b.sameGeneration(a)&&b.sameWindow(a)&&b.samePose(a)&&b.samePending(a)&&b.sameSelection(a)&&b.sameAttempts(a)&&b.sameDisk(a)&&b.sameDurable(a);
    }
    private static boolean stepCounter(EditableScene3DInfo b,EditableScene3DInfo a,int idx){return a.at(idx)==next(b.at(idx))&&b.rangeEquals(a,83,idx)&&b.rangeEquals(a,idx+1,93);}
    private static boolean moveBegin(Command c,EditableScene3DInfo a,long id){
        EditableScene3DInfo b=c.before;
        int tx=c.kind==Kind.BEGIN_SHIFT?b.x()+c.x:c.x,ty=c.kind==Kind.BEGIN_SHIFT?b.y()+c.y:c.y,tz=c.kind==Kind.BEGIN_SHIFT?b.z()+c.z:c.z;
        return id>0&&b.sameIdentity(a)&&b.sameGeneration(a)&&b.sameWindow(a)&&b.samePose(a)&&b.scene()==a.scene()&&b.epoch()==a.epoch()&&b.sameDurable(a)&&b.sameSelection(a)&&b.sameAttempts(a)&&b.sameDisk(a)&&
                a.pending()&&a.staged()==0&&a.ticket()==id&&a.at(28)==tx&&a.at(29)==ty&&a.at(30)==tz&&a.total()==incoming(b.x(),b.y(),b.z(),tx,ty,tz)&&
                a.at(86)==next(b.at(86))&&a.at(87)==next(b.at(87))&&b.rangeEquals(a,83,86)&&b.rangeEquals(a,88,93)&&fixedRender(b,a)&&noNewAuthority(a);
    }
    private static boolean editReceipt(Command c,EditableScene3DInfo a,long status){
        EditableScene3DInfo b=c.before;
        if(!b.sameIdentity(a)||!b.sameGeneration(a)||!b.sameWindow(a)||!b.samePose(a)||!b.samePending(a)||!b.sameSelection(a)||!b.sameDisk(a)||!fixedRender(b,a)||!noNewAuthority(a)||
                !b.rangeEquals(a,83,93)||a.attempts()!=next(b.attempts())||a.at(154)!=1||a.at(155)!=a.attempts()||a.at(156)!=c.x||a.at(157)!=status||
                a.at(158)!=b.scene()||a.at(159)!=b.live()||a.at(160)!=b.operation()||a.at(161)!=b.selection()||a.at(162)!=b.material()||
                a.at(163)!=b.generation()||a.at(164)!=b.front()||a.at(165)!=b.routeId()||a.at(166)!=b.swap()||a.at(167)!=a.scene()||a.at(168)!=a.live()||
                !b.rangeEquals(a,134,137)||!b.rangeEquals(a,139,150))return false;
        if(status==0)return a.at(169)==1&&Math.abs(a.at(170)-b.x())<=1&&a.at(171)>=b.y()&&a.at(171)<=b.y()+1&&Math.abs(a.at(172)-b.z())<=1&&a.scene()==next(b.scene())&&a.live()==next(b.live())&&a.epoch()==next(b.epoch())&&a.dirty()&&Math.abs(a.at(137)-b.at(137))<=1;
        return a.at(169)==0&&a.scene()==b.scene()&&a.epoch()==b.epoch()&&b.sameDurable(a);
    }
    private static boolean diskReceipt(Command c,EditableScene3DInfo a,long status){
        EditableScene3DInfo b=c.before;
        if(!b.sameIdentity(a)||!b.sameGeneration(a)||!b.sameWindow(a)||!b.samePose(a)||!b.samePending(a)||!b.sameSelection(a)||!b.sameAttempts(a)||
                !fixedRender(b,a)||!noNewAuthority(a)||!b.rangeEquals(a,83,93)||a.scene()!=b.scene()||a.live()!=b.live()||a.at(137)!=b.at(137)||
                a.epoch()<b.epoch()||a.epoch()-b.epoch()>18||a.operation()!=next(b.operation())||a.at(192)!=1||a.at(193)!=(c.kind==Kind.SAVE?1:2)||
                a.at(194)!=b.scene()||a.at(195)!=b.live()||a.at(196)!=b.operation()||a.at(197)!=status||a.at(198)!=a.operation()||a.at(199)!=a.saved())return false;
        if(status==0){
            if(a.dirty()||a.blocked()!=0||a.saved()!=a.live())return false;
            if(c.kind==Kind.RECONCILE)return Arrays.equals(a.priorDigest(),b.candidateDigest());
            return a.at(201)==108+16*a.at(137)&&a.at(200)==(b.live()!=b.saved()?1:0)&&(a.at(200)==1||Arrays.equals(a.priorDigest(),b.priorDigest()));
        }
        if(a.saved()!=b.saved()||!Arrays.equals(a.priorDigest(),b.priorDigest()))return false;
        if(status==1)return c.kind==Kind.RECONCILE&&a.blocked()==0&&a.dirty()==b.dirty();
        return status==-19&&a.blocked()!=0&&a.at(141)==b.live()&&(c.kind==Kind.SAVE||Arrays.equals(a.candidateDigest(),b.candidateDigest()));
    }
    private static boolean closeRejection(EditableScene3DInfo b,EditableScene3DInfo a,long status){
        return b.exactCpu(a)&&b.sameGeneration(a)&&a.closeRejection()>0&&(b.closeRejection()==0||a.closeRejection()==next(b.closeRejection()))&&a.at(211)==status&&a.recoveryToken()==0;
    }
    private boolean recognized(Command c,long status,EditableScene3DInfo a){
        EditableScene3DInfo b=c.before;
        if(!status(status)&&!(status>0&&(c.kind==Kind.OPEN||c.kind==Kind.ACQUIRE||c.kind==Kind.BEGIN_SHIFT||c.kind==Kind.BEGIN_TELEPORT||c.kind==Kind.PREPARE_DISCARD||c.kind==Kind.PREPARE_RECOVERY)))return false;
        if(c.kind==Kind.OPEN)return status>0?openProof(c.open,a,status):status<0&&a==null;
        if(b==null)return false;
        boolean closes=c.kind==Kind.CLOSE||c.kind==Kind.CONFIRM_DISCARD||c.kind==Kind.CONFIRM_RECOVERY;
        if(closes&&status==0)return a==null&&(c.kind==Kind.CLOSE||c.confirmed);
        if(a==null||!b.sameIdentity(a))return false;
        if(c.kind==Kind.ATTACH){
            if(status==0||status==-13&&a.generation()==c.generation())return b.exactCpu(a)&&a.generation()==c.generation()&&a.lastGeneration()==c.generation()&&a.width()==c.surface.width&&a.height()==c.surface.height&&a.fault()==(status==0?0:2)&&a.freshRenderer();
        }
        if(c.kind==Kind.RELEASE||c.kind==Kind.CONTEXT_LOST){
            if(status==0)return b.exactCpu(a)&&a.generation()==0&&a.lastGeneration()==b.lastGeneration()&&!a.route();
        }
        if(c.kind==Kind.EDIT&&a.attempts()!=b.attempts())return editReceipt(c,a,status);
        if((c.kind==Kind.SAVE||c.kind==Kind.RECONCILE)&&a.operation()!=b.operation())return diskReceipt(c,a,status);
        if(c.kind==Kind.CLOSE&&status<0&&a.closeRejection()!=0&&closeRejection(b,a,status))return true;
        if(c.kind==Kind.PREPARE_DISCARD||c.kind==Kind.PREPARE_RECOVERY){
            if(status>0)return b.exactCpu(a)&&b.sameGeneration(a)&&(Math.max(b.discardToken(),b.recoveryToken())==0||status==next(Math.max(b.discardToken(),b.recoveryToken())))&&
                    (c.kind==Kind.PREPARE_DISCARD?a.discardToken()==status:a.recoveryToken()==status&&b.rangeEquals(a,209,221));
        }
        if(c.kind==Kind.CONFIRM_DISCARD||c.kind==Kind.CONFIRM_RECOVERY){
            if(status==-22&&!c.confirmed)return b.exactCpu(a)&&b.sameGeneration(a)&&(c.kind==Kind.CONFIRM_DISCARD?a.discardToken()==0:a.recoveryToken()==0&&b.rangeEquals(a,209,221));
            if((status==-25||status==-5)&&c.kind==Kind.CONFIRM_RECOVERY&&c.confirmed)return b.exactCpu(a)&&b.sameGeneration(a)&&a.recoveryToken()==0&&a.closeRejection()==0;
        }
        if(c.kind==Kind.PREPARE_RECOVERY&&(status==-25||status==-5))return b.exactCpu(a)&&b.sameGeneration(a)&&a.recoveryToken()==0&&a.closeRejection()==0;
        if(status<0){
            // Exact rejected-before-effect or bounded explicit CPU refusal.
            // Unknown changed native state is never adopted as a success.
            if(b.exact(a))return true;
            if((c.kind==Kind.CONTROL||c.kind==Kind.TELEPORT_CURRENT||c.kind==Kind.STAGE||c.kind==Kind.COMMIT||c.kind==Kind.CANCEL)&&
                    unchangedCpuExceptCounters(b,a)&&fixedRender(b,a)&&stepCounter(b,a,92))return true;
            if((c.kind==Kind.BEGIN_SHIFT||c.kind==Kind.BEGIN_TELEPORT)&&unchangedCpuExceptCounters(b,a)&&fixedRender(b,a)&&
                    a.at(86)==next(b.at(86))&&a.at(92)==next(b.at(92))&&b.rangeEquals(a,83,86)&&b.rangeEquals(a,87,92))return true;
            // Native EGL ambiguity can invalidate existing authority and
            // historical swap receipt. Never invent a successful draw/swap.
            if(status==-13&&b.exactCpu(a)&&b.sameGeneration(a)&&b.sameRoute(a)&&a.fault()==2&&noNewAuthority(a)&&a.at(118)==0&&
                    a.completedSwaps()==b.completedSwaps()&&a.completedDraws()==b.completedDraws()&&
                    (b.sameFront(a)||a.at(54)==0)&&a.at(127)>=b.at(127)&&a.at(127)<=next(b.at(127))&&
                    a.at(128)>=b.at(128)&&a.at(128)<=next(b.at(128))&&a.at(129)>=b.at(129)&&a.at(129)<=next(b.at(129))&&
                    a.at(131)>=b.at(131)&&a.at(131)<=next(b.at(131))&&
                    a.at(66)>=b.at(66)&&a.at(66)<=next(b.at(66))&&a.at(68)>=b.at(68)&&a.at(68)<=next(b.at(68))&&
                    (c.kind==Kind.DRAW||b.rangeEquals(a,66,73)))return true;
            if(c.kind==Kind.DRAW&&(status==-10||status==-11||status==-12)&&b.exactCpu(a)&&b.sameGeneration(a)&&b.sameRoute(a)&&b.sameSwap(a)&&b.sameSwapCounters(a)&&
                    a.completedDraws()==b.completedDraws()&&a.at(66)==next(b.at(66))&&a.at(68)==next(b.at(68))&&noNewAuthority(a)&&
                    (b.sameFront(a)||a.at(54)==0))return true;
            if(c.kind==Kind.PRESENT&&(status==-16||status==-17||status==-1||status==-15||status==-11)&&b.exactCpu(a)&&b.sameGeneration(a)&&b.sameRoute(a)&&b.sameFront(a)&&
                    b.rangeEquals(a,66,83)&&a.completedSwaps()==b.completedSwaps()&&
                    a.at(127)==next(b.at(127))&&a.at(131)==next(b.at(131))&&a.at(128)>=b.at(128)&&a.at(128)<=next(b.at(128))&&
                    a.at(129)>=b.at(129)&&a.at(129)<=next(b.at(129))&&(b.sameSwap(a)||a.at(118)==0)&&noNewAuthority(a))return true;
            // Known actual edit-time surface refusal consumes cached
            // eligibility without creating an accepted edit attempt.
            if(c.kind==Kind.EDIT&&(status==-16||status==-17||status==-5||status==-1||status==-15)&&b.exactCpu(a)&&b.sameGeneration(a)&&b.sameRoute(a)&&
                    b.sameSwapCounters(a)&&b.sameFront(a)&&a.at(118)==0&&noNewAuthority(a))return true;
            return false;
        }
        switch(c.kind){
            case ACQUIRE:return status>0&&b.exactCpu(a)&&b.sameGeneration(a)&&a.routeId()==status&&a.route()&&a.at(118)==0&&a.at(127)==0&&noNewAuthority(a)&&b.sameFront(a);
            case CONTROL:
                return status==0&&common(b,a)&&b.sameDurable(a)&&b.rangeEquals(a,32,50)&&a.scene()==next(b.scene())&&a.epoch()==b.epoch()&&a.at(83)==next(b.at(83))&&
                    a.at(84)==b.at(84)+(c.x==1?1:0)&&a.at(85)==b.at(85)+(c.x==2?1:0)&&b.rangeEquals(a,86,93)&&fixedRender(b,a)&&noNewAuthority(a);
            case SELECT:return status==0&&b.sameIdentity(a)&&b.rangeEquals(a,4,50)&&b.sameDurable(a)&&b.sameAttempts(a)&&b.sameDisk(a)&&b.rangeEquals(a,83,93)&&a.selection()==next(b.selection())&&a.material()==c.x&&fixedRender(b,a)&&noNewAuthority(a);
            case BEGIN_SHIFT:case BEGIN_TELEPORT:return moveBegin(c,a,status);
            case STAGE:
                if(status==1)return b.staged()==b.total()&&b.exact(a);
                return status==0&&b.sameIdentity(a)&&b.sameGeneration(a)&&b.sameWindow(a)&&b.samePose(a)&&b.sameDurable(a)&&b.sameSelection(a)&&b.sameAttempts(a)&&b.sameDisk(a)&&
                        a.pending()&&a.ticket()==b.ticket()&&a.total()==b.total()&&a.staged()==b.staged()+1&&a.scene()==b.scene()&&a.epoch()==b.epoch()&&b.rangeEquals(a,28,31)&&stepCounter(b,a,88)&&fixedRender(b,a)&&a.at(108)==b.at(108)&&a.at(119)==b.at(119)&&a.at(152)==b.at(152);
            case COMMIT:
                return status==0&&moveIntent!=null&&b.staged()==b.total()&&b.sameIdentity(a)&&b.sameGeneration(a)&&b.sameDurable(a)&&b.sameSelection(a)&&b.sameAttempts(a)&&b.sameDisk(a)&&
                        !a.pending()&&a.x()==b.at(28)&&a.y()==b.at(29)&&a.z()==b.at(30)&&a.scene()==next(b.scene())&&a.epoch()==next(b.epoch())&&
                        b.rangeEquals(a,25,27)&&stepCounter(b,a,89)&&fixedRender(b,a)&&noNewAuthority(a)&&
                        (moveIntent.kind==Kind.BEGIN_SHIFT?b.rangeEquals(a,19,22)&&b.at(27)==a.at(27):a.localFeet(moveIntent.f0,moveIntent.f1,moveIntent.f2)&&a.at(27)==bits(0f));
            case CANCEL:return status==0&&b.sameIdentity(a)&&b.sameGeneration(a)&&b.sameWindow(a)&&b.samePose(a)&&b.sameDurable(a)&&b.sameSelection(a)&&b.sameAttempts(a)&&b.sameDisk(a)&&
                        !a.pending()&&a.scene()==b.scene()&&a.epoch()==b.epoch()&&stepCounter(b,a,90)&&fixedRender(b,a)&&noNewAuthority(a);
            case TELEPORT_CURRENT:return status==0&&common(b,a)&&b.sameDurable(a)&&b.rangeEquals(a,32,50)&&a.scene()==next(b.scene())&&a.epoch()==b.epoch()&&
                        a.localFeet(c.f0,c.f1,c.f2)&&b.rangeEquals(a,25,27)&&a.at(27)==bits(0f)&&stepCounter(b,a,91)&&fixedRender(b,a)&&noNewAuthority(a);
            case DRAW:return status==0&&b.exactCpu(a)&&b.sameGeneration(a)&&b.sameRoute(a)&&b.sameSwap(a)&&b.sameSwapCounters(a)&&
                        a.completedDraws()==next(b.completedDraws())&&a.at(66)==next(b.at(66))&&a.at(68)==b.at(68)&&a.frontEligible()&&a.front()==a.completedDraws()&&!a.editMetadataEligible();
            case PRESENT:return status==0&&b.exactCpu(a)&&b.sameGeneration(a)&&b.sameRoute(a)&&b.sameFront(a)&&
                        b.rangeEquals(a,66,83)&&a.frontEligible()&&a.swapCurrent()&&a.at(122)==b.front()&&a.swap()==next(b.completedSwaps())&&a.completedSwaps()==a.swap()&&
                        a.at(127)==next(b.at(127))&&a.at(128)==next(b.at(128))&&a.at(129)==next(b.at(129))&&a.at(131)==b.at(131)&&
                        (b.at(118)==0||a.at(121)==b.at(121))&&a.editMetadataEligible()==(!a.pending()&&a.blocked()==0);
            case RESET:return status==0&&b.exactCpu(a)&&b.sameGeneration(a)&&b.sameRoute(a)&&b.sameSwapCounters(a)&&a.completedDraws()==b.completedDraws()&&a.fault()==0&&noNewAuthority(a);
            case RETIRE:return status==0&&b.exactCpu(a)&&b.sameGeneration(a)&&!a.route()&&b.sameFront(a)&&b.rangeEquals(a,66,83)&&noNewAuthority(a);
            default:return false;
        }
    }
    private Completion apply(Dispatch d,long status,EditableScene3DInfo a,boolean freshDelivery){
        Command c=d.command;
        if(c.kind==Kind.OPEN&&status>0){lease=status;generationHigh=0;}
        else if(c.kind==Kind.CLOSE&&status==0||(c.kind==Kind.CONFIRM_DISCARD||c.kind==Kind.CONFIRM_RECOVERY)&&status==0){lease=0;moveIntent=null;}
        if((c.kind==Kind.BEGIN_SHIFT||c.kind==Kind.BEGIN_TELEPORT)&&status>0)moveIntent=c;
        if((c.kind==Kind.COMMIT||c.kind==Kind.CANCEL)&&status==0)moveIntent=null;
        state=a;inFlight=null;unresolved=null;knownStatus=null;freshDraw=freshAccepted=null;
        if(c.kind==Kind.CONTEXT_LOST&&status==0)clearFullyRetired();
        boolean active=freshDelivery&&!c.teardown&&!destroyed&&foreground&&c.visit==visit&&(c.surface==null||c.surface==surface&&!revoked);
        Completion result=active?new Completion(c,status,a):null;completion=result;return result;
    }
    synchronized Completion settle(Dispatch d,long status,long[] raw){
        if(d==null||d.route!=this||inFlight!=d||Thread.currentThread()!=d.thread)return null;
        Command c=d.command;long id=c.kind==Kind.OPEN&&status>0?status:lease;
        EditableScene3DInfo a=raw==null?null:checked(raw,id);
        if(raw!=null&&a==null||!recognized(c,status,a)){
            inFlight=null;unresolved=d;knownStatus=status;freshDraw=freshAccepted=null;completion=null;consent=null;
            if(c.kind==Kind.OPEN&&status>0)lease=status;return null;
        }
        return apply(d,status,a,true);
    }
    /** Missing/null or contradictory result: no inferred success, no blind
     * retry. Exact serialized readback may settle only the known prior status;
     * never deliver the original result or mint fresh swap authority. */
    synchronized boolean readback(Dispatch d,long[] raw){
        if(d==null||unresolved!=d||knownStatus==null||Thread.currentThread()!=d.thread||quarantined)return false;
        long s=knownStatus;EditableScene3DInfo a=raw==null?null:checked(raw,lease);
        if(raw!=null&&a==null||!recognized(d.command,s,a))return false;
        apply(d,s,a,false);
        // If a normal release was verified after actual teardown, old scope
        // can be cleared; no other thread can create a replacement.
        clearFullyRetired();
        return true;
    }
    synchronized void missingStatus(Dispatch d){
        if(d==null||inFlight!=d||Thread.currentThread()!=d.thread)return;
        inFlight=null;unresolved=d;knownStatus=null;quarantined=true;freshDraw=freshAccepted=null;completion=null;consent=null;
    }
    synchronized Completion takeCompletion(Completion exact){
        if(!ui()||exact==null||completion!=exact||!foreground||destroyed||exact.command.visit!=visit||exact.state!=state)return null;
        completion=null;
        if(exact.kind()==Kind.DRAW&&exact.nativeStatus==0&&state!=null&&state.frontEligible())freshDraw=state;
        if(exact.kind()==Kind.PRESENT&&exact.nativeStatus==0&&state!=null&&state.editMetadataEligible()&&state.swapCurrent()&&state.frontEligible())freshAccepted=state;
        if((exact.kind()==Kind.PREPARE_DISCARD||exact.kind()==Kind.PREPARE_RECOVERY)&&exact.nativeStatus>0&&state!=null){
            consent=new Consent(this,state,visit,exact.nativeStatus,exact.kind()==Kind.PREPARE_RECOVERY);
        }
        return exact;
    }
}
