package io.opencore.voxelpreview;

import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.*;

/** Strict data-only manifest parser. Not Android/JNI/network/code-loading integration. */
final class BenchmarkPlan {
    static final int SCHEMA=1,NATIVE_CONTRACT=1,TICK_MS=20,MAX_BYTES=16_384,MAX_STEPS=128,MAX_STEP_TICKS=500,MAX_TICKS=6_000,MAX_MOVES=32,MAX_CENTER=1_874_999;
    static final String NATIVE_VARIANT="streaming_section_cache_gles3";
    enum Action { IDLE,WALK,LOOK,SHIFT,TELEPORT }
    enum Expected { NONE,MOVED,REFUSED }
    static final class RuntimeTarget {
        final String appVersion,nativeVariant;final int nativeContract;
        /** Future adapter supplies trusted actual installed package version + verified native capability. */
        RuntimeTarget(String appVersion,String nativeVariant,int nativeContract){
            if(appVersion==null||appVersion.length()>32||!appVersion.matches("[0-9]+(?:\\.[0-9]+){1,3}")||!NATIVE_VARIANT.equals(nativeVariant)||nativeContract!=NATIVE_CONTRACT)throw bad("runtime");
            this.appVersion=appVersion;this.nativeVariant=nativeVariant;this.nativeContract=nativeContract;
        }
    }
    static final class Step {
        final Action action;final int ticks,a,b;final Expected expected;
        private Step(Action action,int ticks,int a,int b,Expected expected){this.action=action;this.ticks=ticks;this.a=a;this.b=b;this.expected=expected;}
        boolean windowAction(){return action==Action.SHIFT||action==Action.TELEPORT;}
        float strafe(){return action==Action.WALK?a/100.0f:0;}
        float forward(){return action==Action.WALK?b/100.0f:0;}
        float yaw(){return action==Action.LOOK?a/1000.0f:0;}
        float pitch(){return action==Action.LOOK?b/1000.0f:0;}
    }
    final String appVersion,nativeVariant,sha256;final int nativeContract,totalTicks,moveCount;
    private final Step[] steps;
    private BenchmarkPlan(RuntimeTarget target,String sha,Step[] steps,int ticks,int moves){appVersion=target.appVersion;nativeVariant=target.nativeVariant;nativeContract=target.nativeContract;sha256=sha;this.steps=steps;totalTicks=ticks;moveCount=moves;}
    int size(){return steps.length;}
    Step step(int i){return steps[i];}
    static final class Invalid extends IllegalArgumentException {Invalid(String reason){super(reason);}}
    private static Invalid bad(String reason){return new Invalid(reason);}
    static boolean center(int x,int z){return x>=-MAX_CENTER&&x<=MAX_CENTER&&z>=-MAX_CENTER&&z<=MAX_CENTER;}
    static BenchmarkPlan parse(byte[] input,RuntimeTarget runtime){
        if(runtime==null||input==null||input.length==0||input.length>MAX_BYTES)throw bad("length");
        byte[] exact=input.clone(); // bounded one immutable input for parse+provenance
        for(byte b:exact)if(b<0||b==0||b<32&&b!='\t'&&b!='\r'&&b!='\n'||b>126)throw bad("ascii");
        Object raw=new Parser(exact).parse();
        Map<String,Object> m=object(raw);fields(m,"schema_version","app_version","native_variant","native_contract","steps");
        if(integer(m,"schema_version")!=SCHEMA)throw bad("schema");
        if(!runtime.appVersion.equals(string(m,"app_version"))||!runtime.nativeVariant.equals(string(m,"native_variant"))||integer(m,"native_contract")!=runtime.nativeContract)throw bad("target");
        if(!(m.get("steps") instanceof List<?>))throw bad("steps");
        List<?> entries=(List<?>)m.get("steps");
        if(entries.isEmpty()||entries.size()>MAX_STEPS)throw bad("steps");
        Step[] steps=new Step[entries.size()];int sum=0,moves=0;
        for(int i=0;i<steps.length;i++){
            Map<String,Object> entry=object(entries.get(i));String action=string(entry,"action");int ticks=integer(entry,"ticks");
            if(ticks<1||ticks>MAX_STEP_TICKS||sum>MAX_TICKS-ticks)throw bad("ticks");
            sum+=ticks;int a=0,b=0;Action kind;Expected expect=Expected.NONE;
            switch(action){
                case "idle":kind=Action.IDLE;fields(entry,"action","ticks");break;
                case "walk":
                    kind=Action.WALK;fields(entry,"action","ticks","strafe_percent","forward_percent");
                    a=integer(entry,"strafe_percent");b=integer(entry,"forward_percent");
                    if(a< -100||a>100||b< -100||b>100||(a==0&&b==0)||a*a+b*b>10_000)throw bad("walk");
                    break;
                case "look":
                    kind=Action.LOOK;fields(entry,"action","ticks","yaw_millirad","pitch_millirad");
                    a=integer(entry,"yaw_millirad");b=integer(entry,"pitch_millirad");
                    if(a< -50||a>50||b< -50||b>50||(a==0&&b==0))throw bad("look");
                    break;
                case "shift":
                    kind=Action.SHIFT;fields(entry,"action","ticks","dx","dz","expect");
                    a=integer(entry,"dx");b=integer(entry,"dz");
                    if(a< -1||a>1||b< -1||b>1||Math.abs(a)+Math.abs(b)!=1)throw bad("shift");expect=expected(entry);moves++;break;
                case "teleport":
                    kind=Action.TELEPORT;fields(entry,"action","ticks","center_x","center_z","expect");
                    a=integer(entry,"center_x");b=integer(entry,"center_z");if(!center(a,b))throw bad("teleport");
                    expect=expected(entry);moves++;break;
                default:throw bad("action");
            }
            if(moves>MAX_MOVES)throw bad("moves");
            steps[i]=new Step(kind,ticks,a,b,expect);
        }
        return new BenchmarkPlan(runtime,hash(exact),steps,sum,moves);
    }
    private static Expected expected(Map<String,Object> m){String s=string(m,"expect");if(s.equals("moved"))return Expected.MOVED;if(s.equals("refused"))return Expected.REFUSED;throw bad("expect");}
    @SuppressWarnings("unchecked") private static Map<String,Object> object(Object x){if(!(x instanceof Map<?,?>))throw bad("object");return (Map<String,Object>)x;}
    private static void fields(Map<String,Object> m,String... exact){if(m.size()!=exact.length)throw bad("fields");for(String k:exact)if(!m.containsKey(k))throw bad("fields");}
    private static int integer(Map<String,Object> m,String k){Object v=m.get(k);if(!(v instanceof Integer))throw bad("integer");return (Integer)v;}
    private static String string(Map<String,Object> m,String k){Object v=m.get(k);if(!(v instanceof String))throw bad("string");return (String)v;}
    private static String hash(byte[] exact){
        try{byte[] d=MessageDigest.getInstance("SHA-256").digest(exact);char[] out=new char[64];String h="0123456789abcdef";for(int i=0;i<d.length;i++){out[i*2]=h.charAt((d[i]&255)>>>4);out[i*2+1]=h.charAt(d[i]&15);}return new String(out);}
        catch(NoSuchAlgorithmException impossible){throw bad("digest");}
    }

