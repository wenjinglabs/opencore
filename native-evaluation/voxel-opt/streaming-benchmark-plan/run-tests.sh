#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
native="$here/../android/src/io/opencore/voxelpreview/StreamingNativeContract.java"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT HUP INT TERM
if command -v javac >/dev/null 2>&1; then compiler=javac; else compiler='java -m jdk.compiler/com.sun.tools.javac.Main'; fi
$compiler -encoding UTF-8 -d "$out" "$here/"*.java "$native"
java -cp "$out" io.opencore.voxelpreview.BenchmarkPlanTest
java -cp "$out" io.opencore.voxelpreview.BenchmarkPlanTest valid >"$out/valid.json"
java -cp "$out" io.opencore.voxelpreview.BenchmarkPlanTest invalid >"$out/invalid.json"
python3 - "$out/valid.json" "$out/invalid.json" <<'PYTEST'
import json,sys
a,b=[json.load(open(x,encoding='utf8')) for x in sys.argv[1:]]
base=set('schema_version kind app_version native_variant native_contract scope plan_sha256 tick_ms planned_ticks planned_steps planned_window_calls callback_target_hz observed_ok_frame_calls verified_steps report_valid status reason'.split())
assert set(a)==base|{'clock','elapsed_wall_ns','steps'} and set(b)==base
assert a['kind']==b['kind']=='streaming_plan_replay' and a['scope']==b['scope']=='original_generated_read_only_fixed_tick' and a['native_variant']=='streaming_section_cache_gles3'
assert a['schema_version']==a['native_contract']==1 and a['app_version']=='0.17.0' and len(a['plan_sha256'])==64 and a['plan_sha256']==b['plan_sha256']
assert a['tick_ms']==20 and a['planned_ticks']==5 and a['planned_steps']==2 and a['planned_window_calls']==1 and a['callback_target_hz']==30
assert a['report_valid'] is True and a['status']=='pass' and a['reason']=='none' and a['clock']=='monotonic_wall_ns' and a['observed_ok_frame_calls']==5 and a['verified_steps']==2
assert b['report_valid'] is False and b['status']=='invalid' and b['reason']=='interrupted' and b['observed_ok_frame_calls']==1 and b['verified_steps']==0
assert len(a['steps'])==2 and sum(s['step_wall_ns'] for s in a['steps'])==a['elapsed_wall_ns']
keys=set('index action ticks expected_move native_frame_calls native_move_calls step_wall_ns frame_dispatch_wall_ns move_dispatch_wall_ns verify_dispatch_wall_ns last_verified_draw'.split())
drawkeys=set('known_faces deferred_faces unsupported_cells draw_calls rebuilt_sections cache_hits upload_bytes cache_entries resident_section_payload_bytes cached_logical_gpu_payload_bytes scratch_vertex_backing_bytes'.split())
for i,s in enumerate(a['steps']):
    assert set(s)==keys|({'native_move_status'} if i else set())
    assert s['index']==i and s['native_frame_calls']==s['ticks'] and s['native_move_calls']==i
    assert s['step_wall_ns']>=s['frame_dispatch_wall_ns']+s['move_dispatch_wall_ns']+s['verify_dispatch_wall_ns']>0
    assert set(s['last_verified_draw'])==drawkeys and s['last_verified_draw']['resident_section_payload_bytes']==73728
assert a['steps'][1]['native_move_status']==0 and a['steps'][1]['expected_move']=='moved'
print('PASS independent exact report JSON, invalid suppresses all partial timings/metrics')
PYTEST
