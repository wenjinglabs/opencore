#!/usr/bin/env python3
"""Strict deterministic aggregate from two untimed actual parity runs."""
import csv, hashlib, json, pathlib, sys
if len(sys.argv)!=3:raise SystemExit("usage: summarize.py AFFINITY5.csv AFFINITY8.csv")
a,b=[pathlib.Path(x).read_bytes() for x in sys.argv[1:]]
assert a==b,"exact repeat mismatch"
rows=list(csv.DictReader(a.decode().splitlines()))
nums=('width height control_ops pixels color_mismatches depth_mismatches depth_delta_gt256 max_depth_delta first_private_depth first_direct_depth accepted_swap private_bytes default_bytes direct_private_bytes color_copy_bytes sections draws upload_bytes').split()
expected={(w,h,m,p)for w,h in [(160,120),(257,193),(512,512)]for m in ('diag','cache')for p in ('static','mixed','contact')}
seen=set();by_profile={}
for row in rows:
 assert set(row)==set(nums)|{'requested_mode','profile'}
 for n in nums:row[n]=int(row[n])
 w,h,m,p=[row[n]for n in ('width','height','requested_mode','profile')]
 key=(w,h,m,p);assert key in expected and key not in seen;seen.add(key)
 px=w*h;assert row['pixels']==px
 assert row['control_ops']==(0 if p=='static' else 12)
 assert row['color_mismatches']==0 and 0<row['depth_mismatches']<=px
 assert 0<=row['depth_delta_gt256']<=row['depth_mismatches']
 assert row['max_depth_delta']>=abs(row['first_private_depth']-row['first_direct_depth'])>0
 assert row['accepted_swap']==0
 assert row['private_bytes']==px*16 and row['default_bytes']==px*8 and row['direct_private_bytes']==0 and row['color_copy_bytes']==px*8
 assert row['sections']==row['draws']==18 and row['upload_bytes']==920592
 k=f"{w}x{h}/{p}"
 comparable={k:v for k,v in row.items()if k!='requested_mode'}
 if k in by_profile:assert by_profile[k]==comparable
 else:by_profile[k]=comparable
assert seen==expected
out={'decision':'reject_exact_depth_parity','timing_run':False,'paired_scenarios_per_affinity':len(rows),'affinities':[5,8],'repeat_csv_sha256':hashlib.sha256(a).hexdigest(),'candidate_accepted_swaps_per_affinity':sum(r['accepted_swap']for r in rows),
 'rendered_pixels_per_affinity':sum(r['pixels']for r in rows),'color_mismatches_per_affinity':sum(r['color_mismatches']for r in rows),
 'depth_mismatches_per_affinity':sum(r['depth_mismatches']for r in rows),'depth_delta_gt256_per_affinity':sum(r['depth_delta_gt256']for r in rows),'max_raw_u32_depth_delta':max(r['max_depth_delta']for r in rows),
 'cases':by_profile}
assert out['rendered_pixels_per_affinity']==1985670
assert out['depth_mismatches_per_affinity']==455280
assert out['depth_delta_gt256_per_affinity']==43182
assert out['max_raw_u32_depth_delta']==768
print(json.dumps(out,indent=2,sort_keys=True))
