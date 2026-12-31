#!/usr/bin/env python3
"""Strict original fixture result gate and actual native transaction input.
Never executes game material or publishes private raw logs/sections.
"""
import argparse,hashlib,json,os,re,stat,subprocess,sys
from pathlib import Path
from crafter_fixture import (CASES,FLOORS,ORIGIN,MIN,PACK,PACK_NAMES,ITEMS,CRAFTER,CHEST,CHEST_PROPS,AIR,STONE,props,source,crafter,chest,expected_before,expected_after,OFFICIAL_SHA1,PORT,PACK_PINS,read_entities)
from anvil_probe import Reader,read_region,parse_chunk
def need(v,msg):
    if not v:raise ValueError(msg)
def unique(pairs):
    d={}
    for k,v in pairs:need(k not in d,"duplicate JSON key");d[k]=v
    return d
def bounded_file(path,limit):
    # Read at most limit+1 from the actual opened regular file; no FIFO,
    # symlink or unbounded read allocation. Reject concurrent replacement/
    # resize of the open file identity. No source report ever modified.
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK|os.O_CLOEXEC)
    with os.fdopen(fd,"rb")as f:
        before=os.fstat(f.fileno())
        need(stat.S_ISREG(before.st_mode) and 0<before.st_size<=limit,"input size/regular file bound")
        raw=f.read(limit+1);after=os.fstat(f.fileno())
        stamp=lambda st:(st.st_dev,st.st_ino,st.st_size,st.st_mtime_ns,st.st_ctime_ns)
        need(0<len(raw)<=limit and len(raw)==before.st_size and stamp(before)==stamp(after),"input changed or exceeds bound")
    return raw
def read(path,limit=512*1024):
    raw=bounded_file(path,limit)
    doc=json.loads(raw,object_pairs_hook=unique,parse_constant=lambda v:(_ for _ in()).throw(ValueError("nonfinite")))
    need(type(doc)is dict,"expected object");return raw,doc
def eq(got,want):
    # Explicit exact typed structural equality incl bool vs integer.
    need(type(got)is type(want),"value type mismatch")
    if type(want)is dict:
        need(set(got)==set(want),"object keys mismatch")
        for k in want:eq(got[k],want[k])
    elif type(want)in(list,tuple):
        need(len(got)==len(want),"list length mismatch")
        for a,b in zip(got,want):eq(a,b)
    else:need(got==want,"value mismatch")
def integer(x):need(type(x)is int and 0<=x<2**31,"invalid bounded tick");return x
def exact_clock(s,t):
    for k in("game_time","game_time_before","game_time_after"):eq(s[k],t)
    for k in("controls_verified","contents_rechecked","no_item_entities"):eq(s[k],True)
def expected_machine(case,custom,phase,off=None):
    name,z,layout,output,count=case
    if phase=="initial":return {"input":[],"output":[],"triggered":False,"crafting":False}
    if phase=="inserted":return {"input":expected_before(case),"output":[],"triggered":False,"crafting":False}
    if phase=="on":
        crafted=custom and output is not None and off>=4
        active=custom and output is not None and 4<=off<=8
        v=expected_after(case,crafted)
        return {**v,"triggered":True,"crafting":active}
    return {**expected_after(case,custom),"triggered":False,"crafting":False}
def sample(s,t,custom,phase,off=None):
    exact_clock(s,t);eq(s["power_on"],phase=="on")
    eq(s["machines"],{case[0]:expected_machine(case,custom,phase,off)for case in CASES})
    # No claimed timing inference from command wall times.
def pack(r,custom):
    eq(r["reported_server_version"],"1.21.8");eq(r["ready"],True);eq(r["network_guard_verified"],True);eq(r["save_flush"],True);eq(r["exit_code"],0)
    eq(r["recipe_count"],1409 if custom else 1407)
    eq(r["enabled_packs"],{"count":2 if custom else 1,"custom_fixture_enabled":custom,"response":"[vanilla (built-in)], [file/"+PACK+" (world)]" if custom else "[vanilla (built-in)]"})
