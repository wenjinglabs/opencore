package io.opencore.launcher.preview;

import android.content.Context;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Local-only, app-private diagnostics. Nothing here performs a network request.
 * Outbox filenames are random per-event UUIDs, never a device/run/user identifier.
 */
public final class DiagnosticStore {
    public static final String VERSION = "0.1.0";
    public static final int MAX_EVENTS=32, MAX_EVENT_BYTES=64*1024, MAX_TOTAL_BYTES=512*1024;
    public static final long RETENTION_MS=7L*24*60*60*1000;
    private final File directory, marker, crashJournal;
    private final AtomicBoolean fatalWriting=new AtomicBoolean();
    private static DiagnosticStore singleton;

    public static final class Event {
        public final String id,type,json;
        public final long createdAtMs;  // Local file metadata only; not transmitted.
        private final File file;
        private final long bytes;
        private Event(String id,String type,String json,long createdAtMs,File file,long bytes){
            this.id=id;this.type=type;this.json=json;this.createdAtMs=createdAtMs;this.file=file;this.bytes=bytes;
        }
    }

    private DiagnosticStore(File directory) throws IOException {
        this.directory=directory;
        if(!directory.mkdirs()&&!directory.isDirectory()) throw new IOException("Unable to create diagnostics directory");
        marker=new File(directory,"foreground.marker");
        crashJournal=new File(directory,"java-fatal.journal");
        recover();
    }

    public static synchronized DiagnosticStore open(Context context) throws IOException {
        if(singleton==null)singleton=new DiagnosticStore(new File(context.getApplicationContext().getNoBackupFilesDir(),"preview-diagnostics"));
        return singleton;
    }