    /** Minimal strict ASCII JSON subset. No escapes, decimals, comments, duplicate keys, coercion,
     * trailing data or unbounded nesting. All accepted strings are fixed enums/schema/version.
     */
    private static final class Parser {
        final byte[] data;int pos,values;
        Parser(byte[] data){this.data=data;}
        Object parse(){Object v=value(0);ws();if(pos!=data.length)throw bad("trailing");return v;}
        void ws(){while(pos<data.length){byte b=data[pos];if(b==' '||b=='\t'||b=='\r'||b=='\n')pos++;else break;}}
        boolean take(int c){ws();if(pos<data.length&&data[pos]==c){pos++;return true;}return false;}
        void need(int c){if(!take(c))throw bad("syntax");}
        Object value(int depth){
            ws();if(pos>=data.length||depth>3||++values>1600)throw bad("bound");byte c=data[pos];
            if(c=='{'){
                if(depth!=0&&depth!=2)throw bad("object depth");
                pos++;Map<String,Object> m=new LinkedHashMap<>();if(take('}'))return m;
                do{if(m.size()>=8)throw bad("field count");String k=str();if(m.containsKey(k))throw bad("duplicate");need(':');m.put(k,value(depth+1));}while(take(','));need('}');return m;
            }
            if(c=='['){
                if(depth!=1)throw bad("array depth");pos++;List<Object> list=new ArrayList<>();if(take(']'))return list;
                do{if(list.size()>=MAX_STEPS)throw bad("array count");list.add(value(depth+1));}while(take(','));need(']');return list;
            }
            if(c=='"')return str();
            if(c=='-'||c>='0'&&c<='9')return number();
            throw bad("type");
        }
        String str(){
            need('"');int start=pos;while(pos<data.length&&data[pos]!='"'){byte b=data[pos++];if(b<32||b=='\\'||pos-start>64)throw bad("string");}
            if(pos>=data.length)throw bad("string");int end=pos++;return new String(data,start,end-start,java.nio.charset.StandardCharsets.US_ASCII);
        }
        Integer number(){
            ws();boolean neg=pos<data.length&&data[pos]=='-';if(neg)pos++;
            if(pos>=data.length||data[pos]<'0'||data[pos]>'9')throw bad("integer");
            if(data[pos]=='0'&&pos+1<data.length&&data[pos+1]>='0'&&data[pos+1]<='9')throw bad("integer");
            long n=0;int digits=0;while(pos<data.length&&data[pos]>='0'&&data[pos]<='9'){
                if(++digits>10)throw bad("integer");n=n*10+(data[pos++]-'0');if(n>(neg?2147483648L:2147483647L))throw bad("integer");
            }
            if(neg&&n==0)throw bad("negative zero");return (int)(neg?-n:n);
        }
    }
}
