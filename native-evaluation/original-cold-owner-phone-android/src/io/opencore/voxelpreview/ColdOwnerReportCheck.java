// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.util.*;
/** Strict bounded local native report/reference shape. Not attestation. */
final class ColdOwnerReportCheck {
    static final int MAX=66*1024;
    static final String SOURCE="36a288652ca1866efb06b58c100fa408de1c9ff683dd8af5f24664aa431a383e";
    static final String BASELINE="c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f";
    static final String RECIPE="b68e9785e120a588000f839ab76a0f51b2806c7a717901fc39652352f288127b";
    private static final String[] IDS={"ui_exact_open","near_open","near_shift_commit","near_shift_cancel","near_teleport_commit","far_open","far_shift_commit","far_shift_cancel","far_teleport_commit","odd_open","odd_shift_commit","odd_shift_cancel","odd_teleport_commit"};
    private static final int[] SECTIONS={18,18,14,14,18,18,6,6,18,18,14,14,18},QUICK={0,2,3,5,8};
    private static final String[] SHA={
        "9e758468487c9aa5060b3d06514af4b572077e8b556c4371767c69b6f464f96e",
        "028ea50dce18f5d70df2126b1cc6df63a811eab83252c3501ca65f6224aa1ad7",
        "4826827f62d978336f1ea261ec896e6e57d6f5b64e40aee64ed57bc4fadbb127",
        "65a8d421e014aa1eef9aec4c7b06796c88f0ba323c44d86ff87301658d554ffe",
        "47180408967c5e3e0ea2ed041efca0cd2ef4e8d2a03f48459d875623bef736c3",
        "e33221dd25c7f3bf9d3f85fa2a52abcee3aae5c54bfb154f44308af57207b330",
        "99b169ef6aee7e596a0ff286a34542d46e0552ea8a608ffb1a2b0dd1d946368d",
        "d5df624b8e0a44333e21329caee1f70d2d26c15d60cfa1381b3209f4f186620a",
        "abc37c2e66fa0d45e3606c5ea333b66a42065b4ebd537183de7d935c9f644d19",
        "428faa7bb8e558fd8f1b56f9a7fceadc81a1d5ab24a691b3402013d20c74db1e",
        "a7eb1ce1913269aad37c4704b1a5581699b8fb82bfcf70d8eed673e444aec8f9",
        "170ee9537fd77067c431044e4a6081caaccad22c59ef493633bbb854df9f68b3",
        "136e841694ad9009d734db9cca3358a3e6680585055ace3387f2c843f5100f3a"
    };
    static final class Checked {
        final String json,thermal;final ColdOwnerBenchmarkFlow.Profile profile;final int workloads,pairs;
        private Checked(String j,String t,ColdOwnerBenchmarkFlow.Profile p,int w,int n){json=j;thermal=t;profile=p;workloads=w;pairs=n;}
    }
    private static void need(boolean x){if(!x)throw new IllegalArgumentException("invalid cold report");}
    @SuppressWarnings("unchecked") private static Map<String,Object> map(Object x){need(x instanceof Map);return (Map<String,Object>)x;}
    @SuppressWarnings("unchecked") private static List<Object> list(Object x){need(x instanceof List);return (List<Object>)x;}
    private static long num(Object x){need(x instanceof Long);return (long)x;}
    private static long pos(Object x){long n=num(x);need(n>0);return n;}
    private static void keys(Map<String,Object> x,String... ks){need(x.size()==ks.length);for(String k:ks)need(x.containsKey(k));}
    private static void eq(Map<String,Object> x,String k,Object v){need(x.containsKey(k)&&Objects.equals(x.get(k),v));}
    private static long thermal(Object x,long hi){if(x==null)return -1;long n=num(x);need(n>=0&&n<=hi);return n;}
    static Checked android(String json,ColdOwnerBenchmarkFlow.Profile p){return check(json,p,false);}
    // Explicit synthetic host proof seam only; the Activity uses android().
    static Checked host(String json,ColdOwnerBenchmarkFlow.Profile p){return check(json,p,true);}
    private static Checked check(String json,ColdOwnerBenchmarkFlow.Profile profile,boolean host){
        if(json==null||profile==null||json.isEmpty()||json.length()>MAX)return null;
        try{
            Map<String,Object> e=map(new Parser(json).parse());
            keys(e,"local_only","thermal_status_start","thermal_status_end","thermal_observation","physical_temperature_celsius","native_report");
            eq(e,"local_only",true);eq(e,"physical_temperature_celsius",null);
            long t=thermal(e.get("thermal_status_start"),2),u=thermal(e.get("thermal_status_end"),6);
            String observation=t<0||u<0?"unavailable":t==u&&u<3?"same_reported_status":"changed_or_severe";eq(e,"thermal_observation",observation);
            Map<String,Object> b=map(e.get("native_report"));
            keys(b,"report_schema_version","scope","source_identity","arch","os","profile","mode","scope_policy","clock","baseline_scene_source","composed_recipe","affinity_policy","owner_open_scope","transition_scope","thermal_start","thermal_end","workloads","elapsed_wall_ms","report_valid","rendered_frames","network");
            eq(b,"report_schema_version",1L);eq(b,"scope","original_read_only_cold_owner_ab");eq(b,"source_identity",SOURCE);eq(b,"baseline_scene_source",BASELINE);eq(b,"composed_recipe",RECIPE);
            eq(b,"arch",host?"x86_64":"aarch64");eq(b,"os",host?"linux":"android");
            boolean quick=profile==ColdOwnerBenchmarkFlow.Profile.QUICK;eq(b,"profile",quick?"quick":"full");eq(b,"mode","timed");
            eq(b,"scope_policy","one_shared_engine_exclusive_sequential");eq(b,"clock","thread_cpu_ns_and_monotonic_wall_ns");eq(b,"affinity_policy","caller_os_not_set_by_bench");
            eq(b,"owner_open_scope","warm_process_new_resident_owner");eq(b,"transition_scope","prepared_owner_then_complete_begin_stage_commit_or_cancel");
            eq(b,"thermal_start",null);eq(b,"thermal_end",null);eq(b,"report_valid",true);eq(b,"rendered_frames",0L);eq(b,"network",false);
            long elapsed=pos(b.get("elapsed_wall_ms")),wall=0;int count=quick?QUICK.length:IDS.length,reps=quick?2:3,pairs=quick?4:12;
            List<Object> work=list(b.get("workloads"));need(work.size()==count);
            for(int i=0;i<count;i++){
                int k=quick?QUICK[i]:i;Map<String,Object> w=map(work.get(i));eq(w,"id",IDS[k]);eq(w,"oracle_ok",true);eq(w,"operations_per_sample",(long)reps);eq(w,"sections_per_operation",(long)SECTIONS[k]);
                List<Object> samples=list(w.remove("pairs"));need(samples.size()==pairs);w.remove("operations_per_sample");
                Map<String,Object> mem=map(w.get("owner_memory"));long m=pos(mem.remove("metadata_bytes")),p=pos(mem.remove("peak_metadata_bytes"));need(m<=p&&p<=1024*1024);
                need(SHA[k].equals(digest(w)));
                for(int j=0;j<pairs;j++){
                    Map<String,Object> z=map(samples.get(j));keys(z,"order","a_cpu_ns","f_cpu_ns","a_wall_ns","f_wall_ns","sections");
                    eq(z,"order",j%2==0?"AF":"FA");eq(z,"sections",(long)SECTIONS[k]*reps);pos(z.get("a_cpu_ns"));pos(z.get("f_cpu_ns"));
                    wall=Math.addExact(wall,Math.addExact(pos(z.get("a_wall_ns")),pos(z.get("f_wall_ns"))));
                }
            }
            need(wall<=Math.addExact(Math.multiplyExact(elapsed,1_000_000),999_999));
            return new Checked(json,observation,profile,count,count*pairs);
        }catch(RuntimeException invalid){return null;}
    }
    private static String digest(Map<String,Object> v){
        StringBuilder b=new StringBuilder();canonical(v,b);
        byte[] hash;try{hash=MessageDigest.getInstance("SHA-256").digest(b.toString().getBytes(StandardCharsets.US_ASCII));}catch(NoSuchAlgorithmException x){throw new IllegalStateException(x);}
        char[] hex="0123456789abcdef".toCharArray();StringBuilder out=new StringBuilder(64);for(byte x:hash)out.append(hex[(x>>>4)&15]).append(hex[x&15]);return out.toString();
    }
    private static void canonical(Object v,StringBuilder b){
        if(v instanceof Map){Map<String,Object> m=map(v);b.append('{');boolean first=true;for(String k:new TreeSet<>(m.keySet())){if(!first)b.append(',');first=false;canonical(k,b);b.append(':');canonical(m.get(k),b);}b.append('}');}
        else if(v instanceof List){b.append('[');boolean first=true;for(Object x:list(v)){if(!first)b.append(',');first=false;canonical(x,b);}b.append(']');}
        else if(v instanceof String)b.append('"').append(v).append('"');
        else b.append(v==null?"null":v.toString());
    }
    // Fixed generated ASCII, no escapes, duplicate keys, floats, huge
    // signed integers/arrays or unbounded recursion. Conservative Long max.
    private static final class Parser{
        final String s;int i,n;Parser(String s){this.s=s;for(int k=0;k<s.length();k++)need(s.charAt(k)<128);}
        void ws(){while(i<s.length()&&(s.charAt(i)==' '||s.charAt(i)=='\n'||s.charAt(i)=='\r'||s.charAt(i)=='\t'))i++;}
        boolean take(char c){ws();if(i<s.length()&&s.charAt(i)==c){i++;return true;}return false;}
        void want(char c){need(take(c));}
        Object parse(){Object v=value(0);ws();need(i==s.length());return v;}
        Object value(int depth){
            need(depth<=10&&++n<=16384);ws();need(i<s.length());char c=s.charAt(i);
            if(c=='{'){i++;Map<String,Object> m=new LinkedHashMap<>();if(take('}'))return m;do{String k=string();need(m.size()<64&&!m.containsKey(k));want(':');m.put(k,value(depth+1));}while(take(','));want('}');return m;}
            if(c=='['){i++;List<Object> a=new ArrayList<>();if(take(']'))return a;do{need(a.size()<1024);a.add(value(depth+1));}while(take(','));want(']');return a;}
            if(c=='"')return string();if(s.startsWith("true",i)){i+=4;return true;}if(s.startsWith("false",i)){i+=5;return false;}if(s.startsWith("null",i)){i+=4;return null;}
            int start=i;if(c=='-'){i++;need(i<s.length());}need(i<s.length()&&s.charAt(i)>='0'&&s.charAt(i)<='9');if(s.charAt(i)=='0')i++;else while(i<s.length()&&s.charAt(i)>='0'&&s.charAt(i)<='9')i++;
            String raw=s.substring(start,i);need(!raw.equals("-0")&&raw.length()<=20);return Long.valueOf(raw);
        }
        String string(){want('"');int start=i;while(i<s.length()&&s.charAt(i)!='"'){char c=s.charAt(i++);need(c>=32&&c<127&&c!='\\'&&i-start<=160);}need(i<s.length());String v=s.substring(start,i);i++;return v;}
    }
}
