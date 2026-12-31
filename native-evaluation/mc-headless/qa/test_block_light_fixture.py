#!/usr/bin/env python3
"""Synthetic NBT, stored-light distinction, and fake console tests; no game files."""
import sys
from pathlib import Path
import unittest,tempfile,json
from unittest.mock import patch
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import anvil_light_probe as ap
import block_light_fixture as f
from anvil_probe import ProbeError
from test_anvil_probe import s,tag,comp,lst,i32,region
from test_fake_runner import FakeRunner

def section(y=12,block=None,sky=None,extra=()):
    state=tag(10,b"block_states",comp(tag(9,b"palette",lst(10,[comp(tag(8,b"Name",s(b"minecraft:air")))]))))
    lights=[]
    for k,v in [(b"BlockLight",block),(b"SkyLight",sky)]:
        if v is not None:lights.append(tag(7,k,i32(len(v))+v))
    return comp(tag(1,b"Y",bytes([y&255])),state,*lights,*extra)
def chunk(sections,*,version=4440,status=b"minecraft:full",light=1,cx=0,cz=0,extra=()):
    meta=[tag(3,b"DataVersion",i32(version)),tag(8,b"Status",s(status))]
    if light is not None:meta.append(tag(1,b"isLightOn",bytes([light])))
    return b"\x0a"+s(b"")+comp(tag(3,b"xPos",i32(cx)),tag(3,b"zPos",i32(cz)),*meta,tag(9,b"sections",lst(10,sections)),*extra)

def pack(values):return bytes(values[i]|(values[i+1]<<4) for i in range(0,4096,2))

