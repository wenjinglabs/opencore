package io.opencore.voxelpreview;

import java.nio.charset.StandardCharsets;
import java.util.UUID;

/**
 * Isolated offline state/transport contract for a future, separately authorized
 * manual report sender. No Android/network classes, actual endpoint, credential,
 * persistence, executable update, scheduler or production integration.
 */
final class ManualReportTransport {
    static final String PATH="/v1/native-preview/events";
    static final int MAX_REQUEST_BYTES=2048, MAX_ACK_BYTES=256, MAX_HEADER_BYTES=4096;
    static final long TIMEOUT_NS=10_000_000_000L;
    static final int MAX_CONNECT_MS=3000, MAX_READ_MS=3000;
    interface Clock {long nowNs();}
    // The adapter is trusted future code, not data supplied by the manifest/UI.
    // It MUST ask beginPost exactly once before any connection/write, make
    // exactly one fixed POST, use normal TLS/hostname verification, disable
    // redirects, cookies, credential forwarding and automatic retries, enforce
    // all byte/deadline limits while streaming, and honor cancellation. There
    // is intentionally no real adapter or production-configured endpoint here.
    interface Adapter {Response exchange(Permit permit) throws Exception;}

    static final class Policy {
        private final String endpoint,release;
        private Policy(String endpoint,String release){this.endpoint=endpoint;this.release=release;}
        static Policy disabled(){return new Policy(null,null);}
        /** Simulated trusted-build configuration only, NEVER a real destination or owner authorization.
         * A future production config requires a distinct reviewed deployment and build change.
         */
        static Policy offlineFixture(boolean simulatedApproval,String fixedLiteral,String serverReviewedRelease){
            if(!simulatedApproval||!strictLiteral(fixedLiteral)||!fixedLiteral.equals("https://native-preview.invalid"+PATH)
                    ||!reviewedOfflineRelease(serverReviewedRelease))return disabled();
            return new Policy(fixedLiteral,serverReviewedRelease);
        }
        // Explicit offline release contract. 0.22 dual-build release and
        // local Worker schema review confirmed by owner of this task. Keep
        // this distinct from prospective local-only draft version approval.
        private static boolean reviewedOfflineRelease(String version){
            return "0.17.0".equals(version)||"0.18.0".equals(version)||"0.19.0".equals(version)||"0.20.0".equals(version)||"0.21.0".equals(version)||"0.22.0".equals(version)||"0.23.0".equals(version)||"0.24.0".equals(version);
        }
        boolean configured(){return endpoint!=null;}
    }
    /** Pure exact URL shape validator for future fixed trusted literals. No normalization/fallback. */
    static boolean strictLiteral(String text){
        if(text==null||text.length()<=8+PATH.length()||text.length()>320||!text.startsWith("https://")||!text.endsWith(PATH))return false;
        String host=text.substring(8,text.length()-PATH.length());
        if(host.length()<3||host.length()>253||host.indexOf('.')<1)return false;
        String[] labels=host.split("\\.",-1);
        for(String label:labels){
            if(label.isEmpty()||label.length()>63||label.charAt(0)=='-'||label.charAt(label.length()-1)=='-')return false;
            for(int i=0;i<label.length();i++){char c=label.charAt(i);if(!(c>='a'&&c<='z'||c>='0'&&c<='9'||c=='-'))return false;}
        }
        String tld=labels[labels.length-1];
        if(tld.length()<2)return false;
        for(int i=0;i<tld.length();i++)if(tld.charAt(i)<'a'||tld.charAt(i)>'z')return false;
        return true;
    }
    enum Outcome {
        UNSENT, NOT_SENT, UNCERTAIN, RETRYABLE, REJECTED, CONFLICT, ACCEPTED, DUPLICATE;
        boolean retryAllowed(){return this==UNSENT||this==NOT_SENT||this==UNCERTAIN||this==RETRYABLE;}
        boolean accepted(){return this==ACCEPTED||this==DUPLICATE;}
    }
    private static final class Choice {
        final ManualFeedback.Event event;final String body;
        Outcome outcome=Outcome.UNSENT;
        Choice(ManualFeedback.Event event){this.event=event;this.body=event.copyJson();}
    }
    static final class Preview {
        private final ManualReportTransport owner;private final Object visit;private final Choice choice;
        private Preview(ManualReportTransport owner,Object visit,Choice choice){this.owner=owner;this.visit=visit;this.choice=choice;}
        String endpoint(){return owner.policy.endpoint;}
        String body(){return choice.body;}
    }
    static final class Attempt {
        private final ManualReportTransport owner;private final Object visit;private final Choice choice;
        private final long queuedNs;
        private long lastClockNs;
        private Thread workerThread;
        private boolean started,canceled,clockFault;
        private Attempt(ManualReportTransport owner,Object visit,Choice choice,long queuedNs){this.owner=owner;this.visit=visit;this.choice=choice;this.queuedNs=queuedNs;this.lastClockNs=queuedNs;}
    }
    static final class Completion {
        private final ManualReportTransport owner;private final Attempt attempt;private final Outcome outcome;
        private Completion(ManualReportTransport owner,Attempt attempt,Outcome outcome){this.owner=owner;this.attempt=attempt;this.outcome=outcome;}
    }
    static final class Request {
        private final String endpoint;private final byte[] bytes;
        private Request(String endpoint,byte[] bytes){this.endpoint=endpoint;this.bytes=bytes;}
        String endpoint(){return endpoint;}
        String method(){return "POST";}
        String contentType(){return "application/json; charset=utf-8";}
        int length(){return bytes.length;}
        byte[] body(){return bytes.clone();}
        boolean followRedirects(){return false;}
        boolean automaticRetry(){return false;}
        boolean cookies(){return false;}
    }
    static final class Response {
        final int status;final String finalEndpoint,contentType,contentEncoding;
        final boolean redirected,tooLarge;
        private final byte[] bytes;
        /** Real future adapter must cap incoming bytes before allocating, not merely here. */
        Response(int status,String finalEndpoint,boolean redirected,String contentType,String contentEncoding,byte[] bytes){
            this.status=status;this.finalEndpoint=finalEndpoint;this.redirected=redirected;
            this.contentType=contentType;this.contentEncoding=contentEncoding;
            this.tooLarge=bytes==null||bytes.length>MAX_ACK_BYTES;
            this.bytes=tooLarge?null:bytes.clone();
        }
    }
    static final class Permit {
        private final ManualReportTransport owner;private final Attempt attempt;
        private Permit(ManualReportTransport owner,Attempt attempt){this.owner=owner;this.attempt=attempt;}
        /** Last authorization linearization before a single transport may begin.
         * Cancel before this boundary guarantees no allowed send. After this
         * boundary cancellation cannot retract remote receipt: adapter must
         * stop when practical, late responses cannot publish active success.
         */
        Request beginPost(){return owner.beginPost(attempt);}
        long remainingNs(){return owner.remaining(attempt);}
        boolean cancelled(){return remainingNs()==0;}
    }
    private final Policy policy;private final Clock clock;private final String actualInstalledVersion;
    private Object visit;private boolean destroyed;
    private Choice choice;private Preview preview;private Attempt queued,worker;private Completion completion;
    ManualReportTransport(Policy policy,String actualInstalledVersion,Clock clock){
        if(clock==null)throw new IllegalArgumentException("clock");
        this.policy=policy==null?Policy.disabled():policy;this.actualInstalledVersion=actualInstalledVersion;this.clock=clock;
    }
    private boolean active(){return !destroyed&&visit!=null&&policy.configured()&&policy.release.equals(actualInstalledVersion);}
    synchronized boolean enabled(){return policy.configured()&&policy.release.equals(actualInstalledVersion)&&!destroyed;}
    synchronized void foreground(boolean value){
        if(destroyed)return;
        if(value){if(visit==null)visit=new Object();return;}
        if(visit!=null){invalidateScope();visit=null;}
    }
    synchronized void destroy(){invalidateScope();choice=null;visit=null;destroyed=true;}
    /** Explicit cancel drops this draft, but does not promise retracting a commenced send. */
    synchronized void cancel(){invalidateScope();choice=null;}
    private void invalidateScope(){
        preview=null;
        if(queued!=null){queued.canceled=true;queued=null;}
        if(worker!=null){worker.canceled=true;}
        // A completion not displayed in its originating scope must not be
        // shown later as success; retain exact UUID for explicit uncertain retry.
        if(completion!=null&&choice==completion.attempt.choice&&completion.outcome.accepted())choice.outcome=Outcome.UNCERTAIN;
        completion=null;
    }
    /**
     * Accept only the reviewed final encoder's typed Event, exact installed
     * emitting version, and actual UI's coded feedback / nonfatal prior marker
     * envelope shapes. No string/clipboard/imported arbitrary JSON route.
     * Actual UI must supply a genuinely confirmed existing draft; this class
     * cannot prove the original user's evidence or authorize it on its own.
     */
    private static boolean eventShape(ManualFeedback.Event e,String version){
        if(e==null||e.id==null||e.id.version()!=4||e.id.variant()!=2||!ManualFeedback.supportsLocalVersion(version))return false;
        String base="{\"schema_version\":1,\"event_id\":\""+e.id+"\",\"kind\":\"";
        String suffix="\",\"app_version\":\""+version+"\",\"payload\":";
        String body=e.copyJson();
        if(body==null||body.length()>MAX_REQUEST_BYTES)return false;
        for(ManualFeedback.Feedback code:ManualFeedback.Feedback.values()){
            if(body.equals(base+"feedback"+suffix+"{\"category\":\""+code.category+"\",\"code\":\""+code.code+"\"}}"))return true;
        }
        return body.equals(base+"crash"+suffix+"{\"component\":\"diagnostics\",\"error_code\":\"prior_run_unclean\",\"fatal\":false}}");
    }
    synchronized boolean select(ManualFeedback.Event event){
        if(!active()||queued!=null||worker!=null||!eventShape(event,actualInstalledVersion))return false;
        // An explicit retry never substitutes the event or resets final ACK/conflict.
        if(choice!=null&&choice.event==event)return choice.outcome.retryAllowed();
        preview=null;completion=null;choice=new Choice(event);return true;
    }
    /** Must be an explicit UI preview action, immediately showing both body and destination. */
    synchronized Preview preview(){
        if(!active()||choice==null||!choice.outcome.retryAllowed()||queued!=null||worker!=null)return null;
        completion=null;return preview=new Preview(this,visit,choice);
    }
    /** Separate explicit consent for this exact preview only; no automatic enqueue/retry. */
    synchronized Attempt submit(Preview p){
        if(!active()||p==null||p.owner!=this||p!=preview||p.visit!=visit||p.choice!=choice||queued!=null||worker!=null||!choice.outcome.retryAllowed())return null;
        preview=null;completion=null;
        return queued=new Attempt(this,visit,choice,clock.nowNs());
    }
    private boolean current(Attempt a){return active()&&a!=null&&a.owner==this&&a.visit==visit&&a.choice==choice&&!a.canceled;}
    /** Subtraction of monotonic readings retains small durations across nanoTime wrap; negative means invalid clock. */
    private long timeLeft(Attempt a){
        long now=clock.nowNs(),elapsed=now-a.queuedNs,step=now-a.lastClockNs;
        if(step<0||elapsed<0)a.clockFault=true;
        a.lastClockNs=now;
        return a.clockFault||elapsed>=TIMEOUT_NS?0:TIMEOUT_NS-elapsed;
    }
    private synchronized long remaining(Attempt a){return worker==a&&a.workerThread==Thread.currentThread()&&current(a)?timeLeft(a):0;}
    private synchronized Request beginPost(Attempt a){
        if(worker!=a||a.workerThread!=Thread.currentThread()||!current(a)||a.started||timeLeft(a)==0)return null;
        byte[] bytes=a.choice.body.getBytes(StandardCharsets.US_ASCII);
        if(bytes.length==0||bytes.length>MAX_REQUEST_BYTES)return null;
        a.started=true;return new Request(policy.endpoint,bytes);
    }
    synchronized boolean busy(){return queued!=null||worker!=null;}
    synchronized boolean hasRetryDraft(){return active()&&choice!=null&&choice.outcome.retryAllowed()&&!busy();}
    private Completion finishCurrent(Attempt a,Outcome result){
        a.choice.outcome=result;return completion=new Completion(this,a,result);
    }
    /**
     * Single worker operation. No connection before Permit.beginPost() and
     * no request/response body or raw exception retained/logged by this gate.
     * Return completion token only; UI must call takeCompletion on main with
     * exact token immediately before publication. Stale callbacks fail closed.
     */
    Completion execute(Attempt a,Adapter adapter){
        synchronized(this){
            if(a==null||a.owner!=this||queued!=a||worker!=null||!current(a))return null;
            queued=null;
            if(adapter==null||timeLeft(a)==0)return finishCurrent(a,Outcome.NOT_SENT);
            worker=a;a.workerThread=Thread.currentThread();
        }
        Response response=null;
        try{response=adapter.exchange(new Permit(this,a));}
        catch(Exception unavailable){/* no private error or endpoint details retained */}
        catch(Error fatal){
            // Do not disguise process-level failure as success, or retain a stranded
            // worker/token. Best-effort gate state cleanup, then preserve fatal error.
            synchronized(this){if(worker==a){worker=null;a.workerThread=null;
                if(choice==a.choice&&a.started)choice.outcome=Outcome.UNCERTAIN;}}
            throw fatal;
        }
        synchronized(this){
            if(worker!=a)return null;
            worker=null;a.workerThread=null;
            if(!current(a)){if(choice==a.choice&&a.started)choice.outcome=Outcome.UNCERTAIN;return null;}
            Outcome outcome=!a.started?Outcome.NOT_SENT:timeLeft(a)==0?Outcome.UNCERTAIN:classify(response,policy.endpoint,a.choice.event.id);
            return finishCurrent(a,outcome);
        }
    }
    /** Scheduler rejected before worker began. No send authorized; explicit re-preview can retry same event. */
    synchronized Completion notScheduled(Attempt a){
        if(a==null||queued!=a||!current(a))return null;
        queued=null;return finishCurrent(a,Outcome.NOT_SENT);
    }
    synchronized Outcome takeCompletion(Completion c){
        if(c==null||c.owner!=this||c!=completion||!current(c.attempt))return null;
        completion=null;return c.outcome;
    }

