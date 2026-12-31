#!/usr/bin/env python3
"""Pure real launcher gate: no JNI assumptions, no claimed filesystem/game behavior."""
from pathlib import Path
import tempfile,subprocess,shutil
root=Path(__file__).resolve().parents[1]
source=root/'src/io/opencore/voxelpreview/WorldSlotGate.java'
test=r'''
package io.opencore.voxelpreview;
import io.opencore.voxelpreview.WorldSlotGate.*;
public final class SlotGateFixture {
    static int checks;
    static void check(boolean ok){if(!ok)throw new AssertionError("check "+checks);checks++;}
    static WorldSlotGate ready(Snapshot snapshot){
        WorldSlotGate g=new WorldSlotGate();g.beginVisit();Token r=g.beginRefresh();
        check(r!=null&&r.action==Action.REFRESH&&r.slot==-1&&g.busy());
        check(g.finishRefresh(r,snapshot)&&!g.busy());return g;
    }
    public static void main(String[] args){
        final int[] slots={Integer.MIN_VALUE,-1,0,1,2,3,4,Integer.MAX_VALUE};
        for(int slot:slots){check(WorldSlotGate.validSlot(slot)==(slot>=0&&slot<=4));check(WorldSlotGate.typedSlot(slot)==(slot>=1&&slot<=3));}
        try{new Snapshot(null,State.READY,State.EMPTY,true);throw new AssertionError("null allowed");}catch(IllegalArgumentException expected){checks++;}
        for(State a:State.values())for(State b:State.values())for(State c:State.values())for(boolean copy:new boolean[]{false,true}){
            Snapshot list=new Snapshot(a,b,c,copy);
            for(int slot:slots){
                State state=slot==1?a:slot==2?b:slot==3?c:State.UNKNOWN;
                WorldSlotGate g=ready(list);
                check(g.state(slot)==state);
                boolean open=slot==0||state==State.READY;
                check(g.canOpen(slot)==open);
                Token o=g.beginOpen(slot);
                check((o!=null)==open);
                if(o!=null){
                    check(o.action==Action.OPEN&&o.slot==slot&&g.busy());
                    check(g.beginRefresh()==null&&g.beginOpen(0)==null&&g.propose(Action.CREATE,1)==null);
                    check(g.authorizeOpen(o)&&g.busy());
                    check(!g.authorizeOpen(o));
                    check(g.launchFailed(o)&&!g.busy());
                    check(!g.launchFailed(o));
                    Token failed=o;
                    o=g.beginOpen(slot);check(g.authorizeOpen(o)&&g.busy());
                    check(!g.launchFailed(failed)&&g.busy());
                    check(g.beginOpen(0)==null&&g.beginRefresh()==null);
                    g.endVisit();g.beginVisit();check(!g.busy()&&g.canOpen(0)&&!g.canOpen(1));
                }
                for(Action action:Action.values()){
                    WorldSlotGate m=ready(list);
                    boolean allowed=state==State.EMPTY&&(action==Action.CREATE||action==Action.DUPLICATE&&copy);
                    check(m.canPropose(action,slot)==allowed);
                    Proposal p=m.propose(action,slot);check((p!=null)==allowed);
                    if(p!=null){
                        check(!m.busy()); // selection not yet authorization
                        Token t=m.confirm(p);check(t!=null&&t.action==action&&t.slot==slot&&m.busy());
                        check(m.confirm(p)==null&&m.state(slot)==State.UNKNOWN);
                        check(!m.finishRefresh(t,list)&&!m.authorizeOpen(t));
                        check(m.finishMutation(t)&&!m.busy());
                        check(m.confirm(p)==null&&m.beginOpen(slot)==null); // no optimistic success
                        check(!m.finishMutation(t));
                        Token fresh=m.beginRefresh();check(fresh!=null&&m.finishRefresh(fresh,list));
                        // Even if the adapter returns the same snapshot object, refreshing invalidates stale dialogue confirmation.
                        check(m.confirm(p)==null&&m.state(slot)==state);
                    }else check(m.confirm(p)==null);
                }
            }
        }
        for(State finite:State.values())for(boolean copy:new boolean[]{false,true}){
            WorldSlotGate q=ready(new Snapshot(State.EMPTY,State.READY,State.BLOCKED,finite,copy));
            check(q.canOpen(4)==(finite==State.READY));check(q.propose(Action.CREATE,4)!=null==(finite==State.EMPTY));
            check(q.propose(Action.DUPLICATE,4)==null&&q.canOpen(2)&&!q.canOpen(3));
        }
        Snapshot empty=new Snapshot(State.EMPTY,State.EMPTY,State.EMPTY,true);
        WorldSlotGate g=new WorldSlotGate();check(g.beginRefresh()==null&&g.beginOpen(0)==null);
        g.beginVisit();Token old=g.beginRefresh();g.endVisit();g.beginVisit();
        check(g.busy()&&g.beginRefresh()==null&&g.beginOpen(0)==null);
        check(!g.finishRefresh(old,empty)&&!g.busy()&&g.state(1)==State.UNKNOWN);
        Token current=g.beginRefresh();check(!g.finishRefresh(old,empty)&&g.busy());
        check(g.finishRefresh(current,empty));
        Proposal stale=g.propose(Action.CREATE,2);g.endVisit();g.beginVisit();
        check(g.confirm(stale)==null);check(g.finishRefresh(g.beginRefresh(),empty));
        check(g.confirm(stale)==null);
        Proposal refreshStale=g.propose(Action.CREATE,2);check(g.finishRefresh(g.beginRefresh(),empty));
        check(g.confirm(refreshStale)==null);
        Proposal mutation=g.propose(Action.DUPLICATE,3);Token write=g.confirm(mutation);
        g.endVisit();g.beginVisit();check(g.busy()&&g.beginOpen(0)==null);
        check(!g.finishMutation(write)&&!g.busy()&&g.state(3)==State.UNKNOWN);
        Token failure=g.beginRefresh();check(g.finishRefresh(failure,null)&&g.state(1)==State.UNKNOWN);
        check(g.beginOpen(1)==null&&g.beginOpen(0)!=null);
        // A fake launch side effect runs only AFTER same-visit authorization. Stale
        // callback from a paused/recreated launcher must never invoke it.
        int launches=0;WorldSlotGate lifecycle=ready(empty);
        Token oldOpen=lifecycle.beginOpen(0);lifecycle.endVisit();lifecycle.beginVisit();
        if(lifecycle.authorizeOpen(oldOpen))launches++;
        check(launches==0&&!lifecycle.busy());
        Token retry=lifecycle.beginOpen(0);if(lifecycle.authorizeOpen(retry))launches++;
        check(launches==1&&lifecycle.busy());check(lifecycle.launchFailed(retry)&&!lifecycle.busy());
        Token accepted=lifecycle.beginOpen(0);if(lifecycle.authorizeOpen(accepted))launches++;
        check(launches==2&&lifecycle.busy()&&!lifecycle.launchFailed(retry));
        lifecycle.endVisit();lifecycle.beginVisit();check(!lifecycle.launchFailed(accepted)&&!lifecycle.busy());
        // Cross-instance token/proposal cannot settle the active command.
        WorldSlotGate first=ready(empty),second=ready(empty);
        Proposal p1=first.propose(Action.CREATE,1),p2=second.propose(Action.CREATE,1);
        check(second.confirm(p1)==null&&first.confirm(p2)==null);
        Token t1=first.confirm(p1),t2=second.confirm(p2);
        check(!first.finishMutation(t2)&&first.busy()&&!second.finishMutation(t1)&&second.busy());
        check(first.finishMutation(t1)&&second.finishMutation(t2));
        Token o1=first.beginOpen(0),o2=second.beginOpen(0);
        check(!second.authorizeOpen(o1)&&!first.authorizeOpen(o2));
        check(first.authorizeOpen(o1)&&second.authorizeOpen(o2));
        check(!second.launchFailed(o1)&&!first.launchFailed(o2));
        check(first.launchFailed(o1)&&second.launchFailed(o2));
        System.out.println("PASS "+checks+" fixed-slot action/confirmation/lifecycle assertions");
    }
}
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td);fixture=t/'SlotGateFixture.java';fixture.write_text(test,encoding='utf-8')
    compiler=[shutil.which('javac')] if shutil.which('javac') else ['java','-m','jdk.compiler/com.sun.tools.javac.Main']
    subprocess.run(compiler+['-encoding','UTF-8','-d',str(t),str(source),str(fixture)],check=True)
    subprocess.run(['java','-cp',str(t),'io.opencore.voxelpreview.SlotGateFixture'],check=True)
