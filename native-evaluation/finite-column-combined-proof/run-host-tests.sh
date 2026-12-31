#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";repo="$(cd "$h/../.."&&pwd)";qa="$repo/native-evaluation"
[[ $# == 4 ]]||{ echo 'usage: run-host-tests.sh COMBINED_PROOF EXACT_SELECTED_HOST_PROOF FRESH_CLASSES FRESH_OUT';exit 2;}
p="$(realpath "$1")";old="$(realpath "$2")/old100";test="$(realpath "$3")";out="$(realpath -m "$4")";[[ ! -e "$out" ]]||exit 2;mkdir "$out"
libs="$p/host:$old";classes="$test/classes"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
j=(java -Xcheck:jni -ea "-Djava.library.path=$libs" -cp "$classes")
for name in TypedSectionInspector TypedSectionViewerActivity CreativeMaterialTest TypedSlotGameTest StreamingHostTest;do "${j[@]}" "io.opencore.voxelpreview.$name";done
"${j[@]}" io.opencore.voxelpreview.NativeModInspector "$qa/native-mod-manifest/samples/native-demo.nmod"
"${j[@]}" io.opencore.voxelpreview.EditableHostTest phase1 "$(mktemp -d "$out/editable.XXXXXXXX")" 0
for name in CombinedEditableIsolationTest Independent;do "${j[@]}" "io.opencore.voxelpreview.$name" "$(mktemp -d "$out/editable-qa.XXXXXXXX")";done
finite_dir="$(mktemp -d "$out/finite-legacy.XXXXXXXX")"
for phase in phase1 phase2;do "${j[@]}" io.opencore.voxelpreview.FiniteDemoGameTest "$phase" "$finite_dir";done
"${j[@]}" io.opencore.voxelpreview.CombinedSceneIsolationTest "$(mktemp -d "$out/scene-isolation.XXXXXXXX")"
"${j[@]}" io.opencore.voxelpreview.SameJvmScene3Common "$(mktemp -d "$out/combined-fixtures.XXXXXXXX")"
"${j[@]}" io.opencore.voxelpreview.SharedFiniteIsolationTest "$(mktemp -d "$out/finite-d224.XXXXXXXX")"
"${j[@]}" io.opencore.voxelpreview.ReviewerFiniteProfiles "$(mktemp -d "$out/finite-profiles.XXXXXXXX")"
java -Xcheck:jni -ea "-Djava.library.path=$libs" -cp "$test/ui-classes:$classes" io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest "$(mktemp -d "$out/manual.XXXXXXXX")"
mkdir "$out/trace-world" "$out/trace-bytes"
"${j[@]}" io.opencore.voxelpreview.TraceFiniteVariant write "$out/trace-world" "$out/trace-bytes"
echo 'PASS full selected legacy + F256 exact combined host suite and synthetic direct payload trace'
