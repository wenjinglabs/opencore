#!/usr/bin/env python3
"""Host fixture for the real summary method. No phone, timers or Android UI simulated.
Only the narrow org.json getters are test doubles; the shipping Activity compiles against API 35.
Run with python3 summary_contract.py and a local Java 21 source-file launcher.
"""
from pathlib import Path
import subprocess
import tempfile

src = Path(__file__).resolve().parents[1] / "src/com/wenjinglabs/opencorebench/adaptive/MainActivity.java"
body = src.read_text(encoding="utf-8")
summary = body[body.index("    private static String prepareSummary("):body.index("    private static void finishReport(")]
fixture = r"""
import java.util.*;
public class ContractFixture {
    static class JSONObject extends HashMap<String,Object> {
        String getString(String k){return (String)Objects.requireNonNull(get(k));}
        int getInt(String k){return (Integer)Objects.requireNonNull(get(k));}
        JSONArray getJSONArray(String k){return (JSONArray)Objects.requireNonNull(get(k));}
    }
    static class JSONArray extends ArrayList<JSONObject> {
        int length(){return size();}
        JSONObject getJSONObject(int i){return get(i);}
    }
    static final String[] ids={"topk_shuffled","topk_descending","topk_ascending","topk_late_break","topk_runs",
        "topk_early_break","topk_small_random","topk_wide_shuffled","topk_wide_descending"};
    static JSONObject fixture(String profile) {
        JSONObject root=new JSONObject();root.put("schema_version",2);root.put("profile",profile);root.put("clock","thread_cpu_ns");root.put("case_mask",511);root.put("operation_multiplier",1);
        JSONArray cases=new JSONArray();root.put("results",cases);
        for(int i0=0;i0<ids.length;i0++) {
            String id = ids[i0];
            JSONObject c=new JSONObject();cases.add(c);c.put("id",id);c.put("oracle_ok",true);
            c.put("operations",12*(profile.equals("full")?2:1));c.put("input_size",i0==6?256:8192);
            c.put("room",i0==6?32:64);c.put("key_size_bytes",i0>=7?48:24);c.put("output_digest_hex","1234567890abcdef");
            for(String arm:new String[]{"a","b","c"}) c.put(arm+"_scratch_capacity_bytes",arm.equals("a")?8192:48);
            JSONArray samples=new JSONArray();c.put("samples",samples);
            for(int i=0;i<(profile.equals("full")?2:1);i++) for(String perm:new String[]{"BCA","CAB","ACB","CBA","ABC","BAC"}) {
                JSONObject s=new JSONObject();samples.add(s);s.put("order",perm);s.put("a_ns",3000000L);s.put("b_ns",1000000L);s.put("c_ns",2000000L);
            }
        }
        return root;
    }
    interface Break {void apply(JSONObject root,JSONArray cases,JSONObject c,JSONArray samples,JSONObject s);}
    static int n=0;
    static void rejects(String label,Break mutation) throws Exception {
        JSONObject r=fixture("quick");JSONArray rr=r.getJSONArray("results");JSONObject c=rr.get(0);
        JSONArray a=c.getJSONArray("samples");mutation.apply(r,rr,c,a,a.get(0));
        try {prepareSummary(r,"quick",511,1);throw new AssertionError("accepted "+label);}
        catch (Exception expected) {n++;}
    }
    public static void main(String[] args) throws Exception {
        for(String p:new String[]{"quick","full"}) {
            String txt=prepareSummary(fixture(p),p,511,1);
            if(!txt.contains("A 3.000 ms  /  B 1.000 ms  /  C 2.000 ms")
                || !txt.contains(p.equals("quick")?"6 组":"12 组") || !txt.contains("8.00 / 0.05 / 0.05 KiB")) throw new AssertionError(txt);
        }
        JSONObject partial = fixture("full");
        partial.put("case_mask",257);
        partial.put("operation_multiplier",4);
        JSONArray selected = partial.getJSONArray("results");
        selected.removeIf(c -> !c.getString("id").equals("topk_shuffled") && !c.getString("id").equals("topk_wide_descending"));
        for(JSONObject c:selected) c.put("operations",96);
        String partialSummary=prepareSummary(partial,"full",257,4);
        if(!partialSummary.contains("引擎宽度条目：降序") || partialSummary.contains("小批量乱序")) throw new AssertionError(partialSummary);
        rejects("wrong mask",(r,rr,c,a,s)->r.put("case_mask",31));
        rejects("wrong multiplier",(r,rr,c,a,s)->r.put("operation_multiplier",2));
        rejects("wrong operations",(r,rr,c,a,s)->c.put("operations",48));
        rejects("wrong size",(r,rr,c,a,s)->c.put("input_size",1024));
        rejects("wrong width",(r,rr,c,a,s)->c.put("key_size_bytes",48));
        rejects("wrong room",(r,rr,c,a,s)->c.put("room",32));
        rejects("bad digest",(r,rr,c,a,s)->c.put("output_digest_hex","garbage"));
        rejects("wrong schema",(r,rr,c,a,s)->r.put("schema_version",1));
        rejects("wrong profile",(r,rr,c,a,s)->r.put("profile","full"));
        rejects("wrong clock",(r,rr,c,a,s)->r.put("clock","wall_ns"));
        rejects("missing scenario",(r,rr,c,a,s)->rr.remove(0));
        rejects("unknown scenario",(r,rr,c,a,s)->c.put("id","new"));
        rejects("duplicate scenario",(r,rr,c,a,s)->rr.set(1,c));
        rejects("oracle flags mismatch",(r,rr,c,a,s)->c.put("oracle_ok",false));
        rejects("missing sample",(r,rr,c,a,s)->a.remove(0));
        rejects("bad order",(r,rr,c,a,s)->s.put("order","ABD"));
        rejects("unbalanced order",(r,rr,c,a,s)->s.put("order",a.get(1).getString("order")));
        rejects("missing adaptive time",(r,rr,c,a,s)->s.remove("c_ns"));
        rejects("zero time",(r,rr,c,a,s)->s.put("c_ns",0L));
        rejects("negative time",(r,rr,c,a,s)->s.put("b_ns",-4L));
        rejects("numeric string time",(r,rr,c,a,s)->s.put("a_ns","16"));
        rejects("float time",(r,rr,c,a,s)->s.put("b_ns",1.0));
        rejects("invalid capacity",(r,rr,c,a,s)->c.put("c_scratch_capacity_bytes",-1L));
        System.out.println("PASS quick/full + partial config + "+n+" malformed bench inputs (host summary fixture; no Android UI execution)");
    }
"""
with tempfile.TemporaryDirectory() as d:
    target = Path(d) / "ContractFixture.java"
    target.write_text(fixture + summary + "}\n", encoding="utf-8")
    subprocess.run(["java", str(target)], check=True)
