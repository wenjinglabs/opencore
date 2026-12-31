#!/usr/bin/env python3
"""Pinned official local server: original authored recipe Crafter snapshots.
No client/player/assets, native code execution, or external network.
"""
import argparse,hashlib,json,os,re,shutil,stat,subprocess,sys,time
from pathlib import Path
HERE=Path(__file__).resolve().parent;PORT=HERE.parent;MC=PORT.parent/"mc-headless";REPO=PORT.parent.parent
sys.path.insert(0,str(MC))
from mc_server import INFO,OFFICIAL_SHA1,Failure,Console,bounded_int,marker,state_predicate
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need,freeze,stable_time,one_tick,query_time,UNFREEZE,DOC_URL
from comparator_inventory_fixture import choice
from hopper_timing_fixture import FILL_ACK,set_block,ascii_string
from normal_world_workload import namespace_guard,ISOLATION
from anvil_probe import ProbeError,Reader,require,read_region,parse_chunk,export_section,id_ok

AIR="minecraft:air";STONE="minecraft:stone";POWER="minecraft:redstone_block"
CRAFTER="minecraft:crafter";CHEST="minecraft:chest"
ITEMS={k:"minecraft:"+k for k in ("paper","stick","flint","string","copper_ingot","redstone")}
LIMITS={v:64 for v in ITEMS.values()}
MIN=(-16,176,-16);MAX=(31,223,31);ORIGIN=(0,192,0)
# Four isolated rows; positive placements include shifted horizontal mirror.
CASES=(
 ("normal",2,((0,"paper"),(1,"stick"),(4,"paper")),"flint",2),
 ("mirror_shift",5,((4,"stick"),(5,"paper"),(7,"paper")),"flint",2),
 ("missing",8,((0,"paper"),(1,"stick")),None,0),
 ("shapeless",11,((0,"string"),(4,"copper_ingot"),(8,"string")),"redstone",1),
)
FLOORS=tuple((x,200,z)for _,z,_,_,_ in CASES for x in(7,8,9))
PACK="opencore_recipe_fixture"
PACK_NAMES=("bridge_shaped.json","bridge_shapeless.json")
PACK_PINS={"bridge_shaped.json":"042afb40312a9843bf218f82647121c613e90e627142d4004d57dc740cdd1695",
           "bridge_shapeless.json":"3957170da9a2d901adab23362cb99515849948fb1adfd80a540c8fe9b6681c0d"}
HOLD_TICKS=14
def source(z):return(7,201,z)
def crafter(z):return(8,201,z)
def chest(z):return(9,201,z)
def xyz(p):return " ".join(map(str,p))
def props(triggered=False,crafting=False):return {"orientation":"east_up","triggered":str(triggered).lower(),"crafting":str(crafting).lower()}
CHEST_PROPS={"facing":"north","type":"single","waterlogged":"false"}
def state(ident,p):return ident+"["+",".join(k+"="+v for k,v in sorted(p.items()))+"]"
def stack(i,name,count):return {"slot":i,"id":ITEMS[name],"count":count}
def expected_before(case):return [stack(i,item,2)for i,item in case[2]]
def expected_after(case,custom):
    craft=custom and case[3] is not None
    return {"input":[stack(i,item,1 if craft else 2)for i,item in case[2]],
            "output":[stack(0,case[3],case[4])]if craft else []}

def parse_items(text,slots):
    need(type(text)is str and len(text)<=4096 and slots in(9,27),"Items SNBT bound")
    text=text.strip()
    if text=="[]":return []
    m=re.fullmatch(r'\[\s*(\{[^{}\[\]]+\}(?:\s*,\s*\{[^{}\[\]]+\}){0,26})\s*\]',text)
    need(m is not None,"unsupported Items list")
    out={}
    for st in re.findall(r'\{([^{}]+)\}',m[1]):
        vals={}
        for field in st.split(","):
            f=field.strip();s=re.fullmatch(r'Slot\s*:\s*(0|[1-9][0-9]?)b',f);c=re.fullmatch(r'count\s*:\s*([1-9][0-9]?)',f);i=re.fullmatch(r'id\s*:\s*"(minecraft:(?:paper|stick|flint|string|copper_ingot|redstone))"',f)
            if s:k,v="slot",int(s[1])
            elif c:k,v="count",int(c[1])
            elif i:k,v="id",i[1]
            else:raise Failure("unexpected typed plain item field")
            need(k not in vals,"duplicate plain item field");vals[k]=v
        need(set(vals)=={"slot","id","count"} and 0<=vals["slot"]<slots and vals["slot"]not in out and 1<=vals["count"]<=LIMITS[vals["id"]],"invalid item slot/count")
        out[vals["slot"]]=vals
    return [out[k]for k in sorted(out)]

