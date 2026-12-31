#!/usr/bin/env python3
"""Independent strict wrapper + pinned owned EGL report arithmetic/privacy gate."""
import argparse,hashlib,importlib.util,json,sys
from pathlib import Path
R=Path(__file__).resolve().parent;BASE=R.parent/'original-scene-owned-perf-report'/'analyze.py'
if hashlib.sha256(BASE.read_bytes()).hexdigest()!='3b04bd936dc1c03ecad081fdb155a16736ec62ed700dc136de223a6a54330e05':
 raise SystemExit('owned perf schema checker pin mismatch')
spec=importlib.util.spec_from_file_location('frozen_owned_perf_analyzer',BASE);perf=importlib.util.module_from_spec(spec);spec.loader.exec_module(perf)
NAMES=['actual_owner_profile0_real_clocks','actual_owner_profile1_controlled_clocks','actual_accepted_then_stale_postcheck',
       'existing_queue_cap_refusal','actual_egl_fault','pause_before_owner_call','actual_unsupported_shift',
       'actual_native_then_synthetic_postcheck_denial','actual_pause_after_seal_before_ui_publication',
       'existing_queued_cancel_before_execution','failed_clock_does_not_veto_actual_command',
       'actual_owner_stop_during_synthetic_prehook']
REASONS=['scope_revoked','owner_delivery','native_status','scope_revoked','operation_kind','owner_delivery',
         'scope_revoked','owner_delivery','clock','owner_delivery']
def read(path):
 with path.open('rb')as f:b=f.read(128*1024+1)
 perf.req(len(b)<=128*1024 and b.endswith(b'\n'))
 lines=b.splitlines();perf.req(len(lines)==len(NAMES)+1)
 rows=[]
 for line in lines:
  perf.req(0<len(line)<=16384);x=json.loads(line,object_pairs_hook=perf.obj,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite')))
  perf.req(type(x)is dict);rows.append(x)
 return rows
def validate(path):
 rows=read(path);valid=[]
 for i,(entry,name)in enumerate(zip(rows,NAMES)):
  perf.req(set(entry)=={'type','report'}and entry['type']==name);r=entry['report'];perf.validate_report(r)
  if i<2:
   perf.req(r['status']=='ok'and r['render_profile']==i and r['buffer_width']==160 and r['buffer_height']==120 and
            r['successful_operations']==16 and r['accepted_swaps']==6 and r['distinct_source_fronts']==4 and r['draw_operations']==4 and
            r['step_operations']==4 and r['look_operations']==1 and r['jump_operations']==1 and r['accepted_color_read_write_logical_bytes']==921600)
   if i==1:
    seq=['step','look','draw','present_default','present_default','step','draw','present_default',
         'step','jump','draw','present_default','present_default','step','draw','present_default']
    perf.verify_timing_fixture(r,seq,[10]*16,[3]*16)
    # start clock; begin, stop and final acknowledgement clock for each
    # command. Last stop precedes final ack => 47 intervals.
    perf.req(r['window_wall_ns']==470 and r['window_owner_thread_cpu_ns']==141 and r['diagnostic_draws']==4)
   valid.append(r)
  else:perf.req(r['status']=='invalid'and r['reason']==REASONS[i-2])
 end=rows[-1];perf.req(set(end)=={'type','status','checks','invalid_windows','explicit_armed_windows','actual_ui_receipts_taken','actual_ui_accepted_swaps'}and end['type']=='end'and end['status']=='ok')
 perf.ui(end['checks'],100,100000);perf.req(perf.ui(end['invalid_windows'])==len(REASONS)and perf.ui(end['explicit_armed_windows'])==len(NAMES));perf.req(perf.ui(end['actual_ui_receipts_taken'])==71 and perf.ui(end['actual_ui_accepted_swaps'])==26)
 return {'schema_version':1,'scope':'source_only_owned_owner_postcheck_observer_host','valid_windows':valid,
         'invalid_windows':end['invalid_windows'],'actual_ui_receipts_taken':end['actual_ui_receipts_taken'],
         'actual_ui_accepted_swaps':end['actual_ui_accepted_swaps'],'checked_predicates':end['checks']}
def main():
 p=argparse.ArgumentParser();p.add_argument('report',type=Path);a=p.parse_args()
 try:print(json.dumps(validate(a.report),indent=2,sort_keys=True))
 except (OSError,ValueError,TypeError,KeyError,OverflowError,UnicodeError)as e:print('owner diagnostics report rejected: '+type(e).__name__,file=sys.stderr);return 2
 return 0
if __name__=='__main__':sys.exit(main())
