package io.opencore.voxelpreview;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.Arrays;
import java.util.List;

/** Pure, host-testable correlation and classification; no logs, trace or Android dependencies. */
final class ExitPolicy {
    static final long RETENTION_MS = 7L * 24L * 60L * 60L * 1000L;
    static final int TOKEN_BYTES = 16;
    static final int MAX_RECORD_BYTES = 1024;
    private static final int MARKER_MAGIC = 0x564D4B31, REPORT_MAGIC = 0x56525031;

    enum Reason {
        JAVA_CRASH("java_crash", true, "Android 记录：Java 崩溃"),
        NATIVE_CRASH("native_crash", true, "Android 记录：原生崩溃"),
        ANR("anr", true, "Android 记录：应用无响应（ANR），不是崩溃分类"),
        USER_REQUESTED("user_requested", true, "Android 记录：用户或系统请求结束，不能推断是崩溃"),
        USER_STOPPED("user_stopped", true, "Android 记录：用户停止，不能推断是崩溃"),
        LOW_MEMORY("low_memory", true, "Android 记录：低内存终止"),
        RESOURCE_LIMIT("resource_limit", true, "Android 记录：资源使用限制"),
        SIGNALED("signaled", true, "Android 记录：信号终止，未判定为崩溃"),
        SELF_EXIT("self_exit", true, "Android 记录：进程自行退出"),
        INIT_FAILURE("initialization_failure", true, "Android 记录：进程初始化失败"),
        PERMISSION_CHANGE("permission_change", true, "Android 记录：权限变化"),
        PACKAGE_STATE("package_state_change", true, "Android 记录：应用包状态变化"),
        PACKAGE_UPDATED("package_updated", true, "Android 记录：应用包更新"),
        DEPENDENCY_DIED("dependency_died", true, "Android 记录：依赖进程终止"),
        FREEZER("freezer", true, "Android 记录：冻结机制终止"),
        ANDROID_OTHER("android_other", true, "Android 记录：其他结束原因，未判定为崩溃"),
        ANDROID_UNKNOWN("android_unknown", true, "Android 记录：结束原因未知"),
        UNKNOWN_PLATFORM("unknown_platform", false, "旧前台标记未清理；该 Android 版本不能查询进程结束原因"),
        UNKNOWN_TOKEN("unknown_token", false, "旧前台标记未清理；缺少可关联的进程证明"),
        UNKNOWN_NO_MATCH("unknown_no_match", false, "旧前台标记未清理；未查到严格匹配的进程结束记录"),
        UNKNOWN_AMBIGUOUS("unknown_ambiguous", false, "旧前台标记未清理；历史记录有歧义"),
        UNKNOWN_CLOCK("unknown_clock", false, "旧前台标记未清理；系统时钟无法可靠关联"),
        UNKNOWN_QUERY("unknown_query", false, "旧前台标记未清理；无法读取系统历史记录");

        final String code, label;
        final boolean matched;
        Reason(String code, boolean matched, String label) {
            this.code = code; this.matched = matched; this.label = label;
        }
    }
    static final class Marker {
        final int pid;
        final String processName;
        final long startedMs;
        final byte[] token;
        Marker(int pid, String name, long started, byte[] token) {
            this.pid=pid;this.processName=name;this.startedMs=started;
            this.token=token==null?null:token.clone();
        }
    }
    static final class Sample {
        final int pid, reason;
        final String processName;
        final long timestampMs;
        final byte[] token;
        Sample(int pid,String processName,long timestampMs,byte[] token,int reason) {
            this.pid=pid;this.processName=processName;this.timestampMs=timestampMs;
            this.token=token;this.reason=reason;
        }
    }
    static final class Report {
        final Reason reason;
        final int api;
        final long recordedMs; // Retention only; never exported.
        Report(Reason reason,int api,long recordedMs){this.reason=reason;this.api=api;this.recordedMs=recordedMs;}
        String json() {
            // All outgoing string values are compile-time enum/literal constants.
            return "{\n  \"schema_version\": 1,\n  \"kind\": \"previous_foreground_marker_exit\",\n"
              + "  \"classification\": \"" + reason.code + "\",\n"
              + "  \"evidence\": \"" + (reason.matched?"android_exit_info_pid_name_time_token":"marker_only") + "\",\n"
              + "  \"android_api_level\": " + api + "\n}\n";
        }
    }

