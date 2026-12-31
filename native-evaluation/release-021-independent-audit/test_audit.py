#!/usr/bin/env python3
"""Read-only parser regression against released0.20 and reviewed candidate;
mutations are scratch-only synthetic negative tests, never actual release."""
import argparse,hashlib,io,struct,tempfile,unittest,zipfile,zlib
from pathlib import Path
import audit
# Script lives native-evaluation/release-021-independent-audit. Dot scratch
# sibling release dirs identified explicitly by default; optional flags
# support equivalent fixture location.
ROOT=Path(__file__).resolve().parent.parents[2]
APK=ROOT/'sprint-apk-020'/'OpenCoreVoxelPreview-0.20.0-arm64.apk'
CORE=ROOT/'sprint-apk-020'/'OpenCoreNativeCore-0.20.0-arm64.zip'
A=ROOT/'scene3-present-proof'/'A-out'/'libvoxelpreview.so'
B=ROOT/'scene3-present-proof'/'B-out'/'libvoxelpreview.so'
REPO=ROOT/'launcher-core'
class BinaryAudit(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.apk,cls.core,cls.e,cls.d,cls.t=audit.old_artifacts(APK,CORE)
  cls.native=cls.apk.read(audit.NATIVE);cls.man=cls.apk.read('AndroidManifest.xml');cls.dex=cls.apk.read('classes.dex')
 def reject(self,f,b):self.assertRaises((ValueError,UnicodeError,struct.error),f,bytes(b))
 def test_exact_prior_and_candidate(self):
  new=audit.elf(A.read_bytes());self.assertEqual(audit.sha(A.read_bytes()),audit.NEW_NATIVE)
  self.assertEqual(A.read_bytes(),B.read_bytes())
  extra,syms=audit.approved_inputs(REPO)
  expected=self.e['exports']|{'Java_io_opencore_voxelpreview_OriginalScene3DPreview_'+k for k in audit.NEW_METHODS}
  self.assertEqual(new['exports'],expected);self.assertEqual(expected,syms);self.assertEqual(len(extra),49)
  self.assertTrue({'eglSwapBuffers','eglQuerySurface','glBlitFramebuffer'}<=new['imports'])
  self.assertEqual(len(self.d['native']),52);self.assertEqual(len(self.t['exports']),24)
 def test_elf_mutations(self):
  hdr=audit.unpack(self.native,'<16sHHIQQQIHHHHHH',0);phoff,shoff,phn=hdr[5],hdr[6],hdr[10]
  load=next(phoff+i*56 for i in range(phn)if audit.u32(self.native,phoff+i*56)==1)
  for off,fmt,v in [(18,'<H',62),(16,'<H',2),(load+48,'<Q',4096),(load+4,'<I',7),(load+32,'<Q',2**63),(56,'<H',0)]:
   b=bytearray(self.native);struct.pack_into(fmt,b,off,v);self.reject(audit.elf,b)
  self.reject(audit.elf,self.native[:-4])
  # Direct DT_NEEDED->DT_RUNPATH corruption; parse must reject independently.
  shn=hdr[12];dy=next(audit.unpack(self.native,'<IIQQQQIIQQ',shoff+i*64)for i in range(shn)if audit.u32(self.native,shoff+i*64+4)==6)
  b=bytearray(self.native);struct.pack_into('<q',b,dy[4],29);self.reject(audit.elf,b)
 def attr_offsets(self,raw):
  pos=8;strings=None;out=[]
  while pos<len(raw):
   typ,hs,n=audit.unpack(raw,'<HHI',pos)
   if typ==1:strings=audit.axml_pool(raw,pos,hs,n)
   if typ==0x0102:
    ext=pos+hs;ns,name,start,asz,count,*_=audit.unpack(raw,'<II6H',ext)
    obj=strings[name]
    for i in range(count):
     off=ext+start+i*asz;an,ak,rv,sz,res,t,v=audit.unpack(raw,'<IIIHBBI',off)
     out.append((obj,strings[ak],off,t,v))
   pos+=n
  return out
 def test_axml_mutations(self):
  offsets=self.attr_offsets(self.man)
  def change(item,value):
   b=bytearray(self.man);struct.pack_into('<I',b,item[2]+16,value)
   self.reject(lambda x:audit.manifest(x,'0.20.0',20),b)
  change(next(x for x in offsets if x[:2]==('manifest','versionCode')),21)
  change(next(x for x in offsets if x[:2]==('uses-sdk','minSdkVersion')),28)
  change(next(x for x in offsets if x[:2]==('application','allowBackup')),1)
  change(next(x for x in offsets if x[:2]==('application','usesCleartextTraffic')),1)
  change(next(x for x in offsets if x[:2]==('activity','exported')and x[4]==0),1)
  self.reject(lambda x:audit.manifest(x,'0.21.0',21),self.man)
  self.reject(audit.axml,self.man[:-4])
 def test_dex_mutations(self):
  b=bytearray(self.dex);b[-1]^=1;self.reject(audit.dex,b)
  b=bytearray(self.dex);struct.pack_into('<I',b,40,0x78563412);b[12:32]=hashlib.sha1(b[32:]).digest();struct.pack_into('<I',b,8,zlib.adler32(b[12:])&0xffffffff);self.reject(audit.dex,b)
  self.reject(audit.dex,self.dex[:-10])
 def test_zip_negative(self):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.zip'
   with zipfile.ZipFile(p,'w')as z:z.writestr('../x','not an allowed path')
   self.assertRaises(ValueError,audit.zipcheck,p,1024)
   with zipfile.ZipFile(p,'w')as z:z.writestr('okay','x')
   b=bytearray(p.read_bytes());b[30]^=1;p.write_bytes(b)
   self.assertRaises(ValueError,audit.zipcheck,p,1024)
if __name__=='__main__':unittest.main()
