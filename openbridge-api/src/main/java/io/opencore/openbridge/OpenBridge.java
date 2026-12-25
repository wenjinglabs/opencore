package io.opencore.openbridge;

/**
 * Pure-Java API for Minecraft mods. Hosts or embedded bridges install a
 * {@link BridgeProvider}; when openbridge is not present, all feature probes
 * safely return false and feature calls throw {@link BridgeException}.
 */
public final class OpenBridge {
    private static volatile BridgeProvider provider;
    private static volatile boolean fallbackAttempted;

    private OpenBridge() {}

    public static void install(BridgeProvider newProvider) {
        if (newProvider == null) {
            throw new IllegalArgumentException("provider must not be null");
        }
        provider = newProvider;
    }

    public static void uninstall(BridgeProvider expected) {
        if (provider == expected) {
            provider = null;
        }
    }

    public static boolean isAvailable(String capability) {
        BridgeProvider current = resolveProvider();
        return current != null && current.supports(capability);
    }

    public static DisplayInfo displayInfo() {
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.DISPLAY)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "display capability is not available");
        }
        return current.displayInfo();
    }

    public static SensorHandle openSensors(SensorListener listener, SensorType... types) {
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.SENSORS)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "sensor capability is not available");
        }
        if (listener == null) {
            throw new IllegalArgumentException("listener must not be null");
        }
        return current.openSensors(listener, types == null ? new SensorType[0] : types);
    }

    private static BridgeProvider requireProvider() {
        BridgeProvider current = resolveProvider();
        if (current == null) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "openbridge provider is not installed");
        }
        return current;
    }

    /**
     * Mod class loaders (Fabric Knot, Forge) can load their own copy of this
     * class instead of the agent's system-classpath copy. Resolve the native
     * provider lazily in that copy as well when the host passed the library path.
     */
    private static BridgeProvider resolveProvider() {
        BridgeProvider current = provider;
        if (current != null) {
            return current;
        }
        if (!fallbackAttempted) {
            synchronized (OpenBridge.class) {
                current = provider;
                if (current != null) {
                    return current;
                }
                if (!fallbackAttempted) {
                    fallbackAttempted = true;
                    String library = System.getProperty("opencore.openbridge.library");
                    if (library != null && !library.isEmpty()) {
                        try {
                            if (OpenBridge.class.getClassLoader() == ClassLoader.getSystemClassLoader()) {
                                NativeMethods.ensureLoaded();
                                current = new NativeBridgeProvider();
                            } else {
                                current = ReflectiveSystemProvider.tryCreate();
                            }
                            if (current != null) {
                                provider = current;
                            } else {
                                System.err.println("[openbridge] system bridge class is not available");
                            }
                        } catch (Throwable error) {
                            System.err.println("[openbridge] lazy game bridge unavailable: " + error);
                        }
                    }
                }
            }
        }
        return provider;
    }
}
