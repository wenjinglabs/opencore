#!/usr/bin/env python3
"""Isolated offline, privacy-minimized projection of explicit local authored
snapshot/replay exports. No queue, persistence, HTTP, endpoints, upload,
version relabeling or automatic action. Reuse exact reviewed validators.
"""
from __future__ import annotations
import argparse
from collections import defaultdict
import hashlib
import hmac
import json
import secrets
from pathlib import Path
import sys
import types

ROOT=Path(__file__).resolve().parent
BASE=ROOT.parent/"voxel-opt/triage"
MAX_FILES=256
MIN_GROUP=3
MIN_P95=20
# Exact .24 source and independently reviewed prospective .25 local validator
# overlay bytes. .25 is local only; original Worker .24 schema untouched.
PINS={
 "triage.py":("ae019e85a3b7023f411c52a21cc87dfa2fdc395aa188ba2f285321387fdb8703","8908d94b4cc8962147482ac12e084687413abb954a35e1b167b91f7b65a3b74c",3),
 "streaming_snapshot.py":("4c712434bb95d4b0aabf2c94fb71274f642c05402a5b2047ef075d160184f991","0c6b56368034422a8ce0e45dc302a3e7c9060cb5a69ef96bda37c13e61678706",1),
 "streaming_plan_replay.py":("e7142ddea9be3d459982b49bb1e14e500b8be07517554e6dc5dba29d031549a6","7be146b67e19d8def38f9b42b576154b4b456a5fbf84931b32cd065defdb6068",1),
}
WORKER_SHA="6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1"
RELEASED_SNAP=frozenset("0.%d.0"%v for v in range(17,25))
RELEASED_REPLAY=frozenset("0.%d.0"%v for v in range(18,25))
SNAP_FIELDS=(
 "last_draw_known_faces","last_draw_deferred_faces","last_draw_unsupported_cells",
 "last_draw_rebuilt_sections","last_draw_cache_hits","last_draw_upload_bytes",
 "peak_reserved_owner_payload_bytes","peak_retained_owner_payload_bytes",
 "cached_logical_gpu_payload_bytes","scratch_vertex_backing_bytes",
)
REPLAY_FIELDS=(
 "elapsed_wall_ns","named_frame_dispatch_ns_per_planned_tick_floor",
 "move_dispatch_wall_sum_ns","verify_dispatch_wall_sum_ns",
 "max_last_verified_draw_upload_bytes",
 "max_last_verified_draw_cached_logical_gpu_payload_bytes",
 "max_last_verified_draw_scratch_vertex_backing_bytes",
)
class Rejected(ValueError):pass
def require(ok):
    if not ok:raise Rejected("rejected")
def digest(b):return hashlib.sha256(b).hexdigest()

def pin_source(name,local25):
    before,after,occurrences=PINS[name]
    f=BASE/name
    b=f.read_bytes()
    require(0<len(b)<=128*1024 and digest(b)==before)
    if local25:
        # Byte-exact single literal allowlist extension used by the prior
        # independent .25 local preparation, no change to input reports.
        require(b.count(b'"0.24.0"')==occurrences)
        b=b.replace(b'"0.24.0"',b'"0.24.0","0.25.0"')
        require(digest(b)==after)
    return b

def module(name,raw,filename):
    m=types.ModuleType(name)
    # Known pinned source only, not arbitrary input/executable files.
    m.__file__=filename
    sys.modules[name]=m
    exec(compile(raw,filename,"exec"),m.__dict__)
    return m

def validators(local25=False):
    require(type(local25)is bool)
    # Snapshot imports its existing shared Python validator base. Load the
    # exact checked source in transient isolated modules; no pycache output.
    require(digest((ROOT.parent/"native-preview-telemetry/src/schema.mjs").read_bytes())==WORKER_SHA)
    suffix="_local025" if local25 else "_released024"
    old=sys.modules.get("triage")
    try:
        t=module("_oc_private_base"+suffix,pin_source("triage.py",local25),"<pinned-triage>")
        sys.modules["triage"]=t
        snap=module("_oc_private_snapshot"+suffix,pin_source("streaming_snapshot.py",local25),"<pinned-snapshot-validator>")
    finally:
        if old is None:sys.modules.pop("triage",None)
        else:sys.modules["triage"]=old
    replay=module("_oc_private_replay"+suffix,pin_source("streaming_plan_replay.py",local25),"<pinned-replay-validator>")
    return snap,replay

def policy(version,allowed,local25):
    return type(version)is str and (version in allowed or local25 and version=="0.25.0")
