package io.opencore.voxelpreview;

/**
 * Isolated prospective UI authority contract for frozen 18-method offscreen JNI.
 * One CPU lease, one explicit GL thread/context generation. No Android Activity,
 * EGL creation, on-screen transfer, physical presentation or production use.
 */
final class Scene3DRoute {
    interface Native {
        long open(OpenSpec o); int create(long s,long g,int w,int h);
        long command(long s,long g,Scene3DInfo before,Action a);
        int release(long s,long g); int knownLost(long s,long g); int close(long s,long rev);
        long[] info(long s);
    }
    static final class OpenSpec {
        final int seed,x,layer,z,profile;final float fx,fy,fz;
        OpenSpec(int seed,int x,int layer,int z,float fx,float fy,float fz,int profile){
            if(!Scene3DInfo.center(x,layer,z)||!Scene3DInfo.feet(fx,fy,fz)||profile<0||profile>2)throw new IllegalArgumentException("bounded scene");
            this.seed=seed;this.x=x;this.layer=layer;this.z=z;this.fx=fx;this.fy=fy;this.fz=fz;this.profile=profile;
        }
    }
    enum Kind {STEP,LOOK,JUMP,SHIFT,TELEPORT,STAGE,COMMIT,CANCEL,TELEPORT_CURRENT,DRAW,RESET,COPY_CREATE,COPY,COPY_CLOSE}
    static final class Action {
        final Kind kind;final int x,y,z;final float a,b,c;final long budget;
        private Action(Kind kind,int x,int y,int z,float a,float b,float c,long budget){this.kind=kind;this.x=x;this.y=y;this.z=z;this.a=a;this.b=b;this.c=c;this.budget=budget;}
        static Action step(float dt,float strafe,float forward,boolean jump){
            if(!Float.isFinite(dt)||dt<0||dt>.1f||!axis(strafe)||!axis(forward))throw new IllegalArgumentException("control");
            return new Action(jump?Kind.JUMP:Kind.STEP,0,0,0,dt,strafe,forward,0);
        }
        static Action look(float yaw,float pitch){
            if(!Float.isFinite(yaw)||!Float.isFinite(pitch)||Math.abs(yaw)>(float)Math.PI||Math.abs(pitch)>(float)Math.PI)throw new IllegalArgumentException("look");
            return new Action(Kind.LOOK,0,0,0,yaw,pitch,0,0);
        }
        static Action shift(int x,int y,int z){
            if(x< -1||x>1||y< -1||y>1||z< -1||z>1||(x==0&&y==0&&z==0))throw new IllegalArgumentException("shift");
            return new Action(Kind.SHIFT,x,y,z,0,0,0,0);
        }
        static Action teleport(int x,int y,int z,float fx,float fy,float fz){
            if(!Scene3DInfo.center(x,y,z)||!Scene3DInfo.feet(fx,fy,fz))throw new IllegalArgumentException("teleport");
            return new Action(Kind.TELEPORT,x,y,z,fx,fy,fz,0);
        }
        static Action teleportCurrent(float x,float y,float z){
            if(!Scene3DInfo.feet(x,y,z))throw new IllegalArgumentException("local teleport");
            return new Action(Kind.TELEPORT_CURRENT,0,0,0,x,y,z,0);
        }
        static Action simple(Kind kind){
            switch(kind){case STAGE:case COMMIT:case CANCEL:case DRAW:case RESET:case COPY:case COPY_CLOSE:return new Action(kind,0,0,0,0,0,0,0);default:throw new IllegalArgumentException("arguments");}
        }
        static Action copyTarget(long budget){
            if(budget<=0||budget>512L*512*8)throw new IllegalArgumentException("copy budget");
            return new Action(Kind.COPY_CREATE,0,0,0,0,0,0,budget);
        }
        private static boolean axis(float x){return Float.isFinite(x)&&x>=-1&&x<=1;}
    }
    static class Ticket {
        private final Scene3DRoute route;private final Object visit;
        Ticket(Scene3DRoute route,Object visit){this.route=route;this.visit=visit;}
    }
    static final class OpenTicket extends Ticket {final OpenSpec spec;OpenTicket(Scene3DRoute r,Object visit,OpenSpec o){super(r,visit);spec=o;}}
    static final class AttachTicket extends Ticket {final Scene3DInfo before;final long generation;final int w,h;
        AttachTicket(Scene3DRoute r,Object visit,Scene3DInfo b,int w,int h){super(r,visit);before=b;generation=Scene3DInfo.next(b.lastGeneration());this.w=w;this.h=h;}}
    static final class Context {
        private final Scene3DRoute route; private final long lease,generation;private final Thread thread;
        private Context(Scene3DRoute r,long s,long g){route=r;lease=s;generation=g;thread=Thread.currentThread();}
        long generation(){return generation;}
    }
    static final class Command extends Ticket {
        final Context context;final Scene3DInfo before;final Action action;
        Command(Scene3DRoute r,Object visit,Context c,Scene3DInfo b,Action a){super(r,visit);context=c;before=b;action=a;}
    }
    static final class CpuTicket extends Ticket {
        final Scene3DInfo before;final long cancelTicket;
        private CpuTicket(Scene3DRoute route,Object visit,Scene3DInfo before,long cancelTicket){super(route,visit);this.before=before;this.cancelTicket=cancelTicket;}
    }
    static final class Completion {
        private final Scene3DRoute route;private final Command command;
        final long status;final Scene3DInfo snapshot;
        Completion(Scene3DRoute r,Command c,long status,Scene3DInfo b){route=r;command=c;this.status=status;snapshot=b;}
    }
    private static final class PendingPlan {
        final Action begin;final Scene3DInfo committed;final long serial;
        PendingPlan(Action action,Scene3DInfo committed,long serial){begin=action;this.committed=committed;this.serial=serial;}
    }
    private static final class FreshFront {
        final Object visit;final Context context;final long revision,epoch,seq;
        FreshFront(Object visit,Context c,Scene3DInfo b){this.visit=visit;context=c;revision=b.revision();epoch=b.epoch();seq=b.frontSequence();}
        boolean matches(Object v,Context c,Scene3DInfo b){return visit==v&&context==c&&b!=null&&revision==b.revision()&&epoch==b.epoch()&&seq==b.frontSequence()&&b.frontEligible();}
    }
    private final Native api;
    private Object visit;private boolean work,authorityFault;
    private Ticket queued;private Completion latest;private CpuReceipt latestCpu;
    static final class CpuReceipt {
        private final Scene3DRoute route;private final CpuTicket ticket;final int status;final Scene3DInfo snapshot;
        private CpuReceipt(Scene3DRoute route,CpuTicket ticket,int status,Scene3DInfo snapshot){this.route=route;this.ticket=ticket;this.status=status;this.snapshot=snapshot;}
    }
    private long lease,lastTargetSerial;private Scene3DInfo state;private OpenSpec opened;
    private Context context;private PendingPlan pending;private FreshFront fresh;
    private Command unresolved;private long unresolvedStatus;
    private AttachTicket unresolvedAttach;private int unresolvedAttachStatus;
    private RetireProof unresolvedRetire;
    private static final class RetireProof{
        final Scene3DInfo before;final Context context;final int code;final boolean knownLost;
        RetireProof(Scene3DInfo before,Context context,int code,boolean lost){this.before=before;this.context=context;this.code=code;knownLost=lost;}
    }
    Scene3DRoute(Native api){if(api==null)throw new IllegalArgumentException("adapter");this.api=api;}
    synchronized void foreground(boolean active){
        if(active){if(visit==null)visit=new Object();}
        else {visit=null;queued=null;latest=null;latestCpu=null;fresh=null;}
    }
    synchronized boolean blocked(){return authorityFault||unresolved!=null||unresolvedAttach!=null||unresolvedRetire!=null||lease>0&&state==null;}
    synchronized boolean busy(){return work||queued!=null;}
    /** Internal authority for actual serialized owner; not a UI or live EGL proof. */
    synchronized Scene3DInfo authoritative(){return state;}
    synchronized Context ownerContext(){return context;}
    synchronized long lease(){return lease;}
    synchronized boolean hasFreshOffscreen(){return visit!=null&&!blocked()&&fresh!=null&&fresh.matches(visit,context,state);}
    private boolean scope(Ticket t){return t!=null&&t.route==this&&visit!=null&&t.visit==visit;}
    private boolean idle(){return visit!=null&&!work&&queued==null&&!blocked();}
    private boolean exactOwner(Context c){return c!=null&&c.route==this&&context==c&&state!=null&&c.lease==lease&&c.generation==state.generation()&&c.thread==Thread.currentThread();}
    private Scene3DInfo read(long s){try{return Scene3DInfo.checked(api.info(s),s);}catch(RuntimeException e){return null;}}
    private static boolean knownNegative(long status){return status<=-1&&status>=-15;}
    private static boolean verifiedOpen(Scene3DInfo b,OpenSpec o){
        return b!=null&&b.generation()==0&&b.lastGeneration()==0&&b.epoch()==1&&b.revision()==1&&!b.pending()&&b.profile()==o.profile&&
            b.x()==o.x&&b.layer()==o.layer&&b.z()==o.z&&b.initialPose(o.fx,o.fy,o.fz)&&b.zeroCpuCounters();
    }
    synchronized OpenTicket prepareOpen(OpenSpec o){
        if(o==null||lease!=0||!idle())return null;latestCpu=null;return (OpenTicket)(queued=new OpenTicket(this,visit,o));
    }
    /** Explicit queued open, no fallback. A positive lease with missing report remains reserved. */
    long openWorker(OpenTicket t){
        synchronized(this){if(!scope(t)||queued!=t||work||lease!=0)return -2;queued=null;work=true;opened=t.spec;}
        long got;try{got=api.open(t.spec);}catch(RuntimeException e){got=Long.MIN_VALUE;}
        Scene3DInfo b=got>0?read(got):null;
        synchronized(this){
            work=false;
            if(got>0){lease=got;if(verifiedOpen(b,t.spec))state=b;else if(b!=null)authorityFault=true;}
            else if(!knownNegative(got)){authorityFault=true;}
            return got;
        }
    }
    /** Read-only retry of positive known lease, never another native Open. */
    boolean refreshOpen(){
        long s;OpenSpec o;synchronized(this){if(visit==null||work||queued!=null||authorityFault||lease<=0||state!=null||opened==null)return false;work=true;s=lease;o=opened;}
        Scene3DInfo b=read(s);
        synchronized(this){work=false;if(verifiedOpen(b,o)){state=b;return true;}if(b!=null)authorityFault=true;return false;}
    }
    synchronized AttachTicket prepareAttach(int w,int h){
        if(!idle()||state==null||state.generation()!=0||context!=null||!Scene3DInfo.size(w,h)||Scene3DInfo.next(state.lastGeneration())<=0)return null;
        latestCpu=null;return (AttachTicket)(queued=new AttachTicket(this,visit,state,w,h));
    }
    /** Current actual GL owner thread only. Return Context even if creation latched uncertainty:
     * it must be explicitly retired after actual EGL teardown, never guessed from timeout. */
    Context attachGl(AttachTicket t){
        synchronized(this){if(!scope(t)||queued!=t||work||state!=t.before)return null;queued=null;work=true;}
        Scene3DInfo pre=read(t.before.lease());
        synchronized(this){if(pre==null||!pre.exact(t.before)||!scope(t)){work=false;if(pre!=null&&!pre.exact(t.before))authorityFault=true;return null;}}
        int result;try{result=api.create(t.before.lease(),t.generation,t.w,t.h);}catch(RuntimeException e){result=Integer.MIN_VALUE;}
        Scene3DInfo after=read(t.before.lease());
        synchronized(this){
            work=false;fresh=null;latest=null;
            if(after==null){
                if(result==0||result==-13){
                    // Native return establishes exact allocated generation, not a verified
                    // renderer state. Retain owner token and recover with read-only exact proof.
                    unresolvedAttach=t;unresolvedAttachStatus=result;return context=new Context(this,lease,t.generation);
                }
                authorityFault=true;return null;
            }
            boolean cpu=t.before.exactCpu(after);
            if(verifiedAttach(t,result,after)){
                state=after;return context=new Context(this,lease,t.generation);
            }
            if(cpu&&knownNegative(result)&&after.exact(t.before))return null;
            // Contradictory/lost creation outcome: preserve lease, no guessed GL/context or new Open.
            authorityFault=true;return null;
        }
    }
    private static boolean verifiedAttach(AttachTicket t,int result,Scene3DInfo b){
        return b!=null&&t.before.exactCpu(b)&&b.freshRenderer()&&
            b.generation()==t.generation&&b.lastGeneration()==t.generation&&b.width()==t.w&&b.height()==t.h&&
            ((result==0&&b.fault()==0)||(result==-13&&b.fault()==2&&b.at(73)==0&&b.at(75)==0));
    }
    /** Loss of creation report is not proof of absent GL. Read-only verified exact generation. */
    boolean reconcileAttach(){
        AttachTicket t;int code;
        synchronized(this){if(work||queued!=null||authorityFault||unresolvedAttach==null||context==null)return false;work=true;t=unresolvedAttach;code=unresolvedAttachStatus;}
        Scene3DInfo b=read(t.before.lease());
        synchronized(this){work=false;if(b==null)return false;
            if(verifiedAttach(t,code,b)){state=b;unresolvedAttach=null;return true;}
            authorityFault=true;return false;
        }
    }
    private boolean allowed(Action a,Scene3DInfo b){
        if(a==null||b==null||b.generation()==0||context==null||b.fault()==2)return false;
        if(b.fault()==1&&a.kind!=Kind.RESET&&a.kind!=Kind.CANCEL&&a.kind!=Kind.COPY_CLOSE)return false;
        switch(a.kind){
            case STEP:case LOOK:case JUMP:case TELEPORT_CURRENT:return !b.pending()&&Scene3DInfo.next(b.revision())>0;
            case SHIFT:return !b.pending()&&Scene3DInfo.next(b.revision())>0&&Scene3DInfo.center((long)b.x()+a.x,(long)b.layer()+a.y,(long)b.z()+a.z);
            case TELEPORT:return !b.pending()&&Scene3DInfo.next(b.revision())>0;
            case STAGE:return b.pending()&&pending!=null&&pending.serial==b.ticket();
            case COMMIT:return b.pending()&&pending!=null&&pending.serial==b.ticket()&&b.staged()==b.total()&&Scene3DInfo.next(b.revision())>0;
            case CANCEL:return b.pending()&&pending!=null&&pending.serial==b.ticket();
            case DRAW:return Scene3DInfo.next(b.completed())>0;
            case RESET:return b.fault()==1;
            case COPY_CREATE:return !b.targetPresent()&&a.budget>=(long)b.width()*b.height()*8;
            case COPY:return b.targetPresent()&&b.frontEligible()&&fresh!=null&&fresh.matches(visit,context,b);
            case COPY_CLOSE:return b.targetPresent();
            default:return false;
        }
    }
    synchronized Command prepare(Action action){
        if(!idle()||!allowed(action,state))return null;
        latest=null;latestCpu=null;return (Command)(queued=new Command(this,visit,context,state,action));
    }
    synchronized boolean cancelQueued(Ticket t){if(t==null||queued!=t)return false;queued=null;return true;}
    Completion executeGl(Command c){
        synchronized(this){
            if(!scope(c)||queued!=c||work||state!=c.before||!exactOwner(c.context)||!allowed(c.action,state))return null;
            queued=null;work=true;latest=null;
        }
        Scene3DInfo pre=read(c.before.lease());
        synchronized(this){
            if(pre==null||!pre.exact(c.before)||!scope(c)||!exactOwner(c.context)){
                work=false;if(pre!=null&&!pre.exact(c.before))authorityFault=true;return null;
            }
        }
        long status;try{status=api.command(c.before.lease(),c.context.generation,c.before,c.action);}catch(RuntimeException e){status=Long.MIN_VALUE;}
        Scene3DInfo after=read(c.before.lease());
        synchronized(this){
            work=false;
            if(after==null){unresolved=c;unresolvedStatus=status;fresh=null;return null;}
            return settle(c,status,after);
        }
    }
    /** A missing post-command snapshot has no visible result or retry. Exact read-back only. */
    boolean reconcileMissing(){
        Command c;long code;synchronized(this){if(work||queued!=null||authorityFault||unresolved==null||context!=unresolved.context)return false;work=true;c=unresolved;code=unresolvedStatus;}
        Scene3DInfo after=read(c.before.lease());
        synchronized(this){work=false;if(after==null)return false;unresolved=null;settle(c,code,after);
            // Delayed report may describe an actually lost context. Never create
            // a fresh UI/copy token here; only immediate verified new Draw does.
            fresh=null;latest=null;return !authorityFault;}
    }
    private Completion settle(Command c,long status,Scene3DInfo b){
        Scene3DInfo a=c.before;Kind k=c.action.kind;
        boolean success=(k==Kind.SHIFT||k==Kind.TELEPORT||k==Kind.COPY_CREATE)?status>0:(k==Kind.STAGE?status==0||status==1:status==0);
        if(!a.sameGeneration(b)||!(success?success(c,status,b):knownNegative(status)&&refusal(c,b))){authorityFault=true;fresh=null;latest=null;return null;}
        state=b;
        if(success&&(k==Kind.SHIFT||k==Kind.TELEPORT))pending=new PendingPlan(c.action,a,status);
        if(success&&(k==Kind.CANCEL||k==Kind.COMMIT))pending=null;
        if(success&&k==Kind.COPY_CREATE)lastTargetSerial=status;
        if(success&&k==Kind.DRAW&&scope(c))fresh=new FreshFront(visit,c.context,b);
        else if(fresh!=null&&!fresh.matches(visit,context,b))fresh=null;
        // Failed draw/reset/transfer never shows a newly verified image, even
        // if native historic CPU-current front is retained.
        if(!success&&(k==Kind.DRAW||k==Kind.RESET||k==Kind.COPY))fresh=null;
        if(!scope(c))return null;
        return latest=new Completion(this,c,status,b);
    }
    synchronized Completion takeCompletion(Completion r){
        if(r==null||r.route!=this||r!=latest||!scope(r.command)||state!=r.snapshot||blocked())return null;
        latest=null;return r;
    }
    private boolean sameCpu(Scene3DInfo a,Scene3DInfo b){return a.sameCommitted(b)&&a.samePending(b);}
    private boolean quietRenderer(Scene3DInfo a,Scene3DInfo b){return a.sameFrontReceipt(b)&&a.completed()==b.completed()&&a.sameTarget(b)&&a.sameCopyReceipt(b)&&a.fault()==b.fault();}
    private boolean success(Command cmd,long status,Scene3DInfo b){
        Scene3DInfo a=cmd.before;Action q=cmd.action;Kind k=q.kind;
        switch(k){
            case STEP:case LOOK:case JUMP:
                return a.sameWindow(b)&&a.samePending(b)&&b.revision()==Scene3DInfo.next(a.revision())&&b.at(83)==Scene3DInfo.next(a.at(83))&&
                    b.at(84)==a.at(84)+(k==Kind.LOOK?1:0)&&b.at(85)==a.at(85)+(k==Kind.JUMP?1:0)&&quietRenderer(a,b);
            case TELEPORT_CURRENT:
                return a.sameWindow(b)&&a.samePending(b)&&b.revision()==Scene3DInfo.next(a.revision())&&b.localFeet(q.a,q.b,q.c)&&a.sameAngles(b)&&b.at(27)==0&&quietRenderer(a,b);
            case SHIFT:case TELEPORT:
                int tx=k==Kind.SHIFT?a.x()+q.x:q.x,ty=k==Kind.SHIFT?a.layer()+q.y:q.y,tz=k==Kind.SHIFT?a.z()+q.z:q.z;
                return a.sameCommitted(b)&&!a.pending()&&b.pending()&&b.ticket()==status&&b.staged()==0&&b.pendingX()==tx&&b.pendingLayer()==ty&&b.pendingZ()==tz&&quietRenderer(a,b);
            case STAGE:
                return a.sameCommitted(b)&&a.pending()&&b.pending()&&b.ticket()==a.ticket()&&b.total()==a.total()&&b.pendingX()==a.pendingX()&&b.pendingLayer()==a.pendingLayer()&&b.pendingZ()==a.pendingZ()&&
                    (status==0?b.staged()==a.staged()+1:status==1&&a.staged()==a.total()&&b.staged()==a.staged())&&quietRenderer(a,b);
            case COMMIT:
                if(pending==null||pending.serial!=a.ticket()||!pending.committed.sameCommitted(a)||b.pending()||b.revision()!=Scene3DInfo.next(a.revision())||
                        b.epoch()!=Scene3DInfo.next(a.epoch())||b.x()!=a.pendingX()||b.layer()!=a.pendingLayer()||b.z()!=a.pendingZ()||!a.sameAngles(b)||!quietRenderer(a,b))return false;
                return pending.begin.kind==Kind.SHIFT?a.sameGlobal(b)&&a.sameVelocity(b):b.localFeet(pending.begin.a,pending.begin.b,pending.begin.c)&&b.at(27)==0;
            case CANCEL:return a.sameCommitted(b)&&!b.pending()&&quietRenderer(a,b);
            case DRAW:return sameCpu(a,b)&&b.frontPresent()&&b.frontCpuCurrent()&&b.frontEligible()&&b.fault()==0&&
                    b.frontSequence()==Scene3DInfo.next(a.completed())&&b.completed()==Scene3DInfo.next(a.completed())&&b.at(66)==Scene3DInfo.next(a.at(66))&&
                    a.sameTarget(b)&&a.sameCopyReceipt(b);
            case RESET:return sameCpu(a,b)&&b.fault()==0&&!b.frontEligible()&&a.sameFrontReceipt(b)&&a.completed()==b.completed()&&a.sameTarget(b)&&a.sameCopyReceipt(b);
            case COPY_CREATE:return sameCpu(a,b)&&status==Scene3DInfo.next(lastTargetSerial)&&b.targetPresent()&&b.targetSerial()==status&&!b.copyPresent()&&a.sameFrontReceipt(b)&&a.completed()==b.completed()&&b.fault()==0;
            case COPY:return sameCpu(a,b)&&a.sameFrontReceipt(b)&&a.sameTarget(b)&&b.frontEligible()&&b.copyPresent()&&b.copyCurrent()&&b.at(102)==a.frontSequence()&&
                    b.copySequence()==Scene3DInfo.next(a.copySequence())&&a.completed()==b.completed()&&(!a.copyPresent()||a.at(105)==b.at(105));
            case COPY_CLOSE:return sameCpu(a,b)&&!b.targetPresent()&&a.sameFrontReceipt(b)&&a.completed()==b.completed();
            default:return false;
        }
    }
    private boolean refusal(Command cmd,Scene3DInfo b){
        Scene3DInfo a=cmd.before;Kind kind=cmd.action.kind;
        if(!sameCpu(a,b)||a.completed()!=b.completed()||b.frontPresent()&&(!a.frontPresent()||!a.sameFrontReceipt(b)))return false;
        if(kind==Kind.STEP||kind==Kind.LOOK||kind==Kind.JUMP||kind==Kind.SHIFT||kind==Kind.TELEPORT||kind==Kind.STAGE||kind==Kind.COMMIT||kind==Kind.CANCEL||kind==Kind.TELEPORT_CURRENT)return quietRenderer(a,b);
        // Renderer errors may invalidate historical metadata or latch fault, never advance a successful receipt.
        if(b.targetPresent()&&(!a.targetPresent()||!a.sameTarget(b)))return false;
        if(b.copyPresent()&&(!a.copyPresent()||!a.sameCopyReceipt(b)))return false;
        return true;
    }
    /** Explicit normal retirement under exact current owning GL thread. */
    int releaseGl(Context c){
        Scene3DInfo a;synchronized(this){
            if(work||queued!=null||blocked()||!exactOwner(c)||state.fault()==2)return -4;
            work=true;fresh=null;latest=null;a=state;
        }
        Scene3DInfo pre=read(lease);
        if(pre==null||!pre.exact(a)){synchronized(this){work=false;if(pre!=null)authorityFault=true;}return -14;}
        int code;try{code=api.release(lease,c.generation);}catch(RuntimeException e){code=Integer.MIN_VALUE;}
        Scene3DInfo after=read(lease);
        synchronized(this){work=false;return retireResult(new RetireProof(a,c,code,false),after);}
    }
    /**
     * Trusted lifecycle callback ONLY after actual non-preserving EGL destruction/loss
     * proved by owning adapter. Never on timeout, failure to queue, mere unbind or
     * cached handle/model conjecture. This pure model cannot prove external EGL loss.
     */
    int contextActuallyLost(Context c){
        Scene3DInfo a;synchronized(this){
            if(work||queued!=null||context!=c||c==null||c.route!=this||state==null||state.generation()!=c.generation||blocked())return -4;
            work=true;fresh=null;latest=null;a=state;
        }
        Scene3DInfo pre=read(lease);
        if(pre==null||!pre.exact(a)){synchronized(this){work=false;if(pre!=null)authorityFault=true;}return -14;}
        int code;try{code=api.knownLost(lease,c.generation);}catch(RuntimeException e){code=Integer.MIN_VALUE;}
        Scene3DInfo after=read(lease);
        synchronized(this){work=false;return retireResult(new RetireProof(a,c,code,true),after);}
    }
    private int retireResult(RetireProof proof,Scene3DInfo b){
        Scene3DInfo a=proof.before;Context c=proof.context;int code=proof.code;
        if(b==null&&(code==0||knownNegative(code))){
            unresolvedRetire=proof;return -14; // no success UI or guessed retirement
        }
        if(b!=null&&a.exactCpu(b)&&b.lastGeneration()==c.generation){
            if(code==0&&b.generation()==0){state=b;context=null;return 0;}
            // Stale/wrong ContextLost and ordinary release refusal are exact
            // preflight failures. Actual uncertain cleanup may have retired
            // some GL names/target but never advances a verified receipt.
            if(knownNegative(code)&&b.exact(a)&&(proof.knownLost||code!=-13))return code;
            if(!proof.knownLost&&code==-13&&a.sameGeneration(b)&&b.fault()==2&&!b.frontEligible()&&
                    a.completed()==b.completed()&&b.at(66)==a.at(66)&&
                    (!b.frontPresent()||a.sameFrontReceipt(b))&&(!b.targetPresent()||a.sameTarget(b))&&
                    (!b.copyPresent()||a.sameCopyReceipt(b))){
                state=b;return code;
            }
        }
        authorityFault=true;return -14;
    }
    /** Exact read-only recovery after a known native retirement status but missing Info.
     * No fresh draw, no retry release/lost, never guess absence from null.
     */
    boolean reconcileRetirement(){
        RetireProof p;synchronized(this){if(work||queued!=null||authorityFault||unresolvedRetire==null)return false;work=true;p=unresolvedRetire;}
        Scene3DInfo b=read(p.before.lease());
        synchronized(this){work=false;if(b==null)return false;unresolvedRetire=null;retireResult(p,b);return !authorityFault&&unresolvedRetire==null;}
    }
    /** Explicit Ready/inactive close proposal. No hidden pending cancellation. */
    synchronized CpuTicket prepareClose(){
        if(!idle()||state==null||state.generation()!=0||context!=null||state.pending())return null;
        latest=null;latestCpu=null;return (CpuTicket)(queued=new CpuTicket(this,visit,state,0));
    }
    /** Exact explicit user-selected pending token after verified GL retirement. */
    synchronized CpuTicket prepareCancelRetired(long expectedTicket){
        if(!idle()||context!=null||state==null||state.generation()!=0||!state.pending()||pending==null||
                state.ticket()!=expectedTicket||pending.serial!=expectedTicket)return null;
        latest=null;latestCpu=null;return (CpuTicket)(queued=new CpuTicket(this,visit,state,expectedTicket));
    }
    /** Exact one-use CPU worker command with final current-visit proof before dispatch.
     * Return code is raw worker result, not an automatically publishable UI success.
     * Capture originating UI visit in any future UI callback.
     */
    int executeCpu(CpuTicket t){
        Scene3DInfo a;
        synchronized(this){if(!scope(t)||queued!=t||work||blocked()||context!=null||state!=t.before)return -4;queued=null;work=true;a=state;}
        Scene3DInfo pre=read(a.lease());
        synchronized(this){if(pre==null||!pre.exact(a)||!scope(t)){work=false;if(pre!=null&&!pre.exact(a))authorityFault=true;return -14;}}
        long code;try{code=t.cancelTicket==0?api.close(a.lease(),a.revision()):api.command(a.lease(),0,a,Action.simple(Kind.CANCEL));}catch(RuntimeException e){code=Long.MIN_VALUE;}
        Scene3DInfo b=t.cancelTicket==0&&code==0?null:read(a.lease());
        synchronized(this){
            work=false;
            if(t.cancelTicket==0&&code==0){lease=0;state=null;opened=null;pending=null;lastTargetSerial=0;fresh=null;latest=null;return cpuOutcome(t,0);}
            if(t.cancelTicket==0&&knownNegative(code)&&b!=null&&b.exact(a))return cpuOutcome(t,(int)code);
            if(t.cancelTicket>0&&b!=null&&a.sameGeneration(b)&&a.sameCommitted(b)&&((code==0&&!b.pending())||knownNegative(code)&&a.samePending(b))){
                state=b;if(code==0)pending=null;return cpuOutcome(t,(int)code);
            }
            // A missing report is not authority to recreate, fall back or infer no owner.
            authorityFault=true;return -14;
        }
    }
    private int cpuOutcome(CpuTicket t,int code){
        if(scope(t))latestCpu=new CpuReceipt(this,t,code,state);
        return code;
    }
    /** UI-only publication token: exact originating visit, ticket and immutable current snapshot. */
    synchronized CpuReceipt takeCpuCompletion(CpuTicket t){
        if(latestCpu==null||latestCpu.route!=this||latestCpu.ticket!=t||!scope(t)||latestCpu.snapshot!=state||blocked())return null;
        CpuReceipt r=latestCpu;latestCpu=null;return r;
    }
}
