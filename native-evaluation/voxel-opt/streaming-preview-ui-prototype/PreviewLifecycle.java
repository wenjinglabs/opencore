package io.opencore.voxelpreview;

/** Isolated event gate, NOT a JNI/native authority. One explicit read-only original preview.
 * UI/native adapter must serialize CPU and renderer ownership and revalidate every accepted
 * side effect. EGL handles alone are never generation identity. No file write or edit path.
 */
final class PreviewLifecycle {
    enum MoveMode { INITIAL, KEEP_POSE, EXPLICIT_TELEPORT }
    enum MoveStatus { SUCCESS, REJECTED_RETAINED, UNKNOWN }
    enum Completion { CURRENT_SUCCESS, STALE_SUCCESS, CURRENT_RETAINED_FAILURE, STALE_RETAINED_FAILURE, RECONCILE_REQUIRED, IGNORED }
    private enum MovePhase { PREPARING, READY, COMMITTING }
    static final class SessionToken {
        final long generation;final Object owner;final WindowPlan.Window initial;
        private SessionToken(long generation,Object owner,WindowPlan.Window initial){this.generation=generation;this.owner=owner;this.initial=initial;}
    }
    static final class ContextToken {
        final SessionToken session;final long generation;
        private ContextToken(SessionToken session,long generation){this.session=session;this.generation=generation;}
    }
    static final class ReleaseToken {
        final ContextToken context;
        private ReleaseToken(ContextToken context){this.context=context;}
    }
    /** Native adapter's proposed exact echo of committed logical window. cpuGeneration is a
     * native-created nonreused CPU-session identity, not a pointer or Java launch ID; preserves
     * same Session through EGL recreation. revision is checked window-transaction serial, NOT
     * raw section epoch (same-center teleport may leave epoch unchanged).
     */
    static final class WindowState {
        final long sessionGeneration,contextGeneration,cpuGeneration,revision;
        final WindowPlan.Window window;final int residentSections;
        WindowState(long session,long context,long cpu,long revision,WindowPlan.Window window,int resident){
            sessionGeneration=session;contextGeneration=context;cpuGeneration=cpu;this.revision=revision;this.window=window;residentSections=resident;
        }
    }
    static final class MoveToken {
        final SessionToken session;final ContextToken context;final WindowState base;final WindowPlan.Window target;
        final MoveMode mode;final WindowPlan.Format format;
        private MovePhase phase=MovePhase.PREPARING;private WindowPlan.Batch batch;
        private MoveToken(SessionToken s,ContextToken c,WindowState b,WindowPlan.Window t,MoveMode m,WindowPlan.Format f){session=s;context=c;base=b;target=t;mode=m;format=f;}
    }
    /** Bound checks for true native counters. They do not show presentation/FPS/GPU utilization. */
    static final class FrameFacts {
        final int residentSections,knownFaces,deferredFaces,unsupportedCells,rebuilt,hits,streamed,draws;
        final long cachePayloadBytes,scratchPayloadBytes,transientPayloadBytes,uploadPayloadBytes;
        FrameFacts(int sections,int known,int deferred,int unsupported,int rebuilt,int hits,int streamed,int draws,
                   long cache,long scratch,long transientBytes,long upload){
            residentSections=sections;knownFaces=known;deferredFaces=deferred;unsupportedCells=unsupported;this.rebuilt=rebuilt;this.hits=hits;this.streamed=streamed;this.draws=draws;
            cachePayloadBytes=cache;scratchPayloadBytes=scratch;transientPayloadBytes=transientBytes;uploadPayloadBytes=upload;
        }
        boolean valid(int sections){
            if(sections<1||sections>WindowPlan.MAX_SECTIONS||residentSections!=sections)return false;
            long cells=(long)sections*4096,maxSectionPayload=147456L*24;
            return knownFaces>=0&&deferredFaces>=0&&unsupportedCells>=0&&unsupportedCells<=cells&&
                (long)knownFaces+deferredFaces<=(cells-unsupportedCells)*6&&rebuilt>=0&&hits>=0&&(long)rebuilt+hits==sections&&
                streamed>=0&&streamed<=rebuilt&&draws>=0&&draws<=sections&&draws<=knownFaces&&(knownFaces==0?draws==0&&uploadPayloadBytes==0:draws>0)&&cachePayloadBytes>=0&&cachePayloadBytes<=8L*1024*1024&&
                scratchPayloadBytes>=0&&scratchPayloadBytes<=maxSectionPayload&&transientPayloadBytes>=0&&transientPayloadBytes<=maxSectionPayload&&
                uploadPayloadBytes>=0&&uploadPayloadBytes<=maxSectionPayload*rebuilt&&uploadPayloadBytes<=knownFaces*144L&&cachePayloadBytes<=knownFaces*144L&&
                (hits!=0||uploadPayloadBytes==knownFaces*144L)&&cachePayloadBytes%24==0&&scratchPayloadBytes%24==0&&
                transientPayloadBytes%24==0&&uploadPayloadBytes%24==0;
        }
    }
    private long nextSession,nextContext;
    private SessionToken session;private ContextToken context;private ReleaseToken release;
    private boolean foreground,closing,nativeReady,sized,firstFrame,frameFailed,authorityLost;
    private WindowState committed;private MoveToken pending,uncertain;
    private FrameFacts facts;

