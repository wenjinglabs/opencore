#!/usr/bin/env bash
# Actual existing selected JNI suites, distinct from held-out eval seeds and routes.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);repo=$(cd "$h/../.."&&pwd)
[[ $# == 3 ]]||{ echo 'usage: train.sh STABLE_PREP EXACT_025_HOST_PROOF TRAIN_LOG_DIR' >&2;exit 2;}
root=$(realpath "$1");old=$(realpath "$2");out=$(realpath -m "$3");raw="$root/raw";[[ -f "$root/P/libvoxelpreview.so" && -d "$raw" && -z "$(ls -A "$raw")" && ! -e "$out" ]];mkdir -m700 "$out"
# exact observed selected host test Java class bytes (not an Android install).
(cd "$old/old100/classes";sha256sum -c "$h/results/training-classes.sha256" >/dev/null)
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
unset LD_PRELOAD
j=(java -Xcheck:jni -ea -Xms96m -Xmx160m "-Djava.library.path=$root/P:$old/old100" -cp "$old/old100/classes")
run(){ local label="$1" class="$2";shift 2; echo "train $label"; LLVM_PROFILE_FILE="$raw/$label-%p-%m.profraw" "${j[@]}" "io.opencore.voxelpreview.$class" "$@" >"$out/$label.stdout" 2>"$out/$label.stderr";echo "PASS $label";tail -n2 "$out/$label.stdout";}
# All one-process existing pinned application routes and fault guards. Paths
# are original disposable synthetic fixtures, not an actual user's worlds.
run legacy-creative CreativeMaterialTest
run typed-slot TypedSlotGameTest
run typed-inspector TypedSectionInspector
run typed-viewer TypedSectionViewerActivity
run stream StreamingHostTest
run manifest NativeModInspector "$repo/native-evaluation/native-mod-manifest/samples/native-demo.nmod"
mkdir -m700 "$out/swd1";run swd1 EditableHostTest phase1 "$out/swd1" 0
mkdir -m700 "$out/legacy-finite";run finite-legacy-create FiniteDemoGameTest phase1 "$out/legacy-finite";run finite-legacy-reopen FiniteDemoGameTest phase2 "$out/legacy-finite"
mkdir -m700 "$out/d224";run editable-3d Editable3DHostTest "$out/d224"
mkdir -m700 "$out/f256";run finite-3d Finite3DHostTest "$out/f256"
mkdir -m700 "$out/diag";run finite-profiles ReviewerFiniteProfiles "$out/diag"
run original-3d Scene3DHostTest
# Actual generated profiles, not fixture/synthetic profiles. Every class
# invocation must write at least one profile (children can write more).
python3 - "$raw" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[1]);files=list(p.glob('*.profraw'));labels=['legacy-creative','typed-slot','typed-inspector','typed-viewer','stream','manifest','swd1','finite-legacy-create','finite-legacy-reopen','editable-3d','finite-3d','finite-profiles','original-3d']
assert files and all(f.is_file()and not f.is_symlink()and f.stat().st_size>0 for f in files)
assert all(any(f.name.startswith(l+'-')for f in files)for l in labels)
print('PASS actual raw profile files',len(files),'bytes',sum(f.stat().st_size for f in files),'all',len(labels),'training routes')
PY