def data(console,p,field,timeout):
    allowed={crafter(z) for _,z,_,_,_ in CASES}|{chest(z) for _,z,_,_,_ in CASES}
    need(p in allowed and field in("Items","disabled_slots"),"invalid fixture data query")
    console.send("data get block "+xyz(p)+" "+field)
    return console.wait(INFO+r'(?:The block at )?'+re.escape(", ".join(map(str,p)))+r' has the following block data: (.{1,4096}?)\s*$',timeout,"crafter_data_"+field)[1]

def read_all(console,timeout):
    return {name:{"input":parse_items(data(console,crafter(z),"Items",timeout),9),
                  "output":parse_items(data(console,chest(z),"Items",timeout),27)}
            for name,z,_,_,_ in CASES}

def controls(console,token,powered,timeout):
    wanted=[(p,STONE)for p in FLOORS]+[(source(z),POWER if powered else AIR)for _,z,_,_,_ in CASES]+[(chest(z),state(CHEST,CHEST_PROPS))for _,z,_,_,_ in CASES]
    wanted += [((x,202,z),AIR)for _,z,_,_,_ in CASES for x in (7,8,9)]
    console.send(state_predicate(wanted,token+"_CONTROLS"))
    console.wait(marker(token+"_CONTROLS"),timeout,"crafter_controls")
    # No ejected item entities anywhere near the fixture; output is verified
    # directly in the intended chest, not inferred from input disappearance.
    console.send("execute positioned 8 201 7 unless entity @e[type=minecraft:item,distance=..32] run say "+token+"_NO_ITEMS")
    console.wait(marker(token+"_NO_ITEMS"),timeout,"crafter_no_item_entities")
    got={}
    for name,z,_,_,_ in CASES:
        got[name]=choice(console,crafter(z),token+"_"+name.upper(),
            [(f"t{int(t)}c{int(c)}",state(CRAFTER,props(t,c)),{"triggered":t,"crafting":c})for t in(False,True)for c in(False,True)],timeout)
    return got

def observe(console,token,tick,powered,timeout):
    before=query_time(console,timeout);need(before==tick,"sample started outside frozen tick")
    states=controls(console,token,powered,timeout);a=read_all(console,timeout);b=read_all(console,timeout);after=query_time(console,timeout)
    need(a==b and before==after==tick,"contents/clock changed during frozen sample")
    return {"token":token,"game_time":tick,"game_time_before":before,"game_time_after":after,
            "power_on":powered,"controls_verified":True,"contents_rechecked":True,"no_item_entities":True,
            "machines":{name:{**a[name],**states[name]}for name in a}}

def setup(console,timeout):
    console.send("forceload add -16 -16 31 31")
    console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',timeout,"crafter_force_load")
    preload=sprint(console,40,timeout);fills=[]
    for y in range(176,224,8):
        console.send(f"fill -16 {y} -16 31 {y+7} 31 minecraft:air")
        m=console.wait(FILL_ACK,timeout,"crafter_clear_slab");n=0 if m[1] is None else int(m[1]);need(0<=n<=18432,"clear count bound");fills.append(n)
    for p in FLOORS:set_block(console,p,STONE,timeout)
    for _,z,_,_,_ in CASES:
        set_block(console,chest(z),state(CHEST,CHEST_PROPS),timeout)
        set_block(console,crafter(z),state(CRAFTER,props()),timeout)
    return {"preload":preload,"settle":sprint(console,40,timeout),"clear_changed_blocks_per_slab":fills}

