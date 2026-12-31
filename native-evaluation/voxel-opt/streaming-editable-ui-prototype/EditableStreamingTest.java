package io.opencore.voxelpreview;

import java.util.Random;
import java.util.concurrent.CountDownLatch;
import static io.opencore.voxelpreview.EditableStreamingContract.*;

final class EditableStreamingTest {
    static int checks;
    static final Identity ID=new Identity(2027,hash(11),hash(12),"0123456789abcdef0123456789abcdef");
    static final Identity OTHER=new Identity(2027,hash(11),hash(12),"fedcba9876543210fedcba9876543210");
    static String hash(long v){return String.format(java.util.Locale.ROOT,"%064x",v);}
    static Durable durable(long rev){return new Durable(ID,rev,hash(rev));}
    static Probe ready(Durable d){return new Probe(StoreStatus.READY,d);}
    static Pose pose(int x,int z){return new Pose(x*16+8.5,1.01,z*16+8.5,0,-.24f);}
    static Cpu opened(long s,Durable d){return new Cpu(s,d,d.revision,d.revision,1,-1,-1,pose(-1,-1));}
    static Cpu edit(Cpu a){return new Cpu(a.session,a.durable,a.mutation+1,a.savedMutation,a.windowRevision,a.x,a.z,a.pose);}
    static Cpu saved(Cpu a,Durable d){return new Cpu(a.session,d,a.mutation,a.mutation,a.windowRevision,a.x,a.z,a.pose);}
    static Cpu window(Cpu a,int x,int z,boolean teleport){return new Cpu(a.session,a.durable,a.mutation,a.savedMutation,a.windowRevision+1,x,z,teleport?pose(x,z):a.pose);}
    static EditableSessionGate.Completion complete(EditableSessionGate g,EditableSessionGate.Request r,Outcome o,Cpu actual,Probe p){return g.complete(r,r.context.session,r.context.generation,r.serial,o,actual,p);}
    static boolean reconcile(EditableSessionGate g,EditableSessionGate.Request r,Cpu actual,Probe p,boolean done){return g.reconcile(r.context.session,r.context.generation,r.serial,actual,p,done);}
    static void check(boolean b){if(!b)throw new AssertionError("assertion "+checks);checks++;}
    static void throwsBad(Runnable r){try{r.run();throw new AssertionError("malformed accepted");}catch(IllegalArgumentException expected){checks++;}}
    static final class Fixture {
        final EditableSessionGate g;EditableSessionGate.Context c;long frames=0;
        Fixture(){this(opened(1,durable(1)));}
        Fixture(Cpu initial){g=new EditableSessionGate(initial);attach(initial);}
        void attach(Cpu actual){
            c=g.reserveContext();check(c!=null);check(g.confirmContext(c,actual.session,c.generation,actual,actual));
            check(g.resize(c,160,120));g.foreground(true);check(!g.mayWalk(c));draw();
        }
        Frame proof(Cpu cpu){return new Frame(cpu,c.generation,++frames,true,9,0,200,80,2);}
        void draw(){Cpu a=g.authoritative();check(g.frame(c,a,proof(a))&&g.mayWalk(c));}
        Cpu successfulEdit(){
            Cpu a=g.authoritative();EditableSessionGate.Request r=g.proposeEdit(c,Action.PLACE,7);check(r!=null&&!g.mayWalk(c));check(g.authorize(r,c.generation,a));
            Cpu b=edit(a);EditableSessionGate.Completion k=complete(g,r,Outcome.OK,b,null);check(k.confirmed&&k.visible&&k.changed&&g.dirty());
            check(!g.mayWalk(c));draw();return b;
        }
        EditableSessionGate.Request saveRequest(Cpu before,Durable candidate){EditableSessionGate.Request r=g.proposeSave(c,new SavePlan(before,candidate));check(r!=null&&g.authorize(r,c.generation,before));return r;}
        void retire(Cpu actual,boolean abandon){
            EditableSessionGate.Context old=g.pause();check(old==c);
            if(abandon){check(!g.authorizeAbandon(old));check(g.knownStopped(old));check(g.authorizeAbandon(old));}
            else check(g.authorizeRelease(old));
            check(g.confirmInactive(old,actual.session,0,actual));
        }
        void closeClean(){
            EditableSessionGate.Close t=g.close(c,null);check(t!=null&&!t.discardConfirmed);
            check(!g.authorizeClose(t,t.session,0,g.authoritative()));
            check(g.authorizeRelease(c)&&g.confirmInactive(c,t.session,0,g.authoritative()));
            check(g.authorizeClose(t,t.session,0,g.authoritative())&&g.confirmClosed(t,t.session,true));
            check(g.authoritative()==null&&g.reserveContext()==null);
        }
    }
    static void malformed(){
        throwsBad(()->new Durable(ID,0,hash(1)));throwsBad(()->new Durable(null,1,hash(1)));throwsBad(()->new Identity(2027,hash(0),hash(12),ID.world));throwsBad(()->new Identity(2027,hash(11),hash(0),ID.world));throwsBad(()->new Identity(2027,hash(11),hash(12),"bad"));throwsBad(()->new Durable(ID,1,"bad"));
        throwsBad(()->new Probe(StoreStatus.READY,null));throwsBad(()->new Probe(StoreStatus.EMPTY,durable(1)));
        throwsBad(()->new Pose(Double.NaN,1,0,0,0));throwsBad(()->new Pose(0,16,0,0,0));throwsBad(()->new Pose(0,1,0,0,Float.NaN));
        throwsBad(()->new Cpu(0,durable(1),1,1,1,-1,-1,pose(-1,-1)));
        throwsBad(()->new Cpu(1,durable(1),1,2,1,-1,-1,pose(-1,-1)));
        throwsBad(()->new Cpu(1,durable(1),1,1,1,-1,-1,pose(100,100)));
        throwsBad(()->new Cpu(1,durable(1),1,1,1,MAX_CENTER+1,-1,pose(MAX_CENTER+1,-1)));
        throwsBad(()->new SavePlan(opened(1,durable(1)),durable(2)));
        Cpu a=edit(opened(1,durable(1)));
        throwsBad(()->new SavePlan(a,durable(3)));
        throwsBad(()->new SavePlan(a,new Durable(OTHER,2,hash(2))));
        throwsBad(()->new SavePlan(a,new Durable(new Identity(2028,ID.generator,ID.registry,ID.world),2,hash(2))));
        for(int i=0;i<8;i++){int n=i;throwsBad(()->new Frame(a,n==0?0:1,1,n!=1,n==2?8:9,n==3?1:0,n==4?-1:n==5?Long.MAX_VALUE:1,n==6?Long.MAX_VALUE:1,n==7?CELLS+1L:0));}
        check(center(-MAX_CENTER,MAX_CENTER)&&!center(Integer.MIN_VALUE,0)&&checkedSize(8192,1)&&!checkedSize(0,1));
    }
    static EditableStoreGate menu(StoreStatus status){
        EditableStoreGate g=new EditableStoreGate();g.enter();EditableStoreGate.Request r=g.propose(EditableStoreGate.Command.PROBE);check(r!=null&&g.dispatch(r));check(g.settleProbe(r,new Probe(status,status==StoreStatus.READY?durable(1):null)));return g;
    }
    static void store(){
        for(StoreStatus status:StoreStatus.values()){
            EditableStoreGate g=menu(status);
            check((g.proposeCreate(ID)!=null)==(status==StoreStatus.EMPTY));
            check((g.propose(EditableStoreGate.Command.OPEN)!=null)==(status==StoreStatus.READY));
            check(g.propose(EditableStoreGate.Command.CREATE)==null&&g.proposeCreate(null)==null);
        }
        EditableStoreGate g=menu(StoreStatus.EMPTY);EditableStoreGate.Request create=g.proposeCreate(ID);
        check(create!=null&&g.dispatch(create)&&!g.dispatch(create)&&g.proposeCreate(ID)==null);
        check(g.settleCreate(create,Outcome.OK,ready(durable(1)))&&g.probe().status==StoreStatus.READY);
        check(g.proposeCreate(ID)==null); // no overwrite, creation does not implicitly open
        EditableStoreGate.Request open=g.propose(EditableStoreGate.Command.OPEN);check(g.dispatch(open));
        Cpu a=opened(1,durable(1));EditableStoreGate.OpenResult opened=g.settleOpen(open,Outcome.OK,a,false);
        check(opened.visible&&opened.lease==a&&g.heldVerified()&&!g.idle());
        check(!g.nativeClosed(a,2,true)&&!g.nativeClosed(a,1,false));
        check(g.nativeClosed(a,1,true)&&g.idle()&&g.probe().status==StoreStatus.UNKNOWN);
        g=menu(StoreStatus.EMPTY);create=g.proposeCreate(ID);g.leave();g.enter();check(!g.dispatch(create));
        g=menu(StoreStatus.EMPTY);create=g.proposeCreate(ID);check(g.dispatch(create));g.leave();g.enter();
        check(!g.settleCreate(create,Outcome.OK,ready(durable(1)))&&g.probe().status==StoreStatus.UNKNOWN);
        g=menu(StoreStatus.EMPTY);create=g.proposeCreate(ID);check(g.dispatch(create));
        check(!g.settleCreate(create,Outcome.OK,ready(new Durable(OTHER,1,hash(1))))&&g.probe().status==StoreStatus.UNKNOWN);
        g=menu(StoreStatus.EMPTY);create=g.proposeCreate(ID);check(g.dispatch(create));check(!g.settleCreate(create,Outcome.INDETERMINATE,null)&&g.probe().status==StoreStatus.UNKNOWN);
        g=menu(StoreStatus.READY);open=g.propose(EditableStoreGate.Command.OPEN);check(g.dispatch(open));g.leave();g.enter();
        opened=g.settleOpen(open,Outcome.OK,a,false);check(!opened.visible&&opened.lease==a&&!g.idle()&&g.nativeClosed(a,1,true));
        g=menu(StoreStatus.READY);open=g.propose(EditableStoreGate.Command.OPEN);check(g.dispatch(open));
        opened=g.settleOpen(open,Outcome.INDETERMINATE,null,false);check(!opened.visible&&g.ownerUnknown()&&!g.idle());
        EditableStoreGate.OwnerCheck staleOwner=g.beginOwnerCheck();check(staleOwner!=null&&g.beginOwnerCheck()==null);
        check(g.reconcileUnknownOwner(staleOwner,null,false)==null&&g.ownerUnknown());
        EditableStoreGate.OwnerCheck nextOwner=g.beginOwnerCheck();check(nextOwner!=null&&g.reconcileUnknownOwner(staleOwner,null,true)==null&&g.ownerUnknown());
        check(g.reconcileUnknownOwner(nextOwner,a,true)==null&&g.ownerUnknown());
        nextOwner=g.beginOwnerCheck();check(g.reconcileUnknownOwner(nextOwner,a,false).lease==a&&!g.idle()&&g.nativeClosed(a,1,true)&&g.idle());
        // Even after a new ambiguous open, an old positive 'none' result cannot unblock it.
        EditableStoreGate.Request again=g.propose(EditableStoreGate.Command.PROBE);check(g.dispatch(again)&&g.settleProbe(again,ready(durable(1))));
        again=g.propose(EditableStoreGate.Command.OPEN);check(g.dispatch(again)&&!g.settleOpen(again,Outcome.INDETERMINATE,null,false).visible);
        EditableStoreGate.OwnerCheck currentOwner=g.beginOwnerCheck();check(g.reconcileUnknownOwner(staleOwner,null,true)==null&&g.ownerUnknown()&&g.reconcileUnknownOwner(currentOwner,null,true)!=null);
        g=menu(StoreStatus.READY);open=g.propose(EditableStoreGate.Command.OPEN);check(g.dispatch(open));
        check(!g.settleOpen(open,Outcome.INDETERMINATE,null,false).visible&&g.ownerUnknown());
        check(g.reconcileUnknownOwner(g.beginOwnerCheck(),null,true)!=null&&!g.ownerUnknown()&&g.idle());
        g=menu(StoreStatus.READY);open=g.propose(EditableStoreGate.Command.OPEN);check(g.dispatch(open));
        Cpu wrong=opened(6,new Durable(OTHER,1,hash(1)));check(!g.settleOpen(open,Outcome.OK,wrong,false).visible&&!g.idle());
        check(g.nativeClosed(wrong,6,true));
        EditableStoreGate epoch=menu(StoreStatus.READY);Probe same=epoch.probe();EditableStoreGate.Request stale=epoch.propose(EditableStoreGate.Command.OPEN);
        EditableStoreGate.Request refresh=epoch.propose(EditableStoreGate.Command.PROBE);check(epoch.dispatch(refresh)&&epoch.settleProbe(refresh,same)&&!epoch.dispatch(stale));
        EditableStoreGate other=menu(StoreStatus.READY);open=other.propose(EditableStoreGate.Command.OPEN);
        check(!g.dispatch(open)&&other.dispatch(open)); // cross instance
        check(!g.nativeClosed(a,1,true)); // stale old session close acknowledgement cannot release new
    }
    static void edits(){
        Fixture f=new Fixture();EditableSessionGate g=f.g;EditableSessionGate.Context c=f.c;
        Cpu a=g.authoritative();
        check(g.proposeEdit(c,Action.PLACE,0)==null&&g.proposeEdit(c,Action.PLACE,8)==null&&g.proposeEdit(c,Action.REMOVE,1)==null);
        for(Outcome status:new Outcome[]{Outcome.NO_CHANGE,Outcome.BLOCKED_UNKNOWN,Outcome.BLOCKED_UNSUPPORTED,Outcome.BLOCKED_COLLISION,Outcome.BLOCKED_BUDGET}){
            EditableSessionGate.Request r=g.proposeEdit(c,Action.REMOVE,0);check(r!=null&&g.authorize(r,c.generation,a));
            EditableSessionGate.Completion k=complete(g,r,status,a,null);check(k.confirmed&&k.visible&&!k.changed&&!g.dirty()&&g.authoritative().exact(a));f.draw();
        }
        Cpu b=f.successfulEdit();check(b.mutation==2&&b.durable.revision==1);
        check(g.proposeWindow(c,Action.KEEP_POSE,0,-1)==null&&g.proposeWindow(c,Action.TELEPORT,-1,-1)==null&&g.close(c,null)==null);
        EditableSessionGate.Discard consent=g.proposeDiscard(c);check(consent!=null);
        Cpu second=f.successfulEdit();check(g.close(c,consent)==null);
        EditableSessionGate.Request r=f.saveRequest(second,durable(3));check(g.proposeEdit(c,Action.REMOVE,0)==null&&g.close(c,null)==null);
        Frame oldDraw=new Frame(second,c.generation,f.frames+1,true,9,0,1,0,0);Cpu clean=saved(second,durable(3));EditableSessionGate.Completion k=complete(g,r,Outcome.OK,clean,ready(durable(3)));check(k.confirmed&&k.changed&&!g.dirty()&&!oldDraw.matches(clean,c.generation));f.draw();
        check(g.proposeDiscard(c)==null&&g.mayWalk(c)&&!g.maySave(c));
        // Explicit same-center KeepPose no change, teleport exact next transaction, no edit or save change.
        r=g.proposeWindow(c,Action.KEEP_POSE,clean.x,clean.z);check(g.authorize(r,c.generation,clean));check(complete(g,r,Outcome.NO_CHANGE,clean,null).confirmed);f.draw();
        r=g.proposeWindow(c,Action.TELEPORT,MAX_CENTER,-MAX_CENTER);check(g.authorize(r,c.generation,clean));
        Cpu moved=window(clean,MAX_CENTER,-MAX_CENTER,true);check(complete(g,r,Outcome.OK,moved,null).changed&&!g.dirty());f.draw();
        Frame proof=new Frame(moved,c.generation,f.frames,true,9,0,200,80,2);EditableSessionGate.LocalDiagnostic diag=g.diagnostic(c,moved,proof);
        check(diag!=null&&!diag.dirty&&diag.knownFaces==200&&diag.completedDraws==f.frames);
        check(g.diagnostic(c,moved,new Frame(moved,c.generation+1,f.frames,true,9,0,0,0,0))==null);
        g.foreground(false);check(g.diagnostic(c,moved,proof)==null);g.foreground(true);
        f.closeClean();
    }
    static void receiptFaults(){
        Fixture f=new Fixture();EditableSessionGate g=f.g;EditableSessionGate.Context c=f.c;Cpu a=g.authoritative();
        EditableSessionGate.Request r=g.proposeEdit(c,Action.PLACE,1);long oldSerial=r.serial;
        check(g.cancel(r));r=g.proposeEdit(c,Action.PLACE,1);check(r.serial>oldSerial&&g.authorize(r,c.generation,a));
        Cpu b=edit(a);check(!g.complete(r,c.session,c.generation,oldSerial,Outcome.OK,b,null).confirmed&&g.uncertain()&&!g.mayWalk(c));
        check(!g.reconcile(c.session,c.generation+1,r.serial,b,null,true)&&!g.reconcile(c.session+1,c.generation,r.serial,b,null,true));
        check(reconcile(g,r,b,null,true));f.draw();check(g.dirty());
        // Consent before an attempted save/refusal must not authorize discard after the situation changes.
        EditableSessionGate.Discard oldConsent=g.proposeDiscard(c);check(oldConsent!=null);
        r=f.saveRequest(b,durable(2));check(complete(g,r,Outcome.NO_CHANGE,b,ready(durable(1))).confirmed);f.draw();
        check(g.close(c,oldConsent)==null);
    }
    static void saveFaults(){
        Fixture f=new Fixture();EditableSessionGate g=f.g;EditableSessionGate.Context c=f.c;Cpu a=f.successfulEdit();
        Durable candidate=durable(2), wrong=new Durable(ID,2,hash(99));
        EditableSessionGate.Request r=f.saveRequest(a,candidate);Cpu b=saved(a,wrong);
        check(!complete(g,r,Outcome.OK,b,ready(wrong)).confirmed&&g.uncertain()&&g.dirty()&&!g.mayWalk(c));
        check(g.proposeEdit(c,Action.REMOVE,0)==null&&g.proposeSave(c,new SavePlan(a,candidate))==null&&g.proposeDiscard(c)==null&&g.close(c,null)==null);
        check(!reconcile(g,r,b,ready(wrong),true));
        check(!reconcile(g,r,a,ready(a.durable),false));
        check(!reconcile(g,r,a,new Probe(StoreStatus.RECOVERY_REQUIRED,null),true));
        check(reconcile(g,r,a,ready(a.durable),true)&&g.dirty()&&!g.uncertain());f.draw();
        r=f.saveRequest(a,candidate);Cpu committed=saved(a,candidate);
        check(!complete(g,r,Outcome.INDETERMINATE,null,null).confirmed&&g.uncertain());
        check(!reconcile(g,r,committed,ready(wrong),true));
        check(reconcile(g,r,committed,ready(candidate),true)&&!g.dirty()&&!g.uncertain());f.draw();
        Cpu next=f.successfulEdit();r=f.saveRequest(next,durable(3));
        Durable competing=new Durable(ID,3,hash(123));check(complete(g,r,Outcome.CONFLICT,next,ready(competing)).confirmed&&g.conflicted()&&g.dirty());f.draw();
        check(g.proposeEdit(c,Action.REMOVE,0)==null&&g.proposeWindow(c,Action.TELEPORT,0,0)==null&&g.proposeSave(c,new SavePlan(next,durable(3)))==null);
        EditableSessionGate.Discard consent=g.proposeDiscard(c);check(consent!=null);g.foreground(false);g.foreground(true);check(g.close(c,consent)==null);
        consent=g.proposeDiscard(c);EditableSessionGate.Close t=g.close(c,consent);check(t!=null&&t.discardConfirmed);
        check(!g.authorizeClose(t,t.session,0,next)&&g.authorizeRelease(c));
        check(!g.confirmInactive(c,t.session,1,next)&&g.confirmInactive(c,t.session,0,next));
        check(!g.authorizeClose(t,t.session,0,committed)&&g.authorizeClose(t,t.session,0,next));
        check(!g.confirmClosed(t,t.session+1,true)&&!g.confirmClosed(t,t.session,false)&&g.confirmClosed(t,t.session,true));
    }
    static void lifecycle(){
        // Save authorized then loses focus: authoritative commit settles, stale UI does not claim success.
        Fixture f=new Fixture();EditableSessionGate g=f.g;Cpu a=f.successfulEdit();EditableSessionGate.Request r=f.saveRequest(a,durable(2));
        EditableSessionGate.Context old=g.pause();check(!g.authorizeRelease(old)&&g.reserveContext()==null);
        Cpu clean=saved(a,durable(2));EditableSessionGate.Completion k=complete(g,r,Outcome.OK,clean,ready(durable(2)));
        check(k.confirmed&&k.changed&&!k.visible&&!g.dirty());check(g.authorizeRelease(old)&&g.confirmInactive(old,clean.session,0,clean));f.attach(clean);check(f.c.generation>old.generation&&!g.mayWalk(old));f.closeClean();
        // Lost dispatched callback on actual stopped GL => unknown. Read validated exact current primary.
        f=new Fixture();g=f.g;a=f.successfulEdit();r=f.saveRequest(a,durable(2));old=g.pause();
        check(g.knownStopped(old)&&g.uncertain()&&!g.authorizeRelease(old)&&g.authorizeAbandon(old));
        clean=saved(a,durable(2));check(g.confirmInactive(old,clean.session,0,clean));
        check(g.reserveContext()==null&&!complete(g,r,Outcome.OK,clean,ready(durable(2))).confirmed);
        check(reconcile(g,r,clean,ready(durable(2)),true));f.attach(clean);check(!g.dirty());f.closeClean();
        // Old authority after dispatch cannot be silently accepted with wrong window/edit stamp.
        f=new Fixture();g=f.g;old=f.c;a=g.authoritative();r=g.proposeEdit(old,Action.REMOVE,0);check(g.authorize(r,old.generation,a));
        Cpu impossible=edit(edit(a));check(!complete(g,r,Outcome.OK,impossible,null).confirmed&&g.uncertain());
        check(!reconcile(g,r,impossible,null,true));check(reconcile(g,r,edit(a),null,true));f.draw();check(g.dirty());
        // Before-dispatch pause/resize cancels stale operation; no dirty false positive.
        r=g.proposeEdit(old,Action.REMOVE,0);g.foreground(false);g.foreground(true);check(!g.authorize(r,old.generation,g.authoritative()));f.draw();
        r=g.proposeEdit(old,Action.REMOVE,0);check(!g.resize(old,0,0)&&!g.authorize(r,old.generation,g.authoritative())&&!g.mayWalk(old));check(g.resize(old,160,120));f.draw();
    }
    static void renderAndOwnership(){
        Fixture f=new Fixture();EditableSessionGate g=f.g;EditableSessionGate.Context c=f.c;Cpu a=g.authoritative();
        g.drawFailed(c);check(!g.mayDraw(c)&&g.diagnostic(c,a,new Frame(a,c.generation,f.frames,true,9,0,0,0,0))==null);
        // Pose may advance before draw error. Reattach actual CPU, don't force sampled position.
        Cpu moved=new Cpu(a.session,a.durable,a.mutation,a.savedMutation,a.windowRevision,a.x,a.z,new Pose(a.pose.x+.1,a.pose.y,a.pose.z,0,-.24f));
        f.retire(moved,true);f.attach(moved);c=f.c;check(g.authoritative().exact(moved));
        check(!g.resize(c,0,0)&&!g.mayWalk(c)&&g.resize(c,160,120));f.draw();
        // Unexpected logical state on authorize latches ownership uncertainty, no side effect.
        EditableSessionGate.Request r=g.proposeEdit(c,Action.PLACE,1);check(!g.authorize(r,c.generation,edit(moved))&&g.uncertain());
        f.retire(moved,true);EditableSessionGate.OwnerCheck stale=g.beginOwnerCheck();check(g.reserveContext()==null&&stale!=null&&!g.reconcileOwner(stale,edit(moved),0,true));
        EditableSessionGate.OwnerCheck retry=g.beginOwnerCheck();check(retry!=null&&!g.reconcileOwner(stale,moved,0,true)&&!g.reconcileOwner(retry,moved,1,true));
        check(g.reconcileOwner(g.beginOwnerCheck(),moved,0,true));f.attach(moved);f.closeClean();
        // Clean explicit return before any GL context is initialized is supported.
        g=new EditableSessionGate(opened(7,durable(1)));g.foreground(true);EditableSessionGate.Close t=g.close(null,null);
        check(t!=null&&g.authorizeClose(t,7,0,g.authoritative())&&g.confirmClosed(t,7,true));
    }
    static void crashAndRevision(){
        // Process death discards UI authority and volatile dirty state, not user data on disk.
        // Reopen is explicit from a fresh checked primary and cannot inherit any old token.
        Fixture f=new Fixture();Cpu dirty=f.successfulEdit();EditableSessionGate.Request pending=f.saveRequest(dirty,durable(2));
        f.g.pause(); // old dispatched save did not return; process death may leave old or complete new primary
        for(long rev:new long[]{1,2}){
            EditableStoreGate fresh=new EditableStoreGate();fresh.enter();
            check(fresh.probe().status==StoreStatus.UNKNOWN&&fresh.propose(EditableStoreGate.Command.OPEN)==null);
            EditableStoreGate.Request probe=fresh.propose(EditableStoreGate.Command.PROBE);check(fresh.dispatch(probe)&&fresh.settleProbe(probe,ready(durable(rev))));
            EditableStoreGate.Request open=fresh.propose(EditableStoreGate.Command.OPEN);check(fresh.dispatch(open));
            Cpu actual=opened(100+rev,durable(rev));EditableStoreGate.OpenResult result=fresh.settleOpen(open,Outcome.OK,actual,false);
            check(result.visible&&result.lease==actual&&!actual.dirty()&&actual.mutation==rev);
            Fixture rebuilt=new Fixture(actual);check(!rebuilt.g.dirty()&&!complete(rebuilt.g,pending,Outcome.OK,saved(dirty,durable(2)),ready(durable(2))).confirmed);
            rebuilt.closeClean();check(fresh.nativeClosed(actual,actual.session,true));
        }
        Fixture last=new Fixture(opened(88,durable(Long.MAX_VALUE)));
        check(last.g.proposeEdit(last.c,Action.PLACE,1)==null&&!last.g.maySave(last.c));last.closeClean();
        Cpu highest=new Cpu(91,durable(Long.MAX_VALUE-1),Long.MAX_VALUE,Long.MAX_VALUE-1,1,-1,-1,pose(-1,-1));
        check(new SavePlan(highest,durable(Long.MAX_VALUE)).candidate.revision==Long.MAX_VALUE);
        // A same world UUID alone is NOT identity: seed or either policy mismatch rejects.
        for(Identity other:new Identity[]{new Identity(ID.seed+1,ID.generator,ID.registry,ID.world),new Identity(ID.seed,hash(19),ID.registry,ID.world),new Identity(ID.seed,ID.generator,hash(20),ID.world)}){
            check(!new Durable(other,2,hash(2)).sameWorld(durable(2)));
            throwsBad(()->new SavePlan(edit(opened(1,durable(1))),new Durable(other,2,hash(2))));
        }
    }
    static void randomTraces(){
        Random rand=new Random(203631);
        for(int run=0;run<400;run++){
            Fixture f=new Fixture();EditableSessionGate g=f.g;EditableSessionGate.Context c=f.c;long mutation=1,savedMutation=1,durableRev=1,windowRev=1;
            for(int i=0;i<75;i++){
                Cpu a=g.authoritative();int op=rand.nextInt(6);
                if(op<3){
                    EditableSessionGate.Request r=g.proposeEdit(c,op==0?Action.REMOVE:Action.PLACE,op==0?0:1+rand.nextInt(7));check(r!=null&&g.authorize(r,c.generation,a));
                    boolean accepted=rand.nextBoolean();Cpu actual=accepted?edit(a):a;
                    check(complete(g,r,accepted?Outcome.OK:Outcome.BLOCKED_UNKNOWN,actual,null).confirmed);if(accepted)mutation++;
                    f.draw();
                }else if(op==3){
                    if(mutation==savedMutation)check(!g.maySave(c));
                    else{
                        Durable candidate=durable(mutation);EditableSessionGate.Request r=f.saveRequest(a,candidate);boolean done=rand.nextBoolean();
                        Cpu actual=done?saved(a,candidate):a;
                        if(rand.nextBoolean())check(complete(g,r,done?Outcome.OK:Outcome.NO_CHANGE,actual,ready(actual.durable)).confirmed);
                        else {check(!complete(g,r,Outcome.INDETERMINATE,null,null).confirmed);check(reconcile(g,r,actual,ready(actual.durable),true));}
                        if(done){durableRev=mutation;savedMutation=mutation;}f.draw();
                    }
                }else if(op==4){
                    EditableSessionGate.Request r=g.proposeWindow(c,Action.TELEPORT,rand.nextInt(11)-5,rand.nextInt(11)-5);
                    if(mutation!=savedMutation)check(r==null);
                    else {check(r!=null&&g.authorize(r,c.generation,a));check(complete(g,r,Outcome.OK,window(a,r.x,r.z,true),null).confirmed);windowRev++;f.draw();}
                }else {
                    EditableSessionGate.Context old=c;f.retire(a,rand.nextBoolean());f.attach(a);c=f.c;check(c.generation>old.generation&&!g.mayWalk(old));
                }
                Cpu actual=g.authoritative();check(actual.mutation==mutation&&actual.savedMutation==savedMutation&&actual.durable.revision==durableRev&&actual.windowRevision==windowRev&&g.dirty()==(mutation!=savedMutation));
            }
        }
    }
    static void races()throws Exception{
        for(int i=0;i<200;i++){
            Fixture f=new Fixture();EditableSessionGate g=f.g;EditableSessionGate.Context c=f.c;Cpu a=g.authoritative();EditableSessionGate.Request r=g.proposeEdit(c,Action.PLACE,1);
            CountDownLatch start=new CountDownLatch(1);boolean[] authorized={false};EditableSessionGate.Context[] old={null};
            Thread t=new Thread(()->{try{start.await();authorized[0]=g.authorize(r,c.generation,a);}catch(InterruptedException e){throw new RuntimeException(e);}});
            Thread u=new Thread(()->{try{start.await();old[0]=g.pause();}catch(InterruptedException e){throw new RuntimeException(e);}});
            t.start();u.start();start.countDown();t.join();u.join();check(old[0]==c&&!g.mayWalk(c));
            if(authorized[0]){EditableSessionGate.Completion k=complete(g,r,Outcome.OK,edit(a),null);check(k.confirmed&&!k.visible&&g.dirty());}
            else check(!complete(g,r,Outcome.OK,edit(a),null).confirmed&&!g.dirty());
        }
    }
    public static void main(String[] args)throws Exception{
        malformed();store();edits();receiptFaults();saveFaults();lifecycle();renderAndOwnership();crashAndRevision();randomTraces();races();
        System.out.println("PASS "+checks+" editable streaming identity/CAS/dirty/context/crash contract assertions");
    }
}