    synchronized SessionToken openOriginal(Object owner,WindowPlan.Window requested){
        if(session!=null||owner==null||requested==null||nextSession==Long.MAX_VALUE)return null;
        session=new SessionToken(++nextSession,owner,requested);foreground=false;closing=false;
        context=null;release=null;committed=null;pending=null;uncertain=null;authorityLost=false;resetSurface();return session;
    }
    private void resetSurface(){nativeReady=false;sized=false;firstFrame=false;frameFailed=false;facts=null;}
    private boolean owns(SessionToken s){return s!=null&&s==session;}
    private boolean owns(ContextToken c){return c!=null&&c==context&&owns(c.session);}
    synchronized boolean foreground(SessionToken s,boolean active){
        if(!owns(s)||closing)return false;
        foreground=active;
        if(!active)cancelUncommitted();
        return true;
    }
    /** Every onSurfaceCreated is a new generation even if EGL reports identical handles. */
    synchronized ContextToken newContext(SessionToken s){
        if(!owns(s)||closing||nextContext==Long.MAX_VALUE)return null;
        cancelUncommitted();release=null;context=new ContextToken(s,++nextContext);resetSurface();return context;
    }
    synchronized boolean canInitialize(ContextToken c){return owns(c)&&!closing&&(pending==null||pending.phase!=MovePhase.COMMITTING);}
    private boolean validState(WindowState state,ContextToken c){
        return state!=null&&c!=null&&state.sessionGeneration==c.session.generation&&state.contextGeneration==c.generation&&
            state.cpuGeneration>0&&state.revision>0&&state.window!=null&&state.residentSections==state.window.sections;
    }
    private static boolean nextCommit(WindowState previous,WindowState actual){
        return actual!=null&&(previous==null?actual.revision==1:previous.revision!=Long.MAX_VALUE&&actual.cpuGeneration==previous.cpuGeneration&&actual.revision==previous.revision+1);
    }
    private static boolean sameCommit(WindowState a,WindowState b){
        return a!=null&&b!=null&&a.sessionGeneration==b.sessionGeneration&&a.cpuGeneration==b.cpuGeneration&&a.revision==b.revision&&a.window.equals(b.window)&&a.residentSections==b.residentSections;
    }
    /** Current renderer allocation/CPU-session identity confirmed. `noSession` is explicit native
     * absence, not a missing/null/failed report. Recreated renderer must confirm same committed window. */
    synchronized boolean confirmContext(ContextToken c,boolean rendererCreated,WindowState actual,boolean noSession){
        if(!canInitialize(c)||nativeReady||frameFailed)return false;
        if(!rendererCreated){resetSurface();frameFailed=true;return false;}
        if(!confirmAuthoritative(c,actual,noSession)){authorityLost=true;resetSurface();frameFailed=true;return false;}
        authorityLost=false;nativeReady=true;frameFailed=false;firstFrame=false;facts=null;return true;
    }
    private boolean confirmAuthoritative(ContextToken c,WindowState actual,boolean noSession){
        if(actual!=null&&noSession)return false;
        if(uncertain!=null){
            MoveToken u=uncertain;
            if(actual==null&&noSession&&u.base==null){committed=null;uncertain=null;return true;}
            if(!validState(actual,c))return false;
            boolean base=sameCommit(actual,u.base);
            boolean target=actual.window.equals(u.target)&&nextCommit(u.base,actual);
            if(!base&&!target)return false;
            committed=actual;uncertain=null;return true;
        }
        if(committed==null)return actual==null&&noSession;
        if(!validState(actual,c)||!sameCommit(actual,committed))return false;
        committed=actual;return true;
    }
    /** Explicit native reconciliation after ambiguous dispatched side effect, never guess old/new. */
    synchronized boolean reconcile(ContextToken c,WindowState actual,boolean noSession){
        if(!owns(c)||closing||pending!=null||uncertain==null||!nativeReady)return false;
        if(!confirmAuthoritative(c,actual,noSession))return false;
        authorityLost=false;firstFrame=false;frameFailed=false;facts=null;return true;
    }
    synchronized boolean resize(ContextToken c,int width,int height,boolean nativeConfirmed){
        if(!owns(c)||closing||!nativeReady)return false;
        cancelUncommitted();firstFrame=false;facts=null;
        sized=nativeConfirmed&&width>0&&height>0&&width<=8192&&height<=8192;
        return sized;
    }
    synchronized boolean canDraw(ContextToken c){return owns(c)&&foreground&&!closing&&nativeReady&&sized&&!frameFailed&&committed!=null&&uncertain==null&&!authorityLost&&(pending==null||pending.phase!=MovePhase.COMMITTING);}
    synchronized boolean confirmFrame(ContextToken c,long actualRevision,boolean success,FrameFacts actual){
        if(!canDraw(c))return false;
        if(!success||actualRevision!=committed.revision||actual==null||!actual.valid(committed.residentSections)){
            firstFrame=false;frameFailed=true;facts=null;return false;
        }
        firstFrame=true;facts=actual;return true;
    }
    synchronized boolean canMove(ContextToken c,int actionBits){return (actionBits==0||actionBits==4)&&canDraw(c)&&firstFrame&&pending==null;}
    synchronized FrameFacts facts(ContextToken c){return canDraw(c)&&firstFrame?facts:null;}
    synchronized WindowState committed(SessionToken s){return owns(s)&&uncertain==null&&!authorityLost?committed:null;}
    synchronized boolean uncertain(SessionToken s){return owns(s)&&(uncertain!=null||authorityLost);}