def author_pack(work,custom):
    data_dir=work/"smoke-world"/"datapacks"
    data_dir.mkdir(parents=True,exist_ok=False)
    if custom:
        pack=data_dir/PACK;recipes=pack/"data"/"opencore"/"recipe";recipes.mkdir(parents=True)
        (pack/"pack.mcmeta").write_text(json.dumps({"pack":{"pack_format":81,"description":"OpenCore original exact recipe fixture"}},separators=(",",":"))+"\n")
        for n in PACK_NAMES:
            src=PORT/"fixtures"/n;need(src.is_file() and src.stat().st_size<=65536,"invalid authored fixture")
            raw=src.read_bytes();need(hashlib.sha256(raw).hexdigest()==PACK_PINS[n],"authored fixture pin mismatch");(recipes/n).write_bytes(raw)
    props_file=work/"server.properties"
    with props_file.open("a",encoding="utf8") as f:f.write("initial-enabled-packs=vanilla"+(",file/"+PACK if custom else "")+"\n")
    return {"custom":custom,"authored_recipe_sha256":dict(PACK_PINS)if custom else {}}

def pack_check(console,custom,timeout):
    console.send("datapack list enabled")
    text=console.wait(INFO+r'There (?:is|are) ([0-9]+) data pack\(s\) enabled: (.{1,1024}?)\s*$',timeout,"crafter_pack_list")
    count=int(text[1]);line=text[2]
    need(count==(2 if custom else 1)and "vanilla" in line and (("file/"+PACK in line)==custom),"actual enabled pack mismatch")
    return {"count":count,"custom_fixture_enabled":custom,"response":line}

def pulse(console,tick,on,timeout,token):
    need(stable_time(console,timeout,tick)==tick,"source command not frozen")
    for _,z,_,_,_ in CASES:set_block(console,source(z),POWER if on else AIR,timeout)
    after=query_time(console,timeout);need(after==tick,"source commands advanced time")
    return {"source_on":on,"game_time_before":tick,"game_time_after":after,"setblock_ack_count":len(CASES),"token":token}

def validate_sample_states(sample,custom,previous):
    for case in CASES:
        name=case[0];s=sample["machines"][name]
        before={"input":expected_before(case),"output":[]}
        after=expected_after(case,custom)
        projection={k:s[k]for k in ("input","output")}
        # Authored narrow fixture expects atomic whole-recipe item change.
        # No predicted tick offset; record observed first transfer.
        need(projection in(before,after),"unexpected actual inventory transition "+name)
        if previous[name]:need(projection==after,"post-craft inventory regressed "+name)
        if before!=after and projection==after:previous[name]=True

def timeline(console,timeout,r,custom):
    r["setup"]=setup(console,timeout);r["freeze"]=freeze(console,timeout);t=r["freeze"]["stable_game_time"]
    r["initial"]=observe(console,"CRAFT_INITIAL",t,False,timeout)
    for s in r["initial"]["machines"].values():need(s=={"input":[],"output":[],"triggered":False,"crafting":False},"fresh machine not empty/idle")
    cmds=[]
    for case in CASES:
        for i,item in case[2]:
            cmd=f"item replace block {xyz(crafter(case[1]))} container.{i} with {ITEMS[item]} 2"
            console.send(cmd);cmds.append(cmd)
    console.send("say CRAFT_INSERT_BARRIER");console.wait(marker("CRAFT_INSERT_BARRIER"),timeout,"crafter_insert")
    r["insertion"]={"commands":cmds,"ordered_barrier_verified":True,"game_time_before":t,"game_time_after":query_time(console,timeout)}
    r["inserted"]=observe(console,"CRAFT_INSERTED",t,False,timeout)
    for case in CASES:need(r["inserted"]["machines"][case[0]]=={"input":expected_before(case),"output":[],"triggered":False,"crafting":False},"frozen insert did not establish exact slots")
    r["source_on"]=pulse(console,t,True,timeout,"CRAFT_ON")
    samples=[];r["samples"]=samples;changes={c[0]:None for c in CASES};seen={k:False for k in changes}
    for off in range(HOLD_TICKS+1):
        step=None
        if off:step=one_tick(console,t,timeout);t=step["after_game_time"]
        s=observe(console,f"CRAFT_ON_{off}",t,True,timeout);s["offset_ticks"]=off
        if step:s["step"]=step
        samples.append(s);old=dict(seen);validate_sample_states(s,custom,seen)
        for k,v in seen.items():
            if v and not old[k]:changes[k]=off
    r["first_transfer_offsets_ticks"]=changes
    for case in CASES:
        want=expected_after(case,custom);name=case[0]
        need({k:samples[-1]["machines"][name][k]for k in ("input","output")}==want,"hold did not produce expected one-shot result "+name)
        need(samples[-1]["machines"][name]["crafting"] is False,"craft indicator did not settle")
    r["source_off"]=pulse(console,t,False,timeout,"CRAFT_OFF")
    r["off_sample"]=observe(console,"CRAFT_AFTER_OFF",t,False,timeout)
    for case in CASES:need({k:r["off_sample"]["machines"][case[0]][k]for k in ("input","output")}==expected_after(case,custom),"power removal changed result")
    # Allow ordinary time after source removal, then require exactly settled
    # source absent, all state flags false and exact typed item identities.
    console.send("tick unfreeze");r["unfreeze_response"]=console.wait(UNFREEZE,timeout,"crafter_unfreeze")["message"]
    r["post_settle"]=sprint(console,20,timeout);r["final_freeze"]=freeze(console,timeout)
    final=observe(console,"CRAFT_FINAL",r["final_freeze"]["stable_game_time"],False,timeout);verify_final(final,custom);r["final"]=final
    return final

