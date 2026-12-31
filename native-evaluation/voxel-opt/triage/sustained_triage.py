#!/usr/bin/env python3
"""Offline aggregate for explicitly exported sustained callback sessions only."""
from __future__ import annotations
import json
from collections import Counter,defaultdict
from pathlib import Path
from dataclasses import dataclass
from triage import (Parser,Invalid,need,exact,integer,equal_int,read_report,MAX_FILES,
                    MAX_NS,MAX_DIMENSION,MAX_PSS_KIB,MIN_GROUP_REPORTS,MIN_METRIC_REPORTS,rank)
KIND="voxel_sustained_callback_session"
VERSIONS=frozenset(("0.14.0","0.15.0","0.16.0","0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0","unknown"))
SECOND=1_000_000_000
LIMIT=120*SECOND
PERIOD=10*SECOND
REASONS=frozenset(("target_reached","user_stopped","too_short","scope_changed","focus_lost",
                  "frame_failed","interrupted","invalid_clock","invalid_sample","insufficient_samples","limit"))
VALID=frozenset(("target_reached","user_stopped"))
NAMES=("callback_work_wall","gl_thread_cpu","callback_start_interval")
PCTS=(50,95,99)
HIST={"subdivisions_per_octave":16,"max_value_ns":LIMIT,"logical_counter_bytes":7104,"min_samples_for_percentiles":8}
KEYS=("report_schema_version","kind","app_version","report_valid","reason","target_seconds",
      "elapsed_ns","sample_stride","histogram","scope","timing","resource_observations")
TIMING=("successful_callbacks","boundary_samples_omitted","no_previous_sample_omitted",
        "first_callback_start_offset_ns","last_callback_start_offset_ns","end_from_last_callback_start_ns",
        "max_observed_start_gap_ns","completion_evidence_lateness_ns",*NAMES)
METRIC=("count","min_ns","max_ns",*(f"p{p}_{side}_ns"for p in PCTS for side in ("low","high")))

def bin_bracket(value,minimum,maximum):
    exponent=value.bit_length()-1;base=1<<exponent
    sub=((value-base)<<4)>>exponent
    low=base+((base*sub+15)>>4)
    high=min(LIMIT,base+((base*(sub+1)+15)>>4)-1)
    return max(minimum,low),min(maximum,high)

