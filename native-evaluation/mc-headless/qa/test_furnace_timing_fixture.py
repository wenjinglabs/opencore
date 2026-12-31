#!/usr/bin/env python3
"""Synthetic furnace protocol, strict SNBT/NBT and report mutations."""
import copy,hashlib,json,os,struct,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import furnace_timing_fixture as f
from anvil_probe import ProbeError
from verify_furnace_timeline import validate_timeline

def s(x):b=x.encode();return struct.pack('>H',len(b))+b
def tag(t,k,v):return bytes([t])+s(k)+v
def comp(*tags):return b''.join(tags)+b'\0'
def i32(v):return struct.pack('>i',v)
def short(v):return struct.pack('>h',v)
def inventory(slot=2,ident='minecraft:stone',count=1,ctag=3,extra=False):
    fields=[tag(1,'Slot',bytes([slot])),tag(ctag,'count',i32(count) if ctag==3 else bytes([count])),tag(8,'id',s(ident))]
    if extra:fields.append(tag(10,'components',comp()))
    return b'\x0a'+i32(1)+comp(*fields)
def entity(p=(8,201,8),items=None,missing=None,wrong_tag=None):
    fields=[tag(8,'id',s('minecraft:furnace')),*(tag(3,k,i32(v))for k,v in zip('xyz',p)),tag(9,'Items',inventory()if items is None else items)]
    for k,name in f.COUNTERS.items():
        if k==missing:continue
        v={'cook_spent':0,'cook_total':10,'fuel_remaining':0,'fuel_total':40}[k];fields.append(tag(3,name,i32(v))if k==wrong_tag else tag(2,name,short(v)))
    return comp(*fields)
def nbt(*entities):return b'\x0a'+s('')+comp(tag(3,'DataVersion',i32(4440)),tag(3,'xPos',i32(0)),tag(3,'zPos',i32(0)),tag(8,'Status',s('minecraft:full')),tag(9,'block_entities',b'\x0a'+i32(len(entities))+b''.join(entities)))

class Furnace(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-furnace-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE FURNACE QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_furnace_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import furnace_timing_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'furnace_timing_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            r=subprocess.run(argv,capture_output=True,text=True,timeout=20,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-furnace-commands.jsonl').read_text().splitlines()]if (work/'fake-furnace-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return r.returncode,json.loads(r.stdout),cmds,{x.name for x in work.iterdir()}
    def test_consent_and_pin(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmds);self.assertNotIn('eula.txt',files)
    def test_protocol_and_report(self):
        rc,r,cmds,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');t=r['runs'][0]['timeline'];a=validate_timeline(t);self.assertEqual(a['observed_cook_total'],10);self.assertEqual(a['observed_fuel_total'],40);self.assertEqual(a['first_output_offset_ticks'],10);self.assertFalse(any(x['command'].startswith(('fill ','setblock ','item replace '))for x in cmds if x['boot']==2))
        for fn in (lambda x:x['samples'][0]['items'][0].update(count=True),lambda x:x['samples'][1]['counters'].update(cook_total=True),lambda x:x['samples'][1]['step'].update(after_game_time=1),lambda x:x['samples'][1].update(contents_rechecked=False),lambda x:x.update(first_output_offset_ticks=9),lambda x:x['counter_schema']['cook_spent'].update(tag='byte'),lambda x:x['final'].update(lit=True),lambda x:x['settle_remaining_fuel'].update(requested_ticks=0)):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_fail_closed(self):
        for mode in ('no_insert','insert_clock_jump','missing_counter','bad_items','counter_tag_change','counter_recheck','dual_lit','bad_output','step_jump','clock_leak','wrong_restart'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_snbt(self):
        self.assertEqual(f.counter('1600s'),(1600,'short'));self.assertEqual(f.counter('200'),(200,'int'));self.assertEqual(f.parse_items('[]'),[])
        self.assertEqual(f.parse_items('[{id: "minecraft:coal", count: 1, Slot: 1b}, {Slot: 0b, count: 1, id: "minecraft:cobblestone"}]'),[{'id':'minecraft:cobblestone','count':1,'slot':0},{'id':'minecraft:coal','count':1,'slot':1}])
        self.assertEqual(f.top_fields('{a: 0s, b: {}, Items: [], id: "minecraft:furnace"}')['Items'],'[]')
        for bad in ('{a: 0, a: 1}','{a: [}','{a: "x}'):
            with self.assertRaises(f.Failure):f.top_fields(bad)
        for bad in ('1b','1.0','-1s','NaN','100001','01'):
            with self.assertRaises(f.Failure):f.counter(bad)
        for bad in ('[{Slot: 0, count: 1, id: "minecraft:cobblestone"}]','[{Slot: 2b, count: 1, id: "minecraft:coal"}]','[{Slot: 0b, count: 1, count: 1, id: "minecraft:cobblestone"}]','[{Slot: 0b, count: 2, id: "minecraft:cobblestone"}]','[{Slot: 0b, count: 1, id: "minecraft:cobblestone", components: {}}]','[{Slot: 1b, count: 1, id: "minecraft:coal"}, {Slot: 1b, count: 1, id: "minecraft:coal"}]'):
            with self.assertRaises(f.Failure):f.parse_items(bad)
    def test_closed_typed_nbt(self):
        schema={k:{'name':v,'tag':'short','initial':0}for k,v in f.COUNTERS.items()};good=entity();r=f.read_entities(nbt(good),0,0,schema);self.assertEqual(r[f.FURNACE]['items'],[{'slot':2,'count':1,'id':'minecraft:stone'}]);self.assertEqual(r[f.FURNACE]['counters']['fuel_total'],40)
        for bad in (nbt(entity(missing='cook_total')),nbt(entity(wrong_tag='fuel_total')),nbt(entity(items=inventory(slot=0))),nbt(entity(items=inventory(ctag=1))),nbt(entity(items=inventory(extra=True))),nbt(good,good),nbt(good,entity(p=(9,201,8))),nbt(good)[:-1],nbt(good)+b'\0'):
            with self.assertRaises(ProbeError):f.read_entities(bad,0,0,schema)
if __name__=='__main__':unittest.main(verbosity=2)
