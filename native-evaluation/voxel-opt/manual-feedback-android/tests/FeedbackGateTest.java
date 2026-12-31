package io.opencore.voxelpreview;

import java.util.*;
import java.util.concurrent.CountDownLatch;

/** Actual pure gate + exact encoder, dummy retained ExitPolicy.Report fixtures (no real user evidence). */
final class FeedbackGateTest {
    static int checks;
    static final long NOW=2_000_000_000L;
    static final Set<UUID> ids=new HashSet<>();
    static final List<String> rows=new ArrayList<>();
    static void check(boolean b){if(!b)throw new AssertionError("feedback gate "+checks);checks++;}
    static FeedbackGate gate(String version){FeedbackGate g=new FeedbackGate(version);g.foreground(true);return g;}
    static UUID id(String json){int i=json.indexOf("\"event_id\":\"")+12;return UUID.fromString(json.substring(i,i+36));}
    static ExitPolicy.Report report(ExitPolicy.Reason r,int api,long time){return new ExitPolicy.Report(r,api,time);}
    static void remember(FeedbackGate.Copy c){
        String json=c.json();UUID id=id(json);check(id.version()==4&&id.variant()==2&&ids.add(id));
        check(!json.contains("recordedMs")&&!json.contains("android_api")&&!json.contains("position")&&!json.contains("device")&&!json.contains("exception")&&!json.contains("world")&&!json.contains("path"));
        rows.add(json);
    }
    static void versions(){
        for(String v:new String[]{null,"","0.25.0","0.24","0.24.0-beta","0.24.0\n","0.23","0.23.0-beta","0.23.0\n","0.22","0.22.0-beta","0.22.0\n","0.21","0.21.0-beta","0.21.0\n","0.20","0.20.0-beta","0.20.0\n","0.19.0\n","0.17.0 ","unknown"}){
            FeedbackGate g=gate(v);check(!g.supported()&&!g.active()&&g.choose(ManualFeedback.Feedback.OTHER)==null&&g.beginEvidence()==null&&g.authorizeCopy(null,NOW)==null);
        }
        for(String v:new String[]{"0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0"}){
            FeedbackGate g=gate(v);check(g.supported()&&g.active()&&g.prospective()==v.equals("0.24.0"));
            for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values()){
                FeedbackGate.Choice c=g.choose(f);check(c!=null&&!g.canConfirm(c)&&g.authorizeCopy(c,NOW)==null);
                String pre=g.preview(c);check(pre.contains(v)&&pre.contains(f.category)&&pre.contains(f.code)&&!pre.contains("event_id")&&g.canConfirm(c));
                FeedbackGate.Copy copy=g.authorizeCopy(c,NOW);check(copy!=null&&!g.canConfirm(c)&&g.authorizeCopy(c,NOW)==null);
                remember(copy);String json=copy.json();check(json.contains("\"kind\":\"feedback\"")&&json.contains("\"app_version\":\""+v+"\"")&&json.contains("\"code\":\""+f.code+"\""));
                check(g.finishCopy(copy,false)&&!g.wasCopied(c)&&g.canConfirm(c));
                FeedbackGate.Copy retry=g.authorizeCopy(c,NOW);check(retry!=null&&retry!=copy&&retry.json().equals(json)&&!g.finishCopy(copy,true)&&g.finishCopy(retry,true)&&g.wasCopied(c));
                FeedbackGate.Copy repeat=g.authorizeCopy(c,NOW);check(repeat.json().equals(json)&&g.finishCopy(repeat,true));g.cancel();
                check(!g.canConfirm(c)&&g.authorizeCopy(c,NOW)==null&&!g.finishCopy(repeat,true));
            }
        }
        FeedbackGate idle=new FeedbackGate("0.18.0");check(idle.choose(ManualFeedback.Feedback.OTHER)==null&&idle.beginEvidence()==null);
    }
    static void evidence(){
        FeedbackGate g=gate("0.18.0");
        for(ExitPolicy.Reason r:ExitPolicy.Reason.values()){
            FeedbackGate.EvidenceRead t=g.beginEvidence();check(t!=null&&g.exactEvidence(t)&&g.beginEvidence()==null);
            FeedbackGate.Choice c=g.finishEvidence(t,report(r,r.matched?30:29,NOW-100),false,NOW);
            check(c!=null&&!g.exactEvidence(t)&&!g.canConfirm(c)&&g.preview(c).contains("prior_run_unclean"));
            FeedbackGate.Copy copy=g.authorizeCopy(c,NOW);check(copy!=null&&copy.json().contains("\"component\":\"diagnostics\"")&&copy.json().contains("\"fatal\":false")&&!copy.json().contains("java_uncaught")&&!copy.json().contains(r.code));
            remember(copy);check(g.finishCopy(copy,true));g.cancel();
        }
        for(String v:new String[]{"0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0"}){
            FeedbackGate latest=gate(v);FeedbackGate.EvidenceRead newest=latest.beginEvidence();
            FeedbackGate.Choice newEvidence=latest.finishEvidence(newest,report(ExitPolicy.Reason.UNKNOWN_PLATFORM,29,NOW-100),false,NOW);
            check(newEvidence!=null&&latest.preview(newEvidence).contains(v));FeedbackGate.Copy newestCopy=latest.authorizeCopy(newEvidence,NOW);
            check(newestCopy!=null&&newestCopy.json().contains("\"app_version\":\""+v+"\"")&&newestCopy.json().contains("\"fatal\":false"));
            remember(newestCopy);check(latest.finishCopy(newestCopy,true));
        }
        ExitPolicy.Report valid=report(ExitPolicy.Reason.JAVA_CRASH,30,NOW-100);
        ExitPolicy.Report[] invalid={null,report(null,30,NOW),report(ExitPolicy.Reason.JAVA_CRASH,29,NOW),report(ExitPolicy.Reason.UNKNOWN_NO_MATCH,28,NOW),report(ExitPolicy.Reason.UNKNOWN_NO_MATCH,30,0),report(ExitPolicy.Reason.UNKNOWN_NO_MATCH,30,NOW+1),report(ExitPolicy.Reason.UNKNOWN_NO_MATCH,30,NOW-ExitPolicy.RETENTION_MS-1)};
        for(ExitPolicy.Report r:invalid){FeedbackGate.EvidenceRead t=g.beginEvidence();check(g.finishEvidence(t,r,false,NOW)==null&&!g.pendingEvidence()&&!g.exactEvidence(t));}
        FeedbackGate.EvidenceRead t=g.beginEvidence();check(g.finishEvidence(t,valid,true,NOW)==null);
        t=g.beginEvidence();FeedbackGate.Choice later=g.choose(ManualFeedback.Feedback.OTHER);check(!g.exactEvidence(t)&&g.finishEvidence(t,valid,false,NOW)==null&&g.preview(later)!=null);
        t=g.beginEvidence();g.cancel();check(!g.exactEvidence(t)&&g.evidenceBusy()&&g.beginEvidence()==null&&g.finishEvidence(t,valid,false,NOW)==null&&!g.evidenceBusy());
        FeedbackGate.EvidenceRead old=g.beginEvidence();g.foreground(false);g.foreground(true);
        check(!g.exactEvidence(old)&&g.evidenceBusy()&&g.beginEvidence()==null);
        check(g.finishEvidence(old,valid,false,NOW)==null&&!g.evidenceBusy());t=g.beginEvidence();
        check(g.exactEvidence(t)&&g.finishEvidence(old,valid,false,NOW)==null&&g.pendingEvidence());
        FeedbackGate.Choice c=g.finishEvidence(t,valid,false,NOW);check(c!=null&&g.preview(c)!=null);g.foreground(false);g.foreground(true);check(g.authorizeCopy(c,NOW)==null);
        t=g.beginEvidence();c=g.finishEvidence(t,report(ExitPolicy.Reason.UNKNOWN_NO_MATCH,30,NOW-ExitPolicy.RETENTION_MS),false,NOW);
        check(c!=null&&g.preview(c)!=null&&g.authorizeCopy(c,NOW+1)==null&&!g.canConfirm(c));
        t=g.beginEvidence();c=g.finishEvidence(t,valid,false,NOW);g.preview(c);check(g.authorizeCopy(c,NOW-101)==null);
        FeedbackGate other=gate("0.18.0");t=g.beginEvidence();check(!other.exactEvidence(t)&&other.finishEvidence(t,valid,false,NOW)==null);
    }
    static void staleAndRace()throws Exception{
        FeedbackGate g=gate("0.18.0"),other=gate("0.18.0");
        FeedbackGate.Choice old=g.choose(ManualFeedback.Feedback.OTHER);g.preview(old);
        FeedbackGate.Choice fresh=g.choose(ManualFeedback.Feedback.SLOW_RENDER);check(!g.canConfirm(old)&&!other.canConfirm(fresh)&&g.preview(fresh)!=null);
        FeedbackGate.Copy c=g.authorizeCopy(fresh,NOW);g.foreground(false);g.foreground(true);check(!g.finishCopy(c,true)&&g.authorizeCopy(fresh,NOW)==null);
        for(int i=0;i<150;i++){
            final FeedbackGate a=gate("0.18.0");final FeedbackGate.Choice d=a.choose(ManualFeedback.Feedback.OTHER);a.preview(d);
            CountDownLatch start=new CountDownLatch(1);FeedbackGate.Copy[] approved={null};
            Thread confirm=new Thread(()->{try{start.await();approved[0]=a.authorizeCopy(d,NOW);}catch(InterruptedException e){throw new RuntimeException(e);}});
            Thread loss=new Thread(()->{try{start.await();a.foreground(false);}catch(InterruptedException e){throw new RuntimeException(e);}});
            confirm.start();loss.start();start.countDown();confirm.join();loss.join();
            check(!a.active()&&!a.finishCopy(approved[0],true)&&a.authorizeCopy(d,NOW)==null);
        }
    }
    public static void main(String[] args)throws Exception{
        versions();evidence();staleAndRace();
        if(args.length>0&&args[0].equals("json"))for(String row:rows)System.out.println(row);
        else System.out.println("PASS "+checks+" manual feedback consent/preview/retry/retained-marker/lifecycle/version assertions; "+rows.size()+" actual generated synthetic envelopes");
    }
}
