package io.opencore.launcher.preview;
import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.FileTime;
import java.lang.reflect.*;
import java.util.*;
import org.json.*;
public final class DiagnosticStoreTest{
    private static void check(boolean v,String label){if(!v)throw new AssertionError(label);}
    private static DiagnosticStore open(Path p)throws Exception{
        Constructor<DiagnosticStore> c=DiagnosticStore.class.getDeclaredConstructor(File.class);
        c.setAccessible(true);return c.newInstance(p.toFile());
    }
    private static JSONObject payload(DiagnosticStore.Event e)throws Exception{return new JSONObject(e.json).getJSONObject("payload");}
    private static void assertCrash(DiagnosticStore.Event event,String code,boolean fatal)throws Exception{
        JSONObject p=payload(event);
        check(event.type.equals("crash")&&p.length()==3&&code.equals(p.getString("error_code"))&&p.getBoolean("fatal")==fatal,"crash semantics");
    }
    public static void main(String[] args)throws Exception{
        Path root=Files.createTempDirectory("diagnostics-store-test");
        Path dir=root.resolve("data");
        DiagnosticStore s=open(dir);
        check(s.pending().isEmpty(),"initial");
        s.beginForeground("launcher");s.endForeground();s=open(dir);
        check(s.pending().isEmpty(),"clean exit");
        s.beginForeground("diagnostics");s=open(dir);check(s.pending().size()==1,"unclean count");
        assertCrash(s.pending().get(0),"prior_run_unclean",false);
        s=open(dir);check(s.pending().size()==1,"unclean once");
        s.beginForeground("diagnostics");s.noteJavaFatal("diagnostics");
        s=open(dir);check(s.pending().size()==2,"one new fatal, no duplicate unclean");
        DiagnosticStore.Event fatal=null;
        for(DiagnosticStore.Event e:s.pending())if("java_uncaught".equals(payload(e).getString("error_code")))fatal=e;
        check(fatal!=null,"contains fatal");assertCrash(fatal,"java_uncaught",true);
        check(!fatal.json.contains("message")&&!fatal.json.contains("stack")&&!fatal.json.contains("created_at"),"no sensitive details");
        s.clear();check(s.pending().isEmpty(),"clear");
        String chinese="这是测试🙂";
        DiagnosticStore.Event feedback=s.recordFeedback("bug",chinese);
        check(payload(feedback).getString("message").equals(chinese),"Unicode");
        check(!feedback.json.contains("created_at")&&new JSONObject(feedback.json).length()==5,"exact envelope");
        boolean rejected=false;try{s.recordFeedback("bug","ghp_"+"x".repeat(40));}catch(IOException expected){rejected=true;}
        check(rejected,"credential shape rejection");
        rejected=false;try{s.recordFeedback("other","x".repeat(1001));}catch(IOException expected){rejected=true;}
        check(rejected,"oversize message rejection");
        rejected=false;try{s.remove("../foreground.marker");}catch(IOException expected){rejected=true;}
        check(rejected,"invalid ID");
        Files.setLastModifiedTime(dir.resolve(feedback.id+".event"),FileTime.fromMillis(System.currentTimeMillis()-DiagnosticStore.RETENTION_MS-1000));
        check(s.pending().isEmpty(),"expiry");
        for(int i=0;i<35;i++){s.recordFeedback("other","sample "+i);Thread.sleep(2);}
        check(s.pending().size()==32,"count cap");
        s.clear();check(s.pending().isEmpty(),"clear all");
        JSONObject bench=new JSONObject(Files.readString(Path.of("renderer-inputs/pad-quick.json"))).put("target_os","android").put("target_arch","aarch64");
        JSONObject outer=new JSONObject().put("report_valid",true).put("interrupted_foreground",false).put("suite","padding").put("profile","quick")
             .put("benchmark",bench).put("device",new JSONObject().put("model","DO_NOT_SEND")).put("thermal_status_start",0);
        DiagnosticStore.Event perf=s.recordPerformance(outer);
        check(!perf.json.contains("DO_NOT_SEND")&&payload(perf).length()==5,"device metadata excluded");
        // Tampered on-disk content must not survive pending() into send.
        JSONObject altered=new JSONObject(perf.json);
        altered.getJSONObject("payload").getJSONObject("benchmark").put("device","DO_NOT_SEND");
        Files.writeString(dir.resolve(perf.id+".event"),altered.toString());
        check(s.pending().isEmpty(),"nested unexpected performance fields rejected");
        outer.put("thermal_status_start",4294967296L);
        DiagnosticStore.Event second=s.recordPerformance(outer);
        check(payload(second).get("thermal_start")==JSONObject.NULL,"thermal wrap rejected");
        // Forged crash journal cannot introduce a feedback event or suppress marker.
        s.clear();s.beginForeground("launcher");
        Files.writeString(dir.resolve("java-fatal.journal"),feedback.json);
        s=open(dir);check(s.pending().size()==1,"wrong journal kind rejected");
        assertCrash(s.pending().get(0),"prior_run_unclean",false);s.clear();
        outer.put("interrupted_foreground",true);
        rejected=false;try{s.recordPerformance(outer);}catch(IOException expected){rejected=true;}
        check(rejected,"incomplete report rejected");
        System.out.println("PASS local journal recovery, no duplicate fatal, clean-stop suppression, event envelope, unicode, credentials, bounded retention, path validation, explicit performance privacy");
    }
}
