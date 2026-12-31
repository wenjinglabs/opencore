#!/usr/bin/env python3
"""Bounded actual normal-world section workload, not generation/render parity.
Pinned local 1.21.8 dedicated server in verified separate Linux network
namespace with only loopback, no clients or accounts. Closed Anvil aggregates
only: typed palette sizes/occupancy, payload bytes and conservative faces.
"""
import argparse,collections,gzip,hashlib,json,os,re,resource,shutil,stat,struct,subprocess,sys,time
from pathlib import Path
from mc_server import INFO,OFFICIAL_SHA1,SEED,Failure,Console,bounded_int
from anvil_probe import (Reader,ProbeError,require,read_region,block_states,MAX_SECTIONS,MAX_NBT,SECTOR)
from water_channel_fixture import prepare,sprint
from lamp_timing_fixture import need

GRID=tuple((x,z)for z in range(-1,2)for x in range(-1,2));YS=tuple(range(-4,20));AIR_IDS={'minecraft:air','minecraft:cave_air','minecraft:void_air'};ISOLATION='MCHEADLESS_ISOLATED_NETWORK_ONLY_LOOPBACK';SETTLE=80


def namespace_guard(parent_ns,argv):
    # This runs inside the exact namespace that execs Java, not a separate
    # diagnostic process. No external interface/routes, no credential access.
    need(sys.platform=='linux','isolated normal world requires Linux');need(os.readlink('/proc/self/ns/net')!=parent_ns,'network namespace not distinct')
    interfaces={line.split(':',1)[0].strip()for line in Path('/proc/net/dev').read_text().splitlines()if ':'in line};need(interfaces=={'lo'},'unexpected nonloopback network interface')
    routes=Path('/proc/net/route').read_text().splitlines();need(all(not line.strip()or line.split()[0]in('Iface','lo')for line in routes),'unexpected nonloopback IPv4 route')
    routes6=Path('/proc/net/ipv6_route').read_text().splitlines();need(all(not line.strip()or line.split()[-1]=='lo'for line in routes6),'unexpected nonloopback IPv6 route')
    need(argv and Path(argv[0]).is_absolute(),'missing absolute Java executable');print(ISOLATION,flush=True);os.execv(argv[0],argv)

def open_gzip(path):
    # Bounded private generated metadata, no world coordinates or raw payload output.
    with gzip.open(path,'rb')as f:data=f.read(MAX_NBT+1)
    require(len(data)<=MAX_NBT,'metadata_size_limit');return data

def world_metadata(path):
    r=Reader(open_gzip(path));require(r.u8()==10,'invalid_level_nbt_root');r.string();out={}
    descend={('Data',),('Data','WorldGenSettings'),('Data','WorldGenSettings','dimensions'),('Data','WorldGenSettings','dimensions','minecraft:overworld'),('Data','WorldGenSettings','dimensions','minecraft:overworld','generator'),('Data','WorldGenSettings','dimensions','minecraft:overworld','generator','biome_source')}
    root=('Data','WorldGenSettings');over=root+('dimensions','minecraft:overworld');gen=over+('generator',);bio=gen+('biome_source',)
    fields={root+('seed',):('seed',4),gen+('type',):('generator_type',8),gen+('settings',):('generator_settings',8),bio+('type',):('biome_source_type',8),bio+('preset',):('biome_source_preset',8),over+('type',):('dimension_type',8)}
    def walk(depth,path):
        seen=set()
        for t,key in r.compound(depth):
            try:k=key.decode('ascii')
            except UnicodeError:r.skip(t,depth+1);continue
            p=path+(k,)
            if p in descend:
                require(t==10 and k not in seen,'bad_level_metadata_compound');seen.add(k);walk(depth+1,p)
            elif p in fields:
                field,tag=fields[p];require(t==tag and field not in out,'bad_level_metadata_field')
                out[field]=struct.unpack('>q',r.take(8))[0]if tag==4 else r.string().decode('ascii')
            else:r.skip(t,depth+1)
    walk(1,());require(r.pos==len(r.data),'trailing_level_metadata');require(out=={'seed':SEED,'generator_type':'minecraft:noise','generator_settings':'minecraft:overworld','biome_source_type':'minecraft:multi_noise','biome_source_preset':'minecraft:overworld','dimension_type':'minecraft:overworld'},'not_pinned_normal_world_generator');return out

