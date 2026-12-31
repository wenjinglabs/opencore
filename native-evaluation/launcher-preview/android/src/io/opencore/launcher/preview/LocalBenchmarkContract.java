package io.opencore.launcher.preview;
import java.util.*;
import org.json.*;
/** Pinned renderer validation repeated when retrieving persisted reports. */
final class LocalBenchmarkContract {
    // Pinned fixture contracts from native-evaluation/experiments/mesher-device and mesher-followup.
    private static final String[] PADDING_IDS = {
        "f4_all_loaded", "f4_mixed_75pct_full", "f4_isolated", "f4_one_west_missing",
        "f0_all_loaded", "f0_mixed_75pct_full", "f0_isolated", "f0_one_west_missing",
        "f3_all_loaded", "f3_mixed_75pct_full", "f3_isolated", "f3_one_west_missing"
    };
    private static final String[] PADDING_DIGEST = {
        "d03f3cb1833d06a5","4ba3f60c7ba747b5","4b59845c19d3f125","04a126474a2e26a5",
        "d535bb2d450a7725","4346702f448ac0e5","dba59829d4cd0325","653ab4fcd0e61725",
        "7e11e2185e9dfd25","d9cbaf0d7ac76499","468529f4e4a11025","3b429fb849a02d25"
    };
    private static final String[] SIDE_IDS = {
        "single_pass_only","mostly_single_pass","mixed_uniform","grouped_material_heavy",
        "sparse_empty_heavy","coherent_mixed","every_heavy"
    };
    private static final String[] SIDE_FIXTURE = {
        "4f91a2754f4bc858","ae9aff1f1d6ca139","70b39c91407ffad9","bce2b73dd39bf012",
        "839fd22b570aea55","f5252d937864570f","e75223e01d1a5806"
    };
    private static final String[] SIDE_TRACE_QUICK = {
        "59370b408b6d7300","025aea4708cd9cc0","1e6044ba29bbe830","d1fc13b2c06fd080",
        "d28efe271f55c670","3cfe156b0b4f64c0","0c2956b4c49bd5a0"
    };
    private static final String[] SIDE_TRACE_FULL = {
        "18ce84f4b69b3000","d5ca6ed7d9476c00","4abd196f1cac0900","27d6ce13594df800",
        "c25bc570fb213f00","6fd41beaffe37c00","db6b6db701b4da00"
    };
    private static final int[] SIDE_CALLBACKS = {3978,3954,4011,5032,2147,4108,3237};
    private static final String[] SIDE_ORDER = ("CAB ABC BCA ACB BAC CBA CBA BCA ABC ACB BAC CAB " +
        "ABC BCA ACB CAB BAC CBA CAB ACB BAC BCA ABC CBA").split(" ");
    private static final String SIDE_HEADER = "case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum";
    private static void require(boolean ok, String reason) throws Exception {
        if (!ok) throw new IllegalStateException(reason);
    }
    private static void literal(JSONObject o, String key, String val) throws Exception {
        require(val.equals(o.get(key)), "字段不符：" + key);
    }
    private static long integer(JSONObject o, String key) throws Exception {
        Object v = o.get(key);
        require(v instanceof Integer || v instanceof Long, "无效整数字段：" + key);
        return ((Number)v).longValue();
    }
    private static void number(JSONObject o, String key, long n) throws Exception {
        require(integer(o,key) == n, "数值不符：" + key);
    }
    private static long positive(JSONObject o, String key) throws Exception {
        long n = integer(o,key);
        require(n > 0 && n <= 86400000000000L, "非正或超限时间：" + key); return n;
    }
    private static void fields(JSONObject o, String keys) throws Exception {
        String[] names = keys.split(" ");
        require(o.length() == names.length, "字段数量不符");
        for (String key : names) require(o.has(key), "缺少字段：" + key);
    }
    private static double median(long[] values) {
        Arrays.sort(values);
        int m = values.length/2;
        return (values.length & 1) == 1 ? values[m] : values[m-1]/2.0 + values[m]/2.0;
    }
    static String prepareSummary(JSONObject bench, int suite, String profile, long wallMs) throws Exception {
        require(suite == 0 || suite == 1, "未知测试");
        require("quick".equals(profile) || "full".equals(profile), "未知档位");
        literal(bench,"status","ok");
        literal(bench,"profile",profile);
        literal(bench,"target_os","android");
        literal(bench,"target_arch","aarch64");
        literal(bench,"clock","thread_cpu_ns");
        number(bench,"schema_version",1);
        if (suite == 0) return paddingSummary(bench,profile,wallMs);
        return sidesSummary(bench,profile,wallMs);
    }
    private static String paddingSummary(JSONObject b, String p, long wallMs) throws Exception {
        fields(b,"schema_version status kind target_arch target_os profile upstream a_blob b_blob clock oracle_cases oracle_cells_per_variant elapsed_wall_ms results");
        literal(b,"kind","standalone_padding_cpu");
        literal(b,"upstream","97dd36553a67cbd7af3038603464f7725b9efaa0");
        literal(b,"a_blob","9c87aecdaed8b44b4f7e5f913294019a64f7a120");
        literal(b,"b_blob","caeadad09079723b769e2595a7cfe124b92679ec");
        number(b,"oracle_cases",7680);
        number(b,"oracle_cells_per_variant",61440000L);
        long nativeWall = positive(b,"elapsed_wall_ms");
        require(nativeWall <= 86400000L && nativeWall <= (double)wallMs + 1.0, "内部时间超过完整测试时间");
        JSONArray rows = b.getJSONArray("results");
        require(rows.length() == PADDING_IDS.length, "Padding 场景不完整");
        final int n = p.equals("quick") ? 6 : 12;
        final int fills = p.equals("quick") ? 192 : 1024;
        boolean[] seen = new boolean[PADDING_IDS.length];
        double sum = 0;
        StringBuilder report = new StringBuilder("Padding 区块边界填充：7680 组精确校验通过。\nA 基线 · B 候选\n每次填充的线程 CPU 时间中位数（μs），越低越好。");
        for (int i=0; i<rows.length(); i++) {
            JSONObject item = rows.getJSONObject(i);
            fields(item,"id oracle_ok output_digest_hex padded_cells section_fills samples");
            String id = item.getString("id");
            int index = Arrays.asList(PADDING_IDS).indexOf(id);
            require(index >= 0 && !seen[index], "Padding 场景错误或重复");
            seen[index] = true;
            require(Boolean.TRUE.equals(item.get("oracle_ok")), "输出一致性检查失败");
            literal(item,"output_digest_hex",PADDING_DIGEST[index]);
            number(item,"padded_cells",8000);
            number(item,"section_fills",fills);
            JSONArray samples = item.getJSONArray("samples");
            require(samples.length() == n, "Padding 样本数量不符");
            long[] a = new long[n], c = new long[n];
            for (int j=0; j<n; j++) {
                JSONObject r = samples.getJSONObject(j);
                fields(r,"order a_ns b_ns");
                literal(r,"order",j % 2 == 0 ? "AB" : "BA");
                a[j] = positive(r,"a_ns"); c[j] = positive(r,"b_ns");
                sum += (double)a[j] + c[j];
            }
            report.append(String.format(Locale.ROOT,"\n\n%s · %d 组\nA %.3f μs / B %.3f μs",id,n,median(a)/fills/1000.0,median(c)/fills/1000.0));
        }
        require(sum <= (nativeWall+1.0)*1000000.0, "串行线程总 CPU 时间超过测试时间");
        return report.toString();
    }
    private static long positiveDecimal(String t) throws Exception {
        require(t.matches("[1-9][0-9]{0,18}"), "CSV 含无效时间");
        long n = Long.parseLong(t); require(n > 0 && n <= 86400000000000L, "CSV 时间无效"); return n;
    }
    private static String sidesSummary(JSONObject b, String p, long wallMs) throws Exception {
        fields(b,"schema_version status kind target_arch target_os profile clock upstream harness_sha256 elapsed_wall_ms oracle csv");
        literal(b,"kind","standalone_sides_cpu");
        literal(b,"upstream","97dd36553a67cbd7af3038603464f7725b9efaa0");
        literal(b,"harness_sha256","c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf");
        long nativeWall = positive(b,"elapsed_wall_ms");
        require(nativeWall <= 86400000L && nativeWall <= (double)wallMs + 1.0, "内部时间超过完整测试时间");
        JSONObject oracle = b.getJSONObject("oracle");
        fields(oracle,"mask_triples view_and_every_triples mixed_fixture_triples");
        number(oracle,"mask_triples",2315264);
        number(oracle,"view_and_every_triples",98304);
        number(oracle,"mixed_fixture_triples",14000);
        String csv = b.getString("csv");
        if (csv.endsWith("\n")) csv = csv.substring(0,csv.length()-1);
        String[] rows = csv.split("\n",-1);
        int n = p.equals("quick")?6:24;
        int queries = p.equals("quick")?32000:512000;
        String[] trace = p.equals("quick")?SIDE_TRACE_QUICK:SIDE_TRACE_FULL;
        require(rows.length == 1+SIDE_IDS.length*n && SIDE_HEADER.equals(rows[0]), "Sides CSV 行数或头部不匹配");
        double sum = 0;
        StringBuilder text = new StringBuilder("Sides 面可见性筛选：回调输出逐项一致。\nA 基线 · B 候选 · C 候选\n每次查询线程 CPU 时间中位数（ns），越低越好。");
        for (int i=0; i<SIDE_IDS.length; i++) {
            long[] a = new long[n], c = new long[n], d = new long[n];
            for (int j=0; j<n; j++) {
                String[] f = rows[1+i*n+j].split(",",-1);
                require(f.length == 10 && SIDE_IDS[i].equals(f[0]) && Integer.toString(j).equals(f[1])
                    && SIDE_ORDER[j].equals(f[2]) && Integer.toString(queries).equals(f[3]), "Sides CSV 场景、档位或顺序不符");
                require(trace[i].equals(f[7]) && Integer.toString(SIDE_CALLBACKS[i]).equals(f[8])
                    && SIDE_FIXTURE[i].equals(f[9]), "Sides CSV 输出校验不符");
                a[j] = positiveDecimal(f[4]); c[j] = positiveDecimal(f[5]); d[j] = positiveDecimal(f[6]);
                sum += (double)a[j] + c[j] + d[j];
            }
            text.append(String.format(Locale.ROOT,"\n\n%s · %d 组\nA %.3f ns / B %.3f ns / C %.3f ns",SIDE_IDS[i],n,median(a)/queries,median(c)/queries,median(d)/queries));
        }
        require(sum <= (nativeWall+1.0)*1000000.0, "串行线程总 CPU 时间超过测试时间");
        return text.toString();
    }
}