def verify_snapshot(work,r,custom,phase):
    v=r["saved_state"];name="crafter-private-"+phase+".json";eq(v["snapshot_file"],name)
    raw,doc=read(work/name);eq(hashlib.sha256(raw).hexdigest(),v["sha256"])
    for k,w in (("target_cells_verified",4096),("margin_block_cells_verified",110592),("block_entities_verified",8),("non_air",20),("live_saved_exact",True),("phase",phase)):eq(v[k],w)
    eq(v["inventories"],{c[0]:expected_after(c,custom)for c in CASES})
    eq(set(doc),{"schema_version","origin","dimensions","order","palette","states","properties_preserved","block_entities"})
    eq(doc["schema_version"],1);eq(doc["origin"],list(ORIGIN));eq(doc["dimensions"],[16]*3);eq(doc["order"],"x-fastest,z-next,y-last");eq(doc["properties_preserved"],True)
    pal=doc["palette"];indices=doc["states"];need(type(pal)is list and 1<=len(pal)<=4096 and type(indices)is list and len(indices)==4096,"invalid snapshot")
    for p in pal:need(type(p)is dict and set(p)=={"id","properties"} and type(p["id"])is str and type(p["properties"])is dict and all(type(k)is str and type(v)is str for k,v in p["properties"].items()),"bad palette data")
    want={p:{"id":STONE,"properties":{}}for p in FLOORS};ents=[]
    for c in CASES:
        _,z,*_=c;w=expected_after(c,custom);want[crafter(z)]={"id":CRAFTER,"properties":props()};want[chest(z)]={"id":CHEST,"properties":CHEST_PROPS}
        ents += [{"id":CRAFTER,"position":list(crafter(z)),"items":w["input"]},{"id":CHEST,"position":list(chest(z)),"items":w["output"]}]
    for i,j in enumerate(indices):
        need(type(j)is int and 0<=j<len(pal),"bad palette index")
        p=(i%16,192+i//256,(i//16)%16)
        eq(pal[j],want.get(p,{"id":AIR,"properties":{}}))
    eq(doc["block_entities"],ents)
    return {"phase":phase,"target_cells":4096,"margin_cells_runner_audited":110592,"block_entities":8,"snapshot_sha256":v["sha256"],"recipe_count":r["recipe_count"]}
def verify_final_raw(work,custom):
    region=work/"smoke-world"/"region";wanted={p:(STONE,{})for p in FLOORS}
    for c in CASES:
        wanted[crafter(c[1])]=(CRAFTER,props());wanted[chest(c[1])]=(CHEST,CHEST_PROPS)
    cells=0;entities={};extra=0
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz)
            for sy,b in parse_chunk(raw,cx,cz).items():
                if not 11<=sy<=13:continue
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)]
                    eq((v["id"],v["properties"]),wanted.get(p,(AIR,{})));cells+=1
            got=read_entities(raw,cx,cz);need(not(set(got)&set(entities)),"dup raw BE");entities.update(got)
            if cx==cz==0:
                q=Reader(raw);eq(q.u8(),10);q.string();seen=False
                for tag,k in q.compound(1):
                    if k!=b"block_entities":q.skip(tag,2);continue
                    need(not seen,"duplicate raw BE list");seen=True;eq(tag,9);eq(q.u8(),10);n=q.length();need(n<=4096,"BE count bound")
                    for _ in range(n):
                        fields={};loc={}
                        for t,k in q.compound(3):
                            need(k not in fields and k not in loc,"duplicate extra BE field")
                            if k in (b"x",b"y",b"z"):eq(t,3);loc[k]=q.i32()
                            else:
                                a=q.pos;q.skip(t,4);fields[k]=(t,bytes(q.data[a:q.pos]))
                        need(set(loc)=={b"x",b"y",b"z"},"raw BE coordinate missing")
                        pos=tuple(loc[k]for k in(b"x",b"y",b"z"))
                        if pos not in wanted:continue
                        need(pos in {crafter(c[1])for c in CASES}|{chest(c[1])for c in CASES},"unexpected raw block entity on support")
                        eq(fields[b"components"],(10,b"\x00"))
                        if pos[0]==8:
                            eq(fields[b"disabled_slots"],(11,b"\x00"*4));eq(fields[b"triggered"],(3,b"\x00"*4));eq(fields[b"crafting_ticks_remaining"],(3,b"\x00"*4));extra+=1
                need(seen and q.pos==len(q.data),"raw BE parse incomplete")
    eq(cells,110592);eq(len(entities),8);eq(extra,4)
    for c in CASES:
        name,z,*_=c;w=expected_after(c,custom);eq(entities[crafter(z)]["items"],w["input"]);eq(entities[chest(z)]["items"],w["output"])
    return {"margin_cells_rechecked":cells,"block_entities_rechecked":len(entities),"crafter_disabled_slots_empty_and_idle_int_counters":extra,"scope":"latest closed world only; no claim of mid-craft counter persistence"}
