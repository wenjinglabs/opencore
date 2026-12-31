#!/usr/bin/env python3
"""Independent illustrative allocator/accounting oracles; no GPU and no engine imports."""
from collections import defaultdict

def counterexample(skip, units=(16,24,8), ceiling=32, floor=8):
    # Run in MiB only because all requests on this trace are grain multiples.
    # Single arena, no failure/spill/spare/free; append-only means suffix=all free.
    p,trace,locations,copied=[],[],[],0
    for n in units:
        idx=next((i for i,(size,used) in enumerate(p) if size-used>=n),None)
        if idx is None and p and p[-1][0]<ceiling:
            c,u=p[-1]; g=min(max(c*2,c+n),ceiling)
            if (g-c>=n or g==ceiling) and (not skip or g-u>=n):
                trace.append((c,g)); copied+=c; p[-1]=(g,u)
                if g-u>=n: idx=len(p)-1
        if idx is None:
            cap=max(n,floor); p.append((cap,0)); idx=len(p)-1
        c,u=p[idx]; locations.append((idx,u)); p[idx]=(c,u+n)
    return trace,locations,copied,p
def run_counterexample():
    base=counterexample(False)
    test=counterexample(True)
    assert base==([(16,32)],[(0,0),(1,0),(0,16)],16,[(32,24),(24,24)]),base
    assert test==([(24,32)],[(0,0),(1,0),(1,24)],24,[(16,16),(32,32)]),test
    print('full16 -> request24 -> request8 (MiB): copies baseline 16, candidate 24; final capacity baseline 56, candidate 48')

def ledger_example():
    # Logical buffer size, unique allocation-resource ID, not page number.
    sizes={'old_geom':16,'old_src':4,'new_geom':32,'new_src':8}
    groups=defaultdict(set)
    names=['live_geom','live_src','spare','allocation','grave','worker','encoder','submitted']
    def counts():
        groups_now={g:set(groups[g]) for g in names}
        # Mutually exclusive reporting classes, ownership first, command-only last.
        owner=set()
        for g in names[:6]:
            assert owner.isdisjoint(groups_now[g]),(g,owner,groups_now[g])
            owner.update(groups_now[g])
        all_ids=set.union(owner,*[groups_now[g] for g in names[6:]])
        mem=lambda a:sum(sizes[x] for x in a)
        return mem(owner),mem(all_ids-owner),mem(all_ids)
    groups['spare'].add('old_geom'); assert counts()==(16,0,16)
    groups['spare'].clear(); groups['live_geom'].add('old_geom'); groups['live_src'].add('old_src'); assert counts()==(20,0,20)
    # Growth obtains new geometry and optional sidecar while old geometry+sidecar alive.
    groups['allocation'].update(('new_geom','new_src'))
    assert counts()==(60,0,60)
    groups['encoder'].update(sizes)
    groups['allocation'].clear(); groups['live_geom']={'new_geom'}; groups['live_src']={'new_src'}
    assert counts()==(40,20,60)
    groups['submitted']=groups.pop('encoder')
    assert counts()==(40,20,60)
    # Simulate empty-page removal after previously recorded work: returned geometry
    # enters Graveyard; sidecar is not returned by trim/clear.
    groups['live_geom'].clear(); groups['live_src'].clear(); groups['grave']={'new_geom'}
    assert counts()==(32,28,60)
    groups['worker']=groups.pop('grave')       # age-out != GPU completion
    assert counts()==(32,28,60)
    groups['worker'].clear(); assert counts()==(0,60,60)
    groups['submitted'].clear(); assert counts()==(0,0,0)
    print('shadow-ledger sample (MiB): grow overlap 60; ownership after swap 40, command-only 20; geometry grave 32, command-only 28; unique total never 92')

if __name__=='__main__':
    run_counterexample()
    ledger_example()
