#!/usr/bin/env python3
"""Independent exact activity gate mutation checks in scratch, no production."""
from pathlib import Path
import subprocess,sys,tempfile,xml.etree.ElementTree as E,copy
root=Path(sys.argv[1]).resolve()/'native-evaluation';v=root/'voxel-opt';android=v/'android'
ns='{http://schemas.android.com/apk/res/android}'
base=E.parse(android/'AndroidManifest.xml').getroot()
scene='.OriginalScene3DManualActivity'
entries=[
 (v/'streaming-benchmark-android/tests/run-stage-tests.sh',[]),
 (v/'streaming-editable-ui-android/tests/run-stage-tests.sh',[str(root/'streaming-editable-android/tests/io/opencore/voxelpreview/EditableStreamingActivity.java')]),
 (v/'manual-feedback-android/tests/run-stage-tests.sh',[str(root/'native-preview-feedback-client/ManualFeedback.java')]),
]
def activity(m):return next(a for a in m.findall('application/activity') if a.get(ns+'name')==scene)
def remove(m):m.find('application').remove(activity(m))
def old(m):m.set(ns+'versionCode','20');m.set(ns+'versionName','0.20.0')
def older_ok(m):old(m);remove(m)
def released21(m):m.set(ns+'versionCode','21');m.set(ns+'versionName','0.21.0')
def old21_missing(m):released21(m);remove(m)
def future(m):m.set(ns+'versionCode','23');m.set(ns+'versionName','0.23.0')
def mismatch(m):m.set(ns+'versionName','0.21.0')
def extra(m):E.SubElement(m.find('application'),'activity',{ns+'name':'.ExtraActivity',ns+'exported':'false'})
def exported(m):activity(m).set(ns+'exported','true')
def filter(m):E.SubElement(activity(m),'intent-filter')
def renamed(m):activity(m).set(ns+'name','.UnexpectedActivity')
def duplicate(m):m.find('application').append(copy.deepcopy(activity(m)))
def permission(m):E.SubElement(m,'uses-permission',{ns+'name':'android.permission.INTERNET'})
def old_export(m):next(a for a in m.findall('application/activity') if a.get(ns+'name')=='.MainActivity').set(ns+'exported','true')
cases=[('candidate22_exact',lambda m:None,True),('released21_exact',released21,True),('old20_exact',older_ok,True),('old21_missing_scene',old21_missing,False),('future23_exact',future,False),('version_mismatch',mismatch,False),
 ('missing_scene',remove,False),('unexpected_extra',extra,False),('scene_exported',exported,False),
 ('scene_filter',filter,False),('scene_renamed',renamed,False),('duplicate_scene',duplicate,False),
 ('old20_with_scene',old,False),('added_internet',permission,False),('old_activity_exported',old_export,False)]
n=0
with tempfile.TemporaryDirectory() as d:
 p=Path(d);(p/'src').symlink_to(android/'src',target_is_directory=True)
 for file,args in entries:
  source=file.read_text().split("<<'PYTEST'\n",1)[1].split('\nPYTEST',1)[0]
  for name,change,want in cases:
   m=copy.deepcopy(base);change(m);E.ElementTree(m).write(p/'AndroidManifest.xml',encoding='utf-8',xml_declaration=True)
   got=subprocess.run([sys.executable,'-',str(p),*args],input=source,text=True,capture_output=True,timeout=15)
   assert (got.returncode==0)==want,(file.name,name,got.stderr)
   n+=1
print(f'PASS {n} independent exact manifest gate cases (three gates × fifteen shapes, old20/released21/candidate22 accepted, all hostile mutations refused)')
