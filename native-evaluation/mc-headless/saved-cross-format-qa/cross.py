#!/usr/bin/env python3
"""Read-only saved-section cross-format oracle. No raw names/coords/rows output."""
import argparse,collections,hashlib,itertools,json,stat,subprocess,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent;MC=HERE.parent;E=MC.parent
sys.path.insert(0,str(E/'anvil-typed-import/qa'));sys.path.insert(0,str(MC));sys.path.insert(0,str(MC/'rust-adapter'))
from codec_oracle import parse_roundtrip,exact_source,encode_frame,need
from oracle import key,MAPPING,NO_MAPPING
from reference import expected
from anvil_probe import parse_chunk,read_region,ProbeError
from normal_world_workload import world_metadata
from adapter import validate,Invalid,no_dups
MAX_NBT=8*1024*1024;MAX_REGION=1024*1024*1024;MAX_LEGACY=2*1024*1024
# Independent enumerated public v1 data contract, not Rust implementation.
BOOL={'true','false'}
SCALAR={'air','cave_air','void_air','stone','dirt','sand','emerald_block'}
RULES={f'minecraft:{n}':{}for n in SCALAR}
RULES.update({'minecraft:grass_block':{'snowy':BOOL},'minecraft:oak_log':{'axis':{'x','y','z'}},'minecraft:oak_leaves':{'distance':{str(i)for i in range(1,8)},'persistent':BOOL,'waterlogged':BOOL},'minecraft:lever':{'face':{'floor','wall','ceiling'},'facing':{'north','east','south','west'},'powered':BOOL},'minecraft:snow':{'layers':{str(i)for i in range(1,9)}}})

def canonical(e):return e['id']+''.join('\t'+k+'='+v for k,v in sorted(e['properties'].items()))
def framed(e):return key(e['id'].encode('ascii'),[(k.encode('ascii'),v.encode('ascii'))for k,v in e['properties'].items()])
def all_v1():
    return [{'id':n,'properties':dict(zip(keys,values))}for n,r in sorted(RULES.items())for keys in [sorted(r)]for values in itertools.product(*(sorted(r[k])for k in keys))]
need(len(all_v1())==72 and len({canonical(e)for e in all_v1()})==72,'exact legacy subset count')
need(all(framed(e)in MAPPING for e in all_v1()),'legacy exact identities form subset of v2 storage builtins')

def legacy_reason(e,line):
    # The wrapper validates safe TSV grammar before this independent oracle.
    if len(line.encode('utf-8'))>512:return 'malformed_line'
    props=e['properties']
    if len(props)>3:return 'property_keys'
    rules=RULES.get(e['id'])
    if rules is None:return 'unknown_id'
    if props.keys()!=rules.keys():return 'property_keys'
    if any(v not in rules[k]for k,v in props.items()):return 'property_value'
    return None

def closed_digest(path,cap):
    p=Path(path);st=p.lstat();need(stat.S_ISREG(st.st_mode)and 0<st.st_size<=cap,'bounded closed fixture file')
    with p.open('rb')as f:h=hashlib.file_digest(f,'sha256').digest()
    end=p.lstat();need((st.st_dev,st.st_ino,st.st_size,st.st_mtime_ns,st.st_ctime_ns)==(end.st_dev,end.st_ino,end.st_size,end.st_mtime_ns,end.st_ctime_ns),'fixture changed during read')
    return h

def strict_json(raw):
    return json.loads(raw,object_pairs_hook=no_dups,parse_constant=lambda _:(_ for _ in ()).throw(Invalid('nonfinite metadata')))

def exact_types(a,b):return type(a)is dict and a.keys()==b.keys()and all(type(a[k])is type(v)and a[k]==v for k,v in b.items())

