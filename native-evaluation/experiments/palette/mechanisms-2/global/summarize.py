import csv, statistics, sys, collections
groups=collections.defaultdict(list)
for r in csv.reader(open(sys.argv[1])):
    groups[r[0]].append(list(map(int,r[1:])))
print('cohort,pairs,base_CPU_ns/build,cand_CPU_ns/build,paired_CPU_delta_pct,faster_pairs,paired_wall_delta_pct')
for name, rows in groups.items():
    n=len(rows)
    ratios=[r[3]/r[2] for r in rows]
    med=statistics.median
    print(f'{name},{n},{med(r[2]/r[1] for r in rows):.0f},{med(r[3]/r[1] for r in rows):.0f},{(med(ratios)-1)*100:.1f},{sum(x<1 for x in ratios)},{(med(r[5]/r[4] for r in rows)-1)*100:.1f}')
