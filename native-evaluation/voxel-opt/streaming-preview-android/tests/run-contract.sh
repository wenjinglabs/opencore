#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
source="${SOURCE_DIR:-$here/../src/io/opencore/voxelpreview}"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$source/StreamingNativeContract.java" "$source/StreamingRoute.java" "$source/StreamingSnapshot.java" "$source/StreamingInput.java" "$source/StreamingEntryGate.java" "$here/StreamingRouteContractTest.java"
java -cp "$out" io.opencore.voxelpreview.StreamingRouteContractTest

java -cp "$out" io.opencore.voxelpreview.StreamingRouteContractTest snapshot > "$out/snapshot.json"
python3 - "$out/snapshot.json" <<'PYTEST'
import json,sys
a=json.load(open(sys.argv[1],encoding='utf-8'))
assert set(a)==set('schema_version kind app_version scope renderer metric_scope frame_valid callback_target_hz radius layer resident_sections window_revision session_completed_native_draws last_draw logical_bytes'.split())
assert a['schema_version']==1 and a['kind']=='streaming_preview_snapshot' and a['app_version']=='0.17.0'
assert a['scope']=='original_generated_read_only' and a['renderer']=='streaming_section_cache_gles3' and a['metric_scope']=='last_completed_native_draw_at_user_request' and a['frame_valid'] is True
assert a['callback_target_hz']==30 and a['radius']==1 and a['layer']==0 and a['resident_sections']==9 and a['window_revision']==1 and a['session_completed_native_draws']==1
assert a['last_draw']==dict(known_faces=200,deferred_faces=80,unsupported_cells=0,draw_calls=9,rebuilt_sections=9,cache_hits=0,upload_bytes=28800,cache_entries=9)
assert a['logical_bytes']==dict(resident_section_payload=73728,peak_reserved_owner_payload=81980,peak_retained_owner_payload=73728,peak_encoded_input=5000,preflight_peak=90172,owner_metadata_backing=584,cached_gpu_payload=28800,transient_gpu_payload=0,scratch_vertex_backing=24576,cache_metadata_backing=500)
print('PASS exact independent JSON field and value contract (no session/device/pose identifiers)')
PYTEST