def metric(m):
    exact(m,METRIC)
    n=m["count"];need(integer(n,0,1_000_000))
    lo,hi=m["min_ns"],m["max_ns"]
    values=tuple((m[f"p{p}_low_ns"],m[f"p{p}_high_ns"]) for p in PCTS)
    if n==0:need(lo is None and hi is None)
    else:need(integer(lo,1,LIMIT) and integer(hi,lo,LIMIT) and (n!=1 or lo==hi))
    if n<8:
        need(all(a is None and b is None for a,b in values));return n,lo,hi,None
    for a,b in values:
        need(integer(a,lo,hi) and integer(b,a,hi) and bin_bracket(a,lo,hi)==(a,b))
    need(all(values[i][0]<=values[i+1][0] and values[i][1]<=values[i+1][1] for i in range(2)))
    ranks=tuple((p*n+99)//100 for p in PCTS)
    need(all(ranks[i]!=ranks[i+1] or values[i]==values[i+1] for i in range(2)))
    need(all(r!=n or a<=hi<=b for r,(a,b) in zip(ranks,values)))
    return n,lo,hi,values

@dataclass(frozen=True)
class Session:
    key:tuple
    valid:bool
    reason:str
    elapsed:int|None
    callback_count:int|None
    tail:int|None
    max_gap:int|None
    late:int|None
    metrics:tuple|None
    resource:tuple|None

def parse(r):
    exact(r,KEYS)
    version=r["app_version"];schema=r["report_schema_version"]
    need(type(version)is str and version in VERSIONS)
    need(equal_int(schema,2) if version in ("0.15.0","0.16.0","0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0") else (equal_int(schema,1) or equal_int(schema,2)) if version=="unknown" else equal_int(schema,1))
    need(r["kind"]==KIND and
         type(r["report_valid"])is bool and type(r["reason"])is str and r["reason"]in REASONS and
         type(r["target_seconds"])is int and r["target_seconds"]in(30,60,120) and equal_int(r["sample_stride"],4))
    h=r["histogram"];exact(h,HIST);need(all(equal_int(h[k],v)for k,v in HIST.items()))
    s=r["scope"];exact(s,("world_storage","renderer_path","surface_width_px","surface_height_px","callback_request_target_hz"))
    storage,path=s["world_storage"],s["renderer_path"]
    need(type(storage)is str and storage in(("legacy_vxl1","typed_vxs2","finite_nwp1")if schema==2 else ("legacy_vxl1","typed_vxs2")) and type(path)is str and
         (path=="typed_baseline" if storage=="typed_vxs2" else path=="finite_baseline" if storage=="finite_nwp1" else path in("original_baseline","packed_experimental")))
    need(integer(s["surface_width_px"],1,MAX_DIMENSION)and integer(s["surface_height_px"],1,MAX_DIMENSION)and
         type(s["callback_request_target_hz"])is int and s["callback_request_target_hz"]in(0,30,60))
    key=(r["app_version"],storage,path,s["surface_width_px"],s["surface_height_px"],s["callback_request_target_hz"],r["target_seconds"])
    valid,reason,elapsed=r["report_valid"],r["reason"],r["elapsed_ns"]
    cap=r["target_seconds"]*SECOND
    if not valid:
        need(reason not in VALID and (elapsed is None or integer(elapsed,0,cap)) and
             r["timing"]is None and r["resource_observations"]is None)
        if reason=="too_short":need(integer(elapsed,0,30*SECOND-1))
        if reason=="insufficient_samples":need(integer(elapsed,30*SECOND,cap))
        return Session((*key,reason,"invalid"),False,reason,elapsed,None,None,None,None,None,None)
    need(reason in VALID and integer(elapsed,30*SECOND,cap))
    need(elapsed==cap if reason=="target_reached" else elapsed<cap)
    t=r["timing"];exact(t,TIMING)
    callbacks=t["successful_callbacks"];boundary=t["boundary_samples_omitted"];first_omit=t["no_previous_sample_omitted"]
    first=t["first_callback_start_offset_ns"];last=t["last_callback_start_offset_ns"]
    tail=t["end_from_last_callback_start_ns"];gap=t["max_observed_start_gap_ns"];late=t["completion_evidence_lateness_ns"]
    need(integer(callbacks,1,4_000_000)and integer(boundary,0,1)and integer(first_omit,0,1)and
         integer(first,0,elapsed)and integer(last,first,elapsed)and integer(tail,0,elapsed)and last+tail==elapsed and
         integer(gap,1,last-first)and integer(late,0,MAX_NS))
    if reason=="user_stopped":need(late==0 and boundary==0)
    else:need(tail>0 and (boundary==0 or late>0))
    metrics=tuple(metric(t[n])for n in NAMES)
    n=metrics[0][0]
    need(n>=8 and metrics[2][0]==n and metrics[1][0]<=n and callbacks//4<=n+boundary+first_omit<=(callbacks+3)//4)
    need(metrics[0][2]<=elapsed and metrics[2][2]<=gap)
    rsrc=r["resource_observations"];resource=None;thermal="no_observation"
    if rsrc is not None:
        exact(rsrc,("worker_period_ns","requested_count","thermal_count","max_observed_thermal_status","pss_count","max_observed_process_pss_kib"))
        need(equal_int(rsrc["worker_period_ns"],PERIOD))
        req,tn,pn=rsrc["requested_count"],rsrc["thermal_count"],rsrc["pss_count"]
        mt,mp=rsrc["max_observed_thermal_status"],rsrc["max_observed_process_pss_kib"]
        need(integer(req,0,min(12,(elapsed+PERIOD-1)//PERIOD))and integer(tn,0,req)and integer(pn,0,req))
        need(mt is None if tn==0 else integer(mt,0,6))
        need(mp is None if pn==0 else integer(mp,1,MAX_PSS_KIB))
        thermal="none_observed"if tn and mt==0 else "nonzero_observed"if tn else "no_observation"
        resource=(req,tn,pn,mt,mp)
    return Session((*key,reason,thermal),True,reason,elapsed,callbacks,tail,gap,late,metrics,resource)

def scalar_summary(v):
    values=[x for x in v if x is not None]
    return {"available_report_count":len(values),"p50":rank(values,50)if len(values)>=MIN_METRIC_REPORTS else None,
            "p95":rank(values,95)if len(values)>=MIN_METRIC_REPORTS else None}

def summarize_group(key,rows):
    version,storage,path,width,height,hz,target,reason,thermal=key
    out={"app_version":version,"world_storage":storage,"renderer_path":path,"surface_width_px":width,
         "surface_height_px":height,"callback_request_target_hz":hz,"target_seconds":target,"reason":reason,
         "thermal_observation_group":thermal,"submitted_report_count":len(rows),"report_valid":rows[0].valid}
    out["elapsed_ns"]=scalar_summary([x.elapsed for x in rows])
    if not rows[0].valid:return out
    for name in ("callback_count","tail","max_gap","late"):
        out[name]=scalar_summary([getattr(x,name)for x in rows])
    timing={}
    for i,name in enumerate(NAMES):
        ready=[x.metrics[i][3] for x in rows if x.metrics[i][3] is not None]
        q={}
        for j,p in enumerate(PCTS):
            # Exact order statistics of report intervals enclose the
            # corresponding quantile-of-report exact values, not raw frames.
            lows=[v[j][0]for v in ready];highs=[v[j][1]for v in ready]
            q["p"+str(p)]={f"report_rank_{k}_bracket_ns":[rank(lows,k),rank(highs,k)]if len(ready)>=MIN_METRIC_REPORTS else None for k in (50,95)}
        timing[name]={"ready_report_count":len(ready),"report_percentile_brackets":q,
                      "sample_count":scalar_summary([x.metrics[i][0]for x in rows])}
    out["timing"]=timing
    out["resource_observations"]={
        "opted_in_report_count":sum(x.resource is not None for x in rows),
        "max_observed_pss_kib":scalar_summary([x.resource[4]for x in rows if x.resource is not None])}
    return out

def aggregate(paths):
    need(1<=len(paths)<=MAX_FILES)
    groups=defaultdict(list);valid=0
    for path in paths:
        r=parse(read_report(path));groups[r.key].append(r);valid+=int(r.valid)
    out=[];suppressed=0;n=0
    for key,rows in sorted(groups.items()):
        if len(rows)<MIN_GROUP_REPORTS:suppressed+=len(rows);n+=1
        else:out.append(summarize_group(key,rows))
    return {"schema_version":1,"status":"ok","scope":"offline_sustained_submitted_session_aggregate",
        "count_semantics":"submitted_files_not_unique_sessions_or_devices_or_rate",
        "timing_semantics":"equal_weight_rank_brackets_of_report_histogram_bounds_not_raw_pooled_samples_or_presentation_fps",
        "resource_semantics":"sparse_observed_thermal_and_process_pss_maximum_not_true_peak_or_thermal_history",
        "submitted_report_count":len(paths),"valid_report_count":valid,"invalid_report_count":len(paths)-valid,
        "groups_suppressed_for_small_count":n,"reports_in_suppressed_groups":suppressed,"groups":out}

def main(argv=None):
    p=Parser(description=__doc__);p.add_argument("files",nargs="+",type=Path)
    try:a=p.parse_args(argv);r=aggregate(a.files)
    except (Invalid,OSError,ValueError,UnicodeError,RecursionError,OverflowError,TypeError):
        print('{"schema_version":1,"status":"rejected","reason":"invalid_or_unreadable_sustained_batch"}');return 1
    print(json.dumps(r,ensure_ascii=True,sort_keys=True,allow_nan=False));return 0
if __name__=="__main__":raise SystemExit(main())
