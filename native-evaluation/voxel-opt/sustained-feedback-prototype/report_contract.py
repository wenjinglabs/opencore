#!/usr/bin/env python3
"""Strict current encoder shape from actual isolated Java session, no production schema changes."""
from pathlib import Path
import shutil,subprocess,tempfile,json
here=Path(__file__).resolve().parent
fixture=r'''
package io.opencore.voxelpreview;
import io.opencore.voxelpreview.SustainedTiming.*;
final class ReportFixture {
 public static void main(String[] args){
    long second=SustainedTiming.SECOND,start=second;
    Scope scope=new Scope(Storage.TYPED_VXS2,Renderer.TYPED_BASELINE,1080,720,30);
    SustainedTiming s=new SustainedTiming();s.start(start,1,scope,30);Object run=s.runIdentity();
    for(int i=0;i<900;i++)s.successfulCallback(start+i*(second/30),1,i%4==3,1_000_000,-1);
    s.stop(start+30*second,1);
    ResourceWindow w=new ResourceWindow();w.begin(run,start,start+30*second,true);
    w.complete(w.request(run,start),start+1,0,512);w.complete(w.request(run,start+10*second),start+10*second+1,2,-1);
    ResourceWindow.Summary r=w.close(run,true,s.result().endNs);
    System.out.println(SustainedReport.encode("0.13.0",s.result(),r));
    s.start(start,1,scope,120);s.interrupt(start+1,Reason.FOCUS_LOST);
    System.out.println(SustainedReport.encode("\"USER_PRIVATE_STRING\"",s.result(),r));
    s.start(start,1,scope,30);s.successfulCallback(start-1,1,false,0,0);
    System.out.println(SustainedReport.encode(null,s.result(),null));
    s.start(start,1,scope,30);
    for(int i=0;i<900;i++)s.successfulCallback(start+i*(second/30),1,i%4==3,1_000_000,-1);
    s.stop(start+30*second,1);
    System.out.println(SustainedReport.encode("0.13.0",s.result(),r));
 }
}
'''
with tempfile.TemporaryDirectory() as d:
 p=Path(d);f=p/'ReportFixture.java';f.write_text(fixture,encoding='utf8')
 compiler=[shutil.which('javac')] if shutil.which('javac') else ['java','-m','jdk.compiler/com.sun.tools.javac.Main']
 subprocess.run(compiler+['-d',str(p),str(f)]+[str(here/n) for n in ('SustainedTiming.java','ResourceWindow.java','SustainedReport.java')],check=True)
 lines=subprocess.check_output(['java','-cp',str(p),'io.opencore.voxelpreview.ReportFixture'],text=True).splitlines()
assert len(lines)==4 and all(len(line)<8192 for line in lines) and 'USER_PRIVATE_STRING' not in ''.join(lines)
a,b,c,d=map(json.loads,lines)
keys={'report_schema_version','kind','app_version','report_valid','reason','target_seconds','elapsed_ns','sample_stride','histogram','scope','timing','resource_observations'}
assert set(a)==set(b)==set(c)==keys
assert a['app_version']=='0.13.0' and a['kind']=='voxel_sustained_callback_session' and a['report_valid'] is True and a['reason']=='target_reached'
assert a['elapsed_ns']==30_000_000_000 and a['sample_stride']==4 and a['histogram']==dict(subdivisions_per_octave=16,max_value_ns=120_000_000_000,logical_counter_bytes=7104,min_samples_for_percentiles=8)
assert a['scope']==dict(world_storage='typed_vxs2',renderer_path='typed_baseline',surface_width_px=1080,surface_height_px=720,callback_request_target_hz=30)
t=a['timing'];assert t['successful_callbacks']==900 and t['boundary_samples_omitted']==0 and t['no_previous_sample_omitted']==0
assert t['first_callback_start_offset_ns']==0 and t['last_callback_start_offset_ns']+t['end_from_last_callback_start_ns']==a['elapsed_ns'] and t['completion_evidence_lateness_ns']==0
assert t['callback_work_wall']['count']==t['callback_start_interval']['count']==225
assert t['callback_work_wall']['p99_high_ns']==t['callback_work_wall']['p99_low_ns']==1_000_000
assert t['gl_thread_cpu']['count']==0 and all(v is None for k,v in t['gl_thread_cpu'].items() if k!='count')
assert a['resource_observations']==dict(worker_period_ns=10_000_000_000,requested_count=2,thermal_count=2,max_observed_thermal_status=2,pss_count=1,max_observed_process_pss_kib=512)
assert b['app_version']=='unknown' and b['report_valid'] is False and b['reason']=='focus_lost' and b['elapsed_ns']==1 and b['timing'] is None and b['resource_observations'] is None
assert d['report_valid'] is True and d['resource_observations'] is None # cannot attach a different run's worker summary
assert c['app_version']=='unknown' and c['report_valid'] is False and c['reason']=='invalid_clock' and c['elapsed_ns'] is None and c['timing'] is None
print('PASS actual isolated sustained JSON schema, valid/unavailable CPU/opted-in resources and invalid privacy/fail-closed records')