def forced_tickets(path):
    r=Reader(open_gzip(path));require(r.u8()==10,'bad_ticket_root');r.string();version=None;tickets=None;seen_data=False
    for typ,key in r.compound(1):
        if key==b'DataVersion':require(typ==3 and version is None,'bad_ticket_version');version=r.i32()
        elif key==b'data':
            require(typ==10 and not seen_data,'bad_ticket_data');seen_data=True
            for t,k in r.compound(2):
                if k==b'tickets':
                    require(t==9 and tickets is None,'bad_ticket_list');item=r.u8();n=r.length();require(item==10 and n==len(GRID),'unexpected_ticket_count');tickets=[]
                    for _ in range(n):
                        vals={};seen=set()
                        for q,f in r.compound(3):
                            require(f not in seen,'duplicate_ticket_field');seen.add(f)
                            if f==b'chunk_pos':require(q==11 and r.length()==2,'bad_ticket_chunk_pos');vals[f]=(r.i32(),r.i32())
                            elif f==b'type':require(q==8,'bad_ticket_type');vals[f]=r.string().decode('ascii')
                            elif f==b'level':require(q==3,'bad_ticket_level');vals[f]=r.i32()
                            else:r.skip(q,4)
                        require(set(vals)=={b'chunk_pos',b'type',b'level'}and vals[b'type']=='minecraft:forced'and vals[b'level']==31,'unexpected_saved_ticket_type');tickets.append(vals[b'chunk_pos'])
                else:r.skip(t,3)
        else:r.skip(typ,2)
    require(r.pos==len(r.data)and version==4440 and tickets is not None and len(tickets)==len(set(tickets))and set(tickets)==set(GRID),'saved_forced_grid_not_exact');return {'forced_ticket_count':len(tickets),'forced_grid_exact':True}

def light_bytes(r,t):require(t==7 and r.length()==2048,'invalid_section_light_array');r.take(2048);return 2048

def sections_measured(r):
    item=r.u8();n=r.length();require((item==0 and n==0)or item==10,'bad_measured_sections_type');require(n<=MAX_SECTIONS,'too_many_sections');out={}
    for _ in range(n):
        start=r.pos;y=None;blocks=None;bp=None;light={}
        for t,k in r.compound(3):
            if k==b'Y':require(t==1 and y is None,'bad_measured_section_y');y=r.i8()
            elif k==b'block_states':
                require(t==10 and blocks is None,'bad_measured_block_states');a=r.pos;blocks=block_states(r);bp=r.pos-a
            elif k in(b'BlockLight',b'SkyLight'):
                require(k not in light,'duplicate_measured_light_array');light[k]=light_bytes(r,t)
            else:r.skip(t,4)
        require(y is not None and y not in out,'duplicate_or_missing_section_y');out[y]={'blocks':blocks,'section_nbt_payload_bytes':r.pos-start,'block_states_nbt_payload_bytes':bp,'block_light_present':b'BlockLight'in light,'sky_light_present':b'SkyLight'in light}
    return out

def parse_measured_chunk(data,cx,cz):
    r=Reader(data);require(r.u8()==10,'bad_measured_chunk_root');r.string();parts=None;coords={};meta={}
    for t,k in r.compound(1):
        if k==b'sections':require(t==9 and parts is None,'bad_measured_sections_tag');parts=sections_measured(r)
        elif k in(b'xPos',b'zPos'):require(t==3 and k not in coords,'bad_measured_coords');coords[k]=r.i32()
        elif k==b'DataVersion':require(t==3 and k not in meta,'bad_measured_version');meta[k]=r.i32()
        elif k==b'Status':require(t==8 and k not in meta,'bad_measured_status');meta[k]=r.string().decode('ascii')
        elif k==b'isLightOn':require(t==1 and k not in meta,'bad_measured_light_flag');v=r.u8();require(v in(0,1),'bad_measured_light_flag_value');meta[k]=bool(v)
        else:r.skip(t,2)
    require(r.pos==len(r.data)and coords=={b'xPos':cx,b'zPos':cz}and parts is not None and meta.get(b'DataVersion')==4440 and meta.get(b'Status')=='minecraft:full','not_pinned_full_chunk');return parts,meta.get(b'isLightOn')

