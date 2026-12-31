package io.opencore.voxelpreview;

/** Candidate-local genuine .25/.26/.27 envelopes must not select a sender
 * or acquire a preview/send permit. Exact .24 offline fixture positive
 * control, no actual adapter or network. */
final class Next027TransportTest {
    static int checks;
    static void ok(boolean b){checks++;if(!b)throw new AssertionError("next transport "+checks);}
    public static void main(String[] ignored){
        String literal="https://native-preview.invalid"+ManualReportTransport.PATH;
        var released=ManualReportTransport.Policy.offlineFixture(true,literal,"0.24.0");
        ok(released.configured());
        ok(!ManualReportTransport.Policy.offlineFixture(true,literal,"0.25.0").configured());
        ok(!ManualReportTransport.Policy.offlineFixture(true,literal,"0.26.0").configured());
        ok(!ManualReportTransport.Policy.offlineFixture(true,literal,"0.27.0").configured());
        for(String v:new String[]{"0.25.0","0.26.0","0.27.0"}){
            ok(ManualFeedback.supportsLocalVersion(v));
            var transport=new ManualReportTransport(released,v,()->0L);transport.foreground(true);
            var disabled=new ManualReportTransport(ManualReportTransport.Policy.disabled(),v,()->0L);disabled.foreground(true);
            for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values()){
                var actual=ManualFeedback.feedback(v,f).confirm();
                ok(actual.copyJson().contains("\"app_version\":\""+v+"\""));
                ok(!transport.select(actual)&&!disabled.select(actual));
            }
            var marker=ManualFeedback.crash(v,ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm();
            ok(!transport.select(marker)&&!disabled.select(marker));
        }
        System.out.println("PASS "+checks+" exact .25/.26/.27 genuine local drafts cannot select unchanged .24 offline transport; no network");
    }
}