def verify(report,work,custom):
    raw,d=read(report)
    eq(d["schema_version"],1);eq(d["status"],"pass");eq(d["fixture"],"authored-crafter-pulse");eq(d["mode"],"custom" if custom else "no-pack");eq(d["scope"],"dedicated_server_no_players_no_rendering");eq(d["isolated_network"],True)
    eq(d["jar"]["version"],"1.21.8");eq(d["jar"]["sha1"],OFFICIAL_SHA1);eq(d["jar"]["size_bytes"],57555044);need(re.fullmatch(r"[0-9a-f]{64}",d["jar"]["sha256"]) is not None,"bad sha256")
    eq(d["settings"],{"server-ip":"127.0.0.1","server-port":"0","online-mode":"true","enable-rcon":"false","enable-query":"false","enable-status":"false","white-list":"true","enforce-whitelist":"true"})
    eq(d["recipe_fixture"],{"custom":custom,"authored_recipe_sha256":dict(PACK_PINS)if custom else {}})
    for n in PACK_NAMES:eq(hashlib.sha256(bounded_file(PORT/"fixtures"/n,65536)).hexdigest(),PACK_PINS[n])
    datapacks=work/"smoke-world"/"datapacks";need(datapacks.is_dir() and not datapacks.is_symlink(),"missing actual datapack directory")
    files=[]
    for f in datapacks.rglob("*"):
        need(not f.is_symlink(),"unexpected datapack symlink")
        if f.is_file():files.append(f.relative_to(datapacks).as_posix())
    wanted=[PACK+"/pack.mcmeta"]+[PACK+"/data/opencore/recipe/"+n for n in PACK_NAMES]if custom else []
    eq(sorted(files),sorted(wanted))
    if custom:
        for n in PACK_NAMES:
            f=datapacks/PACK/"data/opencore/recipe"/n;eq(hashlib.sha256(bounded_file(f,65536)).hexdigest(),PACK_PINS[n])
        _,meta=read(datapacks/PACK/"pack.mcmeta",65536);eq(meta,{"pack":{"pack_format":81,"description":"OpenCore original exact recipe fixture"}})
    eq(d["geometry"],{"origin":list(ORIGIN),"margin_origin":list(MIN),"margin_dimensions":[48]*3,"orientation":"east_up","hold_ticks":14,"input_stack_count":2,"cases":[{"name":c[0],"z":c[1],"slots":expected_before(c),"custom_result":expected_after(c,True)}for c in CASES]})
    eq([r["phase"]for r in d["runs"]],["temporal","restart"] if custom else ["temporal"]);r=d["runs"][0];pack(r,custom)
    t=r["timeline"];start=integer(t["freeze"]["stable_game_time"])
    sample(t["initial"],start,custom,"initial")
    i=t["insertion"];eq(i["ordered_barrier_verified"],True);eq(i["game_time_before"],start);eq(i["game_time_after"],start)
    eq(i["commands"],[f"item replace block 8 201 {c[1]} container.{s['slot']} with {s['id']} 2"for c in CASES for s in expected_before(c)])
    sample(t["inserted"],start,custom,"inserted")
    for name,when,on in (("source_on",start,True),("source_off",start+14,False)):
        e=t[name];eq(e["source_on"],on);eq(e["game_time_before"],when);eq(e["game_time_after"],when);eq(e["setblock_ack_count"],4)
    eq(len(t["samples"]),15)
    for j,s in enumerate(t["samples"]):
        eq(s["offset_ticks"],j);sample(s,start+j,custom,"on",j)
        if j:
            eq(s["step"],{"request":"tick step 1t","response":"Stepping 1 tick(s)","before_game_time":start+j-1,"after_game_time":start+j,"stable_game_time":start+j})
        else:need("step"not in s,"offset zero unexpectedly stepped")
    eq(t["first_transfer_offsets_ticks"],{c[0]:4 if custom and c[3] is not None else None for c in CASES})
    sample(t["off_sample"],start+14,custom,"off")
    final_tick=integer(t["final_freeze"]["stable_game_time"]);need(final_tick>=start+14+20,"settled clock not advanced");sample(t["final"],final_tick,custom,"final")
    stages=[verify_snapshot(work,r,custom,"temporal")]
    if custom:
        r=d["runs"][1];pack(r,custom);rt=integer(r["freeze"]["stable_game_time"]);sample(r["restart"],rt,True,"restart");stages.append(verify_snapshot(work,r,True,"restart"))
    return d,{"mode":d["mode"],"actual_datapack_files_verified":len(files),"jar_sha1":d["jar"]["sha1"],"jar_sha256":d["jar"]["sha256"],"recipe_fixture":d["recipe_fixture"],"first_transfer_offsets":t["first_transfer_offsets_ticks"],"temporal_frozen_samples":19,"restart_frozen_samples":1 if custom else 0,"exact_frozen_steps":14,
      "trace":[{"offset":s["offset_ticks"],"machines":s["machines"]}for s in t["samples"]],
      "inserted":t["inserted"]["machines"],"final":t["final"]["machines"],"closed_stages":stages,
      "final_raw_independent":verify_final_raw(work,custom),"snapshot_target_cells":sum(x["target_cells"]for x in stages),"closed_margin_cells_runner_audited":sum(x["margin_cells_runner_audited"]for x in stages)}