def project(r,snap,replay,local25,ephemeral_key):
    # strict JSON parsed with duplicate/lexical/long bounds first; do not
    # reconstruct/relabel user-supplied JSON. All extra fields fail existing
    # exact schema validators. No raw report/event body retained or emitted.
    require(type(r)is dict)
    kind=r.get("kind");version=r.get("app_version")
    if kind=="streaming_preview_snapshot":
        require(policy(version,RELEASED_SNAP,local25))
        key,d,m=snap.parse(r)
        # Drop window_revision, session_completed_native_draws, every
        # other unneeded metric. Conservative duplicate projection collapse.
        D=dict(zip(snap.DRAW,d));M=dict(zip(snap.MEM,m))
        return ("snapshot",key,tuple(D[k]for k in ("known_faces","deferred_faces","unsupported_cells","rebuilt_sections","cache_hits","upload_bytes"))+
                tuple(M[k]for k in ("peak_reserved_owner_payload","peak_retained_owner_payload","cached_gpu_payload","scratch_vertex_backing")))
    if kind=="streaming_plan_replay":
        require(policy(version,RELEASED_REPLAY,local25))
        p=replay.parse(r)
        ver,variant,contract,plan,target,ticks,steps,moves=p.key
        if not p.valid:
            # Never retain plan hash/route or invalid timing; use progress
            # counts only transiently for conservative duplicate suppression.
            return ("invalid",(ver,target,p.reason),(ticks,steps,moves,p.frames,p.verified))
        # Private grouping input uses exact validated claimed plan and
        # visible shape. Retain only an ephemeral per-invocation keyed
        # fingerprint in memory, not raw hash/shape, stable pseudonym or
        # per-step contents. The fingerprint is never returned or stored;
        # equality is cryptographic grouping, not route/device attestation.
        shape=tuple(s.signature for s in p.steps)
        grouping=json.dumps((p.key,shape),ensure_ascii=True,separators=(",",":")).encode("ascii")
        token=hmac.digest(ephemeral_key,b"plan\0"+grouping,"sha256")
        valid_key=(ver,target,token)
        j={n:i for i,n in enumerate(replay.DRAW)}
        vals=(p.elapsed,sum(s.wall[1]for s in p.steps)//ticks,
              sum(s.wall[2]for s in p.steps),sum(s.wall[3]for s in p.steps),
              max(s.draw[j["upload_bytes"]]for s in p.steps),
              max(s.draw[j["cached_logical_gpu_payload_bytes"]]for s in p.steps),
              max(s.draw[j["scratch_vertex_backing_bytes"]]for s in p.steps))
        return ("valid",valid_key,vals)
    raise Rejected("unsupported_kind")

