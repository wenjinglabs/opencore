package io.opencore.launcher.preview;
import org.json.*;
import java.io.*;
import java.lang.reflect.*;
import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.attribute.FileTime;
import java.util.*;
public class StoreQA {
    static final Constructor<DiagnosticStore> CTOR;
    static final Method SAVE;
    static {
        try{
            CTOR=DiagnosticStore.class.getDeclaredConstructor(File.class);CTOR.setAccessible(true);
            SAVE=DiagnosticStore.class.getDeclaredMethod("save",String.class);SAVE.setAccessible(true);
        }catch(Exception e){throw new ExceptionInInitializerError(e);}
    }
    static int assertions=0;
    static Path interop;
    static void capture(String name,DiagnosticStore.Event e)throws Exception{if(interop!=null){Files.createDirectories(interop);Files.writeString(interop.resolve(name+".json"),e.json,StandardCharsets.UTF_8);}}
    static void need(boolean x,String m){assertions++;if(!x)throw new AssertionError(m);}
    static DiagnosticStore open(Path p)throws Exception{return CTOR.newInstance(p.toFile());}
    static DiagnosticStore.Event save(DiagnosticStore s,String json)throws Exception{return (DiagnosticStore.Event)SAVE.invoke(s,json);}
    interface Thrower{void run()throws Exception;}
    static void reject(Thrower r,String name)throws Exception{
        try{r.run();throw new AssertionError("accepted "+name);}catch(IOException|JSONException expected){assertions++;}
        catch(InvocationTargetException e){if(e.getCause() instanceof IOException||e.getCause() instanceof JSONException){assertions++;return;}throw e;}
    }
    static JSONObject envelope(String id,String kind,JSONObject payload)throws Exception{
        return new JSONObject().put("schema_version",1).put("event_id",id).put("kind",kind).put("app_version","0.1.0").put("payload",payload);
    }
    static JSONObject payload(DiagnosticStore.Event e)throws Exception{return new JSONObject(e.json).getJSONObject("payload");}
    static String uuid(){return UUID.randomUUID().toString();}
    static Path write(Path dir,String id,String content)throws Exception{Path p=dir.resolve(id);Files.writeString(p,content,StandardCharsets.UTF_8);return p;}
    static JSONObject renderer(Path fixture,String suite,String profile)throws Exception{
        JSONObject b=new JSONObject(Files.readString(fixture));b.put("target_arch","aarch64").put("target_os","android");
        return new JSONObject().put("report_schema_version",1).put("app_version","0.1.0")
            .put("report_valid",true).put("interrupted_foreground",false).put("suite",suite).put("profile",profile)
            .put("elapsed_wall_ms",b.getLong("elapsed_wall_ms")+5).put("device",new JSONObject().put("manufacturer","synthetic-device"))
            .put("thermal_status_start",0).put("thermal_status_end",JSONObject.NULL).put("benchmark",b);
    }
    static void basic(Path dir,Path fixtures)throws Exception{
        DiagnosticStore s=open(dir);
        need(s.pending().isEmpty(),"clean startup");
        for(String m:new String[]{null,""," ","测".repeat(1001),"prefix\u0000private","Bearer syntheticcredentials123","-----BEGIN PRIVATE KEY-----","ghp_synthetic1234567890"})
            reject(()->s.recordFeedback(m),"invalid feedback index="+(m==null?-1:m.length()));
        reject(()->s.recordFeedback("bad","synthetic"),"unknown category");
        DiagnosticStore.Event e=s.recordFeedback("bug","  测试 🌍  ");
        need(payload(e).getString("message").equals("测试 🌍"),"feedback Unicode and trim");
        need(payload(e).getString("category").equals("bug"),"category");capture("feedback",e);
        need(s.pending().size()==1,"record queued");
        need(save(s,e.json).id.equals(e.id)&&s.pending().size()==1,"dedupe same ID/body");
        JSONObject changed=new JSONObject(e.json);changed.getJSONObject("payload").put("message","changed");
        reject(()->save(s,changed.toString()),"same ID conflicting content");
        DiagnosticStore reopened=open(dir);need(reopened.pending().get(0).json.equals(e.json),"exact body survives restart/export text");
        need(save(reopened,e.json).json.equals(e.json),"same ID on restart");
        reject(()->reopened.remove("../marker"),"bad id remove");
        reopened.remove(e.id);need(reopened.pending().isEmpty(),"explicit remove");
        for(String suite:new String[]{"padding","sides"})for(String p:new String[]{"quick","full"}){
            JSONObject r=renderer(fixtures.resolve((suite.equals("padding")?"pad":"sides")+"-"+p+".json"),suite,p);
            DiagnosticStore.Event ev=reopened.recordPerformance(r);capture(suite+"-"+p,ev);JSONObject pay=payload(ev);
            need(pay.length()==5&&!ev.json.contains("synthetic-device")&&!ev.json.contains("\"device\""),"allowlist redaction");
            need(pay.getString("suite").equals(suite)&&pay.getString("profile").equals(p),"profile retained");
            need(pay.getInt("thermal_start")==0&&pay.isNull("thermal_end"),"thermal null");
            final JSONObject bad=new JSONObject(r.toString()).put("interrupted_foreground",true);
            reject(()->reopened.recordPerformance(bad),"foreground interrupted");
            final JSONObject invalid=new JSONObject(r.toString()).put("report_valid",false);reject(()->reopened.recordPerformance(invalid),"invalid result");
            final JSONObject malformed=new JSONObject(r.toString());malformed.getJSONObject("benchmark").put("target_arch","x86_64");
            reject(()->reopened.recordPerformance(malformed),"wrong target");
            final JSONObject injected=new JSONObject(r.toString());injected.getJSONObject("benchmark").put("private_device","fake");
            reject(()->reopened.recordPerformance(injected),"unexpected native data");
            final JSONObject digestBad=new JSONObject(r.toString());
            if(suite.equals("padding"))digestBad.getJSONObject("benchmark").getJSONArray("results").getJSONObject(0).put("output_digest_hex","0".repeat(16));
            else digestBad.getJSONObject("benchmark").put("csv","bad");
            reject(()->reopened.recordPerformance(digestBad),"corrupted native output");
            // Malformed thermal from an internal caller must not wrap around to 0.
            JSONObject high=new JSONObject(r.toString()).put("thermal_status_start",4294967296L);
            DiagnosticStore.Event hv=reopened.recordPerformance(high);need(payload(hv).isNull("thermal_start"),"thermal wraparound");
        }
        need(reopened.pending().size()==8,"four valid originals + four null-thermal");
        reopened.clear();need(reopened.pending().isEmpty(),"explicit clear");
    }
    static void retention(Path dir,Path fixtures)throws Exception{
        DiagnosticStore s=open(dir);long now=System.currentTimeMillis();
        DiagnosticStore.Event oldest=s.recordFeedback("old synthetic");
        Files.setLastModifiedTime(dir.resolve(oldest.id+".event"),FileTime.fromMillis(now-DiagnosticStore.RETENTION_MS-3000));
        need(s.pending().isEmpty()&&!Files.exists(dir.resolve(oldest.id+".event")),"expired local retention");
        for(int i=0;i<DiagnosticStore.MAX_EVENTS+5;i++){
            DiagnosticStore.Event ev=s.recordFeedback("synthetic "+i);
            Files.setLastModifiedTime(dir.resolve(ev.id+".event"),FileTime.fromMillis(now-1000+i));
        }
        need(s.pending().size()==DiagnosticStore.MAX_EVENTS,"32 item cap");
        s.clear();
        JSONObject r=renderer(fixtures.resolve("sides-full.json"),"sides","full");
        for(int i=0;i<DiagnosticStore.MAX_EVENTS+10;i++)s.recordPerformance(r);
        List<DiagnosticStore.Event> list=s.pending();int total=0;for(DiagnosticStore.Event ev:list)total+=ev.json.getBytes(StandardCharsets.UTF_8).length;
        need(list.size()<=DiagnosticStore.MAX_EVENTS&&total<=DiagnosticStore.MAX_TOTAL_BYTES&&list.size()<DiagnosticStore.MAX_EVENTS,"512KiB cap");
        s.clear();
    }
    static void incidents(Path dir)throws Exception{
        DiagnosticStore s=open(dir);
        s.beginForeground("launcher");s.endForeground();need(open(dir).pending().isEmpty(),"clean foreground no incident");
        s.beginForeground("launcher");
        String marker=Files.readString(dir.resolve("foreground.marker"));
        DiagnosticStore recovered=open(dir);need(recovered.pending().size()==1,"unclean marker recovered");
        capture("unclean",recovered.pending().get(0));JSONObject event=payload(recovered.pending().get(0));
        need(event.getString("error_code").equals("prior_run_unclean")&&!event.getBoolean("fatal"),"unclean is not crash");
        write(dir,"foreground.marker",marker);
        need(open(dir).pending().size()==1,"replayed marker deduped");
        recovered.clear();recovered.beginForeground("launcher");recovered.noteJavaFatal("diagnostics");
        // Duplicate handler invocation must not create a second raw-journal incident.
        recovered.noteJavaFatal("launcher");
        DiagnosticStore fatal=open(dir);need(fatal.pending().size()==1,"journal preferred over marker");
        capture("fatal",fatal.pending().get(0));event=payload(fatal.pending().get(0));
        need(event.getString("component").equals("diagnostics")&&event.getString("error_code").equals("java_uncaught")&&event.getBoolean("fatal"),"genuine fatal marker");
        need(!Files.exists(dir.resolve("foreground.marker"))&&!Files.exists(dir.resolve("java-fatal.journal")),"marker consumed");
        need(open(dir).pending().size()==1,"repeated recovery no duplicate");
        fatal.clear();
        write(dir,"local-incomplete.tmp","unfinished");need(open(dir).pending().isEmpty()&&!Files.exists(dir.resolve("local-incomplete.tmp")),"stale temp cleanup");
        String fakeid=uuid();write(dir,fakeid+".event","{");
        need(open(dir).pending().isEmpty()&&!Files.exists(dir.resolve(fakeid+".event")),"malformed event removed");
        String x=uuid();write(dir,x+".event",envelope(uuid(),"feedback",new JSONObject().put("category","other").put("message","synthetic")).toString());
        need(open(dir).pending().isEmpty(),"mismatched file UUID");
        String wrong=uuid();write(dir,wrong+".event",envelope(wrong,"feedback",new JSONObject().put("category","other").put("message","synthetic").put("device_id","fake")).toString());
        need(open(dir).pending().isEmpty(),"tampered payload extra field");
        DiagnosticStore run=open(dir);run.beginForeground("launcher");
        write(dir,"java-fatal.journal",envelope(uuid(),"feedback",new JSONObject().put("category","other").put("message","synthetic")).toString());
        DiagnosticStore r=open(dir);need(r.pending().size()==1&&"prior_run_unclean".equals(payload(r.pending().get(0)).getString("error_code")),"false journal cannot suppress unclean");
        r.clear();
    }
    public static void main(String[] args)throws Exception{
        Path root=Files.createTempDirectory("preview-store-qa-");
        try{
            Path fixtures=Path.of(args[0]);if(args.length>1)interop=Path.of(args[1]); basic(root.resolve("basic"),fixtures);retention(root.resolve("retention"),fixtures);incidents(root.resolve("incidents"));
            System.out.println("PASS "+assertions+" real DiagnosticStore checks: feedback/performance, privacy, restart/export text, dedup/conflict, quota/retention, marker/journal replay, tampering");
        }finally{try(java.util.stream.Stream<Path> all=Files.walk(root)){for(Path f:all.sorted(Comparator.reverseOrder()).toArray(Path[]::new))Files.deleteIfExists(f);}}
    }
}
