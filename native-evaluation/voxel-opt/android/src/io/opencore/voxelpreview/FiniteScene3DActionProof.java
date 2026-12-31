// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.Arrays;

/** Exact before/after semantic comparison for an already-authorized typed
 * F256 action or paired disk result. Does not issue a command, establish
 * EGL liveness, claim fresh UI ownership, prove durable bytes, or grant
 * consent. The future owner route must bind both snapshots to its exact
 * command/worker/Visit/delivery token in addition to this predicate. */
final class FiniteScene3DActionProof {
    private FiniteScene3DActionProof(){}
    private static boolean noAuthority(FiniteScene3DInfo s){return !s.frontEligible()&&!s.swapCurrent()&&!s.editMetadataEligible();}
    private static boolean fixedRender(FiniteScene3DInfo b,FiniteScene3DInfo a){
        return b.sameGeneration(a)&&b.fault()==a.fault()&&b.sameFront(a)&&b.sameRoute(a)&&b.sameSwap(a)&&b.sameSwapCounters(a)&&b.rangeEquals(a,66,83);
    }
    private static boolean fixedScope(FiniteScene3DInfo b,FiniteScene3DInfo a){
        return b.sameIdentity(a)&&b.sameGeneration(a)&&b.sameWindow(a)&&b.samePose(a)&&b.samePending(a)&&b.sameSelection(a)&&
                fixedRender(b,a)&&noAuthority(a)&&b.rangeEquals(a,83,93)&&b.rangeEquals(a,233,241);
    }
    /** Expected accepted actual attempt, not preflight rejection. */
    static boolean attempt(FiniteScene3DInfo b,FiniteScene3DInfo a,int action,long status){
        if(b==null||a==null||action<1||action>3||!FiniteScene3DInfo.status(status)||b.generation()==0||b.pending()||b.blocked()!=0||b.fault()!=0||
                !b.route()||!b.frontEligible()||!b.swapCurrent()||!b.editMetadataEligible()||
                !fixedScope(b,a)||!b.sameDisk(a)||a.attempts()!=FiniteScene3DInfo.next(b.attempts())||
                a.at(154)!=1||a.at(155)!=a.attempts()||a.at(156)!=action||a.at(157)!=status||
                a.at(158)!=b.scene()||a.at(159)!=b.live()||a.at(160)!=b.operation()||a.at(161)!=b.selection()||a.at(162)!=b.material()||
                a.at(163)!=b.generation()||a.at(164)!=b.front()||a.at(165)!=b.routeId()||a.at(166)!=b.swap()||a.at(167)!=a.scene()||a.at(168)!=a.live()||
                !b.rangeEquals(a,134,137)||!b.rangeEquals(a,139,150)||a.savedDelta()!=b.savedDelta()||a.slots()!=b.slots()||
                a.at(241)!=1||a.at(242)!=b.amber()||a.at(243)!=b.slate()||a.at(244)!=b.inventoryRevision()||a.at(252)!=b.deltaRevision())return false;
        if(status!=0)return a.scene()==b.scene()&&a.epoch()==b.epoch()&&b.sameDurable(a);
        if(!a.dirty()||a.live()!=FiniteScene3DInfo.next(b.live()))return false;
        if(action==3){
            return a.historicalCraft()&&a.historicalCraftOutput()==1&&a.historicalCraftConsumed()==2&&a.at(169)==0&&
                    a.scene()==b.scene()&&a.epoch()==b.epoch()&&a.deltaRevision()==b.deltaRevision()&&a.at(137)==b.at(137)&&
                    b.slate()>=2&&a.slate()==b.slate()-2&&a.amber()==b.amber()+1&&a.inventoryRevision()==FiniteScene3DInfo.next(b.inventoryRevision());
        }
        if(a.historicalCraft()||a.at(169)!=1||a.at(176)!=a.deltaRevision()||Math.abs(a.at(170)-b.x())>1||
                a.at(171)<b.y()||a.at(171)>b.y()+1||Math.abs(a.at(172)-b.z())>1||
                a.scene()!=FiniteScene3DInfo.next(b.scene())||a.epoch()!=FiniteScene3DInfo.next(b.epoch())||
                a.deltaRevision()!=FiniteScene3DInfo.next(b.deltaRevision())||Math.abs(a.at(137)-b.at(137))>1)return false;
        return action==1?a.amber()==b.amber()&&a.slate()==b.slate()&&a.inventoryRevision()==b.inventoryRevision():
                b.amber()>=1&&a.amber()==b.amber()-1&&a.slate()==b.slate()&&a.inventoryRevision()==FiniteScene3DInfo.next(b.inventoryRevision());
    }
    /** Accepted pair CAS/reconcile operation; before must be exact known
     * state. Native requires prior FULL bytes CAS and fresh paired proof.
     * Status0 and digest comparison alone never grant UI success. */
    static boolean disk(FiniteScene3DInfo b,FiniteScene3DInfo a,boolean reconcile,long status){
        if(b==null||a==null||b.pending()||reconcile!=(b.blocked()!=0)||!fixedScope(b,a)||!b.sameAttempts(a)||
                a.scene()!=b.scene()||a.live()!=b.live()||a.at(137)!=b.at(137)||a.deltaRevision()!=b.deltaRevision()||
                a.slots()!=b.slots()||a.amber()!=b.amber()||a.slate()!=b.slate()||a.inventoryRevision()!=b.inventoryRevision()||
                a.epoch()<b.epoch()||a.epoch()-b.epoch()>18||a.operation()!=FiniteScene3DInfo.next(b.operation())||
                a.at(192)!=1||a.at(193)!=(reconcile?2:1)||a.at(194)!=b.scene()||a.at(195)!=b.live()||
                a.at(196)!=b.operation()||a.at(197)!=status||a.at(198)!=a.operation()||a.at(199)!=a.saved())return false;
        if(status==0){
            if(a.dirty()||a.blocked()!=0||a.saved()!=a.live()||a.savedDelta()!=a.deltaRevision())return false;
            if(reconcile)return Arrays.equals(a.priorDigest(),b.candidateDigest());
            return a.at(201)==FiniteScene3DInfo.PAIR_BASE+16*a.at(137)&&a.at(200)==(b.live()!=b.saved()?1:0)&&
                    (a.at(200)==1||Arrays.equals(a.priorDigest(),b.priorDigest()));
        }
        if(a.saved()!=b.saved()||a.savedDelta()!=b.savedDelta()||!Arrays.equals(a.priorDigest(),b.priorDigest()))return false;
        if(status==1)return reconcile&&a.blocked()==0&&a.dirty()==b.dirty()&&a.epoch()==b.epoch();
        return status==-19&&a.blocked()!=0&&a.at(141)==b.live()&&(!reconcile||Arrays.equals(a.candidateDigest(),b.candidateDigest()));
    }
}
