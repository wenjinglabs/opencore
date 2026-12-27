package io.opencore.core;

import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/** Typed Minecraft Java launch destinations. No caller-provided command lines or log paths. */
public final class QuickPlay {
    public static final String LOG_PATH = "quickPlay/opencore.json";
    public static final QuickPlay OFF = new QuickPlay();
    public static final QuickPlay RECORD = new QuickPlay("--quickPlayPath", LOG_PATH);
    final List<String> arguments;

    private QuickPlay(String... values) {
        arguments = Collections.unmodifiableList(Arrays.asList(values));
    }

    /** A save directory name relative to saves, not the display name from level.dat. */
    public static QuickPlay world(String folder) {
        if (folder == null || folder.trim().isEmpty() || folder.startsWith("-")
                || folder.equals(".") || folder.equals("..") || folder.contains("${")
                || folder.getBytes(StandardCharsets.UTF_8).length > 255
                || folder.chars().anyMatch(ch -> Character.isISOControl(ch) || "/\\:".indexOf(ch) >= 0)) {
            throw new IllegalArgumentException("Invalid save folder");
        }
        return new QuickPlay("--quickPlayPath", LOG_PATH, "--quickPlaySingleplayer", folder);
    }

    /** An ASCII host name, IPv4, or bracketed IPv6 address with optional port. No DNS lookup. */
    public static QuickPlay server(String address) {
        if (address == null || address.isEmpty() || address.length() > 261 || address.endsWith(":")
                || !address.matches("[a-zA-Z0-9.\\[\\]:-]+")) {
            throw new IllegalArgumentException("Invalid server address");
        }
        URI uri = URI.create("minecraft://" + address);
        if (uri.getHost() == null || uri.getPort() == 0 || uri.getPort() > 65535) {
            throw new IllegalArgumentException("Invalid server address");
        }
        return new QuickPlay("--quickPlayPath", LOG_PATH, "--quickPlayMultiplayer", address);
    }
}
