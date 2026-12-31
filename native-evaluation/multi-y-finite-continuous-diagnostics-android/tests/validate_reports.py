#!/usr/bin/env python3
"""Strict local oracle, not a network receiver; exact version and no identifiers."""
import json,re,sys
from pathlib import Path
MAX=3_601
LIMIT=120_000_000_000
STEP=33_333_333
COMMON={"schema_version","kind","app_version","scope","clock","timing_scope","status"}
VALID=set("renderer_profile logical_width logical_height elapsed_ns chains accepted_swaps draws simulation_steps look_calls route_acquires missed_slots dropped_steps samples p50_ns p95_ns max_ns sum_ns".split())
REASONS=set("lifecycle authority refused clock fault time_cap in_flight no_frame inconsistent".split())
class Invalid(ValueError):pass
def require(ok):
 if not ok:raise Invalid("local report rejected")
def pairs(ps):
 d={}
 for k,v in ps:
  require(k not in d);d[k]=v
 return d
def integer(raw):
 require(re.fullmatch(r"0|[1-9][0-9]{0,11}",raw) is not None)
 return int(raw)
def badnum(x):raise Invalid("number")
def validate(raw):
 require(isinstance(raw,bytes) and 0<len(raw)<=2048 and raw.isascii())
 try:d=json.loads(raw,object_pairs_hook=pairs,parse_int=integer,parse_float=badnum,parse_constant=badnum)
 except (ValueError,TypeError,RecursionError) as e:raise Invalid("json") from e
 require(type(d) is dict and COMMON<=set(d))
 require(type(d["schema_version"]) is int and d["schema_version"]==1 and d["kind"]=="finite_continuous_local" and d["app_version"]=="0.26.0" and d["scope"]=="original_nwp2_continuous" and d["clock"]=="elapsed_realtime_ns" and d["timing_scope"]=="draw_dispatch_to_accepted_present_ui_receipt")
 if d["status"]=="invalid":
  require(set(d)==COMMON|{"reason"} and type(d["reason"]) is str and d["reason"] in REASONS)
  return d
 require(d["status"]=="ok" and set(d)==COMMON|VALID and all(type(d[k]) is int for k in VALID))
 n=d["samples"];wall=d["elapsed_ns"];s=d["simulation_steps"];p=d["p50_ns"];q=d["p95_ns"];mx=d["max_ns"];total=d["sum_ns"]
 require(1<=n<=MAX and 0<wall<=LIMIT and n==d["chains"]==d["draws"]==d["accepted_swaps"])
 require(d["renderer_profile"] in (0,1,2) and (d["logical_width"],d["logical_height"]) in {(160,120),(320,240),(512,384)})
 require(0<=s<=n and 0<=d["look_calls"]<=n and d["route_acquires"] in (0,1))
 require(0<=d["missed_slots"]<=wall//STEP+1-n and 0<=d["dropped_steps"]<=wall//STEP-s)
 require(0<=p<=q<=mx<=total<=wall and total>0)
 # Exact rank feasibility bounds for a sorted sample vector with those
 # three fixed ranks. Same ranks must report equal values.
 fixed={}
 for rank,value in (((n*50+99)//100,p),((n*95+99)//100,q),(n,mx)):
  require(rank not in fixed or fixed[rank]==value);fixed[rank]=value
 prev=rank0=lo=hi=0
 for rank,value in sorted(fixed.items()):
  lo+=(rank-rank0-1)*prev+value;hi+=(rank-rank0)*value
  prev=value;rank0=rank
 require(lo<=total<=hi)
 return d
def dump(x):return json.dumps(x,separators=(",",":")).encode()
def main(path):
 files=sorted(path.glob("*.json"));require(len(files)>=20)
 ok=invalid=host=mut=0
 for f in files:
  raw=f.read_bytes();d=validate(raw)
  if d["status"]=="ok":ok+=1;host+=f.name.startswith("host")
  else:invalid+=1
  def refuse(raw):
   nonlocal mut
   try:validate(raw);raise AssertionError((f.name,raw))
   except Invalid:mut+=1
  for key in d:
   x=dict(d);del x[key];refuse(dump(x))
   x=dict(d);x[key]=None;refuse(dump(x))
  for key,value in [("device","x"),("seed",41),("lease",1),("world_id","x"),("x",1),("samples_raw",[0]),("event_id","fake"),("app_version","0.27.0"),("app_version","0.24.0"),("kind","streaming_preview_snapshot"),("schema_version",True),("status","success")]:
   refuse(dump(dict(d,**{key:value})))
  refuse(raw+b"{}");refuse(b"\xef\xbb\xbf"+raw);refuse(raw[:-1]+b',"kind":"finite_continuous_local"}');refuse(b' '*2049)
  refuse(raw.replace(b'"schema_version":1',b'"schema_version":1.0'))
  refuse(raw.replace(b'"schema_version":1',b'"schema_version":1e0'))
  if d["status"]=="ok":
   for key,value in [("accepted_swaps",d["samples"]+1),("elapsed_ns",LIMIT+1),("p95_ns",d["max_ns"]+1),("sum_ns",d["elapsed_ns"]+1),("missed_slots",MAX+1),("dropped_steps",MAX+1),("samples",0),("logical_width",240),("renderer_profile",3),("reason","no_frame")]:
    refuse(dump(dict(d,**{key:value})))
  else:
   refuse(dump(dict(d,samples=1)));refuse(dump(dict(d,reason="exception/raw")))
 require(ok>=7 and invalid>=10 and host>=1)
 print(f"PASS exact local-only schema {ok} valid, {invalid} invalid no partial metrics, {host} real selected126 host sample(s), {mut} hostile shape/privacy/version rejects")
if __name__=="__main__":main(Path(sys.argv[1]))
