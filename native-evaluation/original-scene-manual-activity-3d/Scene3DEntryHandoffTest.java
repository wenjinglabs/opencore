// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

/** Pure process shared gate regression: never a second active streaming mode. */
final class Scene3DEntryHandoffTest {
    static int checks;static void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why);}
    public static void main(String[]args){
        for(StreamingEntryGate.Mode old:new StreamingEntryGate.Mode[]{StreamingEntryGate.Mode.ROAM,StreamingEntryGate.Mode.BENCHMARK,StreamingEntryGate.Mode.EDITABLE}){
            StreamingEntryGate g=new StreamingEntryGate();Scene3DEntryHandoff h=new Scene3DEntryHandoff(g);
            StreamingEntryGate.Entry oldPending=g.offer(old);ok(oldPending!=null&&h.offer(false)==null&&h.offer(true)==null,"pending old blocks scene");
            StreamingEntryGate.Entry oldActive=g.claim(old);ok(oldActive==oldPending&&h.offer(false)==null&&h.offer(true)==null,"active/parked old blocks new");
            ok(g.finish(oldActive),"exact old finish");
            Scene3DEntryHandoff.Offer first=h.offer(false);ok(first!=null&&h.hasLease()&&!h.canResume()&&g.offer(old)==null&&g.claim(old)==null,"new offer blocks old not steal");
            ok(h.claim()!=null&&!h.canResume()&&h.offer(false)==null&&h.offer(true)==null,"one actual initial claim");
        }
        StreamingEntryGate g=new StreamingEntryGate();Scene3DEntryHandoff h=new Scene3DEntryHandoff(g);
        ok(h.claim()==null&&h.offer(true)==null&&!h.hasLease(),"direct Activity intent no authority");
        Scene3DEntryHandoff.Offer old=h.offer(false);h.cancel(old);ok(!g.busy()&&!h.hasLease()&&h.claim()==null,"failed launch exact cancel");
        Scene3DEntryHandoff.Offer next=h.offer(false);h.cancel(old);ok(next!=null&&g.busy(),"stale cancel can't clear new offer");h.cancelUnclaimed();ok(!g.busy()&&!h.hasLease(),"launcher return cancels unclaimed");
        ok(h.offer(false)!=null,"explicit new offer");StreamingEntryGate.Entry e=h.claim();ok(e!=null&&g.active(e)&&h.claim()==null,"one claim exact");
        ok(!h.releaseParked(e,true),"actual active view cannot clear gate");ok(h.detach(e,false)&&h.canResume()&&g.busy(),"parked CPU/uncertain retains gate");
        for(StreamingEntryGate.Mode m:new StreamingEntryGate.Mode[]{StreamingEntryGate.Mode.ROAM,StreamingEntryGate.Mode.BENCHMARK,StreamingEntryGate.Mode.EDITABLE})ok(g.offer(m)==null,"retained scene blocks old mode");
        ok(h.offer(false)==null,"initial open never silently resumes");Scene3DEntryHandoff.Offer resume=h.offer(true);ok(resume!=null&&!h.canResume(),"explicit resume offer exact");
        h.cancelUnclaimed();ok(h.canResume()&&g.active(e),"cancelling unclaimed resume preserves old lease");
        ok(h.offer(true)!=null&&h.claim()==e,"same lease not new");
        ok(h.detach(e,true)&&!g.busy()&&!h.hasLease(),"exact clean no-owner releases shared gate");
        StreamingEntryGate.Entry post=g.offer(StreamingEntryGate.Mode.EDITABLE);ok(post!=null,"old can now acquire");ok(!h.releaseParked(e,true),"stale clean proof cannot release newer owner");g.cancel(post);
        ok(h.offer(false)!=null,"second initial scene explicit");StreamingEntryGate.Entry e2=h.claim();ok(e2!=null&&e2!=e,"new exact lease after prior closed");
        ok(!h.detach(e,true)&&g.active(e2),"stale detached previous cannot clear current");ok(h.detach(e2,false),"retain unresolved");ok(!h.releaseParked(e2,false),"no guessed cleanup");ok(h.releaseParked(e2,true)&&!g.busy(),"async actual clean proof may clear parked only");
        System.out.println("PASS shared SCENE3D/ROAM/BENCHMARK/EDITABLE gate checks="+checks+"; explicit offer/claim/resume/cancel, no concurrent parked owner");
    }
}
