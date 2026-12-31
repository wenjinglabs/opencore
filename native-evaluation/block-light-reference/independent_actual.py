"""Independent controlled official block-light snapshot audit; no game run."""
import json,pathlib,hashlib,sys
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=2: raise SystemExit('usage: independent_actual.py PRIVATE_RUN_DIR')
DIR=pathlib.Path(sys.argv[1]).resolve(strict=True)
report=json.loads((DIR.parent/'private-report-block-light.json').read_text())
assert report['status']=='pass' and report['scope']=='dedicated_server_no_players_no_rendering'
j=report['jar'];assert j['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and j['size_bytes']==57555044 and j['version']=='1.21.8'
phases=['open','blocked','removed','restart_removed'];assert [r['phase'] for r in report['runs']]==phases
wall={(9,y,z) for y in range(196,205) for z in range(4,13)};src=(8,200,8)
def block(p,phase):
 if phase!='open' and p in wall:return 'minecraft:stone'
 if phase in ('open','blocked') and p==src:return 'minecraft:glowstone'
 return 'minecraft:air'
def expected(phase):
 if phase not in ('open','blocked'):return {}
 if phase=='open':
  return {(x,y,z):15-(abs(x-8)+abs(y-200)+abs(z-8)) for x in range(-6,23) for y in range(186,215) for z in range(-6,23) if abs(x-8)+abs(y-200)+abs(z-8)<15}
 out={src:15}; frontier={src}
 # Level-frontier set expansion, distinct from incremental solver.
 for level in range(14,0,-1):
  new=set()
  for x,y,z in frontier:
   for n in ((x+1,y,z),(x-1,y,z),(x,y+1,z),(x,y-1,z),(x,y,z+1),(x,y,z-1)):
    if n not in wall and n not in out:new.add(n)
  for p in new:out[p]=level
  frontier=new
 return out
def field(s,name):
 f=s[name];assert f['present'] is True and f['encoding']=='nibble-low-even'
 raw=bytes.fromhex(f['packed_hex']);assert len(raw)==2048
 v=[(raw[i//2]>>((i&1)*4))&15 for i in range(4096)]
 assert v==f['values'];return v
counts=[]
for r,phase in zip(report['runs'],phases):
 assert r['ready'] is True and r['exit_code']==0 and r['reported_server_version']=='1.21.8' and r['blocks_verified'] is True
 stage=r['block_light_phase'];assert stage['phase']==phase and stage['blocks_verified'] is True and stage['save_flush'] is True
 a=stage['saved_light'];assert a['margin_block_cells_verified']==48**3 and a['explicit_cells_verified']==4096
 assert a['non_air_blocks_in_margin']==(1 if phase=='open' else 82 if phase=='blocked' else 81)
 p=DIR/a['snapshot_file'];raw=p.read_bytes();assert hashlib.sha256(raw).hexdigest()==a['sha256']
 s=json.loads(raw);assert s['origin']==[0,192,0] and s['dimensions']==[16]*3 and s['order']=='x-fastest,z-next,y-last'
 assert s['data_version']==4440 and s['chunk_status']=='minecraft:full' and s['is_light_on'] is True
 # Explicitly decode only block light; sky light structurally validated in
 # source parser, never mistaken for emitted block light.
 values=field(s,'block_light');oracle=expected(phase)
 for i in range(4096):
  pos=(i%16,192+i//256,(i//16)%16)
  assert s['palette'][s['states'][i]]=={'id':block(pos,phase),'properties':{}},(phase,pos)
  assert values[i]==oracle.get(pos,0),(phase,pos,values[i],oracle.get(pos,0))
 sample=values[8*256+8*16+10];counts.append(sum(v!=0 for v in values))
 assert a['measured_nonzero_cells']==counts[-1] and a['behind_wall_sample']==sample
 print(phase,'4096 exact block light+state cells; nonzero',counts[-1],'behind wall',sample)
assert counts==[2958,2754,0,0]
# Additionally reread final closed-world raw margin from nine chunk files.
sys.path.insert(0,str(ROOT/'mc-headless'))
from anvil_light_probe import load_chunk,section_dict,require_reference_metadata
region=DIR/'smoke-world/region'
n=0
for cx in range(-1,2):
 for cz in range(-1,2):
  c=load_chunk(region,cx,cz);require_reference_metadata(c)
  for sy in range(11,14):
   s=section_dict(c,(16*cx,16*sy,16*cz))
   for i,j in enumerate(s['states']):
    p=(16*cx+i%16,16*sy+i//256,16*cz+(i//16)%16)
    assert s['palette'][j]=={'id':block(p,'restart_removed'),'properties':{}},p
    n+=1
   if (cx,sy,cz)==(0,12,0):
    assert field(s,'block_light')==[0]*4096
assert n==110592
print('PASS actual 16384 exact explicit BlockLight + states, 4 boots/provenance hashes, independent final closed margin 110592 cells')
