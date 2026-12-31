#!/usr/bin/env python3
"""Strict existing private aggregate schema, controlled test clocks only."""
import hashlib,importlib.util,json,sys
from pathlib import Path
R=Path(__file__).resolve().parent;BASE=R.parent/'original-scene-owned-perf-report'/'analyze.py'
if hashlib.sha256(BASE.read_bytes()).hexdigest()!='3b04bd936dc1c03ecad081fdb155a16736ec62ed700dc136de223a6a54330e05':raise SystemExit('perf validator pin mismatch')
s=importlib.util.spec_from_file_location('perf',BASE);perf=importlib.util.module_from_spec(s);s.loader.exec_module(perf)
def validate(p):
 with p.open('rb') as f:b=f.read(16385)
 perf.req(len(b)<=16384 and b.endswith(b'\n'));lines=b.splitlines();perf.req(len(lines)==2)
 a,z=[json.loads(l,object_pairs_hook=perf.obj,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('constant')))for l in lines]
 perf.req(type(a)is dict and set(a)=={'type','report'} and a['type']=='actual_interactive_controlled_clocks')
 r=a['report'];perf.validate_report(r)
 perf.req(r['status']=='ok' and r['requested_accepted_swaps']==6 and r['operation_limit']==128 and r['window_limit_ns']==10_000_000_000 and r['accepted_swaps']==6 and r['distinct_source_fronts']==6 and r['successful_operations']==18 and r['draw_operations']==6 and r['step_operations']==6 and r['look_operations']==r['jump_operations']==0)
 perf.verify_timing_fixture(r,['step','draw','present_default']*6,[10]*18,[3]*18)
 perf.req(r['window_wall_ns']==530 and r['window_owner_thread_cpu_ns']==159 and r['buffer_width']==160 and r['buffer_height']==120 and r['accepted_color_read_write_logical_bytes']==921600)
 perf.req(type(z)is dict and set(z)=={'type','status','checks','valid_windows','invalid_or_aborted'} and z['type']=='end' and z['status']=='ok' and perf.ui(z['valid_windows'])==1 and perf.ui(z['invalid_or_aborted'])==7 and 100<=perf.ui(z['checks'])<=100000)
 return {'schema_version':1,'scope':'source_only_actual_interactive_host_controlled_clocks','valid_window':r,'checked_predicates':z['checks'],'invalid_or_aborted_no_report':z['invalid_or_aborted']}
if __name__=='__main__':
 try:print(json.dumps(validate(Path(sys.argv[1])),indent=2,sort_keys=True))
 except (OSError,ValueError,TypeError,KeyError,IndexError,UnicodeError,OverflowError) as e:print('interactive diagnostics report refused: '+type(e).__name__,file=sys.stderr);sys.exit(2)
