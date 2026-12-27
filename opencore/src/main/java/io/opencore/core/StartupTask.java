package io.opencore.core;

import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Active and completed entries have precise boundaries. Other kinds are samples. */
public final class StartupTask {
    public enum Kind { CLASS, MOD, PACK, SOUND_EVENT, SOUND, TEXTURE, IMAGE, MODEL, RESOURCE }
    public final Kind kind;
    public final String id, displayName;
    /** Fully qualified readable class name, or null if this observation has no applicable mapping. */
    public final String mappedClassName;
    public final long startedMs, durationUs;
    public final StartupProgress.Phase phase;
    public final int index, total;
    /** A positive token pairs parallel callbacks. Zero indicates a serial entry or sample. */
    public final int token;
    public final String loader, stage, modVersion, errorClass;

    public StartupTask(Kind kind, String id, String displayName, long startedMs, long durationUs,
                       StartupProgress.Phase phase, int index, int total) {
        this(kind, id, displayName, startedMs, durationUs, phase, index, total, null);
    }

    public StartupTask(Kind kind, String id, String displayName, long startedMs, long durationUs,
                       StartupProgress.Phase phase, int index, int total, String mappedClassName) {
        this(kind, id, displayName, startedMs, durationUs, phase, index, total, mappedClassName,
                0, null, null, null, null);
    }

    StartupTask(Kind kind, String id, String displayName, long startedMs, long durationUs,
                StartupProgress.Phase phase, int index, int total, String mappedClassName,
                int token, String loader, String stage, String modVersion, String errorClass) {
        this.token = token;
        this.loader = loader;
        this.stage = stage;
        this.modVersion = modVersion;
        this.errorClass = errorClass;
        this.mappedClassName = mappedClassName;
        this.kind = kind;
        this.id = id;
        this.displayName = displayName;
        this.startedMs = startedMs;
        this.durationUs = durationUs;
        this.phase = phase;
        this.index = index;
        this.total = total;
    }

    public boolean isActive() { return kind == Kind.MOD && durationUs < 0; }

    StartupTask completed(long micros, String error) {
        return new StartupTask(kind, id, displayName, startedMs, micros, phase, index, total, mappedClassName,
                token, loader, stage, modVersion, "-".equals(error) ? null : error);
    }

    private static final String META = " ([a-zA-Z0-9_.-]{1,128}) ([\\w-]{1,512})(?: ([a-zA-Z0-9_.+~-]{1,96}))?";
    private static final Pattern MOD = Pattern.compile("MOD (main|client) (\\d{1,7}) (\\d{1,7})" + META);
    private static final Pattern BEGIN = Pattern.compile("BEGIN ([1-9]\\d{0,6}) (forge|neoforge|quilt) (construct|common_setup|client_setup|main|client|init|client_init)" + META);
    static final Pattern END = Pattern.compile("END ([1-9]\\d{0,6}) (\\d{1,15}) (-|[a-zA-Z_$][\\w.$]{0,199})");
    private static final Pattern CLASS = Pattern.compile("CLASS (\\d{1,7}) ([\\w.$/]{1,200})");
    private static final Pattern RESOURCE = Pattern.compile("(SOUND_EVENT|SOUND|IMAGE|MODEL|RESOURCE) ([a-z0-9_.-]{1,64}:[a-z0-9_./-]{1,180})");
    private static final Pattern ATLAS = Pattern.compile("Created: \\d+x\\d+x\\d+ ([a-z0-9_.-]{1,64}:textures/atlas/[a-z0-9_./-]{1,180})-atlas$");
    private static final Pattern PACK = Pattern.compile("PACK ((?:file/)?[\\p{L}\\p{N}_.-][\\p{L}\\p{N}_.: -]{0,126})");
    static final Pattern DONE = Pattern.compile("DONE (main|client) (\\d{1,7}) (\\d{1,15})");

    static StartupProgress.Phase phase(String key) {
        return key.startsWith("client") ? StartupProgress.Phase.CLIENT_MODS : StartupProgress.Phase.COMMON_MODS;
    }

    static StartupTask parse(String payload, String line, StartupProgress.Phase phase, long now) {
        if (payload != null) {
            boolean parallel = payload.startsWith("BEGIN ");
            Matcher m = (parallel ? BEGIN : MOD).matcher(payload);
            if (m.matches()) {
                int token = parallel ? Integer.parseInt(m.group(1)) : 0;
                String loader = parallel ? m.group(2) : "fabric";
                String stage = parallel ? m.group(3) : m.group(1);
                int index = parallel ? token : Integer.parseInt(m.group(2)) + 1;
                int total = parallel ? 0 : Integer.parseInt(m.group(3));
                if (!parallel && index > total) return null;
                String id = m.group(4), label;
                try {
                    label = new String(Base64.getUrlDecoder().decode(m.group(5)), StandardCharsets.UTF_8)
                            .replaceAll("[\\p{Cc}\\p{Cf}\\p{Zl}\\p{Zp}]", "").trim();
                } catch (IllegalArgumentException ignored) { return null; }
                if (label.isEmpty() || label.length() > 96 || label.contains("/") || label.contains("\\")) label = id;
                return new StartupTask(Kind.MOD, id, label, now, -1, phase(stage), index, total, null,
                        token, loader, stage, "-".equals(m.group(6)) ? null : m.group(6), null);
            }
            m = CLASS.matcher(payload);
            if (m.matches()) {
                String id = m.group(2);
                String name = id.substring(Math.max(id.lastIndexOf('.'), id.lastIndexOf('/')) + 1);
                return new StartupTask(Kind.CLASS, id, name, now, -1, StartupProgress.Phase.MIXINS,
                        Integer.parseInt(m.group(1)), 0);
            }
            m = RESOURCE.matcher(payload);
            if (m.matches()) return sample(Kind.valueOf(m.group(1)), m.group(2), phase, now);
            m = PACK.matcher(payload);
            if (m.matches()) return sample(Kind.PACK, m.group(1), phase, now);
        } else if (line.endsWith("-atlas")) {
            Matcher m = ATLAS.matcher(line);
            if (m.find()) return sample(Kind.TEXTURE, m.group(1), phase, now);
        }
        return null;
    }

    private static StartupTask sample(Kind kind, String id, StartupProgress.Phase phase, long now) {
        if (id.contains("..")) return null;
        return new StartupTask(kind, id, id, now, -1, phase, 0, 0);
    }
}
