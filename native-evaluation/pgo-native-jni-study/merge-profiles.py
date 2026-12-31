#!/usr/bin/env python3
"""Verify exact LLVM22 tool, all actual raw input records, merge once, report coverage."""
from collections import defaultdict
from pathlib import Path
import hashlib,json,re,subprocess,sys
assert len(sys.argv)==4,'usage: merge-profiles.py LLVM_PROFDATA STABLE_PREP SUMMARY_JSON'
llvm,root,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);assert hashlib.sha256(llvm.read_bytes()).hexdigest()=='0b5537f7424b6d1f81ab5845c81aafe71dd1c97a46d60dadfbfa71b0a4fd0aab'
version=subprocess.check_output([str(llvm),'--version'],text=True);assert 'LLVM version 22.1.6-rust-1.97.0-stable'in version
raw=root/'raw';files=sorted(raw.glob('*.profraw'));assert files and all(p.is_file()and not p.is_symlink()and 0<p.stat().st_size<64*1024*1024 for p in files)
assert (root/'train').is_dir() and not (root/'merged.profdata').exists() and not out.exists()
def run(*args):
 r=subprocess.run([str(llvm),*map(str,args)],text=True,capture_output=True,check=True);assert not r.stderr.strip(),r.stderr[:300];return r.stdout
def summary(s):
 assert 'Instrumentation level: IR ' in s
 return {k:int(re.search(r'^'+label+r': (\d+)$',s,re.M).group(1))for k,label in [('functions','Total functions'),('blocks','Total number of blocks'),('max_function_count','Maximum function count'),('total_count','Total count')]}
routes=defaultdict(lambda:{'files':0,'bytes':0,'total_count':0,'inputs_sha256':[]})
for f in files:
 match=re.fullmatch(r'(.+)-\d+-\d+_\d+\.profraw',f.name);assert match,f.name;label=match.group(1);value=summary(run('show',f));assert value['functions']>0 and value['total_count']>0
 x=routes[label];x['files']+=1;x['bytes']+=f.stat().st_size;x['total_count']+=value['total_count'];x['inputs_sha256'].append(hashlib.sha256(f.read_bytes()).hexdigest())
labels={'legacy-creative','typed-slot','typed-inspector','typed-viewer','stream','manifest','swd1','finite-legacy-create','finite-legacy-reopen','editable-3d','finite-3d','finite-profiles','original-3d'};assert set(routes)==labels
merged=root/'merged.profdata';run('merge','--failure-mode=any','-o',merged,*files)
s=run('show','--all-functions','--counts',merged);v=summary(s);assert v['total_count']>0
# Count every emitted function record with one or more nonzero block
# counters. Internal CGU-qualified record names allow per-root attribution;
# global symbols are recorded separately, not assigned by guessed mangling.
counts=defaultdict(lambda:{'functions':0,'nonzero_functions':0,'blocks':0,'nonzero_blocks':0,'total_count':0});name=None
for line in s.splitlines():
 if re.match(r'^  \S.*:$',line):name=line.strip()[:-1]
 elif line.startswith('    Block counts: '):
  assert name is not None;vals=json.loads(line.split(': ',1)[1]);assert all(type(x)is int and x>=0 for x in vals)
  hit=re.match(r'^([A-Za-z0-9_]+)\.[a-f0-9]+-cgu\.\d+;',name);key=hit.group(1)if hit else 'global_or_unqualified'
  q=counts[key];q['functions']+=1;q['nonzero_functions']+=int(any(vals));q['blocks']+=len(vals);q['nonzero_blocks']+=sum(x>0 for x in vals);q['total_count']+=sum(vals);name=None
assert sum(x['functions']for x in counts.values())==v['functions'] and sum(x['blocks']for x in counts.values())==v['blocks'] and sum(x['total_count']for x in counts.values())==v['total_count']
# Explicitly check actual exported native entry records that must appear
# and execute, even if globally unqualified.
for sym in ('voxel_frame','fs3_open','fs3_draw'):
 matches=re.findall(r'^  '+sym+r':\n(?:    .*\n)*?    Block counts: (\[[^\n]*\])',s,re.M);assert matches and any(any(json.loads(z))for z in matches),sym
result={'schema':1,'tool_version':'22.1.6-rust-1.97.0-stable','raw_files':len(files),'raw_bytes':sum(f.stat().st_size for f in files),'merged_bytes':merged.stat().st_size,'merged_sha256':hashlib.sha256(merged.read_bytes()).hexdigest(),'summary':v,'covered_by_cgu_prefix':dict(counts),'routes':dict(routes)}
out.write_text(json.dumps(result,indent=2,sort_keys=True)+'\n');print('PASS exact actual raw',len(files),'merge/functions/blocks',v,'coverage',sum(x['nonzero_functions']for x in counts.values()))