def verify_final(final,custom):
    for case in CASES:
        expected={**expected_after(case,custom),"triggered":False,"crafting":False}
        need(final["machines"][case[0]]==expected,"final/restart exact item/block flags differ")

def saved_items(raw,tag,slots):
    require(tag==9,"bad saved Items tag");r=Reader(raw);typ=r.u8();n=r.length()
    require((typ==0 and n==0)or typ==10,"bad saved Items list type");require(n<=slots,"too many saved stacks");out={}
    for _ in range(n):
        fields={}
        for t,k in r.compound(2):
            require(k not in fields,"duplicate saved stack field")
            if k==b"Slot":require(t==1,"bad saved Slot tag");v=r.i8()
            elif k==b"count":require(t==3,"bad saved count tag");v=r.i32()
            elif k==b"id":require(t==8,"bad saved item id tag");v=ascii_string(r)
            else:raise ProbeError("unknown_saved_item_field")
            fields[k]=v
        require(set(fields)=={b"Slot",b"count",b"id"}and 0<=fields[b"Slot"]<slots and fields[b"Slot"]not in out and fields[b"id"]in LIMITS and 1<=fields[b"count"]<=LIMITS[fields[b"id"]],"bad saved item slot/id/count")
        i=fields[b"Slot"];out[i]={"slot":i,"id":fields[b"id"],"count":fields[b"count"]}
    require(r.pos==len(r.data),"trailing saved Items");return [out[k]for k in sorted(out)]

