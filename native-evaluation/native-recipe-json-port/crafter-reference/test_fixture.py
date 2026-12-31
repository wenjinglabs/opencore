#!/usr/bin/env python3
"""Independent plain-item parser and observed-report gate negative controls."""
import copy,json,os,struct,tempfile,unittest
from pathlib import Path
from crafter_fixture import parse_items,saved_items,private_work,REPO,Failure,ProbeError
from verify_report import eq,read,project,bounded_file
def named(tag,k,v):
    key=k.encode("ascii");return bytes([tag])+struct.pack(">H",len(key))+key+v
def text(v):
    b=v.encode();return struct.pack(">H",len(b))+b
def item(slot=0,count=2,ident="minecraft:paper",slot_tag=1,count_tag=3,extra=b""):
    a=struct.pack(">b",slot)if slot_tag==1 else struct.pack(">i",slot)
    c=struct.pack(">i",count)if count_tag==3 else struct.pack(">h",count)
    return named(slot_tag,"Slot",a)+named(count_tag,"count",c)+named(8,"id",text(ident))+extra+b"\x00"
def seq(*it):return b"\x0a"+struct.pack(">i",len(it))+b"".join(it)
class Parser(unittest.TestCase):
    def test_live_empty_and_order(self):
        self.assertEqual(parse_items("[]",9),[])
        docs='[{Slot: 7b, id: "minecraft:paper", count: 2}, {count: 2, Slot: 4b, id: "minecraft:stick"}]'
        self.assertEqual(parse_items(docs,9),[{"slot":4,"id":"minecraft:stick","count":2},{"slot":7,"id":"minecraft:paper","count":2}])
    def test_live_rejects(self):
        for bad in [
            '[{Slot: 0,id:"minecraft:paper",count:2}]','[{Slot: 0b,id:"minecraft:paper",count:2s}]',
            '[{Slot: 0b,id:"minecraft:paper",count:0}]','[{Slot: 0b,id:"minecraft:paper",count:65}]',
            '[{Slot: 9b,id:"minecraft:paper",count:2}]','[{Slot: 0b,id:"minecraft:stone",count:2}]',
            '[{Slot: 0b,id:"minecraft:paper",count:2,components:{}}]',
            '[{Slot: 0b,id:"minecraft:paper",count:2,count:1}]',
            '[{Slot: 0b,id:"minecraft:paper",count:2},{Slot: 0b,id:"minecraft:stick",count:2}]',
            '[{Slot: -1b,id:"minecraft:paper",count:2}]','[{Slot: 0b,id:"minecraft:paper",count:2.0}]',
            'x'*4097]:
            with self.subTest(bad=bad[:100]),self.assertRaises(Failure):parse_items(bad,9)
    def test_saved_plain(self):
        self.assertEqual(saved_items(b"\0\0\0\0\0",9,9),[])
        self.assertEqual(saved_items(seq(item(7),item(4,2,"minecraft:stick")),9,9),[{"slot":4,"id":"minecraft:stick","count":2},{"slot":7,"id":"minecraft:paper","count":2}])
    def test_saved_reject(self):
        bad=[seq(item(slot_tag=3)),seq(item(count_tag=2)),seq(item(9)),seq(item(0,65)),seq(item(0,0)),seq(item(0,2,"minecraft:stone")),seq(item(extra=named(10,"components",b"\0"))),seq(item(extra=named(3,"count",struct.pack(">i",1)))),seq(item(),item(0,2,"minecraft:stick")),seq(item())+b"\0"]
        for b in bad:
            with self.subTest(n=len(b)),self.assertRaises(ProbeError):saved_items(b,9,9)
    def test_duplicate_json_and_bool(self):
        with tempfile.TemporaryDirectory()as dir:
            p=Path(dir)/"bad.json"
            for bad in ['{"x":1,"x":2}','{"x":NaN}']:
                p.write_text(bad)
                with self.assertRaises(ValueError):read(p)
        with self.assertRaises(ValueError):eq(True,1)
        with self.assertRaises(ValueError):eq([4.0],[4])
    def test_private_work(self):
        with tempfile.TemporaryDirectory()as d:
            w=Path(d);self.assertEqual(private_work(w),w)
            w.chmod(0o755)
            with self.assertRaises(Failure):private_work(w)
            w.chmod(0o700);(w/"prior").write_text("prior")
            with self.assertRaises(Failure):private_work(w)
            with self.assertRaises(Failure):private_work(REPO)
    def test_bounded_regular_read(self):
        with tempfile.TemporaryDirectory()as d:
            r=Path(d);f=r/"regular";f.write_bytes(b"1234")
            self.assertEqual(bounded_file(f,4),b"1234")
            with self.assertRaises(ValueError):bounded_file(f,3)
            alias=r/"alias";alias.symlink_to(f)
            with self.assertRaises(OSError):bounded_file(alias,100)
            pipe=r/"fifo";os.mkfifo(pipe)
            with self.assertRaises(ValueError):bounded_file(pipe,100)
    def test_projection(self):
        self.assertEqual(project([{"slot":0,"id":"minecraft:paper","count":2},{"slot":4,"id":"minecraft:stick","count":2}],9),"0:2,-,-,-,1:2,-,-,-,-")
if __name__=="__main__":unittest.main()
