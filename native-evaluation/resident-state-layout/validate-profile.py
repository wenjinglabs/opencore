#!/usr/bin/env python3
"""Exact logical owner and content parity across full actual allocation profile."""
import csv,sys
from pathlib import Path
a,b=[list(csv.DictReader(Path(x).open()))for x in sys.argv[1:]]
assert len(a)==len(b)==361
semantic=('kind','sections','phase','resident_payload_bytes','staged_payload_bytes','metadata_bytes','metadata_peak','owner_peak_retained','budget_current','budget_peak','slots','jobs','uniform','duplicate_exact','sparse_nonuniform','dense','dominant_cell_sum','digest')
for x,y in zip(a,b):
 assert all(x[k]==y[k]for k in semantic),(x['kind'],x['phase'])
 assert int(y['peak_live'])<=int(x['peak_live'])
 if int(x['sections'])>0:
  assert x['end_live']==y['end_live'],(x['kind'],x['phase'])
  if x['phase']=='cold-open':assert int(x['end_live'])==int(x['resident_payload_bytes'])+int(x['metadata_bytes'])+480
  if x['phase']=='drop':assert int(x['end_live'])==0
for kind in ('original-registry','builtin-registry','sample-pack'):
 x=next(x for x in a if x['kind']==kind and x['phase']=='construct');y=next(x for x in b if x['kind']==kind and x['phase']=='construct')
 assert int(x['end_live'])-int(y['end_live'])==12925 and int(x['alloc_requests'])-int(y['alloc_requests'])==233
 print(f'{kind}: retained {x["end_live"]}->{y["end_live"]}; allocations {x["alloc_requests"]}->{y["alloc_requests"]}; cumulative {x["cumulative_requested"]}->{y["cumulative_requested"]}')
d=[x for x in a if x['kind']=='original-distribution'];assert len(d)==16
print(f'Original 16 signed windows: {sum(int(x["sections"])for x in d)} sections; uniform {sum(int(x["uniform"])for x in d)}, sparse nonuniform {sum(int(x["sparse_nonuniform"])for x in d)}, dense {sum(int(x["dense"])for x in d)}, duplicate complete arrays excess {sum(int(x["duplicate_exact"])for x in d)}.')
print('PASS all361 actual allocation rows exact logical owner/payload/metadata/budget and content digest parity; candidate requested peaks never higher, no resident payload saving or owner metadata change. Both final owner drops zero requested live over starting state.')
