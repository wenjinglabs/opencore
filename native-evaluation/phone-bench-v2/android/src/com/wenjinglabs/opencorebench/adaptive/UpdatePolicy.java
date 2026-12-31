package com.wenjinglabs.opencorebench.adaptive;

import java.io.IOException;
import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;

/** Pure, dependency-free restrictions shared by manifest parsing and download verification. */
final class UpdatePolicy {
    private UpdatePolicy() {}
    static IOException bad(String detail) { return new IOException(detail); }
    static URI https(String s) throws IOException {
        if (s == null || s.length() == 0 || s.length() > 2048 || !s.equals(s.trim()))
            throw bad("invalid URL");
        final URI u;
        try { u = new URI(s).parseServerAuthority(); } catch (URISyntaxException e) { throw bad("invalid URL"); }
        byte[] ascii = s.getBytes(java.nio.charset.StandardCharsets.US_ASCII);
        if (!s.equals(new String(ascii,java.nio.charset.StandardCharsets.US_ASCII)) ||
            !"https".equalsIgnoreCase(u.getScheme()) || u.getHost() == null || u.isOpaque() ||
            u.getRawUserInfo() != null || u.getRawQuery() != null || u.getRawFragment() != null || u.getPort() == 0 ||
            u.getPort() > 65535 || u.getRawAuthority().endsWith(":") || u.getRawAuthority().indexOf('%') >= 0)
            throw bad("HTTPS origin required");
        return u;
    }
    static String origin(URI u) {
        int port = u.getPort() == -1 ? 443 : u.getPort();
        return "https://" + u.getHost().toLowerCase(Locale.ROOT) + (port == 443 ? "" : ":" + port);
    }
    static URI apk(URI manifest, String value) throws IOException {
        URI u = https(value);
        if (!origin(manifest).equals(origin(u))) throw bad("APK origin differs");
        return u;
    }
    static String digest(String s) throws IOException {
        if (s == null || !s.matches("[a-fA-F0-9]{64}")) throw bad("invalid APK digest");
        return s.toLowerCase(Locale.ROOT);
    }
    static int positiveInt(String s, int max) throws IOException {
        if (s == null || !s.matches("[1-9][0-9]{0,9}")) throw bad("expected positive JSON integer");
        try {
            int n = Integer.parseInt(s);
            if (n <= max) return n;
        } catch (NumberFormatException ignored) { }
        throw bad("integer outside range");
    }
    static void canApply(int oldVersion, int oldMask, int oldMultiplier, int version, int mask,
                         int multiplier) throws IOException {
        if (version < 1 || mask < 1 || mask > 511 || multiplier < 1 || multiplier > 4 ||
            version < oldVersion || version == oldVersion && (oldMask != mask || oldMultiplier != multiplier))
            throw bad("old or conflicting configuration");
    }
    static void checkVersion(long installed, long advertised, long actual) throws IOException {
        if (installed < 1 || advertised <= installed || actual != advertised)
            throw bad("APK version mismatch or not newer");
    }
}
