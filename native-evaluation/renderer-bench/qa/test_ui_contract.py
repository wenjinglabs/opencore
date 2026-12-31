#!/usr/bin/env python3
"""Run actual Java pure validation/final-report methods on historical/mutant object trees.
The lightweight object-tree adapter is NOT Android org.json parser or UI instrumentation.
"""
import argparse,base64,copy,csv,io,json,subprocess,tempfile
from pathlib import Path
import verify_reports as q
ADAPTER=r'''
class JSONObject {
    static final Object NULL=new Object();
    final LinkedHashMap<String,Object> v=new LinkedHashMap<>();
    JSONObject put(String k,Object obj){v.put(k,obj);return this;}
    Object get(String k){if(!v.containsKey(k))throw new IllegalStateException(k);return v.get(k);}
    Object opt(String k){return v.get(k);}
    boolean has(String k){return v.containsKey(k);}
    Object remove(String k){return v.remove(k);}
    int length(){return v.size();}
    String getString(String k){return (String)get(k);}
    JSONObject getJSONObject(String k){return (JSONObject)get(k);}
    JSONArray getJSONArray(String k){return (JSONArray)get(k);}
    String toString(int indent){return v.toString();}
}
class JSONArray {
    final ArrayList<Object> v = new ArrayList<>();
    int length(){return v.size();}
    JSONObject getJSONObject(int i){return (JSONObject)v.get(i);}
}
class Build {
    static final String MANUFACTURER="fixture", MODEL="model";
    static final class VERSION { static final String RELEASE="fixture-version";}
}
'''
RUNNER=r'''
    static boolean busy,lostForeground;
    static String status="",summary="",json="";
    static void refresh(){}
    static String reason(Throwable e){return e.toString();}
    static Object readTree(BufferedReader r)throws Exception {
        String line=r.readLine(); if(line==null||line.isEmpty())throw new IOException();
        char op=line.charAt(0);String arg=line.substring(1);
        switch(op){
            case 'D': {JSONObject v=new JSONObject();for(int i=0;i<Integer.parseInt(arg);i++){String k=(String)readTree(r);v.put(k,readTree(r));}return v;}
            case 'A': {JSONArray a=new JSONArray();for(int i=0;i<Integer.parseInt(arg);i++)a.v.add(readTree(r));return a;}
            case 'S': return new String(Base64.getDecoder().decode(arg),StandardCharsets.UTF_8);
            case 'I': try{return Long.valueOf(arg);}catch(NumberFormatException e){return new java.math.BigInteger(arg);}
            case 'T': return Boolean.TRUE;
            case 'F': return Boolean.FALSE;
            case 'N': return JSONObject.NULL;
            default: throw new IOException("bad tree");
        }
    }
    static void must(boolean test,String name){if(!test)throw new AssertionError(name);}
    public static void main(String[] args)throws Exception{
        int accepted=0,rejected=0;
        for(String file:args)try(BufferedReader r=Files.newBufferedReader(Path.of(file))){
            String name=r.readLine();int suite=Integer.parseInt(r.readLine());long wall=Long.parseLong(r.readLine());
            String profile=r.readLine();boolean expected=Boolean.parseBoolean(r.readLine());
            JSONObject b=(JSONObject)readTree(r);boolean ok;
            String result="";
            try{result=prepareSummary(b,suite,profile,wall);ok=true;}
            catch(Exception e){ok=false;}
            must(ok==expected,name+" expected="+expected+" result="+result);
            if(ok)accepted++;else rejected++;
        }
        for(int i=0;i<=6;i++)must(!thermalLabel(i).contains("未知")&&!thermalLabel(i).contains("未提供"),"thermal "+i);
        must(thermalLabel(JSONObject.NULL).equals("未提供"),"unavailable thermal code");
        must(thermalLabel(17).contains("未知"),"unknown thermal code");
        for(int i=0;i<4;i++){
            boolean ok=(i&1)==0;lostForeground=(i&2)!=0;
            JSONObject report=new JSONObject().put("elapsed_wall_ms",10).put("thermal_status_start",5).put("thermal_status_end",6);
            busy=true;finishReport(report,ok,"TIMING");
            boolean valid=ok&&!lostForeground;
            must(!busy,"busy must clear");
            must(report.get("report_valid").equals(valid),"report_valid");
            must(report.get("interrupted_foreground").equals(lostForeground),"interrupted");
            must(report.has("elapsed_wall_ms")==valid,"only valid elapsed");
            if(ok&&!valid)must(!summary.contains("TIMING"),"interrupted timings presented");
            if(valid)must(summary.contains("TIMING"),"thermal code should be telemetry rather than claimed energy measure");
        }
        System.out.println("PASS actual validation methods: "+accepted+" accepted / "+rejected+" rejected object trees; thermal and interruption finalization contracts pass");
    }
'''
def tree(o):
    if isinstance(o,dict):return "D"+str(len(o))+"\n"+"".join(tree(k)+tree(v) for k,v in o.items())
    if isinstance(o,list):return "A"+str(len(o))+"\n"+"".join(tree(x) for x in o)
    if isinstance(o,str):return "S"+base64.b64encode(o.encode()).decode()+"\n"
    if o is True:return "T\n"
    if o is False:return "F\n"
    if o is None:return "N\n"
    if type(o)==int:return "I"+str(o)+"\n"
    raise TypeError(o)