def read_entities(data,cx,cz):
    r=Reader(data);require(r.u8()==10,"invalid NBT root");r.string();coords={};version=None;status=None;seen=False;got={}
    expected={crafter(z):CRAFTER for _,z,_,_,_ in CASES}|{chest(z):CHEST for _,z,_,_,_ in CASES}
    for tag,k in r.compound(1):
        if k in (b"xPos",b"zPos"):require(tag==3 and k not in coords,"bad BE chunk coord");coords[k]=r.i32()
        elif k==b"DataVersion":require(tag==3 and version is None,"bad BE data version");version=r.i32()
        elif k==b"Status":require(tag==8 and status is None,"bad BE status");status=ascii_string(r)
        elif k==b"block_entities":
            require(tag==9 and not seen,"bad BE list tag");seen=True;it=r.u8();n=r.length();require((it==0 and n==0)or it==10,"bad BE list type");require(n<=4096,"too many BEs")
            for _ in range(n):
                vals={};keys=set();payload={}
                for t,key in r.compound(3):
                    require(key not in keys,"duplicate BE field");keys.add(key)
                    if key in(b"x",b"y",b"z"):require(t==3,"bad BE pos tag");vals[key]=r.i32()
                    elif key==b"id":require(t==8,"bad BE id tag");vals[key]=ascii_string(r)
                    else:
                        a=r.pos;r.skip(t,4)
                        if key==b"Items":payload[key]=(t,a,r.pos)
                require(all(k in vals for k in(b"x",b"y",b"z",b"id")),"missing BE identity")
                p=tuple(vals[k]for k in(b"x",b"y",b"z"));ident=vals[b"id"];require(id_ok(ident)and p[0]//16==cx and p[2]//16==cz,"invalid BE identity")
                if not all(lo<=v<=hi for lo,v,hi in zip(MIN,p,MAX)):continue
                require(p in expected and p not in got and ident==expected[p] and b"LootTable"not in keys and b"LootTableSeed"not in keys and b"Items"in payload,"unknown/loot/missing Items BE")
                t,a,b=payload[b"Items"];got[p]={"id":ident,"position":list(p),"items":saved_items(r.data[a:b],t,9 if ident==CRAFTER else 27)}
        else:r.skip(tag,2)
    require(r.pos==len(r.data)and coords=={b"xPos":cx,b"zPos":cz}and version==4440 and status=="minecraft:full"and seen,"bad pinned full chunk BE metadata")
    return got

def audit_saved(work,phase,custom,final):
    region=work/"smoke-world"/"region";expected={p:(STONE,{})for p in FLOORS}
    for _,z,_,_,_ in CASES:expected[crafter(z)]=(CRAFTER,props());expected[chest(z)]=(CHEST,CHEST_PROPS)
    cells=0;be={}
    for cz in range(-1,2):
        for cx in range(-1,2):
            raw=read_region(region/f"r.{cx//32}.{cz//32}.mca",cx,cz);parts=parse_chunk(raw,cx,cz);got=read_entities(raw,cx,cz);need(not(set(got)&set(be)),"duplicate margin BE");be.update(got)
            for sy in range(11,14):
                b=parts.get(sy);need(b is not None,"missing margin section")
                for i in range(4096):
                    p=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16);v=b.entries[b.index_at(i)]
                    need((v["id"],v["properties"])==expected.get(p,(AIR,{})),"closed crafter margin mismatch "+str(p));cells+=1
    need(cells==110592 and len(be)==8 and len(expected)==20,"incomplete closed crafter margin")
    inventories={}
    for case in CASES:
        name,z,*_=case;want=expected_after(case,custom);actual={"input":be[crafter(z)]["items"],"output":be[chest(z)]["items"]}
        need(actual==want and actual=={k:final["machines"][name][k]for k in("input","output")},"closed inventory differs")
        inventories[name]=actual
    sec=export_section(region,ORIGIN)
    for i,j in enumerate(sec["states"]):
        p=(i%16,192+i//256,(i//16)%16);v=sec["palette"][j];need((v["id"],v["properties"])==expected.get(p,(AIR,{})),"closed target mismatch")
    sec["block_entities"]=[be[p]for case in CASES for p in (crafter(case[1]),chest(case[1]))];raw=json.dumps(sec,ensure_ascii=True,separators=(",",":")).encode()
    need(len(raw)<=512*1024,"private snapshot exceeds cap");path=work/("crafter-private-"+phase+".json");fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,"wb")as h:h.write(raw)
    return {"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":cells,"block_entities_verified":len(be),"non_air":len(expected),"inventories":inventories,"live_saved_exact":True,"snapshot_file":path.name,"sha256":hashlib.sha256(raw).hexdigest()}

def recipe_count(work,phase,custom):
    text=(work/(phase+".log")).read_text(encoding="utf8")
    found=re.findall(r'^\[\d\d:\d\d:\d\d\] \[(?:main|ServerMain|Server thread)/INFO\]: Loaded (\d+) recipes\s*$',text,re.M)
    expected=1409 if custom else 1407
    need(found==[str(expected)],"actual recipe load count mismatch "+str(found))
    return expected

def private_work(path):
    # Exact existing private disposable dir, outside the checked-out repo.
    # Resolve first; no symlink/alias, no prior files, same local uid.
    need(isinstance(path,Path),"private work path")
    resolved=path.resolve(strict=True)
    need(path.absolute()==resolved and not resolved.is_relative_to(REPO),"private work-dir must be canonical outside source repo")
    st=resolved.stat()
    need(stat.S_ISDIR(st.st_mode) and stat.S_IMODE(st.st_mode)==0o700 and st.st_uid==os.geteuid(),"private work-dir must be owner mode700")
    need(not any(resolved.iterdir()),"private work-dir must be empty")
    return resolved

