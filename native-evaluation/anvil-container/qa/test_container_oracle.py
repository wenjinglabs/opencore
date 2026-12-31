#!/usr/bin/env python3
"""Authored synthetic cross-language framing differential tests; no game data."""
import argparse,hashlib,json,os,subprocess,tempfile,unittest
from pathlib import Path
from compare_actual import reference_parse,reference_chunk,read_bounded,SECTOR,MAX
BINARY=None

def region(n):return bytearray(n*SECTOR)
def loc(b,slot,start,count):b[slot*4:slot*4+4]=((start<<8)|count).to_bytes(4,'big')
def record(b,a,codec,payload):
    i=a*SECTOR;b[i:i+4]=(1+len(payload)).to_bytes(4,'big');b[i+4]=codec;b[i+5:i+5+len(payload)]=payload
class Differential(unittest.TestCase):
    def call(self,path,rx,rz,cx,cz,mode='metadata'):
        return subprocess.run([str(BINARY),mode,str(path),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=10)
    def test_valid_negative_zero_copy_framing_oracle(self):
        with tempfile.TemporaryDirectory(prefix='synthetic-anvil-')as tmp:
            path=Path(tmp)/'r.-1.-1.mca';b=region(5);loc(b,31,2,1);record(b,2,1,b'synthetic gzip framing only');loc(b,32,3,2);record(b,3,3,b'\x00'*8187);b[SECTOR:2*SECTOR]=b'\xff'*SECTOR;path.write_bytes(b);idx=reference_parse(bytes(b))
            for cx,cz in((-1,-32),(-32,-31)):
                codec,a,z,alloc,length=reference_chunk(idx,-1,-1,cx,cz);r=self.call(path,-1,-1,cx,cz);self.assertEqual(r.returncode,0,r.stderr);self.assertEqual(json.loads(r.stdout),{'codec':codec,'payload_bytes':z-a,'record_length':length,'allocated_bytes':alloc,'occupied_records_validated':2});p=self.call(path,-1,-1,cx,cz,'payload');self.assertEqual(p.returncode,0);self.assertEqual(hashlib.sha256(p.stdout).digest(),hashlib.sha256(b[a:z]).digest())
            for cx,cz in((0,-32),(-2,-32)):
                with self.assertRaises(ValueError):reference_chunk(idx,-1,-1,cx,cz)
                self.assertNotEqual(self.call(path,-1,-1,cx,cz).returncode,0)
    def test_malformed_whole_region_differential(self):
        with tempfile.TemporaryDirectory(prefix='synthetic-anvil-malformed-')as tmp:
            path=Path(tmp)/'r.0.0.mca';good=region(5);loc(good,0,2,1);record(good,2,2,b'legal opaque payload');bad=[]
            bad.extend([bytearray(1),good[:-1]])
            for a,n in((0,1),(1,1),(3,0),(5,1),(4,2),(0xffffff,255)):
                b=good.copy();loc(b,1023,a,n);bad.append(b)
            for a,n in((2,1),(2,2)):
                b=good.copy();loc(b,1023,a,n);bad.append(b)
            b=good.copy();loc(b,0,2,2);loc(b,1023,3,1);bad.append(b)
            for raw in(0,4,127,0x80,0x82,0xff):
                b=good.copy();loc(b,1023,3,1);record(b,3,raw,b'x');bad.append(b)
            for length,raw in((0,2),(1,2),(1,0x82),(4093,2),(0xffffffff,2)):
                b=good.copy();loc(b,1023,3,1);b[3*SECTOR:3*SECTOR+4]=length.to_bytes(4,'big');b[3*SECTOR+4]=raw;bad.append(b)
            for i,b in enumerate(bad):
                with self.subTest(case=i):
                    with self.assertRaises(ValueError):reference_parse(bytes(b))
                    path.write_bytes(b);r=self.call(path,0,0,0,0);self.assertNotEqual(r.returncode,0);self.assertEqual(r.stdout,b'')
    def test_oversize_basename_and_symlink_guard(self):
        with tempfile.TemporaryDirectory(prefix='synthetic-anvil-path-')as tmp:
            root=Path(tmp);path=root/'r.0.0.mca';
            with path.open('wb')as f:f.truncate(MAX+1)
            with self.assertRaises(ValueError):read_bounded(path)
            self.assertNotEqual(self.call(path,0,0,0,0).returncode,0)
            target=root/'other.mca';b=region(3);loc(b,0,2,1);record(b,2,2,b'payload');target.write_bytes(b);path.unlink();path.symlink_to(target)
            with self.assertRaises(ValueError):read_bounded(path)
            self.assertNotEqual(self.call(path,0,0,0,0).returncode,0);self.assertNotEqual(self.call(target,0,0,0,0).returncode,0)
            path.unlink();os.mkfifo(path)
            with self.assertRaises(ValueError):read_bounded(path)
            self.assertNotEqual(self.call(path,0,0,0,0).returncode,0)
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True);args=p.parse_args();BINARY=Path(args.binary).resolve();unittest.main(argv=['test_container_oracle'],verbosity=2)
