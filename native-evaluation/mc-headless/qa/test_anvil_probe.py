"""Synthetic modern .mca data only; no downloaded game or private world."""
import gzip
import os
import struct
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import anvil_probe as a

def s(v):
    return struct.pack(">H",len(v))+v
def tag(t,n,v):
    return bytes([t])+s(n)+v
def comp(*fields):
    return b"".join(fields)+b"\0"
def lst(t,items):
    return bytes([t])+struct.pack(">i",len(items))+b"".join(items)
def i32(n):
    return struct.pack(">i",n)
def section(y,names,values=None, raw=None):
    colors=[comp(tag(8,b"Name",s(name.encode())),
                 tag(10,b"Properties",comp(tag(8,b"axis",s(b"y"))))) for name in names]
    state=[tag(9,b"palette",lst(10,colors))]
    if values is not None or raw is not None:
        bits=max(4,(len(names)-1).bit_length());per=64//bits
        if raw is None:
            raw=[sum(value<<(bits*i) for i,value in enumerate(values[p:p+per]))
                 for p in range(0,len(values),per)]
        state.append(tag(12,b"data",i32(len(raw))+b"".join(struct.pack(">Q",v) for v in raw)))
    return comp(tag(1,b"Y",struct.pack(">b",y)),tag(10,b"block_states",comp(*state)))

def nbt(cx,cz,secs):
    return b"\x0a"+s(b"")+comp(tag(3,b"xPos",i32(cx)),
        tag(3,b"zPos",i32(cz)),tag(9,b"sections",lst(10,secs)),
        # Synthetic ignored unrelated fields (only skip, no exposure).
        tag(10,b"unrelated",comp(tag(8,b"test_marker",s(b"not-exported")))))

def region(dir,cx,cz,body,encoding=2):
    path=dir/f"r.{cx//32}.{cz//32}.mca"
    compressed={1:gzip.compress,2:zlib.compress,3:lambda x:x}.get(encoding,lambda x:x)(body)
    block=i32(len(compressed)+1)+bytes([encoding])+compressed
    sectors=(len(block)+4095)//4096
    header=bytearray(8192)
    slot=4*((cx%32)+32*(cz%32))
    header[slot:slot+4]=((2<<8)|sectors).to_bytes(4,"big")
    path.write_bytes(bytes(header)+block.ljust(sectors*4096,b"\0"))
    return path

