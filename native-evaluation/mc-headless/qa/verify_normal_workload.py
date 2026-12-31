#!/usr/bin/env python3
"""Independent aggregate-only normal-world workload report validation.
Recompute histograms/occupancy/payload/light/face accounting from anonymous
records, not a generator or renderer. No raw world or coordinates required.
"""
import argparse,collections,json
from pathlib import Path
SHA='6bce4ef400e4efaa63a13d5e6f6b500be969ef81';SEED=31415926;GRID_N=9;BUILD_N=216

def need(ok,why):
    if not ok:raise ValueError(why)
def integer(v,lo=0,hi=2**63-1):return type(v)is int and lo<=v<=hi
def eq(v,w,why):need(type(v)is int and v==w,why)
def hist(values):return {str(k):n for k,n in sorted(collections.Counter(values).items())}

def check_workload(w):
    need(type(w)is dict,'missing closed workload');need(w.get('world_generator')=={'seed':SEED,'generator_type':'minecraft:noise','generator_settings':'minecraft:overworld','biome_source_type':'minecraft:multi_noise','biome_source_preset':'minecraft:overworld','dimension_type':'minecraft:overworld'},'not pinned normal world');t=w.get('forced_ticket_proof');need(type(t)is dict and integer(t.get('forced_ticket_count'),GRID_N,GRID_N)and t.get('forced_grid_exact')is True,'not exact forced grid')
    sec=w.get('anonymized_section_records');chunks=w.get('anonymized_chunk_storage_records');s=w.get('summary');need(type(sec)is list and 1<=len(sec)<=GRID_N*128 and type(chunks)is list and len(chunks)==GRID_N and type(s)is dict,'bad anonymized workload shape');covered=[];build=0
    basic={'build_height_section','block_payload_present','section_nbt_payload_bytes','block_states_nbt_payload_bytes','block_light_present','sky_light_present'};metrics={'stored_palette_entries','used_palette_indices','used_distinct_typed_states','uniform_typed','known_air_cells','other_typed_cells','occupancy_class','packed_state_long_bytes','interior_proxy_faces','cross_section_proxy_faces','unknown_boundary_other_neighbor_tests'}
    for r in sec:
        need(type(r)is dict and all(type(r.get(k))is bool for k in ('build_height_section','block_payload_present','block_light_present','sky_light_present'))and integer(r.get('section_nbt_payload_bytes'),1,8*1024*1024),'bad anonymous section fields');build+=r['build_height_section']
        n=r['section_nbt_payload_bytes'];light_bytes=2048*(int(r['block_light_present'])+int(r['sky_light_present']));need(n>=light_bytes,'section payload smaller than explicit light arrays')
        if not r['block_payload_present']:need(set(r)==basic and r.get('block_states_nbt_payload_bytes')is None,'missing block payload misrepresented');continue
        need(set(r)==basic|metrics and r['build_height_section']is True,'bad block payload record');need(integer(r.get('block_states_nbt_payload_bytes'),1,n-light_bytes),'bad block-state payload size')
        p,u,d=r.get('stored_palette_entries'),r.get('used_palette_indices'),r.get('used_distinct_typed_states');need(integer(p,1,4096)and integer(u,1,p)and integer(d,1,u)and r.get('uniform_typed')is (d==1),'bad stored/used palette accounting');need(integer(r.get('packed_state_long_bytes'),0,r['block_states_nbt_payload_bytes'])and r['packed_state_long_bytes']%8==0,'bad packed state byte count')
        # Padded modern state long-array size is calculable from palette size;
        # a uniform palette may elide data, but a nonuniform palette cannot.
        per=64//max(4,(p-1).bit_length());expected=8*((4096+per-1)//per);need(r['packed_state_long_bytes'] in ((0,expected)if p==1 else(expected,)),'bad padded saved block long array bytes')
        a,o=r['known_air_cells'],r['other_typed_cells'];need(integer(a,0,4096)and integer(o,0,4096)and a+o==4096,'block occupancy accounting');want='known_air_only'if o==0 else'other_only'if o==4096 else'mixed';need(r['occupancy_class']==want,'bad occupancy class')
        f=[r[k]for k in('interior_proxy_faces','cross_section_proxy_faces','unknown_boundary_other_neighbor_tests')];need(all(integer(x,0,o*6)for x in f)and sum(f)<=o*6 and f[0]<=3*15*16*16 and f[1]+f[2]<=6*256,'bad conservative face proxy bounds');covered.append(r)
    need(0<=build<=BUILD_N,'too many build section records');
    for r in chunks:
        need(type(r)is dict and set(r)=={'allocated_region_bytes','stored_chunk_payload_bytes','compression','uncompressed_chunk_nbt_bytes'}and integer(r.get('allocated_region_bytes'),4096,255*4096)and r['allocated_region_bytes']%4096==0 and integer(r.get('stored_chunk_payload_bytes'),1,r['allocated_region_bytes']-5)and integer(r.get('compression'),1,3)and integer(r.get('uncompressed_chunk_nbt_bytes'),1,8*1024*1024),'bad anonymous chunk record')
        if r['compression']==3:eq(r['stored_chunk_payload_bytes'],r['uncompressed_chunk_nbt_bytes'],'uncompressed record size differs')
    n=len(covered);air=sum(r['known_air_cells']for r in covered);other=sum(r['other_typed_cells']for r in covered);local=sum(r['interior_proxy_faces']for r in covered);cross=sum(r['cross_section_proxy_faces']for r in covered);unknown=sum(r['unknown_boundary_other_neighbor_tests']for r in covered)
    expected={'decoded_chunks':GRID_N,'expected_build_sections':BUILD_N,'missing_section_records':BUILD_N-build,'present_section_records':len(sec),'sections_with_block_payload':n,'section_records_without_block_payload':len(sec)-n,'uniform_typed_sections':sum(r['uniform_typed']for r in covered),'nonuniform_typed_sections':sum(not r['uniform_typed']for r in covered),'known_air_cells':air,'other_typed_cells':other,'decoded_block_cells':air+other,'packed_state_long_bytes_total':sum(r['packed_state_long_bytes']for r in covered),'block_states_nbt_payload_bytes_total':sum(r['block_states_nbt_payload_bytes']for r in covered),'section_nbt_payload_bytes_total':sum(r['section_nbt_payload_bytes']for r in sec),'chunk_uncompressed_nbt_bytes_total':sum(r['uncompressed_chunk_nbt_bytes']for r in chunks),'chunk_stored_payload_bytes_total':sum(r['stored_chunk_payload_bytes']for r in chunks),'chunk_region_allocation_bytes_total':sum(r['allocated_region_bytes']for r in chunks),'block_light_arrays_present':sum(r['block_light_present']for r in sec),'block_light_arrays_absent_in_present_records':sum(not r['block_light_present']for r in sec),'sky_light_arrays_present':sum(r['sky_light_present']for r in sec),'sky_light_arrays_absent_in_present_records':sum(not r['sky_light_present']for r in sec),'interior_proxy_faces':local,'cross_section_known_proxy_faces':cross,'known_other_to_air_proxy_faces':local+cross,'unknown_boundary_other_neighbor_tests':unknown,'naive_six_faces_other_cells':other*6}
    for k,v in expected.items():eq(s.get(k),v,'summary mismatch '+k)
    for k,v in {'occupancy_classes':dict(collections.Counter(r['occupancy_class']for r in covered)),'stored_palette_entries_histogram':hist(r['stored_palette_entries']for r in covered),'used_distinct_typed_states_histogram':hist(r['used_distinct_typed_states']for r in covered),'compression_histogram':hist(r['compression']for r in chunks)}.items():
        got=s.get(k);need(type(got)is dict and all(type(x)is int for x in got.values())and got==v,'histogram mismatch '+k)
    flags=[s.get(k)for k in('chunks_light_marked_complete','chunks_light_flag_false','chunks_light_flag_absent')];need(all(integer(v,0,GRID_N)for v in flags)and sum(flags)==GRID_N,'chunk light flags accounting');need(s['section_nbt_payload_bytes_total']<=s['chunk_uncompressed_nbt_bytes_total']and s['decoded_block_cells']==n*4096,'payload/cell totals inconsistent')
    return s

