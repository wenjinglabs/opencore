package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** Android-independent production-shaped coordinator; native owns CPU world/controller and GLES.
 * Synchronized only for lifecycle/terminal transitions, never held across a native call. Normal
 * successful unsampled frame is primitive work with no allocation or extra native status query. */
final class StreamingRoute {
    static final class Context {
        final long session,generation;
        volatile boolean ready,first,failed,retiredStopped;
        volatile int width,height;
        private Context(long session,long generation){this.session=session;this.generation=generation;}
    }
    static final class Move {
        final Context context;final Info base;final int x,z,mode;
        private boolean committing;private Info dispatchedBefore;
        private Move(Context context,Info base,int x,int z,int mode){this.context=context;this.base=base;this.x=x;this.z=z;this.mode=mode;}
    }
    static final class MoveResult {
        final int status;final boolean visible,confirmed;
        private MoveResult(int status,boolean visible,boolean confirmed){this.status=status;this.visible=visible;this.confirmed=confirmed;}
    }
    private final Api api;
    private volatile long session;
    private long nextGeneration;
    private boolean opening,openAttempted;
    private volatile boolean foreground,closing;
    private volatile Context context,retired;
    private volatile Info committed,latest;
    private volatile Move pending,uncertain;
    private volatile int error=OK;
    StreamingRoute(Api api){if(api==null)throw new IllegalArgumentException("api");this.api=api;}
    long session(){return session;}
    Info info(){return latest;}
    Context context(){return context;}
    int error(){return error;}
    boolean uncertain(){return uncertain!=null;}
    private Info read(long s){try{return checked(api.info(s),s);}catch(RuntimeException|LinkageError unavailable){return null;}}
    private static boolean samePose(Info a,Info b){
        return a!=null&&b!=null&&Double.doubleToRawLongBits(a.positionX)==Double.doubleToRawLongBits(b.positionX)&&
            Double.doubleToRawLongBits(a.positionY)==Double.doubleToRawLongBits(b.positionY)&&Double.doubleToRawLongBits(a.positionZ)==Double.doubleToRawLongBits(b.positionZ)&&
            Float.floatToRawIntBits(a.yaw)==Float.floatToRawIntBits(b.yaw)&&Float.floatToRawIntBits(a.pitch)==Float.floatToRawIntBits(b.pitch);
    }
    private static boolean sameAngles(Info a,Info b){return a!=null&&b!=null&&Float.floatToRawIntBits(a.yaw)==Float.floatToRawIntBits(b.yaw)&&Float.floatToRawIntBits(a.pitch)==Float.floatToRawIntBits(b.pitch);}
    /** Explicit launcher handoff's only CPU creation, worker thread. */
    int openWorker(){
        synchronized(this){if(closing||openAttempted||session!=0)return STALE_SESSION;openAttempted=true;opening=true;}
        long s;
        try{s=api.open(SEED,INITIAL_X,INITIAL_Z);}catch(RuntimeException|LinkageError unavailable){s=INTERNAL;}
        Info initial=s>0?read(s):null;
        int result=s<=0?(s>=Integer.MIN_VALUE&&s<0?(int)s:INTERNAL):
            initial!=null&&initial.generation==0&&initial.revision==1&&initial.x==INITIAL_X&&initial.z==INITIAL_Z&&!initial.frameValid&&initial.frames==0?OK:INTERNAL;
        boolean cleanup=false;
        synchronized(this){
            opening=false;
            if(s>0){session=s;if(result==OK&&!closing){committed=latest=initial;error=OK;return OK;}cleanup=true;}
            error=closing?STALE_SESSION:result;
        }
        if(cleanup)closeWorker();return closing?STALE_SESSION:result;
    }
    synchronized void foreground(boolean active){foreground=active&&!closing;if(!foreground)cancelBeforeDispatch();}
    private void cancelBeforeDispatch(){if(pending!=null&&!pending.committing)pending=null;}
    private synchronized Context reserveContext(){
        if(closing||session<=0||committed==null||nextGeneration==Long.MAX_VALUE)return null;
        cancelBeforeDispatch();
        if(context!=null){retired=context;context=null;}
        if(retired!=null)retired.retiredStopped=true; // new actual onSurfaceCreated proves obsolete lifetime
        if(pending!=null&&pending.committing)return null; // serialize actual native transaction
        Context c=new Context(session,++nextGeneration);context=c;return c;
    }
    /** Called from actual onSurfaceCreated, so prior context is known retired/lost.
     * Session identity is the native handle; reattach must preserve freshly read actual pose/window.
     */
    Context attachContext(){
        Context c=reserveContext();if(c==null){error=STALE_CONTEXT;latest=null;return null;}
        Info before=read(c.session);
        synchronized(this){
            if(context!=c||closing){c.failed=true;return c;}
            if(!reconcileBeforeAttach(before)){c.failed=true;latest=null;error=INTERNAL;return c;}
        }
        if(before.generation!=0){
            Context old=retired;
            if(old==null||old.session!=c.session||old.generation!=before.generation||!old.retiredStopped){failContext(c,STALE_CONTEXT);return c;}
            int abandon;
            try{abandon=api.abandon(old.session,old.generation);}catch(RuntimeException|LinkageError unavailable){abandon=INTERNAL;}
            Info afterAbandon=read(c.session);
            if((abandon!=OK&&abandon!=STALE_CONTEXT)||afterAbandon==null||afterAbandon.generation!=0||!before.sameWindow(afterAbandon)||!samePose(before,afterAbandon)){
                failContext(c,abandon==OK?INTERNAL:abandon);return c;
            }
            before=afterAbandon;
        }
        if(context!=c||closing){c.failed=true;return c;}
        int status;
        try{status=api.rendererCreate(c.session,c.generation);}catch(RuntimeException|LinkageError unavailable){status=INTERNAL;}
        Info after=status==OK?read(c.session):null;
        synchronized(this){
            if(context!=c||closing){c.failed=true;return c;}
            if(status!=OK||after==null||after.generation!=c.generation||!before.sameWindow(after)||!samePose(before,after)||after.frameValid||after.frames!=before.frames){
                c.failed=true;latest=null;error=status==OK?INTERNAL:status;return c;
            }
            committed=latest=after;retired=null;c.ready=true;c.first=false;error=OK;
        }
        return c;
    }
    private boolean reconcileBeforeAttach(Info actual){
        if(actual==null||committed==null||actual.session!=session)return false;
        Move unresolved=uncertain;
        if(unresolved!=null){
            Info before=unresolved.dispatchedBefore;if(before==null||actual.frames!=before.frames)return false;
            boolean retained=actual.sameWindow(before)&&samePose(before,actual);
            boolean moved=actual.nextWindow(before,unresolved.x,unresolved.z)&&!actual.frameValid&&
                (unresolved.mode==KEEP_POSE?samePose(before,actual):sameAngles(before,actual));
            if(!retained&&!moved)return false;
            committed=latest=actual;uncertain=null;return true;
        }
        if(!actual.sameWindow(committed))return false;
        committed=latest=actual;return true;
    }
    private synchronized void failContext(Context c,int status){if(context==c){c.failed=true;c.ready=false;c.first=false;latest=null;error=status;}}
    synchronized boolean resize(Context c,int width,int height){
        if(c==null||c!=context||!c.ready||c.failed||closing)return false;
        cancelBeforeDispatch();c.first=false;latest=null;
        if(!size(width,height)){c.width=c.height=0;return false;}
        c.width=width;c.height=height;return true;
    }
    boolean canDraw(Context c){return c!=null&&context==c&&foreground&&!closing&&c.ready&&!c.failed&&c.width>0&&c.height>0&&committed!=null&&uncertain==null&&pending==null;}
    boolean canWalk(Context c){return canDraw(c)&&c.first;}
    /** GL thread. No extra JNI read/Java allocation except mandatory first and caller's sparse sample. */
    int frame(Context c,float dt,float strafe,float forward,float yaw,float pitch,boolean sample){
        if(!canDraw(c))return SKIPPED;
        if(!controls(dt,strafe,forward,yaw,pitch))return BAD_INPUT;
        if(!c.first){dt=0;strafe=forward=yaw=pitch=0;}
        int status;
        try{status=api.frame(c.session,c.generation,dt,strafe,forward,yaw,pitch,c.width,c.height);}catch(RuntimeException|LinkageError unavailable){status=INTERNAL;}
        if(status!=OK){failContext(c,status);return status;}
        if(c.first&&!sample)return OK;
        Info actual=read(c.session);
        synchronized(this){
            if(context!=c||closing||!foreground)return SKIPPED;
            if(actual==null||committed==null||!actual.sameWindow(committed)||actual.generation!=c.generation||!actual.frameValid||actual.frames<=committed.frames){
                failContext(c,INTERNAL);return INTERNAL;
            }
            committed=latest=actual;c.first=true;
        }
        return OK;
    }
    /** Explicit diagnostic action on GL thread. Fresh read, never an idle poll or stale UI sample. */
    Info diagnosticSnapshot(Context c){
        if(!canWalk(c))return null;
        Info actual=read(c.session);
        synchronized(this){
            if(!canWalk(c))return null;
            if(actual==null||committed==null||!actual.sameWindow(committed)||actual.generation!=c.generation||!actual.frameValid||actual.frames<committed.frames){
                failContext(c,INTERNAL);return null;
            }
            return actual;
        }
    }
    synchronized Move prepareMove(Context c,int x,int z,int mode){
        if(!canWalk(c)||!center(x,z)||!mode(mode)||committed.revision==Long.MAX_VALUE)return null;
        pending=new Move(c,committed,x,z,mode);return pending;
    }
    synchronized boolean cancelMove(Move m){if(m==null||m!=pending||m.committing)return false;pending=null;return true;}
    /** Exact active GL side-effect authorization; settle native result even after foreground loss. */
    MoveResult executeMove(Move m){
        if(m==null)return new MoveResult(SKIPPED,false,false);
        // Last UI-sampled Info can be older than an already authorized native frame. Re-read
        // actual pose/frames on GL after pending froze further frame dispatch; no mutation yet.
        Info before=read(m.context.session);
        synchronized(this){
            if(m!=pending||m.committing||context!=m.context||!foreground||closing||!m.context.ready||m.context.failed||!m.context.first||committed==null||!m.base.sameWindow(committed)||uncertain!=null){
                if(m==pending&&!m.committing)pending=null;return new MoveResult(SKIPPED,false,false);
            }
            if(before==null||before.generation!=m.context.generation||!before.sameWindow(m.base)){
                pending=null;failContext(m.context,INTERNAL);return new MoveResult(INTERNAL,true,false);
            }
            committed=latest=before;m.dispatchedBefore=before;m.committing=true;
        }
        int result;
        try{result=api.move(m.context.session,m.context.generation,m.x,m.z,m.mode);}catch(RuntimeException|LinkageError unavailable){result=INTERNAL;}
        Info actual=read(m.context.session);
        synchronized(this){
            if(m!=pending||!m.committing)return new MoveResult(SKIPPED,false,false);
            pending=null;boolean visible=context==m.context&&foreground&&!closing;
            boolean usable=actual!=null&&actual.session==m.context.session&&actual.generation==m.context.generation;
            if(result==OK&&usable&&actual.nextWindow(before,m.x,m.z)&&!actual.frameValid&&actual.frames==before.frames&&
                (m.mode==KEEP_POSE?samePose(before,actual):sameAngles(before,actual))){
                committed=latest=actual;m.context.first=false;error=OK;return new MoveResult(OK,visible,true);
            }
            if((result==MOVE_REFUSED||result==NO_CHANGE||result==BAD_INPUT)&&usable&&actual.sameWindow(before)&&samePose(before,actual)&&actual.frames==before.frames){
                committed=latest=actual;if(!actual.frameValid)m.context.first=false;error=result;return new MoveResult(result,visible,true);
            }
            uncertain=m;latest=null;m.context.first=false;error=result==OK?INTERNAL:result;
            return new MoveResult(error,visible,false);
        }
    }
    /** Known GL pause/retirement; disables all draws before queueing exact GL release. */
    synchronized Context pause(){foreground=false;cancelBeforeDispatch();if(context!=null){retired=context;context=null;}return retired;}
    void releaseGl(Context old){
        synchronized(this){if(old==null||retired!=old||context!=null||pending!=null&&pending.committing)return;}
        int status;try{status=api.release(old.session,old.generation);}catch(RuntimeException|LinkageError unavailable){status=INTERNAL;}
        Info actual=status==OK?read(old.session):null;
        synchronized(this){
            if(retired!=old||context!=null)return;
            if(status==OK&&actual!=null&&actual.generation==0&&actual.sameWindow(committed)){
                committed=latest=actual;retired=null;
            }
            // Otherwise keep exact retired generation to abandon after actual context loss on next attach.
        }
    }
    synchronized void glThreadStopped(Context old){
        if(old!=null&&old==retired)old.retiredStopped=true;
        if(pending!=null&&pending.committing&&pending.context==old){uncertain=pending;pending=null;latest=null;}
    }
    synchronized void requestClose(){closing=true;foreground=false;cancelBeforeDispatch();}
    /** Worker, serial after open and known GL pause. Never abandon live or foreign generation. */
    boolean closeWorker(){
        final long s;synchronized(this){if(opening)return false;s=session;if(s==0)return true;}
        Info actual=read(s);
        if(actual!=null&&actual.generation!=0){
            Context old=retired;
            if(old==null||!old.retiredStopped||old.session!=s||old.generation!=actual.generation||context!=null)return false;
            int abandon;try{abandon=api.abandon(s,old.generation);}catch(RuntimeException|LinkageError unavailable){abandon=INTERNAL;}
            Info after=read(s);
            if((abandon!=OK&&abandon!=STALE_CONTEXT)||after==null||after.generation!=0||!actual.sameWindow(after)||!samePose(actual,after))return false;
        }
        int status;try{status=api.close(s);}catch(RuntimeException|LinkageError unavailable){status=INTERNAL;}
        if(status!=OK&&!(status==STALE_SESSION&&read(s)==null))return false;
        synchronized(this){if(session!=s)return false;session=0;committed=latest=null;context=retired=null;pending=uncertain=null;return true;}
    }
}
