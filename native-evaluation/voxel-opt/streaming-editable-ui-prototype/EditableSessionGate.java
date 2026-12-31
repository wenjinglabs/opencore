package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.EditableStreamingContract.*;

/** Future UI arbitration model. Native must independently check identities, bounds and CAS.
 * No UI token authorizes a filesystem operation by itself; no production JNI or Android calls.
 */
final class EditableSessionGate {
    static final class Context {
        final long session,generation;private boolean confirmed,failed,sized,first,released,retiredStopped,releaseDispatched,abandonDispatched;
        private Context(long session,long generation){this.session=session;this.generation=generation;}
    }
    static final class Request {
        final Action action;final Context context;final Cpu proposed;final int x,z,material;final SavePlan save;final long serial;
        private Cpu before;private boolean dispatched;
        private Request(Action action,Context context,Cpu proposed,int x,int z,int material,SavePlan save,long serial){
            this.action=action;this.context=context;this.proposed=proposed;this.x=x;this.z=z;this.material=material;this.save=save;this.serial=serial;
        }
    }
    static final class OwnerCheck {private final EditableSessionGate gate;private OwnerCheck(EditableSessionGate gate){this.gate=gate;}}
    static final class Completion {
        final boolean confirmed,visible,changed;
        private Completion(boolean confirmed,boolean visible,boolean changed){this.confirmed=confirmed;this.visible=visible;this.changed=changed;}
    }
    static final class Discard {
        private final EditableSessionGate owner;private final Cpu stamp;private final Context context;private final Object visit,consentEpoch;
        private Discard(EditableSessionGate owner,Cpu stamp,Context context,Object visit,Object consentEpoch){this.owner=owner;this.stamp=stamp;this.context=context;this.visit=visit;this.consentEpoch=consentEpoch;}
    }
    static final class Close {
        private final EditableSessionGate owner;final long session;final boolean discardConfirmed;private final Cpu finalStamp;private boolean dispatched;
        private Close(EditableSessionGate owner,Cpu stamp,boolean discardConfirmed){this.owner=owner;finalStamp=stamp;session=stamp.session;this.discardConfirmed=discardConfirmed;}
    }
    /** Deliberately excludes durable digest/identity, session/generation, coords or game contents. */
    static final class LocalDiagnostic {
        final boolean dirty;final long completedDraws,knownFaces,deferredFaces,unsupportedCells;final int sections;
        private LocalDiagnostic(Cpu cpu,Frame frame){dirty=cpu.dirty();completedDraws=frame.completedDraws;knownFaces=frame.knownFaces;deferredFaces=frame.deferredFaces;unsupportedCells=frame.unsupportedCells;sections=frame.sections;}
    }
    private Cpu cpu;
    private Context context,retired;
    private long generation,operationSerial;
    private long lastDrawSerial;
    private Object visit,consentEpoch=new Object();
    private boolean foreground,closed,conflict,ownerUncertain;
    private Frame latest;
    private Request pending,uncertain;private OwnerCheck ownerQuery;
    private Close closing;