    synchronized MoveToken prepare(ContextToken c,WindowPlan.Window target,MoveMode mode,WindowPlan.Format format){
        if(!owns(c)||!foreground||closing||!nativeReady||!sized||frameFailed||pending!=null||uncertain!=null||authorityLost||target==null||mode==null||format==null)return null;
        if(committed==null){if(mode!=MoveMode.INITIAL||!target.equals(session.initial))return null;}
        else if(!firstFrame||committed.revision==Long.MAX_VALUE||mode==MoveMode.INITIAL||WindowPlan.required(committed.window,target)==null)return null;
        pending=new MoveToken(session,c,committed,target,mode,format);return pending;
    }
    synchronized boolean acceptPrepared(MoveToken request,WindowPlan.Batch batch){
        if(request==null||request!=pending||request.phase!=MovePhase.PREPARING||!owns(request.context)||!foreground||closing)return false;
        WindowPlan.Window base=request.base==null?null:request.base.window;
        if(batch==null||!request.target.equals(batch.target)||!java.util.Objects.equals(base,batch.base)||batch.format!=request.format){preparationFailed(request);return false;}
        request.batch=batch;request.phase=MovePhase.READY;return true;
    }
    synchronized boolean preparationFailed(MoveToken request){
        if(request==null||request!=pending||request.phase==MovePhase.COMMITTING)return false;
        request.batch=null;pending=null;return true;
    }
    /** Reserve BEFORE the native commit call on owning GL thread. Caller must consume exactly once. */
    synchronized WindowPlan.Batch authorizeCommit(MoveToken request,ContextToken c){
        if(request==null||request!=pending||request.phase!=MovePhase.READY||request.context!=c||!owns(c)||!foreground||closing||
            !nativeReady||!sized||frameFailed||uncertain!=null||!java.util.Objects.equals(request.base,committed))return null;
        request.phase=MovePhase.COMMITTING;WindowPlan.Batch batch=request.batch;request.batch=null;return batch;
    }
    /** A dispatched native mutation may have completed after focus/context loss. Settle exact
     * authoritative CPU state regardless of stale UI; never enable or publish into obsolete context. */
    synchronized Completion complete(MoveToken request,MoveStatus status,WindowState actual,boolean noSession){
        if(request==null||request!=pending||request.phase!=MovePhase.COMMITTING||!owns(request.session))return Completion.IGNORED;
        pending=null;request.batch=null;
        boolean current=owns(request.context)&&foreground&&!closing;
        if(status==MoveStatus.SUCCESS&&!noSession&&validState(actual,request.context)&&actual.window.equals(request.target)&&
            nextCommit(request.base,actual)){
            committed=actual;firstFrame=false;facts=null;
            return current?Completion.CURRENT_SUCCESS:Completion.STALE_SUCCESS;
        }
        boolean retained=request.base==null?actual==null&&noSession:!noSession&&validState(actual,request.context)&&sameCommit(actual,request.base);
        if(status==MoveStatus.REJECTED_RETAINED&&retained){committed=actual;return current?Completion.CURRENT_RETAINED_FAILURE:Completion.STALE_RETAINED_FAILURE;}
        uncertain=request;firstFrame=false;facts=null;return Completion.RECONCILE_REQUIRED;
    }
    /** Only after native owner/thread teardown confirms no future completion callback. */
    synchronized boolean abandonDispatched(MoveToken request){
        if(request==null||request!=pending||request.phase!=MovePhase.COMMITTING)return false;
        request.batch=null;pending=null;uncertain=request;firstFrame=false;facts=null;return true;
    }
    private void cancelUncommitted(){if(pending!=null&&pending.phase!=MovePhase.COMMITTING){pending.batch=null;pending=null;}}
    /** Stop drawing before GLSurfaceView.onPause; old context release is best effort. */
    synchronized ReleaseToken pause(SessionToken s){
        if(!owns(s))return null;foreground=false;cancelUncommitted();
        if(context!=null)release=new ReleaseToken(context);context=null;resetSurface();return release;
    }
    synchronized ReleaseToken pendingRelease(SessionToken s){return owns(s)?release:null;}
    synchronized boolean authorizeRelease(ReleaseToken ticket,long actualNativeGeneration){
        if(ticket==null||ticket!=release||context!=null||ticket.context.generation!=actualNativeGeneration||
            pending!=null&&pending.phase==MovePhase.COMMITTING)return false;
        release=null;return true;
    }
    /** Final leave requests read-only CPU/session cleanup, never a save or edit. */
    synchronized boolean requestClose(SessionToken s){if(!owns(s))return false;closing=true;pause(s);return true;}
    /** Native owner/CPU teardown confirmed; no overlapping session/GL owner accepted before this. */
    synchronized boolean finishClose(SessionToken s,boolean nativeReleased){
        if(!owns(s)||!closing||!nativeReleased||pending!=null&&pending.phase==MovePhase.COMMITTING)return false;
        session=null;context=null;release=null;committed=null;pending=null;uncertain=null;authorityLost=false;closing=false;foreground=false;resetSurface();return true;
    }
}