def region_storage(path,cx,cz):
    # read_region already validated allocation bounds/overlap/decompression.
    # Re-read only fixed allocation/length bytes on closed immutable file.
    with Path(path).open('rb')as h:
        require(stat.S_ISREG(os.fstat(h.fileno()).st_mode),'not_regular_region');h.seek(4*((cx%32)+32*(cz%32)));loc=h.read(4);require(len(loc)==4,'short_region_location');loc=int.from_bytes(loc,'big');sector,n=loc>>8,loc&255;require(sector>=2 and n>0,'bad_region_location');h.seek(sector*SECTOR);b=h.read(5);require(len(b)==5,'short_region_record');length=int.from_bytes(b[:4],'big');require(1<length<=n*SECTOR-4 and b[4]in(1,2,3),'bad_region_record')
    return {'allocated_region_bytes':n*SECTOR,'stored_chunk_payload_bytes':length-1,'compression':b[4]}

def occupancy_for(blocks):
    # Exact stored block-state identities; only three explicit vanilla air IDs
    # treated as known air. Other states are not assumed solid/renderable.
    occupied_palette=[e['id']not in AIR_IDS for e in blocks.entries];used=set();occ=bytearray(4096);typed=set()
    for i in range(4096):
        j=blocks.index_at(i);used.add(j);occ[i]=occupied_palette[j]
    for j in used:
        v=blocks.entries[j];typed.add((v['id'],tuple(sorted(v['properties'].items()))))
    n=sum(occ);return bytes(occ),{'stored_palette_entries':len(blocks.entries),'used_palette_indices':len(used),'used_distinct_typed_states':len(typed),'uniform_typed':len(typed)==1,'known_air_cells':4096-n,'other_typed_cells':n,'occupancy_class':'known_air_only'if n==0 else 'other_only'if n==4096 else 'mixed','packed_state_long_bytes':len(blocks.words)*8 if blocks.words is not None else 0}

def idx(x,y,z):return (y*16+z)*16+x

def plane_indices(axis,side):
    v=0 if side<0 else 15
    if axis=='x':return [idx(v,y,z)for y in range(16)for z in range(16)]
    if axis=='y':return [idx(x,v,z)for z in range(16)for x in range(16)]
    return [idx(x,y,v)for y in range(16)for x in range(16)]
PLANES={(axis,side):plane_indices(axis,side)for axis in 'xyz'for side in(-1,1)}

def face_proxy(occ):
    """Counts directed other->known-air faces. Compare each adjacency once.
    Unknown outside grid / absent block payload never treated as known air.
    Section-key tuple (cx,sy,cz). Return per-section aggregate only.
    """
    out={key:{'interior_proxy_faces':0,'cross_section_proxy_faces':0,'unknown_boundary_other_neighbor_tests':0}for key in occ}
    for key,a in occ.items():
        require(type(a)is bytes and len(a)==4096 and all(v in(0,1)for v in a),'bad occupancy proxy buffer');f=out[key];local=0
        for y in range(16):
            for z in range(16):
                start=idx(0,y,z)
                for x in range(16):
                    i=start+x;v=a[i];local+=(x<15 and v!=a[i+1])+(z<15 and v!=a[i+16])+(y<15 and v!=a[i+256])
        f['interior_proxy_faces']=local
        for axis,d in(zip('xyz',((1,0,0),(0,1,0),(0,0,1)))):
            for side in(-1,1):
                nb=tuple(k+side*v for k,v in zip(key,d));plane=PLANES[axis,side];b=occ.get(nb)
                if b is None:f['unknown_boundary_other_neighbor_tests']+=sum(a[i]for i in plane)
                elif side==1:
                    for i,j in zip(plane,PLANES[axis,-1]):
                        if a[i]!=b[j]:out[key if a[i]else nb]['cross_section_proxy_faces']+=1
    return out

