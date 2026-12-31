"""Independent horizontal water model + actual private closed fixture check."""
import pathlib,subprocess,json,hashlib,sys
ROOT=pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv)!=3: raise SystemExit('usage: independent_actual.py MODEL_BIN PRIVATE_RUN_DIR')
model=pathlib.Path(sys.argv[1]).resolve(strict=True)
phases=['flowing','restart_flowing','removed','restart_removed']
def water(level):return {'id':'minecraft:water','properties':{'level':str(level)}}
air={'id':'minecraft:air','properties':{}}
stone={'id':'minecraft:stone','properties':{}}
total=0
for n in range(1,65):
 p=subprocess.run([str(model.resolve()),str(n)],capture_output=True,text=True,timeout=5);assert p.returncode==0
 o=json.loads(p.stdout);assert o['channel_cells']==n and len(o['phases'])==4
 for phase,p in zip(phases,o['phases']):
  on=phase in phases[:2];assert p['phase']==phase and p['source_present'] is on
  assert len(p['cells'])==n
  for i,v in enumerate(p['cells']):
   assert v==(water(i) if on and i<8 else air);total+=1
for args in ([],['0'],['65'],['-1'],['+1'],['01'],['1','2'],['18446744073709551615']):
 p=subprocess.run([str(model.resolve()),*args],capture_output=True,text=True,timeout=5);assert p.returncode!=0 and p.stdout==''
print(f'PASS independent model all 64 lengths, {total} exact phase cells, 8 invalid CLI requests')
d=pathlib.Path(sys.argv[2]).resolve(strict=True)
r=json.loads((d.parent/'private-report-water-channel.json').read_text())
assert r['status']=='pass' and r['scope']=='dedicated_server_no_players_no_rendering' and r['fixture']=='water-channel'
jar=r['jar'];assert jar['version']=='1.21.8' and jar['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81' and jar['size_bytes']==57555044
assert len(r['runs'])==4
def expected(pos,phase):
 x,y,z=pos
 if y==200 and 0<=x<=13 and 7<=z<=9:return stone
 if y==201 and 0<=x<=13:
  if z in (7,9) or z==8 and x in (0,13):return stone
  if z==8 and 1<=x<=8 and phase in phases[:2]:return water(x-1)
 return air
def verify_section(s,phase,origin):
 assert s['schema_version']==1 and s['origin']==list(origin) and s['dimensions']==[16]*3 and s['order']=='x-fastest,z-next,y-last' and s['properties_preserved'] is True
 n=0
 for i,j in enumerate(s['states']):
  pos=(origin[0]+i%16,origin[1]+i//256,origin[2]+(i//16)%16)
  assert s['palette'][j]==expected(pos,phase),(phase,pos,s['palette'][j],expected(pos,phase));n+=1
 assert n==4096
 return n
for phase,run in zip(phases,r['runs']):
 assert run['phase']==phase and run['ready'] is True and run['reported_server_version']=='1.21.8' and run['exit_code']==0 and run['save_flush'] is True and run['predicate_verified'] is True
 if phase=='removed':assert run['preceding_flow_verified'] is True
 s=run['saved_water'];assert s['phase']==phase and s['margin_block_cells_verified']==110592 and s['outside_channel_stone']==72 and s['holes_or_other_blocks']==s['outside_channel_fluid']==s['falling_levels']==s['level_mismatches']==0
 levels=list(range(8))+[None]*4 if phase in phases[:2] else [None]*12
 assert s['observed_levels']==levels and s['expected_levels']==levels
 assert s['channel_positions']==[[x,201,8] for x in range(1,13)]
 p=d/s['snapshot_file'];raw=p.read_bytes();assert hashlib.sha256(raw).hexdigest()==s['sha256']
 assert verify_section(json.loads(raw),phase,(0,192,0))==4096
 print(phase,'4096 exact cells, 72 stone, water cells',sum(x is not None for x in levels))
# Final private closed-world full margin independent read using bounded existing NBT parser.
sys.path.insert(0,str(ROOT/'mc-headless'))
from anvil_probe import read_region,parse_chunk
region=d/'smoke-world/region';n=0
for cx in range(-1,2):
 for cz in range(-1,2):
  parts=parse_chunk(read_region(region/f'r.{cx//32}.{cz//32}.mca',cx,cz),cx,cz)
  for sy in range(11,14):
   chunk=parts[sy]
   for i in range(4096):
    pos=(16*cx+i%16,16*sy+i//256,16*cz+(i//16)%16)
    assert chunk.entries[chunk.index_at(i)]==expected(pos,'restart_removed'),pos;n+=1
assert n==110592
print('PASS actual 16384 exact state cells/48 channel states; four clean boots/predicate/save/hash provenance; final raw closed margin 110592 exact')
