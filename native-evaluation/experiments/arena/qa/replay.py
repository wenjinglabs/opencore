#!/usr/bin/env python3
"""Compile the named original arena methods verbatim alongside an original logical buffer model."""
from pathlib import Path
import argparse, hashlib, json, subprocess, tempfile, csv, io, sys
here=Path(__file__).resolve().parent
base='347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47'
def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def extract(s,name):
    import re
    m=re.search(r'^    (?:pub )?fn '+name+r'\(',s,re.M)
    if not m: raise AssertionError(name)
    # The closing brace at four-column indentation ends these single impl methods.
    return s[m.start():s.index('\n    }',m.end())+6]
def run(source,label,outdir,rustc,extra=None):
    text=source.read_text()
    decl=text[text.index('#[derive(',text.index('/// Free vertex ranges')):text.index('impl Arena {')]
    methods=['span','bytes','source_buffer','alloc','alloc_existing','alloc_moved','release','release_all','close','reopen','closing','grown','grow','trim','clear','prewarm','ceiling','take_spare','keep_spare','has_page','used']
    spare='pub fn set_spare_pressure(' in text
    if spare: methods+=['spare_bytes','set_spare_pressure','wants_spare']
    code=outdir/f'{label}.rs'
    scenarios=(here/'scenarios.rs').read_text()
    if spare:
        scenarios=scenarios.replace('keeps_spare:true,','keeps_spare:true,spare_pressure:false,')
        scenarios+='\nuse std::collections::VecDeque;\n'+text[text.index('const GRAVE_FRAMES:'):text.index('/// Drops `items` on a short-lived thread')]
    if extra: scenarios=scenarios.replace(' for n in ["unfit",',' run_extra();\n for n in ["unfit",')+'\n'+extra
    code.write_text((here/'shim_head.rs').read_text()+decl+'impl Arena {\n'+'\n'.join(extract(text,k) for k in methods)+'\n}\n'+scenarios)
    binary=outdir/label
    subprocess.run([rustc,'--edition','2024','-C','opt-level=2','-D','warnings',str(code),'-o',str(binary)],check=True)
    res=subprocess.check_output([str(binary)],text=True)
    return list(csv.DictReader(io.StringIO(res)))
def compare(old,new):
    assert len(old)==len(new)
    rows=[]
    for a,b in zip(old,new):
        assert a['case']==b['case'] and a['frames']==b['frames'] and a['digest']==b['digest'],(a,b)
        rows.extend([dict(policy='base',**a),dict(policy='candidate',**b)])
    o={x['case']:x for x in old};n={x['case']:x for x in new}
    val=lambda d,c,k:int(d[c][k])
    for c in ['exact_tail','closing','fallback_fit','sidecar_failure','rounded_fit','zero_and_limit','spare_and_slots','all_fail']:

        assert o[c]==n[c],(c,o[c],n[c])
    for c in ('unfit','future_regression','unfit_sources','interior_hole','oversized'):
        assert val(o,c,'copies_B')>val(n,c,'copies_B'),c
    assert val(n,'future_regression','end_pages')>val(o,'future_regression','end_pages')
    assert val(n,'future_regression','end_live_B')>val(o,'future_regression','end_live_B')
    assert val(o,'unfit_sources','copies_B')==24*(1<<20)+3*(1<<19)
    assert val(n,'unfit_sources','copies_B')==0
    assert val(o,'fallback_fit','fail_geom')==val(n,'fallback_fit','fail_geom')==2
    assert val(o,'source_max','fail_side')==val(n,'source_max','fail_side')==0
    assert val(o,'sidecar_failure','fail_side')==val(n,'sidecar_failure','fail_side')==1
    assert val(o,'all_fail','fail_geom')==val(n,'all_fail','fail_geom')==3
    assert val(o,'spare_and_slots','created')==val(n,'spare_and_slots','created')==2
    assert val(o,'closing','copies_B')==val(n,'closing','copies_B')==0
    reg=[(a,b)for a,b in zip(old,new) if a['case'].startswith(('regular_flight_','mixed_remesh_'))]
    assert len(reg)==16 and all(a==b for a,b in reg)
    tele=[int(b['copies_B'])-int(a['copies_B']) for a,b in zip(old,new) if a['case'].startswith('batch_teleport_')]
    assert len(tele)==8 and sum(v<0 for v in tele)==4 and sum(v==0 for v in tele)==4
    writer=csv.DictWriter(sys.stdout,fieldnames=list(rows[0]),lineterminator='\n');writer.writeheader();writer.writerows(rows)
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('baseline',type=Path);p.add_argument('candidate',type=Path);p.add_argument('--candidate-sha',required=True);p.add_argument('--rustc',default='rustc');a=p.parse_args()
    assert sha(a.baseline)==base and sha(a.candidate)==a.candidate_sha
    with tempfile.TemporaryDirectory() as d:
        compare(run(a.baseline,'baseline',Path(d),a.rustc),run(a.candidate,'candidate',Path(d),a.rustc))
