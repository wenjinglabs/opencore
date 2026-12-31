#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd);repo="$here/../..";bench="$here/../original-cold-owner-phone-ab"
: "${JAVAC:?verified JDK21 compiler}" "${ANDROID_JAR:?verified SDK35 jar}"
base="${BASE_ANDROID:-$here/../voxel-opt/android}"
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT HUP INT TERM
python3 -B "$here/prepare.py" "$base" "$out"
python3 -B "$here/verify_wiring.py" "$base" "$out/android"
find "$out/android/src" -name '*.java' |sort > "$out/src.txt"
"$JAVAC" -encoding UTF-8 -source 8 -target 8 -cp "$ANDROID_JAR" -d "$out/sdk" @"$out/src.txt"
echo "PASS exact restored candidate SDK35 Java8 ($(wc -l <"$out/src.txt") sources); no APK, version unchanged"
if [ -n "${D8:-}" ];then
 mkdir "$out/dex"
 java -m jdk.jartool/sun.tools.jar.Main --create --file "$out/classes.jar" -C "$out/sdk" .
 "$D8" --min-api 29 --lib "$ANDROID_JAR" --output "$out/dex" "$out/classes.jar"
 test -s "$out/dex/classes.dex";echo "PASS scratch DEX compile only $(wc -c <"$out/dex/classes.dex") bytes; no APK/sign/install"
fi
src="$out/android/src/io/opencore/voxelpreview";benchsrc="$out/android/src/io/opencore/coldownerbench"
"$JAVAC" -encoding UTF-8 -d "$out/pure" "$src/StreamingEntryGate.java" "$src/ColdOwnerIsolation.java" "$src/ColdOwnerBenchmarkFlow.java" "$src/ColdOwnerBenchmarkWorker.java" "$src/ColdOwnerReportCheck.java" "$benchsrc/NativeColdOwner.java" "$here/ColdOwnerFlowTest.java" "$here/ColdOwnerActualFlowHostTest.java"
java -cp "$out/pure" io.opencore.voxelpreview.ColdOwnerFlowTest "$bench/results/host-quick.json" "$bench/results/host-full.json"
if [ -n "${COLD_HOST:-}" ];then
 : "${COLD_HOST_SHA:?observed exact restored host DSO SHA}"
 [ "$(sha256sum "$COLD_HOST/libcoldowner_ab.so"|cut -d' ' -f1)" = "$COLD_HOST_SHA" ]
 mkdir "$out/actual"
 java -Xcheck:jni -Djava.library.path="$COLD_HOST" -cp "$out/pure" io.opencore.voxelpreview.ColdOwnerActualFlowHostTest "$out/actual"
 for profile in quick full;do
  python3 -B "$bench/verify_report.py" "$out/actual/$profile.json" "$bench/results/reference.json" > "$out/$profile-verify.txt"
  grep '^PASS ' "$out/$profile-verify.txt"
 done
 # Existing local legacy ingress must reject actual generated cold report.
 node --input-type=module - "$repo/native-evaluation/native-preview-telemetry/src/schema.mjs" "$out/actual/quick.json" <<'JS'
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
const {validate,strictJSON}=await import(pathToFileURL(process.argv[2]).href);
const report=JSON.parse(readFileSync(process.argv[3],'utf8'));
let count=0;
for(const version of ['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0','0.25.0']){
 for(const kind of ['original_read_only_cold_owner_ab','feedback','crash','streaming_preview_snapshot','streaming_plan_replay','owned_egl_operation_window']){
  for(const payload of [report,report.native_report]){
   let ok=false;try{validate(strictJSON(JSON.stringify({schema_version:1,event_id:crypto.randomUUID(),app_version:version,kind,payload})));ok=true;}catch(_){}
   if(ok)throw Error('unreviewed cold owner payload entered legacy Worker');count++;
  }
 }
}
console.log('PASS '+count+' actual host cold envelopes/raw relabel denied by local unchanged Worker schema; no network');
JS
fi
