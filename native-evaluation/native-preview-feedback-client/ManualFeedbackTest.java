package io.opencore.voxelpreview;
import java.util.*;
final class ManualFeedbackTest{
    static int checks;
    static void check(boolean b){checks++;if(!b)throw new AssertionError("manual event "+checks);}
    public static void main(String[]args)throws Exception{
        Set<UUID> ids=new HashSet<>();
        for(String version:new String[]{"0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0"}){
            check(ManualFeedback.supportsLocalVersion(version));check(ManualFeedback.prospectiveLocalVersion(version)==version.equals("0.24.0"));
            for(ManualFeedback.Feedback code:ManualFeedback.Feedback.values()){
                ManualFeedback.Draft d=ManualFeedback.feedback(version,code);check(!d.preview().contains("event_id"));
                ManualFeedback.Event a=d.confirm();check(a==d.confirm());check(ids.add(a.id));check(a.copyJson().contains(a.id.toString()));
                System.out.println(a.copyJson());
                d.cancel();check(d.confirm()==null);
            }
            for(ManualFeedback.Component c:ManualFeedback.Component.values())for(ManualFeedback.CrashEvidence e:ManualFeedback.CrashEvidence.values()){
                ManualFeedback.Draft d=ManualFeedback.crash(version,c,e);ManualFeedback.Event a=d.confirm();
                check(a==d.confirm());check(ids.add(a.id));check(a.copyJson().contains("\"fatal\":"+e.fatal));System.out.println(a.copyJson());
            }
        }
        for(String v:new String[]{"0.25.0","0.24","0.24.0-beta","0.24.0\n","0.23","0.23.0-beta","0.23.0\n","0.22","0.22.0-beta","0.22.0\n","0.21","0.21.0-beta","0.21.0\n","0.20","0.20.0-beta","0.20.0\n","0.19.0\n","",null})try{ManualFeedback.feedback(v,ManualFeedback.Feedback.OTHER);throw new AssertionError("unknown version");}catch(IllegalArgumentException expected){checks++;}
        ManualFeedback.Draft cancelled=ManualFeedback.feedback("0.18.0",ManualFeedback.Feedback.OTHER);cancelled.cancel();check(cancelled.confirm()==null);
        ManualFeedback.Draft concurrent=ManualFeedback.feedback("0.18.0",ManualFeedback.Feedback.OTHER);
        final ManualFeedback.Event[] a=new ManualFeedback.Event[32];Thread[] workers=new Thread[a.length];
        for(int i=0;i<a.length;i++){final int j=i;workers[i]=new Thread(()->a[j]=concurrent.confirm());workers[i].start();}
        for(Thread t:workers)t.join();for(ManualFeedback.Event event:a)check(event==a[0]);check(ids.add(a[0].id));
        // No raw random fixtures in repository; printed lines only fed to local schema verifier.
        System.err.println("PASS "+checks+" manual draft/consent retry/enum guards");
    }
}