def histogram(vals):return {str(k):v for k,v in sorted(collections.Counter(vals).items())}
def summarize(records,chunk_records,light_flags,missing):
    covered=[r for r in records if r['block_payload_present']];n=len(covered);other=sum(r['other_typed_cells']for r in covered);air=sum(r['known_air_cells']for r in covered);local=sum(r['interior_proxy_faces']for r in covered);cross=sum(r['cross_section_proxy_faces']for r in covered);unknown=sum(r['unknown_boundary_other_neighbor_tests']for r in covered)
    return {'decoded_chunks':len(chunk_records),'expected_build_sections':len(GRID)*len(YS),'missing_section_records':missing,'present_section_records':len(records),'sections_with_block_payload':n,'section_records_without_block_payload':len(records)-n,'uniform_typed_sections':sum(r['uniform_typed']for r in covered),'nonuniform_typed_sections':sum(not r['uniform_typed']for r in covered),'occupancy_classes':dict(collections.Counter(r['occupancy_class']for r in covered)),'known_air_cells':air,'other_typed_cells':other,'decoded_block_cells':air+other,'stored_palette_entries_histogram':histogram(r['stored_palette_entries']for r in covered),'used_distinct_typed_states_histogram':histogram(r['used_distinct_typed_states']for r in covered),'packed_state_long_bytes_total':sum(r['packed_state_long_bytes']for r in covered),'block_states_nbt_payload_bytes_total':sum(r['block_states_nbt_payload_bytes']for r in covered),'section_nbt_payload_bytes_total':sum(r['section_nbt_payload_bytes']for r in records),'chunk_uncompressed_nbt_bytes_total':sum(r['uncompressed_chunk_nbt_bytes']for r in chunk_records),'chunk_stored_payload_bytes_total':sum(r['stored_chunk_payload_bytes']for r in chunk_records),'chunk_region_allocation_bytes_total':sum(r['allocated_region_bytes']for r in chunk_records),'compression_histogram':histogram(r['compression']for r in chunk_records),'block_light_arrays_present':sum(r['block_light_present']for r in records),'block_light_arrays_absent_in_present_records':sum(not r['block_light_present']for r in records),'sky_light_arrays_present':sum(r['sky_light_present']for r in records),'sky_light_arrays_absent_in_present_records':sum(not r['sky_light_present']for r in records),'chunks_light_marked_complete':sum(v is True for v in light_flags),'chunks_light_flag_false':sum(v is False for v in light_flags),'chunks_light_flag_absent':sum(v is None for v in light_flags),'interior_proxy_faces':local,'cross_section_known_proxy_faces':cross,'known_other_to_air_proxy_faces':local+cross,'unknown_boundary_other_neighbor_tests':unknown,'naive_six_faces_other_cells':other*6}

def analyze(work):
    world=Path(work)/'smoke-world';meta=world_metadata(world/'level.dat');tickets=forced_tickets(world/'data'/'chunks.dat');region=world/'region';occ={};records={};chunk_records=[];light_flags=[];missing=0
    for cx,cz in GRID:
        path=region/f'r.{cx//32}.{cz//32}.mca';raw=read_region(path,cx,cz);parts,light=parse_measured_chunk(raw,cx,cz);light_flags.append(light);chunk=region_storage(path,cx,cz);chunk['uncompressed_chunk_nbt_bytes']=len(raw);chunk_records.append(chunk);missing+=sum(y not in parts for y in YS)
        for sy,part in parts.items():
            key=(cx,sy,cz);b=part['blocks'];record={'build_height_section':sy in YS,'block_payload_present':b is not None,'section_nbt_payload_bytes':part['section_nbt_payload_bytes'],'block_states_nbt_payload_bytes':part['block_states_nbt_payload_bytes'],'block_light_present':part['block_light_present'],'sky_light_present':part['sky_light_present']}
            if b is not None:need(sy in YS,'block-state payload outside normal build range');a,metrics=occupancy_for(b);occ[key]=a;record.update(metrics)
            records[key]=record
    proxy=face_proxy(occ)
    for key,v in proxy.items():records[key].update(v)
    anonymized=sorted(records.values(),key=lambda v:json.dumps(v,sort_keys=True));chunk_records=sorted(chunk_records,key=lambda v:json.dumps(v,sort_keys=True));summary=summarize(anonymized,chunk_records,light_flags,missing);need(summary['decoded_block_cells']==summary['sections_with_block_payload']*4096 and summary['known_other_to_air_proxy_faces']+summary['unknown_boundary_other_neighbor_tests']<=summary['naive_six_faces_other_cells'],'proxy accounting mismatch')
    return {'world_generator':meta,'forced_ticket_proof':tickets,'summary':summary,'anonymized_section_records':anonymized,'anonymized_chunk_storage_records':chunk_records}

