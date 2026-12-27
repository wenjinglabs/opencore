package io.opencore.openbridge;

import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.security.ProtectionDomain;
import java.util.concurrent.Executor;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Optional client observer. Never rewrites bytecode, sends keys or reads user
 * text. Inspect widgets and player state only inside the game executor.
 * LAN publishing requires a host request. An optional one-time read request
 * is limited to an explicitly configured local client connection.
 */
final class InputScenes implements ClassFileTransformer {
    static final int UNKNOWN = 0, TITLE = 1, WALK = 2, MOUNT = 3, INVENTORY = 4,
            COMBAT = 5, PAUSED = 6, MENU = 7, DISCONNECTED = 8, INVALID_SESSION = 9,
            AUTH_UNAVAILABLE = 10, MULTIPLAYER_RESTRICTED = 11, TEXT = 16;
    private final AtomicBoolean found = new AtomicBoolean();
    private final boolean legacy;
    private final Instrumentation instrumentation;

    private InputScenes(Instrumentation instrumentation) {
        this.instrumentation = instrumentation;
        legacy = "1.20.1".equals(System.getProperty("opencore.input.version"));
    }

    static void install(Instrumentation instrumentation) {
        if (Boolean.getBoolean("opencore.input.scenes") && instrumentation != null) {
            instrumentation.addTransformer(new InputScenes(instrumentation));
        }
    }

    @Override public byte[] transform(ClassLoader loader, String name, Class<?> prior,
                                      ProtectionDomain domain, byte[] bytes) {
        if (prior != null || loader == null ||
            !("net/minecraft/class_310".equals(name) || "net/minecraft/client/Minecraft".equals(name)
            || "net/minecraft/client/MinecraftClient".equals(name) || (legacy && "enn".equals(name)))) return null;
        if (!found.compareAndSet(false, true)) return null;
        Thread t = new Thread(() -> observe(loader, name.replace('/', '.')), "OpenBridge-Input");
        t.setDaemon(true);
        t.start();
        return null;
    }

    private void observe(ClassLoader loader, String name) {
        try {
            instrumentation.removeTransformer(this);
            // Do not initialize the client during loader discovery.
            do { Thread.sleep(250); } while (!NativeMethods.nativeWantsScene());
            Class<?> type = Class.forName(name, false, loader);
            Method get = method(type, "getInstance", "method_1551", "m_91087_", legacy ? "N" : "");
            if (get == null || !Modifier.isStatic(get.getModifiers())
                    || !type.isAssignableFrom(get.getReturnType())) return;
            Object client = null;
            for (int n = 0; client == null && n < 600; ++n) {
                client = get.invoke(null);
                if (client == null) Thread.sleep(200);
            }
            if (!(client instanceof Executor)) return;
            final Executor executor = (Executor)client;
            final Reader reader = new Reader(type, legacy);
            final boolean shareLan = Boolean.getBoolean("opencore.input.shareLan");
            final QuickPlayRetry retry = legacy
                    ? QuickPlayRetry.target(System.getProperty("opencore.input.quickTarget")) : null;
            final Ticket pending = new Ticket();
            Runnable sample = new Runnable() {
                private boolean ready;
                private int previous = -1;
                @Override public void run() {
                    try {
                        // Some modded executors inline jobs. Never inspect a client there.
                        if (Thread.currentThread().getName().equals("OpenBridge-Input")) return;
                        int scene = reader.read(executor, System.nanoTime());
                        if (scene != previous && Boolean.getBoolean("opencore.input.trace")) {
                            System.out.println("[oc-input] scene=" + scene);
                        }
                        previous = scene;
                        if (scene == WALK || scene == MOUNT || scene == COMBAT) ready = true;
                        if (!ready && scene == TITLE) {
                            ready = true;
                            System.out.println("[oc-item] READY");
                        }
                        if (retry != null && scene == DISCONNECTED && NativeMethods.nativeTakeRetryRequest()
                                && retry.retry(executor, reader.screen.get(executor))) scene = MENU;
                        if (shareLan && NativeMethods.nativeTakePublishRequest()) {
                            reader.openToLan(executor);
                        }
                        int port = shareLan ? reader.publishedPort(executor) : 0;
                        NativeMethods.nativePublishScene(scene, port);
                    } catch (Exception | LinkageError ignored) {
                        // A stale or unsupported sample expires automatically on Android.
                    } finally {
                        pending.completed();
                    }
                }
            };
            for (;;) {
                boolean active = NativeMethods.nativeWantsScene();
                if (active && pending.claim(System.nanoTime())) executor.execute(sample);
                Thread.sleep(active ? 80 : 350);
            }
        } catch (Exception | LinkageError unavailable) {
            if (Boolean.getBoolean("opencore.input.trace")) {
                System.err.println("[oc-input] unavailable " + unavailable.getClass().getSimpleName());
            }
        }
    }

    // Minecraft can discard all queued tasks during world changes. Allow a
    // single retry after a stale heartbeat instead of losing updates forever.
    static final class Ticket {
        private volatile long retryAt = Long.MIN_VALUE;
        boolean claim(long now) {
            if (now < retryAt) return false;
            retryAt = now + 1_500_000_000L;
            return true;
        }
        void completed() { retryAt = Long.MIN_VALUE; }
    }

