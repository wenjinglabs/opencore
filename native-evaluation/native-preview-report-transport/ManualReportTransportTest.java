package io.opencore.voxelpreview;

import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.ManualReportTransport.*;

/** Offline synthetic fake adapter only. No connection, endpoint probe, device or real report. */
final class ManualReportTransportTest {
    static final String DEST="https://native-preview.invalid"+PATH, MIME="application/json; charset=utf-8";
    static int checks,adapterCalls,permittedPosts;
    static synchronized void check(boolean b){checks++;if(!b)throw new AssertionError("transport assertion "+checks);}
    static final class TestClock implements Clock {volatile long value=123;public long nowNs(){return value;}}
    static ManualFeedback.Event feedback(String v){return ManualFeedback.feedback(v,ManualFeedback.Feedback.SLOW_RENDER).confirm();}
    static ManualFeedback.Event marker(String v){return ManualFeedback.crash(v,ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm();}
    static Policy policy(String version){return Policy.offlineFixture(true,DEST,version);}
    static ManualReportTransport gate(TestClock time,ManualFeedback.Event e){
        ManualReportTransport g=new ManualReportTransport(policy("0.19.0"),"0.19.0",time);g.foreground(true);
        check(g.enabled()&&g.select(e)&&g.hasRetryDraft());return g;
    }
    static Attempt queue(ManualReportTransport g,ManualFeedback.Event e){
        Preview p=g.preview();check(p!=null&&p.endpoint().equals(DEST)&&p.body().equals(e.copyJson()));
        Attempt a=g.submit(p);check(a!=null&&g.submit(p)==null&&g.busy()&&g.preview()==null);return a;
    }
    static Response reply(int status,String endpoint,boolean redirect,String type,String encoding,String body){
        return new Response(status,endpoint,redirect,type,encoding,body==null?null:body.getBytes(StandardCharsets.UTF_8));
    }
    static Response ackResponse(ManualFeedback.Event e,String state){
        return reply(200,DEST,false,MIME,null,"{\"status\":\""+state+"\",\"event_id\":\""+e.id+"\"}");
    }
    static Request permit(Permit p,ManualFeedback.Event e){
        Request r=p.beginPost();check(r!=null&&r.endpoint().equals(DEST)&&r.method().equals("POST")&&r.contentType().equals(MIME)
            &&!r.followRedirects()&&!r.automaticRetry()&&!r.cookies()&&r.length()<=MAX_REQUEST_BYTES);
        check(new String(r.body(),StandardCharsets.US_ASCII).equals(e.copyJson()));
        byte[] clone=r.body();clone[0]=0;check(r.body()[0]=='{'&&p.beginPost()==null);
        permittedPosts++;return r;
    }
    static Completion exchange(ManualReportTransport g,Attempt a,ManualFeedback.Event e,Response r){
        return g.execute(a,p->{adapterCalls++;check(!p.cancelled()&&p.remainingNs()>0&&p.remainingNs()<=TIMEOUT_NS);permit(p,e);return r;});
    }
    static void outcome(ManualReportTransport g,Completion c,Outcome want){
        check(c!=null&&g.takeCompletion(c)==want&&g.takeCompletion(c)==null&&!g.busy());
    }
    static void endpoints(){
        check(strictLiteral(DEST)&&strictLiteral("https://xn--example.test"+PATH));
        for(String s:new String[]{null,"",PATH,"https://","https://v1/native-preview/events","https:///v1/native-preview/events",
                "http://native-preview.invalid"+PATH,"https://native-preview.invalid"+PATH+"/","https://native-preview.invalid"+PATH+"?v=1",
                "https://native-preview.invalid"+PATH+"#frag","https://native-preview.invalid:443"+PATH,"https://u@native-preview.invalid"+PATH,
                "https://native-preview.invalid@evil.invalid"+PATH,"https://native-preview.invalid."+PATH,"https://NATIVE-PREVIEW.invalid"+PATH,
                "https://native-preview..invalid"+PATH,"https://-a.invalid"+PATH,"https://a-.invalid"+PATH,"https://127.0.0.1"+PATH,
                "https://[::1]"+PATH,"https://localhost"+PATH,"https://native-preview%2einvalid"+PATH,"https://a.invalid\\evil"+PATH,
                "https://native-preview.invalid"+PATH+"\n"," https://native-preview.invalid"+PATH,"https://a.invalid\n"+PATH,
                "https://a.invalid/v1//native-preview/events","https://a.invalid/v1/../v1/native-preview/events",
                "https://a.invalid/v1/native-preview/%65vents","https://"+"a".repeat(64)+".invalid"+PATH})check(!strictLiteral(s));
        check(!Policy.offlineFixture(false,DEST,"0.19.0").configured());
        check(!Policy.offlineFixture(true,"https://other.invalid"+PATH,"0.19.0").configured());
        check(!Policy.offlineFixture(true,"https://www.example.com"+PATH,"0.19.0").configured());
        for(String version:new String[]{"0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0"})check(policy(version).configured());
        for(String version:new String[]{null,"","0.25.0","0.24","0.24.0-beta","0.24.0\n","0.21.0-beta","0.17.0 "})check(!policy(version).configured());
        TestClock t=new TestClock();ManualFeedback.Event e=feedback("0.19.0");
        for(Policy p:new Policy[]{Policy.disabled(),null,policy("0.18.0")}){
            ManualReportTransport g=new ManualReportTransport(p,"0.19.0",t);g.foreground(true);
            check(!g.enabled()&&!g.select(e)&&g.preview()==null&&g.submit(null)==null&&g.execute(null,k->{throw new AssertionError();})==null);
        }
        ManualReportTransport g=gate(t,e);
        check(!g.select(feedback("0.18.0"))&&!g.select(feedback("0.20.0")));
        check(!g.select(ManualFeedback.crash("0.19.0",ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm()));
        check(!g.select(ManualFeedback.crash("0.19.0",ManualFeedback.Component.LAUNCHER,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm()));
        check(g.select(marker("0.19.0")));
        for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values())check(g.select(ManualFeedback.feedback("0.19.0",f).confirm()));
        // Exact prospective local encoder is now independently verified release0.20,
        // locally reviewed server only. This remains an offline fixture, not real configuration.
        ManualFeedback.Event latest=marker("0.20.0");
        ManualReportTransport g20=new ManualReportTransport(policy("0.20.0"),"0.20.0",t);g20.foreground(true);
        check(g20.enabled()&&!g20.select(e)&&g20.select(latest));
        outcome(g20,exchange(g20,queue(g20,latest),latest,ackResponse(latest,"accepted")),Outcome.ACCEPTED);
        check(!g20.select(latest));
        // New exact simulated version only; same reserved destination, explicit
        // preview/consent and no arbitrary payload or real transport.
        ManualReportTransport g21=new ManualReportTransport(policy("0.21.0"),"0.21.0",t);
        g21.foreground(true);check(g21.enabled()&&!g21.select(e)&&!g21.select(latest));
        check(!g21.select(ManualFeedback.crash("0.21.0",ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm()));
        check(!g21.select(ManualFeedback.crash("0.21.0",ManualFeedback.Component.LAUNCHER,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm()));
        for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values())check(g21.select(ManualFeedback.feedback("0.21.0",f).confirm()));
        ManualFeedback.Event current=marker("0.21.0");check(g21.select(current));
        Attempt first=queue(g21,current);
        outcome(g21,exchange(g21,first,current,reply(503,DEST,false,MIME,null,"{\"status\":\"rejected\"}")),Outcome.RETRYABLE);
        check(g21.hasRetryDraft());
        outcome(g21,exchange(g21,queue(g21,current),current,ackResponse(current,"duplicate")),Outcome.DUPLICATE);
        check(!g21.select(current));
        ManualReportTransport denied21=new ManualReportTransport(policy("0.21.0"),"0.22.0",t);denied21.foreground(true);
        check(!denied21.enabled()&&!denied21.select(current)&&denied21.preview()==null);
        ManualFeedback.Event candidate22=feedback("0.22.0");
        check(policy("0.22.0").configured()&&!denied21.select(candidate22)&&!g21.select(candidate22)&&denied21.preview()==null);
        check(!denied21.enabled()&&denied21.submit(null)==null&&denied21.execute(null,k->{throw new AssertionError("no cross-version transport");})==null);
        // Exact released 0.22 is still a simulated reviewed server policy,
        // never an enabled runtime path. Actual signed encoder remains local.
        check(!Policy.offlineFixture(false,DEST,"0.22.0").configured());
        ManualReportTransport off22=new ManualReportTransport(Policy.disabled(),"0.22.0",t);off22.foreground(true);
        check(!off22.enabled()&&!off22.select(candidate22)&&off22.preview()==null);
        ManualReportTransport g22=new ManualReportTransport(policy("0.22.0"),"0.22.0",t);
        check(g22.enabled()&&!g22.select(candidate22));g22.foreground(true);
        check(!g22.select(current)&&!g22.select(latest));
        check(!g22.select(ManualFeedback.crash("0.22.0",ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm()));
        check(!g22.select(ManualFeedback.crash("0.22.0",ManualFeedback.Component.LAUNCHER,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm()));
        for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values())check(g22.select(ManualFeedback.feedback("0.22.0",f).confirm()));
        check(g22.select(candidate22));
        outcome(g22,exchange(g22,queue(g22,candidate22),candidate22,ackResponse(candidate22,"accepted")),Outcome.ACCEPTED);
        check(!g22.select(candidate22));
        ManualFeedback.Event next22=marker("0.22.0");check(g22.select(next22));
        outcome(g22,exchange(g22,queue(g22,next22),next22,reply(503,DEST,false,MIME,null,"{\"status\":\"rejected\"}")),Outcome.RETRYABLE);
        check(g22.hasRetryDraft());outcome(g22,exchange(g22,queue(g22,next22),next22,ackResponse(next22,"duplicate")),Outcome.DUPLICATE);
        check(!g22.select(next22));
        ManualReportTransport denied23=new ManualReportTransport(policy("0.22.0"),"0.23.0",t);denied23.foreground(true);
        check(!denied23.enabled()&&!denied23.select(next22)&&!denied23.select(feedback("0.23.0"))&&denied23.preview()==null&&denied23.submit(null)==null);
        // Explicitly reviewed offline simulated release0.23, same reserved
        // synthetic endpoint only; no new transport capability or HTTP code.
        check(!Policy.offlineFixture(false,DEST,"0.23.0").configured());
        ManualFeedback.Event event23=feedback("0.23.0");
        ManualReportTransport off23=new ManualReportTransport(Policy.disabled(),"0.23.0",t);off23.foreground(true);
        check(!off23.enabled()&&!off23.select(event23)&&off23.preview()==null);
        ManualReportTransport g23=new ManualReportTransport(policy("0.23.0"),"0.23.0",t);g23.foreground(true);
        check(g23.enabled()&&!g23.select(next22)&&!g23.select(current));
        check(!g23.select(ManualFeedback.crash("0.23.0",ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm()));
        check(!g23.select(ManualFeedback.crash("0.23.0",ManualFeedback.Component.LAUNCHER,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm()));
        for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values())check(g23.select(ManualFeedback.feedback("0.23.0",f).confirm()));
        check(g23.select(event23));outcome(g23,exchange(g23,queue(g23,event23),event23,ackResponse(event23,"accepted")),Outcome.ACCEPTED);
        check(!g23.select(event23));ManualFeedback.Event marker23=marker("0.23.0");check(g23.select(marker23));
        outcome(g23,exchange(g23,queue(g23,marker23),marker23,reply(503,DEST,false,MIME,null,"{\"status\":\"rejected\"}")),Outcome.RETRYABLE);
        check(g23.hasRetryDraft());outcome(g23,exchange(g23,queue(g23,marker23),marker23,ackResponse(marker23,"duplicate")),Outcome.DUPLICATE);check(!g23.select(marker23));
        ManualReportTransport future24=new ManualReportTransport(policy("0.23.0"),"0.24.0",t);future24.foreground(true);check(!future24.select(feedback("0.24.0")));
        check(!future24.enabled()&&!future24.select(marker23)&&future24.preview()==null&&future24.submit(null)==null);
        // Explicitly reviewed offline simulated release0.24, same reserved
        // synthetic endpoint only; no new transport capability or HTTP code.
        check(!Policy.offlineFixture(false,DEST,"0.24.0").configured());
        ManualFeedback.Event event24=feedback("0.24.0");
        ManualReportTransport off24=new ManualReportTransport(Policy.disabled(),"0.24.0",t);off24.foreground(true);
        check(!off24.enabled()&&!off24.select(event24)&&off24.preview()==null);
        ManualReportTransport g24=new ManualReportTransport(policy("0.24.0"),"0.24.0",t);g24.foreground(true);
        check(g24.enabled()&&!g24.select(marker23)&&!g24.select(current));
        check(!g24.select(ManualFeedback.crash("0.24.0",ManualFeedback.Component.DIAGNOSTICS,ManualFeedback.CrashEvidence.JAVA_UNCAUGHT).confirm()));
        check(!g24.select(ManualFeedback.crash("0.24.0",ManualFeedback.Component.LAUNCHER,ManualFeedback.CrashEvidence.PRIOR_RUN_UNCLEAN).confirm()));
        for(ManualFeedback.Feedback f:ManualFeedback.Feedback.values())check(g24.select(ManualFeedback.feedback("0.24.0",f).confirm()));
        check(g24.select(event24));outcome(g24,exchange(g24,queue(g24,event24),event24,ackResponse(event24,"accepted")),Outcome.ACCEPTED);
        check(!g24.select(event24));ManualFeedback.Event marker24=marker("0.24.0");check(g24.select(marker24));
        outcome(g24,exchange(g24,queue(g24,marker24),marker24,reply(503,DEST,false,MIME,null,"{\"status\":\"rejected\"}")),Outcome.RETRYABLE);
        check(g24.hasRetryDraft());outcome(g24,exchange(g24,queue(g24,marker24),marker24,ackResponse(marker24,"duplicate")),Outcome.DUPLICATE);check(!g24.select(marker24));
        ManualReportTransport future25=new ManualReportTransport(policy("0.24.0"),"0.25.0",t);future25.foreground(true);
        check(!future25.enabled()&&!future25.select(marker24)&&future25.preview()==null&&future25.submit(null)==null);
    }
    static void receipts(){
        ManualFeedback.Event e=feedback("0.19.0");UUID id=e.id;String accepted="{\"status\":\"accepted\",\"event_id\":\""+id+"\"}";
        check(ack(accepted.getBytes(StandardCharsets.US_ASCII),id)==Outcome.ACCEPTED);
        String reversed=" \r\n{ \"event_id\" : \""+id+"\" ,\t\"status\" : \"duplicate\" } \n";
        check(ack(reversed.getBytes(StandardCharsets.US_ASCII),id)==Outcome.DUPLICATE);
        String[] hostile={"","[]","{}","null",accepted+"{}","\ufeff"+accepted,accepted+"\u0000",accepted.replace("accepted","ACCEPTED"),
                accepted.replace("accepted","rejected"),accepted.replace("accepted","acce\\u0070ted"),accepted.replace("status","sta\\u0074us"),
                accepted.replace("event_id","EVENT_ID"),accepted.replace(id.toString(),UUID.randomUUID().toString()),
                accepted.replace(id.toString(),id.toString().toUpperCase(Locale.ROOT)),accepted.replace("\"accepted\"","true"),
                accepted.replace("\"accepted\"","{\"ok\":true}"),accepted.replace("\"event_id\"","\"status\""),
                accepted.replace("}",",\"status\":\"accepted\"}"),accepted.replace("}",",\"extra\":0}"),
                accepted.replace("}",",}"),accepted.replace(",", ";"),accepted+" ".repeat(MAX_ACK_BYTES),
                accepted.replace("accepted","accept\ned"),accepted.replace("accepted","accepté")};
        for(String s:hostile)check(ack(s.getBytes(StandardCharsets.UTF_8),id)==Outcome.UNCERTAIN);
        byte[] exact=accepted.getBytes(StandardCharsets.US_ASCII);
        for(int i=0;i<exact.length;i++)for(int ch=0;ch<256;ch++){
            if((byte)ch==exact[i])continue;byte[] m=exact.clone();m[i]=(byte)ch;
            check(ack(m,id)==Outcome.UNCERTAIN);
        }
        Random rng=new Random(1729);
        for(int i=0;i<20000;i++){byte[] m=new byte[rng.nextInt(320)];rng.nextBytes(m);check(ack(m,id)==Outcome.UNCERTAIN);}
        check(classify(ackResponse(e,"accepted"),DEST,id)==Outcome.ACCEPTED);
        check(classify(ackResponse(e,"duplicate"),DEST,id)==Outcome.DUPLICATE);
        for(Response r:new Response[]{null,reply(200,DEST,true,MIME,null,accepted),reply(200,"https://wrong.invalid"+PATH,false,MIME,null,accepted),
                reply(200,DEST,false,"text/html",null,accepted),reply(200,DEST,false,MIME,"gzip",accepted),
                reply(200,DEST,false,MIME,"identity",accepted),reply(200,DEST,false,MIME,null,accepted+" ".repeat(MAX_ACK_BYTES)),
                reply(201,DEST,false,MIME,null,accepted),reply(204,DEST,false,MIME,null,""),
                reply(302,DEST,false,MIME,null,accepted),reply(307,DEST,false,MIME,null,accepted),
                reply(200,DEST,false,MIME,null,null)})check(classify(r,DEST,id)==Outcome.UNCERTAIN);
        byte[] mutable=exact.clone();Response immutable=new Response(200,DEST,false,MIME,null,mutable);mutable[0]=0;
        check(classify(immutable,DEST,id)==Outcome.ACCEPTED);
        for(int code:new int[]{408,425,429,500,502,503,599})check(classify(reply(code,DEST,false,MIME,null,"{\"status\":\"rejected\"}"),DEST,id)==Outcome.RETRYABLE);
        for(int code:new int[]{400,401,403,404,405,413,415,422,451})check(classify(reply(code,DEST,false,MIME,null,"{\"status\":\"rejected\"}"),DEST,id)==Outcome.REJECTED);
        check(classify(reply(409,DEST,false,MIME,null,"{\"status\":\"rejected\"}"),DEST,id)==Outcome.CONFLICT);
    }
    static void retryAndScope() throws Exception {
        TestClock t=new TestClock();ManualFeedback.Event e=feedback("0.19.0");ManualReportTransport g=gate(t,e);
        check(g.submit(null)==null);
        Preview first=g.preview(),last=g.preview();check(g.submit(first)==null);
        Attempt a=g.submit(last);check(a!=null&&g.submit(last)==null);
        outcome(g,g.notScheduled(a),Outcome.NOT_SENT);check(g.hasRetryDraft());
        check(g.execute(a,p->{throw new AssertionError("old queued execution");})==null);
        a=queue(g,e);outcome(g,g.execute(a,p->{adapterCalls++;return ackResponse(e,"accepted");}),Outcome.NOT_SENT);
        a=queue(g,e);outcome(g,g.execute(a,p->{adapterCalls++;permit(p,e);throw new java.io.IOException("synthetic");}),Outcome.UNCERTAIN);
        a=queue(g,e);outcome(g,exchange(g,a,e,ackResponse(feedback("0.19.0"),"accepted")),Outcome.UNCERTAIN);
        a=queue(g,e);outcome(g,exchange(g,a,e,reply(503,DEST,false,MIME,null,"{\"status\":\"rejected\"}")),Outcome.RETRYABLE);
        a=queue(g,e);outcome(g,exchange(g,a,e,ackResponse(e,"duplicate")),Outcome.DUPLICATE);
        check(!g.hasRetryDraft()&&g.preview()==null&&!g.select(e));
        ManualFeedback.Event next=marker("0.19.0");check(g.select(next));
        a=queue(g,next);outcome(g,exchange(g,a,next,reply(409,DEST,false,MIME,null,"{\"status\":\"rejected\"}")),Outcome.CONFLICT);
        check(!g.hasRetryDraft()&&!g.select(next)&&g.preview()==null);
        check(g.select(e));a=queue(g,e);g.cancel();check(!g.busy()&&g.execute(a,p->{throw new AssertionError();})==null&&g.preview()==null);
        check(g.select(e));a=queue(g,e);g.foreground(false);g.foreground(true);
        check(g.execute(a,p->{throw new AssertionError();})==null&&g.hasRetryDraft());a=queue(g,e);
        Completion c=exchange(g,a,e,ackResponse(e,"accepted"));check(c!=null);g.foreground(false);g.foreground(true);
        check(g.takeCompletion(c)==null&&g.hasRetryDraft());a=queue(g,e);outcome(g,exchange(g,a,e,ackResponse(e,"duplicate")),Outcome.DUPLICATE);
        check(g.select(next));a=queue(g,next);
        ManualReportTransport other=gate(t,next);check(other.execute(a,p->{throw new AssertionError();})==null&&other.notScheduled(a)==null);
        g.destroy();g.foreground(true);check(!g.enabled()&&!g.select(e)&&g.preview()==null&&g.execute(a,p->{throw new AssertionError();})==null);
    }
    static void deadline(){
        TestClock t=new TestClock();ManualFeedback.Event e=feedback("0.19.0");ManualReportTransport g=gate(t,e);
        Attempt a=queue(g,e);t.value+=TIMEOUT_NS;outcome(g,g.execute(a,p->{throw new AssertionError("expired before dispatch");}),Outcome.NOT_SENT);
        a=queue(g,e);outcome(g,g.execute(a,p->{adapterCalls++;t.value+=TIMEOUT_NS;check(p.beginPost()==null&&p.cancelled());return ackResponse(e,"accepted");}),Outcome.NOT_SENT);
        a=queue(g,e);outcome(g,g.execute(a,p->{adapterCalls++;permit(p,e);t.value+=TIMEOUT_NS;check(p.cancelled());return ackResponse(e,"accepted");}),Outcome.UNCERTAIN);
        a=queue(g,e);outcome(g,g.execute(a,p->{adapterCalls++;long before=t.value;t.value+=200;check(p.remainingNs()==TIMEOUT_NS-200);t.value=before+150;check(p.remainingNs()==0&&p.beginPost()==null);t.value=before+300;check(p.remainingNs()==0);return ackResponse(e,"accepted");}),Outcome.NOT_SENT);
        t.value=Long.MAX_VALUE-10;a=queue(g,e);t.value+=20;
        outcome(g,g.execute(a,p->{adapterCalls++;check(p.remainingNs()==TIMEOUT_NS-20);permit(p,e);return ackResponse(e,"accepted");}),Outcome.ACCEPTED);
    }
    static void races() throws Exception {
        for(boolean before:new boolean[]{true,false})for(int i=0;i<100;i++){
            TestClock t=new TestClock();ManualFeedback.Event e=feedback("0.19.0");ManualReportTransport g=gate(t,e);
            Attempt a=queue(g,e);CountDownLatch at=new CountDownLatch(1),resume=new CountDownLatch(1);
            AtomicReference<Completion> finished=new AtomicReference<>();AtomicReference<Permit> leaked=new AtomicReference<>();
            AtomicReference<Throwable> failure=new AtomicReference<>();
            Thread worker=new Thread(()->{try{finished.set(g.execute(a,p->{
                adapterCalls++;leaked.set(p);if(!before)permit(p,e);
                at.countDown();resume.await();check(p.cancelled());
                if(before)check(p.beginPost()==null);
                return ackResponse(e,"accepted");
            }));}catch(Throwable bad){failure.set(bad);at.countDown();}});
            worker.start();at.await();if(failure.get()!=null)throw new AssertionError(failure.get());
            check(leaked.get().beginPost()==null&&leaked.get().remainingNs()==0); // no cross-thread permit use
            g.foreground(false);g.foreground(true);
            check(g.busy()&&g.preview()==null&&!g.select(feedback("0.19.0")));
            resume.countDown();worker.join();if(failure.get()!=null)throw new AssertionError(failure.get());
            check(finished.get()==null&&g.takeCompletion(finished.get())==null&&g.hasRetryDraft()&&leaked.get().beginPost()==null);
            Attempt retry=queue(g,e);outcome(g,exchange(g,retry,e,ackResponse(e,"duplicate")),Outcome.DUPLICATE);
        }
        TestClock t=new TestClock();ManualFeedback.Event e=feedback("0.19.0");ManualReportTransport g=gate(t,e);
        Attempt a=queue(g,e);try{g.execute(a,p->{permit(p,e);throw new AssertionError("synthetic fatal");});throw new AssertionError("fatal swallowed");}
        catch(AssertionError expected){check("synthetic fatal".equals(expected.getMessage())&&!g.busy()&&g.hasRetryDraft());}
    }
    public static void main(String[] args)throws Exception{
        endpoints();receipts();retryAndScope();deadline();races();
        System.out.println("PASS "+checks+" offline endpoint/consent/same-UUID/ACK/deadline/worker/lifecycle/hostile assertions, "+adapterCalls+" synthetic exchanges, "+permittedPosts+" permitted fake POSTs; no network");
    }
}
