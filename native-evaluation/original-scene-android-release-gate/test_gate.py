import contextlib,io,os,pathlib,shutil,tempfile,unittest
from check import gate,APP
@unittest.skipUnless(os.environ.get("SCENE3D_STAGE"),"exact private staged source fixture only")
class SourceGate(unittest.TestCase):
    def test_exact_and_hostile(self):
        source=pathlib.Path(os.environ["SCENE3D_STAGE"]);phase=os.environ.get("SCENE3D_PHASE","pre-entry")
        with contextlib.redirect_stdout(io.StringIO()):
            gate(source,phase)
            with tempfile.TemporaryDirectory() as tmp:
                stage=pathlib.Path(tmp);shutil.copytree(source/"android",stage/"android")
                (stage/"native").mkdir();shutil.copyfile(source/"native/exports.map",stage/"native/exports.map")
                mutations=[
                    (stage/"android/src"/APP/"Scene3DInfo.java",lambda s:s+"\n// wrong source\n"),
                    (stage/"android/src"/APP/"OriginalScene3DPreview.java",lambda s:s.replace("voxelpreview","other")),
                    (stage/"native/exports.map",lambda s:s.replace("nativeScenePresentInfo","nativeSceneFakeInfo")),
                    (stage/"native/exports.map",lambda s:s.replace("Java_io_opencore_voxelpreview_MainActivity_", "Java_io_opencore_voxelpreview_ForgedActivity_",1)),
                    (stage/"native/exports.map",lambda s:s.replace("local:", "global: Java_*; local:",1)),
                    (stage/"native/exports.map",lambda s:s.replace("local:", "Java_io_opencore_voxelpreview_OriginalScene3DPreview_nativeScenePresentInfo; local:",1)),
                    (stage/"android/AndroidManifest.xml",lambda s:s.replace("</manifest>","<uses-permission android:name=\"android.permission.INTERNET\"/></manifest>")),
                    (stage/"android/AndroidManifest.xml",lambda s:s.replace("</application>","<service android:name=\".Unexpected\"/></application>")),
                    (stage/"android/AndroidManifest.xml",lambda s:s.replace("android:versionCode=\""+("20" if phase=="pre-entry" else "22" if phase=="interactive-release" else "21")+"\"","android:versionCode=\"23\""))]
                if phase!="pre-entry":
                    mutations.extend([
                      (stage/"android/src"/APP/"OriginalScene3DManualActivity.java",lambda s:s+"// wrong activity\n"),
                      (stage/"android/src"/APP/"StreamingEntryGate.java",lambda s:s.replace(",SCENE3D","")),
                      (stage/"android/AndroidManifest.xml",lambda s:s.replace("android:launchMode=\"singleTop\"/>","android:launchMode=\"standard\"/>",1)),
                      (stage/"android/src"/APP/"LauncherActivity.java",lambda s:s.replace("OriginalScene3DManualActivity.resume(this)","false"))])
                if phase.startswith("interactive"):
                    mutations.extend([
                      (stage/"android/src"/APP/"Scene3DInteractive.java",lambda s:s+"// changed coordinator\n"),
                      (stage/"android/src"/APP/"Scene3DInteractiveTicker.java",lambda s:s+"// changed ticker\n"),
                      (stage/"android/src"/APP/"Scene3DTouchInput.java",lambda s:s+"// changed touch\n"),
                      (stage/"android/src"/APP/"Scene3DManualSession.java",lambda s:s+"// changed session\n")])
                for path,mutate in mutations:
                    baseline=path.read_text();changed=mutate(baseline);self.assertNotEqual(baseline,changed)
                    path.write_text(changed)
                    with self.assertRaises(ValueError):gate(stage,phase)
                    path.write_text(baseline)
                gate(stage,phase)
if __name__=="__main__":unittest.main()
