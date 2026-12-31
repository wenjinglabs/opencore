#!/usr/bin/env python3
import csv,sys
r=list(csv.DictReader(open(sys.argv[1])));assert len(r)==70
for c,d in zip(r[::2],r[1::2]):
 assert c['variant']=='C' and d['variant']=='D'
 for k in ('case','work','reps','sections','digest','allocs','reallocs','cumulative_requested','peak_requested','end_live','begin_live'):assert c[k]==d[k],(c['case'],c['work'],k,c[k],d[k])
print('PASS 35 exact C/D cases: all70 allocation rows equal work, output, alloc/realloc counts, cumulative and peak requested backing, begin/end live')
