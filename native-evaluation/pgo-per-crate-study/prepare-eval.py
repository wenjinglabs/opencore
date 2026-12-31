#!/usr/bin/env python3
"""Generate distinctly held-out route from pinned prior actual proof helpers."""
from pathlib import Path
import hashlib,sys
h=Path(__file__).resolve().parent;p=h.parent/'pgo-native-jni-study';out=Path(sys.argv[1]);assert len(sys.argv)==2 and out.is_dir()
files={'PgoHeldout.java':'0be4c26c7bf84ddca0b0c90a541b61a484426840b70cb496b0d7283a218cc58e','legacy-pixels.c':'35fc83c9effc654c090a1c4452a8466a9aac343472ab4a4085fd29ddfb7116a7'}
for n,d in files.items():assert hashlib.sha256((p/n).read_bytes()).hexdigest()==d
s=(p/'PgoHeldout.java').read_text()
def once(a,b):
 global s
 assert s.count(a)==1,a;s=s.replace(a,b,1)
once('public final class PgoHeldout','public final class SelectivePgoHeldout')
once('putInt(packed?123:97)','putInt(packed?751:519)');once('1+(x^z)%3','1+(x+3*z)%4');once('set(b,16,2,13,4);for(int j=0;j<5;j++){set(b,4+j,1,7+(j%2),5);set(b,24,1+j%3,18+j,2);}','set(b,16,2,13,6);for(int j=0;j<7;j++){set(b,5+j,1+j%2,6+(j%3),2);set(b,23,1+j%4,17+j,4);}')
once('nativeSetMaterial(5)','nativeSetMaterial(3)');once('set(edited,16,2,14,5)','set(edited,16,2,14,3)');once('0.008f:-0.008f','0.011f:-0.011f');once('0.012f:-0.012f','0.021f:-0.021f');once('0.06f,0.08f','0.10f,-0.03f');once('i%4==3?2:1','i%5==2?2:1')
once('create,seed,center,-2,-3','create,seed,center,-2,-5');once('seed=profile==0?173:239,center=profile==0?-3:-5','seed=profile==0?401:607,center=profile==0?-7:-9');once('1874997,62,-1874997','1874995,60,-1874995')
once('public static void main(String[] args)throws Exception{',(h/'d224-heldout.part').read_text()+'\n public static void main(String[] args)throws Exception{')
once('legacy(false);legacy(true);finite(root,0);finite(root,1);','legacy(false);legacy(true);d224(root);finite(root,0);finite(root,1);');once('PASS distinct held-out authored legacy and finite cache/diagnostic','PASS selective distinct held-out authored legacy, D224 and finite cache/diagnostic')
(out/'SelectivePgoHeldout.java').write_text(s);src=(p/'legacy-pixels.c').read_text();assert src.count('Java_io_opencore_voxelpreview_PgoHeldout_legacyPixels')==1;(out/'legacy-pixels.c').write_text(src.replace('Java_io_opencore_voxelpreview_PgoHeldout_legacyPixels','Java_io_opencore_voxelpreview_SelectivePgoHeldout_legacyPixels',1))
