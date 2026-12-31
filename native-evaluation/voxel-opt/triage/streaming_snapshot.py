"""Offline manual original streaming preview snapshot validation.
Not a timing/presentation/memory RSS/device performance report."""
import argparse,json,sys
from pathlib import Path
from triage import exact,need,integer,equal_int,Invalid,read_report_with_identity,MAX_FILES,MIN_GROUP_REPORTS
VERSIONS=frozenset(("0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0","unknown"))
TOP="schema_version kind app_version scope renderer metric_scope frame_valid callback_target_hz radius layer resident_sections window_revision session_completed_native_draws last_draw logical_bytes".split()
DRAW="known_faces deferred_faces unsupported_cells draw_calls rebuilt_sections cache_hits upload_bytes cache_entries".split()
MEM="resident_section_payload peak_reserved_owner_payload peak_retained_owner_payload peak_encoded_input preflight_peak owner_metadata_backing cached_gpu_payload transient_gpu_payload scratch_vertex_backing cache_metadata_backing".split()
SECTIONS=9;CELLS=SECTIONS*4096;RESIDENT=SECTIONS*8192
MAX_OWNER=18*8192+8252;MAX_ENCODED=9*8252;MAX_GPU=12288*24;MAX_CACHED=2*1024*1024;MAX_META=1024*1024;MAX_I64=(1<<63)-1
def parse(r):
    exact(r,TOP);need(equal_int(r["schema_version"],1) and r["kind"]=="streaming_preview_snapshot" and
        type(r["app_version"])is str and r["app_version"]in VERSIONS and r["scope"]=="original_generated_read_only" and
        r["renderer"]=="streaming_section_cache_gles3" and r["metric_scope"]=="last_completed_native_draw_at_user_request" and r["frame_valid"]is True)
    target=r["callback_target_hz"];need(type(target)is int and target in(0,30,60) and equal_int(r["radius"],1) and equal_int(r["layer"],0) and equal_int(r["resident_sections"],SECTIONS))
    need(integer(r["window_revision"],1,MAX_I64)and integer(r["session_completed_native_draws"],1,MAX_I64))
    d=r["last_draw"];m=r["logical_bytes"];exact(d,DRAW);exact(m,MEM)
    for k,limit in zip(DRAW,(CELLS*6,CELLS*6,CELLS,SECTIONS,SECTIONS,SECTIONS,MAX_GPU*SECTIONS,SECTIONS)):
        need(integer(d[k],0,limit))
    faces=d["known_faces"];deferred=d["deferred_faces"];unsupported=d["unsupported_cells"];draws=d["draw_calls"];rebuilt=d["rebuilt_sections"];hits=d["cache_hits"];upload=d["upload_bytes"]
    need(faces+deferred<=(CELLS-unsupported)*6 and draws<=faces and (draws==0 and upload==0 if faces==0 else draws>0) and
         rebuilt+hits==SECTIONS and upload<=MAX_GPU*rebuilt and upload<=faces*144 and (hits!=0 or upload==faces*144)and upload%144==0)
    need(equal_int(m["resident_section_payload"],RESIDENT)and integer(m["peak_reserved_owner_payload"],RESIDENT,MAX_OWNER)and
        integer(m["peak_retained_owner_payload"],RESIDENT,18*8192)and integer(m["peak_encoded_input"],0,MAX_ENCODED)and
        integer(m["preflight_peak"],0,MAX_OWNER)and integer(m["owner_metadata_backing"],0,MAX_META))
    need(integer(m["cached_gpu_payload"],0,min(MAX_CACHED,faces*144))and integer(m["transient_gpu_payload"],0,MAX_GPU)and
        integer(m["scratch_vertex_backing"],0,MAX_GPU)and integer(m["cache_metadata_backing"],0,MAX_META)and
        m["cached_gpu_payload"]%144==0 and m["transient_gpu_payload"]%144==0 and m["scratch_vertex_backing"]%24==0)
    # Counters accepted but not retained, and do not infer time or motion.
    key=(r["app_version"],target,"all_hits" if rebuilt==0 else "all_rebuilt" if hits==0 else "mixed")
    return key,tuple(d[k]for k in DRAW),tuple(m[k]for k in MEM)
def aggregate(paths):
    need(0<len(paths)<=MAX_FILES);groups={};identities=set();rejected=0
    for path in paths:
        try:
            r,ident=read_report_with_identity(path);need(ident not in identities);identities.add(ident)
            key,d,m=parse(r);groups.setdefault(key,[]).append((d,m))
        except (Invalid,OSError,UnicodeError,ValueError,TypeError,RecursionError):rejected+=1
    rows=[];suppressed=0
    for (version,target,work),values in sorted(groups.items()):
        if len(values)<MIN_GROUP_REPORTS:suppressed+=len(values);continue
        def ranges(fields,which):
            return {k:{"min":min(x[which][i]for x in values),"max":max(x[which][i]for x in values)}for i,k in enumerate(fields)}
        rows.append({"app_version":version,"callback_target_hz":target,"last_draw_cache_work":work,"reports":len(values),
            "last_draw_ranges":ranges(DRAW,0),"logical_byte_ranges":ranges(MEM,1)})
    return {"schema_version":1,"scope":"original_generated_read_only_single_native_draw_snapshots",
        "reports_rejected":rejected,"reports_suppressed_small_groups":suppressed,"groups":rows,
        "note":"Descriptive ranges only; same path/scene/duration/device not established. Logical bytes are not additive physical RSS or GPU memory. No FPS or timing data."}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("files",type=Path,nargs="+")
    a=p.parse_args()
    try:out=aggregate(a.files)
    except Invalid:
        print(json.dumps({"status":"invalid_input"}));return 1
    print(json.dumps(out,sort_keys=True));return 0
if __name__=="__main__":raise SystemExit(main())