def run(args,result):
    work,argv=prepare(args,result,None);need(sys.platform=='linux','Linux namespace required');unshare=shutil.which('unshare');need(unshare is not None,'unshare unavailable');parent_ns=os.readlink('/proc/self/ns/net');java=Path(argv[0]).resolve(strict=True);argv[0]=str(java)
    props=work/'server.properties'
    with props.open('a',encoding='utf-8')as h:h.write('level-type=minecraft:normal\ngenerate-structures=true\n')
    isolated=[unshare,'-Urn','--',sys.executable,'-B',str(Path(__file__).resolve()),'--_isolated-java',parent_ns,*argv]
    result.update(fixture='normal-world-section-workload',result_scope='actual_generated_saved_section_aggregate_not_generation_or_renderer_parity',network_isolation={'method':'distinct_linux_user_and_network_namespace','requires_only_loopback':True,'requires_no_nonloopback_routes':True,'server_bind':'127.0.0.1:0'},grid_shape_chunks=[3,3],normal_build_sections=24,settle_ticks=SETTLE,runs=[])
    for phase in('initial','restart'):
        r={'phase':phase};result['runs'].append(r);console=Console(isolated,work,phase)
        try:
            console.wait(r'^'+ISOLATION+r'\s*$',min(20,args.ready_timeout),'isolated_network_guard');r['network_guard_verified']=True;r.update(console.ready(args.ready_timeout));r['ready']=True
            if phase=='initial':console.send('forceload add -16 -16 31 31');console.wait(INFO+r'Marked 9 chunks in minecraft:overworld from \[-1, -1\] to \[1, 1\] to be force loaded\s*$',args.command_timeout,'normal_force_load_grid');r['force_load_request_verified']=True
            r['settle']=sprint(console,SETTLE,args.command_timeout);console.send('save-all flush');console.wait(INFO+r'Saved the game\s*$',args.command_timeout,'normal_save');r['save_flush']=True;r['exit_code']=console.stop(args.command_timeout)
        finally:console.cleanup()
        r['closed_workload']=analyze(work)
    result['restart_aggregate_equal']=(result['runs'][0]['closed_workload']==result['runs'][1]['closed_workload']);
    if sys.platform=='linux':result['peak_child_rss_kib']=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    result['status']='pass'

def main(argv=None):
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jar',type=Path,required=True);p.add_argument('--work-dir',type=Path,required=True);p.add_argument('--expected-sha1',default=OFFICIAL_SHA1);p.add_argument('--java',default='java');p.add_argument('--accept-eula',action='store_true');p.add_argument('--ready-timeout',type=bounded_int(1,180),default=180);p.add_argument('--command-timeout',type=bounded_int(1,90),default=60);p.add_argument('--heap-mib',type=bounded_int(512,1536),default=1024);a=p.parse_args(argv);r={'schema_version':1,'status':'failed','scope':'dedicated_server_no_players_no_rendering'}
    try:run(a,r)
    except (Failure,OSError,ValueError,subprocess.SubprocessError,ProbeError,UnicodeError)as e:r['error']=str(e)[:1000]
    except KeyboardInterrupt:r['error']='interrupted'
    print(json.dumps(r,ensure_ascii=True,sort_keys=True,allow_nan=False));return 0 if r['status']=='pass'else 1
if __name__=='__main__':
    if len(sys.argv)>3 and sys.argv[1]=='--_isolated-java':
        try:namespace_guard(sys.argv[2],sys.argv[3:])
        except(Failure,OSError,ValueError)as e:print('network guard failed: '+str(e)[:160]);raise SystemExit(1)
    raise SystemExit(main())