class StubBlocks:
    def __init__(self,origin,phase):
        self.entries=[];self.inds=[]
        e=f.expected_blocks(phase)
        for i in range(4096):
            p=(origin[0]+i%16,origin[1]+i//256,origin[2]+(i//16)%16)
            row={"id":e.get(p,f.AIR),"properties":{}}
            if row not in self.entries:self.entries.append(row)
            self.inds.append(self.entries.index(row))
    def index_at(self,i):return self.inds[i]
def synthetic_chunk(cx,cz,phase,*,explicit=True):
    sections={}
    for sy in (11,12,13):
        raw=None
        if (cx,sy,cz)==(0,12,0) and explicit:raw=pack(f.expected_block_light(phase))
        sections[sy]=dict(blocks=StubBlocks((cx*16,sy*16,cz*16),phase),block_light=raw,sky_light=None)
    return dict(sections=sections,data_version=4440,chunk_status="minecraft:full",is_light_on=True)

class LightNBT(unittest.TestCase):
    def test_low_even_nibbles_sky_separate_and_disk_reader(self):
        block=bytes([0x21,0xf0])*1024;sky=bytes([0xab])*2048
        with tempfile.TemporaryDirectory() as t:
            p=region(Path(t),0,0,chunk([section(block=block,sky=sky)]))
            o=ap.export_section(p,(0,192,0))
            self.assertEqual(o["block_light"]["values"][:4],[1,2,0,15])
            self.assertEqual(o["sky_light"]["values"][:2],[11,10])
            self.assertEqual(bytes.fromhex(o["block_light"]["packed_hex"]),block)
            self.assertEqual(o["data_version"],4440)
    def test_absent_not_explicit_zero(self):
        a=ap.section_dict(ap.parse_light_chunk(chunk([section(sky=bytes(2048))]),0,0),(0,192,0))
        self.assertFalse(a["block_light"]["present"]);self.assertIsNone(a["block_light"]["values"]);self.assertIsNone(a["block_light"]["packed_hex"])
        self.assertTrue(a["sky_light"]["present"]);self.assertEqual(a["sky_light"]["values"],[0]*4096)
        b=ap.section_dict(ap.parse_light_chunk(chunk([section(block=bytes(2048))]),0,0),(0,192,0))
        self.assertTrue(b["block_light"]["present"]);self.assertEqual(b["block_light"]["values"],[0]*4096)
        self.assertFalse(b["sky_light"]["present"]);self.assertIsNone(b["sky_light"]["values"])
    def test_reject_wrong_lengths_duplicates_wrong_types_and_truncation(self):
        for data in [chunk([section(block=bytes(2047))]),chunk([section(sky=bytes(2049))]),
            chunk([section(block=bytes(2048),extra=[tag(7,b"BlockLight",i32(2048)+bytes(2048))])]),
            chunk([section(extra=[tag(3,b"SkyLight",i32(0))])]),
            chunk([section(extra=[tag(7,b"BlockLight",i32(-1))])]),
            chunk([section(),section()]),chunk([section(block=bytes(2048))])[:-2],
            chunk([section()],extra=[tag(1,b"isLightOn",b"\x01")])]:
            with self.assertRaises(ProbeError):ap.parse_light_chunk(data,0,0)
    def test_incomplete_metadata_fails_reference(self):
        for opts in (dict(version=1),dict(status=b"minecraft:empty"),dict(light=0),dict(light=None)):
            c=ap.parse_light_chunk(chunk([section(block=bytes(2048))],**opts),0,0)
            with self.assertRaises(ProbeError):ap.section_dict(c,(0,192,0))

class LightFixture(unittest.TestCase):
    def test_geometry_and_independent_manhattan_open(self):
        self.assertEqual(len(f.WALL),81);self.assertEqual(len(set(f.WALL)),81)
        open_values=f.expected_block_light("open")
        for i,v in enumerate(open_values):
            p=f.target_pos(i);dist=sum(abs(a-b) for a,b in zip(p,f.SOURCE))
            self.assertEqual(v,max(0,15-dist))
        behind=(200-192)*256+8*16+10
        self.assertEqual(open_values[behind],13);self.assertEqual(f.expected_block_light("blocked")[behind],3)
        self.assertEqual(f.expected_block_light("removed"),[0]*4096)
        self.assertEqual(f.expected_block_light("restart_removed"),[0]*4096)
        self.assertEqual(len(f.commands("restart_removed")),0)
        for c in f.commands("open")[:-1]:
            t=list(map(int,c.split()[1:7]))
            self.assertLessEqual((t[3]-t[0]+1)*(t[4]-t[1]+1)*(t[5]-t[2]+1),32768)
    def test_margin_and_exact_snapshot_distinctions(self):
        # Only synthetic chunk objects; no actual world's bytes.
        for phase,explicit,count in [("open",True,1),("blocked",True,82),("removed",True,81),("restart_removed",False,81)]:
            with self.subTest(phase=phase),tempfile.TemporaryDirectory() as t:
                with patch.object(f,"load_chunk",side_effect=lambda _,cx,cz:synthetic_chunk(cx,cz,phase,explicit=explicit)):
                    r=f.audit_and_export(t,phase)
                self.assertEqual(r["margin_block_cells_verified"],110592)
                self.assertEqual(r["non_air_blocks_in_margin"],count)
                self.assertEqual(r["explicit_cells_verified"],4096 if explicit else 0)
                self.assertEqual(r["block_light_present"],explicit)
                raw=json.loads((Path(t)/r["snapshot_file"]).read_text())
                self.assertEqual(raw["block_light"]["present"],explicit)
                if not explicit:self.assertIsNone(raw["block_light"]["values"]);self.assertIsNone(r["measured_max"])
    def test_margin_wrong_block_and_missing_section_reject(self):
        for mode in ("unexpected_block","missing_section","missing_emitting_array","wrong_nibble"):
            phase="open"
            def load(_,cx,cz):
                c=synthetic_chunk(cx,cz,phase)
                if (cx,cz)==(-1,-1) and mode=="unexpected_block":
                    b=c["sections"][11]["blocks"];b.entries.append({"id":"minecraft:glowstone","properties":{}});b.inds[0]=len(b.entries)-1
                if (cx,cz)==(-1,-1) and mode=="missing_section":del c["sections"][11]
                if (cx,cz)==(0,0) and mode=="missing_emitting_array":c["sections"][12]["block_light"]=None
                if (cx,cz)==(0,0) and mode=="wrong_nibble":
                    b=bytearray(c["sections"][12]["block_light"]);b[0]^=1;c["sections"][12]["block_light"]=bytes(b)
                return c
            with self.subTest(mode=mode),tempfile.TemporaryDirectory() as t,patch.object(f,"load_chunk",side_effect=load):
                with self.assertRaises((ProbeError,ValueError)):f.audit_and_export(t,phase)
                self.assertFalse(list(Path(t).glob("block-light-private-*.json")))
    def test_fake_four_phases_and_fail_closed(self):
        h=FakeRunner();r=h.run_fake(extra=("--fixture","block-light"))
        self.assertEqual(r["code"],0,r)
        self.assertEqual([b["phase"] for b in r["report"]["runs"]],list(f.PHASES))
        for boot in r["report"]["runs"]:
            light=boot["block_light_phase"];self.assertTrue(light["blocks_verified"]);self.assertTrue(light["save_flush"])
            self.assertIn("saved_light_skipped",light)
        cmds=[x["command"] for x in r["commands"] if x["boot"]==4]
        self.assertFalse(any(c.startswith(("fill ","setblock ")) for c in cmds))
        self.assertEqual(cmds[0],"forceload add -16 -16 31 31")
        for mode in ("light_missing_source","light_restart_corrupt"):
            bad=h.run_fake(mode,extra=("--fixture","block-light"));h.failed(bad)

if __name__=="__main__":unittest.main(verbosity=2)
