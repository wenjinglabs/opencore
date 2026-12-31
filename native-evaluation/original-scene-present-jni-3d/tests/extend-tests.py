#!/usr/bin/env python3
from pathlib import Path
import sys,shutil
here=Path(__file__).resolve().parent;src=here.parent.parent/'original-scene-jni-3d/tests/io/opencore/voxelpreview';out=Path(sys.argv[1]);out.mkdir(parents=True,exist_ok=True);lib=sys.argv[2]
for p in src.glob('*.java'):
 s=p.read_text().replace('System.loadLibrary("scene3preview")',f'System.loadLibrary("{lib}")')
 if p.name=='OriginalScene3DPreview.java':
  at=s.rfind('}');s=s[:at]+'''    public static native long nativeSceneDefaultAcquire(long s,long g,int w,int h);
    public static native int nativeScenePresentDefault(long s,long g,long rev,long frontSeq,long route,long expectedCompleted);
    public static native int nativeSceneDefaultRetire(long s,long g,long route);
    public static native long[] nativeScenePresentInfo(long s);
'''+s[at:]
 name=p.name
 if name=='Independent.java':
  name='Scene3DIndependent.java';s=s.replace('class Independent','class Scene3DIndependent')
 (out/name).write_text(s)
for p in (here/'io/opencore/voxelpreview').glob('*.java'):
 (out/p.name).write_text(p.read_text().replace('System.loadLibrary("scene3preview")',f'System.loadLibrary("{lib}")'))
