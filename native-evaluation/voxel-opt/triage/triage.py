#!/usr/bin/env python3
"""Offline privacy-minimized aggregate triage of manual voxel-preview exports.

No upload, network, raw report copying, device identifiers, feedback storage,
or crash-rate inference. Only current explicit schema families are accepted.
"""
from __future__ import annotations
import argparse
import json
import os
import stat
import sys
from dataclasses import dataclass,field
from pathlib import Path

MAX_FILES=256
MAX_FILE_BYTES=64*1024
MIN_GROUP_REPORTS=3
MIN_METRIC_REPORTS=3
MAX_DIMENSION=32768
MAX_NS=24*60*60*1_000_000_000  # conservative triage bound, not Android limit
MAX_MEMORY_BYTES=1<<40
MAX_PSS_KIB=1<<30
VERSIONS=frozenset(("0.11.0","0.12.0","0.13.0","0.14.0","0.15.0","0.16.0","0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0","unknown"))
STRIDE=4
WINDOW=128
MIN_QUANTILES=8
FRAME_SCOPE="每4次连续成功前台回调采样一次，最近128个样本；最近邻秩 P50/P95/P99（少于8个样本不计算，低样本尾分位不稳定）。工作墙钟和GL线程CPU覆盖输入处理/nativeFrame调用区段（含测量开销），不含之后诊断计算、回调外EGL交换或屏幕呈现。相邻回调间隔为实际起始时间差，含期间调度、诊断及交换等等待，不是呈现FPS。失去焦点、暂停、变更画面尺寸、读写存档、更换渲染路径或回调目标均重置窗口；不同手机/位置/负载不可直接比较。"
MEMORY_SCOPE="single_read_at_manual_export_not_peak_not_gpu_memory_do_not_sum"
PERF_KIND="voxel_gl_callback_diagnostics"
EXIT_KIND="previous_foreground_marker_exit"
METRICS=("callback_work_wall","gl_thread_cpu","callback_start_interval")
QUANTILES=("p50_ns","p95_ns","p99_ns")
MEMORY_FIELDS=("process_pss_kib","estimated_java_heap_used_bytes","native_allocator_allocated_bytes")
MATCHED=frozenset(("java_crash","native_crash","anr","user_requested","user_stopped","low_memory","resource_limit","signaled",
    "self_exit","initialization_failure","permission_change","package_state_change","package_updated","dependency_died",
    "freezer","android_other","android_unknown"))
MARKER_ONLY=frozenset(("unknown_platform","unknown_token","unknown_no_match","unknown_ambiguous","unknown_clock","unknown_query"))
class Invalid(ValueError):
    """Generic validation failure; never includes input contents/paths."""
def need(ok:bool)->None:
    if not ok:raise Invalid("invalid_report")
def exact(v,fields)->None:
    need(type(v) is dict and set(v)==set(fields))
def integer(v,lo,hi)->bool:
    return type(v) is int and lo<=v<=hi
def equal_int(v,n)->bool:
    return type(v) is int and v==n
