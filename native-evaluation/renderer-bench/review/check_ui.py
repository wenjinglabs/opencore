"""Run the actual UI's pure summary validation against host reference structures.
Small JSONObject/JSONArray-like harness only for logic, not Android UI execution.
Target markers deliberately changed in fixture; no device claim.
"""
from pathlib import Path
import json, csv, subprocess, copy, os
app=Path(__file__).resolve().parents[1]
src=app/'android/src/io/opencore/rendererbench/MainActivity.java'
ref=app.parent/'experiments'
adapter=src.read_text().split('// Pinned fixture contracts')[1].split('\n',1)[1]
adapter=adapter[:adapter.rfind('}')]
stub=r'''
import java.util.*;
public class ReviewValidation {
 static class JSONObject {
   final Map<String,Object> values=new LinkedHashMap<>();
   int length(){return values.size();}
   boolean has(String k){return values.containsKey(k);}
   Object get(String k){if(!has(k))throw new IllegalArgumentException(k);return values.get(k);}
   JSONObject getJSONObject(String k){return (JSONObject)get(k);}
   JSONArray getJSONArray(String k){return (JSONArray)get(k);}
   String getString(String k){Object o=get(k);if(o instanceof String)return (String)o;return String.valueOf(o);}
 }
 static class JSONArray {
   final List<Object> v=new ArrayList<>();
   int length(){return v.size();}
   JSONObject getJSONObject(int n){return (JSONObject)v.get(n);}
 }
 static JSONObject obj(Object... v){JSONObject o=new JSONObject();for(int i=0;i<v.length;i+=2)o.values.put((String)v[i],v[i+1]);return o;}
 static JSONArray arr(Object... v){JSONArray a=new JSONArray();a.v.addAll(Arrays.asList(v));return a;}
'''
def expr(x):
    if isinstance(x, dict):return 'obj('+','.join(j for k,v in x.items() for j in (expr(k),expr(v)))+')'
    if isinstance(x,list):return 'arr('+','.join(map(expr,x))+')'
    if type(x)==str:return json.dumps(x,ensure_ascii=False)
    if type(x)==bool:return 'true' if x else 'false'
    if type(x)==int:return str(x)+'L'
    if x is None:return 'null'
    raise TypeError(type(x))
p=json.loads((ref/'mesher-device/padding/host-quick.json').read_text())
p.update(target_arch='aarch64',target_os='android')
base_s=dict(schema_version=1,status='ok',kind='standalone_sides_cpu',target_arch='aarch64',target_os='android',clock='thread_cpu_ns',upstream='97dd36553a67cbd7af3038603464f7725b9efaa0',harness_sha256='c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf',oracle=dict(mask_triples=2315264,view_and_every_triples=98304,mixed_fixture_triples=14000))
def side(profile,file):
    text=file.read_text()
    t=sum(sum(int(r[k]) for k in ('a_thread_ns','b_thread_ns','c_thread_ns')) for r in csv.DictReader(text.splitlines()))
    return dict(base_s,profile=profile,csv=text,elapsed_wall_ms=t//1_000_000+1)
s=side('quick',ref/'mesher-device/sides-android/host-quick.csv')
f=side('full',ref/'mesher-followup/sides/host.csv')
fixtures=[(p,0,'quick'),(s,1,'quick'),(f,1,'full')]
# actual full padding host output if available, preserving real deterministic structure
candidate=app/'verification/pad-full.json'
if candidate.is_file():
    q=json.loads(candidate.read_text());q.update(target_arch='aarch64',target_os='android')
    fixtures.append((q,0,'full'))
methods=[];tests=[]
def add(payload,suite,profile,expect,wall=None):
    i=len(methods)
    methods.append('static JSONObject fixture'+str(i)+'(){return '+expr(payload)+';}')
    w=(payload.get('elapsed_wall_ms',1)+2) if wall is None else wall
    label=json.dumps(profile)
    if expect:
        tests.append(f'prepareSummary(fixture{i}(),{suite},{label},{w}L); good++;')
    else:
        tests.append(f'try{{prepareSummary(fixture{i}(),{suite},{label},{w}L);throw new AssertionError("bad fixture accepted {i}");}}catch(Exception expected){{bad++;}}')
for payload,suite,profile in fixtures:
    add(payload,suite,profile,True)
    for patch in [
        lambda r:r.update(upstream='0'*40),
        lambda r:r.update(status='error'),
        lambda r:r.update(clock='wall_ns'),
        lambda r:r.update(extra='unexpected'),
        lambda r:r.update(target_arch='x86_64'),
        lambda r:r.update(profile='other'),
        lambda r:r.update(elapsed_wall_ms=0),
    ]:
        q=copy.deepcopy(payload);patch(q);add(q,suite,profile,False)
    add(payload,suite,profile,False,wall=0)
    if suite==0:
        for patch in [
            lambda r:r['results'][0].update(output_digest_hex='0'*16),
            lambda r:r['results'][0].update(oracle_ok=False),
            lambda r:r['results'][0]['samples'][0].update(a_ns=0),
            lambda r:r['results'][0]['samples'][0].update(order='BA'),
        ]:
            q=copy.deepcopy(payload);patch(q);add(q,suite,profile,False)
    else:
        for col,new in [(0,'oops'),(1,'9'),(2,'ABC' if payload['csv'].splitlines()[1].split(',')[2]!='ABC' else 'BAC'),(3,'99'),(4,'0'),(7,'0'*16),(8,'999'),(9,'0'*16)]:
            q=copy.deepcopy(payload);lines=q['csv'].splitlines();parts=lines[1].split(',');parts[col]=new;lines[1]=','.join(parts);q['csv']='\n'.join(lines)+'\n';add(q,suite,profile,False)
        q=copy.deepcopy(payload);q['csv']='\n'.join(q['csv'].splitlines()[:-1]);add(q,suite,profile,False)
# Avoid JVM method-size limit by each fixture in its own method.
dest=Path(__file__).resolve().parent/'ReviewValidation.java'
dest.write_text(stub+adapter+'\n'+'\n'.join(methods)+'\n public static void main(String[] args)throws Exception {int good=0,bad=0;'+'\n'.join(tests)+'System.out.println("UI validation good="+good+" bad="+bad);}}')
subprocess.run([os.environ.get('JAVAC','javac'),'-encoding','UTF-8',str(dest)],check=True)
subprocess.run(['java','-cp',str(dest.parent),'ReviewValidation'],check=True)
