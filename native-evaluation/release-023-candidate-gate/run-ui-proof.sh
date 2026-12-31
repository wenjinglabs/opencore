#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")"&&pwd);[[ $# == 7 && ! -e "$7" ]]||{ echo 'usage: run-ui-proof.sh SOURCE_REPO VERIFIED_UI_ANDROID VERIFIED_INTEGRATION_REPORT OLD_APK SDK_BUILD_TOOLS ANDROID_JAR NEW_OUT' >&2;exit 2; }
repo=$(realpath "$1");ui=$(realpath "$2");report=$(realpath "$3");oldapk=$(realpath "$4");bt=$(realpath "$5");sdk=$(realpath "$6");mkdir "$7";out=$(realpath "$7")
python3 -B "$here/ui-source-proof.py" --repo "$repo" --android "$ui" --integration "$report" --snapshot "$out/source" > "$out/source-proof.json"
mkdir "$out/classes" "$out/dex"
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -source 8 -target 8 -classpath "$sdk" -d "$out/classes" "$out/source"/*.java
mapfile -t classes < <(find "$out/classes" -type f -name '*.class' | LC_ALL=C sort)
"$bt/d8" --release --min-api 29 --lib "$sdk" --output "$out/dex" "${classes[@]}"
"$bt/aapt2" link -I "$sdk" --manifest "$out/source/AndroidManifest.xml" -o "$out/manifest-only.apk"
python3 -B "$here/verify-ui-dex.py" --old-apk "$oldapk" --dex "$out/dex/classes.dex" --manifest-apk "$out/manifest-only.apk" --out-list "$out/approved-added-dex-classes.txt" --source-proof "$out/source-proof.json"
