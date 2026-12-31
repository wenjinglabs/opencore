#!/usr/bin/env python3
import csv,sys
r=list(csv.DictReader(open(sys.argv[1])));assert len(r)==52
for a,t,d,f in zip(r[::4],r[1::4],r[2::4],r[3::4]):
 assert [x['variant']for x in (a,t,d,f)]==['A','T','D','F']
 for k in ('case','work','reps','sections','digest'):assert a[k]==t[k]==d[k]==f[k]
 for k in ('allocs','reallocs','cumulative_requested','peak_requested','end_live','begin_live'):assert a[k]==t[k] and d[k]==f[k]
print("PASS actual 13 work cases,52 requested-allocation rows: output/work all same; A=T and D=F exact allocation counts/backing")