class AnvilProbeTest(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.d=Path(self.tmp.name)
    def tearDown(self):
        self.tmp.cleanup()
    def test_negative_uniform_and_counts(self):
        p=region(self.d,-1,-33,nbt(-1,-33,[section(-4,["minecraft:stone"])]))
        result=a.probe(p,[(-1,-64,-513),(-16,-49,-528),(-1,-48,-513)],["minecraft:stone"])
        self.assertEqual(result["queries"][0]["id"],"minecraft:stone")
        self.assertEqual(result["queries"][1]["id"],"minecraft:stone")
        self.assertEqual(result["queries"][2]["error"],"missing_section_block_states")
        self.assertEqual(result["counts"],{"minecraft:stone":4096})
        self.assertNotIn("unrelated",str(result));self.assertNotIn("not-exported",str(result))
    def test_non_crossing_5_and_9bits_all_cells(self):
        for n in [17,257]:
            names=[f"example:id{i}" for i in range(n)]
            values=[i%n for i in range(4096)]
            body=nbt(0,0,[section(0,names,values)])
            for encoding in (1,2,3):
                path=region(self.d,0,0,body,encoding)
                state=a.parse_chunk(a.read_region(path,0,0),0,0)[0]
                for i,v in enumerate(values):
                    self.assertEqual(state.at(i%16,i//256,(i//16)%16),names[v])
                report=a.probe(path,[(15,15,15),(0,0,0)],names[:2])
                self.assertEqual(report["counts"],{x: values.count(i) for i,x in enumerate(names[:2])})
    def test_section_exact_all_indices_and_properties(self):
        names=["example:id"+str(i) for i in range(17)]
        # Repeated block name with different states: palette identity, not just name.
        names[1]=names[0]
        values=[(i*7)%17 for i in range(4096)]
        bits=5;per=64//bits
        raw=[sum(v<<(bits*i) for i,v in enumerate(values[p:p+per])) for p in range(0,4096,per)]
        entries=[]
        for i,name in enumerate(names):
            props=comp(tag(8,b"mod_property",s(str(i).encode())),tag(8,b"future_value",s(b"custom")))
            entries.append(comp(tag(8,b"Name",s(name.encode())),tag(10,b"Properties",props)))
        state=comp(tag(9,b"palette",lst(10,entries)),
                   tag(12,b"data",i32(len(raw))+b"".join(struct.pack(">Q",v) for v in raw)))
        sec=comp(tag(1,b"Y",struct.pack(">b",-4)),tag(10,b"block_states",state))
        path=region(self.d,-1,-33,nbt(-1,-33,[sec]))
        export=a.export_section(path,(-1,-64,-513))
        self.assertEqual(export["origin"],[-16,-64,-528])
        self.assertEqual(export["dimensions"],[16,16,16])
        self.assertEqual(export["order"],"x-fastest,z-next,y-last")
        self.assertEqual(export["states"],values)
        self.assertEqual(export["palette"][0]["id"],export["palette"][1]["id"])
        self.assertEqual(export["palette"][0]["properties"],{"mod_property":"0","future_value":"custom"})
        self.assertEqual(export["palette"][1]["properties"],{"mod_property":"1","future_value":"custom"})
        self.assertTrue(export["properties_preserved"])
        self.assertNotIn("not-exported",str(export))
    def test_section_uniform_missing_and_invalid_properties(self):
        p=region(self.d,0,0,nbt(0,0,[section(6,["minecraft:air"])]))
        result=a.export_section(p,(1,100,1))
        self.assertEqual(result["origin"],[0,96,0])
        self.assertEqual(result["states"],[0]*4096)
        self.assertEqual(result["palette"],[{"id":"minecraft:air","properties":{"axis":"y"}}])
        with self.assertRaisesRegex(a.ProbeError,"missing_section_block_states"):
            a.export_section(p,(1,0,1))
        properties=comp(tag(8,b"x",s(b"a")),tag(8,b"x",s(b"b")))
        entry=comp(tag(8,b"Name",s(b"example:block")),tag(10,b"Properties",properties))
        state=comp(tag(9,b"palette",lst(10,[entry])))
        sec=comp(tag(1,b"Y",b"\x06"),tag(10,b"block_states",state))
        path=region(self.d,0,0,nbt(0,0,[sec]))
        with self.assertRaisesRegex(a.ProbeError,"duplicate_block_state_property"):
            a.export_section(path,(1,100,1))
    def test_duplicate_name_distinct_properties(self):
        names=["example:test","example:test","minecraft:air"]
        p=region(self.d,0,0,nbt(0,0,[section(0,names,[i%3 for i in range(4096)])]))
        result=a.probe(p,[(0,0,0),(1,0,0),(2,0,0)],names[:2])
        self.assertEqual(result["counts"],{"example:test":2731})
    def test_region_bounds_and_errors(self):
        body=nbt(0,0,[section(0,["minecraft:air"])])
        p=region(self.d,0,0,body)
        self.assertEqual(a.probe(p,[(16,0,0)])["queries"][0]["error"],"missing_chunk")
        self.assertEqual(a.probe(p,[(-1,0,0)])["queries"][0]["error"],"region_coordinate_mismatch")
        self.assertEqual(a.probe(self.d,[(-1,0,0)])["queries"][0]["error"],"missing_region")
        raw=bytearray(p.read_bytes())
        raw[8192:8196]=i32(999999);p.write_bytes(raw)
        self.assertEqual(a.probe(p,[(0,0,0)])["queries"][0]["error"],"invalid_chunk_length")
        for encoding,err in [(4,"compression_unsupported"),(130,"external_chunk_unsupported")]:
            p=region(self.d,0,0,body,encoding)
            self.assertEqual(a.probe(p,[(0,0,0)])["queries"][0]["error"],err)
        p=region(self.d,0,0,body);p.write_bytes(p.read_bytes()[:-1])
        self.assertEqual(a.probe(p,[(0,0,0)])["queries"][0]["error"],"truncated_chunk_sectors")
    def test_invalid_nbt_and_palette(self):
        for body,err in [
              (nbt(1,0,[section(0,["minecraft:air"])]),"chunk_coordinate_mismatch"),
              (nbt(0,0,[section(0,["minecraft:air","minecraft:stone"],raw=[0])]),"incorrect_state_array_size"),
              (nbt(0,0,[section(0,["minecraft:air","minecraft:stone"],raw=[2]*256)]),"invalid_palette_index"),
              (nbt(0,0,[section(0,["minecraft:air"]),section(0,["minecraft:stone"])]),"missing_or_duplicate_section_y"),
              (nbt(0,0,[section(0,["minecraft:air"])])+b"x","trailing_nbt"),
              (nbt(0,0,[section(0,["bad id"])]),"invalid_palette_name"),
              (nbt(0,0,[section(0,["minecraft:air"])])[:-1],"truncated_nbt")]:
            p=region(self.d,0,0,body)
            self.assertEqual(a.probe(p,[(0,0,0)])["queries"][0]["error"],err)
    def test_overlap_and_nonregular(self):
        body=nbt(0,0,[section(0,["minecraft:air"])])
        p=region(self.d,0,0,body);raw=bytearray(p.read_bytes())
        raw[4:8]=raw[:4];p.write_bytes(raw)
        self.assertEqual(a.probe(p,[(0,0,0)])["queries"][0]["error"],"overlapping_sectors")
        fifo=self.d/"r.-1.0.mca"
        os.mkfifo(fifo)
        self.assertEqual(a.probe(fifo,[(-1,0,0)])["queries"][0]["error"],"region_not_regular_file")
    def test_empty_sections_list(self):
        data=b"\x0a"+s(b"")+comp(tag(3,b"xPos",i32(0)),
            tag(3,b"zPos",i32(0)),tag(9,b"sections",lst(0,[])))
        p=region(self.d,0,0,data)
        self.assertEqual(a.probe(p,[(0,0,0)])["queries"][0]["error"],"missing_section_block_states")
    def test_bomb(self):
        p=region(self.d,0,0,b"a"*(a.MAX_NBT+1))
        self.assertEqual(a.probe(p,[(0,0,0)])["queries"][0]["error"],"nbt_size_limit")
    def test_query_and_count_limits(self):
        with self.assertRaises(a.ProbeError):a.probe(self.d,[(0,0,0)]*65)
        with self.assertRaises(a.ProbeError):a.probe(self.d,[(0,0,0)],["bad"])
        with self.assertRaises(a.ProbeError):a.probe(self.d,[(2**99,0,0)])
    def test_chunk_dedup_and_missing_counts(self):
        p=region(self.d,0,0,nbt(0,0,[section(0,["minecraft:air"])]))
        r=a.probe(p,[(0,0,0),(1,0,0),(16,0,0)],["minecraft:air"])
        self.assertEqual(r["counts"],{"minecraft:air":4096})
        self.assertEqual(r["coverage"]["decoded_chunks"],1)
        self.assertEqual(r["coverage"]["failed_chunks"],1)
if __name__=="__main__":unittest.main()
