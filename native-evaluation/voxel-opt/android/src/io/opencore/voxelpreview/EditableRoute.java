package io.opencore.voxelpreview;
import static io.opencore.voxelpreview.EditableNativeContract.*;

/** Pure actual-JNI adapter: authoritative durable CPU lease, fresh frame epoch and exact GL retirement.
 * No locks across native calls. Caller serializes GL or inactive disk worker side effects.
 */
final class EditableRoute {
    enum Command { SELECT,EDIT,MOVE,SAVE,RECONCILE,DISCARD,PREPARE_ABANDON }
    static final class Context {
        final long session,generation;volatile boolean ready,failed,first,retiredStopped;volatile int width,height;
        private Context(long session,long generation){this.session=session;this.generation=generation;}
    }
    static final class Request {
        final Command command;final Context context;final Info base;final int value,x,z;final long epoch;
        private Info before;private boolean dispatched;private long dispatchEpoch;
        private Request(Command cmd,Context c,Info b,int val,int x,int z,long e){command=cmd;context=c;base=b;value=val;this.x=x;this.z=z;epoch=e;}
    }
    static final class Consent {
        private final EditableRoute owner;final Command command;final Info stamp;final long epoch;final int x,z;private boolean used;
        private Consent(EditableRoute owner,Command command,Info stamp,long epoch,int x,int z){this.owner=owner;this.command=command;this.stamp=stamp;this.epoch=epoch;this.x=x;this.z=z;}
    }
    static final class Result {
        final int status;final boolean confirmed,visible;final long token;
        private Result(int s,boolean c,boolean v,long t){status=s;confirmed=c;visible=v;token=t;}
    }
    private final Api api;
    private volatile long session;
    private volatile Info state,latest;
    private volatile Context context,retired;
    private volatile long epoch,expectedFrames,abandonToken;
    private volatile boolean foreground,framesKnown,closing,closed,opening,openAttempted,ownerWork,inactiveProof,authorityFault,attachAllowed=true;
    private volatile Request pending,unknown;private boolean requestedCreate;private int requestedX,requestedZ;
    private Info abandonStamp;private long abandonEpoch;
    private boolean abandonClose;
    private volatile int lastError=OK;
    EditableRoute(Api api){if(api==null)throw new IllegalArgumentException();this.api=api;}
    long session(){return session;}Info info(){return state;}Info frameInfo(){return latest;}Context context(){return context;}
    int error(){return lastError;}boolean uncertain(){return unknown!=null;}long abandonToken(){return abandonToken;}
    boolean closing(){return closing;}boolean closed(){return closed;}boolean authorityFault(){return authorityFault;}
    private Info read(long s){try{return checked(api.info(s),s);}catch(RuntimeException|LinkageError unavailable){return null;}}
    private synchronized void invalidate(){epoch++;latest=null;framesKnown=false;if(context!=null)context.first=false;}
    private synchronized void failContext(Context c,int status){if(context==c){c.failed=true;c.ready=false;invalidate();lastError=status;}}
    private static boolean primaryOpen(Info i,boolean create,int x,int z){
        return i!=null&&i.gen==0&&i.lastGen==0&&i.op==1&&i.live==i.saved&&i.blocked==0&&i.window==1&&i.selected==1&&i.frames==0&&!i.draw&&i.x==x&&i.z==z&&i.spawn(x,z)&&i.initialAngles()&&(!create||(i.live==1&&i.entries==0));
    }
    int openWorker(boolean create,int x,int z){
        synchronized(this){if(openAttempted||opening||closing||session!=0||!center(x,z))return BAD_INPUT;openAttempted=true;opening=true;requestedCreate=create;requestedX=x;requestedZ=z;}
        long s;try{s=api.open(create,x,z);}catch(RuntimeException|LinkageError unavailable){s=INTERNAL;}
        Info actual=s>0?read(s):null;
        synchronized(this){
            opening=false;if(s>0)session=s;
            if(s<=0){lastError=s<0&&s>=Integer.MIN_VALUE?(int)s:INTERNAL;return lastError;}
            if(!primaryOpen(actual,create,x,z)){state=null;if(actual!=null)authorityFault=true;lastError=INTERNAL;return INTERNAL;}
            state=actual;expectedFrames=actual.frames;inactiveProof=true;lastError=OK;return OK;
        }
    }
    synchronized boolean needsOpenRefresh(){return openAttempted&&!opening&&!ownerWork&&!closing&&!authorityFault&&session>0&&state==null&&context==null&&retired==null;}
    /** Positive exact native lease but temporarily missing initial report: fresh read-only proof, never reopen/create. */
    boolean refreshOpen(){
        final long s; synchronized(this){if(!needsOpenRefresh())return false;ownerWork=true;s=session;}
        Info actual=read(s);
        synchronized(this){
            ownerWork=false;if(actual==null)return false;
            if(!primaryOpen(actual,requestedCreate,requestedX,requestedZ)){authorityFault=true;lastError=INTERNAL;return false;}
            state=actual;expectedFrames=actual.frames;inactiveProof=true;lastError=OK;return true;
        }
    }
    synchronized void foreground(boolean active){
        if(foreground!=active){foreground=active&&!closing;invalidate();if(pending!=null&&!pending.dispatched)pending=null;if(!foreground&&!abandonClose){abandonToken=0;abandonStamp=null;}}
    }
    /** Explicit Activity surface start/resume authorization; pause revokes late onSurfaceCreated dispatch. */
    synchronized void allowAttach(){if(!closing&&!authorityFault&&unknown==null)attachAllowed=true;}
    /** Actual new onSurfaceCreated. Previous obsolete surface may be retired ONLY here or knownStopped. */
    Context attachContext(){
        final long s;final Context old;
        synchronized(this){
            if(!attachAllowed||session<=0||state==null||closing||ownerWork||pending!=null||unknown!=null||authorityFault)return null;
            if(context!=null){retired=context;context=null;}old=retired;if(old!=null)old.retiredStopped=true;
            ownerWork=true;s=session;abandonToken=0;abandonStamp=null;invalidate();
        }
        try{
            Info before=read(s);if(before==null){lastError=INTERNAL;return null;}if(state==null||!before.sameLogical(state)){lastError=INTERNAL;authorityFault=true;return null;}
            if(before.gen!=0){
                if(old==null||old.generation!=before.gen||!old.retiredStopped){lastError=STALE_CONTEXT;return null;}
                int r=api.contextLost(s,old.generation);Info after=read(s);
                if(r!=OK||after==null||after.gen!=0||!after.sameLogical(before)||!after.samePose(before)||after.frames!=before.frames){lastError=STALE_CONTEXT;return null;}
                before=after;
            }
            if(before.lastGen==Long.MAX_VALUE){lastError=INTERNAL;return null;}
            Context c=new Context(s,before.lastGen+1);
            synchronized(this){if(closing||!attachAllowed)return null;context=c;retired=null;state=before;inactiveProof=false;}
            int r=api.create(s,c.generation);Info after=read(s);
            synchronized(this){
                if(context!=c){c.failed=true;return c;}
                if(r!=OK||after==null||after.gen!=c.generation||after.lastGen!=c.generation||!after.sameLogical(before)||!after.samePose(before)||after.frames!=before.frames||after.draw){c.failed=true;lastError=r==OK?INTERNAL:r;invalidate();return c;}
                state=after;expectedFrames=after.frames;framesKnown=true;c.ready=true;c.first=false;lastError=OK;return c;
            }
        }catch(RuntimeException|LinkageError unavailable){lastError=INTERNAL;return null;}
        finally{synchronized(this){ownerWork=false;}}
    }
    synchronized boolean resize(Context c,int w,int h){
        if(c==null||context!=c||!c.ready||c.failed||closing)return false;
        if(pending!=null&&!pending.dispatched)pending=null;invalidate();
        if(!size(w,h)){c.width=c.height=0;return false;}
        c.width=w;c.height=h;return true;
    }
    boolean canDraw(Context c){return c!=null&&context==c&&foreground&&!closing&&!authorityFault&&c.ready&&!c.failed&&c.width>0&&c.height>0&&pending==null&&unknown==null&&abandonToken==0&&state!=null;}
    boolean canWalk(Context c){return canDraw(c)&&c.first;}
    boolean canEdit(Context c){Info a=state;return canWalk(c)&&a!=null&&a.blocked==0;}
    boolean canShift(Context c){Info a=state;return canEdit(c)&&!a.dirty;}
    boolean canDisk(Context c){Info a=state;return foreground&&!closing&&!authorityFault&&!ownerWork&&pending==null&&unknown==null&&abandonToken==0&&a!=null&&((c==null&&context==null&&retired==null&&a.gen==0)||(c!=null&&context==c&&c.ready&&!c.failed));}
    /** Each actual status0 draw increments primitive cumulative frame serial. Mandatory fresh Info
     * first/after epoch, sparse samples, and immediately before side effects; no idle read/alloc otherwise.
     */
    int frame(Context c,float dt,float x,float z,float yaw,float pitch,boolean jump,boolean sample){
        if(!canDraw(c))return SKIP;
        if(!controls(dt,x,z,yaw,pitch)){failContext(c,BAD_INPUT);return BAD_INPUT;}
        final long dispatchEpoch=epoch;final boolean first=!c.first;
        if(!framesKnown){
            Info observed=read(c.session);
            synchronized(this){
                if(!canDraw(c)||dispatchEpoch!=epoch)return SKIP;
                if(observed==null||state==null||observed.gen!=c.generation||!observed.sameLogical(state)){failContext(c,INTERNAL);return INTERNAL;}
                state=observed;expectedFrames=observed.frames;framesKnown=true;
            }
        }
        final long baseFrame;synchronized(this){if(!canDraw(c)||dispatchEpoch!=epoch)return SKIP;baseFrame=expectedFrames;}if(baseFrame==Long.MAX_VALUE){failContext(c,INTERNAL);return INTERNAL;}
        if(first){dt=x=z=yaw=pitch=0;jump=false;}
        int r;try{r=api.frame(c.session,c.generation,dt,x,z,yaw,pitch,jump,c.width,c.height);}catch(RuntimeException|LinkageError unavailable){r=INTERNAL;}
        if(r!=OK){failContext(c,r<0?r:INTERNAL);return r<0?r:INTERNAL;}
        Info actual=(first||sample)?read(c.session):null;
        synchronized(this){
            if(context!=c||!foreground||dispatchEpoch!=epoch||closing){framesKnown=false;return SKIP;}
            expectedFrames=baseFrame+1;framesKnown=true;
            if(first||sample){
                if(actual==null||actual.gen!=c.generation||!actual.sameLogical(state)||actual.frames!=expectedFrames||!actual.draw){failContext(c,INTERNAL);return INTERNAL;}
                state=latest=actual;c.first=true;
            }
        }
        return OK;
    }
    synchronized Consent consent(Command cmd,int x,int z){
        Info a=state;if(a==null||!foreground||closing||authorityFault||pending!=null||unknown!=null||abandonToken!=0||(cmd!=Command.DISCARD&&cmd!=Command.PREPARE_ABANDON)||!center(x,z))return null;
        return new Consent(this,cmd,a,epoch,x,z);
    }
    private boolean accepted(Consent t,Command cmd,Info a,int x,int z){return t!=null&&!t.used&&t.owner==this&&t.command==cmd&&t.epoch==epoch&&t.x==x&&t.z==z&&a.sameLogical(t.stamp);}
    synchronized Request prepare(Command cmd,Context c,int value,int x,int z,Consent consent){
        Info a=state;if(cmd==null||a==null||closing||authorityFault||pending!=null||unknown!=null||ownerWork||abandonToken!=0)return null;
        switch(cmd){
            case SELECT:if(!canEdit(c)||value<1||value>7)return null;break;
            case EDIT:if(!canEdit(c)||(value!=REMOVE&&value!=PLACE)||a.live==Long.MAX_VALUE)return null;break;
            case MOVE:if(!canShift(c)||!center(x,z)||(value!=KEEP_POSE&&value!=TELEPORT)||a.window==Long.MAX_VALUE)return null;break;
            case SAVE:if(!canDisk(c)||!a.dirty||a.blocked!=0||a.op==Long.MAX_VALUE)return null;break;
            case RECONCILE:if(!canDisk(c)||a.blocked==0||a.op==Long.MAX_VALUE)return null;break;
            case DISCARD:if(!canDisk(c)||!center(x,z)||!accepted(consent,cmd,a,x,z)||a.op==Long.MAX_VALUE||a.window==Long.MAX_VALUE)return null;break;
            case PREPARE_ABANDON:if(!canDisk(c)||a.blocked==0||!accepted(consent,cmd,a,x,z))return null;break;
        }
        if(cmd==Command.DISCARD||cmd==Command.PREPARE_ABANDON)consent.used=true;
        return pending=new Request(cmd,c,a,value,x,z,epoch);
    }
    synchronized void cancel(Request r){if(r!=null&&r==pending&&!r.dispatched)pending=null;}
    private boolean interactive(Command c){return c==Command.SELECT||c==Command.EDIT||c==Command.MOVE;}
    private static boolean fixed(Info b,Info a){return a!=null&&b.sameWindow(a)&&b.samePose(a)&&b.frames==a.frames;}
    private static boolean sameData(Info b,Info a){return a!=null&&b.live==a.live&&b.samePrior(a)&&b.samePending(a)&&b.entries==a.entries;}
    private static boolean exactGen(Info a,Info b){return a!=null&&a.session==b.session&&a.gen==b.gen&&a.lastGen==b.lastGen;}
    private boolean receiptGen(Info a,Info b,boolean inactive){return exactGen(a,b)||(inactive&&inactiveProof&&a!=null&&b!=null&&context==null&&retired==null&&a.session==b.session&&a.gen==0&&b.gen>0&&a.lastGen==b.lastGen);}
    private boolean success(Request q,Info a,boolean inactive){
        Info b=q.before;if(b==null||!receiptGen(a,b,inactive)||a.frames!=b.frames)return false;
        switch(q.command){
            case SELECT:return fixed(b,a)&&sameData(b,a)&&a.op==b.op&&a.selected==q.value;
            case EDIT:return fixed(b,a)&&a.op==b.op&&a.live==b.live+1&&a.samePrior(b)&&a.samePending(b)&&a.selected==b.selected&&!a.draw&&a.receipt&&a.editRev==a.live&&
                (q.value==REMOVE?a.before>0&&a.after==0:a.before==0&&a.after==b.selected);
            case MOVE:return sameData(b,a)&&a.op==b.op&&a.selected==b.selected&&a.window==b.window+1&&a.x==q.x&&a.z==q.z&&!a.draw&&
                (q.value==KEEP_POSE?b.samePose(a):a.spawn(q.x,q.z)&&b.sameAngles(a)&&a.vertical==0);
            case SAVE:return fixed(b,a)&&a.op==b.op+1&&a.live==b.live&&a.saved==a.live&&a.verified==a.live&&a.blocked==0&&a.pending==0&&a.entries==b.entries&&a.selected==b.selected;
            case RECONCILE:return fixed(b,a)&&a.op==b.op+1&&a.live==b.live&&a.entries==b.entries&&a.selected==b.selected&&a.blocked==0&&a.pending==0&&(a.samePrior(b)||a.candidateBecamePrimary(b));
            case DISCARD:return a.op==b.op+1&&a.window==b.window+1&&a.x==q.x&&a.z==q.z&&a.live==a.saved&&a.verified==a.saved&&a.blocked==0&&a.pending==0&&a.selected==1&&!a.draw&&a.spawn(q.x,q.z)&&a.initialAngles()&&(a.samePrior(b)||a.candidateBecamePrimary(b));
            case PREPARE_ABANDON:return fixed(b,a)&&a.sameLogical(b);
            default:return false;
        }
    }
    private boolean refused(Request q,Info a,boolean inactive){
        Info b=q.before;if(b==null||!receiptGen(a,b,inactive)||!fixed(b,a))return false;
        if(a.sameLogical(b))return true;
        // Native disk operation may advance op and latch pending/recovery on failure, but never
        // replaces live world on refusal; prior verified digest/horizon remain exact.
        return (q.command==Command.SAVE||q.command==Command.RECONCILE||q.command==Command.DISCARD)&&a.op==b.op+1&&a.live==b.live&&a.samePrior(b)&&a.entries==b.entries&&a.selected==b.selected;
    }
    Result execute(Request q){
        if(q==null)return new Result(SKIP,false,false,0);
        Info before=read(q.base.session);long g;
        synchronized(this){
            if(pending!=q||q.dispatched||closing||unknown!=null||!foreground||q.epoch!=epoch||context!=q.context||state==null||!state.sameLogical(q.base)){if(pending==q&&!q.dispatched)pending=null;return new Result(SKIP,false,false,0);}
            g=q.context==null?0:q.context.generation;
            if(before==null||before.gen!=g||!before.sameLogical(q.base)||(interactive(q.command)&&(!q.context.first||!framesKnown||before.frames!=expectedFrames||!before.draw))){
                pending=null;lastError=STALE;invalidate();return new Result(STALE,false,true,0);
            }
            state=before;q.before=before;q.dispatched=true;invalidate();q.dispatchEpoch=epoch;
        }
        int r;long t=0;
        try{switch(q.command){
            case SELECT:r=api.select(before.session,g,q.value);break;
            case EDIT:r=api.edit(before.session,g,before.live,before.op,before.window,q.value);break;
            case MOVE:r=api.move(before.session,g,before.live,before.op,before.window,q.x,q.z,q.value);break;
            case SAVE:r=api.save(before.session,g,before.live,before.op,before.oldDigest());break;
            case RECONCILE:r=api.reconcile(before.session,g,before.live,before.op);break;
            case DISCARD:r=api.discard(before.session,g,before.live,before.op,true,q.x,q.z);break;
            case PREPARE_ABANDON:t=api.prepareAbandon(before.session,before.live,before.op);r=t>0?OK:t<0&&t>=Integer.MIN_VALUE?(int)t:INTERNAL;break;
            default:r=INTERNAL;
        }}catch(RuntimeException|LinkageError unavailable){r=INTERNAL;}
        Info actual=read(before.session);
        synchronized(this){
            if(pending!=q||!q.dispatched)return new Result(SKIP,false,false,0);
            pending=null;boolean visible=context==q.context&&foreground&&!closing&&q.dispatchEpoch==epoch;
            boolean confirmed=(r==OK&&success(q,actual,false))||(r!=OK&&refused(q,actual,false));
            if(confirmed){
                state=actual;expectedFrames=actual.frames;lastError=r;
                if(q.command==Command.PREPARE_ABANDON&&r==OK&&t>0){if(visible){abandonToken=t;abandonStamp=actual;abandonEpoch=epoch;}}
                return new Result(r,true,visible,t);
            }
            unknown=q;latest=null;lastError=r==OK?INTERNAL:r;return new Result(lastError,false,visible,0);
        }
    }
    /** Read-only explicit reconciliation of an unconfirmed actual command; accept exact recognized before/after only. */
    boolean refreshUnknown(){
        final Request q=unknown;if(q==null||pending!=null||ownerWork)return false;Info actual=read(q.base.session);
        synchronized(this){
            if(unknown!=q||q.before==null||actual==null||pending!=null||ownerWork)return false;
            // Context retirement may legitimately clear generation; reconcile CPU stamp and receipt under exact lease.
            boolean ok=success(q,actual,true)||refused(q,actual,true);
            if(!ok&&inactiveProof&&context==null&&retired==null&&actual.gen==0&&actual.lastGen==q.before.lastGen&&q.before.session==actual.session&&q.before.sameLogical(actual)&&q.before.samePose(actual)&&q.before.frames==actual.frames)ok=true;
            if(!ok)return false;state=actual;unknown=null;invalidate();lastError=OK;return true;
        }
    }
    synchronized boolean cancelAbandon(){if(abandonToken==0||closing)return false;abandonToken=0;abandonStamp=null;invalidate();return true;}
    synchronized boolean confirmAbandon(long token,Info exact){
        if(token<=0||token!=abandonToken||abandonEpoch!=epoch||abandonStamp==null||exact==null||!abandonStamp.sameLogical(exact)||state==null||!state.sameLogical(abandonStamp)||state.blocked==0||pending!=null||unknown!=null||!foreground)return false;
        abandonClose=true;closing=true;invalidate();return true;
    }
    synchronized boolean requestClose(){
        if(state==null||authorityFault||state.dirty||state.blocked!=0||pending!=null||unknown!=null||abandonToken!=0||!foreground||closing)return false;
        closing=true;invalidate();return true;
    }
    synchronized Context pause(){
        attachAllowed=false;foreground(false);invalidate();if(pending!=null&&!pending.dispatched)pending=null;
        if(context!=null){retired=context;context=null;}return retired;
    }
    private synchronized boolean recordInactive(Info actual){
        if(actual==null||actual.session!=session||actual.gen!=0)return false;
        inactiveProof=true;retired=null;framesKnown=false;latest=null;
        if(unknown!=null)return true; // exact recognized command settlement only via refreshUnknown
        if(state==null||!actual.sameLogical(state)){authorityFault=true;lastError=INTERNAL;return false;}
        state=actual;return !authorityFault;
    }
    boolean releaseGl(Context old){
        synchronized(this){if(old==null||old!=retired||context!=null||old.retiredStopped||ownerWork||pending!=null)return false;ownerWork=true;}
        try{
            Info b=read(old.session);if(b==null)return false;
            if(b.gen==0)return recordInactive(b);
            if(b.gen!=old.generation)return false;
            int r=api.release(old.session,old.generation);Info a=read(old.session);
            if(r!=OK||a==null||a.gen!=0||!a.sameLogical(b)||!a.samePose(b)||a.frames!=b.frames)return false;
            return recordInactive(a);
        }catch(RuntimeException|LinkageError unavailable){return false;}
        finally{synchronized(this){ownerWork=false;}}
    }
    synchronized void knownStopped(Context old){
        if(old!=null&&retired==old){old.retiredStopped=true;if(pending!=null&&pending.dispatched&&pending.context==old){unknown=pending;pending=null;invalidate();}}
    }
    /** Actual inactive proof after known non-preserving pause or exact replacement surface only. Retain CPU dirty. */
    boolean parkWorker(){
        final long s;final Context old;
        synchronized(this){if(opening||ownerWork||context!=null||pending!=null)return false;s=session;if(s==0)return true;old=retired;ownerWork=true;}
        try{
            Info b=read(s);if(b==null)return false;
            if(b.gen!=0){
                if(old==null||!old.retiredStopped||old.generation!=b.gen)return false;
                int r=api.contextLost(s,old.generation);Info a=read(s);
                if(r!=OK||a==null||a.gen!=0||!a.sameLogical(b)||!a.samePose(b)||a.frames!=b.frames)return false;
                b=a;
            }
            return recordInactive(b);
        }catch(RuntimeException|LinkageError unavailable){return false;}
        finally{synchronized(this){ownerWork=false;}}
    }
    synchronized boolean canResumeParked(){return needsOpenRefresh()||session>0&&!closing&&!authorityFault&&!ownerWork&&!opening&&pending==null&&context==null&&retired==null&&inactiveProof&&state!=null;}
    /** Only explicit accepted clean-close or confirmed unresolved-abandon. No silent dirty teardown. */
    boolean closeWorker(){
        if(!closing||authorityFault||!parkWorker())return false;
        Info a=state;long s=session;if(s==0){closed=true;return true;}
        if(a==null||a.gen!=0||unknown!=null)return false;
        int r;final boolean abandoning=abandonClose;
        try{
            if(abandonClose){if(abandonToken<=0||abandonStamp==null||!a.sameLogical(abandonStamp))return false;r=api.abandon(s,abandonToken,true);}
            else {if(a.dirty||a.blocked!=0)return false;r=api.close(s,a.live,a.op);}
        }catch(RuntimeException|LinkageError unavailable){r=INTERNAL;}
        if(r!=OK){synchronized(this){closing=false;abandonClose=false;abandonToken=0;abandonStamp=null;lastError=r;}Info fresh=read(s);if(fresh!=null){synchronized(this){
            boolean closeReadback=!abandoning&&a.blocked==0&&a.pending==0&&fresh.blocked==2&&fresh.pending==0&&a.session==fresh.session&&fresh.gen==0&&a.gen==0&&a.lastGen==fresh.lastGen&&a.op==fresh.op&&a.live==fresh.live&&a.samePrior(fresh)&&a.sameWindow(fresh)&&a.samePose(fresh)&&a.frames==fresh.frames&&a.entries==fresh.entries&&a.selected==fresh.selected;
            if(state!=null&&(fresh.sameLogical(state)||closeReadback))state=fresh;else authorityFault=true;
        }}return false;}
        synchronized(this){closed=true;session=0;state=latest=null;retired=context=null;return true;}
    }
}
