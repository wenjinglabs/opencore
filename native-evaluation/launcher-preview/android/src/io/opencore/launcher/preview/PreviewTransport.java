package io.opencore.launcher.preview;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;

/** One explicit user-authorized submission. No automatic retry, redirect or token. */
public final class PreviewTransport {
    private static final String PATH = "/v1/launcher-preview/events";
    private static final int MAX_EVENT_BYTES = 64 * 1024;
    private static final int MAX_RESPONSE_BYTES = 4096;
    private PreviewTransport() {}

    public static final class Result {
        public final boolean accepted, retryable;
        public final String message;
        Result(boolean accepted, boolean retryable, String message) {
            this.accepted = accepted; this.retryable = retryable; this.message = message;
        }
    }

    /** User supplies a complete HTTPS endpoint; no query, credentials, fragment, nonstandard port. */
    public static boolean isValidEndpoint(String text) {
        if (text == null || text.length() > 512 || !text.equals(text.trim())) return false;
        try {
            URI u = new URI(text);
            String host = u.getHost();
            return "https".equalsIgnoreCase(u.getScheme()) && host != null
                && host.matches("[A-Za-z0-9.-]+") && (u.getPort() == -1 || u.getPort() == 443)
                && (host + (u.getPort() == -1 ? "" : ":443")).equalsIgnoreCase(u.getRawAuthority())
                && u.getRawUserInfo() == null && u.getRawQuery() == null && u.getRawFragment() == null
                && PATH.equals(u.getRawPath()) && u.isAbsolute() && !u.isOpaque();
        } catch (Exception ignored) { return false; }
    }

    private static byte[] bounded(InputStream in) throws Exception {
        final long deadline = System.nanoTime() + 20_000_000_000L;
        try (InputStream stream = in; ByteArrayOutputStream buf = new ByteArrayOutputStream()) {
            byte[] block = new byte[1024];
            for (int n; (n = stream.read(block)) != -1;) {
                if (System.nanoTime() - deadline >= 0 || buf.size() + n > MAX_RESPONSE_BYTES)
                    throw new IllegalStateException("response limit");
                buf.write(block, 0, n);
            }
            return buf.toByteArray();
        }
    }

    public static Result submit(String endpoint, String eventJson) {
        if (!isValidEndpoint(endpoint) || eventJson == null)
            return new Result(false, false, "未配置有效的 HTTPS 上报地址");
        byte[] body = eventJson.getBytes(StandardCharsets.UTF_8);
        if (body.length == 0 || body.length > MAX_EVENT_BYTES)
            return new Result(false, false, "报告大小超出限制，请保留本地记录");
        HttpsURLConnection c = null;
        try {
            JSONObject event = new JSONObject(eventJson);
            String id = event.optString("event_id", "");
            if (!id.matches("[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}"))
                return new Result(false, false, "报告标识不正确");
            c = (HttpsURLConnection)new URL(endpoint).openConnection();
            c.setRequestMethod("POST");
            c.setInstanceFollowRedirects(false);
            c.setConnectTimeout(8000);
            c.setReadTimeout(8000);
            c.setUseCaches(false);
            c.setDoOutput(true);
            c.setRequestProperty("Content-Type", "application/json; charset=utf-8");
            c.setRequestProperty("Accept", "application/json");
            c.setFixedLengthStreamingMode(body.length);
            try (OutputStream stream = c.getOutputStream()) { stream.write(body); }
            int code = c.getResponseCode();
            if (code == 200) {
                String ct = c.getContentType();
                if (ct == null || !ct.toLowerCase(Locale.ROOT).split(";", 2)[0].trim().equals("application/json"))
                    return new Result(false, true, "服务响应不是预期报告确认，已保留本地记录");
                JSONObject response = new JSONObject(new String(bounded(c.getInputStream()), StandardCharsets.UTF_8));
                Object status = response.opt("status");
                Object receiptId = response.opt("event_id");
                if (response.length() == 2 && status instanceof String && receiptId instanceof String
                    && id.equals(receiptId) &&
                    ("accepted".equals(status) || "duplicate".equals(status)))
                    return new Result(true, false, "服务已确认接收");
                return new Result(false, true, "未收到匹配的接收确认，已保留本地记录");
            }
            if (code == 429 || code >= 500)
                return new Result(false, true, "服务暂不可用（" + code + "），可稍后手动重试");
            return new Result(false, false, "服务拒绝或地址重定向（" + code + "），保留本地记录");
        } catch (Exception ignored) {
            // Do not surface exception messages that may contain addresses, content or credentials.
            return new Result(false, true, "网络连接或确认失败，已保留本地记录");
        } finally { if (c != null) c.disconnect(); }
    }
}
