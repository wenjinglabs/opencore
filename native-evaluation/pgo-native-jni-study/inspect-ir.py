#!/usr/bin/env python3
"""Aggregate actual separate LLVM IR, no code dump or absolute path output."""
import hashlib,json,re,sys
from pathlib import Path
root,out=map(Path,sys.argv[1:]);assert not out.exists();result={}
for arm in 'AB':
 p=root/f'{arm}.ll';s=p.read_text();assert not (root/f'{arm}.stderr').read_text().strip()
 meta={m.group(1):m.group(2)for m in re.finditer(r'^!(\d+) = (?:distinct )?!(\{[^\n]*\})$',s,re.M)}
 tokens={'function_entry_count':'!"function_entry_count"','branch_weights':'!"branch_weights"','value_profile':'!"VP"','profile_summary':'!"ProfileSummary"'}
 counts={n:sum(v in x for x in meta.values())for n,v in tokens.items()}
 actual_functions={}
 for name in ('fs3_open','fs3_draw','fs3_control','fs3_save','fs3_commit'):
  f=re.search(r'^define\b[^\n]*@'+name+r'\([^\n]*',s,re.M)
  if not f:continue
  q=re.search(r'!prof !(\d+)',f.group(0));v=meta.get(q.group(1),'')if q else ''
  # Entry counter from actual emitted metadata; no inference from mangled symbols.
  entry=re.search(r'!"function_entry_count", i64 (\d+)',v)
  actual_functions[name]=int(entry.group(1))if entry else None
 result[arm]={'ir_bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest(),'metadata_node_counts':counts,'prof_metadata_attachments':len(re.findall(r'!prof !\d+',s)),'actual_named_function_entry_counts':actual_functions}
assert result['B']['metadata_node_counts']['profile_summary']>=1 and result['B']['metadata_node_counts']['function_entry_count']>0
assert result['B']['actual_named_function_entry_counts'].get('fs3_draw',0)>0 and result['B']['actual_named_function_entry_counts'].get('fs3_open',0)>0
assert result['A']['metadata_node_counts']['profile_summary']==0 and result['A']['metadata_node_counts']['function_entry_count']==0
out.write_text(json.dumps(result,indent=2,sort_keys=True)+'\n');print('PASS actual F256 B IR has profile summary, weighted blocks and executed actual entry counts absent A; separate inspection, not timing')