    static final class Reader {
        private final Field screen, player, level;
        private final LoopbackRead localRead;
        private final Method overlay;
        private Method server, published, port;
        private Class<?> integrated;
        private final boolean legacy;
        private Object previousPlayer;
        private Class<?> screenType, widgetType;
        private Method focused, hasFocus, vehicle, lastHit;
        private Field hurt;
        private int attackTime;
        private long combatUntil;

        Reader(Class<?> type, boolean legacy) {
            this.legacy = legacy;
            int port = legacy ? Integer.getInteger("opencore.input.localPort", 0) : 0;
            localRead = port >= 1024 && port <= 65535 ? new LoopbackRead(port) : null;
            screen = field(type, "screen", "currentScreen", "field_1755", "f_91080_", old("z"));
            player = field(type, "player", "field_1724", "f_91074_", old("t"));
            level = field(type, "level", "world", "field_1687", "f_91073_", old("s"));
            overlay = method(type, "getOverlay", "method_18506", "m_91265_", old("aJ"));
        }

        private String old(String name) { return legacy ? name : ""; }

        int read(Object client, long now) throws ReflectiveOperationException {
            if (screen == null || player == null || level == null) return UNKNOWN;
            if (overlay != null && overlay.invoke(client) != null) return UNKNOWN;
            if (previousPlayer != null && player.get(client) != previousPlayer) previousPlayer = null;
            Object view = screen.get(client);
            if (localRead != null) {
                localRead.sample(view != null && is(view, "ConnectScreen", "class_412", "etl")
                        ? view : null, now);
            }
            if (view != null) {
                if (is(view, "TitleScreen", "class_442", old("euw"))) return overlay == null ? MENU : TITLE;
                if (is(view, "PauseScreen", "GameMenuScreen", "class_433", old("eul"))) return PAUSED;
                if (is(view, "DisconnectedScreen", "class_419", old("ett"))) return disconnect(view);
                if (is(view, "ChatScreen", "class_408", old("eti"))) return MENU | TEXT;
                int base = is(view, "AbstractContainerScreen", "HandledScreen", "class_465", old("evp"))
                        ? INVENTORY : MENU;
                return textFocused(view) ? base | TEXT : base;
            }
            Object actor = player.get(client);
            if (actor == null || level.get(client) == null) {
                previousPlayer = null;
                return UNKNOWN;
            }
            if (actor != previousPlayer) {
                Class<?> type = actor.getClass();
                vehicle = method(type, "getVehicle", "method_5854", "m_20202_", old("cW"));
                lastHit = method(type, "getLastHurtMobTimestamp", "getLastAttackTime",
                        "method_6083", "m_21215_", old("eg"));
                hurt = field(type, "hurtTime", "field_6235", "f_20916_", old("aL"));
                attackTime = hit(actor);
                previousPlayer = actor;
                combatUntil = 0;
            }
            int attack = hit(actor);
            if (attack != attackTime || (hurt != null && hurt.getType() == int.class && hurt.getInt(actor) > 0)) {
                attackTime = attack;
                combatUntil = now + 4_000_000_000L;
            }
            if (vehicle != null && vehicle.invoke(actor) != null) return MOUNT;
            return combatUntil > now ? COMBAT : WALK;
        }

        // Inspect predefined translation keys only. Never flatten a server's literal
        // reason, log it, call getString(), inspect arbitrary arguments or send text.
        private int disconnect(Object view) {
            try {
                for (String key : new String[]{"reason", "field_2457", "f_95988_", old("k")}) {
                    if (key.isEmpty()) continue;
                    Field reason;
                    try { reason = view.getClass().getDeclaredField(key); }
                    catch (NoSuchFieldException absent) { continue; }
                    if (Modifier.isStatic(reason.getModifiers())) continue;
                    reason.setAccessible(true);
                    return disconnectKey(reason.get(view), true);
                }
            } catch (Exception | LinkageError ignored) {}
            return DISCONNECTED;
        }

        private int disconnectKey(Object component, boolean wrapped) throws ReflectiveOperationException {
            if (component == null || component instanceof CharSequence) return DISCONNECTED;
            Method content = method(component.getClass(), "getContents", "getContent",
                    "method_10851", "m_214077_", old("b"));
            if (content == null) return DISCONNECTED;
            Object message = content.invoke(component);
            if (message == null || !is(message, "TranslatableContents", "TranslatableTextContent",
                    "class_2588", old("ug"))) return DISCONNECTED;
            Method getKey = method(message.getClass(), "getKey", "method_11022", "m_237508_", old("a"));
            if (getKey == null || getKey.getReturnType() != String.class) return DISCONNECTED;
            String key = (String)getKey.invoke(message);
            if ("disconnect.loginFailedInfo.invalidSession".equals(key)) return INVALID_SESSION;
            if ("disconnect.loginFailedInfo.serversUnavailable".equals(key)
                    || "multiplayer.disconnect.authservers_down".equals(key)) return AUTH_UNAVAILABLE;
            if ("disconnect.loginFailedInfo.insufficientPrivileges".equals(key)
                    || "disconnect.loginFailedInfo.userBanned".equals(key)) return MULTIPLAYER_RESTRICTED;
            if (wrapped && "disconnect.loginFailedInfo".equals(key)) {
                Method getArgs = method(message.getClass(), "getArgs", "method_11023", "m_237523_", old("c"));
                if (getArgs != null && getArgs.getReturnType() == Object[].class) {
                    Object[] args = (Object[])getArgs.invoke(message);
                    if (args != null && args.length == 1) return disconnectKey(args[0], false);
                }
            }
            return DISCONNECTED;
        }

