package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** Manual point-in-time native draw snapshot; no performance/FPS claim, no user/position/handle. */
final class StreamingSnapshot {
    private StreamingSnapshot(){}
    static String json(Info i,String appVersion,int target){
        if(i==null||!i.frameValid||i.generation<=0||i.frames<=0||(target!=0&&target!=30&&target!=60))return null;
        if(appVersion==null||appVersion.length()>32||!appVersion.matches("[0-9]+(?:\\.[0-9]+){1,3}"))appVersion="unknown";
        StringBuilder b=new StringBuilder(1536);
        b.append("{\n  \"schema_version\": 1,")
            .append("\n  \"kind\": \"streaming_preview_snapshot\",")
            .append("\n  \"app_version\": \"").append(appVersion).append("\",")
            .append("\n  \"scope\": \"original_generated_read_only\",")
            .append("\n  \"renderer\": \"streaming_section_cache_gles3\",")
            .append("\n  \"metric_scope\": \"last_completed_native_draw_at_user_request\",")
            .append("\n  \"frame_valid\": true,");
        field(b,"callback_target_hz",target,false);
        field(b,"radius",RADIUS,false);field(b,"layer",LAYER,false);field(b,"resident_sections",i.sections,false);
        field(b,"window_revision",i.revision,false);field(b,"session_completed_native_draws",i.frames,false);
        b.append("\n  \"last_draw\": {");
        field(b,"known_faces",i.knownFaces,true);field(b,"deferred_faces",i.deferredFaces,true);field(b,"unsupported_cells",i.unsupportedCells,true);
        field(b,"draw_calls",i.draws,true);field(b,"rebuilt_sections",i.rebuilt,true);field(b,"cache_hits",i.hits,true);
        field(b,"upload_bytes",i.uploadBytes,true);last(b,"cache_entries",i.cacheEntries,true);b.append("\n  },");
        b.append("\n  \"logical_bytes\": {");
        field(b,"resident_section_payload",i.residentBytes,true);field(b,"peak_reserved_owner_payload",i.peakOwnerBytes,true);
        field(b,"peak_retained_owner_payload",i.peakRetainedBytes,true);field(b,"peak_encoded_input",i.peakEncodedBytes,true);
        field(b,"preflight_peak",i.preflightBytes,true);field(b,"owner_metadata_backing",i.ownerMetaBytes,true);
        field(b,"cached_gpu_payload",i.cachedBytes,true);field(b,"transient_gpu_payload",i.transientBytes,true);
        field(b,"scratch_vertex_backing",i.scratchBytes,true);last(b,"cache_metadata_backing",i.cacheMetaBytes,true);
        b.append("\n  }\n}");return b.toString();
    }
    private static void last(StringBuilder b,String name,long n,boolean nested){b.append(nested?"\n    \"":"\n  \"").append(name).append("\": ").append(n);}
    private static void field(StringBuilder b,String name,long n,boolean nested){last(b,name,n,nested);b.append(',');}
}
