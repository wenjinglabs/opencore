#!/usr/bin/env python3
"""Offline bounded aggregate of explicit original streaming-plan exports.
No networking, report upload, device identification or automatic tuning."""
from __future__ import annotations
import argparse
import json
import os
import re
import stat
from pathlib import Path
from dataclasses import dataclass

MAX_FILE_BYTES=160*1024
MAX_FILES=256
MIN_GROUP_REPORTS=3
MAX_WALL_NS=120_000_000_000
MAX_STEPS=128
MAX_TICKS=6000
MAX_MOVES=32
SECTIONS=9
CELLS=SECTIONS*4096
RESIDENT=SECTIONS*8192
MAX_GPU=12288*24
MAX_CACHED=2*1024*1024
VERSION="0.18.0"
VERSIONS=frozenset((VERSION,"0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0"))
VARIANT="streaming_section_cache_gles3"
HASH_RE=re.compile(r"[a-f0-9]{64}\Z")
FAIL=("start_proof","interrupted","deadline","clock","target_bound","native_status","state_proof","receipt")
PRE_SCOPE=("start_proof","interrupted","deadline","clock","native_status")
BASE="schema_version kind app_version native_variant native_contract scope plan_sha256 tick_ms planned_ticks planned_steps planned_window_calls observed_ok_frame_calls verified_steps report_valid status reason".split()
STEP="index action ticks expected_move native_frame_calls native_move_calls step_wall_ns frame_dispatch_wall_ns move_dispatch_wall_ns verify_dispatch_wall_ns last_verified_draw".split()
DRAW="known_faces deferred_faces unsupported_cells draw_calls rebuilt_sections cache_hits upload_bytes cache_entries resident_section_payload_bytes cached_logical_gpu_payload_bytes scratch_vertex_backing_bytes".split()
WALL="step_wall_ns frame_dispatch_wall_ns move_dispatch_wall_ns verify_dispatch_wall_ns".split()

class Invalid(ValueError):
    """Generic failure; never carries input data or filenames."""
def need(ok):
    if not ok:raise Invalid("invalid_report")
def exact(v,fields):
    need(type(v) is dict and set(v)==set(fields))
def bounded(v,lo,hi):
    need(type(v) is int and lo<=v<=hi)
    return v
def eqint(v,n):
    return type(v) is int and v==n
def int_token(s):
    need(len(s)<=20 and re.fullmatch(r"0|-?[1-9][0-9]*",s) is not None)
    return bounded(int(s),-(1<<63),(1<<63)-1)
def reject_number(_):
    raise Invalid("not_integer")
def no_dups(pairs):
    out={}
    for k,v in pairs:
        need(k not in out);out[k]=v
    return out
def strict_json(raw):
    # Independent Python parser: input bytes bounded before decode; reject
    # duplicates/float/NaN/-0 and enforce same admitted value bounds.
    need(type(raw) is bytes and 0<len(raw)<=MAX_FILE_BYTES)
    root=json.loads(raw.decode("utf-8"),object_pairs_hook=no_dups,
        parse_int=int_token,parse_float=reject_number,parse_constant=reject_number)
    todo=[(root,0)];nodes=0
    while todo:
        v,depth=todo.pop();nodes+=1;need(depth<=10 and nodes<=16000)
        if type(v) is dict:
            need(len(v)<=32);nodes+=len(v);need(nodes<=16000)
            for k,x in v.items():
                need(type(k) is str and len(k)<=128)
                k.encode("utf-16-le",errors="strict")
                todo.append((x,depth+1))
        elif type(v) is list:
            need(len(v)<=MAX_STEPS);todo.extend((x,depth+1) for x in v)
        elif type(v) is str:
            need(len(v)<=128);v.encode("utf-16-le",errors="strict")
        elif type(v) is int:bounded(v,-(1<<63),(1<<63)-1)
        else:need(v is None or type(v) is bool)
    return root
def read_regular(path:Path):
    # POSIX nofollow/nonblocking; do not silently weaken the guard on an
    # unsupported platform. Explicit files only. No recursion or upload.
    need(hasattr(os,"O_NOFOLLOW") and hasattr(os,"O_NONBLOCK"))
    flags=os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK|getattr(os,"O_CLOEXEC",0)
    fd=os.open(path,flags)
    try:
        st=os.fstat(fd)
        need(stat.S_ISREG(st.st_mode) and 0<st.st_size<=MAX_FILE_BYTES)
        with os.fdopen(fd,"rb",closefd=False) as f:
            raw=f.read(MAX_FILE_BYTES+1)
        end=os.fstat(fd)
        need(len(raw)==st.st_size and 0<len(raw)<=MAX_FILE_BYTES and
             (st.st_dev,st.st_ino,st.st_size,st.st_mtime_ns,st.st_ctime_ns)==
             (end.st_dev,end.st_ino,end.st_size,end.st_mtime_ns,end.st_ctime_ns))
        return raw,(st.st_dev,st.st_ino)
    finally:os.close(fd)
