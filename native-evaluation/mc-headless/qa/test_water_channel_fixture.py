#!/usr/bin/env python3
"""Synthetic exact geometry and fake console tests, no official game files."""
import hashlib,json,os
from pathlib import Path
import subprocess,sys,tempfile,unittest
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent))
import water_channel_fixture as w
from mc_server import Failure

def independent_entry(p,levels,mutation=None):
    x,y,z=p
    if y==200 and 0<=x<=13 and 7<=z<=9:ident,props='minecraft:stone',{}
    elif y==201 and ((0<=x<=13 and z in (7,9)) or (x in (0,13) and z==8)):ident,props='minecraft:stone',{}
    elif y==201 and z==8 and 1<=x<=12:
        level=levels[x-1];ident,props=('minecraft:air',{}) if level is None else ('minecraft:water',{'level':str(level)})
    else:ident,props='minecraft:air',{}
    if mutation=="hole" and p==(4,200,8):ident,props='minecraft:air',{}
    if mutation=="outside_fluid" and p==(2,201,6):ident,props='minecraft:water',{'level':'1'}
    if mutation=="bad_prop" and p==(2,201,8):ident,props='minecraft:water',{'level':'16'}
    return {'id':ident,'properties':props}

class Blocks:
    def __init__(self,o,levels,mutation):
        self.entries=[];self.inds=[]
        for i in range(4096):
            p=(o[0]+i%16,o[1]+i//256,o[2]+i//16%16)
            v=independent_entry(p,levels,mutation)
            if v not in self.entries:self.entries.append(v)
            self.inds.append(self.entries.index(v))
    def index_at(self,i):return self.inds[i]

def fake_parts(cx,cz,levels,mutation):
    return {sy:Blocks((cx*16,sy*16,cz*16),levels,mutation) for sy in range(11,14)}
def fake_export(levels,mutation):
    b=Blocks(w.ORIGIN,levels,mutation)
    return dict(schema_version=1,origin=list(w.ORIGIN),dimensions=[16,16,16],order="x-fastest,z-next,y-last",
        palette=b.entries,states=b.inds,properties_preserved=True)

class WaterFixture(unittest.TestCase):
    def run_fake(self,mode="ok",consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix="synthetic-water-protocol-") as t:
            root=Path(t);jar=root/"fake.jar";jar.write_bytes(b"FAKE WATER QA JAR");digest=hashlib.sha1(jar.read_bytes()).hexdigest()
            fake=root/"fake-java";fake.write_text((HERE/"fake_water_java.py").read_text().replace('MODE="ok"',"MODE="+repr(mode)));fake.chmod(0o700)
            work=root/"private";work.mkdir()
            if pin:
                call='import sys;sys.path.insert(0,sys.argv.pop(1));import water_channel_fixture as w;sys.exit(w.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))'
                args=[sys.executable,"-c",call,str(HERE.parent)]
            else: args=[sys.executable,str(HERE.parent/"water_channel_fixture.py")]
            args += ["--jar",str(jar),"--expected-sha1",digest,"--java",str(fake),"--work-dir",str(work),"--ready-timeout","1","--command-timeout","1","--heap-mib","512"]
            if consent:args.append("--accept-eula")
            r=subprocess.run(args,env={**os.environ,"JAVA_TOOL_OPTIONS":"FAKE_QA"},capture_output=True,text=True,timeout=25)
            commands=[json.loads(x) for x in (work/"fake-water-commands.jsonl").read_text().splitlines()] if (work/"fake-water-commands.jsonl").is_file() else []
            pidf=work/"fake-pid.txt"
            if pidf.exists():self.assertFalse(Path("/proc",pidf.read_text()).exists(),"fake subprocess leaked")
            return r.returncode,json.loads(r.stdout),commands,{f.name for f in work.iterdir()}
    def test_protocol_no_licenses_or_pin_bypass(self):
        for options in (dict(consent=False),dict(pin=False),dict(mode="bad_java")):
            rc,r,cmd,files=self.run_fake(**options)
            self.assertNotEqual(rc,0);self.assertEqual(r["status"],"failed");self.assertNotIn("eula.txt",files);self.assertFalse(cmd)
    def test_controlled_geometry_and_protocol(self):
        rc,r,cmds,_=self.run_fake()
        self.assertEqual(rc,0,r);self.assertEqual(r["scope"],"synthetic_protocol_fixture")
        self.assertEqual([x["phase"] for x in r["runs"]],list(w.PHASES))
        for i,stage in enumerate(r["runs"],1):
            self.assertEqual(stage["exit_code"],0);self.assertTrue(stage["predicate_verified"] and stage["save_flush"])
            self.assertIn("saved_water_skipped",stage)
            cmd=[x["command"] for x in cmds if x["boot"]==i]
            if i in (2,4):self.assertFalse(any(x.startswith(("setblock ","fill ")) for x in cmd),cmd)
        self.assertEqual(len(w.STONE_CELLS),72);self.assertEqual(len(w.CHANNEL),12);self.assertGreaterEqual(w.SETTLE_TICKS,200)
        for c in w.edits("flowing")[:6]:
            t=list(map(int,c.split()[1:7]));self.assertLessEqual((t[3]-t[0]+1)*(t[4]-t[1]+1)*(t[5]-t[2]+1),32768)
    def test_failed_property_confirm_still_clean_stop_no_false_success(self):
        for mode in ("missing_source","wrong_flow","restart_corrupt"):
            rc,r,cmd,_=self.run_fake(mode)
            self.assertNotEqual(rc,0,r);self.assertEqual(r["status"],"failed")
            self.assertTrue(r["runs"][-1]["save_flush"]);self.assertEqual(r["runs"][-1]["exit_code"],0)
            self.assertFalse(r["runs"][-1]["predicate_verified"])
    def test_exact_section_and_observed_difference_preserved(self):
        good=[0,1,2,3,4,5,6,7,None,None,None,None]
        # A wrong level or a new second source is observed, not coerced.
        for levels,phase,miss in [(good,"flowing",0),([None]*12,"restart_removed",0),
                ([0,1,2,3,4,5,6,6,None,None,None,None],"flowing",1),([0,0,2,3,4,5,6,7,None,None,None,None],"flowing",1)]:
            with self.subTest(phase=phase,mismatch=miss),tempfile.TemporaryDirectory() as t:
                with patch.object(w,"read_region",return_value=b""),patch.object(w,"parse_chunk",side_effect=lambda _,cx,cz:fake_parts(cx,cz,levels,None)),patch.object(w,"export_section",side_effect=lambda *_:fake_export(levels,None)):
                    out=w.read_and_export(t,phase)
                self.assertEqual(out["observed_levels"],levels);self.assertEqual(out["level_mismatches"],miss)
                self.assertEqual(out["margin_block_cells_verified"],110592);self.assertEqual(out["target_cells_verified"],4096)
                self.assertTrue((Path(t)/out["snapshot_file"]).is_file())
                self.assertEqual(out["comparison"],"exact" if not miss else "observed_differs")
    def test_outside_water_hole_bad_property_and_missing_section_fail(self):
        levels=[0,1,2,3,4,5,6,7,None,None,None,None]
        for mutation in ('hole','outside_fluid','bad_prop','missing'):
            def parse(_,cx,cz):
                a=fake_parts(cx,cz,levels,mutation)
                if mutation=="missing" and (cx,cz)==(-1,-1):del a[11]
                return a
            with self.subTest(mutation=mutation),tempfile.TemporaryDirectory() as t:
                with patch.object(w,"read_region",return_value=b""),patch.object(w,"parse_chunk",side_effect=parse),patch.object(w,"export_section",side_effect=lambda *_:fake_export(levels,mutation)):
                    with self.assertRaises(Failure):w.read_and_export(t,"flowing")
                self.assertFalse(list(Path(t).glob("water-private*")))
if __name__=="__main__":unittest.main(verbosity=2)
