#!/usr/bin/env python3
"""Test actual bounded preview handoff/orbit state; optional actual inspector JNI, not Android viewer."""
from pathlib import Path
import os, tempfile, subprocess, shutil
root=Path(__file__).resolve().parents[1]
src=root/"src/io/opencore/voxelpreview"
viewer=(src/"TypedSectionViewerActivity.java").read_text()
orbit=viewer[viewer.index("    static final class Orbit {"):viewer.index("    private final class OrbitView")]
test=r'''
package io.opencore.voxelpreview;
import java.util.Arrays;
import java.util.zip.CRC32;
public class PreviewFixture {
    static int n;
    static void check(boolean okay){if(!okay)throw new AssertionError("case "+n);n++;}
    static byte[] mcsr(int id){
        byte[] b=new byte[4120];b[0]='M';b[1]='C';b[2]='S';b[3]='R';b[4]=1;b[5]=1;
        Arrays.fill(b,20,4116,(byte)id);
        CRC32 crc=new CRC32();crc.update(b,0,4116);long sum=crc.getValue();
        for(int i=0;i<4;i++)b[4116+i]=(byte)(sum>>>(i*8));
        return b;
    }
    static int[] rockReport(){
        int[] r=new int[92];r[0]=1;r[6]=1;r[7]=72;r[8]=4096;r[9]=1;r[11]=4096;r[15]=1536;
        for(int i=16;i<=19;i++)r[i]=-1;r[20+3]=4096;return r;
    }
    static void handoff()throws Exception{
        byte[] original=mcsr(3);
        int[] rock=rockReport();
        check(TypedSectionInspector.describe(original,rock).contains("未知邻区暂缓"));
        TypedPreviewHandoff.Payload p=TypedPreviewHandoff.fromVerified(original,rock);
        check(p!=null&&p.knownFaces==0&&p.deferredFaces==1536);
        // Payload is a bounded immutable snapshot; no retained external byte array.
        byte[] copy=p.copyForNative();original[20]=1;copy[21]=7;
        check(p.copyForNative()[20]==3&&p.copyForNative()[21]==3);
        check(TypedPreviewHandoff.offer(p));
        check(!TypedPreviewHandoff.offer(p));
        TypedPreviewHandoff.Payload q=TypedPreviewHandoff.claim();
        check(q==p&&TypedPreviewHandoff.claim()==null);
        check(!TypedPreviewHandoff.offer(p));
        TypedPreviewHandoff.cancelUnclaimed();check(!TypedPreviewHandoff.offer(p));
        TypedPreviewHandoff.Payload other=TypedPreviewHandoff.fromVerified(mcsr(3),rock);
        TypedPreviewHandoff.finish(other);check(!TypedPreviewHandoff.offer(other));
        TypedPreviewHandoff.finish(q);check(TypedPreviewHandoff.offer(other));
        TypedPreviewHandoff.cancelPending(p);check(TypedPreviewHandoff.claim()==other);
        TypedPreviewHandoff.finish(other);
        check(TypedPreviewHandoff.offer(p));TypedPreviewHandoff.cancelPending(p);
        check(TypedPreviewHandoff.claim()==null);
        check(TypedPreviewHandoff.offer(other));TypedPreviewHandoff.cancelUnclaimed();
        check(TypedPreviewHandoff.claim()==null);
        for(int[] change:new int[][]{{1,9},{2,16},{14,-1},{14,24577},{15,1537}}){
            int[] rejected=rock.clone();rejected[change[0]]=change[1];
            check(TypedPreviewHandoff.fromVerified(mcsr(3),rejected)==null);
        }
        check(TypedPreviewHandoff.fromVerified(new byte[4119],rock)==null);
        check(TypedPreviewHandoff.fromVerified(new byte[4121],rock)==null);
        check(TypedPreviewHandoff.fromVerified(mcsr(3),new int[91])==null);
        TypedSectionInspector.Result result=new TypedSectionInspector.Result("checked",p);
        check(result.canPreview()&&result.knownFaces()==0&&result.takePreview()==p);
        check(!result.canPreview()&&result.takePreview()==null);
        result=new TypedSectionInspector.Result("checked",p);result.discardPreview();
        check(!result.canPreview()&&result.takePreview()==null);
        check(!TypedSectionInspector.Result.message("error").canPreview());
    }
    static void orbitControls(){
        Orbit orbit=new Orbit();float[] a=new float[3];orbit.read(a);
        check(a[0]==0.75f&&a[1]==0.45f&&a[2]==1f);
        orbit.drag(0.2f,0.3f);orbit.read(a);check(Math.abs(a[0]-0.95f)<0.0001f&&Math.abs(a[1]-0.75f)<0.0001f);
        orbit.drag(1000,1000);orbit.read(a);check(Math.abs(a[0])<=2*Math.PI&&a[1]==1.35f);
        orbit.drag(-1000,-1000);orbit.read(a);check(Math.abs(a[0])<=2*Math.PI&&a[1]==-1.35f);
        float before=a[0];orbit.drag(Float.NaN,10);orbit.read(a);check(a[0]==before&&a[1]==-1.35f);
        orbit.zoomBy(100);orbit.read(a);check(a[2]==2f);
        orbit.zoomBy(0.001f);orbit.read(a);check(a[2]==0.75f);
        orbit.zoomBy(Float.NaN);orbit.zoomBy(-1);orbit.read(a);check(a[2]==0.75f);
        orbit.reset();orbit.read(a);check(a[0]==0.75f&&a[1]==0.45f&&a[2]==1f);
    }
    public static void main(String[] args)throws Exception{
        handoff();orbitControls();
        if(args.length>0){
            TypedSectionInspector.Result known=TypedSectionInspector.inspectForPreview(mcsr(3));
            check(known.canPreview()&&known.knownFaces()==0);
            TypedPreviewHandoff.Payload payload=known.takePreview();
            check(payload.deferredFaces==1536&&payload.copyForNative().length==4120);
            check(!TypedSectionInspector.inspectForPreview(mcsr(40)).canPreview());
            check(!TypedSectionInspector.inspectForPreview(mcsr(255)).canPreview());
            check(TypedSectionInspector.inspectForPreview(mcsr(0)).canPreview());
        }
        System.out.println("PASS "+n+" viewer handoff, immutable bytes, cancellation, orbit checks"+(args.length>0?"; actual inspector JNI preview gate":""));
    }
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td);fixture=t/"PreviewFixture.java"
    fixture.write_text(test+orbit+"}\n",encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(src/"TypedSectionInspector.java"),str(src/"TypedPreviewHandoff.java"),str(fixture)],check=True)
    jni=os.environ.get("HOST_JNI_DIR")
    command=["java","-Xcheck:jni"]+(["-Djava.library.path="+jni] if jni else [])+["-cp",str(t),"io.opencore.voxelpreview.PreviewFixture"]+(["jni"] if jni else [])
    subprocess.run(command,check=True)
