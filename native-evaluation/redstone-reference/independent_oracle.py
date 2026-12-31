"""Independent synthetic AND actual redstone fixture oracle; no game run."""
import collections,copy,importlib.util,json,pathlib,subprocess,sys,tempfile
src=pathlib.Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location("verify_ref",src/"verify_reference.py")
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
if len(sys.argv) not in (2,3): raise SystemExit("usage: independent_oracle.py MODEL_BIN [PRIVATE_SNAPSHOT_DIR]")
model=pathlib.Path(sys.argv[1]).resolve(strict=True)
if not model.exists():raise SystemExit("Model needed")
phases=['powered','off','repowered','restart']
lengths=[(2,1),(5,4),(15,7),(16,10),(17,13)]
origins=[0,16]
# independent geometry expectation, formula does not use module expected cells.
def block(name,props=None):
    return {'id':'minecraft:'+name,'properties':{} if props is None else props}
def expected(x,y,z,phase):
    n=next((length for length,row in lengths if row==z),None)
    if n is None or not 1<=x<=n+2 or y not in (100,101):return block('air')
    if y==100:return block('stone')
    if x==1:return block('air' if phase=='off' else 'redstone_block')
    if x==n+2:return block('redstone_lamp',{'lit':str(phase!='off' and n<16).lower()})
    power=0 if phase=='off' else max(17-x,0)
    return block('redstone_wire',{'east':'side','west':'side','north':'none','south':'none','power':str(power)})
def section(phase,offset):
    palette=[];indices=[]
    for y in range(96,112):
        for z in range(16):
            for x in range(offset,offset+16):
                state=expected(x,y,z,phase)
                if state not in palette:palette.append(state)
                indices.append(palette.index(state))
    return dict(schema_version=1,origin=[offset,96,0],dimensions=[16]*3,
                order='x-fastest,z-next,y-last',palette=palette,states=indices,properties_preserved=True)
def path(d,p,o):return d/f'redstone-private-{p}-x{o}-y96-z0.json'
def write(d,p,o,s):path(d,p,o).write_text(json.dumps(s))
def state(s,x,y,z,new):
    if new not in s['palette']:s['palette'].append(new)
    s['states'][x-s['origin'][0]+(z*16)+(y-96)*256]=s['palette'].index(new)
def run(d):return subprocess.run([sys.executable,str(src/'verify_reference.py'),'--model-bin',str(model),'--snapshots',str(d)],capture_output=True,text=True,timeout=10)
def check_run(d,good):
    p=run(d);r=json.loads(p.stdout)
    assert (p.returncode==0)==good,(r,p.stderr);assert(r['status']=='pass')==good
    return r
with tempfile.TemporaryDirectory() as tmp:
    d=pathlib.Path(tmp)
    originals={(p,o):section(p,o) for p in phases for o in origins}
    for (p,o),s in originals.items():write(d,p,o,s)
    r=check_run(d,True);assert r['total_cells_checked']==32768 and r['mismatches']==0
    checks=[]
    def mutate(label,p,o,fn):
        s=copy.deepcopy(originals[p,o]);fn(s);write(d,p,o,s)
        check_run(d,False);write(d,p,o,originals[p,o]);checks.append(label)
    mutate('unrequested branch', 'powered',0,lambda s:state(s,4,101,5,block('redstone_wire',{'east':'side','west':'side','north':'side','south':'none','power':'11'})))
    mutate('unrequested elevated wire','powered',0,lambda s:state(s,5,102,4,expected(5,101,4,'powered')))
    mutate('wrong west/east shape','powered',0,lambda s:state(s,2,101,1,dict(id='minecraft:redstone_wire',properties={'east':'side','west':'none','north':'none','south':'none','power':'15'})))
    mutate('cross seam missed support','repowered',16,lambda s:state(s,16,100,7,block('air')))
    mutate('cross seam power mismatch','repowered',16,lambda s:state(s,16,101,7,dict(id='minecraft:redstone_wire',properties={'east':'side','west':'side','north':'none','south':'none','power':'0'})))
    mutate('lamp 16 lit wrong','restart',16,lambda s:state(s,18,101,10,block('redstone_lamp',{'lit':'true'})))
    mutate('source not off', 'off',0,lambda s:state(s,1,101,1,block('redstone_block')))
    mutate('wire extra property','restart',0,lambda s:state(s,3,101,4,block('redstone_wire',{'east':'side','west':'side','north':'none','south':'none','power':'14','new':'true'})))
    mutate('air properties outside fixture','restart',16,lambda s:state(s,31,111,15,block('air',{'bad':'true'})))
    mutate('duplicate origin','restart',16,lambda s:s.update(origin=[0,96,0]))
    mutate('misaligned origin','restart',16,lambda s:s.update(origin=[17,96,0]))
    mutate('wrong order','restart',16,lambda s:s.update(order='z-fastest,x-next,y-last'))
    mutate('index out of bounds','restart',16,lambda s:s['states'].__setitem__(0,len(s['palette'])))
    mutate('index bool','restart',16,lambda s:s['states'].__setitem__(0,False))
    mutate('short section','restart',16,lambda s:s['states'].pop())
    p=path(d,'off',16);p.unlink();check_run(d,False);checks.append('missing section');write(d,'off',16,originals['off',16])
    p=path(d,'off',16);p.write_text('{"schema_version":1,"schema_version":1}');check_run(d,False);checks.append('duplicate JSON');write(d,'off',16,originals['off',16])
    print(f'PASS independent synthetic fixture, 32768 exact cells; {len(checks)} malformed/topology/power/phase negatives')
# Separately validate every native length across 2..64 (model accepts unique counts).
proc=subprocess.run([str(model),*[str(i) for i in range(2,65)]],capture_output=True,text=True,timeout=10)
assert proc.returncode==0
doc=json.loads(proc.stdout);assert len(doc['lines'])==63
wires=0
for n,line in enumerate(doc['lines'],2):
  assert line['wire_count']==n
  for p,phase in zip(line['phases'],phases):
    assert p['phase']==phase
    assert p['source']==block('air' if phase=='off' else 'redstone_block')
    assert p['lamp']==block('redstone_lamp',{'lit':str(phase!='off' and n<=15).lower()})
    for i,w in enumerate(p['wires']):
      assert w==block('redstone_wire',{'east':'side','west':'side','north':'none','south':'none','power':str(0 if phase=='off' else max(0,15-i))})
      wires+=1
for args in ([],['0'],['1'],['65'],['-2'],['02'],['+2'],['2','2'],['18446744073709551615']):
 p=subprocess.run([str(model),*args],capture_output=True,text=True,timeout=10);assert p.returncode!=0 and p.stdout==''
print(f'PASS independent model formula all 63 lengths, {wires} phase wires; 9 invalid CLI requests rejected')
if len(sys.argv)>2:
    d=pathlib.Path(sys.argv[2]);counts=collections.Counter()
    for p in phases:
      for o in origins:
        s=module.read_section(path(d,p,o));assert s['origin']==[o,96,0]
        for i,index in enumerate(s['states']):
          actual=s['palette'][index];exp=expected(i%16+o,i//256+96,(i//16)%16,p)
          if exp['id']=='minecraft:air':
            assert actual['id'] in ('minecraft:air','minecraft:cave_air','minecraft:void_air') and actual['properties']=={},(p,o,i)
          else:assert actual==exp,(p,o,i,actual,exp)
          counts[p]+=1
    assert all(counts[phase]==8192 for phase in phases)
    print(f'PASS actual snapshot independent all {sum(counts.values())} cells')
