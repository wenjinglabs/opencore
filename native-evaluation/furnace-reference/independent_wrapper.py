"""Independent negative proof checks; private actual copied to ephemeral temp."""
import copy,hashlib,importlib.util,json,pathlib,tempfile,sys
PATH=pathlib.Path(__file__).resolve().parent/'verify_furnace.py'
if len(sys.argv)!=4: raise SystemExit('usage: independent_wrapper.py MODEL_BIN PRIVATE_REPORT PRIVATE_RUN_DIR')
spec=importlib.util.spec_from_file_location('verify_furnace',PATH)
w=importlib.util.module_from_spec(spec);spec.loader.exec_module(w)
private=pathlib.Path(sys.argv[3]).resolve(strict=True);actual=pathlib.Path(sys.argv[2]).resolve(strict=True)
orig=json.loads(actual.read_text());binary=pathlib.Path(sys.argv[1]).resolve(strict=True)
assert w.execute(binary,actual,private)['status']=='pass'
def change(obj,path,value):
 for k in path[:-1]:obj=obj[k]
 obj[path[-1]]=value
cases=[
 (['schema_version'],True),(['jar','sha1'],'bad'),(['jar','size_bytes'],57555044.0),(['geometry','floor'],[8.0,200,8]),(['geometry','input','slot'],False),(['runs',0,'ready'],1),(['runs',0,'exit_code'],False),
 (['runs',0,'timeline','counter_schema','cook_total','tag'],'int'),(['runs',0,'timeline','insertion','ordered_barrier_verified'],1),(['runs',0,'timeline','initial','game_time_before'],89),
 (['runs',0,'timeline','samples',1,'counters','fuel_remaining'],1599),(['runs',0,'timeline','samples',1,'items',0,'count'],True),(['runs',0,'timeline','samples',2,'step','stable_game_time'],154),
 (['runs',0,'timeline','samples',3,'counters','cook_spent'],128),(['runs',0,'timeline','samples',5,'items',0,'id'],'minecraft:sand'),(['runs',0,'timeline','samples',7,'output_count'],True),
 (['runs',0,'timeline','samples',8,'game_time'],290),(['runs',0,'timeline','first_output_offset_ticks'],201),(['runs',0,'timeline','settle_remaining_fuel','requested_ticks'],1418),
 (['runs',1,'freeze','stable_game_time'],1714),(['runs',1,'restart','counters','fuel_total'],0),(['runs',1,'saved_state','block_entities_verified'],True),(['runs',1,'saved_state','sha256'],'0'*64),
 (['runs',1,'saved_state','margin_block_cells_verified'],110591)]
def reject(report,path):
 try: v=w.execute(binary,report,path);assert v['status']=='rejected',f'accepted hostile {report}'
 except (w.Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,RecursionError):pass
with tempfile.TemporaryDirectory() as tmp:
 p=pathlib.Path(tmp);f=p/'report.json'
 for path,val in cases:
  r=copy.deepcopy(orig);change(r,path,val);f.write_text(json.dumps(r));reject(f,private)
 # Duplicate top-level status plus valid original must reject.
 f.write_text('{"status":"pass",'+actual.read_text().lstrip()[1:]);reject(f,private)
 names=[v['saved_state']['snapshot_file'] for v in orig['runs']]
 for n in names:(p/n).write_bytes((private/n).read_bytes())
 name=names[1];s=json.loads((private/name).read_bytes())
 for path,val in [(['palette',s['states'][8+9*256+8*16]],{'id':'minecraft:furnace','properties':{'facing':'north','lit':'true'}}),(['states',0],True),(['block_entities',0,'items',0,'slot'],False),(['block_entities',0,'counters','cook_total'],199),(['block_entities',0,'items',0,'count'],2)]:
  m=copy.deepcopy(s);change(m,path,val);data=json.dumps(m).encode();(p/name).write_bytes(data)
  r=copy.deepcopy(orig);r['runs'][1]['saved_state']['sha256']=hashlib.sha256(data).hexdigest();f.write_text(json.dumps(r));reject(f,p)
print(f'PASS {len(cases)+6} hostile report/snapshot proof mutation rejections incl recomputed SHA tampering')
