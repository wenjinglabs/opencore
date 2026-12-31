#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd);base="$here/.."
: "${ANDROID_JAR:?verified SDK35 android.jar}"
android="${BASE_ANDROID:-$base/voxel-opt/android}"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
python3 -B "$here/prepare.py" "$android" "$out"
python3 -B "$here/verify_wiring.py" "$android" "$out/android"
if command -v javac >/dev/null 2>&1;then compiler=javac;else compiler='java -m jdk.compiler/com.sun.tools.javac.Main';fi
find "$out/android/src" -name '*.java' |sort > "$out/src.txt"
$compiler -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/sdk" @"$out/src.txt"
echo "PASS exact candidate Android SDK35 Java8 ($(wc -l <"$out/src.txt") sources), no manifest/version/APK change"
if [ -n "${D8:-}" ];then
 mkdir "$out/dex"
 java -m jdk.jartool/sun.tools.jar.Main --create --file "$out/classes.jar" -C "$out/sdk" .
 "$D8" --min-api 29 --lib "$ANDROID_JAR" --output "$out/dex" "$out/classes.jar"
 test -s "$out/dex/classes.dex"
 echo "PASS scratch DEX compile only, $(wc -c <"$out/dex/classes.dex") bytes, no APK/sign/install"
fi
src="$out/android/src/io/opencore/voxelpreview";probe="$base/phone-process-boundary-probe"
$compiler -encoding UTF-8 -d "$out/pure" "$src/PhoneProcessBoundary.java" "$src/PhoneProcessBoundaryFlow.java" "$src/PhoneProcessSampleWorker.java" "$probe/PhoneProcessBoundaryTest.java" "$here/PhoneProcessBoundaryFlowTest.java"
java -cp "$out/pure" io.opencore.voxelpreview.PhoneProcessBoundaryTest > "$out/probe.txt"
grep '^PASS' "$out/probe.txt"
java -cp "$out/pure" io.opencore.voxelpreview.PhoneProcessBoundaryFlowTest > "$out/flow.txt"
grep '^PASS' "$out/flow.txt"
tail -n 1 "$out/flow.txt" > "$out/report.json"
python3 -B "$probe/test_parser.py" "$out/report.json"
echo "PASS exact generated flow synthetic JSON through unchanged strict parser (4 groups)"
# Local schema-only negative check, no user data, network, or endpoint.
node --input-type=module - "$base/native-preview-telemetry/src/schema.mjs" "$out/report.json" <<'JS'
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
const {validate,strictJSON}=await import(pathToFileURL(process.argv[2]).href);
const report=JSON.parse(readFileSync(process.argv[3],'utf8'));
let rejected=0;
for(const version of ['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0','0.25.0']){
 for(const kind of ['phone_process_boundaries','feedback','crash','streaming_preview_snapshot','streaming_plan_replay','owned_egl_operation_window']){
  let ok=false;try{validate(strictJSON(JSON.stringify({schema_version:1,event_id:crypto.randomUUID(),app_version:version,kind,payload:report})));ok=true;}catch(_){}
  if(ok)throw Error('unreviewed whole-process metrics entered a Worker schema');
  rejected++;
 }
}
console.log('PASS '+rejected+' unreviewed process-metric payloads denied by existing local Worker schema; no network or upload');
JS
