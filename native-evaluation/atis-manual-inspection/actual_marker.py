#!/usr/bin/env python3
"""Selected already-verified closed original marker fixture, aggregate only.
Private frames/checksums never printed or persisted outside ephemeral temp scope."""
import argparse,collections,json,os,subprocess,sys,tempfile
from pathlib import Path
sys.dont_write_bytecode=True
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parent/'mc-headless'))
sys.path.insert(0,str(here.parent/'anvil-typed-import'/'qa'))
from anvil_probe import read_region,parse_chunk
from codec_oracle import parse_roundtrip,exact_source,key
from oracle import MAPPING
from reference import expected as expected_nbt
from test_inspection import expected,strict_equal,run
def actual(inspector,codec,closed,report):
    with report.open('rb')as f:raw_report=f.read(1024*1024+1)
    assert len(raw_report)<=1024*1024;r=json.loads(raw_report)
    assert r['status']=='pass'and r['fixture']=='supported-marker'
    assert r['jar']['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81'and r['jar']['size_bytes']==57555044
    assert [v['phase']for v in r['runs']]==['first','restart'] and all(v['exit_code']==0 and v['reported_server_version']=='1.21.8' and v['blocks_verified'] is True and v['ready'] is True for v in r['runs'])
    # Exactly prior known saved marker section; not scan/world import.
    path=closed/'region'/'r.0.0.mca'
    before=path.stat();data=read_region(path,0,0);old=parse_chunk(data,0,0);_,ref,version,_=expected_nbt(data,0,0);assert version==4440
    raw=subprocess.run([str(codec),'roundtrip',str(path),'0','0','0','0'],capture_output=True,timeout=60)
    assert raw.returncode==0
    _,frames=parse_roundtrip(raw.stdout)
    # Marker at block y=100 belongs to section y=6; original prior scope.
    marker=frames[6];assert marker is not None and ref[6] is not None and old[6] is not None
    summaries=[]
    with tempfile.TemporaryDirectory(prefix='atis-private-marker-')as temp:
        for variant in marker['variants']:
            frame=variant['encoded'];d=variant['decoded']
            assert exact_source(d,ref[6],(0,96,0),old[6])[0:2]==(4096,0)
            expected_distribution={MAPPING[key(b'minecraft:air',[])]:4087,MAPPING[key(b'minecraft:stone',[])]:8,MAPPING[key(b'minecraft:dirt',[])]:1}
            assert collections.Counter(d['mapping'][i]for i in d['indices'])==expected_distribution
            f=Path(temp)/'selected.atis';f.write_bytes(frame);f.chmod(0o600)
            result=run(inspector,f);assert result.returncode==0 and not result.stderr
            summary=json.loads(result.stdout);assert strict_equal(summary,expected(frame))
            assert summary['mapped_storage']['cells']==4096 and summary['unsupported_storage']['cells']==0
            assert summary['mapped_storage']['cells_with_properties']==0 and summary['unsupported_storage']['cells_with_properties']==0
            secret=run(inspector,f,True);assert secret.returncode==0 and strict_equal(json.loads(secret.stdout),expected(frame,True))
            assert f.read_bytes()==frame;assert 'local_section_checksum_sha256' not in summary
            summaries.append(summary)
    after=path.stat()
    assert (before.st_dev,before.st_ino,before.st_size,before.st_mtime_ns,before.st_ctime_ns)==(after.st_dev,after.st_ino,after.st_size,after.st_mtime_ns,after.st_ctime_ns)
    assert read_region(path,0,0)==data
    assert len(summaries)==2
    for a,b in [(summaries[0]['mapped_storage'],summaries[1]['mapped_storage']),(summaries[0]['unsupported_storage'],summaries[1]['unsupported_storage'])]:assert strict_equal(a,b)
    # No real local checksum/coordinates/name/value/record/log/frame/path in report.
    return {'status':'actual_verified_closed_marker_pass','profiles':2,'exact_cells_per_profile':4096,
            'exact_storage_mapped_cells':4096,'unsupported_cells':0,'property_cells':0,
            'mapped_palette_entries':summaries[0]['mapped_storage']['entries'],
            'unused_mapped_palette_entries':summaries[0]['mapped_storage']['unused_entries'],
            'unsupported_palette_entries':summaries[0]['unsupported_storage']['entries'],
            'independent_complete_identity_oracle':True,'prior_marker_distribution_exact':True,'local_checksum_matches_private_oracle':True,
            'default_checksum_omitted':True,'source_written':False,'closed_metadata_and_selected_nbt_unchanged':True,'world_imported':False,'private_frames_published':False}
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for n in ('inspector','codec','closed','report'):a.add_argument('--'+n,type=Path,required=True)
    v=a.parse_args()
    try:print(json.dumps(actual(v.inspector.resolve(),v.codec.resolve(),v.closed.resolve(),v.report.resolve()),sort_keys=True))
    except Exception:print('{"status":"actual_marker_refused"}');sys.exit(1)
