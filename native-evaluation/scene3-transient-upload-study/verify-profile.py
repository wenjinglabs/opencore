#!/usr/bin/env python3
"""Exact trace reduction, no timing inference."""
from pathlib import Path
import csv,sys
assert len(sys.argv)==3
def read(p):
 with Path(p).open() as f:return list(csv.DictReader(f))
a,b=map(read,sys.argv[1:]);assert len(a)==len(b)==20
labels=['cold','stationary1','stationary2','aim','crafted','placed','edited_stay','far','far_stay','return']
assert [(x['profile'],x['stage'])for x in a]==[(p,l)for p in ('0','1')for l in labels]
removed=0
for x,y in zip(a,b):
 assert x.keys()==y.keys()
 d={k for k in x if x[k]!=y[k]};assert d<={'bind_array','same_bind'}
 if x['profile']=='1':
  assert int(x['bind_array'])-int(y['bind_array'])==17 and x['same_bind']=='17' and y['same_bind']=='0'
  assert x['data_calls']=='18' and x['same_size_same_vbo']=='0' and x['sub_calls']=='0'
  removed+=17
 else:assert not d
print('PASS exact 20 trace rows; cache10 unchanged; diagnostic10 170 redundant binds removed; every other traced counter, receipt and pixel SHA identical')
