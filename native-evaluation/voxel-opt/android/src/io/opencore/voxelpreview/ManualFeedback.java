package io.opencore.voxelpreview;
import java.util.UUID;
import java.util.function.Supplier;

/**
 * Source-only local manual event draft. No Android context, disk, HTTP,
 * automatic crash collection, upload, identifier persistence or free text.
 * Confirmation is an explicit caller action; this encoder cannot itself
 * establish actual user consent or authenticate a diagnostic signal.
 */
final class ManualFeedback {
    enum Feedback {
        RENDER_INCORRECT("bug","render_incorrect"), CONTROLS_ISSUE("bug","controls_issue"),
        WINDOW_MOVE_FAILED("bug","window_move_failed"), SLOW_RENDER("performance","slow_render"),
        STUTTER("performance","stutter"), MEMORY_PRESSURE("performance","memory_pressure"),
        STARTUP_SLOW("performance","startup_slow"), OTHER("other","other");
        final String category,code;
        Feedback(String c,String v){category=c;code=v;}
    }
    enum Component { LAUNCHER("launcher"),DIAGNOSTICS("diagnostics"),STREAMING_PREVIEW("streaming_preview");
        final String code;Component(String c){code=c;}}
    enum CrashEvidence {
        // A future local diagnostic adapter must supply real evidence;
        // this enum records a previously observed condition, never catches it.
        JAVA_UNCAUGHT("java_uncaught",true), PRIOR_RUN_UNCLEAN("prior_run_unclean",false);
        final String code;final boolean fatal;
        CrashEvidence(String c,boolean f){code=c;fatal=f;}
    }
    // Local emitting-version policy, NOT server ingress authorization.
    // 0.27.0 is the explicitly reviewed prospective local-only candidate.
    static boolean prospectiveLocalVersion(String v){return "0.27.0".equals(v);}
    static boolean supportsLocalVersion(String v){
        return "0.17.0".equals(v)||"0.18.0".equals(v)||"0.19.0".equals(v)||"0.20.0".equals(v)||"0.21.0".equals(v)||"0.22.0".equals(v)||"0.23.0".equals(v)||"0.24.0".equals(v)||"0.25.0".equals(v)||"0.26.0".equals(v)||prospectiveLocalVersion(v);
    }
    private static String version(String v){
        if(!supportsLocalVersion(v))throw new IllegalArgumentException("reviewed local emitting version only");
        return v;
    }
    static Draft feedback(String v,Feedback f){
        if(f==null)throw new IllegalArgumentException("feedback");
        return new Draft(version(v),"feedback","{\"category\":\""+f.category+"\",\"code\":\""+f.code+"\"}",UUID::randomUUID);
    }
    static Draft crash(String v,Component c,CrashEvidence e){
        if(c==null||e==null)throw new IllegalArgumentException("coded local evidence");
        return new Draft(version(v),"crash","{\"component\":\""+c.code+"\",\"error_code\":\""+e.code+"\",\"fatal\":"+e.fatal+"}",UUID::randomUUID);
    }
    static final class Event {
        private final String body;
        final UUID id;
        private Event(UUID id,String body){this.id=id;this.body=body;}
        String copyJson(){return body;}
    }
    static final class Draft {
        private final String version,kind,payload;
        private final Supplier<UUID> ids;
        private boolean canceled;
        private Event confirmed;
        private Draft(String version,String kind,String payload,Supplier<UUID> ids){
            this.version=version;this.kind=kind;this.payload=payload;this.ids=ids;
        }
        String preview(){return kind+" "+version+" "+payload;} // typed values only; no randomized ID yet
        synchronized void cancel(){canceled=true;}
        synchronized Event confirm(){
            if(canceled)return null;
            if(confirmed!=null)return confirmed;
            UUID id=ids.get();
            if(id==null||id.version()!=4||id.variant()!=2)throw new IllegalStateException("invalid random UUID");
            confirmed=new Event(id,"{\"schema_version\":1,\"event_id\":\""+id+"\",\"kind\":\""+kind+"\",\"app_version\":\""+version+"\",\"payload\":"+payload+"}");
            return confirmed;
        }
    }
}
