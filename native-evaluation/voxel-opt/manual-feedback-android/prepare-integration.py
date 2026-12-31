#!/usr/bin/env python3
"""Staged inline manual feedback UI only. No manifest/version/native/production application."""
from pathlib import Path
import argparse,shutil
here=Path(__file__).resolve().parent
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("android_dir",type=Path);a=parser.parse_args()
target=a.android_dir.resolve();pkg=target/"src/io/opencore/voxelpreview";src=here/"src/io/opencore/voxelpreview"
manifest=target/"AndroidManifest.xml";launcher=pkg/"LauncherActivity.java"
def once(text,old,new):
    if text.count(old)!=1:raise SystemExit("unexpected source anchor: "+repr(old[:100]))
    return text.replace(old,new)
files=sorted(src.glob("*.java"))
if len(files)!=3 or any((pkg/f.name).exists() for f in files):raise SystemExit("unexpected source layout")
m=manifest.read_text()
if 'android:versionCode="19" android:versionName="0.19.0"' not in m or '<uses-permission' in m:raise SystemExit("not expected 0.19 stage")
l=launcher.read_text()
l=once(l,'    private boolean resumed;', '    private FeedbackPanel feedbackPanel;\n    private boolean resumed;')
l=once(l,'        title("诊断与帮助",19);','        title("诊断与帮助",19);\n        feedbackPanel=new FeedbackPanel(this);content.addView(feedbackPanel.view());')
l=once(l,'showPendingTypedInspection();showPendingModInspection();}', 'showPendingTypedInspection();showPendingModInspection();if(feedbackPanel!=null)feedbackPanel.foreground(hasWindowFocus());}')
l=once(l,'    @Override protected void onPause(){\n        resumed=false;', '''    @Override public void onWindowFocusChanged(boolean focus){
        super.onWindowFocusChanged(focus);if(feedbackPanel!=null)feedbackPanel.foreground(resumed&&focus&&!isFinishing()&&!isDestroyed());
    }
    @Override protected void onPause(){
        if(feedbackPanel!=null)feedbackPanel.foreground(false);
        resumed=false;''')
l=once(l,'    @Override protected void onDestroy(){\n        benchmarkGate.destroy();','    @Override protected void onDestroy(){\n        if(feedbackPanel!=null)feedbackPanel.destroy();\n        benchmarkGate.destroy();')
# Manifest read-only. No version changes; narrow staged Launcher and three additions.
launcher.write_text(l,encoding='utf8')
for f in files:shutil.copyfile(f,pkg/f.name)
print("Staged inline manual coded feedback UI; manifest/version/native/permissions unchanged; historical 0.19 baseline; encoder supports exact released 0.17–0.20 and prospective local 0.21; no server approval or version bump.")
