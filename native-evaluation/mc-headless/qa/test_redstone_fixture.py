#!/usr/bin/env python3
"""Synthetic protocol and independent section-contract tests; actual server run separate."""
import sys,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import mc_server as m
from test_fake_runner import FakeRunner

# Independent analytical expected shape used only for synthetic validation:
# 15 strength at source-adjacent dust, falling by one per additional dust.
LINES=((2,1),(5,4),(15,7),(16,10),(17,13))
ORIGINS=((0,96,0),(16,96,0))
def fixture(origin,on):
    pal=[{"id":"minecraft:air","properties":{}}];idx=[0]*4096
    ox,oy,oz=origin
    def put(x,y,z,ident,props={}):
        if not (ox<=x<ox+16 and oy<=y<oy+16 and oz<=z<oz+16):return
        entry={"id":"minecraft:"+ident,"properties":props}
        if entry not in pal:pal.append(entry)
        idx[(y-oy)*256+(z-oz)*16+(x-ox)]=pal.index(entry)
    for n,z in LINES:
        for x in range(1,n+3):put(x,100,z,"stone")
        if on:put(1,101,z,"redstone_block")
        for i in range(n):
            put(2+i,101,z,"redstone_wire",{"east":"side","west":"side","north":"none","south":"none","power":str(max(0,15-i) if on else 0)})
        put(n+2,101,z,"redstone_lamp",{"lit":"true" if on and n<=15 else "false"})
    return dict(schema_version=1,origin=list(origin),dimensions=[16]*3,order="x-fastest,z-next,y-last",palette=pal,states=idx,properties_preserved=True)

class RedstoneFixture(unittest.TestCase):
    def test_controlled_setup_and_sections(self):
        self.assertEqual(m.REDSTONE_LINES,LINES);self.assertEqual(m.REDSTONE_ORIGINS,ORIGINS)
        for on,count in ((True,130),(False,125)):
            results=[m.validate_redstone_section(fixture(origin,on),origin,on) for origin in ORIGINS]
            self.assertEqual(sum(r["cells_verified"] for r in results),8192)
            self.assertEqual(sum(r["non_air_positions"] for r in results),count)
    def test_property_and_spatial_mutations(self):
        for ident,key,val in [("minecraft:redstone_wire","power","0"),("minecraft:redstone_wire","north","up"),("minecraft:redstone_lamp","lit","false")]:
            r=fixture(ORIGINS[0],True);entry=next(x for x in r["palette"] if x["id"]==ident);self.assertNotEqual(entry["properties"][key],val);entry["properties"][key]=val
            with self.subTest(ident=ident,key=key),self.assertRaises(m.Failure):m.validate_redstone_section(r,ORIGINS[0],True)
        r=fixture(ORIGINS[0],True);i=next(i for i,v in enumerate(r["states"]) if v);r["states"][0],r["states"][i]=r["states"][i],r["states"][0]
        with self.assertRaises(m.Failure):m.validate_redstone_section(r,ORIGINS[0],True)
        for val in (-1,True,4096):
            r=fixture(ORIGINS[0],True);r["states"][0]=val
            with self.assertRaises(m.Failure):m.validate_redstone_section(r,ORIGINS[0],True)
    def test_four_phase_console_and_restart_read_only(self):
        harness=FakeRunner()
        r=harness.run_fake(extra=("--fixture","redstone-lines"))
        self.assertEqual(r["code"],0,r)
        out=r["report"];self.assertEqual(out["scope"],"synthetic_protocol_fixture")
        phases=[s for boot in out["runs"] for s in boot["redstone_stages"]]
        self.assertEqual([s["phase"] for s in phases],["powered","off","repowered","restart"])
        for phase in phases:
            on=phase["phase"]!="off";self.assertEqual(phase["source_on"],on)
            self.assertTrue(phase["save_flush"]);self.assertIn("sections_skipped",phase)
            self.assertEqual([x["lamp_lit"] for x in phase["lines"]],[on,on,on,False,False])
            for result,(n,z) in zip(phase["lines"],LINES):
                self.assertEqual((result["wire_count"],result["z"]),(n,z))
                self.assertEqual(result["wire_power"],[max(0,15-i) if on else 0 for i in range(n)])
                self.assertTrue(result["predicate_verified"])
        commands=[x['command'] for x in r['commands'] if x['boot']==4]
        self.assertFalse(any(x.startswith(("setblock","fill")) for x in commands))
        self.assertEqual(commands[0],"forceload add 0 0 31 15")
        self.assertEqual(commands[-2:],["save-all flush","stop"])
    def test_fail_off_or_restart_wrong_property(self):
        harness=FakeRunner()
        for mode in ("redstone_off_bad_lamp","redstone_restart_bad_power"):
            with self.subTest(mode=mode):
                r=harness.run_fake(mode,extra=("--fixture","redstone-lines"))
                harness.failed(r)
                self.assertTrue("redstone" in r["report"]["error"])
if __name__=="__main__":unittest.main(verbosity=2)