def string(v,limit,nonempty=False)->None:
    # Android length is UTF-16 code units. Reject ill-formed surrogates,
    # bound before discarding, never log or carry value into aggregate.
    need(type(v) is str and (not nonempty or bool(v)))
    need(len(v)<=limit and len(v.encode("utf-16-le"))//2<=limit)
def no_dups(pairs):
    out={}
    for k,v in pairs:
        need(k not in out);out[k]=v
    return out
def reject_number(_):raise Invalid("not_integer")
def read_report_with_identity(path:Path):
    # Explicit regular files only; don't walk directories/follow symlinks
    # on platforms providing O_NOFOLLOW. O_NONBLOCK prevents FIFO hang on
    # Linux even if a path is replaced prior to open.
    flags=os.O_RDONLY|getattr(os,"O_BINARY",0)|getattr(os,"O_NONBLOCK",0)|getattr(os,"O_CLOEXEC",0)|getattr(os,"O_NOFOLLOW",0)
    fd=os.open(path,flags)
    try:
        st=os.fstat(fd);need(stat.S_ISREG(st.st_mode) and 0<st.st_size<=MAX_FILE_BYTES)
        with os.fdopen(fd,"rb",closefd=False) as f:raw=f.read(MAX_FILE_BYTES+1)
        after=os.fstat(fd)
        need(len(raw)==st.st_size and 0<len(raw)<=MAX_FILE_BYTES and
             (after.st_dev,after.st_ino,after.st_size,after.st_mtime_ns,after.st_ctime_ns)==
             (st.st_dev,st.st_ino,st.st_size,st.st_mtime_ns,st.st_ctime_ns))
        return (json.loads(raw.decode("utf-8"),object_pairs_hook=no_dups,parse_float=reject_number,parse_constant=reject_number),(st.st_dev,st.st_ino))
    finally:os.close(fd)
def read_report(path:Path):
    return read_report_with_identity(path)[0]

@dataclass(frozen=True)
class Perf:
    # Contains ONLY allowlisted group key and numeric summaries.
    # No device/feedback, raw JSON, path, hash, user ID or record timestamp.
    key:tuple[str,str,str,int,int,int,str]
    window:bool
    timing:tuple[tuple[int,tuple[int,int,int]|None],...]|None
    memory:tuple[int|None,...]|None
def metric(q):
    exact(q,("count",*QUANTILES));n=q["count"];need(integer(n,0,WINDOW))
    values=tuple(q[k] for k in QUANTILES)
    if n<MIN_QUANTILES:
        need(all(x is None for x in values));return n,None
    need(all(integer(x,1,MAX_NS) for x in values) and values[0]<=values[1]<=values[2])
    return n,values
def parse_perf(r)->Perf:
    need(type(r) is dict)
    version=r.get("app_version");need(type(version) is str and version in VERSIONS)
    legacy_fields=("report_schema_version","kind","app_version","sample_stride","window_capacity","min_samples_for_quantiles","scope",
                   "device","thermal_status_at_export","memory_at_export","timing_window","feedback")
    # Released 0.11 (5500eef) has NO world_storage field or typed
    # path; 0.12–0.14 have the explicit storage field.
    # Unknown version accepts either exact shape, without attributing
    # implicit legacy storage to a known release.
    schema=r.get("report_schema_version")
    need(equal_int(schema,2) if version in ("0.15.0","0.16.0","0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0") else (equal_int(schema,1) or equal_int(schema,2)) if version=="unknown" else equal_int(schema,1))
    explicit=version in ("0.12.0","0.13.0","0.14.0","0.15.0","0.16.0","0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0") or (version=="unknown" and ("world_storage" in r or schema==2))
    exact(r,(*legacy_fields,"world_storage") if explicit else legacy_fields)
    need(r["kind"]==PERF_KIND and
         equal_int(r["sample_stride"],STRIDE) and equal_int(r["window_capacity"],WINDOW) and
         equal_int(r["min_samples_for_quantiles"],MIN_QUANTILES) and r["scope"]==FRAME_SCOPE)
    if explicit:
        storage=r["world_storage"];need(storage in (("legacy_vxl1","typed_vxs2","finite_nwp1") if schema==2 else ("legacy_vxl1","typed_vxs2")))
    else:storage="legacy_vxl1" if version=="0.11.0" else "legacy_schema_unversioned"
    dev=r["device"];thermal=r["thermal_status_at_export"]
    if dev is None:need(thermal is None)
    else:
        exact(dev,("manufacturer","model","android_api_level"));string(dev["manufacturer"],256);string(dev["model"],256)
        need(integer(dev["android_api_level"],29,200) and (thermal is None or integer(thermal,0,6)))
    temp="unknown_at_export" if thermal is None else "none_at_export" if thermal==0 else "nonzero_at_export"
    f=r["feedback"]
    if f is not None:
        exact(f,("message",));string(f["message"],1000,True)
    mem=r["memory_at_export"]
    memory=None
    if mem is not None:
        exact(mem,(*MEMORY_FIELDS,"scope"));need(mem["scope"]==MEMORY_SCOPE)
        memory=tuple(mem[k] for k in MEMORY_FIELDS)
        need(memory[0] is None or integer(memory[0],1,MAX_PSS_KIB))
        need(all(x is None or integer(x,0,MAX_MEMORY_BYTES) for x in memory[1:]))
    w=r["timing_window"]
    if w is None:
        # No renderer/surface attribution available; explicit unscoped
        # group sentinel (zero dimensions/-1 target never accepted above).
        return Perf((r["app_version"],storage,"not_sampled",0,0,-1,temp),False,None,memory)
    exact(w,("renderer_path","surface_width_px","surface_height_px","callback_request_target_hz","callback_pacing_mode",*METRICS))
    path=w["renderer_path"]
    need(path=="typed_baseline" if storage=="typed_vxs2" else path=="finite_baseline" if storage=="finite_nwp1" else path in ("original_baseline","packed_experimental"))
    width=w["surface_width_px"];height=w["surface_height_px"];target=w["callback_request_target_hz"]
    need(integer(width,1,MAX_DIMENSION) and integer(height,1,MAX_DIMENSION) and type(target) is int and target in (0,30,60))
    need(w["callback_pacing_mode"]==("continuous" if target==0 else "choreographer_when_dirty"))
    q=tuple(metric(w[k]) for k in METRICS)
    # FrameTiming records wall and interval at same positive sample;
    # CPU may be unavailable independently. Do not compare CPU/wall
    # quantile magnitudes (potentially different sample subsets).
    need(q[0][0]==q[2][0] and q[1][0]<=q[0][0])
    return Perf((r["app_version"],storage,path,width,height,target,temp),True,q,memory)

def parse_exit(r)->str:
    exact(r,("schema_version","kind","classification","evidence","android_api_level"))
    need(equal_int(r["schema_version"],1) and r["kind"]==EXIT_KIND and integer(r["android_api_level"],29,200))
    code=r["classification"];api=r["android_api_level"]
    need(type(code) is str and code in MATCHED|MARKER_ONLY)
    if code in MATCHED:need(r["evidence"]=="android_exit_info_pid_name_time_token" and api>=30)
    else:
        need(r["evidence"]=="marker_only")
        # classify() first checks clock, then platform, then token/query/
        # match. A clock anomaly can occur on API29 or higher.
        if code=="unknown_platform":need(api==29)
        elif code!="unknown_clock":need(api>=30)
    return code

def rank(values,p):
    # caller ensures nonempty; same nearest-rank definition as app.
    n=len(values);return sorted(values)[(p*n+99)//100-1]
def report_quantiles(values):
    return None if len(values)<MIN_METRIC_REPORTS else {"p50":rank(values,50),"p95":rank(values,95)}
@dataclass
class Group:
    count:int=0
    windows:int=0
    memory_exports:int=0
    # Per metric, three columns of reported p50/p95/p99 values, equal
    # report weighting. Do not store raw samples (not in export anyway).
    timing:list[list[list[int]]]=field(default_factory=lambda:[[[],[],[]] for _ in METRICS])
    memory:list[list[int]]=field(default_factory=lambda:[[],[],[]])
    def add(self,r:Perf):
        self.count+=1
        if r.window:
            self.windows+=1
            for i,(_,values) in enumerate(r.timing):
                if values is not None:
                    for col,v in zip(self.timing[i],values):col.append(v)
        if r.memory is not None:
            self.memory_exports+=1
            for col,v in zip(self.memory,r.memory):
                if v is not None:col.append(v)
    def summary(self,key):
        ver,storage,path,w,h,target,thermal=key
        timing={}
        for k,cols in zip(METRICS,self.timing):
            ready=len(cols[0])
            timing[k]={"ready_report_count":ready,"reports_without_ready_quantiles":self.windows-ready,
                       "quantile_of_report_values_ns":{n:report_quantiles(c) for n,c in zip(QUANTILES,cols)}}
        memory={}
        for k,col in zip(MEMORY_FIELDS,self.memory):
            memory[k]={"available_report_count":len(col),"quantile_of_single_export_reads":report_quantiles(col)}
        return {"app_version":ver,"world_storage":storage,"renderer_path":None if path=="not_sampled" else path,
                "surface_width_px":w or None,"surface_height_px":h or None,
                "callback_request_target_hz":None if target==-1 else target,
                "thermal_status_group":thermal,"submitted_report_count":self.count,"timing_window_report_count":self.windows,
                "memory_export_report_count":self.memory_exports,"timing":timing,"memory_at_export":memory}

def aggregate(paths):
    need(1<=len(paths)<=MAX_FILES)
    groups={};perf=0;windows=0;mem=0;exits={k:0 for k in sorted(MATCHED|MARKER_ONLY)}
    # Each file validated or entire batch rejected. No partial aggregates
    # exposed on error, no path/raw text/hash even in rejection output.
    for path in paths:
        obj=read_report(path);need(type(obj) is dict)
        if obj.get("kind")==PERF_KIND:
            p=parse_perf(obj);perf+=1;windows+=int(p.window);mem+=int(p.memory is not None)
            groups.setdefault(p.key,Group()).add(p)
        elif obj.get("kind")==EXIT_KIND:
            code=parse_exit(obj);exits[code]+=1
        else:raise Invalid("unknown_kind")
        del obj
    emitted=[];suppressed=0;small=0
    for key,g in sorted(groups.items()):
        if g.count<MIN_GROUP_REPORTS:suppressed+=g.count;small+=1
        else:emitted.append(g.summary(key))
    return {"schema_version":1,"status":"ok","scope":"offline_voxel_preview_submitted_export_aggregate",
            "count_semantics":"submitted_files_not_unique_devices_users_sessions_or_exit_events_no_rate",
            "timing_semantics":"equal_weight_nearest_rank_p50_p95_of_report_p50_p95_p99_not_pooled_frames_not_presented_fps",
            "memory_semantics":MEMORY_SCOPE,
            "thermal_semantics":"status_at_manual_export_only_not_window_thermal_history_or_throttling",
            "privacy_minimum_group_reports":MIN_GROUP_REPORTS,"privacy_minimum_ready_metric_reports":MIN_METRIC_REPORTS,
            "performance":{"submitted_report_count":perf,"timing_window_report_count":windows,"memory_export_report_count":mem,
                           "groups_suppressed_for_small_count":small,"reports_in_suppressed_groups":suppressed,"groups":emitted},
            "previous_exit":{"submitted_report_count":sum(exits.values()),
                             "matched_android_exit_info_report_count":sum(exits[k] for k in MATCHED),
                             "marker_only_report_count":sum(exits[k] for k in MARKER_ONLY),
                             "classification_counts":exits,
                             "scope":"uncleared_previous_foreground_marker_only_not_all_exits_no_app_version_or_denominator"}}
class Parser(argparse.ArgumentParser):
    def error(self,message):
        # Don't echo untrusted argument values.
        raise Invalid("invalid_arguments")
def main(argv=None):
    p=Parser(description=__doc__);p.add_argument("files",nargs="+",type=Path,help="explicit local JSON files")
    try:
        a=p.parse_args(argv);r=aggregate(a.files)
    except (Invalid,OSError,ValueError,UnicodeError,RecursionError,OverflowError,TypeError):
        print('{"schema_version":1,"status":"rejected","reason":"invalid_or_unreadable_export_batch"}');return 1
    print(json.dumps(r,ensure_ascii=True,sort_keys=True,allow_nan=False));return 0
if __name__=="__main__":raise SystemExit(main())