def run(args,result):
    need(args.accept_eula,"explicit --accept-eula required; no files or process started")
    args.work_dir=private_work(args.work_dir)
    custom=args.mode=="custom";work,argv=prepare(args,result,None);auth=author_pack(work,custom)
    unshare=shutil.which("unshare");need(unshare is not None and sys.platform=="linux","Linux network isolation required")
    argv[0]=str(Path(argv[0]).resolve(strict=True));parent=os.readlink("/proc/self/ns/net")
    isolated=[unshare,"-Urn","--",sys.executable,"-B",str(Path(__file__).resolve()),"--_isolated-java",parent,*argv]
    result.update(fixture="authored-crafter-pulse",mode=args.mode,recipe_fixture=auth,scope="dedicated_server_no_players_no_rendering",
      geometry={"origin":list(ORIGIN),"margin_origin":list(MIN),"margin_dimensions":[48]*3,"orientation":"east_up","hold_ticks":HOLD_TICKS,"input_stack_count":2,
      "cases":[{"name":c[0],"z":c[1],"slots":expected_before(c),"custom_result":expected_after(c,True)}for c in CASES]},
      official_docs="https://feedback.minecraft.net/hc/en-us/articles/27547857163917-Minecraft-Java-Edition-1-21-Tricky-Trials",
      isolated_network=True,runs=[])
    for phase in (("temporal","restart") if custom else ("temporal",)):
        r={"phase":phase};result["runs"].append(r);console=Console(isolated,work,phase)
        try:
            console.wait(r"^"+ISOLATION+r"\s*$",min(20,args.ready_timeout),"isolation_guard");r["network_guard_verified"]=True
            r.update(console.ready(args.ready_timeout));r["ready"]=True
            r["enabled_packs"]=pack_check(console,custom,args.command_timeout)
            if phase=="temporal":r["timeline"]={};final=timeline(console,args.command_timeout,r["timeline"],custom)
            else:
                r["settle"]=sprint(console,20,args.command_timeout);r["freeze"]=freeze(console,args.command_timeout)
                final=observe(console,"CRAFT_RESTART",r["freeze"]["stable_game_time"],False,args.command_timeout);verify_final(final,custom);r["restart"]=final
            console.send("save-all flush");console.wait(INFO+r"Saved the game\s*$",args.command_timeout,"crafter_save");r["save_flush"]=True;r["exit_code"]=console.stop(args.command_timeout)
        finally:console.cleanup()
        r["recipe_count"]=recipe_count(work,phase,custom);r["saved_state"]=audit_saved(work,phase,custom,final)
    result["status"]="pass"

def main(argv=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--jar",type=Path,required=True);p.add_argument("--work-dir",type=Path,required=True);p.add_argument("--mode",choices=("custom","no-pack"),required=True)
    p.add_argument("--expected-sha1",default=OFFICIAL_SHA1);p.add_argument("--accept-eula",action="store_true");p.add_argument("--java",default="java");p.add_argument("--ready-timeout",type=bounded_int(1,180),default=180);p.add_argument("--command-timeout",type=bounded_int(1,90),default=30);p.add_argument("--heap-mib",type=bounded_int(512,1536),default=1024)
    a=p.parse_args(argv);result={"schema_version":1,"status":"failed"}
    try:run(a,result)
    except(Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError,UnicodeError)as e:result["error"]=str(e)[:1000]
    except KeyboardInterrupt:result["error"]="interrupted"
    print(json.dumps(result,ensure_ascii=True,sort_keys=True,allow_nan=False));return 0 if result["status"]=="pass" else 1
if __name__=="__main__":
    if len(sys.argv)>3 and sys.argv[1]=="--_isolated-java":
        try:namespace_guard(sys.argv[2],sys.argv[3:])
        except(Failure,OSError,ValueError)as e:print("network guard failed: "+str(e)[:160]);raise SystemExit(1)
    raise SystemExit(main())
