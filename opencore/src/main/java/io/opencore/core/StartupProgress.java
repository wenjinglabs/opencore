package io.opencore.core;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** A single launch milestone. Counts are local to this phase, never overall percentages. */
public final class StartupProgress {
    public enum Phase {
        CHECKING, REMAPPING, JVM, DISCOVERY, MIXINS, COMMON_MODS, CLIENT_MODS,
        GRAPHICS, RESOURCES, AUDIO, TEXTURES, ENTERING_WORLD, PLAYING, STOPPED, FAILED
    }
    public final Phase phase;
    public final int completed;
    public final int total;

    public StartupProgress(Phase phase) { this(phase, 0, 0); }

    public StartupProgress(Phase phase, int completed, int total) {
        if (phase == null || total < 0 || completed < 0 || (total != 0 && completed > total))
            throw new IllegalArgumentException("Invalid startup progress");
        this.phase = phase;
        this.completed = completed;
        this.total = total;
    }

    private static final Pattern COUNTS = Pattern.compile("\\[oc-progress] (main|client|classes) (\\d{1,7}) (\\d{1,7})$");

    /** Accept only bounded, known signals. Do not pass arbitrary game output to the UI. */
    StartupProgress next(String text) {
        if (phase.ordinal() >= Phase.PLAYING.ordinal() || text.length() > 4096) return this;
        Phase target;
        int current = 0, limit = 0;
        if (text.contains("[oc-progress]")) {
            Matcher m = COUNTS.matcher(text);
            if (!m.find()) return this;
            target = m.group(1).equals("classes") ? Phase.MIXINS :
                    m.group(1).equals("main") ? Phase.COMMON_MODS : Phase.CLIENT_MODS;
            current = Integer.parseInt(m.group(2));
            limit = Integer.parseInt(m.group(3));
            if (limit != 0 && current > limit) return this;
        } else if (text.contains("Fabric is preparing JARs")) target = Phase.REMAPPING;
        else if (text.contains("Loading Minecraft ") || text.contains("HotSpot JVM created")) target = Phase.DISCOVERY;
        else if (text.contains("SpongePowered MIXIN") || text.contains(" mods:") && text.contains("Loading ")) target = Phase.MIXINS;
        else if (text.contains("Backend library: LWJGL")) target = Phase.GRAPHICS;
        else if (text.contains("Reloading ResourceManager")) target = Phase.RESOURCES;
        else if (text.contains("Sound engine started")) target = Phase.AUDIO;
        else if (text.contains("gui.png-atlas")) target = Phase.TEXTURES;
        else if (text.contains("Starting integrated minecraft server")) target = Phase.ENTERING_WORLD;
        else if (text.contains("[opencore-game] stage=1 ")) target = Phase.PLAYING;
        else return this;
        // A first-use remap occurs inside the JVM, after the process has started.
        if (target == Phase.REMAPPING && phase.ordinal() <= Phase.DISCOVERY.ordinal())
            return new StartupProgress(target);
        if (target.ordinal() < phase.ordinal() || (target == phase && current <= completed && limit == total))
            return this;
        return new StartupProgress(target, current, limit);
    }
}