    static Outcome classify(Response r,String expectedEndpoint,UUID id){
        if(r==null||r.redirected||expectedEndpoint==null||!expectedEndpoint.equals(r.finalEndpoint)||r.tooLarge||
                r.contentEncoding!=null||!("application/json".equals(r.contentType)||
                "application/json; charset=utf-8".equals(r.contentType)))return Outcome.UNCERTAIN;
        if(r.status==409)return Outcome.CONFLICT;
        if(r.status==408||r.status==425||r.status==429||r.status>=500&&r.status<=599)return Outcome.RETRYABLE;
        if(r.status>=400&&r.status<=499)return Outcome.REJECTED;
        if(r.status!=200)return Outcome.UNCERTAIN;
        return ack(r.bytes,id);
    }
    /** Exact tiny ACK from existing Worker; no arbitrary JSON parser/escape/duplicate ambiguity. */
    static Outcome ack(byte[] bytes,UUID expected){
        if(bytes==null||bytes.length==0||bytes.length>MAX_ACK_BYTES||expected==null)return Outcome.UNCERTAIN;
        for(byte b:bytes)if(b<0)return Outcome.UNCERTAIN;
        Cursor c=new Cursor(new String(bytes,StandardCharsets.US_ASCII));
        if(!c.eat('{'))return Outcome.UNCERTAIN;
        String k1=c.string();if(k1==null||!c.eat(':'))return Outcome.UNCERTAIN;
        String v1=c.string();if(v1==null||!c.eat(','))return Outcome.UNCERTAIN;
        String k2=c.string();if(k2==null||!c.eat(':'))return Outcome.UNCERTAIN;
        String v2=c.string();if(v2==null||!c.eat('}')||!c.end())return Outcome.UNCERTAIN;
        String status,id;
        if(k1.equals("status")&&k2.equals("event_id")){status=v1;id=v2;}
        else if(k1.equals("event_id")&&k2.equals("status")){id=v1;status=v2;}
        else return Outcome.UNCERTAIN;
        if(!expected.toString().equals(id))return Outcome.UNCERTAIN;
        return "accepted".equals(status)?Outcome.ACCEPTED:"duplicate".equals(status)?Outcome.DUPLICATE:Outcome.UNCERTAIN;
    }
    private static final class Cursor {
        final String s;int i;
        Cursor(String s){this.s=s;}
        void ws(){while(i<s.length()&&" \t\r\n".indexOf(s.charAt(i))>=0)i++;}
        boolean eat(char ch){ws();if(i==s.length()||s.charAt(i)!=ch)return false;i++;return true;}
        boolean end(){ws();return i==s.length();}
        String string(){
            if(!eat('"'))return null;int start=i;
            while(i<s.length()){
                char ch=s.charAt(i++);
                if(ch=='"')return s.substring(start,i-1);
                if(ch<32||ch>126||ch=='\\')return null;
            }
            return null;
        }
    }
}