def legacy_section(binary,source,origin):
    # The legacy public adapter has a narrower safe-text grammar than the
    # ATIS framed identity contract. Refusal stays distinct; never make a
    # lossy TSV request that would reinterpret typed canonical identity.
    entries=source.entries;idx=[source.index_at(i)for i in range(4096)]
    s={'schema_version':1,'origin':list(origin),'dimensions':[16,16,16],'order':'x-fastest,z-next,y-last','palette':entries,'states':idx,'properties_preserved':True}
    counts=collections.Counter();counts['legacy_sections_considered']=1
    try:validate(s)
    except Invalid:
        counts['legacy_sections_text_preflight_refused']=1;counts['legacy_cells_not_attempted']=4096
        return counts
    used=collections.Counter(idx);header='MCSR1\t'+'\t'.join(map(str,origin));total=len(header.encode())+1
    for i,n in used.items():
        v=entries[i];total+=(1+len(v['id'].encode('utf-8'))+sum(2+len(k.encode('utf-8'))+len(x.encode('utf-8'))for k,x in v['properties'].items()))*n
    if total>MAX_LEGACY:
        counts['legacy_sections_text_preflight_refused']=1;counts['legacy_cells_not_attempted']=4096;return counts
    lines={i:canonical(entries[i])for i in used};reasons={i:legacy_reason(entries[i],line)for i,line in lines.items()}
    rows=[lines[i]for i in idx];want=[(i,reasons[v])for i,v in enumerate(idx)if reasons[v] is not None]
    req='\n'.join([header]+rows)+'\n';need(len(req.encode())==total,'legacy byte accounting')
    proc=subprocess.run([str(binary)],input=req.encode(),capture_output=True,timeout=20)
    out=proc.stdout;need(len(out)<=MAX_LEGACY+4096 and out.endswith(b'\n')and b'\r'not in out,'legacy response bounds')
    fields=out.decode('utf-8','strict').split('\n')[:-1];meta=strict_json(fields[0])
    if want:
        need(proc.returncode==2 and exact_types(meta,{'status':'unsupported','cells_rejected':len(want)}),'legacy must refuse unsupported section without save')
        # Exact per-cell rejection index AND reason; no summary-only check,
        # no omitted/extra/reordered error or false successful projection.
        need(fields[1:]==[str(i)+'\t'+v for i,v in want],'legacy rejection identity/count mismatch')
        counts['legacy_sections_unsupported_refused']=1;counts['legacy_cells_rejection_indices_exact']=len(want);counts['legacy_cells_supported_but_not_projected']=4096-len(want)
        for _,v in want:counts['legacy_reject_'+v]+=1
    else:
        expected_meta={'status':'pass','scope':'typed_storage_only','registry_version':1,'registry_states':72,'section_cells_verified':4096,'state_bytes':4096,'save_roundtrip_bytes':4120,'distinct_states':len(set(rows))}
        need(proc.returncode==0 and exact_types(meta,expected_meta)and fields[1:]==[header]+rows,'legacy supported exact canonical roundtrip mismatch')
        counts['legacy_sections_roundtrip']=1;counts['legacy_cells_roundtrip_exact']=4096
    return counts