def quantile(values,p):
    require(0<len(values)<=MAX_FILES and p in (50,95))
    # Nearest-rank percentile, exact integer times/bytes.
    return sorted(values)[(p*len(values)+99)//100-1]
def medians(rows,fields):
    return {f:quantile([r[i]for r in rows],50)for i,f in enumerate(fields)}
def p95(rows,fields):
    return {f:quantile([r[i]for r in rows],95)for i,f in enumerate(fields)}
def aggregate(paths,local25=False):
    require(type(paths)in(list,tuple) and 1<=len(paths)<=MAX_FILES)
    snap,replay=validators(local25)
    sn=defaultdict(set);va=defaultdict(set);inv=defaultdict(set)
    # Never expose/retain grouping or file fingerprints beyond invocation.
    ephemeral_key=secrets.token_bytes(32)
    files=set();rejected=dupf=dupp=0
    for path in paths:
        # Explicit files only; no directory recursion, no arbitrary path
        # matching. Existing bounded POSIX reader no-follow/nonblock.
        try:
            raw,fid=replay.read_regular(path)
            token=hmac.digest(ephemeral_key,b"file\0"+("%d:%d"%fid).encode("ascii"),"sha256")
            if token in files:
                dupf+=1;continue
            files.add(token)
            obj=replay.strict_json(raw)
            kind,key,vals=project(obj,snap,replay,local25,ephemeral_key)
            groups={"snapshot":sn,"valid":va,"invalid":inv}[kind]
            rows=groups[key]
            if vals in rows:dupp+=1
            else:rows.add(vals)
        except (Rejected,snap.Invalid,replay.Invalid,ValueError,TypeError,UnicodeError,OSError,OverflowError,RecursionError,KeyError):
            rejected+=1
        finally:
            # Release references to raw user input each iteration; this is
            # not a secure-memory erasure claim. Nothing written to disk.
            raw=None;obj=None;fid=None
    sr=[];supp_snap=0
    for (ver,target,work),rows in sorted(sn.items()):
        if len(rows)<MIN_GROUP:supp_snap+=len(rows)
        else:sr.append({"app_version":ver,"callback_target_hz":target,"last_draw_cache_work":work,
                        "distinct_projected_reports":len(rows),"group_median":medians(rows,SNAP_FIELDS)})
    # Compute within exact matched claimed plan+visible shape only. Then
    # aggregate medians over eligible homogeneous groups without exposing
    # hash/shape/pseudonymous group ID or mixing per-report timing samples.
    by_public=defaultdict(list);supp_valid=0
    for (ver,target,_ephemeral_token),rows in va.items():
        if len(rows)<MIN_GROUP:supp_valid+=len(rows);continue
        # Use only release and callback target as public grouping dimensions.
        entry=(len(rows),medians(rows,REPLAY_FIELDS),p95(rows,REPLAY_FIELDS) if len(rows)>=MIN_P95 else None)
        by_public[(ver,target)].append(entry)
    vr=[]
    def range_of(dicts):
        if not dicts:return None
        return {f:{"min":min(d[f]for d in dicts),"max":max(d[f]for d in dicts)}for f in REPLAY_FIELDS}
    for (ver,target),groups in sorted(by_public.items()):
        sufficiently_large=[g[2]for g in groups if g[2]is not None]
        vr.append({"app_version":ver,"callback_target_hz":target,
                   "eligible_exact_claimed_plan_shape_groups":len(groups),
                   "distinct_projected_reports_in_eligible_groups":sum(g[0]for g in groups),
                   "bounds_of_group_medians":range_of([g[1]for g in groups]),
                   "groups_with_at_least_20_distinct_projected_reports":len(sufficiently_large),
                   "bounds_of_group_p95":range_of(sufficiently_large)})
    # Invalid report timing absent by strict parser. Rare failure reasons
    # suppressed within public version/target/reason; no progress or shape
    # exposed and no inferred crash rate.
    ir=[];supp_invalid=0
    for (ver,target,reason),rows in sorted(inv.items()):
        if len(rows)<MIN_GROUP:supp_invalid+=len(rows);continue
        ir.append({"app_version":ver,"callback_target_hz":None if target==-1 else target,
                   "reason":reason,"distinct_projected_invalid_reports":len(rows)})
    return {"schema_version":1,"scope":"local_privacy_minimized_snapshot_and_replay_triage_no_queue",
            "version_policy":"released_024_plus_reviewed_local_025" if local25 else "released_through_024",
            "files_submitted":len(paths),"files_rejected":rejected,"duplicate_files":dupf,
            "duplicate_projected_contents":dupp,"privacy_min_group_distinct_projection":MIN_GROUP,
            "minimum_group_distinct_projection_for_p95":MIN_P95,
            "suppressed_distinct_snapshot_projections":supp_snap,
            "suppressed_distinct_valid_replay_projections":supp_valid,
            "suppressed_distinct_invalid_replay_projections":supp_invalid,
            "snapshot_groups":sr,"replay_matched_group_bounds":vr,"invalid_reason_groups":ir,
            "note":"Offline descriptive aggregate only. No upload, endpoint, queue, report body, plan hash, coordinates, path, UUID, session counters, individual timings or per-step values retained in output. Distinct projections are not unique devices/users or independent runs. Snapshot logical bytes are not additive RSS/GPU physical memory; replay wall dispatch averages are not FPS/CPU/GPU time. Ephemeral keyed claimed-plan/shape grouping is not route attestation. No same-device/scene/thermal/power/causal comparison. Invalid has no timings or crash denominator. .25 local inclusion does not change receiver approval."}

class Parser(argparse.ArgumentParser):
    def error(self,message):raise Rejected("invalid_arguments")
def main(argv=None):
    p=Parser(description=__doc__)
    p.add_argument("--include-reviewed-local-025",action="store_true",help="Explicit local-only .25 validation; does not admit at Worker")
    p.add_argument("files",nargs="+",type=Path)
    try:
        a=p.parse_args(argv);out=aggregate(a.files,a.include_reviewed_local_025)
    except (Rejected,ValueError,TypeError,OverflowError,UnicodeError,OSError,RecursionError,KeyError):
        print('{"schema_version":1,"status":"rejected","reason":"invalid_batch"}');return 2
    print(json.dumps(out,ensure_ascii=True,sort_keys=True,separators=(",",":"),allow_nan=False));return 0
if __name__=="__main__":raise SystemExit(main())