def project(stacks,n):
    codes={v:i for i,v in enumerate([ITEMS[k]for k in("paper","stick","flint","string","copper_ingot","redstone")])}
    slots=["-"]*n
    for s in stacks:slots[s["slot"]]=f"{codes[s['id']]}:{s['count']}"
    return ",".join(slots)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--custom-report",type=Path,required=True);p.add_argument("--custom-work",type=Path,required=True);p.add_argument("--baseline-report",type=Path,required=True);p.add_argument("--baseline-work",type=Path,required=True);p.add_argument("--native",type=Path,required=True)
    a=p.parse_args();custom,c=verify(a.custom_report,a.custom_work,True);baseline,b=verify(a.baseline_report,a.baseline_work,False)
    eq(c["jar_sha256"],b["jar_sha256"])
    # Use actual observed slot data, not expected native output. Python
    # gate has independently confirmed all 19 frozen temporal observations.
    lines=[]
    for case in CASES:
        name=case[0];lines.append("\t".join([name,project(c["inserted"][name]["input"],9),project(c["final"][name]["input"],9),project(c["final"][name]["output"],27)]))
    out=subprocess.run([str(a.native.resolve(strict=True)),str(PORT/"fixtures/pack.nmod"),str(PORT/"results/candidate.nrecipe")],input="\n".join(lines)+"\n",text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=True,timeout=20)
    need(out.stdout.endswith("PASS actual registry 8 scan/index transaction paths, 6 exact commits and 2 atomic NoRecipe refusals; 4 observed slot projections, no native Crafter scheduler claim\n"),"native verification incomplete")
    need(len(out.stdout)<=4096,"native output too large")
    result={"schema_version":1,"status":"actual_reference_exact","scope":"original authored narrow Crafter pulse; one craft per valid case; no general machine or GUI compatibility","server_version":"1.21.8","same_pinned_server":True,
        "custom":c,"no_pack":b,"native_fixture_stdout":out.stdout.splitlines(),
        "verified_closed_target_cells":c["snapshot_target_cells"]+b["snapshot_target_cells"],"runner_verified_closed_margin_cells":c["closed_margin_cells_runner_audited"]+b["closed_margin_cells_runner_audited"],
        "modeled_native_aggregate_commits":6,"modeled_native_atomic_refusals":2,"native_scheduler_claim":False}
    print(json.dumps(result,indent=2,sort_keys=True,allow_nan=False))
if __name__=="__main__":main()
