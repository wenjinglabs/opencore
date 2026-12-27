package io.opencore.openbridge;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URI;

/** Explicit, user-initiated retry of the startup server, using the game's own connection screen. */
final class QuickPlayRetry {
    private final String address;
    private final String host;
    private final int port;

    private QuickPlayRetry(String address, URI target) {
        this.address = address;
        String raw = target.getHost();
        host = raw.startsWith("[") ? raw.substring(1, raw.length() - 1) : raw;
        port = target.getPort() < 0 ? 25565 : target.getPort();
    }

    static QuickPlayRetry target(String address) {
        if (address == null || address.length() > 261 || address.endsWith(":")
                || !address.matches("[a-zA-Z0-9.\\[\\]:-]+")) return null;
        try {
            URI target = URI.create("minecraft://" + address);
            if (target.getHost() == null || target.getPort() == 0 || target.getPort() > 65535) return null;
            return new QuickPlayRetry(address, target);
        } catch (IllegalArgumentException invalid) { return null; }
    }

    boolean retry(Object client, Object screen) {
        if (screen == null || client == null) return false;
        String type = screen.getClass().getName();
        String connect;
        switch (type) {
            case "net.minecraft.class_419": connect = "net.minecraft.class_412"; break;
            case "net.minecraft.client.gui.screens.DisconnectedScreen":
                connect = "net.minecraft.client.gui.screens.ConnectScreen"; break;
            case "net.minecraft.client.gui.screen.DisconnectedScreen":
                connect = "net.minecraft.client.gui.screen.multiplayer.ConnectScreen"; break;
            case "ett": connect = "etl"; break;
            default: return false;
        }
        try {
            Object parent = null;
            for (String name : new String[]{"parent", "field_2456", "f_95990_", "c"}) {
                try {
                    Field field = screen.getClass().getDeclaredField(name);
                    if (Modifier.isStatic(field.getModifiers())) continue;
                    field.setAccessible(true);
                    parent = field.get(screen);
                    break;
                } catch (NoSuchFieldException missing) {}
            }
            if (parent == null) return false;
            Class<?> typeOfConnect = Class.forName(connect, false, screen.getClass().getClassLoader());
            return start(client, parent, typeOfConnect);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unsupported) { return false; }
    }

    boolean start(Object client, Object parent, Class<?> type) throws ReflectiveOperationException {
        for (Method method : type.getDeclaredMethods()) {
            if (!Modifier.isStatic(method.getModifiers()) || !Modifier.isPublic(method.getModifiers())
                    || method.getReturnType() != void.class || method.getParameterCount() != 5) continue;
            String name = method.getName();
            if (!("startConnecting".equals(name) || "connect".equals(name) || "method_36877".equals(name)
                    || "m_278792_".equals(name) || "a".equals(name))) continue;
            Class<?>[] p = method.getParameterTypes();
            if (!p[0].isInstance(parent) || !p[1].isInstance(client) || p[4] != boolean.class) continue;
            Object target = p[2].getConstructor(String.class, int.class).newInstance(host, port);
            Object info = p[3].getConstructor(String.class, String.class, boolean.class)
                    .newInstance("Quick Play", address, false);
            method.invoke(null, parent, client, target, info, true);
            return true;
        }
        return false;
    }
}
