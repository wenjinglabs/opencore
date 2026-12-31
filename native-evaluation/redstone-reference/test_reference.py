#!/usr/bin/env python3
"""Independent synthetic fixture geometry and hostile topology checks."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import tempfile
import unittest
from verify_reference import prediction, verify_phase, execute, LINES, PHASES, ORIGINS, scalar, expected_cells
from adapter import validate, Invalid
from collections import Counter
BINARY=Path(sys.argv[1]) if __name__=="__main__" and len(sys.argv)>1 else None
def sample(phase):
    # Deliberately independent from Rust CLI and expected_cells: define the
    # formula and fixture coordinates in this synthetic oracle only.
    blocks={}
    on=phase!="off"
    for n,z in LINES:
        for x in range(1,n+3):blocks[(x,100,z)]=scalar("stone")
        blocks[(1,101,z)]=scalar("redstone_block" if on else "air")
        for i in range(n):
            blocks[(i+2,101,z)]={"id":"minecraft:redstone_wire","properties":{"east":"side","west":"side","north":"none","south":"none","power":str(max(0,15-i) if on else 0)}}
        blocks[(n+2,101,z)]={"id":"minecraft:redstone_lamp","properties":{"lit":"true" if on and n<=15 else "false"}}
    result=[]
    for ox,oy,oz in ORIGINS:
        palette=[];indices={};states=[]
        for y in range(oy,oy+16):
            for z in range(oz,oz+16):
                for x in range(ox,ox+16):
                    b=blocks.get((x,y,z),scalar("air"));k=json.dumps(b,sort_keys=True)
                    if k not in indices:indices[k]=len(palette);palette.append(b)
                    states.append(indices[k])
        result.append(validate({"schema_version":1,"origin":[ox,oy,oz],"dimensions":[16,16,16],
             "order":"x-fastest,z-next,y-last","palette":palette,"states":states,"properties_preserved":True}))
    return result
def set_block(sections,pos,b):
    x,y,z=pos
    for s in sections:
        ox,oy,oz=s["origin"]
        if ox<=x<ox+16 and oy<=y<oy+16 and oz<=z<oz+16:
            s["palette"].append(b);s["states"][((y-oy)*16+z-oz)*16+x-ox]=len(s["palette"])-1
            return
    raise AssertionError("not contained")
@unittest.skipUnless(BINARY is not None,"compiled Rust model supplied on CLI")
class Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):cls.pred=prediction(BINARY)
    def test_all_complete_snapshots(self):
        with tempfile.TemporaryDirectory(prefix="synthetic-redstone-") as t:
            d=Path(t)
            for p in PHASES:
                for s in sample(p):
                    x,y,z=s["origin"]
                    (d/f"redstone-private-{p}-x{x}-y{y}-z{z}.json").write_text(json.dumps(s))
            r=execute(BINARY,d);self.assertEqual(r["status"],"pass")
            self.assertEqual(r["total_cells_checked"],32768);self.assertEqual(r["mismatches"],0)
    def test_reject_extra_source_cross_branch_missing_support(self):
        for pos,b in [
            ((2,101,2),scalar("redstone_block")),
            ((2,101,2),{"id":"minecraft:redstone_wire","properties":{"east":"side","west":"side","north":"side","south":"none","power":"15"}}),
            ((1,100,1),scalar("air")),
            ((2,101,1),{"id":"minecraft:redstone_wire","properties":{"east":"side","west":"side","north":"up","south":"none","power":"15"}}),
            ((17,101,10),{"id":"minecraft:redstone_wire","properties":{"east":"side","west":"side","north":"none","south":"none","power":"1"}}),
            ((31,111,15),scalar("stone"))]:
            ss=sample("powered");set_block(ss,pos,b);self.assertEqual(verify_phase(self.pred,"powered",ss)["mismatches"],1)
    def test_reject_phase_power_and_lamp(self):
        ss=sample("off");set_block(ss,(1,101,1),scalar("redstone_block"))
        set_block(ss,(4,101,1),{"id":"minecraft:redstone_lamp","properties":{"lit":"true"}})
        report=verify_phase(self.pred,"off",ss);self.assertEqual(report["line_state_mismatches"],2)
    def test_reject_incomplete_or_duplicate_grid(self):
        ss=sample("restart")
        with self.assertRaises(Invalid):verify_phase(self.pred,"restart",ss[:1])
        with self.assertRaises(Invalid):verify_phase(self.pred,"restart",[ss[0],ss[0]])
        wrong=deepcopy(ss);wrong[1]["origin"]=[32,96,0]
        with self.assertRaises(Invalid):verify_phase(self.pred,"restart",wrong)
if __name__=="__main__":unittest.main(argv=[sys.argv[0]])