    static boolean expired(long written,long now) {
        return written<=0 || (now>=written && now-written>RETENTION_MS);
    }
    static Report classify(Marker m,List<Sample> samples,long now,int api,boolean queryFailed) {
        if (m==null||now<=0||expired(m.startedMs,now)) return null;
        Reason reason;
        if(now<m.startedMs)reason=Reason.UNKNOWN_CLOCK;
        else if(api<30)reason=Reason.UNKNOWN_PLATFORM;
        else if(m.token==null||m.token.length!=TOKEN_BYTES)reason=Reason.UNKNOWN_TOKEN;
        else if(queryFailed||samples==null)reason=Reason.UNKNOWN_QUERY;
        else {
            Sample candidate=null;boolean ambiguous=false;
            for(Sample s:samples) {
                if(s==null||s.pid!=m.pid||!m.processName.equals(s.processName)
                        ||s.timestampMs<m.startedMs||s.timestampMs>now
                        ||!Arrays.equals(m.token,s.token))continue;
                if(candidate!=null){ambiguous=true;break;}
                candidate=s;
            }
            reason=ambiguous?Reason.UNKNOWN_AMBIGUOUS:candidate==null?Reason.UNKNOWN_NO_MATCH:mapAndroidReason(candidate.reason);
        }
        return new Report(reason,api,now);
    }

    // Numeric constants from android.app.ApplicationExitInfo (API 30+). Unknown/future
    // values remain unknown, rather than being collapsed into CRASH.
    private static Reason mapAndroidReason(int value) {
        switch(value) {
            case 1:return Reason.SELF_EXIT;
            case 2:return Reason.SIGNALED;
            case 3:return Reason.LOW_MEMORY;
            case 4:return Reason.JAVA_CRASH;
            case 5:return Reason.NATIVE_CRASH;
            case 6:return Reason.ANR;
            case 7:return Reason.INIT_FAILURE;
            case 8:return Reason.PERMISSION_CHANGE;
            case 9:return Reason.RESOURCE_LIMIT;
            case 10:return Reason.USER_REQUESTED;
            case 11:return Reason.USER_STOPPED;
            case 12:return Reason.DEPENDENCY_DIED;
            case 13:return Reason.ANDROID_OTHER;
            case 14:return Reason.FREEZER;
            case 15:return Reason.PACKAGE_STATE;
            case 16:return Reason.PACKAGE_UPDATED;
            default:return Reason.ANDROID_UNKNOWN;
        }
    }
    private static void check(boolean condition)throws IOException {
        if(!condition)throw new IOException("invalid local exit record");
    }
    static byte[] encodeMarker(Marker m)throws IOException {
        check(m.pid>0 && m.startedMs>0 && m.processName!=null && !m.processName.isEmpty() && m.processName.length()<=128);
        check(m.token==null||m.token.length==TOKEN_BYTES);
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        try(DataOutputStream d=new DataOutputStream(out)){
            d.writeInt(MARKER_MAGIC);d.writeInt(m.pid);d.writeLong(m.startedMs);d.writeUTF(m.processName);
            d.writeBoolean(m.token!=null);if(m.token!=null)d.write(m.token);
        }
        byte[] result=out.toByteArray();check(result.length<=MAX_RECORD_BYTES);return result;
    }
    static Marker decodeMarker(byte[] raw)throws IOException {
        check(raw!=null&&raw.length<=MAX_RECORD_BYTES);
        try(DataInputStream d=new DataInputStream(new ByteArrayInputStream(raw))){
            check(d.readInt()==MARKER_MAGIC);
            int pid=d.readInt();long timestamp=d.readLong();String name=d.readUTF();
            int flag=d.readUnsignedByte();check(flag==0||flag==1);
            byte[] token=flag==0?null:new byte[TOKEN_BYTES];if(token!=null)d.readFully(token);
            check(d.read()==-1 && pid>0 && timestamp>0 && !name.isEmpty() && name.length()<=128);
            return new Marker(pid,name,timestamp,token);
        }
    }
    static byte[] encodeReport(Report r)throws IOException {
        check(r!=null&&r.api>=29&&r.recordedMs>0&&r.reason!=null&&(!r.reason.matched||r.api>=30));
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        try(DataOutputStream d=new DataOutputStream(out)){
            d.writeInt(REPORT_MAGIC);d.writeUTF(r.reason.name());d.writeInt(r.api);d.writeLong(r.recordedMs);
        }
        byte[] result=out.toByteArray();check(result.length<=MAX_RECORD_BYTES);return result;
    }
    static Report decodeReport(byte[] raw)throws IOException {
        check(raw!=null&&raw.length<=MAX_RECORD_BYTES);
        try(DataInputStream d=new DataInputStream(new ByteArrayInputStream(raw))){
            check(d.readInt()==REPORT_MAGIC);
            Reason reason;
            try {reason=Reason.valueOf(d.readUTF());}catch(IllegalArgumentException bad){throw new IOException("invalid exit reason");}
            int api=d.readInt();long ts=d.readLong();
            check(d.read()==-1&&api>=29&&ts>0&&(!reason.matched||api>=30));
            return new Report(reason,api,ts);
        }
    }
}
