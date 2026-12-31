#!/usr/bin/env python3
"""Strict actual aggregate comparison; no raw game data or imports."""
from pathlib import Path
import csv,hashlib,json,subprocess,sys,io
ROOT=Path(__file__).resolve().parent;ACTUAL=ROOT/'results/vanilla-line.json'
PIN='57a335476c2f72b8533ee4f89e88eafa79dc483ddf4d757c4c8fb85ae0b93243'
DEF_FIELDS={'closed_region_checks','exit_codes','initial','java_version','phases','scope','server_sha1'}
def no_dups(pairs):
 o={}
 for k,v in pairs:
  if k in o:raise ValueError('duplicate field')
  o[k]=v
 return o
def dist(x):
 assert type(x) is list and len(x)==7 and all(type(v) is int and 1<=v<=7 for v in x)
 return x
def main():
 assert len(sys.argv)==2,'usage: verify_line.py trusted-local-line-binary'
 raw=ACTUAL.read_bytes();assert hashlib.sha256(raw).hexdigest()==PIN
 d=json.loads(raw,object_pairs_hook=no_dups);assert set(d)==DEF_FIELDS and d['server_sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81'
 assert d['scope']=='authored seven persistent oak leaves, pinned vanilla 1.21.8 dedicated server, one log, randomTickSpeed=0; no players/rendering'
 assert d['java_version']=='openjdk version "21.0.13.1" 2026-11-17'
 assert type(d['exit_codes']) is list and all(type(x) is int for x in d['exit_codes']) and d['exit_codes']==[0,0]
 assert type(d['closed_region_checks']) is list and len(d['closed_region_checks'])==2
 for c in d['closed_region_checks']:
  assert type(c) is dict and set(c)=={'cells','distance_all_7','non_air'} and type(c['cells']) is int and c['cells']==110592 and c['distance_all_7'] is True and type(c['non_air']) is int and c['non_air']==7
 expected=[['initial','0']+list(map(str,dist(d['initial'])))]
 assert d['initial']==[7]*7 and type(d['phases']) is list and len(d['phases'])==2
 for p,(phase,n) in zip(d['phases'],(('add',10),('remove',20))):
  assert type(p) is dict and set(p)=={'name','samples'} and p['name']==phase and type(p['samples']) is list and len(p['samples'])==n
  for i,s in enumerate(p['samples']):
   assert type(s) is dict and set(s)=={'distance','offset'} and type(s['offset']) is int and s['offset']==i
   expected.append([phase,str(i)]+list(map(str,dist(s['distance']))))
 result=subprocess.run([sys.argv[1]],check=True,capture_output=True,timeout=10)
 assert len(result.stdout)<=4096 and result.stderr==b''
 actual=list(csv.reader(io.StringIO(result.stdout.decode('ascii'))));assert actual[0]==['phase','offset']+[f'd{i}' for i in range(1,8)]
 assert actual[1:]==expected
 # Native line runner itself asserts full scan/frontier equivalence on
 # every observation; this comparison uses exact pinned server aggregate.
 print(json.dumps({'status':'exact_controlled_reference_only','observations':len(expected),'distance_values':len(expected)*7,'closed_region_cells_audited_by_fixture':221184,'fixture_sha256':PIN,'server_sha1':d['server_sha1']},sort_keys=True))
if __name__=='__main__':main()
