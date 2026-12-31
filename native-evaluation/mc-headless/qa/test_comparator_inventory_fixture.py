#!/usr/bin/env python3
"""Synthetic comparator protocol, no fullness formula, typed NBT/parser tests."""
import copy,hashlib,json,os,struct,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import comparator_inventory_fixture as c
from anvil_probe import ProbeError
from verify_comparator_inventory import validate_timeline

def s(v):b=v.encode();return struct.pack('>H',len(b))+b
def tag(t,k,v):return bytes([t])+s(k)+v
def comp(*ts):return b''.join(ts)+b'\0'
def i(v):return struct.pack('>i',v)
def stack(slot,n,count_tag=3,extra=False):
    ts=[tag(1,'Slot',bytes([slot])),tag(count_tag,'count',i(n)if count_tag==3 else bytes([n])),tag(8,'id',s('minecraft:stone'))]
    if extra:ts.append(tag(10,'components',comp()))
    return comp(*ts)
def entity(pos,ident,payload):return comp(tag(8,'id',s(ident)),*(tag(3,k,i(v))for k,v in zip('xyz',pos)),*payload)
def chest(*stacks):return entity(c.CHEST,'minecraft:chest',[tag(9,'Items',b'\x0a'+i(len(stacks))+b''.join(stacks))])
def comparator(tag_type=3,v=2):return entity(c.COMP,'minecraft:comparator',[tag(tag_type,'OutputSignal',i(v)if tag_type==3 else bytes([v]))])
def nbt(*es):return b'\x0a'+s('')+comp(tag(3,'DataVersion',i(4440)),tag(3,'xPos',i(0)),tag(3,'zPos',i(0)),tag(8,'Status',s('minecraft:full')),tag(9,'block_entities',b'\x0a'+i(len(es))+b''.join(es)))
class Comparator(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-comparator-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE COMPARATOR QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_comparator_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import comparator_inventory_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'comparator_inventory_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            p=subprocess.run(argv,capture_output=True,text=True,timeout=30,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-comparator-commands.jsonl').read_text().splitlines()]if (work/'fake-comparator-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return p.returncode,json.loads(p.stdout),cmds,{x.name for x in work.iterdir()}
    def test_pin_consent(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmds);self.assertNotIn('eula.txt',files)
    def test_synthetic_observed_nonformula_and_mutations(self):
        rc,r,cmds,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');t=r['runs'][0]['timeline'];s=validate_timeline(t);self.assertEqual(s['observed_signals'],[0,1,2,3,4,8,13,14,0,4]);self.assertFalse(s['formula_assumed']);self.assertFalse(any(x['command'].startswith(('fill ','setblock ','item replace '))for x in cmds if x['boot']==2))
        for fn in (lambda x:x['samples'][1]['items'][0].update(count=True),lambda x:x['samples'][1].update(comparator_output=True),lambda x:x['samples'][1].update(dust_power=0),lambda x:x['samples'][1].update(lamp_lit=False),lambda x:x['samples'][1].update(game_time_after=0),lambda x:x['edits'][0].update(commands=[]),lambda x:x['edits'][0].update(game_time_after=0),lambda x:x['samples'][1].update(contents_rechecked=False)):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_failed_protocol(self):
        for mode in ('inert','no_edit','edit_clock_jump','bad_items','signal_tag_change','ambiguous_field','dual_predicate','disagree_signal','lamp_mismatch','wrong_repeat','wrong_restart','clock_leak'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_typed_inventory_and_signal(self):
        self.assertEqual(c.parse_items('[{count: 60, Slot: 1b, id: "minecraft:stone"}, {Slot: 0b, id: "minecraft:stone", count: 64}]'),c.expected_items(124));self.assertEqual(c.signal_value('15'),(15,'int'));self.assertEqual(c.signal_value('15b'),(15,'byte'));self.assertEqual(c.signal_value('15s'),(15,'short'))
        for bad in ('[{Slot: 0, count: 1, id: "minecraft:stone"}]','[{Slot: 0b, count: 65, id: "minecraft:stone"}]','[{Slot: 27b, count: 1, id: "minecraft:stone"}]','[{Slot: 0b, count: 1b, id: "minecraft:stone"}]','[{Slot: 0b, count: 1, id: "minecraft:stone", components: {}}]','[{Slot: 0b, count: 1, id: "minecraft:stone"}, {Slot: 0b, count: 2, id: "minecraft:stone"}]'):
            with self.assertRaises(c.Failure):c.parse_items(bad)
        for bad in ('16','-1','0.0','1f','NaN','01'):
            with self.assertRaises(c.Failure):c.signal_value(bad)
    def test_closed_typed_entities(self):
        schema={'name':'OutputSignal','tag':'int','initial':0};h=chest(stack(0,64),stack(1,60));co=comparator();v=c.read_entities(nbt(h,co),0,0,schema);self.assertEqual(v[c.CHEST]['items'],c.expected_items(124));self.assertEqual(v[c.COMP]['signal'],2)
        for bad in (nbt(chest(stack(0,65)),co),nbt(chest(stack(0,64,count_tag=1)),co),nbt(chest(stack(0,64,extra=True)),co),nbt(chest(stack(0,64),stack(0,1)),co),nbt(h,comparator(tag_type=1)),nbt(h,comparator(v=16)),nbt(h,co,co),nbt(h,co)[:-1],nbt(h,co)+b'\0'):
            with self.assertRaises(ProbeError):c.read_entities(bad,0,0,schema)
if __name__=='__main__':unittest.main(verbosity=2)