def inspect_chunk(atis,legacy,path,cx,cz):
    rx,rz=cx//32,cz//32;nbt=read_region(path,cx,cz);prior=parse_chunk(nbt,cx,cz);_,reference,version,_=expected(nbt,cx,cz)
    need(version==4440 and 0<len(nbt)<=MAX_NBT,'pinned modern DataVersion and NBT cap')
    p=subprocess.run([str(atis),'roundtrip',str(path),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=30)
    need(p.returncode==0,'actual native ATIS rejected valid source')
    shared,sections=parse_roundtrip(p.stdout);need(set(sections)==set(prior)==set(reference),'missing/extra section, including absent payload')
    c=collections.Counter(chunks=1);c['nbt_bytes']=len(nbt)
    c['negative_x_chunks']=int(cx<0);c['negative_z_chunks']=int(cz<0)
    for y,ref in reference.items():
        s=sections[y];old=prior[y]
        if ref is None:
            need(s is None and old is None,'absent block payload not air');c['absent_payload_sections']+=1;continue
        need(s is not None and old is not None,'missing payload')
        origin=(cx*16,y*16,cz*16);c['sections']+=1;c['negative_y_sections']+=int(y<0)
        c['stored_palette_entries']+=len(old.entries);used=collections.Counter(old.index_at(i)for i in range(4096))
        c['used_property_cells']+=sum(n for i,n in used.items()if old.entries[i]['properties']);c['used_distinct_property_entries']+=sum(bool(old.entries[i]['properties'])for i in used)
        c['unused_palette_entries']+=len(old.entries)-len(used)
        for profile,v in zip(('lean','claims'),s['variants']):
            known,unknown,entries,keys=exact_source(v['decoded'],ref,origin,old)
            # Independent exact serialized bytes, not just roundtrip summary;
            # canonical source identity, unknown mapping and every packed cell.
            d=v['decoded'];need(encode_frame(origin,d['palette'],d['indices'],profile=='claims')==v['encoded'],'canonical independent re-encode differs')
            c[profile+'_cells_exact']+=known+unknown;c[profile+'_encoded_bytes']+=len(v['encoded'])
            if profile=='lean':
                c['v2_exact_builtin_cells']+=known;c['v2_exact_unsupported_cells']+=unknown;c['local_palette_entries']+=entries
        c.update(legacy_section(legacy,old,origin))
    n=c['sections']*4096
    need(c['lean_cells_exact']==c['claims_cells_exact']==c['v2_exact_builtin_cells']+c['v2_exact_unsupported_cells']==n,'complete ATIS cell coverage')
    need(c['legacy_cells_roundtrip_exact']+c['legacy_cells_rejection_indices_exact']+c['legacy_cells_supported_but_not_projected']+c['legacy_cells_not_attempted']==n,'complete legacy coverage accounting')
    need(c['claims_encoded_bytes']-c['lean_encoded_bytes']==2*c['local_palette_entries'],'claim overhead')
    return c

def check_provenance(report,jar):
    p=Path(report);st=p.lstat();need(stat.S_ISREG(st.st_mode) and 0<st.st_size<=65536,'bounded prior report')
    with p.open('rb')as f:raw=f.read(65537)
    need(len(raw)==st.st_size,'exact report size');r=strict_json(raw);pin=strict_json((MC/'server-pin.json').read_bytes())
    j=r.get('jar',{});need(type(r.get('schema_version'))is int and r['schema_version']==1 and r.get('status')=='pass'and r.get('fixture')=='supported-marker'and r.get('scope')=='dedicated_server_no_players_no_rendering','closed supported-marker proof')
    need(j.get('version')==pin['minecraft_version']=='1.21.8'and j.get('sha1')==pin['server_sha1']and j.get('size_bytes')==pin['server_size'],'pinned verified official provenance')
    need(j.get('sha256')==closed_digest(jar,pin['server_size']).hex() and Path(jar).stat().st_size==pin['server_size'],'exact local pinned JAR bytes, no download')
    with Path(jar).open('rb')as f:need(hashlib.file_digest(f,'sha1').hexdigest()==pin['server_sha1'],'official pinned SHA1')
    runs=r.get('runs');need(type(runs)is list and len(runs)==2,'first and restart report')
    for x,phase in zip(runs,('first','restart')):need(x.get('phase')==phase and type(x.get('exit_code'))is int and x['exit_code']==0 and x.get('ready')is True and x.get('blocks_verified')is True and x.get('reported_server_version')=='1.21.8','closed two-boot provenance')
    need(runs[0].get('save_flush')is True,'observed saved phase')
    need(r.get('settings',{}).get('server-ip')=='127.0.0.1'and r['settings'].get('online-mode')=='true','local authorization harness provenance')

def actual(atis,legacy,world,report,jar):
    check_provenance(report,jar);world=Path(world);root=world/'region';need(root.is_dir()and not root.is_symlink(),'closed region root')
    # Actual marker fixture was not the separate normal-workload run. Its
    # existing saved level metadata nevertheless proves noise/overworld
    # generator, not superflat. Verify only these known fields, no raw output.
    level=world/'level.dat';level_before=closed_digest(level,MAX_NBT);world_metadata(level)
    # Fixed 3x3 grid straddles both negative/zero region boundaries. Never
    # search arbitrary worlds or omit a requested missing chunk.
    pairs=[(x,z)for z in range(-1,2)for x in range(-1,2)]
    paths={root/f'r.{x//32}.{z//32}.mca'for x,z in pairs};before={p:closed_digest(p,MAX_REGION)for p in paths};need(len(paths)==4,'four region boundary fixtures')
    c=collections.Counter()
    for x,z in pairs:c.update(inspect_chunk(atis,legacy,root/f'r.{x//32}.{z//32}.mca',x,z))
    need(all(closed_digest(p,MAX_REGION)==v for p,v in before.items())and closed_digest(level,MAX_NBT)==level_before,'region or level metadata bytes changed')
    need(c['chunks']==9 and c['sections']>0 and c['legacy_sections_roundtrip']>0 and c['legacy_sections_unsupported_refused']>0,'actual mixed saved coverage required')
    return {'status':'pass','scope':'actual_closed_official_1_21_8_supported_marker_read_only_cross_formats','normal_generator_metadata_verified':True,'regions':len(paths),'closed_first_and_restart_provenance':True,**c,'world_region_and_level_metadata_bytes_unchanged':True,'native_gameplay_activated':False,'physical_device_run':False,'raw_payload_published':False}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('atis','legacy','closed-world','report','jar'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args()
    try:print(json.dumps(actual(a.atis.resolve(),a.legacy.resolve(),a.closed_world,a.report,a.jar),indent=2,sort_keys=True));return 0
    except (ValueError,KeyError,TypeError,OSError,UnicodeError,ProbeError,subprocess.SubprocessError):print(json.dumps({'status':'failed','scope':'private_cross_format_oracle_no_raw_data','reason':'bounded_provenance_or_exact_parity_gate_failed'}));return 1
if __name__=='__main__':raise SystemExit(main())
