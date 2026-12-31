package io.opencore.voxelpreview;
import io.opencore.voxelpreview.WorldSlotGate.*;

/** Actual patched production launcher gate. No file/native side effect in this host test. */
final class StreamingLauncherGateTest {
    static int checks;
    static void check(boolean b){if(!b)throw new AssertionError("launcher integration "+checks);checks++;}
    static final Snapshot READY=new Snapshot(State.READY,State.EMPTY,State.BLOCKED,State.READY,true);
    static WorldSlotGate fresh(){WorldSlotGate g=new WorldSlotGate();g.beginVisit();Token r=g.beginRefresh();check(r!=null&&g.beginOpenPreview()==null);check(g.finishRefresh(r,READY)&&g.canOpenPreview());return g;}
    public static void main(String[] args){
        WorldSlotGate g=new WorldSlotGate();check(!g.canOpenPreview()&&g.beginOpenPreview()==null);
        g=fresh();Token p=g.beginOpenPreview();check(p!=null&&p.action==Action.OPEN_PREVIEW&&p.slot==-1&&!g.canOpen(0)&&!g.canOpen(1)&&!g.canOpen(4)&&g.beginOpenPreview()==null&&g.beginRefresh()==null&&g.propose(Action.CREATE,2)==null);
        check(g.authorizeOpen(p)&&!g.canOpenPreview()&&!g.authorizeOpen(p));check(g.launchFailed(p)&&g.canOpenPreview()&&g.canOpen(1)&&g.canOpen(4)&&!g.launchFailed(p));
        Token old=g.beginOpenPreview();g.endVisit();g.beginVisit();check(!g.authorizeOpen(old)&&g.canOpenPreview());
        Token next=g.beginOpenPreview();check(g.authorizeOpen(next)&&!g.launchFailed(old));g.endVisit();g.beginVisit();check(g.canOpenPreview()&&!g.launchFailed(next));
        g=fresh();Token regular=g.beginOpen(4);check(regular!=null&&g.beginOpenPreview()==null);check(g.authorizeOpen(regular)&&g.beginOpenPreview()==null);check(g.launchFailed(regular)&&g.canOpenPreview());
        g=fresh();Proposal q=g.propose(Action.CREATE,2);Token file=g.confirm(q);check(file!=null&&g.beginOpenPreview()==null);check(g.finishMutation(file)&&g.canOpenPreview());check(!g.canOpen(1)); // check refresh is invalidated
        WorldSlotGate other=fresh();Token p1=g.beginOpenPreview(),p2=other.beginOpenPreview();check(p1!=null&&p2!=null&&!g.authorizeOpen(p2)&&!other.authorizeOpen(p1));check(g.authorizeOpen(p1)&&other.authorizeOpen(p2));check(!g.launchFailed(p2)&&!other.launchFailed(p1));check(g.launchFailed(p1)&&other.launchFailed(p2));
        System.out.println("PASS "+checks+" exact cross-scene launcher reservation/rollback assertions");
    }
}