def verify(report):
    need(report.get('status')=='pass'and report.get('fixture')=='normal-world-section-workload'and report.get('scope')=='dedicated_server_no_players_no_rendering'and report.get('result_scope')=='actual_generated_saved_section_aggregate_not_generation_or_renderer_parity'and integer(report.get('schema_version'),1,1),'not actual normal-world workload report');j=report.get('jar',{});need(j.get('sha1')==SHA and j.get('version')=='1.21.8'and integer(j.get('size_bytes'),57555044,57555044),'bad official pin');net=report.get('network_isolation');need(type(net)is dict and net.get('method')=='distinct_linux_user_and_network_namespace'and net.get('requires_only_loopback')is True and net.get('requires_no_nonloopback_routes')is True and net.get('server_bind')=='127.0.0.1:0','missing network isolation evidence');need(report.get('grid_shape_chunks')==[3,3]and integer(report.get('normal_build_sections'),24,24)and integer(report.get('settle_ticks'),80,80),'bad grid scope');runs=report.get('runs');need(type(runs)is list and len(runs)==2,'missing clean phases');summaries=[]
    for r,phase in zip(runs,('initial','restart')):
        need(r.get('phase')==phase and r.get('network_guard_verified')is True and r.get('reported_server_version')=='1.21.8'and r.get('ready')is True and r.get('save_flush')is True and integer(r.get('exit_code'),0,0)and integer(r.get('settle',{}).get('requested_ticks'),80,80),'missing actual stage provenance');
        if phase=='initial':need(r.get('force_load_request_verified')is True,'missing forced grid request')
        summaries.append(check_workload(r.get('closed_workload')))
    a,b=(r['closed_workload']for r in runs);eq_all=a==b;need(report.get('restart_aggregate_equal')is eq_all,'restart aggregate equality classification mismatch')
    return {'status':'actual_aggregate_workload_verified','clean_runs':2,'initial_summary':summaries[0],'restart_summary':summaries[1],'restart_aggregate_equal':eq_all,'restart_section_records_equal':a['anonymized_section_records']==b['anonymized_section_records'],'restart_chunk_storage_equal':a['anonymized_chunk_storage_records']==b['anonymized_chunk_storage_records'],'raw_generation_or_render_parity_claim':False}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--report',required=True);a=p.parse_args()
    try:
        with Path(a.report).open('rb')as f:b=f.read(2*1024*1024+1)
        need(len(b)<=2*1024*1024,'report exceeds cap')
        def unique(pairs):
            d={}
            for k,v in pairs:need(k not in d,'duplicate JSON key');d[k]=v
            return d
        r=json.loads(b,object_pairs_hook=unique,parse_constant=lambda _:(_ for _ in ()).throw(ValueError('nonfinite JSON')));print(json.dumps(verify(r),sort_keys=True));return 0
    except (OSError,ValueError,KeyError,TypeError)as e:print(json.dumps({'status':'failed','error':str(e)[:200]}));return 1
if __name__=='__main__':raise SystemExit(main())