def use_method(s,start,end):
    a=s.index(start); b=s.index(end,a)
    return s[a:b]
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("repo",type=Path)
    p.add_argument("--src",type=Path,default=Path(__file__).resolve().parents[1]/"android/src/io/opencore/rendererbench/MainActivity.java")
    p.add_argument("--reports",type=Path,help="real host CLI reports; falls back to historical fixtures")
    a=p.parse_args();refs=q.references(a.repo);pad,sides=refs
    src=a.src.read_text()
    part1=use_method(src,"    private static String thermalLabel(","    private static void measure(")
    part2=use_method(src,"    private static void finishReport(","    // Pinned fixture contracts")
    part3=src[src.index("    // Pinned fixture contracts"):].rstrip()
    source="import java.util.*; import java.io.*; import java.nio.file.*; import java.nio.charset.*;\n"+ADAPTER+"\npublic class UiTest {\n"+RUNNER+part1+part2+part3
    with tempfile.TemporaryDirectory() as d:
        root=Path(d);path=root/"UiTest.java";path.write_text(source)
        subprocess.run(["java","-m","jdk.compiler/com.sun.tools.javac.Main","-encoding","UTF-8","-d",str(root),str(path)],check=True)
        files=[]
        def emit(obj,suite,profile,wall,valid,tag):
            name=f"{suite}-{profile}-{tag}-{len(files)}"; f=root/name
            f.write_text(f"{name}\n{suite}\n{wall}\n{profile}\n{str(valid).lower()}\n"+tree(obj))
            files.append(str(f))
        for si,suite in enumerate(["padding","sides"]):
            for p in ["quick","full"]:
                actual=a.reports/f"{suite}-{p}-0.json" if a.reports else None
                if actual and actual.exists():obj=q.loads(actual.read_bytes())
                elif suite=="padding":
                    if p=="full":continue
                    obj=copy.deepcopy(pad)
                else:obj=dict(schema_version=1,status="ok",kind="standalone_sides_cpu",target_arch="x86_64",target_os="linux",profile=p,clock="thread_cpu_ns",oracle=q.SIDES_ORACLE,csv=sides[p],upstream=q.PIN,harness_sha256=q.HARNESS,elapsed_wall_ms=sum(int(r[k]) for r in q.parse_rows(sides[p]).values() for k in q.TIMES)//1_000_000+10)
                # Transform only OS/ABI for a synthetic Android-shaped fixture and maintain realistic serial wall bound.
                q.validate(obj,suite,p,"host",refs)
                obj.update(target_arch="aarch64",target_os="android")
                if suite=="padding":wall=obj["elapsed_wall_ms"]+10
                else:
                    wall=obj["elapsed_wall_ms"]+10
                emit(obj,si,p,wall,True,"known-good")
                for n,bad in enumerate(q.corrupt(obj,suite)):emit(bad,si,p,wall,False,f"corrupt-{n}")
                emit(obj,si,p,0,False,"bad-wall")
                emit(obj,si+2,p,wall,False,"unknown-suite")
                emit(obj,si,p+"-invalid",wall,False,"unknown-profile")
                emit(obj,1-si,p,wall,False,"wrong-suite")
                emit(dict(obj,unknown=True),si,p,wall,False,"extra-field")
                wrong="full" if p=="quick" else "quick";emit(obj,si,wrong,wall,False,"wrong-profile")
        subprocess.run(["java","-cp",str(root),"UiTest",*files],check=True)
if __name__=="__main__":main()
