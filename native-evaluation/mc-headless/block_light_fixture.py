"""Controlled local reference geometry and strict post-close block-light audit.
No network, client, game assets, raw public export or skylight inference.
"""
from collections import deque
import hashlib,json,os
from pathlib import Path
from anvil_probe import ProbeError
from anvil_light_probe import load_chunk,require_reference_metadata,section_dict

ORIGIN=(0,192,0)
CLEAR_MIN=(-16,176,-16)
CLEAR_MAX=(31,223,31) # inclusive, exactly 48 cubed; >=16 margin each target side
SOURCE=(8,200,8)
WALL=tuple((9,y,z) for z in range(4,13) for y in range(196,205))
PHASES=("open","blocked","removed","restart_removed")
SETTLE_TICKS=80
AIR="minecraft:air"
STONE="minecraft:stone"
GLOWSTONE="minecraft:glowstone"
DIR=((1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1))

def need(ok,message):
    if not ok:raise ProbeError(message)

def expected_blocks(phase):
    need(phase in PHASES,"unknown_block_light_phase")
    out={p:STONE for p in WALL} if phase!="open" else {}
    if phase in ("open","blocked"):out[SOURCE]=GLOWSTONE
    return out

def commands(phase):
    need(phase in PHASES,"unknown_block_light_phase")
    if phase=="open":
        # Each slab has 48*8*48=18,432 cells, below vanilla's default
        # 32,768 fill limit. Entire margin is cleared, not just target.
        return [f"fill -16 {y} -16 31 {y+7} 31 minecraft:air" for y in range(176,224,8)]+[
            "setblock 8 200 8 minecraft:glowstone"]
    if phase=="blocked":return ["fill 9 196 4 9 204 12 minecraft:stone"]
    if phase=="removed":return ["setblock 8 200 8 minecraft:air"]
    return [] # restart read-only

def predicate_states(phase):
    e=expected_blocks(phase)
    # A few command-level confirmations; full 110,592-cell disk audit later
    # proves all wall cells, source and the untouched-air control boundary.
    points=(SOURCE,(9,196,4),(9,200,8),(9,204,12))
    return [(p,e.get(p,AIR)) for p in points]

def in_volume(p):
    return all(CLEAR_MIN[i]<=p[i]<=CLEAR_MAX[i] for i in range(3))
def target_pos(i):
    return (ORIGIN[0]+i%16,ORIGIN[1]+i//256,ORIGIN[2]+(i//16)%16)

def expected_block_light(phase):
    """Finite BFS through air only. No skylight or absent-array assumption."""
    e=expected_blocks(phase);values={};q=deque()
    if e.get(SOURCE)==GLOWSTONE:values[SOURCE]=15;q.append(SOURCE)
    while q:
        p=q.popleft();v=values[p]-1
        if v<=0:continue
        for d in DIR:
            n=tuple(p[i]+d[i] for i in range(3))
            if not in_volume(n) or e.get(n,AIR)!=AIR or values.get(n,0)>=v:continue
            values[n]=v;q.append(n)
    return [values.get(target_pos(i),0) for i in range(4096)]

def verify_margin(region,phase):
    """Read 9 closed chunks, 3 sections each. No implicit missing/air policy."""
    e=expected_blocks(phase);volume_seen=0;nonair=0;target_chunk=None
    for cz in range(-1,2):
        for cx in range(-1,2):
            chunk=load_chunk(region,cx,cz);require_reference_metadata(chunk)
            if (cx,cz)==(0,0):target_chunk=chunk
            for sy in range(11,14):
                part=chunk["sections"].get(sy)
                need(part is not None and part["blocks"] is not None,"missing_margin_block_states")
                b=part["blocks"]
                for i in range(4096):
                    x,y,z=(cx*16+i%16,sy*16+i//256,cz*16+(i//16)%16)
                    row=b.entries[b.index_at(i)]
                    want=e.get((x,y,z),AIR)
                    if row["id"]!=want or row["properties"]!={}:
                        raise ValueError("unexpected block state within light control margin at "+str((x,y,z)))
                    nonair+=want!=AIR;volume_seen+=1
    need(volume_seen==48**3 and nonair==len(e) and target_chunk is not None,"incomplete_margin_audit")
    return target_chunk,volume_seen,nonair

def audit_and_export(work,phase):
    # Caller must provide a cleanly stopped world. Existing read_region rejects
    # truncated sectors rather than accepting live/partial files.
    region=Path(work)/"smoke-world"/"region"
    target,count,occupied=verify_margin(region,phase)
    section=section_dict(target,ORIGIN)
    expected=expected_block_light(phase)
    stored=section["block_light"]
    actual=stored["values"]
    analysis={"phase":phase,"margin_origin":list(CLEAR_MIN),"margin_dimensions":[48]*3,
              "margin_block_cells_verified":count,"non_air_blocks_in_margin":occupied,
              "origin":list(ORIGIN),"target_dimensions":[16]*3,
              "data_version":section["data_version"],"chunk_status":section["chunk_status"],
              "is_light_on":section["is_light_on"],"sky_light_present":section["sky_light"]["present"],
              "sky_light_compared":False,"block_light_present":stored["present"],
              "modeled_nonzero_cells":sum(v!=0 for v in expected)}
    if stored["present"]:
        need(type(actual)is list and len(actual)==4096,"invalid_explicit_block_light")
        mismatch=sum(a!=b for a,b in zip(actual,expected))
        if mismatch:
            first=next(i for i,(a,b) in enumerate(zip(actual,expected)) if a!=b)
            raise ValueError(f"stored BlockLight differs in {mismatch} cells; first fixed target {target_pos(first)} actual {actual[first]} expected {expected[first]}")
        analysis.update(explicit_cells_verified=4096,comparison="explicit_nibbles_exact",
                        measured_min=min(actual),measured_max=max(actual),
                        measured_nonzero_cells=sum(v!=0 for v in actual),
                        behind_wall_sample=actual[(200-192)*256+8*16+10])
    else:
        need(phase in ("removed","restart_removed"),"emitting_target_has_no_explicit_block_light")
        need(actual is None,"absent_block_light_confused_with_values")
        analysis.update(explicit_cells_verified=0,comparison="absent_array_not_numeric_evidence",
                        measured_min=None,measured_max=None,measured_nonzero_cells=None,behind_wall_sample=None)
    path=Path(work)/f"block-light-private-{phase}-x0-y192-z0.json"
    encoded=json.dumps(section,ensure_ascii=True,separators=(",",":")).encode("utf-8")
    need(len(encoded)<=512*1024,"light_snapshot_limit")
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,"wb") as f:f.write(encoded)
    analysis["snapshot_file"]=path.name;analysis["sha256"]=hashlib.sha256(encoded).hexdigest()
    return analysis
