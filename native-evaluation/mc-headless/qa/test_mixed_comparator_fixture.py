#!/usr/bin/env python3
"""Synthetic mixed comparator protocol, strict identities and closed NBT tests."""
import copy,hashlib,json,os,struct,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import mixed_comparator_fixture as m
from anvil_probe import ProbeError
from verify_mixed_comparator import validate_timeline
from test_comparator_inventory_fixture import tag,comp,i,s,entity,comparator,nbt

def stack(slot,ident,count,count_tag=3,extra=False):
    fields=[tag(1,'Slot',bytes([slot])),tag(8,'id',s(ident)),tag(count_tag,'count',i(count)if count_tag==3 else bytes([count]))]
    if extra:fields.append(tag(10,'components',comp()))
    return comp(*fields)
def chest(*stacks):return entity(m.CHEST,'minecraft:chest',[tag(9,'Items',b'\x0a'+i(len(stacks))+b''.join(stacks))])
class Mixed(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-mixed-comparator-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE MIXED COMPARATOR QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_mixed_comparator_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import mixed_comparator_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'mixed_comparator_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            p=subprocess.run(argv,capture_output=True,text=True,timeout=30,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-mixed-commands.jsonl').read_text().splitlines()]if (work/'fake-mixed-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return p.returncode,json.loads(p.stdout),cmds,{x.name for x in work.iterdir()}
    def test_pin_consent(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmds);self.assertNotIn('eula.txt',files)
    def test_nonformula_synthetic_outputs_and_mutations(self):
        rc,r,cmds,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');t=r['runs'][0]['timeline'];s=validate_timeline(t);self.assertEqual(s['observed_signals'],[0,1,2,3,4,5,6,13,14,0,6]);self.assertFalse(s['formula_assumed']);self.assertFalse(any(x['command'].startswith(('fill ','setblock ','item replace '))for x in cmds if x['boot']==2))
        for fn in (lambda x:x['samples'][2]['items'][0].update(id=m.STONE),lambda x:x['samples'][2]['items'][0].update(count=17),lambda x:x['samples'][3]['items'][0].update(count=True),lambda x:x['samples'][6].update(comparator_output=True),lambda x:x['samples'][6].update(dust_power=0),lambda x:x['samples'][6].update(game_time_after=0),lambda x:x['edits'][2].update(commands=[]),lambda x:x['samples'][-1].update(label='wrong')):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_adverse_protocol_modes(self):
        for mode in ('inert','no_edit','edit_clock_jump','bad_identity','bad_count','bad_type','signal_tag_change','dual_predicate','disagree_signal','wrong_repeat','wrong_restart','clock_leak'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_typed_mixed_items(self):
        text='[{Slot: 2b, count: 1, id: "minecraft:wooden_shovel"}, {Slot: 0b, count: 64, id: "minecraft:stone"}, {Slot: 1b, count: 16, id: "minecraft:egg"}]';self.assertEqual(m.parse_items(text),m.TRIPLE)
        for bad in (text.replace('count: 64','count: 65'),text.replace('count: 16','count: 17'),text.replace('count: 1, id: "minecraft:wooden_shovel"','count: 2, id: "minecraft:wooden_shovel"'),text.replace('wooden_shovel','iron_shovel'),text.replace('Slot: 2b','Slot: 2'),text.replace('Slot: 2b','Slot: 0b'),text.replace('"minecraft:egg"','"minecraft:egg", components: {}')):
            with self.assertRaises(m.Failure):m.parse_items(bad)
    def test_strict_saved_mixed_identity(self):
        schema={'name':'OutputSignal','tag':'int','initial':0};good=chest(stack(0,m.STONE,64),stack(1,m.EGG,16),stack(2,m.SHOVEL,1));co=comparator();out=m.read_entities(nbt(good,co),0,0,schema);self.assertEqual(out[m.CHEST]['items'],m.TRIPLE);self.assertEqual(out[m.COMP]['signal'],2)
        for bad in (nbt(chest(stack(0,m.EGG,17)),co),nbt(chest(stack(0,m.SHOVEL,2)),co),nbt(chest(stack(0,m.STONE,65)),co),nbt(chest(stack(0,'minecraft:iron_shovel',1)),co),nbt(chest(stack(0,m.EGG,1,count_tag=1)),co),nbt(chest(stack(0,m.EGG,1,extra=True)),co),nbt(chest(stack(0,m.EGG,1),stack(0,m.STONE,2)),co),nbt(good,comparator(tag_type=1)),nbt(good,co)[:-1],nbt(good,co)+b'\0'):
            with self.assertRaises(ProbeError):m.read_entities(bad,0,0,schema)
if __name__=='__main__':unittest.main(verbosity=2)
