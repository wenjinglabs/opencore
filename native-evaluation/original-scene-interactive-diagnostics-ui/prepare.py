#!/usr/bin/env python3
"""Generate isolated source-only interactive diagnostic UI, never edit release."""
import argparse,hashlib,shutil,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parent;N=R.parent;UI=N/'voxel-opt/android/src/io/opencore/voxelpreview';OBS=N/'original-scene-owner-diagnostics-observer'
BASE={
 'Scene3DManualSession.java':'37dd0a89494dc9d5e5602f5a37fdc2118ac9b38174ed39d9eb623eb0f39bf192',
 'OriginalScene3DManualActivity.java':'68b2388283bc604f7977d6473f465b671c5d1b6997b3ead75c6f2c294cc208a5',
 'Scene3DInteractive.java':'87e8f066b0f2832732593915e724dc18fc84223fc0b1a0055a43fc60da199522',
 'Scene3DInteractiveTicker.java':'190fbd9d68d011409c0721673a2c6c2eac44a0193269f60eddecc23cadb31d54',
 'Scene3DTouchInput.java':'4c9f61f1c449bc04f0299931a542d20f9b866606398df18d15160751d344f446',
 'AndroidEgl14Backend.java':'cbb9cea7e0fd3b91d847d842bcfc5c5640008382a44f6e87f45643d674fc0a79',
 'AndroidDisplayRef.java':'2df7f92480d53beb4ddcfd3683246543f7a2f7b5bafeb4982c26b77a19ea46b4',
 'SurfaceHolderEglBridge.java':'347eeb8e5f1c268e1a917b40978300b6552cd7ab31014c9f2b83e8c3e1d99102',
 'StreamingEntryGate.java':'1cebc3f56c22f6b104ffca6f10a24c02fcc7f4b889c54d181aeb6901b07c8a12',
 'StreamingPreviewLaunch.java':'0b206b63fdabb55b559bf46ee751a47054bfdb091bd87467cf16c2881e9969ec',
 'Scene3DEntryHandoff.java':'8015db2ad7444403b4d741e8ab3052059d3f260731c3b79773a2337794c66970'
}
def verify(f,h):
 if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('pin mismatch '+f.name)
def splice(s,old,new):
 if s.count(old)!=1:raise SystemExit('exact interactive splice mismatch: '+old[:80])
 return s.replace(old,new)
a=argparse.ArgumentParser();a.add_argument('out',type=Path);p=a.parse_args().out.resolve()
if p.exists():raise SystemExit('fresh output only')
verify(OBS/'prepare.py','b90ff8d81bc97a69d63393e7ee75b60dfefd0f40bac0aba7389fb3c3a217523d')
verify(OBS/'src/io/opencore/voxelpreview/OwnedRouteDiagnostics.java','6e19c7cec5a26d8231c91a79b7d363c0b61f9cb2795496588e613fdb5f4b624b')
for name,h in BASE.items():verify(UI/name,h)
subprocess.run([sys.executable,'-B',str(OBS/'prepare.py'),str(p)],check=True)
for name in BASE:shutil.copyfile(UI/name,p/name)
f=p/'Scene3DManualSession.java';s=f.read_text()
s=splice(s,'    private Interactive interactive;','    private Interactive interactive;\n'+(R/'session-diagnostics.inc').read_text())
s=splice(s,'else if(!active){focusEpoch=null;interactive=null;}','else if(!active){leaveDiagnostics();focusEpoch=null;interactive=null;}')
s=splice(s,'return false;visit=null;observer=null;return true;}','return false;leaveDiagnostics();visit=null;observer=null;return true;}')
s=splice(s,'if(lease!=null&&lease==portLease&&port!=null){interactive=null;','if(lease!=null&&lease==portLease&&port!=null){leaveDiagnostics();interactive=null;')
s=splice(s,'boolean scopeCleared=proof.mode!=RetireMode.NO_NATIVE','leaveDiagnostics();boolean scopeCleared=proof.mode!=RetireMode.NO_NATIVE')
s=splice(s,'return interactive=new Interactive(v,focusEpoch,port,owner);','leaveDiagnostics();return interactive=new Interactive(v,focusEpoch,port,owner);')
s=splice(s,'if(i!=null&&i==interactive)interactive=null;','if(i!=null&&i==interactive){leaveDiagnostics();interactive=null;}')
s=splice(s,'if(port!=p){if(done!=null)done.accept(null);notifyUi();return;}','if(port!=p){if(diagnostics!=null&&diagnostics.p==p)leaveDiagnostics();if(done!=null)done.accept(null);notifyUi();return;}')
s=splice(s,'            if(accepted!=null&&i==null){','            diagnosticsOnResult(i,p,o,c,result,accepted); // exact existing UI take above, before any next dispatch\n            if(accepted!=null&&i==null){')
s=splice(s,'if(!loop.currentOwner(o)){owner=null;interactive=null;','if(!loop.currentOwner(o)){leaveDiagnostics();owner=null;interactive=null;')
f.write_text(s)
f=p/'OriginalScene3DManualActivity.java';s=f.read_text()
s=splice(s,'    private Scene3DInteractiveTicker ticker;', '''    private TextView diagnosticStatus,diagnosticPreview;private Button armDiagnostics,abortDiagnostics,previewDiagnostics,copyDiagnostics;
    private String diagnosticShown;private boolean diagnosticPreviewOpen;
    private Scene3DInteractiveTicker ticker;''')
s=splice(s,'        l.addView(text("手动运动：每次固定 100 ms，不自动绘制或提交。",12));', '''        l.addView(text("可选本地诊断：先明确开始漫游，等一次新提交获接受；再点击采样。正常移动，不强制新帧。最多6次接受提交/128操作/10秒。不会自动发送或保存。",12));
        diagnosticStatus=text("未启用本地诊断。",12);l.addView(diagnosticStatus);
        r=row();armDiagnostics=button("明确采样",this::armLocalDiagnostics);abortDiagnostics=button("取消/清除诊断",()->{abortLocalDiagnostics();refresh();});add(r,armDiagnostics);add(r,abortDiagnostics);l.addView(r);
        r=row();previewDiagnostics=button("查看历史诊断",this::previewLocalDiagnostics);copyDiagnostics=button("主动复制",this::copyLocalDiagnostics);add(r,previewDiagnostics);add(r,copyDiagnostics);l.addView(r);
        diagnosticPreview=text("",10);diagnosticPreview.setVisibility(View.GONE);l.addView(diagnosticPreview);
        l.addView(text("手动运动：每次固定 100 ms，不自动绘制或提交。",12));''')
s=splice(s,'    private void stopPlaying(Scene3DInteractive.Stop reason){clearTouch();if(ticker!=null)ticker.stop(reason);}', '''    private void stopPlaying(Scene3DInteractive.Stop reason){abortLocalDiagnostics();clearTouch();if(ticker!=null)ticker.stop(reason);}
'''+(R/'activity-diagnostics.inc').read_text())
s=splice(s,'            if(touch!=null&&!playing)clearTouch();','            if(touch!=null&&!playing)clearTouch();refreshLocalDiagnostics(playing);')
f.write_text(s)