def draw(d):
    exact(d,DRAW)
    limits=(CELLS*6,CELLS*6,CELLS,SECTIONS,SECTIONS,SECTIONS,MAX_GPU*SECTIONS,SECTIONS,
            RESIDENT,MAX_CACHED,MAX_GPU)
    vals=tuple(bounded(d[k],0,maxv) for k,maxv in zip(DRAW,limits))
    f,z,u,c,r,h,b,_entries,resident,cached,scratch=vals
    need(f+z<=(CELLS-u)*6 and c<=f and (c==0 and b==0 if f==0 else c>0)
         and r+h==SECTIONS and b<=MAX_GPU*r and b<=f*144 and (h!=0 or b==f*144) and b%144==0)
    need(resident==RESIDENT and cached<=min(MAX_CACHED,f*144) and cached%144==0 and scratch%24==0)
    return vals
@dataclass(frozen=True)
class Step:
    # Only exact visible protocol action/counts; never coordinates/pose/control inputs.
    signature:tuple[str,int,str]
    wall:tuple[int,int,int,int]
    draw:tuple[int,...]
@dataclass(frozen=True)
class Replay:
    key:tuple[str,str,int,str,int,int,int,int] # version, variant, contract, plan hash, callbacks, ticks, steps, moves
    valid:bool
    reason:str
    frames:int
    verified:int
    elapsed:int|None
    steps:tuple[Step,...]
def parse(r)->Replay:
    need(type(r) is dict)
    valid=r.get("report_valid") is True;has_target="callback_target_hz" in r
    exact(r,BASE+(["callback_target_hz"] if has_target else [])+
          (["clock","elapsed_wall_ns","steps"] if valid else []))
    need(eqint(r["schema_version"],1) and r["kind"]=="streaming_plan_replay" and
         type(r["app_version"]) is str and r["app_version"] in VERSIONS and r["native_variant"]==VARIANT and eqint(r["native_contract"],1)
         and r["scope"]=="original_generated_read_only_fixed_tick" and
         type(r["plan_sha256"]) is str and HASH_RE.fullmatch(r["plan_sha256"]) is not None
         and eqint(r["tick_ms"],20))
    ticks=bounded(r["planned_ticks"],1,MAX_TICKS)
    steps=bounded(r["planned_steps"],1,MAX_STEPS)
    moves=bounded(r["planned_window_calls"],0,min(MAX_MOVES,steps))
    need(steps<=ticks<=steps*500)
    frames=bounded(r["observed_ok_frame_calls"],0,ticks)
    verified=bounded(r["verified_steps"],0,steps)
    need(verified<=frames<=min(ticks,(verified+1)*500)
         and frames<=ticks-max(0,steps-verified-1) and ticks-frames<=(steps-verified)*500)
    target=-1
    if has_target:
        target=r["callback_target_hz"]
        need(type(target) is int and target in (0,30,60))
    key=(r["app_version"],VARIANT,1,r["plan_sha256"],target,ticks,steps,moves)
    reason=r["reason"]
    if not valid:
        need(r["report_valid"] is False and r["status"]=="invalid" and reason in FAIL and verified<steps)
        if not has_target:need(frames==verified==0 and reason in PRE_SCOPE)
        if reason=="start_proof":need(not has_target)
        return Replay(key,False,reason,frames,verified,None,())
    need(has_target and r["status"]=="pass" and reason=="none" and r["clock"]=="monotonic_wall_ns"
         and frames==ticks and verified==steps)
    elapsed=bounded(r["elapsed_wall_ns"],1,MAX_WALL_NS)
    need(type(r["steps"]) is list and len(r["steps"])==steps)
    parsed=[];tick_sum=move_sum=wall_sum=0
    for i,s in enumerate(r["steps"]):
        need(type(s) is dict)
        action=s.get("action");move=action in ("shift","teleport")
        exact(s,STEP+(["native_move_status"] if move else []))
        need(eqint(s["index"],i) and action in ("idle","walk","look","shift","teleport"))
        t=bounded(s["ticks"],1,500)
        need(eqint(s["native_frame_calls"],t) and eqint(s["native_move_calls"],int(move)))
        expect=s["expected_move"]
        if move:
            need(expect in ("moved","refused") and eqint(s["native_move_status"],0 if expect=="moved" else -5))
        else:need(expect=="none")
        w=bounded(s["step_wall_ns"],1,MAX_WALL_NS)
        f=bounded(s["frame_dispatch_wall_ns"],t,MAX_WALL_NS)
        m=bounded(s["move_dispatch_wall_ns"],int(move),MAX_WALL_NS if move else 0)
        v=bounded(s["verify_dispatch_wall_ns"],1,MAX_WALL_NS)
        need(f+m+v<=w)
        tick_sum+=t;move_sum+=int(move);wall_sum+=w
        need(tick_sum<=ticks and move_sum<=moves and wall_sum<=elapsed)
        parsed.append(Step((action,t,expect),(w,f,m,v),draw(s["last_verified_draw"])))
    need((tick_sum,move_sum,wall_sum)==(ticks,moves,elapsed))
    return Replay(key,True,reason,frames,verified,elapsed,tuple(parsed))
