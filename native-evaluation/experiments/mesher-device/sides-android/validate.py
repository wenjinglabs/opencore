#!/usr/bin/env python3
"""Check device raw triple rows against an exact same-profile host oracle CSV.
Does not authenticate device or prove physical execution, thermal state or timings.
"""
import csv,sys,itertools,collections
from pathlib import Path
def load(fn):
 with Path(fn).open(newline='') as f:
  reader=csv.DictReader(f)
  assert reader.fieldnames==['case','round','order','queries','a_thread_ns','b_thread_ns','c_thread_ns','trace_checksum','callbacks_per_cycle','fixture_checksum']
  fields=list(reader)
 assert len(fields)>0
 rows={}
 for r in fields:
  k=(r['case'],int(r['round']))
  assert k not in rows and None not in r
  assert all(int(r[x])>0 for x in ['queries','a_thread_ns','b_thread_ns','c_thread_ns'])
  assert int(r['callbacks_per_cycle'])>=0
  assert all(len(r[x])==16 and int(r[x],16)>=0 for x in ['trace_checksum','fixture_checksum'])
  rows[k]=r
 return rows
device=load(sys.argv[1]);host=load(sys.argv[2])
assert set(device)==set(host),'missing/extra cases or rounds'
fixed=['order','queries','trace_checksum','callbacks_per_cycle','fixture_checksum']
for k,r in device.items():
 assert all(r[f]==host[k][f] for f in fixed),f'fixture/order mismatch {k}'
print(f'PASS {len(device)} matched deterministic trace rows; CPU timing is device-reported only')
