#!/usr/bin/env python3
"""Synthetic protocol, SNBT/NBT and report mutations; never runs official game."""
import copy,hashlib,json,os,struct,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import hopper_timing_fixture as h
from anvil_probe import ProbeError
from verify_hopper_timeline import validate_timeline

def s(v):v=v.encode();return struct.pack('>H',len(v))+v
def tag(t,k,v):return bytes([t])+s(k)+v
def i32(v):return struct.pack('>i',v)
def compound(*tags):return b''.join(tags)+b'\0'
def items(n,slot=0,count_tag=3,extra=False):
    if n is None:return None
    if n==0:return b'\0'+i32(0)
    tags=[tag(1,'Slot',bytes([slot])),tag(count_tag,'count',i32(n) if count_tag==3 else bytes([n])),tag(8,'id',s('minecraft:stone'))]
    if extra:tags.append(tag(10,'components',compound()))
    return b'\x0a'+i32(1)+compound(*tags)
def be(p,ident,n,**opts):
    tags=[tag(8,'id',s(ident)),*(tag(3,k,i32(v))for k,v in zip('xyz',p))]
    payload=items(n,**opts)
    if payload is not None:tags.append(tag(9,'Items',payload))
    if ident=='minecraft:hopper':tags.append(tag(3,'TransferCooldown',i32(0)))
    return compound(*tags)
def nbt(*bes):return b'\x0a'+s('')+compound(tag(3,'DataVersion',i32(4440)),tag(3,'xPos',i32(0)),tag(3,'zPos',i32(0)),tag(8,'Status',s('minecraft:full')),tag(9,'block_entities',b'\x0a'+i32(len(bes))+b''.join(bes)))

class Hopper(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-hopper-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE HOPPER QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_hopper_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import hopper_timing_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'hopper_timing_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            p=subprocess.run(argv,capture_output=True,text=True,timeout=20,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-hopper-commands.jsonl').read_text().splitlines()]if (work/'fake-hopper-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return p.returncode,json.loads(p.stdout),cmds,{x.name for x in work.iterdir()}
    def test_pin_and_consent(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmd,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmd);self.assertNotIn('eula.txt',files)
    def test_fake_timeline(self):
        rc,r,cmd,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');t=r['runs'][0]['timeline'];summary=validate_timeline(t);self.assertEqual(summary['transfer_offsets_ticks'],[1,9,17,25]);self.assertEqual(summary['transfer_intervals_ticks'],[8,8,8]);self.assertFalse(any(c['command'].startswith(('fill ','setblock ','item replace ','tick freeze'))for c in cmd if c['boot']==2))
        for change in (lambda x:x['samples'][0]['hopper_items'][0].update(count=True),lambda x:x['samples'][0].update(transfer_cooldown=True),lambda x:x['samples'][1].update(contents_rechecked=False),lambda x:x['samples'][1]['step'].update(after_game_time=0),lambda x:x['samples'][2].update(game_time_after=0),lambda x:x.update(observed_transfer_offsets_ticks=[1,8,17,25]),lambda x:x['samples'][3].update(chest_count=2)):
            bad=copy.deepcopy(t);change(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_fail_closed(self):
        for mode in ('no_insert','insert_clock_jump','bad_snbt','duplicate_field','changed_recheck','bad_cooldown','multi_transfer','item_loss','step_jump','clock_leak','wrong_restart'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_snbt_grammar(self):
        self.assertEqual(h.parse_items_snbt('[]'),[]);self.assertEqual(h.parse_items_snbt('[{id: "minecraft:stone", count: 4, Slot: 0b}]'),[{'slot':0,'count':4,'id':'minecraft:stone'}])
        for bad in ('[{Slot: 0, count: 4, id: "minecraft:stone"}]','[{Slot: 0b, count: 4b, id: "minecraft:stone"}]','[{Slot: 0b, count: 4, id: "minecraft:dirt"}]','[{Slot: 0b, count: 4, count: 3, id: "minecraft:stone"}]','[{Slot: 0b, count: 4, id: "minecraft:stone", components: {}}]','[{Slot: 1b, count: 4, id: "minecraft:stone"}]','[{Slot: 0b, count: 5, id: "minecraft:stone"}]','[{Slot: 0b, count: 1, id: "minecraft:stone"}, {Slot: 1b, count: 1, id: "minecraft:stone"}]'):
            with self.assertRaises(h.Failure):h.parse_items_snbt(bad)
        for bad in ('0b','0.0','NaN','81','-2','01'):
            with self.assertRaises(h.Failure):h.parse_cooldown(bad)
    def test_strict_closed_container_nbt(self):
        p=h.HOPPER;c=h.CHEST;hp=be(p,'minecraft:hopper',0);cp=be(c,'minecraft:chest',4)
        got=h.read_block_entities(nbt(hp,cp),0,0);self.assertEqual(got[p]['items'],[]);self.assertEqual(got[c]['items'],[{'slot':0,'count':4,'id':'minecraft:stone'}]);self.assertEqual(got[p]['transfer_cooldown'],0)
        for bad in (nbt(be(p,'minecraft:hopper',None),cp),nbt(hp,be(c,'minecraft:chest',4,slot=1)),nbt(hp,be(c,'minecraft:chest',4,count_tag=1)),nbt(hp,be(c,'minecraft:chest',4,extra=True)),nbt(hp,cp,cp),nbt(hp,cp,be((10,201,8),'minecraft:chest',0)),nbt(hp,cp)+b'\0',nbt(hp,cp)[:-1]):
            with self.assertRaises(ProbeError):h.read_block_entities(bad,0,0)
if __name__=='__main__':unittest.main(verbosity=2)