    EditableSessionGate(Cpu checkedOpen){
        if(checkedOpen==null||checkedOpen.dirty()||checkedOpen.windowRevision!=1||checkedOpen.mutation!=checkedOpen.durable.revision)throw new IllegalArgumentException("explicit checked open");
        cpu=checkedOpen;
    }
    synchronized Cpu authoritative(){return cpu;}
    synchronized boolean dirty(){return cpu!=null&&(cpu.dirty()||conflict||uncertain!=null);}
    synchronized boolean uncertain(){return uncertain!=null||ownerUncertain;}
    synchronized boolean conflicted(){return conflict;}
    synchronized Context context(){return context;}
    synchronized void foreground(boolean active){
        boolean next=active&&!closed&&closing==null;
        if(!next){foreground=false;visit=null;cancelUndispatched();invalidateFrame();}
        else if(!foreground){foreground=true;visit=new Object();}
    }
    private void cancelUndispatched(){if(pending!=null&&!pending.dispatched)pending=null;}
    private void invalidateFrame(){latest=null;if(context!=null)context.first=false;}
    /** Actual new EGL onSurfaceCreated; previous active owner must be resolved/retired explicitly first. */
    synchronized Context reserveContext(){
        if(closed||closing!=null||cpu==null||context!=null||retired!=null||pending!=null||uncertain!=null||ownerUncertain||generation==Long.MAX_VALUE)return null;
        return context=new Context(cpu.session,++generation);
    }
    /** Native read actual CPU before renderer creation then exact same CPU after. Never reload durable storage on recreation. */
    synchronized boolean confirmContext(Context c,long nativeSession,long nativeGeneration,Cpu before,Cpu after){
        if(c==null||context!=c||c.failed||c.confirmed||closed||closing!=null)return false;
        if(nativeSession!=c.session||nativeGeneration!=c.generation||!cpu.sameLogical(before)||before==null||!before.exact(after)){
            c.failed=true;ownerUncertain=true;ownerQuery=null;invalidateFrame();return false;
        }
        cpu=after;c.confirmed=true;c.sized=false;c.first=false;latest=null;return true;
    }
    synchronized boolean resize(Context c,int width,int height){
        if(c==null||context!=c||!c.confirmed||c.failed||closed||closing!=null)return false;
        cancelUndispatched();invalidateFrame();c.sized=checkedSize(width,height);return c.sized;
    }
    private boolean drawable(Context c){return c!=null&&context==c&&foreground&&!closed&&closing==null&&c.confirmed&&!c.failed&&c.sized&&pending==null&&uncertain==null&&!ownerUncertain;}
    synchronized boolean mayDraw(Context c){return drawable(c);}
    synchronized boolean mayWalk(Context c){return drawable(c)&&c.first;}
    private boolean interactive(Context c){return mayWalk(c)&&!conflict;}
    /** Fresh successful native frame. Motion may update pose, never changes world/durable edit stamps. */
    synchronized boolean frame(Context c,Cpu actual,Frame proof){
        if(!drawable(c))return false;
        if(actual==null||!cpu.sameLogical(actual)||proof==null||!proof.matches(actual,c.generation)||proof.completedDraws<=lastDrawSerial){
            c.failed=true;invalidateFrame();return false;
        }
        cpu=actual;latest=proof;lastDrawSerial=proof.completedDraws;c.first=true;return true;
    }
    synchronized void drawFailed(Context c){
        if(c!=null&&context==c){c.failed=true;invalidateFrame();}
        // Native walk may have advanced pose before draw failed. Fresh exact CPU read at reattach,
        // not the old sampled pose, is required. No false claim of a position rollback.
    }
    /** Native crosshair/placement checks, not Java guessed coordinates: unknown & unsupported block. */
    synchronized Request proposeEdit(Context c,Action action,int material){
        if(!interactive(c)||(action!=Action.PLACE&&action!=Action.REMOVE)||cpu.mutation==Long.MAX_VALUE||operationSerial==Long.MAX_VALUE||
           (action==Action.PLACE?(material<1||material>7):material!=0))return null;
        return pending=new Request(action,c,cpu,cpu.x,cpu.z,material,null,++operationSerial);
    }
    /** Conservative v1: dirty overlay never crosses a window eviction boundary. No hidden save/discard. */
    synchronized Request proposeWindow(Context c,Action action,int x,int z){
        if(!interactive(c)||cpu.dirty()||(action!=Action.KEEP_POSE&&action!=Action.TELEPORT)||!center(x,z)||cpu.windowRevision==Long.MAX_VALUE||operationSerial==Long.MAX_VALUE)return null;
        return pending=new Request(action,c,cpu,x,z,0,null,++operationSerial);
    }
    /** Explicit action; plan was sealed by actual native state under same owner. A clean save is not fabricated. */
    synchronized Request proposeSave(Context c,SavePlan plan){
        if(!interactive(c)||plan==null||!cpu.dirty()||!cpu.sameLogical(plan.expected)||operationSerial==Long.MAX_VALUE)return null;
        return pending=new Request(Action.SAVE,c,cpu,cpu.x,cpu.z,0,plan,++operationSerial);
    }
    synchronized boolean cancel(Request r){
        if(r==null||pending!=r||r.dispatched)return false;pending=null;return true;
    }
    /** Before native side effect, fresh actual CPU at owning GL; exact session/window/edit/revision.
     * Native capture/dispatch must also bind expected candidate digest; Java does not invent CAS ticket.
     */
    synchronized boolean authorize(Request r,long actualNativeGeneration,Cpu fresh){
        if(r==null||pending!=r||r.dispatched||context!=r.context||!foreground||closed||closing!=null||r.context.failed||!r.context.confirmed||!r.context.sized||!r.context.first||conflict||uncertain!=null||ownerUncertain||actualNativeGeneration!=r.context.generation)return false;
        if(fresh==null||!cpu.sameLogical(fresh)||!r.proposed.sameLogical(fresh)||(r.action==Action.SAVE&&!r.save.expected.sameLogical(fresh))){
            pending=null;ownerUncertain=true;ownerQuery=null;invalidateFrame();return false;
        }
        // No further edit/window/walk/close dispatch while this exact operation is in flight.
        r.before=fresh;cpu=fresh;r.dispatched=true;consentEpoch=new Object();invalidateFrame();return true;
    }
    private static boolean isBlocked(Outcome o){return o==Outcome.NO_CHANGE||o==Outcome.BLOCKED_UNKNOWN||o==Outcome.BLOCKED_UNSUPPORTED||o==Outcome.BLOCKED_COLLISION||o==Outcome.BLOCKED_BUDGET;}
    private boolean success(Request r,Cpu actual,Probe primary){
        if(actual==null||r.before==null)return false;
        switch(r.action){
            case PLACE:case REMOVE:return primary==null&&actual.nextEdit(r.before);
            case KEEP_POSE:return primary==null&&!(r.x==r.before.x&&r.z==r.before.z)&&actual.nextWindow(r.before,r.x,r.z,false);
            case TELEPORT:return primary==null&&actual.nextWindow(r.before,r.x,r.z,true);
            case SAVE:return primary!=null&&primary.status==StoreStatus.READY&&r.save.candidate.equals(primary.primary)&&actual.afterSave(r.before,r.save.candidate);
            default:return false;
        }
    }
    private boolean exactOld(Request r,Cpu actual,Probe primary){
        if(actual==null||r.before==null||!actual.exact(r.before))return false;
        if(r.action!=Action.SAVE)return primary==null;
        return primary!=null&&primary.status==StoreStatus.READY&&r.before.durable.equals(primary.primary);
    }
    /** Even stale-dispatch completion settles authoritative CPU; visible only under exact active context. */
    private boolean receipt(Request r,long session,long contextGeneration,long serial){return r!=null&&r.context.session==session&&r.context.generation==contextGeneration&&r.serial==serial;}
    synchronized Completion complete(Request r,long receiptSession,long receiptGeneration,long receiptSerial,Outcome outcome,Cpu actual,Probe primary){
        if(r==null||pending!=r||!r.dispatched)return new Completion(false,false,false);
        pending=null;boolean visible=context==r.context&&foreground&&closing==null&&!closed&&!r.context.failed;
        if(!receipt(r,receiptSession,receiptGeneration,receiptSerial)){uncertain=r;invalidateFrame();return new Completion(false,visible,false);}
        if(outcome==Outcome.OK&&success(r,actual,primary)){
            cpu=actual;invalidateFrame();return new Completion(true,visible,true);
        }
        if(isBlocked(outcome)&&exactOld(r,actual,primary)){
            cpu=actual;invalidateFrame();return new Completion(true,visible,false);
        }
        if(r.action==Action.SAVE&&outcome==Outcome.CONFLICT&&actual!=null&&actual.exact(r.before)&&primary!=null&&primary.status==StoreStatus.READY&&primary.primary.sameWorld(r.before.durable)&&!primary.primary.equals(r.before.durable)){
            cpu=actual;conflict=true;invalidateFrame();return new Completion(true,visible,false);
        }
        // Indeterminate/malformed/foreign echo: cannot pretend old state or retry.
        uncertain=r;invalidateFrame();return new Completion(false,visible,false);
    }
    /** Worker/GL teardown proven after actual context stop; dispatched work with lost callback is unknown. */
    synchronized Context pause(){
        foreground(false);invalidateFrame();
        if(context!=null){retired=context;context=null;}
        return retired;
    }
    synchronized boolean authorizeRelease(Context old){
        if(old==null||old!=retired||old.releaseDispatched||old.abandonDispatched||old.retiredStopped||context!=null||pending!=null)return false;
        old.releaseDispatched=true;return true;
    }
    synchronized boolean knownStopped(Context old){
        if(old==null||old!=retired||context!=null)return false;
        old.retiredStopped=true;
        if(pending!=null&&pending.dispatched&&pending.context==old){uncertain=pending;pending=null;invalidateFrame();}
        return true;
    }
    /** Lost GL owner only: no native deletes into replacement/live context. */
    synchronized boolean authorizeAbandon(Context old){
        if(old==null||old!=retired||!old.retiredStopped||old.abandonDispatched||context!=null||pending!=null)return false;
        old.abandonDispatched=true;return true;
    }
    /** Exact actual native generation zero; may release resources before reconciling the world stamp.
     * Native actual CPU identity is still required. Logical ambiguity remains latched.
     */
    synchronized boolean confirmInactive(Context old,long actualSession,long nativeGeneration,Cpu actual){
        if(old==null||old!=retired||context!=null||(!old.releaseDispatched&&!old.abandonDispatched&&!old.retiredStopped)||actualSession!=old.session||nativeGeneration!=0||actual==null||actual.session!=old.session||!cpu.durable.sameWorld(actual.durable))return false;
        if(uncertain==null&&!ownerUncertain&&!cpu.sameLogical(actual))return false;
        if(uncertain==null&&!ownerUncertain)cpu=actual;
        old.released=true;retired=null;return true;
    }
    /** Native actual old or exact next authorized result only. No fallback; no automatic retries.
     * 'actual' must be fresh, complete authoritative CPU at no-dispatch boundary; save reads validated primary.
     */
    synchronized boolean reconcile(long receiptSession,long receiptGeneration,long receiptSerial,Cpu actual,Probe primary,boolean nativeNoOperationRunning){
        if(uncertain==null||pending!=null||!nativeNoOperationRunning||actual==null||!receipt(uncertain,receiptSession,receiptGeneration,receiptSerial))return false;
        Request r=uncertain;
        if(!exactOld(r,actual,primary)&&!success(r,actual,primary)){
            if(r.action!=Action.SAVE||!actual.exact(r.before)||primary==null||primary.status!=StoreStatus.READY||!primary.primary.sameWorld(r.before.durable)||primary.primary.equals(r.before.durable))return false;
            conflict=true;
        }
        cpu=actual;uncertain=null;invalidateFrame();return true;
    }
    /** Only exact authoritative CPU, inactive EGL and no native operation can clear ownership ambiguity.
     * Never use this to adopt an unrequested world/edit revision.
     */
    synchronized OwnerCheck beginOwnerCheck(){
        if(!ownerUncertain||context!=null||retired!=null||pending!=null||uncertain!=null||ownerQuery!=null)return null;
        return ownerQuery=new OwnerCheck(this);
    }
    synchronized boolean reconcileOwner(OwnerCheck ticket,Cpu actual,long nativeGeneration,boolean nativeNoOperationRunning){
        if(ticket==null||ticket.gate!=this||ticket!=ownerQuery||!ownerUncertain||context!=null||retired!=null||pending!=null||uncertain!=null)return false;
        ownerQuery=null;
        if(nativeGeneration!=0||!nativeNoOperationRunning||!cpu.sameLogical(actual))return false;
        cpu=actual;ownerUncertain=false;return true;
    }
    synchronized boolean maySave(Context c){return interactive(c)&&cpu.dirty();}
    /** Stale modal consent must not authorize later content or another visit/context. */
    synchronized Discard proposeDiscard(Context c){
        if(context!=c||(c==null&&retired!=null)||!foreground||closed||closing!=null||pending!=null||uncertain!=null||ownerUncertain||!dirty())return null;
        return new Discard(this,cpu,c,visit,consentEpoch);
    }
    /** User explicitly confirms leaving *without write*; only future checked reopen of primary is permitted. */
    synchronized Close close(Context c,Discard consent){
        if(context!=c||(c==null&&retired!=null)||!foreground||closed||closing!=null||pending!=null||uncertain!=null||ownerUncertain)return null;
        boolean discard=dirty();
        if(discard&&(consent==null||consent.owner!=this||consent.context!=c||consent.visit!=visit||consent.consentEpoch!=consentEpoch||!consent.stamp.sameLogical(cpu)))return null;
        closing=new Close(this,cpu,discard);pause();return closing;
    }
    /** Native release (or exact known-retired abandon) and CPU close must precede UI entry release. */
    synchronized boolean authorizeClose(Close t,long actualSession,long nativeGeneration,Cpu actual){
        if(t==null||t.owner!=this||t!=closing||t.dispatched||closed||context!=null||retired!=null||pending!=null||uncertain!=null||ownerUncertain||nativeGeneration!=0||actualSession!=t.session||actual==null||!t.finalStamp.sameLogical(actual))return false;
        t.dispatched=true;return true;
    }
    synchronized boolean confirmClosed(Close t,long closedSession,boolean noActive){
        if(t==null||t!=closing||!t.dispatched||closedSession!=t.session||!noActive)return false;
        closed=true;closing=null;cpu=null;latest=null;return true;
    }
    /** User-requested fresh validated native frame proof only; never a rolling/stale metric. */
    synchronized LocalDiagnostic diagnostic(Context c,Cpu actual,Frame fresh){
        if(!mayWalk(c)||actual==null||!cpu.sameLogical(actual)||fresh==null||!fresh.matches(actual,c.generation)||fresh.completedDraws<lastDrawSerial)return null;
        return new LocalDiagnostic(actual,fresh);
    }
}
