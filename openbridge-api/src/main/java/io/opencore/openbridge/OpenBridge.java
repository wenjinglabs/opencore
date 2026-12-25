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

    public static java.util.List<InputDeviceInfo> inputDevices() {
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.INPUT)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "input capability is not available");
        }
        return current.inputDevices();
    }

    public static boolean hasVibrator() {
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.INPUT)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "input capability is not available");
        }
        return current.hasVibrator();
    }

    public static void vibrate(long durationMs, int amplitude) {
        if (durationMs <= 0 || durationMs > 60_000L) {
            throw new IllegalArgumentException("durationMs must be in 1..60000");
        }
        if (amplitude < 0 || amplitude > 255) {
            throw new IllegalArgumentException("amplitude must be -1 (default) or 0..255");
        }
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.INPUT)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "input capability is not available");
        }
        current.vibrate(durationMs, amplitude);
    }

    public static void requestPermissions(String[] permissions, PermissionCallback callback) {
        if (callback == null) {
            throw new IllegalArgumentException("callback must not be null");
        }
        if (permissions == null || permissions.length == 0) {
            throw new IllegalArgumentException("permissions must not be empty");
        }
        for (String permission : permissions) {
            if (permission == null || permission.trim().isEmpty()) {
                throw new IllegalArgumentException("permission must not be empty");
            }
        }
        requireProvider().requestPermissions(permissions, callback);
    }

    public static void requestPermission(String permission, PermissionCallback callback) {
        requestPermissions(new String[] {permission}, callback);
    }

    public static AudioHandle openMicrophone(AudioListener listener, int sampleRate, int channels) {
        if (listener == null) {
            throw new IllegalArgumentException("listener must not be null");
        }
        if (sampleRate < 8000 || sampleRate > 192000) {
            throw new IllegalArgumentException("sampleRate must be in 8000..192000");
        }
        if (channels != 1 && channels != 2) {
            throw new IllegalArgumentException("channels must be 1 or 2");
        }
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.AUDIO)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "audio capability is not available");
        }
        return current.openMicrophone(listener, sampleRate, channels);
    }

    public static java.util.List<CameraInfo> cameras() {
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.CAMERA)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "camera capability is not available");
        }
        return current.cameraInfo();
    }

    public static void takePhoto(String cameraId, PhotoCallback callback) {
        if (cameraId == null || cameraId.trim().isEmpty()) {
            throw new IllegalArgumentException("cameraId must not be empty");
        }
        if (callback == null) {
            throw new IllegalArgumentException("callback must not be null");
        }
        BridgeProvider current = requireProvider();
        if (!current.supports(Capability.CAMERA)) {
            throw new BridgeException(BridgeException.NOT_AVAILABLE, "camera capability is not available");
        }
        current.takePhoto(cameraId, callback);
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
