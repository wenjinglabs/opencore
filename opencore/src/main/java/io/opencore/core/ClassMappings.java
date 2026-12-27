package io.opencore.core;

import android.content.Context;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Loader-aware class labels. The game bytecode is never rewritten here. */
public final class ClassMappings {
    public enum Mode { OFF, CACHE_ONLY, AUTO, REFRESH }
    public enum Source { UNKNOWN, YARN, QUILT, MOJANG, RUNTIME }
    public enum Status {
        DISABLED, PENDING, UNSUPPORTED, MISSING, UNAVAILABLE, CACHED, DOWNLOADED, MEMORY_ONLY, STALE, RUNTIME
    }

    public final Status status;
    public final String gameVersion, mappingVersion, loader;
    public final Source source;
    private final byte[] table;
    private final int[] offsets;

    private static final ExecutorService worker = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "OpenCore-mappings");
        t.setDaemon(true);
        return t;
    });
    private static final Map<String, CompletableFuture<ClassMappings>> pending = new HashMap<>();

    private ClassMappings(Status status, String game, String version, String loader, byte[] data, int[] starts) {
        this.status = status;
        this.loader = loader;
        source = status == Status.RUNTIME ? Source.RUNTIME :
                "fabric".equals(loader) ? Source.YARN : "quilt".equals(loader) ? Source.QUILT :
                "vanilla".equals(loader) ? Source.MOJANG : Source.UNKNOWN;
        gameVersion = game;
        mappingVersion = version;
        table = data;
        offsets = starts;
    }

    static ClassMappings empty(Status status) {
        return new ClassMappings(status, "", "", "", new byte[0], new int[0]);
    }

    public int size() { return offsets.length; }

    /** Exact runtime ID, with dots or slashes. Returns a fully qualified name or null on a miss. */
    public String lookup(String runtimeId) {
        if (runtimeId == null || runtimeId.length() > 384) return null;
        String id = runtimeId.replace('/', '.');
        if (source == Source.RUNTIME && (id.startsWith("net.minecraft.") || id.startsWith("com.mojang."))
                && !id.startsWith("net.minecraft.class_") && !id.startsWith("net.minecraft.unmapped.")
                && !id.startsWith("net.minecraft.src.C_")
                && id.matches("[A-Za-z_$][A-Za-z0-9_$]*(\\.[A-Za-z_$][A-Za-z0-9_$]*)+")) return id;
        int low = 0, high = offsets.length - 1;
        while (low <= high) {
            int mid = (low + high) >>> 1;
            int pos = offsets[mid], i = 0;
            while (i < id.length() && table[pos] != '\t' && id.charAt(i) == table[pos]) {
                pos++;
                i++;
            }
            if (i == id.length() && table[pos] == '\t') {
                int end = mid + 1 == offsets.length ? table.length : offsets[mid + 1];
                return new String(table, pos + 1, end - pos - 2, StandardCharsets.US_ASCII);
            }
            if (i == id.length() || (table[pos] != '\t' && id.charAt(i) < table[pos])) high = mid - 1;
            else low = mid + 1;
        }
        return null;
    }

    /**
     * Short UI name. For unnamed anonymous classes, retain the numeric suffix on
     * the nearest known enclosing class. Only lookup() returns an exact mapping.
     */
    public String displayName(String runtimeId) {
        if (runtimeId == null || runtimeId.length() > 384) return null;
        String candidate = runtimeId;
        while (!candidate.isEmpty()) {
            String name = lookup(candidate);
            if (name != null) return name.substring(name.lastIndexOf('.') + 1) + runtimeId.substring(candidate.length());
            int split = candidate.lastIndexOf('$');
            if (split <= 0 || split == candidate.length() - 1) break;
            for (int i = split + 1; i < candidate.length(); i++)
                if (candidate.charAt(i) < '0' || candidate.charAt(i) > '9') return null;
            candidate = candidate.substring(0, split);
        }
        return null;
    }

    /** Optional prefetch at install or selection time. Never block a UI thread on this future. */
    public static CompletableFuture<ClassMappings> prepare(Context context, String versionId, Mode mode) {
        return prepare(context.getFilesDir(), versionId, mode);
    }

    static synchronized CompletableFuture<ClassMappings> prepare(File root, String id, Mode mode) {
        Objects.requireNonNull(id);
        Objects.requireNonNull(mode);
        if (mode == Mode.OFF) return CompletableFuture.completedFuture(empty(Status.DISABLED));
        String key = root.getAbsolutePath() + "\0" + id + "\0" + mode;
        CompletableFuture<ClassMappings> active = pending.get(key);
        if (active == null) {
            active = CompletableFuture.supplyAsync(() -> {
                int policy = mode == Mode.CACHE_ONLY ? 0 : mode == Mode.AUTO ? 1 : 2;
                return decode(Native.INSTANCE.nativeClassMappings(root.getAbsolutePath(), id, policy));
            }, worker).exceptionally(error -> empty(Status.UNAVAILABLE));
            pending.put(key, active);
            active.whenComplete((result, error) -> {
                synchronized (ClassMappings.class) { pending.remove(key); }
            });
        }
        // Cancelling one observer must not cancel another caller's preparation.
        return active.thenApply(value -> value);
    }

    // Keep the sorted ASCII index and just one offset per class instead of thousands of Strings.
    static ClassMappings decode(byte[] data) {
        if (data == null || data.length == 0) return empty(Status.UNAVAILABLE);
        int header = 0;
        while (header < data.length && data[header] != '\n') header++;
        String[] parts = new String(data, 0, header, StandardCharsets.US_ASCII).split("\t");
        if (parts.length == 0) return empty(Status.UNAVAILABLE);
        Status status;
        try { status = Status.valueOf(parts[0]); }
        catch (IllegalArgumentException invalid) { return empty(Status.UNAVAILABLE); }
        if (header == data.length) return new ClassMappings(status, parts.length > 1 ? parts[1] : "",
                "", parts.length == 3 ? parts[2] : parts.length == 2 ? "fabric" : "", new byte[0], new int[0]);
        if ((parts.length != 3 && parts.length != 4) || data[data.length - 1] != '\n') return empty(Status.UNAVAILABLE);
        int count = 0, start = header + 1, separator = -1;
        for (int i = start; i < data.length; i++) {
            if (data[i] == '\t') separator = i;
            if (data[i] == '\n') {
                if (separator <= start || separator >= i - 1 || ++count > 65536) return empty(Status.UNAVAILABLE);
                start = i + 1;
            }
        }
        int[] offsets = new int[count];
        int index = 0;
        for (int i = header; i < data.length - 1; i++) if (data[i] == '\n') offsets[index++] = i + 1;
        return new ClassMappings(status, parts[1], parts[2], parts.length == 4 ? parts[3] : "fabric", data, offsets);
    }
}
