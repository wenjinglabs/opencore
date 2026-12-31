#!/usr/bin/env python3
import csv,sys
r=list(csv.DictReader(open(sys.argv[1])));assert len(r)==108
for c,d,e in zip(r[::3],r[1::3],r[2::3]):
 assert [x['variant']for x in (c,d,e)]==['C','D','E']
 for k in ('case','work','reps','sections','digest','allocs','reallocs','cumulative_requested','peak_requested','end_live','begin_live'):assert c[k]==d[k]==e[k]
print("PASS all108 allocator rows;36 C/D/E exact work, output, counts, cumulative/peak/begin/end requested")