        // One foreground host action, on the game thread. No command privileges are granted.
        boolean openToLan(Object client) {
            try {
                if (publishedPort(client) != 0 || server == null || published == null || port == null ||
                        player.get(client) == null || level.get(client) == null) return false;
                Object target = server.invoke(client);
                if (target == null || target.getClass() != integrated || !Boolean.FALSE.equals(published.invoke(target)))
                    return false;
                Method mode = method(integrated,"getDefaultGameType","getDefaultGameMode","method_3790",
                        "m_130008_",old("o_"));
                if (mode == null || !mode.getReturnType().isEnum()) return false;
                for (String key : new String[]{"publishServer", "openToLan", "method_3763", "m_7386_", old("a")}) {
                    if (key.isEmpty()) continue;
                    Method share;
                    try { share = integrated.getMethod(key, mode.getReturnType(), boolean.class, int.class); }
                    catch (NoSuchMethodException absent) { continue; }
                    if (share.getReturnType() != boolean.class || Modifier.isStatic(share.getModifiers())) return false;
                    int chosen;
                    try (java.net.ServerSocket socket = new java.net.ServerSocket(0, 1,
                            java.net.InetAddress.getLoopbackAddress())) { chosen = socket.getLocalPort(); }
                    if (chosen < 1024) return false;
                    return Boolean.TRUE.equals(share.invoke(target,mode.invoke(target),false,chosen));
                }
            } catch (Exception | LinkageError ignored) {}
            return false;
        }

        int publishedPort(Object client) {
            try {
                if (player == null || level == null || player.get(client) == null || level.get(client) == null)
                    return 0;
                if (server == null) server = method(client.getClass(), "getSingleplayerServer", "getServer",
                        "method_1576", "m_91092_", old("S"));
                Object host = server == null ? null : server.invoke(client);
                if (host == null) return 0;
                if (host.getClass() != integrated) {
                    integrated = host.getClass();
                    published = method(integrated, "isPublished", "isRemote", "method_3860", "m_6992_", old("p"));
                    port = method(integrated, "getPort", "getServerPort", "method_3756", "m_7010_", old("M"));
                }
                if (published == null || port == null || !Boolean.TRUE.equals(published.invoke(host))
                        || port.getReturnType() != int.class) return 0;
                int value = (Integer)port.invoke(host);
                return value >= 1024 && value <= 65535 ? value : 0;
            } catch (ReflectiveOperationException | RuntimeException | LinkageError ignored) {
                return 0;
            }
        }

        private int hit(Object actor) throws ReflectiveOperationException {
            return lastHit != null && lastHit.getReturnType() == int.class ? (Integer)lastHit.invoke(actor) : 0;
        }

        private boolean textFocused(Object view) throws ReflectiveOperationException {
            if (view.getClass() != screenType) {
                screenType = view.getClass();
                focused = method(screenType, "getFocused", "method_25399", "m_7222_", old("t"));
            }
            Object widget = focused == null ? null : focused.invoke(view);
            if (widget == null || !is(widget, "EditBox", "TextFieldWidget", "MultiLineEditBox",
                    "EditBoxWidget", "class_342", "class_7529", old("epr"), old("epy"))) return false;
            if (widgetType != widget.getClass()) {
                widgetType = widget.getClass();
                hasFocus = method(widgetType, "isFocused", "method_25370", "m_93696_", old("aB_"));
            }
            return hasFocus != null && Boolean.TRUE.equals(hasFocus.invoke(widget));
        }
    }

    private static boolean is(Object view, String... names) {
        for (Class<?> t = view.getClass(); t != null; t = t.getSuperclass()) {
            String name = t.getName();
            int pos = name.lastIndexOf('.') + 1;
            for (String allowed : names) if (name.length() - pos == allowed.length()
                    && name.startsWith(allowed, pos)) return true;
        }
        return false;
    }

    private static Field field(Class<?> type, String... names) {
        for (String name : names) {
            if (name.isEmpty()) continue;
            try {
                Field field = type.getField(name);
                if (!Modifier.isStatic(field.getModifiers())) return field;
            } catch (ReflectiveOperationException | SecurityException ignored) {}
        }
        return null;
    }

    private static Method method(Class<?> type, String... names) {
        for (String name : names) {
            if (name.isEmpty()) continue;
            try { return type.getMethod(name); }
            catch (ReflectiveOperationException | SecurityException ignored) {}
        }
        return null;
    }
}
