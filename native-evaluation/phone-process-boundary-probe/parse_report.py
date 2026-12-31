#!/usr/bin/env python3
"""Local bounded strict parser only; no transport, identity, or aggregation."""
import json
MAX_BYTES=4096
MAX_NS=120_000_000_000
MAX_CPU_MS=86_400_000
MAX_KIB=16*1024*1024
KEYS=set("schema_version kind elapsed_wall_ns process_cpu_ms thermal_status_start thermal_status_end memory_start memory_end sample_wall_ns_start sample_wall_ns_end sample_cpu_ms_start sample_cpu_ms_end".split())
MEM=set("pss_kib native_pss_kib private_dirty_kib native_heap_allocated_bytes".split())
def unique(pairs):
    out={}
    for k,v in pairs:
        if k in out:raise ValueError("duplicate key")
        out[k]=v
    return out
def invalid_constant(value):raise ValueError("non-JSON number")
def bound(v,lo,hi,unknown=False):
    if unknown and v is None:return
    if type(v) is not int or not lo<=v<=hi:raise ValueError("bounded integer")
def parse(raw):
    if not isinstance(raw,bytes) or not 0<len(raw)<=MAX_BYTES:raise ValueError("report bytes")
    try:
        r=json.loads(raw.decode("utf-8"),object_pairs_hook=unique,parse_constant=invalid_constant)
    except (UnicodeError,RecursionError,ValueError) as e:raise ValueError("JSON") from e
    if type(r) is not dict or set(r)!=KEYS or r["kind"]!="phone_process_boundaries" or type(r["schema_version"]) is not int or r["schema_version"]!=1:raise ValueError("scope")
    bound(r["elapsed_wall_ns"],1,MAX_NS);bound(r["process_cpu_ms"],0,MAX_CPU_MS)
    for role in ("start","end"):
        bound(r["thermal_status_"+role],0,6,True)
        bound(r["sample_wall_ns_"+role],0,MAX_NS)
        bound(r["sample_cpu_ms_"+role],0,MAX_CPU_MS)
        m=r["memory_"+role]
        if type(m) is not dict or set(m)!=MEM:raise ValueError("memory")
        for key in MEM:bound(m[key],0,MAX_KIB*(1024 if key.endswith("_bytes") else 1),True)
    return r
