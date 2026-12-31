#!/usr/bin/env python3
"""Authored synthetic streams, independent strict Python/Rust differential.
No actual world data, game assets or NBT interpretation in these tests.
"""
import argparse,gzip,hashlib,json,struct,subprocess,tempfile,unittest,zlib
from pathlib import Path
from compare_inflate_actual import decode_python,MAX_OUTPUT,MAX_INPUT
BINARY=None

def region(codec,payload):
    n=max(1,(len(payload)+5+4095)//4096);assert n<=255 and len(payload)<=MAX_INPUT
    b=bytearray((2+n)*4096);b[:4]=((2<<8)|n).to_bytes(4,'big');b[8192:8196]=(len(payload)+1).to_bytes(4,'big');b[8196]=codec;b[8197:8197+len(payload)]=payload;return b

def optional_gzip(data):
    # Original authored optional header with FEXTRA, FNAME, FCOMMENT, FHCRC.
    h=bytearray(b'\x1f\x8b\x08\x1e'+b'\0\0\0\0'+b'\x00\xff');extra=b'QA\x02\x00hi';h+=struct.pack('<H',len(extra))+extra+b'fixture\0'+b'authored-test\0';h+=struct.pack('<H',zlib.crc32(h)&0xffff)
    c=zlib.compressobj(wbits=-15);body=c.compress(data)+c.flush();return bytes(h)+body+struct.pack('<II',zlib.crc32(data)&0xffffffff,len(data)&0xffffffff)
class InflateOracle(unittest.TestCase):
    def call(self,codec,payload,limit,mode='metadata'):
        with tempfile.TemporaryDirectory(prefix='synthetic-inflate-')as tmp:
            p=Path(tmp)/'r.0.0.mca';p.write_bytes(region(codec,payload));return subprocess.run([str(BINARY),mode,str(p),'0','0','0','0',str(limit)],capture_output=True,timeout=15)
    def valid(self,code,stream,limit,expected,with_sha=True):
        self.assertEqual(decode_python(code,stream,limit),expected);r=self.call(code,stream,limit);self.assertEqual(r.returncode,0,r.stderr);meta=json.loads(r.stdout);self.assertEqual(meta['codec'],code);self.assertEqual(meta['payload_bytes'],len(stream));self.assertEqual(meta['decoded_bytes'],len(expected));self.assertIs(meta['borrowed'],code==3)
        if with_sha:
            p=self.call(code,stream,limit,'decoded');self.assertEqual(p.returncode,0,p.stderr);self.assertEqual(len(p.stdout),len(expected));self.assertEqual(hashlib.sha256(p.stdout).digest(),hashlib.sha256(expected).digest())
    def invalid(self,code,stream,limit,python=True):
        if python:
            with self.assertRaises((ValueError,zlib.error)):decode_python(code,stream,limit)
        r=self.call(code,stream,limit,'decoded');self.assertNotEqual(r.returncode,0);self.assertEqual(r.stdout,b'')
    def test_wrappers_plain_empty_exact_cap(self):
        data=b'authored inflate test'+bytes(range(256))*7
        self.valid(2,zlib.compress(data),len(data),data);self.valid(1,gzip.compress(data,mtime=0),len(data),data);self.valid(3,data,len(data),data)
        self.valid(2,zlib.compress(b''),0,b'');self.valid(1,gzip.compress(b'',mtime=0),0,b'')
        for n in (16384,32768,32769):
            data=(b'ABCD'*(n//4+1))[:n];v=zlib.compress(data);self.valid(2,v,n,data);self.invalid(2,v,n-1)
    def test_gzip_optional_headers_wrapper_discrimination(self):
        data=b'original optional header fixture'*20;stream=optional_gzip(data);self.valid(1,stream,len(data),data)
        # Bad optional extra length, reserved flag, corrupted FHCRC, truncation.
        x=bytearray(stream);x[10:12]=b'\xff\xff';self.invalid(1,bytes(x),4096)
        x=bytearray(stream);x[3]|=0x80;self.invalid(1,bytes(x),4096)
        x=bytearray(stream);x[12]^=1;self.invalid(1,bytes(x),4096)
        self.invalid(1,stream[:15],4096);self.invalid(2,stream,4096);self.invalid(1,zlib.compress(data),4096)
    def test_trailing_crc_dictionary_truncated(self):
        data=b'original checksum fixture'*10;z=zlib.compress(data);g=gzip.compress(data,mtime=0)
        for code,stream in ((2,z),(1,g)):
            self.invalid(code,stream+b'\0',4096);self.invalid(code,stream+stream,4096)
            for n in (1,5,len(stream)-1):self.invalid(code,stream[:n],4096)
        x=bytearray(z);x[-1]^=1;self.invalid(2,bytes(x),4096)
        x=bytearray(g);x[-8]^=1;self.invalid(1,bytes(x),4096)
        x=bytearray(g);x[-1]^=1;self.invalid(1,bytes(x),4096)
        d=zlib.compressobj(zdict=b'authored preset dictionary');v=d.compress(b'authored preset dictionary repeat')+d.flush();self.invalid(2,v,4096)
        self.invalid(2,b'not a codec stream',4096)
    def test_max_output_and_bomb_and_external(self):
        data=bytes(MAX_OUTPUT);self.valid(2,zlib.compress(data),MAX_OUTPUT,data)
        bomb=zlib.compress(bytes(MAX_OUTPUT+1));self.invalid(2,bomb,MAX_OUTPUT)
        self.invalid(3,b'plain',4);self.invalid(2,zlib.compress(b'one'),MAX_OUTPUT+1)
        self.invalid(4,b'unsupported',128);self.invalid(0x82,b'',128)
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True);a=p.parse_args();BINARY=Path(a.binary).resolve();unittest.main(argv=['test_inflate_oracle'],verbosity=2)
