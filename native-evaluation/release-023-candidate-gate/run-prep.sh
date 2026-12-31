#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd); n=$(dirname "$here")
[[ $# == 8 && ! -e "$8" ]]||{ echo 'usage: run-prep.sh APK022 CORE022 REVIEWED_NATIVE_A REVIEWED_NATIVE_B REVIEWED_B_SOURCE_DIR SDK_BUILD_TOOLS ANDROID_JAR NEW_OUT' >&2;exit 2; }
oldapk=$(realpath "$1");oldcore=$(realpath "$2");a=$(realpath "$3");b=$(realpath "$4");src=$(realpath "$5");bt=$(realpath "$6");sdk=$(realpath "$7");mkdir "$8";out=$(realpath "$8");f="$out/fixtures"
git -C "$(dirname "$n")" show 17a198b04473656755be107c873d1ba0a3d351ab:native-evaluation/voxel-opt/android/AndroidManifest.xml > "$out/manifest022.xml"
[[ "$(sha256sum "$out/manifest022.xml"|cut -d' ' -f1)" == 03e7fdf8fa2d256ed6eb7ebcfc2c455fbeca8ce0e6feb3902fc5103497128de2 ]]
python3 -B "$here/make-fixtures.py" "$f" "$oldapk" "$out/manifest022.xml"
python3 -B "$here/gate.py" prep --old-apk "$oldapk" --old-core "$oldcore" --native-a "$a" --native-b "$b" --source-dir "$src" --binder "$f/binder-good/EditableScene3DPreview.java" > "$out/prep.json"
for n in valid exported permission;do "$bt/aapt2" link -I "$sdk" --manifest "$f/$n/AndroidManifest.xml" -o "$f/$n/manifest.apk";done
for n in binder-good binder-bad-proto;do
 mkdir -p "$f/$n/classes" "$f/$n/dex"
 java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -source 8 -target 8 -cp "$sdk" -d "$f/$n/classes" "$f/$n/EditableScene3DPreview.java"
 "$bt/d8" --min-api 29 --lib "$sdk" --output "$f/$n/dex" "$f/$n/classes/io/opencore/voxelpreview/EditableScene3DPreview.class"
done
mkdir "$f/binder-good/helper-dex"
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -source 8 -target 8 -d "$f/binder-good/classes" "$f/binder-good/EditableScene3DPreviewHostTest.java"
"$bt/d8" --min-api 29 --lib "$sdk" --output "$f/binder-good/helper-dex" "$f/binder-good/classes/io/opencore/voxelpreview/EditableScene3DPreview.class" "$f/binder-good/classes/io/opencore/voxelpreview/EditableScene3DPreviewHostTest.class"
python3 -B "$here/test_gate.py" --old-apk "$oldapk" --old-core "$oldcore" --native "$a" --source-dir "$src" --fixtures "$f" 2>&1 | tee "$out/contract-tests.txt"
"$here/run-ingress.sh" "$out/ingress"