    private static boolean knownKind(String kind){
        return "feedback".equals(kind)||"performance".equals(kind)||"crash".equals(kind);
    }
    private static String uuid(){return UUID.randomUUID().toString();}
    private static boolean validId(String id) {
        if(id==null||!id.matches("[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}"))return false;
        return true;
    }
    private static String envelope(String kind,JSONObject payload) throws JSONException {
        if(!knownKind(kind))throw new JSONException("Invalid kind");
        return new JSONObject().put("schema_version",1).put("event_id",uuid())
            .put("kind",kind).put("app_version",VERSION).put("payload",payload).toString();
    }
    private static long fileLength(File f)throws IOException {
        long n=Files.size(f.toPath());
        if(n<=0||n>MAX_EVENT_BYTES)throw new IOException("Invalid local record length");
        return n;
    }
    private static String read(File f)throws IOException {
        long n=fileLength(f);
        byte[] b=new byte[(int)n];
        try(DataInputStream input=new DataInputStream(new FileInputStream(f))){
            input.readFully(b); if(input.read()!=-1)throw new IOException("Local record changed");
        }
        return new String(b,StandardCharsets.UTF_8);
    }
    private static void atomic(File target,String content)throws IOException {
        byte[] bytes=content.getBytes(StandardCharsets.UTF_8);
        if(bytes.length==0||bytes.length>MAX_EVENT_BYTES)throw new IOException("Diagnostic record too large");
        File tmp=File.createTempFile("local-", ".tmp", target.getParentFile());
        try {
            try(FileOutputStream out=new FileOutputStream(tmp)){
                out.write(bytes);out.flush();out.getFD().sync();
            }
            // App-private same-directory rename. Do not degrade to a non-atomic copy.
            Files.move(tmp.toPath(),target.toPath(),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
        } finally { Files.deleteIfExists(tmp.toPath()); }
    }
    private static void delete(File f)throws IOException {Files.deleteIfExists(f.toPath());}
    private static void exact(JSONObject j,String... keys)throws IOException {
        if(j.length()!=keys.length)throw new IOException("Unexpected local diagnostic fields");
        for(String key:keys)if(!j.has(key))throw new IOException("Missing local diagnostic field");
    }
    private static String text(JSONObject j,String key)throws JSONException,IOException{
        Object v=j.get(key);if(!(v instanceof String))throw new IOException("Invalid local text field");return (String)v;
    }
    private static void validateMessage(String category,String message)throws IOException {
        if(!Arrays.asList("bug","performance","other").contains(category)||message==null||message.trim().isEmpty()
           ||message.codePointCount(0,message.length())>1000||message.indexOf('\u0000')>=0)
            throw new IOException("Feedback must contain 1–1000 characters");
        if(java.util.regex.Pattern.compile("(?i)(-----BEGIN [A-Z ]*PRIVATE KEY-----|\\bBearer[ \\t]+[A-Za-z0-9._~+/=-]{8,}|\\b(?:gh[pousr]_|github_pat_|sk-(?:proj-|svcacct-)?)[A-Za-z0-9_-]{12,})").matcher(message).find())
            throw new IOException("Remove credentials from feedback");
    }
    private static void checkThermal(Object value)throws IOException {
        if(value==JSONObject.NULL)return;
        if(!(value instanceof Integer||value instanceof Long)||((Number)value).longValue()<0||((Number)value).longValue()>6)
            throw new IOException("Invalid local thermal state");
    }
    private static JSONObject validated(String raw)throws IOException {
        try {
            JSONObject j=new JSONObject(raw);
            exact(j,"schema_version","event_id","kind","app_version","payload");
            Object schema=j.get("schema_version");
            if(!(schema instanceof Integer||schema instanceof Long)||((Number)schema).longValue()!=1
                    ||!validId(text(j,"event_id"))||!VERSION.equals(text(j,"app_version")))
                throw new IOException("Invalid local event");
            String kind=text(j,"kind");
            JSONObject payload=j.getJSONObject("payload");
            if("feedback".equals(kind)){
                exact(payload,"category","message");
                validateMessage(text(payload,"category"),text(payload,"message"));
            }else if("crash".equals(kind)){
                exact(payload,"component","error_code","fatal");
                String component=text(payload,"component"),code=text(payload,"error_code");
                if(!("launcher".equals(component)||"diagnostics".equals(component))
                   ||!("prior_run_unclean".equals(code)||"java_uncaught".equals(code))
                   ||!Boolean.valueOf("java_uncaught".equals(code)).equals(payload.get("fatal")))
                    throw new IOException("Invalid crash event");
            }else if("performance".equals(kind)){
                exact(payload,"suite","profile","thermal_start","thermal_end","benchmark");
                checkThermal(payload.get("thermal_start"));checkThermal(payload.get("thermal_end"));
                String suite=text(payload,"suite"),profile=text(payload,"profile");
                int suiteId="padding".equals(suite)?0:"sides".equals(suite)?1:-1;
                LocalBenchmarkContract.prepareSummary(payload.getJSONObject("benchmark"),suiteId,profile,86400000L);
            }else throw new IOException("Invalid local event kind");
            return j;
        }catch(Exception e){throw new IOException("Unexpected or malformed local diagnostic event");}
    }
    private Event parse(File f,boolean requireQueueFile)throws IOException {
        try {
            JSONObject j=validated(read(f));
            String id=j.getString("event_id"),type=j.getString("kind");
            if(requireQueueFile&&!f.getName().equals(id+".event"))throw new IOException("Invalid event filename");
            if(!requireQueueFile){
                String expected=f.equals(crashJournal)?"java_uncaught":f.equals(marker)?"prior_run_unclean":"";
                if(!"crash".equals(type)||!expected.equals(j.getJSONObject("payload").getString("error_code")))
                    throw new IOException("Wrong diagnostic journal type");
            }
            // Canonical output of the validated object; never send unparsed raw file bytes.
            String s=j.toString();
            return new Event(id,type,s,f.lastModified(),f,Files.size(f.toPath()));
        } catch(JSONException x){throw new IOException("Unreadable local record",x);}
    }
    private List<Event> scan()throws IOException {
        File[] files=directory.listFiles();
        if(files==null)throw new IOException("Cannot list diagnostics");
        ArrayList<Event> records=new ArrayList<>();
        long cutoff=System.currentTimeMillis()-RETENTION_MS;
        for(File f:files) {
            // Only our own file namespace. Interrupted temp writes are cleaned at process recovery.
            if(!f.isFile()||!f.getName().endsWith(".event"))continue;
            String id=f.getName().substring(0,f.getName().length()-6);
            if(!validId(id))continue;
            if(f.lastModified()<cutoff||f.lastModified()<=0){delete(f);continue;}
            Event event;
            try{event=parse(f,true);}catch(IOException malformed){delete(f);continue;}
            records.add(event);
        }
        records.sort(Comparator.comparingLong((Event e)->e.createdAtMs).thenComparing(e->e.id));
        return records;
    }
    private List<Event> prune(List<Event> list,long reserved,int extra)throws IOException {
        long bytes=reserved;for(Event e:list)bytes+=e.bytes;
        while(list.size()+extra>MAX_EVENTS||bytes>MAX_TOTAL_BYTES){
            if(list.isEmpty())throw new IOException("Diagnostic quota exceeded");
            Event oldest=list.remove(0);delete(oldest.file);bytes-=oldest.bytes;
        }
        return list;
    }
    private Event save(String json)throws IOException {
        final String id;
        JSONObject checked=validated(json);
        json=checked.toString();
        try {id=checked.getString("event_id");}
        catch(JSONException e){throw new IOException("Invalid diagnostic JSON",e);}
        if(!validId(id))throw new IOException("Invalid event id");
        byte[] bytes=json.getBytes(StandardCharsets.UTF_8);
        if(bytes.length>MAX_EVENT_BYTES)throw new IOException("Diagnostic record too large");
        File f=new File(directory,id+".event");
        if(f.isFile()){
            Event existing=parse(f,true);
            if(!existing.json.equals(json))throw new IOException("Diagnostic id collision");
            return existing;
        }
        // Stage and atomically publish, then prune within process-local synchronization.
        // A killed process can temporarily leave one extra bounded event; next read prunes.
        atomic(f,json);
        Event result=parse(f,true);
        List<Event> older=scan(); older.removeIf(e->e.id.equals(id)); prune(older,result.bytes,1);
        return result;
    }
    public synchronized List<Event> pending()throws IOException {
        // Newest first for UI; all remain under count / total byte cap.
        ArrayList<Event> copy=new ArrayList<>(prune(scan(),0,0));Collections.reverse(copy);return Collections.unmodifiableList(copy);
    }
    public synchronized void remove(String id)throws IOException {
        if(!validId(id))throw new IOException("Invalid diagnostic id");delete(new File(directory,id+".event"));
    }
    public synchronized void clear()throws IOException {
        for(Event e:scan())delete(e.file);
    }
    public synchronized Event recordFeedback(String message)throws IOException {
        return recordFeedback("other",message);
    }
    public synchronized Event recordFeedback(String category,String message)throws IOException {
        if(message==null)throw new IOException("Feedback is required");
        message=message.trim();
        validateMessage(category,message);
        // Feedback is explicitly entered by the user, reviewed before any send.
        try {return save(envelope("feedback",new JSONObject().put("category",category).put("message",message)));}
        catch(JSONException e){throw new IOException("Unable to create feedback",e);}
    }
    public synchronized Event recordPerformance(JSONObject validatedRendererReport)throws IOException,JSONException {
        if(!Boolean.TRUE.equals(validatedRendererReport.opt("report_valid"))
            ||!Boolean.FALSE.equals(validatedRendererReport.opt("interrupted_foreground")))
            throw new IOException("Incomplete or invalid benchmark");
        String suite=validatedRendererReport.getString("suite"), profile=validatedRendererReport.getString("profile");
        if(!("padding".equals(suite)||"sides".equals(suite))||!("quick".equals(profile)||"full".equals(profile)))
            throw new IOException("Unknown benchmark");
        JSONObject bench=validatedRendererReport.getJSONObject("benchmark");
        if(!"ok".equals(bench.getString("status"))||!"android".equals(bench.getString("target_os"))
                ||!"aarch64".equals(bench.getString("target_arch"))||!profile.equals(bench.getString("profile"))
                ||!"thread_cpu_ns".equals(bench.getString("clock")))throw new IOException("Invalid benchmark");
        // Caller is the in-app renderer validator. Copy only its validated, synthetic
        // native algorithm data. Do not forward its outer device/Android/model object.
        JSONObject payload=new JSONObject().put("suite",suite).put("profile",profile)
            .put("thermal_start",thermal(validatedRendererReport.opt("thermal_status_start")))
            .put("thermal_end",thermal(validatedRendererReport.opt("thermal_status_end")))
            .put("benchmark",new JSONObject(bench.toString()));
        return save(envelope("performance",payload));
    }
    private static Object thermal(Object x){
        if(x instanceof Integer || x instanceof Long){
            long n=((Number)x).longValue();if(n>=0&&n<=6)return (int)n;
        }
        return JSONObject.NULL;
    }
    private static String incident(String component,String code,boolean fatal)throws JSONException {
        return envelope("crash",new JSONObject().put("component","diagnostics".equals(component)?"diagnostics":"launcher")
            .put("error_code",code).put("fatal",fatal));
    }

    /**
     * Recovery is called once on process creation before any new marker.
     * An older foreground marker means unclean exit, NOT necessarily a crash.
     */
    private synchronized void recover()throws IOException {
        File[] files=directory.listFiles();
        if(files!=null)for(File f:files)if(f.getName().startsWith("local-")&&f.getName().endsWith(".tmp"))delete(f);
        boolean javaFatal=false;
        if(crashJournal.isFile()){
            if(crashJournal.lastModified()<System.currentTimeMillis()-RETENTION_MS){delete(crashJournal);}
            else{
                Event journal=null;
                try{journal=parse(crashJournal,false);}catch(IOException corrupt){delete(crashJournal);}
                if(journal!=null){
                    save(journal.json); javaFatal=true;delete(marker);delete(crashJournal);
                }
            }
        }
        if(marker.isFile()){
            if(!javaFatal&&marker.lastModified()>=System.currentTimeMillis()-RETENTION_MS){
                // Marker contains the exact pending event with fixed per-event ID;
                // if recovery dies after save, retry is deduplicated.
                Event e=null;try{e=parse(marker,false);}catch(IOException corrupt){delete(marker);}
                if(e!=null)save(e.json);
            }
            delete(marker);
        }
        prune(scan(),0,0);
    }
    synchronized void beginForeground(String component)throws IOException {
        try {atomic(marker,incident(component,"prior_run_unclean",false));}
        catch(JSONException e){throw new IOException("Cannot write foreground marker",e);}
    }
    synchronized void endForeground()throws IOException {delete(marker);}
    /** Best effort small independent crash write, with no outbox locks or Throwable data. */
    void noteJavaFatal(String component){
        if(!fatalWriting.compareAndSet(false,true))return;
        try {atomic(crashJournal,incident(component,"java_uncaught",true));}
        catch(Throwable ignored){/* Preserve system fatal handling even under OOM/I/O failure. */}
    }
}