def quantile(values,p):
    return sorted(values)[(p*len(values)+99)//100-1]
def stats(values):
    return {"min":min(values),"p50":quantile(values,50),"p95":quantile(values,95),"max":max(values)}
def bounds(values):
    return {"min":min(values),"max":max(values)}
def key_json(key):
    ver,variant,contract,hash_value,target,ticks,steps,moves=key
    return {"app_version":ver,"native_variant":variant,"native_contract":contract,"plan_sha256":hash_value,
            "callback_target_hz":None if target==-1 else target,"planned_ticks":ticks,
            "planned_steps":steps,"planned_window_calls":moves}
def valid_summary(key,reports):
    # Every report contributes equal weight. Per-step comparisons require
    # identical visible shape in addition to claimed exact manifest hash.
    rows=[]
    for i,shape in enumerate(s.signature for s in reports[0].steps):
        rows.append({"index":i,"action":shape[0],"ticks":shape[1],"expected_move":shape[2],
                     "wall_ns":{k:stats([r.steps[i].wall[j] for r in reports]) for j,k in enumerate(WALL)},
                     "last_verified_draw_ranges":{k:bounds([r.steps[i].draw[j] for r in reports]) for j,k in enumerate(DRAW)}})
    return {**key_json(key),"distinct_report_contents":len(reports),
            "elapsed_wall_ns":stats([r.elapsed for r in reports]),
            "dispatch_wall_sum_ns":{k:stats([sum(s.wall[j] for s in r.steps) for r in reports])
                                    for j,k in enumerate(WALL) if j!=0},
            "steps":rows}
def invalid_summary(key,reports):
    return {**key_json(key),"distinct_report_contents":len(reports),
            "reason_counts":{reason:sum(r.reason==reason for r in reports) for reason in FAIL},
            "observed_ok_frame_calls":bounds([r.frames for r in reports]),
            "verified_steps":bounds([r.verified for r in reports])}
def aggregate(paths):
    need(1<=len(paths)<=MAX_FILES)
    seen_files=set();seen_reports=set();valid={};invalid={}
    rejected=duplicates=0
    for p in paths:
        try:
            raw,fid=read_regular(p)
            if fid in seen_files:duplicates+=1;continue
            seen_files.add(fid)
            obj=strict_json(raw);r=parse(obj)
            # Frozen typed representation contains every variable admitted
            # field (other fields fixed or derived). Set equality is exact;
            # no digest-only dedupe or retained raw JSON.
            if r in seen_reports:duplicates+=1;continue
            seen_reports.add(r)
            if r.valid:
                shape=tuple(s.signature for s in r.steps)
                valid.setdefault((r.key,shape),[]).append(r)
            else:invalid.setdefault(r.key,[]).append(r)
        except (Invalid,ValueError,TypeError,OverflowError,UnicodeError,OSError,RecursionError,KeyError):
            rejected+=1
    vgroups=[];igroups=[];vs=0;ins=0
    for (key,shape),rs in sorted(valid.items()):
        if len(rs)<MIN_GROUP_REPORTS:vs+=len(rs)
        else:vgroups.append(valid_summary(key,rs))
    for key,rs in sorted(invalid.items()):
        if len(rs)<MIN_GROUP_REPORTS:ins+=len(rs)
        else:igroups.append(invalid_summary(key,rs))
    return {"schema_version":1,"scope":"original_generated_read_only_fixed_tick_report_aggregate",
            "files_submitted":len(paths),"files_rejected":rejected,"duplicate_files_or_exact_contents":duplicates,
            "distinct_valid_report_contents":sum(map(len,valid.values())),
            "distinct_invalid_report_contents":sum(map(len,invalid.values())),
            "privacy_minimum_distinct_contents_per_group":MIN_GROUP_REPORTS,
            "valid_contents_suppressed_small_groups":vs,"invalid_contents_suppressed_small_groups":ins,
            "valid_groups":vgroups,"invalid_groups":igroups,
            "note":"Descriptive equal-report-weight wall summaries and per-step last-draw logical ranges only. Claimed hash/visible shape do not establish same actual device, route, scene, quality, thermal condition, independence, presentation FPS, CPU/GPU execution, RSS, power, crash rate, or causality. Exact duplicate contents conservatively collapsed; equally encoded separate runs may be counted once."}
class Parser(argparse.ArgumentParser):
    def error(self,message):raise Invalid("invalid_arguments")
def main(argv=None):
    p=Parser(description=__doc__);p.add_argument("files",nargs="+",type=Path)
    try:out=aggregate(p.parse_args(argv).files)
    except (Invalid,ValueError,TypeError,OverflowError,UnicodeError,OSError,RecursionError):
        print('{"schema_version":1,"status":"rejected","reason":"invalid_batch"}');return 1
    print(json.dumps(out,ensure_ascii=True,sort_keys=True,separators=(",",":"),allow_nan=False));return 0
if __name__=="__main__":raise SystemExit(main())
