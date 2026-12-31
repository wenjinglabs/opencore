package io.opencore.voxelpreview;

/** Exact local consent/preview/clipboard lifecycle. No Android, network, persistence or free text. */
final class FeedbackGate {
    static final class Choice {
        private final FeedbackGate owner;private final Object visit;private final ManualFeedback.Draft draft;private final long evidenceMs;
        private boolean previewed,copied;
        private Choice(FeedbackGate owner,Object visit,ManualFeedback.Draft draft,long evidenceMs){this.owner=owner;this.visit=visit;this.draft=draft;this.evidenceMs=evidenceMs;}
    }
    static final class EvidenceRead {
        private final FeedbackGate owner;private final Object visit;
        private EvidenceRead(FeedbackGate owner,Object visit){this.owner=owner;this.visit=visit;}
    }
    static final class Copy {
        private final FeedbackGate owner;private final Choice choice;private final ManualFeedback.Event event;
        private Copy(FeedbackGate owner,Choice choice,ManualFeedback.Event event){this.owner=owner;this.choice=choice;this.event=event;}
        String json(){return event.copyJson();}
    }
    final String version;
    private Object visit;
    private Choice choice;
    private EvidenceRead evidenceRead,evidenceWorker;
    private Copy inFlight;
    FeedbackGate(String actualInstalledVersion){version=actualInstalledVersion;}
    /** No fallback or spoofed version. Local draft encoding is separate from server acceptance. */
    boolean supported(){return ManualFeedback.supportsLocalVersion(version);}
    boolean prospective(){return ManualFeedback.prospectiveLocalVersion(version);}
    synchronized void foreground(boolean active){
        if(active){if(visit==null)visit=new Object();}
        else if(visit!=null){cancel();visit=null;}
    }
    synchronized boolean active(){return visit!=null&&supported();}
    synchronized void cancel(){
        if(choice!=null)choice.draft.cancel();
        choice=null;evidenceRead=null;inFlight=null;
    }
    private boolean current(Choice c){return active()&&c!=null&&choice==c&&c.owner==this&&c.visit==visit;}
    /** Explicit user-selected typed code. No default or inferred code. */
    synchronized Choice choose(ManualFeedback.Feedback code){
        if(!active()||code==null)return null;cancel();
        return choice=new Choice(this,visit,ManualFeedback.feedback(version,code),0);
    }
    /** One exact explicit request for recent retained marker evidence. No automatic lookup. */
    synchronized EvidenceRead beginEvidence(){
        if(!active()||evidenceWorker!=null)return null;cancel();
        evidenceRead=new EvidenceRead(this,visit);return evidenceWorker=evidenceRead;
    }
    private static boolean retained(ExitPolicy.Report r,long now){
        return r!=null&&r.reason!=null&&r.api>=29&&(!r.reason.matched||r.api>=30)&&r.recordedMs>0&&now>=r.recordedMs&&!ExitPolicy.expired(r.recordedMs,now);
    }
    /** Adapter must supply actual retained ExitPolicy.Report from VoxelApplication.requestLatest
     * (not arbitrary user description). All such reports come from an uncleared prior marker;
     * never infer java_uncaught even from Android JAVA_CRASH classification.
     */
    synchronized Choice finishEvidence(EvidenceRead ticket,ExitPolicy.Report report,boolean readFailed,long now){
        if(ticket==null||ticket.owner!=this||ticket!=evidenceWorker)return null;
        evidenceWorker=null;  // settle actual worker even when earlier user intent canceled
        if(!active()||ticket.visit!=visit||ticket!=evidenceRead)return null;
        evidenceRead=null;
        if(readFailed||!retained(report,now))return null;
        return choice=new Choice(this,visit,ManualFeedback.crash(version,ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN),report.recordedMs);
    }
    synchronized boolean pendingEvidence(){return evidenceRead!=null;}
    synchronized boolean evidenceBusy(){return evidenceWorker!=null;}
    synchronized boolean exactEvidence(EvidenceRead t){return active()&&t!=null&&t.owner==this&&t.visit==visit&&t==evidenceRead;}
    /** Preview exact coded payload and declared actual version; no UUID generated at preview. */
    synchronized String preview(Choice c){if(!current(c))return null;c.previewed=true;return c.draft.preview();}
    /** Separate explicit user confirmation immediately before clipboard operation. */
    synchronized Copy authorizeCopy(Choice c,long now){
        if(!current(c)||!c.previewed||inFlight!=null)return null;
        if(c.evidenceMs>0&&(now<c.evidenceMs||ExitPolicy.expired(c.evidenceMs,now))){cancel();return null;}
        ManualFeedback.Event event;
        try{event=c.draft.confirm();}catch(RuntimeException unavailable){return null;}
        if(event==null)return null;
        return inFlight=new Copy(this,c,event);
    }
    /** Only actual synchronous clipboard result after exact approval; retry reuses the same draft event. */
    synchronized boolean finishCopy(Copy c,boolean success){
        if(c==null||c.owner!=this||c!=inFlight||!current(c.choice))return false;
        inFlight=null;if(success)c.choice.copied=true;return true;
    }
    synchronized boolean canConfirm(Choice c){return current(c)&&c.previewed&&inFlight==null;}
    synchronized boolean wasCopied(Choice c){return current(c)&&c.copied;}
}
