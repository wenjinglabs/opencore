package io.opencore.voxelpreview;

import java.util.Locale;
import io.opencore.voxelpreview.SustainedTiming.*;

/** Manual, bounded final JSON only; no Android/device API, exporter, endpoint or raw timestamps. */
final class SustainedReport {
    private SustainedReport(){}
    static String encode(String appVersion,Result r,ResourceWindow.Summary resources){
        if(r==null)throw new IllegalArgumentException("no completed session");
        // Only expected package version names; never echo unexpected arbitrary text.
        String version=appVersion!=null&&appVersion.length()<=11&&appVersion.matches("[0-9]{1,3}\\.[0-9]{1,3}\\.[0-9]{1,3}")?appVersion:"unknown";
        Scope scope=r.scope;
        StringBuilder out=new StringBuilder(2048);
        out.append("{\"report_schema_version\":2,\"kind\":\"voxel_sustained_callback_session\",\"app_version\":\"").append(version)
            .append("\",\"report_valid\":").append(r.valid).append(",\"reason\":\"").append(r.reason.name().toLowerCase(Locale.ROOT))
            .append("\",\"target_seconds\":").append(r.targetSeconds).append(",\"elapsed_ns\":");nullable(out,r.elapsedNs);
        out.append(",\"sample_stride\":4,\"histogram\":{\"subdivisions_per_octave\":").append(SustainedTiming.SUB)
            .append(",\"max_value_ns\":").append(SustainedTiming.MAX_NS).append(",\"logical_counter_bytes\":").append(SustainedTiming.LOGICAL_HISTOGRAM_BYTES)
            .append(",\"min_samples_for_percentiles\":").append(SustainedTiming.MIN_SAMPLES).append("},\"scope\":{\"world_storage\":\"")
            .append(scope.storage.name().toLowerCase(Locale.ROOT)).append("\",\"renderer_path\":\"").append(scope.renderer.name().toLowerCase(Locale.ROOT))
            .append("\",\"surface_width_px\":").append(scope.width).append(",\"surface_height_px\":").append(scope.height)
            .append(",\"callback_request_target_hz\":").append(scope.callbackTargetHz).append("},\"timing\":");
        if(!r.valid)out.append("null");
        else{
            out.append("{\"successful_callbacks\":").append(r.successfulCallbacks).append(",\"boundary_samples_omitted\":").append(r.boundarySamplesOmitted)
                .append(",\"no_previous_sample_omitted\":").append(r.noPreviousSampleOmitted).append(",\"first_callback_start_offset_ns\":").append(r.firstCallbackStartOffsetNs)
                .append(",\"last_callback_start_offset_ns\":").append(r.lastCallbackStartOffsetNs)
                .append(",\"end_from_last_callback_start_ns\":").append(r.endFromLastCallbackStartNs).append(",\"max_observed_start_gap_ns\":").append(r.maxObservedStartGapNs)
                .append(",\"completion_evidence_lateness_ns\":").append(r.completionEvidenceLatenessNs)
                .append(",\"callback_work_wall\":");metric(out,r.wall);out.append(",\"gl_thread_cpu\":");metric(out,r.cpu);
            out.append(",\"callback_start_interval\":");metric(out,r.interval);out.append('}');
        }
        out.append(",\"resource_observations\":");
        if(!r.valid||resources==null||resources.runIdentity!=r.runIdentity||resources.endNs!=r.endNs)out.append("null");
        else{
            out.append("{\"worker_period_ns\":").append(ResourceWindow.PERIOD_NS).append(",\"requested_count\":").append(resources.requested)
                .append(",\"thermal_count\":").append(resources.thermalCount).append(",\"max_observed_thermal_status\":");nullable(out,resources.maxObservedThermal);
            out.append(",\"pss_count\":").append(resources.pssCount).append(",\"max_observed_process_pss_kib\":");nullable(out,resources.maxObservedPssKiB);out.append('}');
        }
        out.append('}');
        if(out.length()>8192)throw new IllegalStateException("report bound");
        return out.toString();
    }
    private static void nullable(StringBuilder out,long value){if(value<0)out.append("null");else out.append(value);}
    private static void field(StringBuilder out,String name,long value){out.append(",\"").append(name).append("\":");nullable(out,value);}
    private static void metric(StringBuilder out,Metric m){
        out.append("{\"count\":").append(m.count);
        field(out,"min_ns",m.min);field(out,"max_ns",m.max);
        field(out,"p50_low_ns",m.p50Low);field(out,"p50_high_ns",m.p50High);
        field(out,"p95_low_ns",m.p95Low);field(out,"p95_high_ns",m.p95High);
        field(out,"p99_low_ns",m.p99Low);field(out,"p99_high_ns",m.p99High);out.append('}');
    }
}
