"""Independent hostile typed BE/phase/closed proof mutations."""
import copy,hashlib,importlib.util,json,pathlib,tempfile,sys
PATH=pathlib.Path(__file__).resolve().parent/'verify_piston.py'
if len(sys.argv)!=4: raise SystemExit('usage: independent_wrapper.py MODEL_BIN PRIVATE_REPORT PRIVATE_RUN_DIR')
spec=importlib.util.spec_from_file_location('verify_piston',PATH);w=importlib.util.module_from_spec(spec);spec.loader.exec_module(w)
private=pathlib.Path(sys.argv[3]).resolve(strict=True);actual=pathlib.Path(sys.argv[2]).resolve(strict=True);orig=json.loads(actual.read_text());binary=pathlib.Path(sys.argv[1]).resolve(strict=True)
g=w.execute(binary,actual,private);assert g['status']=='pass' and g['native_pending_motion_persistence_verified'] is False
def setv(obj,path,value):
 for k in path[:-1]:obj=obj[k]
 obj[path[-1]]=value
P=['runs',0,'timeline'];M=P+['extension_samples',1,'positions','target','moving_be','data'];R=P+['retraction_samples',2,'positions','base','moving_be','data']
cases=[
 (['schema_version'],True),(['jar','sha256'],'bad'),(['settings','online-mode'],'false'),(['geometry','power_source'],[7.0,201,8]),(['runs',0,'ready'],1),(['moving_be_complete'],False),
 (P+['power_on','game_time_after'],90),(P+['initial','positions','target','state'],'stone'),(P+['extension_samples',1,'step','stable_game_time'],89),
 (M+['facing'],4),(M+['facing_tag'],'int'),(M+['extending'],1),(M+['source'],True),(M+['progress'],0),(M+['progress'],-0.0),(M+['progress_decimal'],'0.00'),
 (M+['moved_state','id'],'minecraft:air'),(M+['position'],[10.0,201,8]),(R+['progress'],0.0),(R+['source'],False),
 (R+['moved_state','properties','extended'],'true'),(P+['extension_samples',1,'positions','front','moving_be','status'],'unverified'),
 (P+['power_off','game_time_after'],95),(P+['retraction_samples',4,'positions','front','state'],'stone'),(P+['moving_be_typed_verified_samples'],5),
 (P+['first_retracted_settled_phase_offset_ticks'],4),(P+['final','source_on'],True),(['runs',0,'saved_state','margin_block_entities_verified_empty'],False),(['runs',1,'freeze','stable_game_time'],123)]
def reject(f,p):
 try:res=w.execute(binary,f,p);assert res['status']=='rejected'
 except(w.Invalid,ValueError,KeyError,TypeError,OSError,UnicodeError,RecursionError):pass
with tempfile.TemporaryDirectory() as tmp:
 p=pathlib.Path(tmp);f=p/'r.json'
 for path,v in cases:
  r=copy.deepcopy(orig);setv(r,path,v);f.write_text(json.dumps(r));reject(f,private)
 f.write_text('{"status":"pass",'+actual.read_text().lstrip()[1:]);reject(f,private)
 names=[v['saved_state']['snapshot_file'] for v in orig['runs']]
 for name in names:(p/name).write_bytes((private/name).read_bytes())
 name=names[0];s=json.loads((private/name).read_bytes())
 for path,v in [(['states',0],True),(['palette',s['states'][8+9*256+8*16]],{'id':'minecraft:piston','properties':{'facing':'east','extended':'true'}}),(['block_entities'],[{'id':'minecraft:piston'}]),(['states',10+9*256+8*16],s['states'][0])]:
  m=copy.deepcopy(s);setv(m,path,v);raw=json.dumps(m).encode();(p/name).write_bytes(raw)
  r=copy.deepcopy(orig);r['runs'][0]['saved_state']['sha256']=hashlib.sha256(raw).hexdigest();f.write_text(json.dumps(r));reject(f,p)
print(f'PASS {len(cases)+5} hostile typed moving-BE/phase/rehashed closed proof mutation rejects')
