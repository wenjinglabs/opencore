package io.opencore.voxelpreview;

import java.util.Locale;

/** Manual terminal export only. Separate report kind, no user-supplied label/path/identity/coords. */
final class BenchmarkReport {
    static final int SCHEMA=1;
    private BenchmarkReport(){}
    static String json(BenchmarkRunner.Report r){
        if(r==null)return null;
        StringBuilder b=new StringBuilder(r.valid?2048+r.resultCount()*768:512);
        b.append("{");num(b,"schema_version",SCHEMA);str(b,"kind","streaming_plan_replay");
        str(b,"app_version",r.plan.appVersion);str(b,"native_variant",r.plan.nativeVariant);num(b,"native_contract",r.plan.nativeContract);
        str(b,"scope","original_generated_read_only_fixed_tick");str(b,"plan_sha256",r.plan.sha256);
        num(b,"tick_ms",BenchmarkPlan.TICK_MS);num(b,"planned_ticks",r.plan.totalTicks);num(b,"planned_steps",r.plan.size());num(b,"planned_window_calls",r.plan.moveCount);
        if(r.callbackTarget>=0)num(b,"callback_target_hz",r.callbackTarget);
        num(b,"observed_ok_frame_calls",r.completedTicks);num(b,"verified_steps",r.verifiedSteps);
        b.append("\n  \"report_valid\": ").append(r.valid).append(',');
        str(b,"status",r.valid?"pass":"invalid");str(b,"reason",r.reason.name().toLowerCase(Locale.ROOT));
        if(r.valid){
            str(b,"clock","monotonic_wall_ns");num(b,"elapsed_wall_ns",r.elapsedWallNs);
            // No total FPS, GPU, power or CPU claim: dispatch wall timings include named boundaries.
            b.append("\n  \"steps\": [");
            for(int i=0;i<r.resultCount();i++){
                BenchmarkRunner.StepResult s=r.result(i);if(i>0)b.append(',');b.append("\n    {");
                nestedNum(b,"index",s.index);nestedStr(b,"action",s.action.name().toLowerCase(Locale.ROOT));nestedNum(b,"ticks",s.ticks);
                nestedStr(b,"expected_move",s.expected.name().toLowerCase(Locale.ROOT));
                nestedNum(b,"native_frame_calls",s.nativeFrameCalls);nestedNum(b,"native_move_calls",s.nativeMoveCalls);
                if(s.nativeMoveCalls!=0)nestedNum(b,"native_move_status",s.moveStatus);
                nestedNum(b,"step_wall_ns",s.stepWallNs);nestedNum(b,"frame_dispatch_wall_ns",s.frameDispatchWallNs);
                nestedNum(b,"move_dispatch_wall_ns",s.moveDispatchWallNs);nestedNum(b,"verify_dispatch_wall_ns",s.verifyDispatchWallNs);
                b.append("\n      \"last_verified_draw\": {");
                drawNum(b,"known_faces",s.knownFaces);drawNum(b,"deferred_faces",s.deferredFaces);drawNum(b,"unsupported_cells",s.unsupportedCells);drawNum(b,"draw_calls",s.draws);
                drawNum(b,"rebuilt_sections",s.rebuilt);drawNum(b,"cache_hits",s.hits);drawNum(b,"upload_bytes",s.uploadBytes);drawNum(b,"cache_entries",s.cacheEntries);
                drawNum(b,"resident_section_payload_bytes",s.residentBytes);drawNum(b,"cached_logical_gpu_payload_bytes",s.cachedBytes);drawNum(b,"scratch_vertex_backing_bytes",s.scratchBytes);
                b.setLength(b.length()-1);b.append("\n      }\n    }");
            }
            b.append("\n  ]");
        }else b.setLength(b.length()-1); // no wall/steps/partial measurements on invalid
        b.append("\n}\n");return b.toString();
    }
    private static void str(StringBuilder b,String k,String v){b.append("\n  \"").append(k).append("\": \"").append(v).append("\",");}
    private static void num(StringBuilder b,String k,long v){b.append("\n  \"").append(k).append("\": ").append(v).append(',');}
    private static void nestedStr(StringBuilder b,String k,String v){b.append("\n      \"").append(k).append("\": \"").append(v).append("\",");}
    private static void nestedNum(StringBuilder b,String k,long v){b.append("\n      \"").append(k).append("\": ").append(v).append(',');}
    private static void drawNum(StringBuilder b,String k,long v){b.append("\n        \"").append(k).append("\": ").append(v).append(',');}
}
