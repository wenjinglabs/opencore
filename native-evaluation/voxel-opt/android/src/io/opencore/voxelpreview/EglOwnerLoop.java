// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/**
 * Source-only dedicated EGL owner scheduler. Generic in caller surface token
 * and backend so lifecycle/queue logic can be tested on the JVM. Does not open
 * scenes, choose a world/route/generation/size, execute implicit draw/swap,
 * commit/cancel CPU state, or claim actual teardown from a timeout.
 */
final class EglOwnerLoop<S> {
    static final class Size {
        final int width,height;
        Size(int w,int h){if(w<1||h<1||w>512||h>512)throw new IllegalArgumentException("explicit buffer 1..512");width=w;height=h;}
        @Override public boolean equals(Object o){return o instanceof Size&&((Size)o).width==width&&((Size)o).height==height;}
        @Override public int hashCode(){return 31*width+height;}
    }
    enum Phase {IDLE, ATTACH_QUEUED, ATTACHING, ACTIVE, RETIRE_PENDING, RETIRING, QUARANTINED, STOPPED}
    enum CreationKind {READY, CLEAN_REFUSAL, UNCERTAIN}
    interface EglHandle {} // backend-private actual EGL object bundle
    static final class Creation {
        final CreationKind kind;final EglHandle handle;final String reason;
        private Creation(CreationKind k,EglHandle h,String r){kind=k;handle=h;reason=r;}
        static Creation ready(EglHandle h){if(h==null)throw new IllegalArgumentException();return new Creation(CreationKind.READY,h,"ready");}
        static Creation refused(String r){return new Creation(CreationKind.CLEAN_REFUSAL,null,r);}
        static Creation uncertain(String r){return new Creation(CreationKind.UNCERTAIN,null,r);}
    }
    static final class Teardown {
        /** true only for actual explicit unbind + destruction of this context. */
        final boolean contextDestroyed,clean;final String reason;
        Teardown(boolean destroyed,boolean clean,String reason){if(clean&&!destroyed)throw new IllegalArgumentException("unproved teardown");contextDestroyed=destroyed;this.clean=clean;this.reason=reason;}
        static Teardown proved(){return new Teardown(true,true,"destroyed");}
        static Teardown failed(String r){return new Teardown(false,false,r);}
    }
    interface Backend<S> {
        Creation create(S surface,Size exactSize); // owner thread, one attempt; clean refusal means cleanup verified
        boolean current(EglHandle h,S surface,Size exactSize); // actual EGL/current dimensions; no substitute context
        Teardown destroy(EglHandle h); // owner thread only; actual teardown proof
    }
    /** Implemented by the existing typed native route, NOT a duplicate JNI or CPU owner.
     * Any default/copy route retirement is explicit in releaseWhileCurrent; must
     * preserve pending CPU state. Its booleans mean exact verified generation
     * clear, not just an unverified JNI status or timeout. */
    interface NativeAttachment {
        boolean releaseWhileCurrent();
        boolean afterKnownContextDestroyed(); // ONLY called after backend actual context destruction
        /** Final route SurfaceScope proof, after both generation clear and full EGL cleanup. */
        default boolean afterCleanEglTeardown(){return true;}
    }
    enum NativeKind {READY, RESERVED_UNUSABLE, CLEAN_REFUSAL, UNKNOWN}
    static final class NativeAttach {
        final NativeKind kind;final NativeAttachment attachment;
        private NativeAttach(NativeKind k,NativeAttachment a){kind=k;attachment=a;}
        static NativeAttach ready(NativeAttachment a){if(a==null)throw new IllegalArgumentException();return new NativeAttach(NativeKind.READY,a);}
        static NativeAttach reservedUnusable(NativeAttachment a){if(a==null)throw new IllegalArgumentException();return new NativeAttach(NativeKind.RESERVED_UNUSABLE,a);}
        static NativeAttach refused(){return new NativeAttach(NativeKind.CLEAN_REFUSAL,null);}
        static NativeAttach unknown(){return new NativeAttach(NativeKind.UNKNOWN,null);}
    }
    interface AttachPort {NativeAttach attach(Size selected);}
    enum AfterCommand {KEEP, RETIRE_CURRENT, RETIRE_UNCERTAIN}
    static final class CommandReply<T> {
        final T value;final AfterCommand after;
        private CommandReply(T v,AfterCommand a){value=v;after=a;}
        static <T> CommandReply<T> keep(T v){return new CommandReply<>(v,AfterCommand.KEEP);}
        static <T> CommandReply<T> retire(T v,boolean uncertain){return new CommandReply<>(v,uncertain?AfterCommand.RETIRE_UNCERTAIN:AfterCommand.RETIRE_CURRENT);}
    }
    interface OwnerCommand<T>{CommandReply<T> execute();}
    enum CommandState {RESULT, REFUSED_BEFORE_EXECUTION, STALE_AFTER_EXECUTION, UNKNOWN_AFTER_EXECUTION}
    static final class CommandResult<T> {
        final CommandState state;final T value;
        private CommandResult(CommandState s,T v){state=s;value=v;}
        static <T> CommandResult<T> refused(){return new CommandResult<>(CommandState.REFUSED_BEFORE_EXECUTION,null);}
    }
    enum AttachState {ATTACHED, REFUSED, CANCELLED_BEFORE_EXECUTION, STALE_AFTER_EXECUTION, QUARANTINED}
    enum RetireMode {NO_NATIVE, VERIFIED_RELEASE, KNOWN_CONTEXT_DESTROYED, UNVERIFIED, STALE, TIMEOUT}
    static final class Retirement {
        final RetireMode mode;final boolean eglClean,nativeClear,quarantined;final String reason;
        private Retirement(RetireMode mode,boolean egl,boolean nativeClear,boolean q,String r){this.mode=mode;eglClean=egl;this.nativeClear=nativeClear;quarantined=q;reason=r;}
        boolean clean(){return eglClean&&nativeClear;}
        static Retirement stale(){return new Retirement(RetireMode.STALE,false,false,false,"not current surface/owner");}
        static Retirement timeout(){return new Retirement(RetireMode.TIMEOUT,false,false,true,"no actual teardown proof before timeout");}
    }
    static final class AttachOutcome {
        final AttachState state;final OwnerToken owner;final Retirement retirement;final String reason;
        private AttachOutcome(AttachState s,OwnerToken o,Retirement r,String why){state=s;owner=o;retirement=r;reason=why;}
    }
    /** Identity, not caller-provided EGL/native generation. New attach creates
     * a new OwnerToken even if same valid SurfaceLease reused. */
    static final class OwnerToken {private final EglOwnerLoop<?> loop;private final Object identity;
        private OwnerToken(EglOwnerLoop<?> loop){this.loop=loop;identity=new Object();}}
    static final class SurfaceLease<S> {
        private final EglOwnerLoop<S> loop;private final S surface;final Size size;private boolean revoked;private Retirement retirementProof;
        private SurfaceLease(EglOwnerLoop<S> l,S s,Size z){loop=l;surface=s;size=z;}
    }
    private final Backend<S> backend;private final Thread thread;private final int queueCap;
    private final Object monitor=new Object();private final ArrayDeque<Task> queue=new ArrayDeque<>();
    private SurfaceLease<S> available;private Run run;private Phase phase=Phase.IDLE;
    private boolean quarantine,shutdown;private Retirement lastRetirement;
    private abstract class Task {abstract void execute();abstract void cancel();}
    private final class Run {
        final SurfaceLease<S> surface;final AttachPort port;final CompletableFuture<AttachOutcome> attach=new CompletableFuture<>();
        final CompletableFuture<Retirement> retirement=new CompletableFuture<>();
        EglHandle handle;NativeAttachment nativeAttachment;OwnerToken owner;boolean stop,skipRelease,nativeClear=true,eglInitiallyClean=true;
        AttachState attachFailure=AttachState.REFUSED;String reason="attach refused";
        Run(SurfaceLease<S> s,AttachPort p){surface=s;port=p;}
    }
    EglOwnerLoop(Backend<S> backend,int queueCap){
        if(backend==null||queueCap<1||queueCap>16)throw new IllegalArgumentException("bounded owner queue");this.backend=backend;this.queueCap=queueCap;
        thread=new Thread(this::worker,"OpenCore-EGL-owner");thread.setDaemon(true);thread.start(); // process exit is not native retirement proof
    }
    Phase phase(){synchronized(monitor){return quarantine?Phase.QUARANTINED:phase;}}
    boolean canSelectSize(){synchronized(monitor){return run==null&&!quarantine&&!shutdown;}}
    boolean attachable(SurfaceLease<S> s){synchronized(monitor){return s!=null&&s.loop==this&&available==s&&!s.revoked&&run==null&&!quarantine&&!shutdown;}}
    boolean onOwnerThread(){return Thread.currentThread()==thread;}
    /** Package-private identity only, no EGL/native/cleanup authority. The
     * editable route binds this exact existing worker for equality checks;
     * never interrupt, join or manage the returned thread. */
    Thread ownerThreadForLease(SurfaceLease<S> exact){
        synchronized(monitor){return exact!=null&&exact.loop==this&&available==exact&&!exact.revoked&&run==null&&!quarantine&&!shutdown?thread:null;}
    }
    /** Final UI publication still requires its own route visit/result token. */
    boolean currentOwner(OwnerToken t){synchronized(monitor){return t!=null&&run!=null&&run.owner==t&&phase==Phase.ACTIVE&&!run.stop&&!run.surface.revoked&&!quarantine&&!shutdown;}}
    Retirement lastRetirement(){synchronized(monitor){return lastRetirement;}}
    boolean canDispose(){synchronized(monitor){return run==null&&queue.isEmpty()&&(lastRetirement==null||lastRetirement.clean())&&(!quarantine||lastRetirement!=null);}}
    SurfaceLease<S> availableSurface(S surface,Size exactCallbackSize){
        if(surface==null||exactCallbackSize==null)return null;
        synchronized(monitor){if(run!=null||quarantine||shutdown)return null;if(available!=null)available.revoked=true;return available=new SurfaceLease<>(this,surface,exactCallbackSize);}
    }
    CompletableFuture<AttachOutcome> attach(SurfaceLease<S> s,AttachPort port){
        synchronized(monitor){if(s==null||s.loop!=this||s!=available||s.revoked||port==null||run!=null||quarantine||shutdown)
            return CompletableFuture.completedFuture(new AttachOutcome(AttachState.REFUSED,null,null,"not current explicit surface"));
            Run r=run=new Run(s,port);s.retirementProof=null;phase=Phase.ATTACH_QUEUED;
            queue.add(new Task(){void execute(){attachOwner(r);}void cancel(){/* mandatory retire handles pending attach */}});monitor.notifyAll();return r.attach;}
    }
    <T>CompletableFuture<CommandResult<T>> command(OwnerToken token,OwnerCommand<T> command){
        CompletableFuture<CommandResult<T>> f=new CompletableFuture<>();
        synchronized(monitor){if(command==null||run==null||run.owner!=token||token==null||token.loop!=this||phase!=Phase.ACTIVE||run.stop||run.surface.revoked||quarantine||shutdown||queue.size()>=queueCap)return CompletableFuture.completedFuture(CommandResult.refused());
            Run r=run;queue.add(new Task(){void execute(){commandOwner(r,command,f);}void cancel(){f.complete(CommandResult.refused());}});monitor.notifyAll();return f;}
    }
    private List<Task> stopLocked(Run r,boolean uncertain){
        if(phase==Phase.ATTACH_QUEUED){r.attachFailure=AttachState.CANCELLED_BEFORE_EXECUTION;r.reason="revoked before EGL creation";}else if(phase==Phase.ACTIVE&&r.attach.isDone()&&r.reason.equals("attached")){r.reason="explicit owner retirement";}r.stop=true;r.skipRelease|=uncertain;r.owner=null;if(phase!=Phase.ATTACHING&&phase!=Phase.RETIRING)phase=Phase.RETIRE_PENDING;
        List<Task> cancelled=new ArrayList<>(queue);queue.clear();monitor.notifyAll();return cancelled;
    }
    private static void impossibleOwnerWait(Thread owner){if(Thread.currentThread()==owner)throw new IllegalStateException("owner cannot wait for itself");}
    private void cancel(List<Task> tasks){for(Task t:tasks)t.cancel();}
    CompletableFuture<Retirement> release(OwnerToken token){Run r;List<Task> tasks;
        synchronized(monitor){r=run;if(r==null||r.owner!=token||token==null||token.loop!=this)return CompletableFuture.completedFuture(Retirement.stale());tasks=stopLocked(r,false);}
        cancel(tasks);return r.retirement;
    }
    /** Proactively stop this exact lease, without waiting for an in-flight
     * EGL/native operation. The caller MUST retain the lease until drain. */
    boolean beginRevoke(SurfaceLease<S> lease){
        List<Task> tasks=null;
        synchronized(monitor){
            if(lease==null||lease.loop!=this)return false;
            if(available!=lease&&(run==null||run.surface!=lease))return lease.revoked&&lease.retirementProof!=null;
            lease.revoked=true;if(available==lease)available=null;
            if(run!=null&&run.surface==lease)tasks=stopLocked(run,false);
            else if(lease.retirementProof==null)lease.retirementProof=new Retirement(RetireMode.NO_NATIVE,true,true,quarantine,"no EGL work for this surface");
        }
        if(tasks!=null)cancel(tasks);return true;
    }
    /** Exact recorded proof for a revoked lease; null while owner may still
     * touch the Surface. A completed UNVERIFIED retirement stops owner access
     * but does not prove physical EGL/native resources destroyed. */
    Retirement drainProof(SurfaceLease<S> lease){
        synchronized(monitor){return lease!=null&&lease.loop==this&&lease.revoked&&(run==null||run.surface!=lease)?lease.retirementProof:null;}
    }
    /** Mandatory SurfaceHolder no-owner-touch barrier, independent of any
     * CompletableFuture continuations. May block forever for a hung driver.
     * Interruption cannot escape the barrier; restore the bit after drain. */
    Retirement revokeAndDrain(SurfaceLease<S> lease){
        impossibleOwnerWait(thread);if(!beginRevoke(lease))return Retirement.stale();
        boolean interrupted=false;Retirement result;
        synchronized(monitor){
            while(run!=null&&run.surface==lease){try{monitor.wait();}catch(InterruptedException e){interrupted=true;quarantine=true;}}
            result=lease.retirementProof==null?Retirement.stale():lease.retirementProof;
        }
        if(interrupted)Thread.currentThread().interrupt();return result;
    }
    /** Bounded diagnostic wait only: timeout is never permission to return
     * from SurfaceHolder.surfaceDestroyed or to release its Surface. */
    Retirement revokeAndWait(SurfaceLease<S> lease,long waitMillis){
        impossibleOwnerWait(thread);if(waitMillis<1||waitMillis>10000)throw new IllegalArgumentException("bounded barrier");
        if(!beginRevoke(lease))return Retirement.stale();long deadline=System.nanoTime()+TimeUnit.MILLISECONDS.toNanos(waitMillis);
        synchronized(monitor){while(run!=null&&run.surface==lease){long left=deadline-System.nanoTime();if(left<=0){quarantine=true;return Retirement.timeout();}
            try{TimeUnit.NANOSECONDS.timedWait(monitor,left);}catch(InterruptedException e){Thread.currentThread().interrupt();quarantine=true;return Retirement.timeout();}}
            return lease.retirementProof==null?Retirement.stale():lease.retirementProof;
        }
    }
    /** Explicit UI may stop thread only when both native and EGL cleanup proved;
     * sticky quarantine never auto-recovers/reopens this owner. */
    boolean shutdownClean(long waitMillis){impossibleOwnerWait(thread);if(waitMillis<1||waitMillis>10000)throw new IllegalArgumentException();
        synchronized(monitor){if(!canDispose())return false;shutdown=true;available=null;monitor.notifyAll();}
        try{thread.join(waitMillis);return !thread.isAlive();}catch(InterruptedException e){Thread.currentThread().interrupt();return false;}
    }
    private boolean stillUsable(Run r){synchronized(monitor){return run==r&&!r.stop&&!r.surface.revoked&&!quarantine&&!shutdown;}}
    private boolean checkCurrent(Run r){try{return r.handle!=null&&backend.current(r.handle,r.surface.surface,r.surface.size);}catch(Throwable e){return false;}}
    private void failAttach(Run r,AttachState kind,String reason,boolean q,boolean uncertain){List<Task> tasks;
        synchronized(monitor){r.attachFailure=kind;r.reason=reason;quarantine|=q;tasks=stopLocked(r,uncertain);}cancel(tasks);}
    private void attachOwner(Run r){
        synchronized(monitor){if(run!=r)return;if(r.stop||r.surface.revoked||quarantine){r.attachFailure=AttachState.CANCELLED_BEFORE_EXECUTION;r.reason="revoked before EGL creation";return;}phase=Phase.ATTACHING;}
        Creation c;try{c=backend.create(r.surface.surface,r.surface.size);}catch(Throwable e){c=Creation.uncertain("backend create threw");}
        if(c==null||c.kind==CreationKind.UNCERTAIN){r.eglInitiallyClean=false;failAttach(r,AttachState.QUARANTINED,"EGL creation/cleanup uncertain",true,true);return;}
        if(c.kind==CreationKind.CLEAN_REFUSAL){failAttach(r,AttachState.REFUSED,c.reason,false,false);return;}
        r.handle=c.handle;
        if(!stillUsable(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"surface revoked while EGL creation ran",false,false);return;}
        if(!checkCurrent(r)){failAttach(r,AttachState.REFUSED,"actual current EGL/config/dimensions differ",false,true);return;}
        if(!stillUsable(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"revoked before native attach",false,true);return;}
        NativeAttach a;try{a=r.port.attach(r.surface.size);}catch(Throwable e){a=NativeAttach.unknown();}
        if(a==null||a.kind==NativeKind.UNKNOWN){r.nativeClear=false;failAttach(r,AttachState.QUARANTINED,"native generation unknown; no guessed lost",true,true);return;}
        if(a.kind==NativeKind.CLEAN_REFUSAL){failAttach(r,AttachState.REFUSED,"native attach clean refusal",false,false);return;}
        r.nativeAttachment=a.attachment;r.nativeClear=false;
        if(a.kind==NativeKind.RESERVED_UNUSABLE){failAttach(r,AttachState.REFUSED,"native generation reserved, actual teardown required",false,true);return;}
        if(!checkCurrent(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"native attach ran but EGL not current",false,true);return;}
        OwnerToken token=null;
        synchronized(monitor){if(run==r&&!r.stop&&!r.surface.revoked&&!quarantine&&!shutdown){r.owner=token=new OwnerToken(this);r.reason="attached";phase=Phase.ACTIVE;}}
        if(token==null){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"surface revoked while native attach ran",false,false);return;}
        r.attach.complete(new AttachOutcome(AttachState.ATTACHED,token,null,"exact owner attached"));
    }
    private <T> void commandOwner(Run r,OwnerCommand<T> command,CompletableFuture<CommandResult<T>> f){
        if(!stillUsable(r)){f.complete(CommandResult.refused());return;}
        if(!checkCurrent(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"EGL no longer exact before command",false,true);f.complete(CommandResult.refused());return;}
        if(!stillUsable(r)){f.complete(CommandResult.refused());return;}
        CommandReply<T> reply;try{reply=command.execute();}catch(Throwable e){failAttach(r,AttachState.QUARANTINED,"native command outcome unknown",true,true);f.complete(new CommandResult<>(CommandState.UNKNOWN_AFTER_EXECUTION,null));return;}
        if(reply==null){failAttach(r,AttachState.QUARANTINED,"native command returned no authority",true,true);f.complete(new CommandResult<>(CommandState.UNKNOWN_AFTER_EXECUTION,null));return;}
        if(!checkCurrent(r)){failAttach(r,AttachState.STALE_AFTER_EXECUTION,"EGL no longer exact after command",false,true);f.complete(new CommandResult<>(CommandState.STALE_AFTER_EXECUTION,null));return;}
        if(!stillUsable(r)){f.complete(new CommandResult<>(CommandState.STALE_AFTER_EXECUTION,null));return;}
        if(reply.after!=AfterCommand.KEEP){List<Task> tasks;synchronized(monitor){tasks=stopLocked(r,reply.after==AfterCommand.RETIRE_UNCERTAIN);}cancel(tasks);}
        // RESULT means the closure ran under exact owner, not native success.
        // UI route still filters its one-use visit/context/receipt before publish.
        f.complete(new CommandResult<>(CommandState.RESULT,reply.value));
    }
    private void retireOwner(Run r){
        boolean nativeClear=r.nativeClear,eglClean=r.eglInitiallyClean;RetireMode mode=RetireMode.NO_NATIVE;String why=r.reason;
        if(r.nativeAttachment!=null&&!nativeClear&&!r.skipRelease&&checkCurrent(r)){
            try{nativeClear=r.nativeAttachment.releaseWhileCurrent();}catch(Throwable e){nativeClear=false;}
            if(nativeClear)mode=RetireMode.VERIFIED_RELEASE;
        }
        Teardown ended=null;if(r.handle!=null){try{ended=backend.destroy(r.handle);}catch(Throwable e){ended=null;}eglClean=ended!=null&&ended.clean;
            if(!eglClean)why=ended==null?"EGL teardown unknown":ended.reason;}
        if(r.nativeAttachment!=null&&!nativeClear&&ended!=null&&ended.contextDestroyed){
            try{nativeClear=r.nativeAttachment.afterKnownContextDestroyed();}catch(Throwable e){nativeClear=false;}
            if(nativeClear)mode=RetireMode.KNOWN_CONTEXT_DESTROYED;
        }
        if(r.nativeAttachment!=null&&nativeClear&&eglClean&&ended!=null&&ended.clean){
            try{nativeClear=r.nativeAttachment.afterCleanEglTeardown();}catch(Throwable e){nativeClear=false;}
            if(!nativeClear)why="route surface lifetime not cleared";
        }
        if(!nativeClear||!eglClean)mode=RetireMode.UNVERIFIED;
        Retirement result;AttachOutcome failed=null;
        synchronized(monitor){quarantine|=!nativeClear||!eglClean;result=new Retirement(mode,eglClean,nativeClear,quarantine,why);lastRetirement=result;r.surface.retirementProof=result;
            if(!r.attach.isDone()){AttachState state=quarantine?AttachState.QUARANTINED:r.attachFailure;failed=new AttachOutcome(state,null,result,r.reason);}
            if(run==r){run=null;phase=Phase.IDLE;if(r.surface.revoked&&available==r.surface)available=null;}monitor.notifyAll();}
        if(failed!=null)r.attach.complete(failed);r.retirement.complete(result);
    }
    private void worker(){
        for(;;){Task task=null;Run retiring=null;List<Task> cancelled=null;
            synchronized(monitor){for(;;){
                if(Thread.interrupted()){quarantine=true;if(run!=null)cancelled=stopLocked(run,true);}
                if(run!=null&&run.stop){retiring=run;phase=Phase.RETIRING;break;}
                if(!queue.isEmpty()){task=queue.removeFirst();break;}
                if(shutdown){phase=Phase.STOPPED;return;}
                try{monitor.wait();}catch(InterruptedException e){quarantine=true;if(run!=null)cancelled=stopLocked(run,true);}
            }}
            if(cancelled!=null)cancel(cancelled);if(retiring!=null)retireOwner(retiring);else task.execute();
        }
    }
}
