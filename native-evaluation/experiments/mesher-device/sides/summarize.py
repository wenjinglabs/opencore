#!/usr/bin/env python3
"""Validate and summarize balanced, complete A/B/C/D timing records."""
import csv,collections,itertools,statistics,sys
groups=collections.defaultdict(list)
with open(sys.argv[1]) as f:
 for row in csv.DictReader(f):
  groups[row['case']].append(row)
assert len(groups)==15
print('case,queries_per_arm_batch,rounds,a_ns_per_query,b_ns_per_query,c_ns_per_query,d_ns_per_query,d_vs_a_paired_pct,d_vs_b_paired_pct,d_vs_c_paired_pct,d_a_wins,d_b_wins,d_c_wins')
for case,rows in groups.items():
 n=len(rows)
 assert n>0 and n%24==0
 assert collections.Counter(r['order'] for r in rows)==dict.fromkeys(map(''.join,itertools.permutations('ABCD')),n//24)
 assert sorted(int(r['round']) for r in rows)==list(range(n))
 for key in ['queries','trace_checksum','callbacks_per_cycle','fixture_checksum']:
  assert len({r[key] for r in rows})==1
 q=int(rows[0]['queries'])
 a,b,c,d=[[int(r[x+'_thread_ns'])/q for r in rows]for x in 'abcd']
 median=statistics.median
 pct=lambda old:100*median([v/u-1 for u,v in zip(old,d)])
 wins=lambda old:sum(v<u for u,v in zip(old,d))
 print(','.join(map(str,[case,q,n]+[f'{median(x):.4f}'for x in [a,b,c,d]]+[f'{pct(x):.3f}'for x in [a,b,c]]+[wins(x)for x in [a,b,c]])))
