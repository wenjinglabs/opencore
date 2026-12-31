#!/usr/bin/env python3
"""Local synthetic parser mutations against exact released 0.21/0.22 bytes."""
import argparse,hashlib,struct,tempfile,unittest,zipfile,zlib
from pathlib import Path
import audit
old_path=new_path=None
class Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        _,a=audit.archive(old_path,16*1024*1024,1450599,audit.prior.NEW_APK)
        _,b=audit.archive(new_path,16*1024*1024,1466983,audit.APK_SHA)
        cls.om=a.read('AndroidManifest.xml');cls.nm=b.read('AndroidManifest.xml')
        cls.od=a.read('classes.dex');cls.nd=b.read('classes.dex')
    def test_exact(self):
        x=audit.manifest_pair(self.om,self.nm);self.assertEqual(len(x),7)
        old,new,added=audit.dex_pair(self.od,self.nd)
        self.assertEqual((len(old['classes']),len(new['classes']),len(added),len(new['native'])),(499,535,36,74))
    def attrs(self):
        p=audit.prior;raw=self.nm;pos=8;strings=None;out=[]
        while pos<len(raw):
            typ,hs,n=p.unpack(raw,'<HHI',pos)
            if typ==1:strings=p.axml_pool(raw,pos,hs,n)
            if typ==0x0102:
                ext=pos+hs;ns,nm,start,asz,count,*_=p.unpack(raw,'<II6H',ext)
                for i in range(count):
                    off=ext+start+i*asz;an,ak,rv,sz,res,t,v=p.unpack(raw,'<IIIHBBI',off)
                    out.append((strings[nm],strings[ak],off,t,v))
            pos+=n
        return out
    def test_manifest_version_or_policy_mutation(self):
        for obj,key,new in [('manifest','versionCode',23),('uses-sdk','targetSdkVersion',34),('application','allowBackup',1),('application','usesCleartextTraffic',1),('activity','exported',1)]:
            item=next(x for x in self.attrs()if x[:2]==(obj,key) and (key!='exported' or x[4]==0))
            b=bytearray(self.nm);struct.pack_into('<I',b,item[2]+16,new)
            with self.assertRaises(ValueError):audit.manifest_pair(self.om,bytes(b))
        with self.assertRaises(ValueError):audit.manifest_pair(self.om,self.nm[:-4])
    def test_dex_wrong_prior_or_corrupt(self):
        with self.assertRaises(ValueError):audit.dex_pair(self.od,self.od)
        b=bytearray(self.nd);b[-1]^=1
        with self.assertRaises(ValueError):audit.dex_pair(self.od,bytes(b))
        b=bytearray(self.nd);struct.pack_into('<I',b,40,0x78563412)
        b[12:32]=hashlib.sha1(b[32:]).digest();struct.pack_into('<I',b,8,zlib.adler32(b[12:])&0xffffffff)
        with self.assertRaises(ValueError):audit.dex_pair(self.od,bytes(b))
    def test_exact_pin_before_archive(self):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d)/'synthetic.apk';b=bytearray(new_path.read_bytes());b[-1]^=1;p.write_bytes(b)
            with self.assertRaisesRegex(ValueError,'exact input archive pin'):audit.archive(p,16*1024*1024,1466983,audit.APK_SHA)
    def test_archive_traversal(self):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d)/'bad.zip'
            with zipfile.ZipFile(p,'w')as z:z.writestr('../escape','synthetic')
            b=p.read_bytes()
            with self.assertRaises(ValueError):audit.archive(p,1024,len(b),audit.sha(b))
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--old-apk',type=Path,required=True);p.add_argument('--apk',type=Path,required=True)
    a=p.parse_args();old_path,new_path=a.old_apk,a.apk
    unittest.main(argv=['test_audit.py'],verbosity=2)
