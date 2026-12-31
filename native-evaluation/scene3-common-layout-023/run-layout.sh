#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?}" "${NDK_LLVM:?}"
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$stage" "$out/scene"
for v in shared compact;do
 g="$out/scene/$v";cp "$h/alloc-probe.rs" "$g/alloc-probe.rs"
 cat "$h/holder-proof.rs" >>"$g/session_scene.rs"
 for b in bridge readonly_bridge;do echo 'pub(crate)fn layout_static()->usize{size_of::<Mutex<State>>()}' >>"$g/$b.rs";done
 args=();if [[ "$v" = compact ]];then args+=(--cfg compact_editor);fi
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings "${args[@]}" "$g/alloc-probe.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$v"
 "$out/$v" >"$out/$v.txt"
 # Private exact compile-time target object dimensions, no runtime ARM.
 python3 - "$g" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
for fn,n in [('bridge.rs','ed_static'),('readonly_bridge.rs','ro_static')]:
 with (p/fn).open('a')as f:f.write(f'\n#[unsafe(no_mangle)]pub static layout_{n}:[u8;size_of::<Mutex<State>>()]=[0;size_of::<Mutex<State>>()];\n')
f=p/'session_scene.rs'
with f.open('a')as f:
 f.write('\n#[unsafe(no_mangle)] pub static layout_edit_state:[u8;size_of::<EditState>()]=[0;size_of::<EditState>()];\n'.replace('static layout_edit_state','static layout_edit_bytes'))
 f.write('#[unsafe(no_mangle)] pub static layout_optional_editor_bytes:[u8;OPTION_EDITOR_SIZE]=[0;OPTION_EDITOR_SIZE];\n#[cfg(compact_editor)]const OPTION_EDITOR_SIZE:usize=size_of::<Option<EditBox>>();\n#[cfg(not(compact_editor))]const OPTION_EDITOR_SIZE:usize=size_of::<Option<EditState>>();\n')
with (p/'alloc-probe.rs').open('a')as f:
 for name,ty in [('session','original::OriginalSession<\'static>'),('window','adapter::WindowSession<\'static>'),('durable','durable::Durable<\'static>')]:
  f.write(f'\n#[unsafe(no_mangle)]pub static layout_{name}:[u8;size_of::<{ty}>()]=[0;size_of::<{ty}>()];\n')
PY
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings --target aarch64-linux-android --crate-type lib --crate-name requested_layout --emit=obj "${args[@]}" "$g/alloc-probe.rs" -o "$out/$v.o"
 "$NDK_LLVM/llvm-nm" --print-size "$out/$v.o" | grep -E 'layout_(session|window|durable|edit_bytes|optional_editor_bytes|ro_static|ed_static)$' >"$out/$v.nm"
done
cat "$out"/{shared,compact}.{txt,nm}
