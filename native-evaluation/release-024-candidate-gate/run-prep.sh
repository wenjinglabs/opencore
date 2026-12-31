#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd);[[ $# == 6 && ! -e "$6" ]]||{ echo 'usage: run-prep.sh EXACT_STAGE SOURCE_REPO OLD_APK OLD_CORE SDK_TOOLS NEW_OUT (ANDROID_JAR env)' >&2;exit 2; }
stage=$(realpath "$1");repo=$(realpath "$2");apk=$(realpath "$3");core=$(realpath "$4");bt=$(realpath "$5");sdk=$(realpath "${ANDROID_JAR:?SDK35 android.jar}");mkdir "$6";out=$(realpath "$6")
python3 -B "$here/prepare-ui.py" --stage "$stage" --repo "$repo" --old-apk "$apk" --old-core "$core" --out "$out/source" > "$out/source.json"
mkdir "$out/classes" "$out/dex";java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -source 8 -target 8 -classpath "$sdk" -d "$out/classes" "$out/source"/*.java
mapfile -t classes < <(find "$out/classes" -type f -name '*.class'|LC_ALL=C sort)
"$bt/d8" --release --min-api 29 --lib "$sdk" --output "$out/dex" "${classes[@]}"
"$bt/aapt2" link -I "$sdk" --manifest "$out/source/AndroidManifest.xml" -o "$out/manifest-only.apk"
python3 -B "$here/verify-ui-dex.py" --old-apk "$apk" --old-core "$core" --dex "$out/dex/classes.dex" --manifest-apk "$out/manifest-only.apk" > "$out/proof.json"
sed 's/android:exported="false" android:launchMode="singleTop"/android:exported="true" android:launchMode="singleTop"/' "$out/source/AndroidManifest.xml" > "$out/bad-export.xml"
sed 's/    <application/    <uses-permission android:name="android.permission.INTERNET"\/>\n    <application/' "$out/source/AndroidManifest.xml" > "$out/bad-permission.xml"
"$bt/aapt2" link -I "$sdk" --manifest "$out/bad-export.xml" -o "$out/bad-export.apk";"$bt/aapt2" link -I "$sdk" --manifest "$out/bad-permission.xml" -o "$out/bad-permission.apk"
python3 -B "$here/test_gate.py" --old-apk "$apk" --old-core "$core" --dex "$out/dex/classes.dex" --manifest-apk "$out/manifest-only.apk" --stage "$stage" --bad-manifest "$out/bad-export.apk" --bad-manifest "$out/bad-permission.apk" 2>&1|tee "$out/hostile.txt"
cat "$out/proof.json"
