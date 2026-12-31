#!/usr/bin/env python3
"""Narrow 0.16-based streaming source integration recipe. Supply an explicit Android source tree.
Root/release owner must approve any production invocation. No version/signature, native or save change."""
from pathlib import Path
import argparse
import shutil

here = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("android_dir", type=Path, help="explicit staged Android tree or root-approved production tree")
a = parser.parse_args()
target = a.android_dir.resolve()
package = target / "src/io/opencore/voxelpreview"
source = here / "src/io/opencore/voxelpreview"
manifest = target / "AndroidManifest.xml"
launcher = package / "LauncherActivity.java"
gate = package / "WorldSlotGate.java"

def replace_once(s, old, new):
    if s.count(old) != 1:
        raise SystemExit(f"refusing unexpected source anchor: {old[:100]!r}")
    return s.replace(old, new)

new_sources = sorted(source.glob("*.java"))
if len(new_sources) != 7 or not package.is_dir() or any((package/p.name).exists() for p in new_sources):
    raise SystemExit("invalid source/destination layout or already integrated")

m = manifest.read_text(encoding="utf8")
if 'android:versionCode="16" android:versionName="0.16.0"' not in m or "<uses-permission" in m or "StreamingPreviewActivity" in m:
    raise SystemExit("not exact 0.16 permission-free manifest; owner must review updated recipe")
m = replace_once(m, "    </application>", '''        <activity android:name=".StreamingPreviewActivity" android:exported="false"
            android:screenOrientation="sensorLandscape" android:launchMode="singleTop"
            android:configChanges="orientation|screenSize|keyboardHidden"/>
    </application>''')

g = gate.read_text(encoding="utf8")
g = replace_once(g, "enum Action { REFRESH, OPEN, CREATE, DUPLICATE }",
                 "enum Action { REFRESH, OPEN, CREATE, DUPLICATE, OPEN_PREVIEW }")
g = replace_once(g, "    Token beginOpen(int slot){return canOpen(slot)?start(Action.OPEN,slot):null;}",
                 '''    Token beginOpen(int slot){return canOpen(slot)?start(Action.OPEN,slot):null;}
    // Read-only scene is not a save slot. Share exact launcher reservation, not slot state.
    boolean canOpenPreview(){return canRefresh();}
    Token beginOpenPreview(){return canOpenPreview()?start(Action.OPEN_PREVIEW,-1):null;}''')
g = replace_once(g, "        if(!matches(token,Action.OPEN))return false;",
                 "        if(!matches(token,Action.OPEN)&&!matches(token,Action.OPEN_PREVIEW))return false;")

l = launcher.read_text(encoding="utf8")
l = replace_once(l, "    private Button play;", "    private Button play,streamingPreview;")
l = replace_once(l, '''        title("世界备份（手动）",19);''',
                 '''        title("原创区块漫游（只读实验）",19);
        label("独立原生生成的有界 3×3 区块 / 一层，可步行、转向、明确尝试移动窗口或传送当前窗中心。不会打开、编辑、导入或保存任何已有世界；未知边界暂缓，不支持状态为阻挡。不是 Minecraft 客户端。",14);
        streamingPreview=button("打开原创区块漫游（只读）");
        streamingPreview.setOnClickListener(v->openStreamingPreview());renderSlots();
        title("世界备份（手动）",19);''')
l = replace_once(l, "TypedPreviewHandoff.cancelUnclaimed();showPendingInspection();",
                 "TypedPreviewHandoff.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();showPendingInspection();")
l = replace_once(l, "    private void openWorld(){openSlot(WorldSlotGate.LEGACY);}",
                 '''    private void openWorld(){openSlot(WorldSlotGate.LEGACY);}
    private void openStreamingPreview(){
        if(!liveLauncher())return;
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        if(!StreamingPreviewLaunch.open(this)){slotGate.launchFailed(token);renderSlots();}
    }''')
l = replace_once(l, "        if(play!=null)play.setEnabled(slotGate.canOpen(0));",
                 '''        if(play!=null)play.setEnabled(slotGate.canOpen(0));
        if(streamingPreview!=null)streamingPreview.setEnabled(slotGate.canOpenPreview());''')
# No writes unless every anchor and all source filenames first verified.
manifest.write_text(m,encoding="utf8")
gate.write_text(g,encoding="utf8")
launcher.write_text(l,encoding="utf8")
for f in new_sources: shutil.copyfile(f,package/f.name)
print("Integrated seven streaming Java sources + exact launcher reservation/tile + nonexported Activity. Version unchanged; no native/save changes.")
