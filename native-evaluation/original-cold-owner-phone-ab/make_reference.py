#!/usr/bin/env python3
"""Create local expected exact semantic/oracle fields from trusted full host gate."""
import json,sys
r=json.load(open(sys.argv[1]));assert r['profile']=='full' and r['mode']=='timed' and r['report_valid'] and r['arch']=='x86_64' and len(r['workloads'])==13
res={k:r[k]for k in ('source_identity','baseline_scene_source','composed_recipe')}
res['full']=[{k:v for k,v in x.items()if k not in ('operations_per_sample','pairs')}for x in r['workloads']]
print(json.dumps(res,separators=(',',':'),sort_keys=True))
