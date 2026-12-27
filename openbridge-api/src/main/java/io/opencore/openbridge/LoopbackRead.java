package io.opencore.openbridge;

import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.net.InetSocketAddress;

/**
 * Opt-in for a Java 1.20.1 client connecting to the host app's local game port.
 * An idle NIO channel can have auto-read on but no outstanding read after startup.
 * Never enable auto-read, change protocol state, dial or replay a login.
 */
final class LoopbackRead {
    private final int port;
    private long since, checkAt;
    private Object waiting;
    private boolean done;

    LoopbackRead(int port) { this.port = port; }

    void sample(Object screen, long now) {
        if (done || port < 1024 || port > 65535) return;
        if (screen == null || waiting != screen) {
            waiting = screen;
            since = now;
            checkAt = now + 3_000_000_000L;
            return;
        }
        if (now < checkAt) return;
        // A slow client may still be resolving the initial connection at three seconds.
        // Allow it time to become active. Do not request more than one read.
        if (now - since > 12_000_000_000L) { finish(); return; }
        checkAt = now + 500_000_000L;
        try {
            Object connection = get(screen, "connection", "field_2411", "f_95684_", "m");
            Object channel = get(connection, "channel", "field_11651", "f_129468_", "m");
            if (channel == null) return;
            Class<?> type = channel.getClass();
            Object target = type.getMethod("remoteAddress").invoke(channel);
            if (!(target instanceof InetSocketAddress)) return;
            InetSocketAddress endpoint = (InetSocketAddress)target;
            if (endpoint.isUnresolved() || !endpoint.getAddress().isLoopbackAddress()
                    || endpoint.getPort() != port) return;
            if (!Boolean.TRUE.equals(type.getMethod("isActive").invoke(channel))) return;
            Object config = type.getMethod("config").invoke(channel);
            if (config == null || !Boolean.TRUE.equals(config.getClass().getMethod("isAutoRead").invoke(config))) return;
            // Netty schedules this on its own event loop and ignores an already pending read.
            finish();
            type.getMethod("read").invoke(channel);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) {
            finish();
            // Incompatible mappings or transports retain normal game behavior.
        }
    }

    private void finish() {
        done = true;
        waiting = null;
    }

    private static Object get(Object owner, String... names) throws ReflectiveOperationException {
        if (owner == null) return null;
        for (String name : names) {
            try {
                Field member = owner.getClass().getDeclaredField(name);
                if (Modifier.isStatic(member.getModifiers())) continue;
                member.setAccessible(true);
                return member.get(owner);
            } catch (NoSuchFieldException ignored) {}
        }
        return null;
    }
}
